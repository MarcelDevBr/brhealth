// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! `compute_epidemiological_report`: APVP, mortalidade padronizada e ROI da atenção primária.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use brhealth_core::domain::analytics::csap::compute_primary_care_roi;
use brhealth_core::domain::analytics::guardrails::{
    GuardrailInput, compute_poisson_rate_ci95, evaluate_guardrails,
};
use brhealth_core::domain::analytics::mortality::{
    DEFAULT_CUTOFF_AGE_BR, compute_age_standardized_mortality_rate, compute_apvp, compute_apvp_rate,
};
use brhealth_core::domain::i18n::{Locale, translate};
use brhealth_core::domain::source_spi::current_year;
use serde_json::{Value, json};

use super::{
    ExplainMode, FinalizeParams, ToolExecutionContext, fail_closed, finalize_verified_response,
    format_guardrails, k_anonymity_label, should_suppress_k_anonymity, visible_alerts,
};
use crate::protocol::ToolCallResult;

pub(super) fn tool_compute_epidemiological_report(
    args: &Value,
    locale: Locale,
    explain_mode: ExplainMode,
    ctx: &ToolExecutionContext,
) -> ToolCallResult {
    let Some(indicator) = args.get("indicator").and_then(Value::as_str) else {
        return fail_closed(
            locale,
            "Missing required parameter 'indicator'.",
            json!({ "missing": "indicator" }),
        );
    };

    let year = args
        .get("year")
        .and_then(Value::as_u64)
        .and_then(|y| u16::try_from(y).ok());

    if let Some(y) = year
        && y > current_year()
    {
        return fail_closed(
            locale,
            &format!(
                "Year {y} is not available (maximum supported year is {}).",
                current_year()
            ),
            json!({ "year": y, "max_supported_year": current_year() }),
        );
    }

    let is_preliminary_year = year.is_some_and(|y| y + 1 >= current_year());
    let comparing_crude_rates = args
        .get("comparing_crude_rates")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let ill_defined_causes_pct = args.get("ill_defined_causes_pct").and_then(Value::as_f64);
    let jurisdiction = args
        .get("jurisdiction")
        .and_then(Value::as_str)
        .unwrap_or("N/A");

    match indicator {
        "apvp" => compute_apvp_report(
            args,
            locale,
            explain_mode,
            ctx,
            jurisdiction,
            year,
            is_preliminary_year,
            comparing_crude_rates,
            ill_defined_causes_pct,
        ),
        "standardized_mortality" => compute_standardized_mortality_report(
            args,
            locale,
            explain_mode,
            ctx,
            jurisdiction,
            year,
            is_preliminary_year,
            ill_defined_causes_pct,
        ),
        "primary_care_roi" => compute_roi_report(
            args,
            locale,
            explain_mode,
            ctx,
            jurisdiction,
            year,
            is_preliminary_year,
            ill_defined_causes_pct,
        ),
        other => fail_closed(
            locale,
            &format!("Unsupported epidemiological indicator '{other}'."),
            json!({ "indicator": other, "supported": ["apvp", "standardized_mortality", "primary_care_roi"] }),
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_apvp_report(
    args: &Value,
    locale: Locale,
    explain_mode: ExplainMode,
    ctx: &ToolExecutionContext,
    jurisdiction: &str,
    year: Option<u16>,
    is_preliminary_year: bool,
    comparing_crude_rates: bool,
    ill_defined_causes_pct: Option<f64>,
) -> ToolCallResult {
    let Some(ages_arr) = args.get("ages").and_then(Value::as_array) else {
        return fail_closed(
            locale,
            "Indicator 'apvp' requires a non-empty array 'ages'.",
            json!({ "missing": "ages" }),
        );
    };
    if ages_arr.is_empty() {
        return fail_closed(
            locale,
            "Array 'ages' cannot be empty for indicator 'apvp'.",
            json!({ "ages_len": 0 }),
        );
    }

    let mut ages = Vec::with_capacity(ages_arr.len());
    for item in ages_arr {
        match item.as_u64().and_then(|v| u16::try_from(v).ok()) {
            Some(age) if age <= 130 => ages.push(age),
            _ => {
                return fail_closed(
                    locale,
                    "All entries in 'ages' must be integers in [0, 130].",
                    json!({ "invalid_age": item }),
                );
            }
        }
    }

    let cutoff = args
        .get("cutoff_age")
        .and_then(Value::as_u64)
        .and_then(|v| u16::try_from(v).ok())
        .unwrap_or(DEFAULT_CUTOFF_AGE_BR);

    let total_apvp = compute_apvp(&ages, cutoff);
    let premature_deaths = ages.iter().filter(|&&a| a < cutoff).count() as u64;
    #[allow(clippy::cast_precision_loss)]
    let mean_years_lost = if premature_deaths > 0 {
        total_apvp as f64 / premature_deaths as f64
    } else {
        0.0
    };

    let population = args.get("population").and_then(Value::as_u64);
    let (apvp_rate, ci95) = if let Some(pop) = population {
        let rate = match compute_apvp_rate(total_apvp, pop) {
            Ok(r) => r,
            Err(err) => {
                return fail_closed(locale, &err.to_string(), json!({ "population": pop }));
            }
        };
        let ci = match compute_poisson_rate_ci95(premature_deaths, pop, 100_000.0) {
            Ok(c) => c,
            Err(err) => {
                return fail_closed(locale, &err.to_string(), json!({ "population": pop }));
            }
        };
        (Some(rate), Some(ci))
    } else {
        (None, None)
    };

    let suppressed = should_suppress_k_anonymity(ctx.remote_mode, premature_deaths);
    let report = evaluate_guardrails(&GuardrailInput {
        total_rows: ages.len() as u64,
        event_count: Some(premature_deaths),
        comparing_crude_rates,
        null_rates: BTreeMap::new(),
        biological_inconsistencies: 0,
        ill_defined_causes_pct,
        is_preliminary_year,
        include_observational_disclaimer: true,
    });
    let (guardrails_json, guardrails_summary) =
        format_guardrails(&visible_alerts(report.warnings, suppressed), locale);

    let suppressed_str = k_anonymity_label(locale);
    let premature_display = if suppressed {
        suppressed_str.to_string()
    } else {
        premature_deaths.to_string()
    };
    let apvp_display = if suppressed {
        suppressed_str.to_string()
    } else {
        total_apvp.to_string()
    };

    let (h_metric, h_value) = match locale {
        Locale::PtBr => ("Indicador (APVP / YLL)", "Valor Calculado"),
        Locale::En => ("Indicator (YLL / APVP)", "Calculated Value"),
        Locale::Es => ("Indicador (AVPP / APVP)", "Valor Calculado"),
    };
    let mut md = format!(
        "| {h_metric} | {h_value} |\n\
         | :--- | ---: |\n\
         | Jurisdiction / Year | {jurisdiction} / {} |\n\
         | Cutoff Age | {cutoff} |\n\
         | Premature Deaths | {premature_display} |\n\
         | Total APVP (Years Lost) | {apvp_display} |\n",
        year.map_or_else(|| "N/A".to_string(), |y| y.to_string())
    );
    if !suppressed {
        let _ = writeln!(
            md,
            "| Mean Years Lost / Premature Death | {mean_years_lost:.2} |"
        );
    }
    if let Some(rate) = apvp_rate
        && !suppressed
    {
        let _ = writeln!(md, "| APVP Rate per 100k | {rate:.2} |");
    }
    if let Some(ci) = ci95
        && !suppressed
    {
        let _ = writeln!(
            md,
            "| Premature Mortality Rate per 100k (95% Poisson CI) | {:.2} ({:.2}–{:.2}) |",
            ci.rate, ci.lower_95, ci.upper_95
        );
    }

    let plain_explanation = if suppressed {
        translate(
            locale,
            "A contagem de óbitos prematuros é inferior a 5 eventos e foi suprimida automaticamente por k-anonimato (LGPD) no modo remoto para evitar reidentificação. Dados observacionais refletem associação populacional, não causalidade individual.",
            "The premature death count is below 5 events and was automatically suppressed for LGPD k-anonymity in remote mode to prevent re-identification. Observational data reflect population association, not individual causation.",
            "El conteo de muertes prematuras es inferior a 5 eventos y se suprimió automáticamente por k-anonimato (LGPD) en modo remoto para evitar reidentificación. Los datos observacionales reflejan asociación poblacional, no causalidad individual.",
        )
        .to_string()
    } else {
        match locale {
            Locale::PtBr => format!(
                "Foram computados {total_apvp} Anos Potenciais de Vida Perdidos (APVP) em {premature_deaths} óbitos prematuros abaixo de {cutoff} anos (média de {mean_years_lost:.2} anos perdidos por óbito). Este indicador observacional mede carga populacional e associação estatística, não causalidade individual."
            ),
            Locale::En => format!(
                "A total of {total_apvp} Years of Potential Life Lost (YLL) were computed across {premature_deaths} premature deaths under age {cutoff} (mean {mean_years_lost:.2} years lost per death). This observational indicator measures population burden and statistical association, not individual causation."
            ),
            Locale::Es => format!(
                "Se calcularon {total_apvp} Años Potenciales de Vida Perdidos (AVPP) en {premature_deaths} muertes prematuras menores de {cutoff} años (media de {mean_years_lost:.2} años perdidos por defunción). Este indicador observacional refleja asociación poblacional, no causalidad individual."
            ),
        }
    };

    let result = if suppressed {
        json!({
            "indicator": "apvp",
            "jurisdiction": jurisdiction,
            "year": year,
            "cutoff_age": cutoff,
            "k_anonymity_suppressed": true,
            "premature_deaths": suppressed_str,
            "total_apvp": suppressed_str
        })
    } else {
        json!({
            "indicator": "apvp",
            "jurisdiction": jurisdiction,
            "year": year,
            "cutoff_age": cutoff,
            "k_anonymity_suppressed": false,
            "total_deaths_analyzed": ages.len(),
            "premature_deaths": premature_deaths,
            "total_apvp": total_apvp,
            "mean_years_lost_per_death": mean_years_lost,
            "apvp_rate_per_100k": apvp_rate,
            "poisson_ci95": ci95
        })
    };

    finalize_verified_response(
        FinalizeParams {
            tool_name: "compute_epidemiological_report",
            locale,
            explain_mode,
            source_attribution: "brhealth_core::domain::analytics::{mortality, guardrails}",
            inputs_verified: false,
            result,
            verified_markdown_table: md,
            plain_explanation,
            didactic_notes: Some(
                translate(
                    locale,
                    "Fórmula APVP = Σ(L - idade_i) para idade_i < L. Quando a população é informada, o IC 95% é calculado pela aproximação cúbica de Byar (Poisson), recomendada para taxas de eventos raros.",
                    "Formula YLL = Σ(L - age_i) for age_i < L. When population is supplied, the 95% CI uses Byar's Poisson approximation, recommended for rare-event epidemiological rates.",
                    "Fórmula AVPP = Σ(L - edad_i) para edad_i < L. Cuando se suministra la población, el IC 95% se calcula con la aproximación de Poisson de Byar, recomendada para tasas de eventos raros.",
                )
                .to_string(),
            ),
            equivalent_code: Some(json!({
                "python": "apvp = sum(max(0, cutoff - a) for a in ages)\napvp_rate_100k = (apvp / population) * 100_000",
                "r": "apvp <- sum(pmax(0, cutoff - ages))\napvp_rate_100k <- (apvp / population) * 100000"
            })),
            guardrails_json,
            guardrails_summary,
        },
        ctx,
    )
}

#[allow(clippy::too_many_arguments)]
fn compute_standardized_mortality_report(
    args: &Value,
    locale: Locale,
    explain_mode: ExplainMode,
    ctx: &ToolExecutionContext,
    jurisdiction: &str,
    year: Option<u16>,
    is_preliminary_year: bool,
    ill_defined_causes_pct: Option<f64>,
) -> ToolCallResult {
    let Some(deaths_arr) = args.get("observed_deaths_by_age").and_then(Value::as_array) else {
        return fail_closed(
            locale,
            "Indicator 'standardized_mortality' requires 'observed_deaths_by_age' (18 age groups).",
            json!({ "missing": "observed_deaths_by_age" }),
        );
    };
    let Some(pop_arr) = args.get("local_pop_by_age").and_then(Value::as_array) else {
        return fail_closed(
            locale,
            "Indicator 'standardized_mortality' requires 'local_pop_by_age' (18 age groups).",
            json!({ "missing": "local_pop_by_age" }),
        );
    };

    let mut deaths = Vec::with_capacity(deaths_arr.len());
    for v in deaths_arr {
        match v.as_u64() {
            Some(n) => deaths.push(n),
            None => {
                return fail_closed(
                    locale,
                    "All values in 'observed_deaths_by_age' must be non-negative integers.",
                    json!({ "invalid_value": v }),
                );
            }
        }
    }

    let mut pops = Vec::with_capacity(pop_arr.len());
    for v in pop_arr {
        match v.as_u64() {
            Some(n) => pops.push(n),
            None => {
                return fail_closed(
                    locale,
                    "All values in 'local_pop_by_age' must be non-negative integers.",
                    json!({ "invalid_value": v }),
                );
            }
        }
    }

    let std_rate = match compute_age_standardized_mortality_rate(&deaths, &pops) {
        Ok(r) => r,
        Err(err) => {
            return fail_closed(
                locale,
                &err.to_string(),
                json!({ "deaths_len": deaths.len(), "pop_len": pops.len() }),
            );
        }
    };

    let total_deaths: u64 = deaths.iter().sum();
    let total_pop: u64 = pops.iter().sum();
    if total_pop == 0 {
        return fail_closed(
            locale,
            "Total population across age groups must be greater than zero.",
            json!({ "total_pop": 0 }),
        );
    }

    let ci95 = match compute_poisson_rate_ci95(total_deaths, total_pop, 100_000.0) {
        Ok(c) => c,
        Err(err) => return fail_closed(locale, &err.to_string(), json!({})),
    };

    let suppressed = should_suppress_k_anonymity(ctx.remote_mode, total_deaths);
    let report = evaluate_guardrails(&GuardrailInput {
        total_rows: total_deaths,
        event_count: Some(total_deaths),
        comparing_crude_rates: false,
        null_rates: BTreeMap::new(),
        biological_inconsistencies: 0,
        ill_defined_causes_pct,
        is_preliminary_year,
        include_observational_disclaimer: true,
    });
    let (guardrails_json, guardrails_summary) =
        format_guardrails(&visible_alerts(report.warnings, suppressed), locale);
    let suppressed_str = k_anonymity_label(locale);

    let (h_metric, h_val) = match locale {
        Locale::PtBr => ("Indicador (Padronização OMS)", "Valor Calculado"),
        Locale::En => ("Indicator (WHO Direct Standardization)", "Calculated Value"),
        Locale::Es => ("Indicador (Estandarización OMS)", "Valor Calculado"),
    };

    let md = if suppressed {
        format!(
            "| {h_metric} | {h_val} |\n\
             | :--- | ---: |\n\
             | Jurisdiction / Year | {jurisdiction} / {} |\n\
             | Total Observed Deaths | {suppressed_str} |\n\
             | Total Population | {total_pop} |\n",
            year.map_or_else(|| "N/A".to_string(), |y| y.to_string())
        )
    } else {
        format!(
            "| {h_metric} | {h_val} |\n\
             | :--- | ---: |\n\
             | Jurisdiction / Year | {jurisdiction} / {} |\n\
             | Total Observed Deaths | {total_deaths} |\n\
             | Total Population | {total_pop} |\n\
             | Crude Mortality Rate per 100k | {:.2} |\n\
             | Crude Rate 95% Poisson CI | {:.2}–{:.2} |\n\
             | WHO Age-Standardized Rate per 100k | {:.2} |\n",
            year.map_or_else(|| "N/A".to_string(), |y| y.to_string()),
            ci95.rate,
            ci95.lower_95,
            ci95.upper_95,
            std_rate
        )
    };

    let plain_explanation = if suppressed {
        translate(
            locale,
            "O total de óbitos observados é inferior a 5 e foi suprimido automaticamente por k-anonimato (LGPD) no modo remoto. Resultados observacionais indicam associação populacional, não causalidade.",
            "Total observed deaths are below 5 and were automatically suppressed for LGPD k-anonymity in remote mode. Observational findings indicate population association, not causation.",
            "El total de defunciones observadas es inferior a 5 y fue suprimido automáticamente por k-anonimato (LGPD) en modo remoto. Los hallazgos observacionales indican asociación poblacional, no causalidad.",
        )
        .to_string()
    } else {
        match locale {
            Locale::PtBr => format!(
                "Após padronização direta pela População Padrão Mundial da OMS, a taxa de mortalidade foi de {std_rate:.2} por 100 mil habitantes (taxa bruta: {:.2}; IC 95%: {:.2} a {:.2}). Estes resultados observacionais expressam associação populacional, não causalidade individual.",
                ci95.rate, ci95.lower_95, ci95.upper_95
            ),
            Locale::En => format!(
                "After direct standardization using the WHO World Standard Population, the mortality rate was {std_rate:.2} per 100,000 inhabitants (crude rate: {:.2}; 95% CI: {:.2} to {:.2}). These observational results reflect population association, not individual causation.",
                ci95.rate, ci95.lower_95, ci95.upper_95
            ),
            Locale::Es => format!(
                "Tras la estandarización directa con la Población Estándar Mundial de la OMS, la tasa de mortalidad fue de {std_rate:.2} por 100.000 habitantes (tasa bruta: {:.2}; IC 95%: {:.2} a {:.2}). Estos resultados observacionales expresan asociación poblacional, no causalidad individual.",
                ci95.rate, ci95.lower_95, ci95.upper_95
            ),
        }
    };

    let result = if suppressed {
        json!({
            "indicator": "standardized_mortality",
            "jurisdiction": jurisdiction,
            "year": year,
            "k_anonymity_suppressed": true,
            "total_deaths": suppressed_str,
            "total_population": total_pop
        })
    } else {
        json!({
            "indicator": "standardized_mortality",
            "jurisdiction": jurisdiction,
            "year": year,
            "k_anonymity_suppressed": false,
            "total_deaths": total_deaths,
            "total_population": total_pop,
            "crude_rate_per_100k": ci95.rate,
            "crude_ci95_low": ci95.lower_95,
            "crude_ci95_high": ci95.upper_95,
            "who_standardized_rate_per_100k": std_rate
        })
    };

    finalize_verified_response(
        FinalizeParams {
            tool_name: "compute_epidemiological_report",
            locale,
            explain_mode,
            source_attribution: "brhealth_core::domain::analytics::{mortality, guardrails}",
            inputs_verified: false,
            result,
            verified_markdown_table: md,
            plain_explanation,
            didactic_notes: Some(
                translate(
                    locale,
                    "A padronização direta multiplica a taxa específica de cada uma das 18 faixas quinquenais (0-4 até 85+) pelo peso correspondente da População Padrão da OMS (2000–2025), eliminando o confundimento por estrutura etária.",
                    "Direct age standardization multiplies each of the 18 five-year age-specific rates (0-4 through 85+) by the WHO World Standard Population (2000–2025) weights, removing age-structure confounding.",
                    "La estandarización directa multiplica cada tasa específica de los 18 grupos quinquenales (0-4 hasta 85+) por el peso de la Población Estándar de la OMS (2000–2025), eliminando el sesgo por estructura etaria.",
                )
                .to_string(),
            ),
            equivalent_code: Some(json!({
                "python": "who_rate = sum(w * (d / p) for w, d, p in zip(WHO_WEIGHTS, deaths, pop) if p > 0) * 100_000"
            })),
            guardrails_json,
            guardrails_summary,
        },
        ctx,
    )
}

#[allow(clippy::too_many_arguments)]
fn compute_roi_report(
    args: &Value,
    locale: Locale,
    explain_mode: ExplainMode,
    ctx: &ToolExecutionContext,
    jurisdiction: &str,
    year: Option<u16>,
    is_preliminary_year: bool,
    ill_defined_causes_pct: Option<f64>,
) -> ToolCallResult {
    let Some(avoidable_cost) = args.get("avoidable_cost_brl").and_then(Value::as_f64) else {
        return fail_closed(
            locale,
            "Indicator 'primary_care_roi' requires 'avoidable_cost_brl'.",
            json!({ "missing": "avoidable_cost_brl" }),
        );
    };
    let Some(investment) = args.get("investment_brl").and_then(Value::as_f64) else {
        return fail_closed(
            locale,
            "Indicator 'primary_care_roi' requires 'investment_brl'.",
            json!({ "missing": "investment_brl" }),
        );
    };
    let Some(attributable_fraction) = args.get("attributable_fraction").and_then(Value::as_f64)
    else {
        return fail_closed(
            locale,
            "Indicator 'primary_care_roi' requires 'attributable_fraction'.",
            json!({ "missing": "attributable_fraction" }),
        );
    };

    let roi = match compute_primary_care_roi(avoidable_cost, investment, attributable_fraction) {
        Ok(r) => r,
        Err(err) => {
            return fail_closed(
                locale,
                &err.to_string(),
                json!({
                    "avoidable_cost_brl": avoidable_cost,
                    "investment_brl": investment,
                    "attributable_fraction": attributable_fraction
                }),
            );
        }
    };

    let estimated_savings = avoidable_cost * attributable_fraction;
    let net_benefit = estimated_savings - investment;
    let csap_events = args.get("csap_events").and_then(Value::as_u64);
    let suppressed = csap_events.is_some_and(|e| should_suppress_k_anonymity(ctx.remote_mode, e));
    let suppressed_str = k_anonymity_label(locale);

    let report = evaluate_guardrails(&GuardrailInput {
        total_rows: csap_events.unwrap_or(100),
        event_count: csap_events,
        comparing_crude_rates: false,
        null_rates: BTreeMap::new(),
        biological_inconsistencies: 0,
        ill_defined_causes_pct,
        is_preliminary_year,
        include_observational_disclaimer: true,
    });
    let (guardrails_json, guardrails_summary) =
        format_guardrails(&visible_alerts(report.warnings, suppressed), locale);

    let (h_metric, h_val) = match locale {
        Locale::PtBr => ("Métrica Econômica (APS / CSAP)", "Valor Calculado"),
        Locale::En => (
            "Health Economics Metric (Primary Care / CSAP)",
            "Calculated Value",
        ),
        Locale::Es => ("Métrica Económica (APS / CSAP)", "Valor Calculado"),
    };
    let mut md = format!(
        "| {h_metric} | {h_val} |\n\
         | :--- | ---: |\n\
         | Jurisdiction / Year | {jurisdiction} / {} |\n\
         | Avoidable CSAP Cost (BRL) | {:.2} |\n\
         | Primary Care Investment (BRL) | {:.2} |\n\
         | Attributable Fraction | {:.1}% |\n\
         | Estimated Avoided Cost (BRL) | {:.2} |\n\
         | Net Economic Benefit (BRL) | {:.2} |\n\
         | Primary Care ROI | {:.2}% |\n",
        year.map_or_else(|| "N/A".to_string(), |y| y.to_string()),
        avoidable_cost,
        investment,
        attributable_fraction * 100.0,
        estimated_savings,
        net_benefit,
        roi * 100.0
    );
    if let Some(ev) = csap_events {
        let ev_str = if suppressed {
            suppressed_str.to_string()
        } else {
            ev.to_string()
        };
        let _ = writeln!(md, "| CSAP Hospitalizations | {ev_str} |");
    }

    let roi_pct = roi * 100.0;
    let plain_explanation = match locale {
        Locale::PtBr => format!(
            "Com custo evitável CSAP de R$ {avoidable_cost:.2}, fração atribuível de {:.1}% e investimento de R$ {investment:.2} na Atenção Primária, o ROI estimado é de {roi_pct:.2}% (benefício líquido de R$ {net_benefit:.2}). Esta estimativa econômica baseia-se em associação observacional e não implica causalidade determinística isolada.",
            attributable_fraction * 100.0
        ),
        Locale::En => format!(
            "With avoidable CSAP hospital costs of BRL {avoidable_cost:.2}, an attributable fraction of {:.1}%, and BRL {investment:.2} invested in Primary Care, the estimated ROI is {roi_pct:.2}% (net benefit BRL {net_benefit:.2}). This economic evaluation reflects observational association rather than isolated causation.",
            attributable_fraction * 100.0
        ),
        Locale::Es => format!(
            "Con un costo evitable CSAP de BRL {avoidable_cost:.2}, fracción atribuible de {:.1}% e inversión de BRL {investment:.2} en Atención Primaria, el ROI estimado es de {roi_pct:.2}% (beneficio neto BRL {net_benefit:.2}). Esta estimación económica refleja asociación observacional y no causalidad aislada.",
            attributable_fraction * 100.0
        ),
    };

    let csap_events_json = match csap_events {
        Some(_) if suppressed => Value::String(suppressed_str.to_string()),
        Some(ev) => json!(ev),
        None => Value::Null,
    };

    let result = json!({
        "indicator": "primary_care_roi",
        "jurisdiction": jurisdiction,
        "year": year,
        "k_anonymity_suppressed": suppressed,
        "avoidable_cost_brl": avoidable_cost,
        "investment_brl": investment,
        "attributable_fraction": attributable_fraction,
        "estimated_savings_brl": estimated_savings,
        "net_benefit_brl": net_benefit,
        "roi_ratio": roi,
        "roi_percent": roi_pct,
        "csap_events": csap_events_json
    });

    finalize_verified_response(
        FinalizeParams {
            tool_name: "compute_epidemiological_report",
            locale,
            explain_mode,
            source_attribution: "brhealth_core::domain::analytics::{csap, guardrails}",
            inputs_verified: false,
            result,
            verified_markdown_table: md,
            plain_explanation,
            didactic_notes: Some(
                translate(
                    locale,
                    "Fórmula: ROI = ((Custo_CSAP × Fração_Atribuível) - Investimento_APS) / Investimento_APS. Valores > 0 indicam retorno líquido positivo ao sistema público.",
                    "Formula: ROI = ((CSAP_Cost × Attributable_Fraction) - Primary_Care_Investment) / Primary_Care_Investment. Values > 0 indicate net positive fiscal return.",
                    "Fórmula: ROI = ((Costo_CSAP × Fracción_Atribuible) - Inversión_APS) / Inversión_APS. Valores > 0 indican retorno neto positivo para el sistema público.",
                )
                .to_string(),
            ),
            equivalent_code: Some(json!({
                "python": "roi = ((avoidable_cost * attributable_fraction) - investment) / investment"
            })),
            guardrails_json,
            guardrails_summary,
        },
        ctx,
    )
}
