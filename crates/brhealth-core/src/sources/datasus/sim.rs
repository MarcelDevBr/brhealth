// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do Sistema de Informações sobre Mortalidade (SIM - DATASUS).

use std::sync::Arc;

use arrow::array::{ArrayRef, BooleanArray, UInt16Array};
use arrow::datatypes::{DataType, Schema};
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use super::helpers::{
    build_code_opt_col, build_constant_str_col, build_date32_opt_col, build_ibge_opt_col,
    build_null_col, build_race_col, build_sex_col, canonical_batch, decode_sim_age,
    ensure_supported_year, fetch_final_or_preliminary, get_code, get_str_value, require_columns,
    uf_or_br,
};
use crate::decoders::dbf::DbfDecoder;
use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMaturity, SourceMetadata, current_year,
};

const COLUMNS: [&str; 11] = [
    "CONTADOR",
    "NUMERODO", // só em arquivos antigos; os atuais não identificam a declaração
    "CODMUNRES",
    "DTOBITO",
    "CAUSABAS",
    "IDADE",
    "SEXO",
    "RACACOR",
    "TPMORTEOCO",
    "OBITOGRAV",
    "OBITOPUERP",
];

/// Indica se o óbito conta como materno no cálculo da Razão de Mortalidade Materna.
///
/// `moment` é `TPMORTEOCO`; `pregnancy`, `OBITOGRAV`; `puerperium`, `OBITOPUERP`. Seja $c$ a
/// causa básica, $G$ "morte na gravidez, parto, aborto ou até 42 dias depois" e $T$ "morte fora
/// desse período":
///
/// $$M = \begin{cases}
/// 1 & c \in \text{O00–O95} \cup \text{O98–O99} \\
/// \lnot T \lor G & c \in \{\text{A34}, \text{F53}, \text{M83.0}\} \\
/// G & c \in \{\text{B20–B24}, \text{D39.2}, \text{E23.0}\} \\
/// 0 & \text{caso contrário}
/// \end{cases}$$
///
/// As mortes maternas tardias (O96) e por sequela (O97) ficam fora, por definição da razão.
///
/// Referências: CONASS, *Nota Técnica 8 – Vigilância da Mortalidade Materna*; Portaria
/// GM/MS 1.119/2008.
#[must_use]
pub fn is_maternal_death(
    cause: &str,
    moment: Option<&str>,
    pregnancy: Option<&str>,
    puerperium: Option<&str>,
) -> bool {
    let within_42_days = matches!(moment, Some("1" | "2" | "3" | "4"))
        || pregnancy == Some("1")
        || puerperium == Some("1");
    let outside = matches!(moment, Some("5" | "8")) || matches!(puerperium, Some("2" | "3"));
    match cause.get(..3).unwrap_or_default() {
        "O96" | "O97" => false,
        category if category.starts_with('O') => true,
        "A34" | "F53" => within_42_days || !outside,
        "M83" if cause == "M830" => within_42_days || !outside,
        "B20" | "B21" | "B22" | "B23" | "B24" => within_42_days,
        _ => matches!(cause, "D392" | "E230") && within_42_days,
    }
}

/// Adaptador SPI para o SIM (Mortalidade Geral) do DATASUS.
///
/// Cobre a partir de 1996, quando a causa passou a ser codificada na CID-10.
#[derive(Debug, Default, Clone)]
pub struct SimDataSource;

impl SimDataSource {
    /// Cria uma nova instância de `SimDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn locator(params: &DataQueryParams, folder: &str) -> Result<String, PortError> {
        Ok(format!(
            "ftp://ftp.datasus.gov.br/dissemin/publicos/SIM/{folder}/DORES/DO{}{}.dbc",
            uf_or_br(params)?,
            params.year
        ))
    }

    /// Harmoniza o `RecordBatch` extraído do DBF bruto para o schema canônico de mortalidade.
    pub fn harmonize_batch(&self, raw: &RecordBatch) -> Result<RecordBatch, PortError> {
        require_columns(
            raw,
            "SIM",
            &["CODMUNRES", "DTOBITO", "CAUSABAS", "IDADE", "SEXO"],
        )?;
        let n = raw.num_rows();
        let age: ArrayRef =
            Arc::new(UInt16Array::from_iter((0..n).map(|i| {
                get_str_value(raw, "IDADE", i).and_then(decode_sim_age)
            })));
        let maternal: ArrayRef = Arc::new(BooleanArray::from_iter((0..n).map(|i| {
            Some(is_maternal_death(
                get_code(raw, "CAUSABAS", i)?,
                get_code(raw, "TPMORTEOCO", i),
                get_code(raw, "OBITOGRAV", i),
                get_code(raw, "OBITOPUERP", i),
            ))
        })));

        canonical_batch(
            self.target_schema(),
            vec![
                build_code_opt_col(raw, &["NUMERODO", "CONTADOR"], n),
                build_constant_str_col("BRA", n),
                build_ibge_opt_col(raw, "CODMUNRES", n),
                build_null_col(&DataType::UInt64, n),
                build_date32_opt_col(raw, "DTOBITO", n),
                build_code_opt_col(raw, &["CAUSABAS"], n),
                build_null_col(&DataType::Utf8, n),
                age,
                build_sex_col(raw, "SEXO", n),
                build_race_col(raw, "RACACOR", n),
                maternal,
            ],
        )
    }
}

#[async_trait]
impl HealthDataSourceSPI for SimDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "datasus.sim",
            display_name: "Sistema de Informações sobre Mortalidade (SIM/DATASUS)",
            maintaining_agency: "Ministério da Saúde (Brasil)",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".to_string(),
            },
            category: SourceCategory::VitalStatistics,
            temporal_resolution: "Diária / Anual",
            spatial_resolution: "Municipal (IBGE 7 dígitos)",
            supported_years: 1996..=current_year(),
            requires_authentication: false,
        }
    }

    fn maturity(&self) -> SourceMaturity {
        SourceMaturity::Stable
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_mortality_schema()
    }

    /// Endereço do dado final. O ano ainda aberto fica em `PRELIM`.
    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        Self::locator(params, "CID10")
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        ensure_supported_year(&self.metadata(), params.year)?;
        let (_, bytes) = fetch_final_or_preliminary(
            context,
            self.resolve_locator(params)?,
            Self::locator(params, "PRELIM")?,
        )
        .await?;
        let dbf = context.decompressor.decompress(&bytes)?;
        let raw = DbfDecoder::new().decode_columns(&dbf, &COLUMNS, None)?;
        Ok(vec![self.harmonize_batch(&raw)?])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_maternal_death_rule() {
        let rule = is_maternal_death;
        assert!(rule("O149", Some("8"), Some("2"), Some("3"))); // capítulo XV conta sempre
        assert!(!rule("O961", Some("5"), None, None)); // tardia
        assert!(!rule("O970", None, None, None)); // sequela
        assert!(rule("F530", None, None, None)); // sem informação do período
        assert!(rule("M830", Some("9"), None, Some("9")));
        assert!(!rule("M831", Some("4"), None, None));
        assert!(!rule("A34", Some("5"), None, None));
        assert!(rule("B207", Some("1"), None, None));
        assert!(!rule("B207", None, None, None)); // exige gravidez ou puerpério
        assert!(rule("D392", None, None, Some("1")));
        assert!(!rule("E230", Some("9"), None, None));
        assert!(!rule("I219", Some("1"), Some("1"), None));
        assert!(!rule("", None, None, None));
    }
}
