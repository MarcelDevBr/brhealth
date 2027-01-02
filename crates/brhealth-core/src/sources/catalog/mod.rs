// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Catálogo Auto-Documentado e Decodificador Semântico Trilíngue (SUS/IBGE/Global)
//!
//! Este módulo puro do domínio fornece introspecção estruturada de todas as fontes de dados
//! registradas em [`SourceRegistry::standard()`], metadados de variáveis Arrow, dicionários
//! controlados oficiais do SUS e decodificação trilíngue (**PT-BR**, **EN**, **ES**) de códigos
//! categóricos sem dependência de I/O ou rede.

mod caveats;
mod dictionary;
mod variables;

use serde::{Deserialize, Serialize};

use crate::domain::i18n::Locale;
use crate::domain::ports::outbound::PortError;
use crate::domain::registry::SourceRegistry;

use caveats::source_caveats_and_citation;
use variables::describe_variable;

pub use dictionary::{decode_sus_label, source_dictionary};

/// Metadados descritivos de uma variável/coluna do schema canônico de uma fonte.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SourceVariableInfo {
    /// Nome bruto ou de referência epidemiológica (ex.: `"CAUSABAS"`, `"SEXO"` ou nome canônico).
    pub name: String,
    /// Nome canônico da coluna no `RecordBatch` Apache Arrow.
    pub canonical_name: String,
    /// Representação textual do tipo de dado Apache Arrow (ex.: `"Utf8"`, `"Date32"`).
    pub arrow_type: String,
    /// Descrição da variável em Português do Brasil.
    pub description_pt: String,
    /// Descrição da variável em Inglês.
    pub description_en: String,
    /// Descrição da variável em Espanhol.
    pub description_es: String,
    /// Indica se a coluna aceita valores nulos no schema canônico.
    pub nullable: bool,
}

impl SourceVariableInfo {
    /// Retorna a descrição localizada da variável para o [`Locale`] informado.
    #[must_use]
    pub fn description(&self, locale: Locale) -> &str {
        match locale {
            Locale::PtBr => &self.description_pt,
            Locale::En => &self.description_en,
            Locale::Es => &self.description_es,
        }
    }
}

/// Entrada de dicionário controlado mapeando um código bruto para rótulos trilíngues.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DictionaryEntry {
    /// Código bruto oficial (ex.: `"1"`, `"02"`, `"9"`).
    pub code: String,
    /// Rótulo oficial em Português do Brasil.
    pub label_pt: String,
    /// Rótulo oficial em Inglês.
    pub label_en: String,
    /// Rótulo oficial em Espanhol.
    pub label_es: String,
}

impl DictionaryEntry {
    /// Cria uma nova entrada de dicionário a partir de fatias estáticas.
    #[must_use]
    pub fn new(code: &str, label_pt: &str, label_en: &str, label_es: &str) -> Self {
        Self {
            code: code.to_string(),
            label_pt: label_pt.to_string(),
            label_en: label_en.to_string(),
            label_es: label_es.to_string(),
        }
    }

    /// Retorna o rótulo localizado para o [`Locale`] informado.
    #[must_use]
    pub fn label(&self, locale: Locale) -> &str {
        match locale {
            Locale::PtBr => &self.label_pt,
            Locale::En => &self.label_en,
            Locale::Es => &self.label_es,
        }
    }
}

/// Metadados completos e auto-documentados de uma fonte de dados do catálogo BRHealth.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SourceCatalogInfo {
    /// Identificador canônico da fonte (ex.: `"datasus.sim"`).
    pub id: String,
    /// Nome legível da fonte de dados.
    pub display_name: String,
    /// Agência ou instituição mantenedora oficial.
    pub agency: String,
    /// Categoria temática da fonte.
    pub category: String,
    /// Nível de maturidade do adaptador (`Stable`, `Beta`, `RequiresApiKey`).
    pub maturity: String,
    /// Resolução temporal oficial (ex.: `"Anual"`, `"Mensal"`).
    pub temporal_resolution: String,
    /// Resolução espacial oficial (ex.: `"Município (IBGE 7 dígitos)"`).
    pub spatial_resolution: String,
    /// Primeiro ano suportado pela série histórica da fonte.
    pub supported_years_start: u16,
    /// Último ano suportado pela série histórica da fonte.
    pub supported_years_end: u16,
    /// Notas metodológicas e ressalvas em Português do Brasil.
    pub caveats_pt: String,
    /// Notas metodológicas e ressalvas em Inglês.
    pub caveats_en: String,
    /// Notas metodológicas e ressalvas em Espanhol.
    pub caveats_es: String,
    /// Citação bibliográfica recomendada para uso científico (FAIR).
    pub citation: String,
}

impl SourceCatalogInfo {
    /// Retorna as ressalvas metodológicas no idioma solicitado.
    #[must_use]
    pub fn caveats(&self, locale: Locale) -> &str {
        match locale {
            Locale::PtBr => &self.caveats_pt,
            Locale::En => &self.caveats_en,
            Locale::Es => &self.caveats_es,
        }
    }
}

/// Retorna os metadados auto-documentados completos de uma fonte registrada no BRHealth.
///
/// Suporta todas as 28 fontes do [`SourceRegistry::standard()`] (incluindo aliases com `.` ou `_`),
/// fornecendo ressalvas metodológicas trilíngues e citação científica recomendada.
///
/// # Erros
///
/// Retorna [`PortError::ResourceNotFound`] se `source_id` não corresponder a nenhuma fonte
/// registrada.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::sources::catalog::source_info;
/// use brhealth_core::domain::i18n::Locale;
///
/// let info = source_info("datasus.sim").unwrap();
/// assert_eq!(info.id, "datasus.sim");
/// assert!(!info.caveats(Locale::PtBr).is_empty());
/// assert!(!info.caveats(Locale::En).is_empty());
/// assert!(!info.caveats(Locale::Es).is_empty());
/// assert!(!info.citation.is_empty());
/// ```
pub fn source_info(source_id: &str) -> Result<SourceCatalogInfo, PortError> {
    let registry = SourceRegistry::standard();
    let source = registry.get(source_id)?;
    let meta = source.metadata();
    let maturity = source.maturity();

    let (caveats_pt, caveats_en, caveats_es, citation) = source_caveats_and_citation(
        meta.id,
        meta.display_name,
        meta.maintaining_agency,
        meta.requires_authentication,
    );

    Ok(SourceCatalogInfo {
        id: meta.id.to_string(),
        display_name: meta.display_name.to_string(),
        agency: meta.maintaining_agency.to_string(),
        category: format!("{:?}", meta.category),
        maturity: format!("{maturity:?}"),
        temporal_resolution: meta.temporal_resolution.to_string(),
        spatial_resolution: meta.spatial_resolution.to_string(),
        supported_years_start: *meta.supported_years.start(),
        supported_years_end: *meta.supported_years.end(),
        caveats_pt,
        caveats_en,
        caveats_es,
        citation,
    })
}

/// Lista as variáveis do schema canônico Arrow de uma fonte com descrições trilíngues.
///
/// # Erros
///
/// Retorna [`PortError::ResourceNotFound`] se `source_id` não estiver registrada.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::sources::catalog::source_variables;
///
/// let vars = source_variables("datasus.sih").unwrap();
/// assert!(!vars.is_empty());
/// assert!(vars.iter().any(|v| v.canonical_name == "main_diagnosis_icd10"));
/// ```
pub fn source_variables(source_id: &str) -> Result<Vec<SourceVariableInfo>, PortError> {
    let registry = SourceRegistry::standard();
    let source = registry.get(source_id)?;
    let meta = source.metadata();
    let schema = source.target_schema();

    let vars = schema
        .fields()
        .iter()
        .map(|field| {
            let canonical_name = field.name().as_str();
            let (raw_name, desc_pt, desc_en, desc_es) = describe_variable(meta.id, canonical_name);
            SourceVariableInfo {
                name: raw_name,
                canonical_name: canonical_name.to_string(),
                arrow_type: format!("{:?}", field.data_type()),
                description_pt: desc_pt,
                description_en: desc_en,
                description_es: desc_es,
                nullable: field.is_nullable(),
            }
        })
        .collect();

    Ok(vars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_source_info_covers_all_28_standard_sources() {
        let registry = SourceRegistry::standard();
        let all_sources = registry.list_all();
        assert_eq!(all_sources.len(), 28);

        for meta in all_sources {
            let info = source_info(meta.id).unwrap();
            assert_eq!(info.id, meta.id);
            assert!(!info.display_name.is_empty());
            assert!(!info.agency.is_empty());
            assert!(!info.caveats(Locale::PtBr).is_empty());
            assert!(!info.caveats(Locale::En).is_empty());
            assert!(!info.caveats(Locale::Es).is_empty());
            assert!(!info.citation.is_empty());
            assert!(info.supported_years_start <= info.supported_years_end);
        }
    }

    #[test]
    fn test_source_info_key_sources_and_unknown_error() {
        let key_ids = [
            "datasus.sim",
            "datasus.sih",
            "datasus.sinasc",
            "datasus.sinan",
            "datasus.sisab",
            "datasus.cnes",
            "ibge.censo",
            "global.who_gho",
            "global.openaq",
            "environmental.inmet",
        ];
        for id in key_ids {
            let info = source_info(id).unwrap();
            assert_eq!(info.id, id);
            assert_ne!(info.caveats_pt, info.caveats_en);
            assert_ne!(info.caveats_en, info.caveats_es);
        }

        // Alias com underscore também funciona
        let alias = source_info("datasus_sim").unwrap();
        assert_eq!(alias.id, "datasus.sim");

        assert!(source_info("fonte.inexistente").is_err());
    }

    #[test]
    fn test_source_variables_for_standard_sources() {
        let sim_vars = source_variables("datasus.sim").unwrap();
        assert!(!sim_vars.is_empty());
        let cause = sim_vars
            .iter()
            .find(|v| v.canonical_name == "underlying_cause_icd10")
            .unwrap();
        assert_eq!(cause.name, "CAUSABAS");
        assert_eq!(cause.arrow_type, "Utf8");
        assert!(!cause.description(Locale::PtBr).is_empty());
        assert!(!cause.description(Locale::En).is_empty());
        assert!(!cause.description(Locale::Es).is_empty());

        let sih_vars = source_variables("datasus.sih").unwrap();
        assert!(sih_vars.iter().any(|v| v.canonical_name == "is_csap"));

        assert!(source_variables("unknown.source").is_err());
    }

    #[test]
    fn test_source_dictionary_all_supported_columns() {
        for col in [
            "SEXO",
            "RACACOR",
            "ESC",
            "CAR_INT",
            "EVOLUCAO",
            "CS_GESTANT",
        ] {
            let entries = source_dictionary("datasus.sim", col).unwrap();
            assert!(!entries.is_empty());
            for entry in &entries {
                assert!(!entry.code.is_empty());
                assert!(!entry.label(Locale::PtBr).is_empty());
                assert!(!entry.label(Locale::En).is_empty());
                assert!(!entry.label(Locale::Es).is_empty());
            }
        }

        // Alias canônico
        let race_entries = source_dictionary("datasus.sim", "race_ethnicity").unwrap();
        assert_eq!(race_entries.len(), 6);

        // No SIH, parda e amarela têm os códigos trocados em relação ao SIM
        for column in ["RACA_COR", "race_ethnicity"] {
            let sih = source_dictionary("datasus.sih", column).unwrap();
            assert!(sih.iter().any(|e| e.code == "03" && e.label_pt == "Parda"));
        }
        let sex = source_dictionary("datasus.sih", "SEXO").unwrap();
        assert!(
            sex.iter()
                .any(|e| e.code == "3" && e.label_pt == "Feminino")
        );

        // Coluna sem dicionário ou fonte inválida
        assert!(source_dictionary("datasus.sim", "COLUNA_INEXISTENTE").is_err());
        assert!(source_dictionary("fonte.invalida", "SEXO").is_err());
    }

    #[test]
    fn test_decode_sus_label_trilingual() {
        // SEXO
        assert_eq!(
            decode_sus_label("SEXO", "1", Locale::PtBr),
            Some("Masculino")
        );
        assert_eq!(decode_sus_label("SEXO", "2", Locale::En), Some("Female"));
        assert_eq!(decode_sus_label("sex", "9", Locale::Es), Some("Ignorado"));

        // RACACOR
        assert_eq!(
            decode_sus_label("RACACOR", "4", Locale::PtBr),
            Some("Parda")
        );
        assert_eq!(
            decode_sus_label("RACACOR", "4", Locale::En),
            Some("Brown (Parda / Mixed)")
        );
        assert_eq!(decode_sus_label("RACACOR", "2", Locale::Es), Some("Negra"));

        // ESC
        assert_eq!(
            decode_sus_label("ESC", "5", Locale::PtBr),
            Some("12 anos e mais")
        );
        assert_eq!(
            decode_sus_label("ESC", "5", Locale::En),
            Some("12 years or more")
        );
        assert_eq!(decode_sus_label("ESC", "1", Locale::Es), Some("Ninguna"));

        // CAR_INT
        assert_eq!(
            decode_sus_label("CAR_INT", "01", Locale::PtBr),
            Some("Eletivo")
        );
        assert_eq!(
            decode_sus_label("CAR_INT", "02", Locale::En),
            Some("Urgency / Emergency")
        );
        assert_eq!(
            decode_sus_label("CAR_INT", "03", Locale::Es),
            Some("Accidente laboral")
        );

        // EVOLUCAO
        assert_eq!(
            decode_sus_label("EVOLUCAO", "1", Locale::PtBr),
            Some("Cura")
        );
        assert_eq!(
            decode_sus_label("EVOLUCAO", "2", Locale::En),
            Some("Death due to notified condition")
        );
        assert_eq!(
            decode_sus_label("EVOLUCAO", "3", Locale::Es),
            Some("Defunción por otras causas")
        );

        // CS_GESTANT
        assert_eq!(
            decode_sus_label("CS_GESTANT", "1", Locale::PtBr),
            Some("1º Trimestre")
        );
        assert_eq!(
            decode_sus_label("CS_GESTANT", "5", Locale::En),
            Some("Not pregnant")
        );
        assert_eq!(
            decode_sus_label("CS_GESTANT", "6", Locale::Es),
            Some("No aplica")
        );

        // Inválidos
        assert_eq!(decode_sus_label("SEXO", "99", Locale::PtBr), None);
        assert_eq!(decode_sus_label("UNKNOWN", "1", Locale::En), None);
    }
}
