// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! # Recibo de cálculo
//!
//! Armazena em memória limitada (*bounded LRU/FIFO*) os resultados exatos calculados
//! pelo motor Rust e renderiza uma página HTML5 autocontida em `GET /receipt/{id}` para
//! conferência bit a bit sem qualquer intermediação do LLM.

use std::collections::{HashMap, VecDeque};
use std::fmt::Write as _;
use std::sync::RwLock;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Capacidade padrão máxima de recibos mantidos em memória no servidor MCP.
pub const DEFAULT_MAX_RECEIPTS: usize = 1024;

/// Registro imutável de um Recibo de Verificação Científica 1-Clique.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReceiptRecord {
    /// Identificador único do recibo (UUID v4).
    pub receipt_id: String,
    /// Carimbo temporal UTC (RFC 3339).
    pub created_at_utc: String,
    /// Nome da ferramenta MCP que gerou o cálculo.
    pub tool_name: String,
    /// Código BCP-47 do idioma utilizado (`pt-BR`, `en`, `es`).
    pub lang: String,
    /// Hash SHA-256 (hex minúsculo) do payload JSON exato calculado pelo Rust.
    pub sha256_payload: String,
    /// `true` quando os dados de entrada foram lidos da fonte pelo BRHealth.
    pub inputs_verified: bool,
    /// Atribuição da fonte / módulo determinístico do `brhealth-core`.
    pub source_attribution: String,
    /// Tabela Markdown verificada pré-renderizada pelo Rust.
    pub verified_markdown_table: String,
    /// Explicação em linguagem acessível gerada pelo Rust.
    pub plain_explanation: String,
    /// Lista resumida de alertas de guardrails acionados.
    pub guardrails_summary: Vec<String>,
    /// Payload JSON exato e formatado retornado pelo cálculo determinístico.
    pub payload_json: String,
    /// Indica se o cálculo foi executado em modo remoto (com $k$-anonimato LGPD).
    pub remote_mode: bool,
}

impl ReceiptRecord {
    /// Cria um novo registro de recibo calculando automaticamente o UUID v4,
    /// timestamp UTC e hash SHA-256 sobre o payload JSON canônico.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        tool_name: impl Into<String>,
        lang: impl Into<String>,
        source_attribution: impl Into<String>,
        verified_markdown_table: impl Into<String>,
        plain_explanation: impl Into<String>,
        guardrails_summary: Vec<String>,
        payload_json: String,
        remote_mode: bool,
    ) -> Self {
        let sha256_payload = compute_sha256_hex(payload_json.as_bytes());
        Self {
            receipt_id: Uuid::new_v4().to_string(),
            inputs_verified: false,
            created_at_utc: Utc::now().to_rfc3339(),
            tool_name: tool_name.into(),
            lang: lang.into(),
            sha256_payload,
            source_attribution: source_attribution.into(),
            verified_markdown_table: verified_markdown_table.into(),
            plain_explanation: plain_explanation.into(),
            guardrails_summary,
            payload_json,
            remote_mode,
        }
    }

    /// Caminho HTTP canônico do recibo no servidor `axum`.
    #[must_use]
    pub fn receipt_path(&self) -> String {
        format!("/receipt/{}", self.receipt_id)
    }

    /// Registra se os dados de entrada foram lidos da fonte pelo BRHealth.
    #[must_use]
    pub fn with_verified_inputs(mut self, verified: bool) -> Self {
        self.inputs_verified = verified;
        self
    }
}

#[derive(Debug, Default)]
struct ReceiptStoreInner {
    entries: HashMap<String, ReceiptRecord>,
    insertion_order: VecDeque<String>,
}

/// Armazenamento concorrente e limitado em memória para recibos de verificação.
#[derive(Debug)]
pub struct ReceiptStore {
    inner: RwLock<ReceiptStoreInner>,
    max_entries: usize,
}

impl Default for ReceiptStore {
    fn default() -> Self {
        Self::with_capacity(DEFAULT_MAX_RECEIPTS)
    }
}

impl ReceiptStore {
    /// Cria um armazenamento limitado a `max_entries` recibos (mínimo de 1).
    #[must_use]
    pub fn with_capacity(max_entries: usize) -> Self {
        let cap = max_entries.max(1);
        Self {
            inner: RwLock::new(ReceiptStoreInner {
                entries: HashMap::with_capacity(cap.min(256)),
                insertion_order: VecDeque::with_capacity(cap.min(256)),
            }),
            max_entries: cap,
        }
    }

    /// Insere um recibo no armazenamento, removendo o mais antigo caso o limite seja atingido.
    #[must_use]
    pub fn insert(&self, record: ReceiptRecord) -> String {
        let id = record.receipt_id.clone();
        let mut guard = self
            .inner
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        while guard.entries.len() >= self.max_entries {
            if let Some(oldest_id) = guard.insertion_order.pop_front() {
                guard.entries.remove(&oldest_id);
            } else {
                break;
            }
        }

        guard.insertion_order.push_back(id.clone());
        guard.entries.insert(id.clone(), record);
        id
    }

    /// Recupera um recibo pelo seu identificador único.
    #[must_use]
    pub fn get(&self, receipt_id: &str) -> Option<ReceiptRecord> {
        let guard = self
            .inner
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.entries.get(receipt_id).cloned()
    }

    /// Quantidade atual de recibos armazenados em memória.
    #[must_use]
    pub fn len(&self) -> usize {
        let guard = self
            .inner
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.entries.len()
    }

    /// Indica se não há recibos armazenados.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Calcula o digest SHA-256 em hexadecimal minúsculo (64 caracteres).
#[must_use]
pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(64);
    for byte in digest {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// Escapa caracteres especiais HTML para prevenir XSS no recibo renderizado.
#[must_use]
fn escape_html(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#x27;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

/// Renderiza o Recibo de Verificação 1-Clique em HTML5 autocontido (100% Rust, zero LLM).
#[must_use]
pub fn render_receipt_html(record: &ReceiptRecord) -> String {
    let id = escape_html(&record.receipt_id);
    let created = escape_html(&record.created_at_utc);
    let tool = escape_html(&record.tool_name);
    let lang = escape_html(&record.lang);
    let sha = escape_html(&record.sha256_payload);
    let source = escape_html(&record.source_attribution);
    let table = escape_html(&record.verified_markdown_table);
    let explanation = escape_html(&record.plain_explanation);
    let payload = escape_html(&record.payload_json);
    let mode_badge = if record.remote_mode {
        "Remote HTTP (LGPD k-anonymity k&ge;5)"
    } else {
        "Local stdio (Offline / LGPD)"
    };

    let scope = if record.inputs_verified {
        "BRHealth also read the input data from the official files listed in the payload, each with its SHA-256."
    } else {
        "This receipt covers <strong>the calculation only</strong>: the input values were supplied by the caller, and BRHealth did not check where they came from."
    };

    let guardrails_html = if record.guardrails_summary.is_empty() {
        "<p class=\"muted\">No guardrail alerts triggered.</p>".to_string()
    } else {
        let mut items = String::from("<ul>");
        for alert in &record.guardrails_summary {
            let _ = write!(items, "<li>{}</li>", escape_html(alert));
        }
        items.push_str("</ul>");
        items
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="{lang}">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>BRHealth Calculation Receipt — {id}</title>
  <style>
    body {{ font-family: system-ui, -apple-system, sans-serif; background: #f8fafc; color: #0f172a; margin: 0; padding: 2rem 1rem; }}
    .card {{ max-width: 920px; margin: 0 auto; background: #ffffff; border: 1px solid #cbd5e1; border-radius: 12px; padding: 1.75rem; box-shadow: 0 2px 8px rgba(15,23,42,0.06); }}
    .badge {{ display: inline-block; background: #0f766e; color: #ffffff; font-size: 0.78rem; font-weight: 600; padding: 0.25rem 0.65rem; border-radius: 999px; letter-spacing: 0.02em; }}
    .meta {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 0.75rem; margin: 1.25rem 0; padding: 1rem; background: #f1f5f9; border-radius: 8px; font-size: 0.9rem; }}
    .meta code {{ word-break: break-all; font-size: 0.82rem; color: #0f172a; }}
    pre {{ background: #0f172a; color: #e2e8f0; padding: 1rem; border-radius: 8px; overflow-x: auto; font-size: 0.85rem; line-height: 1.45; }}
    h1 {{ margin: 0.6rem 0 0.25rem; font-size: 1.45rem; }}
    h2 {{ margin: 1.4rem 0 0.5rem; font-size: 1.05rem; color: #0f766e; }}
    .muted {{ color: #475569; font-size: 0.9rem; }}
    footer {{ margin-top: 1.75rem; padding-top: 1rem; border-top: 1px solid #e2e8f0; font-size: 0.8rem; color: #64748b; }}
  </style>
</head>
<body>
  <main class="card">
    <span class="badge">BRHealth &bull; calculated in Rust, no LLM</span>
    <h1>Calculation Receipt</h1>
    <p class="muted"><code>brhealth-core</code> computed the numbers below; compare them with what the assistant told you. {scope}</p>

    <section class="meta">
      <div><strong>Receipt ID:</strong><br/><code>{id}</code></div>
      <div><strong>Timestamp (UTC):</strong><br/><code>{created}</code></div>
      <div><strong>Tool:</strong><br/><code>{tool}</code></div>
      <div><strong>Execution Mode:</strong><br/><code>{mode_badge}</code></div>
      <div><strong>Source / Engine:</strong><br/><code>{source}</code></div>
      <div><strong>SHA-256 (Exact Payload):</strong><br/><code>{sha}</code></div>
    </section>

    <h2>Plain-Language Summary ({lang})</h2>
    <p>{explanation}</p>

    <h2>Calculated Table</h2>
    <pre>{table}</pre>

    <h2>Biostatistical Guardrails</h2>
    {guardrails_html}

    <h2>Exact Computed JSON Payload</h2>
    <pre>{payload}</pre>

    <footer>
      Copyright &copy; 2024-2026 Marcel &lt;MarcelDevBr&gt; and BRHealth Contributors. Licensed under GNU AGPLv3 or commercial license.
    </footer>
  </main>
</body>
</html>"#
    )
}
