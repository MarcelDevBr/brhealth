// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI da Pesquisa Nacional de Saúde do Escolar (PeNSE - IBGE).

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
use std::io::Cursor;

use crate::domain::source_spi::with_source_uri;
use crate::sources::tabular::{
    BatchWriter, Cell, CsvTable, TextEncoding, check_year, row_limit, run_blocking, uf_filter,
};

/// Onde está cada informação em uma edição da pesquisa.
struct Edition {
    year: u16,
    uri: &'static str,
    file: &'static str,
    delimiter: u8,
    uf: &'static str,
    stratum: &'static str,
    school: &'static str,
    student: &'static str,
    sex: &'static str,
    age: &'static str,
    tobacco: &'static str,
    alcohol: &'static str,
    soda: &'static str,
    weight: &'static str,
    /// Faixas etárias por código, quando a idade exata não é publicada.
    age_groups: &'static [&'static str],
}

const EDITIONS: [Edition; 2] = [
    Edition {
        year: 2015,
        uri: "https://ftp.ibge.gov.br/pense/2015/microdados/PeNSE_2015_AMOSTRA1.zip",
        file: "PENSE_AMOSTRA1_ALUNO.CSV",
        delimiter: b';',
        uf: "UFCENSO",
        stratum: "ESTRATO_EXP",
        school: "ESCOLA",
        student: "ALUNO",
        sex: "VB01001",
        age: "VB01003",
        tobacco: "VB04003",
        alcohol: "VB05004",
        soda: "VB02013",
        weight: "PESO",
        age_groups: &[],
    },
    Edition {
        year: 2019,
        uri: "https://ftp.ibge.gov.br/pense/2019/microdados/Dados.zip",
        file: "PENSE2019_MICRODADOS.csv",
        delimiter: b',',
        uf: "UF",
        stratum: "ESTRATO",
        school: "ESCOLA",
        student: "ALUNO",
        sex: "B01001A",
        age: "B01003",
        tobacco: "B04003",
        alcohol: "B05004A",
        soda: "B02013",
        weight: "PESO_ALUNO_FREQ",
        age_groups: &[
            "Menos de 13 anos",
            "13 a 15 anos",
            "16 ou 17 anos",
            "18 anos ou mais",
        ],
    },
];

/// Uso nos últimos 30 dias: 1 é nenhum dia, 2 a 7 é algum, -1 é pergunta pulada.
fn used_in_last_month(code: Option<f64>) -> Option<bool> {
    match code? as i64 {
        -1 | 1 => Some(false),
        2..=7 => Some(true),
        _ => None,
    }
}

/// Dias da última semana em que tomou refrigerante: 1 é nenhum e 8 é todos.
fn every_day(code: Option<f64>) -> Option<bool> {
    match code? as i64 {
        1..=7 => Some(false),
        8 => Some(true),
        _ => None,
    }
}

/// Adaptador SPI para as respostas dos alunos na PeNSE de 2015 e 2019.
///
/// Em 2015, é a amostra 1 (9º ano do ensino fundamental). Em 2019, são os alunos de 13 a 17 anos e
/// a idade só vem por faixa (`age_group`). O município só é identificado nas capitais, e por isso
/// o território é sempre a UF. Estimativas exigem o peso amostral.
///
/// Quem respondeu que nunca fumou ou nunca bebeu não recebe a pergunta sobre os últimos 30 dias e
/// conta como "não". Abandono e falta de resposta ficam nulos.
#[derive(Debug, Default, Clone)]
pub struct IbgePenseDataSource;

impl IbgePenseDataSource {
    /// Cria uma nova instância de `IbgePenseDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn edition(params: &DataQueryParams) -> Result<&'static Edition, PortError> {
        check_year("A PeNSE", params, &EDITIONS.map(|edition| edition.year))?;
        EDITIONS
            .iter()
            .find(|edition| edition.year == params.year)
            .ok_or_else(|| PortError::ResourceNotFound(format!("PeNSE {}", params.year)))
    }

    fn decode(
        bytes: Vec<u8>,
        edition: &Edition,
        uf: Option<&str>,
        limit: usize,
        mut writer: BatchWriter,
    ) -> Result<RecordBatch, PortError> {
        let invalid = |e| PortError::DecompressionError(format!("ZIP da PeNSE inválido: {e}"));
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(invalid)?;
        let name = zip
            .file_names()
            .flatten()
            .find(|name| name.ends_with(edition.file))
            .map(|name| name.into_owned())
            .ok_or_else(|| {
                PortError::TabularDecodeError(format!("'{}' não está no ZIP", edition.file))
            })?;
        let file = zip.by_name(&name).map_err(invalid)?;
        let mut table = CsvTable::new(file, edition.delimiter, TextEncoding::Latin1)?;
        let state = table.column(edition.uf)?;
        let stratum = table.column(edition.stratum)?;
        let school = table.column(edition.school)?;
        let student = table.column(edition.student)?;
        let class = table.column("TURMA")?;
        let sex = table.column(edition.sex)?;
        let age = table.column(edition.age)?;
        let tobacco = table.column(edition.tobacco)?;
        let alcohol = table.column(edition.alcohol)?;
        let soda = table.column(edition.soda)?;
        let activity = table.column("TEMPOTOTAL")?;
        let weight = table.column(edition.weight)?;

        while writer.rows() < limit && table.advance()? {
            if uf.is_some_and(|code| !table.equals(state, code)) {
                continue;
            }
            // A numeração das escolas recomeça em cada estrato da amostra
            let join = |columns: &[usize]| {
                let parts: Vec<_> = columns.iter().filter_map(|&i| table.text(i)).collect();
                parts.join("-")
            };
            let id = join(&[stratum, school, class, student]);
            let code = table.number(age);
            let (years, group) = if edition.age_groups.is_empty() {
                (code.filter(|&years| years < 99.0), None)
            } else {
                let position = code.and_then(|code| (code as usize).checked_sub(1));
                (
                    None,
                    position.and_then(|i| edition.age_groups.get(i).copied()),
                )
            };
            let sex = match table.number(sex).map(|code| code as i64) {
                Some(1) => Some("M"),
                Some(2) => Some("F"),
                _ => None,
            };
            writer.push([
                id.into(),
                join(&[stratum, school]).into(),
                table.text(state).into(),
                Cell::Number(f64::from(edition.year)),
                years.into(),
                sex.into(),
                used_in_last_month(table.number(tobacco)).into(),
                used_in_last_month(table.number(alcohol)).into(),
                table.number(activity).into(),
                every_day(table.number(soda)).into(),
                table.number(weight).into(),
                group.into(),
            ])?;
        }
        writer.finish()
    }
}

#[async_trait]
impl HealthDataSourceSPI for IbgePenseDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "ibge.pense",
            display_name: "Pesquisa Nacional de Saúde do Escolar (PeNSE)",
            maintaining_agency: "IBGE / Ministério da Saúde",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::SocioDemographic,
            temporal_resolution: "Trienal",
            spatial_resolution: "Aluno / Escola / Município",
            supported_years: 2015..=2019,
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_pense_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        Ok(Self::edition(params)?.uri.into())
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let edition = Self::edition(params)?;
        let uf = uf_filter(params)?.map(|(_, code)| code);
        let limit = row_limit(params)?;
        let writer = BatchWriter::new(self.target_schema())?;
        let bytes = context.transport.fetch_bytes(edition.uri).await?;
        let batch = run_blocking(move || Self::decode(bytes, edition, uf, limit, writer)).await?;
        Ok(vec![with_source_uri(batch, edition.uri)?])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_answer_codes() {
        let used: Vec<_> = [-2.0, -1.0, 1.0, 2.0, 7.0, 9.0, 99.0]
            .map(|code| used_in_last_month(Some(code)))
            .to_vec();
        assert_eq!(
            used,
            [
                None,
                Some(false),
                Some(false),
                Some(true),
                Some(true),
                None,
                None
            ]
        );
        assert_eq!(every_day(Some(8.0)), Some(true));
        assert_eq!(every_day(Some(7.0)), Some(false));
        assert_eq!(every_day(Some(-2.0)), None);
    }
}
