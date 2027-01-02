// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptador SPI do Sistema de Informações Hospitalares (SIHSUS - DATASUS RD/AIH).

use std::sync::Arc;

use arrow::array::{ArrayRef, StringArray, UInt16Array};
use arrow::compute::concat_batches;
use arrow::datatypes::Schema;
use arrow::record_batch::RecordBatch;
use async_trait::async_trait;

use super::helpers::{
    build_code_opt_col, build_computed_bool_col, build_csap_col, build_date32_opt_col,
    build_f64_opt_col, build_ibge_opt_col, build_u16_opt_col, canonical_batch,
    ensure_supported_year, fetch_table, get_code, get_str_value, get_u16_value, require_columns,
    required_month, required_uf,
};
use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceCategory, SourceExecutionContext,
    SourceMaturity, SourceMetadata, current_year,
};

const COLUMNS: [&str; 18] = [
    "N_AIH",
    "MUNIC_RES",
    "MUNIC_MOV",
    "DT_INTER",
    "DT_SAIDA",
    "DIAS_PERM",
    "DIAG_PRINC",
    "DIAG_SECUN",
    "DIAGSEC1", // substitui DIAG_SECUN, que passou a vir zerado
    "PROC_REA",
    "VAL_TOT",
    "UTI_MES_TO",
    "MORTE",
    "IDENT",
    "SEXO",
    "COD_IDADE",
    "IDADE",
    "RACA_COR", // só a partir de 2008
];

/// Sexo pela tabela `SEXO.CNV` do TabWin: no SIH, feminino é `3` (ou `2`), não só `2` como no SIM.
fn decode_sex(code: &str) -> Option<&'static str> {
    match code {
        "1" => Some("M"),
        "2" | "3" => Some("F"),
        _ => None,
    }
}

/// Raça/cor pela tabela `RACACOR.CNV` do TabWin do SIH.
///
/// A ordem difere da do SIM e do SINASC: aqui `03` é parda e `04`, amarela.
fn decode_race(code: &str) -> Option<&'static str> {
    match code.trim_start_matches('0') {
        "1" => Some("Branca"),
        "2" => Some("Preta"),
        "3" => Some("Parda"),
        "4" => Some("Amarela"),
        "5" => Some("Indígena"),
        _ => None,
    }
}

/// Idade em anos completos, conforme a unidade $u$ (`COD_IDADE`) e o valor $v$ (`IDADE`), pela
/// tabela `IDADE18.CNV` do TabWin:
///
/// $$\text{anos} = \begin{cases} 0 & u \in \{1, 2, 3\} \text{ (horas, dias, meses)} \\ v & u = 4 \\ 100 + v & u = 5 \end{cases}$$
fn decode_age(unit: &str, value: u16) -> Option<u16> {
    match (unit, value) {
        ("1" | "2", _) | ("3", 0..=12) => Some(0),
        ("4", 0..=99) => Some(value),
        ("5", 0..=99) => Some(100 + value),
        _ => None,
    }
}

/// Adaptador SPI para o SIHSUS (AIH Reduzida - RD) do DATASUS.
///
/// Cada arquivo é uma UF em uma competência (mês de processamento, não de internação). Sem mês,
/// lê as 12 competências do ano. Cobre a partir de 1998, quando o diagnóstico passou à CID-10.
///
/// Cada linha é uma AIH, não uma internação: nas de longa permanência, a mesma internação gera uma
/// AIH por mês. Essas continuações têm `aih_type = "5"`, e o TabNet não as conta como internações:
///
/// $$\text{Internações} = \left|\{\, a \in \text{AIH} : \text{IDENT}(a) \neq 5 \,\}\right|$$
#[derive(Debug, Default, Clone)]
pub struct SihDataSource;

impl SihDataSource {
    /// Cria uma nova instância de `SihDataSource`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn locator(params: &DataQueryParams, month: u8) -> Result<String, PortError> {
        let folder = if params.year < 2008 {
            "199201_200712"
        } else {
            "200801_"
        };
        Ok(format!(
            "ftp://ftp.datasus.gov.br/dissemin/publicos/SIHSUS/{folder}/Dados/RD{}{:02}{month:02}.dbc",
            required_uf(params, "SIH")?,
            params.year % 100
        ))
    }

    /// Harmoniza o `RecordBatch` extraído do DBF bruto para o schema canônico de morbidade hospitalar.
    pub fn harmonize_batch(&self, raw: &RecordBatch) -> Result<RecordBatch, PortError> {
        require_columns(
            raw,
            "SIH",
            &[
                "N_AIH",
                "MUNIC_RES",
                "DT_INTER",
                "DIAG_PRINC",
                "VAL_TOT",
                "MORTE",
                "SEXO",
                "COD_IDADE",
                "IDADE",
            ],
        )?;
        let n = raw.num_rows();
        // Até 2007 a tabela de procedimentos era outra, com 8 dígitos
        let procedure: ArrayRef =
            Arc::new(StringArray::from_iter((0..n).map(|i| {
                get_code(raw, "PROC_REA", i).filter(|code| code.len() == 10)
            })));
        let decoded = |column: &str, decode: fn(&str) -> Option<&'static str>| -> ArrayRef {
            Arc::new(StringArray::from_iter(
                (0..n).map(|i| get_str_value(raw, column, i).and_then(decode)),
            ))
        };
        let age: ArrayRef = Arc::new(UInt16Array::from_iter((0..n).map(|i| {
            decode_age(
                get_str_value(raw, "COD_IDADE", i)?,
                get_u16_value(raw, "IDADE", i)?,
            )
        })));
        canonical_batch(
            self.target_schema(),
            vec![
                build_code_opt_col(raw, &["N_AIH"], n),
                build_ibge_opt_col(raw, "MUNIC_RES", n),
                build_ibge_opt_col(raw, "MUNIC_MOV", n),
                build_date32_opt_col(raw, "DT_INTER", n),
                build_date32_opt_col(raw, "DT_SAIDA", n),
                build_u16_opt_col(raw, "DIAS_PERM", n),
                build_code_opt_col(raw, &["DIAG_PRINC"], n),
                build_code_opt_col(raw, &["DIAG_SECUN", "DIAGSEC1"], n),
                procedure,
                build_f64_opt_col(raw, "VAL_TOT", n),
                build_u16_opt_col(raw, "UTI_MES_TO", n),
                build_computed_bool_col(raw, "MORTE", "1", n),
                build_csap_col(raw, "DIAG_PRINC", n),
                build_code_opt_col(raw, &["IDENT"], n),
                decoded("SEXO", decode_sex),
                age,
                decoded("RACA_COR", decode_race),
            ],
        )
    }

    async fn fetch_month(
        &self,
        params: &DataQueryParams,
        month: u8,
        context: &SourceExecutionContext,
    ) -> Result<RecordBatch, PortError> {
        let raw = fetch_table(context, &Self::locator(params, month)?, &COLUMNS).await?;
        self.harmonize_batch(&raw)
    }

    /// Lê as competências do ano. Os meses finais ainda não publicados são avisados; uma falha no
    /// meio do ano é erro, pois o total pareceria completo sem estar.
    async fn fetch_year(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<RecordBatch, PortError> {
        let mut batches = Vec::with_capacity(12);
        let mut missing = None;
        for month in 1..=12 {
            match (self.fetch_month(params, month, context).await, missing) {
                (Ok(batch), None) => batches.push(batch),
                (Ok(_), Some(gap)) => {
                    return Err(PortError::ResourceNotFound(format!(
                        "SIH: falta a competência {gap:02}/{} no DATASUS, mas há meses posteriores. Peça os meses um a um",
                        params.year
                    )));
                }
                (Err(e @ PortError::ResourceNotFound(_)), _) if batches.is_empty() => {
                    return Err(e);
                }
                (Err(PortError::ResourceNotFound(_)), _) => missing = missing.or(Some(month)),
                (Err(e), _) => return Err(e),
            }
        }
        if let Some(month) = missing {
            eprintln!(
                "⚠ [BRHealth Aviso] SIH {}: ano incompleto, publicado só até a competência {:02}.",
                params.year,
                month - 1
            );
        }
        concat_batches(&self.target_schema(), &batches)
            .map_err(|e| PortError::TransformationError(e.to_string()))
    }
}

#[async_trait]
impl HealthDataSourceSPI for SihDataSource {
    fn metadata(&self) -> SourceMetadata {
        SourceMetadata {
            id: "datasus.sih",
            display_name: "Sistema de Informações Hospitalares (SIHSUS RD/AIH - DATASUS)",
            maintaining_agency: "Ministério da Saúde (Brasil)",
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".to_string(),
            },
            category: SourceCategory::ClinicalMorbidity,
            temporal_resolution: "Mensal / Competência",
            spatial_resolution: "Municipal (IBGE 7 dígitos)",
            supported_years: 1998..=current_year(),
            requires_authentication: false,
        }
    }

    fn maturity(&self) -> SourceMaturity {
        SourceMaturity::Stable
    }

    fn target_schema(&self) -> Arc<Schema> {
        CanonicalSchemas::canonical_hospital_morbidity_schema()
    }

    /// Endereço da competência pedida ou, sem mês, da primeira do ano.
    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
        Self::locator(params, params.month.unwrap_or(1))
    }

    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError> {
        ensure_supported_year(&self.metadata(), params.year)?;
        let batch = match params.month {
            Some(_) => {
                let month = required_month(params, "")?;
                self.fetch_month(params, month, context).await?
            }
            None => self.fetch_year(params, context).await?,
        };
        Ok(vec![batch])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn codes_follow_the_official_sih_tables() {
        assert_eq!(decode_sex("1"), Some("M"));
        assert_eq!((decode_sex("2"), decode_sex("3")), (Some("F"), Some("F")));
        assert_eq!((decode_sex("0"), decode_sex("9")), (None, None));
        assert_eq!(decode_race("03"), Some("Parda"));
        assert_eq!(decode_race("04"), Some("Amarela"));
        assert_eq!((decode_race("99"), decode_race("00")), (None, None));
    }

    #[test]
    fn age_uses_the_unit() {
        assert_eq!(decode_age("2", 28), Some(0));
        assert_eq!((decode_age("3", 12), decode_age("3", 13)), (Some(0), None));
        assert_eq!(decode_age("4", 63), Some(63));
        assert_eq!(decode_age("5", 8), Some(108));
        assert_eq!((decode_age("0", 0), decode_age("9", 99)), (None, None));
    }

    proptest! {
        #[test]
        fn age_is_never_implausible(unit in "[0-9]", value in any::<u16>()) {
            prop_assert!(decode_age(&unit, value).is_none_or(|age| age < 200));
        }
    }
}
