// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Internacionalização Trilíngue (`i18n`) do Domínio BRHealth
//!
//! Fornece suporte centralizado a múltiplos idiomas (**Português do Brasil**, **Inglês** e
//! **Espanhol**) para rótulos epidemiológicos, alertas do Piloto Automático Bioestatístico
//! e explicações em linguagem acessível, mantendo o núcleo do domínio 100% puro e sem I/O.

use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Idiomas suportados nativamente pelo núcleo analítico do BRHealth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Locale {
    /// Português do Brasil (`pt-BR`) — idioma padrão.
    #[default]
    PtBr,
    /// Inglês (`en`).
    En,
    /// Espanhol (`es`).
    Es,
}

impl Locale {
    /// Converte uma tag de idioma BCP-47 ou código curto em [`Locale`].
    ///
    /// Aceita variações como `"pt"`, `"pt-BR"`, `"pt_BR"`, `"en"`, `"en-US"`, `"es"`, `"es-ES"`.
    /// Para códigos desconhecidos ou vazios, retorna com segurança [`Locale::PtBr`].
    ///
    /// # Exemplos
    ///
    /// ```
    /// use brhealth_core::domain::i18n::Locale;
    ///
    /// assert_eq!(Locale::from_code("pt-BR"), Locale::PtBr);
    /// assert_eq!(Locale::from_code("en-US"), Locale::En);
    /// assert_eq!(Locale::from_code("es-ES"), Locale::Es);
    /// assert_eq!(Locale::from_code("unknown"), Locale::PtBr);
    /// ```
    #[must_use]
    pub fn from_code(code: &str) -> Self {
        let trimmed = code.trim();
        if trimmed.eq_ignore_ascii_case("english") {
            return Self::En;
        }
        if trimmed.eq_ignore_ascii_case("spanish")
            || trimmed.eq_ignore_ascii_case("espanol")
            || trimmed == "español"
            || trimmed == "Español"
        {
            return Self::Es;
        }
        if trimmed.eq_ignore_ascii_case("portuguese") || trimmed.eq_ignore_ascii_case("portugues") {
            return Self::PtBr;
        }

        let bytes = trimmed.as_bytes();
        if bytes.len() < 2 {
            return Self::PtBr;
        }
        if bytes.len() > 2 && !matches!(bytes[2], b'-' | b'_') {
            return Self::PtBr;
        }

        match (bytes[0].to_ascii_lowercase(), bytes[1].to_ascii_lowercase()) {
            (b'e', b'n') => Self::En,
            (b'e', b's') => Self::Es,
            (b'p', b't') => Self::PtBr,
            _ => Self::PtBr,
        }
    }

    /// Retorna o código BCP-47 canônico do idioma.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::PtBr => "pt-BR",
            Self::En => "en",
            Self::Es => "es",
        }
    }

    /// Retorna o nome legível do idioma em sua forma nativa.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::PtBr => "Português (Brasil)",
            Self::En => "English",
            Self::Es => "Español",
        }
    }
}

impl fmt::Display for Locale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl FromStr for Locale {
    type Err = Infallible;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Self::from_code(s))
    }
}

/// Texto estático trilíngue para mensagens e rótulos do domínio sem alocação na heap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrilingualText {
    pub pt_br: &'static str,
    pub en: &'static str,
    pub es: &'static str,
}

impl TrilingualText {
    /// Cria um novo bloco de texto trilíngue.
    #[must_use]
    pub const fn new(pt_br: &'static str, en: &'static str, es: &'static str) -> Self {
        Self { pt_br, en, es }
    }

    /// Resolve o texto correspondente ao [`Locale`] informado.
    #[must_use]
    pub const fn resolve(&self, locale: Locale) -> &'static str {
        match locale {
            Locale::PtBr => self.pt_br,
            Locale::En => self.en,
            Locale::Es => self.es,
        }
    }
}

/// Seleciona uma fatia de string no idioma solicitado com zero alocações.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::i18n::{Locale, translate};
///
/// assert_eq!(translate(Locale::PtBr, "Taxa", "Rate", "Tasa"), "Taxa");
/// assert_eq!(translate(Locale::En, "Taxa", "Rate", "Tasa"), "Rate");
/// assert_eq!(translate(Locale::Es, "Taxa", "Rate", "Tasa"), "Tasa");
/// ```
#[must_use]
pub const fn translate<'a>(locale: Locale, pt_br: &'a str, en: &'a str, es: &'a str) -> &'a str {
    match locale {
        Locale::PtBr => pt_br,
        Locale::En => en,
        Locale::Es => es,
    }
}

/// Rótulos canônicos de indicadores epidemiológicos e estatísticos do BRHealth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EpiLabel {
    CrudeRate,
    AgeStandardizedRate,
    ConfidenceInterval95,
    SmallSampleWarning,
    AgeStructureBias,
    IllDefinedCauses,
    HighMissingness,
    PreliminaryData,
    ObservationalAssociation,
    BiologicalInconsistency,
    CronbachAlpha,
    PearsonCorrelation,
    SpearmanCorrelation,
    SampleSize,
    Mean,
    StandardDeviation,
    Median,
    InterquartileRange,
}

impl EpiLabel {
    /// Retorna o rótulo localizado para o indicador epidemiológico ou estatístico.
    ///
    /// # Exemplos
    ///
    /// ```
    /// use brhealth_core::domain::i18n::{EpiLabel, Locale};
    ///
    /// assert_eq!(EpiLabel::ConfidenceInterval95.label(Locale::PtBr), "Intervalo de Confiança de 95%");
    /// assert_eq!(EpiLabel::ConfidenceInterval95.label(Locale::En), "95% Confidence Interval");
    /// assert_eq!(EpiLabel::ConfidenceInterval95.label(Locale::Es), "Intervalo de Confianza del 95%");
    /// ```
    #[must_use]
    pub const fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::CrudeRate => translate(locale, "Taxa Bruta", "Crude Rate", "Tasa Bruta"),
            Self::AgeStandardizedRate => translate(
                locale,
                "Taxa Padronizada por Idade",
                "Age-Standardized Rate",
                "Tasa Estandarizada por Edad",
            ),
            Self::ConfidenceInterval95 => translate(
                locale,
                "Intervalo de Confiança de 95%",
                "95% Confidence Interval",
                "Intervalo de Confianza del 95%",
            ),
            Self::SmallSampleWarning => translate(
                locale,
                "Pequeno Número de Eventos (N < 20)",
                "Small Event Count (N < 20)",
                "Bajo Número de Eventos (N < 20)",
            ),
            Self::AgeStructureBias => translate(
                locale,
                "Viés de Estrutura Etária",
                "Age-Structure Bias",
                "Sesgo de Estructura Etaria",
            ),
            Self::IllDefinedCauses => translate(
                locale,
                "Causas Mal Definidas (CID-10 R00–R99)",
                "Ill-Defined Causes (ICD-10 R00–R99)",
                "Causas Mal Definidas (CIE-10 R00–R99)",
            ),
            Self::HighMissingness => translate(
                locale,
                "Alta Proporção de Dados Ausentes",
                "High Missing Data Rate",
                "Alta Proporción de Datos Faltantes",
            ),
            Self::PreliminaryData => translate(
                locale,
                "Dados Preliminares / Não Consolidados",
                "Preliminary / Unconsolidated Data",
                "Datos Preliminares / No Consolidados",
            ),
            Self::ObservationalAssociation => translate(
                locale,
                "Associação Observacional ≠ Causalidade",
                "Observational Association ≠ Causality",
                "Asociación Observacional ≠ Causalidad",
            ),
            Self::BiologicalInconsistency => translate(
                locale,
                "Inconsistência Biológica Detectada",
                "Biological Inconsistency Detected",
                "Inconsistencia Biológica Detectada",
            ),
            Self::CronbachAlpha => translate(
                locale,
                "Alfa de Cronbach",
                "Cronbach's Alpha",
                "Alfa de Cronbach",
            ),
            Self::PearsonCorrelation => translate(
                locale,
                "Correlação de Pearson (r)",
                "Pearson Correlation (r)",
                "Correlación de Pearson (r)",
            ),
            Self::SpearmanCorrelation => translate(
                locale,
                "Correlação de Spearman (ρ)",
                "Spearman Correlation (ρ)",
                "Correlación de Spearman (ρ)",
            ),
            Self::SampleSize => translate(
                locale,
                "Tamanho da Amostra (n)",
                "Sample Size (n)",
                "Tamaño de la Muestra (n)",
            ),
            Self::Mean => translate(locale, "Média", "Mean", "Media"),
            Self::StandardDeviation => translate(
                locale,
                "Desvio-Padrão",
                "Standard Deviation",
                "Desviación Estándar",
            ),
            Self::Median => translate(locale, "Mediana", "Median", "Mediana"),
            Self::InterquartileRange => translate(
                locale,
                "Intervalo Interquartil (IIQ)",
                "Interquartile Range (IQR)",
                "Rango Intercuartílico (RIC)",
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn test_locale_from_code_standard_variants() {
        assert_eq!(Locale::from_code("pt"), Locale::PtBr);
        assert_eq!(Locale::from_code("pt-BR"), Locale::PtBr);
        assert_eq!(Locale::from_code("PT_br"), Locale::PtBr);
        assert_eq!(Locale::from_code("portuguese"), Locale::PtBr);

        assert_eq!(Locale::from_code("en"), Locale::En);
        assert_eq!(Locale::from_code("en-US"), Locale::En);
        assert_eq!(Locale::from_code("EN_gb"), Locale::En);
        assert_eq!(Locale::from_code("english"), Locale::En);

        assert_eq!(Locale::from_code("es"), Locale::Es);
        assert_eq!(Locale::from_code("es-ES"), Locale::Es);
        assert_eq!(Locale::from_code("es_419"), Locale::Es);
        assert_eq!(Locale::from_code("spanish"), Locale::Es);
    }

    #[test]
    fn test_locale_from_code_fallbacks_to_pt_br() {
        assert_eq!(Locale::from_code(""), Locale::PtBr);
        assert_eq!(Locale::from_code("   "), Locale::PtBr);
        assert_eq!(Locale::from_code("fr-FR"), Locale::PtBr);
        assert_eq!(Locale::from_code("de"), Locale::PtBr);
        assert_eq!(Locale::from_code("e"), Locale::PtBr);
        assert_eq!(Locale::from_code("enter"), Locale::PtBr);
    }

    #[test]
    fn test_locale_display_and_from_str() {
        for locale in [Locale::PtBr, Locale::En, Locale::Es] {
            let formatted = locale.to_string();
            let parsed: Locale = formatted.parse().unwrap_or_default();
            assert_eq!(parsed, locale);
            assert!(!locale.display_name().is_empty());
        }
    }

    #[test]
    fn test_trilingual_text_and_all_epi_labels() {
        let text = TrilingualText::new("Olá", "Hello", "Hola");
        assert_eq!(text.resolve(Locale::PtBr), "Olá");
        assert_eq!(text.resolve(Locale::En), "Hello");
        assert_eq!(text.resolve(Locale::Es), "Hola");

        let labels = [
            EpiLabel::CrudeRate,
            EpiLabel::AgeStandardizedRate,
            EpiLabel::ConfidenceInterval95,
            EpiLabel::SmallSampleWarning,
            EpiLabel::AgeStructureBias,
            EpiLabel::IllDefinedCauses,
            EpiLabel::HighMissingness,
            EpiLabel::PreliminaryData,
            EpiLabel::ObservationalAssociation,
            EpiLabel::BiologicalInconsistency,
            EpiLabel::CronbachAlpha,
            EpiLabel::PearsonCorrelation,
            EpiLabel::SpearmanCorrelation,
            EpiLabel::SampleSize,
            EpiLabel::Mean,
            EpiLabel::StandardDeviation,
            EpiLabel::Median,
            EpiLabel::InterquartileRange,
        ];

        for label in labels {
            for locale in [Locale::PtBr, Locale::En, Locale::Es] {
                assert!(!label.label(locale).is_empty());
            }
        }
    }

    proptest! {
        #[test]
        fn prop_locale_from_code_never_panics(s in ".*") {
            let locale = Locale::from_code(&s);
            prop_assert!(matches!(locale, Locale::PtBr | Locale::En | Locale::Es));
        }
    }
}
