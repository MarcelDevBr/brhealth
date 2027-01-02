// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do Sistema de Informações sobre Nascidos Vivos (SINASC - DATASUS).

use std::sync::Arc;

use arrow::array::{ArrayRef, BooleanArray, StringArray, UInt16Array};
use arrow::datatypes::{DataType, Schema};
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use super::helpers::{
    build_code_opt_col, build_constant_str_col, build_date32_opt_col, build_ibge_opt_col,
    build_null_col, build_race_col, build_sex_col, build_u8_max_col, canonical_batch,
    ensure_supported_year, fetch_final_or_preliminary, get_str_value, get_u16_value,
    require_columns, uf_or_br,
};
use crate::decoders::dbf::DbfDecoder;
use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMaturity, SourceMetadata, current_year,
};

const COLUMNS: [&str; 13] = [
    "CONTADOR",
    "NUMERODN", // só em arquivos antigos; os atuais não identificam a declaração
    "CODMUNRES",
    "DTNASC",
    "PESO",
    "SEMAGESTAC",
    "APGAR1",
    "APGAR5",
    "SEXO",
    "RACACOR",
    "IDADEMAE",
    "PARTO",
    "IDANOMAL",
];

/// Adaptador SPI para o SINASC (Nascidos Vivos) do DATASUS.
#[derive(Debug, Default, Clone)]
pub struct SinascDataSource;

impl SinascDataSource {
    /// Cria uma nova instância de `SinascDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn locator(params: &DataQueryParams, folder: &str) -> Result<String, PortError> {
        Ok(format!(
            "ftp://ftp.datasus.gov.br/dissemin/publicos/SINASC/{folder}/DNRES/DN{}{}.dbc",
            uf_or_br(params)?,
            params.year
        ))
    }

    /// Harmoniza o `RecordBatch` extraído do DBF bruto para o schema canônico de nascidos vivos.
    ///
    /// Os códigos de "ignorado" (`99` em Apgar, semanas e idade, `9999` e `0000` em peso, `9` em
    /// parto e anomalia) viram nulo.
    pub fn harmonize_batch(&self, raw: &RecordBatch) -> Result<RecordBatch, PortError> {
        require_columns(raw, "SINASC", &["CODMUNRES", "DTNASC", "PESO", "SEXO"])?;
        let n = raw.num_rows();
        let weight: ArrayRef =
            Arc::new(UInt16Array::from_iter((0..n).map(|i| {
                get_u16_value(raw, "PESO", i).filter(|grams| (1..9999).contains(grams))
            })));
        let delivery: ArrayRef = Arc::new(StringArray::from_iter((0..n).map(
            |i| match get_str_value(raw, "PARTO", i)? {
                "1" => Some("Vaginal"),
                "2" => Some("Cesáreo"),
                _ => None,
            },
        )));
        let anomaly: ArrayRef = Arc::new(BooleanArray::from_iter((0..n).map(
            |i| match get_str_value(raw, "IDANOMAL", i)? {
                "1" => Some(true),
                "2" => Some(false),
                _ => None,
            },
        )));

        canonical_batch(
            self.target_schema(),
            vec![
                build_code_opt_col(raw, &["NUMERODN", "CONTADOR"], n),
                build_constant_str_col("BRA", n),
                build_ibge_opt_col(raw, "CODMUNRES", n),
                build_null_col(&DataType::UInt64, n),
                build_date32_opt_col(raw, "DTNASC", n),
                weight,
                build_u8_max_col(raw, "SEMAGESTAC", 98, n),
                build_u8_max_col(raw, "APGAR1", 10, n),
                build_u8_max_col(raw, "APGAR5", 10, n),
                build_sex_col(raw, "SEXO", n),
                build_race_col(raw, "RACACOR", n),
                build_u8_max_col(raw, "IDADEMAE", 98, n),
                delivery,
                anomaly,
            ],
        )
    }
}

#[async_trait]
impl HealthDataSourceSPI for SinascDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "datasus.sinasc",
            display_name: "Sistema de Informações sobre Nascidos Vivos (SINASC/DATASUS)",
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
        CanonicalSchemas::canonical_birth_schema()
    }

    /// Endereço do dado final. O ano ainda aberto fica em `PRELIM`.
    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        Self::locator(params, "1996_/Dados")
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
