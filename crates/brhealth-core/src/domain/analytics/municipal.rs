// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Tabela por município e ano: população, internações, CSAP, atenção primária, leitos e renda.
//!
//! A taxa bruta de CSAP é por 10.000 habitantes. Para comparar cada município com o conjunto da
//! UF sem o efeito de ter mais idosos ou mais mulheres, a tabela traz a razão padronizada pelo
//! método indireto, com 18 faixas de idade $i$ e os dois sexos $s$:
//!
//! $$E_m = \sum_{s,i} n_{m,s,i} \cdot \frac{\sum_k o_{k,s,i}}{\sum_k n_{k,s,i}}, \qquad
//!   RP_m = \frac{O_m}{E_m}$$
//!
//! $n$ é a população, $o$ as internações por CSAP e $k$ percorre os municípios da UF.
//!
//! Os leitos do SUS por 1.000 habitantes usam a média dos 12 meses $t$, como no indicador E.3:
//!
//! $$L_m = \frac{\frac{1}{12} \sum_{t=1}^{12} l_{m,t}}{\sum_{s,i} n_{m,s,i}} \times 1.000$$
//!
//! Referências:
//! - Breslow NE, Day NE. *Statistical Methods in Cancer Research, vol. II*. IARC Scientific
//!   Publications 82. Lyon: IARC; 1987.
//! - RIPSA. *Indicadores básicos para a saúde no Brasil: conceitos e aplicações*. 2. ed. Brasília:
//!   OPAS; 2008. Ficha E.3, <http://tabnet.datasus.gov.br/tabdata/LivroIDB/2edrev/e03.pdf>.

use std::collections::BTreeMap;
use std::sync::Arc;

use arrow::array::{
    Array, ArrayRef, BooleanArray, Float32Array, Float64Array, StringArray, UInt8Array,
    UInt16Array, UInt32Array, UInt64Array,
};
use arrow::record_batch::RecordBatch;

use crate::domain::analytics::aggregate::{
    AggregateCounts, AggregateFilter, GroupBy, HealthDataset, aggregate, column,
};
use crate::domain::analytics::epidemiology::compute_smr;
use crate::domain::analytics::measures::rate_ci;
use crate::domain::ports::outbound::PortError;
use crate::domain::schema::CanonicalSchemas;
use crate::domain::transforms::municipalities::municipality_by_code;

/// Base da taxa de CSAP, em habitantes.
pub const CSAP_RATE_BASE: f64 = 10_000.0;

/// Base da razão de leitos, em habitantes.
pub const BEDS_RATE_BASE: f64 = 1_000.0;

/// Arquivos antigos do CNES (como os de 2006) separam o Distrito Federal em regiões administrativas.
/// Para o IBGE, ele é um município só.
const FEDERAL_DISTRICT: (&str, &str) = ("53", "5300108");

const AGE_BANDS: usize = 18;
const STRATA: usize = AGE_BANDS * 2;

/// Menores de 1 ano, 1 a 4, faixas de 5 anos e 80 anos ou mais.
fn age_band(age: u16) -> usize {
    match age {
        0 => 0,
        1..=4 => 1,
        _ => (usize::from(age) / 5 + 1).min(AGE_BANDS - 1),
    }
}

fn stratum(sex: &str, age: u16) -> Option<usize> {
    let offset = match sex {
        "M" => 0,
        "F" => AGE_BANDS,
        _ => return None,
    };
    Some(offset + age_band(age))
}

#[derive(Default)]
struct Mean {
    sum: f64,
    count: u8,
}

impl Mean {
    fn add(&mut self, value: f32) {
        // O número vem com duas casas; sem isto, 134,71 viraria 134,71000671
        self.sum += (f64::from(value) * 1e4).round() / 1e4;
        self.count += 1;
    }

    fn get(&self) -> Option<f64> {
        (self.count > 0).then(|| self.sum / f64::from(self.count))
    }
}

struct City {
    population: [u64; STRATA],
    csap: [u64; STRATA],
    counts: AggregateCounts,
    esf: Mean,
    aps: Mean,
    /// Soma dos meses: internação, internação SUS, UTI e UTI SUS.
    beds: [u64; 4],
    /// Renda média e mediana.
    income: [Option<f64>; 2],
}

impl City {
    fn new() -> Self {
        Self {
            population: [0; STRATA],
            csap: [0; STRATA],
            counts: AggregateCounts::default(),
            esf: Mean::default(),
            aps: Mean::default(),
            beds: [0; 4],
            income: [None; 2],
        }
    }
}

/// O que ficou fora da tabela e por quê.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MunicipalExclusions {
    /// Internações, nos hospitais lidos, de moradores de outra UF ou sem município.
    pub non_residents: u64,
    /// Internações de município da UF que não está na tabela de população.
    pub unknown_municipality: u64,
    /// Internações por CSAP sem sexo ou idade: contam na taxa bruta, mas não na razão.
    pub csap_without_sex_or_age: u64,
    /// Leitos, somados mês a mês, sem município ou de município fora da tabela de população.
    pub beds_without_municipality: u64,
}

/// Soma os microdados por município, um lote de cada vez, sem guardar os registros.
pub struct MunicipalTableBuilder {
    uf_code: String,
    year: u16,
    cities: BTreeMap<String, City>,
    exclusions: MunicipalExclusions,
    bed_months: u8,
    income_year: Option<u16>,
}

impl MunicipalTableBuilder {
    /// Começa pela população, que define quais municípios entram.
    ///
    /// # Erros
    ///
    /// [`PortError::ValidationError`] se não houver população da UF no ano pedido.
    pub fn new(uf_code: &str, year: u16, population: &[RecordBatch]) -> Result<Self, PortError> {
        let mut cities: BTreeMap<String, City> = BTreeMap::new();
        for batch in population {
            let codes: &StringArray = column(batch, "municipality_code")?;
            let years: &UInt16Array = column(batch, "year")?;
            let sexes: &StringArray = column(batch, "sex")?;
            let ages: &UInt16Array = column(batch, "age_years")?;
            let people: &UInt32Array = column(batch, "population")?;
            for row in 0..batch.num_rows() {
                if years.value(row) != year || !codes.value(row).starts_with(uf_code) {
                    continue;
                }
                let index = stratum(sexes.value(row), ages.value(row)).ok_or_else(|| {
                    PortError::ValidationError("População sem sexo M ou F".into())
                })?;
                cities
                    .entry(codes.value(row).to_string())
                    .or_insert_with(City::new)
                    .population[index] += u64::from(people.value(row));
            }
        }
        if cities.is_empty() {
            return Err(PortError::ValidationError(format!(
                "Sem população para a UF {uf_code} em {year}"
            )));
        }
        Ok(Self {
            uf_code: uf_code.to_string(),
            year,
            cities,
            exclusions: MunicipalExclusions::default(),
            bed_months: 0,
            income_year: None,
        })
    }

    /// Soma internações do SIH. Pode ser chamada uma vez por UF do hospital.
    ///
    /// # Erros
    ///
    /// [`PortError::TransformationError`] se faltar uma coluna.
    pub fn add_admissions(&mut self, batches: &[RecordBatch]) -> Result<(), PortError> {
        let all = aggregate(
            batches,
            HealthDataset::Admissions,
            &AggregateFilter::default(),
            Some(GroupBy::Municipality),
        )?;
        for (code, counts) in all.groups {
            match code.filter(|code| code.starts_with(&self.uf_code)) {
                None => self.exclusions.non_residents += counts.events,
                Some(code) => match self.cities.get_mut(&code) {
                    Some(city) => city.counts.add(&counts),
                    None => self.exclusions.unknown_municipality += counts.events,
                },
            }
        }
        batches.iter().try_for_each(|batch| self.add_strata(batch))
    }

    fn add_strata(&mut self, batch: &RecordBatch) -> Result<(), PortError> {
        let codes: &StringArray = column(batch, "municipality_residence")?;
        let types: &StringArray = column(batch, "aih_type")?;
        let csap: &BooleanArray = column(batch, "is_csap")?;
        let sexes: &StringArray = column(batch, "sex")?;
        let ages: &UInt16Array = column(batch, "age_years")?;
        for row in 0..batch.num_rows() {
            let continuation = types.is_valid(row) && types.value(row) == "5";
            if continuation || csap.is_null(row) || !csap.value(row) || codes.is_null(row) {
                continue;
            }
            let Some(city) = self.cities.get_mut(codes.value(row)) else {
                continue;
            };
            let index = (sexes.is_valid(row) && ages.is_valid(row))
                .then(|| stratum(sexes.value(row), ages.value(row)))
                .flatten();
            match index {
                Some(index) => city.csap[index] += 1,
                None => self.exclusions.csap_without_sex_or_age += 1,
            }
        }
        Ok(())
    }

    /// Soma a cobertura mensal da atenção primária (SISAB).
    ///
    /// # Erros
    ///
    /// [`PortError::TransformationError`] se faltar uma coluna.
    pub fn add_primary_care(&mut self, batches: &[RecordBatch]) -> Result<(), PortError> {
        for batch in batches {
            let codes: &StringArray = column(batch, "municipality_code")?;
            let esf: &Float32Array = column(batch, "esf_coverage_percent")?;
            let aps: &Float32Array = column(batch, "aps_coverage_percent")?;
            for row in 0..batch.num_rows() {
                let Some(city) = self.cities.get_mut(codes.value(row)) else {
                    continue;
                };
                if esf.is_valid(row) {
                    city.esf.add(esf.value(row));
                }
                if aps.is_valid(row) {
                    city.aps.add(aps.value(row));
                }
            }
        }
        Ok(())
    }

    /// Soma os leitos de um mês do CNES, pelo município do hospital.
    ///
    /// # Erros
    ///
    /// [`PortError::ValidationError`] se o mês não tiver a tabela de leitos.
    pub fn add_beds(&mut self, month: &[RecordBatch]) -> Result<(), PortError> {
        for batch in month {
            let codes: &StringArray = column(batch, "jurisdiction_code")?;
            let [all, sus, icu_sus, icu_other]: [&UInt16Array; 4] = [
                column(batch, "total_inpatient_beds")?,
                column(batch, "total_inpatient_beds_sus")?,
                column(batch, "total_icu_beds_sus")?,
                column(batch, "total_icu_beds_non_sus")?,
            ];
            for row in 0..batch.num_rows() {
                if [all, sus, icu_sus, icu_other]
                    .iter()
                    .any(|c| c.is_null(row))
                {
                    return Err(PortError::ValidationError(
                        "CNES: estabelecimento sem a quantidade de leitos".into(),
                    ));
                }
                let [all, sus, icu_sus, icu_other] =
                    [all, sus, icu_sus, icu_other].map(|c| u64::from(c.value(row)));
                let code = codes.is_valid(row).then(|| codes.value(row));
                let code = match code {
                    Some(code) if code.starts_with(FEDERAL_DISTRICT.0) => Some(FEDERAL_DISTRICT.1),
                    other => other,
                };
                match code.and_then(|code| self.cities.get_mut(code)) {
                    Some(city) => {
                        for (sum, beds) in
                            city.beds
                                .iter_mut()
                                .zip([all, sus, icu_sus + icu_other, icu_sus])
                        {
                            *sum += beds;
                        }
                    }
                    None => self.exclusions.beds_without_municipality += all + icu_sus + icu_other,
                }
            }
        }
        self.bed_months += 1;
        Ok(())
    }

    /// Junta a renda domiciliar per capita do Censo.
    ///
    /// # Erros
    ///
    /// [`PortError::TransformationError`] se faltar uma coluna.
    pub fn add_income(&mut self, year: u16, batches: &[RecordBatch]) -> Result<(), PortError> {
        for batch in batches {
            let codes: &StringArray = column(batch, "municipality_code")?;
            let mean: &Float64Array = column(batch, "mean_income_per_capita_brl")?;
            let median: &Float64Array = column(batch, "median_income_per_capita_brl")?;
            for row in 0..batch.num_rows() {
                if let Some(city) = self.cities.get_mut(codes.value(row)) {
                    city.income = [mean, median].map(|c| c.is_valid(row).then(|| c.value(row)));
                }
            }
        }
        self.income_year = Some(year);
        Ok(())
    }

    /// Internações por CSAP por habitante, em cada sexo e faixa de idade, no conjunto da UF.
    fn reference_rates(&self) -> [f64; STRATA] {
        std::array::from_fn(|i| {
            let (events, people) = self.cities.values().fold((0u64, 0u64), |(o, n), city| {
                (o + city.csap[i], n + city.population[i])
            });
            if people == 0 {
                0.0
            } else {
                events as f64 / people as f64
            }
        })
    }

    /// Calcula as taxas e monta a tabela, uma linha por município.
    ///
    /// # Erros
    ///
    /// [`PortError::ValidationError`] se algum município tiver população zero.
    pub fn finish(self) -> Result<(RecordBatch, MunicipalExclusions), PortError> {
        let reference = self.reference_rates();
        let rows = self.cities.len();
        let mut rates = Vec::with_capacity(rows);
        let mut expected = Vec::with_capacity(rows);
        let mut ratios = Vec::with_capacity(rows);
        for city in self.cities.values() {
            let people: u64 = city.population.iter().sum();
            rates.push(rate_ci(
                city.counts.csap,
                people as f64,
                CSAP_RATE_BASE,
                0.95,
            )?);
            let cases: f64 = city
                .population
                .iter()
                .zip(reference)
                .map(|(n, rate)| *n as f64 * rate)
                .sum();
            expected.push(cases);
            // Sem nenhuma CSAP na UF, não há taxa de referência
            ratios.push(if cases > 0.0 {
                Some(compute_smr(city.csap.iter().sum(), cases)?)
            } else {
                None
            });
        }
        let cities: Vec<(&String, &City)> = self.cities.iter().collect();
        let names = cities.iter().map(|(code, _)| municipality_by_code(code));
        let (names, ufs): (Vec<_>, Vec<_>) =
            names.map(|m| (m.map(|m| m.name), m.map(|m| m.uf))).unzip();
        let count = |get: fn(&City) -> u64| -> ArrayRef {
            Arc::new(UInt64Array::from_iter_values(
                cities.iter().map(|(_, city)| get(city)),
            ))
        };
        let real = |values: Vec<Option<f64>>| -> ArrayRef { Arc::new(Float64Array::from(values)) };
        // Sem nenhum mês do CNES, a quantidade é desconhecida, e não zero
        let months = (self.bed_months > 0).then_some(f64::from(self.bed_months));
        let beds = |city: &City, kind: usize| months.map(|months| city.beds[kind] as f64 / months);
        let bed_column =
            |kind: usize| real(cities.iter().map(|(_, city)| beds(city, kind)).collect());
        let income = |slot: usize| real(cities.iter().map(|(_, c)| c.income[slot]).collect());
        let columns: Vec<ArrayRef> = vec![
            Arc::new(StringArray::from_iter_values(
                cities.iter().map(|(code, _)| code.as_str()),
            )),
            Arc::new(StringArray::from(names)),
            Arc::new(StringArray::from(ufs)),
            Arc::new(UInt16Array::from(vec![self.year; rows])),
            count(|c| c.population.iter().sum()),
            count(|c| c.counts.events),
            count(|c| c.counts.csap),
            real(rates.iter().map(|r| Some(r.estimate)).collect()),
            real(rates.iter().map(|r| Some(r.ci_low)).collect()),
            real(rates.iter().map(|r| Some(r.ci_high)).collect()),
            real(expected.into_iter().map(Some).collect()),
            real(ratios.iter().map(|r| r.as_ref().map(|r| r.smr)).collect()),
            real(
                ratios
                    .iter()
                    .map(|r| r.as_ref().map(|r| r.ci95_low))
                    .collect(),
            ),
            real(
                ratios
                    .iter()
                    .map(|r| r.as_ref().map(|r| r.ci95_high))
                    .collect(),
            ),
            count(|c| c.counts.hospital_deaths),
            count(|c| c.counts.days),
            real(cities.iter().map(|(_, c)| Some(c.counts.paid)).collect()),
            real(cities.iter().map(|(_, c)| c.esf.get()).collect()),
            real(cities.iter().map(|(_, c)| c.aps.get()).collect()),
            Arc::new(UInt8Array::from_iter_values(
                cities.iter().map(|(_, c)| c.esf.count.max(c.aps.count)),
            )),
            bed_column(0),
            bed_column(1),
            bed_column(2),
            bed_column(3),
            real(
                cities
                    .iter()
                    .map(|(_, city)| {
                        let people: u64 = city.population.iter().sum();
                        beds(city, 1).map(|beds| beds / people as f64 * BEDS_RATE_BASE)
                    })
                    .collect(),
            ),
            income(0),
            income(1),
            Arc::new(UInt16Array::from_iter(cities.iter().map(|(_, c)| {
                self.income_year
                    .filter(|_| c.income.iter().any(Option::is_some))
            }))),
        ];
        let batch = RecordBatch::try_new(CanonicalSchemas::municipal_table_schema(), columns)
            .map_err(|e| PortError::TransformationError(e.to_string()))?;
        Ok((batch, self.exclusions))
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn age_bands_cover_every_age() {
        let limits = [0, 1, 4, 5, 9, 10, 79, 80, 110].map(age_band);
        assert_eq!(limits, [0, 1, 1, 2, 2, 3, 16, 17, 17]);
        assert_eq!((stratum("F", 0), stratum("I", 0)), (Some(18), None));
    }

    fn population(rows: &[(&str, &str, u16, u32)]) -> RecordBatch {
        let n = rows.len();
        RecordBatch::try_new(
            CanonicalSchemas::canonical_resident_population_schema(),
            vec![
                Arc::new(StringArray::from_iter_values(rows.iter().map(|r| r.0))),
                Arc::new(UInt16Array::from(vec![2022; n])),
                Arc::new(StringArray::from_iter_values(rows.iter().map(|r| r.1))),
                Arc::new(UInt16Array::from_iter_values(rows.iter().map(|r| r.2))),
                Arc::new(UInt32Array::from_iter_values(rows.iter().map(|r| r.3))),
            ],
        )
        .unwrap()
    }

    #[test]
    fn no_population_is_an_error() {
        assert!(MunicipalTableBuilder::new("12", 2022, &[]).is_err());
        let other = population(&[("5300108", "M", 0, 10)]);
        assert!(MunicipalTableBuilder::new("12", 2022, std::slice::from_ref(&other)).is_err());
        assert!(MunicipalTableBuilder::new("53", 2021, &[other]).is_err());
        let empty = population(&[("1200401", "M", 0, 0)]);
        let table = MunicipalTableBuilder::new("12", 2022, &[empty]).unwrap();
        assert!(table.finish().is_err());
    }

    #[test]
    fn without_events_the_rate_is_zero_and_the_ratio_is_missing() {
        let people = population(&[("1200401", "M", 30, 1000)]);
        let table = MunicipalTableBuilder::new("12", 2022, &[people]).unwrap();
        let (batch, _) = table.finish().unwrap();
        let rate: &Float64Array = column(&batch, "csap_rate_10k").unwrap();
        let ratio: &Float64Array = column(&batch, "csap_ratio").unwrap();
        let coverage: &Float64Array = column(&batch, "aps_coverage_percent").unwrap();
        assert_eq!(rate.value(0), 0.0);
        assert!(ratio.is_null(0) && coverage.is_null(0));
    }

    fn beds(rows: &[(Option<&str>, [Option<u16>; 4])]) -> RecordBatch {
        let bed = |kind: usize| -> ArrayRef {
            Arc::new(UInt16Array::from_iter(rows.iter().map(|r| r.1[kind])))
        };
        let codes: ArrayRef = Arc::new(StringArray::from_iter(rows.iter().map(|r| r.0)));
        RecordBatch::try_from_iter_with_nullable([
            ("jurisdiction_code", codes, true),
            ("total_inpatient_beds", bed(0), true),
            ("total_inpatient_beds_sus", bed(1), true),
            ("total_icu_beds_sus", bed(2), true),
            ("total_icu_beds_non_sus", bed(3), true),
        ])
        .unwrap()
    }

    #[test]
    fn beds_are_monthly_means_and_the_federal_district_is_one_city() {
        let people = population(&[("5300108", "M", 30, 1000)]);
        let mut table = MunicipalTableBuilder::new("53", 2022, &[people]).unwrap();
        let january = beds(&[
            (Some("5300108"), [Some(10), Some(4), Some(1), Some(2)]),
            // Região administrativa nos arquivos antigos
            (Some("5300209"), [Some(5), Some(5), Some(0), Some(0)]),
            (None, [Some(7), Some(7), Some(1), Some(0)]),
        ]);
        let february = beds(&[(Some("5300108"), [Some(5), Some(0), Some(0), Some(0)])]);
        table.add_beds(&[january]).unwrap();
        table.add_beds(&[february]).unwrap();
        let unknown = beds(&[(Some("5300108"), [None, None, None, None])]);
        assert!(table.add_beds(&[unknown]).is_err());

        let (batch, excluded) = table.finish().unwrap();
        assert_eq!(excluded.beds_without_municipality, 8);
        for (name, expected) in [
            ("inpatient_beds", 10.0),
            ("inpatient_beds_sus", 4.5),
            ("icu_beds", 1.5),
            ("icu_beds_sus", 0.5),
            ("inpatient_beds_sus_per_1k", 4.5),
        ] {
            let values: &Float64Array = column(&batch, name).unwrap();
            assert_eq!(values.value(0), expected, "{name}");
        }
    }

    #[test]
    fn without_registry_or_census_the_values_are_missing() {
        let people = population(&[("1200401", "M", 30, 1000)]);
        let table = MunicipalTableBuilder::new("12", 2022, &[people]).unwrap();
        let (batch, _) = table.finish().unwrap();
        for name in [
            "inpatient_beds",
            "icu_beds_sus",
            "inpatient_beds_sus_per_1k",
            "median_income_per_capita_brl",
            "income_year",
        ] {
            assert!(batch[name].is_null(0), "{name}");
        }
    }

    proptest! {
        /// Propriedade do método indireto: os esperados somam os observados na própria referência.
        #[test]
        fn expected_cases_add_up_to_the_observed(
            cells in prop::collection::vec((1u32..5000, 0u64..50), 3 * STRATA)
        ) {
            let codes = ["1200401", "1200203", "1200104"];
            let mut cities = BTreeMap::new();
            for (code, cells) in codes.iter().zip(cells.chunks(STRATA)) {
                let mut city = City::new();
                for (i, (people, events)) in cells.iter().enumerate() {
                    city.population[i] = u64::from(*people);
                    city.csap[i] = *events;
                }
                cities.insert((*code).to_string(), city);
            }
            let observed: u64 = cells.iter().map(|(_, events)| events).sum();
            let table = MunicipalTableBuilder {
                uf_code: "12".into(),
                year: 2022,
                cities,
                exclusions: MunicipalExclusions::default(),
                bed_months: 0,
                income_year: None,
            };
            let (batch, _) = table.finish().unwrap();
            let expected: &Float64Array = column(&batch, "csap_expected").unwrap();
            let total: f64 = expected.values().iter().sum();
            prop_assert!((total - observed as f64).abs() < 1e-6 * (1.0 + observed as f64));
        }
    }
}
