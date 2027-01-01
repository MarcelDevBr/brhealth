// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI das estações meteorológicas automáticas do INMET.
//!
//! Dados históricos horários, um ZIP por ano com um CSV por estação, desde 2000.

use std::sync::Arc;

use arrow::datatypes::Schema;
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMaturity, SourceMetadata,
};
use std::io::{Cursor, Read};

use chrono::{NaiveDate, NaiveTime};

use crate::domain::source_spi::with_source_uri;
use crate::domain::spatial::h3::coord_to_h3_index;
use crate::sources::tabular::{
    BatchWriter, Cell, TextEncoding, month_filter, parse_number, row_limit, run_blocking, uf_filter,
};

/// Como reconhecer cada coluna. Os títulos mudam de acentuação e de detalhe entre os anos.
const MEASURES: [&str; 6] = [
    "BULBO SECO",
    "TEMPERATURA MÁXIMA",
    "TEMPERATURA MÍNIMA",
    "UMIDADE RELATIVA DO AR",
    "PRECIPITA",
    "RADIACAO GLOBAL",
];

/// Adaptador SPI para as medições horárias das estações automáticas do INMET.
///
/// Cada linha é uma hora em uma estação. A temperatura média é a do ar na hora cheia; a máxima e a
/// mínima são da hora anterior. Medição ausente fica nula.
#[derive(Debug, Default, Clone)]
pub struct InmetDataSource;

impl InmetDataSource {
    /// Cria uma nova instância de `InmetDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Data `2022/01/01` ou `2018-01-01` e hora `0100 UTC` ou `01:00`, em segundos.
    fn timestamp(date: &str, time: &str) -> Option<i64> {
        let date = NaiveDate::parse_from_str(&date.replace('/', "-"), "%Y-%m-%d").ok()?;
        let digits: String = time.chars().filter(char::is_ascii_digit).collect();
        let time = NaiveTime::parse_from_str(digits.get(..4)?, "%H%M").ok()?;
        Some(date.and_time(time).and_utc().timestamp())
    }

    /// Medição, com -9999 como ausente.
    fn measure(text: Option<&&str>) -> Option<f64> {
        parse_number(text?).filter(|&value| value > -9999.0)
    }

    fn read_station(
        content: &str,
        month: Option<&str>,
        limit: usize,
        writer: &mut BatchWriter,
    ) -> Result<(), PortError> {
        let unexpected =
            |what: &str| PortError::TabularDecodeError(format!("{what} ausente no CSV do INMET"));
        let mut lines = content.lines();
        let (mut station, mut latitude, mut longitude) = (None, None, None);
        let header = loop {
            let line = lines.next().ok_or_else(|| unexpected("Cabeçalho"))?;
            let upper = line.to_uppercase();
            let value = line
                .split_once(';')
                .map_or("", |(_, v)| v.trim_matches(';').trim());
            if upper.starts_with("DATA;") || upper.starts_with("DATA (") {
                break upper;
            } else if upper.starts_with("CODIGO") {
                station = Some(value.to_string());
            } else if upper.starts_with("LATITUDE") {
                latitude = parse_number(value);
            } else if upper.starts_with("LONGITUDE") {
                longitude = parse_number(value);
            }
        };
        let station = station.ok_or_else(|| unexpected("Código da estação"))?;
        let titles: Vec<&str> = header.split(';').collect();
        let mut columns = [0; MEASURES.len()];
        for (column, title) in columns.iter_mut().zip(MEASURES) {
            *column = titles
                .iter()
                .position(|name| name.contains(title))
                .ok_or_else(|| unexpected(title))?;
        }
        let cell = latitude
            .zip(longitude)
            .and_then(|(lat, lon)| coord_to_h3_index(lat, lon, 7).ok());

        for line in lines {
            if writer.rows() >= limit {
                break;
            }
            let fields: Vec<&str> = line.split(';').collect();
            let (Some(date), Some(time)) = (fields.first(), fields.get(1)) else {
                continue;
            };
            if let Some(month) = month {
                let found: String = date.chars().filter(char::is_ascii_digit).take(6).collect();
                if found != month {
                    continue;
                }
            }
            let Some(seconds) = Self::timestamp(date, time) else {
                continue;
            };
            let prefix = [
                station.as_str().into(),
                Cell::Seconds(seconds),
                latitude.into(),
                longitude.into(),
                cell.map_or(Cell::Null, Cell::Index),
            ];
            let measures = columns.map(|column| Self::measure(fields.get(column)).into());
            writer.push(prefix.into_iter().chain(measures))?;
        }
        Ok(())
    }

    fn decode(
        bytes: Vec<u8>,
        uf: Option<&str>,
        month: Option<&str>,
        limit: usize,
        mut writer: BatchWriter,
    ) -> Result<RecordBatch, PortError> {
        let invalid = |e: &dyn std::fmt::Display| {
            PortError::DecompressionError(format!("ZIP do INMET inválido: {e}"))
        };
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| invalid(&e))?;
        for i in 0..zip.len() {
            if writer.rows() >= limit {
                break;
            }
            let mut file = zip.by_index(i).map_err(|e| invalid(&e))?;
            // INMET_{região}_{UF}_{código}_{cidade}_{período}.CSV, às vezes dentro de uma pasta
            let name = file.name().map_err(|e| invalid(&e))?.to_uppercase();
            let name = name.rsplit('/').next().unwrap_or_default();
            if !name.ends_with(".CSV") || uf.is_some_and(|uf| name.split('_').nth(2) != Some(uf)) {
                continue;
            }
            let mut content = Vec::new();
            file.read_to_end(&mut content).map_err(|e| invalid(&e))?;
            Self::read_station(
                &TextEncoding::Latin1.decode(&content),
                month,
                limit,
                &mut writer,
            )?;
        }
        writer.finish()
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
            supported_years: 2000..=2026,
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
        if !self.metadata().supported_years.contains(&params.year) {
            return Err(PortError::ResourceNotFound(format!(
                "O INMET publica estações automáticas a partir de 2000, não de {}",
                params.year
            )));
        }
        Ok(format!(
            "https://portal.inmet.gov.br/uploads/dadoshistoricos/{}.zip",
            params.year
        ))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let uri = self.resolve_locator(params)?;
        let uf = uf_filter(params)?.map(|(sigla, _)| sigla);
        let month = month_filter(params);
        let limit = row_limit(params)?;
        let writer = BatchWriter::new(self.target_schema())?;
        let bytes = context.transport.fetch_bytes(&uri).await?;
        let batch =
            run_blocking(move || Self::decode(bytes, uf, month.as_deref(), limit, writer)).await?;
        Ok(vec![with_source_uri(batch, &uri)?])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_timestamp_formats() {
        // 2022-01-01T01:00Z
        assert_eq!(
            InmetDataSource::timestamp("2022/01/01", "0100 UTC"),
            Some(1_640_998_800)
        );
        assert_eq!(
            InmetDataSource::timestamp("2022-01-01", "01:00"),
            Some(1_640_998_800)
        );
        assert_eq!(InmetDataSource::timestamp("", "0100 UTC"), None);
    }

    #[test]
    fn test_missing_measures() {
        assert_eq!(InmetDataSource::measure(Some(&",4")), Some(0.4));
        assert_eq!(InmetDataSource::measure(Some(&"-9999")), None);
        assert_eq!(InmetDataSource::measure(Some(&"")), None);
        assert_eq!(InmetDataSource::measure(None), None);
    }
}
