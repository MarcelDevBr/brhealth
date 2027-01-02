// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! `check_data_quality`: validação de códigos e de consistência biológica.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use brhealth_core::domain::analytics::guardrails::{
    GuardrailInput, compute_poisson_rate_ci95, evaluate_guardrails,
};
use brhealth_core::domain::i18n::{Locale, translate};
use brhealth_core::domain::source_spi::current_year;
use serde_json::{Value, json};

use super::{
    ExplainMode, FinalizeParams, ToolExecutionContext, fail_closed, finalize_verified_response,
    format_guardrails, k_anonymity_label, should_suppress_k_anonymity,
};
use crate::protocol::ToolCallResult;

pub(super) fn tool_check_data_quality(
    args: &Value,
    locale: Locale,
    explain_mode: ExplainMode,
    ctx: &ToolExecutionContext,
) -> ToolCallResult {
    let Some(total_rows) = args.get("total_rows").and_then(Value::as_u64) else {
        return fail_closed(
            locale,
            "Missing required parameter 'total_rows'.",
            json!({ "missing": "total_rows" }),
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

    let event_count = args.get("event_count").and_then(Value::as_u64);
    let population = args.get("population").and_then(Value::as_u64);
    let comparing_crude_rates = args
        .get("comparing_crude_rates")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let biological_inconsistencies = args
        .get("biological_inconsistencies")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let ill_defined_causes_pct = args.get("ill_defined_causes_pct").and_then(Value::as_f64);

    let mut null_rates = BTreeMap::new();
    if let Some(map) = args.get("null_rates").and_then(Value::as_object) {
        for (k, v) in map {
            if let Some(rate) = v.as_f64() {
                null_rates.insert(k.clone(), rate);
            }
        }
    }

    let effective_events = event_count.unwrap_or(total_rows);
    let suppressed = should_suppress_k_anonymity(ctx.remote_mode, effective_events);
    let suppressed_str = k_anonymity_label(locale);

    let ci95 = if let Some(pop) = population {
        match compute_poisson_rate_ci95(effective_events, pop, 100_000.0) {
            Ok(ci) => Some(ci),
            Err(err) => return fail_closed(locale, &err.to_string(), json!({ "population": pop })),
        }
    } else {
        None
    };

    let report = evaluate_guardrails(&GuardrailInput {
        total_rows,
        event_count,
        comparing_crude_rates,
        null_rates,
        biological_inconsistencies,
        ill_defined_causes_pct,
        is_preliminary_year: year.is_some_and(|y| y + 1 >= current_year()),
        include_observational_disclaimer: true,
    });
    let (guardrails_json, guardrails_summary) = format_guardrails(&report.warnings, locale);

    let count_display = if suppressed {
        suppressed_str.to_string()
    } else {
        effective_events.to_string()
    };

    let mut md = format!(
        "| Data Quality Check | Value |\n\
         | :--- | ---: |\n\
         | Effective Count (N) | {count_display} |\n\
         | Biological Inconsistencies | {biological_inconsistencies} |\n\
         | Alerts Triggered | {} |\n\
         | Has Critical Alerts | {} |\n",
        report.warnings.len(),
        report.has_critical_alerts()
    );
    if let Some(ci) = ci95
        && !suppressed
    {
        let _ = writeln!(
            md,
            "| Rate per 100k (Byar 95% CI) | {:.2} ({:.2}–{:.2}) |",
            ci.rate, ci.lower_95, ci.upper_95
        );
    }

    let plain_explanation = match locale {
        Locale::PtBr => format!(
            "O Piloto Automático Bioestatístico avaliou o conjunto de dados e emitiu {} alerta(s) metodológico(s) (críticos: {}). Revise todos os guardrails antes de publicar conclusões.",
            report.warnings.len(),
            if report.has_critical_alerts() {
                "sim"
            } else {
                "não"
            }
        ),
        Locale::En => format!(
            "The Biostatistical Autopilot evaluated the dataset and emitted {} methodological alert(s) (critical: {}). Review all guardrails before publishing conclusions.",
            report.warnings.len(),
            if report.has_critical_alerts() {
                "yes"
            } else {
                "no"
            }
        ),
        Locale::Es => format!(
            "El Piloto Automático Bioestadístico evaluó el conjunto de datos y emitió {} alerta(s) metodológica(s) (críticas: {}). Revise todas las salvaguardas antes de publicar conclusiones.",
            report.warnings.len(),
            if report.has_critical_alerts() {
                "sí"
            } else {
                "no"
            }
        ),
    };

    let result = json!({
        "k_anonymity_suppressed": suppressed,
        "effective_count": if suppressed { Value::String(suppressed_str.to_string()) } else { json!(effective_events) },
        "has_critical_alerts": report.has_critical_alerts(),
        "has_warnings": report.has_warnings(),
        "alert_count": report.warnings.len(),
        "poisson_ci95": if suppressed { Value::Null } else { json!(ci95) }
    });

    finalize_verified_response(
        FinalizeParams {
            tool_name: "check_data_quality",
            locale,
            explain_mode,
            source_attribution: "brhealth_core::domain::analytics::guardrails",
            inputs_verified: false,
            result,
            verified_markdown_table: md,
            plain_explanation,
            didactic_notes: Some(
                translate(
                    locale,
                    "Os limiares seguem recomendações da OMS, CDC/NCHS e Ministério da Saúde: N < 20 (instabilidade), R00–R99 > 10% (causas mal definidas) e nulos > 15% (completude).",
                    "Thresholds follow WHO, CDC/NCHS, and Brazilian Ministry of Health standards: N < 20 (unstable rates), R00–R99 > 10% (ill-defined causes), and missingness > 15%.",
                    "Los umbrales siguen recomendaciones de la OMS, CDC/NCHS y Ministerio de Salud: N < 20 (inestabilidad), R00–R99 > 10% (causas mal definidas) y nulos > 15%.",
                )
                .to_string(),
            ),
            equivalent_code: Some(json!({
                "rust": "let report = brhealth_core::domain::analytics::guardrails::evaluate_guardrails(&input);"
            })),
            guardrails_json,
            guardrails_summary,
        },
        ctx,
    )
}
