// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI da reanálise climática ERA5 (Copernicus / ECMWF).
//!
//! Lê o ERA5 pela API pública do Open-Meteo, que dispensa a chave do Copernicus.

use std::sync::Arc;

use arrow::datatypes::Schema;
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMetadata, current_year,
};
use chrono::{Days, Months, NaiveDate};
use serde::Deserialize;

use crate::domain::spatial::h3::coord_to_h3_index;
use crate::sources::datasus::helpers::parse_iso_date;
use crate::sources::tabular::{BatchWriter, Cell, row_limit, uf_filter};

/// Coordenadas da sede das capitais: UF, latitude e longitude.
const CAPITALS: [(&str, f64, f64); 27] = [
    ("AC", -9.97, -67.81),
    ("AL", -9.67, -35.74),
    ("AM", -3.12, -60.02),
    ("AP", 0.03, -51.07),
    ("BA", -12.97, -38.50),
    ("CE", -3.72, -38.54),
    ("DF", -15.78, -47.93),
    ("ES", -20.32, -40.34),
    ("GO", -16.68, -49.25),
    ("MA", -2.53, -44.30),
    ("MG", -19.92, -43.94),
    ("MS", -20.44, -54.65),
    ("MT", -15.60, -56.10),
    ("PA", -1.46, -48.50),
    ("PB", -7.12, -34.86),
    ("PE", -8.05, -34.88),
    ("PI", -5.09, -42.80),
    ("PR", -25.43, -49.27),
    ("RJ", -22.90, -43.21),
    ("RN", -5.79, -35.21),
    ("RO", -8.76, -63.90),
    ("RR", 2.82, -60.67),
    ("RS", -30.03, -51.23),
    ("SC", -27.60, -48.55),
    ("SE", -10.91, -37.07),
    ("SP", -23.55, -46.63),
    ("TO", -10.17, -48.33),
];

const SECONDS_PER_DAY: i64 = 86_400;

#[derive(Deserialize)]
struct Point {
    latitude: f64,
    longitude: f64,
    daily: Daily,
}

#[derive(Deserialize)]
struct Daily {
    time: Vec<String>,
    temperature_2m_mean: Vec<Option<f64>>,
    temperature_2m_max: Vec<Option<f64>>,
    temperature_2m_min: Vec<Option<f64>>,
    relative_humidity_2m_mean: Vec<Option<f64>>,
    precipitation_sum: Vec<Option<f64>>,
    shortwave_radiation_sum: Vec<Option<f64>>,
}

/// A API devolve um objeto para um ponto e uma lista para vários.
#[derive(Deserialize)]
#[serde(untagged)]
enum Answer {
    One(Box<Point>),
    Many(Vec<Point>),
}

/// Adaptador SPI para os valores diários do ERA5 em um ou mais pontos.
///
/// Sem coordenadas, usa as capitais: a da UF pedida ou as 27. Com os filtros `latitude` e
/// `longitude`, usa aquele ponto, em qualquer lugar do mundo. Os valores são da célula da grade
/// (cerca de 25 km), não de uma estação, e os dias seguem o horário UTC.
///
/// O Open-Meteo redistribui os dados sob CC BY 4.0 e restringe o uso gratuito a fins não comerciais.
#[derive(Debug, Default, Clone)]
pub struct Era5DataSource;

impl Era5DataSource {
    /// Cria uma nova instância de `Era5DataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn points(params: &DataQueryParams) -> Result<Vec<(f64, f64)>, PortError> {
        let coordinate = |name: &str, max: f64| -> Result<Option<f64>, PortError> {
            let Some(text) = params.extra_filters.get(name) else {
                return Ok(None);
            };
            text.parse()
                .ok()
                .filter(|value: &f64| value.abs() <= max)
                .map(Some)
                .ok_or_else(|| PortError::ValidationError(format!("'{name}' inválida: '{text}'")))
        };
        match (
            coordinate("latitude", 90.0)?,
            coordinate("longitude", 180.0)?,
        ) {
            (Some(latitude), Some(longitude)) => Ok(vec![(latitude, longitude)]),
            (None, None) => {
                let uf = uf_filter(params)?;
                Ok(CAPITALS
                    .iter()
                    .filter(|(sigla, ..)| uf.is_none_or(|(wanted, _)| *sigla == wanted))
                    .map(|&(_, latitude, longitude)| (latitude, longitude))
                    .collect())
            }
            _ => Err(PortError::ValidationError(
                "Informe 'latitude' e 'longitude' juntas".into(),
            )),
        }
    }

    fn decode(
        payload: &[u8],
        limit: usize,
        mut writer: BatchWriter,
    ) -> Result<RecordBatch, PortError> {
        let answer: Answer = serde_json::from_slice(payload)
            .map_err(|e| PortError::TabularDecodeError(format!("Resposta inesperada: {e}")))?;
        let points = match answer {
            Answer::One(point) => vec![*point],
            Answer::Many(points) => points,
        };
        for point in points {
            let (lat, lon) = (point.latitude, point.longitude);
            let id = format!("ERA5_{lat:.2}_{lon:.2}");
            let h3 = coord_to_h3_index(lat, lon, 7).ok();
            let daily = point.daily;
            for (i, day) in daily.time.iter().enumerate() {
                if writer.rows() >= limit {
                    break;
                }
                let value = |series: &[Option<f64>]| series.get(i).copied().flatten();
                // MJ/m² para kJ/m²
                let radiation = value(&daily.shortwave_radiation_sum).map(|mj| mj * 1000.0);
                writer.push([
                    id.as_str().into(),
                    parse_iso_date(day).map_or(Cell::Null, |days| {
                        Cell::Seconds(i64::from(days) * SECONDS_PER_DAY)
                    }),
                    lat.into(),
                    lon.into(),
                    h3.map_or(Cell::Null, Cell::Index),
                    value(&daily.temperature_2m_mean).into(),
                    value(&daily.temperature_2m_max).into(),
                    value(&daily.temperature_2m_min).into(),
                    value(&daily.relative_humidity_2m_mean).into(),
                    value(&daily.precipitation_sum).into(),
                    radiation.into(),
                ])?;
            }
        }
        writer.finish()
    }
}

#[async_trait]
impl HealthDataSourceSPI for Era5DataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "global.copernicus_era5",
            display_name: "Copernicus ERA5 Reanalysis (via Open-Meteo)",
            maintaining_agency: "European Centre for Medium-Range Weather Forecasts (ECMWF)",
            scope: GeographicScope::GlobalGrid,
            category: SourceCategory::EnvironmentalPlanetary,
            temporal_resolution: "Diária",
            spatial_resolution: "Grade de 0,25° / H3 Resolução 7",
            supported_years: 1940..=current_year(),
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_climate_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        let (first, last) = match params.month {
            None => (
                format!("{}-01-01", params.year),
                format!("{}-12-31", params.year),
            ),
            Some(month) => {
                let first = NaiveDate::from_ymd_opt(i32::from(params.year), u32::from(month), 1)
                    .ok_or_else(|| PortError::ValidationError(format!("Mês inválido: {month}")))?;
                let last = first + Months::new(1) - Days::new(1);
                (first.to_string(), last.to_string())
            }
        };
        let points = Self::points(params)?;
        let join = |values: Vec<String>| values.join(",");
        let latitudes = join(points.iter().map(|(lat, _)| lat.to_string()).collect());
        let longitudes = join(points.iter().map(|(_, lon)| lon.to_string()).collect());
        // Sem isto, o Open-Meteo corrige a temperatura pela altitude do ponto pedido
        let elevations = join(vec!["nan".to_string(); points.len()]);
        Ok(format!(
            "https://archive-api.open-meteo.com/v1/archive?latitude={latitudes}&longitude={longitudes}&elevation={elevations}&start_date={first}&end_date={last}&models=era5&timezone=GMT&daily=temperature_2m_mean,temperature_2m_max,temperature_2m_min,relative_humidity_2m_mean,precipitation_sum,shortwave_radiation_sum"
        ))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let uri = self.resolve_locator(params)?;
        let payload = context.transport.fetch_bytes(&uri).await?;
        let writer = BatchWriter::new(self.target_schema())?;
        let batch = Self::decode(&payload, row_limit(params)?, writer)?;
        Ok(vec![batch])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(uf: Option<&str>) -> DataQueryParams {
        DataQueryParams {
            scope: GeographicScope::GlobalGrid,
            jurisdiction_code: uf.map(Into::into),
            year: 2024,
            month: Some(2),
            extra_filters: Default::default(),
            as_of_snapshot: None,
        }
    }

    #[test]
    fn test_points_and_period() {
        assert_eq!(Era5DataSource::points(&params(None)).unwrap().len(), 27);
        let mut one = params(Some("AC"));
        assert_eq!(Era5DataSource::points(&one).unwrap(), [(-9.97, -67.81)]);
        let uri = Era5DataSource::new().resolve_locator(&one).unwrap();
        assert!(uri.contains("start_date=2024-02-01&end_date=2024-02-29"));

        one.extra_filters.insert("latitude".into(), "48.85".into());
        assert!(Era5DataSource::points(&one).is_err(), "falta a longitude");
        one.extra_filters.insert("longitude".into(), "2.35".into());
        assert_eq!(Era5DataSource::points(&one).unwrap(), [(48.85, 2.35)]);
    }
}
