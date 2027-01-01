// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI da Pesquisa de Orçamentos Familiares (POF - IBGE), edição 2017-2018.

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
use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::ops::Range;

use crate::domain::source_spi::with_source_uri;
use crate::sources::tabular::{
    BatchWriter, Cell, check_year, for_each_line, row_limit, run_blocking, uf_filter,
};

const URI: &str = "https://ftp.ibge.gov.br/Orcamentos_Familiares/Pesquisa_de_Orcamentos_Familiares_2017_2018/Microdados/Dados_20230713.zip";

/// Gasto acima desta fração da renda é catastrófico (limiar de 10%).
const CATASTROPHIC_SHARE: f64 = 0.10;

/// UF, estrato, situação, UPA, domicílio e unidade de consumo: identificam a família.
const FAMILY: Range<usize> = 0..19;
const UF: Range<usize> = 0..2;

/// Posições em `MORADOR.txt`, conforme o programa de leitura do IBGE.
mod resident {
    use std::ops::Range;

    pub const WEIGHT: Range<usize> = 91..105;
    pub const INCOME: Range<usize> = 105..115;
}

/// Posições em `DESPESA_INDIVIDUAL.txt`, conforme o programa de leitura do IBGE.
mod expense {
    use std::ops::Range;

    pub const TABLE: Range<usize> = 21..23;
    /// Cinco primeiros dígitos do produto, usados pelo tradutor do IBGE.
    pub const PRODUCT: Range<usize> = 25..30;
    pub const MONTHS: Range<usize> = 46..48;
    pub const VALUE: Range<usize> = 63..73;
    pub const YEARLY_FACTOR: Range<usize> = 74..76;
}

#[derive(Default)]
struct Family {
    weight: Option<f64>,
    income: Option<f64>,
    health: f64,
    medication: f64,
    insurance: f64,
}

fn text(line: &[u8], range: Range<usize>) -> Result<&str, PortError> {
    line.get(range)
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .map(str::trim)
        .ok_or_else(|| PortError::TabularDecodeError("Linha curta demais para a POF".into()))
}

fn number(line: &[u8], range: Range<usize>) -> Result<Option<f64>, PortError> {
    Ok(text(line, range)?.parse().ok())
}

/// Produtos de "Assistência à saúde" (grupo 1106 do `Tradutor_Despesa_Geral`).
fn is_health(product: u32) -> bool {
    matches!(product, 29_001..=29_999 | 30_034 | 42_001..=42_999)
}

/// Produtos de "Remédios" (grupo 110601).
fn is_medication(product: u32) -> bool {
    matches!(
        product,
        29_001..=29_026
            | 29_043..=29_057
            | 29_059..=29_067
            | 29_069..=29_082
            | 29_084..=29_086
            | 29_088..=29_089
            | 29_999
    )
}

/// Produtos de "Plano/seguro saúde" (grupo 110602).
fn is_insurance(product: u32) -> bool {
    matches!(product, 42_001..=42_004 | 42_056)
}

/// Adaptador SPI para o gasto das famílias com saúde na POF 2017-2018.
///
/// Cada linha é uma unidade de consumo (família). Os gastos são médias mensais em reais de janeiro
/// de 2018, somando os produtos do grupo "Assistência à saúde" do tradutor de despesas do IBGE:
///
/// $$G = \\frac{1}{12} \\sum_i v_i \\cdot n_i \\cdot a_i$$
///
/// em que $v_i$ é o valor deflacionado, $n_i$ o número de meses informado (só nos quadros pagos
/// mensalmente) e $a_i$ o fator de anualização. Inclui despesas não monetárias.
///
/// O gasto é catastrófico quando passa de 10% da renda da família.
#[derive(Debug, Default, Clone)]
pub struct IbgePofDataSource;

impl IbgePofDataSource {
    /// Cria uma nova instância de `IbgePofDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn read_residents(
        reader: impl Read,
        uf: Option<&str>,
        limit: usize,
    ) -> Result<BTreeMap<String, Family>, PortError> {
        let mut families: BTreeMap<String, Family> = BTreeMap::new();
        for_each_line(reader, |line| {
            if uf.is_some_and(|code| line.get(UF) != Some(code.as_bytes())) {
                return Ok(true);
            }
            let id = text(line, FAMILY)?;
            if !families.contains_key(id) {
                if families.len() >= limit {
                    return Ok(false);
                }
                let family = Family {
                    weight: number(line, resident::WEIGHT)?,
                    income: number(line, resident::INCOME)?,
                    ..Family::default()
                };
                families.insert(id.to_string(), family);
            }
            Ok(true)
        })?;
        Ok(families)
    }

    fn add_expenses(
        reader: impl Read,
        families: &mut BTreeMap<String, Family>,
    ) -> Result<(), PortError> {
        for_each_line(reader, |line| {
            let Some(family) = families.get_mut(text(line, FAMILY)?) else {
                return Ok(true);
            };
            let product = text(line, expense::PRODUCT)?.parse().unwrap_or(0);
            if !is_health(product) {
                return Ok(true);
            }
            let (Some(value), Some(factor)) = (
                number(line, expense::VALUE)?,
                number(line, expense::YEARLY_FACTOR)?,
            ) else {
                return Ok(true);
            };
            // Nestes quadros o valor é mensal e vem com o número de meses em que foi pago
            let months = match text(line, expense::TABLE)? {
                "44" | "47" | "48" | "49" | "50" => number(line, expense::MONTHS)?.unwrap_or(1.0),
                _ => 1.0,
            };
            let monthly = value * months * factor / 12.0;
            family.health += monthly;
            if is_medication(product) {
                family.medication += monthly;
            } else if is_insurance(product) {
                family.insurance += monthly;
            }
            Ok(true)
        })
    }

    fn decode(
        bytes: Vec<u8>,
        uf: Option<&str>,
        limit: usize,
        mut writer: BatchWriter,
    ) -> Result<RecordBatch, PortError> {
        let invalid = |e| PortError::DecompressionError(format!("ZIP da POF inválido: {e}"));
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;
        let mut families =
            Self::read_residents(zip.by_name("MORADOR.txt").map_err(invalid)?, uf, limit)?;
        Self::add_expenses(
            zip.by_name("DESPESA_INDIVIDUAL.txt").map_err(invalid)?,
            &mut families,
        )?;
        for (id, family) in families {
            let catastrophic = family
                .income
                .filter(|&income| income > 0.0)
                .map(|income| family.health > CATASTROPHIC_SHARE * income);
            let state = id[UF].to_string();
            writer.push([
                id.into(),
                state.into(),
                Cell::Number(2018.0),
                family.income.into(),
                family.health.into(),
                family.medication.into(),
                family.insurance.into(),
                catastrophic.into(),
                family.weight.into(),
            ])?;
        }
        writer.finish()
    }
}

#[async_trait]
impl HealthDataSourceSPI for IbgePofDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "ibge.pof",
            display_name: "Pesquisa de Orçamentos Familiares (POF)",
            maintaining_agency: "Instituto Brasileiro de Geografia e Estatística (IBGE)",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::SocioDemographic,
            temporal_resolution: "Quinquenal",
            spatial_resolution: "Domicílio / UF / Grande Região",
            supported_years: 2017..=2018,
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_pof_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        check_year("A POF", params, &[2017, 2018])?;
        Ok(URI.into())
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let uri = self.resolve_locator(params)?;
        let uf = uf_filter(params)?.map(|(_, code)| code);
        let limit = row_limit(params)?;
        let writer = BatchWriter::new(self.target_schema())?;
        let bytes = context.transport.fetch_bytes(&uri).await?;
        let batch = run_blocking(move || Self::decode(bytes, uf, limit, writer)).await?;
        Ok(vec![with_source_uri(batch, &uri)?])
    }
}
