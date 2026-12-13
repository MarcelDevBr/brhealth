// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Funções de domínio sem estado (stateless pyfunctions) expostas ao Python:
//! harmonização IBGE, indexação espacial H3/S2, mortalidade/APVP, CSAP/ROI,
//! ontologias médicas/SIGTAP/ATC e catálogo semântico trilíngue.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

use brhealth_core::domain::analytics::csap::{
    classify_cid10 as core_classify_cid10, compute_primary_care_roi, is_csap as core_is_csap,
    CsapGroup,
};
use brhealth_core::domain::analytics::mortality::{
    compute_age_standardized_mortality_rate as core_compute_age_standardized_mortality_rate,
    compute_apvp as core_compute_apvp, compute_apvp_rate as core_compute_apvp_rate,
    compute_batch_apvp as core_compute_batch_apvp,
};
use brhealth_core::domain::catalog::{
    decode_sus_label as core_decode_sus_label, source_dictionary as core_source_dictionary,
    source_info as core_source_info, source_variables as core_source_variables,
};
use brhealth_core::domain::i18n::Locale;
use brhealth_core::domain::spatial::h3::{
    coord_to_h3_index, h3_grid_disk as core_h3_grid_disk,
    h3_grid_distance as core_h3_grid_distance, h3_index_to_coord as core_h3_index_to_coord,
};
use brhealth_core::domain::spatial::s2::{
    coord_to_s2_cell as core_coord_to_s2_cell, s2_cell_to_coord as core_s2_cell_to_coord,
    DEFAULT_S2_MUNICIPAL_LEVEL,
};
use brhealth_core::domain::transforms::ibge::{
    calculate_ibge_dv as core_calculate_ibge_dv, harmonize_ibge_code as core_harmonize_ibge_code,
    reconcile_historical_ibge_code as core_reconcile_historical_ibge_code,
    validate_ibge_code as core_validate_ibge_code,
};
use brhealth_core::domain::transforms::ontology::{
    BiologicalSex, Icd10Chapter, MedicalOntologyHarmonizer,
};
use brhealth_core::domain::transforms::pharmacy::PharmacyHarmonizer;
use brhealth_core::domain::transforms::sigtap::{
    is_amputation_procedure as core_is_amputation_procedure,
    is_dialysis_procedure as core_is_dialysis_procedure,
    parse_sigtap_code as core_parse_sigtap_code,
};

use crate::batch::RecordBatchWrapper;
use crate::SourceNotFoundError;

// ---------------------------------------------------------------------------
// Harmonização Territorial IBGE
// ---------------------------------------------------------------------------

fn extract_ibge_string(value: &Bound<'_, PyAny>) -> PyResult<String> {
    if let Ok(s) = value.extract::<String>() {
        Ok(s)
    } else if let Ok(n) = value.extract::<i64>() {
        Ok(n.to_string())
    } else {
        Err(PyValueError::new_err(
            "Código IBGE deve ser string ou inteiro",
        ))
    }
}

/// Calcula o Dígito Verificador oficial do IBGE (Módulo 10 Luhn) para um código de 6 dígitos.
///
/// Aceita string ou inteiro (ex: `"355030"` ou `355030`).
#[pyfunction]
pub fn calculate_ibge_dv(code_6_digits: &Bound<'_, PyAny>) -> PyResult<u8> {
    let s = extract_ibge_string(code_6_digits)?;
    core_calculate_ibge_dv(&s).map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Harmoniza um código municipal (de 6 ou 7 dígitos) para a representação canônica de 7 dígitos.
///
/// Aceita string ou inteiro (ex: `"355030"` ou `3550308`).
#[pyfunction]
pub fn harmonize_ibge_code(raw_code: &Bound<'_, PyAny>) -> PyResult<String> {
    let s = extract_ibge_string(raw_code)?;
    core_harmonize_ibge_code(&s).map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Valida se um código municipal do IBGE (de 6 ou 7 dígitos) é canônico e consistente com o algoritmo Módulo 10 (Luhn).
///
/// Aceita inteiros ou strings (ex: `3550308` ou `"3550308"`).
/// Retorna `True` se o código for válido e `False` caso contrário.
#[pyfunction]
pub fn validate_ibge_code(code: &Bound<'_, PyAny>) -> bool {
    if let Ok(s) = code.extract::<String>() {
        core_validate_ibge_code(&s)
    } else if let Ok(n) = code.extract::<i64>() {
        if n < 0 {
            false
        } else {
            core_validate_ibge_code(&n.to_string())
        }
    } else {
        false
    }
}

/// Reconcilia códigos municipais históricos com a malha canônica do IBGE de 2026.
///
/// Caso o código pertença a uma transição territorial histórica (ex: desmembramento do Tocantins
/// de Goiás em 1988 ou incorporação do Território Federal de Fernando de Noronha),
/// o código contemporâneo canônico é retornado.
///
/// Aceita string ou inteiro (ex: `"200001"`, `"520210"`, `200001`).
#[pyfunction]
#[pyo3(signature = (raw_code, reference_year=None))]
pub fn reconcile_historical_ibge_code(
    raw_code: &Bound<'_, PyAny>,
    reference_year: Option<u16>,
) -> PyResult<String> {
    let s = extract_ibge_string(raw_code)?;
    core_reconcile_historical_ibge_code(&s, reference_year)
        .map_err(|e| PyValueError::new_err(e.to_string()))
}

// ---------------------------------------------------------------------------
// Geoespacial Analítico (Uber H3 & Google S2)
// ---------------------------------------------------------------------------

/// Converte coordenadas de latitude e longitude em um índice hexagonal Uber H3.
#[pyfunction]
pub fn latlng_to_h3(lat: f64, lng: f64, resolution: u8) -> PyResult<u64> {
    coord_to_h3_index(lat, lng, resolution).map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Converte um índice de célula H3 de 64 bits para o centróide em coordenadas (latitude, longitude).
#[pyfunction]
pub fn h3_to_latlng(h3_index: u64) -> PyResult<(f64, f64)> {
    core_h3_index_to_coord(h3_index).map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Converte um índice de célula H3 de 64 bits para o centróide em coordenadas (latitude, longitude).
#[pyfunction]
pub fn h3_index_to_coord(h3_index: u64) -> PyResult<(f64, f64)> {
    h3_to_latlng(h3_index)
}

/// Retorna as células vizinhas em um disco espacial de raio k (anel/vizinhança de ordem k).
#[pyfunction]
pub fn h3_grid_disk(h3_index: u64, k: u32) -> PyResult<Vec<u64>> {
    core_h3_grid_disk(h3_index, k).map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Calcula a distância de grade em número de células hexagonais entre duas posições H3 de mesma resolução.
#[pyfunction]
pub fn h3_grid_distance(origin: u64, destination: u64) -> PyResult<i32> {
    core_h3_grid_distance(origin, destination).map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Converte coordenadas de latitude e longitude em um identificador S2 CellId de 64 bits.
#[pyfunction]
#[pyo3(signature = (lat, lon, level=None))]
pub fn latlng_to_s2(lat: f64, lon: f64, level: Option<u8>) -> PyResult<u64> {
    core_coord_to_s2_cell(lat, lon, level.unwrap_or(DEFAULT_S2_MUNICIPAL_LEVEL))
        .map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Converte coordenadas de latitude e longitude em um identificador S2 CellId de 64 bits.
#[pyfunction]
#[pyo3(signature = (lat, lon, level=None))]
pub fn coord_to_s2_cell(lat: f64, lon: f64, level: Option<u8>) -> PyResult<u64> {
    latlng_to_s2(lat, lon, level)
}

/// Converte um identificador S2 CellId de volta para latitude e longitude centrais.
#[pyfunction]
pub fn s2_cell_to_coord(cell_id: u64) -> PyResult<(f64, f64)> {
    core_s2_cell_to_coord(cell_id).map_err(|e| PyValueError::new_err(e.to_string()))
}

// ---------------------------------------------------------------------------
// Bioestatística e Análise de Mortalidade Prematura
// ---------------------------------------------------------------------------

/// Calcula Anos Potenciais de Vida Perdidos (APVP / YLL) para um conjunto de idades de óbito.
#[pyfunction]
#[pyo3(signature = (ages, cutoff_age=None))]
pub fn compute_apvp(ages: Vec<u16>, cutoff_age: Option<u16>) -> u64 {
    core_compute_apvp(&ages, cutoff_age.unwrap_or(70))
}

/// Calcula a taxa padronizada de APVP por 100.000 habitantes.
#[pyfunction]
pub fn compute_apvp_rate(total_apvp: u64, population: u64) -> PyResult<f64> {
    core_compute_apvp_rate(total_apvp, population).map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Avalia vetorizadamente um RecordBatch Arrow e calcula métricas completas de APVP.
///
/// Libera o GIL durante o cálculo analítico intensivo sobre arrays Arrow.
#[pyfunction]
#[pyo3(signature = (wrapper, age_column, cutoff_age=None, reference_population=None))]
pub fn compute_batch_apvp<'py>(
    py: Python<'py>,
    wrapper: &RecordBatchWrapper,
    age_column: &str,
    cutoff_age: Option<u16>,
    reference_population: Option<u64>,
) -> PyResult<Bound<'py, PyDict>> {
    let batch = wrapper.batch.clone();
    let col = age_column.to_string();
    let cutoff = cutoff_age.unwrap_or(70);

    let metrics = py
        .allow_threads(move || core_compute_batch_apvp(&batch, &col, cutoff, reference_population))
        .map_err(|e| PyValueError::new_err(e.to_string()))?;

    let dict = PyDict::new_bound(py);
    dict.set_item("total_apvp", metrics.total_apvp)?;
    dict.set_item("premature_deaths", metrics.premature_deaths)?;
    dict.set_item(
        "mean_years_lost_per_death",
        metrics.mean_years_lost_per_death,
    )?;
    dict.set_item("cutoff_age", metrics.cutoff_age)?;
    dict.set_item("apvp_rate_per_100k", metrics.apvp_rate_per_100k)?;
    Ok(dict)
}

/// Calcula a Taxa Padronizada Direta de Mortalidade por 100.000 habitantes
/// utilizando a População Padrão Mundial da OMS (2000-2025).
///
/// Requer duas listas com exatamente 18 elementos para as faixas etárias quinquenais (0 a 85+ anos).
#[pyfunction]
pub fn compute_age_standardized_mortality_rate(
    observed_deaths: Vec<u64>,
    local_pop: Vec<u64>,
) -> PyResult<f64> {
    core_compute_age_standardized_mortality_rate(&observed_deaths, &local_pop)
        .map_err(|e| PyValueError::new_err(e.to_string()))
}

// ---------------------------------------------------------------------------
// CSAP, Ontologias Médicas e Economia da Saúde
// ---------------------------------------------------------------------------

/// Classifica um código de diagnóstico CID-10 conforme os 19 grupos da Portaria MS/SAS nº 221/2008.
#[pyfunction]
pub fn classify_cid10(cid: &str) -> Option<u8> {
    core_classify_cid10(cid).map(|g| g.id())
}

/// Verifica se um código CID-10 pertence à Lista Brasileira de CSAP (Portaria 221/2008).
#[pyfunction]
pub fn is_csap(cid: &str) -> bool {
    core_is_csap(cid)
}

/// Retorna o título descritivo oficial de um grupo CSAP (1 a 19) segundo a Portaria MS/SAS nº 221/2008.
#[pyfunction]
pub fn csap_group_name(group_id: u8) -> PyResult<String> {
    let group = match group_id {
        1 => CsapGroup::Imunopreveniveis,
        2 => CsapGroup::Gastroenterites,
        3 => CsapGroup::Anemia,
        4 => CsapGroup::DeficienciasNutricionais,
        5 => CsapGroup::InfeccoesOuvidoNarizGarganta,
        6 => CsapGroup::PneumoniasBacterianas,
        7 => CsapGroup::Asma,
        8 => CsapGroup::DoencasPulmonares,
        9 => CsapGroup::Hipertensao,
        10 => CsapGroup::Angina,
        11 => CsapGroup::InsuficienciaCardiaca,
        12 => CsapGroup::DoencasCerebrovasculares,
        13 => CsapGroup::DiabetesMellitus,
        14 => CsapGroup::Epilepsias,
        15 => CsapGroup::InfeccaoTratoUrinario,
        16 => CsapGroup::InfeccoesPele,
        17 => CsapGroup::DoencaInflamatoriaPelvica,
        18 => CsapGroup::UlceraGastrointestinal,
        19 => CsapGroup::DoencasPreNatalParto,
        other => {
            return Err(PyValueError::new_err(format!(
                "Grupo CSAP inválido: {other}. Os grupos válidos são de 1 a 19."
            )))
        }
    };
    Ok(group.name().to_string())
}

/// Retorna os metadados do capítulo da CID-10 para o código informado (número, numeral romano e título em português).
#[pyfunction]
pub fn icd10_chapter<'py>(py: Python<'py>, code: &str) -> PyResult<Bound<'py, PyDict>> {
    let chapter = Icd10Chapter::from_code(code).ok_or_else(|| {
        PyValueError::new_err(format!(
            "Código CID-10 '{code}' inválido ou não reconhecido"
        ))
    })?;

    let dict = PyDict::new_bound(py);
    dict.set_item("number", chapter as u8)?;
    dict.set_item("roman", chapter.roman_numeral())?;
    dict.set_item("title_pt", chapter.title_pt())?;
    Ok(dict)
}

/// Valida a consistência biológica de um evento médico de acordo com sexo biológico e idade.
#[pyfunction]
pub fn validate_biological_consistency(icd10: &str, sex: &str, age_years: u16) -> PyResult<bool> {
    let harmonizer = MedicalOntologyHarmonizer::new();
    let bio_sex = BiologicalSex::from_str_lenient(sex);
    match harmonizer.validate_biological_consistency(icd10, bio_sex, age_years) {
        Ok(()) => Ok(true),
        Err(e) => Err(PyValueError::new_err(e.to_string())),
    }
}

/// Mapeia código histórico CID-9 para o equivalente canônico na CID-10.
#[pyfunction]
pub fn map_icd9_to_icd10(icd9: &str) -> Option<String> {
    let harmonizer = MedicalOntologyHarmonizer::new();
    harmonizer.map_icd9_to_icd10(icd9)
}

/// Mapeia código canônico CID-10 para o equivalente histórico na CID-9.
#[pyfunction]
pub fn map_icd10_to_icd9(icd10: &str) -> Option<String> {
    let harmonizer = MedicalOntologyHarmonizer::new();
    harmonizer.map_icd10_to_icd9(icd10)
}

/// Mapeia um código de mortalidade ou morbidade da CID-10 para a CID-11.
#[pyfunction]
pub fn map_icd10_to_icd11(icd10: &str) -> Option<String> {
    let harmonizer = MedicalOntologyHarmonizer::new();
    harmonizer.map_icd10_to_icd11(icd10)
}

/// Mapeia um código da CID-10 para o código de conceito SNOMED-CT (SCTID).
#[pyfunction]
pub fn map_icd10_to_snomed(icd10: &str) -> Option<String> {
    let harmonizer = MedicalOntologyHarmonizer::new();
    harmonizer.map_icd10_to_snomed(icd10)
}

/// Verifica se um código do procedimento SIGTAP/SUS é uma amputação de membro.
#[pyfunction]
pub fn is_amputation_procedure(code: &str) -> bool {
    core_is_amputation_procedure(code)
}

/// Verifica se um código do procedimento SIGTAP/SUS é terapia renal substitutiva (diálise).
#[pyfunction]
pub fn is_dialysis_procedure(code: &str) -> bool {
    core_is_dialysis_procedure(code)
}

/// Faz parsing e validação estrutural de um código de procedimento SIGTAP de 10 dígitos.
#[pyfunction]
pub fn parse_sigtap_code(code: &str) -> PyResult<(u8, u8, u8, u16, u8)> {
    core_parse_sigtap_code(code)
        .map(|s| {
            (
                s.group,
                s.subgroup,
                s.form_of_organization,
                s.sequential,
                s.dv,
            )
        })
        .map_err(|e| PyValueError::new_err(e.to_string()))
}

/// Consulta a descrição e classe de um código ATC da OMS.
#[pyfunction]
pub fn lookup_atc(atc_code: &str) -> Option<String> {
    let harmonizer = PharmacyHarmonizer::new();
    harmonizer
        .lookup_atc(atc_code)
        .map(|d| d.active_ingredient.to_string())
}

/// Mapeia um código ATC da OMS para o conceito RxNorm internacional.
#[pyfunction]
pub fn map_atc_to_rxnorm(atc_code: &str) -> Option<String> {
    let harmonizer = PharmacyHarmonizer::new();
    harmonizer
        .map_atc_to_rxnorm(atc_code)
        .map(|s| s.to_string())
}

/// Calcula o Retorno sobre Investimento (ROI) em Saúde Coletiva na Atenção Primária.
#[pyfunction]
pub fn compute_roi(
    avoidable_cost: f64,
    investment: f64,
    attributable_fraction: f64,
) -> PyResult<f64> {
    compute_primary_care_roi(avoidable_cost, investment, attributable_fraction)
        .map_err(|e| PyValueError::new_err(e.to_string()))
}

// ---------------------------------------------------------------------------
// Catálogo Auto-Documentado e Decodificador Semântico Trilíngue
// ---------------------------------------------------------------------------

/// Retorna metadados auto-documentados completos de uma fonte registrada (PT-BR, EN ou ES).
#[pyfunction]
#[pyo3(signature = (source_id, lang="pt"))]
pub fn info<'py>(py: Python<'py>, source_id: &str, lang: &str) -> PyResult<Bound<'py, PyDict>> {
    let locale = Locale::from_code(lang);
    let catalog =
        core_source_info(source_id).map_err(|e| SourceNotFoundError::new_err(e.to_string()))?;

    let dict = PyDict::new_bound(py);
    dict.set_item("id", &catalog.id)?;
    dict.set_item("display_name", &catalog.display_name)?;
    dict.set_item("agency", &catalog.agency)?;
    dict.set_item("category", &catalog.category)?;
    dict.set_item("maturity", &catalog.maturity)?;
    dict.set_item("temporal_resolution", &catalog.temporal_resolution)?;
    dict.set_item("spatial_resolution", &catalog.spatial_resolution)?;
    dict.set_item("supported_years_start", catalog.supported_years_start)?;
    dict.set_item("supported_years_end", catalog.supported_years_end)?;
    dict.set_item("caveats", catalog.caveats(locale))?;
    dict.set_item("caveats_pt", &catalog.caveats_pt)?;
    dict.set_item("caveats_en", &catalog.caveats_en)?;
    dict.set_item("caveats_es", &catalog.caveats_es)?;
    dict.set_item("citation", &catalog.citation)?;
    Ok(dict)
}

/// Lista as variáveis do schema canônico Arrow de uma fonte com descrições localizadas.
#[pyfunction]
#[pyo3(signature = (source_id, lang="pt"))]
pub fn variables<'py>(
    py: Python<'py>,
    source_id: &str,
    lang: &str,
) -> PyResult<Bound<'py, PyList>> {
    let locale = Locale::from_code(lang);
    let vars = core_source_variables(source_id)
        .map_err(|e| SourceNotFoundError::new_err(e.to_string()))?;

    let list = PyList::empty_bound(py);
    for var in &vars {
        let d = PyDict::new_bound(py);
        d.set_item("name", &var.name)?;
        d.set_item("canonical_name", &var.canonical_name)?;
        d.set_item("arrow_type", &var.arrow_type)?;
        d.set_item("description", var.description(locale))?;
        d.set_item("nullable", var.nullable)?;
        list.append(d)?;
    }
    Ok(list)
}

/// Retorna o dicionário controlado oficial de uma variável categórica (PT-BR, EN ou ES).
#[pyfunction]
#[pyo3(signature = (source_id, column, lang="pt"))]
pub fn dictionary<'py>(
    py: Python<'py>,
    source_id: &str,
    column: &str,
    lang: &str,
) -> PyResult<Bound<'py, PyList>> {
    let locale = Locale::from_code(lang);
    let entries = core_source_dictionary(source_id, column)
        .map_err(|e| SourceNotFoundError::new_err(e.to_string()))?;

    let list = PyList::empty_bound(py);
    for entry in &entries {
        let d = PyDict::new_bound(py);
        d.set_item("code", &entry.code)?;
        d.set_item("label", entry.label(locale))?;
        d.set_item("label_pt", &entry.label_pt)?;
        d.set_item("label_en", &entry.label_en)?;
        d.set_item("label_es", &entry.label_es)?;
        list.append(d)?;
    }
    Ok(list)
}

/// Decodifica um código categórico bruto do SUS (`SEXO`, `RACACOR`, `ESC`, `CAR_INT`, `EVOLUCAO`, `CS_GESTANT`).
#[pyfunction]
#[pyo3(signature = (column, code, lang="pt"))]
pub fn decode_label(column: &str, code: &str, lang: &str) -> Option<String> {
    let locale = Locale::from_code(lang);
    core_decode_sus_label(column, code, locale).map(str::to_string)
}
