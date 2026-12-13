// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # `brhealth-mcp` — Servidor MCP Dual-Mode Determinístico e Auditável
//!
//! Expõe o motor analítico [`brhealth_core`] via **Model Context Protocol (MCP 2025-03-26)**
//! sobre **stdio** (uso local/offline LGPD) e **Streamable HTTP** (`axum`, uso remoto para
//! Google Gemini Web e ChatGPT Web), aplicando:
//!
//! 1. Cálculo 100% determinístico em Rust (zero matemática no LLM);
//! 2. Tabelas Markdown pré-renderizadas (`verified_markdown_table`) com instrução *verbatim*;
//! 3. Ferramentas estritamente tipadas por JSON Schema (sem SQL livre);
//! 4. Política *Fail-Closed* (`DATA_UNAVAILABLE`);
//! 5. Recibo de Auditoria 1-Clique em HTML puro (`GET /receipt/{id}`) com hash SHA-256 (W3C PROV-O);
//! 6. Guardrails bioestatísticos trilíngues (`pt`/`en`/`es`) e $k$-anonimato ($k \ge 5$) em modo remoto.

pub mod protocol;
pub mod receipt;
pub mod server;
pub mod tools;

pub use protocol::{
    JsonRpcError, JsonRpcRequest, JsonRpcResponse, MCP_PROTOCOL_VERSION, ToolCallParams,
    ToolCallResult, ToolContent, ToolDefinition,
};
pub use receipt::{ReceiptRecord, ReceiptStore, compute_sha256_hex, render_receipt_html};
pub use server::{
    McpServerError, McpServerState, build_router, handle_jsonrpc_request, run_http, run_stdio,
};
pub use tools::{ExplainMode, ToolExecutionContext, dispatch_tool, tool_definitions};
