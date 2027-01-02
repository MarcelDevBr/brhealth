# Catálogo de Agentes Independentes — BRHealth

> ⚠️ **Registro histórico (2026).** Planejamento da versão 0.1.0, não atualizado. Parte do que aparece como pendente já foi feita ou descartada. Para contribuir, siga o [Guia de Contribuição](https://github.com/MarcelDevBr/brhealth/blob/main/CONTRIBUTING.md).

> **Objetivo:** Definir **9 agentes especialistas independentes** que você pode lançar em paralelo (em workspaces/branches isoladas) e acompanhar no **Antigravity** para evoluir as 6 Frentes do BRHealth — abraçando 100% do que todos os concorrentes fazem de melhor, mantendo a arquitetura interna sempre limpa e operando com autonomia total após o seu OK.
>
> *Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.*  
> *Licenciado sob a GNU Affero General Public License v3 (AGPLv3) com opção de licenciamento comercial exclusivo.*

---

## 1. Protocolo Padrão de Autonomia ("Plano → OK → Teste → Commit & Push")

Todos os agentes deste catálogo seguem o mesmo fluxo enxuto (modo hobby, **sem burocracia de PR**):

1. **Etapa 1 — Plano & Aprovação (Única Pausa):** O agente inspeciona o código, apresenta um plano objetivo (o que vai mudar, arquivos impactados e testes que vai rodar) e **aguarda o seu "OK"**.
2. **Etapa 2 — Execução 100% Autônoma (Após o OK):**
   - Implementa todas as alterações com liberdade pré-v1.0 (sem obrigação de retrocompatibilidade);
   - Executa obrigatoriamente o **Gate de Validação Completo** antes de commitar:
     ```bash
     cargo fmt --all --check
     cargo clippy --workspace --all-targets -- -D warnings
     cargo test --workspace
     cargo test --workspace --doc
     ```
   - **Somente se 100% dos checks passarem:** executa `git add`, `git commit` (seguindo *Conventional Commits*, ex.: `feat(mcp): ...`, `refactor(core): ...`, `fix(cache): ...`) e **`git push` direto** (sem precisar abrir PR);
   - Se algum teste falhar, o agente corrige e retesta até ficar verde — **nunca faz push com teste quebrado**.
3. **Etapa 3 — Relatório Executivo (Visão PO / GP / Arquiteto / SM) & Registro de Atividades:**
   - Todo agente atualiza sua linha em **[docs/STATUS_BOARD.md](../STATUS_BOARD.md)** ao propor plano (`🟠 Aguardando OK`), iniciar (`🔵 Em Execução`), travar (`🔴 Bloqueado`) ou finalizar (`🟢 Concluído` + hash do commit).
   - Todo agente registra suas atividades (arquivos tocados, decisões, resultados do gate e observações) em **[docs/logs/AGENT_ACTIVITY_LOG.md](../logs/AGENT_ACTIVITY_LOG.md)** para rastreabilidade de PO/GP e dados empíricos de pesquisa.
   - Sempre que você pedir status (ou ao encerrar uma entrega), o agente responde em **5 linhas executivas, sem ruído técnico desnecessário**:
     - **Status & Progresso:** `🔵 Em Execução (70%)` ou `🟢 Concluído (100%)`
     - **O que entregou (PO):** valor prático para o usuário/pesquisador
     - **Decisões de Arquitetura (Arquiteto):** mudanças estruturais ou trade-offs
     - **Riscos / Bloqueios (GP/SM):** impedimentos ou dependências com outros agentes
     - **Qualidade & Commit:** resultado de `fmt`/`clippy`/`test` + hash do `git push`

> [!TIP]
> **Como lançar:** Use **`/teamwork`** (para vários agentes em paralelo), peça diretamente no chat (*"Lance o Agente X..."*) ou use **`/goal`** para missões mais longas. **Regra de Ouro para Paralelismo:** Nunca coloque dois agentes editando o mesmo arquivo ao mesmo tempo — os 9 agentes abaixo têm fronteiras de diretórios separadas exatamente para isso.

---

## 2. Os 9 Agentes Especialistas do BRHealth

### 🛡️ Agente 1 — Blindagem P0 (`core-hardening-agent`)
- **Frente:** Disponibilidade dos Dados & Integridade
- **Dono dos arquivos:** `crates/brhealth-core/src/infrastructure/`, `crates/brhealth-core/src/decoders/dbf/`, `crates/brhealth-core/src/domain/application.rs`
- **Missão:** Eliminar os bugs críticos da Fase 0:
  1. Criar `MultiProtocolTransport` (`ftp://` + `http(s)://` + `file://`) e usar como padrão em `standard_in_memory()`.
  2. Corrigir chave de partição do `HiveParquetStore` incluindo `month` e hash de `extra_filters`, respeitando `options.persist_to_cache` e usando `DiskSyncState`.
  3. Corrigir fallback de mirrors (harmonizar bytes do mirror em vez de rechamar a URL primária).
  4. Calcular SHA-256 real sobre os bytes brutos e preencher `manifest.pipeline_steps`.
  5. Corrigir encoding DBF com `encoding_rs` (Windows-1252 / CP850) para preservar acentos em português.
- **Critério de Pronto (DoD):** `cargo test --workspace`, `cargo test --workspace --doc`, `cargo clippy --workspace --all-targets -- -D warnings`, zero `unwrap()` em `src/`, e novos testes unitários cobrindo colisão de `month`, acentos CP1252 e SHA-256 real.

**Prompt pronto para lançar:**
```text
Lance um agente independente (Core Hardening Engineer) em workspace isolado para executar a Fase 0 do docs/ROADMAP_MELHORIAS.md:
1) MultiProtocolTransport (FTP+HTTP+File) em standard_in_memory();
2) Particionamento Hive-Parquet incluindo month e hash de extra_filters;
3) Fix do fallback de mirrors e SHA-256 real dos bytes brutos + pipeline_steps no FairManifest;
4) Decodificação DBF com encoding_rs (CP1252/CP850) preservando acentos PT-BR.
Só considere concluído com testes novos passando e `cargo clippy --workspace --all-targets -- -D warnings` limpo.
```

---

### 🌐 Agente 2 — Caçador de Fontes (`sources-integrator-agent`)
- **Frente:** Disponibilidade dos Dados & Utilidade
- **Dono dos arquivos:** `crates/brhealth-core/src/sources/`, `crates/brhealth-core/src/decoders/` (novos CSV/JSON/Parquet/ZIP), `crates/brhealth-core/tests/test_each_source.rs`
- **Missão:**
  1. Implementar decodificadores Arrow nativos para CSV (`arrow-csv`), JSON/OData (`arrow-json`), Parquet e ZIP.
  2. Substituir os stubs das 16 fontes não-DATASUS por decodificação real (começando por **IBGE SIDRA**, **WHO GHO OData**, **OpenAQ v3** e **OpenDataSUS**).
  3. Adicionar novas fontes estratégicas: **`datasus.sisab` (SISAB/e-SUS)**, **`ms.vigitel`**, **`ibge.pns`**, **`ans`** e **`anvisa.sngpc`**.
  4. Substituir a asserção tautológica em `test_each_source.rs` por *fixtures* golden reais validando `num_rows() > 0`.
- **Critério de Pronto (DoD):** Nenhuma fonte retorna `RecordBatch::new_empty` silenciosamente em erro; campo `maturity` (`Stable | Beta | RequiresApiKey`) exposto em `SourceMetadata`; 100% dos testes passando.

**Prompt pronto para lançar:**
```text
Lance um agente independente (Health Sources Integrator) em workspace isolado para:
1) Adicionar decodificadores nativos Arrow para CSV e JSON/OData;
2) Corrigir as fontes IBGE Censo/SIDRA, WHO GHO e OpenAQ para decodificarem payloads reais (sem DbfDecoder nem RecordBatch::new_empty silencioso);
3) Implementar a fonte datasus.sisab (SISAB / e-SUS APS);
4) Trocar a asserção tautológica em test_each_source.rs por golden fixtures validando num_rows() > 0.
Valide com cargo test e cargo clippy -- -D warnings.
```

---

### 📊 Agente 3 — Bioestatístico & Guardrails (`epi-guardrails-agent`)
- **Frente:** Usabilidade (Sem Estatística) & Inovação Científica
- **Dono dos arquivos:** `crates/brhealth-core/src/domain/analytics/`, `crates/brhealth-core/src/domain/transforms/`
- **Missão:**
  1. Implementar **IC 95%** (Poisson/Byar/Gamma), **Padronização Indireta (SMR)**, **Mortalidade em Excesso** e **Semana Epidemiológica (MS/OMS)**.
  2. Implementar **Suavização Bayesiana Empírica** e **Índice de Moran (Global/LISA)** para municípios pequenos.
  3. Criar o módulo **Piloto Automático Bioestatístico** (`guardrails.rs`) + núcleo **`domain/i18n.rs`** (`Locale::PtBr | Locale::En | Locale::Es`): detecta viés etário, $N < 20$, ano preliminar e causas mal definidas (R00–R99), gerando alertas e **explicações em 2 frases de linguagem clínica simples em Português, Inglês ou Espanhol**.
  4. Adicionar validadores zero-alocação para **CNS (Módulo 11), CNES, CBO e CRM/COREN** + rotulagem semântica multilíngue (`labels=True, lang="pt"|"en"|"es"`).
  5. Implementar o módulo de **Análise de Dados Primários / Formulários (TCC & Iniciação Científica)** em `domain/analytics/survey.rs`: estatística descritiva automática (normalidade → paramétrica vs. não-paramétrica), **Alfa de Cronbach** (escalas Likert / TCP), correlações (**Spearman/Pearson**) e testes (**Qui-quadrado/Fisher/Mann-Whitney/Kruskal-Wallis**) — mantendo 100% do rigor matemático e zero alucinação.
- **Critério de Pronto (DoD):** Formulações matemáticas em LaTeX nas docstrings, `proptest` cobrindo propriedades matemáticas, zero `unwrap()` e Clippy limpo.

**Prompt pronto para lançar:**
```text
Lance um agente independente (Biostatistics & Guardrails Engineer) em workspace isolado para:
1) Adicionar IC 95% (Poisson/Byar), SMR e Semana Epidemiológica em domain/analytics/;
2) Criar domain/analytics/guardrails.rs (Piloto Automático Bioestatístico que detecta viés etário, N < 20 e causas mal definidas R00-R99 e devolve explicação em português simples para médicos/enfermeiros);
3) Adicionar validadores zero-alocação CNS, CNES, CBO e CRM em domain/transforms/validators.rs.
Inclua LaTeX nas docstrings, testes proptest e valide com cargo test e cargo clippy -- -D warnings.
```

---

### 🔌 Agente 4 — Construtor MCP (`mcp-server-agent`)
- **Frente:** Usabilidade (Sem TI) & Inovação IA
- **Dono dos arquivos:** `crates/brhealth-mcp/` (novo crate no workspace) e integração em `crates/brhealth-cli/` (`brhealth mcp`)
- **Missão:**
  1. Criar o crate `crates/brhealth-mcp` seguindo [docs/ai/BRHEALTH_MCP_SPEC.md](BRHEALTH_MCP_SPEC.md).
  2. Suportar **Dual-Mode**: `--stdio` (Claude Desktop / Antigravity / Ollama local) e `--http` (**Streamable HTTP** para **Google Gemini Web** e **ChatGPT Web**).
  3. Expor as 6 tools determinísticas (`list_sources`, `resolve_municipality`, `search_cid10`, `query_health_data`, `compute_epidemiological_report`, `export_research_bundle`) integradas aos guardrails bioestatísticos.
- **Critério de Pronto (DoD):** Testes de integração validando handshake MCP + chamadas JSON-RPC de todas as 6 tools, zero `unwrap()`, Clippy limpo e documentação de conexão no Gemini/ChatGPT/Claude.

**Prompt pronto para lançar:**
```text
Lance um agente independente (MCP Server Architect) em workspace isolado para criar o crate crates/brhealth-mcp seguindo docs/ai/BRHEALTH_MCP_SPEC.md:
- Suporte Dual-Mode: --stdio (local) e --http (Streamable HTTP para Gemini Web e ChatGPT Web);
- Implemente as 6 tools determinísticas com respostas estruturadas + alertas de guardrails epidemiológicos;
- Adicione o subcomando `brhealth mcp` na CLI e testes de integração JSON-RPC.
Valide com cargo test --workspace e cargo clippy --workspace --all-targets -- -D warnings.
```

---

### 🏎️ Agente 5 — Benchmark & Corrida (`benchmark-rival-agent`)
- **Frente:** Desempenho & Posicionamento Competitivo
- **Dono dos arquivos:** `crates/brhealth-core/benches/`, `benchmarks/` (scripts comparativos Python/R)
- **Missão:**
  1. Criar a suíte **"Corrida do DATASUS"** comparando tempo e pico de RAM do **BRHealth** contra **`healthbR`**, **`PySUS`** e **`microdatasus`**.
  2. Medir cenários reais: descompressão `.dbc` → Arrow, harmonização IBGE + CSAP em milhões de linhas e consultas SQL sobre Parquet.
  3. Gerar relatório automático em Markdown com tabelas e comandos reproduzíveis.
- **Critério de Pronto (DoD):** Scripts reproduzíveis com semente/dados documentados, `cargo bench --workspace --no-run` passando e relatório claro em `docs/BENCHMARKS.md`.

**Prompt pronto para lançar:**
```text
Lance um agente independente (Performance & Benchmark Engineer) em workspace isolado para expandir core_benchmarks.rs e criar scripts reproduzíveis em benchmarks/ comparando BRHealth vs PySUS/healthbR/microdatasus em tempo e pico de RAM (descompressão DBC, harmonização IBGE/CSAP e agregação colunar). Documente metodologia e resultados em docs/BENCHMARKS.md.
```

---

### 🔍 Agente 6 — Auditor Científico & Qualidade (`scientific-qa-agent`)
- **Frente:** Qualidade transversal (Todas as 5 Frentes)
- **Permissões:** Somente leitura / Revisão (`workspace: inherit`)
- **Missão:** Revisar qualquer PR ou entrega dos outros agentes verificando:
  1. Zero `.unwrap()` / `.expect()` em `src/`;
  2. Separação Hexagonal DOD (`domain/` sem `tokio`/I/O);
  3. Cabeçalho de copyright AGPLv3 em todos os arquivos novos;
  4. Rigor matemático (LaTeX + testes de propriedade `proptest` + valores canônicos IBGE/OMS/MS);
  5. Ausência de stubs silenciosos ou testes tautológicos.

---

### 🧩 Agente 7 — Superset DX, DataFusion SQL & R Nativo (`dx-sql-r-agent`)
- **Frente:** Desempenho & Usabilidade (Abraçando `healthbR`, `microdatasus`, `PySUS` e `Base dos Dados`)
- **Dono dos arquivos:** `crates/brhealth-python/`, `crates/brhealth-r/` (novo crate `extendr`), `crates/brhealth-core/src/infrastructure/query/` (DataFusion)
- **Missão:**
  1. Integrar **Apache DataFusion** (SQL 100% Rust sobre Arrow/Hive-Parquet) e utilitários de qualidade (`missing_values`, `diff_batches`, inspirado no `PySUS`).
  2. Implementar a **API 1-linha + 4 verbos de introspecção** (`sim(...)`, `sih(...)`, `info()`, `variables()`, `dictionary()`, `available_periods()`, inspirado no `healthbR`) com `labels=True` (inspirado no `microdatasus`), `schema_mode="canonical" | "raw" | "enriched"`, mensagens de erro pedagógicas e gerador automático do catálogo de fichas técnicas (`docs/CATALOGO_BASES.md`) com exemplos em Python, R, CLI e MCP.
  3. Embarcar tabelas completas (CID-10 ~14k, 5.570 municípios IBGE e denominadores populacionais oficiais).
  4. Criar o crate nativo **`crates/brhealth-r`** via `extendr` entregando `arrow::Table` / `tibble` Zero-Copy sem depender de Python/`reticulate`.
- **Critério de Pronto (DoD):** `engine.sql(...)` testado sobre Parquet, `brhealth.sim(year=2022, uf="AC", cause="I", labels=True)` funcionando em Python, e esqueleto compilável de `crates/brhealth-r`.

**Prompt pronto para lançar:**
```text
Lance um agente independente (Superset DX & DataFusion Engineer) em workspace isolado para abraçar o melhor do healthbR, microdatasus, PySUS e Base dos Dados:
1) Integrar Apache DataFusion para engine.sql() local sobre o cache Hive-Parquet;
2) Expor API 1-linha + 4 verbos (fetch, variables, dictionary, info) e labels=True no brhealth-python;
3) Criar utilitários de auditoria de qualidade (missing_values, diff_batches);
4) Iniciar o crate crates/brhealth-r (extendr) para R nativo Zero-Copy.
Valide com cargo test e cargo clippy -- -D warnings.
```

---

### 🏥 Agente 8 — Espelho Parquet & Saúde Suplementar (`parquet-mirror-healthtech-agent`)
- **Frente:** Disponibilidade & Utilidade Comercial (Abraçando `healthbr-data` e `br-health-kit`)
- **Dono dos arquivos:** `.github/workflows/brhealth-data-*.yml`, `crates/brhealth-core/src/domain/transforms/supplementary.rs`, `crates/brhealth-core/src/domain/transforms/fhir.rs`
- **Missão:**
  1. Estruturar o pipeline automatizado do espelho **`brhealth-data`** (GitHub Actions convertendo mensalmente `.dbc` → Parquet particionado com manifestos SHA-256 em R2/HuggingFace/S3) e suporte *Mirror-First* no transporte.
  2. Implementar tabelas e validadores de **Saúde Suplementar** (**TUSS, TISS, ANS**) com rastreabilidade oficial (inspirado no `br-health-kit`).
  3. Implementar mapeadores **HL7 FHIR / RNDS** (`Patient`, `Condition`, `Encounter`, `Procedure`) conectando o motor analítico do SUS a sistemas hospitalares e healthtechs.
- **Critério de Pronto (DoD):** Workflow de geração de Parquet testado localmente com dados de exemplo, validadores TUSS/TISS e serialização FHIR R4 (RNDS) com testes unitários e Clippy limpo.

**Prompt pronto para lançar:**
```text
Lance um agente independente (Parquet Mirror & Healthtech Engineer) em workspace isolado para abraçar o melhor do healthbr-data e do br-health-kit:
1) Criar o pipeline automatizado de espelho Parquet (brhealth-data) com geração de manifestos SHA-256;
2) Implementar suporte a tabelas TUSS/TISS e ANS em domain/transforms/supplementary.rs;
3) Implementar mapeadores HL7 FHIR R4 / RNDS em domain/transforms/fhir.rs com testes unitários e Clippy estrito.
Siga o protocolo: apresente o plano e aguarde meu OK; após o OK, implemente, valide com fmt/clippy/test e faça commit + push direto.
```

---

### 🏗️ Agente 9 — Arquiteto de Refatoração & Evolução Interna (`internal-refactor-agent`)
- **Frente:** Qualidade Estrutural, Modularização & Reinvenção Pré-v1.0
- **Dono dos arquivos:** Refatoração transversal coordenada (rodar preferencialmente sem outro agente editando os mesmos módulos em paralelo): modularização de arquivos grandes (ex.: `crates/brhealth-python/src/lib.rs` com 1.600+ linhas, `crates/brhealth-cli/src/main.rs` com 740+ linhas), unificação de código duplicado em `sources/`, limpeza de `domain/` (pureza Hexagonal DOD), atualização segura de dependências (`Cargo.toml`) e reorganização estrutural aproveitando a liberdade pré-v1.0.
- **Missão:**
  1. Identificar arquivos monolíticos, duplicação de lógica (ex.: builders manuais repetidos nos adaptadores de fontes) e dívida técnica estrutural.
  2. Propor um plano claro de refatoração modular (quebrando em submódulos coesos seguindo SOLID / Hexagonal DOD) e **aguardar seu OK**.
  3. Após o OK, executar a refatoração completa, atualizar imports/doc-tests/bindings, validar 100% do workspace (`fmt`, `clippy -D warnings`, `cargo test --workspace`, `cargo test --workspace --doc`) e fazer **commit + push direto**.
- **Critério de Pronto (DoD):** Código mais simples, modular e rápido, zero regressões nos testes, zero avisos no Clippy e commit limpo enviado com push.

**Prompt pronto para lançar:**
```text
Lance um agente independente (Internal Architecture & Refactoring Engineer) para revisar e modernizar a estrutura interna do BRHealth (temos liberdade total pré-v1.0, sem obrigação de retrocompatibilidade):
1) Quebrar arquivos monolíticos (ex.: crates/brhealth-python/src/lib.rs e crates/brhealth-cli/src/main.rs) em submódulos coesos;
2) Eliminar duplicação de código nos adaptadores de fontes e garantir pureza Hexagonal DOD em domain/;
3) Limpar código morto e atualizar configurações do workspace quando seguro.
Siga o protocolo obrigatório: primeiro apresente o plano detalhado e aguarde meu OK; após meu OK, execute tudo de forma autônoma, rode cargo fmt/clippy/test/--doc até 100% verde e faça commit + push direto (sem PR).
```

---

## 3. Exemplo de Missão Paralela com `/teamwork` (Copie e Cole!)

Quando quiser ver a mágica de vários agentes trabalhando ao mesmo tempo enquanto você acompanha e aprende, digite isto no chat:

```text
/teamwork Quero executar um sprint paralelo no BRHealth seguindo docs/ROADMAP_MELHORIAS.md e docs/ai/AGENTES_INDEPENDENTES.md:
- Worker 1 (core-hardening): Fase 0 (MultiProtocolTransport, fix cache Hive-Parquet com month, fix mirror fallback, SHA-256 real, DBF CP1252) em workspace isolado.
- Worker 2 (epi-guardrails): IC 95% Poisson/Byar, validadores CNS/CNES/CBO/CRM e módulo guardrails.rs em português simples em workspace isolado.
- Worker 3 (scientific-qa): Auditar as entregas dos Workers 1 e 2 garantindo zero unwraps, Hexagonal DOD, proptest e Clippy estrito antes de integrar.
```

---

## Próxima Leitura
- 🔌 **[Especificação Técnica do `brhealth-mcp`](BRHEALTH_MCP_SPEC.md)** — Detalhes de protocolo, tools e conexão no ChatGPT Web e Gemini Web.
- 🗺️ **[Plano Mestre de Melhorias (5 Frentes)](../ROADMAP_MELHORIAS.md)** — Visão completa de prioridades e sprints.
