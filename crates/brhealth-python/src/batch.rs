// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Wrapper colunar Apache Arrow Zero-Copy para interoperabilidade com Python
//! (PyCapsule, C Data Interface, DLPack, PyArrow, Polars e Pandas) e diagnóstico de qualidade.

use std::collections::BTreeMap;
use std::ffi::CString;

use arrow::array::{Array, ArrayData, StructArray};
use arrow::ffi::to_ffi;
use arrow::record_batch::RecordBatch;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyCapsule, PyDict, PyList};

use brhealth_core::domain::analytics::guardrails::{evaluate_guardrails, GuardrailInput};
use brhealth_core::domain::i18n::Locale;
use brhealth_core::FairManifest;

/// Wrapper colunar para RecordBatch com exportação Arrow Zero-Copy (PyCapsule / C Data Interface / DLPack).
#[pyclass]
#[derive(Clone)]
pub struct RecordBatchWrapper {
    pub(crate) batch: RecordBatch,
    pub(crate) manifest: Option<FairManifest>,
}

impl RecordBatchWrapper {
    /// Cria uma nova instância a partir de um RecordBatch.
    pub fn new(batch: RecordBatch, manifest: Option<FairManifest>) -> Self {
        Self { batch, manifest }
    }
}

#[pymethods]
impl RecordBatchWrapper {
    /// Quantidade de linhas contidas no lote colunar.
    #[getter]
    pub fn num_rows(&self) -> usize {
        self.batch.num_rows()
    }

    /// Quantidade de colunas contidas no lote colunar.
    #[getter]
    pub fn num_columns(&self) -> usize {
        self.batch.num_columns()
    }

    /// Dimensões do lote colunar (linhas, colunas).
    #[getter]
    pub fn shape(&self) -> (usize, usize) {
        (self.batch.num_rows(), self.batch.num_columns())
    }

    /// Nomes de todos os campos/colunas do lote.
    pub fn column_names(&self) -> Vec<String> {
        self.batch
            .schema()
            .fields()
            .iter()
            .map(|f| f.name().clone())
            .collect()
    }

    /// Lista de colunas do lote (propriedade compatível com Pandas/Polars).
    #[getter]
    pub fn columns(&self) -> Vec<String> {
        self.column_names()
    }

    /// Dicionário contendo o esquema de tipos Arrow {nome_coluna: tipo_string}.
    #[getter]
    pub fn schema<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let dict = PyDict::new_bound(py);
        for field in self.batch.schema().fields() {
            dict.set_item(field.name(), format!("{:?}", field.data_type()))?;
        }
        Ok(dict)
    }

    /// Retorna o manifesto FAIR W3C PROV-O formatado em JSON, se disponível.
    #[getter]
    pub fn manifest_json(&self) -> Option<String> {
        self.manifest.as_ref().and_then(|m| m.to_json().ok())
    }

    /// Suporte ao protocolo len() do Python: retorna o número de linhas contidas no lote.
    pub fn __len__(&self) -> usize {
        self.batch.num_rows()
    }

    /// Representação textual concisa do lote colunar.
    pub fn __repr__(&self) -> String {
        format!(
            "BRHealth.RecordBatch({} rows x {} columns, fields={:?})",
            self.batch.num_rows(),
            self.batch.num_columns(),
            self.column_names()
        )
    }

    /// Retorna um novo RecordBatchWrapper contendo as primeiras `n` linhas (padrão 5) com Zero-Copy.
    #[pyo3(signature = (n=None))]
    pub fn head(&self, n: Option<usize>) -> Self {
        let limit = n.unwrap_or(5).min(self.batch.num_rows());
        let sliced = self.batch.slice(0, limit);
        RecordBatchWrapper::new(sliced, self.manifest.clone())
    }

    /// Retorna um novo RecordBatchWrapper contendo as últimas `n` linhas (padrão 5) com Zero-Copy.
    #[pyo3(signature = (n=None))]
    pub fn tail(&self, n: Option<usize>) -> Self {
        let n = n.unwrap_or(5);
        let total = self.batch.num_rows();
        let offset = total.saturating_sub(n);
        let limit = total - offset;
        let sliced = self.batch.slice(offset, limit);
        RecordBatchWrapper::new(sliced, self.manifest.clone())
    }

    /// Renderização rica em HTML para exibição interativa e elegante no Jupyter Notebook e Google Colab.
    pub fn _repr_html_(&self) -> String {
        let schema = self.batch.schema();
        let mut fields_html = String::new();
        for field in schema.fields() {
            fields_html.push_str(&format!(
                "<tr><td style='text-align:left;font-weight:600;padding:4px 12px;border-bottom:1px solid #e0e0e0;'>{}</td><td style='text-align:left;color:#555;padding:4px 12px;border-bottom:1px solid #e0e0e0;'>{:?}</td><td style='text-align:center;color:#888;padding:4px 12px;border-bottom:1px solid #e0e0e0;'>{}</td></tr>",
                field.name(),
                field.data_type(),
                if field.is_nullable() { "sim" } else { "não" }
            ));
        }

        format!(
            "<div style='border:1px solid #0284c7;border-radius:8px;padding:12px;background:#f8fafc;font-family:system-ui,sans-serif;max-width:650px;'>\
            <div style='display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;'>\
            <span style='font-size:14px;font-weight:bold;color:#0369a1;'>BRHealth Colunar RecordBatch (Apache Arrow Zero-Copy)</span>\
            <span style='background:#0284c7;color:white;font-size:11px;padding:2px 8px;border-radius:12px;'>{} linhas &times; {} colunas</span>\
            </div>\
            <table style='width:100%;border-collapse:collapse;font-size:12px;'>\
            <thead><tr style='background:#e2e8f0;'><th style='text-align:left;padding:6px 12px;'>Coluna</th><th style='text-align:left;padding:6px 12px;'>Tipo Arrow</th><th style='text-align:center;padding:6px 12px;'>Anulável</th></tr></thead>\
            <tbody>{}</tbody>\
            </table>\
            </div>",
            self.batch.num_rows(),
            self.batch.num_columns(),
            fields_html
        )
    }

    /// Retorna os endereços de memória brutos (array_ptr, schema_ptr) para a C Data Interface.
    pub fn to_arrow_pointers(&self) -> PyResult<(usize, usize)> {
        let struct_array: StructArray = self.batch.clone().into();
        let data: ArrayData = struct_array.to_data();

        let (ffi_array, ffi_schema) = to_ffi(&data)
            .map_err(|e| PyValueError::new_err(format!("Falha na conversão FFI: {e}")))?;

        let boxed_array = Box::into_raw(Box::new(ffi_array));
        let boxed_schema = Box::into_raw(Box::new(ffi_schema));

        Ok((boxed_array as usize, boxed_schema as usize))
    }

    /// Protocolo Arrow PyCapsule: Retorna o schema do lote em um PyCapsule ('arrow_schema').
    pub fn __arrow_c_schema__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyCapsule>> {
        let struct_array: StructArray = self.batch.clone().into();
        let data: ArrayData = struct_array.to_data();
        let (_, ffi_schema) = to_ffi(&data)
            .map_err(|e| PyValueError::new_err(format!("Falha ao gerar schema FFI: {e}")))?;

        let name =
            CString::new("arrow_schema").map_err(|e| PyValueError::new_err(e.to_string()))?;
        PyCapsule::new_bound(py, ffi_schema, Some(name))
    }

    /// Protocolo Arrow PyCapsule: Retorna a tupla (schema, array) em PyCapsules para consumo Zero-Copy.
    #[allow(deprecated)]
    #[pyo3(signature = (_requested_schema=None))]
    pub fn __arrow_c_array__<'py>(
        &self,
        py: Python<'py>,
        _requested_schema: Option<PyObject>,
    ) -> PyResult<(Bound<'py, PyCapsule>, Bound<'py, PyCapsule>)> {
        let struct_array: StructArray = self.batch.clone().into();
        let data: ArrayData = struct_array.to_data();
        let (ffi_array, ffi_schema) = to_ffi(&data)
            .map_err(|e| PyValueError::new_err(format!("Falha ao gerar array FFI: {e}")))?;

        let schema_name =
            CString::new("arrow_schema").map_err(|e| PyValueError::new_err(e.to_string()))?;
        let array_name =
            CString::new("arrow_array").map_err(|e| PyValueError::new_err(e.to_string()))?;

        let schema_capsule = PyCapsule::new_bound(py, ffi_schema, Some(schema_name))?;
        let array_capsule = PyCapsule::new_bound(py, ffi_array, Some(array_name))?;

        Ok((schema_capsule, array_capsule))
    }

    /// Retorna o dispositivo DLPack (1 = kDLCPU, 0 = device_id).
    pub fn __dlpack_device__(&self) -> (i32, i32) {
        (1, 0)
    }

    /// Implementação do protocolo DLPack para interoperabilidade com PyTorch e tensores sem cópia.
    #[pyo3(signature = (stream=None, _max_version=None, _dl_device=None, _copy=None))]
    pub fn __dlpack__<'py>(
        slf: PyRef<'py, Self>,
        py: Python<'py>,
        stream: Option<PyObject>,
        _max_version: Option<PyObject>,
        _dl_device: Option<PyObject>,
        _copy: Option<PyObject>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let slf_py: Py<Self> = slf.into();
        if let Ok(pa) = py.import_bound("pyarrow") {
            let batch = pa.call_method1("record_batch", (slf_py.clone_ref(py),))?;
            let stream_arg = stream.as_ref().map(|s| s.clone_ref(py));
            if let Ok(res) = batch.call_method1("__dlpack__", (stream_arg,)) {
                return Ok(res);
            }
        }
        if let Ok(pl) = py.import_bound("polars") {
            let df = pl.call_method1("from_arrow", (slf_py.clone_ref(py),))?;
            if let Ok(res) = df.call_method1("__dlpack__", (stream,)) {
                return Ok(res);
            }
        }
        Err(PyValueError::new_err(
            "DLPack requer 'pyarrow' ou 'polars' instalado no ambiente Python",
        ))
    }

    /// Converte diretamente o RecordBatch para um objeto PyArrow RecordBatch via Arrow PyCapsule.
    pub fn to_pyarrow<'py>(slf: PyRef<'py, Self>, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let pyarrow = py.import_bound("pyarrow")?;
        pyarrow.call_method1("record_batch", (slf.into_py(py),))
    }

    /// Converte diretamente o RecordBatch para um DataFrame Polars via Arrow PyCapsule.
    pub fn to_polars<'py>(slf: PyRef<'py, Self>, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let polars = py.import_bound("polars")?;
        polars.call_method1("from_arrow", (slf.into_py(py),))
    }

    /// Converte o RecordBatch para um DataFrame do Pandas.
    pub fn to_pandas<'py>(slf: PyRef<'py, Self>, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let slf_py: Py<Self> = slf.into();
        if let Ok(pa) = py.import_bound("pyarrow") {
            let batch = pa.call_method1("record_batch", (slf_py.clone_ref(py),))?;
            if let Ok(df) = batch.call_method0("to_pandas") {
                return Ok(df);
            }
        }
        if let Ok(pl) = py.import_bound("polars") {
            let df = pl.call_method1("from_arrow", (slf_py.clone_ref(py),))?;
            if let Ok(pandas_df) = df.call_method0("to_pandas") {
                return Ok(pandas_df);
            }
        }
        Err(PyValueError::new_err(
            "to_pandas() requer 'pyarrow' ou 'polars' e 'pandas' instalados no ambiente Python",
        ))
    }

    /// Converte o RecordBatch para um dicionário Python {coluna: lista_valores}.
    pub fn to_dict<'py>(slf: PyRef<'py, Self>, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let slf_py: Py<Self> = slf.into();
        if let Ok(pa) = py.import_bound("pyarrow") {
            let batch = pa.call_method1("record_batch", (slf_py.clone_ref(py),))?;
            if let Ok(dict) = batch.call_method0("to_pydict") {
                return Ok(dict);
            }
        }
        if let Ok(pl) = py.import_bound("polars") {
            let df = pl.call_method1("from_arrow", (slf_py.clone_ref(py),))?;
            if let Ok(dict) = df.call_method0("to_dict") {
                return Ok(dict);
            }
        }
        Err(PyValueError::new_err(
            "to_dict() requer 'pyarrow' ou 'polars' instalado no ambiente Python",
        ))
    }

    /// Alias para `to_dict()`, compatível com o método padrão do PyArrow RecordBatch.
    pub fn to_pydict<'py>(slf: PyRef<'py, Self>, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Self::to_dict(slf, py)
    }

    /// Suporte ao operador colchetes (`batch["coluna"]` ou `batch[0]`): delega para PyArrow ou Polars com Zero-Copy.
    pub fn __getitem__<'py>(
        slf: PyRef<'py, Self>,
        py: Python<'py>,
        key: Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let slf_py: Py<Self> = slf.into();
        if let Ok(pa) = py.import_bound("pyarrow") {
            let batch = pa.call_method1("record_batch", (slf_py.clone_ref(py),))?;
            return batch.call_method1("__getitem__", (key,));
        }
        if let Ok(pl) = py.import_bound("polars") {
            let df = pl.call_method1("from_arrow", (slf_py.clone_ref(py),))?;
            return df.call_method1("__getitem__", (key,));
        }
        Err(PyValueError::new_err(
            "Indexação via __getitem__ requer 'pyarrow' ou 'polars' instalado no ambiente Python",
        ))
    }

    /// Exporta o manifesto FAIR W3C PROV-O em formato JSON-LD para o caminho de arquivo fornecido.
    pub fn export_fair_manifest(&self, path: &str) -> PyResult<()> {
        if let Some(ref manifest) = self.manifest {
            let json = manifest
                .to_json()
                .map_err(|e| PyValueError::new_err(format!("Erro ao gerar JSON FAIR: {e}")))?;
            std::fs::write(path, json)
                .map_err(|e| PyValueError::new_err(format!("Erro ao gravar arquivo FAIR: {e}")))?;
            Ok(())
        } else {
            Err(PyValueError::new_err(
                "Nenhum manifesto FAIR disponível neste lote",
            ))
        }
    }

    /// Calcula a contagem e o percentual de valores ausentes (nulos) para cada coluna do lote.
    ///
    /// Retorna um dicionário `{coluna: {"null_count": int, "null_pct": float}}`.
    pub fn missing_values<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let total_rows = self.batch.num_rows();
        let result = PyDict::new_bound(py);

        for (idx, field) in self.batch.schema().fields().iter().enumerate() {
            let null_count = self.batch.column(idx).null_count();
            let null_pct = if total_rows == 0 {
                0.0
            } else {
                (null_count as f64 / total_rows as f64) * 100.0
            };

            let col_dict = PyDict::new_bound(py);
            col_dict.set_item("null_count", null_count)?;
            col_dict.set_item("null_pct", null_pct)?;
            result.set_item(field.name(), col_dict)?;
        }

        Ok(result)
    }

    /// Executa o Piloto Automático Bioestatístico sobre o lote e retorna alertas trilíngues.
    ///
    /// Avalia tamanho amostral e taxa de nulidade por coluna via `evaluate_guardrails`.
    #[pyo3(signature = (lang="pt"))]
    pub fn quality_report<'py>(&self, py: Python<'py>, lang: &str) -> PyResult<Bound<'py, PyDict>> {
        let locale = Locale::from_code(lang);
        let total_rows = self.batch.num_rows();
        let mut null_rates = BTreeMap::new();

        for (idx, field) in self.batch.schema().fields().iter().enumerate() {
            let rate = if total_rows == 0 {
                0.0
            } else {
                self.batch.column(idx).null_count() as f64 / total_rows as f64
            };
            null_rates.insert(field.name().clone(), rate);
        }

        let report = evaluate_guardrails(&GuardrailInput {
            total_rows: total_rows as u64,
            null_rates,
            ..Default::default()
        });

        let null_rates_dict = PyDict::new_bound(py);
        for (col, rate) in &report.null_rates {
            null_rates_dict.set_item(col, *rate)?;
        }

        let warnings_list = PyList::empty_bound(py);
        for alert in &report.warnings {
            let w_dict = PyDict::new_bound(py);
            w_dict.set_item("code", format!("{:?}", alert.code))?;
            w_dict.set_item("severity", format!("{:?}", alert.severity))?;
            w_dict.set_item("title", alert.title(locale))?;
            w_dict.set_item("explanation", alert.plain_explanation(locale))?;
            w_dict.set_item("recommendation", alert.recommendation(locale))?;
            w_dict.set_item("metric_value", alert.metric_value)?;
            w_dict.set_item("threshold", alert.threshold)?;
            w_dict.set_item("context", alert.context.as_deref())?;
            warnings_list.append(w_dict)?;
        }

        let dict = PyDict::new_bound(py);
        dict.set_item("total_rows", report.total_rows)?;
        dict.set_item("locale", locale.code())?;
        dict.set_item("has_warnings", report.has_warnings())?;
        dict.set_item("has_critical_alerts", report.has_critical_alerts())?;
        dict.set_item("null_rates", null_rates_dict)?;
        dict.set_item("warnings", warnings_list)?;
        Ok(dict)
    }
}
