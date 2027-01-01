// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do CadÚnico (Cadastro Único para Programas Sociais - MDS).
//!
//! Totais mensais por município, da API MiSocial do Ministério do Desenvolvimento Social.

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
use crate::domain::transforms::ibge::harmonize_ibge_code;
use crate::sources::tabular::{
    BatchWriter, Cell, CsvTable, TextEncoding, month_filter, read_remote, row_limit, uf_filter,
};

const PEOPLE: &str = "cadun_qtd_pessoas_cadastradas_i";
const FAMILIES: &str = "cadun_qtd_familias_cadastradas_i";
const POOR_FAMILIES: &str = "cadun_qtd_familias_cadastradas_pobreza_pbf_i";
const LOW_INCOME_FAMILIES: &str = "cadun_qtd_familias_cadastradas_rfpc_ate_meio_sm_i";

/// Adaptador SPI para os totais municipais do CadÚnico.
///
/// O MDS não publica famílias individualmente nesta API: cada linha é um município em um mês, e as
/// colunas por família ficam nulas. Sem mês, vem o ano inteiro.
#[derive(Debug, Default, Clone)]
pub struct CadUnicoDataSource;

impl CadUnicoDataSource {
    /// Cria uma nova instância de `CadUnicoDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl HealthDataSourceSPI for CadUnicoDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "mds.cadunico",
            display_name: "CadÚnico - Cadastro Único para Programas Sociais",
            maintaining_agency: "Ministério do Desenvolvimento e Assistência Social (MDS)",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::SocioDemographic,
            temporal_resolution: "Mensal",
            spatial_resolution: "Município (IBGE)",
            supported_years: 2003..=current_year(),
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_social_vulnerability_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        let period =
            month_filter(params).unwrap_or_else(|| format!("[{0}01%20TO%20{0}12]", params.year));
        let territory = uf_filter(params)?
            .map(|(_, code)| format!("&fq=codigo_ibge:{code}*"))
            .unwrap_or_default();
        Ok(format!(
            "https://aplicacoes.mds.gov.br/sagi/servicos/misocial?q=*&fq=anomes_s:{period}{territory}&fl=codigo_ibge,anomes_s,{FAMILIES},{PEOPLE},{POOR_FAMILIES},{LOW_INCOME_FAMILIES}&sort=anomes_s%20asc,codigo_ibge%20asc&wt=csv&rows=100000"
        ))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let uri = self.resolve_locator(params)?;
        let limit = row_limit(params)?;
        let schema = self.target_schema();
        let (year, month) = (params.year, params.month);

        let batch = read_remote(context.transport.as_ref(), &uri, move |reader| {
            let mut table = CsvTable::new(reader, b',', TextEncoding::Utf8)?;
            let city = table.column("CODIGO_IBGE")?;
            let period = table.column("ANOMES_S")?;
            let families = table.column(&FAMILIES.to_uppercase())?;
            let people = table.column(&PEOPLE.to_uppercase())?;
            let poor = table.column(&POOR_FAMILIES.to_uppercase())?;
            let low_income = table.column(&LOW_INCOME_FAMILIES.to_uppercase())?;

            let mut writer = BatchWriter::new(schema)?;
            while writer.rows() < limit && table.advance()? {
                // Há meses em que a API só tem dados de outros programas
                let Some(registered) = table.number(families) else {
                    continue;
                };
                writer.push([
                    Cell::Null,
                    table
                        .text(city)
                        .and_then(|code| harmonize_ibge_code(&code).ok())
                        .into(),
                    Cell::Null,
                    Cell::Null,
                    Cell::Null,
                    Cell::Null,
                    Cell::Null,
                    Cell::Null,
                    Cell::Null,
                    table.text(period).into(),
                    registered.into(),
                    table.number(people).into(),
                    table.number(poor).into(),
                    table.number(low_income).into(),
                ])?;
            }
            if writer.rows() == 0 {
                let month = month.map(|m| format!("{m:02}/")).unwrap_or_default();
                return Err(PortError::ResourceNotFound(format!(
                    "O MDS não publicou totais do CadÚnico para {month}{year}"
                )));
            }
            writer.finish()
        })
        .await?;
        Ok(vec![batch])
    }
}
