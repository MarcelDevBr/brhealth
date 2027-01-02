// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Harmonizador Territorial do IBGE
//!
//! Este módulo implementa a validação matemática e a harmonização dos códigos de municípios
//! brasileiros segundo a especificação técnica oficial do IBGE.
//!
//! ## Formulação Matemática (Módulo 10 - Variante de Luhn)
//!
//! Dado o vetor de dígitos do código municipal de 6 dígitos:
//! $$D = [d_1, d_2, d_3, d_4, d_5, d_6] \in \{0, \dots, 9\}^6$$
//!
//! E o vetor de pesos oficiais alternados:
//! $$W = [1, 2, 1, 2, 1, 2]$$
//!
//! Para cada posição $i \in \{1, \dots, 6\}$:
//! $$p_i = d_i \times w_i$$
//! $$s_i = \lfloor p_i / 10 \rfloor + (p_i \pmod{10})$$
//!
//! A soma ponderada total é dada por:
//! $$S = \sum_{i=1}^{6} s_i$$
//!
//! O resto $R$ da divisão euclidiana por 10:
//! $$R = S \pmod{10}$$
//!
//! O Dígito Verificador (DV) é definido por:
//! $$\text{DV} = (10 - R) \pmod{10}$$
//! *(onde $\text{DV} = 0$ caso $R = 0$)*.

use super::super::ports::outbound::PortError;

/// Municípios cujo dígito verificador oficial não segue a regra do módulo 10.
///
/// Conferido com os 5.571 municípios de
/// <https://servicodados.ibge.gov.br/api/v1/localidades/municipios> em 2027-01-01.
const IBGE_DV_EXCEPTIONS: [(&str, u8); 9] = [
    ("220191", 9), // Bom Princípio do Piauí
    ("220198", 8), // Brejo do Piauí
    ("220225", 1), // Canavieira
    ("261153", 3), // Quixaba
    ("311783", 6), // Cônego Marinho
    ("315213", 1), // Ponto Chique
    ("430587", 1), // Coronel Barros
    ("520393", 9), // Buriti de Goiás
    ("520396", 2), // Buritinópolis
];

/// Siglas e códigos IBGE das 27 Unidades da Federação.
pub const UF_IBGE_CODES: [(&str, &str); 27] = [
    ("RO", "11"),
    ("AC", "12"),
    ("AM", "13"),
    ("RR", "14"),
    ("PA", "15"),
    ("AP", "16"),
    ("TO", "17"),
    ("MA", "21"),
    ("PI", "22"),
    ("CE", "23"),
    ("RN", "24"),
    ("PB", "25"),
    ("PE", "26"),
    ("AL", "27"),
    ("SE", "28"),
    ("BA", "29"),
    ("MG", "31"),
    ("ES", "32"),
    ("RJ", "33"),
    ("SP", "35"),
    ("PR", "41"),
    ("SC", "42"),
    ("RS", "43"),
    ("MS", "50"),
    ("MT", "51"),
    ("GO", "52"),
    ("DF", "53"),
];

/// Pesos oficiais alternados para o cálculo do Dígito Verificador do IBGE (Módulo 10)
const IBGE_WEIGHTS: [u32; 6] = [1, 2, 1, 2, 1, 2];

/// Calcula o 7º dígito verificador para um código de município do IBGE de 6 dígitos.
///
/// # Exemplos
///
/// ```rust
/// use brhealth_core::calculate_ibge_dv;
///
/// // São Paulo / SP: 355030 -> DV 8
/// let dv_sp = calculate_ibge_dv("355030").unwrap();
/// assert_eq!(dv_sp, 8);
///
/// // Belo Horizonte / MG: 310620 -> DV 0
/// let dv_bh = calculate_ibge_dv("310620").unwrap();
/// assert_eq!(dv_bh, 0);
/// ```
///
/// # Erros
///
/// Retorna `PortError::ValidationError` se a string não contiver exatamente 6 dígitos numéricos.
pub fn calculate_ibge_dv(code_6_digits: &str) -> Result<u8, PortError> {
    let trimmed = code_6_digits.trim();
    if trimmed.len() != 6 || !trimmed.is_ascii() {
        return Err(PortError::ValidationError(format!(
            "Código IBGE deve conter exatamente 6 dígitos para cálculo de DV, recebido: '{}'",
            code_6_digits
        )));
    }

    if let Some((_, dv)) = IBGE_DV_EXCEPTIONS.iter().find(|(c, _)| *c == trimmed) {
        return Ok(*dv);
    }

    // `UF0000` é "município ignorado" nas tabelas do DATASUS, que grava o 7º dígito como zero
    if trimmed.ends_with("0000") && resolve_uf(&trimmed[..2]).is_ok() {
        return Ok(0);
    }

    let bytes = trimmed.as_bytes();
    let mut sum: u32 = 0;
    for (i, &b) in bytes.iter().enumerate() {
        if !b.is_ascii_digit() {
            return Err(PortError::ValidationError(format!(
                "Caractere inválido no código IBGE: '{}'",
                b as char
            )));
        }
        let digit = (b - b'0') as u32;
        let product = digit * IBGE_WEIGHTS[i];
        let term = (product / 10) + (product % 10);
        sum += term;
    }

    let remainder = sum % 10;
    let dv = if remainder == 0 {
        0
    } else {
        (10 - remainder) as u8
    };

    Ok(dv)
}

/// Harmoniza um código municipal (de 6 ou 7 dígitos) convertendo-o para a representação canônica de 7 dígitos.
///
/// Caso o código já possua 7 dígitos, seu dígito verificador é rigorosamente validado.
///
/// # Exemplos
///
/// ```rust
/// use brhealth_core::harmonize_ibge_code;
///
/// // Completa código de 6 dígitos adicionando o DV oficial
/// assert_eq!(harmonize_ibge_code("355030").unwrap(), "3550308");
///
/// // Valida e preserva código canônico de 7 dígitos
/// assert_eq!(harmonize_ibge_code("3550308").unwrap(), "3550308");
///
/// // Erro caso o DV existente seja inconsistente com a fórmula oficial
/// assert!(harmonize_ibge_code("3550309").is_err());
/// ```
/// Harmoniza um código municipal (de 6 ou 7 dígitos) em um buffer de pilha `[u8; 7]` com zero alocações na heap.
///
/// Ideal para processamento em lote e pipelines colunares de alta performance.
pub fn harmonize_ibge_code_to_buf(raw_code: &str) -> Result<[u8; 7], PortError> {
    let trimmed = raw_code.trim();
    if !trimmed.is_ascii() {
        return Err(PortError::ValidationError(format!(
            "Código IBGE deve ter só dígitos, recebido: '{trimmed}'"
        )));
    }
    let bytes = trimmed.as_bytes();
    match bytes.len() {
        7 => {
            let base_6 = &trimmed[0..6];
            let expected_dv = calculate_ibge_dv(base_6)?;
            let b7 = bytes[6];
            if !b7.is_ascii_digit() {
                return Err(PortError::ValidationError(
                    "7º dígito do código IBGE não é numérico".into(),
                ));
            }
            let current_dv = b7 - b'0';

            if current_dv != expected_dv {
                return Err(PortError::ValidationError(format!(
                    "Código IBGE '{}' possui DV inválido. Esperado: {}, encontrado: {}",
                    trimmed, expected_dv, current_dv
                )));
            }
            let mut out = [0u8; 7];
            out.copy_from_slice(bytes);
            Ok(out)
        }
        6 => {
            let dv = calculate_ibge_dv(trimmed)?;
            let mut out = [0u8; 7];
            out[0..6].copy_from_slice(bytes);
            out[6] = b'0' + dv;
            Ok(out)
        }
        other => Err(PortError::ValidationError(format!(
            "Código IBGE possui tamanho inválido ({}), esperado 6 ou 7 dígitos",
            other
        ))),
    }
}

pub fn harmonize_ibge_code(raw_code: &str) -> Result<String, PortError> {
    let buf = harmonize_ibge_code_to_buf(raw_code)?;
    // Os 7 bytes são garantidos como dígitos ASCII válidos (0..=9)
    Ok(std::str::from_utf8(&buf)
        .map_err(|e| PortError::ValidationError(e.to_string()))?
        .to_string())
}

/// Valida se um código municipal do IBGE é canônico e matematicamente consistente com o algoritmo Módulo 10 (Luhn).
///
/// ## Formulação Matemática
///
/// Dado o vetor de dígitos $D = [d_1, d_2, d_3, d_4, d_5, d_6, d_7] \in \{0, \dots, 9\}^7$:
/// 1. Os 6 primeiros dígitos $D_{1..6}$ são submetidos à ponderação por pesos alternados $W = [1, 2, 1, 2, 1, 2]$:
///    $$p_i = d_i \times w_i, \quad s_i = \lfloor p_i / 10 \rfloor + (p_i \pmod{10})$$
/// 2. Soma acumulada $S = \sum_{i=1}^6 s_i$ e resto da divisão euclidiana por 10:
///    $$R = S \pmod{10}$$
/// 3. O Dígito Verificador (DV) teórico é dado por:
///    $$\text{DV} = (10 - R) \pmod{10}$$
/// 4. O código de 7 dígitos é considerado válido se e somente se:
///    $$d_7 = \text{DV}$$
///
/// Caso o código fornecido possua 6 dígitos ($|D| = 6$), valida-se se todos os caracteres são dígitos
/// numéricos capazes de gerar um DV canônico.
/// Para códigos com tamanho divergente de 6 ou 7, com caracteres não-numéricos ou cujo DV divirja
/// do cálculo oficial, a função retorna deterministicamente `false`.
///
/// # Exemplos
///
/// ```rust
/// use brhealth_core::validate_ibge_code;
///
/// // São Paulo / SP: 3550308 (7 dígitos canônico)
/// assert!(validate_ibge_code("3550308"));
///
/// // Rio de Janeiro / RJ: 3304557 (7 dígitos canônico)
/// assert!(validate_ibge_code("3304557"));
///
/// // Belo Horizonte / MG: 3106200
/// assert!(validate_ibge_code("3106200"));
///
/// // Código com Dígito Verificador inconsistente (esperado 8 para São Paulo)
/// assert!(!validate_ibge_code("3550309"));
///
/// // Códigos inválidos por tamanho ou caracteres não-dígitos
/// assert!(!validate_ibge_code("35503A8"));
/// assert!(!validate_ibge_code("12345"));
/// ```
pub fn validate_ibge_code(raw_code: &str) -> bool {
    let trimmed = raw_code.trim();
    match trimmed.len() {
        7 => {
            if !trimmed.bytes().all(|b| b.is_ascii_digit()) {
                return false;
            }
            match calculate_ibge_dv(&trimmed[..6]) {
                Ok(expected_dv) => {
                    let actual_dv = trimmed.as_bytes()[6] - b'0';
                    actual_dv == expected_dv
                }
                Err(_) => false,
            }
        }
        6 => calculate_ibge_dv(trimmed).is_ok(),
        _ => false,
    }
}

/// Converte a sigla de uma UF (ou o próprio código de 2 dígitos) no código de UF do IBGE.
///
/// ```rust
/// use brhealth_core::domain::transforms::ibge::uf_to_ibge_code;
///
/// assert_eq!(uf_to_ibge_code("ac").unwrap(), "12");
/// assert_eq!(uf_to_ibge_code("35").unwrap(), "35");
/// assert!(uf_to_ibge_code("XX").is_err());
/// ```
///
/// # Erros
///
/// Retorna `PortError::ValidationError` se a UF não existir.
pub fn uf_to_ibge_code(uf: &str) -> Result<&'static str, PortError> {
    resolve_uf(uf).map(|(_, code)| code)
}

/// Sigla e código IBGE de uma UF, a partir de qualquer um dos dois.
///
/// # Erros
///
/// Retorna `PortError::ValidationError` se a UF não existir.
pub fn resolve_uf(uf: &str) -> Result<(&'static str, &'static str), PortError> {
    let uf = uf.trim();
    UF_IBGE_CODES
        .iter()
        .find(|(sigla, code)| sigla.eq_ignore_ascii_case(uf) || *code == uf)
        .copied()
        .ok_or_else(|| PortError::ValidationError(format!("UF inexistente: '{uf}'")))
}

/// Municípios do norte de Goiás que passaram ao Tocantins em 1988 (ADCT, art. 13).
///
/// O código atual troca a UF `52` por `17` e mantém os outros quatro dígitos. Lista completa dos
/// registros com situação `TRANS` na base territorial do DATASUS de junho de 2026
/// (`ftp://ftp.datasus.gov.br/territorio/tabelas/2026/06-base_territorial_jun26.zip`).
pub const TRANSFERRED_TO_TOCANTINS: [&str; 60] = [
    "520040", "520070", "520100", "520190", "520200", "520210", "520220", "520230", "520240",
    "520255", "520270", "520290", "520300", "520370", "520550", "520560", "520600", "520610",
    "520700", "520720", "520730", "520755", "520765", "520770", "520820", "520900", "520930",
    "520950", "521050", "521070", "521110", "521240", "521320", "521330", "521360", "521420",
    "521430", "521488", "521510", "521575", "521610", "521620", "521650", "521660", "521670",
    "521700", "521750", "521780", "521790", "521820", "521840", "521875", "522030", "522065",
    "522080", "522090", "522110", "522120", "522208", "522210",
];

/// UF do Território Federal de Fernando de Noronha, extinto em 1988 (ADCT, art. 15).
///
/// O território tinha um único município, por isso todo código da UF 20 leva a ele. A tabela
/// `TABMUN` do SIM registra o código extinto como `2000107`.
const FERNANDO_DE_NORONHA_UF: &str = "20";
const FERNANDO_DE_NORONHA: &str = "260545";

/// Códigos extintos com sucessor na base territorial do DATASUS: `(extinto, sucessor)`.
///
/// Pinto Bandeira (RS) foi instalado em 2001 e reincorporado a Bento Gonçalves em 2002. O
/// município recriado em 2013 tem outro código (`4314548`).
const MERGED: [(&str, &str); 1] = [("431453", "430210")];

/// Converte códigos municipais extintos para o código atual do IBGE, com 7 dígitos.
///
/// Códigos sem sucessão territorial seguem a harmonização padrão. Nenhum código extinto foi
/// reutilizado, então a conversão não depende do ano do registro.
///
/// # Exemplos
///
/// ```rust
/// use brhealth_core::domain::transforms::ibge::reconcile_historical_ibge_code;
///
/// // Território de Fernando de Noronha
/// assert_eq!(reconcile_historical_ibge_code("2000107").unwrap(), "2605459");
///
/// // Araguaína, de Goiás para o Tocantins
/// assert_eq!(reconcile_historical_ibge_code("520210").unwrap(), "1702109");
///
/// // Município sem alteração
/// assert_eq!(reconcile_historical_ibge_code("355030").unwrap(), "3550308");
/// ```
pub fn reconcile_historical_ibge_code(raw_code: &str) -> Result<String, PortError> {
    let trimmed = raw_code.trim();
    let is_code = matches!(trimmed.len(), 6 | 7) && trimmed.bytes().all(|b| b.is_ascii_digit());
    if !is_code {
        return harmonize_ibge_code(trimmed);
    }
    let base = &trimmed[..6];
    if base.starts_with(FERNANDO_DE_NORONHA_UF) {
        return harmonize_ibge_code(FERNANDO_DE_NORONHA);
    }

    let canonical = harmonize_ibge_code(trimmed)?;
    if TRANSFERRED_TO_TOCANTINS.contains(&base) {
        return harmonize_ibge_code(&format!("17{}", &base[2..]));
    }
    match MERGED.iter().find(|(extinct, _)| *extinct == base) {
        Some((_, successor)) => harmonize_ibge_code(successor),
        None => Ok(canonical),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn test_official_codes_that_break_the_check_digit_rule() {
        for code in [
            "2201919", "2201988", "2202251", "2611533", "3117836", "3152131", "4305871", "5203939",
            "5203962",
        ] {
            assert!(validate_ibge_code(code), "{code}");
            assert_eq!(harmonize_ibge_code(&code[..6]).unwrap(), code);
        }
    }

    #[test]
    fn test_sao_paulo_dv() {
        let dv = calculate_ibge_dv("355030").unwrap();
        assert_eq!(dv, 8);
        assert_eq!(harmonize_ibge_code("355030").unwrap(), "3550308");
        assert_eq!(harmonize_ibge_code("3550308").unwrap(), "3550308");
    }

    #[test]
    fn test_rio_de_janeiro_dv() {
        let dv = calculate_ibge_dv("330455").unwrap();
        assert_eq!(dv, 7);
        assert_eq!(harmonize_ibge_code("330455").unwrap(), "3304557");
        assert_eq!(harmonize_ibge_code("3304557").unwrap(), "3304557");
    }

    #[test]
    fn test_belo_horizonte_dv() {
        let dv = calculate_ibge_dv("310620").unwrap();
        assert_eq!(dv, 0);
        assert_eq!(harmonize_ibge_code("310620").unwrap(), "3106200");
        assert_eq!(harmonize_ibge_code("3106200").unwrap(), "3106200");
    }

    #[test]
    fn test_campinas_dv() {
        let dv = calculate_ibge_dv("350950").unwrap();
        assert_eq!(dv, 2);
        assert_eq!(harmonize_ibge_code("350950").unwrap(), "3509502");
        assert_eq!(harmonize_ibge_code("3509502").unwrap(), "3509502");
    }

    #[test]
    fn test_salvador_dv() {
        let dv = calculate_ibge_dv("292740").unwrap();
        assert_eq!(dv, 8);
        assert_eq!(harmonize_ibge_code("292740").unwrap(), "2927408");
        assert_eq!(harmonize_ibge_code("2927408").unwrap(), "2927408");
    }

    #[test]
    fn test_invalid_length() {
        assert!(calculate_ibge_dv("12345").is_err());
        assert!(calculate_ibge_dv("1234567").is_err());
        assert!(harmonize_ibge_code("1234").is_err());
        assert!(harmonize_ibge_code("12345678").is_err());
    }

    #[test]
    fn test_invalid_chars() {
        assert!(calculate_ibge_dv("35503A").is_err());
        assert!(harmonize_ibge_code("35503A").is_err());
        assert!(harmonize_ibge_code("355030A").is_err());
    }

    #[test]
    fn test_invalid_existing_dv() {
        assert!(harmonize_ibge_code("3550309").is_err());
    }

    #[test]
    fn test_extinct_codes_match_the_official_successors() {
        let official = include_str!(
            "../../../tests/fixtures/referencia/municipios_sucedidos_datasus_2026_06.csv"
        );
        let mut checked = 0;
        for line in official.lines().skip(1) {
            let f: Vec<&str> = line.split(',').collect();
            assert_eq!(
                reconcile_historical_ibge_code(f[0]).unwrap(),
                f[3],
                "{line}"
            );
            assert_eq!(
                reconcile_historical_ibge_code(f[1]).unwrap(),
                f[3],
                "{line}"
            );
            checked += 1;
        }
        assert_eq!(checked, 61);
        for noronha in ["200010", "2000107", "200001"] {
            assert_eq!(reconcile_historical_ibge_code(noronha).unwrap(), "2605459");
        }
        assert_eq!(reconcile_historical_ibge_code("355030").unwrap(), "3550308");
        assert!(reconcile_historical_ibge_code("5202101").is_err());
    }

    #[test]
    fn test_non_ascii_text_is_an_error_not_a_panic() {
        for text in ["abcdeé", "é12345", "1é1234", "São Pa"] {
            assert!(harmonize_ibge_code(text).is_err(), "{text}");
            assert!(calculate_ibge_dv(text).is_err(), "{text}");
            assert!(reconcile_historical_ibge_code(text).is_err(), "{text}");
            assert!(!validate_ibge_code(text), "{text}");
        }
    }

    proptest! {
        #[test]
        fn prop_test_ibge_dv_invariants(code in "[0-9]{6}") {
            let dv_res = calculate_ibge_dv(&code);
            prop_assert!(dv_res.is_ok());
            let dv = dv_res.unwrap();
            // Invariante 1: O DV deve ser sempre um único dígito decimal [0, 9]
            prop_assert!(dv <= 9);

            // Invariante 2: A harmonização do código deve ser idempotente
            let harm_res = harmonize_ibge_code(&code);
            prop_assert!(harm_res.is_ok());
            let harm_7 = harm_res.unwrap();
            prop_assert_eq!(harm_7.len(), 7);

            // Validar que o código gerado é aceito por harmonize_ibge_code
            let re_harm = harmonize_ibge_code(&harm_7);
            prop_assert!(re_harm.is_ok());
            prop_assert_eq!(re_harm.unwrap(), harm_7);
        }

        #[test]
        fn prop_test_rejects_arbitrary_short_strings(s in "[0-9]{0,5}") {
            prop_assert!(calculate_ibge_dv(&s).is_err());
            prop_assert!(harmonize_ibge_code(&s).is_err());
        }

        #[test]
        fn prop_test_rejects_arbitrary_long_strings(s in "[0-9]{8,20}") {
            prop_assert!(calculate_ibge_dv(&s).is_err());
            prop_assert!(harmonize_ibge_code(&s).is_err());
            prop_assert!(!validate_ibge_code(&s));
        }

        #[test]
        fn prop_test_validate_ibge_code_consistency(code in "[0-9]{6}") {
            let harm = harmonize_ibge_code(&code).unwrap();
            prop_assert!(validate_ibge_code(&harm));
            prop_assert!(validate_ibge_code(&code));

            // Mutando o último dígito garante que o DV se torna inválido
            let mut bytes = harm.into_bytes();
            let last = bytes[6];
            bytes[6] = if last == b'9' { b'0' } else { last + 1 };
            let corrupted = String::from_utf8(bytes).unwrap();
            prop_assert!(!validate_ibge_code(&corrupted));
        }
    }

    #[test]
    fn test_validate_canonical_cities() {
        // São Paulo / SP
        assert!(validate_ibge_code("3550308"));
        assert!(validate_ibge_code("355030"));
        assert!(!validate_ibge_code("3550309"));

        // Rio de Janeiro / RJ
        assert!(validate_ibge_code("3304557"));
        assert!(validate_ibge_code("330455"));
        assert!(!validate_ibge_code("3304558"));

        // Belo Horizonte / MG
        assert!(validate_ibge_code("3106200"));
        assert!(!validate_ibge_code("3106201"));

        // Campinas / SP
        assert!(validate_ibge_code("3509502"));
        assert!(!validate_ibge_code("3509503"));

        // Salvador / BA
        assert!(validate_ibge_code("2927408"));
        assert!(!validate_ibge_code("2927400"));

        // Casos malformados
        assert!(!validate_ibge_code(""));
        assert!(!validate_ibge_code("123"));
        assert!(!validate_ibge_code("12345678"));
        assert!(!validate_ibge_code("35503A8"));
    }
}
