// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do Global Burden of Disease (GBD - IHME).
//!
//! O IHME só permite baixar os dados com cadastro, pelo site. Este adaptador lê o arquivo exportado.

use std::sync::Arc;

use arrow::datatypes::Schema;
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMaturity, SourceMetadata, current_year,
};
use std::io::{Cursor, Read};

use crate::sources::tabular::{
    BatchWriter, Cell, CsvTable, TextEncoding, ZipEntry, read_remote, row_limit,
};

const LOCAL_FILE_FILTER: &str = "local_file";

type Content = Box<dyn Read + Send>;

/// Adaptador SPI para os resultados do GBD exportados da ferramenta do IHME.
///
/// Baixe o CSV ou ZIP em <https://vizhub.healthdata.org/gbd-results/> (exige cadastro gratuito) e
/// informe o caminho no filtro `local_file`. Cada linha do arquivo vira uma linha, com o valor em
/// `metric_value` (métrica "Number") ou em `metric_rate_per_100k` (métrica "Rate"); outras métricas,
/// como percentual, são ignoradas.
///
/// Se a exportação foi feita por fator de risco, `risk_factor` traz o fator, e o valor é só a
/// parcela atribuída a ele. Essas parcelas se sobrepõem: não as some entre fatores.
#[derive(Debug, Default, Clone)]
pub struct IhmeGbdDataSource;

impl IhmeGbdDataSource {
    /// Cria uma nova instância de `IhmeGbdDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Abre o CSV, esteja ele dentro de um ZIP ou não.
    fn open(mut reader: Content) -> Result<Content, PortError> {
        let mut start = [0u8; 2];
        reader.read_exact(&mut start)?;
        let whole = Cursor::new(start).chain(reader);
        if &start == b"PK" {
            Ok(Box::new(ZipEntry::open(whole)?))
        } else {
            Ok(Box::new(whole))
        }
    }
}

#[async_trait]
impl HealthDataSourceSPI for IhmeGbdDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "global.ihme_gbd",
            display_name: "IHME GBD - Global Burden of Disease Study",
            maintaining_agency: "Institute for Health Metrics and Evaluation (IHME / Univ. Washington)",
            scope: GeographicScope::Supranational {
                entity: "IHME_GLOBAL".into(),
            },
            category: SourceCategory::GlobalBurdenIndicators,
            temporal_resolution: "Anual",
            spatial_resolution: "País / Estado Subnacional",
            supported_years: 1990..=current_year(),
            requires_authentication: true,
        }
    }

    fn maturity(&self) -> SourceMaturity {
        SourceMaturity::RequiresApiKey
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_global_burden_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        params
            .extra_filters
            .get(LOCAL_FILE_FILTER)
            .cloned()
            .ok_or_else(|| {
                PortError::ValidationError(format!(
                    "O IHME exige cadastro para baixar o GBD. Exporte o CSV em https://vizhub.healthdata.org/gbd-results/ e informe o caminho no filtro '{LOCAL_FILE_FILTER}'"
                ))
            })
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let path = self.resolve_locator(params)?;
        let limit = row_limit(params)?;
        let schema = self.target_schema();
        let wanted = params.year;
        let batch = read_remote(context.transport.as_ref(), &path, move |reader| {
            let mut table = CsvTable::new(Self::open(reader)?, b',', TextEncoding::Utf8)?;
            // A exportação usa "measure" ou, quando inclui os códigos, "measure_name"
            let named = |name: &str| {
                table
                    .column(&format!("{name}_NAME"))
                    .or_else(|_| table.column(name))
            };
            let measure = named("MEASURE")?;
            let location = named("LOCATION")?;
            let sex = named("SEX")?;
            let age = named("AGE")?;
            let cause = named("CAUSE")?;
            let metric = named("METRIC")?;
            let risk = named("REI").ok();
            let year = table.column("YEAR")?;
            let value = table.column("VAL")?;
            let cause_id = table.find_column(|name| name == "CAUSE_ID");
            let age_id = table.find_column(|name| name == "AGE_ID");

            let mut writer = BatchWriter::new(schema)?;
            while writer.rows() < limit && table.advance()? {
                if table.number(year) != Some(f64::from(wanted)) {
                    continue;
                }
                let amount = table.number(value);
                let (number, rate) = match table.text(metric).as_deref() {
                    Some("Number") => (amount, None),
                    Some("Rate") => (None, amount),
                    // Percentual não tem coluna no esquema
                    _ => continue,
                };
                writer.push([
                    table.text(measure).into(),
                    cause_id.and_then(|column| table.text(column)).into(),
                    table.text(cause).into(),
                    Cell::Null,
                    Cell::Null,
                    Cell::Number(f64::from(wanted)),
                    age_id.and_then(|column| table.number(column)).into(),
                    table.text(sex).into(),
                    number.into(),
                    rate.into(),
                    table.text(location).into(),
                    table.text(age).into(),
                    risk.and_then(|column| table.text(column)).into(),
                ])?;
            }
            if writer.rows() == 0 {
                return Err(PortError::ResourceNotFound(format!(
                    "O arquivo do GBD não tem números absolutos nem taxas de {wanted}"
                )));
            }
            writer.finish()
        })
        .await?;
        Ok(vec![batch])
    }
}
