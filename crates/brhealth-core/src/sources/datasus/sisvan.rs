// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do SISVAN (Sistema de Vigilância Alimentar e Nutricional).
//!
//! Microdados nacionais de estado nutricional, um ZIP por ano com 1 a 4,6 GB.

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
use crate::domain::transforms::ibge::harmonize_ibge_code;
use crate::sources::datasus::helpers::parse_slash_date;
use crate::sources::tabular::{
    BatchWriter, Cell, CsvTable, TextEncoding, ZipEntry, month_filter, read_remote, row_limit,
    uf_filter,
};

/// Classificações por fase da vida. No máximo uma vem preenchida por pessoa.
const CLASSIFICATIONS: [&str; 5] = [
    "CO_ESTADO_NUTRI_ADULTO",
    "CO_ESTADO_NUTRI_IDOSO",
    "CO_ESTADO_NUTRI_IMC_SEMGEST",
    "CRI. IMC X IDADE",
    "ADO. IMC X IDADE",
];

/// Adaptador SPI para os acompanhamentos nutricionais do SISVAN.
///
/// O arquivo é nacional: mesmo filtrando por UF ou mês, o ano inteiro é baixado.
/// A idade vem em anos completos; `age_months` fica nulo.
#[derive(Debug, Default, Clone)]
pub struct SisvanDataSource;

impl SisvanDataSource {
    /// Cria uma nova instância de `SisvanDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Altura em centímetros. Parte dos registros traz o valor em metros.
    fn height_cm(value: f64) -> f64 {
        if value < 3.0 { value * 100.0 } else { value }
    }
}

#[async_trait]
impl HealthDataSourceSPI for SisvanDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "datasus.sisvan",
            display_name: "SISVAN - Sistema de Vigilância Alimentar e Nutricional",
            maintaining_agency: "Ministério da Saúde / SAPS",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::SocioDemographic,
            temporal_resolution: "Mensal / Anual",
            spatial_resolution: "Município / UBS (IBGE)",
            supported_years: 2008..=2023,
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_nutritional_surveillance_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        if !self.metadata().supported_years.contains(&params.year) {
            return Err(PortError::ResourceNotFound(format!(
                "O SISVAN publica microdados de 2008 a 2023, não de {}",
                params.year
            )));
        }
        Ok(format!(
            "https://s3.sa-east-1.amazonaws.com/ckan.saude.gov.br/SISVAN/estado_nutricional/sisvan_estado_nutricional_{}.zip",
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

        let batch = read_remote(context.transport.as_ref(), &uri, move |reader| {
            let mut table = CsvTable::new(ZipEntry::open(reader)?, b';', TextEncoding::Latin1)?;
            let id = table.column("CO_ACOMPANHAMENTO")?;
            let date = table.column("DT_ACOMPANHAMENTO")?;
            let period = table.column("NU_COMPETENCIA")?;
            let city = table.column("CO_MUNICIPIO_IBGE")?;
            let state = table.column("SG_UF")?;
            let age = table.column("NU_IDADE_ANO")?;
            let sex = table.column("SG_SEXO")?;
            let weight = table.column("NU_PESO")?;
            let height = table.column("NU_ALTURA")?;
            let bmi = table.column("DS_IMC")?;
            let classes = CLASSIFICATIONS
                .iter()
                .map(|name| table.column(name))
                .collect::<Result<Vec<_>, _>>()?;

            let mut writer = BatchWriter::new(schema)?;
            while writer.rows() < limit && table.advance()? {
                if uf.is_some_and(|(sigla, _)| !table.equals(state, sigla))
                    || month.as_ref().is_some_and(|m| !table.equals(period, m))
                {
                    continue;
                }
                let class = classes.iter().find_map(|&column| table.text(column));
                writer.push([
                    table.text(id).into(),
                    table
                        .text(date)
                        .and_then(|d| parse_slash_date(&d))
                        .map_or(Cell::Null, Cell::Days),
                    table
                        .text(city)
                        .and_then(|code| harmonize_ibge_code(&code).ok())
                        .into(),
                    Cell::Null,
                    Cell::Null,
                    table.text(sex).into(),
                    table.number(weight).into(),
                    table.number(height).map(Self::height_cm).into(),
                    table.number(bmi).into(),
                    class.into(),
                    table.number(age).into(),
                    table.text(period).into(),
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
    fn test_height_in_meters_or_centimeters() {
        assert_eq!(SisvanDataSource::height_cm(1.6), 160.0);
        assert_eq!(SisvanDataSource::height_cm(48.0), 48.0);
    }
}
