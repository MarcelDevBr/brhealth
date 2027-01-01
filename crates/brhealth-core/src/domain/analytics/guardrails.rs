// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Piloto Automático Bioestatístico & Intervalos de Confiança de Poisson/Byar (95%)
//!
//! Este módulo implementa proteções metodológicas automáticas (*biostatistical guardrails*)
//! e quantificação de incerteza para taxas epidemiológicas, evitando erros clássicos de
//! inferência em saúde coletiva (pequenos números, viés de estrutura etária, sub-registro
//! por causas mal definidas, dados ausentes, anos preliminares e falácia causal).
//!
//! # Formulação Matemática — Intervalo de Confiança de 95% de Poisson (Aproximação de Byar)
//!
//! Seja $O \in \mathbb{N}_0$ o número de eventos observados (ex.: óbitos, internações),
//! $P \in \mathbb{N}_{>0}$ a população exposta ao risco e $M > 0$ o multiplicador de escala
//! (canonicamente $M = 100.000$ habitantes). A taxa pontual é:
//!
//! $$R = \frac{O}{P} \cdot M$$
//!
//! Assumindo $O \sim \text{Poisson}(\lambda)$ e denotando $z = z_{0.975} \approx 1.9599639845$
//! o quantil da distribuição Normal padrão para $\alpha = 0.05$:
//!
//! - **Para $O = 0$ (limite exato bilateral de Poisson / $\chi^2$):**
//!   $$O_L = 0, \qquad O_U = -\ln\!\left(\frac{\alpha}{2}\right) = -\ln(0.025) \approx 3.6888794541$$
//!
//! - **Para $O \ge 1$ (Aproximação de Byar — Breslow & Day, 1987):**
//!   $$O_L = O \left(1 - \frac{1}{9O} - \frac{z}{3\sqrt{O}}\right)^3$$
//!   $$O_U = (O + 1) \left(1 - \frac{1}{9(O + 1)} + \frac{z}{3\sqrt{O + 1}}\right)^3$$
//!
//! Os limites inferior e superior da taxa no intervalo de confiança de 95% são então:
//!
//! $$R_L = \frac{\max(O_L, 0)}{P} \cdot M, \qquad R_U = \frac{O_U}{P} \cdot M$$
//!
//! Aproximação de Byar preserva o invariante $0 \le R_L \le R \le R_U$ para todo $O \ge 0$,
//! $P \ge 1$ e $M > 0$, convergindo com alta precisão aos limites exatos de Poisson-Gamma.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::domain::i18n::{EpiLabel, Locale, translate};
use crate::domain::ports::outbound::PortError;

/// Quantil bilateral $z_{0.975}$ da Normal padrão para nível de confiança de 95% ($\alpha = 0.05$).
pub const Z_SCORE_95: f64 = 1.959_963_984_540_054;

/// Limite superior exato de Poisson para $O = 0$ eventos ao nível bilateral de 95%: $-\ln(0.025)$.
pub const POISSON_ZERO_UPPER_95: f64 = 3.688_879_454_113_936_3;

/// Limiar canônico de estabilidade estatística para eventos raros (CDC/NCHS e MS): $N < 20$.
pub const SMALL_SAMPLE_THRESHOLD: u64 = 20;

/// Limiar de alerta para proporção de causas mal definidas (CID-10 R00–R99): $> 10\%$.
pub const ILL_DEFINED_CAUSES_THRESHOLD_PCT: f64 = 10.0;

/// Limiar de alerta para taxa de valores ausentes (fração em $[0.0, 1.0]$): $> 15\%$.
pub const HIGH_MISSINGNESS_THRESHOLD: f64 = 0.15;

/// Resultado do cálculo de taxa epidemiológica com Intervalo de Confiança de 95% (Poisson/Byar).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct RateConfidenceInterval {
    /// Número absoluto de eventos observados ($O$).
    pub events: u64,
    /// População exposta ao risco ($P$).
    pub population: u64,
    /// Multiplicador de escala (ex.: `100_000.0`).
    pub multiplier: f64,
    /// Estimativa pontual da taxa ($R$).
    pub rate: f64,
    /// Limite inferior do IC 95% ($R_L$).
    pub lower_95: f64,
    /// Limite superior do IC 95% ($R_U$).
    pub upper_95: f64,
    /// Indica instabilidade estatística segundo critério canônico ($O < 20$).
    pub is_unstable: bool,
}

/// Calcula a taxa epidemiológica e seu Intervalo de Confiança de 95% pela aproximação de Byar.
///
/// Para $O = 0$, utiliza o limite superior exato de Poisson ($-\ln(0.025) \approx 3.6889$).
/// Para $O \ge 1$, aplica a aproximação cúbica de Byar (Breslow & Day, 1987).
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se `population == 0` ou se `multiplier` não for
/// finito e estritamente positivo.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::analytics::guardrails::compute_poisson_rate_ci95;
///
/// let ci = compute_poisson_rate_ci95(50, 100_000, 100_000.0).unwrap();
/// assert!((ci.rate - 50.0).abs() < 1e-9);
/// assert!(ci.lower_95 < ci.rate && ci.rate < ci.upper_95);
/// assert!(!ci.is_unstable);
/// ```
pub fn compute_poisson_rate_ci95(
    events: u64,
    population: u64,
    multiplier: f64,
) -> Result<RateConfidenceInterval, PortError> {
    if population == 0 {
        return Err(PortError::ValidationError(
            "População exposta deve ser estritamente maior que zero para cálculo de IC 95%."
                .to_string(),
        ));
    }
    if !multiplier.is_finite() || multiplier <= 0.0 {
        return Err(PortError::ValidationError(format!(
            "Multiplicador de taxa deve ser finito e positivo, recebido: {multiplier}"
        )));
    }

    let pop_f = population as f64;
    let scale = multiplier / pop_f;
    let events_f = events as f64;
    let rate = events_f * scale;

    let (lower_events, upper_events) = if events == 0 {
        (0.0, POISSON_ZERO_UPPER_95)
    } else {
        let lower_term = 1.0 - (1.0 / (9.0 * events_f)) - (Z_SCORE_95 / (3.0 * events_f.sqrt()));
        let lower = (events_f * lower_term.powi(3)).max(0.0);

        let o_plus_1 = events_f + 1.0;
        let upper_term = 1.0 - (1.0 / (9.0 * o_plus_1)) + (Z_SCORE_95 / (3.0 * o_plus_1.sqrt()));
        let upper = o_plus_1 * upper_term.powi(3);

        (lower, upper)
    };

    Ok(RateConfidenceInterval {
        events,
        population,
        multiplier,
        rate,
        lower_95: lower_events * scale,
        upper_95: upper_events * scale,
        is_unstable: events < SMALL_SAMPLE_THRESHOLD,
    })
}

/// Nível de severidade de um alerta emitido pelo Piloto Automático Bioestatístico.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GuardrailSeverity {
    /// Nota metodológica informativa (ex.: associação observacional não implica causalidade).
    Info,
    /// Alerta metodológico que exige cautela na interpretação ou ajuste analítico.
    Warning,
    /// Risco crítico de distorção severa na inferência epidemiológica.
    Critical,
}

/// Código estruturado de cada regra do Piloto Automático Bioestatístico.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GuardrailCode {
    /// Número pequeno de eventos ($N < 20$): taxa sujeita a alta variabilidade aleatória.
    SmallSampleSize,
    /// Comparação de taxas brutas sem padronização por estrutura etária.
    AgeStructureBias,
    /// Proporção elevada de causas mal definidas (Capítulo XVIII da CID-10: R00–R99 $> 10\%$).
    IllDefinedCauses,
    /// Proporção elevada de valores ausentes/nulos ($> 15\%$) em variável relevante.
    HighMissingness,
    /// Ano epidemiológico preliminar / ainda sujeito a consolidação oficial.
    PreliminaryYear,
    /// Lembrete metodológico: associação em dados observacionais não estabelece causalidade.
    ObservationalAssociation,
    /// Presença de registros com inconsistências biológicas (ex.: idade negativa ou incompatível).
    BiologicalInconsistency,
}

/// Alerta metodológico estruturado com suporte a explicações em linguagem acessível (PT-BR/EN/ES).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GuardrailAlert {
    /// Código da regra violada ou acionada.
    pub code: GuardrailCode,
    /// Severidade do alerta.
    pub severity: GuardrailSeverity,
    /// Valor observado da métrica associada (quando aplicável).
    pub metric_value: Option<f64>,
    /// Limiar de referência utilizado pela regra (quando aplicável).
    pub threshold: Option<f64>,
    /// Contexto adicional (ex.: nome da coluna com alta ausência ou ano preliminar).
    pub context: Option<String>,
}

impl GuardrailAlert {
    /// Retorna o título curto e localizado do alerta.
    #[must_use]
    pub const fn title(&self, locale: Locale) -> &'static str {
        match self.code {
            GuardrailCode::SmallSampleSize => EpiLabel::SmallSampleWarning.label(locale),
            GuardrailCode::AgeStructureBias => EpiLabel::AgeStructureBias.label(locale),
            GuardrailCode::IllDefinedCauses => EpiLabel::IllDefinedCauses.label(locale),
            GuardrailCode::HighMissingness => EpiLabel::HighMissingness.label(locale),
            GuardrailCode::PreliminaryYear => EpiLabel::PreliminaryData.label(locale),
            GuardrailCode::ObservationalAssociation => {
                EpiLabel::ObservationalAssociation.label(locale)
            }
            GuardrailCode::BiologicalInconsistency => {
                EpiLabel::BiologicalInconsistency.label(locale)
            }
        }
    }

    /// Retorna uma explicação em linguagem clara e acessível no idioma especificado (`pt-BR`, `en`, `es`).
    #[must_use]
    pub fn plain_explanation(&self, locale: Locale) -> String {
        match self.code {
            GuardrailCode::SmallSampleSize => {
                // Sem contagem quando ela foi suprimida por privacidade
                let few = |only: &str, fewer_than: &str| {
                    self.metric_value.map_or_else(
                        || format!("{fewer_than} {SMALL_SAMPLE_THRESHOLD}"),
                        |n| format!("{only} {n:.0}"),
                    )
                };
                match locale {
                    Locale::PtBr => format!(
                        "Foram observados {} eventos (abaixo do limiar recomendado de {SMALL_SAMPLE_THRESHOLD}). \
                         Taxas baseadas em poucos casos oscilam fortemente por puro acaso e possuem intervalos de confiança muito amplos.",
few("apenas", "menos de")
                    ),
                    Locale::En => format!(
                        "{} events were observed (below the recommended threshold of {SMALL_SAMPLE_THRESHOLD}). \
                         Rates based on few events fluctuate sharply by chance alone and carry very wide confidence intervals.",
few("Only", "Fewer than")
                    ),
                    Locale::Es => format!(
                        "Se observaron {} eventos (por debajo del umbral recomendado de {SMALL_SAMPLE_THRESHOLD}). \
                         Las tasas basadas en pocos casos fluctúan fuertemente por azar y presentan intervalos de confianza muy amplios.",
few("solo", "menos de")
                    ),
                }
            }
            GuardrailCode::AgeStructureBias => translate(
                locale,
                "Comparar taxas brutas entre municípios, regiões ou períodos diferentes pode induzir conclusões \
                 equivocadas quando as populações têm pirâmides etárias distintas (populações mais envelhecidas tendem \
                 a apresentar taxas brutas mais altas). Utilize taxas padronizadas por idade.",
                "Comparing crude rates across different regions or time periods can be misleading when populations have \
                 different age structures (older populations naturally show higher crude rates). Use age-standardized rates instead.",
                "Comparar tasas brutas entre regiones o períodos distintos puede inducir a error cuando las poblaciones \
                 tienen estructuras etarias diferentes (las poblaciones más envejecidas suelen mostrar tasas brutas más altas). \
                 Utilice tasas estandarizadas por edad.",
            )
            .to_string(),
            GuardrailCode::IllDefinedCauses => {
                let pct = self.metric_value.unwrap_or(0.0);
                match locale {
                    Locale::PtBr => format!(
                        "{pct:.1}% dos registros estão classificados em causas mal definidas (CID-10 R00–R99), acima do \
                         limite de {ILL_DEFINED_CAUSES_THRESHOLD_PCT:.0}%. Isso sugere subnotificação de causas específicas e \
                         pode distorcer a magnitude real das demais causas."
                    ),
                    Locale::En => format!(
                        "{pct:.1}% of records are coded as ill-defined causes (ICD-10 R00–R99), exceeding the \
                         {ILL_DEFINED_CAUSES_THRESHOLD_PCT:.0}% threshold. This indicates under-ascertainment of specific causes \
                         and may underestimate true cause-specific rates."
                    ),
                    Locale::Es => format!(
                        "El {pct:.1}% de los registros corresponde a causas mal definidas (CIE-10 R00–R99), superando el \
                         umbral del {ILL_DEFINED_CAUSES_THRESHOLD_PCT:.0}%. Esto sugiere subregistro de causas específicas y \
                         puede distorsionar la magnitud real de las demás causas."
                    ),
                }
            }
            GuardrailCode::HighMissingness => {
                let pct = self.metric_value.unwrap_or(0.0) * 100.0;
                let col = self.context.as_deref().unwrap_or("campo");
                match locale {
                    Locale::PtBr => format!(
                        "A variável '{col}' apresenta {pct:.1}% de valores ausentes (acima de 15%). \
                         Análises que ignoram esses registros podem sofrer viés de seleção; avalie a completude antes de concluir."
                    ),
                    Locale::En => format!(
                        "The variable '{col}' has {pct:.1}% missing values (above 15%). \
                         Complete-case analyses may suffer from selection bias; evaluate data completeness before drawing conclusions."
                    ),
                    Locale::Es => format!(
                        "La variable '{col}' presenta un {pct:.1}% de valores faltantes (por encima del 15%). \
                         Los análisis que excluyen estos registros pueden sufrir sesgo de selección; evalúe la completitud antes de concluir."
                    ),
                }
            }
            GuardrailCode::PreliminaryYear => translate(
                locale,
                "Os dados referem-se a um ano epidemiológico preliminar ainda não consolidado oficialmente pelo \
                 Ministério da Saúde/DATASUS. Registros tardios podem alterar contagens e taxas nas revisões finais.",
                "These data correspond to a preliminary epidemiological year not yet officially consolidated. \
                 Delayed reporting may revise counts and rates in final releases.",
                "Estos datos corresponden a un año epidemiológico preliminar aún no consolidado oficialmente. \
                 Las notificaciones tardías pueden modificar los conteos y las tasas en las versiones definitivas.",
            )
            .to_string(),
            GuardrailCode::ObservationalAssociation => translate(
                locale,
                "Resultados derivados de dados observacionais ou agregados indicam associação estatística, não relação \
                 de causa e efeito. Fatores de confusão não medidos e falácia ecológica devem ser considerados.",
                "Findings from observational or aggregated data reflect statistical association rather than causation. \
                 Unmeasured confounding and ecological fallacy must be considered.",
                "Los resultados obtenidos de datos observacionales o agregados indican asociación estadística, no causalidad. \
                 Deben considerarse posibles factores de confusión no medidos y la falacia ecológica.",
            )
            .to_string(),
            GuardrailCode::BiologicalInconsistency => {
                let count = self.metric_value.unwrap_or(0.0);
                match locale {
                    Locale::PtBr => format!(
                        "Foram detectados {count:.0} registros com inconsistências biológicas (por exemplo, diagnóstico \
                         incompatível com o sexo biológico ou idade fora de limites plausíveis). Revise a higienização dos dados."
                    ),
                    Locale::En => format!(
                        "{count:.0} records contain biological inconsistencies (e.g., sex-diagnosis mismatch or implausible age). \
                         Review data cleaning rules before publishing results."
                    ),
                    Locale::Es => format!(
                        "Se detectaron {count:.0} registros con inconsistencias biológicas (por ejemplo, diagnóstico \
                         incompatible con el sexo biológico o edad inverosímil). Revise la depuración de los datos."
                    ),
                }
            }
        }
    }

    /// Retorna uma recomendação prática de mitigação no idioma especificado.
    #[must_use]
    pub const fn recommendation(&self, locale: Locale) -> &'static str {
        match self.code {
            GuardrailCode::SmallSampleSize => translate(
                locale,
                "Agregue múltiplos anos, amplie a unidade territorial ou reporte sempre o IC 95% de Poisson.",
                "Pool multiple years, aggregate to a larger geographic area, and always report Poisson 95% CIs.",
                "Agregue múltiples años, amplíe la unidad territorial y reporte siempre el IC 95% de Poisson.",
            ),
            GuardrailCode::AgeStructureBias => translate(
                locale,
                "Aplique padronização direta usando a População Padrão da OMS (compute_age_standardized_mortality_rate).",
                "Apply direct age standardization using the WHO Standard Population (compute_age_standardized_mortality_rate).",
                "Aplique estandarización directa usando la Población Estándar de la OMS (compute_age_standardized_mortality_rate).",
            ),
            GuardrailCode::IllDefinedCauses => translate(
                locale,
                "Documente o percentual de causas R00–R99 nas limitações ou aplique redistribuição proporcional validada.",
                "Report the R00–R99 percentage in study limitations or apply validated proportional redistribution.",
                "Documente el porcentaje de causas R00–R99 en las limitaciones o aplique redistribución proporcional validada.",
            ),
            GuardrailCode::HighMissingness => translate(
                locale,
                "Inspecione o mecanismo de ausência (MCAR/MAR/MNAR) e reporte a completude por variável.",
                "Inspect the missingness mechanism (MCAR/MAR/MNAR) and report completeness per variable.",
                "Inspeccione el mecanismo de ausencia (MCAR/MAR/MNAR) y reporte la completitud por variable.",
            ),
            GuardrailCode::PreliminaryYear => translate(
                locale,
                "Rotule explicitamente gráficos e tabelas como 'Dados Preliminares' e reexecute após consolidação.",
                "Explicitly label charts and tables as 'Preliminary Data' and re-run after official consolidation.",
                "Etiquete explícitamente gráficos y tablas como 'Datos Preliminares' y reejecute tras la consolidación.",
            ),
            GuardrailCode::ObservationalAssociation => translate(
                locale,
                "Formule conclusões em termos de associação e ajuste para covariáveis de confusão relevantes.",
                "Phrase conclusions in terms of association and adjust for relevant confounding covariates.",
                "Formule conclusiones en términos de asociación y ajuste por covariables de confusión relevantes.",
            ),
            GuardrailCode::BiologicalInconsistency => translate(
                locale,
                "Audite e isole os registros inconsistentes antes do cálculo de indicadores finais.",
                "Audit and quarantine inconsistent records prior to computing final indicators.",
                "Audite y aísle los registros inconsistentes antes de calcular los indicadores finales.",
            ),
        }
    }
}

/// Parâmetros de entrada para avaliação do Piloto Automático Bioestatístico.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct GuardrailInput {
    /// Total de registros analisados no lote ou conjunto de dados.
    pub total_rows: u64,
    /// Contagem de eventos no numerador (quando distinta de `total_rows`, ex.: óbitos por causa específica).
    pub event_count: Option<u64>,
    /// Indica se o usuário está comparando taxas brutas entre grupos/regiões/períodos.
    pub comparing_crude_rates: bool,
    /// Taxa de valores ausentes por coluna em fração $[0.0, 1.0]$ (ex.: `0.22` = 22%).
    pub null_rates: BTreeMap<String, f64>,
    /// Quantidade de registros com inconsistências biológicas detectadas.
    pub biological_inconsistencies: u64,
    /// Percentual de causas mal definidas (CID-10 R00–R99) em $[0.0, 100.0]$.
    pub ill_defined_causes_pct: Option<f64>,
    /// Indica se o conjunto contém ano epidemiológico preliminar.
    pub is_preliminary_year: bool,
    /// Indica se deve incluir o lembrete metodológico de associação observacional $\neq$ causalidade.
    pub include_observational_disclaimer: bool,
}

/// Relatório estruturado de qualidade de dados e alertas do Piloto Automático Bioestatístico.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DataQualityReport {
    /// Total de registros avaliados.
    pub total_rows: u64,
    /// Taxa de valores ausentes por coluna (fração em $[0.0, 1.0]$).
    pub null_rates: BTreeMap<String, f64>,
    /// Contagem de inconsistências biológicas detectadas.
    pub biological_inconsistencies: u64,
    /// Percentual de causas mal definidas (CID-10 R00–R99), se avaliado.
    pub ill_defined_causes_pct: Option<f64>,
    /// Indica se há dados de ano preliminar.
    pub is_preliminary_year: bool,
    /// Lista ordenada de alertas metodológicos e de qualidade emitidos.
    pub warnings: Vec<GuardrailAlert>,
}

impl DataQualityReport {
    /// Retorna `true` se houver ao menos um alerta de severidade [`GuardrailSeverity::Critical`].
    #[must_use]
    pub fn has_critical_alerts(&self) -> bool {
        self.warnings
            .iter()
            .any(|w| w.severity == GuardrailSeverity::Critical)
    }

    /// Retorna `true` se houver ao menos um alerta de severidade `Warning` ou `Critical`.
    #[must_use]
    pub fn has_warnings(&self) -> bool {
        self.warnings.iter().any(|w| {
            matches!(
                w.severity,
                GuardrailSeverity::Warning | GuardrailSeverity::Critical
            )
        })
    }
}

/// Executa o Piloto Automático Bioestatístico sobre as métricas de qualidade fornecidas.
///
/// Avalia automaticamente:
/// 1. Pequenos números ($N < 20$);
/// 2. Viés de estrutura etária em comparações de taxas brutas;
/// 3. Proporção elevada de causas mal definidas (CID-10 R00–R99 $> 10\%$);
/// 4. Alta proporção de dados ausentes ($> 15\%$ por variável);
/// 5. Inconsistências biológicas ($> 0$);
/// 6. Dados de ano epidemiológico preliminar;
/// 7. Lembrete de associação observacional $\neq$ causalidade.
///
/// # Exemplos
///
/// ```
/// use std::collections::BTreeMap;
/// use brhealth_core::domain::analytics::guardrails::{
///     GuardrailCode, GuardrailInput, evaluate_guardrails,
/// };
/// use brhealth_core::domain::i18n::Locale;
///
/// let mut null_rates = BTreeMap::new();
/// null_rates.insert("RACACOR".to_string(), 0.22);
///
/// let report = evaluate_guardrails(&GuardrailInput {
///     total_rows: 15,
///     event_count: Some(15),
///     comparing_crude_rates: true,
///     null_rates,
///     biological_inconsistencies: 1,
///     ill_defined_causes_pct: Some(14.5),
///     is_preliminary_year: true,
///     include_observational_disclaimer: true,
/// });
///
/// assert_eq!(report.warnings.len(), 7);
/// assert!(report.warnings.iter().any(|w| w.code == GuardrailCode::SmallSampleSize));
/// assert!(!report.warnings[0].plain_explanation(Locale::En).is_empty());
/// ```
#[must_use]
pub fn evaluate_guardrails(input: &GuardrailInput) -> DataQualityReport {
    let mut warnings = Vec::new();

    let effective_n = input.event_count.unwrap_or(input.total_rows);
    if effective_n < SMALL_SAMPLE_THRESHOLD {
        warnings.push(GuardrailAlert {
            code: GuardrailCode::SmallSampleSize,
            severity: GuardrailSeverity::Warning,
            metric_value: Some(effective_n as f64),
            threshold: Some(SMALL_SAMPLE_THRESHOLD as f64),
            context: None,
        });
    }

    if input.comparing_crude_rates {
        warnings.push(GuardrailAlert {
            code: GuardrailCode::AgeStructureBias,
            severity: GuardrailSeverity::Warning,
            metric_value: None,
            threshold: None,
            context: None,
        });
    }

    if let Some(pct) = input.ill_defined_causes_pct
        && pct.is_finite()
        && pct > ILL_DEFINED_CAUSES_THRESHOLD_PCT
    {
        let severity = if pct > 20.0 {
            GuardrailSeverity::Critical
        } else {
            GuardrailSeverity::Warning
        };
        warnings.push(GuardrailAlert {
            code: GuardrailCode::IllDefinedCauses,
            severity,
            metric_value: Some(pct),
            threshold: Some(ILL_DEFINED_CAUSES_THRESHOLD_PCT),
            context: None,
        });
    }

    for (column, &rate) in &input.null_rates {
        if rate.is_finite() && rate > HIGH_MISSINGNESS_THRESHOLD {
            let severity = if rate > 0.30 {
                GuardrailSeverity::Critical
            } else {
                GuardrailSeverity::Warning
            };
            warnings.push(GuardrailAlert {
                code: GuardrailCode::HighMissingness,
                severity,
                metric_value: Some(rate),
                threshold: Some(HIGH_MISSINGNESS_THRESHOLD),
                context: Some(column.clone()),
            });
        }
    }

    if input.biological_inconsistencies > 0 {
        warnings.push(GuardrailAlert {
            code: GuardrailCode::BiologicalInconsistency,
            severity: GuardrailSeverity::Warning,
            metric_value: Some(input.biological_inconsistencies as f64),
            threshold: Some(0.0),
            context: None,
        });
    }

    if input.is_preliminary_year {
        warnings.push(GuardrailAlert {
            code: GuardrailCode::PreliminaryYear,
            severity: GuardrailSeverity::Warning,
            metric_value: None,
            threshold: None,
            context: None,
        });
    }

    if input.include_observational_disclaimer {
        warnings.push(GuardrailAlert {
            code: GuardrailCode::ObservationalAssociation,
            severity: GuardrailSeverity::Info,
            metric_value: None,
            threshold: None,
            context: None,
        });
    }

    DataQualityReport {
        total_rows: input.total_rows,
        null_rates: input.null_rates.clone(),
        biological_inconsistencies: input.biological_inconsistencies,
        ill_defined_causes_pct: input.ill_defined_causes_pct,
        is_preliminary_year: input.is_preliminary_year,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn test_poisson_ci95_zero_events() {
        let ci = compute_poisson_rate_ci95(0, 100_000, 100_000.0).unwrap();
        assert_eq!(ci.rate, 0.0);
        assert_eq!(ci.lower_95, 0.0);
        assert!((ci.upper_95 - POISSON_ZERO_UPPER_95).abs() < 1e-9);
        assert!(ci.is_unstable);
    }

    #[test]
    fn test_poisson_ci95_canonical_byar_values() {
        // 100 eventos em 100.000 hab -> taxa 100.0; Byar IC95% ≈ [81.36, 121.63]
        let ci = compute_poisson_rate_ci95(100, 100_000, 100_000.0).unwrap();
        assert!((ci.rate - 100.0).abs() < 1e-9);
        assert!((ci.lower_95 - 81.36).abs() < 0.05);
        assert!((ci.upper_95 - 121.63).abs() < 0.05);
        assert!(!ci.is_unstable);

        // 10 eventos -> instável (N < 20); Byar IC95% ≈ [4.79, 18.39]
        let ci_small = compute_poisson_rate_ci95(10, 100_000, 100_000.0).unwrap();
        assert!(ci_small.is_unstable);
        assert!((ci_small.lower_95 - 4.79).abs() < 0.05);
        assert!((ci_small.upper_95 - 18.39).abs() < 0.05);
    }

    #[test]
    fn test_poisson_ci95_validation_errors() {
        assert!(compute_poisson_rate_ci95(10, 0, 100_000.0).is_err());
        assert!(compute_poisson_rate_ci95(10, 1000, 0.0).is_err());
        assert!(compute_poisson_rate_ci95(10, 1000, -100.0).is_err());
        assert!(compute_poisson_rate_ci95(10, 1000, f64::NAN).is_err());
        assert!(compute_poisson_rate_ci95(10, 1000, f64::INFINITY).is_err());
    }

    #[test]
    fn test_evaluate_guardrails_clean_dataset() {
        let mut null_rates = BTreeMap::new();
        null_rates.insert("IDADE".to_string(), 0.02);

        let report = evaluate_guardrails(&GuardrailInput {
            total_rows: 500,
            event_count: Some(120),
            comparing_crude_rates: false,
            null_rates,
            biological_inconsistencies: 0,
            ill_defined_causes_pct: Some(5.0),
            is_preliminary_year: false,
            include_observational_disclaimer: false,
        });

        assert!(report.warnings.is_empty());
        assert!(!report.has_warnings());
        assert!(!report.has_critical_alerts());
    }

    #[test]
    fn test_evaluate_guardrails_all_alerts_and_trilingual_messages() {
        let mut null_rates = BTreeMap::new();
        null_rates.insert("ESC2010".to_string(), 0.35);

        let report = evaluate_guardrails(&GuardrailInput {
            total_rows: 100,
            event_count: Some(8),
            comparing_crude_rates: true,
            null_rates,
            biological_inconsistencies: 3,
            ill_defined_causes_pct: Some(25.0),
            is_preliminary_year: true,
            include_observational_disclaimer: true,
        });

        assert_eq!(report.warnings.len(), 7);
        assert!(report.has_warnings());
        assert!(report.has_critical_alerts());

        for alert in &report.warnings {
            for locale in [Locale::PtBr, Locale::En, Locale::Es] {
                assert!(!alert.title(locale).is_empty());
                assert!(!alert.plain_explanation(locale).is_empty());
                assert!(!alert.recommendation(locale).is_empty());
            }
        }
    }

    proptest! {
        #[test]
        fn prop_poisson_ci95_invariants(
            events in 0u64..1_000_000,
            population in 1u64..100_000_000,
            multiplier in 1.0f64..1_000_000.0,
        ) {
            let ci = compute_poisson_rate_ci95(events, population, multiplier).unwrap();
            prop_assert!(ci.lower_95 >= 0.0);
            prop_assert!(ci.lower_95 <= ci.rate + 1e-9);
            prop_assert!(ci.rate <= ci.upper_95 + 1e-9);
            prop_assert!(ci.lower_95.is_finite() && ci.rate.is_finite() && ci.upper_95.is_finite());
            prop_assert_eq!(ci.is_unstable, events < SMALL_SAMPLE_THRESHOLD);
        }
    }
}
