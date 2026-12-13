// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do Censo Demográfico (IBGE).

use std::sync::Arc;

use arrow::array::{
    Array, ArrayRef, Float32Builder, Int64Array, StringArray, StringBuilder, UInt16Builder,
    UInt32Builder, UInt64Builder,
};
use arrow::datatypes::Schema;
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use crate::decoders::csv::CsvDecoder;
use crate::decoders::dbf::DbfDecoder;
use crate::decoders::json::JsonOdataDecoder;
use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMaturity, SourceMetadata,
};
use crate::domain::transforms::ibge::harmonize_ibge_code;
use crate::sources::datasus::helpers::{get_float32_value, get_u16_value, get_u32_value};

/// Adaptador SPI para o Censo Demográfico do IBGE.
#[derive(Debug, Default, Clone)]
pub struct IbgeCensoDataSource;

impl IbgeCensoDataSource {
    /// Cria uma nova instância de `IbgeCensoDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn get_code_as_string(batch: &RecordBatch, col_name: &str, row: usize) -> Option<String> {
        let idx = batch.schema().index_of(col_name).ok()?;
        let col = batch.column(idx);
        if let Some(str_col) = col.as_any().downcast_ref::<StringArray>() {
            str_col
                .is_valid(row)
                .then(|| str_col.value(row).trim().to_string())
                .filter(|s| !s.is_empty())
        } else if let Some(i64_col) = col.as_any().downcast_ref::<Int64Array>() {
            i64_col
                .is_valid(row)
                .then(|| i64_col.value(row).to_string())
        } else {
            None
        }
    }

    /// Verifica se os bytes correspondem a um cabeçalho DBF válido (magic byte + data plausível).
    fn looks_like_dbf(raw_bytes: &[u8]) -> bool {
        raw_bytes.len() >= 32
            && matches!(raw_bytes[0], 0x03 | 0x83 | 0x8B | 0xF5)
            && raw_bytes[1] <= 150
            && (1..=12).contains(&raw_bytes[2])
            && (1..=31).contains(&raw_bytes[3])
    }

    /// Decodifica payload JSON (SIDRA/Agregados), DBF (se magic byte válido) ou CSV.
    fn decode_payload(raw_bytes: &[u8]) -> Result<RecordBatch, PortError> {
        let stripped = raw_bytes
            .strip_prefix(&[0xEF, 0xBB, 0xBF])
            .unwrap_or(raw_bytes);
        if stripped.is_empty() {
            return Err(PortError::TabularDecodeError(
                "Payload IBGE Censo vazio".to_string(),
            ));
        }

        let first_non_ws = stripped.iter().copied().find(|b| !b.is_ascii_whitespace());

        if matches!(first_non_ws, Some(b'{' | b'[')) {
            JsonOdataDecoder::new().decode_to_record_batch(raw_bytes)
        } else if Self::looks_like_dbf(raw_bytes) {
            DbfDecoder::new().decode_to_record_batch(raw_bytes)
        } else {
            CsvDecoder::new().decode_to_record_batch(raw_bytes)
        }
    }

    /// Harmoniza o lote de dados censitários para o schema canônico do Censo IBGE.
    pub fn harmonize_batch(&self, raw_batch: &RecordBatch) -> Result<RecordBatch, PortError> {
        let num_rows = raw_batch.num_rows();
        let target_schema = CanonicalSchemas::canonical_demographic_census_schema();

        // 1. census_sector_id (CD_SETOR, ID_SETOR ou D1C)
        let mut id_builder = StringBuilder::with_capacity(num_rows, num_rows * 15);
        for i in 0..num_rows {
            let id = Self::get_code_as_string(raw_batch, "CD_SETOR", i)
                .or_else(|| Self::get_code_as_string(raw_batch, "ID_SETOR", i))
                .or_else(|| Self::get_code_as_string(raw_batch, "D1C", i))
                .unwrap_or_else(|| format!("SECTOR_{i}"));
            id_builder.append_value(id);
        }
        let sector_col: ArrayRef = Arc::new(id_builder.finish());

        // 2. municipality_code (CD_MUN, CODMUN ou D1C)
        let mut mun_builder = StringBuilder::with_capacity(num_rows, num_rows * 7);
        for i in 0..num_rows {
            let resolved = Self::get_code_as_string(raw_batch, "CD_MUN", i)
                .or_else(|| Self::get_code_as_string(raw_batch, "CODMUN", i))
                .or_else(|| Self::get_code_as_string(raw_batch, "D1C", i))
                .and_then(|m| harmonize_ibge_code(&m).ok())
                .unwrap_or_else(|| "0000000".to_string());
            mun_builder.append_value(resolved);
        }
        let mun_col: ArrayRef = Arc::new(mun_builder.finish());

        // 3. census_year (ANO ou D2C)
        let mut yr_builder = UInt16Builder::with_capacity(num_rows);
        for i in 0..num_rows {
            let yr = get_u16_value(raw_batch, "ANO", i)
                .or_else(|| get_u16_value(raw_batch, "D2C", i))
                .unwrap_or(2022);
            yr_builder.append_value(yr);
        }
        let yr_col: ArrayRef = Arc::new(yr_builder.finish());

        // 4. h3_index_res8
        let mut h3_builder = UInt64Builder::with_capacity(num_rows);
        for _ in 0..num_rows {
            h3_builder.append_null();
        }
        let h3_col: ArrayRef = Arc::new(h3_builder.finish());

        // 5. total_population (V0001, POP_TOT ou V)
        let mut pop_builder = UInt32Builder::with_capacity(num_rows);
        for i in 0..num_rows {
            let pop = get_u32_value(raw_batch, "V0001", i)
                .or_else(|| get_u32_value(raw_batch, "POP_TOT", i))
                .or_else(|| get_u32_value(raw_batch, "V", i))
                .unwrap_or(0);
            pop_builder.append_value(pop);
        }
        let pop_col: ArrayRef = Arc::new(pop_builder.finish());

        // 6. male_population (V0002 ou POP_MASC)
        let mut male_builder = UInt32Builder::with_capacity(num_rows);
        for i in 0..num_rows {
            let male = get_u32_value(raw_batch, "V0002", i)
                .or_else(|| get_u32_value(raw_batch, "POP_MASC", i))
                .unwrap_or(0);
            male_builder.append_value(male);
        }
        let male_col: ArrayRef = Arc::new(male_builder.finish());

        // 7. female_population (V0003 ou POP_FEM)
        let mut fem_builder = UInt32Builder::with_capacity(num_rows);
        for i in 0..num_rows {
            let fem = get_u32_value(raw_batch, "V0003", i)
                .or_else(|| get_u32_value(raw_batch, "POP_FEM", i))
                .unwrap_or(0);
            fem_builder.append_value(fem);
        }
        let fem_col: ArrayRef = Arc::new(fem_builder.finish());

        // 8. total_private_households (V0004 ou DOM_PART)
        let mut dom_builder = UInt32Builder::with_capacity(num_rows);
        for i in 0..num_rows {
            let dom = get_u32_value(raw_batch, "V0004", i)
                .or_else(|| get_u32_value(raw_batch, "DOM_PART", i))
                .unwrap_or(0);
            dom_builder.append_value(dom);
        }
        let dom_col: ArrayRef = Arc::new(dom_builder.finish());

        // 9. median_household_income_brl (V0005 ou RENDA_MED)
        let mut inc_builder = Float32Builder::with_capacity(num_rows);
        for i in 0..num_rows {
            if let Some(inc) = get_float32_value(raw_batch, "V0005", i)
                .or_else(|| get_float32_value(raw_batch, "RENDA_MED", i))
            {
                inc_builder.append_value(inc);
            } else {
                inc_builder.append_null();
            }
        }
        let inc_col: ArrayRef = Arc::new(inc_builder.finish());

        RecordBatch::try_new(
            target_schema,
            vec![
                sector_col, mun_col, yr_col, h3_col, pop_col, male_col, fem_col, dom_col, inc_col,
            ],
        )
        .map_err(|e| PortError::TransformationError(e.to_string()))
    }
}

#[async_trait]
impl HealthDataSourceSPI for IbgeCensoDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "ibge.censo",
            display_name: "IBGE Censo Demográfico",
            maintaining_agency: "Instituto Brasileiro de Geografia e Estatística (IBGE)",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::SocioDemographic,
            temporal_resolution: "Decenal",
            spatial_resolution: "Setor Censitário / Município (IBGE)",
            supported_years: 1970..=2026,
            requires_authentication: false,
        }
    }

    fn maturity(&self) -> SourceMaturity {
        SourceMaturity::Stable
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_demographic_census_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        let uf = params.jurisdiction_code.as_deref().unwrap_or("BR");
        let year = params.year;
        let filename = format!("censo_{}_{}.csv", uf.to_lowercase(), year);

        Ok(format!(
            "https://ftp.ibge.gov.br/Censos/Censo_Demografico_{year}/Resultados/{filename}"
        ))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let locator = self.resolve_locator(params)?;
        let raw_bytes = context.transport.fetch_bytes(&locator).await?;

        let raw_batch = Self::decode_payload(&raw_bytes)?;
        let harmonized = self.harmonize_batch(&raw_batch)?;

        Ok(vec![harmonized])
    }
}
