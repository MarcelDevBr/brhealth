// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Contagens agregadas de internações (SIH), óbitos (SIM) e nascimentos (SINASC).
//!
//! Recebe microdados e devolve só totais por grupo: nenhum registro individual sai daqui.
//!
//! No SIH, as internações excluem as continuações de longa permanência (`aih_type = "5"`), como no
//! TabNet. Valor, dias e óbitos somam todas as AIH, porque a continuação também é paga:
//!
//! $$\text{Internações}_g = \left|\{a \in g : \text{IDENT}(a) \neq 5\}\right|, \qquad
//!   \text{Valor}_g = \sum_{a \in g} \text{VAL\\_TOT}(a)$$

use std::collections::HashMap;

use arrow::array::{
    Array, BooleanArray, Date32Array, Float64Array, StringArray, UInt8Array, UInt16Array,
};
use arrow::record_batch::RecordBatch;
use chrono::Datelike;

use crate::domain::analytics::csap::classify_cid10;
use crate::domain::ports::outbound::PortError;
use crate::domain::transforms::ontology::Icd10Code;

/// Base consultada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthDataset {
    /// Internações pagas pelo SUS (SIH).
    Admissions,
    /// Óbitos (SIM).
    Deaths,
    /// Nascidos vivos (SINASC).
    Births,
}

impl HealthDataset {
    /// Identificador da fonte no registro.
    #[must_use]
    pub const fn source_id(self) -> &'static str {
        match self {
            Self::Admissions => "datasus.sih",
            Self::Deaths => "datasus.sim",
            Self::Births => "datasus.sinasc",
        }
    }

    const fn municipality_column(self) -> &'static str {
        match self {
            Self::Admissions => "municipality_residence",
            Self::Deaths | Self::Births => "jurisdiction_code",
        }
    }

    const fn date_column(self) -> &'static str {
        match self {
            Self::Admissions => "admission_date",
            Self::Deaths => "event_date",
            Self::Births => "birth_date",
        }
    }

    const fn cause_column(self) -> Option<&'static str> {
        match self {
            Self::Admissions => Some("main_diagnosis_icd10"),
            Self::Deaths => Some("underlying_cause_icd10"),
            Self::Births => None,
        }
    }

    const fn age_column(self) -> Option<&'static str> {
        match self {
            Self::Admissions | Self::Deaths => Some("age_years"),
            Self::Births => Some("mother_age_years"),
        }
    }
}

/// Como separar as contagens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupBy {
    /// Mês da internação, do óbito ou do nascimento (`AAAA-MM`).
    Month,
    /// Município de residência (código IBGE de 7 dígitos).
    Municipality,
    /// Categoria da CID-10 (3 caracteres).
    Cause,
    /// Capítulo da CID-10 (numeral romano).
    Chapter,
    /// Grupo da lista CSAP (1 a 19), só para internações.
    CsapGroup,
    /// Sexo do paciente, do falecido ou do recém-nascido.
    Sex,
    /// Faixa etária do paciente, do falecido ou da mãe.
    AgeBand,
    /// Raça/cor. No SIH, existe a partir de 2008.
    Race,
    /// Tipo de parto, só para nascimentos.
    DeliveryType,
}

/// Intervalo de códigos da CID-10, inclusive nas duas pontas.
///
/// ```
/// use brhealth_core::domain::analytics::aggregate::CidRange;
///
/// let asthma = CidRange::parse("J45-J46").unwrap();
/// assert!(asthma.contains("J459"));
/// assert!(!asthma.contains("J47"));
/// assert!(CidRange::parse("asma").is_none());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CidRange {
    from: String,
    to: String,
}

impl CidRange {
    /// Lê `J45`, `J45.9` ou `J45-J46`. Retorna `None` se não for um código ou intervalo válido.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let (from, to) = raw.split_once('-').unwrap_or((raw, raw));
        let range = Self {
            from: normalize_cid(from)?,
            to: normalize_cid(to)?,
        };
        let len = range.from.len().min(range.to.len());
        (range.from[..len] <= range.to[..len]).then_some(range)
    }

    /// Indica se o código pertence ao intervalo. Um código inclui as suas subdivisões.
    #[must_use]
    pub fn contains(&self, code: &str) -> bool {
        let upper = code.get(..self.to.len()).unwrap_or(code);
        code >= self.from.as_str() && upper <= self.to.as_str()
    }
}

/// `j45.9` vira `J459`. Exige uma letra, dois dígitos e, se houver, mais um dígito.
fn normalize_cid(raw: &str) -> Option<String> {
    let code = raw.trim().replace('.', "").to_ascii_uppercase();
    let bytes = code.as_bytes();
    let valid = matches!(bytes.len(), 3 | 4)
        && bytes[0].is_ascii_uppercase()
        && bytes[1..].iter().all(u8::is_ascii_digit);
    valid.then_some(code)
}

/// O que contar. Campos vazios não filtram.
#[derive(Debug, Clone, Default)]
pub struct AggregateFilter {
    /// Município de residência, com 7 dígitos.
    pub municipality: Option<String>,
    /// Códigos da CID-10; basta pertencer a um dos intervalos.
    pub causes: Vec<CidRange>,
    /// Só condições sensíveis à atenção primária (internações).
    pub csap_only: bool,
    /// `M` ou `F`.
    pub sex: Option<String>,
    /// Idade mínima, inclusive, do paciente, do falecido ou da mãe.
    pub age_min: Option<u16>,
    /// Idade máxima, inclusive, do paciente, do falecido ou da mãe.
    pub age_max: Option<u16>,
    /// Só óbitos maternos.
    pub maternal_only: bool,
}

/// Totais de um grupo. As quatro últimas medidas só existem para internações.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AggregateCounts {
    /// Internações, óbitos ou nascimentos.
    pub events: u64,
    /// AIH, incluindo as continuações de longa permanência.
    pub aih: u64,
    /// Internações por condições sensíveis à atenção primária.
    pub csap: u64,
    /// Óbitos durante a internação.
    pub hospital_deaths: u64,
    /// Dias de permanência.
    pub days: u64,
    /// Valor pago, em reais.
    pub paid: f64,
}

impl AggregateCounts {
    /// Soma outro grupo a este.
    pub fn add(&mut self, other: &Self) {
        self.events += other.events;
        self.aih += other.aih;
        self.csap += other.csap;
        self.hospital_deaths += other.hospital_deaths;
        self.days += other.days;
        self.paid += other.paid;
    }
}

/// Resultado de [`aggregate`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aggregation {
    /// Total dos registros que atendem ao filtro.
    pub total: AggregateCounts,
    /// Totais por grupo; a chave é `None` quando o campo não foi informado no registro.
    pub groups: Vec<(Option<String>, AggregateCounts)>,
    /// Registros lidos, antes do filtro.
    pub rows_read: u64,
    /// Registros fora da conta porque falta neles um campo usado no filtro.
    pub undetermined: u64,
}

pub(crate) fn column<'a, T: Array + 'static>(
    batch: &'a RecordBatch,
    name: &str,
) -> Result<&'a T, PortError> {
    batch
        .column_by_name(name)
        .and_then(|c| c.as_any().downcast_ref::<T>())
        .ok_or_else(|| {
            PortError::TransformationError(format!("Coluna '{name}' ausente ou de outro tipo"))
        })
}

fn text(col: &StringArray, row: usize) -> Option<&str> {
    col.is_valid(row).then(|| col.value(row))
}

fn flag(col: &BooleanArray, row: usize) -> Option<bool> {
    col.is_valid(row).then(|| col.value(row))
}

enum AgeColumn<'a> {
    U8(&'a UInt8Array),
    U16(&'a UInt16Array),
}

impl AgeColumn<'_> {
    fn get(&self, row: usize) -> Option<u16> {
        match self {
            Self::U8(c) => c.is_valid(row).then(|| u16::from(c.value(row))),
            Self::U16(c) => c.is_valid(row).then(|| c.value(row)),
        }
    }
}

const AGE_BANDS: [(u16, &str); 12] = [
    (0, "00"),
    (1, "01-04"),
    (5, "05-09"),
    (10, "10-14"),
    (15, "15-19"),
    (20, "20-29"),
    (30, "30-39"),
    (40, "40-49"),
    (50, "50-59"),
    (60, "60-69"),
    (70, "70-79"),
    (80, "80+"),
];

fn age_band(age: u16) -> Option<String> {
    AGE_BANDS
        .iter()
        .rev()
        .find(|(start, _)| age >= *start)
        .map(|(_, label)| (*label).to_string())
}

fn not_available(what: &str, dataset: HealthDataset) -> PortError {
    PortError::ValidationError(format!("{what} não existe em {}", dataset.source_id()))
}

/// Colunas de um lote que a consulta usa.
struct Columns<'a> {
    municipality: &'a StringArray,
    date: &'a Date32Array,
    cause: Option<&'a StringArray>,
    age: Option<AgeColumn<'a>>,
    sex: Option<&'a StringArray>,
    race: Option<&'a StringArray>,
    delivery: Option<&'a StringArray>,
    maternal: Option<&'a BooleanArray>,
    hospital: Option<HospitalColumns<'a>>,
}

struct HospitalColumns<'a> {
    aih_type: &'a StringArray,
    is_csap: &'a BooleanArray,
    death: &'a BooleanArray,
    days: &'a UInt16Array,
    paid: &'a Float64Array,
}

impl<'a> Columns<'a> {
    fn new(batch: &'a RecordBatch, dataset: HealthDataset) -> Result<Self, PortError> {
        let admissions = dataset == HealthDataset::Admissions;
        Ok(Self {
            municipality: column(batch, dataset.municipality_column())?,
            date: column(batch, dataset.date_column())?,
            cause: dataset
                .cause_column()
                .map(|name| column(batch, name))
                .transpose()?,
            age: match (dataset, dataset.age_column()) {
                (_, None) => None,
                (HealthDataset::Births, Some(name)) => Some(AgeColumn::U8(column(batch, name)?)),
                (_, Some(name)) => Some(AgeColumn::U16(column(batch, name)?)),
            },
            sex: Some(column(batch, "sex")?),
            race: Some(column(batch, "race_ethnicity")?),
            delivery: (dataset == HealthDataset::Births)
                .then(|| column(batch, "delivery_type"))
                .transpose()?,
            maternal: (dataset == HealthDataset::Deaths)
                .then(|| column(batch, "maternal_death"))
                .transpose()?,
            hospital: if admissions {
                Some(HospitalColumns {
                    aih_type: column(batch, "aih_type")?,
                    is_csap: column(batch, "is_csap")?,
                    death: column(batch, "death_outcome")?,
                    days: column(batch, "length_of_stay_days")?,
                    paid: column(batch, "total_paid_amount")?,
                })
            } else {
                None
            },
        })
    }

    fn cause(&self, row: usize) -> Option<&'a str> {
        self.cause.and_then(|c| text(c, row))
    }

    /// `Some(true)` se atende, `Some(false)` se não atende e `None` se falta um campo para saber.
    fn matches(&self, row: usize, filter: &AggregateFilter) -> Option<bool> {
        let mut unknown = false;
        let mut check = |result: Option<bool>| {
            unknown |= result.is_none();
            result != Some(false)
        };
        let passes = filter
            .municipality
            .as_deref()
            .is_none_or(|m| check(text(self.municipality, row).map(|v| v == m)))
            && (filter.causes.is_empty()
                || check(
                    self.cause(row)
                        .map(|code| filter.causes.iter().any(|range| range.contains(code))),
                ))
            && (!filter.csap_only
                || check(self.hospital.as_ref().and_then(|h| flag(h.is_csap, row))))
            && filter
                .sex
                .as_deref()
                .is_none_or(|s| check(self.sex.and_then(|c| text(c, row)).map(|v| v == s)))
            && ((filter.age_min.is_none() && filter.age_max.is_none())
                || check(self.age.as_ref().and_then(|c| c.get(row)).map(|age| {
                    filter.age_min.is_none_or(|min| age >= min)
                        && filter.age_max.is_none_or(|max| age <= max)
                })))
            && (!filter.maternal_only || check(self.maternal.and_then(|c| flag(c, row))));
        match (passes, unknown) {
            (false, _) => Some(false),
            (true, true) => None,
            (true, false) => Some(true),
        }
    }

    fn key(&self, row: usize, group: GroupBy) -> Option<String> {
        let owned = |col: Option<&StringArray>| col.and_then(|c| text(c, row)).map(str::to_string);
        match group {
            GroupBy::Month => self
                .date
                .is_valid(row)
                .then(|| self.date.value_as_date(row))
                .flatten()
                .map(|d| format!("{:04}-{:02}", d.year(), d.month())),
            GroupBy::Municipality => owned(Some(self.municipality)),
            GroupBy::Cause => self.cause(row)?.get(..3).map(str::to_string),
            GroupBy::Chapter => Icd10Code::parse(self.cause(row)?)
                .map(|code| code.chapter().roman_numeral().to_string()),
            GroupBy::CsapGroup => Some(
                classify_cid10(self.cause(row)?)
                    .map_or_else(|| "0".to_string(), |g| g.id().to_string()),
            ),
            GroupBy::Sex => owned(self.sex),
            GroupBy::AgeBand => self.age.as_ref()?.get(row).and_then(age_band),
            GroupBy::Race => owned(self.race),
            GroupBy::DeliveryType => owned(self.delivery),
        }
    }

    fn measure(&self, row: usize) -> AggregateCounts {
        let Some(h) = &self.hospital else {
            return AggregateCounts {
                events: 1,
                ..AggregateCounts::default()
            };
        };
        let admission = text(h.aih_type, row) != Some("5");
        AggregateCounts {
            events: u64::from(admission),
            aih: 1,
            csap: u64::from(admission && flag(h.is_csap, row) == Some(true)),
            hospital_deaths: u64::from(flag(h.death, row) == Some(true)),
            days: if h.days.is_valid(row) {
                h.days.value(row).into()
            } else {
                0
            },
            paid: if h.paid.is_valid(row) {
                h.paid.value(row)
            } else {
                0.0
            },
        }
    }
}

/// Recusa filtros e agrupamentos que a base não tem, em vez de ignorá-los.
fn validate(
    dataset: HealthDataset,
    filter: &AggregateFilter,
    group: Option<GroupBy>,
) -> Result<(), PortError> {
    let admissions = dataset == HealthDataset::Admissions;
    let by = |g: GroupBy| group == Some(g);
    let rules = [
        (
            !filter.causes.is_empty() || by(GroupBy::Cause) || by(GroupBy::Chapter),
            dataset.cause_column().is_some(),
            "Causa (CID-10)",
        ),
        (
            filter.csap_only || by(GroupBy::CsapGroup),
            admissions,
            "CSAP",
        ),
        (
            by(GroupBy::DeliveryType),
            dataset == HealthDataset::Births,
            "Tipo de parto",
        ),
        (
            filter.maternal_only,
            dataset == HealthDataset::Deaths,
            "Óbito materno",
        ),
    ];
    match rules
        .iter()
        .find(|(used, available, _)| *used && !available)
    {
        Some((_, _, what)) => Err(not_available(what, dataset)),
        None => Ok(()),
    }
}

/// Conta os registros que atendem ao filtro, no total e por grupo.
///
/// Os grupos vêm em ordem de chave para mês e faixa etária e, nos demais casos, do maior para o
/// menor. O grupo sem informação fica sempre por último.
pub fn aggregate(
    batches: &[RecordBatch],
    dataset: HealthDataset,
    filter: &AggregateFilter,
    group: Option<GroupBy>,
) -> Result<Aggregation, PortError> {
    validate(dataset, filter, group)?;
    let mut result = Aggregation::default();
    let mut groups: HashMap<Option<String>, AggregateCounts> = HashMap::new();
    for batch in batches {
        let columns = Columns::new(batch, dataset)?;
        for row in 0..batch.num_rows() {
            result.rows_read += 1;
            match columns.matches(row, filter) {
                Some(false) => {}
                None => result.undetermined += 1,
                Some(true) => {
                    let counts = columns.measure(row);
                    result.total.add(&counts);
                    if let Some(group) = group {
                        groups
                            .entry(columns.key(row, group))
                            .or_default()
                            .add(&counts);
                    }
                }
            }
        }
    }
    result.groups = groups.into_iter().collect();
    let in_order = matches!(group, Some(GroupBy::Month | GroupBy::AgeBand));
    result.groups.sort_by(|(ka, a), (kb, b)| {
        let by_size = if in_order {
            std::cmp::Ordering::Equal
        } else {
            b.events.cmp(&a.events)
        };
        ka.is_none()
            .cmp(&kb.is_none())
            .then(by_size)
            .then_with(|| ka.cmp(kb))
    });
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use arrow::array::ArrayRef;
    use proptest::prelude::*;

    use crate::domain::schema::CanonicalSchemas;

    type Admission<'a> = (Option<&'a str>, Option<&'a str>, &'a str, bool, f64);

    fn admissions(rows: &[Admission<'_>]) -> RecordBatch {
        let n = rows.len();
        let strings = |f: fn(&Admission<'_>) -> Option<String>| -> ArrayRef {
            Arc::new(StringArray::from_iter(rows.iter().map(f)))
        };
        let csap = rows
            .iter()
            .map(|r| r.1.map(|c| classify_cid10(c).is_some()));
        RecordBatch::try_new(
            CanonicalSchemas::canonical_hospital_morbidity_schema(),
            vec![
                strings(|_| Some("1".into())),
                strings(|r| r.0.map(Into::into)),
                strings(|_| Some("1200401".into())),
                Arc::new(Date32Array::from(vec![Some(19_000); n])),
                Arc::new(Date32Array::from(vec![Some(19_003); n])),
                Arc::new(UInt16Array::from(vec![Some(3); n])),
                strings(|r| r.1.map(Into::into)),
                strings(|_| None),
                strings(|_| None),
                Arc::new(Float64Array::from_iter(rows.iter().map(|r| Some(r.4)))),
                Arc::new(UInt16Array::from(vec![None; n])),
                Arc::new(BooleanArray::from_iter(rows.iter().map(|r| Some(r.3)))),
                Arc::new(BooleanArray::from_iter(csap)),
                strings(|r| Some(r.2.into())),
                strings(|r| r.0.map(|_| "F".into())),
                Arc::new(UInt16Array::from(vec![Some(40); n])),
                strings(|_| None),
            ],
        )
        .expect("lote de teste")
    }

    #[test]
    fn long_stay_continuations_are_paid_but_not_admissions() {
        let batch = admissions(&[
            (Some("1200401"), Some("J459"), "1", false, 100.0),
            (Some("1200401"), Some("F200"), "5", true, 50.0),
        ]);
        let r = aggregate(
            &[batch],
            HealthDataset::Admissions,
            &AggregateFilter::default(),
            Some(GroupBy::CsapGroup),
        )
        .expect("agregação");
        assert_eq!((r.total.events, r.total.aih, r.total.csap), (1, 2, 1));
        assert_eq!((r.total.hospital_deaths, r.total.days), (1, 6));
        assert!((r.total.paid - 150.0).abs() < 1e-9);
        assert_eq!(r.groups[0].0.as_deref(), Some("7"));
        assert_eq!(r.groups[1].0.as_deref(), Some("0"));
    }

    #[test]
    fn missing_filter_field_is_reported_and_not_counted() {
        let batch = admissions(&[
            (None, Some("J459"), "1", false, 1.0),
            (Some("1200401"), None, "1", false, 1.0),
            (None, Some("I10"), "1", false, 1.0),
            (Some("1200401"), Some("J46"), "1", false, 1.0),
        ]);
        let filter = AggregateFilter {
            municipality: Some("1200401".into()),
            causes: vec![CidRange::parse("J45-J46").expect("intervalo")],
            ..AggregateFilter::default()
        };
        let r = aggregate(&[batch], HealthDataset::Admissions, &filter, None).expect("agregação");
        // A linha com I10 não atende de qualquer forma; só duas ficam em dúvida
        assert_eq!((r.total.events, r.undetermined, r.rows_read), (1, 2, 4));
    }

    #[test]
    fn admissions_can_be_split_by_sex_and_age() {
        let batch = admissions(&[
            (Some("1200401"), Some("J459"), "1", false, 1.0),
            (None, Some("J459"), "1", false, 1.0), // sexo não informado
        ]);
        let filter = |sex: &str, age_min| AggregateFilter {
            sex: Some(sex.into()),
            age_min: Some(age_min),
            ..AggregateFilter::default()
        };
        let run = |filter| {
            aggregate(
                std::slice::from_ref(&batch),
                HealthDataset::Admissions,
                &filter,
                Some(GroupBy::AgeBand),
            )
            .expect("agregação")
        };
        let women = run(filter("F", 40));
        assert_eq!((women.total.events, women.undetermined), (1, 1));
        assert_eq!(women.groups[0].0.as_deref(), Some("40-49"));
        assert_eq!(run(filter("M", 40)).total.events, 0);
        assert_eq!(run(filter("F", 41)).total.events, 0);
    }

    #[test]
    fn filters_the_source_does_not_have_are_refused() {
        let maternal = AggregateFilter {
            maternal_only: true,
            ..AggregateFilter::default()
        };
        let none = AggregateFilter::default();
        for (dataset, filter, group) in [
            (HealthDataset::Admissions, &maternal, None),
            (HealthDataset::Births, &maternal, None),
            (HealthDataset::Births, &none, Some(GroupBy::Cause)),
            (HealthDataset::Deaths, &none, Some(GroupBy::CsapGroup)),
            (HealthDataset::Deaths, &none, Some(GroupBy::DeliveryType)),
        ] {
            assert!(
                aggregate(&[], dataset, filter, group).is_err(),
                "{dataset:?}"
            );
        }
    }

    #[test]
    fn columns_exist_in_the_schema_of_each_source() {
        for (dataset, schema) in [
            (
                HealthDataset::Admissions,
                CanonicalSchemas::canonical_hospital_morbidity_schema(),
            ),
            (
                HealthDataset::Deaths,
                CanonicalSchemas::canonical_mortality_schema(),
            ),
            (
                HealthDataset::Births,
                CanonicalSchemas::canonical_birth_schema(),
            ),
        ] {
            let empty = RecordBatch::new_empty(schema);
            let r = aggregate(&[empty], dataset, &AggregateFilter::default(), None);
            assert_eq!(r.ok(), Some(Aggregation::default()), "{dataset:?}");
        }
    }

    #[test]
    fn cid_ranges() {
        let parse = |s| CidRange::parse(s).expect("intervalo");
        assert!(parse("j45.9").contains("J459"));
        assert!(!parse("J45.9").contains("J45"));
        assert!(parse("J45").contains("J45"));
        assert!(parse("A00-B99").contains("B999"));
        assert!(parse("I20-I25.1").contains("I251"));
        assert!(!parse("I20-I25.1").contains("I252"));
        for invalid in ["", "J4", "J45-", "J46-J45", "J45.99", "45", "ÇA1"] {
            assert!(CidRange::parse(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn age_bands_cover_every_age() {
        for (age, band) in [
            (0, "00"),
            (1, "01-04"),
            (4, "01-04"),
            (19, "15-19"),
            (20, "20-29"),
            (110, "80+"),
        ] {
            assert_eq!(age_band(age).as_deref(), Some(band));
        }
    }

    proptest! {
        #[test]
        fn groups_always_add_up_to_the_total(
            rows in prop::collection::vec((0_usize..4, 0_usize..5, any::<bool>(), 0_u32..100_000), 0..60)
        ) {
            let places = [None, Some("1200401"), Some("1200203"), Some("3509502")];
            let causes = [None, Some("J459"), Some("I10"), Some("S060"), Some("O800")];
            let rows: Vec<Admission<'_>> = rows
                .iter()
                .map(|(p, c, long, cents)| {
                    (places[*p], causes[*c], if *long { "5" } else { "1" }, *long, f64::from(*cents) / 100.0)
                })
                .collect();
            let batch = admissions(&rows);
            for group in [GroupBy::Month, GroupBy::Municipality, GroupBy::Cause, GroupBy::Chapter, GroupBy::CsapGroup] {
                let r = aggregate(
                    std::slice::from_ref(&batch),
                    HealthDataset::Admissions,
                    &AggregateFilter::default(),
                    Some(group),
                ).expect("agregação");
                let mut sum = AggregateCounts::default();
                for (_, counts) in &r.groups {
                    sum.add(counts);
                }
                prop_assert_eq!(sum.events, r.total.events);
                prop_assert_eq!(sum.aih, rows.len() as u64);
                prop_assert_eq!(sum.csap, r.total.csap);
                prop_assert!((sum.paid - r.total.paid).abs() < 1e-6);
            }
        }
    }
}
