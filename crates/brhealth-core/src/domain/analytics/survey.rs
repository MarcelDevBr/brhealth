// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Analítica de Pesquisas Primárias, Escalas Likert e Teoria do Comportamento Planejado (TCP)
//!
//! Módulo puro de bioestatística e psicometria voltado a estudos transversais, iniciação
//! científica (IC) e TCCs em saúde coletiva, incluindo estatísticas descritivas robustas,
//! consistência interna via **Alfa de Cronbach** e correlações **Pearson ($r$)** e
//! **Spearman ($\rho$)** com tratamento exato de empates (*midranks*).
//!
//! # Formulações Matemáticas
//!
//! ## 1. Estatísticas Descritivas e Quartis (Interpolação Linear — R Tipo 7)
//! Para uma amostra ordenada $x_{(1)} \le x_{(2)} \le \dots \le x_{(n)}$:
//!
//! $$\bar{x} = \frac{1}{n}\sum_{i=1}^{n} x_i, \qquad s = \sqrt{\frac{1}{n - 1}\sum_{i=1}^{n} (x_i - \bar{x})^2}$$
//!
//! O quantil $q_p$ para $p \in [0, 1]$ é obtido em $h = 1 + (n - 1)p$:
//!
//! $$q_p = x_{(\lfloor h \rfloor)} + (h - \lfloor h \rfloor)\left(x_{(\lceil h \rceil)} - x_{(\lfloor h \rfloor)}\right), \qquad \text{IQR} = Q_3 - Q_1$$
//!
//! ## 2. Consistência Interna — Alfa de Cronbach ($\alpha$)
//! Para um construto composto por $k \ge 2$ itens aplicados a $n \ge 2$ respondentes, onde
//! $\sigma_i^2$ denota a variância amostral do item $i$ e $\sigma_T^2$ a variância amostral
//! da pontuação total $T_j = \sum_{i=1}^{k} x_{ij}$:
//!
//! $$\alpha = \frac{k}{k - 1}\left(1 - \frac{\sum_{i=1}^{k} \sigma_i^2}{\sigma_T^2}\right)$$
//!
//! ## 3. Correlações de Pearson ($r$) e Spearman ($\rho$)
//!
//! $$r = \frac{\sum_{i=1}^{n}(x_i - \bar{x})(y_i - \bar{y})}{\sqrt{\sum_{i=1}^{n}(x_i - \bar{x})^2}\sqrt{\sum_{i=1}^{n}(y_i - \bar{y})^2}}$$
//!
//! A correlação de postos de Spearman $\rho(X, Y)$ é definida exatamente como a correlação de
//! Pearson aplicada aos vetores de postos médios (*tie-averaged ranks*) $\operatorname{rank}(X)$
//! e $\operatorname{rank}(Y)$.

use serde::{Deserialize, Serialize};

use crate::domain::i18n::{Locale, translate};
use crate::domain::ports::outbound::PortError;

/// Resumo de estatísticas descritivas paramétricas e não-paramétricas.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct DescriptiveStats {
    /// Tamanho da amostra ($n$).
    pub n: usize,
    /// Média aritmética ($\bar{x}$).
    pub mean: f64,
    /// Desvio-padrão amostral ($s$, divisor $n - 1$; `0.0` quando $n = 1$).
    pub std_dev: f64,
    /// Mediana ($Q_2$, percentil 50).
    pub median: f64,
    /// Primeiro quartil ($Q_1$, percentil 25).
    pub q1: f64,
    /// Terceiro quartil ($Q_3$, percentil 75).
    pub q3: f64,
    /// Intervalo interquartil ($\text{IQR} = Q_3 - Q_1$).
    pub iqr: f64,
    /// Valor mínimo observado.
    pub min: f64,
    /// Valor máximo observado.
    pub max: f64,
}

/// Classificação qualitativa da consistência interna (George & Mallery, 2003).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReliabilityLevel {
    /// $\alpha \ge 0.90$
    Excellent,
    /// $0.80 \le \alpha < 0.90$
    Good,
    /// $0.70 \le \alpha < 0.80$
    Acceptable,
    /// $0.60 \le \alpha < 0.70$
    Questionable,
    /// $0.50 \le \alpha < 0.60$
    Poor,
    /// $\alpha < 0.50$
    Unacceptable,
}

impl ReliabilityLevel {
    /// Classifica o valor de Alfa de Cronbach segundo a escala de George & Mallery (2003).
    #[must_use]
    pub fn from_alpha(alpha: f64) -> Self {
        if alpha >= 0.90 {
            Self::Excellent
        } else if alpha >= 0.80 {
            Self::Good
        } else if alpha >= 0.70 {
            Self::Acceptable
        } else if alpha >= 0.60 {
            Self::Questionable
        } else if alpha >= 0.50 {
            Self::Poor
        } else {
            Self::Unacceptable
        }
    }

    /// Retorna o rótulo curto localizado da faixa de confiabilidade (`pt-BR`, `en`, `es`).
    #[must_use]
    pub const fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::Excellent => translate(locale, "Excelente", "Excellent", "Excelente"),
            Self::Good => translate(locale, "Boa", "Good", "Buena"),
            Self::Acceptable => translate(locale, "Aceitável", "Acceptable", "Aceptable"),
            Self::Questionable => translate(locale, "Questionável", "Questionable", "Cuestionable"),
            Self::Poor => translate(locale, "Fraca", "Poor", "Deficiente"),
            Self::Unacceptable => translate(locale, "Inaceitável", "Unacceptable", "Inaceptable"),
        }
    }

    /// Retorna a interpretação qualitativa completa no idioma solicitado (`pt-BR`, `en`, `es`).
    #[must_use]
    pub const fn interpretation(self, locale: Locale) -> &'static str {
        match self {
            Self::Excellent => translate(
                locale,
                "Consistência interna excelente (α ≥ 0,90). Avalie eventual redundância entre itens.",
                "Excellent internal consistency (α ≥ 0.90). Check whether any items are redundant.",
                "Consistencia interna excelente (α ≥ 0,90). Evalúe posible redundancia entre ítems.",
            ),
            Self::Good => translate(
                locale,
                "Consistência interna boa (0,80 ≤ α < 0,90), adequada para pesquisa científica.",
                "Good internal consistency (0.80 ≤ α < 0.90), suitable for scientific research.",
                "Buena consistencia interna (0,80 ≤ α < 0,90), adecuada para investigación científica.",
            ),
            Self::Acceptable => translate(
                locale,
                "Consistência interna aceitável (0,70 ≤ α < 0,80) para escalas exploratórias e TCP.",
                "Acceptable internal consistency (0.70 ≤ α < 0.80) for exploratory and TPB scales.",
                "Consistencia interna aceptable (0,70 ≤ α < 0,80) para escalas exploratorias y TCP.",
            ),
            Self::Questionable => translate(
                locale,
                "Consistência interna questionável (0,60 ≤ α < 0,70). Revise a formulação dos itens.",
                "Questionable internal consistency (0.60 ≤ α < 0.70). Review item wording and polarity.",
                "Consistencia interna cuestionable (0,60 ≤ α < 0,70). Revise la redacción de los ítems.",
            ),
            Self::Poor => translate(
                locale,
                "Consistência interna fraca (0,50 ≤ α < 0,60). Os itens podem não medir um único construto.",
                "Poor internal consistency (0.50 ≤ α < 0.60). Items may not measure a single construct.",
                "Consistencia interna deficiente (0,50 ≤ α < 0,60). Los ítems pueden no medir un único constructo.",
            ),
            Self::Unacceptable => translate(
                locale,
                "Consistência interna inaceitável (α < 0,50). Verifique itens invertidos ou reformule a escala.",
                "Unacceptable internal consistency (α < 0.50). Check reverse-coded items or redesign the scale.",
                "Consistencia interna inaceptable (α < 0,50). Verifique ítems invertidos o rediseñe la escala.",
            ),
        }
    }
}

/// Resultado completo da análise de consistência interna via Alfa de Cronbach.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct CronbachAlphaResult {
    /// Coeficiente Alfa de Cronbach ($\alpha \le 1.0$).
    pub alpha: f64,
    /// Número de itens na escala ($k$).
    pub num_items: usize,
    /// Número de respondentes ($n$).
    pub num_respondents: usize,
    /// Soma das variâncias amostrais individuais dos itens ($\sum \sigma_i^2$).
    pub sum_item_variances: f64,
    /// Variância amostral do escore total ($\sigma_T^2$).
    pub total_score_variance: f64,
    /// Classificação qualitativa de confiabilidade.
    pub reliability: ReliabilityLevel,
}

impl CronbachAlphaResult {
    /// Retorna a interpretação qualitativa localizada (`pt-BR`, `en`, `es`).
    #[must_use]
    pub const fn interpretation(&self, locale: Locale) -> &'static str {
        self.reliability.interpretation(locale)
    }
}

/// Calcula o percentil `p` ($p \in [0.0, 1.0]$) sobre um slice já ordenado (interpolação linear R tipo 7).
fn quantile_sorted(sorted: &[f64], p: f64) -> f64 {
    let n = sorted.len();
    if n == 1 {
        return sorted[0];
    }
    let idx = p * ((n - 1) as f64);
    let lower = idx.floor() as usize;
    let upper = idx.ceil() as usize;
    let weight = idx - (lower as f64);
    sorted[lower] + weight * (sorted[upper] - sorted[lower])
}

/// Calcula a variância amostral (divisor $n - 1$) assumindo $n \ge 2$ e valores finitos.
fn sample_variance(values: &[f64]) -> f64 {
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let sum_sq = values.iter().map(|&v| (v - mean).powi(2)).sum::<f64>();
    sum_sq / (n - 1.0)
}

/// Valida se todos os valores de um slice são finitos.
fn validate_all_finite(values: &[f64], label: &str) -> Result<(), PortError> {
    if values.iter().any(|v| !v.is_finite()) {
        return Err(PortError::ValidationError(format!(
            "Série '{label}' contém valores não finitos (NaN ou Infinito)."
        )));
    }
    Ok(())
}

/// Calcula estatísticas descritivas completas (`n`, `mean`, `std_dev`, `median`, `q1`, `q3`, `iqr`, `min`, `max`).
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se `values` estiver vazio ou contiver `NaN`/`Inf`.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::analytics::survey::compute_descriptive_stats;
///
/// let stats = compute_descriptive_stats(&[1.0, 2.0, 3.0, 4.0, 5.0]).unwrap();
/// assert_eq!(stats.n, 5);
/// assert!((stats.mean - 3.0).abs() < 1e-12);
/// assert!((stats.median - 3.0).abs() < 1e-12);
/// assert!((stats.q1 - 2.0).abs() < 1e-12);
/// assert!((stats.q3 - 4.0).abs() < 1e-12);
/// assert!((stats.iqr - 2.0).abs() < 1e-12);
/// ```
pub fn compute_descriptive_stats(values: &[f64]) -> Result<DescriptiveStats, PortError> {
    if values.is_empty() {
        return Err(PortError::ValidationError(
            "Não é possível calcular estatísticas descritivas de um vetor vazio.".to_string(),
        ));
    }
    validate_all_finite(values, "values")?;

    let n = values.len();
    let mean = values.iter().sum::<f64>() / (n as f64);
    let std_dev = if n == 1 {
        0.0
    } else {
        sample_variance(values).sqrt()
    };

    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);

    let min = sorted[0];
    let max = sorted[n - 1];
    let q1 = quantile_sorted(&sorted, 0.25);
    let median = quantile_sorted(&sorted, 0.50);
    let q3 = quantile_sorted(&sorted, 0.75);
    let iqr = q3 - q1;

    Ok(DescriptiveStats {
        n,
        mean,
        std_dev,
        median,
        q1,
        q3,
        iqr,
        min,
        max,
    })
}

/// Calcula o **Alfa de Cronbach** ($\alpha$) para uma matriz de itens Likert/TCP.
///
/// Cada elemento de `items` representa uma coluna de item (ex.: `item_1`, `item_2`, ..., `item_k`),
/// onde cada vetor possui comprimento $n$ correspondente aos respondentes.
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se:
/// - `items.len() < 2` ($k < 2$);
/// - houver menos de 2 respondentes ($n < 2$);
/// - os itens tiverem comprimentos distintos;
/// - houver valores não finitos;
/// - a variância do escore total $\sigma_T^2$ for zero.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::analytics::survey::{ReliabilityLevel, compute_cronbach_alpha};
/// use brhealth_core::domain::i18n::Locale;
///
/// let items = vec![
///     vec![1.0, 2.0, 3.0, 4.0, 5.0],
///     vec![1.0, 2.0, 3.0, 4.0, 5.0],
///     vec![2.0, 2.0, 3.0, 4.0, 5.0],
/// ];
/// let res = compute_cronbach_alpha(&items).unwrap();
/// assert!(res.alpha > 0.95 && res.alpha <= 1.0);
/// assert_eq!(res.reliability, ReliabilityLevel::Excellent);
/// assert!(!res.interpretation(Locale::PtBr).is_empty());
/// ```
pub fn compute_cronbach_alpha(items: &[Vec<f64>]) -> Result<CronbachAlphaResult, PortError> {
    let k = items.len();
    if k < 2 {
        return Err(PortError::ValidationError(
            "Alfa de Cronbach requer pelo menos 2 itens (k >= 2).".to_string(),
        ));
    }

    let n = items[0].len();
    if n < 2 {
        return Err(PortError::ValidationError(
            "Alfa de Cronbach requer pelo menos 2 respondentes (n >= 2).".to_string(),
        ));
    }

    for (idx, item) in items.iter().enumerate() {
        if item.len() != n {
            return Err(PortError::ValidationError(format!(
                "Item {idx} possui {} respondentes, esperado {n}.",
                item.len()
            )));
        }
        validate_all_finite(item, "item")?;
    }

    let sum_item_variances: f64 = items.iter().map(|col| sample_variance(col)).sum();

    let mut totals = vec![0.0_f64; n];
    for item in items {
        for (j, &val) in item.iter().enumerate() {
            totals[j] += val;
        }
    }

    let total_score_variance = sample_variance(&totals);
    if total_score_variance <= f64::EPSILON {
        return Err(PortError::ValidationError(
            "Variância do escore total é zero; Alfa de Cronbach é indefinido.".to_string(),
        ));
    }

    let k_f = k as f64;
    let raw_alpha = (k_f / (k_f - 1.0)) * (1.0 - (sum_item_variances / total_score_variance));
    // Proteção contra erro de arredondamento IEEE-754 acima de 1.0
    let alpha = raw_alpha.min(1.0);

    Ok(CronbachAlphaResult {
        alpha,
        num_items: k,
        num_respondents: n,
        sum_item_variances,
        total_score_variance,
        reliability: ReliabilityLevel::from_alpha(alpha),
    })
}

/// Calcula o coeficiente de correlação linear de **Pearson** ($r \in [-1, 1]$).
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se os vetores tiverem comprimentos distintos,
/// menos de 2 observações, valores não finitos ou variância nula em uma das séries.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::analytics::survey::compute_pearson_r;
///
/// let r = compute_pearson_r(&[1.0, 2.0, 3.0, 4.0], &[2.0, 4.0, 6.0, 8.0]).unwrap();
/// assert!((r - 1.0).abs() < 1e-12);
/// ```
pub fn compute_pearson_r(x: &[f64], y: &[f64]) -> Result<f64, PortError> {
    if x.len() != y.len() {
        return Err(PortError::ValidationError(format!(
            "Vetores x ({}) e y ({}) devem possuir o mesmo comprimento.",
            x.len(),
            y.len()
        )));
    }
    if x.len() < 2 {
        return Err(PortError::ValidationError(
            "Correlação de Pearson requer pelo menos 2 pares de observações.".to_string(),
        ));
    }
    validate_all_finite(x, "x")?;
    validate_all_finite(y, "y")?;

    let n = x.len() as f64;
    let mean_x = x.iter().sum::<f64>() / n;
    let mean_y = y.iter().sum::<f64>() / n;

    let mut cov = 0.0_f64;
    let mut var_x = 0.0_f64;
    let mut var_y = 0.0_f64;

    for (&xi, &yi) in x.iter().zip(y.iter()) {
        let dx = xi - mean_x;
        let dy = yi - mean_y;
        cov += dx * dy;
        var_x += dx * dx;
        var_y += dy * dy;
    }

    if var_x <= 0.0 || var_y <= 0.0 {
        return Err(PortError::ValidationError(
            "Correlação indefinida quando uma das variáveis possui variância nula.".to_string(),
        ));
    }

    let denom = (var_x * var_y).sqrt();
    if denom == 0.0 || !denom.is_finite() {
        return Err(PortError::ValidationError(
            "Denominador inválido no cálculo da correlação de Pearson.".to_string(),
        ));
    }

    Ok((cov / denom).clamp(-1.0, 1.0))
}

/// Converte um vetor de valores finitos em postos médios 1-based (*tie-averaged midranks*).
fn compute_midranks(values: &[f64]) -> Vec<f64> {
    let n = values.len();
    let mut indexed: Vec<(usize, f64)> = values.iter().copied().enumerate().collect();
    indexed.sort_by(|a, b| a.1.total_cmp(&b.1));

    let mut ranks = vec![0.0_f64; n];
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && indexed[j].1 == indexed[i].1 {
            j += 1;
        }
        // Postos 1-based de (i + 1) até j -> média = (i + 1 + j) / 2.0
        let avg_rank = ((i + 1 + j) as f64) / 2.0;
        for &(orig_idx, _) in &indexed[i..j] {
            ranks[orig_idx] = avg_rank;
        }
        i = j;
    }

    ranks
}

/// Calcula o coeficiente de correlação por postos de **Spearman** ($\rho \in [-1, 1]$) com
/// tratamento exato de empates via postos médios (*tie-averaging ranks*).
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se os vetores tiverem comprimentos distintos,
/// menos de 2 observações, valores não finitos ou todos os valores forem empatados em uma série.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::analytics::survey::compute_spearman_rho;
///
/// // Relação monotônica não linear com empate
/// let x = [1.0, 2.0, 2.0, 4.0, 5.0];
/// let y = [10.0, 20.0, 20.0, 100.0, 1000.0];
/// let rho = compute_spearman_rho(&x, &y).unwrap();
/// assert!((rho - 1.0).abs() < 1e-12);
/// ```
pub fn compute_spearman_rho(x: &[f64], y: &[f64]) -> Result<f64, PortError> {
    if x.len() != y.len() {
        return Err(PortError::ValidationError(format!(
            "Vetores x ({}) e y ({}) devem possuir o mesmo comprimento.",
            x.len(),
            y.len()
        )));
    }
    if x.len() < 2 {
        return Err(PortError::ValidationError(
            "Correlação de Spearman requer pelo menos 2 pares de observações.".to_string(),
        ));
    }
    validate_all_finite(x, "x")?;
    validate_all_finite(y, "y")?;

    let ranks_x = compute_midranks(x);
    let ranks_y = compute_midranks(y);
    compute_pearson_r(&ranks_x, &ranks_y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn test_descriptive_stats_canonical() {
        let stats = compute_descriptive_stats(&[10.0, 2.0, 8.0, 4.0, 6.0]).unwrap();
        assert_eq!(stats.n, 5);
        assert!((stats.mean - 6.0).abs() < 1e-12);
        assert!((stats.std_dev - 10.0_f64.sqrt()).abs() < 1e-12);
        assert!((stats.min - 2.0).abs() < 1e-12);
        assert!((stats.q1 - 4.0).abs() < 1e-12);
        assert!((stats.median - 6.0).abs() < 1e-12);
        assert!((stats.q3 - 8.0).abs() < 1e-12);
        assert!((stats.iqr - 4.0).abs() < 1e-12);
        assert!((stats.max - 10.0).abs() < 1e-12);

        // Amostra unitária
        let single = compute_descriptive_stats(&[42.0]).unwrap();
        assert_eq!(single.std_dev, 0.0);
        assert_eq!(single.iqr, 0.0);

        // Erros
        assert!(compute_descriptive_stats(&[]).is_err());
        assert!(compute_descriptive_stats(&[1.0, f64::NAN]).is_err());
    }

    #[test]
    fn test_cronbach_alpha_and_trilingual_interpretations() {
        // Itens idênticos com variância positiva -> alpha == 1.0
        let perfect = vec![
            vec![1.0, 2.0, 3.0, 4.0, 5.0],
            vec![1.0, 2.0, 3.0, 4.0, 5.0],
            vec![1.0, 2.0, 3.0, 4.0, 5.0],
        ];
        let res = compute_cronbach_alpha(&perfect).unwrap();
        assert!((res.alpha - 1.0).abs() < 1e-12);
        assert_eq!(res.reliability, ReliabilityLevel::Excellent);

        // Todos os níveis possuem traduções não vazias em PT-BR, EN e ES
        for level in [
            ReliabilityLevel::Excellent,
            ReliabilityLevel::Good,
            ReliabilityLevel::Acceptable,
            ReliabilityLevel::Questionable,
            ReliabilityLevel::Poor,
            ReliabilityLevel::Unacceptable,
        ] {
            for locale in [Locale::PtBr, Locale::En, Locale::Es] {
                assert!(!level.label(locale).is_empty());
                assert!(!level.interpretation(locale).is_empty());
            }
        }

        // Validações de erro
        assert!(compute_cronbach_alpha(&[vec![1.0, 2.0]]).is_err()); // k < 2
        assert!(compute_cronbach_alpha(&[vec![1.0], vec![2.0]]).is_err()); // n < 2
        assert!(compute_cronbach_alpha(&[vec![1.0, 2.0], vec![1.0]]).is_err()); // tamanhos diferentes
        assert!(compute_cronbach_alpha(&[vec![3.0, 3.0], vec![4.0, 4.0]]).is_err());
        // variância total zero
    }

    #[test]
    fn test_pearson_and_spearman_with_ties() {
        let x = [1.0, 2.0, 2.0, 4.0];
        let y = [10.0, 20.0, 30.0, 40.0];
        let ranks_x = compute_midranks(&x);
        assert_eq!(ranks_x, vec![1.0, 2.5, 2.5, 4.0]);

        let rho = compute_spearman_rho(&x, &y).unwrap();
        // Midranks x = [1, 2.5, 2.5, 4], y = [1, 2, 3, 4] -> Pearson = 0.9486832980505138
        assert!((rho - 0.948_683_298_050_513_8).abs() < 1e-9);

        let r_neg = compute_pearson_r(&[1.0, 2.0, 3.0], &[6.0, 4.0, 2.0]).unwrap();
        assert!((r_neg + 1.0).abs() < 1e-12);

        // Erros
        assert!(compute_pearson_r(&[1.0, 1.0], &[1.0, 2.0]).is_err());
        assert!(compute_spearman_rho(&[1.0], &[1.0]).is_err());
    }

    proptest! {
        #[test]
        fn prop_descriptive_stats_ordering(values in prop::collection::vec(-1e6f64..1e6f64, 1..100)) {
            let s = compute_descriptive_stats(&values).unwrap();
            prop_assert!(s.min <= s.q1 + 1e-9);
            prop_assert!(s.q1 <= s.median + 1e-9);
            prop_assert!(s.median <= s.q3 + 1e-9);
            prop_assert!(s.q3 <= s.max + 1e-9);
            prop_assert!(s.std_dev >= 0.0);
            prop_assert!((s.iqr - (s.q3 - s.q1)).abs() < 1e-9);
        }

        #[test]
        fn prop_pearson_and_spearman_bounded(
            pairs in prop::collection::vec((-1000.0f64..1000.0f64, -1000.0f64..1000.0f64), 3..60)
        ) {
            let x: Vec<f64> = pairs.iter().map(|p| p.0).collect();
            let y: Vec<f64> = pairs.iter().map(|p| p.1).collect();

            if let Ok(r) = compute_pearson_r(&x, &y) {
                prop_assert!((-1.0..=1.0).contains(&r));
                let r_sym = compute_pearson_r(&y, &x).unwrap();
                prop_assert!((r - r_sym).abs() < 1e-10);
            }
            if let Ok(rho) = compute_spearman_rho(&x, &y) {
                prop_assert!((-1.0..=1.0).contains(&rho));
                let rho_sym = compute_spearman_rho(&y, &x).unwrap();
                prop_assert!((rho - rho_sym).abs() < 1e-10);
            }
        }

        #[test]
        fn prop_cronbach_alpha_at_most_one(
            k in 2usize..=6,
            n in 4usize..=25,
            seed_vals in prop::collection::vec(1u8..=5u8, 150)
        ) {
            let mut items = Vec::with_capacity(k);
            for i in 0..k {
                let mut col = Vec::with_capacity(n);
                for j in 0..n {
                    col.push(f64::from(seed_vals[(i * n + j) % seed_vals.len()]));
                }
                items.push(col);
            }
            if let Ok(res) = compute_cronbach_alpha(&items) {
                prop_assert!(res.alpha <= 1.0 + 1e-12);
                prop_assert!(res.alpha.is_finite());
            }
        }
    }
}
