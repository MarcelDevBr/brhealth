// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Catálogo Auto-Documentado e Decodificador Semântico Trilíngue (SUS/IBGE/Global)
//!
//! Este módulo puro do domínio fornece introspecção estruturada de todas as fontes de dados
//! registradas em [`SourceRegistry::standard()`], metadados de variáveis Arrow, dicionários
//! controlados oficiais do SUS e decodificação trilíngue (**PT-BR**, **EN**, **ES**) de códigos
//! categóricos sem dependência de I/O ou rede.

use serde::{Deserialize, Serialize};

use super::i18n::{Locale, translate};
use super::ports::outbound::PortError;
use super::registry::SourceRegistry;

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
/// use brhealth_core::domain::catalog::source_info;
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
/// use brhealth_core::domain::catalog::source_variables;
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

/// Retorna o dicionário controlado oficial de uma variável categórica do SUS/BRHealth.
///
/// Aceita tanto o nome bruto oficial do SUS (`"SEXO"`, `"RACACOR"`, `"ESC"`, `"CAR_INT"`,
/// `"EVOLUCAO"`, `"CS_GESTANT"`) quanto aliases canônicos (ex.: `"sex"`, `"race_ethnicity"`).
///
/// # Erros
///
/// Retorna [`PortError::ResourceNotFound`] se `source_id` não existir ou se `column` não
/// possuir dicionário controlado cadastrado.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::catalog::source_dictionary;
///
/// let dict = source_dictionary("datasus.sim", "RACACOR").unwrap();
/// assert!(dict.iter().any(|e| e.code == "4" && e.label_pt == "Parda"));
/// ```
pub fn source_dictionary(source_id: &str, column: &str) -> Result<Vec<DictionaryEntry>, PortError> {
    let registry = SourceRegistry::standard();
    let _ = registry.get(source_id)?;

    let normalized = match (source_id, normalize_dictionary_column(column)) {
        ("datasus.sih", Some("RACACOR")) => Some("RACA_COR"),
        ("datasus.sih", Some("SEXO")) => Some("SEXO_SIH"),
        (_, other) => other,
    };
    match normalized {
        // Tabelas SEXO.CNV e RACACOR.CNV do TabWin do SIH; os códigos diferem dos do SIM
        Some("SEXO_SIH") => Ok(vec![
            DictionaryEntry::new("1", "Masculino", "Male", "Masculino"),
            DictionaryEntry::new("2", "Feminino", "Female", "Femenino"),
            DictionaryEntry::new("3", "Feminino", "Female", "Femenino"),
            DictionaryEntry::new("0", "Ignorado", "Unknown", "Ignorado"),
            DictionaryEntry::new("9", "Ignorado", "Unknown", "Ignorado"),
        ]),
        Some("RACA_COR") => Ok(vec![
            DictionaryEntry::new("01", "Branca", "White", "Blanca"),
            DictionaryEntry::new("02", "Preta", "Black", "Negra"),
            DictionaryEntry::new("03", "Parda", "Brown (Parda / Mixed)", "Parda (Mestiza)"),
            DictionaryEntry::new("04", "Amarela", "Asian (Yellow)", "Amarilla (Asiática)"),
            DictionaryEntry::new("05", "Indígena", "Indigenous", "Indígena"),
            DictionaryEntry::new("99", "Sem informação", "Unknown", "Sin información"),
        ]),
        Some("SEXO") => Ok(vec![
            DictionaryEntry::new("1", "Masculino", "Male", "Masculino"),
            DictionaryEntry::new("2", "Feminino", "Female", "Femenino"),
            DictionaryEntry::new("0", "Ignorado", "Unknown", "Ignorado"),
            DictionaryEntry::new("9", "Ignorado", "Unknown", "Ignorado"),
        ]),
        Some("RACACOR") => Ok(vec![
            DictionaryEntry::new("1", "Branca", "White", "Blanca"),
            DictionaryEntry::new("2", "Preta", "Black", "Negra"),
            DictionaryEntry::new("3", "Amarela", "Asian (Yellow)", "Amarilla (Asiática)"),
            DictionaryEntry::new("4", "Parda", "Brown (Parda / Mixed)", "Parda (Mestiza)"),
            DictionaryEntry::new("5", "Indígena", "Indigenous", "Indígena"),
            DictionaryEntry::new("9", "Ignorado", "Unknown", "Ignorado"),
        ]),
        Some("ESC") => Ok(vec![
            DictionaryEntry::new("1", "Nenhuma", "None", "Ninguna"),
            DictionaryEntry::new("2", "1 a 3 anos", "1 to 3 years", "1 a 3 años"),
            DictionaryEntry::new("3", "4 a 7 anos", "4 to 7 years", "4 a 7 años"),
            DictionaryEntry::new("4", "8 a 11 anos", "8 to 11 years", "8 a 11 años"),
            DictionaryEntry::new("5", "12 anos e mais", "12 years or more", "12 años o más"),
            DictionaryEntry::new("9", "Ignorado", "Unknown", "Ignorado"),
        ]),
        Some("CAR_INT") => Ok(vec![
            DictionaryEntry::new("01", "Eletivo", "Elective", "Electivo"),
            DictionaryEntry::new("02", "Urgência", "Urgency / Emergency", "Urgencia"),
            DictionaryEntry::new(
                "03",
                "Acidente no local de trabalho ou a serviço da empresa",
                "Occupational accident",
                "Accidente laboral",
            ),
            DictionaryEntry::new(
                "04",
                "Acidente no trajeto para o trabalho",
                "Commuting accident",
                "Accidente en el trayecto laboral",
            ),
            DictionaryEntry::new(
                "05",
                "Outros tipos de acidente de trânsito",
                "Other traffic accident",
                "Otros accidentes de tránsito",
            ),
            DictionaryEntry::new(
                "06",
                "Outros tipos de lesões e envenenamentos por agentes químicos ou físicos",
                "Other injuries and poisonings by chemical or physical agents",
                "Otras lesiones y envenenamientos por agentes químicos o físicos",
            ),
        ]),
        Some("EVOLUCAO") => Ok(vec![
            DictionaryEntry::new("1", "Cura", "Cure / Recovery", "Curación"),
            DictionaryEntry::new(
                "2",
                "Óbito pelo agravo notificado",
                "Death due to notified condition",
                "Defunción por el evento notificado",
            ),
            DictionaryEntry::new(
                "3",
                "Óbito por outras causas",
                "Death from other causes",
                "Defunción por otras causas",
            ),
            DictionaryEntry::new("9", "Ignorado", "Unknown", "Ignorado"),
        ]),
        Some("CS_GESTANT") => Ok(vec![
            DictionaryEntry::new("1", "1º Trimestre", "1st Trimester", "1.er Trimestre"),
            DictionaryEntry::new("2", "2º Trimestre", "2nd Trimester", "2.º Trimestre"),
            DictionaryEntry::new("3", "3º Trimestre", "3rd Trimester", "3.er Trimestre"),
            DictionaryEntry::new(
                "4",
                "Idade gestacional ignorada",
                "Unknown gestational age",
                "Edad gestacional ignorada",
            ),
            DictionaryEntry::new("5", "Não", "Not pregnant", "No embarazada"),
            DictionaryEntry::new("6", "Não se aplica", "Not applicable", "No aplica"),
            DictionaryEntry::new("9", "Ignorado", "Unknown", "Ignorado"),
        ]),
        _ => Err(PortError::ResourceNotFound(format!(
            "Dicionário não encontrado para a coluna '{column}' na fonte '{source_id}'. \
             Colunas com dicionário oficial: [SEXO, RACACOR, ESC, CAR_INT, EVOLUCAO, CS_GESTANT]"
        ))),
    }
}

/// Decodifica um código categórico bruto do SUS para seu rótulo semântico em PT-BR, EN ou ES.
///
/// Suporta as colunas oficiais `SEXO`, `RACACOR`, `ESC`, `CAR_INT`, `EVOLUCAO` e `CS_GESTANT`
/// (bem como seus aliases canônicos `sex`, `race_ethnicity`, `education`, `admission_type`,
/// `closure_outcome` e `gestational_status`), tolerando espaços laterais e variações de caixa.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::catalog::decode_sus_label;
/// use brhealth_core::domain::i18n::Locale;
///
/// assert_eq!(decode_sus_label("SEXO", "1", Locale::PtBr), Some("Masculino"));
/// assert_eq!(decode_sus_label("SEXO", "2", Locale::En), Some("Female"));
/// assert_eq!(decode_sus_label("RACACOR", "5", Locale::Es), Some("Indígena"));
/// assert_eq!(decode_sus_label("CAR_INT", "02", Locale::En), Some("Urgency / Emergency"));
/// assert_eq!(decode_sus_label("SEXO", "99", Locale::PtBr), None);
/// // No SIH a coluna é RACA_COR, e a ordem dos códigos é outra
/// assert_eq!(decode_sus_label("RACA_COR", "03", Locale::PtBr), Some("Parda"));
/// assert_eq!(decode_sus_label("RACACOR", "3", Locale::PtBr), Some("Amarela"));
/// ```
#[must_use]
pub fn decode_sus_label(column: &str, raw_code: &str, locale: Locale) -> Option<&'static str> {
    let col = normalize_dictionary_column(column)?;
    let code = raw_code.trim();

    match col {
        // O SIH usa 3 para feminino; nos outros sistemas esse código não existe
        "SEXO" => match code {
            "1" | "M" | "m" => Some(translate(locale, "Masculino", "Male", "Masculino")),
            "2" | "3" | "F" | "f" => Some(translate(locale, "Feminino", "Female", "Femenino")),
            "0" | "9" | "I" | "i" => Some(translate(locale, "Ignorado", "Unknown", "Ignorado")),
            _ => None,
        },
        "RACA_COR" => match code.trim_start_matches('0') {
            "1" => Some(translate(locale, "Branca", "White", "Blanca")),
            "2" => Some(translate(locale, "Preta", "Black", "Negra")),
            "3" => Some(translate(
                locale,
                "Parda",
                "Brown (Parda / Mixed)",
                "Parda (Mestiza)",
            )),
            "4" => Some(translate(
                locale,
                "Amarela",
                "Asian (Yellow)",
                "Amarilla (Asiática)",
            )),
            "5" => Some(translate(locale, "Indígena", "Indigenous", "Indígena")),
            "99" => Some(translate(
                locale,
                "Sem informação",
                "Unknown",
                "Sin información",
            )),
            _ => None,
        },
        "RACACOR" => match code {
            "1" => Some(translate(locale, "Branca", "White", "Blanca")),
            "2" => Some(translate(locale, "Preta", "Black", "Negra")),
            "3" => Some(translate(
                locale,
                "Amarela",
                "Asian (Yellow)",
                "Amarilla (Asiática)",
            )),
            "4" => Some(translate(
                locale,
                "Parda",
                "Brown (Parda / Mixed)",
                "Parda (Mestiza)",
            )),
            "5" => Some(translate(locale, "Indígena", "Indigenous", "Indígena")),
            "9" => Some(translate(locale, "Ignorado", "Unknown", "Ignorado")),
            _ => None,
        },
        "ESC" => match code {
            "1" => Some(translate(locale, "Nenhuma", "None", "Ninguna")),
            "2" => Some(translate(
                locale,
                "1 a 3 anos",
                "1 to 3 years",
                "1 a 3 años",
            )),
            "3" => Some(translate(
                locale,
                "4 a 7 anos",
                "4 to 7 years",
                "4 a 7 años",
            )),
            "4" => Some(translate(
                locale,
                "8 a 11 anos",
                "8 to 11 years",
                "8 a 11 años",
            )),
            "5" => Some(translate(
                locale,
                "12 anos e mais",
                "12 years or more",
                "12 años o más",
            )),
            "9" => Some(translate(locale, "Ignorado", "Unknown", "Ignorado")),
            _ => None,
        },
        "CAR_INT" => match code {
            "01" | "1" => Some(translate(locale, "Eletivo", "Elective", "Electivo")),
            "02" | "2" => Some(translate(
                locale,
                "Urgência",
                "Urgency / Emergency",
                "Urgencia",
            )),
            "03" | "3" => Some(translate(
                locale,
                "Acidente no local de trabalho ou a serviço da empresa",
                "Occupational accident",
                "Accidente laboral",
            )),
            "04" | "4" => Some(translate(
                locale,
                "Acidente no trajeto para o trabalho",
                "Commuting accident",
                "Accidente en el trayecto laboral",
            )),
            "05" | "5" => Some(translate(
                locale,
                "Outros tipos de acidente de trânsito",
                "Other traffic accident",
                "Otros accidentes de tránsito",
            )),
            "06" | "6" => Some(translate(
                locale,
                "Outros tipos de lesões e envenenamentos por agentes químicos ou físicos",
                "Other injuries and poisonings by chemical or physical agents",
                "Otras lesiones y envenenamientos por agentes químicos o físicos",
            )),
            _ => None,
        },
        "EVOLUCAO" => match code {
            "1" => Some(translate(locale, "Cura", "Cure / Recovery", "Curación")),
            "2" => Some(translate(
                locale,
                "Óbito pelo agravo notificado",
                "Death due to notified condition",
                "Defunción por el evento notificado",
            )),
            "3" => Some(translate(
                locale,
                "Óbito por outras causas",
                "Death from other causes",
                "Defunción por otras causas",
            )),
            "9" => Some(translate(locale, "Ignorado", "Unknown", "Ignorado")),
            _ => None,
        },
        "CS_GESTANT" => match code {
            "1" => Some(translate(
                locale,
                "1º Trimestre",
                "1st Trimester",
                "1.er Trimestre",
            )),
            "2" => Some(translate(
                locale,
                "2º Trimestre",
                "2nd Trimester",
                "2.º Trimestre",
            )),
            "3" => Some(translate(
                locale,
                "3º Trimestre",
                "3rd Trimester",
                "3.er Trimestre",
            )),
            "4" => Some(translate(
                locale,
                "Idade gestacional ignorada",
                "Unknown gestational age",
                "Edad gestacional ignorada",
            )),
            "5" => Some(translate(locale, "Não", "Not pregnant", "No embarazada")),
            "6" => Some(translate(
                locale,
                "Não se aplica",
                "Not applicable",
                "No aplica",
            )),
            "9" => Some(translate(locale, "Ignorado", "Unknown", "Ignorado")),
            _ => None,
        },
        _ => None,
    }
}

fn normalize_dictionary_column(column: &str) -> Option<&'static str> {
    let trimmed = column.trim();
    if trimmed.eq_ignore_ascii_case("SEXO")
        || trimmed.eq_ignore_ascii_case("sex")
        || trimmed.eq_ignore_ascii_case("patient_sex")
    {
        Some("SEXO")
    } else if trimmed.eq_ignore_ascii_case("RACA_COR") {
        Some("RACA_COR") // coluna do SIH, com ordem própria: 03 é parda e 04, amarela
    } else if trimmed.eq_ignore_ascii_case("RACACOR")
        || trimmed.eq_ignore_ascii_case("race_ethnicity")
    {
        Some("RACACOR")
    } else if trimmed.eq_ignore_ascii_case("ESC")
        || trimmed.eq_ignore_ascii_case("ESC2010")
        || trimmed.eq_ignore_ascii_case("ESCOLARIDADE")
        || trimmed.eq_ignore_ascii_case("education")
    {
        Some("ESC")
    } else if trimmed.eq_ignore_ascii_case("CAR_INT")
        || trimmed.eq_ignore_ascii_case("admission_type")
    {
        Some("CAR_INT")
    } else if trimmed.eq_ignore_ascii_case("EVOLUCAO")
        || trimmed.eq_ignore_ascii_case("closure_outcome")
    {
        Some("EVOLUCAO")
    } else if trimmed.eq_ignore_ascii_case("CS_GESTANT")
        || trimmed.eq_ignore_ascii_case("gestational_status")
    {
        Some("CS_GESTANT")
    } else {
        None
    }
}

fn source_caveats_and_citation(
    id: &str,
    display_name: &str,
    agency: &str,
    requires_auth: bool,
) -> (String, String, String, String) {
    match id {
        "datasus.sim" => (
            "Anos mais recentes podem ser preliminares; avalie a proporção de causas mal definidas (CID-10 R00–R99) e utilize padronização etária para comparações inter-regionais.".to_string(),
            "Most recent years may be preliminary; monitor the share of ill-defined causes (ICD-10 R00–R99) and use age standardization for inter-regional comparisons.".to_string(),
            "Los años más recientes pueden ser preliminares; evalúe la proporción de causas mal definidas (CIE-10 R00–R99) y utilice estandarización por edad para comparaciones interregionales.".to_string(),
            "Brasil. Ministério da Saúde. DATASUS. Sistema de Informações sobre Mortalidade (SIM). Brasília: MS.".to_string(),
        ),
        "datasus.sih" => (
            "Cobre exclusivamente internações financiadas pelo SUS (AIH), não contemplando a rede privada/suplementar; uma mesma pessoa pode gerar múltiplas AIHs no mesmo ano.".to_string(),
            "Covers exclusively SUS-funded hospital admissions (AIH), excluding private/supplementary care; a single patient may account for multiple admissions in the same year.".to_string(),
            "Cubre exclusivamente hospitalizaciones financiadas por el SUS (AIH), excluyendo la red privada/suplementaria; una misma persona puede generar múltiples AIH en un mismo año.".to_string(),
            "Brasil. Ministério da Saúde. DATASUS. Sistema de Informações Hospitalares do SUS (SIH-SUS). Brasília: MS.".to_string(),
        ),
        "datasus.sinasc" => (
            "Verifique a completude de variáveis socioeconômicas maternas (escolaridade e raça/cor) e de consultas pré-natal, especialmente em séries anteriores a 2011 devido à revisão da DNV.".to_string(),
            "Check completeness of maternal socioeconomic variables (education and race/color) and prenatal visits, especially prior to 2011 due to the Live Birth Certificate (DNV) revision.".to_string(),
            "Verifique la completitud de variables socioeconómicas maternas (escolaridad y raza/color) y controles prenatales, especialmente antes de 2011 por la revisión de la DNV.".to_string(),
            "Brasil. Ministério da Saúde. DATASUS. Sistema de Informações sobre Nascidos Vivos (SINASC). Brasília: MS.".to_string(),
        ),
        "datasus.sinan" => (
            "Dados de notificação compulsória estão sujeitos a atraso de digitação, encerramento tardio de casos e subnotificação em períodos epidêmicos.".to_string(),
            "Notifiable disease records are subject to reporting delays, late case closure, and underreporting during epidemic surges.".to_string(),
            "Los datos de notificación obligatoria están sujetos a retrasos de registro, cierre tardío de casos y subnotificación durante brotes epidémicos.".to_string(),
            "Brasil. Ministério da Saúde. DATASUS/SVSA. Sistema de Informação de Agravos de Notificação (SINAN). Brasília: MS.".to_string(),
        ),
        "datasus.sisab" => (
            "Produção e cobertura da Atenção Primária à Saúde (e-SUS APS); mudanças metodológicas de financiamento (Previne Brasil / cofinanciamento APS) afetam séries temporais de cadastro.".to_string(),
            "Primary Health Care production and coverage (e-SUS APS); federal financing methodology changes affect longitudinal enrollment time series.".to_string(),
            "Producción y cobertura de la Atención Primaria de Salud (e-SUS APS); los cambios metodológicos de financiamiento afectan las series temporales de registro.".to_string(),
            "Brasil. Ministério da Saúde. SAPS. Sistema de Informação em Saúde para a Atenção Básica (SISAB). Brasília: MS.".to_string(),
        ),
        "datasus.cnes" => (
            "Cadastro mensal de estabelecimentos, leitos e equipes; recomenda-se filtrar por competência (ano/mês) e distinguir leitos SUS de leitos não-SUS.".to_string(),
            "Monthly registry of health facilities, beds, and teams; filter by competence (year/month) and distinguish SUS vs. non-SUS beds.".to_string(),
            "Registro mensual de establecimientos, camas y equipos; se recomienda filtrar por competencia (año/mes) y distinguir camas SUS de camas no SUS.".to_string(),
            "Brasil. Ministério da Saúde. DATASUS. Cadastro Nacional de Estabelecimentos de Saúde (CNES). Brasília: MS.".to_string(),
        ),
        "datasus.popsvs" => (
            "Estimativas para 1º de julho, ajustadas às projeções do IBGE: diferem da contagem do Censo. A idade 80 reúne 80 anos ou mais. Menos precisas em municípios pequenos.".to_string(),
            "Estimates for July 1st, adjusted to IBGE projections: they differ from the Census count. Age 80 means 80 or older. Less precise in small municipalities.".to_string(),
            "Estimaciones al 1 de julio, ajustadas a las proyecciones del IBGE: difieren del conteo del Censo. La edad 80 reúne 80 años o más. Menos precisas en municipios pequeños.".to_string(),
            "Brasil. Ministério da Saúde. SVSA. População residente: estudo de estimativas populacionais para os municípios, desagregadas por sexo e idade. Brasília: MS.".to_string(),
        ),
        "ibge.censo" => (
            "Censos demográficos possuem periodicidade decenal (com adiamento do Censo 2020 para 2022); para anos intercensitários utilize estimativas populacionais ou projeções oficiais.".to_string(),
            "Demographic censuses are decennial (with the 2020 Census postponed to 2022); use official population estimates or projections for intercensal years.".to_string(),
            "Los censos demográficos son decenales (con el Censo 2020 pospuesto a 2022); utilice estimaciones o proyecciones oficiales para años intercensales.".to_string(),
            "IBGE — Instituto Brasileiro de Geografia e Estatística. Censo Demográfico. Rio de Janeiro: IBGE.".to_string(),
        ),
        "global.who_gho" => (
            "Indicadores modelados e reportados por Estados-Membros da OMS; verifique intervalos de incerteza (low/high bound) e desagregações por sexo/idade antes de comparar países.".to_string(),
            "WHO Member State reported and modeled indicators; inspect uncertainty bounds (low/high) and sex/age disaggregations before cross-country comparisons.".to_string(),
            "Indicadores reportados y modelados por Estados Miembros de la OMS; verifique los intervalos de incertidumbre y desagregaciones por sexo/edad antes de comparar países.".to_string(),
            "World Health Organization (WHO). Global Health Observatory (GHO) Data Repository. Geneva: WHO.".to_string(),
        ),
        "global.openaq" => (
            "Rede heterogênea de estações de referência e sensores de baixo custo; sem filtro, traz só as estações da CETESB (SP). Verifique a calibração e a cobertura espacial.".to_string(),
            "Heterogeneous network of reference monitors and low-cost sensors; without a filter, returns only CETESB stations (São Paulo). Check calibration and spatial coverage.".to_string(),
            "Red heterogénea de estaciones de referencia y sensores de bajo costo; sin filtro, trae solo las estaciones de CETESB (São Paulo). Verifique la calibración y la cobertura espacial.".to_string(),
            "OpenAQ. Open Air Quality Data Platform. Washington, DC: OpenAQ.".to_string(),
        ),
        "environmental.inmet" => (
            "Estações meteorológicas automáticas podem apresentar falhas pontuais de sensores (lacunas horárias/diárias); recomenda-se auditar taxas de nulidade antes de agregações climáticas.".to_string(),
            "Automated weather stations may exhibit intermittent sensor outages (hourly/daily gaps); audit missingness rates before computing climate aggregates.".to_string(),
            "Las estaciones meteorológicas automáticas pueden presentar fallas intermitentes de sensores (brechas horarias/diarias); audite la proporción de nulos antes de agregar.".to_string(),
            "Brasil. Instituto Nacional de Meteorologia (INMET). Banco de Dados Meteorológicos (BDMEP). Brasília: INMET.".to_string(),
        ),
        _ => {
            let auth_pt = if requires_auth {
                " Requer credenciais ou chave de API configuradas no ambiente."
            } else {
                ""
            };
            let auth_en = if requires_auth {
                " Requires credentials or an API key configured in the environment."
            } else {
                ""
            };
            let auth_es = if requires_auth {
                " Requiere credenciales o clave de API configuradas en el entorno."
            } else {
                ""
            };
            (
                format!(
                    "Verifique completude, periodicidade oficial e notas técnicas de {display_name} ({agency}) antes de inferências causais ou comparações temporais.{auth_pt}"
                ),
                format!(
                    "Verify completeness, official update cadence, and technical notes for {display_name} ({agency}) before causal inference or longitudinal comparisons.{auth_en}"
                ),
                format!(
                    "Verifique la completitud, periodicidad oficial y notas técnicas de {display_name} ({agency}) antes de inferencias causales o comparaciones longitudinales.{auth_es}"
                ),
                format!("{agency}. {display_name} ({id})."),
            )
        }
    }
}

fn describe_variable(source_id: &str, canonical_name: &str) -> (String, String, String, String) {
    match canonical_name {
        "record_id" => (
            if source_id == "datasus.sih" {
                "N_AIH"
            } else {
                "record_id"
            }
            .to_string(),
            "Identificador único do registro no lote canônico.".to_string(),
            "Unique record identifier in the canonical batch.".to_string(),
            "Identificador único del registro en el lote canónico.".to_string(),
        ),
        "country_iso3" => (
            "country_iso3".to_string(),
            "Código do país no padrão ISO 3166-1 alpha-3 (ex.: BRA).".to_string(),
            "Country code in ISO 3166-1 alpha-3 format (e.g., BRA).".to_string(),
            "Código del país en formato ISO 3166-1 alpha-3 (ej.: BRA).".to_string(),
        ),
        "jurisdiction_code" | "municipality_code" => (
            if source_id == "datasus.popsvs" {
                "COD_MUN"
            } else if source_id.starts_with("datasus.") {
                "CODMUNRES"
            } else {
                canonical_name
            }
            .to_string(),
            "Código territorial harmonizado (município IBGE 7 dígitos ou unidade administrativa)."
                .to_string(),
            "Harmonized territorial code (7-digit IBGE municipality or administrative unit)."
                .to_string(),
            "Código territorial armonizado (municipio IBGE de 7 dígitos o unidad administrativa)."
                .to_string(),
        ),
        "municipality_residence" | "patient_municipality" => (
            "MUNIC_RES".to_string(),
            "Código IBGE de 7 dígitos do município de residência do paciente.".to_string(),
            "7-digit IBGE code of the patient's municipality of residence.".to_string(),
            "Código IBGE de 7 dígitos del municipio de residencia del paciente.".to_string(),
        ),
        "municipality_hospital" | "facility_municipality" => (
            "MUNIC_MOV".to_string(),
            "Código IBGE de 7 dígitos do município do estabelecimento de atendimento.".to_string(),
            "7-digit IBGE code of the healthcare facility's municipality.".to_string(),
            "Código IBGE de 7 dígitos del municipio del establecimiento de salud.".to_string(),
        ),
        "h3_index_res8" | "h3_index_res7" => (
            canonical_name.to_string(),
            "Índice espacial hexagonal discreto Uber H3 (64 bits).".to_string(),
            "Uber H3 discrete hexagonal spatial index (64-bit).".to_string(),
            "Índice espacial hexagonal discreto Uber H3 (64 bits).".to_string(),
        ),
        "event_date" => (
            if source_id == "datasus.sim" {
                "DTOBITO"
            } else {
                "event_date"
            }
            .to_string(),
            "Data de ocorrência do evento epidemiológico.".to_string(),
            "Date of occurrence of the epidemiological event.".to_string(),
            "Fecha de ocurrencia del evento epidemiológico.".to_string(),
        ),
        "underlying_cause_icd10" => (
            "CAUSABAS".to_string(),
            "Causa básica do óbito codificada na CID-10.".to_string(),
            "Underlying cause of death coded in ICD-10.".to_string(),
            "Causa básica de defunción codificada en CIE-10.".to_string(),
        ),
        "underlying_cause_icd11" => (
            "underlying_cause_icd11".to_string(),
            "Causa básica mapeada para a classificação CID-11 da OMS.".to_string(),
            "Underlying cause mapped to WHO ICD-11 classification.".to_string(),
            "Causa básica mapeada a la clasificación CIE-11 de la OMS.".to_string(),
        ),
        "main_diagnosis_icd10" => (
            "DIAG_PRINC".to_string(),
            "Diagnóstico principal da internação/atendimento na CID-10.".to_string(),
            "Primary diagnosis of the admission/encounter in ICD-10.".to_string(),
            "Diagnóstico principal de la hospitalización/atención en CIE-10.".to_string(),
        ),
        "secondary_diagnosis_icd10" => (
            "DIAG_SECUN".to_string(),
            "Diagnóstico secundário associado na CID-10.".to_string(),
            "Associated secondary diagnosis in ICD-10.".to_string(),
            "Diagnóstico secundario asociado en CIE-10.".to_string(),
        ),
        "procedure_sigtap" => (
            "PROC_REA".to_string(),
            "Código do procedimento realizado na Tabela Unificada SIGTAP/SUS (10 dígitos)."
                .to_string(),
            "Procedure code performed according to the SUS SIGTAP table (10 digits).".to_string(),
            "Código del procedimiento realizado según la tabla SIGTAP/SUS (10 dígitos).".to_string(),
        ),
        "admission_date" => (
            "DT_INTER".to_string(),
            "Data de internação hospitalar.".to_string(),
            "Hospital admission date.".to_string(),
            "Fecha de ingreso hospitalario.".to_string(),
        ),
        "discharge_date" => (
            "DT_SAIDA".to_string(),
            "Data de alta ou saída hospitalar.".to_string(),
            "Hospital discharge date.".to_string(),
            "Fecha de egreso hospitalario.".to_string(),
        ),
        "length_of_stay_days" => (
            "DIAS_PERM".to_string(),
            "Tempo de permanência hospitalar em dias.".to_string(),
            "Hospital length of stay in days.".to_string(),
            "Estancia hospitalaria en días.".to_string(),
        ),
        "total_paid_amount" => (
            "VAL_TOT".to_string(),
            "Valor total aprovado/pago pelo SUS em Reais (BRL).".to_string(),
            "Total amount approved/paid by SUS in Brazilian Reais (BRL).".to_string(),
            "Monto total aprobado/pagado por el SUS en reales brasileños (BRL).".to_string(),
        ),
        "icu_days" => (
            "UTI_MES_TO".to_string(),
            "Total de diárias em Unidade de Terapia Intensiva (UTI).".to_string(),
            "Total Intensive Care Unit (ICU) bed-days.".to_string(),
            "Total de días en Unidad de Cuidados Intensivos (UCI).".to_string(),
        ),
        "death_outcome" => (
            "MORTE".to_string(),
            "Indicador booleano de desfecho óbito durante a internação.".to_string(),
            "Boolean indicator of in-hospital death outcome.".to_string(),
            "Indicador booleano de desenlace de defunción hospitalaria.".to_string(),
        ),
        "aih_type" => (
            "IDENT".to_string(),
            "Tipo da AIH: 1=Normal, 5=Longa permanência (continuação mensal da mesma internação). Para contar internações como o TabNet, exclua o tipo 5.".to_string(),
            "AIH type: 1=Regular, 5=Long stay (monthly continuation of the same admission). To count admissions as TabNet does, exclude type 5.".to_string(),
            "Tipo de AIH: 1=Normal, 5=Larga estancia (continuación mensual de la misma internación). Para contar internaciones como TabNet, excluya el tipo 5.".to_string(),
        ),
        "is_csap" => (
            "is_csap".to_string(),
            "Indica se o diagnóstico principal pertence à Lista Brasileira de CSAP (Portaria MS/SAS 221/2008).".to_string(),
            "Indicates whether the primary diagnosis belongs to the Brazilian ACSC/CSAP list (Ordinance 221/2008).".to_string(),
            "Indica si el diagnóstico principal pertenece a la Lista Brasileña de CSAP (Ordenanza 221/2008).".to_string(),
        ),
        "sex" | "patient_sex" => (
            "SEXO".to_string(),
            "Sexo biológico registrado (1=Masculino, 2=Feminino, 0/9=Ignorado; no SIH, feminino é 3).".to_string(),
            "Recorded biological sex (1=Male, 2=Female, 0/9=Unknown; in SIH, female is 3).".to_string(),
            "Sexo biológico registrado (1=Masculino, 2=Femenino, 0/9=Ignorado; en el SIH, femenino es 3).".to_string(),
        ),
        "race_ethnicity" => (
            "RACACOR".to_string(),
            "Raça/cor autodeclarada ou registrada segundo classificação IBGE/SUS (1 a 5, 9=Ignorado).".to_string(),
            "Self-reported or recorded race/color per IBGE/SUS classification (1 to 5, 9=Unknown).".to_string(),
            "Raza/color autodeclarada o registrada según clasificación IBGE/SUS (1 a 5, 9=Ignorado).".to_string(),
        ),
        "age_years" | "patient_age_years" => (
            "IDADE".to_string(),
            "Idade do indivíduo em anos completos.".to_string(),
            "Individual's age in completed years.".to_string(),
            "Edad del individuo en años cumplidos.".to_string(),
        ),
        "birth_date" => (
            "DTNASC".to_string(),
            "Data de nascimento do nascido vivo.".to_string(),
            "Date of birth of the live-born infant.".to_string(),
            "Fecha de nacimiento del nacido vivo.".to_string(),
        ),
        "birth_weight_grams" => (
            "PESO".to_string(),
            "Peso ao nascer em gramas.".to_string(),
            "Birth weight in grams.".to_string(),
            "Peso al nacer en gramos.".to_string(),
        ),
        "gestational_weeks" => (
            "SEMAGESTAC".to_string(),
            "Idade gestacional em semanas completas.".to_string(),
            "Gestational age in completed weeks.".to_string(),
            "Edad gestacional en semanas completas.".to_string(),
        ),
        "closure_outcome" => (
            "EVOLUCAO".to_string(),
            "Evolução/desfecho do caso notificado (1=Cura, 2=Óbito pelo agravo, 3=Óbito outras causas, 9=Ignorado).".to_string(),
            "Notified case outcome (1=Cure, 2=Death due to condition, 3=Death other causes, 9=Unknown).".to_string(),
            "Evolución/desenlace del caso notificado (1=Curación, 2=Defunción por evento, 3=Otras causas, 9=Ignorado).".to_string(),
        ),
        "cnes_id" | "facility_cnes" => (
            "CNES".to_string(),
            "Código identificador único do estabelecimento no CNES (7 dígitos).".to_string(),
            "Unique healthcare facility identifier in CNES (7 digits).".to_string(),
            "Código identificador único del establecimiento en el CNES (7 dígitos).".to_string(),
        ),
        "total_population" => (
            "total_population".to_string(),
            "População residente total na unidade territorial.".to_string(),
            "Total resident population in the territorial unit.".to_string(),
            "Población residente total en la unidad territorial.".to_string(),
        ),
        "indicator_code" => (
            "indicator_code".to_string(),
            "Código canônico do indicador de saúde (ex.: código GHO da OMS).".to_string(),
            "Canonical health indicator code (e.g., WHO GHO indicator code).".to_string(),
            "Código canónico del indicador de salud (ej.: código GHO de la OMS).".to_string(),
        ),
        "numeric_value" => (
            "numeric_value".to_string(),
            "Valor numérico observado ou estimado do indicador.".to_string(),
            "Observed or estimated numeric value of the indicator.".to_string(),
            "Valor numérico observado o estimado del indicador.".to_string(),
        ),
        _ => {
            let readable = canonical_name.replace('_', " ");
            (
                canonical_name.to_string(),
                format!("Variável canônica '{readable}' da fonte {source_id}."),
                format!("Canonical variable '{readable}' from source {source_id}."),
                format!("Variable canónica '{readable}' de la fuente {source_id}."),
            )
        }
    }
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
