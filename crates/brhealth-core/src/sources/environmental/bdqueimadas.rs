// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do Programa Queimadas (BDQueimadas - INPE).
//!
//! Focos do satélite de referência no Brasil, um CSV compactado por ano desde 2003.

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
use chrono::NaiveDateTime;

use crate::domain::spatial::h3::coord_to_h3_index;
use crate::sources::ibge::municipios::MunicipalityIndex;
use crate::sources::tabular::{
    BatchWriter, Cell, CsvTable, TextEncoding, ZipEntry, month_filter, read_remote, row_limit,
    uf_filter,
};

/// Satélite usado como referência nos arquivos anuais.
const REFERENCE_SATELLITE: &str = "AQUA_M-T";

/// Adaptador SPI para os focos de calor do satélite de referência do INPE.
///
/// O satélite de referência (AQUA, passagem da tarde) permite comparar anos. Os arquivos anuais não
/// trazem potência radiativa nem material particulado: essas colunas ficam nulas. O município vem
/// por nome e é convertido para o código IBGE.
#[derive(Debug, Default, Clone)]
pub struct BdQueimadasDataSource;

impl BdQueimadasDataSource {
    /// Cria uma nova instância de `BdQueimadasDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Data e hora da passagem, em UTC.
    fn timestamp(text: &str) -> Option<i64> {
        ["%Y-%m-%d %H:%M:%S", "%Y/%m/%d %H:%M:%S"]
            .iter()
            .find_map(|format| NaiveDateTime::parse_from_str(text, format).ok())
            .map(|time| time.and_utc().timestamp())
    }
}

#[async_trait]
impl HealthDataSourceSPI for BdQueimadasDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "environmental.bdqueimadas",
            display_name: "BDQueimadas - Focos de Calor e Fumaça por Satélite",
            maintaining_agency: "Instituto Nacional de Pesquisas Espaciais (INPE / MCTI)",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::EnvironmentalPlanetary,
            temporal_resolution: "Diária / Satelital",
            spatial_resolution: "Ponto Geográfico (WGS84)",
            supported_years: 2003..=2025,
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_wildfire_smoke_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        if !self.metadata().supported_years.contains(&params.year) {
            return Err(PortError::ResourceNotFound(format!(
                "O INPE publica focos anuais de 2003 a 2025, não de {}",
                params.year
            )));
        }
        Ok(format!(
            "https://dataserver-coids.inpe.br/queimadas/queimadas/focos/csv/anual/Brasil_sat_ref/focos_br_ref_{}.zip",
            params.year
        ))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let uri = self.resolve_locator(params)?;
        let uf = uf_filter(params)?;
        let month = month_filter(params);
        let limit = row_limit(params)?;
        let schema = self.target_schema();
        let cities = MunicipalityIndex::fetch(context.transport.as_ref()).await?;

        let batch = read_remote(context.transport.as_ref(), &uri, move |reader| {
            let mut table = CsvTable::new(ZipEntry::open(reader)?, b',', TextEncoding::Utf8)?;
            let id = table.column("FOCO_ID")?;
            let latitude = table.column("LAT")?;
            let longitude = table.column("LON")?;
            let passage = table.column("DATA_PAS")?;
            let state = table.column("ESTADO")?;
            let city = table.column("MUNICIPIO")?;
            let biome = table.column("BIOMA")?;

            let mut writer = BatchWriter::new(schema)?;
            while writer.rows() < limit && table.advance()? {
                let municipality = table
                    .text(state)
                    .zip(table.text(city))
                    .and_then(|(state, name)| cities.code(&state, &name));
                // O estado vem por extenso; sem município reconhecido, compara pelo nome
                if let Some((sigla, _)) = uf
                    && !table
                        .text(state)
                        .is_some_and(|name| cities.same_state(sigla, &name))
                {
                    continue;
                }
                let passage = table.text(passage);
                if let Some(month) = &month {
                    let found: Option<String> = passage
                        .as_deref()
                        .map(|text| text.chars().filter(char::is_ascii_digit).take(6).collect());
                    if found.as_ref() != Some(month) {
                        continue;
                    }
                }
                let (lat, lon) = (table.number(latitude), table.number(longitude));
                let h3 = lat
                    .zip(lon)
                    .and_then(|(lat, lon)| coord_to_h3_index(lat, lon, 8).ok());
                writer.push([
                    table.text(id).into(),
                    REFERENCE_SATELLITE.into(),
                    passage
                        .and_then(|text| Self::timestamp(&text))
                        .map_or(Cell::Null, Cell::Seconds),
                    lat.into(),
                    lon.into(),
                    h3.map_or(Cell::Null, Cell::Index),
                    municipality.into(),
                    table.text(biome).into(),
                    Cell::Null,
                    Cell::Null,
                ])?;
            }
            writer.finish()
        })
        .await?;
        Ok(vec![batch])
    }
}
