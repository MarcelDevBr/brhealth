// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI da qualidade do ar medida em estações (OpenAQ).
//!
//! Lê o arquivo público da OpenAQ na AWS, que dispensa a chave exigida pela API.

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
use std::io::Read;

use chrono::DateTime;
use flate2::read::MultiGzDecoder;
use tokio::task::JoinSet;

use crate::domain::source_spi::with_source_uri;
use crate::domain::spatial::h3::coord_to_h3_index;
use crate::sources::tabular::{BatchWriter, Cell, CsvTable, TextEncoding, row_limit, uf_filter};

const ARCHIVE: &str = "https://openaq-data-archive.s3.amazonaws.com";

/// Estações da CETESB na OpenAQ, localizadas em janeiro de 2027 a partir do próprio arquivo.
const CETESB_STATIONS: [u32; 56] = [
    5220, 5222, 5231, 5233, 5239, 5243, 5252, 5254, 5255, 5256, 5257, 5258, 5259, 5260, 5261, 5262,
    5263, 5264, 5265, 5266, 5267, 5268, 5269, 5270, 5271, 5272, 5273, 5274, 5275, 5276, 5277, 5278,
    5279, 5280, 5281, 5282, 5283, 5284, 5285, 5286, 5288, 5289, 5290, 5291, 5293, 5295, 5296, 5297,
    5298, 5299, 5300, 5301, 5302, 5303, 5304, 5305,
];

/// Downloads simultâneos: os arquivos são pequenos e numerosos.
const PARALLEL_DOWNLOADS: usize = 16;

/// Adaptador SPI para as medições horárias de poluentes da OpenAQ.
///
/// O arquivo público é organizado por estação, sem índice por país. Sem filtro, usa as estações da
/// CETESB no estado de São Paulo; com o filtro `location_id` (um ou mais números, separados por
/// vírgula), usa estações de qualquer lugar. Outras UFs exigem esse filtro.
///
/// Há um arquivo por estação e dia, e por isso é preciso informar o mês. O valor só é preenchido
/// quando a origem já está em µg/m³.
#[derive(Debug, Default, Clone)]
pub struct OpenAqDataSource;

impl OpenAqDataSource {
    /// Cria uma nova instância de `OpenAqDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn stations(params: &DataQueryParams) -> Result<Vec<u32>, PortError> {
        if let Some(list) = params.extra_filters.get("location_id") {
            return list
                .split(',')
                .map(|id| {
                    id.trim().parse().map_err(|_| {
                        PortError::ValidationError(format!("'location_id' inválido: '{id}'"))
                    })
                })
                .collect();
        }
        match uf_filter(params)? {
            None | Some(("SP", _)) => Ok(CETESB_STATIONS.to_vec()),
            Some((uf, _)) => Err(PortError::ValidationError(format!(
                "Sem lista de estações da OpenAQ para {uf}: informe o filtro 'location_id'"
            ))),
        }
    }

    fn listing_uri(station: u32, year: u16, month: u8) -> String {
        format!(
            "{ARCHIVE}/?list-type=2&prefix=records/csv.gz/locationid={station}/year={year}/month={month:02}/"
        )
    }

    /// Nomes dos arquivos na listagem XML do S3.
    fn keys(listing: &[u8]) -> Vec<String> {
        String::from_utf8_lossy(listing)
            .split("<Key>")
            .skip(1)
            .filter_map(|rest| rest.split_once("</Key>"))
            .map(|(key, _)| key.to_string())
            .collect()
    }

    /// Baixa tudo em paralelo, na ordem pedida.
    async fn fetch_all(
        context: &SourceExecutionContext,
        uris: Vec<String>,
    ) -> Result<Vec<Vec<u8>>, PortError> {
        let mut results = vec![Vec::new(); uris.len()];
        let mut pending = uris.into_iter().enumerate();
        let mut tasks = JoinSet::new();
        loop {
            while tasks.len() < PARALLEL_DOWNLOADS
                && let Some((i, uri)) = pending.next()
            {
                let transport = context.transport.clone();
                tasks.spawn(async move { (i, transport.fetch_bytes(&uri).await) });
            }
            let Some(done) = tasks.join_next().await else {
                return Ok(results);
            };
            let (i, bytes) = done.map_err(|e| PortError::TransportError(e.to_string()))?;
            results[i] = bytes?;
        }
    }

    fn read_day(
        compressed: &[u8],
        limit: usize,
        writer: &mut BatchWriter,
    ) -> Result<(), PortError> {
        let mut content = Vec::new();
        MultiGzDecoder::new(compressed)
            .read_to_end(&mut content)
            .map_err(|e| PortError::DecompressionError(format!("Arquivo da OpenAQ: {e}")))?;
        let mut table = CsvTable::new(content.as_slice(), b',', TextEncoding::Utf8)?;
        let location = table.column("LOCATION")?;
        let sensor = table.column("SENSORS_ID")?;
        let time = table.column("DATETIME")?;
        let latitude = table.column("LAT")?;
        let longitude = table.column("LON")?;
        let parameter = table.column("PARAMETER")?;
        let units = table.column("UNITS")?;
        let value = table.column("VALUE")?;
        while writer.rows() < limit && table.advance()? {
            let seconds = table
                .text(time)
                .and_then(|text| DateTime::parse_from_rfc3339(&text).ok())
                .map(|time| time.timestamp());
            let id = table
                .text(sensor)
                .zip(seconds)
                .map(|(sensor, seconds)| format!("{sensor}_{seconds}"));
            let (lat, lon) = (table.number(latitude), table.number(longitude));
            let h3 = lat
                .zip(lon)
                .and_then(|(lat, lon)| coord_to_h3_index(lat, lon, 8).ok());
            let micrograms = matches!(table.text(units).as_deref(), Some("µg/m³" | "μg/m³"));
            writer.push([
                id.into(),
                table.text(location).into(),
                Cell::Null,
                h3.map_or(Cell::Null, Cell::Index),
                seconds.map_or(Cell::Null, Cell::Seconds),
                table.text(parameter).into(),
                // Valor negativo é defeito do sensor
                table
                    .number(value)
                    .filter(|&value| micrograms && value >= 0.0)
                    .into(),
                lat.into(),
                lon.into(),
            ])?;
        }
        Ok(())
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
        let month = params.month.ok_or_else(|| {
            PortError::ValidationError("A OpenAQ tem um arquivo por dia: informe o mês".into())
        })?;
        let stations = Self::stations(params)?;
        let first = stations
            .first()
            .ok_or_else(|| PortError::ValidationError("Nenhuma estação em 'location_id'".into()))?;
        Ok(Self::listing_uri(*first, params.year, month))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let uri = self.resolve_locator(params)?;
        let month = params.month.unwrap_or(1);
        let limit = row_limit(params)?;
        let listings = Self::stations(params)?
            .into_iter()
            .map(|station| Self::listing_uri(station, params.year, month))
            .collect();
        let files: Vec<String> = Self::fetch_all(context, listings)
            .await?
            .iter()
            .flat_map(|listing| Self::keys(listing))
            .map(|key| format!("{ARCHIVE}/{key}"))
            .collect();
        if files.is_empty() {
            return Err(PortError::ResourceNotFound(format!(
                "A OpenAQ não tem medições dessas estações em {month:02}/{}",
                params.year
            )));
        }
        let mut writer = BatchWriter::new(self.target_schema())?;
        for group in files.chunks(PARALLEL_DOWNLOADS * 4) {
            if writer.rows() >= limit {
                break;
            }
            for day in Self::fetch_all(context, group.to_vec()).await? {
                Self::read_day(&day, limit, &mut writer)?;
            }
        }
        Ok(vec![with_source_uri(writer.finish()?, &uri)?])
    }
}
