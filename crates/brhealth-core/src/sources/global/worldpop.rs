// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do WorldPop: população estimada em grade de 1 km.

use std::sync::Arc;

use arrow::datatypes::Schema;
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMetadata,
};
use crate::domain::spatial::h3::coord_to_h3_index;
use crate::sources::tabular::{
    BatchWriter, Cell, CsvTable, TextEncoding, ZipEntry, read_remote, row_limit,
};

/// Raio médio da Terra, em km.
const EARTH_RADIUS_KM: f64 = 6_371.008_8;
/// Lado da célula, em graus (30 segundos de arco).
const CELL_DEGREES: f64 = 1.0 / 120.0;

/// Adaptador SPI para a população em grade de 1 km do WorldPop, de 2000 a 2020.
///
/// Cada linha é uma célula de 30 segundos de arco. A densidade usa a área da célula na esfera:
///
/// $$A = \\left(R \\cdot \\frac{\\pi}{180} \\cdot \\frac{1}{120}\\right)^2 \\cos\\varphi$$
///
/// O Brasil tem cerca de 10 milhões de células; `row_limit` serve para amostras.
#[derive(Debug, Default, Clone)]
pub struct WorldPopDataSource;

impl WorldPopDataSource {
    /// Cria uma nova instância de `WorldPopDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn cell_area_km2(latitude: f64) -> f64 {
        let side = EARTH_RADIUS_KM * CELL_DEGREES.to_radians();
        side * side * latitude.to_radians().cos()
    }

    /// País em ISO 3166-1 alfa-3; o Brasil é o padrão.
    fn country(params: &DataQueryParams) -> Result<String, PortError> {
        let code = params.jurisdiction_code.as_deref().unwrap_or("BRA");
        let code = if code.eq_ignore_ascii_case("BR") {
            "BRA"
        } else {
            code
        };
        if code.len() == 3 && code.bytes().all(|b| b.is_ascii_alphabetic()) {
            return Ok(code.to_uppercase());
        }
        Err(PortError::ValidationError(format!(
            "O WorldPop é organizado por país (ISO de 3 letras), não por '{code}'"
        )))
    }
}

#[async_trait]
impl HealthDataSourceSPI for WorldPopDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "global.worldpop",
            display_name: "WorldPop - High Resolution Population Mapping",
            maintaining_agency: "WorldPop Project / University of Southampton",
            scope: GeographicScope::GlobalGrid,
            category: SourceCategory::SocioDemographic,
            temporal_resolution: "Anual",
            spatial_resolution: "Grade de 1 km / H3 Resolução 8",
            supported_years: 2000..=2020,
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_gridded_population_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        if !self.metadata().supported_years.contains(&params.year) {
            return Err(PortError::ResourceNotFound(format!(
                "O WorldPop publica esta grade de 2000 a 2020, não de {}",
                params.year
            )));
        }
        let country = Self::country(params)?;
        Ok(format!(
            "https://data.worldpop.org/GIS/Population/Global_2000_2020_1km/{year}/{country}/{file}_ppp_{year}_1km_ASCII_XYZ.zip",
            year = params.year,
            file = country.to_lowercase()
        ))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let uri = self.resolve_locator(params)?;
        let country = Self::country(params)?;
        let limit = row_limit(params)?;
        let schema = self.target_schema();
        let year = f64::from(params.year);
        let batch = read_remote(context.transport.as_ref(), &uri, move |reader| {
            let mut table = CsvTable::new(ZipEntry::open(reader)?, b',', TextEncoding::Utf8)?;
            let (x, y, z) = (table.column("X")?, table.column("Y")?, table.column("Z")?);
            let mut writer = BatchWriter::new(schema)?;
            while writer.rows() < limit && table.advance()? {
                let (Some(lon), Some(lat), Some(people)) =
                    (table.number(x), table.number(y), table.number(z))
                else {
                    return Err(PortError::TabularDecodeError(
                        "Célula inválida no arquivo do WorldPop".into(),
                    ));
                };
                writer.push([
                    format!("{lat:.4}_{lon:.4}").into(),
                    country.as_str().into(),
                    Cell::Index(coord_to_h3_index(lat, lon, 8)?),
                    lat.into(),
                    lon.into(),
                    year.into(),
                    people.into(),
                    (people / Self::cell_area_km2(lat)).into(),
                ])?;
            }
            writer.finish()
        })
        .await?;
        Ok(vec![batch])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cell_area() {
        // No equador, 30" de arco medem 0,9266 km
        assert!((WorldPopDataSource::cell_area_km2(0.0) - 0.8586).abs() < 1e-3);
        assert!((WorldPopDataSource::cell_area_km2(60.0) - 0.4293).abs() < 1e-3);
    }
}
