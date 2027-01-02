// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do Sistema de Informações Ambulatoriais (SIASUS - DATASUS BPA/APAC).

use std::sync::Arc;

use arrow::array::{ArrayRef, UInt16Array};
use arrow::compute::concat_batches;
use arrow::datatypes::{DataType, Schema};
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use super::helpers::{
    build_code_opt_col, build_date32_opt_col, build_f64_opt_col, build_ibge_opt_col,
    build_null_col, build_sex_col, build_u32_opt_col, canonical_batch, ensure_supported_year,
    fetch_table, get_str_value, get_u16_value, require_columns, required_month, required_uf,
};
use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMaturity, SourceMetadata, current_year,
};

const COLUMNS: [&str; 12] = [
    "PA_MUNPCN",
    "PA_CODUNI",
    "PA_UFMUN",
    "PA_PROC_ID",
    "PA_CMP",
    "PA_CIDPRI",
    "PA_QTDPRO",
    "PA_QTDAPR",
    "PA_VALAPR",
    "PA_SEXO",
    "PA_IDADE",
    "PA_FLIDADE",
];

/// Adaptador SPI para o SIASUS (Produção Ambulatorial) do DATASUS.
///
/// Cada arquivo é uma UF em um mês de processamento. O mês é obrigatório: um único mês de uma UF
/// grande passa de 20 milhões de linhas. Cobre a partir de 2008, quando os procedimentos
/// passaram à tabela SIGTAP; antes, o layout e os códigos eram outros.
#[derive(Debug, Default, Clone)]
pub struct SiasusDataSource;

impl SiasusDataSource {
    /// Cria uma nova instância de `SiasusDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Endereço do arquivo único do mês ou, com `part` (`a`, `b`…), de uma das partes em que o
    /// DATASUS divide os meses grandes.
    fn locator(params: &DataQueryParams, part: &str) -> Result<String, PortError> {
        if let Some(other) = params.extra_filters.get("sub_system")
            && !other.eq_ignore_ascii_case("PA")
        {
            return Err(PortError::ValidationError(format!(
                "SIA: o subsistema '{other}' tem outro layout e ainda não é lido. Use 'PA'"
            )));
        }
        Ok(format!(
            "ftp://ftp.datasus.gov.br/dissemin/publicos/SIASUS/200801_/Dados/PA{}{:02}{:02}{part}.dbc",
            required_uf(params, "SIA")?,
            params.year % 100,
            required_month(
                params,
                "O SIA é lido um mês por vez, pelo volume dos arquivos"
            )?
        ))
    }

    /// Harmoniza o `RecordBatch` extraído do DBF bruto para o schema canônico ambulatorial.
    ///
    /// O SIA não traz identificador de registro. `total_paid_amount` é o valor **aprovado**
    /// (`PA_VALAPR`); o apresentado pelo prestador (`PA_VALPRO`) inclui glosas.
    pub fn harmonize_batch(&self, raw: &RecordBatch) -> Result<RecordBatch, PortError> {
        require_columns(
            raw,
            "SIA",
            &[
                "PA_PROC_ID",
                "PA_CMP",
                "PA_QTDPRO",
                "PA_QTDAPR",
                "PA_VALAPR",
            ],
        )?;
        let n = raw.num_rows();
        // PA_FLIDADE: 0 = idade não exigida, 3 = inexistente, 4 = em branco
        let age: ArrayRef =
            Arc::new(UInt16Array::from_iter((0..n).map(
                |i| match get_str_value(raw, "PA_FLIDADE", i) {
                    Some("1" | "2") => get_u16_value(raw, "PA_IDADE", i).filter(|age| *age <= 130),
                    _ => None,
                },
            )));
        canonical_batch(
            self.target_schema(),
            vec![
                build_null_col(&DataType::Utf8, n),
                build_ibge_opt_col(raw, "PA_MUNPCN", n),
                build_code_opt_col(raw, &["PA_CODUNI"], n),
                build_ibge_opt_col(raw, "PA_UFMUN", n),
                build_code_opt_col(raw, &["PA_PROC_ID"], n),
                build_date32_opt_col(raw, "PA_CMP", n),
                build_code_opt_col(raw, &["PA_CIDPRI"], n),
                build_u32_opt_col(raw, "PA_QTDPRO", n),
                build_f64_opt_col(raw, "PA_VALAPR", n),
                build_sex_col(raw, "PA_SEXO", n),
                age,
                build_u32_opt_col(raw, "PA_QTDAPR", n),
            ],
        )
    }
}

#[async_trait]
impl HealthDataSourceSPI for SiasusDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "datasus.siasus",
            display_name: "SIASUS - Sistema de Informações Ambulatoriais do SUS",
            maintaining_agency: "DATASUS / Ministério da Saúde",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::AssistanceInfrastructure,
            temporal_resolution: "Mensal",
            spatial_resolution: "Município / Estabelecimento (CNES)",
            supported_years: 2008..=current_year(),
            requires_authentication: false,
        }
    }

    fn maturity(&self) -> SourceMaturity {
        SourceMaturity::Stable
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_ambulatory_schema()
    }

    /// Endereço do arquivo único do mês. Nas UFs grandes ele não existe e `fetch_and_decode`
    /// busca as partes `a`, `b`, `c`…
    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        Self::locator(params, "")
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        ensure_supported_year(&self.metadata(), params.year)?;
        let not_found = match fetch_table(context, &self.resolve_locator(params)?, &COLUMNS).await {
            Ok(raw) => return Ok(vec![self.harmonize_batch(&raw)?]),
            Err(e @ PortError::ResourceNotFound(_)) => e,
            Err(e) => return Err(e),
        };
        let mut batches = Vec::new();
        for part in 'a'..='z' {
            match fetch_table(
                context,
                &Self::locator(params, &part.to_string())?,
                &COLUMNS,
            )
            .await
            {
                Ok(raw) => batches.push(self.harmonize_batch(&raw)?),
                Err(PortError::ResourceNotFound(_)) => break,
                Err(e) => return Err(e),
            }
        }
        if batches.is_empty() {
            return Err(not_found);
        }
        concat_batches(&self.target_schema(), &batches)
            .map(|batch| vec![batch])
            .map_err(|e| PortError::TransformationError(e.to_string()))
    }
}
