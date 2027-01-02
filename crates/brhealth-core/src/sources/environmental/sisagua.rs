// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do SISAGUA (Vigilância da Qualidade da Água para Consumo Humano).
//!
//! Parâmetros básicos da vigilância, um CSV compactado por ano desde 2014.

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
use std::collections::HashMap;

use crate::domain::transforms::ibge::harmonize_ibge_code;
use crate::sources::datasus::helpers::parse_iso_date;
use crate::sources::tabular::{
    BatchWriter, Cell, CsvTable, TextEncoding, ZipEntry, month_filter, parse_number, read_remote,
    row_limit, uf_filter,
};

/// Uma amostra, com os resultados que chegaram até agora.
struct Sample {
    id: String,
    date: Option<i32>,
    city: Option<String>,
    system: Option<String>,
    point: Option<String>,
    coliforms: Option<bool>,
    e_coli: Option<bool>,
    chlorine: Option<f64>,
    turbidity: Option<f64>,
    fluoride: Option<f64>,
}

impl Sample {
    /// Guarda o resultado de um parâmetro. Os demais (cor, pH) não têm coluna no esquema.
    fn record(&mut self, parameter: &str, result: &str) {
        let parameter = parameter.to_lowercase();
        let number = || parse_number(result);
        if parameter.starts_with("turbidez") {
            self.turbidity = number();
        } else if parameter.starts_with("fluoreto") {
            self.fluoride = number();
        } else if parameter.starts_with("cloro residual livre") {
            self.chlorine = number();
        } else if parameter.starts_with("coliformes totais") {
            self.coliforms = Self::detected(result);
        } else if parameter.starts_with("escherichia") {
            self.e_coli = Self::detected(result);
        }
    }

    fn detected(result: &str) -> Option<bool> {
        let result = result.to_lowercase();
        if result.starts_with("ausen") {
            Some(false)
        } else if result.starts_with("presen") {
            Some(true)
        } else {
            None
        }
    }
}

/// Adaptador SPI para as amostras de água analisadas pela vigilância do SISAGUA.
///
/// A origem traz uma linha por parâmetro; aqui, cada amostra vira uma linha. Resultados abaixo do
/// limite de detecção ou de quantificação não têm valor numérico e ficam nulos.
#[derive(Debug, Default, Clone)]
pub struct SisaguaDataSource;

impl SisaguaDataSource {
    /// Cria uma nova instância de `SisaguaDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl HealthDataSourceSPI for SisaguaDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "environmental.sisagua",
            display_name: "SISAGUA - Vigilância da Qualidade da Água para Consumo Humano",
            maintaining_agency: "Ministério da Saúde / SVSA",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::EnvironmentalPlanetary,
            temporal_resolution: "Mensal",
            spatial_resolution: "Município / Ponto de Coleta (IBGE)",
            supported_years: 2014..=current_year(),
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_water_quality_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        if !self.metadata().supported_years.contains(&params.year) {
            return Err(PortError::ResourceNotFound(format!(
                "O SISAGUA publica dados a partir de 2014, não de {}",
                params.year
            )));
        }
        Ok(format!(
            "https://s3.sa-east-1.amazonaws.com/ckan.saude.gov.br/SISAGUA/vigilancia_parametros_basicos_{}_csv.zip",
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
            let state = table.column("SG_UF")?;
            let city = table.column("CO_MUNICIPIO_IBGE")?;
            let number = table.column("NU_AMOSTRA")?;
            let system = table.column("NU_SOLUCAO_ABASTECIMENTO")?;
            let date = table.column("DT_COLETA")?;
            let time = table.column("HR_COLETA")?;
            let point = table.column("TP_PONTO_COLETA")?;
            let parameter = table.column("PARAMETRO")?;
            let result = table.column("RESULTADO")?;

            // O número da amostra se repete entre municípios e coletas
            let mut positions: HashMap<String, usize> = HashMap::new();
            let mut samples: Vec<Sample> = Vec::new();
            while table.advance()? {
                if uf.is_some_and(|(sigla, _)| !table.equals(state, sigla)) {
                    continue;
                }
                let collected = table.text(date);
                if let Some(month) = &month {
                    let found: Option<String> = collected
                        .as_deref()
                        .map(|text| text.chars().filter(char::is_ascii_digit).take(6).collect());
                    if found.as_ref() != Some(month) {
                        continue;
                    }
                }
                let Some(id) = table.text(number) else {
                    continue;
                };
                let field = |column| table.text(column).unwrap_or_default();
                let key = [
                    id.as_ref(),
                    &field(city),
                    &field(date),
                    &field(time),
                    &field(system),
                    &field(point),
                ]
                .join("|");
                let position = match positions.get(&key) {
                    Some(position) => *position,
                    // Os parâmetros de uma amostra ficam espalhados pelo arquivo: o limite impede
                    // amostras novas, mas a leitura segue até o fim para completar as que entraram
                    None if samples.len() >= limit => continue,
                    None => {
                        samples.push(Sample {
                            id: id.to_string(),
                            date: collected.as_deref().and_then(parse_iso_date),
                            city: table
                                .text(city)
                                .and_then(|code| harmonize_ibge_code(&code).ok()),
                            system: table.text(system).map(Into::into),
                            point: table.text(point).map(Into::into),
                            coliforms: None,
                            e_coli: None,
                            chlorine: None,
                            turbidity: None,
                            fluoride: None,
                        });
                        positions.insert(key, samples.len() - 1);
                        samples.len() - 1
                    }
                };
                if let (Some(parameter), Some(result)) = (table.text(parameter), table.text(result))
                {
                    samples[position].record(&parameter, &result);
                }
            }

            let mut writer = BatchWriter::new(schema)?;
            for sample in samples {
                writer.push([
                    sample.id.into(),
                    sample.date.map_or(Cell::Null, Cell::Days),
                    sample.city.into(),
                    sample.system.into(),
                    sample.point.into(),
                    sample.coliforms.into(),
                    sample.e_coli.into(),
                    sample.chlorine.into(),
                    sample.turbidity.into(),
                    sample.fluoride.into(),
                ])?;
            }
            writer.finish()
        })
        .await?;
        Ok(vec![batch])
    }
}
