// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Validadores de Identificadores Brasileiros de Saúde (Zero-Allocation)
//!
//! Implementa validadores determinísticos e livres de alocação no caminho feliz para os
//! principais identificadores administrativos e profissionais do Sistema Único de Saúde (SUS):
//!
//! - **CNS** (*Cartão Nacional de Saúde*, 15 dígitos, algoritmo oficial Módulo 11 do DATASUS);
//! - **CNES** (*Cadastro Nacional de Estabelecimentos de Saúde*, 7 dígitos numéricos);
//! - **CBO** (*Classificação Brasileira de Ocupações*, 6 dígitos + extração da família ocupacional);
//! - **CRM** (*Conselho Regional de Medicina*) e **COREN** (*Conselho Regional de Enfermagem*).
//!
//! # Formulação Matemática — Validação Oficial do CNS (Módulo 11)
//!
//! Seja $D = [d_1, d_2, \dots, d_{15}] \in \{0, \dots, 9\}^{15}$ a sequência de 15 dígitos do CNS:
//!
//! ## 1. CNS Definitivo ($d_1 \in \{1, 2\}$)
//! Calcula-se a soma ponderada dos 11 primeiros dígitos com pesos decrescentes de $15$ a $5$:
//!
//! $$S = \sum_{i=1}^{11} d_i \cdot (16 - i)$$
//!
//! Seja $R = S \pmod{11}$ e $\text{DV} = 11 - R$:
//! - Se $\text{DV} = 11$, define-se $\text{DV} = 0$ e o sufixo esperado é $[0, 0, 0, 0]$.
//! - Se $\text{DV} = 10$, recalcula-se $S' = S + 2$, $\text{DV}' = 11 - (S' \pmod{11})$, e o sufixo
//!   esperado nos dígitos $d_{12..15}$ é $[0, 0, 1, \text{DV}']$.
//! - Caso contrário ($\text{DV} \in \{0, \dots, 9\}$), o sufixo esperado é $[0, 0, 0, \text{DV}]$.
//!
//! ## 2. CNS Provisório ($d_1 \in \{7, 8, 9\}$)
//! Calcula-se a soma ponderada de todos os 15 dígitos com pesos decrescentes de $15$ a $1$:
//!
//! $$S = \sum_{i=1}^{15} d_i \cdot (16 - i) \equiv 0 \pmod{11}$$

use serde::{Deserialize, Serialize};

use crate::domain::ports::outbound::PortError;

/// Lista canônica das 27 Unidades da Federação (UF) do Brasil.
pub const VALID_BRAZILIAN_UFS: [&str; 27] = [
    "AC", "AL", "AM", "AP", "BA", "CE", "DF", "ES", "GO", "MA", "MG", "MS", "MT", "PA", "PB", "PE",
    "PI", "PR", "RJ", "RN", "RO", "RR", "RS", "SC", "SE", "SP", "TO",
];

/// Tipo de Cartão Nacional de Saúde (CNS) conforme prefixo oficial do Ministério da Saúde.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CnsType {
    /// CNS definitivo (iniciado pelos dígitos `1` ou `2`).
    Definitive,
    /// CNS provisório (iniciado pelos dígitos `7`, `8` ou `9`).
    Provisional,
}

/// Verifica se uma sigla de 2 letras corresponde a uma Unidade da Federação brasileira válida.
///
/// Executa com zero alocações na heap e insensibilidade a maiúsculas/minúsculas.
#[must_use]
pub fn is_valid_uf(uf: &str) -> bool {
    let bytes = uf.trim().as_bytes();
    if bytes.len() != 2 || !bytes[0].is_ascii_alphabetic() || !bytes[1].is_ascii_alphabetic() {
        return false;
    }
    let upper = [bytes[0].to_ascii_uppercase(), bytes[1].to_ascii_uppercase()];
    VALID_BRAZILIAN_UFS
        .iter()
        .any(|candidate| candidate.as_bytes() == upper)
}

/// Valida um código de **Cartão Nacional de Saúde (CNS)** de 15 dígitos pelo algoritmo oficial
/// Módulo 11 do DATASUS (definitivo `1`/`2` e provisório `7`/`8`/`9`), com zero alocações no
/// caminho válido.
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se o comprimento for diferente de 15 dígitos, contiver
/// caracteres não numéricos, possuir prefixo inválido ou falhar na verificação Módulo 11.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::transforms::validators::{CnsType, validate_cns};
///
/// assert_eq!(validate_cns("100000000000007").unwrap(), CnsType::Definitive);
/// assert_eq!(validate_cns("200000000030018").unwrap(), CnsType::Definitive);
/// assert_eq!(validate_cns("700000000000005").unwrap(), CnsType::Provisional);
/// assert!(validate_cns("100000000000008").is_err());
/// ```
pub fn validate_cns(code: &str) -> Result<CnsType, PortError> {
    let trimmed = code.trim();
    let bytes = trimmed.as_bytes();

    if bytes.len() != 15 {
        return Err(PortError::ValidationError(format!(
            "CNS deve conter exatamente 15 dígitos numéricos, recebido: '{code}'"
        )));
    }

    if !bytes.iter().all(u8::is_ascii_digit) {
        return Err(PortError::ValidationError(format!(
            "CNS contém caracteres não numéricos: '{code}'"
        )));
    }

    match bytes[0] {
        b'1' | b'2' => {
            let mut sum: u32 = 0;
            for (i, &b) in bytes[..11].iter().enumerate() {
                let digit = u32::from(b - b'0');
                sum += digit * (15 - i as u32);
            }

            let remainder = sum % 11;
            let mut dv = 11 - remainder;
            if dv == 11 {
                dv = 0;
            }

            let expected_suffix: [u8; 4] = if dv == 10 {
                let sum_adj = sum + 2;
                let dv_adj = 11 - (sum_adj % 11);
                [b'0', b'0', b'1', b'0' + (dv_adj as u8)]
            } else {
                [b'0', b'0', b'0', b'0' + (dv as u8)]
            };

            if bytes[11..15] == expected_suffix {
                Ok(CnsType::Definitive)
            } else {
                Err(PortError::ValidationError(format!(
                    "Dígito verificador inválido para CNS definitivo: '{code}'"
                )))
            }
        }
        b'7' | b'8' | b'9' => {
            let mut sum: u32 = 0;
            for (i, &b) in bytes.iter().enumerate() {
                let digit = u32::from(b - b'0');
                sum += digit * (15 - i as u32);
            }

            if sum.is_multiple_of(11) {
                Ok(CnsType::Provisional)
            } else {
                Err(PortError::ValidationError(format!(
                    "Dígito verificador inválido para CNS provisório: '{code}'"
                )))
            }
        }
        _ => Err(PortError::ValidationError(format!(
            "Prefixo de CNS inválido (esperado 1, 2, 7, 8 ou 9): '{code}'"
        ))),
    }
}

/// Valida um código de **CNES** (*Cadastro Nacional de Estabelecimentos de Saúde*) de 7 dígitos,
/// com zero alocações no caminho válido.
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se o código não tiver exatamente 7 dígitos numéricos
/// ou for composto exclusivamente por zeros (`"0000000"`).
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::transforms::validators::validate_cnes;
///
/// assert!(validate_cnes("2077485").is_ok());
/// assert!(validate_cnes("0000000").is_err());
/// assert!(validate_cnes("123456").is_err());
/// ```
pub fn validate_cnes(code: &str) -> Result<(), PortError> {
    let trimmed = code.trim();
    let bytes = trimmed.as_bytes();

    if bytes.len() != 7 || !bytes.iter().all(u8::is_ascii_digit) {
        return Err(PortError::ValidationError(format!(
            "CNES deve conter exatamente 7 dígitos numéricos, recebido: '{code}'"
        )));
    }

    if bytes.iter().all(|&b| b == b'0') {
        return Err(PortError::ValidationError(
            "CNES não pode ser composto exclusivamente por zeros.".to_string(),
        ));
    }

    Ok(())
}

/// Valida um código **CBO** (*Classificação Brasileira de Ocupações*) de 6 dígitos numéricos,
/// com zero alocações no caminho válido.
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se o código não tiver exatamente 6 dígitos numéricos
/// ou for composto exclusivamente por zeros (`"000000"`).
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::transforms::validators::{extract_cbo_family, validate_cbo};
///
/// // 225125 = Médico clínico (Família 2251)
/// assert!(validate_cbo("225125").is_ok());
/// assert_eq!(extract_cbo_family("225125").unwrap(), "2251");
/// ```
pub fn validate_cbo(code: &str) -> Result<(), PortError> {
    let trimmed = code.trim();
    let bytes = trimmed.as_bytes();

    if bytes.len() != 6 || !bytes.iter().all(u8::is_ascii_digit) {
        return Err(PortError::ValidationError(format!(
            "CBO deve conter exatamente 6 dígitos numéricos, recebido: '{code}'"
        )));
    }

    if bytes.iter().all(|&b| b == b'0') {
        return Err(PortError::ValidationError(
            "CBO não pode ser composto exclusivamente por zeros.".to_string(),
        ));
    }

    Ok(())
}

/// Extrai a **família ocupacional CBO** (primeiros 4 dígitos) como fatia zero-copy após validação.
///
/// # Erros
///
/// Propaga [`PortError::ValidationError`] caso o código CBO seja inválido.
pub fn extract_cbo_family(code: &str) -> Result<&str, PortError> {
    validate_cbo(code)?;
    let trimmed = code.trim();
    Ok(&trimmed[..4])
}

/// Extrai o **Grande Grupo CBO** (1º dígito, `0..=9`) após validação.
///
/// # Erros
///
/// Propaga [`PortError::ValidationError`] caso o código CBO seja inválido.
pub fn extract_cbo_large_group(code: &str) -> Result<u8, PortError> {
    validate_cbo(code)?;
    let trimmed = code.trim();
    Ok(trimmed.as_bytes()[0] - b'0')
}

/// Verifica se um token corresponde a uma categoria profissional reconhecida pelo COFEN/COREN.
fn is_coren_category(token: &str) -> bool {
    token.eq_ignore_ascii_case("ENF")
        || token.eq_ignore_ascii_case("TE")
        || token.eq_ignore_ascii_case("AE")
        || token.eq_ignore_ascii_case("OBST")
        || token.eq_ignore_ascii_case("PAR")
        || token.eq_ignore_ascii_case("AT")
}

/// Parser interno compartilhado para registros de conselhos profissionais regionais (CRM/COREN).
fn parse_council_registration(
    code: &str,
    council_prefix: &str,
    allow_coren_category: bool,
) -> Result<(String, String), PortError> {
    let mut tokens = [""; 4];
    let mut len = 0usize;

    for part in code
        .split(|c: char| c.is_ascii_whitespace() || matches!(c, '-' | '/' | '.' | ':'))
        .filter(|s| !s.is_empty())
    {
        if len >= tokens.len() {
            return Err(PortError::ValidationError(format!(
                "Formato inválido para registro {council_prefix}: '{code}'"
            )));
        }
        tokens[len] = part;
        len += 1;
    }

    let mut slice = &tokens[..len];

    if let Some(&first) = slice.first() {
        if first.eq_ignore_ascii_case(council_prefix) {
            slice = &slice[1..];
        }
    }

    if allow_coren_category {
        if let Some(&last) = slice.last() {
            if slice.len() > 2 && is_coren_category(last) {
                slice = &slice[..slice.len() - 1];
            }
        }
    }

    if slice.len() != 2 {
        return Err(PortError::ValidationError(format!(
            "Registro {council_prefix} deve conter número de inscrição e UF válida, recebido: '{code}'"
        )));
    }

    let (num_token, uf_token) = if is_valid_uf(slice[1]) {
        (slice[0], slice[1])
    } else if is_valid_uf(slice[0]) {
        (slice[1], slice[0])
    } else {
        return Err(PortError::ValidationError(format!(
            "UF brasileira inválida no registro {council_prefix}: '{code}'"
        )));
    };

    let num_bytes = num_token.as_bytes();
    if num_bytes.is_empty()
        || num_bytes.len() > 10
        || !num_bytes.iter().all(u8::is_ascii_digit)
        || num_bytes.iter().all(|&b| b == b'0')
    {
        return Err(PortError::ValidationError(format!(
            "Número de inscrição inválido no registro {council_prefix}: '{code}'"
        )));
    }

    Ok((num_token.to_string(), uf_token.to_ascii_uppercase()))
}

/// Valida e normaliza um registro de **CRM** (*Conselho Regional de Medicina*).
///
/// Aceita formatos como `"123456-SP"`, `"123456/RJ"`, `"CRM-SP 123456"` e `"CRM/MG 54321"`,
/// retornando `(numero_inscricao, uf_maiuscula)`.
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se a UF não for válida no Brasil ou se o número de
/// inscrição não for numérico (1 a 10 dígitos, não nulo).
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::transforms::validators::validate_crm;
///
/// assert_eq!(validate_crm("123456-SP").unwrap(), ("123456".to_string(), "SP".to_string()));
/// assert_eq!(validate_crm("CRM/RJ 98765").unwrap(), ("98765".to_string(), "RJ".to_string()));
/// assert!(validate_crm("123456-XX").is_err());
/// ```
pub fn validate_crm(code: &str) -> Result<(String, String), PortError> {
    parse_council_registration(code, "CRM", false)
}

/// Valida e normaliza um registro de **COREN** (*Conselho Regional de Enfermagem*).
///
/// Aceita formatos como `"123456-SP"`, `"COREN-BA 654321"` e `"COREN-SP-123456-ENF"`
/// (ignorando o sufixo opcional de categoria profissional `ENF`, `TE`, `AE`, `OBST`, `PAR`, `AT`),
/// retornando `(numero_inscricao, uf_maiuscula)`.
///
/// # Erros
///
/// Retorna [`PortError::ValidationError`] se a UF não for válida no Brasil ou se o número de
/// inscrição for inválido.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::transforms::validators::validate_coren;
///
/// assert_eq!(
///     validate_coren("COREN-SP 456789-ENF").unwrap(),
///     ("456789".to_string(), "SP".to_string())
/// );
/// assert!(validate_coren("COREN-ZZ 12345").is_err());
/// ```
pub fn validate_coren(code: &str) -> Result<(String, String), PortError> {
    parse_council_registration(code, "COREN", true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Gera um CNS definitivo válido a partir de um prefixo ('1' ou '2') e 10 dígitos base.
    fn build_valid_definitive_cns(first_digit: u8, rest_10: [u8; 10]) -> String {
        let mut digits = [0u8; 11];
        digits[0] = first_digit;
        digits[1..].copy_from_slice(&rest_10);

        let mut sum: u32 = 0;
        for (i, &d) in digits.iter().enumerate() {
            sum += u32::from(d) * (15 - i as u32);
        }

        let mut dv = 11 - (sum % 11);
        if dv == 11 {
            dv = 0;
        }

        let suffix = if dv == 10 {
            let dv_adj = 11 - ((sum + 2) % 11);
            format!("001{dv_adj}")
        } else {
            format!("000{dv}")
        };

        let mut out = String::with_capacity(15);
        for d in digits {
            out.push((b'0' + d) as char);
        }
        out.push_str(&suffix);
        out
    }

    #[test]
    fn test_validate_cns_definitive_and_provisional() {
        // Definitivos (DV normal, DV=10->001x, DV=11->0000)
        assert_eq!(
            validate_cns("100000000000007").unwrap(),
            CnsType::Definitive
        );
        assert_eq!(
            validate_cns("200000000030018").unwrap(),
            CnsType::Definitive
        );
        assert_eq!(
            validate_cns("100000001000000").unwrap(),
            CnsType::Definitive
        );

        // Provisórios (prefixos 7, 8, 9)
        assert_eq!(
            validate_cns("700000000000005").unwrap(),
            CnsType::Provisional
        );
        assert_eq!(
            validate_cns("800000000000001").unwrap(),
            CnsType::Provisional
        );
        assert_eq!(
            validate_cns("900000000000008").unwrap(),
            CnsType::Provisional
        );
    }

    #[test]
    fn test_validate_cns_invalid_cases() {
        assert!(validate_cns("100000000000008").is_err()); // DV errado
        assert!(validate_cns("700000000000004").is_err()); // Módulo 11 != 0
        assert!(validate_cns("300000000000000").is_err()); // Prefixo inválido
        assert!(validate_cns("12345").is_err()); // Comprimento curto
        assert!(validate_cns("10000000000000A").is_err()); // Não numérico
    }

    #[test]
    fn test_validate_cnes_and_cbo() {
        assert!(validate_cnes("2077485").is_ok());
        assert!(validate_cnes(" 2077485 ").is_ok());
        assert!(validate_cnes("0000000").is_err());
        assert!(validate_cnes("207748").is_err());
        assert!(validate_cnes("207748A").is_err());

        assert!(validate_cbo("225125").is_ok());
        assert_eq!(extract_cbo_family("225125").unwrap(), "2251");
        assert_eq!(extract_cbo_large_group("225125").unwrap(), 2);
        assert!(validate_cbo("000000").is_err());
        assert!(validate_cbo("22512").is_err());
        assert!(extract_cbo_family("22512A").is_err());
    }

    #[test]
    fn test_validate_crm_and_coren() {
        assert_eq!(
            validate_crm("123456-SP").unwrap(),
            ("123456".to_string(), "SP".to_string())
        );
        assert_eq!(
            validate_crm("CRM/mg 54321").unwrap(),
            ("54321".to_string(), "MG".to_string())
        );
        assert_eq!(
            validate_crm("CRM-DF-9988").unwrap(),
            ("9988".to_string(), "DF".to_string())
        );
        assert!(validate_crm("00000-SP").is_err());
        assert!(validate_crm("12345-XX").is_err());
        assert!(validate_crm("CRM-SP").is_err());

        assert_eq!(
            validate_coren("654321/BA").unwrap(),
            ("654321".to_string(), "BA".to_string())
        );
        assert_eq!(
            validate_coren("COREN-SP-123456-ENF").unwrap(),
            ("123456".to_string(), "SP".to_string())
        );
        assert_eq!(
            validate_coren("COREN/RS 77889 TE").unwrap(),
            ("77889".to_string(), "RS".to_string())
        );
        assert!(validate_coren("COREN-ZZ 12345").is_err());
    }

    proptest! {
        #[test]
        fn prop_generated_definitive_cns_is_valid_and_single_digit_flip_fails(
            first in prop::sample::select(vec![1u8, 2u8]),
            rest in prop::array::uniform10(0u8..=9u8),
        ) {
            let valid = build_valid_definitive_cns(first, rest);
            prop_assert_eq!(validate_cns(&valid).unwrap(), CnsType::Definitive);

            // Alterar o último dígito deve sempre invalidar o CNS
            let mut corrupted = valid.into_bytes();
            let last = corrupted[14] - b'0';
            corrupted[14] = b'0' + ((last + 1) % 10);
            let corrupted_str = String::from_utf8(corrupted).unwrap();
            prop_assert!(validate_cns(&corrupted_str).is_err());
        }

        #[test]
        fn prop_provisional_cns_mod11_invariant(
            first in prop::sample::select(vec![7u8, 8u8, 9u8]),
            middle in prop::array::uniform13(0u8..=9u8),
        ) {
            let mut sum: u32 = u32::from(first) * 15;
            let mut s = String::with_capacity(15);
            s.push((b'0' + first) as char);
            for (i, &d) in middle.iter().enumerate() {
                sum += u32::from(d) * (14 - i as u32);
                s.push((b'0' + d) as char);
            }
            let rem = sum % 11;
            let last_digit = if rem == 0 { 0 } else { 11 - rem };
            if last_digit <= 9 {
                s.push((b'0' + (last_digit as u8)) as char);
                prop_assert_eq!(validate_cns(&s).unwrap(), CnsType::Provisional);
            }
        }

        #[test]
        fn prop_valid_cbo_extracts_4_digit_family(code in 1u32..=999_999u32) {
            let formatted = format!("{code:06}");
            prop_assert!(validate_cbo(&formatted).is_ok());
            let family = extract_cbo_family(&formatted).unwrap();
            prop_assert_eq!(family.len(), 4);
            prop_assert_eq!(family, &formatted[..4]);
        }
    }
}
