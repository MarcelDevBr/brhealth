// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Testes de integração exaustivos do servidor MCP (`brhealth-mcp`).
//!
//! Cobre:
//! - Ciclo de vida MCP (`initialize`, `notifications/initialized`, `ping`, `tools/list`, `tools/call`)
//! - Todas as 6 ferramentas em `pt`, `en` e `es` + modo `didactic`
//! - Política *Fail-Closed* (`DATA_UNAVAILABLE`) para ano futuro, indicador inválido e parâmetros ausentes
//! - Supressão por $k$-anonimato LGPD ($1 \le N < 5$) em modo remoto (`remote_mode = true`)
//! - Roteador HTTP `axum` real (`GET /`, `POST /mcp`, `GET /api/v1/health`, `GET /receipt/{id}`)

use std::sync::Arc;

use serde_json::{Value, json};

use brhealth_mcp::{
    JsonRpcRequest, MCP_PROTOCOL_VERSION, McpServerState, ReceiptStore, build_router,
    handle_jsonrpc_request,
};

fn call_tool(state: &McpServerState, name: &str, arguments: Value) -> Value {
    let req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: Some(json!(1)),
        method: "tools/call".to_string(),
        params: Some(json!({
            "name": name,
            "arguments": arguments
        })),
    };
    let resp = handle_jsonrpc_request(state, req).expect("tools/call must return a response");
    assert!(
        resp.error.is_none(),
        "unexpected JSON-RPC error: {:?}",
        resp.error
    );
    let result = resp.result.expect("result must be present");
    result
        .get("structuredContent")
        .cloned()
        .expect("structuredContent must be present")
}

#[test]
fn test_mcp_lifecycle_initialize_ping_and_notifications() {
    let state = McpServerState::new(false);

    // 1. initialize
    let init_req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: Some(json!(1)),
        method: "initialize".to_string(),
        params: Some(json!({ "protocolVersion": MCP_PROTOCOL_VERSION })),
    };
    let init_resp = handle_jsonrpc_request(&state, init_req).expect("initialize response");
    let init_res = init_resp.result.expect("initialize result");
    assert_eq!(init_res["protocolVersion"], MCP_PROTOCOL_VERSION);
    assert_eq!(init_res["serverInfo"]["name"], "brhealth-mcp");

    // 2. notifications/initialized returns None (JSON-RPC notification)
    let notif_req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: None,
        method: "notifications/initialized".to_string(),
        params: None,
    };
    assert!(handle_jsonrpc_request(&state, notif_req).is_none());

    // 3. ping
    let ping_req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: Some(json!(2)),
        method: "ping".to_string(),
        params: None,
    };
    let ping_resp = handle_jsonrpc_request(&state, ping_req).expect("ping response");
    assert_eq!(ping_resp.result, Some(json!({})));
}

#[test]
fn test_tools_list_valid_json_schemas() {
    let state = McpServerState::new(false);
    let req = JsonRpcRequest {
        jsonrpc: "2.0".to_string(),
        id: Some(json!(10)),
        method: "tools/list".to_string(),
        params: None,
    };
    let resp = handle_jsonrpc_request(&state, req).expect("tools/list response");
    let tools = resp.result.expect("result")["tools"]
        .as_array()
        .expect("tools array")
        .clone();

    assert_eq!(tools.len(), 6);

    let expected_names = [
        "list_sources",
        "resolve_municipality",
        "classify_csap",
        "compute_epidemiological_report",
        "analyze_research_survey",
        "check_data_quality",
    ];
    for expected in expected_names {
        let tool = tools
            .iter()
            .find(|t| t["name"] == expected)
            .unwrap_or_else(|| panic!("missing tool {expected}"));
        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object");
        assert!(schema["properties"].is_object());
        assert!(schema["properties"]["lang"].is_object());
        assert!(schema["properties"]["explain_mode"].is_object());
    }
}

#[test]
fn test_all_tools_trilingual_pt_en_es_and_didactic_mode() {
    let state = McpServerState::new(false);

    for lang in ["pt", "en", "es"] {
        // 1. list_sources
        let src = call_tool(
            &state,
            "list_sources",
            json!({ "lang": lang, "explain_mode": "didactic" }),
        );
        assert_eq!(src["status"], "OK");
        assert!(src["result"]["total_sources"].as_u64().unwrap_or(0) > 0);
        assert!(
            src["verified_markdown_table"]
                .as_str()
                .unwrap_or("")
                .contains("|")
        );
        assert!(src["didactic_notes"].is_string());
        assert!(
            src["verification_receipt"]["sha256"]
                .as_str()
                .unwrap_or("")
                .len()
                == 64
        );

        // 2. resolve_municipality (IBGE + CNS + CNES + CBO + CRM + COREN)
        let mun = call_tool(
            &state,
            "resolve_municipality",
            json!({
                "ibge_code": "520210",
                "reference_year": 1985,
                "cns": "100000000000007",
                "cnes": "2077485",
                "cbo": "225125",
                "crm": "123456-SP",
                "coren": "COREN-SP 654321-ENF",
                "lang": lang
            }),
        );
        assert_eq!(mun["status"], "OK");
        assert_eq!(mun["result"]["ibge"]["reconciled_7_digits"], "1702107");
        assert_eq!(mun["result"]["health_identifiers"]["cns"]["valid"], true);
        assert_eq!(mun["result"]["health_identifiers"]["cnes"]["valid"], true);
        assert_eq!(
            mun["result"]["health_identifiers"]["cbo"]["family_4_digits"],
            "2251"
        );
        assert_eq!(mun["result"]["health_identifiers"]["crm"]["valid"], true);
        assert_eq!(mun["result"]["health_identifiers"]["coren"]["valid"], true);

        // 3. classify_csap (with biological inconsistency check)
        let csap = call_tool(
            &state,
            "classify_csap",
            json!({
                "cid10": "J45",
                "sex": "F",
                "age_years": 32,
                "lang": lang
            }),
        );
        assert_eq!(csap["status"], "OK");
        assert_eq!(csap["result"]["is_csap"], true);
        assert_eq!(csap["result"]["csap_group_id"], 7);
        assert_eq!(csap["result"]["biological_consistency"]["consistent"], true);
        assert_eq!(csap["result"]["cross_mapping"]["icd9"], "493");

        // 4. compute_epidemiological_report — APVP
        let apvp = call_tool(
            &state,
            "compute_epidemiological_report",
            json!({
                "indicator": "apvp",
                "year": 2023,
                "jurisdiction": "Campinas/SP",
                "ages": [10, 25, 40, 50, 55, 60, 72],
                "cutoff_age": 70,
                "population": 100000,
                "lang": lang,
                "explain_mode": "didactic"
            }),
        );
        assert_eq!(apvp["status"], "OK");
        assert_eq!(apvp["result"]["total_apvp"], 180);
        assert_eq!(apvp["result"]["premature_deaths"], 6);
        assert!(apvp["result"]["poisson_ci95"]["lower_95"].is_f64());
        assert!(apvp["guardrails"].as_array().is_some_and(|a| !a.is_empty()));
        assert!(apvp["equivalent_code"]["python"].is_string());

        // 5. compute_epidemiological_report — WHO standardized mortality
        let std_mort = call_tool(
            &state,
            "compute_epidemiological_report",
            json!({
                "indicator": "standardized_mortality",
                "year": 2023,
                "observed_deaths_by_age": [2, 1, 1, 2, 3, 3, 4, 5, 6, 8, 10, 12, 15, 20, 25, 30, 35, 40],
                "local_pop_by_age": [5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000, 5000],
                "lang": lang
            }),
        );
        assert_eq!(std_mort["status"], "OK");
        assert!(
            std_mort["result"]["who_standardized_rate_per_100k"]
                .as_f64()
                .unwrap_or(0.0)
                > 0.0
        );

        // 6. compute_epidemiological_report — Primary Care ROI
        let roi = call_tool(
            &state,
            "compute_epidemiological_report",
            json!({
                "indicator": "primary_care_roi",
                "year": 2024,
                "avoidable_cost_brl": 10000000.0,
                "investment_brl": 2000000.0,
                "attributable_fraction": 0.5,
                "lang": lang
            }),
        );
        assert_eq!(roi["status"], "OK");
        assert!((roi["result"]["roi_ratio"].as_f64().unwrap_or(0.0) - 1.5).abs() < 1e-9);

        // 7. analyze_research_survey — descriptive, cronbach_alpha, pearson, spearman
        let desc = call_tool(
            &state,
            "analyze_research_survey",
            json!({
                "analysis_type": "descriptive",
                "variable_name": "Atitude TCP",
                "values": [1.0, 2.0, 3.0, 4.0, 5.0],
                "lang": lang,
                "explain_mode": "didactic"
            }),
        );
        assert_eq!(desc["status"], "OK");
        assert!((desc["result"]["stats"]["mean"].as_f64().unwrap_or(0.0) - 3.0).abs() < 1e-9);

        let cronbach = call_tool(
            &state,
            "analyze_research_survey",
            json!({
                "analysis_type": "cronbach_alpha",
                "items": [
                    [1.0, 2.0, 3.0, 4.0, 5.0],
                    [1.0, 2.0, 3.0, 4.0, 5.0],
                    [2.0, 2.0, 3.0, 4.0, 5.0]
                ],
                "lang": lang
            }),
        );
        assert_eq!(cronbach["status"], "OK");
        assert!(
            cronbach["result"]["cronbach"]["alpha"]
                .as_f64()
                .unwrap_or(0.0)
                > 0.95
        );

        let spearman = call_tool(
            &state,
            "analyze_research_survey",
            json!({
                "analysis_type": "spearman",
                "x": [1.0, 2.0, 3.0, 4.0, 5.0],
                "y": [2.0, 4.0, 6.0, 8.0, 10.0],
                "lang": lang
            }),
        );
        assert_eq!(spearman["status"], "OK");
        assert!((spearman["result"]["coefficient"].as_f64().unwrap_or(0.0) - 1.0).abs() < 1e-9);

        // 8. check_data_quality
        let dq = call_tool(
            &state,
            "check_data_quality",
            json!({
                "total_rows": 15,
                "event_count": 15,
                "population": 50000,
                "year": 2025,
                "comparing_crude_rates": true,
                "ill_defined_causes_pct": 14.5,
                "null_rates": { "RACACOR": 0.25 },
                "lang": lang
            }),
        );
        assert_eq!(dq["status"], "OK");
        assert!(dq["guardrails"].as_array().is_some_and(|a| a.len() >= 5));
    }
}

#[test]
fn test_fail_closed_data_unavailable_policy() {
    let state = McpServerState::new(false);

    // Future year (> 2026) must fail closed
    let future_year = call_tool(
        &state,
        "compute_epidemiological_report",
        json!({
            "indicator": "apvp",
            "year": 2027,
            "ages": [30, 40],
            "lang": "pt"
        }),
    );
    assert_eq!(future_year["status"], "DATA_UNAVAILABLE");
    assert!(
        future_year["instruction_for_assistant"]
            .as_str()
            .unwrap_or("")
            .contains("PROIBIDO")
    );

    // Invalid indicator must fail closed
    let invalid_ind = call_tool(
        &state,
        "compute_epidemiological_report",
        json!({
            "indicator": "made_up_metric",
            "lang": "en"
        }),
    );
    assert_eq!(invalid_ind["status"], "DATA_UNAVAILABLE");
    assert!(
        invalid_ind["instruction_for_assistant"]
            .as_str()
            .unwrap_or("")
            .contains("STRICTLY FORBIDDEN")
    );

    // Missing required parameter must fail closed
    let missing_ages = call_tool(
        &state,
        "compute_epidemiological_report",
        json!({
            "indicator": "apvp",
            "lang": "es"
        }),
    );
    assert_eq!(missing_ages["status"], "DATA_UNAVAILABLE");
    assert!(
        missing_ages["instruction_for_assistant"]
            .as_str()
            .unwrap_or("")
            .contains("PROHIBIDO")
    );
}

#[test]
fn test_k_anonymity_suppression_in_remote_mode() {
    let remote_state = McpServerState::new(true);
    let local_state = McpServerState::new(false);

    let args = json!({
        "indicator": "apvp",
        "year": 2023,
        "ages": [30, 45, 50], // 3 premature deaths (< 5)
        "population": 10000,
        "lang": "pt"
    });

    // Remote mode suppresses counts 1..=4
    let remote_res = call_tool(
        &remote_state,
        "compute_epidemiological_report",
        args.clone(),
    );
    assert_eq!(remote_res["status"], "OK");
    assert_eq!(remote_res["result"]["k_anonymity_suppressed"], true);
    assert_eq!(
        remote_res["result"]["premature_deaths"],
        "< 5 (suprimido por LGPD)"
    );
    assert!(
        remote_res["verified_markdown_table"]
            .as_str()
            .unwrap_or("")
            .contains("< 5 (suprimido por LGPD)")
    );

    // Local stdio mode preserves exact counts
    let local_res = call_tool(&local_state, "compute_epidemiological_report", args);
    assert_eq!(local_res["status"], "OK");
    assert_eq!(local_res["result"]["k_anonymity_suppressed"], false);
    assert_eq!(local_res["result"]["premature_deaths"], 3);
}

#[test]
fn test_receipt_store_bounded_eviction() {
    let store = ReceiptStore::with_capacity(2);
    let r1 = brhealth_mcp::ReceiptRecord::new(
        "t1",
        "pt-BR",
        "src",
        "|a|",
        "p1",
        vec![],
        "{}".into(),
        false,
    );
    let r2 = brhealth_mcp::ReceiptRecord::new(
        "t2",
        "pt-BR",
        "src",
        "|b|",
        "p2",
        vec![],
        "{}".into(),
        false,
    );
    let r3 = brhealth_mcp::ReceiptRecord::new(
        "t3",
        "pt-BR",
        "src",
        "|c|",
        "p3",
        vec![],
        "{}".into(),
        false,
    );
    let id1 = store.insert(r1);
    let id2 = store.insert(r2);
    let id3 = store.insert(r3);
    assert_eq!(store.len(), 2);
    assert!(store.get(&id1).is_none());
    assert!(store.get(&id2).is_some());
    assert!(store.get(&id3).is_some());
}

#[tokio::test]
async fn test_http_router_mcp_health_and_receipt_end_to_end() {
    let state = Arc::new(McpServerState::new(true));
    let app = build_router(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind ephemeral port");
    let addr = listener.local_addr().expect("local addr");

    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let client = reqwest::Client::new();
    let base = format!("http://{addr}");

    // 1. GET /api/v1/health
    let health_resp = client
        .get(format!("{base}/api/v1/health"))
        .send()
        .await
        .expect("health request");
    assert_eq!(health_resp.status(), reqwest::StatusCode::OK);
    let health_json: Value =
        serde_json::from_str(&health_resp.text().await.expect("body")).expect("valid health json");
    assert_eq!(health_json["status"], "ok");
    assert_eq!(health_json["protocol_version"], MCP_PROTOCOL_VERSION);
    assert_eq!(health_json["k_anonymity_enforced"], true);

    // 2. POST /mcp -> tools/call (compute_epidemiological_report with >= 5 events)
    let mcp_req = json!({
        "jsonrpc": "2.0",
        "id": 42,
        "method": "tools/call",
        "params": {
            "name": "compute_epidemiological_report",
            "arguments": {
                "indicator": "apvp",
                "year": 2023,
                "jurisdiction": "São Paulo/SP",
                "ages": [20, 30, 40, 50, 60, 65],
                "cutoff_age": 70,
                "population": 100000,
                "lang": "en"
            }
        }
    });
    let mcp_resp = client
        .post(format!("{base}/mcp"))
        .header("content-type", "application/json")
        .body(mcp_req.to_string())
        .send()
        .await
        .expect("mcp request");
    assert_eq!(mcp_resp.status(), reqwest::StatusCode::OK);
    let mcp_json: Value =
        serde_json::from_str(&mcp_resp.text().await.expect("body")).expect("valid mcp json");
    let structured = &mcp_json["result"]["structuredContent"];
    assert_eq!(structured["status"], "OK");
    assert_eq!(structured["result"]["total_apvp"], 155);

    let receipt_path = structured["verification_receipt"]["receipt_path"]
        .as_str()
        .expect("receipt_path");
    let sha256 = structured["verification_receipt"]["sha256"]
        .as_str()
        .expect("sha256");

    // 3. GET /receipt/{id} -> 200 HTML containing exact numbers and SHA-256
    let receipt_resp = client
        .get(format!("{base}{receipt_path}"))
        .send()
        .await
        .expect("receipt request");
    assert_eq!(receipt_resp.status(), reqwest::StatusCode::OK);
    let html = receipt_resp.text().await.expect("receipt html");
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains(sha256));
    assert!(html.contains("155"));
    assert!(html.contains("W3C PROV-O"));

    // 4. Unknown receipt -> 404
    let missing_resp = client
        .get(format!("{base}/receipt/nonexistent-id"))
        .send()
        .await
        .expect("missing receipt request");
    assert_eq!(missing_resp.status(), reqwest::StatusCode::NOT_FOUND);

    // 5. GET / -> 200 text/html serving BRHealth Studio No-Code UI
    let studio_resp = client
        .get(format!("{base}/"))
        .send()
        .await
        .expect("studio request");
    assert_eq!(studio_resp.status(), reqwest::StatusCode::OK);
    let content_type = studio_resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        content_type.contains("text/html"),
        "expected text/html content-type, got: {content_type}"
    );
    let studio_html = studio_resp.text().await.expect("studio html body");
    assert!(studio_html.contains("<!DOCTYPE html>"));
    assert!(studio_html.contains("BRHealth Studio"));
    assert!(studio_html.contains("/mcp"));

    server_handle.abort();
}
