// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Submódulo de analítica avançada em saúde coletiva e bioestatística.

pub mod csap;
pub mod epidemiology;
pub mod guardrails;
pub mod linkage;
pub mod mortality;
pub mod survey;

pub use guardrails::{
    DataQualityReport, GuardrailAlert, GuardrailCode, GuardrailInput, GuardrailSeverity,
    HIGH_MISSINGNESS_THRESHOLD, ILL_DEFINED_CAUSES_THRESHOLD_PCT, POISSON_ZERO_UPPER_95,
    RateConfidenceInterval, SMALL_SAMPLE_THRESHOLD, Z_SCORE_95, compute_poisson_rate_ci95,
    evaluate_guardrails,
};
pub use mortality::{
    ApvpMetrics, DEFAULT_CUTOFF_AGE_BR, DEFAULT_CUTOFF_AGE_WHO, WHO_STANDARD_POPULATION_WEIGHTS,
    compute_age_standardized_mortality_rate, compute_apvp, compute_apvp_rate, compute_batch_apvp,
};
pub use survey::{
    CronbachAlphaResult, DescriptiveStats, ReliabilityLevel, compute_cronbach_alpha,
    compute_descriptive_stats, compute_pearson_r, compute_spearman_rho,
};
