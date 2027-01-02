// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Bindings idiomáticos de alta performance para Python via PyO3.
//!
//! Permite consumo de pipelines analíticos, descompressão nativa PKWARE Blast (.dbc)
//! e decodificação DBF para Apache Arrow, harmonização territorial do IBGE,
//! classificação de CSAP, indexação espacial discreta H3/S2, análise de mortalidade APVP,
//! e exportação Zero-Copy de `RecordBatch` para Polars, PyArrow e Pandas.

#![allow(clippy::useless_conversion)]
#![allow(unexpected_cfgs)]

pub mod accessors;
pub mod batch;
pub mod engine;
pub mod functions;
pub mod statistics;

use pyo3::create_exception;
use pyo3::prelude::*;

create_exception!(brhealth, BRHealthError, pyo3::exceptions::PyException);
create_exception!(brhealth, SourceNotFoundError, BRHealthError);
create_exception!(brhealth, TransportError, BRHealthError);
create_exception!(brhealth, ValidationError, BRHealthError);

/// Executa uma closure protegendo a fronteira FFI contra pânicos não capturados no motor Rust.
pub fn safe_catch_panic<F, T>(f: F) -> PyResult<T>
where
    F: FnOnce() -> PyResult<T> + std::panic::UnwindSafe,
{
    match std::panic::catch_unwind(f) {
        Ok(res) => res,
        Err(cause) => {
            let msg = if let Some(s) = cause.downcast_ref::<&str>() {
                s.to_string()
            } else if let Some(s) = cause.downcast_ref::<String>() {
                s.clone()
            } else {
                "Panic interno não identificado no motor Rust".to_string()
            };
            Err(BRHealthError::new_err(format!(
                "Erro crítico no motor BRHealth: {msg}"
            )))
        }
    }
}

pub use accessors::{
    AmbulatoryAccessor, CacheManager, DemographicsAccessor, EnvironmentalAccessor,
    GlobalClimateAccessor, HospitalMorbidityAccessor, NotificationsAccessor, SocialAccessor,
    VitalStatisticsAccessor,
};
pub use batch::RecordBatchWrapper;
pub use engine::{check_environment, fetch, municipal_table, read_dbc, sih, sim, sisab, Engine};
pub use functions::{
    calculate_ibge_dv, classify_cid10, compute_age_standardized_mortality_rate, compute_apvp,
    compute_apvp_rate, compute_batch_apvp, compute_roi, coord_to_s2_cell, csap_group_name,
    decode_label, dictionary, h3_grid_disk, h3_grid_distance, h3_index_to_coord, h3_to_latlng,
    harmonize_ibge_code, icd10_chapter, info, is_amputation_procedure, is_csap,
    is_dialysis_procedure, latlng_to_h3, latlng_to_s2, lookup_atc, map_atc_to_rxnorm,
    map_icd10_to_icd11, map_icd10_to_icd9, map_icd10_to_snomed, map_icd9_to_icd10,
    parse_sigtap_code, reconcile_historical_ibge_code, s2_cell_to_coord,
    validate_biological_consistency, validate_ibge_code, variables,
};
pub use statistics::{
    empirical_bayes_rates, epi_week, excess_mortality, formula, formulas, morans_i, proportion_ci,
    rate_ci, rate_ratio, smr, standardized_rate, two_by_two,
};

/// Módulo Python do BRHealth.
#[pymodule]
fn brhealth(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;

    // Exceções Tipadas
    m.add("BRHealthError", m.py().get_type::<BRHealthError>())?;
    m.add(
        "SourceNotFoundError",
        m.py().get_type::<SourceNotFoundError>(),
    )?;
    m.add("TransportError", m.py().get_type::<TransportError>())?;
    m.add("ValidationError", m.py().get_type::<ValidationError>())?;

    // Diagnóstico
    m.add_function(wrap_pyfunction!(check_environment, m)?)?;

    // Harmonização Territorial IBGE
    m.add_function(wrap_pyfunction!(calculate_ibge_dv, m)?)?;
    m.add_function(wrap_pyfunction!(harmonize_ibge_code, m)?)?;
    m.add_function(wrap_pyfunction!(validate_ibge_code, m)?)?;
    m.add_function(wrap_pyfunction!(reconcile_historical_ibge_code, m)?)?;

    // Geoespacial
    m.add_function(wrap_pyfunction!(latlng_to_h3, m)?)?;
    m.add_function(wrap_pyfunction!(h3_to_latlng, m)?)?;
    m.add_function(wrap_pyfunction!(h3_index_to_coord, m)?)?;
    m.add_function(wrap_pyfunction!(h3_grid_disk, m)?)?;
    m.add_function(wrap_pyfunction!(h3_grid_distance, m)?)?;
    m.add_function(wrap_pyfunction!(latlng_to_s2, m)?)?;
    m.add_function(wrap_pyfunction!(coord_to_s2_cell, m)?)?;
    m.add_function(wrap_pyfunction!(s2_cell_to_coord, m)?)?;

    // Bioestatística & Mortalidade
    m.add_function(wrap_pyfunction!(compute_apvp, m)?)?;
    m.add_function(wrap_pyfunction!(compute_apvp_rate, m)?)?;
    m.add_function(wrap_pyfunction!(compute_batch_apvp, m)?)?;
    m.add_function(wrap_pyfunction!(
        compute_age_standardized_mortality_rate,
        m
    )?)?;

    // Medidas epidemiológicas e fórmulas
    m.add_function(wrap_pyfunction!(proportion_ci, m)?)?;
    m.add_function(wrap_pyfunction!(rate_ci, m)?)?;
    m.add_function(wrap_pyfunction!(rate_ratio, m)?)?;
    m.add_function(wrap_pyfunction!(two_by_two, m)?)?;
    m.add_function(wrap_pyfunction!(standardized_rate, m)?)?;
    m.add_function(wrap_pyfunction!(smr, m)?)?;
    m.add_function(wrap_pyfunction!(excess_mortality, m)?)?;
    m.add_function(wrap_pyfunction!(morans_i, m)?)?;
    m.add_function(wrap_pyfunction!(empirical_bayes_rates, m)?)?;
    m.add_function(wrap_pyfunction!(epi_week, m)?)?;
    m.add_function(wrap_pyfunction!(formula, m)?)?;
    m.add_function(wrap_pyfunction!(formulas, m)?)?;

    // CSAP, Ontologias & Farmácia
    m.add_function(wrap_pyfunction!(classify_cid10, m)?)?;
    m.add_function(wrap_pyfunction!(is_csap, m)?)?;
    m.add_function(wrap_pyfunction!(csap_group_name, m)?)?;
    m.add_function(wrap_pyfunction!(icd10_chapter, m)?)?;
    m.add_function(wrap_pyfunction!(validate_biological_consistency, m)?)?;
    m.add_function(wrap_pyfunction!(map_icd9_to_icd10, m)?)?;
    m.add_function(wrap_pyfunction!(map_icd10_to_icd9, m)?)?;
    m.add_function(wrap_pyfunction!(map_icd10_to_icd11, m)?)?;
    m.add_function(wrap_pyfunction!(map_icd10_to_snomed, m)?)?;
    m.add_function(wrap_pyfunction!(is_amputation_procedure, m)?)?;
    m.add_function(wrap_pyfunction!(is_dialysis_procedure, m)?)?;
    m.add_function(wrap_pyfunction!(parse_sigtap_code, m)?)?;
    m.add_function(wrap_pyfunction!(lookup_atc, m)?)?;
    m.add_function(wrap_pyfunction!(map_atc_to_rxnorm, m)?)?;
    m.add_function(wrap_pyfunction!(compute_roi, m)?)?;

    // Ingestão Top-Level e Atalhos Ergonômicos
    m.add_function(wrap_pyfunction!(fetch, m)?)?;
    m.add_function(wrap_pyfunction!(read_dbc, m)?)?;
    m.add_function(wrap_pyfunction!(sim, m)?)?;
    m.add_function(wrap_pyfunction!(sih, m)?)?;
    m.add_function(wrap_pyfunction!(sisab, m)?)?;
    m.add_function(wrap_pyfunction!(municipal_table, m)?)?;

    // Catálogo Auto-Documentado e Decodificação Semântica Trilíngue
    m.add_function(wrap_pyfunction!(info, m)?)?;
    m.add_function(wrap_pyfunction!(variables, m)?)?;
    m.add_function(wrap_pyfunction!(dictionary, m)?)?;
    m.add_function(wrap_pyfunction!(decode_label, m)?)?;

    // Classes & Accessors
    m.add_class::<Engine>()?;
    m.add_class::<CacheManager>()?;
    m.add_class::<RecordBatchWrapper>()?;
    m.add_class::<HospitalMorbidityAccessor>()?;
    m.add_class::<VitalStatisticsAccessor>()?;
    m.add_class::<NotificationsAccessor>()?;
    m.add_class::<GlobalClimateAccessor>()?;
    m.add_class::<DemographicsAccessor>()?;
    m.add_class::<AmbulatoryAccessor>()?;
    m.add_class::<EnvironmentalAccessor>()?;
    m.add_class::<SocialAccessor>()?;

    Ok(())
}
