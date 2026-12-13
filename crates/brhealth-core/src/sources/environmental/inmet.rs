// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI de Estações Meteorológicas de Superfície (INMET - MAPA).

use std::sync::Arc;

use arrow::array::{
    Array, ArrayRef, Date32Array, Float32Array, Float32Builder, Float64Array, Float64Builder,
    Int64Array, StringArray, StringBuilder, TimestampSecondBuilder, UInt64Builder,
};
use arrow::datatypes::Schema;
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Timelike};

use crate::decoders::csv::CsvDecoder;
use crate::decoders::json::JsonOdataDecoder;
use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMaturity, SourceMetadata,
};
use crate::domain::spatial::coord_to_h3_index;
use crate::sources::datasus::helpers::get_str_value;

/// Adaptador SPI para estações meteorológicas do INMET.
#[derive(Debug, Default, Clone)]
pub struct InmetDataSource;

impl InmetDataSource {
    /// Cria uma nova instância de `InmetDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Extrai um `f64` aceitando separador decimal brasileiro (`,`) ou ponto (`.`).
    fn get_inmet_f64(batch: &RecordBatch, col_name: &str, row: usize) -> Option<f64> {
        let idx = batch.schema().index_of(col_name).ok()?;
        let col = batch.column(idx);
        if let Some(c) = col.as_any().downcast_ref::<Float64Array>() {
            c.is_valid(row).then(|| c.value(row))
        } else if let Some(c) = col.as_any().downcast_ref::<Float32Array>() {
            c.is_valid(row).then(|| f64::from(c.value(row)))
        } else if let Some(c) = col.as_any().downcast_ref::<Int64Array>() {
            c.is_valid(row).then(|| c.value(row) as f64)
        } else if let Some(c) = col.as_any().downcast_ref::<StringArray>() {
            if !c.is_valid(row) {
                return None;
            }
            let raw = c.value(row).trim();
            if raw.is_empty() {
                return None;
            }
            raw.replace(',', ".").parse::<f64>().ok()
        } else {
            None
        }
    }

    fn get_inmet_f32(batch: &RecordBatch, col_name: &str, row: usize) -> Option<f32> {
        Self::get_inmet_f64(batch, col_name, row).map(|v| v as f32)
    }

    /// Faz parse de data/hora INMET (`DT_MEDICAO` + opcional `HR_MEDICAO`) sem valores fictícios.
    fn parse_inmet_timestamp_utc(batch: &RecordBatch, row: usize) -> Option<i64> {
        // Suporte a coluna já inferida como Date32 pelo Arrow CsvReader
        if let Ok(idx) = batch.schema().index_of("DT_MEDICAO") {
            let col = batch.column(idx);
            if let Some(d32) = col.as_any().downcast_ref::<Date32Array>() {
                if d32.is_valid(row) {
                    let days = i64::from(d32.value(row));
                    let base_secs = days * 86_400;
                    let extra_secs = Self::parse_hour_offset_secs(batch, row).unwrap_or(0);
                    return Some(base_secs + extra_secs);
                }
                return None;
            }
        }

        let raw_date = get_str_value(batch, "DT_MEDICAO", row)
            .or_else(|| get_str_value(batch, "DATA", row))
            .or_else(|| get_str_value(batch, "timestamp_utc", row))?;

        if raw_date.is_empty() {
            return None;
        }

        if let Ok(dt) = DateTime::parse_from_rfc3339(raw_date) {
            return Some(dt.timestamp());
        }
        if let Ok(ndt) = NaiveDateTime::parse_from_str(raw_date, "%Y-%m-%d %H:%M:%S") {
            return Some(ndt.and_utc().timestamp());
        }

        let date = NaiveDate::parse_from_str(raw_date, "%Y-%m-%d")
            .or_else(|_| NaiveDate::parse_from_str(raw_date, "%Y/%m/%d"))
            .or_else(|_| NaiveDate::parse_from_str(raw_date, "%d/%m/%Y"))
            .ok()?;

        let time = Self::parse_hour_time(batch, row).unwrap_or_default();
        Some(date.and_time(time).and_utc().timestamp())
    }

    fn parse_hour_time(batch: &RecordBatch, row: usize) -> Option<NaiveTime> {
        let raw_hr = get_str_value(batch, "HR_MEDICAO", row)
            .or_else(|| get_str_value(batch, "HORA_UTC", row))?;
        let cleaned = raw_hr.trim().trim_end_matches("UTC").trim();
        if let Ok(t) = NaiveTime::parse_from_str(cleaned, "%H:%M:%S") {
            return Some(t);
        }
        if let Ok(t) = NaiveTime::parse_from_str(cleaned, "%H:%M") {
            return Some(t);
        }
        if cleaned.len() == 4
            && let (Ok(h), Ok(m)) = (cleaned[0..2].parse::<u32>(), cleaned[2..4].parse::<u32>())
        {
            return NaiveTime::from_hms_opt(h, m, 0);
        }
        None
    }

    fn parse_hour_offset_secs(batch: &RecordBatch, row: usize) -> Option<i64> {
        let t = Self::parse_hour_time(batch, row)?;
        Some(i64::from(t.num_seconds_from_midnight()))
    }

    fn decode_payload(raw_bytes: &[u8]) -> Result<RecordBatch, PortError> {
        let stripped = raw_bytes
            .strip_prefix(&[0xEF, 0xBB, 0xBF])
            .unwrap_or(raw_bytes);
        if stripped.is_empty() {
            return Err(PortError::TabularDecodeError(
                "Payload INMET vazio".to_string(),
            ));
        }

        let first_non_ws = stripped.iter().copied().find(|b| !b.is_ascii_whitespace());

        if matches!(first_non_ws, Some(b'{' | b'[')) {
            JsonOdataDecoder::new().decode_to_record_batch(raw_bytes)
        } else {
            CsvDecoder::new().decode_to_record_batch(raw_bytes)
        }
    }

    /// Harmoniza o lote de medições climáticas para o schema canônico de clima.
    ///
    /// Preserva estritamente valores nulos para timestamp, latitude, longitude e H3
    /// quando ausentes nos dados brutos, sem injeção de coordenadas ou datas fictícias.
    pub fn harmonize_batch(&self, raw_batch: &RecordBatch) -> Result<RecordBatch, PortError> {
        let num_rows = raw_batch.num_rows();
        let target_schema = CanonicalSchemas::canonical_climate_schema();

        // 1. station_or_grid_id (CD_ESTACAO)
        let mut id_builder = StringBuilder::with_capacity(num_rows, num_rows * 8);
        for i in 0..num_rows {
            let id = get_str_value(raw_batch, "CD_ESTACAO", i)
                .or_else(|| get_str_value(raw_batch, "ESTACAO", i))
                .ok_or_else(|| {
                    PortError::TabularDecodeError(format!(
                        "Coluna obrigatória 'CD_ESTACAO' ausente na linha {i} do INMET"
                    ))
                })?;
            id_builder.append_value(id);
        }
        let id_col: ArrayRef = Arc::new(id_builder.finish());

        // 2. timestamp_utc (DT_MEDICAO + opcional HR_MEDICAO — preserva null se ausente)
        let mut ts_builder = TimestampSecondBuilder::with_capacity(num_rows);
        for i in 0..num_rows {
            if let Some(ts) = Self::parse_inmet_timestamp_utc(raw_batch, i) {
                ts_builder.append_value(ts);
            } else {
                ts_builder.append_null();
            }
        }
        let ts_col: ArrayRef = Arc::new(ts_builder.finish().with_timezone("UTC"));

        // 3, 4, 5. latitude, longitude e h3_index_res7 (preserva nulls estritamente)
        let mut lat_builder = Float64Builder::with_capacity(num_rows);
        let mut lon_builder = Float64Builder::with_capacity(num_rows);
        let mut h3_builder = UInt64Builder::with_capacity(num_rows);
        for i in 0..num_rows {
            let lat = Self::get_inmet_f64(raw_batch, "VL_LATITUDE", i)
                .or_else(|| Self::get_inmet_f64(raw_batch, "LATITUDE", i));
            let lon = Self::get_inmet_f64(raw_batch, "VL_LONGITUDE", i)
                .or_else(|| Self::get_inmet_f64(raw_batch, "LONGITUDE", i));

            match lat {
                Some(v) => lat_builder.append_value(v),
                None => lat_builder.append_null(),
            }
            match lon {
                Some(v) => lon_builder.append_value(v),
                None => lon_builder.append_null(),
            }
            match (lat, lon) {
                (Some(la), Some(lo)) => {
                    if let Ok(h3) = coord_to_h3_index(la, lo, 7) {
                        h3_builder.append_value(h3);
                    } else {
                        h3_builder.append_null();
                    }
                }
                _ => h3_builder.append_null(),
            }
        }
        let lat_col: ArrayRef = Arc::new(lat_builder.finish());
        let lon_col: ArrayRef = Arc::new(lon_builder.finish());
        let h3_col: ArrayRef = Arc::new(h3_builder.finish());

        // 6. temperature_mean_c (TEM_MED)
        let mut tmed_builder = Float32Builder::with_capacity(num_rows);
        for i in 0..num_rows {
            if let Some(t) = Self::get_inmet_f32(raw_batch, "TEM_MED", i) {
                tmed_builder.append_value(t);
            } else {
                tmed_builder.append_null();
            }
        }
        let tmed_col: ArrayRef = Arc::new(tmed_builder.finish());

        // 7. temperature_max_c (TEM_MAX)
        let mut tmax_builder = Float32Builder::with_capacity(num_rows);
        for i in 0..num_rows {
            if let Some(t) = Self::get_inmet_f32(raw_batch, "TEM_MAX", i) {
                tmax_builder.append_value(t);
            } else {
                tmax_builder.append_null();
            }
        }
        let tmax_col: ArrayRef = Arc::new(tmax_builder.finish());

        // 8. temperature_min_c (TEM_MIN)
        let mut tmin_builder = Float32Builder::with_capacity(num_rows);
        for i in 0..num_rows {
            if let Some(t) = Self::get_inmet_f32(raw_batch, "TEM_MIN", i) {
                tmin_builder.append_value(t);
            } else {
                tmin_builder.append_null();
            }
        }
        let tmin_col: ArrayRef = Arc::new(tmin_builder.finish());

        // 9. relative_humidity_percent (UMD_MED)
        let mut umd_builder = Float32Builder::with_capacity(num_rows);
        for i in 0..num_rows {
            if let Some(u) = Self::get_inmet_f32(raw_batch, "UMD_MED", i) {
                umd_builder.append_value(u);
            } else {
                umd_builder.append_null();
            }
        }
        let umd_col: ArrayRef = Arc::new(umd_builder.finish());

        // 10. precipitation_total_mm (CHUVA)
        let mut chv_builder = Float32Builder::with_capacity(num_rows);
        for i in 0..num_rows {
            if let Some(c) = Self::get_inmet_f32(raw_batch, "CHUVA", i) {
                chv_builder.append_value(c);
            } else {
                chv_builder.append_null();
            }
        }
        let chv_col: ArrayRef = Arc::new(chv_builder.finish());

        // 11. solar_radiation_kj_m2 (RAD_GLO)
        let mut rad_builder = Float32Builder::with_capacity(num_rows);
        for i in 0..num_rows {
            if let Some(r) = Self::get_inmet_f32(raw_batch, "RAD_GLO", i) {
                rad_builder.append_value(r);
            } else {
                rad_builder.append_null();
            }
        }
        let rad_col: ArrayRef = Arc::new(rad_builder.finish());

        RecordBatch::try_new(
            target_schema,
            vec![
                id_col, ts_col, lat_col, lon_col, h3_col, tmed_col, tmax_col, tmin_col, umd_col,
                chv_col, rad_col,
            ],
        )
        .map_err(|e| PortError::TransformationError(e.to_string()))
    }
}

#[async_trait]
impl HealthDataSourceSPI for InmetDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "environmental.inmet",
            display_name: "INMET - Estações Meteorológicas de Superfície",
            maintaining_agency: "Instituto Nacional de Meteorologia (INMET / MAPA)",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::EnvironmentalPlanetary,
            temporal_resolution: "Horária / Diária",
            spatial_resolution: "Estação Meteorológica (Coordenadas WGS84)",
            supported_years: 1961..=2026,
            requires_authentication: false,
        }
    }

    fn maturity(&self) -> SourceMaturity {
        SourceMaturity::Stable
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_climate_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        let year = params.year;
        Ok(format!(
            "https://portal.inmet.gov.br/dadoshistoricos/{year}.csv"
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
