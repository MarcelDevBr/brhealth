# Diário de Bordo Científico — BRHealth (Mestrado & Doutorado)

> ⚠️ **Registro histórico (2026).** Descreve o processo de construção da versão 0.1.0 e não é atualizado. Números e funções citados podem não valer mais; veja [Decisões Metodológicas](../DECISOES_METODOLOGICAS.md) e o [CHANGELOG](https://github.com/MarcelDevBr/brhealth/blob/main/CHANGELOG.md).

> **Objetivo:** Registrar, de forma sistemática e auditável desde a Sprint 1, os dados empíricos do produto (benchmarks, métricas de qualidade, arquiteturas) e do processo de engenharia multi-agente *Human-in-the-Loop* (PO/Arquiteto + Agentes Especialistas + Gates Formais) para fundamentar dissertação, tese e artigos científicos.
>
> *Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.*

---

## 1. Trilhas de Publicação Planejadas

| Trilha | Foco Científico | Veículos Alvo (Qualis A1/A2) |
| :--- | :--- | :--- |
| **T1 — Software Paper** | Arquitetura Hexagonal DOD em Rust + Apache Arrow Zero-Copy + Descompressor `.dbc` nativo + Proveniência W3C PROV-O | JOSS, SoftwareX, Cadernos de Saúde Pública (CSP), RESS |
| **T2 — IA Determinística em Saúde** | Mitigação de alucinações de LLMs em epidemiologia via MCP determinístico, Guardrails Bioestatísticos e Recibo W3C PROV-O | JAMIA, JMIR Medical Informatics, JBI, CBIS (SBIS) |
| **T3 — Pesquisa Aplicada em Saúde** | Economia da Atenção Primária (`SISAB × SIH` — CSAP & ROI) e estudos interdisciplinares (ex.: Enfermagem/Feridas/TCP × DATASUS) | Revista de Saúde Pública, Ciência & Saúde Coletiva, Lancet Regional Health – Americas |
| **T4 — Engenharia de Software Multi-Agente** | Estudo empírico de desenvolvimento de software científico crítico com agentes autônomos + Human-in-the-Loop + Gates Formais | SBES, EMSE, ICSE/FSE/ASE (Agentic SE) |

---

## 2. Métricas Empíricas por Sprint (Processo & Produto)

| Sprint | Data | Agentes Executados | Intervenções do PO | Testes Adicionados | Falhas Capturadas pelo Gate (`clippy`/`test`/`proptest`) | Commit(s) | Trilha(s) |
| :--- | :--- | :--- | :-: | :-: | :--- | :---: | :---: |
| **Baseline (Pré-Sprint 1)** | 2026-12-12 | Auditoria completa do repositório + mapeamento de 8 concorrentes | Definição das 6 Frentes, Estratégia Superset, i18n (`PT/EN/ES`), Guardrails Anti-Alucinação, TCC/Educação e protocolo PO | — | Identificados 6 bugs P0 (transporte, cache `month`, mirror fallback, SHA-256 URL, DBF UTF-8 lossy, defaults fictícios) | `34b056b` | T1, T2, T4 |
| **Sprint 1** | 2026-12-13 | `core-hardening-agent`, `epi-guardrails-agent` (paralelo) | 1 aprovação inicial ("OK") + pedido de log de atividades por agente | **+48 testes** (38 domínio + 10 infra/integração; total 111 unit + 42 int + 23 doc em `core` + 5 CLI + 10 FFI + 2 JNI + 13 Python) | Gate integrado detectou sensibilidade de `test_python_cache_manager` ao estado pré-existente em `~/.brhealth/cache`; 0 avisos Clippy, 0 conflitos entre agentes | `97012e0` | T1, T2, T4 |
| **Sprint 2** | 2026-12-13 | `mcp-server-agent`, `sources-integrator-agent` (paralelo) | 1 aprovação inicial ("pode fazer") | **+18 testes** (7 integração MCP end-to-end + 6 decoders CSV/JSON + 5 golden/fail-closed; 6 crates 100% verdes) | Gate integrado capturou regressão cross-crate (`brhealth-python` esperava 26 fontes após inclusão de `datasus.sisab` = 27); 0 avisos Clippy, 0 conflitos entre agentes | `2f1c570` | T1, T2, T3, T4 |
| **Sprint 3** | 2026-12-13 | `dx-sql-r-agent`, `parquet-mirror-healthtech-agent` (paralelo) | 1 aprovação inicial ("continue") | **+35 testes** (14 unit/`proptest` + 9 doc em `supplementary`/`fhir` + 5 unit + 4 doc em `catalog` + 3 Python; total 36 doc-tests) | **1ª tentativa 100% verde** nos 6 crates; 0 avisos Clippy, 0 conflitos entre agentes | `559d2a7` | T1, T3, T4 |
| **Sprint 4** | 2026-12-13 | `internal-refactor-agent`, `benchmark-rival-agent` (paralelo) | 1 aprovação inicial ("continue") | **+5 grupos Criterion** + 2 harnesses reproduzíveis (`run_datasus_race.py`/`.R`); 21/21 Python+CLI inalterados após modularização | **1ª tentativa 100% verde** nos 6 crates; benchmarks reais coletados (503k linhas/s `.dbc`→Arrow, 568,55 MiB/s DBF→Arrow, 4,17 µs Cronbach+Spearman) | `a6df7b7` | T1, T4 |
| **Sprint 5** | 2026-12-13 | `epi-advanced-agent`, `scientific-qa-agent` (paralelo) | 1 aprovação ("continue todas as sprints até o final") | **+25 testes** (18 unit/`proptest` + 7 doc em `epidemiology`/`autocorrelation`; total 154 unit + 43 doc em `core`) + auditoria formal de 106 `.rs` (27.664 LOC) | Auditoria confirmou **0 `unwrap`/0 `expect`/0 `panic!` em produção** e 100% cabeçalhos AGPLv3; detectou 1 achado LOW (`QA-HEX-001` em `domain/registry.rs`) | `4adc513` | T1, T2, T3, T4 |
| **Sprint 6 (Final)** | 2026-12-13 | `linkage-lgpd-agent`, `studio-nocode-agent` (paralelo) | Executado automaticamente sob aprovação global do PO | **+14 testes** (10 unit/`proptest` + 4 doc em `linkage.rs`; total **164 unit + 47 doc** em `core`, + teste HTTP `GET /` Studio em `brhealth-mcp`) | **1ª tentativa 100% verde** nos 6 crates; **6/6 Sprints concluídas com 0 conflitos de arquivo entre agentes paralelos** | *Sprint 6* | T1, T2, T3, T4 |

---

## 3. Registro de Observações Metodológicas (Notas para Artigos)

### 2026-12-12 — Descoberta na Auditoria Inicial (Evidência para T1 e T2)
- A auditoria de código revelou uma classe silenciosa de risco científico: **defaults fictícios em adaptadores de dados** (ex.: coordenadas de São Paulo e timestamp fixo `2024-01-01` para valores ausentes no INMET; `Z00`/`R99` para CIDs ausentes; `RecordBatch::new_empty` silencioso em falhas de decodificação).
- **Decisão metodológica:** Instituir a regra de **Nulidade Estrita (Arrow Nullable)** + `DataQualityReport` obrigatório em todo lote, garantindo que ausências na fonte jamais virem dados sintéticos silenciosos.
