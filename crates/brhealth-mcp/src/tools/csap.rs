// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! `classify_csap`: condições sensíveis à atenção primária.

use std::collections::BTreeMap;

use brhealth_core::domain::analytics::csap::classify_cid10;
use brhealth_core::domain::analytics::guardrails::{GuardrailInput, evaluate_guardrails};
use brhealth_core::domain::i18n::{Locale, translate};
use brhealth_core::domain::transforms::ontology::{
    BiologicalSex, Icd10Code, MedicalOntologyHarmonizer,
};
use serde_json::{Value, json};

use super::{
    ExplainMode, FinalizeParams, ToolExecutionContext, fail_closed, finalize_verified_response,
    format_guardrails,
};
use crate::protocol::ToolCallResult;

pub(super) fn tool_classify_csap(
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
        Locale::PtBr => ("Campo", "Valor Calculado"),
        Locale::En => ("Field", "Calculated Value"),
        Locale::Es => ("Campo", "Valor Calculado"),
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
            inputs_verified: false,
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
