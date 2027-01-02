// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Tabela por município e ano, a partir de várias fontes.

use crate::domain::analytics::municipal::MunicipalTableBuilder;
use crate::domain::ports::outbound::PortError;
use crate::domain::provenance::{DataFreshness, FairManifest, PipelineStep};
use crate::domain::source_spi::{DataQueryParams, GeographicScope};
use crate::domain::transforms::ibge::{UF_IBGE_CODES, resolve_uf};
use arrow::record_batch::RecordBatch;
use std::collections::{BTreeSet, HashMap};

use super::BRHealthApplicationService;
use super::pipeline::PipelineExecutionOptions;

/// Primeiro ano com cobertura da atenção primária na API do Ministério da Saúde.
const FIRST_COVERAGE_YEAR: u16 = 2008;

/// Primeiro ano com a tabela de leitos do CNES nos 12 meses.
const FIRST_BEDS_YEAR: u16 = 2006;

/// Censo de onde vem a renda. O de 2010 mede outra coisa (veja [`crate::sources::ibge::censo`]).
const INCOME_YEAR: u16 = 2022;

/// Resultado de [`BRHealthApplicationService::municipal_table`].
#[derive(Debug, Clone)]
pub struct MunicipalTable {
    /// Uma linha por município.
    pub batch: RecordBatch,
    /// Todos os arquivos usados, com endereço e SHA-256, e as etapas.
    pub manifest: FairManifest,
    /// O que precisa ser dito junto com os números.
    pub notes: Vec<String>,
}

impl BRHealthApplicationService {
    /// Tabela por município e ano: população, internações, CSAP, atenção primária, leitos e renda.
    ///
    /// `hospital_ufs` diz em quais UF procurar internações dos moradores: vazio lê só a própria UF, e
    /// `BR` lê todas.
    /// O método está em [`crate::domain::analytics::municipal`].
    ///
    /// # Erros
    ///
    /// Além das falhas de leitura, [`PortError::ValidationError`] se o SIH do ano ainda não tiver os
    /// 12 meses, porque a taxa de um ano incompleto pareceria baixa.
    pub async fn municipal_table(
        &self,
        uf: &str,
        year: u16,
        hospital_ufs: &[String],
        options: &PipelineExecutionOptions,
    ) -> Result<MunicipalTable, PortError> {
        let (uf, uf_code) = resolve_uf(uf)?;
        let hospital_ufs = if hospital_ufs.is_empty() {
            BTreeSet::from([uf])
        } else if hospital_ufs
            .iter()
            .any(|all| all.eq_ignore_ascii_case("BR"))
        {
            UF_IBGE_CODES.iter().map(|(sigla, _)| *sigla).collect()
        } else {
            hospital_ufs
                .iter()
                .map(|other| resolve_uf(other).map(|(sigla, _)| sigla))
                .collect::<Result<_, _>>()?
        };
        let mut notes = Vec::new();
        let mut fetch = async |source: &str, place: &str, year: u16, month: Option<u8>| {
            let params = DataQueryParams {
                scope: GeographicScope::National {
                    iso_3166_alpha3: "BRA".into(),
                },
                jurisdiction_code: Some(place.to_string()),
                year,
                month,
                extra_filters: HashMap::new(),
                as_of_snapshot: None,
            };
            let result = self.execute_full_pipeline(source, &params, options).await?;
            if let stale @ DataFreshness::Stale { .. } = &result.data_freshness {
                notes.push(format!("{source} ({place}): dado {stale}"));
            }
            Ok::<_, PortError>(result)
        };

        let population = fetch("datasus.popsvs", uf, year, None).await?;
        let mut manifest = population.manifest;
        let mut table = MunicipalTableBuilder::new(uf_code, year, &population.batches)?;
        for place in &hospital_ufs {
            let admissions = fetch("datasus.sih", place, year, None).await?;
            let months = admissions.manifest.sources.len();
            if months != 12 {
                return Err(PortError::ValidationError(format!(
                    "SIH de {place} em {year}: {months} de 12 meses publicados. A taxa anual exige o ano completo"
                )));
            }
            table.add_admissions(&admissions.batches)?;
            manifest.absorb(admissions.manifest);
        }
        if year >= FIRST_COVERAGE_YEAR {
            let coverage = fetch("datasus.sisab", uf, year, None).await?;
            table.add_primary_care(&coverage.batches)?;
            manifest.absorb(coverage.manifest);
        }
        if year >= FIRST_BEDS_YEAR {
            for month in 1..=12 {
                let facilities = fetch("datasus.cnes", uf, year, Some(month)).await?;
                table.add_beds(&facilities.batches)?;
                manifest.absorb(facilities.manifest);
            }
        }
        if year >= INCOME_YEAR {
            let census = fetch("ibge.censo", uf, INCOME_YEAR, None).await?;
            table.add_income(INCOME_YEAR, &census.batches)?;
            manifest.absorb(census.manifest);
        }
        let (batch, excluded) = table.finish()?;

        if hospital_ufs.len() < UF_IBGE_CODES.len() {
            let places: Vec<&str> = hospital_ufs.iter().copied().collect();
            notes.push(format!(
                "Só entram internações em hospitais de {}. Moradores internados em outros estados ficam fora, e a taxa de cidades de divisa sai menor. Use hospital_ufs com os estados vizinhos ou \"BR\"",
                places.join(", ")
            ));
        }
        for (count, what) in [
            (
                excluded.unknown_municipality,
                "internações de município sem população no ano ficaram fora",
            ),
            (
                excluded.csap_without_sex_or_age,
                "internações por CSAP sem sexo ou idade não entram na razão padronizada",
            ),
            (
                excluded.beds_without_municipality,
                "leitos, somando os 12 meses, ficaram fora por não terem município da tabela",
            ),
        ] {
            if count > 0 {
                notes.push(format!("{count} {what}"));
            }
        }
        if year > INCOME_YEAR {
            notes.push(format!(
                "A renda é a do Censo {INCOME_YEAR}, em reais daquele ano, e não a de {year}"
            ));
        }
        manifest.pipeline_steps.push(PipelineStep {
            step: manifest.pipeline_steps.len() + 1,
            operator: "municipal_table".into(),
            details: serde_json::json!({
                "uf": uf,
                "year": year,
                "hospital_ufs": hospital_ufs,
                "non_resident_admissions": excluded.non_residents,
                "unknown_municipality_admissions": excluded.unknown_municipality,
                "csap_without_sex_or_age": excluded.csap_without_sex_or_age,
                "beds_without_municipality": excluded.beds_without_municipality,
                "income_year": (year >= INCOME_YEAR).then_some(INCOME_YEAR),
                "formulas": ["csap_rate", "indirect_standardization", "sus_beds_rate"],
                "notes": notes,
            }),
        });
        Ok(MunicipalTable {
            batch,
            manifest,
            notes,
        })
    }
}
