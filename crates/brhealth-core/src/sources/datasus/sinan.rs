// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do Sistema de Informação de Agravos de Notificação (SINAN - DATASUS).

use std::sync::Arc;

use arrow::array::{ArrayRef, UInt16Array};
use arrow::datatypes::{DataType, Schema};
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use super::helpers::{
    build_date32_opt_col, build_ibge_opt_col, build_null_col, build_str_opt_col, decode_sinan_age,
    get_str_value, get_u32_value,
};
use crate::decoders::dbf::DbfDecoder;
use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMaturity, SourceMetadata, with_source_uri,
};
use crate::domain::transforms::ibge::resolve_uf;

/// Colunas lidas do arquivo. As demais (são mais de 100 em alguns agravos) são ignoradas.
const COLUMNS: [&str; 12] = [
    "NU_NOTIFIC",
    "ID_AGRAVO",
    "DT_NOTIFIC",
    "DT_SIN_PRI",
    "ID_MN_RESI",
    "ID_MUNICIP",
    "NU_IDADE_N",
    "NU_IDADE", // nome da idade nos arquivos até 2006
    "CS_SEXO",
    "CRITERIO",
    "CLASSI_FIN",
    "EVOLUCAO",
];

/// Adaptador SPI para o SINAN (Notificações de Agravos) do DATASUS.
///
/// Os arquivos são nacionais, um por agravo e ano. Com uma UF informada, ficam só as
/// notificações feitas nela (`SG_UF_NOT`), e não as de residentes.
#[derive(Debug, Default, Clone)]
pub struct SinanDataSource;

impl SinanDataSource {
    /// Cria uma nova instância de `SinanDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn locator(params: &DataQueryParams, folder: &str) -> String {
        let disease = params
            .extra_filters
            .get("disease")
            .map_or("DENG", String::as_str)
            .to_uppercase();
        format!(
            "ftp://ftp.datasus.gov.br/dissemin/publicos/SINAN/DADOS/{folder}/{disease}BR{:02}.dbc",
            params.year % 100
        )
    }

    /// Harmoniza o `RecordBatch` extraído do DBF bruto para o schema canônico de agravos.
    pub fn harmonize_batch(&self, raw: &RecordBatch) -> Result<RecordBatch, PortError> {
        let n = raw.num_rows();
        let age: ArrayRef =
            Arc::new(UInt16Array::from_iter((0..n).map(
                |i| match get_u32_value(raw, "NU_IDADE_N", i) {
                    Some(code) => decode_sinan_age(&code.to_string()),
                    None => get_str_value(raw, "NU_IDADE", i).and_then(decode_sinan_age),
                },
            )));

        RecordBatch::try_new(
            self.target_schema(),
            vec![
                build_str_opt_col(raw, "NU_NOTIFIC", 8, n),
                build_str_opt_col(raw, "ID_AGRAVO", 4, n),
                build_date32_opt_col(raw, "DT_NOTIFIC", n),
                build_date32_opt_col(raw, "DT_SIN_PRI", n),
                build_ibge_opt_col(raw, "ID_MN_RESI", n),
                build_ibge_opt_col(raw, "ID_MUNICIP", n),
                build_null_col(&DataType::UInt64, n),
                age,
                build_str_opt_col(raw, "CS_SEXO", 1, n),
                build_str_opt_col(raw, "CRITERIO", 1, n),
                build_str_opt_col(raw, "CLASSI_FIN", 2, n),
                build_str_opt_col(raw, "EVOLUCAO", 1, n),
            ],
        )
        .map_err(|e| PortError::TransformationError(e.to_string()))
    }
}

#[async_trait]
impl HealthDataSourceSPI for SinanDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "datasus.sinan",
            display_name: "SINAN - Sistema de Informação de Agravos de Notificação",
            maintaining_agency: "DATASUS / Ministério da Saúde",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::ClinicalMorbidity,
            temporal_resolution: "Diária / Semanal / Mensal",
            spatial_resolution: "Município / UF (IBGE)",
            supported_years: 2000..=2026,
            requires_authentication: false,
        }
    }

    fn maturity(&self) -> SourceMaturity {
        SourceMaturity::Stable
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_notifiable_disease_schema()
    }

    /// Endereço do dado final. Os anos ainda abertos ficam em `PRELIM`, que
    /// `fetch_and_decode` tenta em seguida.
    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        Ok(Self::locator(params, "FINAIS"))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        // A UF é gravada como código (`12`) nos arquivos atuais e como sigla (`AC`) nos antigos
        let uf = match params.jurisdiction_code.as_deref() {
            None => None,
            Some(br) if br.eq_ignore_ascii_case("BR") => None,
            Some(uf) => {
                let (sigla, code) = resolve_uf(uf)?;
                Some([sigla, code])
            }
        };
        let uf_filter = uf.as_ref().map(|values| ("SG_UF_NOT", values.as_slice()));

        let final_uri = self.resolve_locator(params)?;
        let (uri, bytes) = match context.transport.fetch_bytes(&final_uri).await {
            Ok(bytes) => (final_uri, bytes),
            Err(final_err) => {
                let prelim_uri = Self::locator(params, "PRELIM");
                match context.transport.fetch_bytes(&prelim_uri).await {
                    Ok(bytes) => (prelim_uri, bytes),
                    Err(prelim_err) => {
                        return Err(PortError::TransportError(format!(
                            "SINAN: agravo ou ano indisponível. Dado final: {final_err}. Dado preliminar: {prelim_err}"
                        )));
                    }
                }
            }
        };

        let dbf = context.decompressor.decompress(&bytes)?;
        let raw = DbfDecoder::new().decode_columns(&dbf, &COLUMNS, uf_filter)?;
        Ok(vec![with_source_uri(self.harmonize_batch(&raw)?, &uri)?])
    }
}
