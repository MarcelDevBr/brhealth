// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Medidas de frequência e de associação, com intervalo de confiança
//!
//! Com $\alpha = 1 - \text{confiança}$, $z = \Phi^{-1}(1 - \alpha/2)$ e quantis das distribuições
//! Beta ($B$), Gama ($G$) e qui-quadrado ($\chi^2$):
//!
//! ## 1. Proporção (prevalência, letalidade, incidência acumulada)
//!
//! Wilson (1927), com $\hat p = x/n$:
//!
//! $$\frac{\hat p + \frac{z^2}{2n} \pm z\sqrt{\frac{\hat p(1-\hat p)}{n} + \frac{z^2}{4n^2}}}{1 + \frac{z^2}{n}}$$
//!
//! Clopper e Pearson (1934), exato:
//!
//! $$\left[B_{\alpha/2}(x,\, n-x+1),\; B_{1-\alpha/2}(x+1,\, n-x)\right]$$
//!
//! ## 2. Taxa (Garwood, 1936)
//!
//! Para $x$ eventos em $T$ pessoas-tempo:
//!
//! $$\left[\frac{G_{\alpha/2}(x, 1)}{T},\; \frac{G_{1-\alpha/2}(x+1, 1)}{T}\right]$$
//!
//! ## 3. Razão de taxas (condicional ao total de eventos)
//!
//! Dado $x_1 + x_0$, $x_1$ é binomial com $\pi = \frac{\theta T_1}{\theta T_1 + T_0}$. Os limites de
//! $\pi$ são os de Clopper e Pearson, e $\theta = \frac{\pi}{1-\pi}\cdot\frac{T_0}{T_1}$.
//!
//! ## 4. Tabela 2×2
//!
//! Com $a, b$ (expostos com e sem o desfecho), $c, d$ (não expostos), $n_1 = a+b$, $n_0 = c+d$:
//!
//! $$RR = \frac{a/n_1}{c/n_0}, \quad EP(\ln RR) = \sqrt{\tfrac1a - \tfrac1{n_1} + \tfrac1c - \tfrac1{n_0}}$$
//! $$OR = \frac{ad}{bc}, \quad EP(\ln OR) = \sqrt{\tfrac1a + \tfrac1b + \tfrac1c + \tfrac1d}$$
//! $$FA_e = 1 - \frac{1}{RR}, \quad FA_p = 1 - \frac{c/n_0}{(a+c)/n}$$
//!
//! A diferença de riscos usa o método híbrido de Newcombe (1998), a partir dos limites de Wilson.
//!
//! ## 5. Taxa padronizada direta (Fay e Feuer, 1997)
//!
//! Com $w_i = \frac{s_i}{n_i \sum_j s_j}$, $r = \sum w_i x_i$, $v = \sum w_i^2 x_i$ e $w_m = \max w_i$:
//!
//! $$\left[\frac{v}{2r}\chi^2_{\alpha/2;\,2r^2/v},\;
//!   \frac{v + w_m^2}{2(r + w_m)}\chi^2_{1-\alpha/2;\,2(r+w_m)^2/(v+w_m^2)}\right]$$

use serde::{Deserialize, Serialize};
use statrs::distribution::{ContinuousCDF, Normal};
use statrs::function::beta::beta_reg;
use statrs::function::gamma::{gamma_lr, gamma_ur};

use crate::domain::ports::outbound::PortError;

/// Estimativa com os limites do intervalo de confiança.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Estimate {
    /// Valor estimado.
    pub estimate: f64,
    /// Limite inferior.
    pub ci_low: f64,
    /// Limite superior.
    pub ci_high: f64,
}

/// Método do intervalo de confiança de uma proporção.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProportionMethod {
    /// Wilson (1927): cobertura média próxima da nominal.
    Wilson,
    /// Clopper e Pearson (1934): exato e conservador.
    Exact,
}

impl ProportionMethod {
    /// Lê o método pelo nome: `wilson` ou `exact`.
    ///
    /// # Erros
    ///
    /// [`PortError::ValidationError`] se o nome não existir.
    pub fn from_name(name: &str) -> Result<Self, PortError> {
        match name {
            "wilson" => Ok(Self::Wilson),
            "exact" => Ok(Self::Exact),
            _ => Err(invalid(format!(
                "método '{name}' desconhecido: use 'wilson' ou 'exact'"
            ))),
        }
    }
}

/// Desenho do estudo, que define quais medidas de uma tabela 2×2 são válidas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudyDesign {
    /// Coorte: risco, mas a fração populacional depende da proporção de expostos no estudo.
    Cohort,
    /// Transversal: as razões são de prevalência.
    CrossSectional,
    /// Caso-controle: só a odds ratio é estimável.
    CaseControl,
}

impl StudyDesign {
    /// Lê o desenho pelo nome: `cohort`, `cross_sectional` ou `case_control`.
    ///
    /// # Erros
    ///
    /// [`PortError::ValidationError`] se o nome não existir.
    pub fn from_name(name: &str) -> Result<Self, PortError> {
        match name {
            "cohort" => Ok(Self::Cohort),
            "cross_sectional" => Ok(Self::CrossSectional),
            "case_control" => Ok(Self::CaseControl),
            _ => Err(invalid(format!(
                "desenho '{name}' desconhecido: use 'cohort', 'cross_sectional' ou 'case_control'"
            ))),
        }
    }
}

/// Razão entre duas taxas.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RateRatio {
    /// Razão; `None` quando o grupo de referência não tem eventos.
    pub estimate: Option<f64>,
    /// Limite inferior.
    pub ci_low: f64,
    /// Limite superior; `None` quando é infinito.
    pub ci_high: Option<f64>,
    /// Valor-p bilateral exato (o dobro da menor cauda), coerente com o intervalo.
    pub p_value: f64,
}

/// Medidas de associação de uma tabela 2×2.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TwoByTwo {
    /// Desenho informado.
    pub design: StudyDesign,
    /// Total de pessoas.
    pub n: u64,
    /// Risco (ou prevalência) nos expostos, com limites de Wilson.
    pub risk_exposed: Option<Estimate>,
    /// Risco (ou prevalência) nos não expostos, com limites de Wilson.
    pub risk_unexposed: Option<Estimate>,
    /// Risco relativo, ou razão de prevalências no desenho transversal.
    pub risk_ratio: Option<Estimate>,
    /// Razão de chances.
    pub odds_ratio: Option<Estimate>,
    /// Diferença de riscos.
    pub risk_difference: Option<Estimate>,
    /// Fração atribuível nos expostos.
    pub attributable_fraction_exposed: Option<Estimate>,
    /// Fração atribuível na população estudada.
    pub attributable_fraction_population: Option<Estimate>,
    /// Por que alguma medida falta ou exige cuidado.
    pub notes: Vec<String>,
}

fn invalid(message: impl Into<String>) -> PortError {
    PortError::ValidationError(message.into())
}

fn tail(confidence: f64) -> Result<f64, PortError> {
    if confidence > 0.0 && confidence < 1.0 {
        Ok((1.0 - confidence) / 2.0)
    } else {
        Err(invalid(format!(
            "a confiança deve estar entre 0 e 1, como 0.95; recebido: {confidence}"
        )))
    }
}

fn check_positive(value: f64, name: &str) -> Result<(), PortError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(invalid(format!(
            "{name} deve ser um número maior que zero; recebido: {value}"
        )))
    }
}

fn z_value(confidence: f64) -> Result<f64, PortError> {
    Ok(-Normal::standard().inverse_cdf(tail(confidence)?))
}

/// Menor `x` em `[low, high]` em que `reached` passa a valer, por bisseção.
fn bisect(mut low: f64, mut high: f64, reached: impl Fn(f64) -> bool) -> f64 {
    for _ in 0..1_100 {
        let middle = low + (high - low) / 2.0;
        if middle <= low || middle >= high {
            break;
        }
        if reached(middle) {
            high = middle;
        } else {
            low = middle;
        }
    }
    high
}

/// Quantil da Gama de escala 1. `upper` indica que `p` é a probabilidade da cauda superior.
fn gamma_quantile(shape: f64, p: f64, upper: bool) -> f64 {
    let reached = |x: f64| {
        if upper {
            gamma_ur(shape, x) <= p
        } else {
            gamma_lr(shape, x) >= p
        }
    };
    let mut high = shape.max(1.0) * 2.0;
    while !reached(high) && high.is_finite() {
        high *= 2.0;
    }
    bisect(0.0, high, reached)
}

/// Quantil da Beta pela cauda inferior.
fn beta_quantile(a: f64, b: f64, p: f64) -> f64 {
    bisect(0.0, 1.0, |x| beta_reg(a, b, x) >= p)
}

fn wilson(x: f64, n: f64, z: f64) -> Estimate {
    let p = x / n;
    let z2 = z * z;
    let center = p + z2 / (2.0 * n);
    let half = z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt();
    let scale = 1.0 + z2 / n;
    Estimate {
        estimate: p,
        ci_low: if x == 0.0 {
            0.0
        } else {
            (center - half) / scale
        },
        ci_high: if x == n { 1.0 } else { (center + half) / scale },
    }
}

fn clopper_pearson(x: f64, n: f64, tail: f64) -> (f64, f64) {
    let low = if x == 0.0 {
        0.0
    } else {
        beta_quantile(x, n - x + 1.0, tail)
    };
    // Cauda superior de Beta(x + 1, n - x) é a inferior de Beta(n - x, x + 1)
    let high = if x == n {
        1.0
    } else {
        1.0 - beta_quantile(n - x, x + 1.0, tail)
    };
    (low, high)
}

/// Proporção com intervalo de confiança: prevalência, letalidade ou incidência acumulada.
///
/// Supõe amostra aleatória simples. Em amostra complexa, como a da PNS ou da PeNSE, o intervalo
/// sai estreito demais.
///
/// # Erros
///
/// [`PortError::ValidationError`] se `total` for zero, se `events > total` ou se a confiança for
/// inválida.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::analytics::measures::{ProportionMethod, proportion_ci};
///
/// let ci = proportion_ci(15, 148, 0.95, ProportionMethod::Exact)?;
/// assert!((ci.estimate - 0.101_351).abs() < 1e-6);
/// assert!((ci.ci_low - 0.057_848).abs() < 1e-5);
/// # Ok::<(), brhealth_core::domain::ports::outbound::PortError>(())
/// ```
pub fn proportion_ci(
    events: u64,
    total: u64,
    confidence: f64,
    method: ProportionMethod,
) -> Result<Estimate, PortError> {
    let alpha = tail(confidence)?;
    if total == 0 || events > total {
        return Err(invalid(format!(
            "a proporção exige total maior que zero e eventos até o total; recebido: {events} de {total}"
        )));
    }
    let (x, n) = (events as f64, total as f64);
    Ok(match method {
        ProportionMethod::Wilson => wilson(x, n, z_value(confidence)?),
        ProportionMethod::Exact => {
            let (ci_low, ci_high) = clopper_pearson(x, n, alpha);
            Estimate {
                estimate: x / n,
                ci_low,
                ci_high,
            }
        }
    })
}

/// Taxa por pessoas-tempo com intervalo exato de Poisson.
///
/// `multiplier` é a base da taxa, como `100_000.0`. Supõe eventos independentes; em doença
/// transmissível ou com casos repetidos na mesma pessoa, o intervalo sai estreito demais.
///
/// # Erros
///
/// [`PortError::ValidationError`] se `person_time`, `multiplier` ou a confiança forem inválidos.
pub fn rate_ci(
    events: u64,
    person_time: f64,
    multiplier: f64,
    confidence: f64,
) -> Result<Estimate, PortError> {
    let alpha = tail(confidence)?;
    check_positive(person_time, "a população ou pessoas-tempo")?;
    check_positive(multiplier, "a base da taxa")?;
    let x = events as f64;
    let scale = multiplier / person_time;
    let low = if events == 0 {
        0.0
    } else {
        gamma_quantile(x, alpha, false)
    };
    Ok(Estimate {
        estimate: x * scale,
        ci_low: low * scale,
        ci_high: gamma_quantile(x + 1.0, alpha, true) * scale,
    })
}

/// Razão entre a taxa do grupo de interesse e a do grupo de referência.
///
/// # Erros
///
/// [`PortError::ValidationError`] se não houver nenhum evento ou se o tempo for inválido.
pub fn rate_ratio(
    events: u64,
    person_time: f64,
    reference_events: u64,
    reference_person_time: f64,
    confidence: f64,
) -> Result<RateRatio, PortError> {
    let alpha = tail(confidence)?;
    check_positive(person_time, "a população ou pessoas-tempo")?;
    check_positive(reference_person_time, "a população de referência")?;
    if events == 0 && reference_events == 0 {
        return Err(invalid(
            "a razão de taxas é indefinida sem nenhum evento nos dois grupos",
        ));
    }
    let (x, y) = (events as f64, reference_events as f64);
    let n = x + y;
    let time_ratio = reference_person_time / person_time;
    let (low, high) = clopper_pearson(x, n, alpha);
    let odds = |p: f64| p / (1.0 - p) * time_ratio;

    // Sob igualdade das taxas, x é binomial com esta probabilidade
    let p0 = person_time / (person_time + reference_person_time);
    let at_least = if x == 0.0 {
        1.0
    } else {
        beta_reg(x, n - x + 1.0, p0)
    };
    let at_most = if y == 0.0 {
        1.0
    } else {
        beta_reg(n - x, x + 1.0, 1.0 - p0)
    };
    Ok(RateRatio {
        estimate: (reference_events > 0).then_some(x / y * time_ratio),
        ci_low: odds(low),
        ci_high: (reference_events > 0).then(|| odds(high)),
        p_value: (2.0 * at_least.min(at_most)).min(1.0),
    })
}

fn log_interval(estimate: f64, standard_error: f64, z: f64) -> Estimate {
    Estimate {
        estimate,
        ci_low: estimate * (-z * standard_error).exp(),
        ci_high: estimate * (z * standard_error).exp(),
    }
}

/// Medidas de associação de uma tabela 2×2, conforme o desenho do estudo.
///
/// `exposed` e `unexposed` são pares (com o desfecho, sem o desfecho). São medidas brutas, sem
/// ajuste por confundimento. Uma célula zero deixa vazia a razão que depende dela: nenhuma
/// correção é somada às contagens.
///
/// # Erros
///
/// [`PortError::ValidationError`] se um dos grupos estiver vazio ou se a confiança for inválida.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::analytics::measures::{StudyDesign, two_by_two};
///
/// let table = two_by_two((30, 70), (10, 90), StudyDesign::Cohort, 0.95)?;
/// assert!(table.risk_ratio.is_some_and(|rr| (rr.estimate - 3.0).abs() < 1e-12));
///
/// // Em caso-controle não existe risco relativo
/// let table = two_by_two((30, 70), (10, 90), StudyDesign::CaseControl, 0.95)?;
/// assert!(table.risk_ratio.is_none() && table.odds_ratio.is_some());
/// # Ok::<(), brhealth_core::domain::ports::outbound::PortError>(())
/// ```
pub fn two_by_two(
    exposed: (u64, u64),
    unexposed: (u64, u64),
    design: StudyDesign,
    confidence: f64,
) -> Result<TwoByTwo, PortError> {
    let z = z_value(confidence)?;
    let [a, b, c, d] = [exposed.0, exposed.1, unexposed.0, unexposed.1].map(|v| v as f64);
    let (n1, n0) = (a + b, c + d);
    let n = n1 + n0;
    if n1 == 0.0 || n0 == 0.0 {
        return Err(invalid(
            "a tabela 2×2 exige pessoas nos dois grupos, expostos e não expostos",
        ));
    }
    let mut notes = Vec::new();
    let smallest = n1.min(n0) * (a + c).min(b + d) / n;
    if smallest < 5.0 {
        notes.push(
            "Há contagem esperada menor que 5: os intervalos das razões são aproximados e podem falhar."
                .to_string(),
        );
    }

    let odds_ratio = if a * b * c * d > 0.0 {
        let error = (1.0 / a + 1.0 / b + 1.0 / c + 1.0 / d).sqrt();
        Some(log_interval(a * d / (b * c), error, z))
    } else {
        notes.push("Há célula com zero: a odds ratio não é calculada.".to_string());
        None
    };

    let mut table = TwoByTwo {
        design,
        n: exposed.0 + exposed.1 + unexposed.0 + unexposed.1,
        risk_exposed: None,
        risk_unexposed: None,
        risk_ratio: None,
        odds_ratio,
        risk_difference: None,
        attributable_fraction_exposed: None,
        attributable_fraction_population: None,
        notes,
    };
    if design == StudyDesign::CaseControl {
        table.notes.push(
            "Em caso-controle, risco, risco relativo e frações atribuíveis não são estimáveis."
                .to_string(),
        );
        return Ok(table);
    }

    let (risk1, risk0) = (wilson(a, n1, z), wilson(c, n0, z));
    let (p1, p0) = (risk1.estimate, risk0.estimate);
    table.risk_exposed = Some(risk1);
    table.risk_unexposed = Some(risk0);
    table.risk_difference = Some(Estimate {
        estimate: p1 - p0,
        ci_low: p1 - p0 - (p1 - risk1.ci_low).hypot(risk0.ci_high - p0),
        ci_high: p1 - p0 + (risk1.ci_high - p1).hypot(p0 - risk0.ci_low),
    });

    if a == 0.0 || c == 0.0 {
        table
            .notes
            .push("Um grupo não tem nenhum desfecho: o risco relativo não é calculado.".into());
        return Ok(table);
    }
    let error = (1.0 / a - 1.0 / n1 + 1.0 / c - 1.0 / n0).max(0.0).sqrt();
    let ratio = log_interval(p1 / p0, error, z);
    table.risk_ratio = Some(ratio);
    if ratio.estimate <= 1.0 {
        table.notes.push(
            "O risco nos expostos não é maior: a fração atribuível não se aplica.".to_string(),
        );
        return Ok(table);
    }
    table.attributable_fraction_exposed = Some(Estimate {
        estimate: 1.0 - 1.0 / ratio.estimate,
        ci_low: 1.0 - 1.0 / ratio.ci_low,
        ci_high: 1.0 - 1.0 / ratio.ci_high,
    });
    // Walter (1978): erro-padrão de ln(1 - FAp)
    let fraction = 1.0 - p0 / ((a + c) / n);
    let error = ((b + fraction * (a + d)) / (n * c)).sqrt();
    let rest = log_interval(1.0 - fraction, error, z);
    table.attributable_fraction_population = Some(Estimate {
        estimate: fraction,
        ci_low: 1.0 - rest.ci_high,
        ci_high: 1.0 - rest.ci_low,
    });
    if design == StudyDesign::Cohort {
        table.notes.push(
            "A fração populacional só vale se a proporção de expostos do estudo for a da população."
                .to_string(),
        );
    }
    Ok(table)
}

/// Taxa padronizada pelo método direto, com intervalo de Fay e Feuer.
///
/// `standard` é a população padrão ou os pesos de cada faixa; são normalizados para somar 1.
///
/// # Erros
///
/// [`PortError::ValidationError`] se os tamanhos diferirem, se alguma faixa não tiver população ou
/// se os pesos forem inválidos.
pub fn standardized_rate(
    events: &[u64],
    populations: &[f64],
    standard: &[f64],
    multiplier: f64,
    confidence: f64,
) -> Result<Estimate, PortError> {
    let alpha = tail(confidence)?;
    check_positive(multiplier, "a base da taxa")?;
    if events.is_empty() || events.len() != populations.len() || events.len() != standard.len() {
        return Err(invalid(format!(
            "eventos ({}), populações ({}) e população padrão ({}) precisam ter o mesmo número de faixas",
            events.len(),
            populations.len(),
            standard.len()
        )));
    }
    for &population in populations {
        check_positive(population, "a população de cada faixa")?;
    }
    if standard.iter().any(|w| !w.is_finite() || *w < 0.0) {
        return Err(invalid("a população padrão não pode ter valor negativo"));
    }
    let total: f64 = standard.iter().sum();
    check_positive(total, "a soma da população padrão")?;

    let (mut rate, mut variance, mut largest) = (0.0_f64, 0.0_f64, 0.0_f64);
    for ((&x, &population), &weight) in events.iter().zip(populations).zip(standard) {
        let w = weight / total / population;
        rate += w * x as f64;
        variance += w * w * x as f64;
        largest = largest.max(w);
    }
    // χ²(p; ν) = 2·G(p; ν/2)
    let low = if rate > 0.0 {
        variance / rate * gamma_quantile(rate * rate / variance, alpha, false)
    } else {
        0.0
    };
    let (r, v) = (rate + largest, variance + largest * largest);
    Ok(Estimate {
        estimate: rate * multiplier,
        ci_low: low * multiplier,
        ci_high: v / r * gamma_quantile(r * r / v, alpha, true) * multiplier,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn rejects_invalid_input() {
        assert!(proportion_ci(1, 0, 0.95, ProportionMethod::Wilson).is_err());
        assert!(proportion_ci(3, 2, 0.95, ProportionMethod::Exact).is_err());
        for confidence in [0.0, 1.0, 95.0, f64::NAN] {
            assert!(rate_ci(1, 10.0, 1.0, confidence).is_err());
        }
        assert!(rate_ci(1, 0.0, 1.0, 0.95).is_err());
        assert!(rate_ci(1, 10.0, f64::NAN, 0.95).is_err());
        assert!(rate_ratio(0, 10.0, 0, 10.0, 0.95).is_err());
        assert!(two_by_two((0, 0), (1, 2), StudyDesign::Cohort, 0.95).is_err());
        assert!(standardized_rate(&[1], &[10.0, 5.0], &[1.0], 1.0, 0.95).is_err());
        assert!(standardized_rate(&[], &[], &[], 1.0, 0.95).is_err());
        assert!(standardized_rate(&[1], &[0.0], &[1.0], 1.0, 0.95).is_err());
        assert!(standardized_rate(&[1], &[10.0], &[-1.0], 1.0, 0.95).is_err());
        assert!(standardized_rate(&[1], &[10.0], &[0.0], 1.0, 0.95).is_err());
        assert!(ProportionMethod::from_name("wald").is_err());
        assert!(StudyDesign::from_name("trial").is_err());
    }

    #[test]
    fn zero_cells_leave_ratios_empty() {
        let t = two_by_two((0, 20), (5, 15), StudyDesign::Cohort, 0.95).unwrap();
        assert!(t.risk_ratio.is_none() && t.odds_ratio.is_none());
        assert!(t.risk_difference.is_some());
        assert!(t.notes.iter().any(|n| n.contains("zero")));
        // Todos os expostos adoecem: o risco relativo existe, a odds ratio não
        let t = two_by_two((20, 0), (5, 15), StudyDesign::Cohort, 0.95).unwrap();
        assert!(t.risk_ratio.is_some() && t.odds_ratio.is_none());
    }

    #[test]
    fn protective_exposure_has_no_attributable_fraction() {
        let t = two_by_two((5, 95), (20, 80), StudyDesign::Cohort, 0.95).unwrap();
        assert!(t.risk_ratio.is_some_and(|r| r.estimate < 1.0));
        assert!(t.attributable_fraction_exposed.is_none());
        assert!(t.attributable_fraction_population.is_none());
    }

    #[test]
    fn case_control_only_gives_odds_ratio() {
        let t = two_by_two((30, 70), (10, 90), StudyDesign::CaseControl, 0.95).unwrap();
        assert!(t.odds_ratio.is_some());
        assert!(t.risk_exposed.is_none() && t.risk_ratio.is_none() && t.risk_difference.is_none());
    }

    proptest! {
        #[test]
        fn intervals_contain_the_estimate(x in 0u64..500, extra in 0u64..5_000, c in 0.5f64..0.999) {
            let n = x + extra + 1;
            for method in [ProportionMethod::Wilson, ProportionMethod::Exact] {
                let e = proportion_ci(x, n, c, method).unwrap();
                prop_assert!(0.0 <= e.ci_low && e.ci_low <= e.estimate + 1e-12);
                prop_assert!(e.estimate <= e.ci_high + 1e-12 && e.ci_high <= 1.0);
            }
            let e = rate_ci(x, n as f64, 1e5, c).unwrap();
            prop_assert!(0.0 <= e.ci_low && e.ci_low <= e.estimate && e.estimate <= e.ci_high);
        }

        #[test]
        fn swapping_groups_inverts_the_ratio(a in 1u64..300, b in 1u64..300, t in 1.0f64..1e5, u in 1.0f64..1e5) {
            let r = rate_ratio(a, t, b, u, 0.95).unwrap();
            let s = rate_ratio(b, u, a, t, 0.95).unwrap();
            prop_assert!((r.ci_low * s.ci_high.unwrap() - 1.0).abs() < 1e-8);
            prop_assert!((r.p_value - s.p_value).abs() < 1e-10);
        }
    }
}
