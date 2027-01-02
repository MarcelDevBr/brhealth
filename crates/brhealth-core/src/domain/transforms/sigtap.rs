// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Harmonizador e Validador da Tabela de Procedimentos do SUS (SIGTAP).
//!
//! Implementa validação estrutural do código de 10 dígitos do Sistema de Gerenciamento
//! da Tabela de Procedimentos, Medicamentos e OPM do SUS (SIGTAP) e rotinas para
//! identificação de **Eventos Sentinela** e **Procedimentos de Alta Complexidade**
//! (notadamente amputações de membros inferiores, hemodiálise e cirurgias evitáveis).
//!
//! # Estrutura do Código SIGTAP (10 Dígitos)
//! O código do procedimento segue a divisão hierárquica oficial do Ministério da Saúde:
//!
//! $$\text{SIGTAP} = \underbrace{d_1 d_2}_{\text{Grupo}} \cdot \underbrace{d_3 d_4}_{\text{Subgrupo}} \cdot \underbrace{d_5 d_6}_{\text{Forma Org.}} \cdot \underbrace{d_7 d_8 d_9}_{\text{Sequencial}} - \underbrace{d_{10}}_{\text{DV}}$$
//!
//! - **Grupo (01 a 08)**:
//!   - `01`: Ações de promoção e prevenção em saúde
//!   - `02`: Procedimentos com finalidade diagnóstica
//!   - `03`: Procedimentos clínicos
//!   - `04`: Procedimentos cirúrgicos
//!   - `05`: Transplantes de órgãos, tecidos e células
//!   - `06`: Medicamentos
//!   - `07`: Órteses, próteses e materiais especiais (OPM)
//!   - `08`: Ações complementares da atenção à saúde

use serde::{Deserialize, Serialize};

use crate::domain::ports::outbound::PortError;

/// Amputações de membro inferior fora da oncologia, conforme a SIGTAP de 12/2024.
///
/// `0408060042` é "amputação / desarticulação de dedo": a tabela não distingue mão de pé.
pub const LOWER_LIMB_AMPUTATION_PROCEDURES: [&str; 5] = [
    "0408040106", // Desarticulação coxofemoral
    "0408040114", // Desarticulação interílio-abdominal
    "0408050012", // Amputação / desarticulação de membros inferiores
    "0408050020", // Amputação / desarticulação de pé e tarso
    "0408060042", // Amputação / desarticulação de dedo
];

/// Hemodiálise e diálise peritoneal, conforme a SIGTAP de 12/2024.
pub const DIALYSIS_PROCEDURES: [&str; 10] = [
    "0305010018", // Diálise peritoneal intermitente (1 sessão por semana)
    "0305010026", // Diálise peritoneal intermitente (máximo 2 sessões por semana)
    "0305010034", // Diálise peritoneal para pacientes renais agudos
    "0305010042", // Hemodiálise contínua
    "0305010093", // Hemodiálise (máximo 1 sessão por semana)
    "0305010107", // Hemodiálise (máximo 3 sessões por semana)
    "0305010115", // Hemodiálise, sorologia positiva (máximo 3 sessões por semana)
    "0305010123", // Hemodiálise, sorologia positiva (excepcionalidade)
    "0305010131", // Hemodiálise para pacientes renais agudos
    "0305010204", // Hemodiálise pediátrica
];

/// Representação estruturada e tipada de um código SIGTAP do SUS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SigtapCode {
    /// Grupo temático (2 dígitos: 01 a 08).
    pub group: u8,
    /// Subgrupo temático (2 dígitos).
    pub subgroup: u8,
    /// Forma de organização assistencial (2 dígitos).
    pub form_of_organization: u8,
    /// Número sequencial específico (3 dígitos).
    pub sequential: u16,
    /// Dígito Verificador Módulo 10 (1 dígito).
    pub dv: u8,
}

impl SigtapCode {
    /// Formata o código SIGTAP na representação canônica sem separadores (10 dígitos).
    #[must_use]
    pub fn to_string_unformatted(&self) -> String {
        format!(
            "{:02}{:02}{:02}{:03}{}",
            self.group, self.subgroup, self.form_of_organization, self.sequential, self.dv
        )
    }

    /// Formata o código SIGTAP no padrão visual do DATASUS (`04.08.05.001-2`).
    #[must_use]
    pub fn to_string_formatted(&self) -> String {
        format!(
            "{:02}.{:02}.{:02}.{:03}-{}",
            self.group, self.subgroup, self.form_of_organization, self.sequential, self.dv
        )
    }
}

/// Analisa e valida a estrutura de um código SIGTAP de 10 dígitos.
///
/// Aceita códigos com pontuação (`04.08.05.001-2`) ou apenas dígitos (`0408050012`).
pub fn parse_sigtap_code(raw: &str) -> Result<SigtapCode, PortError> {
    let mut buf = [0u8; 10];
    let mut len = 0;
    for b in raw.bytes() {
        if b.is_ascii_digit() {
            if len >= 10 {
                return Err(PortError::ValidationError(format!(
                    "Código SIGTAP '{raw}' inválido: mais de 10 dígitos encontrados"
                )));
            }
            buf[len] = b;
            len += 1;
        }
    }

    if len != 10 {
        return Err(PortError::ValidationError(format!(
            "Código SIGTAP '{raw}' inválido: esperado 10 dígitos, encontrado {len}"
        )));
    }

    let digits = std::str::from_utf8(&buf)
        .map_err(|_| PortError::ValidationError("Bytes inválidos no código SIGTAP".into()))?;

    let group = digits[0..2]
        .parse::<u8>()
        .map_err(|_| PortError::ValidationError("Falha ao analisar grupo SIGTAP".into()))?;

    let subgroup = digits[2..4]
        .parse::<u8>()
        .map_err(|_| PortError::ValidationError("Falha ao analisar subgrupo SIGTAP".into()))?;

    let form_of_organization = digits[4..6].parse::<u8>().map_err(|_| {
        PortError::ValidationError("Falha ao analisar forma de organização SIGTAP".into())
    })?;

    let sequential = digits[6..9]
        .parse::<u16>()
        .map_err(|_| PortError::ValidationError("Falha ao analisar sequencial SIGTAP".into()))?;

    let dv = digits[9..10]
        .parse::<u8>()
        .map_err(|_| PortError::ValidationError("Falha ao analisar DV SIGTAP".into()))?;

    Ok(SigtapCode {
        group,
        subgroup,
        form_of_organization,
        sequential,
        dv,
    })
}

/// Identifica amputação de membro inferior fora da oncologia
/// ([`LOWER_LIMB_AMPUTATION_PROCEDURES`]), complicação evitável do diabetes e da doença arterial.
#[must_use]
pub fn is_amputation_procedure(code: &str) -> bool {
    matches_procedure(code, &LOWER_LIMB_AMPUTATION_PROCEDURES)
}

/// Identifica sessão de hemodiálise ou de diálise peritoneal ([`DIALYSIS_PROCEDURES`]).
///
/// Não inclui hemofiltração, ultrafiltração, treinamento nem acompanhamento domiciliar.
#[must_use]
pub fn is_dialysis_procedure(code: &str) -> bool {
    matches_procedure(code, &DIALYSIS_PROCEDURES)
}

fn matches_procedure(code: &str, list: &[&str]) -> bool {
    let digits: String = code.chars().filter(char::is_ascii_digit).collect();
    list.contains(&digits.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_sigtap_valid() {
        let sigtap = parse_sigtap_code("04.08.05.001-2").unwrap();
        assert_eq!(sigtap.group, 4);
        assert_eq!(sigtap.subgroup, 8);
        assert_eq!(sigtap.form_of_organization, 5);
        assert_eq!(sigtap.sequential, 1);
        assert_eq!(sigtap.dv, 2);
        assert_eq!(sigtap.to_string_unformatted(), "0408050012");
    }

    #[test]
    fn test_amputation_identification() {
        assert!(is_amputation_procedure("0408050012"));
        assert!(is_amputation_procedure("04.08.06.004-2"));
        assert!(!is_amputation_procedure("0407040102")); // Hernioplastia inguinal
        assert!(!is_amputation_procedure("0416090010")); // Em oncologia
        assert!(!is_amputation_procedure("0305010107")); // Hemodiálise
    }

    #[test]
    fn test_dialysis_identification() {
        assert!(is_dialysis_procedure("0305010107"));
        assert!(is_dialysis_procedure("03.05.01.011-5"));
        assert!(!is_dialysis_procedure("0408050012"));
    }
}
