# Especificação Técnica — `crates/brhealth-mcp` (Servidor MCP Dual-Mode)

> **Objetivo:** Transformar o motor **BRHealth** em uma ferramenta de IA determinística, auditável e plug-and-play para **Google Gemini Web**, **ChatGPT Web**, **Claude Desktop**, **Antigravity**, **Cursor** e **Ollama local** — permitindo que médicos, enfermeiros e gestores pesquisem o SUS em português sem escrever código e sem alucinações numéricas.
>
> *Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.*  
> *Licenciado sob a GNU Affero General Public License v3 (AGPLv3) com opção de licenciamento comercial exclusivo.*

---

## 1. Arquitetura Unificada: 1 Núcleo (`brhealth-core`), Múltiplas Portas

O **MCP** não é um sistema separado da API — ambos consomem exatamente a mesma "cozinha" (`brhealth-core` + DataFusion + Guardrails + Cache Hive-Parquet), evitando qualquer duplicação de código. Em modo HTTP (`brhealth serve` / `brhealth mcp --http`), **um único binário Rust (`axum`)** expõe três portas integradas na mesma URL:

- **`POST /mcp`** — Protocolo **MCP (`Streamable HTTP`)** para **Google Gemini Web** e **ChatGPT Web** (`@BRHealth`);
- **`GET /api/v1/*`** — **API REST** para sites, dashboards, sistemas hospitalares e **`BRHealth Studio`**;
- **`GET /receipt/{id}`** — **Recibo de Auditoria 1-Clique** (HTML / `.xlsx` + manifesto W3C PROV-O) gerado 100% em Rust, sem passar pelo LLM.

```mermaid
flowchart LR
    subgraph "Uso Remoto (Zero Instalação — Mesmo Servidor Rust)"
        G["Google Gemini Web (@BRHealth)"] -->|HTTPS POST /mcp| HTTP["Servidor Unificado Rust (axum)"]
        C["ChatGPT Web (@BRHealth)"] -->|HTTPS POST /mcp| HTTP
        W["Apps / Dashboards / BRHealth Studio"] -->|HTTPS GET /api/v1| HTTP
        R["Recibo 1-Clique (HTML / Excel)"] -->|HTTPS GET /receipt/id| HTTP
    end

    subgraph "Uso Local (LGPD / Offline)"
        CL["Claude Desktop / Antigravity / Ollama"] -->|stdin/stdout| STDIO["brhealth mcp --stdio"]
    end

    HTTP --> CORE["brhealth-core + DataFusion SQL + Guardrails + i18n (PT/EN/ES)"]
    STDIO --> CORE
    CORE --> DATA["Cache Local Hive-Parquet / Espelho brhealth-data"]
```

| Modo | Comando | Quem Usa | Vantagem Principal |
| :--- | :--- | :--- | :--- |
| **Remoto (`Streamable HTTP`)** | `brhealth mcp --http 0.0.0.0:8080` | Médicos/enfermeiros no **Gemini Web** e **ChatGPT Web** | **Zero instalação:** só cola `https://mcp.brhealth.org/mcp` no chat e usa `@BRHealth`. |
| **Local (`stdio`)** | `brhealth mcp --stdio` | Pesquisadores, hospitais e secretarias (Claude, Antigravity, Ollama) | **100% offline / LGPD:** dados locais nunca saem da máquina. |

> [!IMPORTANT]
> **Requisito do Google Gemini Web:** O Gemini exige **Streamable HTTP** sobre **HTTPS com certificado TLS válido** (SSE legado não é aceito). Implementar `Streamable HTTP` nativamente em Rust (com `axum` ou `rmcp`) garante compatibilidade imediata tanto no **Gemini Web** quanto no **ChatGPT Web**.

---

## 2. As 6 Ferramentas (Tools) Determinísticas do `brhealth-mcp`

**Princípio de Segurança Científica & Multilíngue (`pt`, `en`, `es`):** O LLM nunca calcula taxas, somas ou classificações CID-10 "de cabeça", e as tools são **estritamente tipadas** (nada de SQL livre sujeito a erro de `JOIN`/`GROUP BY`). Todas as tools aceitam `"lang"?: "pt" | "en" | "es"` (padrão detectado pelo idioma da pergunta do usuário) e toda resposta traz:
1. `result` — Todos os números derivados já calculados e formatados pelo Rust + rótulos no idioma escolhido (`pt`, `en` ou `es`);
2. `verified_markdown_table` — Tabela Markdown pronta gerada pelo Rust (instruindo o LLM a reproduzi-la *verbatim*, sem alterar números);
3. `plain_explanation` — Explicação em 2 frases para quem não sabe estatística (em `pt`, `en` ou `es`), reforçando *associação ≠ causalidade* — com opção `"explain_mode": "didactic"` (Modo Educacional, que detalha passo a passo o porquê da escolha do teste/fórmula e oferece `equivalent_code` em Python/R/SQL comentado para quem quiser aprender programação no próprio ritmo);
4. `guardrails` — Alertas metodológicos automáticos (viés etário, $N < 20$, dados preliminares, causas mal definidas) e política *Fail-Closed* (`DATA_UNAVAILABLE`);
5. `verification_receipt` & `provenance` — Link/ID do **Recibo de Auditoria 1-Clique** (HTML/`.xlsx` gerado 100% em Rust, zero LLM no meio) + fonte oficial, $N$ analisado e hash **SHA-256** (W3C PROV-O).

### Tool 1: `list_sources`
- **Descrição para o LLM:** Lista todas as fontes de dados de saúde disponíveis (DATASUS, SISAB, IBGE, Clima, OMS), cobertura temporal e maturidade.
- **Entrada:** `{ "category"?: "clinical" | "vital" | "primary_care" | "socio" | "climate" | "global" }`

### Tool 2: `resolve_municipality`
- **Descrição para o LLM:** Resolve nome de cidade/UF (mesmo com erro de digitação ou sem acento) para o código IBGE oficial de 7 dígitos, região de saúde e população oficial por ano.
- **Entrada:** `{ "query": "Campinas, SP", "year"?: 2023 }`
- **Saída:** `{ "ibge_code": "3509502", "name": "Campinas", "uf": "SP", "population": 1139047, "health_region": "..." }`

### Tool 3: `search_cid10`
- **Descrição para o LLM:** Busca códigos CID-10 a partir de termos clínicos em português (ex.: *"asma"*, *"infarto"*, *"dengue"*, *"diabetes"*) e informa automaticamente se pertence à Lista Brasileira de **CSAP (Portaria MS/SAS 221/2008)**.
- **Entrada:** `{ "term": "asma", "limit"?: 10 }`

### Tool 4: `query_health_data`
- **Descrição para o LLM:** Executa consulta agregada determinística sobre fontes oficiais (SIM, SIH, SINASC, SINAN, SISAB, etc.) usando Apache DataFusion sobre o cache Parquet, retornando tabelas compactas já rotuladas em português (nunca despeja milhões de linhas cruas no contexto do LLM!).
- **Entrada:**
  ```json
  {
    "source": "datasus.sih",
    "uf": "SP",
    "municipality_ibge": "3509502",
    "years": [2020, 2021, 2022, 2023, 2024],
    "cid10_prefix": ["J45", "J46"],
    "age_min": 0,
    "age_max": 4,
    "only_csap": true,
    "group_by": ["year", "csap_group"],
    "metrics": ["count", "sum_cost_brl", "sum_bed_days"]
  }
  ```

### Tool 5: `compute_epidemiological_report`
- **Descrição para o LLM:** Calcula indicadores epidemiológicos e econômicos completos com **Piloto Automático Bioestatístico** (busca população automaticamente, aplica padronização OMS quando há comparação entre municípios e calcula IC 95%).
- **Entrada:**
  ```json
  {
    "indicator": "mortality_standardized" | "apvp" | "csap_economics" | "primary_care_roi",
    "jurisdictions": ["3509502", "3550308"],
    "years": [2022, 2023],
    "cid10_prefix": ["I"],
    "aps_investment_brl": 5000000.0
  }
  ```
- **Saída (exemplo resumido):**
  ```json
  {
    "metrics": {
      "crude_rate_per_100k": 142.3,
      "who_standardized_rate_per_100k": 118.7,
      "ci95_low": 112.4,
      "ci95_high": 125.1
    },
    "plain_explanation_pt": "Após ajustar pela diferença de idade entre as populações, o município apresentou 118,7 óbitos por 100 mil habitantes (IC 95%: 112,4 a 125,1).",
    "guardrails": [
      "Padronização Direta OMS aplicada automaticamente para evitar viés etário."
    ],
    "provenance": {
      "source": "datasus.sim",
      "sha256": "e3b0c442...",
      "standard": "W3C PROV-O"
    }
  }
  ```

### Tool 6: `export_research_bundle`
- **Descrição para o LLM:** Gera um pacote reproduzível pronto para artigo científico, TCC ou apresentação na Secretaria de Saúde (planilha `.xlsx`/`.csv`, gráfico `.svg`/`.png`, rascunho da seção de **Métodos** e manifesto **FAIR W3C PROV-O**).
- **Entrada:** `{ "analysis_id": "...", "format": "zip", "citation_style": "vancouver" | "abnt" }`

### Tool 7: `analyze_research_survey` *(Apoio a TCC / Iniciação Científica / Formulários)*
- **Descrição para o LLM:** Analisa dados primários de questionários locais (CSV/Excel de Google Forms, REDCap, escalas Likert e **Teoria do Comportamento Planejado - TCP**) de forma 100% determinística em Rust: escolhe automaticamente estatística paramétrica vs. não-paramétrica (teste de normalidade), calcula **Alfa de Cronbach**, correlações (**Spearman/Pearson**), testes de associação (**Qui-quadrado/Fisher/Mann-Whitney/Kruskal-Wallis**) e devolve `verified_markdown_table`, `plain_explanation` (`pt`/`en`/`es`) e **Recibo de Auditoria 1-Clique**, podendo cruzar o achado com indicadores públicos do DATASUS/IBGE.
- **Entrada:** `{ "dataset_path_or_id": "...", "analysis_type": "descriptive" | "cronbach" | "correlation" | "group_comparison", "variables": ["..."], "group_by"?: "...", "lang"?: "pt" | "en" | "es" }`

---

## 3. Como Conectar nos Principais Clientes de IA

### Google Gemini Web (`gemini.google.com`)
1. Hospede `brhealth mcp --http 0.0.0.0:8080` atrás de HTTPS (ex.: **Google Cloud Run** ou **Fly.io** com TLS automático → `https://mcp.brhealth.org/mcp`).
2. No Gemini Web, acesse **Configurações → Apps Conectados → Adicionar App Customizado**.
3. Cole a URL `https://mcp.brhealth.org/mcp` e salve.
4. No chat, digite `@BRHealth` seguido da sua pergunta em português.

### ChatGPT Web (`chatgpt.com`)
1. Acesse **Configurações → Conectores / Plugins → Adicionar MCP Customizado**.
2. Informe a URL `https://mcp.brhealth.org/mcp` (Streamable HTTP).
3. No chat, invoque `@BRHealth` com sua pergunta.

### Claude Desktop / Antigravity / Ollama (100% Local)
Adicione ao `mcp_config.json` (ou `claude_desktop_config.json`):
```json
{
  "mcpServers": {
    "brhealth": {
      "command": "brhealth",
      "args": ["mcp", "--stdio"]
    }
  }
}
```

---

## 4. Custo e Segurança na Hospedagem Pública (Modo Hobby)

- **Baixíssimo custo:** Um binário Rust em **Google Cloud Run** ou **Fly.io** consome ~40–80 MB de RAM e escala para **zero instâncias** quando ocioso (cabe facilmente no *free tier* enquanto for hobby!).
- **Segurança & LGPD:** O servidor público (`--http`) só consulta **microdados públicos desidentificados** (DATASUS/IBGE) e retorna apenas **agregações estatísticas** (nunca linhas individuais com risco de reidentificação em municípios pequenos — aplica $k$-anonimato conforme [`docs/LGPD_GOVERNANCE.md`](../LGPD_GOVERNANCE.md)).
- **Rate limiting e timeout:** Limitar consultas SQL a leitura pura (*read-only*), timeout de 15s e limite de linhas retornadas ao LLM para manter o servidor rápido e protegido.
