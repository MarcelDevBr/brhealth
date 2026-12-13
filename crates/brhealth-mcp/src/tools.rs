// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Ferramentas Determinísticas e Estritamente Tipadas do `brhealth-mcp`
//!
//! Implementa 6 ferramentas MCP 100% determinísticas respaldadas pelo [`brhealth_core`],
//! com suporte trilíngue (`pt-BR`/`en`/`es`), modo didático (`concise`/`didactic`),
//! política *Fail-Closed* (`DATA_UNAVAILABLE`), $k$-anonimato ($k \ge 5$) em modo remoto
//! e geração automática de Recibo de Verificação 1-Clique (W3C PROV-O + SHA-256).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use serde_json::{Value, json};

use brhealth_core::SourceRegistry;
use brhealth_core::domain::analytics::csap::{classify_cid10, compute_primary_care_roi};
use brhealth_core::domain::analytics::guardrails::{
    GuardrailAlert, GuardrailInput, compute_poisson_rate_ci95, evaluate_guardrails,
};
use brhealth_core::domain::analytics::mortality::{
    DEFAULT_CUTOFF_AGE_BR, compute_age_standardized_mortality_rate, compute_apvp, compute_apvp_rate,
};
use brhealth_core::domain::analytics::survey::{
    compute_cronbach_alpha, compute_descriptive_stats, compute_pearson_r, compute_spearman_rho,
};
use brhealth_core::domain::i18n::{Locale, translate};
use brhealth_core::domain::source_spi::SourceCategory;
use brhealth_core::domain::transforms::ibge::{
    calculate_ibge_dv, harmonize_ibge_code, reconcile_historical_ibge_code,
};
use brhealth_core::domain::transforms::ontology::{
    BiologicalSex, Icd10Code, MedicalOntologyHarmonizer,
};
use brhealth_core::domain::transforms::validators::{
    extract_cbo_family, validate_cbo, validate_cnes, validate_cns, validate_coren, validate_crm,
};

use crate::protocol::{ToolCallResult, ToolDefinition};
use crate::receipt::{ReceiptRecord, ReceiptStore};

/// Ano máximo oficialmente suportado para validação temporal (*Fail-Closed* para anos futuros).
pub const MAX_SUPPORTED_YEAR: u16 = 2026;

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
}

/// Retorna as definições JSON Schema das 6 ferramentas determinísticas do `brhealth-mcp`.
#[must_use]
pub fn tool_definitions() -> Vec<ToolDefinition> {
    let lang_prop = json!({
        "type": "string",
        "enum": ["pt", "en", "es"],
        "description": "Output language (pt, en, or es). Defaults to pt."
    });
    let explain_prop = json!({
        "type": "string",
        "enum": ["concise", "didactic"],
        "description": "Explanation depth: 'concise' (2 sentences) or 'didactic' (step-by-step + equivalent code)."
    });

    vec![
        ToolDefinition {
            name: "list_sources".to_string(),
            description: "Lists all official public health and social determinant data sources registered in BRHealth (DATASUS, IBGE, INMET, WHO, PAHO, Copernicus), with temporal coverage and category filtering.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "category": {
                        "type": "string",
                        "enum": ["clinical", "vital", "socio", "climate", "infrastructure", "financial", "global"],
                        "description": "Optional source category filter."
                    },
                    "lang": lang_prop,
                    "explain_mode": explain_prop
                },
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "resolve_municipality".to_string(),
            description: "Validates and harmonizes Brazilian IBGE municipality codes (6 or 7 digits via Luhn Modulo 10 + 1970-2026 historical territorial reconciliation) and optionally validates Brazilian health identifiers (CNS, CNES, CBO, CRM, COREN).".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ibge_code": {
                        "type": "string",
                        "description": "IBGE municipality code with 6 or 7 digits (e.g., '355030' or '3550308')."
                    },
                    "reference_year": {
                        "type": "integer",
                        "minimum": 1970,
                        "maximum": 2026,
                        "description": "Optional reference year for historical territorial reconciliation (e.g., 1985 for Tocantins/Goiás)."
                    },
                    "cns": { "type": "string", "description": "Optional 15-digit CNS (Cartão Nacional de Saúde) to validate." },
                    "cnes": { "type": "string", "description": "Optional 7-digit CNES establishment code to validate." },
                    "cbo": { "type": "string", "description": "Optional 6-digit CBO occupation code to validate." },
                    "crm": { "type": "string", "description": "Optional CRM medical council registration (e.g., '123456-SP')." },
                    "coren": { "type": "string", "description": "Optional COREN nursing council registration (e.g., 'COREN-SP 123456-ENF')." },
                    "lang": lang_prop,
                    "explain_mode": explain_prop
                },
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "classify_csap".to_string(),
            description: "Classifies an ICD-10 (CID-10) code under the Brazilian CSAP list (Portaria MS/SAS 221/2008), identifies its WHO ICD-10 chapter, checks sex/age biological consistency, and provides ICD-9, ICD-11, and SNOMED-CT cross-mappings.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "cid10": {
                        "type": "string",
                        "description": "ICD-10 / CID-10 code (e.g., 'J45', 'I10', 'O80', 'S06.0')."
                    },
                    "sex": {
                        "type": "string",
                        "enum": ["M", "F", "U"],
                        "description": "Optional biological sex ('M', 'F', or 'U') for consistency check."
                    },
                    "age_years": {
                        "type": "integer",
                        "minimum": 0,
                        "maximum": 130,
                        "description": "Optional age in years for biological consistency check."
                    },
                    "lang": lang_prop,
                    "explain_mode": explain_prop
                },
                "required": ["cid10"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "compute_epidemiological_report".to_string(),
            description: "Deterministically computes epidemiological and health economics indicators (APVP/YLL with Byar 95% Poisson CI, WHO Direct Age-Standardized Mortality Rate, or Primary Care ROI) with automatic biostatistical guardrails, LGPD k-anonymity in remote mode, and a 1-Click Verification Receipt.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "indicator": {
                        "type": "string",
                        "enum": ["apvp", "standardized_mortality", "primary_care_roi"],
                        "description": "Epidemiological or economic indicator to compute."
                    },
                    "year": {
                        "type": "integer",
                        "description": "Reference epidemiological year (must be <= 2026; future years return DATA_UNAVAILABLE)."
                    },
                    "jurisdiction": {
                        "type": "string",
                        "description": "Optional municipality/UF label for reporting."
                    },
                    "ages": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 0, "maximum": 130 },
                        "description": "Required for indicator='apvp': list of ages at death in years."
                    },
                    "cutoff_age": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 120,
                        "description": "Optional premature mortality cutoff age for APVP (default: 70)."
                    },
                    "population": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "Optional reference population for APVP rate per 100k and Byar 95% CI."
                    },
                    "observed_deaths_by_age": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 0 },
                        "description": "Required for indicator='standardized_mortality': exactly 18 quinquennial age-group death counts (0-4 .. 85+)."
                    },
                    "local_pop_by_age": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 0 },
                        "description": "Required for indicator='standardized_mortality': exactly 18 quinquennial age-group population counts (0-4 .. 85+)."
                    },
                    "avoidable_cost_brl": {
                        "type": "number",
                        "minimum": 0,
                        "description": "Required for indicator='primary_care_roi': direct avoidable CSAP hospital cost in BRL."
                    },
                    "investment_brl": {
                        "type": "number",
                        "exclusiveMinimum": 0,
                        "description": "Required for indicator='primary_care_roi': primary care budgetary investment in BRL."
                    },
                    "attributable_fraction": {
                        "type": "number",
                        "minimum": 0,
                        "maximum": 1,
                        "description": "Optional attributable impact fraction in [0.0, 1.0] (default: 0.50)."
                    },
                    "csap_events": {
                        "type": "integer",
                        "minimum": 0,
                        "description": "Optional CSAP hospitalization count for sample-size guardrails and LGPD k-anonymity."
                    },
                    "comparing_crude_rates": {
                        "type": "boolean",
                        "description": "Set true if comparing crude rates across different territories or periods."
                    },
                    "ill_defined_causes_pct": {
                        "type": "number",
                        "minimum": 0,
                        "maximum": 100,
                        "description": "Optional percentage of ICD-10 R00-R99 ill-defined causes."
                    },
                    "lang": lang_prop,
                    "explain_mode": explain_prop
                },
                "required": ["indicator"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "analyze_research_survey".to_string(),
            description: "Deterministically analyzes primary research / TCC / TPB (TCP) survey data in Rust: descriptive statistics (mean, SD, median, IQR), Cronbach's alpha internal consistency, Pearson r, or Spearman rho, returning a verified Markdown table, trilingual interpretation, didactic notes, and a 1-Click Verification Receipt.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "analysis_type": {
                        "type": "string",
                        "enum": ["descriptive", "cronbach_alpha", "pearson", "spearman"],
                        "description": "Statistical analysis to execute."
                    },
                    "variable_name": {
                        "type": "string",
                        "description": "Optional variable or construct label (e.g., 'Intenção Comportamental TCP')."
                    },
                    "values": {
                        "type": "array",
                        "items": { "type": "number" },
                        "description": "Required for analysis_type='descriptive': numeric observations."
                    },
                    "items": {
                        "type": "array",
                        "items": {
                            "type": "array",
                            "items": { "type": "number" }
                        },
                        "description": "Required for analysis_type='cronbach_alpha': matrix of k>=2 item columns with n>=2 respondents each."
                    },
                    "x": {
                        "type": "array",
                        "items": { "type": "number" },
                        "description": "Required for 'pearson' and 'spearman': first numeric series."
                    },
                    "y": {
                        "type": "array",
                        "items": { "type": "number" },
                        "description": "Required for 'pearson' and 'spearman': second numeric series."
                    },
                    "lang": lang_prop,
                    "explain_mode": explain_prop
                },
                "required": ["analysis_type"],
                "additionalProperties": false
            }),
        },
        ToolDefinition {
            name: "check_data_quality".to_string(),
            description: "Evaluates biostatistical guardrails (small sample N<20, age-structure bias, ill-defined causes >10%, high missingness >15%, preliminary year, biological inconsistencies) and optional Byar 95% Poisson CI, enforcing Fail-Closed and LGPD k-anonymity.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "total_rows": {
                        "type": "integer",
                        "minimum": 0,
                        "description": "Total records evaluated."
                    },
                    "event_count": {
                        "type": "integer",
                        "minimum": 0,
                        "description": "Optional numerator event count."
                    },
                    "population": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "Optional population at risk for Byar 95% Poisson CI per 100k."
                    },
                    "year": {
                        "type": "integer",
                        "description": "Optional epidemiological year (<= 2026)."
                    },
                    "comparing_crude_rates": { "type": "boolean" },
                    "biological_inconsistencies": { "type": "integer", "minimum": 0 },
                    "ill_defined_causes_pct": { "type": "number", "minimum": 0, "maximum": 100 },
                    "null_rates": {
                        "type": "object",
                        "additionalProperties": { "type": "number", "minimum": 0, "maximum": 1 },
                        "description": "Optional map of column name to missingness fraction in [0.0, 1.0]."
                    },
                    "lang": lang_prop,
                    "explain_mode": explain_prop
                },
                "required": ["total_rows"],
                "additionalProperties": false
            }),
        },
    ]
}

/// Despacha a chamada de uma ferramenta MCP pelo nome, aplicando política *Fail-Closed*.
#[must_use]
pub fn dispatch_tool(name: &str, args: &Value, ctx: &ToolExecutionContext) -> ToolCallResult {
    let locale = parse_locale(args);
    let explain_mode = parse_explain_mode(args);

    match name {
        "list_sources" => tool_list_sources(args, locale, explain_mode, ctx),
        "resolve_municipality" => tool_resolve_municipality(args, locale, explain_mode, ctx),
        "classify_csap" => tool_classify_csap(args, locale, explain_mode, ctx),
        "compute_epidemiological_report" => {
            tool_compute_epidemiological_report(args, locale, explain_mode, ctx)
        }
        "analyze_research_survey" => tool_analyze_research_survey(args, locale, explain_mode, ctx),
        "check_data_quality" => tool_check_data_quality(args, locale, explain_mode, ctx),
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
    );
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
            "standard": "W3C PROV-O",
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

fn match_category_filter(filter: &str, category: &SourceCategory) -> bool {
    match filter.trim().to_ascii_lowercase().as_str() {
        "clinical" => *category == SourceCategory::ClinicalMorbidity,
        "vital" => *category == SourceCategory::VitalStatistics,
        "socio" => *category == SourceCategory::SocioDemographic,
        "climate" => *category == SourceCategory::EnvironmentalPlanetary,
        "infrastructure" => *category == SourceCategory::AssistanceInfrastructure,
        "financial" => *category == SourceCategory::FinancialAdministrative,
        "global" => *category == SourceCategory::GlobalBurdenIndicators,
        _ => false,
    }
}

fn tool_list_sources(
    args: &Value,
    locale: Locale,
    explain_mode: ExplainMode,
    ctx: &ToolExecutionContext,
) -> ToolCallResult {
    let category_filter = args.get("category").and_then(Value::as_str);
    if let Some(cat) = category_filter
        && !matches!(
            cat.trim().to_ascii_lowercase().as_str(),
            "clinical" | "vital" | "socio" | "climate" | "infrastructure" | "financial" | "global"
        )
    {
        return fail_closed(
            locale,
            &format!("Unsupported source category '{cat}'."),
            json!({ "category": cat }),
        );
    }

    let registry = SourceRegistry::standard();
    let mut sources = registry.list_all();
    if let Some(cat) = category_filter {
        sources.retain(|m| match_category_filter(cat, &m.category));
    }
    sources.sort_by(|a, b| a.id.cmp(b.id));

    let items: Vec<Value> = sources
        .iter()
        .map(|m| {
            json!({
                "id": m.id,
                "display_name": m.display_name,
                "maintaining_agency": m.maintaining_agency,
                "category": m.category,
                "temporal_resolution": m.temporal_resolution,
                "spatial_resolution": m.spatial_resolution,
                "supported_years_start": *m.supported_years.start(),
                "supported_years_end": *m.supported_years.end(),
                "requires_authentication": m.requires_authentication
            })
        })
        .collect();

    let (col_id, col_name, col_agency, col_years) = match locale {
        Locale::PtBr => ("ID", "Fonte", "Órgão", "Anos"),
        Locale::En => ("ID", "Source", "Agency", "Years"),
        Locale::Es => ("ID", "Fuente", "Organismo", "Años"),
    };

    let mut md = format!(
        "| {col_id} | {col_name} | {col_agency} | {col_years} |\n| :--- | :--- | :--- | :--- |\n"
    );
    for m in &sources {
        let _ = writeln!(
            md,
            "| `{}` | {} | {} | {}–{} |",
            m.id,
            m.display_name,
            m.maintaining_agency,
            m.supported_years.start(),
            m.supported_years.end()
        );
    }

    let count = sources.len();
    let plain_explanation = match locale {
        Locale::PtBr => format!(
            "O catálogo oficial do BRHealth possui {count} fontes determinísticas registradas para a consulta solicitada. Todos os dados são extraídos diretamente de repositórios governamentais e científicos com proveniência W3C PROV-O."
        ),
        Locale::En => format!(
            "The official BRHealth catalog contains {count} registered deterministic data sources for your filter. All datasets originate from official governmental and scientific repositories with W3C PROV-O provenance."
        ),
        Locale::Es => format!(
            "El catálogo oficial de BRHealth cuenta con {count} fuentes determinísticas registradas para el filtro solicitado. Todos los datos provienen de repositorios oficiales con trazabilidad W3C PROV-O."
        ),
    };

    let didactic_notes = Some(
        translate(
            locale,
            "Cada fonte registrada implementa a interface hexagonal HealthDataSourceSPI com esquema canônico Apache Arrow e manifesto SHA-256.",
            "Each registered source implements the hexagonal HealthDataSourceSPI contract with a canonical Apache Arrow schema and SHA-256 manifest.",
            "Cada fuente registrada implementa el contrato hexagonal HealthDataSourceSPI con esquema canónico Apache Arrow y manifiesto SHA-256.",
        )
        .to_string(),
    );

    finalize_verified_response(
        FinalizeParams {
            tool_name: "list_sources",
            locale,
            explain_mode,
            source_attribution: "brhealth_core::SourceRegistry::standard()",
            result: json!({ "total_sources": count, "category_filter": category_filter, "sources": items }),
            verified_markdown_table: md,
            plain_explanation,
            didactic_notes,
            equivalent_code: Some(json!({
                "rust": "let registry = brhealth_core::SourceRegistry::standard();\nlet sources = registry.list_all();"
            })),
            guardrails_json: Vec::new(),
            guardrails_summary: Vec::new(),
        },
        ctx,
    )
}

fn tool_resolve_municipality(
    args: &Value,
    locale: Locale,
    explain_mode: ExplainMode,
    ctx: &ToolExecutionContext,
) -> ToolCallResult {
    let ibge_code = args.get("ibge_code").and_then(Value::as_str);
    let reference_year = args
        .get("reference_year")
        .and_then(Value::as_u64)
        .and_then(|y| u16::try_from(y).ok());
    let cns = args.get("cns").and_then(Value::as_str);
    let cnes = args.get("cnes").and_then(Value::as_str);
    let cbo = args.get("cbo").and_then(Value::as_str);
    let crm = args.get("crm").and_then(Value::as_str);
    let coren = args.get("coren").and_then(Value::as_str);

    if let Some(year) = reference_year
        && year > MAX_SUPPORTED_YEAR
    {
        return fail_closed(
            locale,
            &format!(
                "Reference year {year} exceeds maximum supported year ({MAX_SUPPORTED_YEAR})."
            ),
            json!({ "reference_year": year, "max_supported_year": MAX_SUPPORTED_YEAR }),
        );
    }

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
        let reconciled = reconcile_historical_ibge_code(raw_ibge, reference_year);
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
                    "historical_transition_applied": historical_changed,
                    "reference_year": reference_year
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
                    "historical_transition_applied": true,
                    "reference_year": reference_year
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
                    "historical_transition_applied": false,
                    "reference_year": reference_year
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

fn tool_classify_csap(
    args: &Value,
    locale: Locale,
    explain_mode: ExplainMode,
    ctx: &ToolExecutionContext,
) -> ToolCallResult {
    let Some(raw_cid) = args.get("cid10").and_then(Value::as_str) else {
        return fail_closed(
            locale,
            "Missing required parameter 'cid10'.",
            json!({ "missing": "cid10" }),
        );
    };

    let Some(parsed) = Icd10Code::parse(raw_cid) else {
        return fail_closed(
            locale,
            &format!("Invalid ICD-10 (CID-10) code '{raw_cid}'."),
            json!({ "cid10": raw_cid }),
        );
    };

    let csap_group = classify_cid10(raw_cid);
    let chapter = parsed.chapter();
    let harmonizer = MedicalOntologyHarmonizer::new();
    let icd9 = harmonizer.map_icd10_to_icd9(raw_cid);
    let icd11 = harmonizer.map_icd10_to_icd11(raw_cid);
    let snomed = harmonizer.map_icd10_to_snomed(raw_cid);

    let sex_opt = args.get("sex").and_then(Value::as_str);
    let age_opt = args
        .get("age_years")
        .and_then(Value::as_u64)
        .and_then(|a| u16::try_from(a).ok());

    let mut bio_inconsistencies = 0_u64;
    let bio_check = if sex_opt.is_some() || age_opt.is_some() {
        let sex = sex_opt
            .map(BiologicalSex::from_str_lenient)
            .unwrap_or(BiologicalSex::Unknown);
        let age = age_opt.unwrap_or(30);
        match parsed.validate_biological_consistency(sex, age) {
            Ok(()) => json!({ "checked": true, "consistent": true, "message": Value::Null }),
            Err(err) => {
                bio_inconsistencies = 1;
                json!({ "checked": true, "consistent": false, "message": err.to_string() })
            }
        }
    } else {
        json!({ "checked": false, "consistent": Value::Null, "message": Value::Null })
    };

    let report = evaluate_guardrails(&GuardrailInput {
        total_rows: 1,
        event_count: Some(25), // single code lookup, do not trigger small-sample warning
        comparing_crude_rates: false,
        null_rates: BTreeMap::new(),
        biological_inconsistencies: bio_inconsistencies,
        ill_defined_causes_pct: if chapter.roman_numeral() == "XVIII" {
            Some(100.0)
        } else {
            None
        },
        is_preliminary_year: false,
        include_observational_disclaimer: false,
    });
    let (guardrails_json, guardrails_summary) = format_guardrails(&report.warnings, locale);

    let csap_label = match csap_group {
        Some(g) => format!("CSAP — Group {}: {}", g.id(), g.name()),
        None => translate(
            locale,
            "Não-CSAP (fora da Portaria MS/SAS 221/2008)",
            "Non-CSAP (outside Portaria MS/SAS 221/2008)",
            "No-CSAP (fuera de la Portaria MS/SAS 221/2008)",
        )
        .to_string(),
    };

    let (h_field, h_val) = match locale {
        Locale::PtBr => ("Campo", "Valor Verificado"),
        Locale::En => ("Field", "Verified Value"),
        Locale::Es => ("Campo", "Valor Verificado"),
    };
    let md = format!(
        "| {h_field} | {h_val} |\n\
         | :--- | :--- |\n\
         | CID-10 / ICD-10 | `{}` |\n\
         | Chapter | {} — {} |\n\
         | CSAP (Portaria 221/2008) | {} |\n\
         | ICD-9 | {} |\n\
         | ICD-11 | {} |\n\
         | SNOMED-CT | {} |\n",
        raw_cid.trim().to_uppercase(),
        chapter.roman_numeral(),
        chapter.title_pt(),
        csap_label,
        icd9.as_deref().unwrap_or("N/A"),
        icd11.as_deref().unwrap_or("N/A"),
        snomed.as_deref().unwrap_or("N/A"),
    );

    let plain_explanation = match (csap_group, locale) {
        (Some(g), Locale::PtBr) => format!(
            "O código {} pertence ao Capítulo {} da CID-10 e é classificado como Condição Sensível à Atenção Primária (CSAP — Grupo {}: {}), indicando internação potencialmente evitável com manejo oportuno na Atenção Primária.",
            raw_cid.trim().to_uppercase(),
            chapter.roman_numeral(),
            g.id(),
            g.name()
        ),
        (Some(g), Locale::En) => format!(
            "Code {} belongs to ICD-10 Chapter {} and is classified as an Ambulatory Care Sensitive Condition (CSAP Group {}: {}), meaning hospitalizations are potentially avoidable through timely primary care.",
            raw_cid.trim().to_uppercase(),
            chapter.roman_numeral(),
            g.id(),
            g.name()
        ),
        (Some(g), Locale::Es) => format!(
            "El código {} pertenece al Capítulo {} de la CIE-10 y está clasificado como Condición Sensible a la Atención Primaria (CSAP Grupo {}: {}), lo que indica hospitalización potencialmente evitable con atención primaria oportuna.",
            raw_cid.trim().to_uppercase(),
            chapter.roman_numeral(),
            g.id(),
            g.name()
        ),
        (None, Locale::PtBr) => format!(
            "O código {} pertence ao Capítulo {} da CID-10 e NÃO integra a lista oficial brasileira de Condições Sensíveis à Atenção Primária (Portaria MS/SAS 221/2008).",
            raw_cid.trim().to_uppercase(),
            chapter.roman_numeral()
        ),
        (None, Locale::En) => format!(
            "Code {} belongs to ICD-10 Chapter {} and is NOT part of Brazil's official Ambulatory Care Sensitive Conditions list (Portaria MS/SAS 221/2008).",
            raw_cid.trim().to_uppercase(),
            chapter.roman_numeral()
        ),
        (None, Locale::Es) => format!(
            "El código {} pertenece al Capítulo {} de la CIE-10 y NO forma parte de la lista oficial brasileña de Condiciones Sensibles a la Atención Primaria (Portaria MS/SAS 221/2008).",
            raw_cid.trim().to_uppercase(),
            chapter.roman_numeral()
        ),
    };

    let result = json!({
        "cid10": raw_cid.trim().to_uppercase(),
        "category": parsed.category().to_uppercase(),
        "chapter_roman": chapter.roman_numeral(),
        "chapter_title_pt": chapter.title_pt(),
        "is_csap": csap_group.is_some(),
        "csap_group_id": csap_group.map(|g| g.id()),
        "csap_group_name": csap_group.map(|g| g.name()),
        "biological_consistency": bio_check,
        "cross_mapping": {
            "icd9": icd9,
            "icd11": icd11,
            "snomed_ct": snomed
        }
    });

    finalize_verified_response(
        FinalizeParams {
            tool_name: "classify_csap",
            locale,
            explain_mode,
            source_attribution: "brhealth_core::domain::{analytics::csap, transforms::ontology}",
            result,
            verified_markdown_table: md,
            plain_explanation,
            didactic_notes: Some(
                translate(
                    locale,
                    "A Portaria MS/SAS nº 221/2008 organiza 19 grupos de causas evitáveis pela Atenção Primária à Saúde (APS). A verificação biológica checa incompatibilidades de sexo (ex.: causas obstétricas em sexo masculino) e idade (ex.: perinatais > 1 ano).",
                    "Brazil's Portaria MS/SAS 221/2008 defines 19 groups of hospitalizations avoidable through effective Primary Health Care. Biological consistency checks flag sex-specific and age-implausible diagnoses.",
                    "La Portaria MS/SAS 221/2008 define 19 grupos de hospitalizaciones evitables mediante Atención Primaria oportuna. La verificación biológica detecta diagnósticos incompatibles con el sexo o la edad.",
                )
                .to_string(),
            ),
            equivalent_code: Some(json!({
                "rust": "let group = brhealth_core::domain::analytics::csap::classify_cid10(\"J45\");"
            })),
            guardrails_json,
            guardrails_summary,
        },
        ctx,
    )
}

fn tool_compute_epidemiological_report(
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
        && y > MAX_SUPPORTED_YEAR
    {
        return fail_closed(
            locale,
            &format!("Year {y} is not available (maximum supported year is {MAX_SUPPORTED_YEAR})."),
            json!({ "year": y, "max_supported_year": MAX_SUPPORTED_YEAR }),
        );
    }

    let is_preliminary_year = year.is_some_and(|y| y >= 2025);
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
    let (guardrails_json, guardrails_summary) = format_guardrails(&report.warnings, locale);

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
        Locale::PtBr => ("Indicador (APVP / YLL)", "Valor Verificado"),
        Locale::En => ("Indicator (YLL / APVP)", "Verified Value"),
        Locale::Es => ("Indicador (AVPP / APVP)", "Valor Verificado"),
    };
    let mut md = format!(
        "| {h_metric} | {h_value} |\n\
         | :--- | ---: |\n\
         | Jurisdiction / Year | {jurisdiction} / {} |\n\
         | Cutoff Age | {cutoff} |\n\
         | Premature Deaths | {premature_display} |\n\
         | Total APVP (Years Lost) | {apvp_display} |\n\
         | Mean Years Lost / Premature Death | {mean_years_lost:.2} |\n",
        year.map_or_else(|| "N/A".to_string(), |y| y.to_string())
    );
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
    let (guardrails_json, guardrails_summary) = format_guardrails(&report.warnings, locale);
    let suppressed_str = k_anonymity_label(locale);

    let (h_metric, h_val) = match locale {
        Locale::PtBr => ("Indicador (Padronização OMS)", "Valor Verificado"),
        Locale::En => ("Indicator (WHO Direct Standardization)", "Verified Value"),
        Locale::Es => ("Indicador (Estandarización OMS)", "Valor Verificado"),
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
    let attributable_fraction = args
        .get("attributable_fraction")
        .and_then(Value::as_f64)
        .unwrap_or(0.50);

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
    let (guardrails_json, guardrails_summary) = format_guardrails(&report.warnings, locale);

    let (h_metric, h_val) = match locale {
        Locale::PtBr => ("Métrica Econômica (APS / CSAP)", "Valor Verificado"),
        Locale::En => (
            "Health Economics Metric (Primary Care / CSAP)",
            "Verified Value",
        ),
        Locale::Es => ("Métrica Económica (APS / CSAP)", "Valor Verificado"),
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

fn parse_f64_array(args: &Value, key: &str) -> Result<Vec<f64>, String> {
    let Some(arr) = args.get(key).and_then(Value::as_array) else {
        return Err(format!("Missing required numeric array '{key}'."));
    };
    let mut out = Vec::with_capacity(arr.len());
    for v in arr {
        match v.as_f64() {
            Some(n) if n.is_finite() => out.push(n),
            _ => {
                return Err(format!(
                    "Array '{key}' contains non-numeric or non-finite value."
                ));
            }
        }
    }
    Ok(out)
}

fn tool_analyze_research_survey(
    args: &Value,
    locale: Locale,
    explain_mode: ExplainMode,
    ctx: &ToolExecutionContext,
) -> ToolCallResult {
    let Some(analysis_type) = args.get("analysis_type").and_then(Value::as_str) else {
        return fail_closed(
            locale,
            "Missing required parameter 'analysis_type'.",
            json!({ "missing": "analysis_type" }),
        );
    };
    let variable_name = args
        .get("variable_name")
        .and_then(Value::as_str)
        .unwrap_or("Variable");

    match analysis_type {
        "descriptive" => {
            let values = match parse_f64_array(args, "values") {
                Ok(v) => v,
                Err(msg) => {
                    return fail_closed(locale, &msg, json!({ "analysis_type": "descriptive" }));
                }
            };
            let stats = match compute_descriptive_stats(&values) {
                Ok(s) => s,
                Err(err) => {
                    return fail_closed(
                        locale,
                        &err.to_string(),
                        json!({ "analysis_type": "descriptive" }),
                    );
                }
            };
            let report = evaluate_guardrails(&GuardrailInput {
                total_rows: stats.n as u64,
                event_count: Some(stats.n as u64),
                comparing_crude_rates: false,
                null_rates: BTreeMap::new(),
                biological_inconsistencies: 0,
                ill_defined_causes_pct: None,
                is_preliminary_year: false,
                include_observational_disclaimer: true,
            });
            let (guardrails_json, guardrails_summary) = format_guardrails(&report.warnings, locale);

            let md = format!(
                "| Metric ({variable_name}) | Value |\n\
                 | :--- | ---: |\n\
                 | n | {} |\n\
                 | Mean | {:.4} |\n\
                 | Std Dev (s) | {:.4} |\n\
                 | Median (Q2) | {:.4} |\n\
                 | Q1 (25th) | {:.4} |\n\
                 | Q3 (75th) | {:.4} |\n\
                 | IQR | {:.4} |\n\
                 | Min | {:.4} |\n\
                 | Max | {:.4} |\n",
                stats.n,
                stats.mean,
                stats.std_dev,
                stats.median,
                stats.q1,
                stats.q3,
                stats.iqr,
                stats.min,
                stats.max
            );

            let plain_explanation = match locale {
                Locale::PtBr => format!(
                    "Na amostra de n = {} para '{variable_name}', a média foi {:.2} (DP = {:.2}) e a mediana {:.2} (IQR = {:.2}). Em pesquisas transversais/Likert, estatísticas descritivas resumem a distribuição observada sem estabelecer causalidade.",
                    stats.n, stats.mean, stats.std_dev, stats.median, stats.iqr
                ),
                Locale::En => format!(
                    "In a sample of n = {} for '{variable_name}', the mean was {:.2} (SD = {:.2}) and the median was {:.2} (IQR = {:.2}). In cross-sectional/Likert surveys, descriptive statistics summarize observed distributions without establishing causation.",
                    stats.n, stats.mean, stats.std_dev, stats.median, stats.iqr
                ),
                Locale::Es => format!(
                    "En una muestra de n = {} para '{variable_name}', la media fue {:.2} (DE = {:.2}) y la mediana {:.2} (RIC = {:.2}). En encuestas transversales/Likert, la estadística descriptiva resume la distribución observada sin establecer causalidad.",
                    stats.n, stats.mean, stats.std_dev, stats.median, stats.iqr
                ),
            };

            finalize_verified_response(
                FinalizeParams {
                    tool_name: "analyze_research_survey",
                    locale,
                    explain_mode,
                    source_attribution: "brhealth_core::domain::analytics::survey::compute_descriptive_stats",
                    result: json!({ "analysis_type": "descriptive", "variable_name": variable_name, "stats": stats }),
                    verified_markdown_table: md,
                    plain_explanation,
                    didactic_notes: Some(
                        translate(
                            locale,
                            "Reportar simultaneamente Média/DP e Mediana/IQR (quartis R Tipo 7) protege a interpretação contra assimetrias comuns em escalas Likert.",
                            "Reporting both Mean/SD and Median/IQR (R Type-7 quartiles) protects interpretation against skewness common in Likert scales.",
                            "Reportar simultáneamente Media/DE y Mediana/RIC (cuartiles R Tipo 7) protege la interpretación frente a asimetrías frecuentes en escalas Likert.",
                        )
                        .to_string(),
                    ),
                    equivalent_code: Some(json!({
                        "r": "summary(values); sd(values); IQR(values)",
                        "python": "import numpy as np\nnp.mean(values), np.std(values, ddof=1), np.median(values)"
                    })),
                    guardrails_json,
                    guardrails_summary,
                },
                ctx,
            )
        }
        "cronbach_alpha" => {
            let Some(items_arr) = args.get("items").and_then(Value::as_array) else {
                return fail_closed(
                    locale,
                    "Analysis 'cronbach_alpha' requires 'items' (array of numeric arrays).",
                    json!({ "missing": "items" }),
                );
            };
            let mut matrix = Vec::with_capacity(items_arr.len());
            for row in items_arr {
                let Some(inner) = row.as_array() else {
                    return fail_closed(
                        locale,
                        "Each element of 'items' must be an array of numbers.",
                        json!({}),
                    );
                };
                let mut col = Vec::with_capacity(inner.len());
                for v in inner {
                    match v.as_f64() {
                        Some(n) if n.is_finite() => col.push(n),
                        _ => {
                            return fail_closed(
                                locale,
                                "Matrix 'items' contains non-numeric or non-finite values.",
                                json!({}),
                            );
                        }
                    }
                }
                matrix.push(col);
            }

            let res = match compute_cronbach_alpha(&matrix) {
                Ok(r) => r,
                Err(err) => {
                    return fail_closed(
                        locale,
                        &err.to_string(),
                        json!({ "analysis_type": "cronbach_alpha" }),
                    );
                }
            };
            let report = evaluate_guardrails(&GuardrailInput {
                total_rows: res.num_respondents as u64,
                event_count: Some(res.num_respondents as u64),
                comparing_crude_rates: false,
                null_rates: BTreeMap::new(),
                biological_inconsistencies: 0,
                ill_defined_causes_pct: None,
                is_preliminary_year: false,
                include_observational_disclaimer: true,
            });
            let (guardrails_json, guardrails_summary) = format_guardrails(&report.warnings, locale);

            let reliability_label = res.reliability.label(locale);
            let interpretation = res.interpretation(locale);
            let md = format!(
                "| Metric ({variable_name}) | Value |\n\
                 | :--- | ---: |\n\
                 | Cronbach's Alpha (α) | {:.4} |\n\
                 | Reliability (George & Mallery) | {reliability_label} |\n\
                 | Items (k) | {} |\n\
                 | Respondents (n) | {} |\n\
                 | Sum of Item Variances | {:.4} |\n\
                 | Total Score Variance | {:.4} |\n",
                res.alpha,
                res.num_items,
                res.num_respondents,
                res.sum_item_variances,
                res.total_score_variance
            );

            let plain_explanation = format!(
                "{interpretation} (α = {:.3}, k = {}, n = {}). {}",
                res.alpha,
                res.num_items,
                res.num_respondents,
                translate(
                    locale,
                    "Consistência interna avalia confiabilidade da escala, não relação causal.",
                    "Internal consistency evaluates scale reliability, not causal relationships.",
                    "La consistencia interna evalúa la fiabilidad de la escala, no relaciones causales.",
                )
            );

            finalize_verified_response(
                FinalizeParams {
                    tool_name: "analyze_research_survey",
                    locale,
                    explain_mode,
                    source_attribution: "brhealth_core::domain::analytics::survey::compute_cronbach_alpha",
                    result: json!({
                        "analysis_type": "cronbach_alpha",
                        "variable_name": variable_name,
                        "cronbach": res,
                        "reliability_label": reliability_label,
                        "interpretation": interpretation
                    }),
                    verified_markdown_table: md,
                    plain_explanation,
                    didactic_notes: Some(
                        translate(
                            locale,
                            "Alfa de Cronbach: α = (k/(k-1)) × (1 - Σσ²_i / σ²_T). Na Teoria do Comportamento Planejado (TCP), valores α ≥ 0,70 são geralmente aceitos para escalas de construtos.",
                            "Cronbach's Alpha: α = (k/(k-1)) × (1 - Σσ²_i / σ²_T). In Theory of Planned Behavior (TPB) surveys, α ≥ 0.70 is typically accepted for construct reliability.",
                            "Alfa de Cronbach: α = (k/(k-1)) × (1 - Σσ²_i / σ²_T). En la Teoría del Comportamiento Planificado (TCP), valores α ≥ 0,70 suelen aceptarse para fiabilidad de constructos.",
                        )
                        .to_string(),
                    ),
                    equivalent_code: Some(json!({
                        "r": "psych::alpha(df_items)$total$raw_alpha"
                    })),
                    guardrails_json,
                    guardrails_summary,
                },
                ctx,
            )
        }
        "pearson" | "spearman" => {
            let x = match parse_f64_array(args, "x") {
                Ok(v) => v,
                Err(msg) => {
                    return fail_closed(locale, &msg, json!({ "analysis_type": analysis_type }));
                }
            };
            let y = match parse_f64_array(args, "y") {
                Ok(v) => v,
                Err(msg) => {
                    return fail_closed(locale, &msg, json!({ "analysis_type": analysis_type }));
                }
            };
            let coeff = if analysis_type == "pearson" {
                compute_pearson_r(&x, &y)
            } else {
                compute_spearman_rho(&x, &y)
            };
            let val = match coeff {
                Ok(c) => c,
                Err(err) => {
                    return fail_closed(
                        locale,
                        &err.to_string(),
                        json!({ "analysis_type": analysis_type }),
                    );
                }
            };

            let n = x.len();
            let report = evaluate_guardrails(&GuardrailInput {
                total_rows: n as u64,
                event_count: Some(n as u64),
                comparing_crude_rates: false,
                null_rates: BTreeMap::new(),
                biological_inconsistencies: 0,
                ill_defined_causes_pct: None,
                is_preliminary_year: false,
                include_observational_disclaimer: true,
            });
            let (guardrails_json, guardrails_summary) = format_guardrails(&report.warnings, locale);

            let symbol = if analysis_type == "pearson" {
                "r"
            } else {
                "ρ"
            };
            let strength = correlation_strength_label(val.abs(), locale);
            let md = format!(
                "| Metric ({variable_name}) | Value |\n\
                 | :--- | ---: |\n\
                 | Method | {analysis_type} |\n\
                 | Coefficient ({symbol}) | {val:.4} |\n\
                 | Magnitude | {strength} |\n\
                 | Pairs (n) | {n} |\n"
            );

            let plain_explanation = match locale {
                Locale::PtBr => format!(
                    "A correlação de {analysis_type} entre as séries (n = {n}) resultou em {symbol} = {val:.3} (magnitude {strength}). Correlação indica associação estatística e NÃO prova relação de causa e efeito."
                ),
                Locale::En => format!(
                    "The {analysis_type} correlation across n = {n} pairs was {symbol} = {val:.3} ({strength} magnitude). Correlation measures statistical association and does NOT imply causation."
                ),
                Locale::Es => format!(
                    "La correlación de {analysis_type} en n = {n} pares resultó en {symbol} = {val:.3} (magnitud {strength}). La correlación indica asociación estadística y NO demuestra causalidad."
                ),
            };

            finalize_verified_response(
                FinalizeParams {
                    tool_name: "analyze_research_survey",
                    locale,
                    explain_mode,
                    source_attribution: "brhealth_core::domain::analytics::survey",
                    result: json!({
                        "analysis_type": analysis_type,
                        "variable_name": variable_name,
                        "coefficient": val,
                        "n": n,
                        "magnitude": strength
                    }),
                    verified_markdown_table: md,
                    plain_explanation,
                    didactic_notes: Some(
                        translate(
                            locale,
                            "Use Pearson (r) para relação linear em variáveis contínuas aproximadamente normais e Spearman (ρ) para escalas ordinais/Likert ou relações monotônicas com outliers.",
                            "Use Pearson (r) for linear relationships in approximately normal continuous variables and Spearman (ρ) for ordinal/Likert scales or monotonic relationships with outliers.",
                            "Use Pearson (r) para relaciones lineales en variables continuas aproximadamente normales y Spearman (ρ) para escalas ordinales/Likert o relaciones monótonas con valores atípicos.",
                        )
                        .to_string(),
                    ),
                    equivalent_code: Some(json!({
                        "r": format!("cor(x, y, method = \"{analysis_type}\")"),
                        "python": format!("from scipy.stats import {analysis_type}r\n{analysis_type}r(x, y)")
                    })),
                    guardrails_json,
                    guardrails_summary,
                },
                ctx,
            )
        }
        other => fail_closed(
            locale,
            &format!("Unsupported survey analysis_type '{other}'."),
            json!({ "analysis_type": other, "supported": ["descriptive", "cronbach_alpha", "pearson", "spearman"] }),
        ),
    }
}

fn correlation_strength_label(abs_r: f64, locale: Locale) -> &'static str {
    if abs_r >= 0.70 {
        translate(locale, "forte", "strong", "fuerte")
    } else if abs_r >= 0.40 {
        translate(locale, "moderada", "moderate", "moderada")
    } else if abs_r >= 0.20 {
        translate(locale, "fraca", "weak", "débil")
    } else {
        translate(locale, "desprezível", "negligible", "despreciable")
    }
}

fn tool_check_data_quality(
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
        && y > MAX_SUPPORTED_YEAR
    {
        return fail_closed(
            locale,
            &format!("Year {y} is not available (maximum supported year is {MAX_SUPPORTED_YEAR})."),
            json!({ "year": y, "max_supported_year": MAX_SUPPORTED_YEAR }),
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
        is_preliminary_year: year.is_some_and(|y| y >= 2025),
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
