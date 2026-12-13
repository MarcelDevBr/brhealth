# Painel Executivo de Status — BRHealth (Visão PO / GP / Arquiteto / SM)

> **Propósito:** Painel único de controle para acompanhar, em 10 segundos, o que cada agente autônomo está planejando, executando, testando ou já entregou via commit/push — sem precisar ler código linha por linha.
>
> *Atualizado automaticamente pelos agentes ao propor plano, iniciar execução, encontrar bloqueio ou concluir push.*  
> *Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.*

---

## 1. Resumo da Sprint Atual

- **Sprint Ativa:** `Sprint 1 — Blindagem P0 & Fundação` *(pré-v1.0 — liberdade total de reinvenção)*
- **Objetivo de Produto (PO):** Eliminar todos os pontos fracos críticos de disponibilidade, cache, encoding e dados fictícios para deixar o núcleo 100% confiável antes de plugar o `brhealth-mcp` no Gemini/ChatGPT.
- **Status Geral:** 🔵 **Em Execução** *(2 agentes rodando em paralelo: `core-hardening-agent` e `epi-guardrails-agent`)*

---

## 2. Quadro de Status dos 9 Agentes Independentes

| # | Agente | Frente | Status | Tarefa Atual | Progresso | Bloqueios / Decisão Necessária | Último Commit |
| :-: | :--- | :--- | :---: | :--- | :-: | :--- | :---: |
| **1** | `core-hardening-agent` | Disponibilidade (P0) & Segurança | 🔵 Em Execução | Sprint 1: `MultiProtocolTransport`, cache `month` + filtros, mirror fallback, SHA-256 real + `pipeline_steps`, DBF CP1252, zero defaults fictícios | 10% | Nenhum | — |
| **2** | `sources-integrator-agent` | Disponibilidade & Fontes | ⚪ Ocioso | Decodificadores CSV/JSON + fontes reais + `SISAB/e-SUS` | 0% | Aguarda Sprint 1 (`MultiProtocolTransport`) | — |
| **3** | `epi-guardrails-agent` | Usabilidade & Inovação | 🔵 Em Execução | Sprint 1: `i18n.rs` (`PT/EN/ES`), `guardrails.rs` + `DataQualityReport`, IC 95% (Poisson/Byar), validadores CNS/CNES/CBO/CRM, `survey.rs` (TCC/Cronbach) | 10% | Nenhum (paralelo com Agente 1) | — |
| **4** | `mcp-server-agent` | IA (`Gemini`/`ChatGPT`) | ⚪ Ocioso | `crates/brhealth-mcp` unificado (`/mcp` + `/api/v1` + `/receipt/{id}`) | 0% | Aguarda Sprint 1 + `guardrails.rs` | — |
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
| 2026-12-12 | *Coordenador* | Plano Mestre (6 Frentes), Matriz Superset, Hub IA/MCP, Segurança & 9 Agentes em `docs/` | Docs | *(local)* |
