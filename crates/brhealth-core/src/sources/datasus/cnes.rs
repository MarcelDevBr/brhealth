// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do Cadastro Nacional de Estabelecimentos de Saúde (CNES - DATASUS).

use std::collections::HashMap;
use std::sync::Arc;

use arrow::array::{ArrayRef, UInt16Array};
use arrow::datatypes::{DataType, Schema};
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use super::helpers::{
    build_code_opt_col, build_computed_bool_col, build_ibge_opt_col, build_null_col,
    build_str_opt_col, build_u16_opt_col, canonical_batch, ensure_supported_year, fetch_table,
    get_code, get_str_value, get_u16_value, require_columns, required_month, required_uf,
};
use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMaturity, SourceMetadata, current_year,
};

const FACILITY_COLUMNS: [&str; 8] = [
    "CNES", "CODUFMUN", "TPGESTAO", "TP_UNID", "URGEMERG", "QTLEITP1", "QTLEITP2", "COMPETEN",
];

const BED_COLUMNS: [&str; 4] = ["CNES", "CODLEITO", "QT_SUS", "QT_NSUS"];

/// Códigos de leito de UTI na tabela de especialidades do CNES.
///
/// 61 a 63: UTI adulto, infantil e neonatal (códigos antigos); 74 a 82: UTI adulto, pediátrica e
/// neonatal, tipos I a III; 83: queimados; 85 e 86: coronariana; 51 e 52: UTI II COVID-19 adulto
/// e pediátrica. Unidades de cuidados intermediários (64, 65, 92 a 95) não são UTI.
///
/// Referências: DATASUS, `TAB_CNES.zip`, tabela `Esp_leit.CNV`; Portaria SAES/MS 237/2020.
const ICU_BED_CODES: [&str; 17] = [
    "51", "52", "61", "62", "63", "74", "75", "76", "77", "78", "79", "80", "81", "82", "83", "85",
    "86",
];

/// Adaptador SPI para o CNES (Estabelecimentos e Recursos Assistenciais) do DATASUS.
///
/// Cada arquivo é a situação do cadastro em um mês. O mês é obrigatório: juntar meses contaria o
/// mesmo estabelecimento e os mesmos leitos várias vezes.
#[derive(Debug, Default, Clone)]
pub struct CnesDataSource;

impl CnesDataSource {
    /// Cria uma nova instância de `CnesDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// `table` é `ST` (estabelecimentos) ou `LT` (leitos).
    fn locator(params: &DataQueryParams, table: &str) -> Result<String, PortError> {
        if let Some(other) = params.extra_filters.get("type")
            && !other.eq_ignore_ascii_case("ST")
        {
            return Err(PortError::ValidationError(format!(
                "CNES: a tabela '{other}' não é lida à parte. Os leitos de UTI já vêm na de estabelecimentos"
            )));
        }
        Ok(format!(
            "ftp://ftp.datasus.gov.br/dissemin/publicos/CNES/200508_/Dados/{table}/{table}{}{:02}{:02}.dbc",
            required_uf(params, "CNES")?,
            params.year % 100,
            required_month(
                params,
                "O CNES é a situação do cadastro em cada mês, e não um total do ano"
            )?
        ))
    }

    /// Harmoniza as tabelas de estabelecimentos e de leitos para o schema canônico.
    ///
    /// Sem a tabela de leitos, as colunas de UTI ficam nulas. Com ela, um estabelecimento ausente
    /// tem zero leitos de UTI, pois a tabela lista todos os leitos existentes.
    pub fn harmonize_batch(
        &self,
        raw: &RecordBatch,
        beds: Option<&RecordBatch>,
    ) -> Result<RecordBatch, PortError> {
        require_columns(raw, "CNES", &["CNES", "CODUFMUN", "URGEMERG", "COMPETEN"])?;
        if let Some(beds) = beds {
            require_columns(beds, "CNES (leitos)", &BED_COLUMNS)?;
        }
        let n = raw.num_rows();
        let icu = beds.map(|beds| {
            let mut totals: HashMap<&str, (u16, u16)> = HashMap::new();
            for i in 0..beds.num_rows() {
                if let Some(cnes) = get_code(beds, "CNES", i)
                    && get_str_value(beds, "CODLEITO", i)
                        .is_some_and(|code| ICU_BED_CODES.contains(&code))
                {
                    let (sus, other) = totals.entry(cnes).or_default();
                    *sus += get_u16_value(beds, "QT_SUS", i).unwrap_or(0);
                    *other += get_u16_value(beds, "QT_NSUS", i).unwrap_or(0);
                }
            }
            totals
        });
        let icu_col = |pick: fn((u16, u16)) -> u16| -> ArrayRef {
            Arc::new(UInt16Array::from_iter((0..n).map(|i| {
                let totals = icu.as_ref()?;
                let cnes = get_code(raw, "CNES", i)?;
                Some(pick(totals.get(cnes).copied().unwrap_or_default()))
            })))
        };

        canonical_batch(
            self.target_schema(),
            vec![
                build_code_opt_col(raw, &["CNES"], n),
                build_null_col(&DataType::Utf8, n), // o arquivo público não traz o nome
                build_ibge_opt_col(raw, "CODUFMUN", n),
                build_null_col(&DataType::UInt64, n),
                build_str_opt_col(raw, "TPGESTAO", 1, n),
                build_code_opt_col(raw, &["TP_UNID"], n),
                build_computed_bool_col(raw, "URGEMERG", "1", n),
                build_u16_opt_col(raw, "QTLEITP1", n),
                build_u16_opt_col(raw, "QTLEITP2", n),
                icu_col(|(sus, _)| sus),
                icu_col(|(_, other)| other),
                build_code_opt_col(raw, &["COMPETEN"], n),
            ],
        )
    }
}

#[async_trait]
impl HealthDataSourceSPI for CnesDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "datasus.cnes",
            display_name: "CNES - Cadastro Nacional de Estabelecimentos de Saúde",
            maintaining_agency: "DATASUS / Ministério da Saúde",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            },
            category: SourceCategory::AssistanceInfrastructure,
            temporal_resolution: "Mensal",
            spatial_resolution: "Estabelecimento / Município (IBGE)",
            supported_years: 2005..=current_year(),
            requires_authentication: false,
        }
    }

    fn maturity(&self) -> SourceMaturity {
        SourceMaturity::Stable
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_health_facility_schema()
    }

    /// Endereço da tabela de estabelecimentos.
    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        Self::locator(params, "ST")
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        ensure_supported_year(&self.metadata(), params.year)?;
        let raw = fetch_table(context, &self.resolve_locator(params)?, &FACILITY_COLUMNS).await?;
        // A tabela de leitos começa em outubro de 2005, dois meses depois da de estabelecimentos
        let beds = match fetch_table(context, &Self::locator(params, "LT")?, &BED_COLUMNS).await {
            Ok(beds) => Some(beds),
            Err(PortError::ResourceNotFound(_)) => None,
            Err(e) => return Err(e),
        };
        Ok(vec![self.harmonize_batch(&raw, beds.as_ref())?])
    }
}
