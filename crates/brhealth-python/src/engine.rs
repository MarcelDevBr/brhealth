// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Motor analítico `Engine`, runtime Tokio compartilhado, atalhos ergonômicos de 1 linha
//! (`fetch`, `sim`, `sih`, `sisab`) e diagnóstico do ambiente Python (`check_environment`).

use std::collections::HashMap;
use std::ffi::CString;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use arrow::record_batch::RecordBatch;
use pyo3::exceptions::{PyUserWarning, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;

use brhealth_core::application::{BRHealthApplicationService, PipelineExecutionOptions};
use brhealth_core::decoders::dbf::header::DbfEncoding;
use brhealth_core::domain::analytics::csap::compute_csap_metrics;
use brhealth_core::domain::ports::outbound::PortError;
use brhealth_core::domain::provenance::DataFreshness;
use brhealth_core::domain::source_spi::{DataQueryParams, GeographicScope};
use brhealth_core::domain::transforms::ontology::{BiologicalSex, MedicalOntologyHarmonizer};
use brhealth_core::infrastructure::storage::local_table::read_local_table;

use crate::accessors::{
    AmbulatoryAccessor, CacheManager, DemographicsAccessor, EnvironmentalAccessor,
    GlobalClimateAccessor, HospitalMorbidityAccessor, NotificationsAccessor, SocialAccessor,
    VitalStatisticsAccessor,
};
use crate::batch::RecordBatchWrapper;
use crate::functions::validate_ibge_code;
use crate::{BRHealthError, SourceNotFoundError, TransportError, ValidationError};

/// Motor de computação e registro analítico do BRHealth.
#[pyclass]
pub struct Engine {
    app_service: Arc<BRHealthApplicationService>,
    rt: Arc<tokio::runtime::Runtime>,
}

#[pymethods]
impl Engine {
    /// Inicializa o motor com todos os pacotes oficiais (Brasil e Global) registrados.
    #[new]
    pub fn new() -> PyResult<Self> {
        let rt = tokio::runtime::Runtime::new()
            .map_err(|e| PyValueError::new_err(format!("Falha ao iniciar runtime Tokio: {e}")))?;

        let app_service = Arc::new(
            BRHealthApplicationService::standard_in_memory()
                .map_err(|e| PyValueError::new_err(e.to_string()))?,
        );

        Ok(Self {
            app_service,
            rt: Arc::new(rt),
        })
    }

    /// Acessor especializado para Morbidade Hospitalar do SUS (SIH-SUS).
    #[getter]
    pub fn hospital_morbidity(slf: PyRef<'_, Self>) -> HospitalMorbidityAccessor {
        HospitalMorbidityAccessor { engine: slf.into() }
    }

    /// Acessor especializado para Estatísticas Vitais (SIM e SINASC).
    #[getter]
    pub fn vital_statistics(slf: PyRef<'_, Self>) -> VitalStatisticsAccessor {
        VitalStatisticsAccessor { engine: slf.into() }
    }

    /// Acessor especializado para Notificações de Agravos Epidemiológicos (SINAN).
    #[getter]
    pub fn notifications(slf: PyRef<'_, Self>) -> NotificationsAccessor {
        NotificationsAccessor { engine: slf.into() }
    }

    /// Acessor especializado para Reanálise Climática e Variáveis Ambientais (Copernicus ERA5).
    #[getter]
    pub fn global_climate(slf: PyRef<'_, Self>) -> GlobalClimateAccessor {
        GlobalClimateAccessor { engine: slf.into() }
    }

    /// Acessor especializado para Demografia e Condições Censitárias (IBGE).
    #[getter]
    pub fn demographics(slf: PyRef<'_, Self>) -> DemographicsAccessor {
        DemographicsAccessor { engine: slf.into() }
    }

    /// Acessor especializado para Assistência Ambulatorial e Estabelecimentos (SIA-SUS e CNES).
    #[getter]
    pub fn ambulatory(slf: PyRef<'_, Self>) -> AmbulatoryAccessor {
        AmbulatoryAccessor { engine: slf.into() }
    }

    /// Acessor especializado para Clima e Determinantes Ambientais Nacionais (INMET, BDQueimadas, Prodes, Sisagua).
    #[getter]
    pub fn environmental(slf: PyRef<'_, Self>) -> EnvironmentalAccessor {
        EnvironmentalAccessor { engine: slf.into() }
    }

    /// Acessor especializado para Vulnerabilidade Social (CadÚnico / MDS).
    #[getter]
    pub fn social(slf: PyRef<'_, Self>) -> SocialAccessor {
        SocialAccessor { engine: slf.into() }
    }

    /// Sub-objeto de governança e gestão de cache Hive-Parquet.
    #[getter]
    pub fn cache(slf: PyRef<'_, Self>) -> CacheManager {
        CacheManager {
            app_service: slf.app_service.clone(),
        }
    }

    /// Retorna a lista de identificadores das fontes registradas.
    pub fn list_sources(&self) -> Vec<String> {
        self.app_service
            .registry()
            .list_all()
            .into_iter()
            .map(|meta| meta.id.to_string())
            .collect()
    }

    /// Retorna o número total de fontes registradas.
    pub fn source_count(&self) -> usize {
        self.app_service.registry().len()
    }

    /// Executa ingestão e harmonização de uma fonte de dados de saúde.
    ///
    /// `max_cache_days` é a idade máxima do cache local (padrão: 30; 0 baixa de novo).
    /// Libera o GIL do interpretador Python durante o I/O assíncrono Tokio.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (source_id, jurisdiction=None, year=2024, month=None, harmonize_ibge=true, assign_h3=None, enrich_csap=false, extra_filters=None, max_cache_days=None))]
    pub fn fetch(
        &self,
        py: Python<'_>,
        source_id: &str,
        jurisdiction: Option<String>,
        year: u16,
        month: Option<u8>,
        harmonize_ibge: bool,
        assign_h3: Option<u8>,
        enrich_csap: bool,
        extra_filters: Option<HashMap<String, String>>,
        max_cache_days: Option<u32>,
    ) -> PyResult<RecordBatchWrapper> {
        let params = DataQueryParams {
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            jurisdiction_code: jurisdiction,
            year,
            month,
            extra_filters: extra_filters.unwrap_or_default(),
            as_of_snapshot: None,
        };

        let options = PipelineExecutionOptions {
            harmonize_ibge,
            assign_h3_resolution: assign_h3,
            h3_coord_columns: None,
            enrich_csap,
            reference_population: None,
            persist_to_cache: true,
            max_cache_days,
            cache_base_path: None,
            custom_steps: Vec::new(),
        };

        let app = self.app_service.clone();
        let rt = self.rt.clone();
        let source_id_str = source_id.to_string();

        let result = py
            .detach(move || {
                rt.block_on(async move {
                    app.execute_full_pipeline(&source_id_str, &params, &options)
                        .await
                })
            })
            .map_err(map_port_error)?;

        if let DataFreshness::Stale { .. } = &result.data_freshness {
            PyErr::warn(
                py,
                &py.get_type::<PyUserWarning>(),
                &CString::new(format!("{source_id}: dado {}", result.data_freshness))?,
                1,
            )?;
        }

        let combined_batch = if result.batches.is_empty() {
            let src = self
                .app_service
                .registry()
                .get(source_id)
                .map_err(|e| SourceNotFoundError::new_err(e.to_string()))?;
            RecordBatch::new_empty(src.target_schema())
        } else {
            result.batches[0].clone()
        };

        Ok(RecordBatchWrapper::new(
            combined_batch,
            Some(result.manifest),
        ))
    }

    /// Avalia um RecordBatch de internações hospitalares e calcula métricas de CSAP.
    ///
    /// Libera o GIL durante os cálculos de bioestatística e saúde coletiva.
    #[pyo3(signature = (wrapper, reference_population=None))]
    pub fn evaluate_csap<'py>(
        &self,
        py: Python<'py>,
        wrapper: &RecordBatchWrapper,
        reference_population: Option<u64>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let batch = wrapper.batch.clone();
        let metrics = py
            .detach(move || compute_csap_metrics(&batch, reference_population))
            .map_err(|e| PyValueError::new_err(e.to_string()))?;

        let avoidable_cost_proportion = if metrics.total_cost > 0.0 {
            metrics.avoidable_cost / metrics.total_cost
        } else {
            0.0
        };

        let dict = PyDict::new(py);
        dict.set_item("total_admissions", metrics.total_admissions)?;
        dict.set_item("csap_admissions", metrics.csap_admissions)?;
        dict.set_item("csap_proportion", metrics.csap_proportion)?;
        dict.set_item("total_cost", metrics.total_cost)?;
        dict.set_item("avoidable_cost", metrics.avoidable_cost)?;
        dict.set_item("avoidable_cost_proportion", avoidable_cost_proportion)?;
        dict.set_item("avoidable_days", metrics.avoidable_days)?;
        dict.set_item("csap_rate_per_10k", metrics.csap_rate_per_10k)?;

        Ok(dict)
    }

    /// Valida a consistência biológica de um evento médico de acordo com sexo e idade.
    pub fn validate_biological_consistency(
        &self,
        icd10: &str,
        sex: &str,
        age_years: u16,
    ) -> PyResult<bool> {
        let harmonizer = MedicalOntologyHarmonizer::new();
        let bio_sex = BiologicalSex::from_str_lenient(sex);
        match harmonizer.validate_biological_consistency(icd10, bio_sex, age_years) {
            Ok(()) => Ok(true),
            Err(e) => Err(PyValueError::new_err(e.to_string())),
        }
    }

    /// Valida se um código municipal do IBGE é canônico e consistente com o algoritmo Módulo 10 (Luhn).
    pub fn validate_ibge_code(&self, code: &Bound<'_, PyAny>) -> bool {
        validate_ibge_code(code)
    }

    /// Retorna a versão do motor analítico.
    pub fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }
}

/// Lê um arquivo `.dbc` ou `.dbf` do DATASUS que já está no computador.
///
/// Devolve todas as colunas com os nomes e os códigos originais, sem harmonização. `columns` lê só
/// as colunas pedidas. `encoding` (`"cp850"` ou `"cp1252"`) substitui a codificação declarada no
/// arquivo, se os acentos saírem trocados. Valores ilegíveis ficam vazios e geram um `UserWarning`.
#[pyfunction]
#[pyo3(signature = (path, columns=None, encoding=None))]
pub fn read_dbc(
    py: Python<'_>,
    path: PathBuf,
    columns: Option<Vec<String>>,
    encoding: Option<&str>,
) -> PyResult<RecordBatchWrapper> {
    let encoding = encoding
        .map(DbfEncoding::from_name)
        .transpose()
        .map_err(map_port_error)?;
    let table = py
        .detach(|| {
            let names: Option<Vec<&str>> = columns
                .as_ref()
                .map(|c| c.iter().map(String::as_str).collect());
            read_local_table(&path, names.as_deref(), encoding)
        })
        .map_err(|e| match e {
            PortError::IoError(io) => io.into(),
            other => map_port_error(other),
        })?;
    for warning in &table.warnings {
        PyErr::warn(
            py,
            &py.get_type::<PyUserWarning>(),
            &CString::new(format!("{}: {warning}", path.display()))?,
            1,
        )?;
    }
    Ok(RecordBatchWrapper::new(table.batch, Some(table.manifest)))
}

fn map_port_error(err: PortError) -> PyErr {
    match err {
        PortError::ResourceNotFound(msg) => SourceNotFoundError::new_err(msg),
        PortError::TransportError(msg) => TransportError::new_err(msg),
        PortError::ValidationError(msg) | PortError::SchemaMismatch(msg) => {
            ValidationError::new_err(msg)
        }
        other => BRHealthError::new_err(other.to_string()),
    }
}

// ---------------------------------------------------------------------------
// Singleton Global e Atalhos Ergonômicos Top-Level
// ---------------------------------------------------------------------------

static GLOBAL_ENGINE: OnceLock<Engine> = OnceLock::new();

fn get_global_engine() -> PyResult<&'static Engine> {
    if let Some(engine) = GLOBAL_ENGINE.get() {
        return Ok(engine);
    }
    let engine = Engine::new()?;
    let _ = GLOBAL_ENGINE.set(engine);
    GLOBAL_ENGINE
        .get()
        .ok_or_else(|| PyValueError::new_err("Falha ao inicializar o motor analítico global"))
}

/// Executa ingestão e harmonização de qualquer fonte registrada usando o motor global do BRHealth.
///
/// Libera o GIL do interpretador durante todo o pipeline.
#[allow(clippy::too_many_arguments)]
#[pyfunction]
#[pyo3(signature = (source_id, jurisdiction=None, year=2024, month=None, harmonize_ibge=true, assign_h3=None, enrich_csap=false, extra_filters=None, max_cache_days=None))]
pub fn fetch(
    py: Python<'_>,
    source_id: &str,
    jurisdiction: Option<String>,
    year: u16,
    month: Option<u8>,
    harmonize_ibge: bool,
    assign_h3: Option<u8>,
    enrich_csap: bool,
    extra_filters: Option<HashMap<String, String>>,
    max_cache_days: Option<u32>,
) -> PyResult<RecordBatchWrapper> {
    let engine = get_global_engine()?;
    engine.fetch(
        py,
        source_id,
        jurisdiction,
        year,
        month,
        harmonize_ibge,
        assign_h3,
        enrich_csap,
        extra_filters,
        max_cache_days,
    )
}

/// Atalho ergonômico de 1 linha para ingestão do SIM (Sistema de Informações sobre Mortalidade).
#[pyfunction]
#[pyo3(signature = (uf=None, year=2023, month=None, harmonize_ibge=true, assign_h3=None))]
pub fn sim(
    py: Python<'_>,
    uf: Option<String>,
    year: u16,
    month: Option<u8>,
    harmonize_ibge: bool,
    assign_h3: Option<u8>,
) -> PyResult<RecordBatchWrapper> {
    let engine = get_global_engine()?;
    engine.fetch(
        py,
        "datasus.sim",
        uf,
        year,
        month,
        harmonize_ibge,
        assign_h3,
        false,
        None,
        None,
    )
}

/// Atalho ergonômico de 1 linha para ingestão do SIH-SUS (Morbidade Hospitalar / AIH).
#[pyfunction]
#[pyo3(signature = (uf=None, year=2023, month=None, harmonize_ibge=true, assign_h3=None, enrich_csap=true))]
pub fn sih(
    py: Python<'_>,
    uf: Option<String>,
    year: u16,
    month: Option<u8>,
    harmonize_ibge: bool,
    assign_h3: Option<u8>,
    enrich_csap: bool,
) -> PyResult<RecordBatchWrapper> {
    let engine = get_global_engine()?;
    engine.fetch(
        py,
        "datasus.sih",
        uf,
        year,
        month,
        harmonize_ibge,
        assign_h3,
        enrich_csap,
        None,
        None,
    )
}

/// Tabela por município e ano: população, internações, CSAP, atenção primária, leitos e renda.
///
/// `hospital_ufs` lista os estados em que se procuram internações dos moradores (padrão: só o
/// próprio; `["BR"]` lê todos). O ano precisa ter os 12 meses do SIH publicados.
#[pyfunction]
#[pyo3(signature = (uf, year, hospital_ufs=None, max_cache_days=None))]
pub fn municipal_table(
    py: Python<'_>,
    uf: String,
    year: u16,
    hospital_ufs: Option<Vec<String>>,
    max_cache_days: Option<u32>,
) -> PyResult<RecordBatchWrapper> {
    let engine = get_global_engine()?;
    let (app, rt) = (engine.app_service.clone(), engine.rt.clone());
    let options = PipelineExecutionOptions {
        persist_to_cache: true,
        max_cache_days,
        ..PipelineExecutionOptions::default()
    };
    let hospital_ufs = hospital_ufs.unwrap_or_default();
    let table = py
        .detach(move || rt.block_on(app.municipal_table(&uf, year, &hospital_ufs, &options)))
        .map_err(map_port_error)?;
    for note in &table.notes {
        PyErr::warn(
            py,
            &py.get_type::<PyUserWarning>(),
            &CString::new(format!("municipal_table: {note}"))?,
            1,
        )?;
    }
    Ok(RecordBatchWrapper::new(table.batch, Some(table.manifest)))
}

/// Atalho ergonômico de 1 linha para ingestão do SISAB (Atenção Primária / e-SUS APS).
#[pyfunction]
#[pyo3(signature = (uf=None, year=2023, month=None, harmonize_ibge=true, assign_h3=None))]
pub fn sisab(
    py: Python<'_>,
    uf: Option<String>,
    year: u16,
    month: Option<u8>,
    harmonize_ibge: bool,
    assign_h3: Option<u8>,
) -> PyResult<RecordBatchWrapper> {
    let engine = get_global_engine()?;
    engine.fetch(
        py,
        "datasus.sisab",
        uf,
        year,
        month,
        harmonize_ibge,
        assign_h3,
        false,
        None,
        None,
    )
}

/// Diagnóstico do ambiente Python: verifica a disponibilidade das bibliotecas 'pyarrow', 'polars', 'pandas' e 'torch'.
#[pyfunction]
pub fn check_environment<'py>(py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
    let dict = PyDict::new(py);
    dict.set_item("pyarrow", py.import("pyarrow").is_ok())?;
    dict.set_item("polars", py.import("polars").is_ok())?;
    dict.set_item("pandas", py.import("pandas").is_ok())?;
    dict.set_item("torch", py.import("torch").is_ok())?;
    Ok(dict)
}
