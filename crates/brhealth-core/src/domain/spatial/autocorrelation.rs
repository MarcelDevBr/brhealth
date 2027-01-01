// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Estatística Espacial: Suavização Bayesiana Empírica Global (Marshall) e Índice de Moran Global ($I$)
//!
//! Este módulo puro do núcleo de domínio (`domain/spatial`) fornece algoritmos clássicos de
//! epidemiologia espacial e análise de áreas para estabilização de taxas municipais e detecção
//! de dependência espacial, sem dependências de I/O ou runtime assíncrono:
//!
//! 1. **Estimador Bayesiano Empírico Global de Marshall (1991)**: estabiliza taxas brutas em
//!    municípios com populações reduzidas (problema dos pequenos números) encolhendo-as na direção
//!    da taxa média global de forma inversamente proporcional ao tamanho populacional.
//! 2. **Índice Global de Autocorrelação Espacial de Moran ($I$)**: quantifica o grau de
//!    agrupamento (*clustering*), aleatoriedade ou dispersão de um indicador epidemiológico em
//!    uma matriz de contiguidade/vizinhança, com interpretação trilíngue (`pt-BR`, `en`, `es`).
//!
//! # Formulações Matemáticas
//!
//! ## 1. Suavização Bayesiana Empírica Global (Marshall, 1991)
//!
//! Sejam $N$ unidades espaciais (ex.: municípios) com $O_i \in \mathbb{N}_0$ eventos observados e
//! população exposta $n_i \in \mathbb{N}_{>0}$ para $i = 1, \dots, N$. A taxa bruta não escalada
//! é $r_i = O_i / n_i$, a taxa média global ponderada (média *a priori*) é
//!
//! $$m = \frac{\sum_{i=1}^{N} O_i}{\sum_{i=1}^{N} n_i}, \qquad \bar{n} = \frac{1}{N}\sum_{i=1}^{N} n_i$$
//!
//! A variância amostral ponderada das taxas brutas e o estimador de momentos da variância
//! *a priori* $A$ (truncado em zero) são dados por:
//!
//! $$s^2 = \frac{\sum_{i=1}^{N} n_i (r_i - m)^2}{\sum_{i=1}^{N} n_i}, \qquad
//!   A = \max\!\left(0,\; s^2 - \frac{m}{\bar{n}}\right)$$
//!
//! O fator de encolhimento (*shrinkage weight*) $w_i \in [0, 1]$ e a taxa suavizada escalada pelo
//! multiplicador $M > 0$ (ex.: $M = 100.000$) são:
//!
//! $$w_i = \begin{cases}
//!   \dfrac{A}{A + m / n_i} & \text{se } A + m / n_i > 0 \\
//!   0 & \text{caso contrário}
//! \end{cases}, \qquad
//! \hat{\theta}_i = \left(w_i \, r_i + (1 - w_i) \, m\right) \cdot M$$
//!
//! Para municípios populosos ($n_i \to \infty$), $w_i \to 1$ e $\hat{\theta}_i \to r_i M$; para
//! municípios pequenos, $w_i$ reduz-se e a estimativa é puxada em direção à média global $m M$.
//!
//! ## 2. Índice Global de Moran ($I$)
//!
//! Para um vetor de valores $x = (x_1, \dots, x_N)$ ($N \ge 4$) com média $\bar{x}$ e matriz de
//! pesos espaciais binária $w_{ij} \in \{0, 1\}$ ($w_{ii} = 0$, $W = \sum_{i=1}^{N}\sum_{j=1}^{N} w_{ij} > 0$):
//!
//! $$I = \frac{N}{W} \cdot \frac{\sum_{i=1}^{N} \sum_{j=1}^{N} w_{ij} (x_i - \bar{x})(x_j - \bar{x})}{\sum_{i=1}^{N} (x_i - \bar{x})^2}$$
//!
//! Sob a hipótese nula de aleatoriedade espacial completa, o valor esperado do índice é:
//!
//! $$E[I] = -\frac{1}{N - 1}$$
//!
//! A decisão usa a variância sob **aleatorização** (Cliff & Ord, 1981). Com $z_i = x_i - \bar{x}$,
//! $S_0 = W$, $S_1 = \tfrac{1}{2}\sum_i\sum_j (w_{ij} + w_{ji})^2$,
//! $S_2 = \sum_i (w_{i\cdot} + w_{\cdot i})^2$ e $b_2 = N \sum_i z_i^4 / (\sum_i z_i^2)^2$:
//!
//! $$E[I^2] = \frac{N\left[(N^2 - 3N + 3)S_1 - N S_2 + 3S_0^2\right]
//!   - b_2\left[(N^2 - N)S_1 - 2N S_2 + 6S_0^2\right]}{(N-1)(N-2)(N-3)S_0^2}$$
//!
//! $$Z = \frac{I - E[I]}{\sqrt{E[I^2] - E[I]^2}}, \qquad p = \operatorname{erfc}(|Z| / \sqrt{2})$$
//!
//! Só há agrupamento ou dispersão quando $p < 0{,}05$ (bilateral). A normal é uma aproximação
//! assintótica: com poucas áreas, confirme com teste de permutação. Os valores são conferidos nos
//! testes com a biblioteca independente `esda` (PySAL).
//!
//! # Referências
//!
//! - Marshall RJ. Mapping disease and mortality rates using empirical Bayes estimators.
//!   *Appl Stat* 1991;40(2):283-294.
//! - Moran PAP. Notes on continuous stochastic phenomena. *Biometrika* 1950;37(1-2):17-23.
//! - Cliff AD, Ord JK. *Spatial Processes: Models and Applications*. London: Pion, 1981.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::domain::i18n::{Locale, translate};
use crate::domain::ports::outbound::PortError;

/// Nível de significância bilateral para declarar agrupamento ou dispersão espacial.
pub const MORAN_SIGNIFICANCE_LEVEL: f64 = 0.05;

/// Função erro complementar para $x \ge 0$: série de Taylor até 2 e fração contínua acima.
fn erfc(x: f64) -> f64 {
    if x < 2.0 {
        let mut term = x;
        let mut sum = x;
        let mut k = 0.0_f64;
        while term.abs() > 1e-17 * sum.abs() {
            k += 1.0;
            term *= -x * x / k;
            sum += term / (2.0 * k + 1.0);
        }
        return 1.0 - sum * std::f64::consts::FRAC_2_SQRT_PI;
    }
    // erfc(x) = exp(-x²)/√π · 1/(x + (1/2)/(x + 1/(x + (3/2)/(x + ...))))
    let tail = (1..=200)
        .rev()
        .fold(x, |acc, k| x + (f64::from(k) / 2.0) / acc);
    (-x * x).exp() * std::f64::consts::FRAC_2_SQRT_PI / 2.0 / tail
}

/// Aplica a Suavização Bayesiana Empírica Global de Marshall (1991) a taxas epidemiológicas.
///
/// Estabiliza taxas brutas de eventos em unidades espaciais heterogêneas (ex.: municípios),
/// encolhendo estimativas ruidosas de pequenas populações em direção à média global ponderada.
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se:
/// - `events` e `populations` tiverem comprimentos diferentes ou forem vazios;
/// - qualquer população for igual a zero;
/// - `multiplier` não for finito ou for menor ou igual a zero.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::spatial::autocorrelation::empirical_bayes_smooth;
///
/// // Município pequeno com taxa bruta extrema (10/1000 = 1000/100k) vs grande (50/100_000 = 50/100k)
/// let events = [10, 50, 60, 45];
/// let pops = [1_000, 100_000, 100_000, 100_000];
/// let smoothed = empirical_bayes_smooth(&events, &pops, 100_000.0).unwrap();
///
/// // A taxa do município pequeno é puxada fortemente em direção à média global,
/// // enquanto os municípios populosos permanecem próximos de suas taxas brutas.
/// assert!(smoothed[0] < 1000.0);
/// assert!((smoothed[1] - 50.0).abs() < 15.0);
/// ```
pub fn empirical_bayes_smooth(
    events: &[u64],
    populations: &[u64],
    multiplier: f64,
) -> Result<Vec<f64>, PortError> {
    if events.is_empty() || populations.is_empty() {
        return Err(PortError::ValidationError(
            "Os vetores de eventos e populações não podem ser vazios.".to_string(),
        ));
    }
    if events.len() != populations.len() {
        return Err(PortError::ValidationError(format!(
            "Os vetores de eventos ({}) e populações ({}) devem possuir o mesmo comprimento.",
            events.len(),
            populations.len()
        )));
    }
    if !multiplier.is_finite() || multiplier <= 0.0 {
        return Err(PortError::ValidationError(format!(
            "O multiplicador deve ser finito e estritamente positivo, recebido: {multiplier}"
        )));
    }
    if let Some((idx, _)) = populations.iter().enumerate().find(|&(_, &p)| p == 0) {
        return Err(PortError::ValidationError(format!(
            "A população na posição {idx} deve ser estritamente maior que zero."
        )));
    }

    let n_areas = events.len() as f64;
    let total_events: f64 = events.iter().map(|&e| e as f64).sum();
    let total_pop: f64 = populations.iter().map(|&p| p as f64).sum();

    let global_mean_rate = total_events / total_pop;
    let mean_pop = total_pop / n_areas;

    let weighted_var_num: f64 = events
        .iter()
        .zip(populations.iter())
        .map(|(&e, &p)| {
            let pop_f = p as f64;
            let crude = (e as f64) / pop_f;
            let diff = crude - global_mean_rate;
            pop_f * diff * diff
        })
        .sum();
    let sample_var = weighted_var_num / total_pop;

    let prior_var = (sample_var - (global_mean_rate / mean_pop)).max(0.0);

    let smoothed = events
        .iter()
        .zip(populations.iter())
        .map(|(&e, &p)| {
            let pop_f = p as f64;
            let crude = (e as f64) / pop_f;
            let denom = prior_var + (global_mean_rate / pop_f);
            let weight = if denom > 0.0 { prior_var / denom } else { 0.0 };
            let eb_rate = (weight * crude) + ((1.0 - weight) * global_mean_rate);
            eb_rate * multiplier
        })
        .collect();

    Ok(smoothed)
}

/// Classificação qualitativa do padrão de autocorrelação espacial segundo o Índice de Moran ($I$).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpatialClustering {
    /// Autocorrelação espacial positiva e significativa ($I > E[I]$, $p < 0{,}05$): áreas vizinhas tendem a valores semelhantes (*clusters*).
    PositiveClustering,
    /// Distribuição espacial compatível com aleatoriedade ($p \ge 0{,}05$).
    Random,
    /// Autocorrelação espacial negativa e significativa ($I < E[I]$, $p < 0{,}05$): áreas vizinhas tendem a valores opostos (dispersão/xadrez).
    Dispersion,
}

impl SpatialClustering {
    /// Retorna o rótulo curto localizado do padrão espacial (`pt-BR`, `en`, `es`).
    #[must_use]
    pub const fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::PositiveClustering => translate(
                locale,
                "Agrupamento Positivo",
                "Positive Clustering",
                "Agrupamiento Positivo",
            ),
            Self::Random => translate(locale, "Aleatório", "Random", "Aleatorio"),
            Self::Dispersion => translate(locale, "Dispersão", "Dispersion", "Dispersión"),
        }
    }
}

/// Resultado do cálculo do Índice Global de Autocorrelação Espacial de Moran ($I$).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct MoransIResult {
    /// Valor observado do Índice Global de Moran ($I$).
    pub morans_i: f64,
    /// Valor esperado sob aleatoriedade espacial completa ($E[I] = -1 / (N - 1)$).
    pub expected_i: f64,
    /// Número de unidades espaciais avaliadas ($N$).
    pub n: usize,
    /// Soma total dos pesos espaciais ($W = \sum_i \sum_{j \neq i} w_{ij}$).
    pub total_weight: f64,
    /// Estatística $Z$ sob aleatorização; `None` se a variância for nula (ex.: grafo completo).
    pub z_score: Option<f64>,
    /// Valor-p bilateral pela aproximação normal; `None` se `z_score` for `None`.
    pub p_value: Option<f64>,
    /// Classificação qualitativa do padrão espacial.
    pub pattern: SpatialClustering,
}

impl MoransIResult {
    /// Gera interpretação em linguagem acessível do Índice Global de Moran (`pt-BR`, `en`, `es`).
    ///
    /// # Exemplos
    ///
    /// ```
    /// use brhealth_core::domain::i18n::Locale;
    /// use brhealth_core::domain::spatial::autocorrelation::{
    ///     SpatialClustering, compute_global_morans_i,
    /// };
    ///
    /// // 12 áreas em linha, metade alta e metade baixa -> agrupamento espacial positivo
    /// let values: Vec<f64> = (0..12).map(|i| if i < 6 { 10.0 } else { 0.0 }).collect();
    /// let neighbors: Vec<Vec<usize>> = (0..12_usize)
    ///     .map(|i| [i.checked_sub(1), (i < 11).then_some(i + 1)].into_iter().flatten().collect())
    ///     .collect();
    /// let res = compute_global_morans_i(&values, &neighbors).unwrap();
    /// assert_eq!(res.pattern, SpatialClustering::PositiveClustering);
    /// assert!(res.interpret(Locale::En).contains("Positive spatial clustering"));
    /// ```
    #[must_use]
    pub fn interpret(&self, locale: Locale) -> String {
        let p = self
            .p_value
            .map_or_else(|| "p = n/a".to_string(), |p| format!("p = {p:.3}"));
        match self.pattern {
            SpatialClustering::PositiveClustering => match locale {
                Locale::PtBr => format!(
                    "Agrupamento espacial positivo detectado (I de Moran = {:.3}; E[I] = {:.3}; {p}): áreas vizinhas apresentam valores semelhantes.",
                    self.morans_i, self.expected_i,
                ),
                Locale::En => format!(
                    "Positive spatial clustering detected (Moran's I = {:.3}; E[I] = {:.3}; {p}): neighboring areas exhibit similar values.",
                    self.morans_i, self.expected_i,
                ),
                Locale::Es => format!(
                    "Agrupamiento espacial positivo detectado (I de Moran = {:.3}; E[I] = {:.3}; {p}): las áreas vecinas presentan valores similares.",
                    self.morans_i, self.expected_i,
                ),
            },
            SpatialClustering::Random => match locale {
                Locale::PtBr => format!(
                    "Padrão espacial compatível com aleatoriedade (I de Moran = {:.3}; E[I] = {:.3}; {p}): sem evidência de agrupamento ou dispersão.",
                    self.morans_i, self.expected_i,
                ),
                Locale::En => format!(
                    "Spatial pattern consistent with randomness (Moran's I = {:.3}; E[I] = {:.3}; {p}): no clear clustering or dispersion.",
                    self.morans_i, self.expected_i,
                ),
                Locale::Es => format!(
                    "Patrón espacial compatible con aleatoriedad (I de Moran = {:.3}; E[I] = {:.3}; {p}): sin evidencia de agrupamiento o dispersión.",
                    self.morans_i, self.expected_i,
                ),
            },
            SpatialClustering::Dispersion => match locale {
                Locale::PtBr => format!(
                    "Dispersão espacial (autocorrelação negativa) detectada (I de Moran = {:.3}; E[I] = {:.3}; {p}): áreas vizinhas apresentam valores contrastantes.",
                    self.morans_i, self.expected_i,
                ),
                Locale::En => format!(
                    "Spatial dispersion (negative autocorrelation) detected (Moran's I = {:.3}; E[I] = {:.3}; {p}): neighboring areas exhibit contrasting values.",
                    self.morans_i, self.expected_i,
                ),
                Locale::Es => format!(
                    "Dispersión espacial (autocorrelación negativa) detectada (I de Moran = {:.3}; E[I] = {:.3}; {p}): las áreas vecinas presentan valores contrastantes.",
                    self.morans_i, self.expected_i,
                ),
            },
        }
    }
}

/// Calcula o Índice Global de Autocorrelação Espacial de Moran ($I$).
///
/// Utiliza pesos binários ($w_{ij} = 1$ para cada vizinho $j \in \text{neighbors}[i]$ com
/// $j \neq i$, e $w_{ii} = 0$; vizinhos repetidos contam uma vez).
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se:
/// - `values.len() < 4` (a variância sob aleatorização exige $N \ge 4$) ou `values.len() != neighbors.len()`;
/// - qualquer valor em `values` não for finito (`NaN` ou infinito);
/// - qualquer índice de vizinho estiver fora dos limites `0..values.len()`;
/// - não houver nenhuma aresta de vizinhança válida ($W = 0$);
/// - todos os valores forem constantes (denominador $\sum_i (x_i - \bar{x})^2 = 0$).
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::spatial::autocorrelation::{
///     SpatialClustering, compute_global_morans_i,
/// };
///
/// // Quatro áreas alternadas: I é negativo, mas a amostra é pequena demais para concluir
/// let values = [10.0, 0.0, 10.0, 0.0];
/// let neighbors = vec![vec![1], vec![0, 2], vec![1, 3], vec![2]];
/// let res = compute_global_morans_i(&values, &neighbors).unwrap();
/// assert!(res.morans_i < 0.0);
/// assert!(res.p_value.unwrap() > 0.05);
/// assert_eq!(res.pattern, SpatialClustering::Random);
/// ```
pub fn compute_global_morans_i(
    values: &[f64],
    neighbors: &[Vec<usize>],
) -> Result<MoransIResult, PortError> {
    let n = values.len();
    if n < 4 {
        return Err(PortError::ValidationError(
            "O Índice Global de Moran exige pelo menos 4 unidades espaciais.".to_string(),
        ));
    }
    if neighbors.len() != n {
        return Err(PortError::ValidationError(format!(
            "Comprimento da lista de vizinhos ({}) difere do vetor de valores ({n}).",
            neighbors.len()
        )));
    }
    if let Some((idx, _)) = values.iter().enumerate().find(|&(_, v)| !v.is_finite()) {
        return Err(PortError::ValidationError(format!(
            "Valor não finito encontrado na posição {idx} para o cálculo do Índice de Moran."
        )));
    }

    let n_f = n as f64;
    let mean = values.iter().sum::<f64>() / n_f;
    let deviations: Vec<f64> = values.iter().map(|&v| v - mean).collect();
    let denominator: f64 = deviations.iter().map(|&d| d * d).sum();

    if denominator <= 0.0 {
        return Err(PortError::ValidationError(
            "Variância nula nos valores observados: o Índice de Moran é indefinido para campos constantes."
                .to_string(),
        ));
    }

    let mut numerator = 0.0_f64;
    let mut edges: HashSet<(usize, usize)> = HashSet::new();

    for (i, nbrs) in neighbors.iter().enumerate() {
        for &j in nbrs {
            if j >= n {
                return Err(PortError::ValidationError(format!(
                    "Índice de vizinho inválido ({j}) para unidade espacial {i} (N = {n})."
                )));
            }
            if j != i && edges.insert((i, j)) {
                numerator += deviations[i] * deviations[j];
            }
        }
    }
    let total_weight = edges.len() as f64;

    if total_weight <= 0.0 {
        return Err(PortError::ValidationError(
            "A matriz de vizinhança não contém arestas válidas (W = 0).".to_string(),
        ));
    }

    let morans_i = (n_f / total_weight) * (numerator / denominator);
    let expected_i = -1.0 / (n_f - 1.0);

    // Momentos sob aleatorização (Cliff & Ord, 1981)
    let mut degree = vec![0.0_f64; n];
    let mut s1 = 0.0_f64;
    for &(i, j) in &edges {
        degree[i] += 1.0;
        degree[j] += 1.0;
        // (w_ij + w_ji)² / 2 somado nos dois sentidos: 2 por sentido se recíproco, 1 se não
        s1 += if edges.contains(&(j, i)) { 2.0 } else { 1.0 };
    }
    let s2: f64 = degree.iter().map(|d| d * d).sum();
    let s0_sq = total_weight * total_weight;
    let b2 = n_f * deviations.iter().map(|d| d.powi(4)).sum::<f64>() / (denominator * denominator);
    let second_moment = (n_f * ((n_f * n_f - 3.0 * n_f + 3.0) * s1 - n_f * s2 + 3.0 * s0_sq)
        - b2 * ((n_f * n_f - n_f) * s1 - 2.0 * n_f * s2 + 6.0 * s0_sq))
        / ((n_f - 1.0) * (n_f - 2.0) * (n_f - 3.0) * s0_sq);
    let variance = second_moment - expected_i * expected_i;

    let z_score = (variance > 1e-12).then(|| (morans_i - expected_i) / variance.sqrt());
    let p_value = z_score.map(|z| erfc(z.abs() / std::f64::consts::SQRT_2));

    let pattern = match (z_score, p_value) {
        (Some(z), Some(p)) if p < MORAN_SIGNIFICANCE_LEVEL => {
            if z > 0.0 {
                SpatialClustering::PositiveClustering
            } else {
                SpatialClustering::Dispersion
            }
        }
        _ => SpatialClustering::Random,
    };

    Ok(MoransIResult {
        morans_i,
        expected_i,
        n,
        total_weight,
        z_score,
        p_value,
        pattern,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn rook_grid_neighbors(rows: usize, cols: usize) -> Vec<Vec<usize>> {
        let mut adj = vec![Vec::new(); rows * cols];
        for r in 0..rows {
            for c in 0..cols {
                let idx = r * cols + c;
                if r > 0 {
                    adj[idx].push((r - 1) * cols + c);
                }
                if r + 1 < rows {
                    adj[idx].push((r + 1) * cols + c);
                }
                if c > 0 {
                    adj[idx].push(r * cols + (c - 1));
                }
                if c + 1 < cols {
                    adj[idx].push(r * cols + (c + 1));
                }
            }
        }
        adj
    }

    #[test]
    fn empirical_bayes_shrinks_small_pop_toward_global_mean_and_preserves_large_pop() {
        // 1 município minúsculo com taxa bruta extrema (500/100k) e 4 grandes (50, 100, 150, 200 /100k)
        let events = [5, 50, 100, 150, 200];
        let pops = [1_000, 100_000, 100_000, 100_000, 100_000];
        let mult = 100_000.0;

        let smoothed = empirical_bayes_smooth(&events, &pops, mult).unwrap();
        assert_eq!(smoothed.len(), 5);

        let global_mean =
            (events.iter().sum::<u64>() as f64 / pops.iter().sum::<u64>() as f64) * mult;
        let crude_small = (events[0] as f64 / pops[0] as f64) * mult;
        let crude_large = (events[4] as f64 / pops[4] as f64) * mult;

        // O município pequeno sofre encolhimento acentuado na direção da média global
        assert!(smoothed[0] < crude_small);
        assert!(smoothed[0] > global_mean);

        // O município grande fica muito mais próximo de sua taxa bruta que o município pequeno
        let shrink_small = (crude_small - smoothed[0]).abs() / (crude_small - global_mean).abs();
        let shrink_large = (crude_large - smoothed[4]).abs() / (crude_large - global_mean).abs();
        assert!(shrink_small > shrink_large);
    }

    #[test]
    fn empirical_bayes_collapses_to_global_mean_when_prior_variance_is_zero() {
        // Taxas idênticas => s^2 = 0 => A = 0 => w_i = 0 => todas as taxas suavizadas = média global
        let events = [10, 20, 30];
        let pops = [1_000, 2_000, 3_000];
        let smoothed = empirical_bayes_smooth(&events, &pops, 1_000.0).unwrap();
        for &rate in &smoothed {
            assert!((rate - 10.0).abs() < 1e-12);
        }
    }

    #[test]
    fn empirical_bayes_validates_inputs() {
        assert!(empirical_bayes_smooth(&[], &[], 100_000.0).is_err());
        assert!(empirical_bayes_smooth(&[1, 2], &[100], 100_000.0).is_err());
        assert!(empirical_bayes_smooth(&[1, 2], &[100, 0], 100_000.0).is_err());
        assert!(empirical_bayes_smooth(&[1, 2], &[100, 200], 0.0).is_err());
        assert!(empirical_bayes_smooth(&[1, 2], &[100, 200], f64::NAN).is_err());
    }

    #[test]
    fn morans_i_positive_for_clustered_grid_and_negative_for_checkerboard() {
        let neighbors = rook_grid_neighbors(4, 4);

        // Metade esquerda = 10, metade direita = 0 (forte agrupamento espacial positivo)
        let mut clustered = Vec::with_capacity(16);
        for _r in 0..4 {
            for c in 0..4 {
                clustered.push(if c < 2 { 10.0 } else { 0.0 });
            }
        }
        let res_pos = compute_global_morans_i(&clustered, &neighbors).unwrap();
        assert!(res_pos.morans_i > 0.5);
        assert!((res_pos.expected_i - (-1.0 / 15.0)).abs() < 1e-12);
        assert_eq!(res_pos.pattern, SpatialClustering::PositiveClustering);
        assert_eq!(res_pos.pattern.label(Locale::PtBr), "Agrupamento Positivo");
        assert!(
            res_pos
                .interpret(Locale::PtBr)
                .contains("Agrupamento espacial positivo")
        );
        assert!(
            res_pos
                .interpret(Locale::En)
                .contains("Positive spatial clustering")
        );
        assert!(
            res_pos
                .interpret(Locale::Es)
                .contains("Agrupamiento espacial positivo")
        );

        // Tabuleiro de xadrez alternado (forte dispersão / autocorrelação negativa I = -1.0)
        let mut checkerboard = Vec::with_capacity(16);
        for r in 0..4 {
            for c in 0..4 {
                checkerboard.push(if (r + c) % 2 == 0 { 10.0 } else { 0.0 });
            }
        }
        let res_neg = compute_global_morans_i(&checkerboard, &neighbors).unwrap();
        assert!((res_neg.morans_i - (-1.0)).abs() < 1e-12);
        assert_eq!(res_neg.pattern, SpatialClustering::Dispersion);
        assert_eq!(res_neg.pattern.label(Locale::Es), "Dispersión");
        assert!(
            res_neg
                .interpret(Locale::PtBr)
                .contains("Dispersão espacial")
        );
        assert!(res_neg.interpret(Locale::En).contains("Spatial dispersion"));
        assert!(
            res_neg
                .interpret(Locale::Es)
                .contains("Dispersión espacial")
        );
    }

    /// Valores de referência calculados com `esda` (PySAL), grade 5x5 com vizinhança de torre.
    #[test]
    fn morans_i_and_marshall_match_independent_implementation() {
        let neighbors = rook_grid_neighbors(5, 5);
        let gradient: Vec<f64> = (0..25).map(|i| f64::from(i / 5 + i % 5)).collect();
        let noise = [
            16.123, 2.333, 11.254, 8.297, 8.642, 9.353, 3.94, 9.304, 7.404, 19.969, 10.677, 8.942,
            9.156, 7.996, 6.835, 8.828, 11.446, 9.284, 12.873, 9.401, 10.073, 14.637, 11.635,
            8.484, 9.451,
        ];
        let cases: [(&[f64], f64, f64, f64, SpatialClustering); 2] = [
            (
                &gradient,
                0.75,
                5.357_330_260_175_873,
                8.446_065_193_544_8e-8,
                SpatialClustering::PositiveClustering,
            ),
            (
                &noise,
                -0.121_417_920_542_136_49,
                -0.573_182_083_375_722_4,
                0.566_521_414_166_154_3,
                SpatialClustering::Random,
            ),
        ];
        for (values, i, z, p, pattern) in cases {
            let res = compute_global_morans_i(values, &neighbors).unwrap();
            assert!((res.morans_i - i).abs() < 1e-12);
            assert!((res.z_score.unwrap() - z).abs() < 1e-9);
            assert!((res.p_value.unwrap() / p - 1.0).abs() < 1e-9);
            assert_eq!(res.pattern, pattern);
        }

        let eb = empirical_bayes_smooth(
            &[10, 50, 60, 45],
            &[1_000, 100_000, 100_000, 100_000],
            100_000.0,
        )
        .unwrap();
        for (got, want) in
            eb.iter()
                .zip([385.056_247_85, 50.088_063_49, 59.905_255_84, 45.179_467_31])
        {
            assert!((got - want).abs() < 1e-7);
        }
    }

    #[test]
    fn morans_i_random_pattern_when_near_expected_i() {
        // Grafo completo K_4: para qualquer vetor não-constante, I = -1/(N-1) = E[I] exatamente!
        let values = [1.0, 4.0, 9.0, 2.0];
        let neighbors = vec![vec![1, 2, 3], vec![0, 2, 3], vec![0, 1, 3], vec![0, 1, 2]];
        let res = compute_global_morans_i(&values, &neighbors).unwrap();
        assert!((res.morans_i - res.expected_i).abs() < 1e-12);
        assert_eq!(res.pattern, SpatialClustering::Random);
        assert!(res.p_value.is_none());
        assert_eq!(res.pattern.label(Locale::En), "Random");
        assert!(res.interpret(Locale::PtBr).contains("aleatoriedade"));
        assert!(res.interpret(Locale::En).contains("randomness"));
        assert!(res.interpret(Locale::Es).contains("aleatoriedad"));
    }

    #[test]
    fn morans_i_validates_inputs() {
        let chain = vec![vec![1], vec![0, 2], vec![1, 3], vec![2]];
        assert!(compute_global_morans_i(&[1.0], &[vec![]]).is_err());
        assert!(compute_global_morans_i(&[1.0, 2.0], &[vec![1]]).is_err());
        assert!(compute_global_morans_i(&[1.0, 2.0, 3.0], &[vec![1], vec![0], vec![0]]).is_err());
        assert!(compute_global_morans_i(&[1.0, 2.0, f64::NAN, 3.0], &chain).is_err());
        assert!(compute_global_morans_i(&[5.0; 4], &chain).is_err());
        assert!(compute_global_morans_i(&[1.0, 2.0, 3.0, 4.0], &vec![vec![]; 4]).is_err());
        assert!(compute_global_morans_i(&[1.0, 2.0, 3.0, 4.0], &vec![vec![4]; 4]).is_err());
    }

    proptest! {
        #[test]
        fn prop_empirical_bayes_lies_between_crude_and_global_mean(
            pairs in proptest::collection::vec((0u64..500u64, 100u64..500_000u64), 2..20),
            multiplier in 1.0f64..100_000.0f64,
        ) {
            let events: Vec<u64> = pairs.iter().map(|&(e, _)| e).collect();
            let pops: Vec<u64> = pairs.iter().map(|&(_, p)| p).collect();
            let smoothed = empirical_bayes_smooth(&events, &pops, multiplier).unwrap();

            let total_e: f64 = events.iter().map(|&e| e as f64).sum();
            let total_p: f64 = pops.iter().map(|&p| p as f64).sum();
            let global_mean = (total_e / total_p) * multiplier;

            for (i, &eb) in smoothed.iter().enumerate() {
                let crude = (events[i] as f64 / pops[i] as f64) * multiplier;
                let lo = crude.min(global_mean) - 1e-9;
                let hi = crude.max(global_mean) + 1e-9;
                prop_assert!(eb >= 0.0);
                prop_assert!(eb >= lo && eb <= hi);
            }
        }

        #[test]
        fn prop_morans_i_clustered_always_exceeds_checkerboard(
            low in -100.0f64..50.0f64,
            delta in 1.0f64..100.0f64,
        ) {
            let high = low + delta;
            let neighbors = rook_grid_neighbors(4, 4);

            let mut clustered = Vec::with_capacity(16);
            let mut checkerboard = Vec::with_capacity(16);
            for r in 0..4 {
                for c in 0..4 {
                    clustered.push(if c < 2 { high } else { low });
                    checkerboard.push(if (r + c) % 2 == 0 { high } else { low });
                }
            }

            let res_c = compute_global_morans_i(&clustered, &neighbors).unwrap();
            let res_a = compute_global_morans_i(&checkerboard, &neighbors).unwrap();
            prop_assert!(res_c.morans_i > 0.0);
            prop_assert!(res_a.morans_i < 0.0);
            prop_assert!(res_c.morans_i > res_a.morans_i);
        }
    }
}
