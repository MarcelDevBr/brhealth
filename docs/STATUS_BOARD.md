# Painel Executivo de Status — BRHealth (Visão PO / GP / Arquiteto / SM)

> **Propósito:** Painel único de controle para acompanhar, em 10 segundos, o que cada agente autônomo está planejando, executando, testando ou já entregou via commit/push — sem precisar ler código linha por linha.
>
> *Atualizado automaticamente pelos agentes ao propor plano, iniciar execução, encontrar bloqueio ou concluir push.*  
> *Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.*

---

## 1. Resumo da Sprint Atual

- **Sprint Ativa:** `Sprint 1 — Blindagem P0 & Fundação` *(pré-v1.0 — liberdade total de reinvenção)*
- **Objetivo de Produto (PO):** Eliminar todos os pontos fracos críticos de disponibilidade, cache, encoding e dados fictícios + entregar i18n (`PT/EN/ES`), Guardrails Bioestatísticos, IC 95%, Validadores BR e módulo `survey.rs` (TCC/TCP).
- **Status Geral:** 🟢 **Sprint 1 Concluída (100%)** — Pronta para planejar a **Sprint 2** (`sources-integrator-agent` + `mcp-server-agent` ou `internal-refactor-agent`)!

---

## 2. Quadro de Status dos 9 Agentes Independentes

| # | Agente | Frente | Status | Tarefa Atual | Progresso | Bloqueios / Decisão Necessária | Último Commit |
| :-: | :--- | :--- | :---: | :--- | :-: | :--- | :---: |
| **1** | `core-hardening-agent` | Disponibilidade (P0) & Segurança | 🟢 Concluído | Sprint 1 entregue: `MultiProtocolTransport`, cache `month` + filtros, mirror fallback, SHA-256 real + `pipeline_steps`, DBF CP1252 | 100% | Nenhum | *Sprint 1* |
| **2** | `sources-integrator-agent` | Disponibilidade & Fontes | ⚪ Ocioso | Pronto para Sprint 2: decodificadores CSV/JSON + fontes reais + `SISAB/e-SUS` | 0% | Desbloqueado! | — |
| **3** | `epi-guardrails-agent` | Usabilidade & Inovação | 🟢 Concluído | Sprint 1 entregue: `i18n.rs` (`PT/EN/ES`), `guardrails.rs` + IC 95%, `validators.rs` (CNS/CNES/CBO/CRM/COREN), `survey.rs` (TCC/Cronbach) | 100% | Nenhum | *Sprint 1* |
| **4** | `mcp-server-agent` | IA (`Gemini`/`ChatGPT`) | ⚪ Ocioso | Pronto para Sprint 2/4: `crates/brhealth-mcp` unificado (`/mcp` + `/api/v1` + `/receipt/{id}`) | 0% | Desbloqueado! | — |
| **5** | `benchmark-rival-agent` | Desempenho | ⚪ Ocioso | Benchmark "Corrida do DATASUS" vs. `healthbR` / `PySUS` / `microdatasus` | 0% | Nenhum | — |
| **6** | `scientific-qa-agent` | Qualidade & Rigor | ⚪ Ocioso | Auditoria contínua (zero `unwrap`, Hexagonal DOD, LaTeX, `proptest`) | 0% | Nenhum | — |
| **7** | `dx-sql-r-agent` | Superset DX / SQL / R | ⚪ Ocioso | Apache DataFusion SQL, API 1-linha + 4 verbos, `labels=True`, `brhealth-r` | 0% | Aguarda Sprint 1 | — |
| **8** | `parquet-mirror-healthtech-agent` | Espelho & Comercial | ⚪ Ocioso | Espelho mensal `brhealth-data` (Parquet) + TUSS/TISS + FHIR/RNDS | 0% | Nenhum | — |
| **9** | `internal-refactor-agent` | Arquitetura Interna | ⚪ Ocioso | Modularizar `brhealth-python/src/lib.rs` e `brhealth-cli/src/main.rs` | 0% | Rodar sem conflito de edição nos mesmos arquivos | — |

**Legenda de Status:** ⚪ Ocioso · 🟠 Aguardando OK do PO · 🔵 Em Execução · 🧪 Testando · 🟢 Concluído (Push feito) · 🔴 Bloqueado

---

## 3. Decisões Arquiteturais Aprovadas (Visão Arquiteto)

| Data | Decisão (ADR) | Impacto |
| :--- | :--- | :--- |
| 2026-12-12 | **Liberdade Pré-v1.0:** Sem obrigação de retrocompatibilidade em `0.x`. | Permite refatorar e reinventar módulos sem dívida técnica. |
| 2026-12-12 | **Servidor Unificado Rust (`axum`):** `/mcp` + `/api/v1` + `/receipt/{id}` no mesmo binário. | Zero código duplicado entre API, Studio, ChatGPT Web e Gemini Web. |
| 2026-12-12 | **Zero Dados Inventados (`null` estrito + 6 Travas MCP):** Proibido defaults fictícios e cálculos no LLM. | Confiabilidade científica para artigos, TCCs e gestão do SUS. |
| 2026-12-12 | **Multilíngue Nativo (`PT-BR`, `EN`, `ES`):** `domain/i18n.rs` centralizado. | Alcance Brasil + América Latina (OPAS) + Global (OMS). |

---

## 4. Riscos & Bloqueios Ativos (Visão GP / Scrum Master)

- *(Nenhum bloqueio ativo no momento.)*

---

## 5. Log de Entregas Concluídas (Commits & Push)

| Data | Agente | Entrega | Gate (`fmt`/`clippy`/`test`) | Commit |
| :--- | :--- | :--- | :---: | :---: |
| 2026-12-12 | *Coordenador* | Plano Mestre (6 Frentes), Matriz Superset, Hub IA/MCP, Segurança & 9 Agentes em `docs/` | Docs | `34b056b` |
| 2026-12-13 | `core-hardening-agent` + `epi-guardrails-agent` | **Sprint 1:** Blindagem P0 (`MultiProtocolTransport`, cache `month`/filtros, mirror, SHA-256, CP1252) + Domínio (`i18n`, `guardrails` + IC 95%, `validators` CNS/CNES/CBO/CRM/COREN, `survey` TCC/Cronbach) | `fmt` ✅ `clippy` (0) ✅ `test` + `--doc` (100%) ✅ | `97012e0` |

---

## 6. Ponto de Retomada (Próxima Sessão)

- **Próxima Sprint Pronta para Aprovação (Martelo do PO):** **Sprint 2** em paralelo:
  1. **`mcp-server-agent`:** Criar `crates/brhealth-mcp` unificado (`/mcp` Streamable HTTP + `/api/v1` + `/receipt/{id}` + `--stdio`) para testar `@BRHealth` no **Google Gemini Web**, **ChatGPT Web** e **Claude Desktop** (incluindo Tool 7 `analyze_research_survey` para TCC/TCP).
  2. **`sources-integrator-agent`:** Decodificadores CSV/JSON reais + correção das fontes não-DATASUS (zero stubs silenciosos) + nova fonte **`datasus.sisab` (SISAB / e-SUS APS)** + golden fixtures em `test_each_source.rs`.
- **Como retomar em qualquer chat novo:** Basta dizer *"Leia `docs/STATUS_BOARD.md` e apresente o plano da Sprint 2 para eu bater o martelo."*
