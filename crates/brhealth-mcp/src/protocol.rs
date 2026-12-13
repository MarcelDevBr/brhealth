// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Tipos canônicos de protocolo JSON-RPC 2.0 e MCP (`2025-03-26`).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Versão oficial do protocolo MCP suportada pelo `brhealth-mcp`.
pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";

/// Código JSON-RPC 2.0: erro de parsing JSON.
pub const JSONRPC_PARSE_ERROR: i32 = -32700;
/// Código JSON-RPC 2.0: requisição inválida.
pub const JSONRPC_INVALID_REQUEST: i32 = -32600;
/// Código JSON-RPC 2.0: método não encontrado.
pub const JSONRPC_METHOD_NOT_FOUND: i32 = -32601;
/// Código JSON-RPC 2.0: parâmetros inválidos.
pub const JSONRPC_INVALID_PARAMS: i32 = -32602;
/// Código JSON-RPC 2.0: erro interno do servidor.
pub const JSONRPC_INTERNAL_ERROR: i32 = -32603;

/// Requisição ou notificação JSON-RPC 2.0 recebida de um cliente MCP.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JsonRpcRequest {
    /// Versão JSON-RPC (esperado `"2.0"`).
    pub jsonrpc: String,
    /// Identificador da requisição (`None` indica notificação JSON-RPC sem resposta).
    #[serde(default)]
    pub id: Option<Value>,
    /// Nome do método MCP (ex.: `initialize`, `tools/list`, `tools/call`, `ping`).
    pub method: String,
    /// Parâmetros opcionais do método.
    #[serde(default)]
    pub params: Option<Value>,
}

/// Erro estruturado JSON-RPC 2.0.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JsonRpcError {
    /// Código numérico padrão JSON-RPC 2.0.
    pub code: i32,
    /// Mensagem diagnóstica legível.
    pub message: String,
    /// Metadados adicionais opcionais.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// Resposta JSON-RPC 2.0 emitida pelo servidor MCP.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct JsonRpcResponse {
    /// Versão JSON-RPC (`"2.0"`).
    pub jsonrpc: String,
    /// Identificador correlacionado com a requisição.
    pub id: Value,
    /// Resultado em caso de sucesso.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    /// Erro em caso de falha.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

impl JsonRpcResponse {
    /// Constrói uma resposta JSON-RPC 2.0 de sucesso.
    #[must_use]
    pub fn ok(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result: Some(result),
            error: None,
        }
    }

    /// Constrói uma resposta JSON-RPC 2.0 de erro.
    #[must_use]
    pub fn err(id: Value, code: i32, message: impl Into<String>, data: Option<Value>) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result: None,
            error: Some(JsonRpcError {
                code,
                message: message.into(),
                data,
            }),
        }
    }
}

/// Definição de uma ferramenta MCP com seu JSON Schema de entrada.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolDefinition {
    /// Identificador único da ferramenta.
    pub name: String,
    /// Descrição clara de propósito e garantias determinísticas para o LLM.
    pub description: String,
    /// JSON Schema Draft 2020-12 estritamente tipado dos argumentos.
    #[serde(rename = "inputSchema")]
    pub input_schema: Value,
}

/// Parâmetros da chamada `tools/call`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolCallParams {
    /// Nome da ferramenta a invocar.
    pub name: String,
    /// Objeto JSON de argumentos fornecidos pelo cliente MCP.
    #[serde(default = "default_empty_object")]
    pub arguments: Value,
}

fn default_empty_object() -> Value {
    json!({})
}

/// Item de conteúdo retornado por `tools/call`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ToolContent {
    /// Bloco textual (contendo o JSON estruturado determinístico).
    Text { text: String },
}

/// Resultado padronizado de `tools/call` no MCP `2025-03-26`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolCallResult {
    /// Conteúdo textual retornado ao modelo de linguagem.
    pub content: Vec<ToolContent>,
    /// Sinaliza se o resultado representa erro de execução.
    #[serde(rename = "isError", skip_serializing_if = "Option::is_none")]
    pub is_error: Option<bool>,
    /// Payload estruturado espelhando o JSON determinístico para clientes MCP 2025-03-26.
    #[serde(rename = "structuredContent", skip_serializing_if = "Option::is_none")]
    pub structured_content: Option<Value>,
}

impl ToolCallResult {
    /// Constrói um resultado MCP contendo tanto `content[0].text` quanto `structuredContent`.
    #[must_use]
    pub fn from_json(payload: Value, is_error: bool) -> Self {
        let text = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string());
        Self {
            content: vec![ToolContent::Text { text }],
            is_error: if is_error { Some(true) } else { None },
            structured_content: Some(payload),
        }
    }
}
