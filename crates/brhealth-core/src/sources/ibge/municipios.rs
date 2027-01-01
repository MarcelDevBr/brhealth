// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Código IBGE a partir do nome do município, para fontes que só publicam o nome.

use std::collections::HashMap;

use serde::Deserialize;

use crate::domain::ports::outbound::{PortError, TransportPort};

/// Lista oficial de municípios do IBGE.
pub const MUNICIPALITIES_URI: &str =
    "https://servicodados.ibge.gov.br/api/v1/localidades/municipios?view=nivelado";

#[derive(Deserialize)]
struct Municipality {
    #[serde(rename = "municipio-id")]
    code: u32,
    #[serde(rename = "municipio-nome")]
    name: String,
    #[serde(rename = "UF-sigla")]
    uf: String,
    #[serde(rename = "UF-nome")]
    state: String,
}

/// Índice de municípios por UF (sigla ou nome por extenso) e nome.
pub struct MunicipalityIndex {
    codes: HashMap<(String, String), String>,
    /// Nome simplificado da UF e sua sigla.
    states: HashMap<String, String>,
}

/// Maiúsculas sem acento, espaço ou pontuação: `Olho d'Água` e `OLHO D AGUA` são iguais.
pub(crate) fn simplify(name: &str) -> String {
    name.to_uppercase()
        .chars()
        .filter_map(|c| match c {
            'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => Some('A'),
            'É' | 'È' | 'Ê' | 'Ë' => Some('E'),
            'Í' | 'Ì' | 'Î' | 'Ï' => Some('I'),
            'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => Some('O'),
            'Ú' | 'Ù' | 'Û' | 'Ü' => Some('U'),
            'Ç' => Some('C'),
            'Ñ' => Some('N'),
            c if c.is_ascii_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}

impl MunicipalityIndex {
    pub async fn fetch(transport: &dyn TransportPort) -> Result<Self, PortError> {
        Self::parse(&transport.fetch_bytes(MUNICIPALITIES_URI).await?)
    }

    pub fn parse(payload: &[u8]) -> Result<Self, PortError> {
        let list: Vec<Municipality> = serde_json::from_slice(payload).map_err(|e| {
            PortError::TabularDecodeError(format!("Lista de municípios do IBGE inesperada: {e}"))
        })?;
        let mut codes = HashMap::with_capacity(list.len() * 2);
        let mut states = HashMap::new();
        for city in list {
            states.insert(simplify(&city.state), city.uf.clone());
            let name = simplify(&city.name);
            for uf in [&city.uf, &city.state] {
                codes.insert((simplify(uf), name.clone()), city.code.to_string());
            }
        }
        Ok(Self { codes, states })
    }

    /// Código de 7 dígitos, ou `None` se o nome não constar da lista atual.
    #[must_use]
    pub fn code(&self, uf: &str, name: &str) -> Option<&str> {
        self.codes
            .get(&(simplify(uf), simplify(name)))
            .map(String::as_str)
    }

    /// Indica se um nome por extenso (`RONDÔNIA`) é o da UF informada pela sigla.
    #[must_use]
    pub fn same_state(&self, sigla: &str, name: &str) -> bool {
        self.states
            .get(&simplify(name))
            .is_some_and(|uf| uf == sigla)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_finds_by_sigla_or_state_name() {
        let index = MunicipalityIndex::parse(
            r#"[{"municipio-id":1200104,"municipio-nome":"Brasiléia","UF-sigla":"AC","UF-nome":"Acre"},
                {"municipio-id":1100015,"municipio-nome":"Alta Floresta D'Oeste","UF-sigla":"RO","UF-nome":"Rondônia"}]"#
                .as_bytes(),
        )
        .unwrap();
        assert_eq!(index.code("AC", "BRASILEIA"), Some("1200104"));
        assert_eq!(index.code("ACRE", "Brasiléia"), Some("1200104"));
        assert_eq!(
            index.code("RONDÔNIA", "ALTA FLORESTA D OESTE"),
            Some("1100015")
        );
        assert_eq!(index.code("SP", "Brasiléia"), None);
        assert!(index.same_state("RO", "RONDÔNIA"));
        assert!(!index.same_state("AC", "RONDÔNIA"));
        assert!(MunicipalityIndex::parse(b"<html>").is_err());
    }
}
