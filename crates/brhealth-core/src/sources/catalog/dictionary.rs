// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Significado dos códigos usados pelo DATASUS.

use super::DictionaryEntry;
use crate::domain::i18n::{Locale, translate};
use crate::domain::ports::outbound::PortError;
use crate::domain::registry::SourceRegistry;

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
/// use brhealth_core::sources::catalog::source_dictionary;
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
/// use brhealth_core::sources::catalog::decode_sus_label;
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
