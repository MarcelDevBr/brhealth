// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Compara as medidas epidemiológicas com o R. Os valores vêm de `scripts/reference_measures.R`.

use brhealth_core::domain::analytics::measures::{
    Estimate, ProportionMethod, StudyDesign, proportion_ci, rate_ci, rate_ratio, standardized_rate,
    two_by_two,
};

const TOLERANCE: f64 = 1e-9;

fn numbers(field: &str) -> Vec<f64> {
    field
        .split(';')
        .map(|v| match v {
            "Inf" => f64::INFINITY,
            _ => v.parse().unwrap(),
        })
        .collect()
}

fn triple(e: Estimate) -> [f64; 3] {
    [e.estimate, e.ci_low, e.ci_high]
}

#[test]
fn matches_r() {
    let mut checked = 0;
    for line in include_str!("fixtures/referencia/measures_r.csv")
        .lines()
        .skip(1)
    {
        let parts: Vec<&str> = line.split(',').collect();
        let (v, expected) = (numbers(parts[1]), numbers(parts[2]));
        let (int, last) = (|i: usize| v[i] as u64, v[v.len() - 1]);
        let got: Vec<f64> = match parts[0] {
            "wilson" | "exact" => {
                let method = ProportionMethod::from_name(parts[0]).unwrap();
                triple(proportion_ci(int(0), int(1), last, method).unwrap())[1..].to_vec()
            }
            "rate" => triple(rate_ci(int(0), v[1], 1.0, last).unwrap())[1..].to_vec(),
            "rr_rate" => {
                let r = rate_ratio(int(0), v[1], int(2), v[3], last).unwrap();
                let or_inf = |x: Option<f64>| x.unwrap_or(f64::INFINITY);
                vec![or_inf(r.estimate), r.ci_low, or_inf(r.ci_high), r.p_value]
            }
            "table" => {
                let t = two_by_two(
                    (int(0), int(1)),
                    (int(2), int(3)),
                    StudyDesign::CrossSectional,
                    last,
                )
                .unwrap();
                [
                    t.risk_ratio,
                    t.odds_ratio,
                    t.risk_difference,
                    t.attributable_fraction_population,
                ]
                .into_iter()
                .flat_map(|e| triple(e.unwrap()))
                .collect()
            }
            "std" => {
                let events: Vec<u64> = (0..5).map(int).collect();
                let pops = [5000.0, 8000.0, 12000.0, 9000.0, 4000.0];
                let weights = [20.0, 25.0, 25.0, 20.0, 10.0];
                triple(standardized_rate(&events, &pops, &weights, 1e5, last).unwrap()).to_vec()
            }
            other => panic!("função desconhecida: {other}"),
        };
        assert_eq!(got.len(), expected.len(), "{line}");
        for (i, (g, e)) in got.iter().zip(&expected).enumerate() {
            // No R, a fração populacional vem de derivada numérica
            let tolerance = if parts[0] == "table" && i >= 9 {
                1e-7
            } else {
                TOLERANCE
            };
            let close = g == e || (g - e).abs() <= tolerance * e.abs().max(1e-6);
            assert!(close, "{line}\n  posição {i}: {g} no BRHealth, {e} no R");
        }
        checked += 1;
    }
    assert_eq!(checked, 109);
}

/// Exemplo publicado em Newcombe (1998), método 10: 56/70 e 48/80.
#[test]
fn matches_newcombe_published_example() {
    let t = two_by_two((56, 14), (48, 32), StudyDesign::Cohort, 0.95).unwrap();
    let rd = t.risk_difference.unwrap();
    assert!((rd.estimate - 0.2).abs() < 1e-12);
    assert!((rd.ci_low - 0.0524).abs() < 5e-5 && (rd.ci_high - 0.3339).abs() < 5e-5);
}
