// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI da Pesquisa de Informações Básicas Municipais (MUNIC - IBGE).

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
use std::io::{Cursor, Read};

use calamine::{Data, Reader, Xlsx};

use crate::domain::source_spi::with_source_uri;
use crate::sources::tabular::{BatchWriter, Cell, check_year, row_limit, run_blocking, uf_filter};

const EDITIONS: [(u16, &str); 2] = [
    (
        2018,
        "https://ftp.ibge.gov.br/Perfil_Municipios/2018/Base_de_Dados/Base_MUNIC_2018_xlsx_20201103.zip",
    ),
    (
        2021,
        "https://ftp.ibge.gov.br/Perfil_Municipios/2021/Base_de_Dados/Base_MUNIC_2021_20240425.xlsx",
    ),
];

/// Aba e colunas do bloco de saúde, iguais nas duas edições.
const SHEET: &str = "Saúde";
const COUNCIL: &str = "MSAU10";
const FUND: &str = "MSAU17";
const PLAN: &str = "MSAU20";
const FAMILY_HEALTH_TEAMS: &str = "MSAU2911";

fn yes_or_no(cell: Option<&Data>) -> Option<bool> {
    let answer = cell?.to_string().trim().to_lowercase();
    if answer.starts_with("sim") {
        Some(true)
    } else if answer.starts_with("não") {
        Some(false)
    } else {
        None
    }
}

/// Adaptador SPI para o bloco de saúde da MUNIC, com uma linha por município.
///
/// O questionário muda a cada ano. O bloco de saúde existe em 2018 e 2021, entre as edições a
/// partir de 2018. O plano de contingência pertence a outro bloco, aplicado em outros anos, e fica
/// nulo.
#[derive(Debug, Default, Clone)]
pub struct IbgeMunicDataSource;

impl IbgeMunicDataSource {
    /// Cria uma nova instância de `IbgeMunicDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn edition(params: &DataQueryParams) -> Result<&'static str, PortError> {
        check_year(
            "O bloco de saúde da MUNIC",
            params,
            &EDITIONS.map(|(year, _)| year),
        )?;
        EDITIONS
            .iter()
            .find_map(|&(year, uri)| (year == params.year).then_some(uri))
            .ok_or_else(|| PortError::ResourceNotFound(format!("MUNIC {}", params.year)))
    }

    /// A edição de 2018 traz a planilha dentro de outro ZIP.
    fn workbook(bytes: Vec<u8>, uri: &str) -> Result<Vec<u8>, PortError> {
        if !uri.ends_with(".zip") {
            return Ok(bytes);
        }
        let invalid = |e: &dyn std::fmt::Display| {
            PortError::DecompressionError(format!("ZIP da MUNIC inválido: {e}"))
        };
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| invalid(&e))?;
        let mut workbook = Vec::new();
        zip.by_index(0)
            .map_err(|e| invalid(&e))?
            .read_to_end(&mut workbook)
            .map_err(|e| invalid(&e))?;
        Ok(workbook)
    }

    fn decode(
        workbook: Vec<u8>,
        year: u16,
        uf: Option<&str>,
        limit: usize,
        mut writer: BatchWriter,
    ) -> Result<RecordBatch, PortError> {
        let invalid = |e| PortError::TabularDecodeError(format!("Planilha da MUNIC inválida: {e}"));
        let mut workbook: Xlsx<_> = Xlsx::new(Cursor::new(workbook)).map_err(invalid)?;
        let sheet = workbook.worksheet_range(SHEET).map_err(invalid)?;
        let mut rows = sheet.rows();
        let header: Vec<String> = rows
            .next()
            .unwrap_or_default()
            .iter()
            .map(|name| name.to_string().trim().to_uppercase())
            .collect();
        let column = |wanted: &str| {
            header
                .iter()
                .position(|name| name == wanted)
                .ok_or_else(|| {
                    PortError::TabularDecodeError(format!("Coluna '{wanted}' ausente na MUNIC"))
                })
        };
        let city = header
            .iter()
            .position(|name| name.starts_with("COD") && name.contains("MUN"))
            .ok_or_else(|| {
                PortError::TabularDecodeError("Código do município ausente na MUNIC".into())
            })?;
        let (council, fund, plan, teams) = (
            column(COUNCIL)?,
            column(FUND)?,
            column(PLAN)?,
            column(FAMILY_HEALTH_TEAMS)?,
        );

        for row in rows {
            let Some(code) = row
                .get(city)
                .map(|cell| cell.to_string().trim().to_string())
            else {
                continue;
            };
            if code.is_empty() || uf.is_some_and(|uf| !code.starts_with(uf)) {
                continue;
            }
            if writer.rows() >= limit {
                break;
            }
            let team_count = row
                .get(teams)
                .and_then(|cell| cell.to_string().trim().parse::<f64>().ok());
            writer.push([
                code.into(),
                Cell::Number(f64::from(year)),
                yes_or_no(row.get(plan)).into(),
                yes_or_no(row.get(fund)).into(),
                yes_or_no(row.get(council)).into(),
                Cell::Null,
                team_count.into(),
            ])?;
        }
        writer.finish()
    }
}

#[async_trait]
impl HealthDataSourceSPI for IbgeMunicDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "ibge.munic",
            display_name: "Pesquisa de Informações Básicas Municipais (MUNIC)",
            maintaining_agency: "Instituto Brasileiro de Geografia e Estatística (IBGE)",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::AssistanceInfrastructure,
            temporal_resolution: "Bienal",
            spatial_resolution: "Município (5570 municípios)",
            supported_years: 2018..=2021,
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_munic_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        Ok(Self::edition(params)?.into())
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let uri = self.resolve_locator(params)?;
        let uf = uf_filter(params)?.map(|(_, code)| code);
        let limit = row_limit(params)?;
        let year = params.year;
        let writer = BatchWriter::new(self.target_schema())?;
        let bytes = context.transport.fetch_bytes(&uri).await?;
        let name = uri.clone();
        let batch = run_blocking(move || {
            Self::decode(Self::workbook(bytes, &name)?, year, uf, limit, writer)
        })
        .await?;
        Ok(vec![with_source_uri(batch, &uri)?])
    }
}
