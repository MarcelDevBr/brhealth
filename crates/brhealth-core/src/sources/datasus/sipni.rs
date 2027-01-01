// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do Programa Nacional de Imunizações (SI-PNI - DATASUS).

use std::sync::Arc;

use arrow::array::{ArrayRef, StringArray, UInt32Array};
use arrow::datatypes::{DataType, Schema};
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use super::helpers::{
    build_ibge_opt_col, build_null_col, build_str_opt_col, get_str_value, get_u32_value,
};
use crate::decoders::dbf::DbfDecoder;
use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMetadata,
};
use crate::domain::transforms::ibge::uf_to_ibge_code;

/// Adaptador SPI para as doses aplicadas do SI-PNI (arquivos `DPNI` do DATASUS).
///
/// Os arquivos são **agregados**: cada linha traz as doses aplicadas em um município de
/// vacinação, por vacina, dose e faixa etária. Não há registro por pessoa. Por isso as colunas
/// individuais do schema (data, idade, sexo, lote, CNES) ficam nulas.
#[derive(Debug, Default, Clone)]
pub struct SipniDataSource;

impl SipniDataSource {
    /// Cria uma nova instância de `SipniDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Harmoniza o arquivo de doses para o schema canônico de vacinação.
    pub fn harmonize_batch(&self, raw: &RecordBatch, year: u16) -> Result<RecordBatch, PortError> {
        for required in ["MUNIC", "IMUNO", "DOSE", "QT_DOSE"] {
            raw.schema().index_of(required).map_err(|_| {
                PortError::TabularDecodeError(format!("Coluna '{required}' ausente no SI-PNI"))
            })?;
        }

        let n = raw.num_rows();
        let null_str = build_null_col(&DataType::Utf8, n);
        // Até 2003 o arquivo é anual e não tem mês
        let period: ArrayRef = Arc::new(StringArray::from_iter_values((0..n).map(|i| {
            get_str_value(raw, "ANOMES", i).map_or_else(|| year.to_string(), str::to_string)
        })));
        let doses: ArrayRef = Arc::new(UInt32Array::from_iter(
            (0..n).map(|i| get_u32_value(raw, "QT_DOSE", i)),
        ));

        RecordBatch::try_new(
            self.target_schema(),
            vec![
                null_str.clone(),
                build_str_opt_col(raw, "IMUNO", 3, n),
                null_str.clone(),
                build_str_opt_col(raw, "DOSE", 2, n),
                build_null_col(&DataType::Date32, n),
                null_str.clone(),
                null_str.clone(),
                null_str.clone(),
                build_null_col(&DataType::UInt8, n),
                null_str,
                build_ibge_opt_col(raw, "MUNIC", n),
                period,
                build_str_opt_col(raw, "FX_ETARIA", 2, n),
                doses,
            ],
        )
        .map_err(|e| PortError::TransformationError(e.to_string()))
    }
}

#[async_trait]
impl HealthDataSourceSPI for SipniDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "datasus.sipni",
            display_name: "SI-PNI - Sistema de Informações do Programa Nacional de Imunizações",
            maintaining_agency: "DATASUS / CGPNI / Ministério da Saúde",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::VitalStatistics,
            temporal_resolution: "Mensal (anual até 2003)",
            spatial_resolution: "Município de vacinação (IBGE)",
            supported_years: 1994..=2019,
            requires_authentication: false,
        }
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_immunization_schema()
    }

    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        if !self.metadata().supported_years.contains(&params.year) {
            return Err(PortError::ValidationError(format!(
                "SI-PNI: o DATASUS publica doses agregadas só de 1994 a 2019 (pedido: {})",
                params.year
            )));
        }
        let uf = params
            .jurisdiction_code
            .as_deref()
            .unwrap_or("BR")
            .to_uppercase();
        if uf != "BR" {
            uf_to_ibge_code(&uf)?;
        }
        Ok(format!(
            "ftp://ftp.datasus.gov.br/dissemin/publicos/PNI/DADOS/DPNI{uf}{:02}.DBF",
            params.year % 100
        ))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        // Arquivo DBF puro, sem a compressão do .dbc
        let bytes = context
            .transport
            .fetch_bytes(&self.resolve_locator(params)?)
            .await?;
        let raw = DbfDecoder::new().decode_to_record_batch(&bytes)?;
        Ok(vec![self.harmonize_batch(&raw, params.year)?])
    }
}
