// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do Cadastro Nacional de Estabelecimentos de Saúde (CNES - DATASUS).

use std::collections::BTreeMap;
use std::sync::Arc;

use arrow::array::{ArrayRef, UInt16Array, UInt32Array};
use arrow::compute::{concat_batches, take_record_batch};
use arrow::datatypes::{DataType, Schema};
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use super::helpers::{
    build_code_opt_col, build_computed_bool_col, build_ibge_opt_col, build_null_col,
    build_str_opt_col, build_u16_opt_col, canonical_batch, ensure_supported_year, fetch_table,
    get_code, get_str_value, get_u32_value, require_columns, required_month, required_uf,
};
use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMaturity, SourceMetadata, current_year,
};

const FACILITY_COLUMNS: [&str; 8] = [
    "CNES", "CODUFMUN", "TPGESTAO", "TP_UNID", "URGEMERG", "QTLEITP1", "QTLEITP2", "COMPETEN",
];

const BED_COLUMNS: [&str; 7] = [
    "CNES", "CODUFMUN", "TP_LEITO", "CODLEITO", "QT_SUS", "QT_NSUS", "COMPETEN",
];

/// Tipo de leito complementar (UTI e cuidados intermediários), que o DATASUS não conta como leito
/// de internação.
///
/// Referência: DATASUS, *CNES - Recursos Físicos - Hospitalar - Leitos de Internação: Notas
/// Técnicas*, <http://tabnet.datasus.gov.br/cgi/cnes/NT_RecursosF%C3%ADsicos.htm>.
const COMPLEMENTARY_BED_TYPE: &str = "3";

/// Códigos de leito de UTI na tabela de especialidades do CNES.
///
/// 61 a 63: UTI adulto, infantil e neonatal (códigos antigos); 74 a 82: UTI adulto, pediátrica e
/// neonatal, tipos I a III; 83: queimados; 85 e 86: coronariana; 51 e 52: UTI II COVID-19 adulto
/// e pediátrica. Unidades de cuidados intermediários (64, 65, 92 a 95) não são UTI.
///
/// Referências: DATASUS, `TAB_CNES.zip`, tabela `Esp_leit.CNV`; Portaria SAES/MS 237/2020.
const ICU_BED_CODES: [&str; 17] = [
    "51", "52", "61", "62", "63", "74", "75", "76", "77", "78", "79", "80", "81", "82", "83", "85",
    "86",
];

/// Adaptador SPI para o CNES (Estabelecimentos e Recursos Assistenciais) do DATASUS.
///
/// Cada arquivo é a situação do cadastro em um mês. O mês é obrigatório: juntar meses contaria o
/// mesmo estabelecimento e os mesmos leitos várias vezes.
#[derive(Debug, Default, Clone)]
pub struct CnesDataSource;

impl CnesDataSource {
    /// Cria uma nova instância de `CnesDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// `table` é `ST` (estabelecimentos) ou `LT` (leitos).
    fn locator(params: &DataQueryParams, table: &str) -> Result<String, PortError> {
        if let Some(other) = params.extra_filters.get("type")
            && !other.eq_ignore_ascii_case("ST")
        {
            return Err(PortError::ValidationError(format!(
                "CNES: a tabela '{other}' não é lida à parte. Os leitos de UTI já vêm na de estabelecimentos"
            )));
        }
        Ok(format!(
            "ftp://ftp.datasus.gov.br/dissemin/publicos/CNES/200508_/Dados/{table}/{table}{}{:02}{:02}.dbc",
            required_uf(params, "CNES")?,
            params.year % 100,
            required_month(
                params,
                "O CNES é a situação do cadastro em cada mês, e não um total do ano"
            )?
        ))
    }

    /// Harmoniza as tabelas de estabelecimentos e de leitos para o schema canônico.
    ///
    /// Sem a tabela de leitos, as colunas somadas dela ficam nulas. Com ela, um estabelecimento
    /// ausente tem zero leitos, pois a tabela lista todos os leitos existentes.
    ///
    /// Alguns arquivos antigos têm leitos de um estabelecimento que não está na tabela de
    /// estabelecimentos. Ele entra no fim, só com código, município e leitos, para o total não
    /// sair menor que o oficial.
    ///
    /// # Erros
    ///
    /// Coluna ausente ou leito sem quantidade.
    pub fn harmonize_batch(
        &self,
        raw: &RecordBatch,
        beds: Option<&RecordBatch>,
    ) -> Result<RecordBatch, PortError> {
        require_columns(raw, "CNES", &["CNES", "CODUFMUN", "URGEMERG", "COMPETEN"])?;
        let n = raw.num_rows();
        let mut totals = beds.map(sum_beds).transpose()?;
        let by_row: Vec<Option<Beds>> = (0..n)
            .map(|i| {
                let totals = totals.as_mut()?;
                let cnes = get_code(raw, "CNES", i)?;
                Some(totals.remove(cnes).unwrap_or_default())
            })
            .collect();

        let mut columns = vec![
            build_code_opt_col(raw, &["CNES"], n),
            build_null_col(&DataType::Utf8, n), // o arquivo público não traz o nome
            build_ibge_opt_col(raw, "CODUFMUN", n),
            build_null_col(&DataType::UInt64, n),
            build_str_opt_col(raw, "TPGESTAO", 1, n),
            build_code_opt_col(raw, &["TP_UNID"], n),
            build_computed_bool_col(raw, "URGEMERG", "1", n),
            build_u16_opt_col(raw, "QTLEITP1", n),
            build_u16_opt_col(raw, "QTLEITP2", n),
        ];
        columns.extend(bed_columns(&by_row));
        columns.push(build_code_opt_col(raw, &["COMPETEN"], n));
        let facilities = canonical_batch(self.target_schema(), columns)?;

        match (beds, totals) {
            (Some(beds), Some(rest)) if !rest.is_empty() => {
                let unlisted = self.unlisted_facilities(beds, &rest)?;
                concat_batches(&self.target_schema(), &[facilities, unlisted])
                    .map_err(|e| PortError::TransformationError(e.to_string()))
            }
            _ => Ok(facilities),
        }
    }

    /// Estabelecimentos que só aparecem na tabela de leitos.
    fn unlisted_facilities(
        &self,
        beds: &RecordBatch,
        totals: &BTreeMap<&str, Beds>,
    ) -> Result<RecordBatch, PortError> {
        // A primeira linha de cada um traz o município e a competência
        let rows: BTreeMap<&str, u32> = (0..beds.num_rows())
            .rev()
            .filter_map(|i| Some((get_code(beds, "CNES", i)?, u32::try_from(i).ok()?)))
            .filter(|(cnes, _)| totals.contains_key(cnes))
            .collect();
        let first = take_record_batch(beds, &UInt32Array::from_iter_values(rows.into_values()))
            .map_err(|e| PortError::TransformationError(e.to_string()))?;
        let n = first.num_rows();
        let by_row: Vec<Option<Beds>> = totals.values().copied().map(Some).collect();
        let mut columns = vec![
            build_code_opt_col(&first, &["CNES"], n),
            build_null_col(&DataType::Utf8, n),
            build_ibge_opt_col(&first, "CODUFMUN", n),
            build_null_col(&DataType::UInt64, n),
            build_null_col(&DataType::Utf8, n),
            build_null_col(&DataType::Utf8, n),
            build_null_col(&DataType::Boolean, n),
            build_null_col(&DataType::UInt16, n),
            build_null_col(&DataType::UInt16, n),
        ];
        columns.extend(bed_columns(&by_row));
        columns.push(build_code_opt_col(&first, &["COMPETEN"], n));
        canonical_batch(self.target_schema(), columns)
    }
}

/// Leitos de um estabelecimento.
#[derive(Debug, Default, Clone, Copy)]
struct Beds {
    inpatient: u32,
    inpatient_sus: u32,
    icu_sus: u32,
    icu_other: u32,
}

/// Soma os leitos de cada estabelecimento.
fn sum_beds(beds: &RecordBatch) -> Result<BTreeMap<&str, Beds>, PortError> {
    require_columns(beds, "CNES (leitos)", &BED_COLUMNS)?;
    let mut totals: BTreeMap<&str, Beds> = BTreeMap::new();
    for i in 0..beds.num_rows() {
        let Some(cnes) = get_code(beds, "CNES", i) else {
            continue;
        };
        let quantity = |name: &str| {
            get_u32_value(beds, name, i).ok_or_else(|| {
                PortError::TabularDecodeError(format!("CNES (leitos): {name} vazio no CNES {cnes}"))
            })
        };
        let (sus, other) = (quantity("QT_SUS")?, quantity("QT_NSUS")?);
        let total = totals.entry(cnes).or_default();
        if get_str_value(beds, "TP_LEITO", i) != Some(COMPLEMENTARY_BED_TYPE) {
            total.inpatient += sus + other;
            total.inpatient_sus += sus;
        }
        if get_str_value(beds, "CODLEITO", i).is_some_and(|code| ICU_BED_CODES.contains(&code)) {
            total.icu_sus += sus;
            total.icu_other += other;
        }
    }
    Ok(totals)
}

/// Colunas de leitos, na ordem do schema.
fn bed_columns(rows: &[Option<Beds>]) -> [ArrayRef; 4] {
    let picks: [fn(&Beds) -> u32; 4] = [
        |b| b.inpatient,
        |b| b.inpatient_sus,
        |b| b.icu_sus,
        |b| b.icu_other,
    ];
    picks.map(|pick| -> ArrayRef {
        Arc::new(UInt16Array::from_iter(rows.iter().map(|beds| {
            beds.as_ref()
                .and_then(|beds| u16::try_from(pick(beds)).ok())
        })))
    })
}

#[async_trait]
impl HealthDataSourceSPI for CnesDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "datasus.cnes",
            display_name: "CNES - Cadastro Nacional de Estabelecimentos de Saúde",
            maintaining_agency: "DATASUS / Ministério da Saúde",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::AssistanceInfrastructure,
            temporal_resolution: "Mensal",
            spatial_resolution: "Estabelecimento / Município (IBGE)",
            supported_years: 2005..=current_year(),
            requires_authentication: false,
        }
    }

    fn maturity(&self) -> SourceMaturity {
        SourceMaturity::Stable
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_health_facility_schema()
    }

    /// Endereço da tabela de estabelecimentos.
    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        Self::locator(params, "ST")
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        ensure_supported_year(&self.metadata(), params.year)?;
        let raw = fetch_table(context, &self.resolve_locator(params)?, &FACILITY_COLUMNS).await?;
        // A tabela de leitos começa em outubro de 2005, dois meses depois da de estabelecimentos
        let beds = match fetch_table(context, &Self::locator(params, "LT")?, &BED_COLUMNS).await {
            Ok(beds) => Some(beds),
            Err(PortError::ResourceNotFound(_)) => None,
            Err(e) => return Err(e),
        };
        Ok(vec![self.harmonize_batch(&raw, beds.as_ref())?])
    }
}
