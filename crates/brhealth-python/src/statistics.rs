// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Medidas epidemiológicas rastreáveis e catálogo de fórmulas.

use brhealth_core::domain::analytics::calculation::{
    calculate, formula as core_formula, formulas as core_formulas,
};
use brhealth_core::domain::analytics::epidemiology::date_to_epi_week;
use brhealth_core::domain::ports::outbound::PortError;
use chrono::NaiveDate;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use serde_json::{json, Value};

fn to_error(error: PortError) -> PyErr {
    PyValueError::new_err(error.to_string())
}

fn to_python<'py>(py: Python<'py>, value: &Value) -> PyResult<Bound<'py, PyAny>> {
    Ok(match value {
        Value::Null => py.None().into_bound(py),
        Value::Bool(v) => v.into_pyobject(py)?.to_owned().into_any(),
        Value::String(v) => v.into_pyobject(py)?.into_any(),
        Value::Number(v) => match (v.as_u64(), v.as_i64()) {
            (Some(n), _) => n.into_pyobject(py)?.into_any(),
            (_, Some(n)) => n.into_pyobject(py)?.into_any(),
            _ => v.as_f64().into_pyobject(py)?.into_any(),
        },
        Value::Array(items) => {
            let list = PyList::empty(py);
            for item in items {
                list.append(to_python(py, item)?)?;
            }
            list.into_any()
        }
        Value::Object(fields) => {
            let dict = PyDict::new(py);
            for (key, item) in fields {
                dict.set_item(key, to_python(py, item)?)?;
            }
            dict.into_any()
        }
    })
}

fn run<'py>(py: Python<'py>, name: &str, inputs: Value) -> PyResult<Bound<'py, PyAny>> {
    to_python(py, &calculate(name, &inputs).map_err(to_error)?)
}

/// Proporção com intervalo de confiança. `method`: "wilson" ou "exact".
#[pyfunction]
#[pyo3(signature = (events, total, confidence=0.95, method="wilson"))]
pub fn proportion_ci<'py>(
    py: Python<'py>,
    events: u64,
    total: u64,
    confidence: f64,
    method: &str,
) -> PyResult<Bound<'py, PyAny>> {
    let inputs =
        json!({"events": events, "total": total, "confidence": confidence, "method": method});
    run(py, "proportion", inputs)
}

/// Taxa por população ou pessoas-tempo, com intervalo exato de Poisson.
#[pyfunction]
#[pyo3(signature = (events, person_time, multiplier=100_000.0, confidence=0.95))]
pub fn rate_ci(
    py: Python<'_>,
    events: u64,
    person_time: f64,
    multiplier: f64,
    confidence: f64,
) -> PyResult<Bound<'_, PyAny>> {
    let inputs = json!({"events": events, "person_time": person_time, "multiplier": multiplier, "confidence": confidence});
    run(py, "rate", inputs)
}

/// Razão entre a taxa de um grupo e a do grupo de referência.
#[pyfunction]
#[pyo3(signature = (events, person_time, reference_events, reference_person_time, confidence=0.95))]
pub fn rate_ratio(
    py: Python<'_>,
    events: u64,
    person_time: f64,
    reference_events: u64,
    reference_person_time: f64,
    confidence: f64,
) -> PyResult<Bound<'_, PyAny>> {
    let inputs = json!({"events": events, "person_time": person_time, "reference_events": reference_events, "reference_person_time": reference_person_time, "confidence": confidence});
    run(py, "rate_ratio", inputs)
}

/// Risco relativo, odds ratio, diferença de riscos e frações atribuíveis de uma tabela 2×2.
///
/// `design`: "cohort", "cross_sectional" ou "case_control".
#[pyfunction]
#[pyo3(signature = (a, b, c, d, design, confidence=0.95))]
pub fn two_by_two<'py>(
    py: Python<'py>,
    a: u64,
    b: u64,
    c: u64,
    d: u64,
    design: &str,
    confidence: f64,
) -> PyResult<Bound<'py, PyAny>> {
    let inputs =
        json!({"a": a, "b": b, "c": c, "d": d, "design": design, "confidence": confidence});
    run(py, "two_by_two", inputs)
}

/// Taxa padronizada por idade com intervalo de confiança. Sem `standard`, usa a população da OMS.
#[pyfunction]
#[pyo3(signature = (events, populations, standard=None, multiplier=100_000.0, confidence=0.95))]
pub fn standardized_rate(
    py: Python<'_>,
    events: Vec<u64>,
    populations: Vec<f64>,
    standard: Option<Vec<f64>>,
    multiplier: f64,
    confidence: f64,
) -> PyResult<Bound<'_, PyAny>> {
    let inputs = json!({"events": events, "populations": populations, "standard": standard, "multiplier": multiplier, "confidence": confidence});
    run(py, "standardized_rate", inputs)
}

/// Razão de mortalidade padronizada (observados sobre esperados), com intervalo de 95%.
#[pyfunction]
pub fn smr(py: Python<'_>, observed: u64, expected: f64) -> PyResult<Bound<'_, PyAny>> {
    run(
        py,
        "smr",
        json!({"observed": observed, "expected": expected}),
    )
}

/// Excesso de mortalidade e P-score diante dos períodos de comparação.
#[pyfunction]
pub fn excess_mortality(
    py: Python<'_>,
    observed: u64,
    baseline: Vec<u64>,
) -> PyResult<Bound<'_, PyAny>> {
    run(
        py,
        "excess_mortality",
        json!({"observed": observed, "baseline": baseline}),
    )
}

/// I de Moran global. `neighbors[i]` lista as posições das áreas vizinhas de `i`, a partir de 0.
#[pyfunction]
pub fn morans_i(
    py: Python<'_>,
    values: Vec<f64>,
    neighbors: Vec<Vec<usize>>,
) -> PyResult<Bound<'_, PyAny>> {
    run(
        py,
        "morans_i",
        json!({"values": values, "neighbors": neighbors}),
    )
}

/// Taxas suavizadas pelo método bayesiano empírico global.
#[pyfunction]
#[pyo3(signature = (events, populations, multiplier=100_000.0))]
pub fn empirical_bayes_rates(
    py: Python<'_>,
    events: Vec<u64>,
    populations: Vec<u64>,
    multiplier: f64,
) -> PyResult<Bound<'_, PyAny>> {
    let inputs = json!({"events": events, "populations": populations, "multiplier": multiplier});
    run(py, "empirical_bayes", inputs)
}

/// Semana epidemiológica de uma data: (ano, semana).
#[pyfunction]
pub fn epi_week(date: NaiveDate) -> (i32, u8) {
    let week = date_to_epi_week(date);
    (week.year, week.week)
}

/// Fórmula de um indicador: LaTeX, termos, suposições, quando não usar e referências.
#[pyfunction]
pub fn formula<'py>(py: Python<'py>, id: &str) -> PyResult<Bound<'py, PyAny>> {
    let formula = core_formula(id).map_err(to_error)?;
    let value = serde_json::to_value(formula).map_err(|e| PyValueError::new_err(e.to_string()))?;
    to_python(py, &value)
}

/// Identificadores e nomes das fórmulas disponíveis.
#[pyfunction]
pub fn formulas(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    let dict = PyDict::new(py);
    for formula in core_formulas().map_err(to_error)? {
        dict.set_item(&formula.id, &formula.name)?;
    }
    Ok(dict)
}
