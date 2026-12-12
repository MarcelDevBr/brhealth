# Segurança dos Dados, Consistência e Guardrails Anti-Alucinação — BRHealth

> **Princípio Inegociável:** Em saúde pública, **um dado inventado, silenciosamente preenchido ou estatisticamente inconsistente é pior do que nenhum dado** — porque pode induzir decisões clínicas, artigos científicos ou políticas públicas erradas. O BRHealth adota tolerância zero a dados fabricados, tanto no motor Rust quanto na camada de IA (`brhealth-mcp`).
>
> *Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.*  
> *Licenciado sob a GNU Affero General Public License v3 (AGPLv3) com opção de licenciamento comercial exclusivo.*

---

## 1. As 4 Camadas de Blindagem de Dados do BRHealth

```mermaid
flowchart TD
    RAW["Dados Brutos (DATASUS / IBGE / APIs)"] --> L1["Camada 1: Integridade na Ingestão<br/>(SHA-256 real, Zero Stubs, Zero Defaults Fictícios)"]
    L1 --> L2["Camada 2: Motor de Consistência<br/>(Regras Biológicas, Temporais, IBGE, CID-10 + DataQualityReport)"]
    L2 --> L3["Camada 3: Guardrails Anti-Alucinação na IA<br/>(Cálculo 100% Rust, Fail-Closed, Citação SHA-256 Obrigatória)"]
    L3 --> L4["Camada 4: Privacidade & Segurança (LGPD)<br/>(k-Anonimato k>=5, SQL Read-Only, Modo Local Offline)"]
```

---

## 2. Camada 1 — Bloqueio de Dados Inventados na Origem (Rust Core)

Durante a auditoria do código atual, identificamos **armadilhas reais** onde o sistema poderia gerar dados falsos silenciosamente. Todas devem ser erradicadas:

1. **Fim dos "Defaults Fictícios" (Regra de Nulidade Estrita):**
   - **Problema detectado no código:** Em adaptadores como [`inmet.rs`](file:///home/marcel/Desenvolvimento/Projetos/brhealth/crates/brhealth-core/src/sources/environmental/inmet.rs#L53-L68) (que preenche lat/lon ausente com `-23.55052, -46.6333` — São Paulo — e data com `2024-01-01`), [`sih.rs`](file:///home/marcel/Desenvolvimento/Projetos/brhealth/crates/brhealth-core/src/sources/datasus/sih.rs#L45) (`DIAG_PRINC` ausente virando `"Z00"`) e [`sim.rs`](file:///home/marcel/Desenvolvimento/Projetos/brhealth/crates/brhealth-core/src/sources/datasus/sim.rs#L44) (`CAUSABAS` ausente virando `"R99"`), valores faltantes viram dados sintéticos silenciosamente.
   - **Regra obrigatória:** Campo ausente ou inválido na origem **DEVE permanecer `null` (Arrow Nullable)** — nunca substituído por valores inventados. A taxa de nulos é reportada explicitamente no `DataQualityReport`.
2. **Proibição de Falha Silenciosa (`RecordBatch::new_empty`):**
   - Se o download falhar, o servidor mudar o layout ou o parser não reconhecer o formato, o motor **DEVE retornar `Err(PortError::...)`** com diagnóstico claro — nunca devolver um lote vazio fingindo sucesso.
3. **Integridade Criptográfica Real (SHA-256):**
   - Calcular SHA-256 sobre os **bytes brutos recebidos** (nunca sobre a URL) e validar a integridade do arquivo Parquet ao ler do cache Hive-Parquet.

---

## 3. Camada 2 — Gate de Consistência dos Dados (`DataQualityReport`)

Todo `PipelineExecutionResult` emitido pelo motor deve carregar um **`DataQualityReport`** auditável, validando automaticamente **4 dimensões de consistência**:

### 3.1 Consistência Biológica e Clínica
- **Sexo × CID-10:** Sinalizar/quarentenar causas estritamente femininas (Cap. XV `O00–O99`, `C51–C58`) em sexo masculino e masculinas (`C60–C63`, `N40–N45`) em sexo feminino.
- **Idade × CID-10:** Causas perinatais (`P00–P96`) em indivíduos $> 1$ ano; demências senis (`G30`, `F00–F03`) em crianças $< 15$ anos; idades biologicamente impossíveis ($> 130$ anos).
- **Quarentena Auditável (Sem Apagar Silenciosamente):** Registros inconsistentes não são "sumidos" em segredo — recebem uma coluna booleana `_is_consistent` e são contabilizados no `DataQualityReport` para o pesquisador decidir se exclui ou inspeciona.

### 3.2 Consistência Temporal e Financeira
- `DT_SAIDA < DT_INTER` (alta hospitalar anterior à internação);
- `DTOBITO < DTNASC` (óbito anterior ao nascimento);
- Datas futuras (posteriores à data atual UTC) ou fora do ano de competência solicitado;
- `VAL_TOT < 0` ou `DIAS_PERM > 3650` (valores negativos ou extremos sinalizados como anomalias).

### 3.3 Consistência Territorial e Ontológica
- Códigos municipais IBGE validados pelo **Dígito Verificador Luhn Módulo 10** e existência na tabela oficial dos **5.570 municípios**;
- Códigos CID-10 validados contra a tabela oficial (~14.000 subcategorias);
- Códigos SIGTAP (10 dígitos) e identificadores CNS (Módulo 11), CNES e CBO validados estruturalmente.

### 3.4 Consistência Estatística e Qualidade Epidemiológica (Critérios OMS / MS)
- **Invariantes matemáticos obrigatórios:** Taxas nunca negativas; proporção CSAP estritamente em $[0\%, 100\%]$; soma das partes igual ao total;
- **Qualidade do SIM (OMS):** Dispara alerta automático se a proporção de **causas mal definidas (Capítulo XVIII — R00–R99)** ultrapassar **10%** (sinal de subregistro/baixa qualidade do preenchimento);
- **Completude:** Dispara alerta se qualquer variável usada no cruzamento (ex.: `RACACOR`, `ESC`, `IDADE`) tiver **$> 15\%$ de campos ignorados/nulos**;
- **Status Temporal:** Sinaliza automaticamente se o ano consultado ainda é **preliminar** no Ministério da Saúde.

---

## 4. Camada 3 — Guardrails Anti-Alucinação na IA (`brhealth-mcp`)

Mesmo quando o usuário conversa através de um **LLM externo** (**ChatGPT Web, Google Gemini Web, Claude Desktop ou Ollama**), o servidor MCP impõe **6 travas concretas contra alucinação e erros metodológicos**:

1. **Zero Matemática no LLM (Tudo Pré-Calculado e Formatado):**
   - O modelo de linguagem nunca soma, divide, arredonda ou estima taxas. Toda agregação, porcentagem, IC 95% e variação temporal chega pronta e formatada pelo **Rust + Apache DataFusion**.
2. **Tabela Pré-Renderizada pelo Rust (`verified_markdown_table`):**
   - Toda consulta analítica devolve uma tabela Markdown gerada deterministicamente pelo Rust (com rótulos no idioma escolhido, unidades, $N$ analisado e rodapé de qualidade) junto à instrução para o LLM reproduzi-la *verbatim*, sem alterar números.
3. **Ferramentas Estritamente Tipadas (Sem SQL Livre para Usuários Finais):**
   - LLMs erram `JOIN` e `GROUP BY` em SQL livre (causando contagens duplicadas silenciosas). Para pesquisadores da saúde, o MCP expõe tools tipadas por JSON Schema (`compute_epidemiological_report`, `query_health_data` com enums validados) onde o LLM apenas escolhe parâmetros e o **Rust monta a consulta validada**.
4. **Política *Fail-Closed* (Recusa Segura):**
   - Se o usuário perguntar sobre um ano inexistente (ex.: *"SIM 2027"*), um município inexistente ou uma fonte indisponível sem cache, a tool retorna `"status": "DATA_UNAVAILABLE"` com ordem explícita: *"PARE. Informe ao usuário que este dado não existe ou está indisponível; é PROIBIDO estimar, extrapolar ou usar memória de treinamento."*
5. **Recibo de Auditoria em 1 Clique (Trava Definitiva Zero-LLM):**
   - Todo cálculo gera um **Recibo de Verificação** (HTML / `.xlsx` + manifesto **W3C PROV-O** com `sha256_raw`, fonte, período e $N$ analisado) produzido **100% pelo Rust, sem passar pelo LLM**. Antes de publicar ou apresentar qualquer número, o pesquisador confere em 1 clique que o valor do chat bate bit a bit com o dado oficial do SUS.
6. **Guardrail Clínico (Associação ≠ Causalidade) + Proibição de Mocks:**
   - Toda resposta observacional inclui o aviso de que dados ecológicos do SUS indicam **associação populacional, não causalidade individual**;
   - `MockTransport` e dados sintéticos ficam estritamente restritos a `#[cfg(test)]` — fisicamente impossíveis no binário de produção ou no MCP.

---

## 5. Camada 4 — Privacidade, LGPD e Segurança Operacional

Complementando [`docs/LGPD_GOVERNANCE.md`](../LGPD_GOVERNANCE.md):

- **$k$-Anonimato Automático no MCP Remoto (`--http`):** Em consultas públicas via ChatGPT/Gemini Web, qualquer célula agregada com contagem **$1 \le N < 5$** (ex.: 1 óbito por doença rara em município pequeno) é automaticamente suprimida (`"< 5 (suprimido por LGPD)"`) para impedir reidentificação indireta.
- **DataFusion Estritamente *Read-Only* e *Sandboxed*:**
  - Bloqueio de comandos DDL/DML (`DROP`, `INSERT`, `COPY TO`), sem acesso arbitrário ao sistema de arquivos;
  - *Timeout* máximo de execução (ex.: 15s), limite de memória por consulta e teto de linhas retornadas ao LLM (apenas agregações compactas).
- **Separação Público vs. Privado:**
  - Servidor remoto (`--http`): apenas microdados públicos desidentificados;
  - Binário local (`--stdio` / `BRHealth Studio`): dados nominais de hospitais/secretarias e *Record Linkage* rodando 100% offline na máquina da instituição.

---

## 6. Checklist de Verificação (Definition of Done de Segurança)

Nenhuma fonte nova ou tool MCP entra em produção sem passar por estes 5 checks:
- [ ] Zero valores default fictícios (lat/lon, datas, CIDs ou IBGEs inventados) — ausências preservadas como `null`;
- [ ] Zero `RecordBatch::new_empty` engolindo erros;
- [ ] `DataQualityReport` populado e anexado ao resultado;
- [ ] Hash SHA-256 calculado sobre os bytes brutos reais;
- [ ] Testes automatizados de consistência (incluindo teste negativo: dado inválido/ano inexistente deve falhar de forma explícita, nunca inventar resposta).
