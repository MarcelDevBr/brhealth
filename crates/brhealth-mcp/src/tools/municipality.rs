// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! `resolve_municipality`: códigos municipais do IBGE.

use std::fmt::Write as _;

use brhealth_core::domain::i18n::{Locale, translate};
use brhealth_core::domain::transforms::ibge::{
    calculate_ibge_dv, harmonize_ibge_code, reconcile_historical_ibge_code,
};
use brhealth_core::domain::transforms::validators::{
    extract_cbo_family, validate_cbo, validate_cnes, validate_cns, validate_coren, validate_crm,
};
use serde_json::{Value, json};

use super::{
    ExplainMode, FinalizeParams, ToolExecutionContext, fail_closed, finalize_verified_response,
};
use crate::protocol::ToolCallResult;

pub(super) fn tool_resolve_municipality(
    args: &Value,
    locale: Locale,
    explain_mode: ExplainMode,
    ctx: &ToolExecutionContext,
) -> ToolCallResult {
    let ibge_code = args.get("ibge_code").and_then(Value::as_str);
    let cns = args.get("cns").and_then(Value::as_str);
    let cnes = args.get("cnes").and_then(Value::as_str);
    let cbo = args.get("cbo").and_then(Value::as_str);
    let crm = args.get("crm").and_then(Value::as_str);
    let coren = args.get("coren").and_then(Value::as_str);

    if ibge_code.is_none()
        && cns.is_none()
        && cnes.is_none()
        && cbo.is_none()
        && crm.is_none()
        && coren.is_none()
    {
        return fail_closed(
            locale,
            "At least one identifier ('ibge_code', 'cns', 'cnes', 'cbo', 'crm', or 'coren') must be provided.",
            json!({}),
        );
    }

    let mut rows: Vec<(String, String, String)> = Vec::new();
    let mut ibge_result = Value::Null;
    let mut health_ids = serde_json::Map::new();

    if let Some(raw_ibge) = ibge_code {
        let reconciled = reconcile_historical_ibge_code(raw_ibge);
        let harmonized = harmonize_ibge_code(raw_ibge);
        match (harmonized, reconciled) {
            (Ok(canon_7), Ok(reconciled_7)) => {
                let base_6 = &canon_7[..6];
                let dv = calculate_ibge_dv(base_6).ok();
                let historical_changed = canon_7 != reconciled_7;
                ibge_result = json!({
                    "input": raw_ibge,
                    "valid": true,
                    "harmonized_7_digits": canon_7,
                    "reconciled_7_digits": reconciled_7,
                    "check_digit_luhn_mod10": dv,
                    "historical_transition_applied": historical_changed
                });
                rows.push(("IBGE".to_string(), reconciled_7, "VALID".to_string()));
            }
            (Err(_), Ok(reconciled_7)) => {
                // Legacy historical code reconciled to canonical 7-digit IBGE
                ibge_result = json!({
                    "input": raw_ibge,
                    "valid": true,
                    "harmonized_7_digits": reconciled_7,
                    "reconciled_7_digits": reconciled_7,
                    "historical_transition_applied": true
                });
                rows.push((
                    "IBGE (Historical)".to_string(),
                    reconciled_7,
                    "RECONCILED".to_string(),
                ));
            }
            (Err(err), Err(_)) => {
                return fail_closed(
                    locale,
                    &format!("Invalid IBGE municipality code '{raw_ibge}': {err}"),
                    json!({ "ibge_code": raw_ibge }),
                );
            }
            (Ok(canon_7), Err(_)) => {
                ibge_result = json!({
                    "input": raw_ibge,
                    "valid": true,
                    "harmonized_7_digits": canon_7,
                    "reconciled_7_digits": canon_7,
                    "historical_transition_applied": false
                });
                rows.push(("IBGE".to_string(), canon_7, "VALID".to_string()));
            }
        }
    }

    if let Some(code) = cns {
        match validate_cns(code) {
            Ok(cns_type) => {
                health_ids.insert(
                    "cns".to_string(),
                    json!({ "input": code, "valid": true, "cns_type": cns_type }),
                );
                rows.push((
                    "CNS".to_string(),
                    code.trim().to_string(),
                    format!("VALID ({cns_type:?})"),
                ));
            }
            Err(err) => {
                health_ids.insert(
                    "cns".to_string(),
                    json!({ "input": code, "valid": false, "error": err.to_string() }),
                );
                rows.push((
                    "CNS".to_string(),
                    code.trim().to_string(),
                    "INVALID".to_string(),
                ));
            }
        }
    }

    if let Some(code) = cnes {
        match validate_cnes(code) {
            Ok(()) => {
                health_ids.insert("cnes".to_string(), json!({ "input": code, "valid": true }));
                rows.push((
                    "CNES".to_string(),
                    code.trim().to_string(),
                    "VALID".to_string(),
                ));
            }
            Err(err) => {
                health_ids.insert(
                    "cnes".to_string(),
                    json!({ "input": code, "valid": false, "error": err.to_string() }),
                );
                rows.push((
                    "CNES".to_string(),
                    code.trim().to_string(),
                    "INVALID".to_string(),
                ));
            }
        }
    }

    if let Some(code) = cbo {
        match validate_cbo(code) {
            Ok(()) => {
                let family = extract_cbo_family(code).ok().map(ToString::to_string);
                health_ids.insert(
                    "cbo".to_string(),
                    json!({ "input": code, "valid": true, "family_4_digits": family }),
                );
                rows.push((
                    "CBO".to_string(),
                    code.trim().to_string(),
                    "VALID".to_string(),
                ));
            }
            Err(err) => {
                health_ids.insert(
                    "cbo".to_string(),
                    json!({ "input": code, "valid": false, "error": err.to_string() }),
                );
                rows.push((
                    "CBO".to_string(),
                    code.trim().to_string(),
                    "INVALID".to_string(),
                ));
            }
        }
    }

    if let Some(code) = crm {
        match validate_crm(code) {
            Ok((num, uf)) => {
                let norm = format!("CRM-{uf} {num}");
                health_ids.insert(
                    "crm".to_string(),
                    json!({ "input": code, "valid": true, "number": num, "uf": uf, "normalized": norm }),
                );
                rows.push(("CRM".to_string(), norm, "VALID".to_string()));
            }
            Err(err) => {
                health_ids.insert(
                    "crm".to_string(),
                    json!({ "input": code, "valid": false, "error": err.to_string() }),
                );
                rows.push((
                    "CRM".to_string(),
                    code.trim().to_string(),
                    "INVALID".to_string(),
                ));
            }
        }
    }

    if let Some(code) = coren {
        match validate_coren(code) {
            Ok((num, uf)) => {
                let norm = format!("COREN-{uf} {num}");
                health_ids.insert(
                    "coren".to_string(),
                    json!({ "input": code, "valid": true, "number": num, "uf": uf, "normalized": norm }),
                );
                rows.push(("COREN".to_string(), norm, "VALID".to_string()));
            }
            Err(err) => {
                health_ids.insert(
                    "coren".to_string(),
                    json!({ "input": code, "valid": false, "error": err.to_string() }),
                );
                rows.push((
                    "COREN".to_string(),
                    code.trim().to_string(),
                    "INVALID".to_string(),
                ));
            }
        }
    }

    let (h1, h2, h3) = match locale {
        Locale::PtBr => ("Identificador", "Valor Normalizado", "Status"),
        Locale::En => ("Identifier", "Normalized Value", "Status"),
        Locale::Es => ("Identificador", "Valor Normalizado", "Estado"),
    };
    let mut md = format!("| {h1} | {h2} | {h3} |\n| :--- | :--- | :--- |\n");
    for (k, v, s) in &rows {
        let _ = writeln!(md, "| {k} | `{v}` | {s} |");
    }

    let plain_explanation = translate(
        locale,
        "Os códigos territoriais IBGE e identificadores de saúde do SUS foram validados deterministicamente em Rust usando Luhn Módulo 10, reconciliação histórica (1970–2026) e regras oficiais do DATASUS/Módulo 11.",
        "IBGE municipality codes and Brazilian SUS health identifiers were deterministically validated in Rust using Luhn Modulo 10, historical territorial reconciliation (1970–2026), and official DATASUS Modulo 11 rules.",
        "Los códigos territoriales del IBGE y los identificadores de salud del SUS fueron validados determinísticamente en Rust usando Luhn Módulo 10, reconciliación histórica (1970–2026) y reglas oficiales de DATASUS/Módulo 11.",
    )
    .to_string();

    let didactic_notes = Some(
        translate(
            locale,
            "O IBGE utiliza 6 dígitos nos arquivos legados do DATASUS (.dbc) e 7 dígitos (com Dígito Verificador Luhn Módulo 10) nas tabelas modernas; reconciliar ambos evita falhas de junção em séries históricas.",
            "Legacy DATASUS (.dbc) files use 6-digit IBGE codes whereas modern tables use 7-digit codes (with a Luhn Modulo 10 check digit); harmonizing both prevents silent join failures across historical time series.",
            "Los archivos heredados de DATASUS (.dbc) usan códigos IBGE de 6 dígitos y las tablas modernas usan 7 dígitos (con dígito verificador Luhn Módulo 10); armonizar ambos evita errores silenciosos de cruce en series históricas.",
        )
        .to_string(),
    );

    finalize_verified_response(
        FinalizeParams {
            tool_name: "resolve_municipality",
            locale,
            explain_mode,
            source_attribution: "brhealth_core::domain::transforms::{ibge, validators}",
            inputs_verified: false,
            result: json!({
                "ibge": ibge_result,
                "health_identifiers": Value::Object(health_ids)
            }),
            verified_markdown_table: md,
            plain_explanation,
            didactic_notes,
            equivalent_code: Some(json!({
                "rust": "let code7 = brhealth_core::harmonize_ibge_code(\"355030\")?;"
            })),
            guardrails_json: Vec::new(),
            guardrails_summary: Vec::new(),
        },
        ctx,
    )
}
