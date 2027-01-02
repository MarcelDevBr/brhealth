# Framework de Engenharia Científica Multi-Agente — Lições, Padrões e Retrospectiva

> ⚠️ **Registro histórico (2026).** Descreve o processo de construção da versão 0.1.0 e não é atualizado. Números e funções citados podem não valer mais; veja [Decisões Metodológicas](../DECISOES_METODOLOGICAS.md) e o [CHANGELOG](https://github.com/MarcelDevBr/brhealth/blob/main/CHANGELOG.md).

> **Objetivo:** Transformar o processo de construção e evolução do **BRHealth** em um **framework reutilizável** (para você, outros pesquisadores e futuras publicações de Engenharia de Software em Mestrado/Doutorado), registrando honestamente **o que deu certo**, **o que não deu certo** e **por quê**.
>
> *Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.*  
> *Licenciado sob a GNU Affero General Public License v3 (AGPLv3) com opção de licenciamento comercial exclusivo.*

---

## 1. O Ciclo do Framework (Modelo PO/Arquiteto + Agentes Autônomos)

Este framework separa **decisão humana de alto nível** da **execução técnica paralela com verificação formal**:

```mermaid
flowchart LR
    A["1. Auditoria & Concorrentes<br/>(Evidência real do código)"] --> B["2. Plano & Fronteiras<br/>(Sem sobreposição de arquivos)"]
    B --> C["3. Martelo do PO<br/>(OK ou ajuste de rumo)"]
    C --> D["4. Execução Paralela<br/>(Agentes Especialistas)"]
    D --> E["5. Gate Formal Automático<br/>(fmt + clippy + test + proptest)"]
    E -->|Falhou| D
    E -->|100% Verde| F["6. Commit + Push + Board<br/>(STATUS_BOARD + RESEARCH_LOG)"]
    F --> G["7. Retrospectiva<br/>(O que deu certo vs. errado)"]
```

### Papéis Claros
- **Humano (PO / GP / Arquiteto / Scrum Master):** Define propósito, prioridades, restrições científicas (ex.: zero dados inventados, i18n `PT/EN/ES`) e **bate o martelo** no plano antes da execução.
- **Agente Coordenador:** Audita o código real, particiona o trabalho em fronteiras de arquivos sem conflito, lança agentes especialistas em paralelo, roda o gate integrado e mantém `STATUS_BOARD.md` + `RESEARCH_LOG.md`.
- **Agentes Especialistas Independentes:** Executam tarefas focadas dentro de suas fronteiras de arquivos, sob regras invioláveis (`AGENTS.md`) e gates automatizados.

---

## 2. Registro Vivo: O que Deu Certo ✅ vs. O que Não Deu Certo ❌

### ✅ O que Deu Certo (Replicar em Outros Projetos)

| Data | Prática / Padrão | Por que Funcionou | Evidência no BRHealth |
| :--- | :--- | :--- | :--- |
| 2026-12-12 | **Auditoria de código real antes do roadmap** | Evitou construir novas features (como MCP/IA) em cima de bugs silenciosos críticos. | Revelou 6 bugs P0 (cache sem `month`, transporte só FTP, DBF UTF-8 lossy, 16 fontes com stub/fallback vazio, SHA-256 na URL, defaults fictícios). |
| 2026-12-12 | **Particionamento estrito de arquivos entre agentes paralelos** | Permitiu rodar `core-hardening-agent` e `epi-guardrails-agent` simultaneamente no mesmo workspace sem conflito de edição. | Zero sobreposição entre infraestrutura/decoders e módulos novos de domínio puro (`i18n`, `guardrails`, `survey`, `validators`). |
| 2026-12-12 | **Pre-commit hook com `cargo fmt` + `cargo clippy`** | Bloqueia regressão de estilo e lint antes mesmo de entrar no histórico Git. | Validado em 3,2s no commit `34b056b`. |
| 2026-12-12 | **Painel único de status (`STATUS_BOARD.md`) + relato de 5 linhas** | Permite ao humano atuar como PO/Arquiteto sem precisar ler centenas de linhas de diff para saber o andamento. | Visibilidade instantânea dos 9 agentes, ADRs e bloqueios. |
| 2026-12-12 | **Arquitetura Unificada (`brhealth-core` → API + MCP + Recibo)** | Evita duplicar lógica de negócio entre Python/R/REST e ChatGPT/Gemini Web, e resolve alucinação numérica na raiz. | 1 único motor Rust alimenta todas as interfaces. |

### ❌ O que Não Deu Certo / Armadilhas Descobertas (Evitar Sempre!)

| Data | Armadilha / Erro | Consequência Observada | Correção Aplicada ao Framework |
| :--- | :--- | :--- | :--- |
| 2026-12-12 | **Testes tautológicos (`assert!(res.is_ok() \|\| res.is_err())`)** | A suíte de testes ficava "100% verde" mesmo quando 16 fontes não decodificavam nada de verdade (`test_each_source.rs`). | **Nova regra:** Todo teste de fonte exige *golden fixture* real e `assert!(batch.num_rows() > 0)`. |
| 2026-12-12 | **Fallbacks silenciosos (`Err(_) => RecordBatch::new_empty(...)`)** | Mascarava falhas de rede/parser fazendo o usuário achar que não havia casos/óbitos naquele município/ano. | **Nova regra:** Proibido engolir erro com lote vazio; retornar `Err(PortError::...)` explícito. |
| 2026-12-12 | **Defaults fictícios em campos ausentes (`lat = -23.55`, `CAUSABAS = "R99"`)** | Criava dados inventados silenciosamente (ex.: pontos ausentes do INMET caíam todos em São Paulo!). | **Nova regra:** Nulidade Estrita (Arrow Nullable `null`) + `DataQualityReport` obrigatório. |
| 2026-12-12 | **Documentação dizendo "100% implementado" sem validação end-to-end** | Criava falsa sensação de prontidão entre o backlog conceitual e a execução real com dados de produção. | **Nova regra:** Classificação explícita de maturidade (`Stable \| Beta \| RequiresApiKey`) + links auditados no CI. |
| 2026-12-13 | **Teste acoplado ao diretório HOME real (`~/.brhealth/cache`)** | `test_python_cache_manager` falhou na 1ª execução da Sprint 1 porque limpou um cache real antigo de 3 meses na máquina do usuário. | **Nova regra:** Testes de cache devem usar diretório temporário isolado (`tempfile::tempdir()`), nunca o `~/.brhealth/cache` real do usuário. |
| 2026-12-13 | **Agentes isolados por crate podem não notar assert cross-crate** | Na Sprint 2, `sources-integrator-agent` adicionou `datasus.sisab` (26→27) e validou `-p brhealth-core`, mas `brhealth-python` tinha assert `source_count() == 26`. | **Validou o papel do Coordenador:** O gate integrado `--workspace` capturou o descompasso em 20s antes do commit! |

---

## 3. Como Reutilizar Este Framework em Qualquer Projeto Científico

1. **Crie `AGENTS.md`** com as leis técnicas invioláveis do seu domínio (ex.: zero `unwrap()`, fórmulas em LaTeX, licença, nulidade estrita).
2. **Crie 3 documentos vivos de governança:**
   - `docs/ROADMAP_MELHORIAS.md` (frentes, concorrentes e sprints);
   - `docs/STATUS_BOARD.md` (painel PO/GP/Arquiteto/SM);
   - `docs/academic/RESEARCH_LOG.md` (métricas empíricas por sprint).
3. **Defina agentes com fronteiras claras de diretórios** e protocolo único: *Plano → OK do PO → Execução + Gate Formal → Commit/Push → Atualização do Board + Retrospectiva*.
4. **Atualize a tabela "✅ Deu Certo / ❌ Não Deu Certo" ao final de cada Sprint** — é exatamente esse registro honesto que transforma um projeto prático em **artigo científico sólido de Engenharia de Software**.
