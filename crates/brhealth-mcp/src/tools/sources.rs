// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! `list_sources`: catálogo de fontes.

use std::fmt::Write as _;

use brhealth_core::SourceRegistry;
use brhealth_core::domain::i18n::{Locale, translate};
use brhealth_core::domain::source_spi::SourceCategory;
use serde_json::{Value, json};

use super::{
    ExplainMode, FinalizeParams, ToolExecutionContext, fail_closed, finalize_verified_response,
};
use crate::protocol::ToolCallResult;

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

pub(super) fn tool_list_sources(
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
            inputs_verified: false,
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
