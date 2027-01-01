// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do Censo Demográfico (IBGE), pela API SIDRA.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use arrow::array::{ArrayRef, StringArray, UInt16Array, UInt32Array};
use arrow::datatypes::{DataType, Schema};
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMaturity, SourceMetadata,
};
use crate::domain::transforms::ibge::uf_to_ibge_code;
use crate::sources::datasus::helpers::build_null_col;

const CENSUS_YEARS: [u16; 6] = [1970, 1980, 1991, 2000, 2010, 2022];

/// População de um município: total, homens e mulheres.
type Population = [Option<u32>; 3];

/// Adaptador SPI para o Censo Demográfico do IBGE, com uma linha por município.
///
/// População da tabela SIDRA 202 (1970 a 2010) ou 9514 (2022). Os domicílios vêm da tabela
/// 4712 e só existem para 2022. Setor censitário e renda não fazem parte dessas tabelas e
/// ficam nulos.
#[derive(Debug, Default, Clone)]
pub struct IbgeCensoDataSource;

impl IbgeCensoDataSource {
    /// Cria uma nova instância de `IbgeCensoDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Recorte municipal do SIDRA: todos os municípios ou só os de uma UF.
    fn territory(params: &DataQueryParams) -> Result<String, PortError> {
        match params.jurisdiction_code.as_deref() {
            None => Ok("n6/all".into()),
            Some(br) if br.eq_ignore_ascii_case("BR") => Ok("n6/all".into()),
            Some(uf) => Ok(format!("n6/in%20n3%20{}", uf_to_ibge_code(uf)?)),
        }
    }

    /// Endereço da contagem de domicílios, disponível só para 2022.
    fn households_locator(params: &DataQueryParams) -> Result<Option<String>, PortError> {
        if params.year != 2022 {
            return Ok(None);
        }
        let territory = Self::territory(params)?;
        Ok(Some(format!(
            "https://apisidra.ibge.gov.br/values/t/4712/{territory}/v/381/p/2022"
        )))
    }

    /// Lê a resposta do SIDRA, cuja primeira linha é o cabeçalho.
    fn parse_sidra(payload: &[u8]) -> Result<Vec<HashMap<String, String>>, PortError> {
        let rows: Vec<HashMap<String, String>> = serde_json::from_slice(payload).map_err(|e| {
            PortError::TabularDecodeError(format!("Resposta inesperada do SIDRA: {e}"))
        })?;
        if rows.len() < 2 {
            return Err(PortError::TabularDecodeError(
                "O SIDRA não devolveu nenhum dado".into(),
            ));
        }
        Ok(rows.into_iter().skip(1).collect())
    }

    fn field<'a>(row: &'a HashMap<String, String>, key: &str) -> Result<&'a str, PortError> {
        row.get(key).map(String::as_str).ok_or_else(|| {
            PortError::TabularDecodeError(format!("Campo '{key}' ausente na resposta do SIDRA"))
        })
    }

    /// Valor do SIDRA: `-` é zero; `..`, `...` e `X` são dado não disponível ou sigiloso.
    fn value(row: &HashMap<String, String>) -> Result<Option<u32>, PortError> {
        match Self::field(row, "V")? {
            "-" => Ok(Some(0)),
            ".." | "..." | "X" => Ok(None),
            number => number.parse().map(Some).map_err(|_| {
                PortError::TabularDecodeError(format!("Valor inesperado no SIDRA: '{number}'"))
            }),
        }
    }

    /// Monta uma linha por município. Ficam de fora os que não existiam no ano do censo.
    fn build_batch(
        &self,
        year: u16,
        population: &[HashMap<String, String>],
        households: &[HashMap<String, String>],
    ) -> Result<RecordBatch, PortError> {
        let mut by_city: BTreeMap<&str, Population> = BTreeMap::new();
        for row in population {
            let slot = match Self::field(row, "D4C")? {
                "0" | "6794" => 0,
                "4" => 1,
                "5" => 2,
                other => {
                    return Err(PortError::TabularDecodeError(format!(
                        "Categoria de sexo inesperada no SIDRA: '{other}'"
                    )));
                }
            };
            by_city.entry(Self::field(row, "D1C")?).or_default()[slot] = Self::value(row)?;
        }
        by_city.retain(|_, population| population[0].is_some());

        let mut homes: HashMap<&str, Option<u32>> = HashMap::new();
        for row in households {
            homes.insert(Self::field(row, "D1C")?, Self::value(row)?);
        }

        let n = by_city.len();
        let column = |slot: usize| -> ArrayRef {
            Arc::new(UInt32Array::from_iter(by_city.values().map(|p| p[slot])))
        };
        RecordBatch::try_new(
            self.target_schema(),
            vec![
                build_null_col(&DataType::Utf8, n),
                Arc::new(StringArray::from_iter_values(by_city.keys())),
                Arc::new(UInt16Array::from(vec![year; n])),
                build_null_col(&DataType::UInt64, n),
                column(0),
                column(1),
                column(2),
                Arc::new(UInt32Array::from_iter(
                    by_city
                        .keys()
                        .map(|city| homes.get(city).copied().flatten()),
                )),
                build_null_col(&DataType::Float32, n),
            ],
        )
        .map_err(|e| PortError::TransformationError(e.to_string()))
    }
}

#[async_trait]
impl HealthDataSourceSPI for IbgeCensoDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "ibge.censo",
            display_name: "IBGE Censo Demográfico",
            maintaining_agency: "Instituto Brasileiro de Geografia e Estatística (IBGE)",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::SocioDemographic,
            temporal_resolution: "Decenal",
            spatial_resolution: "Município (IBGE)",
            supported_years: 1970..=2022,
            requires_authentication: false,
        }
    }

    fn maturity(&self) -> SourceMaturity {
        SourceMaturity::Stable
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_demographic_census_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        let year = params.year;
        if !CENSUS_YEARS.contains(&year) {
            return Err(PortError::ValidationError(format!(
                "Não houve Censo em {year}. Anos disponíveis: {CENSUS_YEARS:?}"
            )));
        }
        let (table, categories) = if year == 2022 {
            (9514, "c2/all/c287/100362/c286/113635")
        } else {
            (202, "c2/all/c1/0")
        };
        let territory = Self::territory(params)?;
        Ok(format!(
            "https://apisidra.ibge.gov.br/values/t/{table}/{territory}/v/93/p/{year}/{categories}"
        ))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let locator = self.resolve_locator(params)?;
        let population = Self::parse_sidra(&context.transport.fetch_bytes(&locator).await?)?;
        let households = match Self::households_locator(params)? {
            Some(uri) => Self::parse_sidra(&context.transport.fetch_bytes(&uri).await?)?,
            None => Vec::new(),
        };
        Ok(vec![self.build_batch(
            params.year,
            &population,
            &households,
        )?])
    }
}
