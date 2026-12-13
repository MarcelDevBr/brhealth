// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Interoperabilidade HL7 FHIR R4 e Perfis Oficiais da RNDS (Brasil)
//!
//! Implementa estruturas tipadas em Rust puro (zero I/O, zero `tokio`) que validam identificadores
//! nacionais de saúde e serializam recursos canônicos **HL7 FHIR R4 JSON** em conformidade com os
//! perfis oficiais da **Rede Nacional de Dados em Saúde (RNDS / DATASUS)**:
//!
//! - [`FhirPatient`] (`BRIndividuo-1.0`): valida **CNS** (Módulo 11) e código municipal **IBGE**
//!   harmonizado para 7 dígitos (Luhn Módulo 10);
//! - [`FhirCondition`] (`BRDiagnosticoAvaliado`): valida **CID-10** no sistema oficial `BRCID10`
//!   e anexa automaticamente a extensão de classificação **CSAP** (Portaria MS/SAS nº 221/2008);
//! - [`FhirEncounter`] (`BRAtendimentoAssistencial`): modela internações SIH/AIH validando
//!   **CNES** (7 dígitos), município **IBGE** (7 dígitos) e intervalo de datas ISO-8601;
//! - [`FhirProcedure`] (`BRProcedimentoRealizado`): valida procedimentos **SIGTAP** (`BRTabelaSUS`)
//!   ou **TUSS** (`BRTerminologiaTUSS`).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::domain::analytics::csap::classify_cid10;
use crate::domain::ports::outbound::PortError;
use crate::domain::transforms::ibge::harmonize_ibge_code;
use crate::domain::transforms::ontology::Icd10Code;
use crate::domain::transforms::sigtap::parse_sigtap_code;
use crate::domain::transforms::supplementary::validate_tuss_code;
use crate::domain::transforms::validators::{CnsType, validate_cnes, validate_cns};

/// Perfil oficial RNDS para o recurso FHIR R4 `Patient` (`BRIndividuo`).
pub const RNDS_PATIENT_PROFILE: &str =
    "https://rnds-fhir.saude.gov.br/StructureDefinition/BRIndividuo-1.0";

/// Perfil oficial RNDS para o recurso FHIR R4 `Condition` (`BRDiagnosticoAvaliado`).
pub const RNDS_CONDITION_PROFILE: &str =
    "https://rnds-fhir.saude.gov.br/StructureDefinition/BRDiagnosticoAvaliado";

/// Perfil oficial RNDS para o recurso FHIR R4 `Encounter` (`BRAtendimentoAssistencial`).
pub const RNDS_ENCOUNTER_PROFILE: &str =
    "https://rnds-fhir.saude.gov.br/StructureDefinition/BRAtendimentoAssistencial";

/// Perfil oficial RNDS para o recurso FHIR R4 `Procedure` (`BRProcedimentoRealizado`).
pub const RNDS_PROCEDURE_PROFILE: &str =
    "https://rnds-fhir.saude.gov.br/StructureDefinition/BRProcedimentoRealizado";

/// NamingSystem oficial RNDS para o Cartão Nacional de Saúde (CNS).
pub const RNDS_CNS_SYSTEM: &str = "https://rnds-fhir.saude.gov.br/NamingSystem/cns";

/// NamingSystem oficial RNDS para o Cadastro Nacional de Estabelecimentos de Saúde (CNES).
pub const RNDS_CNES_SYSTEM: &str = "https://rnds-fhir.saude.gov.br/NamingSystem/cnes";

/// NamingSystem para número de Autorização de Internação Hospitalar (AIH / SIH-SUS).
pub const RNDS_AIH_SYSTEM: &str = "https://rnds-fhir.saude.gov.br/NamingSystem/aih";

/// CodeSystem oficial RNDS para Divisão Geográfica do Brasil (municípios IBGE).
pub const RNDS_IBGE_SYSTEM: &str =
    "http://www.saude.gov.br/fhir/r4/CodeSystem/BRDivisaoGeograficaBrasil";

/// CodeSystem oficial RNDS para CID-10.
pub const RNDS_CID10_SYSTEM: &str = "http://www.saude.gov.br/fhir/r4/CodeSystem/BRCID10";

/// CodeSystem oficial RNDS para a Tabela de Procedimentos do SUS (SIGTAP).
pub const RNDS_SIGTAP_SYSTEM: &str = "http://www.saude.gov.br/fhir/r4/CodeSystem/BRTabelaSUS";

/// CodeSystem oficial RNDS para a Terminologia Unificada da Saúde Suplementar (TUSS).
pub const RNDS_TUSS_SYSTEM: &str = "http://www.saude.gov.br/fhir/r4/CodeSystem/BRTerminologiaTUSS";

/// URL de extensão analítica BRHealth para sinalização CSAP (Portaria MS/SAS nº 221/2008).
pub const BRHEALTH_CSAP_EXTENSION_URL: &str =
    "https://brhealth.org/fhir/StructureDefinition/br-csap-classification";

/// Valida formato básico de data ISO-8601 (`YYYY-MM-DD`).
fn validate_iso_date(date: &str, field_name: &str) -> Result<String, PortError> {
    let trimmed = date.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes[0..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return Err(PortError::ValidationError(format!(
            "Campo de data FHIR '{field_name}' deve seguir o formato ISO-8601 YYYY-MM-DD, recebido: '{date}'"
        )));
    }

    let month: u8 = trimmed[5..7]
        .parse()
        .map_err(|_| PortError::ValidationError(format!("Mês inválido em '{date}'")))?;
    let day: u8 = trimmed[8..10]
        .parse()
        .map_err(|_| PortError::ValidationError(format!("Dia inválido em '{date}'")))?;

    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(PortError::ValidationError(format!(
            "Data calendárica inválida em '{field_name}': '{date}'"
        )));
    }

    Ok(trimmed.to_string())
}

/// Constrói objeto FHIR `Reference` por identificador lógico do CNS.
fn cns_subject_reference(cns: &str) -> Value {
    json!({
        "type": "Patient",
        "identifier": {
            "system": RNDS_CNS_SYSTEM,
            "value": cns
        }
    })
}

/// Recurso HL7 FHIR R4 `Patient` conforme perfil brasileiro **RNDS (`BRIndividuo-1.0`)**.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FhirPatient {
    /// Cartão Nacional de Saúde (15 dígitos validados via Módulo 11).
    pub cns: String,
    /// Classificação do CNS (definitivo ou provisório).
    pub cns_type: CnsType,
    /// Código municipal IBGE harmonizado para 7 dígitos canônicos.
    pub ibge_municipality: String,
    /// Gênero administrativo FHIR (`male`, `female`, `other`, `unknown`).
    pub gender: Option<String>,
    /// Data de nascimento em formato ISO-8601 (`YYYY-MM-DD`).
    pub birth_date: Option<String>,
}

impl FhirPatient {
    /// Cria e valida um recurso [`FhirPatient`] conforme regras RNDS (CNS + IBGE).
    ///
    /// # Erros
    ///
    /// Retorna [`PortError::ValidationError`] se o CNS, o código municipal IBGE, o gênero FHIR
    /// ou a data de nascimento forem inválidos.
    ///
    /// # Exemplos
    ///
    /// ```
    /// use brhealth_core::domain::transforms::fhir::FhirPatient;
    ///
    /// let patient = FhirPatient::new(
    ///     "100000000000007",
    ///     "355030",
    ///     Some("female"),
    ///     Some("1990-05-15"),
    /// ).unwrap();
    /// assert_eq!(patient.ibge_municipality, "3550308");
    /// let json = patient.to_fhir_json().unwrap();
    /// assert!(json.contains("BRIndividuo-1.0"));
    /// ```
    pub fn new(
        cns: &str,
        ibge_municipality: &str,
        gender: Option<&str>,
        birth_date: Option<&str>,
    ) -> Result<Self, PortError> {
        let cns_type = validate_cns(cns)?;
        let harmonized_ibge = harmonize_ibge_code(ibge_municipality)?;

        let validated_gender = match gender {
            Some(g) => {
                let norm = g.trim().to_ascii_lowercase();
                if !matches!(norm.as_str(), "male" | "female" | "other" | "unknown") {
                    return Err(PortError::ValidationError(format!(
                        "Gênero administrativo FHIR inválido: '{g}'. Esperado: male, female, other ou unknown."
                    )));
                }
                Some(norm)
            }
            None => None,
        };

        let validated_birth = match birth_date {
            Some(d) => Some(validate_iso_date(d, "birthDate")?),
            None => None,
        };

        Ok(Self {
            cns: cns.trim().to_string(),
            cns_type,
            ibge_municipality: harmonized_ibge,
            gender: validated_gender,
            birth_date: validated_birth,
        })
    }

    /// Serializa o paciente para JSON canônico **HL7 FHIR R4 / RNDS**.
    pub fn to_fhir_json(&self) -> Result<String, PortError> {
        let mut resource = json!({
            "resourceType": "Patient",
            "meta": {
                "profile": [RNDS_PATIENT_PROFILE]
            },
            "identifier": [
                {
                    "system": RNDS_CNS_SYSTEM,
                    "value": self.cns
                }
            ],
            "address": [
                {
                    "extension": [
                        {
                            "url": RNDS_IBGE_SYSTEM,
                            "valueCode": self.ibge_municipality
                        }
                    ]
                }
            ]
        });

        if let Some(obj) = resource.as_object_mut() {
            if let Some(ref gender) = self.gender {
                obj.insert("gender".to_string(), json!(gender));
            }
            if let Some(ref birth_date) = self.birth_date {
                obj.insert("birthDate".to_string(), json!(birth_date));
            }
        }

        serde_json::to_string_pretty(&resource).map_err(|e| {
            PortError::TransformationError(format!("Falha ao serializar FhirPatient: {e}"))
        })
    }
}

/// Recurso HL7 FHIR R4 `Condition` conforme perfil **RNDS (`BRDiagnosticoAvaliado`)**,
/// com validação CID-10 (`BRCID10`) e extensão automática de classificação **CSAP**.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FhirCondition {
    /// Código CID-10 normalizado em maiúsculas (ex: `"J45"`, `"I10"`).
    pub cid10_code: String,
    /// Indica se o diagnóstico pertence à Lista Brasileira de CSAP (Portaria MS/SAS nº 221/2008).
    pub is_csap: bool,
    /// Identificador numérico do grupo CSAP (1 a 19), quando aplicável.
    pub csap_group_id: Option<u8>,
    /// Nome oficial do grupo CSAP em português, quando aplicável.
    pub csap_group_name: Option<String>,
    /// CNS opcional do paciente vinculado.
    pub subject_cns: Option<String>,
    /// Data de registro diagnóstico em ISO-8601 (`YYYY-MM-DD`).
    pub recorded_date: Option<String>,
}

impl FhirCondition {
    /// Cria e valida um recurso [`FhirCondition`] com diagnóstico CID-10 e sinalização CSAP.
    ///
    /// # Erros
    ///
    /// Retorna [`PortError::ValidationError`] se o código CID-10, o CNS opcional ou a data forem
    /// inválidos.
    ///
    /// # Exemplos
    ///
    /// ```
    /// use brhealth_core::domain::transforms::fhir::FhirCondition;
    ///
    /// let cond = FhirCondition::new("J45", Some("100000000000007"), Some("2025-03-10")).unwrap();
    /// assert!(cond.is_csap);
    /// assert_eq!(cond.csap_group_id, Some(7));
    /// let json = cond.to_fhir_json().unwrap();
    /// assert!(json.contains("http://www.saude.gov.br/fhir/r4/CodeSystem/BRCID10"));
    /// ```
    pub fn new(
        cid10_code: &str,
        subject_cns: Option<&str>,
        recorded_date: Option<&str>,
    ) -> Result<Self, PortError> {
        let trimmed = cid10_code.trim();
        let parsed = Icd10Code::parse(trimmed).ok_or_else(|| {
            PortError::ValidationError(format!("Código CID-10 inválido: '{cid10_code}'"))
        })?;

        // Valida estrutura estrita pós-categoria (3 caracteres ou subcategoria com ponto/dígito)
        let bytes = trimmed.as_bytes();
        let tail_valid = match bytes.len() {
            3 => true,
            4 => bytes[3].is_ascii_alphanumeric(),
            5 => bytes[3] == b'.' && bytes[4].is_ascii_alphanumeric(),
            _ => false,
        };
        if !tail_valid {
            return Err(PortError::ValidationError(format!(
                "Estrutura de subcategoria CID-10 inválida: '{cid10_code}'"
            )));
        }

        let validated_cns = match subject_cns {
            Some(cns) => {
                validate_cns(cns)?;
                Some(cns.trim().to_string())
            }
            None => None,
        };

        let validated_date = match recorded_date {
            Some(d) => Some(validate_iso_date(d, "recordedDate")?),
            None => None,
        };

        let normalized_code = parsed.as_str().trim().to_ascii_uppercase();
        let csap_group = classify_cid10(&normalized_code);

        Ok(Self {
            cid10_code: normalized_code,
            is_csap: csap_group.is_some(),
            csap_group_id: csap_group.map(|g| g.id()),
            csap_group_name: csap_group.map(|g| g.name().to_string()),
            subject_cns: validated_cns,
            recorded_date: validated_date,
        })
    }

    /// Serializa a condição clínica para JSON canônico **HL7 FHIR R4 / RNDS** com extensão CSAP.
    pub fn to_fhir_json(&self) -> Result<String, PortError> {
        let mut csap_sub_extensions = vec![json!({
            "url": "isCsap",
            "valueBoolean": self.is_csap
        })];

        if let Some(group_id) = self.csap_group_id {
            csap_sub_extensions.push(json!({
                "url": "csapGroupId",
                "valueInteger": group_id
            }));
        }
        if let Some(ref group_name) = self.csap_group_name {
            csap_sub_extensions.push(json!({
                "url": "csapGroupName",
                "valueString": group_name
            }));
        }

        let mut resource = json!({
            "resourceType": "Condition",
            "meta": {
                "profile": [RNDS_CONDITION_PROFILE]
            },
            "extension": [
                {
                    "url": BRHEALTH_CSAP_EXTENSION_URL,
                    "extension": csap_sub_extensions
                }
            ],
            "clinicalStatus": {
                "coding": [
                    {
                        "system": "http://terminology.hl7.org/CodeSystem/condition-clinical",
                        "code": "active"
                    }
                ]
            },
            "code": {
                "coding": [
                    {
                        "system": RNDS_CID10_SYSTEM,
                        "code": self.cid10_code
                    }
                ]
            }
        });

        if let Some(obj) = resource.as_object_mut() {
            if let Some(ref cns) = self.subject_cns {
                obj.insert("subject".to_string(), cns_subject_reference(cns));
            }
            if let Some(ref recorded) = self.recorded_date {
                obj.insert("recordedDate".to_string(), json!(recorded));
            }
        }

        serde_json::to_string_pretty(&resource).map_err(|e| {
            PortError::TransformationError(format!("Falha ao serializar FhirCondition: {e}"))
        })
    }
}

/// Recurso HL7 FHIR R4 `Encounter` conforme perfil **RNDS (`BRAtendimentoAssistencial`)**
/// para internações hospitalares SIH/AIH.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FhirEncounter {
    /// Código CNES do estabelecimento de saúde (7 dígitos numéricos validados).
    pub cnes: String,
    /// Código municipal IBGE harmonizado para 7 dígitos canônicos.
    pub ibge_municipality: String,
    /// Data de admissão hospitalar em ISO-8601 (`YYYY-MM-DD`).
    pub period_start: String,
    /// Data opcional de alta hospitalar em ISO-8601 (`YYYY-MM-DD`).
    pub period_end: Option<String>,
    /// Número opcional da Autorização de Internação Hospitalar (AIH).
    pub aih_number: Option<String>,
    /// CNS opcional do paciente internado.
    pub subject_cns: Option<String>,
}

impl FhirEncounter {
    /// Cria e valida um recurso [`FhirEncounter`] (internação SIH/AIH) com validação CNES,
    /// IBGE e consistência cronológica de datas.
    ///
    /// # Erros
    ///
    /// Retorna [`PortError::ValidationError`] se o CNES, o IBGE, o CNS opcional ou as datas forem
    /// inválidos (incluindo `period_end < period_start`).
    ///
    /// # Exemplos
    ///
    /// ```
    /// use brhealth_core::domain::transforms::fhir::FhirEncounter;
    ///
    /// let enc = FhirEncounter::new(
    ///     "2077485",
    ///     "355030",
    ///     "2025-01-10",
    ///     Some("2025-01-14"),
    ///     Some("3525100001234"),
    ///     Some("100000000000007"),
    /// ).unwrap();
    /// assert_eq!(enc.ibge_municipality, "3550308");
    /// let json = enc.to_fhir_json().unwrap();
    /// assert!(json.contains("BRAtendimentoAssistencial"));
    /// ```
    pub fn new(
        cnes: &str,
        ibge_municipality: &str,
        period_start: &str,
        period_end: Option<&str>,
        aih_number: Option<&str>,
        subject_cns: Option<&str>,
    ) -> Result<Self, PortError> {
        validate_cnes(cnes)?;
        let harmonized_ibge = harmonize_ibge_code(ibge_municipality)?;
        let validated_start = validate_iso_date(period_start, "period.start")?;

        let validated_end = match period_end {
            Some(end) => {
                let end_str = validate_iso_date(end, "period.end")?;
                if end_str < validated_start {
                    return Err(PortError::ValidationError(format!(
                        "Data final de internação ('{end_str}') anterior à data de início ('{validated_start}')."
                    )));
                }
                Some(end_str)
            }
            None => None,
        };

        let validated_cns = match subject_cns {
            Some(cns) => {
                validate_cns(cns)?;
                Some(cns.trim().to_string())
            }
            None => None,
        };

        let cleaned_aih = aih_number
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        Ok(Self {
            cnes: cnes.trim().to_string(),
            ibge_municipality: harmonized_ibge,
            period_start: validated_start,
            period_end: validated_end,
            aih_number: cleaned_aih,
            subject_cns: validated_cns,
        })
    }

    /// Serializa o encontro assistencial para JSON canônico **HL7 FHIR R4 / RNDS**.
    pub fn to_fhir_json(&self) -> Result<String, PortError> {
        let status = if self.period_end.is_some() {
            "finished"
        } else {
            "in-progress"
        };

        let mut period = json!({
            "start": self.period_start
        });
        if let (Some(period_obj), Some(end)) = (period.as_object_mut(), &self.period_end) {
            period_obj.insert("end".to_string(), json!(end));
        }

        let mut resource = json!({
            "resourceType": "Encounter",
            "meta": {
                "profile": [RNDS_ENCOUNTER_PROFILE]
            },
            "status": status,
            "class": {
                "system": "http://terminology.hl7.org/CodeSystem/v3-ActCode",
                "code": "IMP",
                "display": "inpatient encounter"
            },
            "period": period,
            "serviceProvider": {
                "type": "Organization",
                "identifier": {
                    "system": RNDS_CNES_SYSTEM,
                    "value": self.cnes
                }
            },
            "extension": [
                {
                    "url": RNDS_IBGE_SYSTEM,
                    "valueCode": self.ibge_municipality
                }
            ]
        });

        if let Some(obj) = resource.as_object_mut() {
            if let Some(ref aih) = self.aih_number {
                obj.insert(
                    "identifier".to_string(),
                    json!([
                        {
                            "system": RNDS_AIH_SYSTEM,
                            "value": aih
                        }
                    ]),
                );
            }
            if let Some(ref cns) = self.subject_cns {
                obj.insert("subject".to_string(), cns_subject_reference(cns));
            }
        }

        serde_json::to_string_pretty(&resource).map_err(|e| {
            PortError::TransformationError(format!("Falha ao serializar FhirEncounter: {e}"))
        })
    }
}

/// Sistema terminológico de codificação para procedimentos clínicos em [`FhirProcedure`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProcedureCodingSystem {
    /// Tabela Unificada de Procedimentos do SUS (`SIGTAP` / `BRTabelaSUS`).
    Sigtap,
    /// Terminologia Unificada da Saúde Suplementar (`TUSS` / `BRTerminologiaTUSS`).
    Tuss,
}

impl ProcedureCodingSystem {
    /// Retorna a URI oficial do `CodeSystem` RNDS/FHIR correspondente.
    #[must_use]
    pub const fn system_uri(self) -> &'static str {
        match self {
            Self::Sigtap => RNDS_SIGTAP_SYSTEM,
            Self::Tuss => RNDS_TUSS_SYSTEM,
        }
    }
}

/// Recurso HL7 FHIR R4 `Procedure` conforme perfil **RNDS (`BRProcedimentoRealizado`)**
/// para procedimentos codificados em **SIGTAP** (SUS) ou **TUSS** (Saúde Suplementar).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FhirProcedure {
    /// Sistema de codificação utilizado (`Sigtap` ou `Tuss`).
    pub coding_system: ProcedureCodingSystem,
    /// Código canônico validado (10 dígitos para SIGTAP ou 8 dígitos para TUSS).
    pub code: String,
    /// CNS opcional do paciente submetido ao procedimento.
    pub subject_cns: Option<String>,
    /// Data de realização do procedimento em ISO-8601 (`YYYY-MM-DD`).
    pub performed_date: Option<String>,
}

impl FhirProcedure {
    /// Cria e valida um [`FhirProcedure`] utilizando código **SIGTAP** (`BRTabelaSUS`).
    ///
    /// # Erros
    ///
    /// Retorna [`PortError::ValidationError`] se o código SIGTAP, o CNS opcional ou a data forem
    /// inválidos.
    ///
    /// # Exemplos
    ///
    /// ```
    /// use brhealth_core::domain::transforms::fhir::FhirProcedure;
    ///
    /// let proc_sigtap = FhirProcedure::from_sigtap(
    ///     "04.07.04.010-1",
    ///     Some("100000000000007"),
    ///     Some("2025-02-20"),
    /// ).unwrap();
    /// assert_eq!(proc_sigtap.code, "0407040101");
    /// let json = proc_sigtap.to_fhir_json().unwrap();
    /// assert!(json.contains("BRTabelaSUS"));
    /// ```
    pub fn from_sigtap(
        sigtap_code: &str,
        subject_cns: Option<&str>,
        performed_date: Option<&str>,
    ) -> Result<Self, PortError> {
        let parsed = parse_sigtap_code(sigtap_code)?;
        let validated_cns = match subject_cns {
            Some(cns) => {
                validate_cns(cns)?;
                Some(cns.trim().to_string())
            }
            None => None,
        };
        let validated_date = match performed_date {
            Some(d) => Some(validate_iso_date(d, "performedDateTime")?),
            None => None,
        };

        Ok(Self {
            coding_system: ProcedureCodingSystem::Sigtap,
            code: parsed.to_string_unformatted(),
            subject_cns: validated_cns,
            performed_date: validated_date,
        })
    }

    /// Cria e valida um [`FhirProcedure`] utilizando código **TUSS** (`BRTerminologiaTUSS`).
    ///
    /// # Erros
    ///
    /// Retorna [`PortError::ValidationError`] se o código TUSS, o CNS opcional ou a data forem
    /// inválidos.
    ///
    /// # Exemplos
    ///
    /// ```
    /// use brhealth_core::domain::transforms::fhir::FhirProcedure;
    ///
    /// let proc_tuss = FhirProcedure::from_tuss("10101012", None, Some("2025-02-20")).unwrap();
    /// assert_eq!(proc_tuss.code, "10101012");
    /// let json = proc_tuss.to_fhir_json().unwrap();
    /// assert!(json.contains("BRTerminologiaTUSS"));
    /// ```
    pub fn from_tuss(
        tuss_code: &str,
        subject_cns: Option<&str>,
        performed_date: Option<&str>,
    ) -> Result<Self, PortError> {
        let parsed = validate_tuss_code(tuss_code)?;
        let validated_cns = match subject_cns {
            Some(cns) => {
                validate_cns(cns)?;
                Some(cns.trim().to_string())
            }
            None => None,
        };
        let validated_date = match performed_date {
            Some(d) => Some(validate_iso_date(d, "performedDateTime")?),
            None => None,
        };

        Ok(Self {
            coding_system: ProcedureCodingSystem::Tuss,
            code: parsed.code,
            subject_cns: validated_cns,
            performed_date: validated_date,
        })
    }

    /// Serializa o procedimento clínico para JSON canônico **HL7 FHIR R4 / RNDS**.
    pub fn to_fhir_json(&self) -> Result<String, PortError> {
        let mut resource = json!({
            "resourceType": "Procedure",
            "meta": {
                "profile": [RNDS_PROCEDURE_PROFILE]
            },
            "status": "completed",
            "code": {
                "coding": [
                    {
                        "system": self.coding_system.system_uri(),
                        "code": self.code
                    }
                ]
            }
        });

        if let Some(obj) = resource.as_object_mut() {
            if let Some(ref cns) = self.subject_cns {
                obj.insert("subject".to_string(), cns_subject_reference(cns));
            }
            if let Some(ref performed) = self.performed_date {
                obj.insert("performedDateTime".to_string(), json!(performed));
            }
        }

        serde_json::to_string_pretty(&resource).map_err(|e| {
            PortError::TransformationError(format!("Falha ao serializar FhirProcedure: {e}"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_CNS_DEF: &str = "100000000000007";
    const VALID_CNS_PROV: &str = "700000000000005";
    const INVALID_CNS: &str = "100000000000008";

    #[test]
    fn test_fhir_patient_valid_and_json_structure() {
        let patient =
            FhirPatient::new(VALID_CNS_DEF, "355030", Some("female"), Some("1988-11-23")).unwrap();

        assert_eq!(patient.cns, VALID_CNS_DEF);
        assert_eq!(patient.cns_type, CnsType::Definitive);
        assert_eq!(patient.ibge_municipality, "3550308");

        let json_str = patient.to_fhir_json().unwrap();
        let val: Value = serde_json::from_str(&json_str).unwrap();

        assert_eq!(val["resourceType"], "Patient");
        assert_eq!(val["meta"]["profile"][0], RNDS_PATIENT_PROFILE);
        assert_eq!(val["identifier"][0]["system"], RNDS_CNS_SYSTEM);
        assert_eq!(val["identifier"][0]["value"], VALID_CNS_DEF);
        assert_eq!(val["gender"], "female");
        assert_eq!(val["birthDate"], "1988-11-23");
        assert_eq!(val["address"][0]["extension"][0]["url"], RNDS_IBGE_SYSTEM);
        assert_eq!(val["address"][0]["extension"][0]["valueCode"], "3550308");
    }

    #[test]
    fn test_fhir_patient_rejects_invalid_inputs() {
        assert!(FhirPatient::new(INVALID_CNS, "355030", None, None).is_err());
        assert!(FhirPatient::new(VALID_CNS_DEF, "3550309", None, None).is_err());
        assert!(FhirPatient::new(VALID_CNS_DEF, "355030", Some("invalid"), None).is_err());
        assert!(FhirPatient::new(VALID_CNS_DEF, "355030", None, Some("1990/01/01")).is_err());
        assert!(FhirPatient::new(VALID_CNS_DEF, "355030", None, Some("1990-13-01")).is_err());
    }

    #[test]
    fn test_fhir_condition_csap_positive_and_negative() {
        // J45 (Asma) = CSAP Grupo 7
        let csap_cond =
            FhirCondition::new("j45", Some(VALID_CNS_PROV), Some("2025-04-01")).unwrap();
        assert_eq!(csap_cond.cid10_code, "J45");
        assert!(csap_cond.is_csap);
        assert_eq!(csap_cond.csap_group_id, Some(7));

        let json_str = csap_cond.to_fhir_json().unwrap();
        let val: Value = serde_json::from_str(&json_str).unwrap();

        assert_eq!(val["resourceType"], "Condition");
        assert_eq!(val["meta"]["profile"][0], RNDS_CONDITION_PROFILE);
        assert_eq!(val["code"]["coding"][0]["system"], RNDS_CID10_SYSTEM);
        assert_eq!(val["code"]["coding"][0]["code"], "J45");
        assert_eq!(val["extension"][0]["url"], BRHEALTH_CSAP_EXTENSION_URL);
        assert_eq!(val["extension"][0]["extension"][0]["url"], "isCsap");
        assert_eq!(val["extension"][0]["extension"][0]["valueBoolean"], true);
        assert_eq!(val["extension"][0]["extension"][1]["url"], "csapGroupId");
        assert_eq!(val["extension"][0]["extension"][1]["valueInteger"], 7);
        assert_eq!(val["subject"]["identifier"]["value"], VALID_CNS_PROV);

        // C50 (Neoplasia de mama) = Não-CSAP
        let non_csap = FhirCondition::new("C50.9", None, None).unwrap();
        assert!(!non_csap.is_csap);
        assert_eq!(non_csap.csap_group_id, None);
        let non_csap_val: Value = serde_json::from_str(&non_csap.to_fhir_json().unwrap()).unwrap();
        assert_eq!(
            non_csap_val["extension"][0]["extension"][0]["valueBoolean"],
            false
        );
    }

    #[test]
    fn test_fhir_condition_rejects_invalid_cid10_and_cns() {
        assert!(FhirCondition::new("999", None, None).is_err());
        assert!(FhirCondition::new("A1", None, None).is_err());
        assert!(FhirCondition::new("J45..1", None, None).is_err());
        assert!(FhirCondition::new("J45", Some(INVALID_CNS), None).is_err());
    }

    #[test]
    fn test_fhir_encounter_valid_and_rejections() {
        let enc = FhirEncounter::new(
            "2077485",
            "310620",
            "2025-05-01",
            Some("2025-05-06"),
            Some("3125100009999"),
            Some(VALID_CNS_DEF),
        )
        .unwrap();

        assert_eq!(enc.ibge_municipality, "3106200");
        let val: Value = serde_json::from_str(&enc.to_fhir_json().unwrap()).unwrap();

        assert_eq!(val["resourceType"], "Encounter");
        assert_eq!(val["meta"]["profile"][0], RNDS_ENCOUNTER_PROFILE);
        assert_eq!(val["status"], "finished");
        assert_eq!(val["period"]["start"], "2025-05-01");
        assert_eq!(val["period"]["end"], "2025-05-06");
        assert_eq!(
            val["serviceProvider"]["identifier"]["system"],
            RNDS_CNES_SYSTEM
        );
        assert_eq!(val["serviceProvider"]["identifier"]["value"], "2077485");
        assert_eq!(val["identifier"][0]["system"], RNDS_AIH_SYSTEM);
        assert_eq!(val["extension"][0]["url"], RNDS_IBGE_SYSTEM);
        assert_eq!(val["extension"][0]["valueCode"], "3106200");

        // In-progress when period_end is None
        let open_enc =
            FhirEncounter::new("2077485", "3550308", "2025-05-01", None, None, None).unwrap();
        let open_val: Value = serde_json::from_str(&open_enc.to_fhir_json().unwrap()).unwrap();
        assert_eq!(open_val["status"], "in-progress");

        // Rejections: invalid CNES, invalid IBGE, end < start, invalid CNS
        assert!(FhirEncounter::new("0000000", "3550308", "2025-05-01", None, None, None).is_err());
        assert!(FhirEncounter::new("123", "3550308", "2025-05-01", None, None, None).is_err());
        assert!(FhirEncounter::new("2077485", "3550309", "2025-05-01", None, None, None).is_err());
        assert!(
            FhirEncounter::new(
                "2077485",
                "3550308",
                "2025-05-10",
                Some("2025-05-01"),
                None,
                None
            )
            .is_err()
        );
        assert!(
            FhirEncounter::new(
                "2077485",
                "3550308",
                "2025-05-01",
                None,
                None,
                Some(INVALID_CNS)
            )
            .is_err()
        );
    }

    #[test]
    fn test_fhir_procedure_sigtap_and_tuss() {
        let sigtap_proc =
            FhirProcedure::from_sigtap("04.07.04.010-1", Some(VALID_CNS_DEF), Some("2025-06-12"))
                .unwrap();
        let sigtap_val: Value = serde_json::from_str(&sigtap_proc.to_fhir_json().unwrap()).unwrap();
        assert_eq!(sigtap_val["resourceType"], "Procedure");
        assert_eq!(sigtap_val["meta"]["profile"][0], RNDS_PROCEDURE_PROFILE);
        assert_eq!(
            sigtap_val["code"]["coding"][0]["system"],
            RNDS_SIGTAP_SYSTEM
        );
        assert_eq!(sigtap_val["code"]["coding"][0]["code"], "0407040101");
        assert_eq!(sigtap_val["performedDateTime"], "2025-06-12");

        let tuss_proc = FhirProcedure::from_tuss("4.03.04.36-1", None, None).unwrap();
        let tuss_val: Value = serde_json::from_str(&tuss_proc.to_fhir_json().unwrap()).unwrap();
        assert_eq!(tuss_val["code"]["coding"][0]["system"], RNDS_TUSS_SYSTEM);
        assert_eq!(tuss_val["code"]["coding"][0]["code"], "40304361");

        // Rejections
        assert!(FhirProcedure::from_sigtap("12345", None, None).is_err());
        assert!(FhirProcedure::from_tuss("00000000", None, None).is_err());
        assert!(FhirProcedure::from_tuss("10101012", Some(INVALID_CNS), None).is_err());
        assert!(FhirProcedure::from_sigtap("0407040101", None, Some("bad-date")).is_err());
    }
}
