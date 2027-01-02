// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! População residente por município, sexo e idade (SVSA/Ministério da Saúde, com o IBGE).
//!
//! Um arquivo por ano, com o país inteiro. A idade vai de 0 a 79, ano a ano, e `80` reúne 80 anos
//! ou mais. Método e limites: nota técnica `IBGE/doc/NT-POPULACAO-RESIDENTE-2000-2024.pdf`, no
//! servidor do DATASUS.

use std::io::{Cursor, Read};
use std::sync::Arc;

use arrow::array::RecordBatch;
use arrow::datatypes::Schema;
use async_trait::async_trait;

use crate::decoders::dbf::reader::DbfDecoder;
use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMaturity, SourceMetadata, current_year,
};
use crate::sources::datasus::helpers::{get_str_value, get_u16_value, get_u32_value};
use crate::sources::tabular::{BatchWriter, Cell, row_limit, run_blocking, uf_filter};

const FIRST_YEAR: u16 = 2000;
const COLUMNS: [&str; 5] = ["COD_MUN", "ANO", "SEXO", "IDADE", "POP"];

/// Estimativas municipais de população por sexo e idade.
#[derive(Debug, Default, Clone)]
pub struct PopSvsDataSource;

impl PopSvsDataSource {
    /// Cria uma nova instância de `PopSvsDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Extrai `POPaa.dbf`. O ZIP de 2025 também guarda a versão anterior, com outro nome.
    fn table(bytes: Vec<u8>, year: u16) -> Result<Vec<u8>, PortError> {
        let invalid = |e: &dyn std::fmt::Display| {
            PortError::DecompressionError(format!("ZIP da população inválido: {e}"))
        };
        let wanted = format!("POP{:02}.DBF", year % 100);
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| invalid(&e))?;
        let name = zip
            .file_names()
            .filter_map(Result::ok)
            .find(|name| name.to_ascii_uppercase() == wanted)
            .map(|name| name.into_owned())
            .ok_or_else(|| PortError::TabularDecodeError(format!("'{wanted}' ausente no ZIP")))?;
        let mut table = Vec::new();
        zip.by_name(&name)
            .map_err(|e| invalid(&e))?
            .read_to_end(&mut table)
            .map_err(|e| invalid(&e))?;
        Ok(table)
    }

    fn decode(
        table: &[u8],
        year: u16,
        uf: Option<&str>,
        limit: usize,
        mut writer: BatchWriter,
    ) -> Result<RecordBatch, PortError> {
        let raw = DbfDecoder::new().decode_to_record_batch(table)?;
        let columns = COLUMNS.map(|wanted| {
            raw.schema()
                .fields()
                .iter()
                .find(|f| f.name().eq_ignore_ascii_case(wanted))
                .map(|f| f.name().clone())
                .ok_or_else(|| {
                    PortError::TabularDecodeError(format!("Coluna '{wanted}' ausente na população"))
                })
        });
        let [city, file_year, sex, age, people] = columns;
        let (city, file_year, sex, age, people) = (city?, file_year?, sex?, age?, people?);
        for row in 0..raw.num_rows() {
            let code = get_str_value(&raw, &city, row).unwrap_or_default();
            if uf.is_some_and(|uf| !code.starts_with(uf)) {
                continue;
            }
            if writer.rows() >= limit {
                break;
            }
            // É denominador: uma linha ilegível deixaria a população menor sem ninguém notar
            let unreadable = || {
                PortError::TabularDecodeError(format!("Linha {} da população ilegível", row + 1))
            };
            let sex = match get_str_value(&raw, &sex, row) {
                Some("1") => "M",
                Some("2") => "F",
                _ => return Err(unreadable()),
            };
            let age = get_u16_value(&raw, &age, row)
                .filter(|age| *age <= 80)
                .ok_or_else(unreadable)?;
            let people = get_u32_value(&raw, &people, row).ok_or_else(unreadable)?;
            if code.len() != 7 || get_u16_value(&raw, &file_year, row) != Some(year) {
                return Err(unreadable());
            }
            writer.push([
                code.into(),
                Cell::Number(f64::from(year)),
                sex.into(),
                Cell::Number(f64::from(age)),
                Cell::Number(f64::from(people)),
            ])?;
        }
        writer.finish()
    }
}

#[async_trait]
impl HealthDataSourceSPI for PopSvsDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "datasus.popsvs",
            display_name: "População Residente por Município, Sexo e Idade (POPSVS)",
            maintaining_agency: "Ministério da Saúde (SVSA / DATASUS - Brasil), com o IBGE",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::SocioDemographic,
            temporal_resolution: "Anual (1º de julho)",
            spatial_resolution: "Municipal (IBGE 7 dígitos)",
            supported_years: FIRST_YEAR..=current_year(),
            requires_authentication: false,
        }
    }

    fn maturity(&self) -> SourceMaturity {
        SourceMaturity::Stable
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_resident_population_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        if params.year < FIRST_YEAR {
            return Err(PortError::ResourceNotFound(format!(
                "População por município, sexo e idade: a série começa em {FIRST_YEAR}"
            )));
        }
        Ok(format!(
            "ftp://ftp.datasus.gov.br/dissemin/publicos/IBGE/POPSVS/POPSBR{:02}.zip",
            params.year % 100
        ))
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
        let batch =
            run_blocking(move || Self::decode(&Self::table(bytes, year)?, year, uf, limit, writer))
                .await?;
        Ok(vec![batch])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::tabular::tests::zip_with;

    #[test]
    fn test_reads_only_the_current_version() {
        let zip = zip_with(&[("POP25_2510.dbf", b"antiga"), ("pop25.dbf", b"atual")]);
        assert_eq!(
            PopSvsDataSource::table(zip.clone(), 2025).unwrap(),
            b"atual"
        );
        assert!(PopSvsDataSource::table(zip, 2024).is_err());
        assert!(PopSvsDataSource::table(b"<html>".to_vec(), 2025).is_err());
    }

    #[test]
    fn test_damaged_table_is_an_error() {
        for bytes in [&b""[..], b"\x03", &[0xff; 400]] {
            let writer = BatchWriter::new(PopSvsDataSource::new().target_schema()).unwrap();
            assert!(PopSvsDataSource::decode(bytes, 2022, None, usize::MAX, writer).is_err());
        }
    }
}
