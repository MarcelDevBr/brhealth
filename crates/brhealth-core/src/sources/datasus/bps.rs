// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do Banco de Preços em Saúde (BPS - Ministério da Saúde).
//!
//! Bases anuais compiladas, em CSV compactado.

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
use crate::sources::datasus::helpers::{month_of, parse_iso_date, parse_slash_date};
use crate::sources::ibge::municipios::{MunicipalityIndex, simplify};
use crate::sources::tabular::{
    BatchWriter, Cell, CsvTable, TextEncoding, ZipEntry, parse_brazilian_number, parse_number,
    read_remote, row_limit, uf_filter,
};

/// Último ano publicado no formato antigo.
const LAST_YEAR_OF_OLD_LAYOUT: u16 = 2022;

/// Adaptador SPI para as compras públicas registradas no BPS.
///
/// Inclui medicamentos e demais produtos de saúde, identificados pelo código CATMAT. A base não
/// traz número da compra, código ATC nem forma farmacêutica separada: essas colunas ficam nulas.
/// O município vem por nome e é convertido para o código IBGE. O valor total é a quantidade vezes o
/// preço unitário.
#[derive(Debug, Default, Clone)]
pub struct BpsDataSource;

impl BpsDataSource {
    /// Cria uma nova instância de `BpsDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Código CATMAT sem o prefixo usado até 2022: `BR0233632` e `233632` são o mesmo item.
    fn catmat(code: &str) -> String {
        code.trim_start_matches("BR")
            .trim_start_matches('0')
            .to_string()
    }
}

#[async_trait]
impl HealthDataSourceSPI for BpsDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "datasus.bps",
            display_name: "BPS - Banco de Preços em Saúde",
            maintaining_agency: "Ministério da Saúde",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::FinancialAdministrative,
            temporal_resolution: "Mensal / Semestral",
            spatial_resolution: "Município / Ente Comprador",
            supported_years: 2020..=2025,
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_drug_price_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        if !self.metadata().supported_years.contains(&params.year) {
            return Err(PortError::ResourceNotFound(format!(
                "O BPS publica bases anuais de 2020 a 2025, não de {}",
                params.year
            )));
        }
        Ok(format!(
            "https://s3.sa-east-1.amazonaws.com/ckan.saude.gov.br/BPS/csv/{}.csv.zip",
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
        let (year, month) = (params.year, params.month.map(u32::from));
        let limit = row_limit(params)?;
        let schema = self.target_schema();
        let cities = MunicipalityIndex::fetch(context.transport.as_ref()).await?;

        let batch = read_remote(context.transport.as_ref(), &uri, move |reader| {
            // Até 2022: Latin-1, títulos acentuados, datas DD/MM/AA e ponto de milhar
            let old_layout = year <= LAST_YEAR_OF_OLD_LAYOUT;
            let encoding = if old_layout {
                TextEncoding::Latin1
            } else {
                TextEncoding::Utf8
            };
            let mut table = CsvTable::new(ZipEntry::open(reader)?, b';', encoding)?;
            let column = |names: &[&str]| {
                table
                    .find_column(|title| names.contains(&simplify(title).as_str()))
                    .ok_or_else(|| {
                        PortError::TabularDecodeError(format!(
                            "Coluna '{}' não encontrada no BPS",
                            names[0]
                        ))
                    })
            };
            let date = column(&["COMPRA"])?;
            let buyer = column(&["NOMEINSTITUICAO"])?;
            let city = column(&["MUNICIPIOINSTITUICAO"])?;
            let state = column(&["UF"])?;
            let code = column(&["CODIGOBR"])?;
            let description = column(&["DESCRICAOCATMAT"])?;
            let unit = column(&["UNIDADEFORNECIMENTO", "UNIDADEDEFORNECIMENTO"])?;
            let quantity = column(&["QTDITENSCOMPRADOS"])?;
            let unit_price = column(&["PRECOUNITARIO"])?;
            let parse: fn(&str) -> Option<f64> = if old_layout {
                parse_brazilian_number
            } else {
                parse_number
            };

            let mut writer = BatchWriter::new(schema)?;
            while writer.rows() < limit && table.advance()? {
                if uf.is_some_and(|(sigla, _)| !table.equals(state, sigla)) {
                    continue;
                }
                let purchased = table.text(date).and_then(|text| {
                    if old_layout {
                        parse_slash_date(&text)
                    } else {
                        parse_iso_date(&text)
                    }
                });
                if month.is_some_and(|month| purchased.and_then(month_of) != Some(month)) {
                    continue;
                }
                let bought = table.text(quantity).and_then(|text| parse(&text));
                let price = table.text(unit_price).and_then(|text| parse(&text));
                let municipality = table
                    .text(state)
                    .zip(table.text(city))
                    .and_then(|(uf, name)| cities.code(&uf, &name).map(str::to_string));
                writer.push([
                    Cell::Null,
                    purchased.map_or(Cell::Null, Cell::Days),
                    municipality.into(),
                    table.text(description).into(),
                    Cell::Null,
                    Cell::Null,
                    bought.into(),
                    price.into(),
                    bought.zip(price).map(|(n, each)| n * each).into(),
                    table.text(code).as_deref().map(Self::catmat).into(),
                    table.text(unit).into(),
                    table.text(buyer).into(),
                ])?;
            }
            writer.finish()
        })
        .await?;
        Ok(vec![batch])
    }
}
