// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI da Rede Global de Monitoramento da Qualidade do Ar (OpenAQ).

use std::sync::Arc;

use arrow::array::{
    Array, ArrayRef, Float32Builder, Float64Builder, Int64Array, StringArray, StringBuilder,
    TimestampSecondBuilder, UInt64Builder,
};
use arrow::datatypes::Schema;
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;
use chrono::DateTime;

use crate::decoders::json::JsonOdataDecoder;
use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMaturity, SourceMetadata,
};
use crate::domain::spatial::coord_to_h3_index;
use crate::sources::datasus::helpers::{get_float32_value, get_float64_value, get_str_value};

/// Adaptador SPI para a plataforma OpenAQ (Qualidade do Ar Global).
#[derive(Debug, Default, Clone)]
pub struct OpenAqDataSource;

impl OpenAqDataSource {
    /// Cria uma nova instância de `OpenAqDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn normalize_country_iso3(raw: &str) -> String {
        match raw.trim().to_uppercase().as_str() {
            "BR" => "BRA".to_string(),
            "US" => "USA".to_string(),
            "GB" | "UK" => "GBR".to_string(),
            "AR" => "ARG".to_string(),
            "CL" => "CHL".to_string(),
            "CO" => "COL".to_string(),
            "MX" => "MEX".to_string(),
            "PT" => "PRT".to_string(),
            "ES" => "ESP".to_string(),
            "FR" => "FRA".to_string(),
            "DE" => "DEU".to_string(),
            other => other.to_string(),
        }
    }

    fn get_string_or_int(batch: &RecordBatch, col_name: &str, row: usize) -> Option<String> {
        let idx = batch.schema().index_of(col_name).ok()?;
        let col = batch.column(idx);
        if let Some(s) = col.as_any().downcast_ref::<StringArray>() {
            s.is_valid(row).then(|| s.value(row).trim().to_string())
        } else if let Some(n) = col.as_any().downcast_ref::<Int64Array>() {
            n.is_valid(row).then(|| n.value(row).to_string())
        } else {
            None
        }
    }

    /// Harmoniza o lote OpenAQ (`{"results": [...]}`) para o schema canônico de qualidade do ar.
    pub fn harmonize_batch(&self, raw_batch: &RecordBatch) -> Result<RecordBatch, PortError> {
        let num_rows = raw_batch.num_rows();
        let target_schema = CanonicalSchemas::canonical_openaq_schema();

        let mut id_builder = StringBuilder::with_capacity(num_rows, num_rows * 16);
        let mut loc_builder = StringBuilder::with_capacity(num_rows, num_rows * 24);
        let mut country_builder = StringBuilder::with_capacity(num_rows, num_rows * 3);
        let mut h3_builder = UInt64Builder::with_capacity(num_rows);
        let mut ts_builder = TimestampSecondBuilder::with_capacity(num_rows);
        let mut pol_builder = StringBuilder::with_capacity(num_rows, num_rows * 6);
        let mut val_builder = Float32Builder::with_capacity(num_rows);
        let mut lat_builder = Float64Builder::with_capacity(num_rows);
        let mut lon_builder = Float64Builder::with_capacity(num_rows);

        for i in 0..num_rows {
            let id = Self::get_string_or_int(raw_batch, "measurement_id", i)
                .or_else(|| Self::get_string_or_int(raw_batch, "id", i))
                .or_else(|| Self::get_string_or_int(raw_batch, "locationId", i))
                .unwrap_or_else(|| format!("OPENAQ_{i}"));
            id_builder.append_value(id);

            let location = get_str_value(raw_batch, "location", i)
                .or_else(|| get_str_value(raw_batch, "location_name", i))
                .ok_or_else(|| {
                    PortError::TabularDecodeError(format!(
                        "Coluna obrigatória 'location' ausente na linha {i} do OpenAQ"
                    ))
                })?;
            loc_builder.append_value(location);

            let country_raw = get_str_value(raw_batch, "country", i)
                .or_else(|| get_str_value(raw_batch, "country_iso3", i))
                .ok_or_else(|| {
                    PortError::TabularDecodeError(format!(
                        "Coluna obrigatória 'country' ausente na linha {i} do OpenAQ"
                    ))
                })?;
            country_builder.append_value(Self::normalize_country_iso3(country_raw));

            let ts_str = get_str_value(raw_batch, "date.utc", i)
                .or_else(|| get_str_value(raw_batch, "datetime", i))
                .or_else(|| get_str_value(raw_batch, "timestamp_utc", i))
                .ok_or_else(|| {
                    PortError::TabularDecodeError(format!(
                        "Coluna obrigatória de timestamp ('date.utc') ausente na linha {i} do OpenAQ"
                    ))
                })?;
            let parsed_ts = DateTime::parse_from_rfc3339(ts_str).map_err(|e| {
                PortError::TabularDecodeError(format!(
                    "Timestamp RFC3339 inválido '{ts_str}' na linha {i} do OpenAQ: {e}"
                ))
            })?;
            ts_builder.append_value(parsed_ts.timestamp());

            let pollutant = get_str_value(raw_batch, "parameter", i)
                .or_else(|| get_str_value(raw_batch, "pollutant", i))
                .ok_or_else(|| {
                    PortError::TabularDecodeError(format!(
                        "Coluna obrigatória 'parameter' ausente na linha {i} do OpenAQ"
                    ))
                })?;
            pol_builder.append_value(pollutant);

            let value = get_float32_value(raw_batch, "value", i)
                .or_else(|| get_float32_value(raw_batch, "value_micrograms_m3", i))
                .ok_or_else(|| {
                    PortError::TabularDecodeError(format!(
                        "Coluna obrigatória 'value' ausente na linha {i} do OpenAQ"
                    ))
                })?;
            val_builder.append_value(value);

            let lat = get_float64_value(raw_batch, "coordinates.latitude", i)
                .or_else(|| get_float64_value(raw_batch, "latitude", i))
                .ok_or_else(|| {
                    PortError::TabularDecodeError(format!(
                        "Coluna obrigatória 'coordinates.latitude' ausente na linha {i} do OpenAQ"
                    ))
                })?;
            let lon = get_float64_value(raw_batch, "coordinates.longitude", i)
                .or_else(|| get_float64_value(raw_batch, "longitude", i))
                .ok_or_else(|| {
                    PortError::TabularDecodeError(format!(
                        "Coluna obrigatória 'coordinates.longitude' ausente na linha {i} do OpenAQ"
                    ))
                })?;
            lat_builder.append_value(lat);
            lon_builder.append_value(lon);

            if let Ok(h3) = coord_to_h3_index(lat, lon, 8) {
                h3_builder.append_value(h3);
            } else {
                h3_builder.append_null();
            }
        }

        let cols: Vec<ArrayRef> = vec![
            Arc::new(id_builder.finish()),
            Arc::new(loc_builder.finish()),
            Arc::new(country_builder.finish()),
            Arc::new(h3_builder.finish()),
            Arc::new(ts_builder.finish().with_timezone("UTC")),
            Arc::new(pol_builder.finish()),
            Arc::new(val_builder.finish()),
            Arc::new(lat_builder.finish()),
            Arc::new(lon_builder.finish()),
        ];

        RecordBatch::try_new(target_schema, cols)
            .map_err(|e| PortError::TransformationError(e.to_string()))
    }
}

#[async_trait]
impl HealthDataSourceSPI for OpenAqDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "global.openaq",
            display_name: "OpenAQ Global Air Quality Monitoring",
            maintaining_agency: "OpenAQ Community / EPA / EEA",
            scope: GeographicScope::GlobalGrid,
            category: SourceCategory::EnvironmentalPlanetary,
            temporal_resolution: "Horário e Diário",
            spatial_resolution: "Estação Terrestre / Célula H3 Res 8",
            supported_years: 2015..=2026,
            requires_authentication: false,
        }
    }

    fn maturity(&self) -> SourceMaturity {
        SourceMaturity::Stable
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_openaq_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        let country = match &params.scope {
            GeographicScope::National { iso_3166_alpha3 } => iso_3166_alpha3.as_str(),
            _ => "BRA",
        };
        Ok(format!(
            "https://api.openaq.org/v2/measurements?country={country}&year={}",
            params.year
        ))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let uri = self.resolve_locator(params)?;
        let bytes = context.transport.fetch_bytes(&uri).await?;

        let decoder = JsonOdataDecoder::new();
        let raw_batch = decoder.decode_to_record_batch(&bytes)?;
        let harmonized = self.harmonize_batch(&raw_batch)?;

        Ok(vec![harmonized])
    }
}
