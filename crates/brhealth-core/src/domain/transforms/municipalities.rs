// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Nomes oficiais dos municípios brasileiros.
//!
//! Lista da [API de localidades do IBGE](https://servicodados.ibge.gov.br/api/docs/localidades),
//! obtida em 2027-01-01: 5.571 registros, incluindo o Distrito Federal e Fernando de Noronha.

const MUNICIPALITIES: &str = include_str!("municipios_ibge.csv");

/// Município da lista oficial do IBGE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Municipality {
    /// Código IBGE de 7 dígitos.
    pub code: &'static str,
    /// Sigla da UF.
    pub uf: &'static str,
    /// Nome oficial, com acentos.
    pub name: &'static str,
}

/// Percorre a lista oficial, em ordem de código.
pub fn municipalities() -> impl Iterator<Item = Municipality> {
    MUNICIPALITIES.lines().filter_map(|line| {
        let mut fields = line.splitn(3, ';');
        Some(Municipality {
            code: fields.next()?,
            uf: fields.next()?,
            name: fields.next()?,
        })
    })
}

/// Minúsculas, sem acentos e só com letras, para comparar nomes digitados de formas diferentes.
fn fold(name: &str) -> String {
    name.chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => Some('a'),
            'é' | 'è' | 'ê' | 'ë' => Some('e'),
            'í' | 'ì' | 'î' | 'ï' => Some('i'),
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => Some('o'),
            'ú' | 'ù' | 'û' | 'ü' => Some('u'),
            'ç' => Some('c'),
            c if c.is_alphabetic() => Some(c),
            _ => None,
        })
        .collect()
}

/// Município de um código IBGE de 7 dígitos.
///
/// ```
/// use brhealth_core::domain::transforms::municipalities::municipality_by_code;
///
/// assert_eq!(municipality_by_code("3509502").map(|m| m.name), Some("Campinas"));
/// assert_eq!(municipality_by_code("3509509"), None);
/// ```
#[must_use]
pub fn municipality_by_code(code: &str) -> Option<Municipality> {
    municipalities().find(|m| m.code == code)
}

/// Municípios com exatamente esse nome, sem considerar acentos, maiúsculas e pontuação.
///
/// Há nomes repetidos em UFs diferentes; por isso o retorno é uma lista.
///
/// ```
/// use brhealth_core::domain::transforms::municipalities::municipalities_by_name;
///
/// assert_eq!(municipalities_by_name("sao paulo", None)[0].code, "3550308");
/// assert!(municipalities_by_name("Bom Jesus", None).len() > 1);
/// assert_eq!(municipalities_by_name("Bom Jesus", Some("PI")).len(), 1);
/// ```
#[must_use]
pub fn municipalities_by_name(name: &str, uf: Option<&str>) -> Vec<Municipality> {
    let wanted = fold(name);
    municipalities()
        .filter(|m| uf.is_none_or(|uf| m.uf.eq_ignore_ascii_case(uf)) && fold(m.name) == wanted)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::transforms::ibge::{uf_to_ibge_code, validate_ibge_code};

    #[test]
    fn list_matches_the_official_total_and_codes() {
        assert_eq!(municipalities().count(), 5571);
        for m in municipalities() {
            assert!(validate_ibge_code(m.code), "{m:?}");
            assert_eq!(uf_to_ibge_code(m.uf).ok(), m.code.get(..2), "{m:?}");
        }
    }

    #[test]
    fn names_are_unique_inside_each_uf() {
        let mut seen = std::collections::HashSet::new();
        for m in municipalities() {
            assert!(seen.insert((m.uf, fold(m.name))), "{m:?}");
        }
    }

    #[test]
    fn punctuation_and_accents_do_not_matter() {
        let found = municipalities_by_name("alta floresta d oeste", Some("ro"));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].code, "1100015");
        assert!(municipalities_by_name("Campinas do Norte", None).is_empty());
    }
}
