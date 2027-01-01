// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do SISCAN (Sistema de Informação do Câncer).
//!
//! Microdados nacionais de 2013 a 2025, um CSV por ano e tipo de exame.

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
use crate::sources::tabular::{
    BatchWriter, Cell, CsvTable, TextEncoding, month_filter, read_remote, row_limit, uf_filter,
};

/// BI-RADS por código, conforme a tabela `CBIRARDS.CNV` do TabWin do SISCAN.
const BIRADS: [&str; 7] = [
    "BI-RADS 0",
    "BI-RADS 1",
    "BI-RADS 2",
    "BI-RADS 3",
    "BI-RADS 4",
    "BI-RADS 5",
    "BI-RADS 6",
];

/// Laudo por código, conforme a tabela `laudo_citopatologico.cnv` do TabWin do SISCAN.
const PAP_SMEAR: [&str; 13] = [
    "Carcinoma epidermoide invasor",
    "Adenocarcinoma invasor",
    "Adenocarcinoma in situ",
    "Lesão intraepitelial de alto grau",
    "Atipia glandular indeterminada, alto grau",
    "ASC-H",
    "Origem indefinida, alto grau",
    "Lesão intraepitelial de baixo grau",
    "Atipia glandular indeterminada, não neoplásica",
    "ASC-US",
    "Origem indefinida, não neoplásica",
    "Outras neoplasias",
    "Negativo",
];

/// Indicação da mamografia, conforme a tabela `INDICLINIC.CNV`.
const MAMMOGRAM_INDICATIONS: [&str; 2] = ["Diagnóstica", "Rastreamento"];

/// Motivo do citopatológico, conforme a tabela `motivo_exame.CNV`.
const PAP_SMEAR_REASONS: [&str; 3] = ["Rastreamento", "Repetição", "Seguimento"];

/// Coluna do arquivo e o significado dos códigos, a partir de 1.
type Coded = (&'static str, &'static [&'static str]);

struct Exam {
    name: &'static str,
    cancer: &'static str,
    period: &'static str,
    age: Option<&'static str>,
    indication: Option<Coded>,
    result: Option<Coded>,
}

const EXAMS: [Exam; 5] = [
    Exam {
        name: "MAMOGRAFIA",
        cancer: "BREAST",
        period: "NU_ANO_MES_COMPETENCIA",
        age: Some("CO_IDADE_PACIENTE"),
        indication: Some(("CO_IND_CLINICA", &MAMMOGRAM_INDICATIONS)),
        result: Some(("CO_BIRADS", &BIRADS)),
    },
    Exam {
        name: "CITO_COLO",
        cancer: "CERVICAL",
        period: "CO_ANO_MES_LIBERACAO",
        age: Some("CO_IDADE_PACIENTE"),
        indication: Some(("TP_MOTIVO_EXAME", &PAP_SMEAR_REASONS)),
        result: Some(("CO_LAUDO_CITOPATOLOGICO", &PAP_SMEAR)),
    },
    Exam {
        name: "CITO_MAMA",
        cancer: "BREAST",
        period: "NU_ANO_MES_COMPETENCIA",
        age: None,
        indication: None,
        result: None,
    },
    Exam {
        name: "HISTO_COLO",
        cancer: "CERVICAL",
        period: "CO_ANO_MES_COMPETENCIA",
        age: None,
        indication: None,
        result: None,
    },
    Exam {
        name: "HISTO_MAMA",
        cancer: "BREAST",
        period: "NU_ANO_MES_COMPETENCIA",
        age: Some("CO_IDADE_PACIENTE"),
        indication: None,
        result: None,
    },
];

/// Adaptador SPI para os exames de rastreamento e diagnóstico do SISCAN.
///
/// O filtro `exam_type` escolhe o exame: `MAMOGRAFIA` (padrão), `CITO_COLO`, `CITO_MAMA`,
/// `HISTO_COLO` ou `HISTO_MAMA`. A UF é a de residência. O arquivo não traz o dia do exame, só
/// a competência, e por isso `exam_date` fica nulo. Os resultados de `CITO_MAMA` e dos
/// histopatológicos ainda não são interpretados e também ficam nulos.
///
/// Mamografias e citopatológicos do colo têm de 0,5 a 2 GB por ano.
#[derive(Debug, Default, Clone)]
pub struct SiscanDataSource;

impl SiscanDataSource {
    /// Cria uma nova instância de `SiscanDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn exam(params: &DataQueryParams) -> Result<&'static Exam, PortError> {
        let wanted = params
            .extra_filters
            .get("exam_type")
            .map_or("MAMOGRAFIA".into(), |name| name.to_uppercase());
        let wanted = match wanted.as_str() {
            "MAM" | "MAMO" => "MAMOGRAFIA",
            "CIT" | "CITO" => "CITO_COLO",
            other => other,
        };
        EXAMS
            .iter()
            .find(|exam| exam.name == wanted)
            .ok_or_else(|| {
                PortError::ValidationError(format!(
                    "Exame '{wanted}' desconhecido no SISCAN. Use {}",
                    EXAMS.map(|exam| exam.name).join(", ")
                ))
            })
    }

    /// Significado de um código numérico que começa em 1.
    fn meaning(code: Option<f64>, labels: &'static [&'static str]) -> Option<&'static str> {
        let position = (code? as usize).checked_sub(1)?;
        labels.get(position).copied()
    }
}

#[async_trait]
impl HealthDataSourceSPI for SiscanDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "datasus.siscan",
            display_name: "SISCAN / SISMAMA / SISCOLO - Sistema de Informação do Câncer",
            maintaining_agency: "INCA / DATASUS / Ministério da Saúde",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::ClinicalMorbidity,
            temporal_resolution: "Mensal",
            spatial_resolution: "Município / Estabelecimento (IBGE)",
            supported_years: 2013..=2025,
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_cancer_screening_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        if !self.metadata().supported_years.contains(&params.year) {
            return Err(PortError::ResourceNotFound(format!(
                "O SISCAN publica dados de 2013 a 2025, não de {}",
                params.year
            )));
        }
        Ok(format!(
            "ftp://ftp.datasus.gov.br/dissemin/publicos/SISCAN/SISCAN/SISCAN_{}_{}.csv",
            Self::exam(params)?.name,
            params.year
        ))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let uri = self.resolve_locator(params)?;
        let exam = Self::exam(params)?;
        let uf = uf_filter(params)?;
        let month = month_filter(params);
        let limit = row_limit(params)?;
        let schema = self.target_schema();

        let batch = read_remote(context.transport.as_ref(), &uri, move |reader| {
            // 2013 é separado por vírgula; os demais anos, por ponto e vírgula
            let mut table = CsvTable::detect(reader, TextEncoding::Latin1)?;
            let id = table
                .find_column(|name| name.starts_with("CO_SEQ_SISCAN_"))
                .ok_or_else(|| PortError::TabularDecodeError("O arquivo não é do SISCAN".into()))?;
            let state = table.column("CO_UF_RESIDENCIA")?;
            let city = table.column("CO_MUN_RESIDENCIA")?;
            let period = table.column(exam.period)?;
            let age = exam.age.map(|name| table.column(name)).transpose()?;
            let coded = |source: Option<Coded>| -> Result<_, PortError> {
                source
                    .map(|(name, labels)| Ok((table.column(name)?, labels)))
                    .transpose()
            };
            let indication = coded(exam.indication)?;
            let result = coded(exam.result)?;

            let mut writer = BatchWriter::new(schema)?;
            while writer.rows() < limit && table.advance()? {
                if uf.is_some_and(|(_, code)| !table.equals(state, code))
                    || month.as_ref().is_some_and(|m| !table.equals(period, m))
                {
                    continue;
                }
                let label = |source: Option<(usize, &'static [&'static str])>| {
                    source.and_then(|(column, labels)| Self::meaning(table.number(column), labels))
                };
                writer.push([
                    table.text(id).into(),
                    exam.cancer.into(),
                    Cell::Null,
                    table
                        .text(city)
                        .and_then(|code| harmonize_ibge_code(&code).ok())
                        .into(),
                    age.and_then(|column| table.number(column)).into(),
                    label(indication).into(),
                    label(result).into(),
                    Cell::Null,
                    table.text(period).into(),
                    exam.name.into(),
                ])?;
            }
            writer.finish()
        })
        .await?;
        Ok(vec![batch])
    }
}
