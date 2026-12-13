// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Record Linkage Probabilístico e Privacidade (LGPD)
//!
//! Módulo de domínio puro para relacionamento probabilístico de registros de saúde coletiva
//! (e.g., SIM, SINASC, SINAN, SIH/SUS) com proteção de dados pessoais conforme a
//! **Lei Geral de Proteção de Dados (LGPD — Lei nº 13.709/2018, Art. 13)**.
//!
//! # Formulações Matemáticas
//!
//! ## 1. Codificação Fonética Brasileira (Soundex-BR)
//! Normaliza diacríticos do português (`áàâã→a`, `éê→e`, `í→i`, `óôõ→o`, `úü→u`, `ç→s`),
//! aplica equivalências fonéticas brasileiras (`PH→F`, `Y→I`, `W→V`, `CH/SH→X`, `QU/K→C`,
//! remoção de `H` mudo), elimina consoantes adjacentes duplicadas e projeta o token em um
//! código determinístico de 4 caracteres $c_0 d_1 d_2 d_3 \in [A\text{-}Z][0\text{-}6]^3$.
//!
//! ## 2. Similaridade de Jaro-Winkler
//! Para duas cadeias normalizadas $s_1, s_2$ com comprimentos $|s_1|, |s_2| > 0$, seja
//! $d = \max\left(0, \left\lfloor \frac{\max(|s_1|, |s_2|)}{2} \right\rfloor - 1\right)$
//! a janela máxima de pareamento, $m$ o número de caracteres pareados dentro da janela e
//! $t$ a metade do número de transposições entre os caracteres pareados em ordem:
//!
//! $$J(s_1, s_2) = \begin{cases} 0 & \text{se } m = 0 \\ \frac{1}{3}\left(\frac{m}{|s_1|} + \frac{m}{|s_2|} + \frac{m - t}{m}\right) & \text{se } m > 0 \end{cases}$$
//!
//! A similaridade de Jaro-Winkler aplica o fator de escala de prefixo $p = 0{,}1$ sobre o
//! comprimento do prefixo comum $\ell \in \{0, 1, 2, 3, 4\}$:
//!
//! $$JW(s_1, s_2) = J(s_1, s_2) + \ell \cdot p \cdot \left(1 - J(s_1, s_2)\right) \in [0, 1]$$
//!
//! ## 3. Modelo Probabilístico de Fellegi-Sunter (1969)
//! Dado um vetor de comparações $\gamma = (\gamma_1, \dots, \gamma_K)$ entre um par de registros
//! $(a, b)$, com probabilidades condicionais de concordância entre pares verdadeiros
//! $m_i = P(\gamma_i = 1 \mid M)$ e entre pares falsos $u_i = P(\gamma_i = 1 \mid U)$,
//! o peso log-verossimilhança do campo $i$ é:
//!
//! $$w_i = \begin{cases} \log_2\left(\dfrac{m_i}{u_i}\right) & \text{se } \gamma_i = 1 \text{ (concordância)} \\[8pt] \log_2\left(\dfrac{1 - m_i}{1 - u_i}\right) & \text{se } \gamma_i = 0 \text{ (discordância)} \end{cases}$$
//!
//! O escore composto $W = \sum_{i=1}^{K} w_i$ classifica o par segundo os limiares
//! $T_\lambda \le T_\mu$:
//! - $W \ge T_\mu \implies \text{Match}$ (par verdadeiro);
//! - $T_\lambda \le W < T_\mu \implies \text{ClericalReview}$ (zona cinza / revisão manual);
//! - $W < T_\lambda \implies \text{NonMatch}$ (não-par).
//!
//! ## 4. Pseudonimização Criptográfica (LGPD)
//! Para linkage cego (*Privacy-Preserving Record Linkage — PPRL*), a chave pseudonimizada é
//! derivada de forma determinística via SHA-256 com *salt* específico do estudo:
//!
//! $$k = \operatorname{SHA\text{-}256}\left(\text{domain} \parallel \text{salt} \parallel \operatorname{norm}(r)\right)$$

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::domain::ports::outbound::PortError;

/// Fator de escala padrão de Winkler ($p = 0{,}1$).
pub const JARO_WINKLER_PREFIX_SCALE: f64 = 0.1;

/// Comprimento máximo do prefixo comum considerado em Jaro-Winkler ($\ell_{\max} = 4$).
pub const JARO_WINKLER_MAX_PREFIX: usize = 4;

/// Separação de domínio criptográfico para chaves pseudonimizadas LGPD.
const LGPD_KEY_DOMAIN_PREFIX: &str = "brhealth:lgpd:pprl:v1";

/// Registro individual mínimo para pareamento probabilístico de bases de saúde.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LinkageRecord {
    /// Identificador único do registro na base de origem.
    pub id: String,
    /// Nome completo do indivíduo.
    pub full_name: String,
    /// Data de nascimento (recomendado formato ISO `YYYY-MM-DD`).
    pub birth_date: String,
    /// Sexo biológico / registral (e.g., `"M"`, `"F"`, `"I"`).
    pub sex: String,
    /// Código IBGE do município de residência (6 ou 7 dígitos).
    pub municipality_ibge: String,
    /// Nome completo da mãe, quando disponível na base.
    pub mother_name: Option<String>,
}

/// Probabilidades condicionais $m_i$ e $u_i$ de um campo no modelo de Fellegi-Sunter.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FieldProbability {
    /// Probabilidade de concordância dado par verdadeiro: $m_i = P(\gamma_i = 1 \mid M)$.
    pub m: f64,
    /// Probabilidade de concordância dado par falso: $u_i = P(\gamma_i = 1 \mid U)$.
    pub u: f64,
}

impl FieldProbability {
    /// Cria um par validado de probabilidades $(m_i, u_i)$ com $0 < u_i < m_i < 1$.
    ///
    /// # Errors
    /// Retorna [`PortError::ValidationError`] se `m` ou `u` não forem finitos ou violarem
    /// $0 < u < m < 1$.
    pub fn new(m: f64, u: f64) -> Result<Self, PortError> {
        let prob = Self { m, u };
        prob.validate()?;
        Ok(prob)
    }

    /// Valida as restrições probabilísticas $0 < u_i < m_i < 1$.
    ///
    /// # Errors
    /// Retorna [`PortError::ValidationError`] caso as probabilidades sejam inválidas.
    pub fn validate(&self) -> Result<(), PortError> {
        if !self.m.is_finite() || !self.u.is_finite() {
            return Err(PortError::ValidationError(
                "Probabilidades m e u devem ser finitas".to_string(),
            ));
        }
        if self.u <= 0.0 || self.m >= 1.0 || self.u >= self.m {
            return Err(PortError::ValidationError(format!(
                "Probabilidades inválidas (exigido 0 < u < m < 1): m={}, u={}",
                self.m, self.u
            )));
        }
        Ok(())
    }

    /// Peso log-verossimilhança em concordância: $w_i^{+} = \log_2(m_i / u_i)$.
    #[must_use]
    pub fn agreement_weight(&self) -> f64 {
        (self.m / self.u).log2()
    }

    /// Peso log-verossimilhança em discordância: $w_i^{-} = \log_2((1 - m_i) / (1 - u_i))$.
    #[must_use]
    pub fn disagreement_weight(&self) -> f64 {
        ((1.0 - self.m) / (1.0 - self.u)).log2()
    }
}

/// Parâmetros probabilísticos e limiares de decisão de Fellegi-Sunter.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FellegiSunterWeights {
    /// Probabilidades $(m, u)$ para concordância do nome completo (via Jaro-Winkler).
    pub name: FieldProbability,
    /// Probabilidades $(m, u)$ para concordância fonética (`soundex_br`).
    pub soundex: FieldProbability,
    /// Probabilidades $(m, u)$ para concordância exata da data de nascimento.
    pub birth_date: FieldProbability,
    /// Probabilidades $(m, u)$ para concordância do sexo.
    pub sex: FieldProbability,
    /// Probabilidades $(m, u)$ para concordância do município IBGE.
    pub municipality_ibge: FieldProbability,
    /// Probabilidades $(m, u)$ para concordância do nome da mãe (quando presente em ambos).
    pub mother_name: FieldProbability,
    /// Limiar mínimo de similaridade Jaro-Winkler para considerar concordância nominal.
    pub name_similarity_threshold: f64,
    /// Limiar superior ($T_\mu$): escores $\ge T_\mu$ são classificados como `Match`.
    pub match_threshold: f64,
    /// Limiar inferior ($T_\lambda$): escores em $[T_\lambda, T_\mu)$ vão para `ClericalReview`.
    pub review_threshold: f64,
}

impl Default for FellegiSunterWeights {
    /// Retorna pesos calibrados para bases nominais do SUS (SIM, SINASC, SINAN, SIH).
    fn default() -> Self {
        Self {
            name: FieldProbability { m: 0.92, u: 0.005 },
            soundex: FieldProbability { m: 0.95, u: 0.05 },
            birth_date: FieldProbability { m: 0.95, u: 0.002 },
            sex: FieldProbability { m: 0.98, u: 0.50 },
            municipality_ibge: FieldProbability { m: 0.90, u: 0.02 },
            mother_name: FieldProbability { m: 0.88, u: 0.005 },
            name_similarity_threshold: 0.88,
            match_threshold: 15.0,
            review_threshold: 4.0,
        }
    }
}

impl FellegiSunterWeights {
    /// Valida todos os parâmetros probabilísticos e limiares configurados.
    ///
    /// # Errors
    /// Retorna [`PortError::ValidationError`] se qualquer probabilidade ou limiar for inválido.
    pub fn validate(&self) -> Result<(), PortError> {
        self.name.validate()?;
        self.soundex.validate()?;
        self.birth_date.validate()?;
        self.sex.validate()?;
        self.municipality_ibge.validate()?;
        self.mother_name.validate()?;

        if !self.name_similarity_threshold.is_finite()
            || !(0.0..=1.0).contains(&self.name_similarity_threshold)
        {
            return Err(PortError::ValidationError(format!(
                "Limiar de similaridade nominal fora de [0.0, 1.0]: {}",
                self.name_similarity_threshold
            )));
        }
        if !self.match_threshold.is_finite()
            || !self.review_threshold.is_finite()
            || self.review_threshold > self.match_threshold
        {
            return Err(PortError::ValidationError(format!(
                "Limiares inválidos (exigido review_threshold <= match_threshold): review={}, match={}",
                self.review_threshold, self.match_threshold
            )));
        }
        Ok(())
    }
}

/// Classificação final de um par de registros no modelo de Fellegi-Sunter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MatchClassification {
    /// Par verdadeiro ($W \ge T_\mu$).
    Match,
    /// Zona cinza que demanda revisão manual/clerical ($T_\lambda \le W < T_\mu$).
    ClericalReview,
    /// Não-par ($W < T_\lambda$).
    NonMatch,
}

/// Resultado detalhado da avaliação probabilística de um par de registros.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinkagePairResult {
    /// Identificador do registro da base à esquerda.
    pub left_id: String,
    /// Identificador do registro da base à direita.
    pub right_id: String,
    /// Escore composto de log-verossimilhança de Fellegi-Sunter ($W$).
    pub score: f64,
    /// Classificação resultante (`Match`, `ClericalReview` ou `NonMatch`).
    pub classification: MatchClassification,
    /// Similaridade Jaro-Winkler dos nomes completos em $[0{,}0, 1{,}0]$.
    pub name_similarity: f64,
    /// Indica se os códigos `soundex_br` dos nomes completos coincidem.
    pub soundex_match: bool,
    /// Indica se as datas de nascimento coincidem exatamente.
    pub birth_date_match: bool,
    /// Indica se os códigos IBGE de município coincidem.
    pub municipality_match: bool,
}

/// Mapeia um caractere com diacrítico do português para sua base ASCII maiúscula.
#[inline]
fn normalize_portuguese_char(ch: char) -> Option<char> {
    match ch {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => Some('A'),
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => Some('E'),
        'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => Some('I'),
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => Some('O'),
        'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => Some('U'),
        'ç' | 'Ç' => Some('S'),
        'ñ' | 'Ñ' => Some('N'),
        'ý' | 'ÿ' | 'Ý' | 'Ÿ' => Some('Y'),
        _ => None,
    }
}

/// Normaliza uma string em português para comparação Unicode-safe em maiúsculas,
/// convertendo diacríticos portugueses e preservando demais caracteres.
fn normalize_for_similarity(input: &str) -> Vec<char> {
    let mut out = Vec::with_capacity(input.len());
    for ch in input.chars() {
        if let Some(mapped) = normalize_portuguese_char(ch) {
            out.push(mapped);
        } else {
            for upper in ch.to_uppercase() {
                out.push(upper);
            }
        }
    }
    out
}

/// Normaliza texto nominal para chaves canônicas (remove acentos, colapsa espaços, maiúsculas).
fn normalize_canonical_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;
    for ch in input.chars() {
        if ch.is_whitespace() {
            if !prev_space {
                out.push(' ');
                prev_space = true;
            }
            continue;
        }
        prev_space = false;
        if let Some(mapped) = normalize_portuguese_char(ch) {
            out.push(mapped);
        } else {
            for upper in ch.to_uppercase() {
                out.push(upper);
            }
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// Mapeia consoante maiúscula ASCII para dígito fonético Soundex-BR.
#[inline]
const fn soundex_digit(ch: char) -> Option<char> {
    match ch {
        'B' | 'F' | 'P' | 'V' => Some('1'),
        'C' | 'G' | 'J' | 'K' | 'Q' | 'S' | 'X' | 'Z' => Some('2'),
        'D' | 'T' => Some('3'),
        'L' => Some('4'),
        'M' | 'N' => Some('5'),
        'R' => Some('6'),
        _ => None,
    }
}

/// Calcula o código fonético brasileiro **Soundex-BR** de 4 caracteres.
///
/// Normaliza acentos do português (`áàâã→a`, `éê→e`, `í→i`, `óôõ→o`, `úü→u`, `ç→s`),
/// aplica equivalências fonéticas brasileiras (`PH→F`, `Y→I`, `W→V`, `CH/SH→X`, `QU/K→C`,
/// remoção de `H` mudo), elimina consoantes adjacentes duplicadas e retorna um código
/// determinístico de 4 caracteres (`"0000"` para entradas sem letras).
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::analytics::linkage::soundex_br;
///
/// assert_eq!(soundex_br("Souza"), soundex_br("Sousa"));
/// assert_eq!(soundex_br("Thiago"), soundex_br("Tiago"));
/// assert_eq!(soundex_br("Filipe"), soundex_br("Philippe"));
/// assert_eq!(soundex_br("Helena"), soundex_br("Elena"));
/// ```
#[must_use]
pub fn soundex_br(input: &str) -> String {
    // 1. Normaliza acentos do português e retém apenas letras ASCII maiúsculas.
    let mut letters: Vec<char> = Vec::with_capacity(input.len());
    for ch in input.chars() {
        let mapped = normalize_portuguese_char(ch).unwrap_or_else(|| ch.to_ascii_uppercase());
        if mapped.is_ascii_alphabetic() {
            letters.push(mapped);
        }
    }

    // 2. Remove 'H' mudo inicial.
    let start = letters
        .iter()
        .position(|&c| c != 'H')
        .unwrap_or(letters.len());
    let letters = &letters[start..];
    if letters.is_empty() {
        return "0000".to_string();
    }

    // 3. Aplica equivalências fonéticas brasileiras (dígrafos e letras equivalentes).
    let mut phonetic: Vec<char> = Vec::with_capacity(letters.len());
    let mut i = 0;
    while i < letters.len() {
        let curr = letters[i];
        let next = letters.get(i + 1).copied();
        match (curr, next) {
            ('P', Some('H')) => {
                phonetic.push('F');
                i += 2;
            }
            ('C' | 'S', Some('H')) => {
                phonetic.push('X');
                i += 2;
            }
            ('Q', Some('U')) => {
                phonetic.push('C');
                i += 2;
            }
            ('H', _) => {
                // H interno mudo (ex.: Thiago -> Tiago) já após dígrafos PH/CH/SH.
                i += 1;
            }
            ('Y', _) => {
                phonetic.push('I');
                i += 1;
            }
            ('W', _) => {
                phonetic.push('V');
                i += 1;
            }
            ('K', _) => {
                phonetic.push('C');
                i += 1;
            }
            (c, _) => {
                phonetic.push(c);
                i += 1;
            }
        }
    }

    if phonetic.is_empty() {
        return "0000".to_string();
    }

    // 4. Elimina consoantes adjacentes duplicadas.
    let mut deduped: Vec<char> = Vec::with_capacity(phonetic.len());
    for ch in phonetic {
        let is_duplicate_consonant = soundex_digit(ch).is_some() && deduped.last() == Some(&ch);
        if !is_duplicate_consonant {
            deduped.push(ch);
        }
    }

    // 5. Constrói o código Soundex-BR de 4 caracteres.
    let mut code = String::with_capacity(4);
    let first = deduped[0];
    code.push(first);
    let mut last_digit = soundex_digit(first);

    for &ch in &deduped[1..] {
        if code.len() == 4 {
            break;
        }
        if let Some(digit) = soundex_digit(ch) {
            if Some(digit) != last_digit {
                code.push(digit);
            }
            last_digit = Some(digit);
        } else {
            // Vogais reiniciam o rastreamento de código adjacente.
            last_digit = None;
        }
    }

    while code.len() < 4 {
        code.push('0');
    }

    code
}

/// Calcula a similaridade de **Jaro-Winkler** em $[0{,}0, 1{,}0]$ sobre strings normalizadas
/// em português (Unicode-safe), com fator de prefixo $p = 0{,}1$ até 4 caracteres.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::analytics::linkage::jaro_winkler_similarity;
///
/// let sim = jaro_winkler_similarity("Maria Aparecida de Souza", "Maria Aparecida Sousa");
/// assert!(sim > 0.90 && sim <= 1.0);
/// assert!((jaro_winkler_similarity("José", "JOSE") - 1.0).abs() < 1e-12);
/// ```
#[must_use]
pub fn jaro_winkler_similarity(left: &str, right: &str) -> f64 {
    let left_chars = normalize_for_similarity(left);
    let right_chars = normalize_for_similarity(right);

    if left_chars.is_empty() && right_chars.is_empty() {
        return 1.0;
    }
    if left_chars.is_empty() || right_chars.is_empty() {
        return 0.0;
    }
    if left_chars == right_chars {
        return 1.0;
    }

    // Ordenação canônica garante simetria bit-a-bit jw(a, b) == jw(b, a).
    let (a, b) = if left_chars <= right_chars {
        (&left_chars, &right_chars)
    } else {
        (&right_chars, &left_chars)
    };

    let len_a = a.len();
    let len_b = b.len();
    let match_distance = (len_a.max(len_b) / 2).saturating_sub(1);

    let mut a_matched = vec![false; len_a];
    let mut b_matched = vec![false; len_b];
    let mut matches: usize = 0;

    for (i, &ca) in a.iter().enumerate() {
        let start = i.saturating_sub(match_distance);
        let end = (i + match_distance + 1).min(len_b);
        for j in start..end {
            if !b_matched[j] && ca == b[j] {
                a_matched[i] = true;
                b_matched[j] = true;
                matches += 1;
                break;
            }
        }
    }

    if matches == 0 {
        return 0.0;
    }

    let mut transpositions: usize = 0;
    let mut k: usize = 0;
    for (i, &matched) in a_matched.iter().enumerate() {
        if !matched {
            continue;
        }
        while k < len_b && !b_matched[k] {
            k += 1;
        }
        if k < len_b && a[i] != b[k] {
            transpositions += 1;
        }
        k += 1;
    }

    let m = matches as f64;
    let t = (transpositions as f64) / 2.0;
    let jaro = ((m / (len_a as f64)) + (m / (len_b as f64)) + ((m - t) / m)) / 3.0;

    let prefix_len = a
        .iter()
        .zip(b.iter())
        .take(JARO_WINKLER_MAX_PREFIX)
        .take_while(|(ca, cb)| ca == cb)
        .count();

    let winkler = jaro + (prefix_len as f64) * JARO_WINKLER_PREFIX_SCALE * (1.0 - jaro);
    winkler.clamp(0.0, 1.0)
}

/// Gera uma chave de blocagem/linkage pseudonimizada via **SHA-256** com *salt* (LGPD).
///
/// Permite realizar relacionamento de registros offline entre instituições de saúde
/// sem exposição de dados pessoais identificáveis (PII) em texto claro.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::analytics::linkage::{LinkageRecord, pseudonymize_record_key};
///
/// let record = LinkageRecord {
///     id: "SIM-001".to_string(),
///     full_name: "Maria Aparecida de Souza".to_string(),
///     birth_date: "1985-04-12".to_string(),
///     sex: "F".to_string(),
///     municipality_ibge: "3550308".to_string(),
///     mother_name: Some("Ana Maria de Souza".to_string()),
/// };
/// let key = pseudonymize_record_key(&record, "estudo-sus-2026");
/// assert_eq!(key.len(), 64);
/// assert!(!key.contains("Maria"));
/// ```
#[must_use]
pub fn pseudonymize_record_key(record: &LinkageRecord, salt: &str) -> String {
    let norm_name = normalize_canonical_text(&record.full_name);
    let norm_dob = record.birth_date.trim();
    let norm_sex = normalize_canonical_text(&record.sex);
    let norm_ibge = record.municipality_ibge.trim();
    let norm_mother = record
        .mother_name
        .as_deref()
        .map(normalize_canonical_text)
        .unwrap_or_default();

    let mut hasher = Sha256::new();
    hasher.update(LGPD_KEY_DOMAIN_PREFIX.as_bytes());
    hasher.update(b"|");
    hasher.update(salt.as_bytes());
    hasher.update(b"|");
    hasher.update(norm_name.as_bytes());
    hasher.update(b"|");
    hasher.update(norm_dob.as_bytes());
    hasher.update(b"|");
    hasher.update(norm_sex.as_bytes());
    hasher.update(b"|");
    hasher.update(norm_ibge.as_bytes());
    hasher.update(b"|");
    hasher.update(norm_mother.as_bytes());

    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// Compara códigos IBGE de município tolerando o formato legado de 6 dígitos vs 7 dígitos.
fn municipalities_match(left: &str, right: &str) -> bool {
    let l = left.trim();
    let r = right.trim();
    if l.is_empty() || r.is_empty() {
        return false;
    }
    if l == r {
        return true;
    }
    if (l.len() == 6 && r.len() == 7) || (l.len() == 7 && r.len() == 6) {
        return l.get(..6) == r.get(..6);
    }
    false
}

/// Avalia um par de registros pelo modelo probabilístico de **Fellegi-Sunter**.
///
/// # Exemplos
///
/// ```
/// use brhealth_core::domain::analytics::linkage::{
///     FellegiSunterWeights, LinkageRecord, MatchClassification, score_record_pair,
/// };
///
/// let left = LinkageRecord {
///     id: "A1".to_string(),
///     full_name: "Maria Aparecida de Souza".to_string(),
///     birth_date: "1985-04-12".to_string(),
///     sex: "F".to_string(),
///     municipality_ibge: "3550308".to_string(),
///     mother_name: Some("Ana Souza".to_string()),
/// };
/// let right = LinkageRecord {
///     id: "B1".to_string(),
///     full_name: "Maria Aparecida Sousa".to_string(),
///     birth_date: "1985-04-12".to_string(),
///     sex: "F".to_string(),
///     municipality_ibge: "3550308".to_string(),
///     mother_name: Some("Ana Sousa".to_string()),
/// };
/// let result = score_record_pair(&left, &right, &FellegiSunterWeights::default());
/// assert_eq!(result.classification, MatchClassification::Match);
/// ```
#[must_use]
pub fn score_record_pair(
    left: &LinkageRecord,
    right: &LinkageRecord,
    weights: &FellegiSunterWeights,
) -> LinkagePairResult {
    let name_similarity = jaro_winkler_similarity(&left.full_name, &right.full_name);
    let left_soundex = soundex_br(&left.full_name);
    let right_soundex = soundex_br(&right.full_name);
    let soundex_match = left_soundex != "0000" && left_soundex == right_soundex;

    let left_dob = left.birth_date.trim();
    let right_dob = right.birth_date.trim();
    let birth_date_match = !left_dob.is_empty() && left_dob == right_dob;

    let left_sex = normalize_canonical_text(&left.sex);
    let right_sex = normalize_canonical_text(&right.sex);
    let sex_match = !left_sex.is_empty() && left_sex == right_sex;

    let municipality_match =
        municipalities_match(&left.municipality_ibge, &right.municipality_ibge);

    let mut score = 0.0;

    score += if name_similarity >= weights.name_similarity_threshold {
        weights.name.agreement_weight()
    } else {
        weights.name.disagreement_weight()
    };

    score += if soundex_match {
        weights.soundex.agreement_weight()
    } else {
        weights.soundex.disagreement_weight()
    };

    score += if birth_date_match {
        weights.birth_date.agreement_weight()
    } else {
        weights.birth_date.disagreement_weight()
    };

    score += if sex_match {
        weights.sex.agreement_weight()
    } else {
        weights.sex.disagreement_weight()
    };

    score += if municipality_match {
        weights.municipality_ibge.agreement_weight()
    } else {
        weights.municipality_ibge.disagreement_weight()
    };

    if let (Some(lm), Some(rm)) = (left.mother_name.as_deref(), right.mother_name.as_deref())
        && !lm.trim().is_empty()
        && !rm.trim().is_empty()
    {
        let mother_sim = jaro_winkler_similarity(lm, rm);
        score += if mother_sim >= weights.name_similarity_threshold {
            weights.mother_name.agreement_weight()
        } else {
            weights.mother_name.disagreement_weight()
        };
    }

    let classification = if score >= weights.match_threshold {
        MatchClassification::Match
    } else if score >= weights.review_threshold {
        MatchClassification::ClericalReview
    } else {
        MatchClassification::NonMatch
    };

    LinkagePairResult {
        left_id: left.id.clone(),
        right_id: right.id.clone(),
        score,
        classification,
        name_similarity,
        soundex_match,
        birth_date_match,
        municipality_match,
    }
}

/// Executa o relacionamento probabilístico em lote entre dois conjuntos de registros
/// utilizando blocagem dupla por `birth_date` ou `soundex_br` para desempenho prático $O(N)$.
///
/// Retorna os pares classificados como [`MatchClassification::Match`] ou
/// [`MatchClassification::ClericalReview`], ordenados por escore decrescente.
#[must_use]
pub fn link_records(
    left_set: &[LinkageRecord],
    right_set: &[LinkageRecord],
    weights: &FellegiSunterWeights,
) -> Vec<LinkagePairResult> {
    let mut by_birth_date: HashMap<&str, Vec<usize>> = HashMap::with_capacity(right_set.len());
    let mut by_soundex: HashMap<String, Vec<usize>> = HashMap::with_capacity(right_set.len());

    for (idx, rec) in right_set.iter().enumerate() {
        let dob = rec.birth_date.trim();
        if !dob.is_empty() {
            by_birth_date.entry(dob).or_default().push(idx);
        }
        let sdx = soundex_br(&rec.full_name);
        if sdx != "0000" {
            by_soundex.entry(sdx).or_default().push(idx);
        }
    }

    let mut results = Vec::new();
    let mut candidates: HashSet<usize> = HashSet::new();

    for left in left_set {
        candidates.clear();

        let dob = left.birth_date.trim();
        if let Some(indices) = by_birth_date.get(dob) {
            candidates.extend(indices.iter().copied());
        }

        let sdx = soundex_br(&left.full_name);
        if sdx != "0000"
            && let Some(indices) = by_soundex.get(&sdx)
        {
            candidates.extend(indices.iter().copied());
        }

        for &right_idx in &candidates {
            let pair = score_record_pair(left, &right_set[right_idx], weights);
            if pair.classification != MatchClassification::NonMatch {
                results.push(pair);
            }
        }
    }

    results.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.left_id.cmp(&b.left_id))
            .then_with(|| a.right_id.cmp(&b.right_id))
    });

    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn sample_record(
        id: &str,
        full_name: &str,
        birth_date: &str,
        sex: &str,
        municipality_ibge: &str,
        mother_name: Option<&str>,
    ) -> LinkageRecord {
        LinkageRecord {
            id: id.to_string(),
            full_name: full_name.to_string(),
            birth_date: birth_date.to_string(),
            sex: sex.to_string(),
            municipality_ibge: municipality_ibge.to_string(),
            mother_name: mother_name.map(ToString::to_string),
        }
    }

    #[test]
    fn soundex_br_brazilian_phonetic_equivalents() {
        assert_eq!(soundex_br("Souza"), soundex_br("Sousa"));
        assert_eq!(soundex_br("Thiago"), soundex_br("Tiago"));
        assert_eq!(soundex_br("Filipe"), soundex_br("Philippe"));
        assert_eq!(soundex_br("Helena"), soundex_br("Elena"));
        assert_eq!(soundex_br("Walter"), soundex_br("Valter"));
        assert_eq!(soundex_br("Yuri"), soundex_br("Iuri"));
        assert_eq!(soundex_br("Camila"), soundex_br("Kamila"));
        assert_eq!(soundex_br("Chico"), soundex_br("Xico"));
        assert_eq!(soundex_br("Sheila"), soundex_br("Xeila"));
        assert_eq!(soundex_br("Queiroz"), soundex_br("Keiroz"));
        assert_eq!(soundex_br("Conceição"), soundex_br("Conceisao"));
        assert_eq!(soundex_br("João"), soundex_br("Joao"));
        assert_eq!(soundex_br("Ágata"), soundex_br("Agata"));
        assert_eq!(soundex_br("Cássia"), soundex_br("Kassia"));
    }

    #[test]
    fn soundex_br_empty_and_non_alpha_returns_0000() {
        assert_eq!(soundex_br(""), "0000");
        assert_eq!(soundex_br("   "), "0000");
        assert_eq!(soundex_br("12345-678"), "0000");
        assert_eq!(soundex_br("HHH"), "0000");
    }

    #[test]
    fn jaro_winkler_brazilian_name_pairs() {
        let sim_maria =
            jaro_winkler_similarity("Maria Aparecida de Souza", "Maria Aparecida Sousa");
        assert!(sim_maria > 0.90 && sim_maria <= 1.0);

        let sim_thiago = jaro_winkler_similarity("Thiago Silva", "Tiago Silva");
        assert!(sim_thiago > 0.90 && sim_thiago <= 1.0);

        let sim_accents = jaro_winkler_similarity("José Conceição", "JOSE CONCEISAO");
        assert!((sim_accents - 1.0).abs() < 1e-12);

        let sim_unrelated = jaro_winkler_similarity("Maria Souza", "Pedro Oliveira");
        assert!(sim_unrelated < 0.65);

        assert!((jaro_winkler_similarity("", "") - 1.0).abs() < 1e-12);
        assert!((jaro_winkler_similarity("Ana", "") - 0.0).abs() < 1e-12);
    }

    #[test]
    fn pseudonymize_record_key_is_deterministic_and_salted() {
        let r1 = sample_record(
            "1",
            "Maria Aparecida de Souza",
            "1985-04-12",
            "F",
            "3550308",
            Some("Ana Maria de Souza"),
        );
        let r2 = sample_record(
            "2",
            "  MARIA   APARECIDA DE SOUZA ",
            "1985-04-12",
            "f",
            "3550308",
            Some("ANA MARIA DE SOUZA"),
        );

        let k1 = pseudonymize_record_key(&r1, "salt-estudo-a");
        let k2 = pseudonymize_record_key(&r2, "salt-estudo-a");
        let k3 = pseudonymize_record_key(&r1, "salt-estudo-b");

        assert_eq!(k1.len(), 64);
        assert_eq!(k1, k2);
        assert_ne!(k1, k3);
        assert!(k1.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(!k1.to_lowercase().contains("maria"));
    }

    #[test]
    fn fellegi_sunter_weights_validation_and_log_ratios() {
        let defaults = FellegiSunterWeights::default();
        assert!(defaults.validate().is_ok());
        assert!(defaults.name.agreement_weight() > 0.0);
        assert!(defaults.name.disagreement_weight() < 0.0);

        assert!(FieldProbability::new(0.5, 0.5).is_err());
        assert!(FieldProbability::new(0.4, 0.6).is_err());
        assert!(FieldProbability::new(1.0, 0.1).is_err());
        assert!(FieldProbability::new(0.9, 0.0).is_err());
        assert!(FieldProbability::new(f64::NAN, 0.1).is_err());

        let mut bad_thresholds = defaults;
        bad_thresholds.review_threshold = 20.0;
        bad_thresholds.match_threshold = 10.0;
        assert!(bad_thresholds.validate().is_err());

        let mut bad_sim = defaults;
        bad_sim.name_similarity_threshold = 1.5;
        assert!(bad_sim.validate().is_err());
    }

    #[test]
    fn score_record_pair_classifies_match_review_and_non_match() {
        let weights = FellegiSunterWeights::default();

        // 1. Match claro: Maria Aparecida de Souza vs Maria Aparecida Sousa
        let maria_a = sample_record(
            "L1",
            "Maria Aparecida de Souza",
            "1985-04-12",
            "F",
            "3550308",
            Some("Ana Souza"),
        );
        let maria_b = sample_record(
            "R1",
            "Maria Aparecida Sousa",
            "1985-04-12",
            "F",
            "355030", // 6-digit DATASUS IBGE code matches 7-digit IBGE
            Some("Ana Sousa"),
        );
        let match_res = score_record_pair(&maria_a, &maria_b, &weights);
        assert_eq!(match_res.classification, MatchClassification::Match);
        assert!(match_res.soundex_match);
        assert!(match_res.birth_date_match);
        assert!(match_res.municipality_match);
        assert!(match_res.name_similarity > 0.90);

        // 2. ClericalReview: mesmo nome, sexo e município, porém erro de digitação na data de nascimento
        let maria_typo_dob = sample_record(
            "R2",
            "Maria Aparecida Sousa",
            "1985-04-21",
            "F",
            "3550308",
            None,
        );
        let review_res = score_record_pair(&maria_a, &maria_typo_dob, &weights);
        assert_eq!(
            review_res.classification,
            MatchClassification::ClericalReview
        );
        assert!(!review_res.birth_date_match);

        // 3. NonMatch: pacientes distintos
        let pedro = sample_record(
            "R3",
            "Pedro Henrique Oliveira",
            "1992-11-03",
            "M",
            "3304557",
            Some("Lucia Oliveira"),
        );
        let non_match_res = score_record_pair(&maria_a, &pedro, &weights);
        assert_eq!(non_match_res.classification, MatchClassification::NonMatch);
        assert!(!non_match_res.soundex_match);
        assert!(!non_match_res.birth_date_match);
        assert!(!non_match_res.municipality_match);
    }

    #[test]
    fn link_records_blocks_and_returns_ranked_matches() {
        let weights = FellegiSunterWeights::default();
        let left_set = vec![
            sample_record(
                "L1",
                "Maria Aparecida de Souza",
                "1985-04-12",
                "F",
                "3550308",
                None,
            ),
            sample_record("L2", "Thiago Santos", "1990-07-19", "M", "3304557", None),
            sample_record(
                "L3",
                "Carlos Alberto Mendes",
                "1972-01-05",
                "M",
                "2927408",
                None,
            ),
        ];
        let right_set = vec![
            sample_record(
                "R1",
                "Maria Aparecida Sousa",
                "1985-04-12",
                "F",
                "3550308",
                None,
            ),
            sample_record("R2", "Tiago Santos", "1990-07-19", "M", "3304557", None),
            sample_record("R3", "Joana Ferreira", "1985-04-12", "F", "4106902", None),
        ];

        let linked = link_records(&left_set, &right_set, &weights);
        assert_eq!(linked.len(), 2);
        assert!(
            linked
                .iter()
                .all(|r| r.classification == MatchClassification::Match)
        );
        assert!(
            linked
                .iter()
                .any(|r| r.left_id == "L1" && r.right_id == "R1")
        );
        assert!(
            linked
                .iter()
                .any(|r| r.left_id == "L2" && r.right_id == "R2")
        );
        // Ordenado por escore decrescente
        assert!(linked[0].score >= linked[1].score);
    }

    proptest! {
        #[test]
        fn prop_jaro_winkler_bounds_and_symmetry(a in ".*", b in ".*") {
            let ab = jaro_winkler_similarity(&a, &b);
            let ba = jaro_winkler_similarity(&b, &a);
            prop_assert!((0.0..=1.0).contains(&ab));
            prop_assert!((ab - ba).abs() < 1e-12);
        }

        #[test]
        fn prop_jaro_winkler_identity_for_non_empty(s in ".+") {
            let sim = jaro_winkler_similarity(&s, &s);
            prop_assert!((sim - 1.0).abs() < 1e-12);
        }

        #[test]
        fn prop_soundex_br_always_four_ascii_chars(s in ".*") {
            let code = soundex_br(&s);
            prop_assert_eq!(code.len(), 4);
            prop_assert!(code.is_ascii());
        }
    }
}
