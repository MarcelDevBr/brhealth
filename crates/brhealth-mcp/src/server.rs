// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Servidor MCP Dual-Mode (`stdio` + Streamable HTTP `axum`)
//!
//! Implementa o ciclo de vida JSON-RPC 2.0 do protocolo MCP (`2025-03-26`) sobre:
//! - **stdio** (`run_stdio`) para uso local/offline (Claude Desktop, Antigravity, Ollama);
//! - **Streamable HTTP** (`build_router` + `run_http`) via `axum` para uso remoto
//!   (Google Gemini Web, ChatGPT Web), incluindo `GET /` (`BRHealth Studio` No-Code),
//!   `GET /api/v1/health` e `GET /receipt/{id}` (Recibo de Auditoria 1-Clique em HTML puro).

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::protocol::{
    JSONRPC_INVALID_PARAMS, JSONRPC_INVALID_REQUEST, JSONRPC_METHOD_NOT_FOUND, JSONRPC_PARSE_ERROR,
    JsonRpcRequest, JsonRpcResponse, MCP_PROTOCOL_VERSION, ToolCallParams,
};
use crate::receipt::{ReceiptStore, render_receipt_html};
use crate::tools::{ToolExecutionContext, dispatch_tool, tool_definitions};

/// Erros operacionais do servidor MCP.
#[derive(Debug, Error)]
pub enum McpServerError {
    /// Falha de entrada/saída (stdin/stdout ou bind de socket TCP).
    #[error("MCP server I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Falha de serialização JSON.
    #[error("MCP serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Estado compartilhado do servidor MCP.
#[derive(Debug, Clone)]
pub struct McpServerState {
    /// `true` em modo HTTP remoto (impõe $k$-anonimato LGPD); `false` em modo `stdio` local.
    pub remote_mode: bool,
    /// Armazenamento limitado em memória de Recibos de Auditoria 1-Clique.
    pub receipts: Arc<ReceiptStore>,
}

impl McpServerState {
    /// Cria um novo estado para modo local (`stdio`) ou remoto (`http`).
    #[must_use]
    pub fn new(remote_mode: bool) -> Self {
        Self {
            remote_mode,
            receipts: Arc::new(ReceiptStore::default()),
        }
    }

    /// Constrói o contexto de execução das ferramentas MCP.
    #[must_use]
    pub fn tool_context(&self) -> ToolExecutionContext {
        ToolExecutionContext {
            remote_mode: self.remote_mode,
            receipts: Arc::clone(&self.receipts),
        }
    }
}

/// Processa uma requisição JSON-RPC 2.0 do protocolo MCP (`2025-03-26`).
///
/// Retorna `None` para notificações JSON-RPC (sem `id`, ex.: `notifications/initialized`).
#[must_use]
pub fn handle_jsonrpc_request(
    state: &McpServerState,
    req: JsonRpcRequest,
) -> Option<JsonRpcResponse> {
    // Notificações JSON-RPC (sem campo id) não produzem resposta.
    if req.method == "notifications/initialized"
        || (req.id.is_none() && req.method.starts_with("notifications/"))
    {
        return None;
    }

    let id = req.id.unwrap_or(Value::Null);

    if req.jsonrpc != "2.0" {
        return Some(JsonRpcResponse::err(
            id,
            JSONRPC_INVALID_REQUEST,
            "Invalid JSON-RPC version; expected '2.0'.",
            None,
        ));
    }

    match req.method.as_str() {
        "initialize" => Some(JsonRpcResponse::ok(
            id,
            json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {
                    "tools": {
                        "listChanged": false
                    }
                },
                "serverInfo": {
                    "name": "brhealth-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                },
                "instructions": "BRHealth deterministic public health engine. Always render 'verified_markdown_table' verbatim, cite 'verification_receipt', and obey DATA_UNAVAILABLE fail-closed responses."
            }),
        )),
        "ping" => Some(JsonRpcResponse::ok(id, json!({}))),
        "tools/list" => Some(JsonRpcResponse::ok(
            id,
            json!({
                "tools": tool_definitions()
            }),
        )),
        "tools/call" => {
            let params_val = req.params.unwrap_or_else(|| json!({}));
            match serde_json::from_value::<ToolCallParams>(params_val) {
                Ok(call_params) => {
                    let ctx = state.tool_context();
                    let call_result =
                        dispatch_tool(&call_params.name, &call_params.arguments, &ctx);
                    match serde_json::to_value(call_result) {
                        Ok(val) => Some(JsonRpcResponse::ok(id, val)),
                        Err(err) => Some(JsonRpcResponse::err(
                            id,
                            JSONRPC_INVALID_PARAMS,
                            format!("Failed to serialize tool result: {err}"),
                            None,
                        )),
                    }
                }
                Err(err) => Some(JsonRpcResponse::err(
                    id,
                    JSONRPC_INVALID_PARAMS,
                    format!("Invalid tools/call parameters: {err}"),
                    None,
                )),
            }
        }
        other => Some(JsonRpcResponse::err(
            id,
            JSONRPC_METHOD_NOT_FOUND,
            format!("Method not found: '{other}'"),
            None,
        )),
    }
}

/// Executa o servidor MCP em modo `stdio` (linha-delimitada JSON-RPC 2.0, local/offline).
pub async fn run_stdio() -> Result<(), McpServerError> {
    let state = McpServerState::new(false);
    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut reader = BufReader::new(stdin);
    let mut line = String::new();

    loop {
        line.clear();
        let bytes_read = reader.read_line(&mut line).await?;
        if bytes_read == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let response_opt = match serde_json::from_str::<JsonRpcRequest>(trimmed) {
            Ok(req) => handle_jsonrpc_request(&state, req),
            Err(err) => Some(JsonRpcResponse::err(
                Value::Null,
                JSONRPC_PARSE_ERROR,
                format!("Parse error: {err}"),
                None,
            )),
        };

        if let Some(resp) = response_opt {
            let mut out = serde_json::to_string(&resp)?;
            out.push('\n');
            stdout.write_all(out.as_bytes()).await?;
            stdout.flush().await?;
        }
    }

    Ok(())
}

/// Interface Web No-Code `BRHealth Studio` embarcada em tempo de compilação (zero CDN / offline-first).
const STUDIO_HTML: &str = include_str!("studio.html");

/// Constrói o roteador HTTP `axum` unificado (`GET /`, `POST /mcp`, `GET /api/v1/health`, `GET /receipt/{id}`).
pub fn build_router(state: Arc<McpServerState>) -> Router {
    Router::new()
        .route("/", get(http_studio_handler))
        .route("/mcp", post(http_mcp_handler))
        .route("/api/v1/health", get(http_health_handler))
        .route("/receipt/{id}", get(http_receipt_handler))
        .with_state(state)
}

async fn http_studio_handler() -> Html<&'static str> {
    Html(STUDIO_HTML)
}

async fn http_mcp_handler(State(state): State<Arc<McpServerState>>, body: String) -> Response {
    match serde_json::from_str::<JsonRpcRequest>(&body) {
        Ok(req) => match handle_jsonrpc_request(&state, req) {
            Some(resp) => (StatusCode::OK, Json(resp)).into_response(),
            None => StatusCode::ACCEPTED.into_response(),
        },
        Err(err) => {
            let resp = JsonRpcResponse::err(
                Value::Null,
                JSONRPC_PARSE_ERROR,
                format!("Parse error: {err}"),
                None,
            );
            (StatusCode::BAD_REQUEST, Json(resp)).into_response()
        }
    }
}

async fn http_health_handler(State(state): State<Arc<McpServerState>>) -> impl IntoResponse {
    Json(json!({
        "status": "ok",
        "service": "brhealth-mcp",
        "version": env!("CARGO_PKG_VERSION"),
        "protocol_version": MCP_PROTOCOL_VERSION,
        "mode": if state.remote_mode { "remote_http" } else { "local_http" },
        "k_anonymity_enforced": state.remote_mode,
        "receipts_cached": state.receipts.len()
    }))
}

async fn http_receipt_handler(
    State(state): State<Arc<McpServerState>>,
    Path(id): Path<String>,
) -> Response {
    match state.receipts.get(&id) {
        Some(record) => (StatusCode::OK, Html(render_receipt_html(&record))).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Html(
                "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"/><title>Receipt Not Found</title></head>\
                 <body><h1>404 — Verification Receipt Not Found</h1><p>The requested receipt ID does not exist or has expired from the bounded in-memory cache.</p></body></html>"
                    .to_string(),
            ),
        )
            .into_response(),
    }
}

/// Inicia o servidor MCP Streamable HTTP (`axum`) no endereço especificado (ex.: `0.0.0.0:8080`).
pub async fn run_http(addr: &str) -> Result<(), McpServerError> {
    let state = Arc::new(McpServerState::new(true));
    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
