// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do Sistema de Informação em Saúde para a Atenção Básica (SISAB / e-SUS APS).
//!
//! Fornece cobertura da Estratégia Saúde da Família (ESF), equipes de Atenção Básica (eAB)
//! e produção assistencial municipal da Atenção Primária à Saúde (APS) no SUS, harmonizando
//! códigos IBGE de 6 dígitos para 7 dígitos com dígito verificador Luhn Módulo 10.

use std::sync::Arc;

use arrow::array::{
    Array, ArrayRef, Float32Array, Float32Builder, Float64Array, Int64Array, StringArray,
    StringBuilder, UInt32Builder,
};
use arrow::datatypes::Schema;
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use crate::decoders::csv::CsvDecoder;
use crate::decoders::json::JsonOdataDecoder;
use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMaturity, SourceMetadata, current_year,
};
use crate::domain::transforms::ibge::{harmonize_ibge_code, uf_to_ibge_code};
use crate::sources::datasus::helpers::{get_str_value, get_u32_value};

/// Adaptador SPI para o SISAB / e-SUS Atenção Primária (Ministério da Saúde / SAPS).
#[derive(Debug, Default, Clone)]
pub struct SisabDataSource;

impl SisabDataSource {
    /// Cria uma nova instância de `SisabDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn get_code_or_int(batch: &RecordBatch, col_name: &str, row: usize) -> Option<String> {
        let idx = batch.schema().index_of(col_name).ok()?;
        let col = batch.column(idx);
        if let Some(s) = col.as_any().downcast_ref::<StringArray>() {
            s.is_valid(row)
                .then(|| s.value(row).trim().to_string())
                .filter(|v| !v.is_empty())
        } else if let Some(n) = col.as_any().downcast_ref::<Int64Array>() {
            n.is_valid(row).then(|| n.value(row).to_string())
        } else {
            None
        }
    }

    fn get_flex_f32(batch: &RecordBatch, col_name: &str, row: usize) -> Option<f32> {
        let idx = batch.schema().index_of(col_name).ok()?;
        let col = batch.column(idx);
        if let Some(c) = col.as_any().downcast_ref::<Float64Array>() {
            c.is_valid(row).then(|| c.value(row) as f32)
        } else if let Some(c) = col.as_any().downcast_ref::<Float32Array>() {
            c.is_valid(row).then(|| c.value(row))
        } else if let Some(c) = col.as_any().downcast_ref::<Int64Array>() {
            c.is_valid(row).then(|| c.value(row) as f32)
        } else if let Some(c) = col.as_any().downcast_ref::<StringArray>() {
            c.is_valid(row)
                .then(|| c.value(row).trim().replace(',', ".").parse::<f32>().ok())
                .flatten()
        } else {
            None
        }
    }

    /// Lê uma contagem. A API antiga manda texto com vírgula de milhar (`"15,256"`).
    fn get_count(batch: &RecordBatch, columns: &[&str], row: usize) -> Option<u32> {
        columns.iter().find_map(|name| {
            get_u32_value(batch, name, row).or_else(|| {
                get_str_value(batch, name, row).and_then(|s| s.replace(',', "").parse().ok())
            })
        })
    }

    /// Converte `"01/2024"` em `"202401"`; outros formatos ficam como estão.
    fn normalize_competence(raw: &str) -> String {
        match raw.split_once('/') {
            Some((month, year)) => format!("{year}{month}"),
            None => raw.to_string(),
        }
    }

    fn decode_payload(raw_bytes: &[u8]) -> Result<RecordBatch, PortError> {
        let stripped = raw_bytes
            .strip_prefix(&[0xEF, 0xBB, 0xBF])
            .unwrap_or(raw_bytes);
        if stripped.is_empty() {
            return Err(PortError::TabularDecodeError(
                "Payload SISAB vazio".to_string(),
            ));
        }

        let first_non_ws = stripped.iter().copied().find(|b| !b.is_ascii_whitespace());

        if matches!(first_non_ws, Some(b'{' | b'[')) {
            JsonOdataDecoder::new().decode_to_record_batch(raw_bytes)
        } else {
            CsvDecoder::new().decode_to_record_batch(raw_bytes)
        }
    }

    /// Harmoniza o lote bruto SISAB (CSV ou JSON) para o schema canônico de Atenção Primária.
    pub fn harmonize_batch(&self, raw_batch: &RecordBatch) -> Result<RecordBatch, PortError> {
        let num_rows = raw_batch.num_rows();
        let target_schema = CanonicalSchemas::canonical_primary_care_schema();

        let mut mun_builder = StringBuilder::with_capacity(num_rows, num_rows * 7);
        let mut uf_builder = StringBuilder::with_capacity(num_rows, num_rows * 2);
        let mut comp_builder = StringBuilder::with_capacity(num_rows, num_rows * 6);
        let mut esf_builder = UInt32Builder::with_capacity(num_rows);
        let mut eab_builder = UInt32Builder::with_capacity(num_rows);
        let mut pop_cov_builder = UInt32Builder::with_capacity(num_rows);
        let mut cov_pct_builder = Float32Builder::with_capacity(num_rows);
        let mut consult_builder = UInt32Builder::with_capacity(num_rows);
        let mut visits_builder = UInt32Builder::with_capacity(num_rows);
        let mut prenatal_builder = UInt32Builder::with_capacity(num_rows);
        let mut ref_pop_builder = UInt32Builder::with_capacity(num_rows);
        let mut aps_cov_builder = Float32Builder::with_capacity(num_rows);

        for i in 0..num_rows {
            // 1. municipality_code (harmonizado para 7 dígitos IBGE)
            let raw_mun = Self::get_code_or_int(raw_batch, "CO_MUNICIPIO_IBGE", i)
                .or_else(|| Self::get_code_or_int(raw_batch, "coMunicipioIbge", i))
                .or_else(|| Self::get_code_or_int(raw_batch, "IBGE", i))
                .or_else(|| Self::get_code_or_int(raw_batch, "CD_MUN", i))
                .ok_or_else(|| {
                    PortError::TabularDecodeError(format!(
                        "Coluna obrigatória de município IBGE ausente na linha {i} do SISAB"
                    ))
                })?;

            let harmonized_mun = harmonize_ibge_code(&raw_mun).map_err(|e| {
                PortError::TabularDecodeError(format!(
                    "Código IBGE inválido '{raw_mun}' na linha {i} do SISAB: {e}"
                ))
            })?;
            mun_builder.append_value(harmonized_mun);

            // 2. state_uf
            if let Some(uf) = get_str_value(raw_batch, "SG_UF", i)
                .or_else(|| get_str_value(raw_batch, "sgUf", i))
                .or_else(|| get_str_value(raw_batch, "UF", i))
            {
                uf_builder.append_value(uf);
            } else {
                uf_builder.append_null();
            }

            // 3. competence_year_month
            let comp = Self::get_code_or_int(raw_batch, "NU_COMPETENCIA", i)
                .or_else(|| Self::get_code_or_int(raw_batch, "nuCompetencia", i))
                .or_else(|| Self::get_code_or_int(raw_batch, "nuComp", i))
                .or_else(|| Self::get_code_or_int(raw_batch, "COMPETENCIA", i))
                .ok_or_else(|| {
                    PortError::TabularDecodeError(format!(
                        "Competência ausente na linha {i} do SISAB"
                    ))
                })?;
            comp_builder.append_value(Self::normalize_competence(&comp));

            // 4. esf_teams_count
            esf_builder.append_option(Self::get_count(
                raw_batch,
                &["QT_EQUIPE_SF", "qtEquipeSf", "ESF_EQUIPES", "qtEsf"],
                i,
            ));

            // 5. eab_teams_count: eAB até 2020; eAP de 20h e 30h de 2021 em diante
            let eap = match (
                Self::get_count(raw_batch, &["qtEap30"], i),
                Self::get_count(raw_batch, &["qtEap20"], i),
            ) {
                (Some(h30), Some(h20)) => Some(h30 + h20),
                _ => None,
            };
            eab_builder.append_option(eap.or_else(|| {
                Self::get_count(
                    raw_batch,
                    &[
                        "QT_EQUIPE_AB",
                        "qtEquipeAb",
                        "EAB_EQUIPES",
                        "qtEAbParametrizada",
                    ],
                    i,
                )
            }));

            // 6. population_covered_esf
            pop_cov_builder.append_option(Self::get_count(
                raw_batch,
                &[
                    "QT_POPULACAO_COBERTA_SF",
                    "qtPopulacaoCobertaSf",
                    "POP_COBERTA_ESF",
                    "qtCoberturaSf",
                ],
                i,
            ));

            // 7. esf_coverage_percent
            if let Some(v) = Self::get_flex_f32(raw_batch, "PC_COBERTURA_SF", i)
                .or_else(|| Self::get_flex_f32(raw_batch, "pcCoberturaSf", i))
                .or_else(|| Self::get_flex_f32(raw_batch, "COBERTURA_ESF", i))
            {
                cov_pct_builder.append_value(v);
            } else {
                cov_pct_builder.append_null();
            }

            // 11 e 12. População de referência e cobertura potencial da APS
            ref_pop_builder.append_option(Self::get_count(raw_batch, &["qtPopulacao"], i));
            aps_cov_builder.append_option(Self::get_flex_f32(raw_batch, "qtCobertura", i));

            // 8. individual_consultations
            if let Some(v) = get_u32_value(raw_batch, "QT_ATENDIMENTO_INDIVIDUAL", i)
                .or_else(|| get_u32_value(raw_batch, "qtAtendimentoIndividual", i))
                .or_else(|| get_u32_value(raw_batch, "ATEND_INDIVIDUAIS", i))
            {
                consult_builder.append_value(v);
            } else {
                consult_builder.append_null();
            }

            // 9. home_visits
            if let Some(v) = get_u32_value(raw_batch, "QT_VISITA_DOMICILIAR", i)
                .or_else(|| get_u32_value(raw_batch, "qtVisitaDomiciliar", i))
                .or_else(|| get_u32_value(raw_batch, "VISITAS_DOMICILIARES", i))
            {
                visits_builder.append_value(v);
            } else {
                visits_builder.append_null();
            }

            // 10. prenatal_consultations
            if let Some(v) = get_u32_value(raw_batch, "QT_CONSULTA_PRENATAL", i)
                .or_else(|| get_u32_value(raw_batch, "qtConsultaPrenatal", i))
                .or_else(|| get_u32_value(raw_batch, "CONSULTAS_PRENATAL", i))
            {
                prenatal_builder.append_value(v);
            } else {
                prenatal_builder.append_null();
            }
        }

        let cols: Vec<ArrayRef> = vec![
            Arc::new(mun_builder.finish()),
            Arc::new(uf_builder.finish()),
            Arc::new(comp_builder.finish()),
            Arc::new(esf_builder.finish()),
            Arc::new(eab_builder.finish()),
            Arc::new(pop_cov_builder.finish()),
            Arc::new(cov_pct_builder.finish()),
            Arc::new(consult_builder.finish()),
            Arc::new(visits_builder.finish()),
            Arc::new(prenatal_builder.finish()),
            Arc::new(ref_pop_builder.finish()),
            Arc::new(aps_cov_builder.finish()),
        ];

        RecordBatch::try_new(target_schema, cols)
            .map_err(|e| PortError::TransformationError(e.to_string()))
    }
}

#[async_trait]
impl HealthDataSourceSPI for SisabDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "datasus.sisab",
            display_name: "Sistema de Informação em Saúde para a Atenção Básica (SISAB / e-SUS APS)",
            maintaining_agency: "Ministério da Saúde (SAPS / DATASUS - Brasil)",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::AssistanceInfrastructure,
            temporal_resolution: "Mensal",
            spatial_resolution: "Municipal (IBGE 7 dígitos)",
            supported_years: 2008..=current_year(),
            requires_authentication: false,
        }
    }

    fn maturity(&self) -> SourceMaturity {
        SourceMaturity::Stable
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_primary_care_schema()
    }

    /// Sem mês informado, pede o ano inteiro.
    ///
    /// O método de cálculo mudou: até 2020 a API publica a cobertura da Atenção Básica (`ab`)
    /// e, de 2021 em diante, a cobertura potencial da APS (`aps`).
    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        let year = params.year;
        let report = if year <= 2020 { "ab" } else { "aps" };
        let (first, last) = params.month.map_or((1, 12), |m| (m, m));
        let uf = match params.jurisdiction_code.as_deref() {
            None => String::new(),
            Some(br) if br.eq_ignore_ascii_case("BR") => String::new(),
            Some(uf) => format!("&coUf={}", uf_to_ibge_code(uf)?),
        };

        Ok(format!(
            "https://relatorioaps-prd.saude.gov.br/cobertura/{report}?unidadeGeografica=MUNICIPIO{uf}&nuCompInicio={year}{first:02}&nuCompFim={year}{last:02}"
        ))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let locator = self.resolve_locator(params)?;
        let raw_bytes = context.transport.fetch_bytes(&locator).await?;

        let raw_batch = Self::decode_payload(&raw_bytes)?;
        let harmonized = self.harmonize_batch(&raw_batch)?;

        Ok(vec![harmonized])
    }
}
