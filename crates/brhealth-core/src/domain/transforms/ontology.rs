// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Harmonizador Universal de Ontologias Médicas (CID-10, CID-11 e SNOMED-CT).
//!
//! Implementa validação estrutural de consistência biológica (incompatibilidades
//! estritas de sexo e idade) e tabelas de equivalência transversal recomendadas
//! pela Organização Mundial da Saúde (OMS) para estudos epidemiológicos longitudinais.
//!
//! # Formulação Matemática da Consistência Biológica
//!
//! Seja um evento clínico ou vital $E = (\text{CID}, s, a)$, onde $\text{CID} \in \mathcal{C}$,
//! $s \in \{\text{'M'}, \text{'F'}, \text{'U'}\}$ representa o sexo biológico e $a \in \mathbb{N}_0$
//! a idade em anos:
//!
//! $$\text{Validade}(E) = \begin{cases}
//! \text{False}, & \text{se } \text{CID} \in \mathcal{C}_{\text{feminino}} \land s = \text{'M'} \\
//! \text{False}, & \text{se } \text{CID} \in \mathcal{C}_{\text{masculino}} \land s = \text{'F'} \\
//! \text{False}, & \text{se } \text{CID} \in \mathcal{C}_{\text{neonatal}} \land a > 1 \\
//! \text{False}, & \text{se } \text{CID} \in \mathcal{C}_{\text{senil}} \land a < 15 \\
//! \text{True}, & \text{caso contrário}
//! \end{cases}$$

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::domain::analytics::csap::{CsapGroup, classify_cid10};
use crate::domain::ports::outbound::PortError;

/// Os 22 Capítulos canônicos da CID-10 definidos pela Organização Mundial da Saúde (OMS).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Icd10Chapter {
    /// I. Algumas doenças infecciosas e parasitárias (A00-B99)
    InfectiousAndParasitic = 1,
    /// II. Neoplasias [tumores] (C00-D48)
    Neoplasms = 2,
    /// III. Doenças do sangue e dos órgãos hematopoéticos e alguns transtornos imunitários (D50-D89)
    BloodAndImmune = 3,
    /// IV. Doenças endócrinas, nutricionais e metabólicas (E00-E90)
    EndocrineNutritionalMetabolic = 4,
    /// V. Transtornos mentais e comportamentais (F00-F99)
    MentalAndBehavioural = 5,
    /// VI. Doenças do sistema nervoso (G00-G99)
    NervousSystem = 6,
    /// VII. Doenças do olho e anexos (H00-H59)
    EyeAndAdnexa = 7,
    /// VIII. Doenças do ouvido e da apófise mastoide (H60-H95)
    EarAndMastoid = 8,
    /// IX. Doenças do aparelho circulatório (I00-I99)
    CirculatorySystem = 9,
    /// X. Doenças do aparelho respiratório (J00-J99)
    RespiratorySystem = 10,
    /// XI. Doenças do aparelho digestivo (K00-K93)
    DigestiveSystem = 11,
    /// XII. Doenças da pele e do tecido subcutâneo (L00-L99)
    SkinAndSubcutaneous = 12,
    /// XIII. Doenças do sistema osteomuscular e do tecido conjuntivo (M00-M99)
    MusculoskeletalAndConnective = 13,
    /// XIV. Doenças do aparelho geniturinário (N00-N99)
    GenitourinarySystem = 14,
    /// XV. Gravidez, parto e puerpério (O00-O99)
    PregnancyChildbirthPuerperium = 15,
    /// XVI. Algumas afecções originadas no período perinatal (P00-P96)
    PerinatalPeriod = 16,
    /// XVII. Malformações congênitas, deformidades e anomalias cromossômicas (Q00-Q99)
    CongenitalMalformations = 17,
    /// XVIII. Sintomas, sinais e achados anormais de exames clínicos e de laboratório (R00-R99)
    SymptomsAndAbnormalFindings = 18,
    /// XIX. Lesões, envenenamento e algumas outras consequências de causas externas (S00-T98)
    InjuryPoisoningExternalCauses = 19,
    /// XX. Causas externas de morbidade e de mortalidade (V01-Y98)
    ExternalCausesMorbidityMortality = 20,
    /// XXI. Fatores que influenciam o estado de saúde e o contato com os serviços de saúde (Z00-Z99)
    HealthStatusFactors = 21,
    /// XXII. Códigos para propósitos especiais (U00-U85)
    SpecialPurposes = 22,
}

impl Icd10Chapter {
    /// Determina o Capítulo da CID-10 a partir de um código alfanumérico com $O(1)$ e zero-alocação.
    pub fn from_code(code: &str) -> Option<Self> {
        let trimmed = code.trim();
        let b = trimmed.as_bytes();
        if b.len() < 3 {
            return None;
        }

        let letter = b[0].to_ascii_uppercase();
        let d1 = (b[1] as char).to_digit(10)? as u8;
        let d2 = (b[2] as char).to_digit(10)? as u8;
        let num = d1 * 10 + d2;

        match letter {
            b'A' | b'B' => Some(Self::InfectiousAndParasitic),
            b'C' => Some(Self::Neoplasms),
            b'D' => {
                if num <= 48 {
                    Some(Self::Neoplasms)
                } else {
                    Some(Self::BloodAndImmune)
                }
            }
            b'E' => Some(Self::EndocrineNutritionalMetabolic),
            b'F' => Some(Self::MentalAndBehavioural),
            b'G' => Some(Self::NervousSystem),
            b'H' => {
                if num <= 59 {
                    Some(Self::EyeAndAdnexa)
                } else {
                    Some(Self::EarAndMastoid)
                }
            }
            b'I' => Some(Self::CirculatorySystem),
            b'J' => Some(Self::RespiratorySystem),
            b'K' => Some(Self::DigestiveSystem),
            b'L' => Some(Self::SkinAndSubcutaneous),
            b'M' => Some(Self::MusculoskeletalAndConnective),
            b'N' => Some(Self::GenitourinarySystem),
            b'O' => Some(Self::PregnancyChildbirthPuerperium),
            b'P' => Some(Self::PerinatalPeriod),
            b'Q' => Some(Self::CongenitalMalformations),
            b'R' => Some(Self::SymptomsAndAbnormalFindings),
            b'S' | b'T' => Some(Self::InjuryPoisoningExternalCauses),
            b'V'..=b'Y' => Some(Self::ExternalCausesMorbidityMortality),
            b'Z' => Some(Self::HealthStatusFactors),
            b'U' => Some(Self::SpecialPurposes),
            _ => None,
        }
    }

    /// Retorna o numeral romano oficial do capítulo (ex: "IX").
    pub fn roman_numeral(&self) -> &'static str {
        match self {
            Self::InfectiousAndParasitic => "I",
            Self::Neoplasms => "II",
            Self::BloodAndImmune => "III",
            Self::EndocrineNutritionalMetabolic => "IV",
            Self::MentalAndBehavioural => "V",
            Self::NervousSystem => "VI",
            Self::EyeAndAdnexa => "VII",
            Self::EarAndMastoid => "VIII",
            Self::CirculatorySystem => "IX",
            Self::RespiratorySystem => "X",
            Self::DigestiveSystem => "XI",
            Self::SkinAndSubcutaneous => "XII",
            Self::MusculoskeletalAndConnective => "XIII",
            Self::GenitourinarySystem => "XIV",
            Self::PregnancyChildbirthPuerperium => "XV",
            Self::PerinatalPeriod => "XVI",
            Self::CongenitalMalformations => "XVII",
            Self::SymptomsAndAbnormalFindings => "XVIII",
            Self::InjuryPoisoningExternalCauses => "XIX",
            Self::ExternalCausesMorbidityMortality => "XX",
            Self::HealthStatusFactors => "XXI",
            Self::SpecialPurposes => "XXII",
        }
    }

    /// Retorna o título em português do capítulo segundo o DATASUS / OMS.
    pub fn title_pt(&self) -> &'static str {
        match self {
            Self::InfectiousAndParasitic => "Algumas doenças infecciosas e parasitárias",
            Self::Neoplasms => "Neoplasias (tumores)",
            Self::BloodAndImmune => "Doenças do sangue e dos órgãos hematopoéticos",
            Self::EndocrineNutritionalMetabolic => "Doenças endócrinas, nutricionais e metabólicas",
            Self::MentalAndBehavioural => "Transtornos mentais e comportamentais",
            Self::NervousSystem => "Doenças do sistema nervoso",
            Self::EyeAndAdnexa => "Doenças do olho e anexos",
            Self::EarAndMastoid => "Doenças do ouvido e da apófise mastóide",
            Self::CirculatorySystem => "Doenças do aparelho circulatório",
            Self::RespiratorySystem => "Doenças do aparelho respiratório",
            Self::DigestiveSystem => "Doenças do aparelho digestivo",
            Self::SkinAndSubcutaneous => "Doenças da pele e do tecido subcutâneo",
            Self::MusculoskeletalAndConnective => {
                "Doenças do sistema osteomuscular e tecido conjuntivo"
            }
            Self::GenitourinarySystem => "Doenças do aparelho geniturinário",
            Self::PregnancyChildbirthPuerperium => "Gravidez, parto e puerpério",
            Self::PerinatalPeriod => "Algumas afecções originadas no período perinatal",
            Self::CongenitalMalformations => {
                "Malformações congênitas, deformidades e anomalias cromossômicas"
            }
            Self::SymptomsAndAbnormalFindings => {
                "Sintomas, sinais e achados anormais de exames clínicos e laboratoriais"
            }
            Self::InjuryPoisoningExternalCauses => {
                "Lesões, envenenamento e consequências de causas externas"
            }
            Self::ExternalCausesMorbidityMortality => "Causas externas de morbidade e mortalidade",
            Self::HealthStatusFactors => {
                "Fatores que influenciam o estado de saúde e o contato com serviços de saúde"
            }
            Self::SpecialPurposes => "Códigos para propósitos especiais",
        }
    }
}

/// Estrutura de zero-alocação para validação e navegação de códigos CID-10.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Icd10Code<'a> {
    raw: &'a str,
    chapter: Icd10Chapter,
}

impl<'a> Icd10Code<'a> {
    /// Analisa e valida uma referência de string para código CID-10 sem alocação no heap.
    pub fn parse(raw: &'a str) -> Option<Self> {
        let chapter = Icd10Chapter::from_code(raw)?;
        Some(Self { raw, chapter })
    }

    /// Retorna o código bruto fornecido.
    #[inline]
    pub fn as_str(&self) -> &'a str {
        self.raw
    }

    /// Retorna o capítulo canônico da OMS correspondente.
    #[inline]
    pub fn chapter(&self) -> Icd10Chapter {
        self.chapter
    }

    /// Retorna a categoria de 3 caracteres (ex: "I10").
    #[inline]
    pub fn category(&self) -> &'a str {
        let trimmed = self.raw.trim();
        trimmed.get(..3).unwrap_or(trimmed)
    }

    /// Classifica o código segundo os grupos CSAP (Condições Sensíveis à Atenção Primária).
    #[inline]
    pub fn csap_group(&self) -> Option<CsapGroup> {
        classify_cid10(self.raw)
    }

    /// Sinaliza combinações improváveis de código, sexo registrado e idade.
    ///
    /// O erro indica um registro **a revisar**, não um registro a descartar: o sexo anotado pode
    /// estar errado ou não refletir a anatomia da pessoa (ex.: homens trans), e a CID-10 admite
    /// causas perinatais (P00-P96) em óbitos tardios. As regras de idade (perinatal acima de 1
    /// ano, demência abaixo de 15) são critérios de plausibilidade do BRHealth, não da OMS.
    /// As de sexo vêm de [`icd10_restricted_sex`].
    pub fn validate_biological_consistency(
        &self,
        sex: BiologicalSex,
        age_years: u16,
    ) -> Result<(), PortError> {
        let cat = self.category();

        if let Some(expected) = icd10_restricted_sex(self.raw) {
            let conflict = match (expected, sex) {
                (BiologicalSex::Female, BiologicalSex::Male) => Some("masculino"),
                (BiologicalSex::Male, BiologicalSex::Female) => Some("feminino"),
                _ => None,
            };
            if let Some(recorded) = conflict {
                return Err(PortError::ValidationError(format!(
                    "Inconsistência biológica: CID '{}' atribuído a indivíduo do sexo {recorded}",
                    self.raw
                )));
            }
        }

        // 3. Causas perinatais em indivíduos > 1 ano
        if self.chapter == Icd10Chapter::PerinatalPeriod && age_years > 1 {
            return Err(PortError::ValidationError(format!(
                "Inconsistência biológica: Causa perinatal CID '{}' atribuída a indivíduo de {age_years} anos",
                self.raw
            )));
        }

        // 4. Causas tipicamente senis em crianças < 15 anos
        if matches!(cat, "G30" | "F00" | "F01" | "F03") && age_years < 15 {
            return Err(PortError::ValidationError(format!(
                "Inconsistência biológica: Causa neurodegenerativa senil CID '{}' atribuída a criança de {age_years} anos",
                self.raw
            )));
        }

        Ok(())
    }
}

/// Categorias da CID-10 que só ocorrem em um sexo, em todas as subcategorias.
const FEMALE_CATEGORIES: &[&str] = &[
    "A34", "C51", "C52", "C53", "C54", "C55", "C56", "C57", "C58", "D25", "D26", "D27", "D28",
    "D39", "E28", "N70", "N71", "N72", "N73", "N74", "N75", "N76", "N77", "N80", "N81", "N82",
    "N83", "N84", "N85", "N86", "N87", "N88", "N89", "N90", "N91", "N92", "N93", "N94", "N95",
    "N96", "N97", "N98", "Q50", "Q51", "Q52", "Q97", "R87", "Z32", "Z33", "Z34", "Z35", "Z36",
    "Z39",
];
const MALE_CATEGORIES: &[&str] = &[
    "C60", "C61", "C62", "C63", "D29", "D40", "E29", "N40", "N41", "N42", "N43", "N44", "N45",
    "N46", "N47", "N48", "N49", "N50", "N51", "Q53", "Q54", "Q55", "Q98", "R86",
];
/// Subcategorias restritas dentro de categorias que ocorrem nos dois sexos.
const FEMALE_SUBCATEGORIES: &[&str] = &[
    "B373", "C796", "D060", "D061", "D067", "D069", "D070", "D071", "D072", "D073", "E894", "F525",
    "F530", "F531", "F538", "F539", "I863", "L292", "M800", "M801", "M810", "M811", "M830", "N992",
    "N993", "P546", "Q960", "Q961", "Q962", "Q964", "Q968", "Q969", "S314", "S374", "S375", "S376",
    "T192", "T193", "T833", "Z014", "Z124", "Z875", "Z975",
];
const MALE_SUBCATEGORIES: &[&str] = &[
    "B260", "D074", "D075", "D076", "D176", "E895", "F524", "I861", "L291", "P835", "S312", "S313",
    "Z125",
];

/// Devolve o sexo ao qual a CID-10 restringe o código, ou `None` se ele vale para os dois.
///
/// Segue as listas 7.8.1 (feminino) e 7.8.2 (masculino) da CID-10, Volume 2, edição de 2019:
/// <https://icd.who.int/browse10/Content/statichtml/ICD10Volume2_en_2019.pdf>.
///
/// A OMS descreve as listas como códigos "limitados a, **ou mais prováveis em**" um sexo. Por
/// isso ficam de fora os que não dependem da anatomia de quem recebe o código: F84.2, L70.5,
/// Y42.4, Y76, Z30.1, Z30.3, Z30.5, Z31.1, Z31.2, Z37, Z64.0, Z64.1 e Z91.7. Todo o capítulo XV
/// (O00-O99) é feminino.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::transforms::ontology::{BiologicalSex, icd10_restricted_sex};
///
/// assert_eq!(icd10_restricted_sex("N80.1"), Some(BiologicalSex::Female));
/// assert_eq!(icd10_restricted_sex("N48"), Some(BiologicalSex::Male));
/// assert_eq!(icd10_restricted_sex("C50.9"), None); // câncer de mama ocorre nos dois sexos
/// ```
#[must_use]
pub fn icd10_restricted_sex(code: &str) -> Option<BiologicalSex> {
    let cleaned: String = code
        .trim()
        .chars()
        .filter(|c| *c != '.')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let category = cleaned.get(..3)?;
    let subcategory = cleaned.get(..4).unwrap_or_default();

    if category.starts_with('O')
        || FEMALE_CATEGORIES.contains(&category)
        || FEMALE_SUBCATEGORIES.contains(&subcategory)
    {
        Some(BiologicalSex::Female)
    } else if MALE_CATEGORIES.contains(&category) || MALE_SUBCATEGORIES.contains(&subcategory) {
        Some(BiologicalSex::Male)
    } else {
        None
    }
}

/// Sexo biológico para verificação de consistência.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiologicalSex {
    /// Masculino
    Male,
    /// Feminino
    Female,
    /// Desconhecido ou Indeterminado
    Unknown,
}

impl BiologicalSex {
    /// Converte um caractere ou string de sexo para o enum tipado.
    #[must_use]
    pub fn from_str_lenient(s: &str) -> Self {
        match s.trim().to_uppercase().as_str() {
            "M" | "MALE" | "1" => Self::Male,
            "F" | "FEMALE" | "2" => Self::Female,
            _ => Self::Unknown,
        }
    }
}

/// Registro de inconsistência ontológica detectada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BiologicalInconsistency {
    /// Incompatibilidade biológica entre causa médica e sexo masculino.
    FemaleOnlyCauseAssignedToMale { icd: String },
    /// Incompatibilidade biológica entre causa médica e sexo feminino.
    MaleOnlyCauseAssignedToFemale { icd: String },
    /// Causa tipicamente neonatal ou perinatal registrada em idade avançada.
    PerinatalCauseInAdult { icd: String, age_years: u16 },
    /// Causa tipicamente degenerativa ou senil registrada em idade pediátrica.
    SenileCauseInChildhood { icd: String, age_years: u16 },
}

/// Motor de mapeamento e validação universal de ontologias médicas.
#[derive(Debug, Default, Clone)]
pub struct MedicalOntologyHarmonizer;

static ICD10_TO_ICD11_MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
static ICD10_TO_SNOMED_MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
static ICD9_TO_ICD10_MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
static ICD10_TO_ICD9_MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();

impl MedicalOntologyHarmonizer {
    /// Cria uma nova instância do harmonizador.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn get_icd11_map() -> &'static HashMap<&'static str, &'static str> {
        ICD10_TO_ICD11_MAP.get_or_init(|| {
            HashMap::from([
                // Doenças Cardiovasculares e Hipertensão
                ("I10", "BA00"),
                ("I11", "BA01"),
                ("I20", "BA40"),
                ("I21", "BA41"),
                ("I50", "BD1Z"),
                ("I64", "8B20"),
                // Doenças Metabólicas e Endócrinas
                ("E10", "5A10"),
                ("E11", "5A11"),
                ("E14", "5A14"),
                ("E40", "5B52"),
                ("E66", "5B81"),
                // Doenças Respiratórias
                ("J18", "CA40"),
                ("J44", "CA22"),
                ("J45", "CA23"),
                // Doenças Infecciosas
                ("A09", "1A40"),
                ("A15", "1B10"),
                ("A90", "1D2Z"),
                ("B20", "1C62"),
                // Neoplasias
                ("C34", "2C25"),
                ("C50", "2C6Z"),
                ("C53", "2C77"),
                ("C61", "2C82"),
                // Causas Perinatais
                ("P07", "KA21"),
                ("P22", "KB23"),
                // Causas Maternas
                ("O00", "JA01"),
                ("O14", "JA24"),
                ("O72", "JA43"),
            ])
        })
    }

    fn get_snomed_map() -> &'static HashMap<&'static str, &'static str> {
        ICD10_TO_SNOMED_MAP.get_or_init(|| {
            HashMap::from([
                ("I10", "59621000"),  // Essential hypertension
                ("I21", "57054005"),  // Acute myocardial infarction
                ("I50", "84114007"),  // Heart failure
                ("I64", "230690007"), // Stroke
                ("E11", "44054006"),  // Type 2 diabetes mellitus
                ("J45", "195967001"), // Asthma
                ("J18", "233604007"), // Pneumonia
                ("C50", "254837009"), // Malignant neoplasm of breast
                ("C61", "399068003"), // Malignant neoplasm of prostate
            ])
        })
    }

    fn get_icd9_to_icd10_map() -> &'static HashMap<&'static str, &'static str> {
        ICD9_TO_ICD10_MAP.get_or_init(|| {
            HashMap::from([
                // Infecciosas
                ("009", "A09"), // Diarreia infecciosa
                ("010", "A15"), // Infecção tuberculosa primária
                ("011", "A15"), // Tuberculose pulmonar
                ("036", "A39"), // Infecção meningocócica
                ("042", "B20"), // Doença pelo HIV
                ("061", "A90"), // Dengue
                // Neoplasias
                ("150", "C15"), // Esôfago
                ("151", "C16"), // Estômago
                ("153", "C18"), // Cólon
                ("162", "C34"), // Brônquios e pulmão
                ("174", "C50"), // Mama feminina
                ("180", "C53"), // Colo do útero
                ("185", "C61"), // Próstata
                ("204", "C91"), // Leucemia linfoide
                // Endócrinas
                ("250", "E14"), // Diabetes mellitus
                ("260", "E40"), // Kwashiorkor
                // Cardiovasculares
                ("401", "I10"), // Hipertensão essencial
                ("410", "I21"), // Infarto agudo do miocárdio
                ("413", "I20"), // Angina pectoris
                ("428", "I50"), // Insuficiência cardíaca
                ("436", "I64"), // AVC / Doença cerebrovascular aguda
                ("440", "I70"), // Aterosclerose
                // Respiratórias
                ("486", "J18"), // Pneumonia
                ("491", "J42"), // Bronquite crônica
                ("496", "J44"), // Obstrução crônica das vias respiratórias
                ("493", "J45"), // Asma
                // Digestivas
                ("531", "K25"), // Úlcera gástrica
                ("540", "K35"), // Apendicite aguda
                // Causas Externas
                ("E819", "V89"), // Acidente com veículo a motor, sem especificação
            ])
        })
    }

    fn get_icd10_to_icd9_map() -> &'static HashMap<&'static str, &'static str> {
        ICD10_TO_ICD9_MAP.get_or_init(|| {
            HashMap::from([
                ("A09", "009"),
                ("A15", "011"),
                ("A39", "036"),
                ("B20", "042"),
                ("A90", "061"),
                ("C15", "150"),
                ("C16", "151"),
                ("C18", "153"),
                ("C34", "162"),
                ("C50", "174"),
                ("C53", "180"),
                ("C61", "185"),
                ("C91", "204"),
                ("E10", "250"),
                ("E11", "250"),
                ("E14", "250"),
                ("E40", "260"),
                ("I10", "401"),
                ("I20", "413"),
                ("I21", "410"),
                ("I50", "428"),
                ("I64", "436"),
                ("I70", "440"),
                ("J18", "486"),
                ("J42", "491"),
                ("J44", "496"),
                ("J45", "493"),
                ("K25", "531"),
                ("K35", "540"),
                ("K70", "571"),
                ("V89", "E819"),
                ("X60", "E950"),
                ("X85", "E962"),
                ("X95", "E965"),
            ])
        })
    }

    /// Mapeia uma categoria da CID-10 para o código-tronco da CID-11.
    ///
    /// Devolve a parte antes do ponto do mapa oficial da OMS (versão 2026-01, arquivo
    /// `10To11MapToOneCategory`): <https://icdcdn.who.int/static/releasefiles/2026-01/mapping.zip>.
    /// Cobre só as categorias listadas aqui; as demais devolvem `None`. O mapa vale para
    /// tabulação estatística e não substitui a recodificação do caso.
    ///
    /// Aceita códigos com ou sem ponto (ex.: `"I10"`, `"I10.0"`).
    #[must_use]
    pub fn map_icd10_to_icd11(&self, icd10: &str) -> Option<String> {
        let cleaned = icd10.trim().to_uppercase();
        let prefix = cleaned.get(..3).unwrap_or(&cleaned);

        Self::get_icd11_map().get(prefix).map(|&v| v.to_string())
    }

    /// Mapeia um código da CID-10 para o identificador de conceito SNOMED-CT (SCTID).
    ///
    /// Os nove conceitos foram conferidos na edição internacional de 2026-07-01: estão ativos e
    /// seu nome completo equivale ao título da categoria. O uso do SNOMED CT depende de licença.
    #[must_use]
    pub fn map_icd10_to_snomed(&self, icd10: &str) -> Option<String> {
        let cleaned = icd10.trim().to_uppercase();
        let prefix = cleaned.get(..3).unwrap_or(&cleaned);

        Self::get_snomed_map().get(prefix).map(|&v| v.to_string())
    }

    /// Mapeia uma categoria da CID-9 para a categoria da CID-10 de mesmo significado.
    ///
    /// Tabela resumida, conferida com os títulos da CID-9 do SIM e com os *General Equivalence
    /// Mappings* de 2018 (CMS, EUA). Categoria que se divide em várias da CID-10 devolve `None`,
    /// para não escolher uma por conta própria. É o caso de 571 (K70 a K76), E810 (V05 a V82),
    /// E950 (X60 a X69), E960 (Y04 e Y05) e E965 (X93 a X96).
    ///
    /// Não basta para séries históricas que cruzem a mudança de revisão: falta a razão de
    /// comparabilidade entre as duas. Aceita códigos numéricos ou com prefixo `E`.
    #[must_use]
    pub fn map_icd9_to_icd10(&self, icd9: &str) -> Option<String> {
        let cleaned = icd9.trim().to_uppercase();
        let width = if cleaned.starts_with('E') { 4 } else { 3 };
        let prefix = cleaned.get(..width).unwrap_or(&cleaned);

        Self::get_icd9_to_icd10_map()
            .get(prefix)
            .map(|&v| v.to_string())
    }

    /// Mapeia uma categoria da CID-10 para a categoria da CID-9 que a continha (mesmas fontes e
    /// ressalvas de [`Self::map_icd9_to_icd10`]).
    #[must_use]
    pub fn map_icd10_to_icd9(&self, icd10: &str) -> Option<String> {
        let cleaned = icd10.trim().to_uppercase();
        let prefix = cleaned.get(..3).unwrap_or(&cleaned);

        Self::get_icd10_to_icd9_map()
            .get(prefix)
            .map(|&v| v.to_string())
    }

    /// Valida a consistência biológica de um evento médico segundo idade e sexo.
    ///
    /// Retorna `Ok(())` se os parâmetros forem compatíveis ou `Err(PortError::DomainValidation)`
    /// com a violação fisiológica encontrada.
    pub fn validate_biological_consistency(
        &self,
        icd10: &str,
        sex: BiologicalSex,
        age_years: u16,
    ) -> Result<(), PortError> {
        if let Some(parsed) = Icd10Code::parse(icd10) {
            parsed.validate_biological_consistency(sex, age_years)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_icd10_to_icd11_cross_mapping() {
        let harmonizer = MedicalOntologyHarmonizer::new();

        assert_eq!(
            harmonizer.map_icd10_to_icd11("I10"),
            Some("BA00".to_string())
        );
        assert_eq!(
            harmonizer.map_icd10_to_icd11("E11.9"),
            Some("5A11".to_string())
        );
        assert_eq!(
            harmonizer.map_icd10_to_icd11("J45"),
            Some("CA23".to_string())
        );
        assert_eq!(harmonizer.map_icd10_to_icd11("XYZ99"), None);
    }

    /// Mapa 10To11MapToOneCategory da OMS, versão 2026-01, sem a parte após o ponto.
    #[test]
    fn test_icd11_map_matches_who_2026_01() {
        let csv = include_str!("../../../tests/fixtures/referencia/cid10_cid11_oms_2026_01.csv");
        let official: HashMap<&str, &str> = csv
            .lines()
            .skip(1)
            .filter_map(|line| line.split_once(','))
            .collect();
        let ours = MedicalOntologyHarmonizer::get_icd11_map();
        assert_eq!(official.len() + 1, ours.len());
        // A CID-10 de 2019 trocou A90/A91 por A97, que a OMS leva a 1D2Z
        assert_eq!(ours.get("A90"), Some(&"1D2Z"));
        for (icd10, icd11) in ours.iter().filter(|(code, _)| **code != "A90") {
            assert_eq!(official.get(icd10), Some(icd11), "{icd10}");
        }
    }

    /// Listas 7.8.1 e 7.8.2 da CID-10, Volume 2 (OMS, 2019).
    #[test]
    fn test_sex_restriction_matches_who_annex() {
        const NOT_ANATOMICAL: &[&str] = &[
            "F84.2", "L70.5", "Y42.4", "Z30.1", "Z30.3", "Z30.5", "Z31.1", "Z31.2", "Z64.0",
            "Z64.1", "Z91.7",
        ];
        let csv = include_str!("../../../tests/fixtures/referencia/cid10_sexo_oms_2019.csv");
        let annex: HashMap<&str, &str> = csv
            .lines()
            .skip(1)
            .filter_map(|line| line.split_once(','))
            .collect();
        assert!(annex.len() > 800);
        for (code, sex) in &annex {
            let excluded =
                NOT_ANATOMICAL.contains(code) || code.starts_with("Y76") || code.starts_with("Z37");
            let expected = match (excluded, *sex) {
                (true, _) => None,
                (false, "F") => Some(BiologicalSex::Female),
                (false, _) => Some(BiologicalSex::Male),
            };
            assert_eq!(icd10_restricted_sex(code), expected, "{code}");
        }

        // Nada é restringido fora das categorias do anexo
        let categories: std::collections::HashSet<&str> =
            annex.keys().filter_map(|code| code.get(..3)).collect();
        for letter in 'A'..='Z' {
            for number in 0..100 {
                let category = format!("{letter}{number:02}");
                if letter != 'O' && !categories.contains(category.as_str()) {
                    for digit in 0..10 {
                        assert_eq!(icd10_restricted_sex(&format!("{category}{digit}")), None);
                    }
                }
            }
        }
    }

    #[test]
    fn test_accented_text_does_not_panic() {
        let harmonizer = MedicalOntologyHarmonizer::new();
        for raw in ["Iç0", "éé", "Eéé1", "çãõ"] {
            assert_eq!(harmonizer.map_icd10_to_icd11(raw), None);
            assert_eq!(harmonizer.map_icd10_to_snomed(raw), None);
            assert_eq!(harmonizer.map_icd9_to_icd10(raw), None);
            assert_eq!(harmonizer.map_icd10_to_icd9(raw), None);
            assert_eq!(icd10_restricted_sex(raw), None);
            let _ = harmonizer.validate_biological_consistency(raw, BiologicalSex::Male, 30);
        }
    }

    #[test]
    fn test_icd10_to_snomed() {
        let harmonizer = MedicalOntologyHarmonizer::new();

        assert_eq!(
            harmonizer.map_icd10_to_snomed("I21.0"),
            Some("57054005".to_string())
        );
        assert_eq!(
            harmonizer.map_icd10_to_snomed("E11"),
            Some("44054006".to_string())
        );
    }

    #[test]
    fn cid9_so_converte_quando_ha_uma_categoria_equivalente() {
        let harmonizer = MedicalOntologyHarmonizer::new();
        for (icd9, icd10) in [
            ("250", "E14"),
            ("491", "J42"),
            ("496", "J44"),
            ("E819", "V89"),
        ] {
            assert_eq!(harmonizer.map_icd9_to_icd10(icd9).as_deref(), Some(icd10));
        }
        for split in ["571", "E810", "E950", "E960", "E965"] {
            assert_eq!(harmonizer.map_icd9_to_icd10(split), None, "{split}");
        }
        for (icd10, icd9) in [
            ("X60", "E950"),
            ("X85", "E962"),
            ("K70", "571"),
            ("J44", "496"),
        ] {
            assert_eq!(harmonizer.map_icd10_to_icd9(icd10).as_deref(), Some(icd9));
        }
    }

    #[test]
    fn test_biological_consistency_sex_validation() {
        let harmonizer = MedicalOntologyHarmonizer::new();

        // Parto ou gravidez em homem -> Erro
        let res_preg = harmonizer.validate_biological_consistency("O80", BiologicalSex::Male, 25);
        assert!(res_preg.is_err());

        // Câncer de colo de útero em homem -> Erro
        let res_cervix =
            harmonizer.validate_biological_consistency("C53.9", BiologicalSex::Male, 40);
        assert!(res_cervix.is_err());

        // Câncer de próstata em mulher -> Erro
        let res_prostate =
            harmonizer.validate_biological_consistency("C61", BiologicalSex::Female, 65);
        assert!(res_prostate.is_err());

        // Parto em mulher -> OK
        let res_valid =
            harmonizer.validate_biological_consistency("O80", BiologicalSex::Female, 28);
        assert!(res_valid.is_ok());
    }

    #[test]
    fn test_biological_consistency_age_validation() {
        let harmonizer = MedicalOntologyHarmonizer::new();

        // Causa perinatal em adulto de 30 anos -> Erro
        let res_perinatal =
            harmonizer.validate_biological_consistency("P07.3", BiologicalSex::Male, 30);
        assert!(res_perinatal.is_err());

        // Causa perinatal em bebê de 0 anos -> OK
        let res_infant =
            harmonizer.validate_biological_consistency("P07.3", BiologicalSex::Male, 0);
        assert!(res_infant.is_ok());

        // Alzheimer em criança de 5 anos -> Erro
        let res_alz = harmonizer.validate_biological_consistency("G30.9", BiologicalSex::Female, 5);
        assert!(res_alz.is_err());

        // Alzheimer em idosa de 80 anos -> OK
        let res_senile =
            harmonizer.validate_biological_consistency("G30.9", BiologicalSex::Female, 80);
        assert!(res_senile.is_ok());
    }

    #[test]
    fn test_icd10_chapter_classification() {
        assert_eq!(
            Icd10Chapter::from_code("A09"),
            Some(Icd10Chapter::InfectiousAndParasitic)
        );
        assert_eq!(
            Icd10Chapter::from_code("C50.9"),
            Some(Icd10Chapter::Neoplasms)
        );
        assert_eq!(
            Icd10Chapter::from_code("D50"),
            Some(Icd10Chapter::BloodAndImmune)
        );
        assert_eq!(
            Icd10Chapter::from_code("E11"),
            Some(Icd10Chapter::EndocrineNutritionalMetabolic)
        );
        assert_eq!(
            Icd10Chapter::from_code("I10"),
            Some(Icd10Chapter::CirculatorySystem)
        );
        assert_eq!(
            Icd10Chapter::from_code("J45"),
            Some(Icd10Chapter::RespiratorySystem)
        );
        assert_eq!(
            Icd10Chapter::from_code("O80"),
            Some(Icd10Chapter::PregnancyChildbirthPuerperium)
        );
        assert_eq!(
            Icd10Chapter::from_code("P07"),
            Some(Icd10Chapter::PerinatalPeriod)
        );
        assert_eq!(
            Icd10Chapter::from_code("V89"),
            Some(Icd10Chapter::ExternalCausesMorbidityMortality)
        );
        assert_eq!(
            Icd10Chapter::from_code("U07.1"),
            Some(Icd10Chapter::SpecialPurposes)
        );
        assert_eq!(Icd10Chapter::from_code("123"), None);

        let ch = Icd10Chapter::CirculatorySystem;
        assert_eq!(ch.roman_numeral(), "IX");
        assert_eq!(ch.title_pt(), "Doenças do aparelho circulatório");
    }

    #[test]
    fn test_icd10_code_struct() {
        let code = Icd10Code::parse("J45.0").unwrap();
        assert_eq!(code.chapter(), Icd10Chapter::RespiratorySystem);
        assert_eq!(code.category(), "J45");
        assert_eq!(code.csap_group(), Some(CsapGroup::Asma));
    }
}
