// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! `query_health_data` com arquivos reais do DATASUS guardados no repositório, sem rede.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use brhealth_core::SourceRegistry;
use brhealth_core::application::BRHealthApplicationService;
use brhealth_core::decoders::dbc::DbcDecompressor;
use brhealth_core::domain::ports::outbound::{PortError, TransportPort};
use brhealth_core::domain::source_spi::SourceExecutionContext;
use brhealth_core::infrastructure::state::MemorySyncState;
use brhealth_mcp::{DataAccess, McpServerState, dispatch_tool, render_receipt_html};
use serde_json::{Value, json};
use tempfile::TempDir;

const SIH_JAN: &str =
    "ftp://ftp.datasus.gov.br/dissemin/publicos/SIHSUS/200801_/Dados/RDAC2201.dbc";
const SIM: &str = "ftp://ftp.datasus.gov.br/dissemin/publicos/SIM/CID10/DORES/DOAC2022.dbc";

/// Entrega só os arquivos registrados; os demais "não existem" no servidor.
struct Files(HashMap<&'static str, Vec<u8>>);

#[async_trait::async_trait]
impl TransportPort for Files {
    async fn fetch_bytes(&self, uri: &str) -> Result<Vec<u8>, PortError> {
        self.0
            .get(uri)
            .cloned()
            .ok_or_else(|| PortError::ResourceNotFound(uri.to_string()))
    }
}

fn state(remote: bool) -> (McpServerState, TempDir) {
    let fixtures =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../brhealth-core/tests/fixtures/fontes");
    let read = |name: &str| std::fs::read(fixtures.join(name)).expect("fixture");
    let files = Files(HashMap::from([
        (SIH_JAN, read("RDAC2201.dbc")),
        (SIM, read("doac2022.dbc")),
    ]));
    let service = BRHealthApplicationService::new(
        Arc::new(SourceRegistry::standard()),
        Arc::new(SourceExecutionContext {
            transport: Arc::new(files),
            decompressor: Arc::new(DbcDecompressor::new().expect("descompressor")),
        }),
        Arc::new(MemorySyncState::new()),
    );
    let cache = tempfile::tempdir().expect("pasta temporária");
    let mut state = McpServerState::new(remote);
    state.data = Arc::new(DataAccess::with_service(
        service,
        cache.path().to_path_buf(),
    ));
    (state, cache)
}

async fn query(state: &McpServerState, args: Value) -> Value {
    dispatch_tool("query_health_data", &args, &state.tool_context())
        .await
        .structured_content
        .expect("structuredContent")
}

#[tokio::test]
async fn admissions_match_the_known_totals_of_the_file() {
    let (state, _cache) = state(false);
    let r = query(
        &state,
        json!({"dataset": "admissions", "uf": "AC", "year": 2022, "month": 1, "group_by": "csap_group"}),
    )
    .await;
    assert_eq!(r["status"], "OK", "{r:#}");
    let total = &r["result"]["total"];
    assert_eq!(r["result"]["records_read"], 3977);
    assert_eq!(total["hospital_deaths"], 210);
    assert_eq!(total["paid_brl"], 3_547_361.84);
    let sum: u64 = r["result"]["groups"]
        .as_array()
        .expect("grupos")
        .iter()
        .filter_map(|g| g["events"].as_u64())
        .sum();
    assert_eq!(Some(sum), total["events"].as_u64());
    assert_eq!(r["result"]["incomplete_year"], false);

    let file = &r["result"]["files"][0];
    assert_eq!(file["uri"], SIH_JAN);
    assert_eq!(file["sha256"].as_str().map(str::len), Some(64));
    assert_eq!(r["verification_receipt"]["inputs_verified"], true);
    let id = r["verification_receipt"]["receipt_id"]
        .as_str()
        .expect("id");
    let html = render_receipt_html(&state.receipts.get(id).expect("recibo"));
    assert!(html.contains("also read the input data"));
}

#[tokio::test]
async fn a_year_published_only_in_part_is_flagged() {
    let (state, _cache) = state(false);
    let r = query(
        &state,
        json!({"dataset": "admissions", "municipality": "Rio Branco", "uf": "AC", "year": 2022, "cid10": "J45-J46"}),
    )
    .await;
    assert_eq!(r["status"], "OK", "{r:#}");
    assert_eq!(r["result"]["months_read"], json!([1]));
    assert_eq!(r["result"]["incomplete_year"], true);
    assert_eq!(r["result"]["municipality"]["code"], "1200401");
    let text = r["plain_explanation"].as_str().expect("texto");
    assert!(text.contains("ANO INCOMPLETO"), "{text}");
}

#[tokio::test]
async fn deaths_by_sex_and_age() {
    let (state, _cache) = state(false);
    let all = query(
        &state,
        json!({"dataset": "deaths", "uf": "AC", "year": 2022, "group_by": "sex"}),
    )
    .await;
    assert_eq!(all["result"]["total"]["events"], 4159, "{all:#}");
    assert!(all["result"]["total"].get("paid_brl").is_none());
    let old = query(
        &state,
        json!({"dataset": "deaths", "uf": "AC", "year": 2022, "age_min": 80, "group_by": "age_band", "lang": "en"}),
    )
    .await;
    let groups = old["result"]["groups"].as_array().expect("grupos");
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0]["key"], "80+");
}

/// Valores contados nas colunas originais `SEXO`, `COD_IDADE` e `IDADE` do arquivo.
#[tokio::test]
async fn admissions_by_sex_and_age() {
    let (state, _cache) = state(false);
    for (filter, expected) in [
        (json!({"sex": "F"}), 2556),
        (json!({"sex": "M"}), 1421),
        (json!({"sex": "F", "age_min": 60, "age_max": 99}), 356),
        (json!({"age_min": 100}), 5),
    ] {
        let mut args = json!({"dataset": "admissions", "uf": "AC", "year": 2022, "month": 1});
        for (key, value) in filter.as_object().expect("filtro") {
            args[key] = value.clone();
        }
        let r = query(&state, args).await;
        assert_eq!(r["result"]["total"]["events"], expected, "{filter}: {r:#}");
    }
}

#[tokio::test]
async fn doubtful_requests_are_refused_instead_of_answered() {
    let (state, _cache) = state(false);
    for (args, expected) in [
        (
            json!({"dataset": "deaths", "uf": "AC", "year": 2022, "sexo": "F"}),
            "sexo",
        ),
        (
            json!({"dataset": "admissions", "uf": "AC", "year": 2022, "maternal_only": true}),
            "matern",
        ),
        (
            json!({"dataset": "deaths", "uf": "AC", "year": 2022, "month": 1}),
            "month",
        ),
        (
            json!({"dataset": "deaths", "uf": "SP", "municipality": "1200401", "year": 2022}),
            "AC",
        ),
        (
            json!({"dataset": "deaths", "municipality": "Bom Jesus", "year": 2022}),
            "More than one",
        ),
        (
            json!({"dataset": "deaths", "municipality": "Atlantida", "year": 2022}),
            "not in the official",
        ),
        (json!({"dataset": "deaths", "year": 2022}), "'uf'"),
        (
            json!({"dataset": "deaths", "uf": "AC", "year": 2022, "cid10": "asma"}),
            "asma",
        ),
        (
            json!({"dataset": "deaths", "uf": "AC", "year": 2022, "limit": 0}),
            "limit",
        ),
        (
            json!({"dataset": "deaths", "uf": "AC", "year": 1980}),
            "1980",
        ),
        (
            json!({"dataset": "births", "uf": "AC", "year": 2022}),
            "DNAC2022",
        ),
    ] {
        let r = query(&state, args.clone()).await;
        assert_eq!(r["status"], "DATA_UNAVAILABLE", "{args}");
        let reason = r["reason"].as_str().expect("motivo");
        assert!(reason.contains(expected), "{args}: {reason}");
    }
}

#[tokio::test]
async fn remote_mode_never_shows_counts_from_one_to_four() {
    let args = json!({"dataset": "admissions", "uf": "AC", "year": 2022, "month": 1, "group_by": "municipality", "limit": 100});
    let (local, _a) = state(false);
    let (remote, _b) = state(true);
    let exact = query(&local, args.clone()).await;
    let public = query(&remote, args).await;
    let small = |n: u64| (1..5).contains(&n);
    let groups = |r: &Value| r["result"]["groups"].as_array().expect("grupos").clone();

    assert!(
        groups(&exact)
            .iter()
            .any(|g| g["events"].as_u64().is_some_and(small))
    );
    assert_eq!(public["result"]["k_anonymity_suppressed"], true);
    for field in ["events", "csap", "hospital_deaths"] {
        let hidden: u64 = groups(&public)
            .iter()
            .zip(groups(&exact))
            .filter(|(p, _)| p[field].is_string())
            .filter_map(|(_, e)| e[field].as_u64())
            .sum();
        // O que se obtém subtraindo as linhas visíveis do total
        assert!(!small(hidden), "{field}: {hidden}");
        for g in groups(&public) {
            assert!(!g[field].as_u64().is_some_and(small), "{g}");
            assert!(g["events"].is_u64() || g["paid_brl"].is_string(), "{g}");
        }
    }

    let one = query(
        &remote,
        json!({"dataset": "deaths", "uf": "AC", "year": 2022, "maternal_only": true, "age_max": 19}),
    )
    .await;
    assert_eq!(one["status"], "OK");
    let total = &one["result"]["total"]["events"];
    assert!(
        total.is_string() || total == 0 || total.as_u64() >= Some(5),
        "{total}"
    );
}
