// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI da vigilância de dengue nas Américas.
//!
//! A PLISA (OPAS) não oferece download direto. Os dados vêm do OpenDengue, projeto acadêmico que
//! compila os boletins da OPAS e dos ministérios da saúde em um arquivo aberto.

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
use chrono::{Duration, NaiveDate};

use crate::domain::analytics::epidemiology::date_to_epi_week;
use crate::sources::datasus::helpers::parse_iso_date;
use crate::sources::tabular::{
    BatchWriter, Cell, CsvTable, TextEncoding, ZipEntry, read_remote, row_limit,
};

const URI: &str = "https://raw.githubusercontent.com/OpenDengue/master-repo/main/data/releases/V1.3/National_extract_V1_3.zip";

/// Resoluções temporais, da melhor para a pior.
const RESOLUTIONS: [&str; 3] = ["Week", "Month", "Year"];

struct Report {
    id: Option<String>,
    resolution: String,
    definition: Option<String>,
    start: Option<i32>,
    end: Option<i32>,
    cases: Option<f64>,
}

/// Adaptador SPI para os casos de dengue por país, compilados pelo OpenDengue (V1.3).
///
/// Só há dengue: outras arboviroses dão erro. Cada país publica por semana, mês ou ano, e é usada
/// a maior resolução disponível no ano pedido. Casos graves e óbitos não fazem parte da compilação
/// e ficam nulos.
#[derive(Debug, Default, Clone)]
pub struct PahoPlisaDataSource;

impl PahoPlisaDataSource {
    /// Cria uma nova instância de `PahoPlisaDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn week_of(days: i32) -> Option<f64> {
        let date: NaiveDate =
            NaiveDate::default().checked_add_signed(Duration::days(i64::from(days)))?;
        Some(f64::from(date_to_epi_week(date).week))
    }
}

#[async_trait]
impl HealthDataSourceSPI for PahoPlisaDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "global.paho_plisa",
            display_name: "PAHO / OPAS PLISA - Dengue nas Américas (via OpenDengue)",
            maintaining_agency: "Organização Pan-Americana da Saúde (OPAS / PAHO)",
            scope: GeographicScope::Supranational {
                entity: "PAHO_AMRO".into(),
            },
            category: SourceCategory::ClinicalMorbidity,
            temporal_resolution: "Semanal / Mensal / Anual, conforme o país",
            spatial_resolution: "País (ISO 3166-1 alpha-3)",
            supported_years: 2014..=2024,
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_panamerican_surveillance_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        if !self.metadata().supported_years.contains(&params.year) {
            return Err(PortError::ResourceNotFound(format!(
                "A compilação de dengue vai de 2014 a 2024, não inclui {}",
                params.year
            )));
        }
        if let Some(disease) = params.extra_filters.get("disease")
            && !disease.to_lowercase().starts_with("deng")
        {
            return Err(PortError::ResourceNotFound(format!(
                "Não há fonte aberta para '{disease}' na vigilância das Américas, só para dengue"
            )));
        }
        Ok(URI.into())
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let uri = self.resolve_locator(params)?;
        let country = match params.jurisdiction_code.as_deref() {
            None => "BRA".to_string(),
            Some(br) if br.eq_ignore_ascii_case("BR") => "BRA".to_string(),
            Some(code) => code.to_uppercase(),
        };
        let limit = row_limit(params)?;
        let schema = self.target_schema();
        let year = params.year;
        let batch = read_remote(context.transport.as_ref(), &uri, move |reader| {
            let mut table = CsvTable::new(ZipEntry::open(reader)?, b',', TextEncoding::Utf8)?;
            let id = table.column("UUID")?;
            let iso = table.column("ISO_A0")?;
            let reference_year = table.column("YEAR")?;
            let start = table.column("CALENDAR_START_DATE")?;
            let end = table.column("CALENDAR_END_DATE")?;
            let cases = table.column("DENGUE_TOTAL")?;
            let definition = table.column("CASE_DEFINITION_STANDARDISED")?;
            let resolution = table.column("T_RES")?;

            let wanted = year.to_string();
            let mut reports = Vec::new();
            while table.advance()? {
                if !table.equals(iso, &country) || !table.equals(reference_year, &wanted) {
                    continue;
                }
                let day = |column| table.text(column).and_then(|text| parse_iso_date(&text));
                reports.push(Report {
                    id: table.text(id).map(Into::into),
                    resolution: table.text(resolution).unwrap_or_default().into(),
                    definition: table.text(definition).map(Into::into),
                    start: day(start),
                    end: day(end),
                    cases: table.number(cases),
                });
            }
            // Um país pode publicar o mesmo ano em mais de uma resolução: somá-las duplicaria
            let best = RESOLUTIONS
                .into_iter()
                .find(|name| reports.iter().any(|report| report.resolution == *name))
                .ok_or_else(|| {
                    PortError::ResourceNotFound(format!(
                        "A compilação de dengue não tem dados de {country} em {year}"
                    ))
                })?;
            reports.retain(|report| report.resolution == best);
            reports.sort_by_key(|report| report.start);

            let mut writer = BatchWriter::new(schema)?;
            for report in reports.into_iter().take(limit) {
                let week = (best == "Week")
                    .then(|| report.start.and_then(Self::week_of))
                    .flatten();
                let classified = |name: &str| {
                    (report.definition.as_deref() == Some(name))
                        .then_some(report.cases)
                        .flatten()
                };
                let (suspected, confirmed) = (classified("Suspected"), classified("Confirmed"));
                writer.push([
                    report.id.into(),
                    "Dengue".into(),
                    country.as_str().into(),
                    Cell::Null,
                    Cell::Number(f64::from(year)),
                    week.into(),
                    suspected.into(),
                    confirmed.into(),
                    Cell::Null,
                    Cell::Null,
                    report.cases.into(),
                    report.start.map_or(Cell::Null, Cell::Days),
                    report.end.map_or(Cell::Null, Cell::Days),
                ])?;
            }
            writer.finish()
        })
        .await?;
        Ok(vec![batch])
    }
}
