// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Nome, descrição e JSON Schema de cada ferramenta.

use serde_json::json;

use crate::protocol::ToolDefinition;

/// Retorna as definições JSON Schema das ferramentas do `brhealth-mcp`.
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
            description: "Validates and harmonizes Brazilian IBGE municipality codes (6 or 7 digits via Luhn Modulo 10 + reconciliation of extinct codes, such as the 60 municipalities moved from Goiás to Tocantins in 1988) and optionally validates Brazilian health identifiers (CNS, CNES, CBO, CRM, COREN).".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "ibge_code": {
                        "type": "string",
                        "description": "IBGE municipality code with 6 or 7 digits (e.g., '355030' or '3550308')."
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
                        "description": "Reference epidemiological year (up to the current year; future years return DATA_UNAVAILABLE)."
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
                        "description": "Required for indicator='primary_care_roi': assumed fraction of the avoidable cost that the investment prevents, in [0.0, 1.0]. It is an assumption of the analyst: ask the user for it and never make one up."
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
                        "description": "Optional epidemiological year, up to the current one."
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
        ToolDefinition {
            name: "query_health_data".to_string(),
            description: "Counts hospital admissions (SIH), deaths (SIM) or live births (SINASC) from the official DATASUS files and returns only totals, with the SHA-256 of each file. Use it for any question like 'how many admissions/deaths/births in a place and year'. One UF and one year per call. The first query of a UF/year downloads the files and can take minutes; the next ones use the local cache.".to_string(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "dataset": {
                        "type": "string",
                        "enum": ["admissions", "deaths", "births"],
                        "description": "admissions = SIH (paid by SUS), deaths = SIM, births = SINASC."
                    },
                    "year": { "type": "integer", "minimum": 1996, "description": "Year of the files. For admissions, the year the bill was processed." },
                    "month": { "type": "integer", "minimum": 1, "maximum": 12, "description": "Admissions only: a single processing month. Omit for the whole year." },
                    "uf": { "type": "string", "description": "State abbreviation (e.g. 'SP'). Optional when 'municipality' is given." },
                    "municipality": { "type": "string", "description": "Municipality of residence: name ('Campinas') or IBGE code ('3509502'). Prefer the name unless the user gave the code; it is checked against the official IBGE list." },
                    "cid10": { "type": "string", "description": "ICD-10 codes or ranges separated by commas: 'J45', 'J45-J46', 'I10,I11'. A 3-character code includes its subdivisions. Main diagnosis (admissions) or underlying cause (deaths)." },
                    "csap_only": { "type": "boolean", "description": "Admissions only: count only ambulatory care sensitive conditions (CSAP)." },
                    "sex": { "type": "string", "enum": ["M", "F"], "description": "Sex of the patient, the deceased or the newborn." },
                    "age_min": { "type": "integer", "minimum": 0, "description": "Admissions: age of the patient. Deaths: age at death. Births: age of the mother. Inclusive." },
                    "age_max": { "type": "integer", "minimum": 0, "description": "Admissions: age of the patient. Deaths: age at death. Births: age of the mother. Inclusive." },
                    "maternal_only": { "type": "boolean", "description": "Deaths only: count only maternal deaths." },
                    "group_by": {
                        "type": "string",
                        "enum": ["month", "municipality", "cause", "chapter", "csap_group", "sex", "age_band", "race", "delivery_type"],
                        "description": "Split the total. csap_group: admissions. race: admissions only from 2008. delivery_type: births. 'month' is the month of the event; for admissions it can fall before the processing year."
                    },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "description": "Largest groups to show (default 20); the rest are added up in one row." },
                    "lang": lang_prop,
                    "explain_mode": explain_prop
                },
                "required": ["dataset", "year"],
                "additionalProperties": false
            }),
        },
    ]
}
