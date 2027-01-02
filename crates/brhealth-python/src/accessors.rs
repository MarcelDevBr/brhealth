// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Accessors semânticos especializados e gerenciador de cache colunar Hive-Parquet
//! expostos como propriedades do objeto `Engine` em Python.

use std::collections::HashMap;
use std::sync::Arc;

use arrow::compute::concat_batches;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use brhealth_core::application::BRHealthApplicationService;
use brhealth_core::domain::provenance::FairManifest;

use crate::batch::RecordBatchWrapper;
use crate::engine::Engine;

/// Acessor semântico para Morbidade Hospitalar do SUS (SIH-SUS / RD3).
#[pyclass]
pub struct HospitalMorbidityAccessor {
    pub(crate) engine: Py<Engine>,
}

#[pymethods]
impl HospitalMorbidityAccessor {
    /// Ingestão e harmonização de AIH/SIH-SUS com suporte a anos e jurisdições múltiplas.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (jurisdiction=None, jurisdictions=None, year=None, years=None, month=None, harmonize_ibge=true, assign_h3=None, enrich_csap=true))]
    pub fn fetch(
        &self,
        py: Python<'_>,
        jurisdiction: Option<String>,
        jurisdictions: Option<Vec<String>>,
        year: Option<u16>,
        years: Option<Vec<u16>>,
        month: Option<u8>,
        harmonize_ibge: bool,
        assign_h3: Option<u8>,
        enrich_csap: bool,
    ) -> PyResult<RecordBatchWrapper> {
        let engine_borrow = self.engine.borrow(py);

        if jurisdictions.as_ref().is_some_and(Vec::is_empty)
            || years.as_ref().is_some_and(Vec::is_empty)
        {
            return Err(PyValueError::new_err(
                "'jurisdictions' e 'years' não podem ser listas vazias",
            ));
        }

        let uf_list: Vec<Option<String>> = match (jurisdictions, jurisdiction) {
            (Some(ufs), _) => ufs.into_iter().map(Some).collect(),
            (None, Some(uf)) => vec![Some(uf)],
            (None, None) => vec![None],
        };

        let yr_list: Vec<u16> = match (years, year) {
            (Some(yrs), _) => yrs,
            (None, Some(yr)) => vec![yr],
            (None, None) => vec![2024],
        };

        if uf_list.len() == 1 && yr_list.len() == 1 {
            return engine_borrow.fetch(
                py,
                "datasus.sih",
                uf_list[0].clone(),
                yr_list[0],
                month,
                harmonize_ibge,
                assign_h3,
                enrich_csap,
                None,
                None,
            );
        }

        let mut all_batches = Vec::new();
        let mut combined_manifest: Option<FairManifest> = None;

        for uf in &uf_list {
            for &yr in &yr_list {
                let res = engine_borrow.fetch(
                    py,
                    "datasus.sih",
                    uf.clone(),
                    yr,
                    month,
                    harmonize_ibge,
                    assign_h3,
                    enrich_csap,
                    None,
                    None,
                )?;
                all_batches.push(res.batch);
                match (&mut combined_manifest, res.manifest) {
                    (Some(total), Some(next)) => total.absorb(next),
                    (total @ None, next) => *total = next,
                    (Some(_), None) => {}
                }
            }
        }

        let schema = all_batches[0].schema();
        let combined = py
            .detach(|| concat_batches(&schema, &all_batches))
            .map_err(|e| PyValueError::new_err(format!("Erro ao concatenar lotes SIH: {e}")))?;

        Ok(RecordBatchWrapper::new(combined, combined_manifest))
    }
}

/// Acessor semântico para Estatísticas Vitais (SIM e SINASC).
#[pyclass]
pub struct VitalStatisticsAccessor {
    pub(crate) engine: Py<Engine>,
}

#[pymethods]
impl VitalStatisticsAccessor {
    /// Ingestão e harmonização de SIM (Mortalidade) ou SINASC (Nascidos Vivos).
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (source="SIM", jurisdiction=None, year=2024, month=None, harmonize_ibge=true, assign_h3=None))]
    pub fn fetch(
        &self,
        py: Python<'_>,
        source: &str,
        jurisdiction: Option<String>,
        year: u16,
        month: Option<u8>,
        harmonize_ibge: bool,
        assign_h3: Option<u8>,
    ) -> PyResult<RecordBatchWrapper> {
        let engine_borrow = self.engine.borrow(py);
        let src_id = match source.to_uppercase().as_str() {
            "SIM" => "datasus.sim",
            "SINASC" => "datasus.sinasc",
            other => {
                return Err(PyValueError::new_err(format!(
                    "Fonte vital desconhecida '{other}'. Use 'SIM' ou 'SINASC'"
                )))
            }
        };

        engine_borrow.fetch(
            py,
            src_id,
            jurisdiction,
            year,
            month,
            harmonize_ibge,
            assign_h3,
            false,
            None,
            None,
        )
    }
}

/// Acessor semântico para Notificações de Agravos (SINAN).
#[pyclass]
pub struct NotificationsAccessor {
    pub(crate) engine: Py<Engine>,
}

#[pymethods]
impl NotificationsAccessor {
    /// Ingestão e harmonização de notificações epidemiológicas SINAN (ex: dengue, tuberculose).
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (disease="DENG", jurisdiction=None, year=2024, month=None, harmonize_ibge=true, assign_h3=None))]
    pub fn fetch(
        &self,
        py: Python<'_>,
        disease: &str,
        jurisdiction: Option<String>,
        year: u16,
        month: Option<u8>,
        harmonize_ibge: bool,
        assign_h3: Option<u8>,
    ) -> PyResult<RecordBatchWrapper> {
        let engine_borrow = self.engine.borrow(py);
        let mut filters = HashMap::new();
        filters.insert("disease".into(), disease.to_uppercase());

        engine_borrow.fetch(
            py,
            "datasus.sinan",
            jurisdiction,
            year,
            month,
            harmonize_ibge,
            assign_h3,
            false,
            Some(filters),
            None,
        )
    }
}

/// Acessor semântico para Reanálise Climática e Atmosférica Global (Copernicus ERA5).
#[pyclass]
pub struct GlobalClimateAccessor {
    pub(crate) engine: Py<Engine>,
}

#[pymethods]
impl GlobalClimateAccessor {
    /// Ingestão de reanálise horária e diária ERA5 com suporte a malhas planetárias.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (jurisdiction=None, year=2024, month=None, grid_type=None))]
    pub fn fetch_reanalysis(
        &self,
        py: Python<'_>,
        jurisdiction: Option<String>,
        year: u16,
        month: Option<u8>,
        grid_type: Option<String>,
    ) -> PyResult<RecordBatchWrapper> {
        let engine_borrow = self.engine.borrow(py);
        let mut filters = HashMap::new();
        if let Some(gt) = grid_type {
            filters.insert("grid_type".into(), gt);
        }

        engine_borrow.fetch(
            py,
            "global.copernicus_era5",
            jurisdiction,
            year,
            month,
            false,
            None,
            false,
            Some(filters),
            None,
        )
    }
}

/// Acessor semântico para Dados Demográficos e Censitários do IBGE.
#[pyclass]
pub struct DemographicsAccessor {
    pub(crate) engine: Py<Engine>,
}

#[pymethods]
impl DemographicsAccessor {
    /// Ingestão de pesquisas do IBGE: censo, pnad, pof, pense ou munic.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (source="censo", jurisdiction=None, year=2022, month=None, harmonize_ibge=true))]
    pub fn fetch(
        &self,
        py: Python<'_>,
        source: &str,
        jurisdiction: Option<String>,
        year: u16,
        month: Option<u8>,
        harmonize_ibge: bool,
    ) -> PyResult<RecordBatchWrapper> {
        let engine_borrow = self.engine.borrow(py);
        let src_id = match source.to_lowercase().as_str() {
            "censo" => "ibge.censo",
            "pnad" => "ibge.pnad",
            "pof" => "ibge.pof",
            "pense" => "ibge.pense",
            "munic" => "ibge.munic",
            other => {
                return Err(PyValueError::new_err(format!(
                    "Pesquisa IBGE desconhecida '{other}'. Opções: 'censo', 'pnad', 'pof', 'pense', 'munic'"
                )))
            }
        };

        engine_borrow.fetch(
            py,
            src_id,
            jurisdiction,
            year,
            month,
            harmonize_ibge,
            None,
            false,
            None,
            None,
        )
    }
}

/// Acessor semântico para Atenção Ambulatorial e Estabelecimentos (SIA-SUS e CNES).
#[pyclass]
pub struct AmbulatoryAccessor {
    pub(crate) engine: Py<Engine>,
}

#[pymethods]
impl AmbulatoryAccessor {
    /// Ingestão de SIA (Produção Ambulatorial) ou CNES (Cadastro de Estabelecimentos).
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (source="SIA", jurisdiction=None, year=2024, month=None, harmonize_ibge=true))]
    pub fn fetch(
        &self,
        py: Python<'_>,
        source: &str,
        jurisdiction: Option<String>,
        year: u16,
        month: Option<u8>,
        harmonize_ibge: bool,
    ) -> PyResult<RecordBatchWrapper> {
        let engine_borrow = self.engine.borrow(py);
        let src_id = match source.to_uppercase().as_str() {
            "SIA" | "SIASUS" => "datasus.siasus",
            "CNES" => "datasus.cnes",
            other => {
                return Err(PyValueError::new_err(format!(
                    "Fonte ambulatorial desconhecida '{other}'. Use 'SIA' ou 'CNES'"
                )))
            }
        };

        engine_borrow.fetch(
            py,
            src_id,
            jurisdiction,
            year,
            month,
            harmonize_ibge,
            None,
            false,
            None,
            None,
        )
    }
}

/// Acessor semântico para Determinantes Ambientais e Climáticos Nacionais.
#[pyclass]
pub struct EnvironmentalAccessor {
    pub(crate) engine: Py<Engine>,
}

#[pymethods]
impl EnvironmentalAccessor {
    /// Ingestão de dados de ambiente: inmet, bdqueimadas, prodes ou sisagua.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (source="inmet", jurisdiction=None, year=2024, month=None))]
    pub fn fetch(
        &self,
        py: Python<'_>,
        source: &str,
        jurisdiction: Option<String>,
        year: u16,
        month: Option<u8>,
    ) -> PyResult<RecordBatchWrapper> {
        let engine_borrow = self.engine.borrow(py);
        let src_id = match source.to_lowercase().as_str() {
            "inmet" => "environmental.inmet",
            "bdqueimadas" | "queimadas" => "environmental.bdqueimadas",
            "prodes" | "desmatamento" => "environmental.prodes",
            "sisagua" | "agua" => "environmental.sisagua",
            other => {
                return Err(PyValueError::new_err(format!(
                    "Fonte ambiental desconhecida '{other}'. Opções: 'inmet', 'bdqueimadas', 'prodes', 'sisagua'"
                )))
            }
        };

        engine_borrow.fetch(
            py,
            src_id,
            jurisdiction,
            year,
            month,
            false,
            None,
            false,
            None,
            None,
        )
    }
}

/// Acessor semântico para Vulnerabilidade Social e CadÚnico (MDS).
#[pyclass]
pub struct SocialAccessor {
    pub(crate) engine: Py<Engine>,
}

#[pymethods]
impl SocialAccessor {
    /// Ingestão de microdados do Cadastro Único para Programas Sociais (CadÚnico).
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (jurisdiction=None, year=2024, month=None, harmonize_ibge=true))]
    pub fn fetch(
        &self,
        py: Python<'_>,
        jurisdiction: Option<String>,
        year: u16,
        month: Option<u8>,
        harmonize_ibge: bool,
    ) -> PyResult<RecordBatchWrapper> {
        let engine_borrow = self.engine.borrow(py);
        engine_borrow.fetch(
            py,
            "mds.cadunico",
            jurisdiction,
            year,
            month,
            harmonize_ibge,
            None,
            false,
            None,
            None,
        )
    }
}

// ---------------------------------------------------------------------------
// Gestão de Cache Colunar Hive-Parquet (CacheManager)
// ---------------------------------------------------------------------------

/// Gerenciador de cache local particionado Hive-Parquet do BRHealth.
#[pyclass]
pub struct CacheManager {
    pub(crate) app_service: Arc<BRHealthApplicationService>,
}

#[pymethods]
impl CacheManager {
    /// Limpa o cache Hive-Parquet.
    ///
    /// Se `source_id` for informado (ex: "datasus.sih"), limpa apenas a partição daquela fonte.
    /// Caso contrário, remove todo o diretório de cache local.
    /// Retorna a quantidade de diretórios/arquivos removidos.
    #[pyo3(signature = (source_id=None))]
    pub fn clear(&self, source_id: Option<&str>) -> PyResult<usize> {
        self.app_service
            .clear_cache(source_id)
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    /// Arquivos Parquet de uma fonte no cache, só a cópia mais recente de cada consulta.
    ///
    /// Permite abrir o cache sem carregá-lo inteiro, por exemplo com `polars.scan_parquet` ou DuckDB.
    /// Cada item traz `path`, `uf`, `year`, `month`, `num_rows`, `created_at` e `filters`, um
    /// identificador curto dos filtros da consulta (ou `None`).
    pub fn files<'py>(
        &self,
        py: Python<'py>,
        source_id: &str,
    ) -> PyResult<Vec<Bound<'py, PyDict>>> {
        self.app_service
            .cached_files(source_id)
            .map_err(|e| PyValueError::new_err(e.to_string()))?
            .into_iter()
            .map(|(record, path)| {
                let item = PyDict::new(py);
                item.set_item("path", path.to_string_lossy().into_owned())?;
                item.set_item("uf", record.uf)?;
                item.set_item("year", record.year)?;
                item.set_item("month", record.month)?;
                item.set_item("num_rows", record.num_rows)?;
                item.set_item("created_at", record.created_at.to_rfc3339())?;
                item.set_item("filters", record.filter_hash)?;
                Ok(item)
            })
            .collect()
    }

    /// Limpa dados de snapshots mais antigos que uma quantidade de dias ou data ISO.
    ///
    /// Retorna a contagem de snapshots removidos.
    #[pyo3(signature = (days=None, cutoff_date=None))]
    pub fn clear_older_than(
        &self,
        days: Option<i64>,
        cutoff_date: Option<&str>,
    ) -> PyResult<usize> {
        let cutoff = if let Some(iso_str) = cutoff_date {
            chrono::DateTime::parse_from_rfc3339(iso_str)
                .map(|dt| dt.with_timezone(&chrono::Utc))
                .map_err(|e| PyValueError::new_err(format!("Data ISO 8601 inválida: {e}")))?
        } else if let Some(d) = days {
            chrono::Utc::now() - chrono::Duration::days(d)
        } else {
            return Err(PyValueError::new_err(
                "Informe 'days' (ex: 30) ou 'cutoff_date' em formato ISO (ex: '2025-01-01T00:00:00Z')",
            ));
        };

        self.app_service
            .clear_cache_older_than(cutoff)
            .map_err(|e| PyValueError::new_err(e.to_string()))
    }

    /// Retorna um dicionário com estatísticas do cache (tamanho em bytes, contagem de snapshots, caminho).
    #[pyo3(signature = (source_id=None))]
    pub fn status<'py>(
        &self,
        py: Python<'py>,
        source_id: Option<&str>,
    ) -> PyResult<Bound<'py, PyDict>> {
        let st = self
            .app_service
            .cache_status(source_id)
            .map_err(|e| PyValueError::new_err(e.to_string()))?;

        let dict = PyDict::new(py);
        dict.set_item("total_bytes", st.total_bytes)?;
        dict.set_item("snapshot_count", st.snapshot_count)?;
        dict.set_item("base_path", st.base_path)?;
        Ok(dict)
    }
}
