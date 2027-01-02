// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Bindings nativos para R via `extendr-api`, conectando o núcleo analítico
//! `brhealth-core` (Hexagonal DOD + Apache Arrow) ao ecossistema R/Bioconductor.

use std::collections::HashMap;
use std::path::Path;

use arrow_extendr::IntoArrowRobj;
use brhealth_core::application::{BRHealthApplicationService, PipelineExecutionOptions};
use brhealth_core::decoders::dbf::header::DbfEncoding;
use brhealth_core::domain::analytics::calculation::{calculate, formula, formulas};
use brhealth_core::domain::analytics::csap::is_csap as core_is_csap;
use brhealth_core::domain::analytics::epidemiology::date_to_epi_week;
use brhealth_core::domain::catalog::{
    source_dictionary as core_source_dictionary, source_info as core_source_info,
    source_variables as core_source_variables,
};
use brhealth_core::domain::i18n::Locale;
use brhealth_core::domain::ports::outbound::PortError;
use brhealth_core::domain::provenance::DataFreshness;
use brhealth_core::domain::source_spi::{DataQueryParams, GeographicScope};
use brhealth_core::domain::transforms::ibge::validate_ibge_code as core_validate_ibge;
use brhealth_core::domain::transforms::validators::validate_cns as core_validate_cns;
use brhealth_core::infrastructure::storage::local_table::read_local_table;
use extendr_api::prelude::*;
use serde::Serialize;

#[derive(Serialize)]
struct LocalizedSourceInfo<'a> {
    id: &'a str,
    display_name: &'a str,
    agency: &'a str,
    category: &'a str,
    maturity: &'a str,
    temporal_resolution: &'a str,
    spatial_resolution: &'a str,
    supported_years_start: u16,
    supported_years_end: u16,
    caveats: &'a str,
    citation: &'a str,
}

#[derive(Serialize)]
struct LocalizedVariable<'a> {
    name: &'a str,
    canonical_name: &'a str,
    arrow_type: &'a str,
    description: &'a str,
    nullable: bool,
}

#[derive(Serialize)]
struct LocalizedDictionaryEntry<'a> {
    code: &'a str,
    label: &'a str,
    label_pt: &'a str,
    label_en: &'a str,
    label_es: &'a str,
}

/// Retorna metadados auto-documentados de uma fonte em JSON localizado.
#[extendr]
fn source_info_json(source_id: &str, lang: &str) -> extendr_api::Result<String> {
    let locale = Locale::from_code(lang);
    let info = core_source_info(source_id).map_err(|e| Error::Other(e.to_string()))?;
    let payload = LocalizedSourceInfo {
        id: &info.id,
        display_name: &info.display_name,
        agency: &info.agency,
        category: &info.category,
        maturity: &info.maturity,
        temporal_resolution: &info.temporal_resolution,
        spatial_resolution: &info.spatial_resolution,
        supported_years_start: info.supported_years_start,
        supported_years_end: info.supported_years_end,
        caveats: info.caveats(locale),
        citation: &info.citation,
    };
    serde_json::to_string(&payload).map_err(|e| Error::Other(e.to_string()))
}

/// Retorna o schema de variáveis canônicas de uma fonte em JSON localizado.
#[extendr]
fn source_variables_json(source_id: &str, lang: &str) -> extendr_api::Result<String> {
    let locale = Locale::from_code(lang);
    let vars = core_source_variables(source_id).map_err(|e| Error::Other(e.to_string()))?;
    let payload: Vec<LocalizedVariable<'_>> = vars
        .iter()
        .map(|v| LocalizedVariable {
            name: &v.name,
            canonical_name: &v.canonical_name,
            arrow_type: &v.arrow_type,
            description: v.description(locale),
            nullable: v.nullable,
        })
        .collect();
    serde_json::to_string(&payload).map_err(|e| Error::Other(e.to_string()))
}

/// Retorna o dicionário controlado oficial de uma variável em JSON localizado.
#[extendr]
fn source_dictionary_json(
    source_id: &str,
    column: &str,
    lang: &str,
) -> extendr_api::Result<String> {
    let locale = Locale::from_code(lang);
    let entries =
        core_source_dictionary(source_id, column).map_err(|e| Error::Other(e.to_string()))?;
    let payload: Vec<LocalizedDictionaryEntry<'_>> = entries
        .iter()
        .map(|e| LocalizedDictionaryEntry {
            code: &e.code,
            label: e.label(locale),
            label_pt: &e.label_pt,
            label_en: &e.label_en,
            label_es: &e.label_es,
        })
        .collect();
    serde_json::to_string(&payload).map_err(|e| Error::Other(e.to_string()))
}

/// Executa o pipeline de uma fonte e retorna `list(data, manifest, stale)`.
///
/// `data` é um array do nanoarrow, sem cópia dos dados. `stale` é o aviso de dado desatualizado,
/// ou texto vazio.
#[extendr]
#[allow(clippy::too_many_arguments)]
fn fetch_source(
    source_id: &str,
    uf: &str,
    year: i32,
    month: i32,
    harmonize_ibge: bool,
    enrich_csap: bool,
    filter_names: Vec<String>,
    filter_values: Vec<String>,
) -> extendr_api::Result<List> {
    let year_u16 = u16::try_from(year)
        .map_err(|_| Error::Other(format!("Ano inválido para consulta: {year}")))?;
    let month_opt = if month > 0 {
        Some(
            u8::try_from(month)
                .map_err(|_| Error::Other(format!("Mês inválido para consulta: {month}")))?,
        )
    } else {
        None
    };
    let jurisdiction = if uf.trim().is_empty() {
        None
    } else {
        Some(uf.trim().to_string())
    };

    let rt = tokio::runtime::Runtime::new()
        .map_err(|e| Error::Other(format!("Falha ao inicializar runtime Tokio: {e}")))?;
    let app = BRHealthApplicationService::standard_in_memory()
        .map_err(|e| Error::Other(e.to_string()))?;

    let params = DataQueryParams {
        scope: GeographicScope::National {
            iso_3166_alpha3: "BRA".into(),
        },
        jurisdiction_code: jurisdiction,
        year: year_u16,
        month: month_opt,
        extra_filters: filter_names
            .into_iter()
            .zip(filter_values)
            .collect::<HashMap<_, _>>(),
        as_of_snapshot: None,
    };
    let options = PipelineExecutionOptions {
        harmonize_ibge,
        assign_h3_resolution: None,
        h3_coord_columns: None,
        enrich_csap,
        reference_population: None,
        persist_to_cache: true,
        max_cache_days: None,
        cache_base_path: None,
        custom_steps: Vec::new(),
    };

    let result = rt
        .block_on(async {
            app.execute_full_pipeline(source_id, &params, &options)
                .await
        })
        .map_err(|e| Error::Other(e.to_string()))?;

    let batch = result
        .batches
        .into_iter()
        .next()
        .ok_or_else(|| Error::Other(format!("'{source_id}' não devolveu dados")))?;
    let stale = match &result.data_freshness {
        DataFreshness::Fresh => String::new(),
        stale @ DataFreshness::Stale { .. } => stale.to_string(),
    };
    let manifest = result
        .manifest
        .to_json()
        .map_err(|e| Error::Other(e.to_string()))?;
    Ok(list!(
        data = batch.into_arrow_robj()?,
        manifest = manifest,
        stale = stale
    ))
}

/// Tabela por município e ano. Retorna `list(data, manifest, notes)`.
#[extendr]
fn municipal_table_r(uf: &str, year: i32, hospital_ufs: Vec<String>) -> extendr_api::Result<List> {
    let to_error = |e: PortError| Error::Other(e.to_string());
    let year =
        u16::try_from(year).map_err(|_| Error::Other(format!("Ano inválido: {year}")))?;
    let rt = tokio::runtime::Runtime::new()
        .map_err(|e| Error::Other(format!("Falha ao inicializar runtime Tokio: {e}")))?;
    let app = BRHealthApplicationService::standard_in_memory().map_err(to_error)?;
    let options = PipelineExecutionOptions {
        persist_to_cache: true,
        ..PipelineExecutionOptions::default()
    };
    let table = rt
        .block_on(app.municipal_table(uf, year, &hospital_ufs, &options))
        .map_err(to_error)?;
    let manifest = table
        .manifest
        .to_json()
        .map_err(|e| Error::Other(e.to_string()))?;
    Ok(list!(
        data = table.batch.into_arrow_robj()?,
        manifest = manifest,
        notes = table.notes
    ))
}

/// Lê um `.dbc` ou `.dbf` local e retorna `list(data, manifest, warnings)`.
///
/// `columns` vazio lê todas as colunas; `encoding` vazio usa a declarada no arquivo.
#[extendr]
fn read_dbc_file(path: &str, columns: Vec<String>, encoding: &str) -> extendr_api::Result<List> {
    let encoding = if encoding.is_empty() {
        None
    } else {
        Some(DbfEncoding::from_name(encoding).map_err(|e| Error::Other(e.to_string()))?)
    };
    let names: Vec<&str> = columns.iter().map(String::as_str).collect();
    let selected = (!names.is_empty()).then_some(names.as_slice());
    let table = read_local_table(Path::new(path), selected, encoding)
        .map_err(|e| Error::Other(e.to_string()))?;
    let manifest = table
        .manifest
        .to_json()
        .map_err(|e| Error::Other(e.to_string()))?;
    Ok(list!(
        data = table.batch.into_arrow_robj()?,
        manifest = manifest,
        warnings = table.warnings
    ))
}

/// Lista em JSON os arquivos Parquet de uma fonte no cache local.
#[extendr]
fn cached_files_json(source_id: &str) -> extendr_api::Result<String> {
    let app = BRHealthApplicationService::standard_in_memory()
        .map_err(|e| Error::Other(e.to_string()))?;
    let files: Vec<_> = app
        .cached_files(source_id)
        .map_err(|e| Error::Other(e.to_string()))?
        .into_iter()
        .map(|(record, path)| {
            serde_json::json!({
                "path": path,
                "uf": record.uf,
                "year": record.year,
                "month": record.month,
                "num_rows": record.num_rows,
                "created_at": record.created_at,
                "filters": record.filter_hash,
            })
        })
        .collect();
    serde_json::to_string(&files).map_err(|e| Error::Other(e.to_string()))
}

/// Verifica se um código CID-10 pertence à Lista Brasileira de CSAP (Portaria MS/SAS 221/2008).
#[extendr]
fn is_csap_r(cid: &str) -> bool {
    core_is_csap(cid)
}

/// Valida um código municipal do IBGE (6 ou 7 dígitos, Luhn Módulo 10).
#[extendr]
fn validate_ibge_r(code: &str) -> bool {
    core_validate_ibge(code)
}

/// Valida um número do Cartão Nacional de Saúde (CNS, 15 dígitos, Módulo 11).
#[extendr]
fn validate_cns_r(code: &str) -> bool {
    core_validate_cns(code).is_ok()
}

/// Executa um cálculo epidemiológico com entradas e resultado em JSON.
#[extendr]
fn calculate_json(name: &str, inputs: &str) -> extendr_api::Result<String> {
    let failed = |e: String| Error::Other(e);
    let inputs = serde_json::from_str(inputs).map_err(|e| failed(e.to_string()))?;
    let result = calculate(name, &inputs).map_err(|e| failed(e.to_string()))?;
    serde_json::to_string(&result).map_err(|e| failed(e.to_string()))
}

/// Fórmula de um indicador em JSON; sem identificador, a lista de todas.
#[extendr]
fn formula_json(id: &str) -> extendr_api::Result<String> {
    let failed = |e: String| Error::Other(e);
    if id.is_empty() {
        let all = formulas().map_err(|e| failed(e.to_string()))?;
        let names: Vec<_> = all
            .iter()
            .map(|f| serde_json::json!({"id": f.id, "name": f.name}))
            .collect();
        return serde_json::to_string(&names).map_err(|e| failed(e.to_string()));
    }
    let found = formula(id).map_err(|e| failed(e.to_string()))?;
    serde_json::to_string(found).map_err(|e| failed(e.to_string()))
}

/// Semana epidemiológica de uma data `AAAA-MM-DD`: ano e semana.
#[extendr]
fn epi_week_r(date: &str) -> extendr_api::Result<Vec<i32>> {
    let date = date
        .parse()
        .map_err(|_| Error::Other(format!("data inválida: {date}")))?;
    let week = date_to_epi_week(date);
    Ok(vec![week.year, i32::from(week.week)])
}

extendr_module! {
    mod brhealth;
    fn source_info_json;
    fn source_variables_json;
    fn source_dictionary_json;
    fn fetch_source;
    fn municipal_table_r;
    fn read_dbc_file;
    fn cached_files_json;
    fn is_csap_r;
    fn validate_ibge_r;
    fn validate_cns_r;
    fn calculate_json;
    fn formula_json;
    fn epi_week_r;
}
