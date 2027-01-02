// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Padrões da Saúde Suplementar Brasileira (ANS, TUSS e TISS)
//!
//! Implementa validadores determinísticos e classificadores puros de domínio para os padrões
//! regulatórios da **Agência Nacional de Saúde Suplementar (ANS)**:
//!
//! - **TUSS** (*Terminologia Unificada da Saúde Suplementar* — 8 dígitos numéricos com
//!   classificação hierárquica por grupo/tabela e descrições trilíngues);
//! - **ANS** (*Registro de Operadora de Plano Privado de Assistência à Saúde* — 6 dígitos
//!   numéricos não nulos);
//! - **TISS** (*Troca de Informação em Saúde Suplementar* — taxonomia canônica de guias
//!   assistenciais e faturamento).
//!
//! # Formulação Matemática — Estrutura do Código TUSS
//!
//! Seja $T = [t_1, t_2, \dots, t_8] \in \{0, \dots, 9\}^8$ um código TUSS canônico, com
//! restrição de não nulidade $\sum_{i=1}^{8} t_i > 0$:
//!
//! $$\text{TUSS} = \underbrace{t_1}_{\text{Grupo / Tabela}} \cdot \underbrace{t_2 t_3}_{\text{Subgrupo}} \cdot \underbrace{t_4 t_5}_{\text{Grupo Clínico}} \cdot \underbrace{t_6 t_7}_{\text{Item}} - \underbrace{t_8}_{\text{DV}}$$
//!
//! O primeiro dígito $t_1$ determina a classe terminológica principal na tabela TUSS/ANS:
//! - $t_1 = 1$: Procedimentos Gerais e Consultas;
//! - $t_1 = 2$: Procedimentos Clínicos, Diagnósticos e Terapêuticos;
//! - $t_1 = 3$: Procedimentos Cirúrgicos e Invasivos;
//! - $t_1 = 4$: Procedimentos Diagnósticos e Terapêuticos;
//! - $t_1 = 5$: Procedimentos de Outros Profissionais de Saúde (psicologia, nutrição etc.);
//! - $t_1 = 6$: Diárias, Taxas e Gases (tabela 18);
//! - $t_1 = 7$: Materiais e OPME (tabela 19);
//! - $t_1 = 8$: Procedimentos Odontológicos;
//! - $t_1 = 9$: Medicamentos (tabela 20);
//! - $t_1 = 0$: sem uso nas tabelas 18, 19, 20 e 22.
//!
//! Os prefixos 1 a 5 e 8 pertencem à tabela 22 (procedimentos e eventos). A tabela 19 também tem
//! códigos de **9 dígitos iniciados por 1** (ex.: `102807507`), aceitos como materiais.
//!
//! Conferido com os dados abertos da ANS, conjunto PDA-049:
//! <https://dadosabertos.ans.gov.br/FTP/PDA/terminologia_unificada_saude_suplementar_TUSS-049/>

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::domain::i18n::Locale;
use crate::domain::ports::outbound::PortError;

/// Classificação principal de tabela/grupo da Terminologia Unificada da Saúde Suplementar (TUSS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TussGroup {
    /// Prefixo `1` — Procedimentos Gerais e Consultas.
    GeneralAndConsultations,
    /// Prefixo `2` — Procedimentos Clínicos, Diagnósticos e Terapêuticos.
    DiagnosticAndTherapeutic,
    /// Prefixo `3` — Procedimentos Cirúrgicos e Invasivos.
    SurgicalAndInvasive,
    /// Prefixo `4` — Procedimentos Diagnósticos e Terapêuticos.
    DiagnosticImagingAndExams,
    /// Prefixo `5` — Procedimentos de Outros Profissionais de Saúde (tabela 22).
    OtherHealthProfessionals,
    /// Prefixo `6` — Diárias, Taxas e Gases (tabela 18).
    DailyRatesAndFees,
    /// Prefixo `7`, ou 9 dígitos iniciados por `1` — Materiais e OPME (tabela 19).
    MaterialsAndOpme,
    /// Prefixo `8` — Procedimentos Odontológicos (tabela 22).
    DentalProcedures,
    /// Prefixo `9` — Medicamentos (tabela 20).
    Medications,
    /// Prefixo `0` — sem uso nas tabelas 18, 19, 20 e 22 da ANS.
    Unassigned,
}

impl TussGroup {
    /// Mapeia o primeiro dígito (`0..=9`) de um código TUSS de 8 dígitos para o respectivo grupo terminológico.
    #[must_use]
    pub const fn from_prefix_digit(digit: u8) -> Option<Self> {
        match digit {
            1 => Some(Self::GeneralAndConsultations),
            2 => Some(Self::DiagnosticAndTherapeutic),
            3 => Some(Self::SurgicalAndInvasive),
            4 => Some(Self::DiagnosticImagingAndExams),
            0 => Some(Self::Unassigned),
            5 => Some(Self::OtherHealthProfessionals),
            6 => Some(Self::DailyRatesAndFees),
            7 => Some(Self::MaterialsAndOpme),
            8 => Some(Self::DentalProcedures),
            9 => Some(Self::Medications),
            _ => None,
        }
    }

    /// Retorna a descrição oficial do grupo TUSS no idioma solicitado (`pt-BR`, `en`, `es`).
    ///
    /// # Exemplos
    ///
    /// ```
    /// use brhealth_core::domain::i18n::Locale;
    /// use brhealth_core::domain::transforms::supplementary::TussGroup;
    ///
    /// assert_eq!(
    ///     TussGroup::GeneralAndConsultations.description(Locale::PtBr),
    ///     "Procedimentos Gerais e Consultas"
    /// );
    /// assert_eq!(
    ///     TussGroup::SurgicalAndInvasive.description(Locale::En),
    ///     "Surgical and Invasive Procedures"
    /// );
    /// assert_eq!(
    ///     TussGroup::DiagnosticImagingAndExams.description(Locale::Es),
    ///     "Procedimientos Diagnósticos y Terapéuticos"
    /// );
    /// ```
    #[must_use]
    pub const fn description(self, locale: Locale) -> &'static str {
        match (self, locale) {
            (Self::GeneralAndConsultations, Locale::PtBr) => "Procedimentos Gerais e Consultas",
            (Self::GeneralAndConsultations, Locale::En) => "General Procedures and Consultations",
            (Self::GeneralAndConsultations, Locale::Es) => "Procedimientos Generales y Consultas",

            (Self::DiagnosticAndTherapeutic, Locale::PtBr) => {
                "Procedimentos Clínicos, Diagnósticos e Terapêuticos"
            }
            (Self::DiagnosticAndTherapeutic, Locale::En) => {
                "Clinical, Diagnostic and Therapeutic Procedures"
            }
            (Self::DiagnosticAndTherapeutic, Locale::Es) => {
                "Procedimientos Clínicos, Diagnósticos y Terapéuticos"
            }

            (Self::SurgicalAndInvasive, Locale::PtBr) => "Procedimentos Cirúrgicos e Invasivos",
            (Self::SurgicalAndInvasive, Locale::En) => "Surgical and Invasive Procedures",
            (Self::SurgicalAndInvasive, Locale::Es) => "Procedimientos Quirúrgicos e Invasivos",

            (Self::DiagnosticImagingAndExams, Locale::PtBr) => {
                "Procedimentos Diagnósticos e Terapêuticos"
            }
            (Self::DiagnosticImagingAndExams, Locale::En) => {
                "Diagnostic and Therapeutic Procedures"
            }
            (Self::DiagnosticImagingAndExams, Locale::Es) => {
                "Procedimientos Diagnósticos y Terapéuticos"
            }

            (Self::MaterialsAndOpme, Locale::PtBr) => {
                "Materiais e OPME (Órteses, Próteses e Materiais Especiais)"
            }
            (Self::MaterialsAndOpme, Locale::En) => {
                "Materials and OPME (Orthoses, Prostheses and Special Materials)"
            }
            (Self::MaterialsAndOpme, Locale::Es) => {
                "Materiales y OPME (Órtesis, Prótesis y Materiales Especiales)"
            }

            (Self::DailyRatesAndFees, Locale::PtBr) => "Diárias, Taxas e Gases",
            (Self::DailyRatesAndFees, Locale::En) => "Daily Rates, Fees and Medical Gases",
            (Self::DailyRatesAndFees, Locale::Es) => "Estancias, Tasas y Gases Medicinales",

            (Self::DentalProcedures, Locale::PtBr) => "Procedimentos Odontológicos",
            (Self::DentalProcedures, Locale::En) => "Dental Procedures",
            (Self::DentalProcedures, Locale::Es) => "Procedimientos Odontológicos",

            (Self::OtherHealthProfessionals, Locale::PtBr) => {
                "Procedimentos de Outros Profissionais de Saúde"
            }
            (Self::OtherHealthProfessionals, Locale::En) => {
                "Procedures by Other Health Professionals"
            }
            (Self::OtherHealthProfessionals, Locale::Es) => {
                "Procedimientos de Otros Profesionales de la Salud"
            }

            (Self::Medications, Locale::PtBr) => "Medicamentos",
            (Self::Medications, Locale::En) => "Medications",
            (Self::Medications, Locale::Es) => "Medicamentos",

            (Self::Unassigned, Locale::PtBr) => "Prefixo sem uso nas tabelas TUSS da ANS",
            (Self::Unassigned, Locale::En) => "Prefix not used in the ANS TUSS tables",
            (Self::Unassigned, Locale::Es) => "Prefijo sin uso en las tablas TUSS de la ANS",
        }
    }
}

/// Representação validada e estruturada de um código **TUSS** (8 dígitos, ou 9 na tabela 19).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TussCode {
    /// Código canônico sem separadores (ex: `"10101012"`).
    pub code: String,
    /// Dígito prefixo da tabela/grupo TUSS (`0..=9`).
    pub table_prefix: u8,
    /// Classificação tipada do grupo TUSS.
    pub group: TussGroup,
}

impl TussCode {
    /// Retorna a representação canônica sem pontuação.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.code
    }

    /// Retorna o grupo terminológico TUSS classificado.
    #[must_use]
    pub const fn group(&self) -> TussGroup {
        self.group
    }

    /// Retorna a descrição trilíngue do grupo TUSS para o idioma informado.
    #[must_use]
    pub const fn description(&self, locale: Locale) -> &'static str {
        self.group.description(locale)
    }

    /// Formata o código TUSS no padrão visual `X.XX.XX.XX-X` (ex: `"1.01.01.01-2"`).
    /// Códigos de 9 dígitos são devolvidos sem pontuação.
    #[must_use]
    pub fn formatted(&self) -> String {
        let bytes = self.code.as_bytes();
        if bytes.len() != 8 {
            return self.code.clone();
        }
        format!(
            "{}.{}.{}.{}-{}",
            &self.code[0..1],
            &self.code[1..3],
            &self.code[3..5],
            &self.code[5..7],
            &self.code[7..8]
        )
    }
}

impl fmt::Display for TussCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.code)
    }
}

/// Valida e classifica um código **TUSS** (*Terminologia Unificada da Saúde Suplementar*).
///
/// Aceita 8 dígitos numéricos contínuos (ex: `"10101012"`) ou formatados com pontos e hífen
/// (ex: `"1.01.01.01-2"`), e os códigos de 9 dígitos iniciados por 1 da tabela 19, rejeitando caracteres alfabéticos, comprimentos incorretos ou
/// sequências compostas exclusivamente por zeros (`"00000000"`).
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se o código contiver caracteres inválidos, não possuir
/// 8 dígitos numéricos (ou 9 iniciados por 1) ou for nulo (`"00000000"`).
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::i18n::Locale;
/// use brhealth_core::domain::transforms::supplementary::{TussGroup, validate_tuss_code};
///
/// let consulta = validate_tuss_code("10101012").unwrap();
/// assert_eq!(consulta.group, TussGroup::GeneralAndConsultations);
/// assert_eq!(consulta.formatted(), "1.01.01.01-2");
/// assert_eq!(consulta.description(Locale::En), "General Procedures and Consultations");
///
/// let exame = validate_tuss_code("4.03.04.36-1").unwrap();
/// assert_eq!(exame.code, "40304361");
/// assert_eq!(exame.group, TussGroup::DiagnosticImagingAndExams);
///
/// assert!(validate_tuss_code("00000000").is_err());
/// assert!(validate_tuss_code("1234567").is_err());
/// ```
pub fn validate_tuss_code(code: &str) -> Result<TussCode, PortError> {
    let trimmed = code.trim();
    let mut digits = [0u8; 9];
    let mut len = 0usize;

    for b in trimmed.bytes() {
        if b.is_ascii_digit() {
            if len >= 9 {
                return Err(PortError::ValidationError(format!(
                    "Código TUSS deve conter 8 dígitos numéricos (ou 9 iniciados por 1), recebido: '{code}'"
                )));
            }
            digits[len] = b;
            len += 1;
        } else if matches!(b, b'.' | b'-' | b' ') {
            continue;
        } else {
            return Err(PortError::ValidationError(format!(
                "Código TUSS contém caractere inválido '{}': '{code}'",
                b as char
            )));
        }
    }

    let is_material_9 = len == 9 && digits[0] == b'1';
    if len != 8 && !is_material_9 {
        return Err(PortError::ValidationError(format!(
            "Código TUSS deve conter 8 dígitos numéricos (ou 9 iniciados por 1), encontrado {len} em: '{code}'"
        )));
    }

    let digits = &digits[..len];
    if digits.iter().all(|&b| b == b'0') {
        return Err(PortError::ValidationError(
            "Código TUSS não pode ser composto exclusivamente por zeros.".to_string(),
        ));
    }

    let table_prefix = digits[0] - b'0';
    let group = if is_material_9 {
        TussGroup::MaterialsAndOpme
    } else {
        TussGroup::from_prefix_digit(table_prefix).ok_or_else(|| {
            PortError::ValidationError(format!(
                "Prefixo de tabela TUSS inválido ({table_prefix}) em: '{code}'"
            ))
        })?
    };

    let canonical = std::str::from_utf8(digits)
        .map_err(|_| PortError::ValidationError("Bytes UTF-8 inválidos no código TUSS.".into()))?
        .to_string();

    Ok(TussCode {
        code: canonical,
        table_prefix,
        group,
    })
}

/// Valida um **Registro de Operadora de Saúde na ANS** (6 dígitos numéricos não nulos).
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se o registro não tiver exatamente 6 dígitos numéricos
/// ou for composto exclusivamente por zeros (`"000000"`).
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::transforms::supplementary::validate_ans_operator;
///
/// assert_eq!(validate_ans_operator("326305").unwrap(), "326305");
/// assert!(validate_ans_operator("000000").is_err());
/// assert!(validate_ans_operator("12345").is_err());
/// ```
pub fn validate_ans_operator(code: &str) -> Result<String, PortError> {
    let trimmed = code.trim();
    let bytes = trimmed.as_bytes();

    if bytes.len() != 6 || !bytes.iter().all(u8::is_ascii_digit) {
        return Err(PortError::ValidationError(format!(
            "Registro ANS de operadora deve conter exatamente 6 dígitos numéricos, recebido: '{code}'"
        )));
    }

    if bytes.iter().all(|&b| b == b'0') {
        return Err(PortError::ValidationError(
            "Registro ANS de operadora não pode ser composto exclusivamente por zeros.".to_string(),
        ));
    }

    Ok(trimmed.to_string())
}

/// Tipos canônicos de Guias do padrão **TISS** (*Troca de Informação em Saúde Suplementar* — ANS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TissGuideType {
    /// Guia de Consulta (atendimento ambulatorial eletivo ou de urgência).
    Consulta,
    /// Guia de Serviço Profissional / Serviço Auxiliar de Diagnóstico e Terapia (SP/SADT).
    SpSadt,
    /// Guia de Resumo de Internação Hospitalar.
    ResumoInternacao,
    /// Guia de Honorários Individuais.
    Honorarios,
    /// Guia de Tratamento Odontológico.
    Odontologico,
}

impl TissGuideType {
    /// Retorna o identificador canônico da guia TISS.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Consulta => "CONSULTA",
            Self::SpSadt => "SP_SADT",
            Self::ResumoInternacao => "RESUMO_INTERNACAO",
            Self::Honorarios => "HONORARIOS",
            Self::Odontologico => "ODONTOLOGICO",
        }
    }

    /// Retorna a descrição trilíngue da guia TISS (`pt-BR`, `en`, `es`).
    #[must_use]
    pub const fn description(self, locale: Locale) -> &'static str {
        match (self, locale) {
            (Self::Consulta, Locale::PtBr) => "Guia de Consulta",
            (Self::Consulta, Locale::En) => "Consultation Guide",
            (Self::Consulta, Locale::Es) => "Guía de Consulta",

            (Self::SpSadt, Locale::PtBr) => {
                "Guia de Serviço Profissional / Serviço Auxiliar de Diagnóstico e Terapia (SP/SADT)"
            }
            (Self::SpSadt, Locale::En) => {
                "Professional Service / Diagnostic and Therapeutic Support Guide (SP/SADT)"
            }
            (Self::SpSadt, Locale::Es) => {
                "Guía de Servicio Profesional / Apoyo Diagnóstico y Terapéutico (SP/SADT)"
            }

            (Self::ResumoInternacao, Locale::PtBr) => "Guia de Resumo de Internação",
            (Self::ResumoInternacao, Locale::En) => "Hospital Inpatient Summary Guide",
            (Self::ResumoInternacao, Locale::Es) => "Guía de Resumen de Hospitalización",

            (Self::Honorarios, Locale::PtBr) => "Guia de Honorários Individuais",
            (Self::Honorarios, Locale::En) => "Individual Professional Fees Guide",
            (Self::Honorarios, Locale::Es) => "Guía de Honorarios Individuales",

            (Self::Odontologico, Locale::PtBr) => "Guia de Tratamento Odontológico",
            (Self::Odontologico, Locale::En) => "Dental Treatment Guide",
            (Self::Odontologico, Locale::Es) => "Guía de Tratamiento Odontológico",
        }
    }

    /// Analisa e valida uma string representando um tipo de guia TISS.
    ///
    /// Aceita identificadores canônicos (ex: `"SP_SADT"`, `"sp-sadt"`, `"SPSADT"`),
    /// nomes em português/inglês (ex: `"consulta"`, `"resumo internacao"`, `"honorarios"`,
    /// `"odontologico"`) e códigos numéricos TISS (`"1"` a `"5"`).
    ///
    /// # Erros
    ///
    /// Retorna [`PortError::ValidationError`] caso o valor não corresponda a uma guia TISS válida.
    ///
    /// # Exemplos
    ///
    /// ```
    /// use brhealth_core::domain::transforms::supplementary::TissGuideType;
    ///
    /// assert_eq!(TissGuideType::parse("consulta").unwrap(), TissGuideType::Consulta);
    /// assert_eq!(TissGuideType::parse("SP-SADT").unwrap(), TissGuideType::SpSadt);
    /// assert_eq!(TissGuideType::parse("resumo_internacao").unwrap(), TissGuideType::ResumoInternacao);
    /// assert!(TissGuideType::parse("guia_desconhecida").is_err());
    /// ```
    pub fn parse(raw: &str) -> Result<Self, PortError> {
        let normalized: String = raw
            .trim()
            .chars()
            .filter(|c| !matches!(c, ' ' | '-' | '_' | '/'))
            .map(|c| match c {
                'á' | 'à' | 'â' | 'ã' | 'Á' | 'À' | 'Â' | 'Ã' => 'A',
                'é' | 'ê' | 'É' | 'Ê' => 'E',
                'í' | 'Í' => 'I',
                'ó' | 'ô' | 'õ' | 'Ó' | 'Ô' | 'Õ' => 'O',
                'ú' | 'Ú' => 'U',
                'ç' | 'Ç' => 'C',
                other => other.to_ascii_uppercase(),
            })
            .collect();

        match normalized.as_str() {
            "1" | "CONSULTA" | "GUIADECONSULTA" | "CONSULTATION" => Ok(Self::Consulta),
            "2" | "SPSADT" | "SADT" | "GUIASPSADT" => Ok(Self::SpSadt),
            "3"
            | "RESUMOINTERNACAO"
            | "RESUMODEINTERNACAO"
            | "INTERNACAO"
            | "GUIADERESUMOINTERNACAO"
            | "GUIADERESUMODEINTERNACAO"
            | "INPATIENT" => Ok(Self::ResumoInternacao),
            "4" | "HONORARIOS" | "HONORARIO" | "HONORARIOSINDIVIDUAIS" | "FEES" => {
                Ok(Self::Honorarios)
            }
            "5" | "ODONTOLOGICO" | "ODONTO" | "TRATAMENTOODONTOLOGICO" | "DENTAL" => {
                Ok(Self::Odontologico)
            }
            _ => Err(PortError::ValidationError(format!(
                "Tipo de guia TISS inválido: '{raw}'. Esperado: CONSULTA, SP_SADT, RESUMO_INTERNACAO, HONORARIOS ou ODONTOLOGICO."
            ))),
        }
    }
}

impl fmt::Display for TissGuideType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl FromStr for TissGuideType {
    type Err = PortError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

/// Função auxiliar para validar e analisar um tipo de guia **TISS**.
pub fn parse_tiss_guide_type(raw: &str) -> Result<TissGuideType, PortError> {
    TissGuideType::parse(raw)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn test_validate_tuss_all_groups_and_trilingual_descriptions() {
        let cases = [
            ("10101012", 1, TussGroup::GeneralAndConsultations),
            ("20104090", 2, TussGroup::DiagnosticAndTherapeutic),
            ("30715016", 3, TussGroup::SurgicalAndInvasive),
            ("40304361", 4, TussGroup::DiagnosticImagingAndExams),
            ("50000144", 5, TussGroup::OtherHealthProfessionals),
            ("60023104", 6, TussGroup::DailyRatesAndFees),
            ("70965676", 7, TussGroup::MaterialsAndOpme),
            ("81000030", 8, TussGroup::DentalProcedures),
            ("90035593", 9, TussGroup::Medications),
        ];

        for (code, expected_prefix, expected_group) in cases {
            let parsed = validate_tuss_code(code).unwrap();
            assert_eq!(parsed.as_str(), code);
            assert_eq!(parsed.table_prefix, expected_prefix);
            assert_eq!(parsed.group(), expected_group);
            assert!(!parsed.description(Locale::PtBr).is_empty());
            assert!(!parsed.description(Locale::En).is_empty());
            assert!(!parsed.description(Locale::Es).is_empty());
            assert_ne!(
                parsed.description(Locale::PtBr),
                parsed.description(Locale::En)
            );
        }
    }

    /// Trecho das tabelas 18, 19, 20 e 22 publicadas pela ANS (PDA-049).
    #[test]
    fn test_tuss_groups_match_official_ans_tables() {
        let csv = include_str!("../../../tests/fixtures/referencia/tuss_ans_pda049.csv");
        let mut checked = 0;
        for line in csv.lines().skip(1) {
            let mut cols = line.split(',');
            let code = cols.next().unwrap();
            let table = cols.next().unwrap();
            let group = validate_tuss_code(code).unwrap().group;
            let expected = match group {
                TussGroup::DailyRatesAndFees => "18",
                TussGroup::MaterialsAndOpme => "19",
                TussGroup::Medications => "20",
                TussGroup::Unassigned => "-",
                _ => "22",
            };
            assert_eq!(table, expected, "{code}");
            checked += 1;
        }
        assert_eq!(checked, 30);
    }

    #[test]
    fn test_validate_tuss_formatted_and_rejections() {
        let formatted = validate_tuss_code(" 1.01.01.01-2 ").unwrap();
        assert_eq!(formatted.code, "10101012");
        assert_eq!(formatted.formatted(), "1.01.01.01-2");
        assert_eq!(formatted.to_string(), "10101012");

        assert!(validate_tuss_code("00000000").is_err());
        assert!(validate_tuss_code("1010101").is_err());
        assert!(validate_tuss_code("201010123").is_err());
        assert!(validate_tuss_code("1010101234").is_err());
        assert!(validate_tuss_code("1010101A").is_err());
        assert!(validate_tuss_code("").is_err());
    }

    #[test]
    fn test_validate_ans_operator() {
        assert_eq!(validate_ans_operator("326305").unwrap(), "326305");
        assert_eq!(validate_ans_operator(" 000001 ").unwrap(), "000001");
        assert!(validate_ans_operator("000000").is_err());
        assert!(validate_ans_operator("12345").is_err());
        assert!(validate_ans_operator("1234567").is_err());
        assert!(validate_ans_operator("32630A").is_err());
        assert!(validate_ans_operator("").is_err());
    }

    #[test]
    fn test_tiss_guide_type_parser_and_i18n() {
        assert_eq!(
            parse_tiss_guide_type("CONSULTA").unwrap(),
            TissGuideType::Consulta
        );
        assert_eq!(
            "sp/sadt".parse::<TissGuideType>().unwrap(),
            TissGuideType::SpSadt
        );
        assert_eq!(
            TissGuideType::parse("Resumo de Internação").unwrap(),
            TissGuideType::ResumoInternacao
        );
        assert_eq!(
            TissGuideType::parse("Honorários").unwrap(),
            TissGuideType::Honorarios
        );
        assert_eq!(
            TissGuideType::parse("Odontológico").unwrap(),
            TissGuideType::Odontologico
        );
        assert_eq!(TissGuideType::parse("2").unwrap(), TissGuideType::SpSadt);
        assert!(TissGuideType::parse("invalid").is_err());

        for guide in [
            TissGuideType::Consulta,
            TissGuideType::SpSadt,
            TissGuideType::ResumoInternacao,
            TissGuideType::Honorarios,
            TissGuideType::Odontologico,
        ] {
            assert_eq!(TissGuideType::parse(guide.code()).unwrap(), guide);
            assert_eq!(guide.to_string(), guide.code());
            assert!(!guide.description(Locale::PtBr).is_empty());
            assert!(!guide.description(Locale::En).is_empty());
            assert!(!guide.description(Locale::Es).is_empty());
        }
    }

    proptest! {
        #[test]
        fn prop_valid_8_digit_nonzero_tuss_parses_and_roundtrips(num in 1u32..=99_999_999u32) {
            let code = format!("{num:08}");
            let parsed = validate_tuss_code(&code).unwrap();
            prop_assert_eq!(parsed.as_str(), code.as_str());
            let reparsed = validate_tuss_code(&parsed.formatted()).unwrap();
            prop_assert_eq!(reparsed, parsed);
        }

        #[test]
        fn prop_valid_6_digit_nonzero_ans_succeeds(num in 1u32..=999_999u32) {
            let code = format!("{num:06}");
            let validated = validate_ans_operator(&code).unwrap();
            prop_assert_eq!(validated, code);
        }

        #[test]
        fn prop_wrong_length_numeric_tuss_fails(num in 0u32..=9_999_999u32) {
            let short = format!("{num:07}");
            prop_assert!(validate_tuss_code(&short).is_err());
        }

        #[test]
        fn prop_wrong_length_numeric_ans_fails(num in 0u32..=99_999u32) {
            let short = format!("{num:05}");
            prop_assert!(validate_ans_operator(&short).is_err());
        }
    }
}
