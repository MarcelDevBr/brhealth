<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Relatório Formal de Auditoria Científica e de Engenharia de Software (QA Audit Report) — BRHealth

> ⚠️ **Registro histórico (dezembro de 2026).** Uma revisão posterior encontrou erros em módulos dados aqui como concluídos. O estado atual está em [Decisões Metodológicas](../DECISOES_METODOLOGICAS.md) e no [CHANGELOG](https://github.com/MarcelDevBr/brhealth/blob/main/CHANGELOG.md).

> **Escopo:** Auditoria estática formal dos **6 crates do workspace Rust** (`brhealth-core`, `brhealth-ffi`, `brhealth-python`, `brhealth-jni`, `brhealth-cli`, `brhealth-mcp`) no snapshot do commit `a6df7b7` (`2026-12-13`, Sprint 5 pré-v1.0).  
> **Evidência Empírica para Publicação:** Trilha **T1** (*Software Paper* — JOSS / SoftwareX / CSP / RESS) e Trilha **T4** (*Agentic Software Engineering* — SBES / EMSE / ICSE).  
> **Metodologia:** Inspeção determinística automatizada via análise sintática de arquivos-fonte (`crates/*/src/**/*.rs` e `crates/*/tests/**/*.rs`), separando estritamente código de produção de blocos `#[cfg(test)]` e comentários de documentação. Nenhum número foi estimado ou extrapolado.

---

## 1. Sumário Executivo e Matriz de Conformidade

| Dimensão Auditada | Critério Obrigatório (`AGENTS.md`) | Resultado Verificado | Status |
| :--- | :--- | :--- | :---: |
| **1. Zero `.unwrap()` / `.expect()` em Produção** | 0 ocorrências em `src/` fora de `#[cfg(test)]` nos 6 crates | **0 / 106 arquivos** (27.664 LOC; 0 `panic!`/`todo!`/`unimplemented!`) | ✅ **100% Conforme** |
| **2. Pureza Hexagonal DOD (`domain/`)** | Zero I/O (`tokio`, `std::fs`, `reqwest`, `std::net`, `std::process`, `std::env`) | **29 / 30 arquivos (96,7%)** puros; 1 achado de baixa severidade (`domain/registry.rs`, 2 chamadas `std::fs`) | ⚠️ **Conformidade Parcial (1 Achado LOW)** |
| **3. Cabeçalhos AGPLv3 & Copyright Perpétuo** | Aviso `Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.` em 100% de `src/` | **106 / 106 arquivos (100,0%)** conformes | ✅ **100% Conforme** |
| **4. Rigor Matemático (LaTeX) & `proptest`** | Equações formais em LaTeX e *property-based testing* em `domain/{analytics,spatial,transforms}/` | **LaTeX:** 11/15 módulos (100% em `analytics/`); **`proptest!`:** 6/15 módulos (+2 em `blast/` e `i18n.rs` = 8 suítes totais) | 🟡 **Forte em `analytics/`, lacunas pontuais em `spatial/` e `mortality.rs`** |
| **5. Pirâmide de Testes (Inventário Estático)** | Testes unitários, integração, doc-tests e propriedades | **144** unitários + **75** integração + **36** doc-tests + **8** suítes `proptest!` | ✅ **Robusto** |

> **Nota sobre Escopo do Workspace:** O diretório `crates/brhealth-r/` (binding R via `extendr`) existe como pacote R independente fora de `[workspace.members]` do `Cargo.toml` raiz e é documentado no [Catálogo Vivo das 27 Bases](../CATALOGO_BASES.md).

---

## 2. Auditoria Dimensão 1: Ausência de `.unwrap()`, `.expect()` e Pânicos em Produção

A política de engenharia do BRHealth proíbe estritamente `.unwrap()`, `.expect()`, `panic!`, `todo!`, `unimplemented!` e `.unwrap_unchecked()` em código de produção (`src/`), exigindo propagação tipada via `Result<T, PortError>` (ou exceções tipadas nas bordas FFI/Python/JNI). Ocorrências são permitidas exclusivamente dentro de blocos `#[cfg(test)]` e doc-tests ilustrativos.

### 2.1 Resultados por Crate (6 Crates do Workspace)

| Crate | Arquivos `.rs` (`src/`) | Linhas de Código (LOC) | `.unwrap()` (Prod) | `.expect()` (Prod) | `panic!` / `todo!` / `unimplemented!` (Prod) | Status |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `brhealth-core` | 90 | 21.244 | **0** | **0** | **0** | ✅ Limpo |
| `brhealth-mcp` | 5 | 3.022 | **0** | **0** | **0** | ✅ Limpo |
| `brhealth-python` | 5 | 1.932 | **0** | **0** | **0** | ✅ Limpo |
| `brhealth-cli` | 3 | 805 | **0** | **0** | **0** | ✅ Limpo |
| `brhealth-ffi` | 2 | 488 | **0** | **0** | **0** | ✅ Limpo |
| `brhealth-jni` | 1 | 173 | **0** | **0** | **0** | ✅ Limpo |
| **Total Workspace** | **106** | **27.664** | **0** | **0** | **0** | ✅ **100% Limpo** |

- **Exceções verificadas em testes:** Foram contabilizadas **239** chamadas `.unwrap()` / `.expect()` estritamente confinadas a blocos `#[cfg(test)]`, em total conformidade com a diretriz.
- **Implicação científica (T1/T4):** Mesmo após 4 sprints de desenvolvimento multi-agente paralelo (com refatoração SRP em `brhealth-python` e `brhealth-cli` e adição do servidor MCP unificado), o índice de violações de *panic-safety* em produção manteve-se em **0,00 violações / kLOC**.

---

## 3. Auditoria Dimensão 2: Pureza Arquitetural Hexagonal DOD (`crates/brhealth-core/src/domain/`)

Foi executada varredura exaustiva nos **30 arquivos `.rs`** sob `crates/brhealth-core/src/domain/` em busca de dependências ou chamadas de I/O, rede, ambiente ou runtime assíncrono concreto (`tokio`, `std::fs`, `reqwest`, `std::net`, `std::process`, `std::env`) em código de produção.

### 3.1 Resultado por Submódulo de Domínio

| Submódulo / Arquivo | Arquivos | `tokio` | `std::fs` | `reqwest` / `std::net` | `std::process` / `std::env` | Classificação |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `domain/analytics/*` (`csap`, `guardrails`, `mortality`, `survey`, `mod`) | 5 | 0 | 0 | 0 | 0 | ✅ 100% Puro |
| `domain/spatial/*` (`h3`, `join`, `s2`, `mod`) | 4 | 0 | 0 | 0 | 0 | ✅ 100% Puro |
| `domain/transforms/*` (`fhir`, `ibge`, `ontology`, `pharmacy`, `pipeline`, `sigtap`, `supplementary`, `validators`, `mod`) | 9 | 0 | 0 | 0 | 0 | ✅ 100% Puro |
| `domain/ports/*` (`inbound`, `outbound`, `mod`) | 3 | 0 | 0 | 0 | 0 | ✅ 100% Puro |
| `domain/application.rs` *(Application Service)* | 1 | 0 | 0 | 0 | 0 | ✅ 100% Puro (orquestra apenas traits/ports) |
| `domain/catalog.rs`, `domain/i18n.rs`, `domain/provenance.rs`, `domain/schema.rs`, `domain/source_spi.rs`, `domain/declarative.rs`, `domain/mod.rs` | 7 | 0 | 0 | 0 | 0 | ✅ 100% Puro |
| `domain/registry.rs` | 1 | 0 | **2** | 0 | 0 | ⚠️ **Achado LOW** |
| **Total `domain/`** | **30** | **0** | **2** | **0** | **0** | **29/30 (96,7%) Puros** |

### 3.2 Detalhamento do Achado Arquitetural (`QA-HEX-001`)

- **Severidade:** Baixa (`LOW`) — não afeta módulos analíticos, matemáticos, espaciais, semânticos ou de transformação, que permanecem **100% livres de I/O**.
- **Localização:** [`crates/brhealth-core/src/domain/registry.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/registry.rs#L77-L128)
  - Linha 82 (`register_declarative_yaml_file`): `std::fs::read_to_string(path)`
  - Linha 102 (`load_declarative_sources_from_dir`): `std::fs::read_dir(path)`
- **Causa Raiz:** Métodos de conveniência para leitura de arquivos YAML declarativos de fontes diretamente no `SourceRegistry`.
- **Recomendação Pré-v1.0:** Manter `register_declarative_yaml_str(&mut self, yaml_content: &str)` no núcleo do domínio e mover a leitura de sistema de arquivos (`read_to_string` / `read_dir`) para um adaptador em `infrastructure/` (ex.: `infrastructure::config::DeclarativeYamlLoader`), atingindo **30/30 (100%)** de pureza hexagonal estrita em `domain/`.

---

## 4. Auditoria Dimensão 3: Licenciamento AGPLv3 e Direitos Autorais Perpétuos

Verificou-se a presença literal do aviso obrigatório nos primeiros 10 cabeçalhos de cada arquivo `.rs` em `src/`:

```text
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
```

| Crate | Arquivos Auditados | Conformes | Ausentes | Conformidade |
| :--- | :---: | :---: | :---: | :---: |
| `brhealth-core` | 90 | 90 | 0 | **100,0%** |
| `brhealth-mcp` | 5 | 5 | 0 | **100,0%** |
| `brhealth-python` | 5 | 5 | 0 | **100,0%** |
| `brhealth-cli` | 3 | 3 | 0 | **100,0%** |
| `brhealth-ffi` | 2 | 2 | 0 | **100,0%** |
| `brhealth-jni` | 1 | 1 | 0 | **100,0%** |
| **Total** | **106** | **106** | **0** | **100,0%** |

---

## 5. Auditoria Dimensão 4: Documentação Matemática Formal (LaTeX) e *Property-Based Testing* (`proptest`)

Auditoria módulo a módulo dos **15 arquivos de implementação** (excluindo `mod.rs`) em `domain/analytics/`, `domain/spatial/` e `domain/transforms/`:

### 5.1 Matriz Detalhada por Módulo de Domínio

| Camada | Módulo | LaTeX na Docstring | Blocos `$$` Display | `proptest!` | Doc-Tests (`/// ``` `) | Testes Unitários (`#[test]`) |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: |
| `analytics/` | [`csap.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/analytics/csap.rs) | ✅ Sim | 3 | ✅ Sim (1) | ✅ Sim | 7 |
| `analytics/` | [`guardrails.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/analytics/guardrails.rs) | ✅ Sim | 5 | ✅ Sim (1) | ✅ Sim | 6 |
| `analytics/` | [`mortality.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/analytics/mortality.rs) | ✅ Sim | 3 | ❌ Não | ✅ Sim | 4 |
| `analytics/` | [`survey.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/analytics/survey.rs) | ✅ Sim | 4 | ✅ Sim (1) | ✅ Sim | 6 |
| `spatial/` | [`h3.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/spatial/h3.rs) | ✅ Sim *(inline)* | 0 | ❌ Não | ✅ Sim | 4 |
| `spatial/` | [`join.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/spatial/join.rs) | ➖ N/A *(join Arrow)* | 0 | ❌ Não | ❌ Não | 1 |
| `spatial/` | [`s2.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/spatial/s2.rs) | ✅ Sim | 3 | ❌ Não | ❌ Não | 3 |
| `transforms/` | [`fhir.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/transforms/fhir.rs) | ➖ N/A *(mapeamento FHIR)* | 0 | ❌ Não | ✅ Sim | 6 |
| `transforms/` | [`ibge.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/transforms/ibge.rs) | ✅ Sim | 11 | ✅ Sim (1) | ✅ Sim | 14 |
| `transforms/` | [`ontology.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/transforms/ontology.rs) | ✅ Sim | 1 | ❌ Não | ❌ Não | 6 |
| `transforms/` | [`pharmacy.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/transforms/pharmacy.rs) | ➖ N/A *(dicionário ATC)* | 0 | ❌ Não | ❌ Não | 2 |
| `transforms/` | [`pipeline.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/transforms/pipeline.rs) | ➖ N/A *(orquestração)* | 0 | ❌ Não | ❌ Não | 2 |
| `transforms/` | [`sigtap.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/transforms/sigtap.rs) | ✅ Sim | 1 | ❌ Não | ❌ Não | 3 |
| `transforms/` | [`supplementary.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/transforms/supplementary.rs) | ✅ Sim | 1 | ✅ Sim (1) | ✅ Sim | 8 |
| `transforms/` | [`validators.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/domain/transforms/validators.rs) | ✅ Sim | 2 | ✅ Sim (1) | ✅ Sim | 7 |
| **Subtotal (15 módulos)** | — | **11 / 15 (73,3%)** | **34 blocos** | **6 / 15 (40,0%)** | **9 / 15 (60,0%)** | **79** |

### 5.2 Inventário Completo das 8 Suítes `proptest!` em `brhealth-core`

Além dos 6 módulos de domínio acima, existem 2 suítes `proptest!` adicionais em módulos críticos de decodificação binária e internacionalização:

1. `crates/brhealth-core/src/decoders/blast/decompressor.rs:212` — robustez de fuzzing/propriedades do descompressor nativo PKWARE DCL (`.dbc`).
2. `crates/brhealth-core/src/domain/transforms/ibge.rs:422` — invariantes Luhn Módulo 10 (6→7 dígitos) e reconciliação histórica.
3. `crates/brhealth-core/src/domain/transforms/validators.rs:501` — validação Módulo 11 (CNS) e formatos CNES/CBO/CRM/COREN.
4. `crates/brhealth-core/src/domain/transforms/supplementary.rs:574` — validação de códigos TUSS/TISS/ANS.
5. `crates/brhealth-core/src/domain/analytics/csap.rs:964` — invariantes de classificação CSAP (Portaria MS/SAS 221/2008) e ROI.
6. `crates/brhealth-core/src/domain/analytics/guardrails.rs:655` — invariantes do IC 95% de Poisson (aproximação de Byar) e limiares de guardrails.
7. `crates/brhealth-core/src/domain/analytics/survey.rs:568` — invariantes estatísticos de Alfa de Cronbach, Pearson $r$, Spearman $\rho$ e descritivas.
8. `crates/brhealth-core/src/domain/i18n.rs:372` — invariantes de parsing leniente de `Locale` (`pt-BR`, `en`, `es`) e completude de traduções.

---

## 6. Inventário Consolidado da Pirâmide de Testes (6 Crates)

| Crate | Testes Unitários (`src/`) | Arquivos de Integração (`tests/`) | Testes de Integração (`tests/`) | Blocos Doc-Test (`/// ``` `) | Suítes `proptest!` |
| :--- | :---: | :---: | :---: | :---: | :---: |
| `brhealth-core` | 136 | 7 | 43 | 36 | 8 |
| `brhealth-python` | 0 | 1 | 16 | 0 | 0 |
| `brhealth-mcp` | 0 | 1 | 7 | 0 | 0 |
| `brhealth-ffi` | 6 | 2 | 4 | 0 | 0 |
| `brhealth-cli` | 0 | 1 | 5 | 0 | 0 |
| `brhealth-jni` | 2 | 0 | 0 | 0 | 0 |
| **Total Workspace** | **144** | **12** | **75** | **36** | **8** |

---

## 7. Recomendações Priorizadas (Backlog de Endurecimento Pré-v1.0)

1. **`[LOW]` `QA-HEX-001` — Desacoplar `std::fs` de `domain/registry.rs`:** Mover `register_declarative_yaml_file` e `load_declarative_sources_from_dir` (linhas 82 e 102) para um adaptador em `infrastructure/` para atingir 100% (30/30) de pureza I/O-free em `crates/brhealth-core/src/domain/`.
2. **`[ENHANCEMENT]` Expandir `proptest!` em `mortality.rs`, `h3.rs` e `s2.rs`:**
   - `mortality.rs`: provar invariantes de monotonicidade do APVP (idade de corte crescente $\implies$ APVP não decrescente) e não-negatividade da Taxa Padronizada Direta (OMS 2000–2025).
   - `h3.rs` / `s2.rs`: provar *round-trip* geodésico (coordenada $\to$ célula $\to$ centróide dentro do raio máximo da resolução) em todo o domínio $[-90^\circ, 90^\circ] \times [-180^\circ, 180^\circ]$.
3. **`[ENHANCEMENT]` Completar Doc-Tests Executáveis em Módulos Secundários:** Adicionar exemplos executáveis (`cargo test --doc`) em `spatial/s2.rs`, `transforms/ontology.rs`, `transforms/sigtap.rs` e `transforms/pharmacy.rs`.
4. **`[ENHANCEMENT]` Teste de Integração JNI:** Adicionar teste de smoke/contrato em `crates/brhealth-jni/tests/` espelhando `brhealth-ffi` para paridade de cobertura multi-linguagem.

---

## 8. Declaração de Reprodutibilidade da Auditoria

- **Commit auditado:** `a6df7b7` (`2026-12-13T12:04:43-03:00`)
- **Escopo estático:** 106 arquivos `.rs` em `crates/*/src/` (27.664 LOC) e 12 arquivos de integração em `crates/*/tests/`.
- **Observação de concorrência:** Esta auditoria foi executada em modo estritamente *read-only* em paralelo ao `epi-advanced-agent` (Sprint 5); os novos módulos de bioestatística avançada (`epidemiology.rs`, `autocorrelation.rs`) adicionados ao final da Sprint 5 devem ser incluídos na revisão de fechamento de release (`v0.2.0` / `v1.0.0`).
