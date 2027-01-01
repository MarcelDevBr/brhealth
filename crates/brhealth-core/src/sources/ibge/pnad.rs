// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI da PNAD Contínua Trimestral (IBGE).
//!
//! Microdados em texto de largura fixa, um ZIP de cerca de 200 MB por trimestre.

use std::sync::Arc;

use arrow::datatypes::Schema;
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::with_source_uri;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMetadata,
};
use crate::sources::tabular::{
    BatchWriter, Cell, ZipEntry, check_year, for_each_line, read_remote, row_limit, run_blocking,
    uf_filter,
};

/// Posições no arquivo, conforme `input_PNADC_trimestral.txt` do IBGE (início em zero).
mod layout {
    use std::ops::Range;

    pub const YEAR: Range<usize> = 0..4;
    pub const QUARTER: Range<usize> = 4..5;
    pub const UF: Range<usize> = 5..7;
    pub const UPA: Range<usize> = 11..20;
    /// Número do domicílio (V1008) e painel (V1014).
    pub const HOUSEHOLD: Range<usize> = 27..31;
    pub const WEIGHT: Range<usize> = 49..64;
    pub const ROLE: Range<usize> = 92..94;
    pub const SEX: Range<usize> = 94..95;
    /// Moradores, sem pensionistas, empregados domésticos e parentes destes (VD2003).
    pub const MEMBERS: Range<usize> = 399..401;
    pub const SCHOOLING: Range<usize> = 405..407;
    /// Rendimento habitual de todos os trabalhos (VD4019).
    pub const LABOR_INCOME: Range<usize> = 443..451;
}

/// Domicílio em leitura. Os moradores vêm em linhas seguidas.
#[derive(Default)]
struct Household {
    id: String,
    year: Option<f64>,
    quarter: Option<f64>,
    uf: String,
    weight: Option<f64>,
    members: Option<f64>,
    head_sex: Option<&'static str>,
    head_schooling: Option<f64>,
    labor_income: f64,
}

fn text(line: &[u8], range: std::ops::Range<usize>) -> &str {
    line.get(range)
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .unwrap_or_default()
        .trim()
}

fn number(line: &[u8], range: std::ops::Range<usize>) -> Option<f64> {
    text(line, range).parse().ok()
}

impl Household {
    fn id_of(line: &[u8]) -> String {
        format!(
            "{}{}",
            text(line, layout::UPA),
            text(line, layout::HOUSEHOLD)
        )
    }

    fn new(line: &[u8], id: String) -> Self {
        Self {
            id,
            year: number(line, layout::YEAR),
            quarter: number(line, layout::QUARTER),
            uf: text(line, layout::UF).to_string(),
            weight: number(line, layout::WEIGHT),
            members: number(line, layout::MEMBERS),
            ..Self::default()
        }
    }

    fn add_person(&mut self, line: &[u8]) {
        let role = text(line, layout::ROLE);
        if role == "01" {
            self.head_sex = match text(line, layout::SEX) {
                "1" => Some("M"),
                "2" => Some("F"),
                _ => None,
            };
            self.head_schooling = number(line, layout::SCHOOLING);
        }
        // Pensionista, empregado doméstico e parente deste não compõem a renda do domicílio
        if !matches!(role, "17" | "18" | "19") {
            self.labor_income += number(line, layout::LABOR_INCOME).unwrap_or(0.0);
        }
    }

    fn write(self, writer: &mut BatchWriter) -> Result<(), PortError> {
        let per_capita = self
            .members
            .filter(|&members| members > 0.0)
            .map(|members| self.labor_income / members);
        writer.push([
            self.id.into(),
            self.year.into(),
            self.quarter.into(),
            self.uf.into(),
            self.weight.into(),
            self.head_sex.into(),
            Cell::Null,
            Cell::Null,
            self.head_schooling.into(),
            per_capita.into(),
        ])
    }
}

/// Adaptador SPI para os domicílios da PNAD Contínua Trimestral.
///
/// Cada linha é um domicílio, com sexo e anos de estudo da pessoa responsável. A edição trimestral
/// só tem rendimento do trabalho: a renda domiciliar total e o plano de saúde não são coletados
/// nela e ficam nulos. Estimativas exigem o peso amostral.
///
/// O mês escolhe o trimestre; sem mês, vêm todos os trimestres publicados do ano.
#[derive(Debug, Default, Clone)]
pub struct IbgePnadDataSource;

impl IbgePnadDataSource {
    /// Cria uma nova instância de `IbgePnadDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Trimestres pedidos: o do mês ou todos.
    fn quarters(params: &DataQueryParams) -> std::ops::RangeInclusive<u8> {
        match params.month {
            Some(month) => {
                let quarter = month.saturating_sub(1) / 3 + 1;
                quarter..=quarter
            }
            None => 1..=4,
        }
    }

    /// Procura o arquivo do trimestre na listagem da pasta. O nome termina na data da última
    /// revisão, que muda quando o IBGE recalcula os pesos.
    fn find_file(listing: &str, quarter: u8, year: u16) -> Option<&str> {
        let start = format!("PNADC_{quarter:02}{year}");
        listing
            .split('"')
            .filter(|name| name.starts_with(&start) && name.ends_with(".zip"))
            .max()
    }

    fn decode(
        reader: impl std::io::Read,
        uf: Option<&str>,
        limit: usize,
        mut writer: BatchWriter,
    ) -> Result<RecordBatch, PortError> {
        let mut current: Option<Household> = None;
        for_each_line(reader, |line| {
            if line.len() < layout::LABOR_INCOME.start {
                return Err(PortError::TabularDecodeError(
                    "Linha curta demais para a PNAD Contínua".into(),
                ));
            }
            if uf.is_some_and(|code| &line[layout::UF] != code.as_bytes()) {
                return Ok(true);
            }
            let id = Household::id_of(line);
            if current.as_ref().is_none_or(|home| home.id != id) {
                if let Some(done) = current.replace(Household::new(line, id)) {
                    done.write(&mut writer)?;
                }
                if writer.rows() >= limit {
                    current = None;
                    return Ok(false);
                }
            }
            if let Some(home) = &mut current {
                home.add_person(line);
            }
            Ok(true)
        })?;
        if let Some(last) = current {
            last.write(&mut writer)?;
        }
        writer.finish()
    }
}

#[async_trait]
impl HealthDataSourceSPI for IbgePnadDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "ibge.pnad",
            display_name: "IBGE PNAD Contínua - Pesquisa Nacional por Amostra de Domicílios",
            maintaining_agency: "Instituto Brasileiro de Geografia e Estatística (IBGE)",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::SocioDemographic,
            temporal_resolution: "Trimestral",
            spatial_resolution: "Unidade Federativa / Grande Região",
            supported_years: 2012..=2026,
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_socioeconomic_pnad_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        check_year(
            "A PNAD Contínua",
            params,
            &self.metadata().supported_years.collect::<Vec<_>>(),
        )?;
        Ok(format!(
            "https://ftp.ibge.gov.br/Trabalho_e_Rendimento/Pesquisa_Nacional_por_Amostra_de_Domicilios_continua/Trimestral/Microdados/{}/",
            params.year
        ))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let folder = self.resolve_locator(params)?;
        let uf = uf_filter(params)?.map(|(_, code)| code);
        let limit = row_limit(params)?;
        let listing = context.transport.fetch_bytes(&folder).await?;
        let listing = String::from_utf8_lossy(&listing);

        let mut batches = Vec::new();
        let mut sources = Vec::new();
        for quarter in Self::quarters(params) {
            let Some(file) = Self::find_file(&listing, quarter, params.year) else {
                continue;
            };
            let uri = format!("{folder}{file}");
            let writer = BatchWriter::new(self.target_schema())?;
            batches.push(
                read_remote(context.transport.as_ref(), &uri, move |reader| {
                    Self::decode(ZipEntry::open(reader)?, uf, limit, writer)
                })
                .await?,
            );
            sources.push(uri);
        }
        if batches.is_empty() {
            return Err(PortError::ResourceNotFound(format!(
                "O IBGE não publicou a PNAD Contínua do período pedido em {folder}"
            )));
        }
        let schema = self.target_schema();
        let joined = run_blocking(move || {
            arrow::compute::concat_batches(&schema, &batches)
                .map_err(|e| PortError::TransformationError(e.to_string()))
        })
        .await?;
        Ok(vec![with_source_uri(joined, &sources.join(" "))?])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Linha com os campos usados nas posições oficiais.
    fn person(home: &str, role: &str, sex: &str, income: &str) -> String {
        let mut line = vec![b' '; 460];
        for (range, value) in [
            (layout::YEAR, "2023"),
            (layout::QUARTER, "1"),
            (layout::UF, "12"),
            (layout::UPA, "120000001"),
            (layout::HOUSEHOLD, home),
            (layout::WEIGHT, "00000510.936007"),
            (layout::ROLE, role),
            (layout::SEX, sex),
            (layout::MEMBERS, "02"),
            (layout::SCHOOLING, "12"),
            (layout::LABOR_INCOME, income),
        ] {
            line[range].copy_from_slice(value.as_bytes());
        }
        String::from_utf8(line).unwrap()
    }

    #[test]
    fn test_groups_people_into_households() {
        use arrow::array::AsArray;
        use arrow::datatypes::Float64Type;

        let text = [
            person("0111", "01", "2", "00003000"),
            person("0111", "02", "1", "00001000"),
            person("0111", "18", "2", "00009999"),
            person("0211", "01", "1", "        "),
        ]
        .join("\r\n");
        let schema = IbgePnadDataSource::new().target_schema();
        let decode = |uf, limit| {
            let writer = BatchWriter::new(schema.clone()).unwrap();
            IbgePnadDataSource::decode(text.as_bytes(), uf, limit, writer).unwrap()
        };
        let batch = decode(None, usize::MAX);
        assert_eq!(batch.num_rows(), 2);
        let income = batch.column_by_name("per_capita_labor_income").unwrap();
        let income = income.as_primitive::<Float64Type>();
        // A empregada doméstica não entra: (3000 + 1000) / 2
        assert_eq!((income.value(0), income.value(1)), (2000.0, 0.0));
        let sex = batch.column_by_name("head_of_household_sex").unwrap();
        assert_eq!(sex.as_string::<i32>().value(0), "F");
        assert_eq!(decode(Some("11"), usize::MAX).num_rows(), 0);
        assert_eq!(decode(None, 1).num_rows(), 1);
    }

    #[test]
    fn test_find_latest_revision() {
        let listing =
            r#"<a href="PNADC_012023_20240101.zip"> <a href="PNADC_012023_20250815.zip">"#;
        assert_eq!(
            IbgePnadDataSource::find_file(listing, 1, 2023),
            Some("PNADC_012023_20250815.zip")
        );
        assert_eq!(IbgePnadDataSource::find_file(listing, 2, 2023), None);
    }
}
