// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Ferramentas Determinísticas e Estritamente Tipadas do `brhealth-mcp`
//!
//! Implementa 6 ferramentas MCP determinísticas respaldadas pelo [`brhealth_core`],
//! com suporte trilíngue (`pt-BR`/`en`/`es`), modo didático (`concise`/`didactic`),
//! política *Fail-Closed* (`DATA_UNAVAILABLE`), $k$-anonimato ($k \ge 5$) em modo remoto
//! e geração automática de recibo de cálculo com SHA-256.

mod csap;
mod definitions;
mod municipality;
mod quality;
mod query;
mod report;
mod sources;

use std::sync::Arc;

use brhealth_core::domain::analytics::guardrails::{GuardrailAlert, GuardrailCode};
use brhealth_core::domain::i18n::{Locale, translate};
use serde_json::{Value, json};

use crate::protocol::ToolCallResult;
use crate::receipt::{ReceiptRecord, ReceiptStore};

pub use definitions::tool_definitions;
pub use query::DataAccess;

use csap::tool_classify_csap;
use municipality::tool_resolve_municipality;
use quality::tool_check_data_quality;
use query::tool_query_health_data;
use report::tool_compute_epidemiological_report;
use sources::tool_list_sources;

/// Limiar de $k$-anonimato LGPD aplicado em modo HTTP remoto ($1 \le N < 5$).
pub const K_ANONYMITY_THRESHOLD: u64 = 5;

/// Modo de explicação solicitado pelo usuário ou cliente MCP.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExplainMode {
    /// Explicação objetiva em 2 frases (padrão).
    #[default]
    Concise,
    /// Modo educacional passo a passo, incluindo código equivalente (Python/R/SQL).
    Didactic,
}

impl ExplainMode {
    /// Faz o parsing leniente do modo de explicação.
    #[must_use]
    pub fn from_str_lenient(raw: &str) -> Self {
        if raw.trim().eq_ignore_ascii_case("didactic") {
            Self::Didactic
        } else {
            Self::Concise
        }
    }

    /// Representação textual canônica.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Concise => "concise",
            Self::Didactic => "didactic",
        }
    }
}

/// Contexto de execução compartilhado entre as ferramentas MCP.
#[derive(Debug, Clone)]
pub struct ToolExecutionContext {
    /// `true` para transporte HTTP remoto (impõe $k$-anonimato LGPD); `false` para stdio local.
    pub remote_mode: bool,
    /// Armazenamento concorrente de Recibos de Auditoria 1-Clique.
    pub receipts: Arc<ReceiptStore>,
    /// Acesso às fontes, usado só por `query_health_data`.
    pub data: Arc<DataAccess>,
}

/// Despacha a chamada de uma ferramenta MCP pelo nome, aplicando política *Fail-Closed*.
pub async fn dispatch_tool(name: &str, args: &Value, ctx: &ToolExecutionContext) -> ToolCallResult {
    let locale = parse_locale(args);
    let explain_mode = parse_explain_mode(args);

    match name {
        "list_sources" => tool_list_sources(args, locale, explain_mode, ctx),
        "resolve_municipality" => tool_resolve_municipality(args, locale, explain_mode, ctx),
        "classify_csap" => tool_classify_csap(args, locale, explain_mode, ctx),
        "compute_epidemiological_report" => {
            tool_compute_epidemiological_report(args, locale, explain_mode, ctx)
        }
        "check_data_quality" => tool_check_data_quality(args, locale, explain_mode, ctx),
        "query_health_data" => tool_query_health_data(args, locale, explain_mode, ctx).await,
        unknown => fail_closed(
            locale,
            &format!("Unknown tool '{unknown}'."),
            json!({ "requested_tool": unknown }),
        ),
    }
}

fn parse_locale(args: &Value) -> Locale {
    args.get("lang")
        .and_then(Value::as_str)
        .map(Locale::from_code)
        .unwrap_or(Locale::PtBr)
}

fn parse_explain_mode(args: &Value) -> ExplainMode {
    args.get("explain_mode")
        .and_then(Value::as_str)
        .map(ExplainMode::from_str_lenient)
        .unwrap_or(ExplainMode::Concise)
}

fn verbatim_table_instruction(locale: Locale) -> &'static str {
    translate(
        locale,
        "OBRIGATÓRIO: Reproduza 'verified_markdown_table' VERBATIM sem alterar, arredondar ou recalcular nenhum número. Cite o 'verification_receipt.receipt_path' e o 'sha256' para auditoria 1-clique.",
        "MANDATORY: Render 'verified_markdown_table' VERBATIM without altering, rounding, or recalculating any number. Cite 'verification_receipt.receipt_path' and 'sha256' for 1-click audit.",
        "OBLIGATORIO: Reproduzca 'verified_markdown_table' VERBATIM sin alterar, redondear ni recalcular ningún número. Cite 'verification_receipt.receipt_path' y el 'sha256' para auditoría en 1 clic.",
    )
}

fn fail_closed_instruction(locale: Locale) -> &'static str {
    translate(
        locale,
        "PARE. Informe ao usuário que este dado não existe, é inválido ou está indisponível. É ESTRITAMENTE PROIBIDO estimar, extrapolar ou usar memória de treinamento.",
        "STOP. Inform the user that this data does not exist, is invalid, or is unavailable. It is STRICTLY FORBIDDEN to estimate, extrapolate, or guess numbers from training memory.",
        "DETÉNGASE. Informe al usuario que este dato no existe, es inválido o no está disponible. Está ESTRICTAMENTE PROHIBIDO estimar, extrapolar o usar la memoria de entrenamiento.",
    )
}

fn k_anonymity_label(locale: Locale) -> &'static str {
    translate(
        locale,
        "< 5 (suprimido por LGPD)",
        "< 5 (suppressed for LGPD k-anonymity)",
        "< 5 (suprimido por LGPD)",
    )
}

fn should_suppress_k_anonymity(remote_mode: bool, events: u64) -> bool {
    remote_mode && events > 0 && events < K_ANONYMITY_THRESHOLD
}

fn fail_closed(locale: Locale, reason: &str, details: Value) -> ToolCallResult {
    let payload = json!({
        "status": "DATA_UNAVAILABLE",
        "lang": locale.code(),
        "reason": reason,
        "details": details,
        "instruction_for_assistant": fail_closed_instruction(locale),
    });
    ToolCallResult::from_json(payload, false)
}

/// Retira do alerta de amostra pequena a contagem suprimida por k-anonimato.
fn visible_alerts(mut alerts: Vec<GuardrailAlert>, suppressed: bool) -> Vec<GuardrailAlert> {
    for alert in &mut alerts {
        if suppressed && alert.code == GuardrailCode::SmallSampleSize {
            alert.metric_value = None;
        }
    }
    alerts
}

fn format_guardrails(alerts: &[GuardrailAlert], locale: Locale) -> (Vec<Value>, Vec<String>) {
    let mut structured = Vec::with_capacity(alerts.len());
    let mut summary = Vec::with_capacity(alerts.len());
    for alert in alerts {
        let title = alert.title(locale);
        let explanation = alert.plain_explanation(locale);
        let recommendation = alert.recommendation(locale);
        summary.push(format!("[{:?}] {title}: {explanation}", alert.severity));
        structured.push(json!({
            "code": alert.code,
            "severity": alert.severity,
            "title": title,
            "plain_explanation": explanation,
            "recommendation": recommendation,
            "metric_value": alert.metric_value,
            "threshold": alert.threshold,
            "context": alert.context,
        }));
    }
    (structured, summary)
}

struct FinalizeParams<'a> {
    tool_name: &'a str,
    locale: Locale,
    explain_mode: ExplainMode,
    source_attribution: &'a str,
    /// `true` quando os dados de entrada foram lidos da fonte, e não informados por quem chamou.
    inputs_verified: bool,
    result: Value,
    verified_markdown_table: String,
    plain_explanation: String,
    didactic_notes: Option<String>,
    equivalent_code: Option<Value>,
    guardrails_json: Vec<Value>,
    guardrails_summary: Vec<String>,
}

fn finalize_verified_response(
    params: FinalizeParams<'_>,
    ctx: &ToolExecutionContext,
) -> ToolCallResult {
    let payload_for_hash =
        serde_json::to_string_pretty(&params.result).unwrap_or_else(|_| params.result.to_string());

    let record = ReceiptRecord::new(
        params.tool_name,
        params.locale.code(),
        params.source_attribution,
        &params.verified_markdown_table,
        &params.plain_explanation,
        params.guardrails_summary,
        payload_for_hash,
        ctx.remote_mode,
    )
    .with_verified_inputs(params.inputs_verified);
    let receipt_path = record.receipt_path();
    let sha256 = record.sha256_payload.clone();
    let created_at_utc = record.created_at_utc.clone();
    let receipt_id = ctx.receipts.insert(record);

    let mut body = json!({
        "status": "OK",
        "lang": params.locale.code(),
        "explain_mode": params.explain_mode.as_str(),
        "result": params.result,
        "verified_markdown_table": params.verified_markdown_table,
        "instruction_for_assistant": verbatim_table_instruction(params.locale),
        "plain_explanation": params.plain_explanation,
        "guardrails": params.guardrails_json,
        "verification_receipt": {
            "receipt_id": receipt_id,
            "receipt_path": receipt_path,
            "sha256": sha256,
            "created_at_utc": created_at_utc,
            "scope": if params.inputs_verified { "data_and_calculation" } else { "calculation_only" },
            "inputs_verified": params.inputs_verified,
            "source_attribution": params.source_attribution,
            "remote_mode": ctx.remote_mode
        }
    });

    if params.explain_mode == ExplainMode::Didactic
        && let Some(obj) = body.as_object_mut()
    {
        if let Some(notes) = params.didactic_notes {
            obj.insert("didactic_notes".to_string(), Value::String(notes));
        }
        if let Some(code) = params.equivalent_code {
            obj.insert("equivalent_code".to_string(), code);
        }
    }

    ToolCallResult::from_json(body, false)
}
