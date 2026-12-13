// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Epidemiologia Avançada: Padronização Indireta (SMR), Excesso de Mortalidade e Semana Epidemiológica
//!
//! Este módulo puro do núcleo de domínio (`domain/analytics`) implementa indicadores
//! epidemiológicos canônicos utilizados em vigilância em saúde (Ministério da Saúde/SVS,
//! OMS e CDC), sem dependências de I/O ou runtime assíncrono:
//!
//! 1. **Razão de Mortalidade Padronizada (SMR — *Standardized Mortality Ratio*)** com
//!    Intervalo de Confiança de 95% pela aproximação cúbica de Byar (Breslow & Day, 1987)
//!    e interpretação trilíngue (`pt-BR`, `en`, `es`).
//! 2. **Excesso de Mortalidade e *P-score*** em relação a uma série histórica de linha de base,
//!    incluindo média, desvio-padrão amostral e escore-$z$.
//! 3. **Semana Epidemiológica Oficial (MS / OMS / CDC MMWR)** com regra domingo–sábado.
//!
//! # Formulações Matemáticas
//!
//! ## 1. Razão de Mortalidade Padronizada (SMR) e IC 95% de Byar
//!
//! Seja $O \in \mathbb{N}_0$ o número de óbitos observados e $E > 0$ o número de óbitos
//! esperados sob as taxas específicas de uma população-padrão:
//!
//! $$\text{SMR} = \frac{O}{E}$$
//!
//! Sob o modelo $O \sim \text{Poisson}(\lambda)$ com $z = z_{0.975} \approx 1.9599639845$:
//!
//! - **Para $O = 0$:**
//!   $$O_L = 0, \qquad O_U = -\ln(0.025) \approx 3.6888794541$$
//!
//! - **Para $O \ge 1$ (Aproximação de Byar):**
//!   $$O_L = O \left(1 - \frac{1}{9O} - \frac{z}{3\sqrt{O}}\right)^3$$
//!   $$O_U = (O + 1) \left(1 - \frac{1}{9(O + 1)} + \frac{z}{3\sqrt{O + 1}}\right)^3$$
//!
//! $$\text{SMR}_L = \frac{\max(O_L, 0)}{E}, \qquad \text{SMR}_U = \frac{O_U}{E}$$
//!
//! A razão é estatisticamente significativa ao nível $\alpha = 0.05$ quando o intervalo
//! $[\text{SMR}_L, \text{SMR}_U]$ não contém o valor nulo $1.0$ (isto é, $\text{SMR}_L > 1$ ou
//! $\text{SMR}_U < 1$).
//!
//! ## 2. Excesso de Mortalidade e *P-score*
//!
//! Dada uma série de linha de base $B = (B_1, \dots, B_k)$ com $k \ge 1$ e média
//! $\mu_B = \frac{1}{k}\sum_{i=1}^{k} B_i > 0$, e desvio-padrão amostral
//! $s_B = \sqrt{\frac{1}{k-1}\sum_{i=1}^{k}(B_i - \mu_B)^2}$ (para $k \ge 2$; $s_B = 0$ se $k = 1$):
//!
//! $$\Delta = O - \mu_B, \qquad
//!   P\text{-score} = \frac{O - \mu_B}{\mu_B} \times 100, \qquad
//!   z = \frac{O - \mu_B}{s_B} \quad (s_B > 0)$$
//!
//! ## 3. Semana Epidemiológica Oficial (Regra Domingo–Sábado MS / OMS / CDC MMWR)
//!
//! Cada semana epidemiológica inicia no **domingo** e termina no **sábado**. A Semana 1 de um
//! ano epidemiológico $Y$ é a primeira semana domingo–sábado que contém pelo menos **4 dias de
//! janeiro** — condição matematicamente equivalente à semana que contém o dia **4 de janeiro**
//! de $Y$, ou equivalentemente à semana cuja **quarta-feira** cai no ano civil $Y$.
//!
//! Para uma data civil $d$, seja $s(d)$ o domingo de sua semana e $q(d) = s(d) + 3\text{ dias}$
//! sua quarta-feira. Então:
//!
//! $$Y_{\text{epi}}(d) = \text{ano}(q(d)), \qquad
//!   W_{\text{epi}}(d) = \frac{s(d) - s(\text{04/01}/Y_{\text{epi}})}{7} + 1 \in \{1, \dots, 53\}$$

use std::fmt;

use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::domain::analytics::guardrails::{POISSON_ZERO_UPPER_95, Z_SCORE_95};
use crate::domain::i18n::{Locale, translate};
use crate::domain::ports::outbound::PortError;

/// Resultado da Padronização Indireta via Razão de Mortalidade Padronizada (SMR).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct SmrResult {
    /// Número de eventos/óbitos observados ($O$).
    pub observed: u64,
    /// Número de eventos/óbitos esperados sob a população-padrão ($E > 0$).
    pub expected: f64,
    /// Estimativa pontual da Razão de Mortalidade Padronizada ($\text{SMR} = O / E$).
    pub smr: f64,
    /// Limite inferior do Intervalo de Confiança de 95% de Byar ($\text{SMR}_L$).
    pub ci95_low: f64,
    /// Limite superior do Intervalo de Confiança de 95% de Byar ($\text{SMR}_U$).
    pub ci95_high: f64,
    /// Indica significância estatística ao nível de 95% (IC 95% exclui $1.0$).
    pub is_significant: bool,
}

impl SmrResult {
    /// Gera uma interpretação em linguagem acessível e rigorosa no idioma solicitado (`pt-BR`, `en`, `es`).
    ///
    /// # Exemplos
    ///
    /// ```
    /// use brhealth_core::domain::analytics::epidemiology::compute_smr;
    /// use brhealth_core::domain::i18n::Locale;
    ///
    /// let res = compute_smr(150, 100.0).unwrap();
    /// assert!(res.is_significant);
    /// assert!(res.interpret(Locale::En).contains("above expected"));
    /// ```
    #[must_use]
    pub fn interpret(&self, locale: Locale) -> String {
        let pct_diff = ((self.smr - 1.0) * 100.0).abs();
        if self.ci95_low > 1.0 {
            match locale {
                Locale::PtBr => format!(
                    "Mortalidade significativamente acima do esperado (SMR = {:.2}; IC 95%: {:.2}–{:.2}; +{:.1}% em relação ao esperado).",
                    self.smr, self.ci95_low, self.ci95_high, pct_diff
                ),
                Locale::En => format!(
                    "Mortality is significantly above expected (SMR = {:.2}; 95% CI: {:.2}–{:.2}; +{:.1}% above expected).",
                    self.smr, self.ci95_low, self.ci95_high, pct_diff
                ),
                Locale::Es => format!(
                    "Mortalidad significativamente por encima de lo esperado (SMR = {:.2}; IC 95%: {:.2}–{:.2}; +{:.1}% sobre lo esperado).",
                    self.smr, self.ci95_low, self.ci95_high, pct_diff
                ),
            }
        } else if self.ci95_high < 1.0 {
            match locale {
                Locale::PtBr => format!(
                    "Mortalidade significativamente abaixo do esperado (SMR = {:.2}; IC 95%: {:.2}–{:.2}; -{:.1}% em relação ao esperado).",
                    self.smr, self.ci95_low, self.ci95_high, pct_diff
                ),
                Locale::En => format!(
                    "Mortality is significantly below expected (SMR = {:.2}; 95% CI: {:.2}–{:.2}; -{:.1}% below expected).",
                    self.smr, self.ci95_low, self.ci95_high, pct_diff
                ),
                Locale::Es => format!(
                    "Mortalidad significativamente por debajo de lo esperado (SMR = {:.2}; IC 95%: {:.2}–{:.2}; -{:.1}% bajo lo esperado).",
                    self.smr, self.ci95_low, self.ci95_high, pct_diff
                ),
            }
        } else {
            match locale {
                Locale::PtBr => format!(
                    "Sem diferença estatisticamente significativa em relação ao esperado (SMR = {:.2}; IC 95%: {:.2}–{:.2}, inclui 1,00).",
                    self.smr, self.ci95_low, self.ci95_high
                ),
                Locale::En => format!(
                    "No statistically significant difference from expected mortality (SMR = {:.2}; 95% CI: {:.2}–{:.2}, includes 1.00).",
                    self.smr, self.ci95_low, self.ci95_high
                ),
                Locale::Es => format!(
                    "Sin diferencia estadísticamente significativa respecto a lo esperado (SMR = {:.2}; IC 95%: {:.2}–{:.2}, incluye 1,00).",
                    self.smr, self.ci95_low, self.ci95_high
                ),
            }
        }
    }
}

/// Calcula a Razão de Mortalidade Padronizada (SMR) com Intervalo de Confiança de 95% de Byar.
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se `expected` não for finito ou for menor ou igual a zero.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::analytics::epidemiology::compute_smr;
///
/// let res = compute_smr(120, 100.0).unwrap();
/// assert!((res.smr - 1.2).abs() < 1e-12);
/// assert!(res.ci95_low < res.smr && res.smr < res.ci95_high);
/// ```
pub fn compute_smr(observed: u64, expected: f64) -> Result<SmrResult, PortError> {
    if !expected.is_finite() || expected <= 0.0 {
        return Err(PortError::ValidationError(format!(
            "Óbitos esperados (expected) devem ser finitos e estritamente positivos, recebido: {expected}"
        )));
    }

    let obs_f = observed as f64;
    let smr = obs_f / expected;

    let (lower_events, upper_events) = if observed == 0 {
        (0.0, POISSON_ZERO_UPPER_95)
    } else {
        let lower_term = 1.0 - (1.0 / (9.0 * obs_f)) - (Z_SCORE_95 / (3.0 * obs_f.sqrt()));
        let lower = (obs_f * lower_term.powi(3)).max(0.0);

        let o_plus_1 = obs_f + 1.0;
        let upper_term = 1.0 - (1.0 / (9.0 * o_plus_1)) + (Z_SCORE_95 / (3.0 * o_plus_1.sqrt()));
        let upper = o_plus_1 * upper_term.powi(3);

        (lower, upper)
    };

    let ci95_low = lower_events / expected;
    let ci95_high = upper_events / expected;
    let is_significant = ci95_low > 1.0 || ci95_high < 1.0;

    Ok(SmrResult {
        observed,
        expected,
        smr,
        ci95_low,
        ci95_high,
        is_significant,
    })
}

/// Resultado da análise de Excesso de Mortalidade e *P-score* em relação à linha de base histórica.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct ExcessMortalityResult {
    /// Número de óbitos observados no período avaliado ($O$).
    pub observed: u64,
    /// Média aritmética da linha de base histórica ($\mu_B$).
    pub baseline_mean: f64,
    /// Desvio-padrão amostral da linha de base ($s_B$, divisor $k - 1$; `0.0` quando $k = 1$).
    pub baseline_std_dev: f64,
    /// Excesso absoluto de óbitos ($\Delta = O - \mu_B$).
    pub excess_deaths: f64,
    /// Excesso percentual de mortalidade ($P\text{-score} = \frac{O - \mu_B}{\mu_B} \times 100$).
    pub p_score: f64,
    /// Escore-$z$ padronizado ($z = \frac{O - \mu_B}{s_B}$); `None` quando $s_B = 0$.
    pub z_score: Option<f64>,
}

impl ExcessMortalityResult {
    /// Retorna uma descrição curta localizada do excesso de mortalidade (`pt-BR`, `en`, `es`).
    #[must_use]
    pub fn interpret(&self, locale: Locale) -> String {
        let direction = if self.p_score > 0.0 {
            translate(locale, "acima", "above", "por encima")
        } else if self.p_score < 0.0 {
            translate(locale, "abaixo", "below", "por debajo")
        } else {
            translate(locale, "igual à", "equal to the", "igual a la")
        };

        match locale {
            Locale::PtBr => format!(
                "Excesso de mortalidade: {:+.1} óbitos (P-score = {:+.1}%, {} da média histórica de {:.1}).",
                self.excess_deaths, self.p_score, direction, self.baseline_mean
            ),
            Locale::En => format!(
                "Excess mortality: {:+.1} deaths (P-score = {:+.1}%, {} baseline mean of {:.1}).",
                self.excess_deaths, self.p_score, direction, self.baseline_mean
            ),
            Locale::Es => format!(
                "Exceso de mortalidad: {:+.1} defunciones (P-score = {:+.1}%, {} de la media histórica de {:.1}).",
                self.excess_deaths, self.p_score, direction, self.baseline_mean
            ),
        }
    }
}

/// Calcula o Excesso de Mortalidade, *P-score* e escore-$z$ em relação à linha de base histórica.
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se `baseline_counts` estiver vazio ou se a média
/// histórica for igual a zero (o que inviabiliza o cálculo do *P-score*).
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::analytics::epidemiology::compute_excess_mortality;
///
/// let res = compute_excess_mortality(130, &[95, 100, 105, 100]).unwrap();
/// assert!((res.baseline_mean - 100.0).abs() < 1e-12);
/// assert!((res.excess_deaths - 30.0).abs() < 1e-12);
/// assert!((res.p_score - 30.0).abs() < 1e-12);
/// assert!(res.z_score.is_some());
/// ```
pub fn compute_excess_mortality(
    observed: u64,
    baseline_counts: &[u64],
) -> Result<ExcessMortalityResult, PortError> {
    if baseline_counts.is_empty() {
        return Err(PortError::ValidationError(
            "A série histórica de linha de base (baseline_counts) não pode ser vazia.".to_string(),
        ));
    }

    let k = baseline_counts.len() as f64;
    let sum: f64 = baseline_counts.iter().map(|&v| v as f64).sum();
    let baseline_mean = sum / k;

    if baseline_mean <= 0.0 || !baseline_mean.is_finite() {
        return Err(PortError::ValidationError(
            "A média da linha de base histórica deve ser estritamente positiva para o cálculo do P-score."
                .to_string(),
        ));
    }

    let baseline_std_dev = if baseline_counts.len() >= 2 {
        let variance_sum: f64 = baseline_counts
            .iter()
            .map(|&v| {
                let diff = (v as f64) - baseline_mean;
                diff * diff
            })
            .sum();
        (variance_sum / (k - 1.0)).sqrt()
    } else {
        0.0
    };

    let excess_deaths = (observed as f64) - baseline_mean;
    let p_score = (excess_deaths / baseline_mean) * 100.0;
    let z_score = if baseline_std_dev > 0.0 {
        Some(excess_deaths / baseline_std_dev)
    } else {
        None
    };

    Ok(ExcessMortalityResult {
        observed,
        baseline_mean,
        baseline_std_dev,
        excess_deaths,
        p_score,
        z_score,
    })
}

/// Representação canônica da Semana Epidemiológica oficial (MS / OMS / CDC MMWR).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EpiWeek {
    /// Ano epidemiológico correspondente (pode diferir do ano civil na virada de dezembro/janeiro).
    pub year: i32,
    /// Número da semana epidemiológica no intervalo `1..=53`.
    pub week: u8,
}

impl fmt::Display for EpiWeek {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-W{:02}", self.year, self.week)
    }
}

/// Converte uma data civil ([`NaiveDate`]) na Semana Epidemiológica oficial (MS / OMS / CDC MMWR).
///
/// Segue estritamente a convenção domingo–sábado adotada pelo Ministério da Saúde (SINAN/SVS),
/// OMS e CDC MMWR: a Semana 1 de cada ano epidemiológico é a primeira semana domingo–sábado com
/// pelo menos 4 dias em janeiro (equivalente à semana que contém 4 de janeiro).
///
/// # Exemplos
///
/// ```
/// use chrono::NaiveDate;
/// use brhealth_core::domain::analytics::epidemiology::{EpiWeek, date_to_epi_week};
///
/// // 2020 teve 53 semanas epidemiológicas: 2021-01-02 (sábado) ainda é SE 53/2020.
/// let d = NaiveDate::from_ymd_opt(2021, 1, 2).unwrap();
/// assert_eq!(date_to_epi_week(d), EpiWeek { year: 2020, week: 53 });
///
/// // 2021-01-03 (domingo) inicia a SE 1/2021.
/// let d2 = NaiveDate::from_ymd_opt(2021, 1, 3).unwrap();
/// assert_eq!(date_to_epi_week(d2), EpiWeek { year: 2021, week: 1 });
/// ```
#[must_use]
pub fn date_to_epi_week(date: NaiveDate) -> EpiWeek {
    let days_since_sunday = i64::from(date.weekday().num_days_from_sunday());
    let sunday = date - Duration::days(days_since_sunday);
    let wednesday = sunday + Duration::days(3);
    let epi_year = wednesday.year();

    let week = match NaiveDate::from_ymd_opt(epi_year, 1, 4) {
        Some(jan4) => {
            let jan4_days_since_sunday = i64::from(jan4.weekday().num_days_from_sunday());
            let week1_sunday = jan4 - Duration::days(jan4_days_since_sunday);
            let diff_days = (sunday - week1_sunday).num_days();
            ((diff_days / 7) + 1) as u8
        }
        None => 1,
    };

    EpiWeek {
        year: epi_year,
        week,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn smr_known_values_and_significance() {
        // Excesso estatisticamente significativo (O = 150, E = 100 => SMR = 1.50)
        let high = compute_smr(150, 100.0).unwrap();
        assert!((high.smr - 1.5).abs() < 1e-12);
        assert!(high.ci95_low > 1.0);
        assert!(high.ci95_low < high.smr && high.smr < high.ci95_high);
        assert!(high.is_significant);
        assert!(high.interpret(Locale::PtBr).contains("acima do esperado"));
        assert!(high.interpret(Locale::En).contains("above expected"));
        assert!(high.interpret(Locale::Es).contains("por encima"));

        // Protetor / abaixo do esperado (O = 60, E = 100 => SMR = 0.60)
        let low = compute_smr(60, 100.0).unwrap();
        assert!((low.smr - 0.6).abs() < 1e-12);
        assert!(low.ci95_high < 1.0);
        assert!(low.is_significant);
        assert!(low.interpret(Locale::PtBr).contains("abaixo do esperado"));
        assert!(low.interpret(Locale::En).contains("below expected"));
        assert!(low.interpret(Locale::Es).contains("por debajo"));

        // Não significativo (O = 100, E = 100 => SMR = 1.00)
        let neutral = compute_smr(100, 100.0).unwrap();
        assert!((neutral.smr - 1.0).abs() < 1e-12);
        assert!(neutral.ci95_low < 1.0 && neutral.ci95_high > 1.0);
        assert!(!neutral.is_significant);
        assert!(neutral.interpret(Locale::PtBr).contains("Sem diferença"));
        assert!(neutral.interpret(Locale::En).contains("No statistically"));
        assert!(neutral.interpret(Locale::Es).contains("Sin diferencia"));
    }

    #[test]
    fn smr_zero_observed_uses_exact_poisson_upper_bound() {
        let res = compute_smr(0, 10.0).unwrap();
        assert!((res.smr - 0.0).abs() < 1e-12);
        assert!((res.ci95_low - 0.0).abs() < 1e-12);
        assert!((res.ci95_high - (POISSON_ZERO_UPPER_95 / 10.0)).abs() < 1e-12);
        assert!(res.is_significant);
    }

    #[test]
    fn smr_rejects_invalid_expected() {
        assert!(compute_smr(10, 0.0).is_err());
        assert!(compute_smr(10, -5.0).is_err());
        assert!(compute_smr(10, f64::NAN).is_err());
        assert!(compute_smr(10, f64::INFINITY).is_err());
    }

    #[test]
    fn excess_mortality_canonical_values() {
        let res = compute_excess_mortality(140, &[90, 100, 110, 100]).unwrap();
        assert!((res.baseline_mean - 100.0).abs() < 1e-12);
        // var = ((100 + 0 + 100 + 0) / 3) = 66.666666... => std = 8.1649658...
        let expected_std = (200.0_f64 / 3.0).sqrt();
        assert!((res.baseline_std_dev - expected_std).abs() < 1e-12);
        assert!((res.excess_deaths - 40.0).abs() < 1e-12);
        assert!((res.p_score - 40.0).abs() < 1e-12);
        let z = res.z_score.unwrap();
        assert!((z - (40.0 / expected_std)).abs() < 1e-12);
        assert!(res.interpret(Locale::PtBr).contains("P-score = +40.0%"));
        assert!(res.interpret(Locale::En).contains("Excess mortality"));
        assert!(res.interpret(Locale::Es).contains("Exceso de mortalidad"));
    }

    #[test]
    fn excess_mortality_constant_or_single_baseline_yields_none_z_score() {
        let single = compute_excess_mortality(120, &[100]).unwrap();
        assert!((single.baseline_std_dev - 0.0).abs() < 1e-12);
        assert!(single.z_score.is_none());
        assert!((single.p_score - 20.0).abs() < 1e-12);

        let constant = compute_excess_mortality(80, &[100, 100, 100]).unwrap();
        assert!((constant.baseline_std_dev - 0.0).abs() < 1e-12);
        assert!(constant.z_score.is_none());
        assert!((constant.p_score - (-20.0)).abs() < 1e-12);
    }

    #[test]
    fn excess_mortality_rejects_empty_or_zero_baseline() {
        assert!(compute_excess_mortality(10, &[]).is_err());
        assert!(compute_excess_mortality(10, &[0, 0, 0]).is_err());
    }

    #[test]
    fn epi_week_canonical_ms_who_mmwr_dates() {
        let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();

        // 2020: ano bissexto iniciado na quarta-feira (53 semanas epidemiológicas)
        assert_eq!(
            date_to_epi_week(d(2019, 12, 28)),
            EpiWeek {
                year: 2019,
                week: 52
            }
        );
        assert_eq!(
            date_to_epi_week(d(2019, 12, 29)),
            EpiWeek {
                year: 2020,
                week: 1
            }
        );
        assert_eq!(
            date_to_epi_week(d(2020, 1, 1)),
            EpiWeek {
                year: 2020,
                week: 1
            }
        );
        assert_eq!(
            date_to_epi_week(d(2020, 1, 4)),
            EpiWeek {
                year: 2020,
                week: 1
            }
        );
        assert_eq!(
            date_to_epi_week(d(2020, 1, 5)),
            EpiWeek {
                year: 2020,
                week: 2
            }
        );
        assert_eq!(
            date_to_epi_week(d(2020, 12, 27)),
            EpiWeek {
                year: 2020,
                week: 53
            }
        );
        assert_eq!(
            date_to_epi_week(d(2020, 12, 31)),
            EpiWeek {
                year: 2020,
                week: 53
            }
        );
        assert_eq!(
            date_to_epi_week(d(2021, 1, 2)),
            EpiWeek {
                year: 2020,
                week: 53
            }
        );
        assert_eq!(
            date_to_epi_week(d(2021, 1, 3)),
            EpiWeek {
                year: 2021,
                week: 1
            }
        );

        // 2023: iniciado no domingo (52 semanas)
        assert_eq!(
            date_to_epi_week(d(2023, 1, 1)),
            EpiWeek {
                year: 2023,
                week: 1
            }
        );
        assert_eq!(
            date_to_epi_week(d(2023, 12, 30)),
            EpiWeek {
                year: 2023,
                week: 52
            }
        );
        assert_eq!(
            date_to_epi_week(d(2023, 12, 31)),
            EpiWeek {
                year: 2024,
                week: 1
            }
        );

        // 2024: iniciado na segunda-feira (52 semanas)
        assert_eq!(
            date_to_epi_week(d(2024, 1, 6)),
            EpiWeek {
                year: 2024,
                week: 1
            }
        );
        assert_eq!(
            date_to_epi_week(d(2024, 12, 28)),
            EpiWeek {
                year: 2024,
                week: 52
            }
        );
        assert_eq!(
            date_to_epi_week(d(2024, 12, 29)),
            EpiWeek {
                year: 2025,
                week: 1
            }
        );

        // 2025: iniciado na quarta-feira (53 semanas epidemiológicas)
        assert_eq!(
            date_to_epi_week(d(2025, 12, 28)),
            EpiWeek {
                year: 2025,
                week: 53
            }
        );
        assert_eq!(
            date_to_epi_week(d(2026, 1, 3)),
            EpiWeek {
                year: 2025,
                week: 53
            }
        );
        assert_eq!(
            date_to_epi_week(d(2026, 1, 4)),
            EpiWeek {
                year: 2026,
                week: 1
            }
        );

        assert_eq!(
            format!(
                "{}",
                EpiWeek {
                    year: 2020,
                    week: 53
                }
            ),
            "2020-W53"
        );
        assert_eq!(
            format!(
                "{}",
                EpiWeek {
                    year: 2026,
                    week: 1
                }
            ),
            "2026-W01"
        );
    }

    proptest! {
        #[test]
        fn prop_smr_ci_contains_smr_and_is_non_negative(
            observed in 0u64..1_000_000u64,
            expected in 0.01f64..1_000_000.0f64,
        ) {
            let res = compute_smr(observed, expected).unwrap();
            prop_assert!(res.ci95_low >= 0.0);
            prop_assert!(res.ci95_low <= res.smr + 1e-12);
            prop_assert!(res.smr <= res.ci95_high + 1e-12);
            prop_assert_eq!(res.is_significant, res.ci95_low > 1.0 || res.ci95_high < 1.0);
        }

        #[test]
        fn prop_excess_mortality_p_score_matches_ratio(
            observed in 0u64..100_000u64,
            baseline in proptest::collection::vec(1u64..100_000u64, 1..20),
        ) {
            let res = compute_excess_mortality(observed, &baseline).unwrap();
            prop_assert!(res.baseline_mean > 0.0);
            prop_assert!(res.baseline_std_dev >= 0.0);
            let recomputed = (res.excess_deaths / res.baseline_mean) * 100.0;
            prop_assert!((res.p_score - recomputed).abs() < 1e-9);
        }

        #[test]
        fn prop_epi_week_always_within_1_to_53_and_constant_within_sun_sat(
            days_offset in 0i64..40_000i64,
        ) {
            let base = NaiveDate::from_ymd_opt(1970, 1, 1).unwrap();
            let date = base + Duration::days(days_offset);
            let ew = date_to_epi_week(date);
            prop_assert!((1..=53).contains(&ew.week));
            prop_assert!((ew.year - date.year()).abs() <= 1);

            // Todos os 7 dias da mesma semana domingo–sábado possuem a mesma EpiWeek
            let sun = date - Duration::days(i64::from(date.weekday().num_days_from_sunday()));
            let sat = sun + Duration::days(6);
            prop_assert_eq!(date_to_epi_week(sun), ew);
            prop_assert_eq!(date_to_epi_week(sat), ew);
        }
    }
}
