# BRHealth — Plano Mestre de Melhorias (5 Frentes Estratégicas)

> ⚠️ **Registro histórico (dezembro de 2026).** Uma revisão posterior encontrou erros em módulos dados aqui como concluídos. O que falta hoje está em [O que vem a seguir](../PLANEJAMENTO.md), e o estado atual, em [Decisões Metodológicas](../DECISOES_METODOLOGICAS.md) e no [CHANGELOG](https://github.com/MarcelDevBr/brhealth/blob/main/CHANGELOG.md).

> **Missão:** Tornar o **BRHealth** inquestionavelmente a melhor ferramenta de dados de saúde coletiva do Brasil — deixando todos os concorrentes para trás sem perder o foco no que realmente importa: **disponibilidade dos dados, desempenho extremo, usabilidade radical para quem não sabe TI nem estatística, segurança e consistência à prova de dados inventados, inovação de ponta e utilidade prática imediata.**
>
> **Origem & Propósito Real (Pesquisa + Gestão + Educação + Tecnologia):** O BRHealth une quatro propósitos complementares em um único motor:
> 1. **Economia da Atenção Primária e Gestão do SUS (GMOC/IFSC + FECAM):** Responder não apenas *"quanto se gasta na Atenção Primária"*, mas o contrafactual *"e se NÃO investir na APS? Quanto o SUS paga em internações evitáveis (CSAP)?"*.
> 2. **Pesquisa Real em Saúde sem Sofrer com Programação (NUCRON/UFSC — TCC e Pós-Graduação):** Permitir que enfermeiros, médicos e pesquisadores da saúde (que não têm obrigação de saber o que é variável, loop ou Pandas) analisem dados oficiais do SUS/IBGE e seus próprios formulários de pesquisa usando **linguagem natural direto no Google Gemini ou ChatGPT**, com **zero alucinação numérica** e rigor pronto para publicação científica.
> 3. **Caráter Educacional (Ensino de Epidemiologia, Bioestatística e Ciência de Dados em Saúde):** Servir como ferramenta didática para graduação, iniciação científica, residência e pós-graduação — ensinando o *porquê* de cada método estatístico em linguagem acessível (`PT/EN/ES`) e criando uma ponte suave do **No-Code para o Código** para quem quiser aprender Python, R ou SQL no próprio ritmo.
> 4. **Pesquisa Aplicada, Geral e Focada em Tecnologia (Ciência de Dados, IA/ML e Engenharia de Sistemas):** Servir como infraestrutura de altíssima performance para pesquisadores de computação, cientistas de dados, engenheiros de ML e healthtechs — com Rust 2024, Apache Arrow Zero-Copy, tensores PyTorch via DLPack, Apache DataFusion SQL, geoprocessamento H3/S2, bindings nativos (Python, R, C++20, Java 21+ Panama), interoperabilidade FHIR/RNDS e protocolos abertos de IA (MCP).
>
> **Política de Evolução Pré-v1.0 (Liberdade Total de Reinvenção):** Enquanto o projeto estiver em fase `0.x`, **não há obrigação de manter retrocompatibilidade** com APIs ou schemas anteriores. Priorizamos sempre o design mais limpo, seguro, ergonômico e cientificamente rigoroso — mesmo que isso exija refatorar ou reinventar módulos inteiros.
>
> *Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.*  
> *Licenciado sob a GNU Affero General Public License v3 (AGPLv3) com opção de licenciamento comercial exclusivo.*

---

## 1. Placar Competitivo: Onde Estamos vs. Onde Vamos Chegar

Concorrentes mapeados: **`healthbR` + `healthbr-data` (R/CRAN)**, **`PySUS` (Python)**, **`microdatasus` (R)**, **`Base dos Dados` (BigQuery/SQL)**, **`br-health-kit` (TypeScript)**, **`br-health-lib` (Go)**, **`PCDaS / CIDACS` (Fiocruz)** e **`TabNet / TabWin` (MS)**.

| Frente / Dimensão | Status Hoje | Melhor Concorrente Hoje | BRHealth Hoje | BRHealth Pós-Plano |
| :--- | :---: | :--- | :--- | :--- |
| **Motor Nativo & Zero-Copy Multi-Linguagem** | 🏆 **BRHealth vence** | `PySUS` (só Python) / `healthbR` (só R com C) | **Único** em Rust 2024 + Blast `.dbc` 100% seguro (sem C) + Arrow Zero-Copy para **Python, CLI, C++20, Java 21+ e PyTorch DLPack** | + **Apache DataFusion SQL** + **R nativo (`brhealth-r`)** = 10–50x mais rápido em todas as linguagens |
| **Bioestatística & Economia da Saúde Nativa** | 🏆 **BRHealth vence** | Nenhum concorrente tem nativo | **Único** com **CSAP (Portaria 221/2008)**, **ROI da APS**, **APVP/YLL** e **Padronização Direta OMS** embarcados | + **IC 95%**, **SMR**, **Excesso**, **Semana Epidemiológica**, **Bayesiano Empírico** e **Moran's I** |
| **Geoprocessamento Discreto & IBGE Histórico** | 🏆 **BRHealth vence** | Nenhum concorrente tem H3/S2 nativo | **Único** com **Uber H3**, **Google S2**, *spatial joins* Arrow e **IBGE Luhn + reconciliação 1970–2026** | + 5.570 municípios + regiões de saúde CIR + centróides + cruzamento Clima×Saúde |
| **Reprodutibilidade Científica (FAIR / PROV-O)** | 🏆 **BRHealth vence** | Nenhum concorrente gera W3C PROV-O | **Único** com arquitetura **W3C PROV-O JSON-LD** e snapshots **Hive-Parquet Time-Travel** | SHA-256 real nos bytes brutos + `pipeline_steps` completo + *Research Bundle* publicável |
| **1. Disponibilidade dos Dados** | 🎯 **Virar o jogo** | `healthbr-data` / `PySUS` (Espelho Parquet S3 + SISAB/VIGITEL/PNS/ANS/ANVISA) | 10 fontes DATASUS + 16 fontes incompletas; FTP lento; cache sem `month` | **Espelho `brhealth-data` (Parquet) + Fallback FTP/HTTP + Cache sem colisão + 100% das fontes reais** |
| **2. Usabilidade (Sem TI, Sem Estatística & APIs)** | 🎯 **Virar o jogo** | `healthbR` (1 linha + 4 verbos em R) / `microdatasus` (rótulos PT-BR) / `TabNet` (visual arcaico) | Focado em devs; sem rótulos PT-BR; sem guia estatístico | **IA em português (`brhealth-mcp` no ChatGPT/Gemini) + `BRHealth Studio` (No-Code) + Piloto Automático Bioestatístico + API 1-linha** |
| **3. Segurança, Consistência & Zero Dados Inventados** | ⚔️ **Empate técnico** | Nenhum garante anti-alucinação + auditoria biológica + LGPD automática | Validação biológica já iniciada (`ontology.rs`), mas há defaults fictícios em alguns adaptadores | **Zero defaults fictícios (`null` estrito), `DataQualityReport` em todo lote, Fail-Closed na IA e $k$-anonimato ($k \ge 5$)** |
| **4. Utilidade Clínica & Comercial** | ⚔️ **Empate técnico** | `br-health-kit` (TUSS/FHIR) / `br-health-lib` (CNS/CNES) | Forte em CSAP/APS e sistemas hospitalares (Java/C++), sem TUSS/FHIR/CNS ainda | **Receitas prontas do SUS (RAG, Dengue, CSAP×SISAB) + Validadores CNS/CNES/CBO/CRM + Ponte TUSS/FHIR** |

### 1.0 Comparativo Direto por Capacidade (BRHealth vs. Concorrentes)

| Capacidade | BRHealth **Hoje** | BRHealth **Pós-Plano** | `healthbR` + `healthbr-data` | `PySUS` | `microdatasus` | `Base dos Dados` | `br-health-kit` / `lib` | `TabNet` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Descompressão `.dbc` 100% Rust seguro (sem C)** | ✅ | ✅ | ❌ *(usa C)* | ❌ *(usa C)* | ❌ *(usa C)* | ➖ *(nuvem)* | ❌ | ❌ |
| **Multi-linguagem Zero-Copy** *(Rust, Py, CLI, C++, Java)* | ✅ | ✅ *(+ R nativo)* | ❌ *(só R)* | ❌ *(só Py)* | ❌ *(só R)* | ⚠️ *(SQL/nuvem)* | ❌ *(TS ou Go)* | ❌ |
| **CSAP (Portaria 221/2008), ROI da APS & APVP/OMS** | ✅ | ✅ *(+ IC 95%/SMR)* | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| **Geoprocessamento H3/S2 + IBGE histórico (1970–2026)** | ✅ | ✅ | ❌ | ❌ | ❌ | ⚠️ *(só IBGE)* | ❌ | ❌ |
| **Linhagem Científica FAIR (W3C PROV-O + SHA-256)** | ⚠️ *(parcial)* | ✅ | ❌ | ❌ | ❌ | ❌ | ⚠️ *(checksum)* | ❌ |
| **Espelho Parquet rápido + 100% fontes reais (SISAB/ANS/etc.)** | ❌ *(P0/P1)* | ✅ | ✅ | ✅ | ❌ | ✅ | ⚠️ *(só tabelas)* | ❌ |
| **API 1-linha + Rótulos PT-BR + Dicionários (`info`/`dict`)** | ❌ *(P1)* | ✅ | ✅ | ⚠️ | ✅ | ✅ | ✅ | ❌ |
| **SQL Local Embarcado (DataFusion / DuckDB)** | ❌ *(P1)* | ✅ | ✅ | ✅ | ❌ | ❌ *(BigQuery)* | ❌ | ❌ |
| **Validadores CNS/CNES/CBO/CRM + TUSS/FHIR** | ⚠️ *(IBGE/SIGTAP)* | ✅ | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ |
| **Uso sem saber TI (ChatGPT/Gemini `@BRHealth` + Studio No-Code)** | ❌ *(P1/P2)* | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ⚠️ *(arcaico)* |
| **Uso sem saber Estatística (Piloto Automático + Explicador `PT/EN/ES`)** | ❌ *(P1/P2)* | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |
| **Multilíngue Nativo (`PT-BR`, `EN`, `ES` — Rótulos, IA, Erros & Docs)** | ❌ *(só PT)* | ✅ | ❌ | ❌ | ❌ | ⚠️ *(PT/EN)* | ❌ | ❌ |
| **Usabilidade de APIs (Erros pedagógicos + Fichas Técnicas das Bases)** | ⚠️ *(parcial)* | ✅ | ✅ | ⚠️ | ⚠️ | ✅ | ✅ | ❌ |
| **Guardrails Anti-Alucinação + $k$-Anonimato LGPD** | ⚠️ *(biológico)* | ✅ | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ |

### 1.0.1 Na Prática: "Sem o BRHealth" vs. "Com o BRHealth"

| Cenário Real | ❌ Sem o BRHealth (Hoje no Brasil) | ✅ Com o BRHealth (Pós-Plano) |
| :--- | :--- | :--- |
| **Médica ou enfermeira** quer saber as 5 principais causas de internação evitável em crianças na sua cidade | Fica presa ao **TabNet** (manual, sem CSAP pronto, sem padronização etária) ou precisa pedir ajuda a um programador/estatístico. | Pergunta em português no **Gemini / ChatGPT (`@BRHealth`)** ou no **BRHealth Studio** → recebe números exatos, gráfico, alerta de viés etário e explicação em 2 frases. |
| **Pesquisador de mestrado/doutorado** quer publicar artigo com taxas padronizadas e reprodutibilidade | Usa 3 ferramentas diferentes (`microdatasus`/`PySUS` + planilha do IBGE para população + script manual de padronização OMS + sem prova criptográfica). | 1 comando (ou 1 clique) gera o **Research Bundle**: Excel rotulado em PT-BR + gráfico + IC 95% + texto de Métodos + **Manifesto FAIR W3C PROV-O (SHA-256)**. |
| **Gestor municipal do SUS** quer provar o ROI da Atenção Primária (ESF) na Câmara/Conselho | Cruza manualmente dados do SISAB, SIH e custos hospitalares em planilhas propensas a erro e códigos IBGE de 6 dígitos quebrados. | Receita pronta **`SISAB × SIH (CSAP & ROI)`**: cruza cobertura da ESF com custos evitáveis e gera relatório auditável em minutos. |
| **Profissional da saúde que não sabe estatística nem probabilidade** quer comparar duas cidades | Compara números brutos ou taxas sem padronizar por idade, erra interpretação de IC 95% ou confunde flutuação de cidade pequena com surto real. | **Piloto Automático Bioestatístico:** busca a população IBGE, aplica padronização OMS sozinho, dispara alertas de $N < 20$ / viés etário e traduz o resultado em português clínico simples. |
| **Usuário explorando uma base nova** quer saber quais colunas, códigos e anos existem | Precisa garimpar PDFs antigos do DATASUS ou abrir fóruns para descobrir o que significa `RACACOR=4` ou qual o último ano definitivo do SIM. | **APIs autoexplicativas (`info`, `variables`, `dictionary`, `available_periods`)** + rótulos em PT-BR (`labels=True`) + erros pedagógicos + `docs/CATALOGO_BASES.md` vivo. |
| **Cientista de dados / Engenheiro** quer processar 10 anos de SIH + Clima em Python, R ou Java | Estoura RAM no Pandas, sofre com FTP do DATASUS caindo, escreve 200 linhas de limpeza e perde horas convertendo `.dbc`. | Espelho **`brhealth-data` (Parquet)** + **Apache DataFusion SQL** + **Zero-Copy Arrow/DLPack** rodando em segundos no notebook local. |

### 1.1 Estratégia Superset: Abraçar 100% do que Cada Concorrente Faz Bem

Em vez de competir apenas em um nicho, o BRHealth **abraça o melhor de cada ferramenta existente** em um único núcleo Rust/Arrow, somando o que nenhuma delas possui:

| Concorrente | O que Vamos Abraçar (Paridade Total) | Como Vamos Além (Superação) |
| :--- | :--- | :--- |
| **`healthbR` + `healthbr-data`** | API 1-linha (`sim(year, uf, cause)`), 4 verbos (`fetch`, `variables`, `dictionary`, `info`), fontes **SISAB/e-SUS, VIGITEL, PNS, ANS, ANVISA** e espelho Parquet mensal (`brhealth-data`). | Multi-linguagem (Rust, Python, R, CLI, C++, Java, MCP), 10x+ mais rápido, bioestatística embarcada, W3C PROV-O e IA sem código. |
| **`PySUS`** | Ingestão Python ergonômica, múltiplos endpoints (FTP + OpenDataSUS + Parquet), consultas SQL locais e utilitários de qualidade (`missing_values`, `diff`). | Apache Arrow Zero-Copy (sem estourar RAM com Pandas), Apache DataFusion 100% Rust, DLPack PyTorch, CSAP/APVP/H3/S2 nativos. |
| **`microdatasus`** | Rotulagem semântica automática em PT-BR (`labels=True`), preservação de colunas brutas e integração fluida com R/Tidyverse. | Pacote R nativo (`brhealth-r` via `extendr`) com descompressão Rust + Arrow Zero-Copy + padronização OMS e IC 95%. |
| **`Base dos Dados`** | Consultas SQL rápidas cruzando saúde com IBGE/Censo/demografia e tabelas limpas padronizadas. | **Local-First e Custo Zero** (sem conta/fatura BigQuery), cache offline Hive-Parquet com Time-Travel e privacidade LGPD. |
| **`br-health-kit`** | Tabelas oficiais tipadas com rastreabilidade/checksums para **CID-10, TUSS, TISS, SIGTAP, ANS, CNES e HL7 FHIR / RNDS**. | Motor analítico + interoperabilidade clínica em um só núcleo (destravando uso hospitalar e duplo licenciamento comercial). |
| **`br-health-lib`** | Validadores zero-dependência para **CNS, CBO, CNES, CRM e SIGTAP**. | Zero-alocação em Rust expostos automaticamente para Python, R, CLI, C++20, Java 21+ e MCP (incluindo COREN e IBGE Luhn). |
| **`PCDaS / CIDACS`** | Cruzamento de grandes bases e *record linkage* determinístico/probabilístico. | **Record Linkage 100% local (LGPD)** para qualquer secretaria ou hospital rodar sem burocracia de nuvem restrita. |
| **`TabNet / TabWin`** | Acesso sem programação para médicos, enfermeiros e gestores municipais. | **`brhealth-mcp` (ChatGPT/Gemini Web)** + **`BRHealth Studio` (App Tauri)** com Piloto Automático Bioestatístico e gráficos modernos. |

---

## 2. Frente 1 — Disponibilidade dos Dados

**Meta:** *O dado certo, completo, atualizado e rápido — mesmo quando o FTP do DATASUS estiver fora do ar.*

### Correções Críticas Imediatas (P0)
- [ ] **Transporte Multiprotocolo (`MultiProtocolTransport`):** Substituir o uso exclusivo de `AsyncFtpTransport` em [`application.rs`](https://github.com/MarcelDevBr/brhealth/blob/9ce330d6ce7d2cb7423a05dc22eae705e971f201/crates/brhealth-core/src/domain/application.rs#L107-L124) por roteamento unificado (`ftp://`, `http(s)://`, `file://`) com retentativas e backoff.
- [ ] **Correção do Cache Local Hive-Parquet:** Incluir `month={mm}` e hash de `extra_filters` na chave de partição em [`hive_parquet.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/infrastructure/storage/hive_parquet.rs#L72-L88) (evitando colisão entre meses/agravos), respeitar `persist_to_cache` e usar `DiskSyncState` por padrão.
- [ ] **Correção do Fallback de Mirrors:** Em [`application.rs`](https://github.com/MarcelDevBr/brhealth/blob/9ce330d6ce7d2cb7423a05dc22eae705e971f201/crates/brhealth-core/src/domain/application.rs#L268), harmonizar os bytes já baixados do mirror em vez de rechamar a URL primária que falhou.
- [ ] **Correção de Encoding DBF:** Trocar `String::from_utf8_lossy` em [`dbf/reader.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/src/decoders/dbf/reader.rs#L52) por `encoding_rs` (Windows-1252 / CP850) para nunca corromper acentos do português.
- [ ] **Eliminar Stubs Silenciosos nas 16 Fontes Não-DATASUS:** Implementar decodificadores nativos Arrow para **CSV, JSON/OData, Parquet e ZIP**; conectar APIs reais (**SIDRA/IBGE**, **WHO GHO**, **OpenAQ v3**, **OpenDataSUS CKAN**); classificar maturidade (`Stable | Beta | RequiresApiKey`) e substituir a asserção tautológica de [`test_each_source.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/crates/brhealth-core/tests/test_each_source.rs#L100) por testes golden reais (`num_rows() > 0`).

### Expansão de Cobertura e Resiliência (P1)
- [ ] **Espelho Parquet Automatizado (`brhealth-data`):** Pipeline mensal via GitHub Actions convertendo os `.dbc` oficiais para **Apache Parquet** em storage público (HuggingFace Datasets / Cloudflare R2 / S3) com SHA-256 — downloads em segundos e imunidade às quedas do DATASUS.
- [ ] **Novas Fontes Essenciais (Paridade + Superação sobre `healthbR`):**
  - **`datasus.sisab` (SISAB / e-SUS APS):** Produção e cobertura da Atenção Primária;
  - **`ms.vigitel` (VIGITEL)** e **`ibge.pns` (PNS):** Doenças crônicas e fatores de risco;
  - **`ans.*` (ANS)** e **`anvisa.sngpc` (ANVISA):** Saúde suplementar e farmacovigilância.
- [ ] **Fidelidade Histórica & Preservação de Colunas:** Suportar SIH pré-2008 (`199201_200712`), SIM pré-1996 (CID-9), bases preliminares (`PRELIM`), anos 2025/2026 e modo `schema_mode="canonical" | "raw" | "enriched"` sem descartar colunas originais.
- [ ] **Tabelas Oficiais Embutidas (Sempre Offline):** CID-10 completa (~14.000 códigos em PT-BR), 5.570 municípios IBGE (região de saúde CIR, UF, centróides) e **denominadores populacionais oficiais** (IBGE Censos + Estimativas TCU por município, sexo e faixa etária).

---

## 3. Frente 2 — Desempenho

**Meta:** *Processar em segundos no notebook de um pesquisador o que concorrentes levam minutos ou travam por falta de RAM.*

- [ ] **Motor SQL Colunar Embarcado (`Apache DataFusion`):** Consultas SQL vetorizadas 100% em Rust sobre o cache Hive-Parquet local e espelho `brhealth-data` — com velocidade de DuckDB/BigQuery e custo zero de nuvem.
- [ ] **Streaming & Pushdown de Filtros:** Filtrar por UF, município, ano, mês e prefixo CID-10 durante a leitura Parquet/Arrow (*predicate pushdown* e *projection pushdown*) para carregar apenas as colunas e linhas necessárias.
- [ ] **Bindings Nativos Zero-Copy em Todos os Ecossistemas:**
  - Python (PyO3 + PyCapsule + Polars/PyArrow/Pandas + DLPack PyTorch — já existente, otimizar `fetch` paralelo multi-ano/multi-UF);
  - **R Nativo (`crates/brhealth-r` via `extendr`):** Zero dependência de Python/`reticulate`, entregando `arrow::Table` e `tibble` mais rápido que `healthbR` e `microdatasus`;
  - CLI, C++20 e Java 21+ Panama FFM.
- [ ] **Benchmark Público Reproduzível ("Corrida do DATASUS"):** Comparativo aberto e automatizado (tempo + pico de RAM) entre **BRHealth vs. `healthbR` vs. `PySUS` vs. `microdatasus`** em cargas reais (ex.: 12 milhões de AIHs do SIH Brasil).

---

## 4. Frente 3 — Usabilidade (Para Quem Não Sabe TI Nem Estatística/Probabilidade)

**Meta:** *Qualquer médico, enfermeiro, residente ou gestor municipal consegue fazer uma análise epidemiológica correta em minutos — sem escrever código e sem cair em armadilhas estatísticas.*

### 4.1 Camada Zero-Código (Linguagem Natural + App Visual)
- [ ] **Assistente Conversacional Dual-Mode via `crates/brhealth-mcp`:**
  - **Modo Remoto (`--http` / Streamable HTTP sobre HTTPS):** Conecta direto no chat do **Google Gemini Web** e **ChatGPT Web** (`@BRHealth`), sem instalar nada no computador do médico/enfermeiro;
  - **Modo Local (`--stdio`):** Roda 100% offline no **Claude Desktop, Antigravity, Cursor ou Ollama local** para privacidade total (LGPD) e dados nominais internos.
  - Consulte a especificação completa em [docs/ai/BRHEALTH_MCP_SPEC.md](../ai/BRHEALTH_MCP_SPEC.md).
- [ ] **`BRHealth Studio` (App Desktop em Tauri — O Substituto do TabNet):**
  - Instalador em 2 cliques (Windows/macOS/Linux) — sem Python, sem R, sem terminal;
  - Interface limpa em português com **Chat + Filtros Visuais + Mapas + Gráficos interativos**;
  - 100% Local-First (compatível com LGPD e uso offline em secretarias/hospitais).

### 4.2 Piloto Automático Bioestatístico (Para Quem Não Sabe Estatística)
O grande diferencial humano do BRHealth: o sistema **protege, corrige e explica** automaticamente em linguagem clínica acessível:
- [ ] **Escolha Automática do Denominador e da Métrica:** O usuário não precisa saber qual fórmula usar nem onde achar a população do IBGE. Se pedir *"mortalidade em Campinas vs. São Paulo"*, o BRHealth busca a população oficial, calcula a **taxa por 100 mil habitantes** e aplica automaticamente a **Padronização Direta pela OMS**.
- [ ] **Guardrails Metodológicos em Português Simples:**
  - *Viés Etário:* *"Atenção: o município A tem população mais idosa que o B. Por isso, usamos a taxa padronizada por idade (OMS) para a comparação ser justa."*
  - *Pequenos Números ($N < 20$):* *"Como houve poucos casos neste ano, a taxa varia muito por acaso (intervalo de confiança largo). Recomendamos agrupar 3 a 5 anos ou usar a taxa suavizada."*
  - *Qualidade do Dado:* *"Alerta: os dados de 2025 ainda são preliminares no DATASUS"* ou *"X% dos óbitos estão como causa mal definida (R00–R99), o que pode subestimar causas específicas."*
- [ ] **Tradutor Estatístico Multilíngue (`PT-BR`, `EN`, `ES`) — "O que esse número significa na prática?":** Todo indicador (IC 95%, p-valor, SMR, APVP, ROI, Moran's I), alerta de guardrail, mensagem de erro pedagógica e seção de Métodos vem no idioma escolhido pelo usuário (`lang="pt" | "en" | "es"`), sem jargão hermético — abrindo o BRHealth para o Brasil, América Latina (OPAS/PAHO) e pesquisadores globais (OMS/WHO).
- [ ] **Rotulagem Semântica Automática Multilíngue (`labels=True, lang="pt"|"en"|"es"`):** Nunca mostrar `"RACACOR=4"`, `"SEXO=2"` ou `"3550308"` — mostrar rótulos oficiais traduzidos em **Português, Inglês ou Espanhol** (ex.: `"Asma"` / `"Asthma"` / `"Asma"`).
- [ ] **Núcleo de Internacionalização (`domain/i18n.rs`):** Enum `Locale { PtBr, En, Es }` compartilhado por todas as camadas (Rust Core, Python, R, CLI, `brhealth-mcp` e `BRHealth Studio`), já preparado para receber novos idiomas no futuro sem refatoração.

### 4.3 Usabilidade de APIs, Descoberta de Bases & Documentação Viva (DX de Excelência)
Concorrentes como `healthbR`, `microdatasus` e `Base dos Dados` brilham porque o usuário consegue **entender cada base, suas colunas e seus códigos sem sair do código ou da documentação**. O BRHealth deve superar isso com APIs autoexplicativas:

- [ ] **API Ultra-Simples de 1 Linha (Python, R e CLI):**
  - Atalhos diretos por sistema: `brhealth.sim(...)`, `brhealth.sih(...)`, `brhealth.sinasc(...)`, `brhealth.sinan(...)`, `brhealth.sisab(...)`, `brhealth.cnes(...)`;
  - Parâmetros consistentes em todas as bases: `uf` ou `ufs=["SP","RJ"]`, `municipality="Campinas"` (aceita nome ou código IBGE!), `year` ou `years=range(2020, 2025)`, `month` ou `months`, `cause="I"` (prefixo CID-10), `labels=True`, `schema_mode="canonical" | "raw" | "enriched"`.
- [ ] **4 Verbos de Introspecção em Toda Base (Auto-Documentação):**
  - `info("datasus.sim")`: cobertura real (anos definitivos vs. preliminares), órgão oficial, tamanho estimado, limitações conhecidas e como citar;
  - `variables("datasus.sim")`: lista todas as colunas (brutas e canônicas), tipo Arrow, descrição em PT-BR e % típica de preenchimento;
  - `dictionary("datasus.sim", column="RACACOR")`: tabela completa de códigos → rótulos oficiais do Ministério da Saúde/IBGE;
  - `available_periods("datasus.sim", uf="SP")`: mostra exatamente quais anos/meses existem no servidor e no cache local.
- [ ] **Utilitários de Exploração & Exportação Direta no `RecordBatchWrapper`:**
  - `batch.quality_report()` (completude, nulos, inconsistências biológicas), `batch.missing_values()`, `batch.diff(outro_batch)`, `batch.to_excel("relatorio.xlsx")`, `batch.to_parquet(...)`, `batch.to_polars()`, `batch.to_pandas()`, `batch.to_duckdb()`.
- [ ] **Mensagens de Erro Pedagógicas (Nunca Crípticas):**
  - Em vez de erro genérico de FTP/HTTP, orientar com precisão: *"SIM 2026 ainda não foi publicado pelo DATASUS. Último ano definitivo: 2023; preliminar: 2024."* ou *"UF 'XX' inválida. Use uma das 27 UFs (ex.: 'SP', 'AC')."*
- [ ] **Catálogo Vivo de Fichas Técnicas (`docs/CATALOGO_BASES.md` gerado automaticamente):**
  - Uma ficha completa para cada base (o que mede, limitações, dicionário de variáveis, dicas epidemiológicas) com exemplos copiáveis lado a lado em **Python, R, CLI e Linguagem Natural (MCP)** — gerado a partir dos próprios metadados do `brhealth-core` para nunca ficar desatualizado.

---

## 5. Frente 4 — Inovação

**Meta:** *Criar capacidades que nenhum concorrente no Brasil possui — mudando a categoria do produto.*

- [ ] **IA Determinística com Zero Alucinação (`crates/brhealth-mcp`):** Arquitetura híbrida onde o LLM traduz a intenção e explica os achados, mas **100% da busca, filtragem e matemática rodam no motor Rust/Arrow** — eliminando alucinação numérica em saúde pública.
- [ ] **Reprodutibilidade Criptográfica Completa (FAIR + W3C PROV-O):** Corrigir [`application.rs`](https://github.com/MarcelDevBr/brhealth/blob/9ce330d6ce7d2cb7423a05dc22eae705e971f201/crates/brhealth-core/src/domain/application.rs#L313-L321) para registrar **SHA-256 real dos bytes brutos**, todas as `pipeline_steps` executadas e snapshot *Time-Travel* — permitindo auditar qualquer número gerado (seja via código ou via IA).
- [ ] **Epidemiologia Espacial & Climática Nativa:**
  - Suavização **Bayesiana Empírica** + **Índice de Moran (Global e LISA)** sobre municípios e hexágonos **Uber H3 / Google S2**;
  - Cruzamento nativo entre saúde (SIH/SIM/SINAN) e clima/ambiente (INMET, BDQueimadas, Copernicus ERA5, OpenAQ).
- [ ] **Record Linkage Local (LGPD-Compliant):** Motor de vinculação determinística e probabilística (Fellegi-Sunter / Soundex-BR / Jaro-Winkler) rodando 100% offline na máquina da secretaria ou hospital — trazendo o poder do CIDACS/PCDaS para uso local privado.
- [ ] **Bioestatística Avançada Embutida:** Intervalos de Confiança de 95% (Poisson / Byar / Gamma), Padronização Indireta (SMR), Mortalidade em Excesso (baseline 5 anos) e Semana Epidemiológica oficial (MS/OMS).

---

## 6. Frente 5 — Utilidade Real (Do Consultório ao Ministério da Saúde)

**Meta:** *Entregar saídas prontas para o trabalho real do dia a dia — publicação acadêmica, gestão do SUS e sistemas hospitalares.*

- [ ] **Análise de Dados Primários de Pesquisa (Apoio a TCC / Iniciação Científica / Formulários):**
  - Além dos microdados públicos do SUS, permitir analisar planilhas locais de questionários (Google Forms / REDCap / CSV / Excel — ex.: escalas Likert e **Teoria do Comportamento Planejado - TCP** em pesquisas de enfermagem/saúde):
    - Estatística descritiva automática (média, mediana, DP, IIQ, frequências absolutas e relativas) com escolha automática paramétrica vs. não-paramétrica;
    - Confiabilidade de escalas (**Alfa de Cronbach**), correlações (**Spearman / Pearson**) e testes de associação (**Qui-quadrado / Fisher / Mann-Whitney / Kruskal-Wallis**);
    - Tudo executado deterministicamente em Rust, com **explicação em linguagem clínica simples (`PT/EN/ES`)** e **cruzamento direto com o contexto epidemiológico do DATASUS/IBGE** (ex.: perfil de feridas/úlceras/amputações no SIH/SIGTAP).
- [ ] **Pacote Pronto para Publicação Científica (*Research Bundle*):** Com 1 comando ou 1 clique, exportar um ZIP contendo:
  - Planilha `.xlsx`/`.csv` formatada e rotulada em PT-BR;
  - Gráficos `.png`/`.svg` prontos para artigo ou slide;
  - Texto da seção de **Métodos** (padrão SciELO/ABNT/Vancouver) com fórmulas e fontes oficiais;
  - **Manifesto FAIR W3C PROV-O (SHA-256)** + script reproduzível (SQL/Python/R) como material suplementar.
- [ ] **Receitas Prontas do SUS (Templates de 1 Clique no Studio e MCP):**
  1. **Economia da Atenção Primária (`SISAB` × `SIH`):** Cobertura ESF × Internações Evitáveis (CSAP) × Custo Evitável × ROI da APS;
  2. **Vigilância de Arboviroses:** Dengue/Chikungunya/Zika por Semana Epidemiológica + alerta de excesso de casos;
  3. **Mortalidade Prematura & Causas Evitáveis:** APVP/YLL + Taxa Padronizada OMS;
  4. **Saúde Materno-Infantil:** Mortalidade infantil/materna + pré-natal (SINASC + SIM);
  5. **Saúde Mental / Setembro Amarelo:** Perfil de lesões autoprovocadas e tendências;
  6. **Relatório Anual de Gestão (RAG) Municipal:** Consolidação automática de indicadores para secretarias de saúde.
- [ ] **Suite Completa de Validadores Brasileiros (`domain/transforms/validators.rs`):** Validadores zero-alocação em Rust para **CNS** (Módulo 11), **CNES**, **CBO**, **CRM/COREN** (somando-se a IBGE e SIGTAP).
- [ ] **Modo Educacional & Ponte do No-Code para o Código (Ensino Universitário e Formação em Saúde):**
  - **Modo Didático (`explain_mode="didactic"` no MCP, Studio e APIs):** Além do resultado, explica passo a passo *por que* aquele método foi escolhido (ex.: *"Por que usamos Mann-Whitney e não teste t?"*, *"Como interpretar o Alfa de Cronbach da sua escala?"*, *"Por que padronizar pela OMS?"*) com fórmula + analogia clínica em `PT-BR`, `EN` ou `ES`;
  - **Ponte Suave para Programação (`show_code=True`):** Em qualquer análise feita em linguagem natural ou no Studio, exibe opcionalmente o **código equivalente em 3 linhas (Python, R ou SQL)** comentado linha a linha — permitindo aprender ciência de dados no próprio ritmo, sem a barreira traumática inicial;
  - **Cadernos Didáticos Prontos para Sala de Aula:** Roteiros guiados com dados reais do SUS + exercícios + gabarito auditável para disciplinas de Epidemiologia, Bioestatística, Enfermagem e Saúde Coletiva.
- [ ] **Ponte para Saúde Suplementar & Healthtechs (Sustentabilidade Comercial):** Tabelas **TUSS / TISS**, dados **ANS** e mapeamento **HL7 FHIR / RNDS** — conectando pesquisa pública e mercado privado sob o modelo de duplo licenciamento comercial.

---

## 7. Cronograma Prático de Execução (6 Sprints)

| Sprint | Frentes Atendidas | Entregáveis Concretos |
| :--- | :--- | :--- |
| **Sprint 1** | Disponibilidade (P0) + Inovação | `MultiProtocolTransport`, fix cache Hive-Parquet (`month` + filtros), fix mirror fallback, SHA-256 real + `pipeline_steps` no FAIR, encoding CP1252 no DBF, testes golden reais. |
| **Sprint 2** | Disponibilidade + Utilidade | Decodificadores CSV/JSON/Parquet/ZIP reais, fontes **SISAB/e-SUS, VIGITEL, PNS, ANS, ANVISA** + APIs reais (SIDRA, WHO GHO, OpenAQ) + validadores **CNS/CNES/CBO/CRM**. |
| **Sprint 3** | Desempenho + Disponibilidade + Usabilidade de APIs | **Apache DataFusion SQL**, espelho Parquet **`brhealth-data`**, tabelas completas (CID-10, 5.570 municípios, populações IBGE), **API 1-linha + 4 verbos (`info`, `variables`, `dictionary`, `available_periods`) + `labels=True` + geração automática do `docs/CATALOGO_BASES.md`**. |
| **Sprint 4** | Usabilidade + Inovação + Utilidade | **Servidor Unificado Rust (`crates/brhealth-mcp`: `/mcp` + `/api/v1` + `/receipt/{id}`)** com suporte a **Gemini Web / ChatGPT Web / Claude / Ollama**, **Piloto Automático Bioestatístico (`PT/EN/ES`)**, **Tool 7 (`analyze_research_survey` para TCC/TCP)** e **`export_research_bundle`** (Excel + Gráfico + Métodos + FAIR). |
| **Sprint 5** | Desempenho + Inovação | **`crates/brhealth-r`** (R nativo via `extendr`), IC 95%, SMR, Excesso de Mortalidade, Bayesiano Empírico, Moran's I, Linkage Local e **Benchmark Público ("Corrida do DATASUS")**. |
| **Sprint 6** | Usabilidade + Utilidade + Escala | **`BRHealth Studio`** (App Desktop Tauri No-Code com as 6 Receitas Prontas do SUS) + ponte TUSS/FHIR + publicação PyPI/CRAN/crates.io/Homebrew/WinGet + artigo científico (JOSS/CSP). |

---

## 8. Guias Relacionados de Desenvolvimento com IA no Antigravity

- 🤖 **[Playbook de Desenvolvimento com IA no Antigravity](ANTIGRAVITY_DEV_PLAYBOOK.md):** Como dominar Skills, Rules, Hooks, MCPs e Slash Commands neste projeto.
- 🐝 **[Catálogo de Agentes Independentes](AGENTES_INDEPENDENTES.md):** 6 agentes prontos para lançar em paralelo e acompanhar nas frentes do BRHealth.
- 🔌 **[Especificação Técnica do `brhealth-mcp`](../ai/BRHEALTH_MCP_SPEC.md):** Arquitetura Dual-Mode (`stdio` + `Streamable HTTP`) para ChatGPT Web, Gemini Web, Claude e Ollama.
- 🛡️ **[Segurança dos Dados, Consistência e Guardrails Anti-Alucinação](../ai/DATA_SAFETY_AND_GUARDRAILS.md):** Blindagem em 4 camadas para garantir zero dados inventados, consistência biológica/estatística, política *Fail-Closed* na IA e LGPD ($k$-anonimato).
