// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! `query_health_data`: contagens de internações, óbitos e nascimentos lidas do DATASUS.
//!
//! Só saem totais. Nenhum registro individual vai para o modelo de linguagem.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use brhealth_core::application::{
    BRHealthApplicationService, PipelineExecutionOptions, PipelineExecutionResult,
};
use brhealth_core::domain::analytics::aggregate::{
    AggregateCounts, AggregateFilter, CidRange, GroupBy, HealthDataset, aggregate,
};
use brhealth_core::domain::analytics::csap::CsapGroup;
use brhealth_core::domain::analytics::guardrails::{GuardrailInput, evaluate_guardrails};
use brhealth_core::domain::i18n::{Locale, translate};
use brhealth_core::domain::ports::outbound::PortError;
use brhealth_core::domain::provenance::DataFreshness;
use brhealth_core::domain::source_spi::{DataQueryParams, GeographicScope};
use brhealth_core::domain::transforms::ibge::{harmonize_ibge_code, resolve_uf};
use brhealth_core::domain::transforms::municipalities::{
    Municipality, municipalities_by_name, municipality_by_code,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Semaphore;

use super::{
    ExplainMode, FinalizeParams, K_ANONYMITY_THRESHOLD, ToolExecutionContext, fail_closed,
    finalize_verified_response, format_guardrails, k_anonymity_label, should_suppress_k_anonymity,
    visible_alerts,
};
use crate::protocol::ToolCallResult;

const DEFAULT_LIMIT: usize = 20;
const MAX_LIMIT: usize = 100;

/// Acesso aos dados, criado na primeira consulta.
pub struct DataAccess {
    service: OnceLock<Arc<BRHealthApplicationService>>,
    cache_dir: Option<PathBuf>,
    /// Uma consulta por vez: cada uma pode baixar e manter na memória o ano de um estado.
    gate: Semaphore,
}

impl fmt::Debug for DataAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DataAccess")
            .field("cache_dir", &self.cache_dir)
            .finish_non_exhaustive()
    }
}

impl Default for DataAccess {
    fn default() -> Self {
        Self {
            service: OnceLock::new(),
            cache_dir: None,
            gate: Semaphore::new(1),
        }
    }
}

impl DataAccess {
    /// Usa um serviço e uma pasta de cache próprios, em vez dos padrões.
    #[must_use]
    pub fn with_service(service: BRHealthApplicationService, cache_dir: PathBuf) -> Self {
        Self {
            service: OnceLock::from(Arc::new(service)),
            cache_dir: Some(cache_dir),
            ..Self::default()
        }
    }

    fn service(&self) -> Result<Arc<BRHealthApplicationService>, PortError> {
        if let Some(service) = self.service.get() {
            return Ok(Arc::clone(service));
        }
        let created = Arc::new(BRHealthApplicationService::standard_in_memory()?);
        Ok(Arc::clone(self.service.get_or_init(|| created)))
    }

    async fn fetch(
        &self,
        source_id: &str,
        uf: &str,
        year: u16,
        month: Option<u8>,
    ) -> Result<PipelineExecutionResult, PortError> {
        let _permit = self
            .gate
            .acquire()
            .await
            .map_err(|e| PortError::TransportError(e.to_string()))?;
        let params = DataQueryParams {
            scope: GeographicScope::National {
                iso_3166_alpha3: "BRA".to_string(),
            },
            jurisdiction_code: Some(uf.to_string()),
            year,
            month,
            extra_filters: HashMap::new(),
            as_of_snapshot: None,
        };
        let options = PipelineExecutionOptions {
            persist_to_cache: true,
            cache_base_path: self.cache_dir.clone(),
            ..PipelineExecutionOptions::default()
        };
        self.service()?
            .execute_full_pipeline(source_id, &params, &options)
            .await
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum DatasetArg {
    Admissions,
    Deaths,
    Births,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum GroupArg {
    Month,
    Municipality,
    Cause,
    Chapter,
    CsapGroup,
    Sex,
    AgeBand,
    Race,
    DeliveryType,
}

impl From<GroupArg> for GroupBy {
    fn from(arg: GroupArg) -> Self {
        match arg {
            GroupArg::Month => Self::Month,
            GroupArg::Municipality => Self::Municipality,
            GroupArg::Cause => Self::Cause,
            GroupArg::Chapter => Self::Chapter,
            GroupArg::CsapGroup => Self::CsapGroup,
            GroupArg::Sex => Self::Sex,
            GroupArg::AgeBand => Self::AgeBand,
            GroupArg::Race => Self::Race,
            GroupArg::DeliveryType => Self::DeliveryType,
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
enum SexArg {
    M,
    F,
}

/// Argumentos aceitos. Um nome desconhecido é erro: ignorá-lo daria o total sem o filtro pedido.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct QueryArgs {
    dataset: DatasetArg,
    year: u16,
    month: Option<u8>,
    uf: Option<String>,
    municipality: Option<String>,
    cid10: Option<String>,
    #[serde(default)]
    csap_only: bool,
    sex: Option<SexArg>,
    age_min: Option<u16>,
    age_max: Option<u16>,
    #[serde(default)]
    maternal_only: bool,
    group_by: Option<GroupArg>,
    limit: Option<usize>,
    #[serde(rename = "lang")]
    _lang: Option<String>,
    #[serde(rename = "explain_mode")]
    _explain_mode: Option<String>,
}

/// Consulta já conferida.
struct Query {
    dataset: HealthDataset,
    year: u16,
    month: Option<u8>,
    uf: &'static str,
    municipality: Option<Municipality>,
    filter: AggregateFilter,
    group: Option<GroupBy>,
    limit: usize,
}

/// Motivo da recusa e dados que ajudam a corrigir o pedido.
type Refusal = (String, Value);

fn refusal(reason: impl Into<String>, details: Value) -> Refusal {
    (reason.into(), details)
}

/// Encontra o município pelo código ou pelo nome, sempre na lista oficial do IBGE.
fn find_municipality(raw: &str, uf: Option<&str>) -> Result<Municipality, Refusal> {
    let raw = raw.trim();
    if raw.chars().all(|c| c.is_ascii_digit()) {
        return harmonize_ibge_code(raw)
            .ok()
            .and_then(|code| municipality_by_code(&code))
            .ok_or_else(|| {
                refusal(
                    format!("Municipality code '{raw}' is not in the official IBGE list."),
                    json!({ "municipality": raw }),
                )
            });
    }
    match municipalities_by_name(raw, uf).as_slice() {
        [only] => Ok(*only),
        [] => Err(refusal(
            format!("Municipality '{raw}' is not in the official IBGE list."),
            json!({ "municipality": raw, "uf": uf }),
        )),
        many => Err(refusal(
            format!("More than one municipality is called '{raw}'. Ask the user which one."),
            json!({
                "options": many
                    .iter()
                    .map(|m| json!({ "code": m.code, "name": m.name, "uf": m.uf }))
                    .collect::<Vec<_>>()
            }),
        )),
    }
}

impl Query {
    fn parse(args: &Value) -> Result<Self, Refusal> {
        let args: QueryArgs = serde_json::from_value(args.clone())
            .map_err(|e| refusal(format!("Invalid parameters: {e}."), json!({})))?;
        let dataset = match args.dataset {
            DatasetArg::Admissions => HealthDataset::Admissions,
            DatasetArg::Deaths => HealthDataset::Deaths,
            DatasetArg::Births => HealthDataset::Births,
        };

        let uf = args
            .uf
            .as_deref()
            .map(|uf| {
                resolve_uf(uf)
                    .map(|(sigla, _)| sigla)
                    .map_err(|_| refusal(format!("Invalid UF '{uf}'."), json!({ "uf": uf })))
            })
            .transpose()?;
        let municipality = args
            .municipality
            .as_deref()
            .map(|m| find_municipality(m, uf))
            .transpose()?;
        let uf = match (uf, municipality) {
            (Some(uf), Some(m)) if uf != m.uf => {
                return Err(refusal(
                    format!("{} ({}) is in {}, not in {uf}.", m.name, m.code, m.uf),
                    json!({ "municipality": m.code, "uf": uf }),
                ));
            }
            (Some(uf), _) => uf,
            (None, Some(m)) => m.uf,
            (None, None) => {
                return Err(refusal(
                    "Inform 'uf' or 'municipality'. National totals need one query per UF.",
                    json!({ "missing": "uf" }),
                ));
            }
        };

        if args.month.is_some() && dataset != HealthDataset::Admissions {
            return Err(refusal(
                "'month' only applies to admissions, whose files are monthly. Use group_by='month'.",
                json!({ "month": args.month }),
            ));
        }
        if args.month.is_some_and(|m| !(1..=12).contains(&m)) {
            return Err(refusal(
                "'month' must be between 1 and 12.",
                json!({ "month": args.month }),
            ));
        }
        if let (Some(min), Some(max)) = (args.age_min, args.age_max)
            && min > max
        {
            return Err(refusal(
                "'age_min' is greater than 'age_max'.",
                json!({ "age_min": min, "age_max": max }),
            ));
        }
        let limit = args.limit.unwrap_or(DEFAULT_LIMIT);
        if !(1..=MAX_LIMIT).contains(&limit) {
            return Err(refusal(
                format!("'limit' must be between 1 and {MAX_LIMIT}."),
                json!({ "limit": limit }),
            ));
        }
        let causes = args
            .cid10
            .iter()
            .flat_map(|raw| raw.split(','))
            .map(|code| {
                CidRange::parse(code).ok_or_else(|| {
                    refusal(
                        format!("Invalid ICD-10 (CID-10) code or range '{}'.", code.trim()),
                        json!({ "cid10": args.cid10, "examples": ["J45", "J45-J46", "I10,I11"] }),
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Self {
            dataset,
            year: args.year,
            month: args.month,
            uf,
            municipality,
            filter: AggregateFilter {
                municipality: municipality.map(|m| m.code.to_string()),
                causes,
                csap_only: args.csap_only,
                sex: args.sex.map(|s| format!("{s:?}")),
                age_min: args.age_min,
                age_max: args.age_max,
                maternal_only: args.maternal_only,
            },
            group: args.group_by.map(GroupBy::from),
            limit,
        })
    }

    fn place(&self) -> String {
        match self.municipality {
            Some(m) => format!("{}/{} ({})", m.name, m.uf, m.code),
            None => self.uf.to_string(),
        }
    }

    fn period(&self) -> String {
        match self.month {
            Some(month) => format!("{month:02}/{}", self.year),
            None => self.year.to_string(),
        }
    }
}

/// Esconde as contagens de 1 a 4 e, se preciso, outras, para que o total não as revele por subtração.
///
/// As linhas escondidas ficam sendo ao menos duas e somam 5 ou mais.
fn suppress_small(values: &[u64], hidden: &mut [bool]) {
    for (value, hide) in values.iter().zip(hidden.iter_mut()) {
        *hide |= *value > 0 && *value < K_ANONYMITY_THRESHOLD;
    }
    loop {
        let (count, sum) = values
            .iter()
            .zip(hidden.iter())
            .filter(|(value, hide)| **hide && **value > 0)
            .fold((0_u32, 0_u64), |(n, sum), (value, _)| (n + 1, sum + value));
        if count == 0 || (count >= 2 && sum >= K_ANONYMITY_THRESHOLD) {
            return;
        }
        let next = (0..values.len())
            .filter(|i| !hidden[*i] && values[*i] > 0)
            .min_by_key(|i| values[*i]);
        match next {
            Some(i) => hidden[i] = true,
            None => return,
        }
    }
}

/// Totais prontos para mostrar; `None` é uma contagem escondida.
struct Shown {
    label: String,
    key: Option<String>,
    events: Option<u64>,
    csap: Option<u64>,
    deaths: Option<u64>,
    days: Option<u64>,
    paid: Option<f64>,
}

fn show_rows(rows: Vec<(String, Option<String>, AggregateCounts)>, remote: bool) -> Vec<Shown> {
    let column = |f: fn(&AggregateCounts) -> u64| rows.iter().map(|r| f(&r.2)).collect::<Vec<_>>();
    let mut hidden = vec![false; rows.len()];
    if remote {
        suppress_small(&column(|c| c.events), &mut hidden);
    }
    let (mut csap, mut deaths) = (hidden.clone(), hidden.clone());
    if remote {
        suppress_small(&column(|c| c.csap), &mut csap);
        suppress_small(&column(|c| c.hospital_deaths), &mut deaths);
    }
    rows.into_iter()
        .enumerate()
        .map(|(i, (label, key, c))| Shown {
            label,
            key,
            events: (!hidden[i]).then_some(c.events),
            csap: (!csap[i]).then_some(c.csap),
            deaths: (!deaths[i]).then_some(c.hospital_deaths),
            days: (!hidden[i]).then_some(c.days),
            paid: (!hidden[i]).then_some(c.paid),
        })
        .collect()
}

/// `1234567` vira `1.234.567` em português e espanhol e `1,234,567` em inglês.
fn grouped(value: u64, locale: Locale) -> String {
    let separator = if locale == Locale::En { ',' } else { '.' };
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(separator);
        }
        out.push(c);
    }
    out
}

fn money(value: f64, locale: Locale) -> String {
    let text = format!("{value:.2}");
    let (whole, cents) = text.split_once('.').unwrap_or((&text, "00"));
    let decimal = if locale == Locale::En { '.' } else { ',' };
    let whole = whole
        .parse()
        .map_or_else(|_| whole.to_string(), |v| grouped(v, locale));
    format!("R$ {whole}{decimal}{cents}")
}

fn event_label(dataset: HealthDataset, locale: Locale) -> &'static str {
    match dataset {
        HealthDataset::Admissions => {
            translate(locale, "Internações", "Admissions", "Hospitalizaciones")
        }
        HealthDataset::Deaths => translate(locale, "Óbitos", "Deaths", "Defunciones"),
        HealthDataset::Births => {
            translate(locale, "Nascidos vivos", "Live births", "Nacidos vivos")
        }
    }
}

fn group_label(group: GroupBy, key: Option<&str>, locale: Locale) -> String {
    let Some(key) = key else {
        return translate(locale, "Não informado", "Not reported", "No informado").to_string();
    };
    match group {
        GroupBy::Municipality => match municipality_by_code(key) {
            Some(m) => format!("{}/{} ({key})", m.name, m.uf),
            None => key.to_string(),
        },
        GroupBy::CsapGroup => match key.parse().ok().and_then(CsapGroup::from_id) {
            Some(g) => format!("{key}. {}", g.name()),
            None => translate(locale, "Não CSAP", "Not CSAP", "No CSAP").to_string(),
        },
        GroupBy::Chapter => format!(
            "{} {key}",
            translate(locale, "Capítulo", "Chapter", "Capítulo")
        ),
        _ => key.to_string(),
    }
}

fn markdown(header: &str, rows: &[Shown], total: &Shown, query: &Query, locale: Locale) -> String {
    let admissions = query.dataset == HealthDataset::Admissions;
    let small = k_anonymity_label(locale);
    let number = |v: Option<u64>| v.map_or_else(|| small.to_string(), |v| grouped(v, locale));
    let mut columns = vec![header, event_label(query.dataset, locale)];
    if admissions {
        columns.extend([
            "CSAP",
            translate(locale, "Óbitos", "Deaths", "Defunciones"),
            translate(locale, "Dias", "Days", "Días"),
            translate(locale, "Valor pago", "Amount paid", "Valor pagado"),
        ]);
    }
    let mut out = format!("| {} |\n|", columns.join(" | "));
    out.push_str(" :--- |");
    out.push_str(&" ---: |".repeat(columns.len() - 1));
    out.push('\n');
    for row in rows.iter().chain([total]) {
        let mut cells = vec![row.label.clone(), number(row.events)];
        if admissions {
            cells.extend([
                number(row.csap),
                number(row.deaths),
                number(row.days),
                row.paid
                    .map_or_else(|| small.to_string(), |v| money(v, locale)),
            ]);
        }
        out.push_str(&format!("| {} |\n", cells.join(" | ")));
    }
    out
}

fn counts_json(row: &Shown, dataset: HealthDataset, locale: Locale) -> Value {
    let small = k_anonymity_label(locale);
    let number = |v: Option<u64>| v.map_or_else(|| json!(small), |v| json!(v));
    let mut out = json!({ "events": number(row.events) });
    if dataset == HealthDataset::Admissions
        && let Some(obj) = out.as_object_mut()
    {
        obj.insert("csap".into(), number(row.csap));
        obj.insert("hospital_deaths".into(), number(row.deaths));
        obj.insert("days".into(), number(row.days));
        obj.insert(
            "paid_brl".into(),
            row.paid
                .map_or_else(|| json!(small), |v| json!((v * 100.0).round() / 100.0)),
        );
    }
    out
}

/// Meses (competências) lidos, tirados do nome dos arquivos `RDufAAMM.dbc`.
fn months_read(uris: &[&str]) -> Vec<u8> {
    let mut months: Vec<u8> = uris
        .iter()
        .filter_map(|uri| {
            let stem = uri.rsplit('/').next()?.split('.').next()?;
            stem.get(stem.len().checked_sub(2)?..)?.parse().ok()
        })
        .collect();
    months.sort_unstable();
    months.dedup();
    months
}

/// O que é preciso saber para interpretar o número.
struct Caveats {
    last_month: Option<u8>,
    preliminary: bool,
    stale: Option<String>,
    undetermined: u64,
    suppressed: bool,
}

fn notes(query: &Query, caveats: &Caveats, remote: bool, locale: Locale) -> Vec<String> {
    let mut out = Vec::new();
    let mut add = |pt: String, en: String, es: String| {
        out.push(match locale {
            Locale::PtBr => pt,
            Locale::En => en,
            Locale::Es => es,
        });
    };
    let uf = query.uf;
    if query.dataset == HealthDataset::Admissions {
        add(
            format!(
                "Só internações pagas pelo SUS, em hospitais de {uf}. Moradores internados em outra UF não entram; o TabNet por residência os inclui e, por isso, pode dar mais."
            ),
            format!(
                "Only admissions paid by SUS, in hospitals located in {uf}. Residents admitted in another state are not included; TabNet by residence includes them, so it may show more."
            ),
            format!(
                "Solo hospitalizaciones pagadas por el SUS, en hospitales de {uf}. No incluye residentes hospitalizados en otro estado; TabNet por residencia los incluye y puede dar más."
            ),
        );
        add(
            "O período é o do processamento da conta, não o da internação. Internações não contam as continuações de longa permanência; valor, dias e óbitos contam.".into(),
            "The period is when the bill was processed, not when the patient was admitted. Admissions exclude long-stay continuation bills; amount, days and deaths include them.".into(),
            "El período es el del procesamiento de la cuenta, no el de la hospitalización. Las hospitalizaciones excluyen las continuaciones de larga estancia; valor, días y defunciones las incluyen.".into(),
        );
    } else {
        add(
            format!("Conta moradores de {uf}, onde quer que o evento tenha ocorrido."),
            format!("Counts residents of {uf}, wherever the event took place."),
            format!("Cuenta residentes de {uf}, dondequiera que haya ocurrido el evento."),
        );
    }
    if let Some(month) = caveats.last_month {
        add(
            format!(
                "ANO INCOMPLETO: publicado só até a competência {month:02}/{}.",
                query.year
            ),
            format!(
                "INCOMPLETE YEAR: published only up to {month:02}/{}.",
                query.year
            ),
            format!(
                "AÑO INCOMPLETO: publicado solo hasta {month:02}/{}.",
                query.year
            ),
        );
    }
    if caveats.preliminary {
        add(
            "Dados preliminares: ainda podem mudar.".into(),
            "Preliminary data: figures may still change.".into(),
            "Datos preliminares: aún pueden cambiar.".into(),
        );
    }
    if let Some(date) = &caveats.stale {
        add(
            format!("A fonte não respondeu; estes dados foram baixados em {date}."),
            format!("The source did not respond; these data were downloaded on {date}."),
            format!("La fuente no respondió; estos datos se descargaron el {date}."),
        );
    }
    if caveats.undetermined > 0 {
        let n = if should_suppress_k_anonymity(remote, caveats.undetermined) {
            k_anonymity_label(locale).to_string()
        } else {
            grouped(caveats.undetermined, locale)
        };
        add(
            format!("Registros fora da conta por falta de um campo usado no filtro: {n}."),
            format!("Records left out because a field used in the filter is missing: {n}."),
            format!("Registros excluidos por falta de un campo usado en el filtro: {n}."),
        );
    }
    if caveats.suppressed {
        add(
            "Contagens de 1 a 4 foram ocultadas, e às vezes outra junto, para que não se descubram por subtração.".into(),
            "Counts from 1 to 4 were hidden, sometimes with another one, so they cannot be found by subtraction.".into(),
            "Se ocultaron los recuentos de 1 a 4, a veces junto con otro, para que no se descubran por resta.".into(),
        );
    }
    out
}

/// Mensagem do erro. No modo remoto, não expõe caminhos do servidor.
fn public_error(error: &PortError, remote: bool) -> String {
    match error {
        PortError::CacheError(_) | PortError::IoError(_) if remote => {
            eprintln!("⚠ [BRHealth Aviso] {error}");
            "Internal storage error on the server.".to_string()
        }
        other => other.to_string(),
    }
}

pub(super) async fn tool_query_health_data(
    args: &Value,
    locale: Locale,
    explain_mode: ExplainMode,
    ctx: &ToolExecutionContext,
) -> ToolCallResult {
    let query = match Query::parse(args) {
        Ok(query) => query,
        Err((reason, details)) => return fail_closed(locale, &reason, details),
    };
    match run(&query, args, locale, explain_mode, ctx).await {
        Ok(result) => result,
        Err(error) => fail_closed(
            locale,
            &public_error(&error, ctx.remote_mode),
            json!({
                "source_id": query.dataset.source_id(),
                "uf": query.uf,
                "year": query.year,
                "month": query.month,
            }),
        ),
    }
}

async fn run(
    query: &Query,
    args: &Value,
    locale: Locale,
    explain_mode: ExplainMode,
    ctx: &ToolExecutionContext,
) -> Result<ToolCallResult, PortError> {
    let source_id = query.dataset.source_id();
    // Recusa um filtro que a base não tem antes de baixar o arquivo
    aggregate(&[], query.dataset, &query.filter, query.group)?;
    let data = ctx
        .data
        .fetch(source_id, query.uf, query.year, query.month)
        .await?;
    let counted = aggregate(&data.batches, query.dataset, &query.filter, query.group)?;
    let remote = ctx.remote_mode;

    let uris: Vec<&str> = data
        .manifest
        .sources
        .iter()
        .map(|s| s.uri.as_str())
        .collect();
    let months = if query.dataset == HealthDataset::Admissions {
        months_read(&uris)
    } else {
        Vec::new()
    };
    let preliminary = uris.iter().any(|uri| uri.to_uppercase().contains("PRELIM"));

    let mut rows: Vec<(String, Option<String>, AggregateCounts)> = Vec::new();
    let mut omitted = 0;
    if let Some(group) = query.group {
        let in_order = matches!(group, GroupBy::Month | GroupBy::AgeBand);
        let limit = if in_order { usize::MAX } else { query.limit };
        let mut others = AggregateCounts::default();
        for (i, (key, counts)) in counted.groups.into_iter().enumerate() {
            if i < limit || key.is_none() {
                rows.push((group_label(group, key.as_deref(), locale), key, counts));
            } else {
                omitted += 1;
                others.add(&counts);
            }
        }
        if omitted > 0 {
            let label = translate(locale, "Demais", "Others", "Otros");
            rows.push((format!("{label} ({omitted})"), None, others));
        }
    }
    let rows = show_rows(rows, remote);
    let total = show_rows(
        vec![(
            translate(locale, "Total", "Total", "Total").to_string(),
            None,
            counted.total.clone(),
        )],
        remote,
    )
    .remove(0);
    let suppressed = rows
        .iter()
        .chain([&total])
        .any(|r| r.events.is_none() || r.csap.is_none() || r.deaths.is_none());

    let caveats = Caveats {
        last_month: match (query.month, months.last()) {
            (None, Some(last)) if *last < 12 => Some(*last),
            _ => None,
        },
        preliminary,
        stale: match &data.data_freshness {
            DataFreshness::Fresh => None,
            DataFreshness::Stale { cached_at, .. } => {
                Some(cached_at.format("%Y-%m-%d").to_string())
            }
        },
        undetermined: counted.undetermined,
        suppressed,
    };
    let notes = notes(query, &caveats, remote, locale);

    let report = evaluate_guardrails(&GuardrailInput {
        total_rows: counted.rows_read,
        event_count: Some(counted.total.events),
        comparing_crude_rates: false,
        null_rates: BTreeMap::new(),
        biological_inconsistencies: 0,
        ill_defined_causes_pct: None,
        is_preliminary_year: preliminary,
        include_observational_disclaimer: false,
    });
    let alerts = visible_alerts(report.warnings, total.events.is_none());
    let (guardrails_json, guardrails_summary) = format_guardrails(&alerts, locale);

    let header = format!("{} — {}", query.place(), query.period());
    let table = markdown(&header, &rows, &total, query, locale);
    let events = total.events.map_or_else(
        || k_anonymity_label(locale).to_string(),
        |v| grouped(v, locale),
    );
    let summary = format!(
        "{}: {}, {}: {events}. {}",
        event_label(query.dataset, locale),
        query.place(),
        query.period(),
        notes.join(" ")
    );

    let mut filters = args.clone();
    if let Some(obj) = filters.as_object_mut() {
        for key in ["lang", "explain_mode"] {
            obj.remove(key);
        }
    }
    let undetermined = if should_suppress_k_anonymity(remote, counted.undetermined) {
        json!(k_anonymity_label(locale))
    } else {
        json!(counted.undetermined)
    };
    let result = json!({
        "source_id": source_id,
        "query": filters,
        "uf": query.uf,
        "municipality": query.municipality.map(|m| json!({ "code": m.code, "name": m.name, "uf": m.uf })),
        "year": query.year,
        "months_read": months,
        "incomplete_year": caveats.last_month.is_some(),
        "preliminary": preliminary,
        "stale_since": caveats.stale,
        "total": counts_json(&total, query.dataset, locale),
        "groups": rows.iter().map(|r| {
            let mut row = counts_json(r, query.dataset, locale);
            row["key"] = json!(r.key);
            row["label"] = json!(r.label);
            row
        }).collect::<Vec<_>>(),
        "groups_omitted": omitted,
        "records_read": counted.rows_read,
        "records_undetermined": undetermined,
        "k_anonymity_suppressed": suppressed,
        "notes": notes,
        "files": data.manifest.sources.iter().map(|s| json!({
            "uri": s.uri,
            "sha256": s.sha256_raw_payload,
            "size_bytes": s.size_bytes,
            "retrieved_at": s.retrieved_at.to_rfc3339(),
        })).collect::<Vec<_>>(),
    });

    let didactic = translate(
        locale,
        "1. O BRHealth baixou os arquivos listados em 'files' e guardou o SHA-256 de cada um. 2. Leu todos os registros e aplicou os filtros. 3. Contou os que restaram, sem estimar nada. Para repetir a conta, use o código abaixo.",
        "1. BRHealth downloaded the files listed in 'files' and recorded the SHA-256 of each one. 2. It read every record and applied the filters. 3. It counted what was left, without estimating anything. Use the code below to repeat the count.",
        "1. BRHealth descargó los archivos listados en 'files' y guardó el SHA-256 de cada uno. 2. Leyó todos los registros y aplicó los filtros. 3. Contó los restantes, sin estimar nada. Use el código siguiente para repetir el cálculo.",
    );
    let month = query
        .month
        .map_or(String::new(), |m| format!(" --month {m}"));
    let attribution = format!("DATASUS, {source_id}, {} {}", query.uf, query.period());

    Ok(finalize_verified_response(
        FinalizeParams {
            tool_name: "query_health_data",
            locale,
            explain_mode,
            source_attribution: &attribution,
            inputs_verified: true,
            result,
            verified_markdown_table: table,
            plain_explanation: summary,
            didactic_notes: Some(didactic.to_string()),
            equivalent_code: Some(json!({
                "cli": format!(
                    "brhealth fetch --source {source_id} --uf {} --year {}{month} -o dados.parquet",
                    query.uf, query.year
                )
            })),
            guardrails_json,
            guardrails_summary,
        },
        ctx,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn suppressed(values: &[u64]) -> Vec<bool> {
        let mut hidden = vec![false; values.len()];
        suppress_small(values, &mut hidden);
        hidden
    }

    #[test]
    fn one_small_count_hides_the_next_smallest_too() {
        assert_eq!(suppressed(&[100, 3, 20]), [false, true, true]);
        assert_eq!(suppressed(&[100, 20, 0]), [false, false, false]);
        // 1 + 1 = 2 revelaria as duas; uma terceira entra
        assert_eq!(suppressed(&[1, 1, 30, 40]), [true, true, true, false]);
        assert_eq!(suppressed(&[4, 4, 30]), [true, true, false]);
        assert_eq!(suppressed(&[2]), [true]);
    }

    #[test]
    fn numbers_follow_the_language() {
        assert_eq!(grouped(1_234_567, Locale::PtBr), "1.234.567");
        assert_eq!(grouped(999, Locale::En), "999");
        assert_eq!(money(3_547_361.84, Locale::PtBr), "R$ 3.547.361,84");
        assert_eq!(money(0.5, Locale::En), "R$ 0.50");
    }

    #[test]
    fn months_come_from_the_file_names() {
        let uris = ["ftp://x/RDAC2202.dbc", "ftp://x/RDAC2201.dbc", "sem-mes"];
        assert_eq!(months_read(&uris), [1, 2]);
    }

    #[test]
    fn municipality_by_name_or_code() {
        assert_eq!(
            find_municipality("campinas", None).map(|m| m.code),
            Ok("3509502")
        );
        assert_eq!(
            find_municipality("350950", None).map(|m| m.name),
            Ok("Campinas")
        );
        assert!(find_municipality("Bom Jesus", None).is_err_and(|(_, d)| d["options"].is_array()));
        assert!(find_municipality("9999999", None).is_err());
    }
}
