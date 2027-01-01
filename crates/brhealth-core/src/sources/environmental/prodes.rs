// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do PRODES (INPE): desmatamento anual por corte raso na Amazônia Legal.

use std::sync::Arc;

use arrow::compute::concat_batches;
use arrow::datatypes::Schema;
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMetadata, with_source_uri,
};
use crate::domain::spatial::h3::coord_to_h3_index;
use crate::sources::datasus::helpers::parse_iso_date;
use crate::sources::tabular::{
    BatchWriter, Cell, CsvTable, TextEncoding, parse_number, read_remote, row_limit, uf_filter,
};

/// Colunas pedidas ao serviço. `geom` é necessária para localizar o polígono.
const COLUMNS: &str = "uuid,state,year,area_km,image_date,geom";

/// Linhas pedidas por vez. O serviço corta qualquer resposta em 50.000, sem avisar.
const PAGE: usize = 50_000;

/// Adaptador SPI para os polígonos de desmatamento do PRODES, do serviço WFS do TerraBrasilis.
///
/// Cada linha é um polígono. Coordenadas são o centro do retângulo que o envolve. O ano do PRODES
/// vai de agosto do ano anterior a julho. O território é a UF, pois a origem não informa o
/// município; o bioma também não é informado e fica nulo.
///
/// A soma das áreas é o incremento mapeado, que difere da taxa anual divulgada pelo INPE.
#[derive(Debug, Default, Clone)]
pub struct ProdesDataSource;

impl ProdesDataSource {
    /// Cria uma nova instância de `ProdesDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Centro do retângulo que envolve um polígono em WKT.
    ///
    /// No Brasil a longitude é sempre menor que a latitude na Amazônia Legal, o que identifica
    /// as duas qualquer que seja a ordem usada pelo serviço.
    fn center(wkt: &str) -> Option<(f64, f64)> {
        let mut bounds: Option<[f64; 4]> = None;
        for point in wkt.split(',') {
            let mut numbers = point
                .split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | 'E')))
                .filter_map(parse_number);
            let (Some(a), Some(b)) = (numbers.next(), numbers.next()) else {
                continue;
            };
            let (lat, lon) = (a.max(b), a.min(b));
            let [south, north, west, east] = bounds.unwrap_or([lat, lat, lon, lon]);
            bounds = Some([south.min(lat), north.max(lat), west.min(lon), east.max(lon)]);
        }
        bounds.map(|[south, north, west, east]| ((south + north) / 2.0, (west + east) / 2.0))
    }

    /// Lê uma página do serviço.
    async fn read_page(
        context: &SourceExecutionContext,
        uri: &str,
        schema: Arc<Schema>,
        year: u16,
        limit: usize,
    ) -> Result<RecordBatch, PortError> {
        read_remote(context.transport.as_ref(), uri, move |reader| {
            let mut table = CsvTable::new(reader, b',', TextEncoding::Utf8)?;
            let id = table.column("UUID")?;
            let state = table.column("STATE")?;
            let area = table.column("AREA_KM")?;
            let date = table.column("IMAGE_DATE")?;
            let geometry = table.column("GEOM")?;

            let mut writer = BatchWriter::new(schema)?;
            while writer.rows() < limit && table.advance()? {
                let center = table.text(geometry).and_then(|wkt| Self::center(&wkt));
                let h3 = center.and_then(|(lat, lon)| coord_to_h3_index(lat, lon, 8).ok());
                writer.push([
                    table.text(id).into(),
                    table.text(state).into(),
                    h3.map_or(Cell::Null, Cell::Index),
                    Cell::Null,
                    Cell::Number(f64::from(year)),
                    table.number(area).into(),
                    center.map(|(lat, _)| lat).into(),
                    center.map(|(_, lon)| lon).into(),
                    table
                        .text(date)
                        .and_then(|text| parse_iso_date(&text))
                        .map_or(Cell::Null, Cell::Days),
                ])?;
            }
            writer.finish()
        })
        .await
    }
}

#[async_trait]
impl HealthDataSourceSPI for ProdesDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "environmental.prodes",
            display_name: "Monitoramento de Desmatamento por Satélite (PRODES / INPE)",
            maintaining_agency: "Instituto Nacional de Pesquisas Espaciais (INPE / MCTI)",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::EnvironmentalPlanetary,
            temporal_resolution: "Anual",
            spatial_resolution: "Polígonos / Células H3 (Amazônia Legal)",
            supported_years: 2008..=2026,
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_prodes_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        if !self.metadata().supported_years.contains(&params.year) {
            return Err(PortError::ResourceNotFound(format!(
                "O PRODES publica polígonos anuais a partir de 2008, não de {}",
                params.year
            )));
        }
        let state = uf_filter(params)?
            .map(|(sigla, _)| format!("%20AND%20state%3D%27{sigla}%27"))
            .unwrap_or_default();
        let count = row_limit(params)?.min(PAGE);
        Ok(format!(
            "https://terrabrasilis.dpi.inpe.br/geoserver/prodes-legal-amz/ows?service=WFS&version=2.0.0&request=GetFeature&typeNames=prodes-legal-amz:yearly_deforestation&outputFormat=csv&propertyName={COLUMNS}&cql_filter=year%3D{}{state}&sortBy=uuid&count={count}",
            params.year
        ))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let uri = self.resolve_locator(params)?;
        let schema = self.target_schema();
        let year = params.year;
        let limit = row_limit(params)?;
        let mut pages: Vec<RecordBatch> = Vec::new();
        let mut rows = 0;
        // Só uma página vazia garante o fim: o serviço pode passar a cortar antes de `PAGE`
        while rows < limit {
            let page = format!("{uri}&startIndex={rows}");
            let batch = Self::read_page(context, &page, schema.clone(), year, limit - rows).await?;
            if batch.num_rows() == 0 {
                break;
            }
            rows += batch.num_rows();
            pages.push(batch);
        }
        let batch = concat_batches(&schema, &pages)
            .map_err(|e| PortError::TransformationError(e.to_string()))?;
        Ok(vec![with_source_uri(batch, &uri)?])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_center_of_polygon() {
        let expected = Some((-9.5, -63.0));
        for wkt in [
            "MULTIPOLYGON (((-9 -62, -10 -62, -10 -64, -9 -64, -9 -62)))",
            "POLYGON ((-62 -9, -64 -10, -62 -9))",
        ] {
            assert_eq!(ProdesDataSource::center(wkt), expected);
        }
        assert_eq!(ProdesDataSource::center("POLYGON EMPTY"), None);
    }
}
