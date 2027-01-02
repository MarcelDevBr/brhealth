// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Cálculos rastreáveis
//!
//! Ponto único de entrada dos cálculos para Python e R. Cada resultado traz em `trace` a fórmula,
//! as referências, os valores de entrada e a versão do BRHealth, para que outra pessoa possa
//! refazer a conta. O catálogo de fórmulas fica em `formulas.yaml`.

use std::sync::LazyLock;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::domain::analytics::epidemiology::{compute_excess_mortality, compute_smr};
use crate::domain::analytics::measures::{
    ProportionMethod, StudyDesign, proportion_ci, rate_ci, rate_ratio, standardized_rate,
    two_by_two,
};
use crate::domain::analytics::mortality::WHO_STANDARD_POPULATION_WEIGHTS;
use crate::domain::ports::outbound::PortError;
use crate::domain::spatial::autocorrelation::{compute_global_morans_i, empirical_bayes_smooth};

/// Fórmula de um indicador, com o que é preciso para usar e citar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Formula {
    /// Identificador.
    pub id: String,
    /// Nome em português.
    pub name: String,
    /// Equação em LaTeX.
    pub latex: String,
    /// Significado de cada termo.
    pub terms: std::collections::BTreeMap<String, String>,
    /// O que precisa valer para o resultado fazer sentido.
    pub assumptions: Vec<String>,
    /// Quando não usar.
    pub avoid_when: String,
    /// Referências originais.
    pub references: Vec<String>,
    /// Com o que o resultado foi conferido.
    pub verified_with: String,
}

static FORMULAS: LazyLock<Result<Vec<Formula>, String>> = LazyLock::new(|| {
    serde_yaml::from_str(include_str!("formulas.yaml")).map_err(|e| e.to_string())
});

/// Lista as fórmulas do catálogo.
///
/// # Erros
///
/// [`PortError::ValidationError`] se o catálogo embutido estiver malformado.
pub fn formulas() -> Result<&'static [Formula], PortError> {
    FORMULAS
        .as_deref()
        .map_err(|e| PortError::ValidationError(format!("catálogo de fórmulas inválido: {e}")))
}

/// Procura uma fórmula pelo identificador.
///
/// # Erros
///
/// [`PortError::ValidationError`] se ela não existir; a mensagem lista as disponíveis.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::analytics::calculation::formula;
///
/// assert!(formula("rate")?.references[0].contains("Garwood"));
/// # Ok::<(), brhealth_core::domain::ports::outbound::PortError>(())
/// ```
pub fn formula(id: &str) -> Result<&'static Formula, PortError> {
    let all = formulas()?;
    all.iter().find(|f| f.id == id).ok_or_else(|| {
        let ids: Vec<_> = all.iter().map(|f| f.id.as_str()).collect();
        PortError::ValidationError(format!(
            "fórmula '{id}' não existe. Disponíveis: {}",
            ids.join(", ")
        ))
    })
}

fn default_confidence() -> f64 {
    0.95
}

fn default_multiplier() -> f64 {
    100_000.0
}

fn default_method() -> String {
    "wilson".into()
}

/// Contagem, aceita também como número decimal sem fração, que é como o R a envia.
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "f64")]
struct Count(u64);

impl TryFrom<f64> for Count {
    type Error = String;

    fn try_from(value: f64) -> Result<Self, String> {
        // 2^53: acima disso o f64 não representa todo inteiro
        if value >= 0.0 && value.fract() == 0.0 && value <= 9_007_199_254_740_992.0 {
            Ok(Self(value as u64))
        } else {
            Err(format!(
                "contagem deve ser um inteiro maior ou igual a zero; recebido: {value}"
            ))
        }
    }
}

fn counts(values: &[Count]) -> Vec<u64> {
    values.iter().map(|c| c.0).collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProportionInput {
    events: Count,
    total: Count,
    #[serde(default = "default_confidence")]
    confidence: f64,
    #[serde(default = "default_method")]
    method: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RateInput {
    events: Count,
    person_time: f64,
    #[serde(default = "default_multiplier")]
    multiplier: f64,
    #[serde(default = "default_confidence")]
    confidence: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RateRatioInput {
    events: Count,
    person_time: f64,
    reference_events: Count,
    reference_person_time: f64,
    #[serde(default = "default_confidence")]
    confidence: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TwoByTwoInput {
    a: Count,
    b: Count,
    c: Count,
    d: Count,
    design: String,
    #[serde(default = "default_confidence")]
    confidence: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StandardizedInput {
    events: Vec<Count>,
    populations: Vec<f64>,
    standard: Option<Vec<f64>>,
    #[serde(default = "default_multiplier")]
    multiplier: f64,
    #[serde(default = "default_confidence")]
    confidence: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SmrInput {
    observed: Count,
    expected: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExcessInput {
    observed: Count,
    baseline: Vec<Count>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MoranInput {
    values: Vec<f64>,
    neighbors: Vec<Vec<usize>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BayesInput {
    events: Vec<Count>,
    populations: Vec<Count>,
    #[serde(default = "default_multiplier")]
    multiplier: f64,
}

fn read<T: DeserializeOwned>(inputs: &Value) -> Result<T, PortError> {
    T::deserialize(inputs)
        .map_err(|e| PortError::ValidationError(format!("dados de entrada inválidos: {e}")))
}

/// Junta o resultado e o rastro da conta.
fn traced(
    formula_id: &str,
    inputs: &Value,
    defaults: Value,
    result: impl Serialize,
) -> Result<Value, PortError> {
    let formula = formula(formula_id)?;
    let failed = |e: serde_json::Error| PortError::ValidationError(e.to_string());
    let mut output = match serde_json::to_value(result).map_err(failed)? {
        Value::Object(fields) => fields,
        other => Map::from_iter([("values".to_string(), other)]),
    };
    // Os padrões usados aparecem junto do que foi informado
    let mut all_inputs = match defaults {
        Value::Object(fields) => fields,
        _ => Map::new(),
    };
    if let Value::Object(given) = inputs {
        all_inputs.extend(
            given
                .iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| (k.clone(), v.clone())),
        );
    }
    output.insert(
        "trace".into(),
        json!({
            "formula": formula.id,
            "references": formula.references,
            "verified_with": formula.verified_with,
            "inputs": all_inputs,
            "brhealth_version": env!("CARGO_PKG_VERSION"),
        }),
    );
    Ok(Value::Object(output))
}

/// Executa um cálculo pelo nome, com as entradas em JSON.
///
/// Nomes: `proportion`, `rate`, `rate_ratio`, `two_by_two`, `standardized_rate`, `smr`,
/// `excess_mortality`, `morans_i` e `empirical_bayes`.
///
/// # Erros
///
/// [`PortError::ValidationError`] se o nome não existir, se faltar ou sobrar um campo ou se o
/// cálculo não for válido para os valores.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::analytics::calculation::calculate;
/// use serde_json::json;
///
/// let rate = calculate("rate", &json!({"events": 50, "person_time": 100_000}))?;
/// assert_eq!(rate["estimate"], 50.0);
/// assert_eq!(rate["trace"]["inputs"]["confidence"], 0.95);
/// # Ok::<(), brhealth_core::domain::ports::outbound::PortError>(())
/// ```
pub fn calculate(name: &str, inputs: &Value) -> Result<Value, PortError> {
    match name {
        "proportion" => {
            let i: ProportionInput = read(inputs)?;
            let method = ProportionMethod::from_name(&i.method)?;
            let id = match method {
                ProportionMethod::Wilson => "proportion_wilson",
                ProportionMethod::Exact => "proportion_exact",
            };
            let result = proportion_ci(i.events.0, i.total.0, i.confidence, method)?;
            let defaults = json!({"confidence": i.confidence, "method": i.method});
            traced(id, inputs, defaults, result)
        }
        "rate" => {
            let i: RateInput = read(inputs)?;
            let result = rate_ci(i.events.0, i.person_time, i.multiplier, i.confidence)?;
            let defaults = json!({"confidence": i.confidence, "multiplier": i.multiplier});
            traced("rate", inputs, defaults, result)
        }
        "rate_ratio" => {
            let i: RateRatioInput = read(inputs)?;
            let result = rate_ratio(
                i.events.0,
                i.person_time,
                i.reference_events.0,
                i.reference_person_time,
                i.confidence,
            )?;
            traced(
                "rate_ratio",
                inputs,
                json!({"confidence": i.confidence}),
                result,
            )
        }
        "two_by_two" => {
            let i: TwoByTwoInput = read(inputs)?;
            let design = StudyDesign::from_name(&i.design)?;
            let result = two_by_two((i.a.0, i.b.0), (i.c.0, i.d.0), design, i.confidence)?;
            traced(
                "two_by_two",
                inputs,
                json!({"confidence": i.confidence}),
                result,
            )
        }
        "standardized_rate" => {
            let i: StandardizedInput = read(inputs)?;
            let mut defaults = json!({"confidence": i.confidence, "multiplier": i.multiplier});
            let standard = i.standard.unwrap_or_else(|| {
                defaults["standard"] = json!("OMS 2000-2025, 18 faixas de 0-4 a 85+");
                WHO_STANDARD_POPULATION_WEIGHTS.to_vec()
            });
            let events = counts(&i.events);
            let result = standardized_rate(
                &events,
                &i.populations,
                &standard,
                i.multiplier,
                i.confidence,
            )?;
            traced("standardized_rate", inputs, defaults, result)
        }
        "smr" => {
            let i: SmrInput = read(inputs)?;
            let result = compute_smr(i.observed.0, i.expected)?;
            traced("smr", inputs, json!({"confidence": 0.95}), result)
        }
        "excess_mortality" => {
            let i: ExcessInput = read(inputs)?;
            let result = compute_excess_mortality(i.observed.0, &counts(&i.baseline))?;
            traced("excess_mortality", inputs, Value::Null, result)
        }
        "morans_i" => {
            let i: MoranInput = read(inputs)?;
            let result = compute_global_morans_i(&i.values, &i.neighbors)?;
            traced("morans_i", inputs, Value::Null, result)
        }
        "empirical_bayes" => {
            let i: BayesInput = read(inputs)?;
            let (events, populations) = (counts(&i.events), counts(&i.populations));
            let result = empirical_bayes_smooth(&events, &populations, i.multiplier)?;
            traced(
                "empirical_bayes",
                inputs,
                json!({"multiplier": i.multiplier}),
                result,
            )
        }
        _ => Err(PortError::ValidationError(format!(
            "cálculo '{name}' não existe"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_formula_is_complete() {
        let all = formulas().unwrap();
        let mut ids = std::collections::HashSet::new();
        for f in all {
            assert!(ids.insert(&f.id), "{} repetida", f.id);
            assert!(!f.latex.is_empty() && !f.terms.is_empty(), "{}", f.id);
            assert!(
                !f.assumptions.is_empty() && !f.avoid_when.is_empty(),
                "{}",
                f.id
            );
            assert!(
                !f.references.is_empty() && !f.verified_with.is_empty(),
                "{}",
                f.id
            );
        }
    }

    #[test]
    fn every_calculation_is_traced() {
        let cases = [
            ("proportion", json!({"events": 5, "total": 50})),
            (
                "proportion",
                json!({"events": 5, "total": 50, "method": "exact"}),
            ),
            ("rate", json!({"events": 5.0, "person_time": 1e5})),
            (
                "rate_ratio",
                json!({"events": 5, "person_time": 10, "reference_events": 2, "reference_person_time": 10}),
            ),
            (
                "two_by_two",
                json!({"a": 5, "b": 5, "c": 2, "d": 8, "design": "cohort"}),
            ),
            (
                "standardized_rate",
                json!({"events": vec![1; 18], "populations": vec![1000; 18]}),
            ),
            ("smr", json!({"observed": 12, "expected": 10.0})),
            (
                "excess_mortality",
                json!({"observed": 12, "baseline": [9, 10]}),
            ),
            (
                "morans_i",
                json!({"values": [1, 2, 3, 5], "neighbors": [[1], [0, 2], [1, 3], [2]]}),
            ),
            (
                "empirical_bayes",
                json!({"events": [1, 2], "populations": [100, 200]}),
            ),
        ];
        for (name, inputs) in cases {
            let result = calculate(name, &inputs).unwrap();
            let trace = &result["trace"];
            assert!(trace["references"][0].is_string(), "{name}");
            for (key, value) in inputs.as_object().unwrap() {
                assert_eq!(&trace["inputs"][key], value, "{name}");
            }
        }
    }

    #[test]
    fn standard_population_matches_existing_function() {
        let deaths: Vec<u64> = (1..=18).collect();
        let result = calculate(
            "standardized_rate",
            &json!({"events": deaths, "populations": vec![5000; 18]}),
        )
        .unwrap();
        let expected =
            crate::domain::analytics::mortality::compute_age_standardized_mortality_rate(
                &deaths,
                &[5000; 18],
            )
            .unwrap();
        assert!((result["estimate"].as_f64().unwrap() - expected).abs() < 1e-9);
    }

    #[test]
    fn rejects_bad_requests() {
        assert!(calculate("anova", &json!({})).is_err());
        assert!(formula("anova").is_err());
        assert!(calculate("rate", &json!({"events": 1.5, "person_time": 10})).is_err());
        assert!(calculate("rate", &json!({"events": -1, "person_time": 10})).is_err());
        assert!(
            calculate(
                "rate",
                &json!({"events": 1, "person_time": 10, "conf": 0.9})
            )
            .is_err()
        );
        assert!(calculate("two_by_two", &json!({"a": 1, "b": 1, "c": 1, "d": 1})).is_err());
    }
}
