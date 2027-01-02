# Playbook de Desenvolvimento com IA no Antigravity — BRHealth

> ⚠️ **Registro histórico (2026).** Planejamento da versão 0.1.0, não atualizado. Parte do que aparece como pendente já foi feita ou descartada. Para contribuir, siga o [Guia de Contribuição](https://github.com/MarcelDevBr/brhealth/blob/main/CONTRIBUTING.md).

> **Objetivo:** Guia prático e divertido para transformar o **BRHealth** no seu laboratório pessoal de engenharia com Inteligência Artificial no **Antigravity** — dominando **Rules, Skills, Agentes Independentes, MCP Servers, Hooks e Slash Commands** enquanto constrói uma ferramenta real para pesquisadores da saúde.
>
> *Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.*  
> *Licenciado sob a GNU Affero General Public License v3 (AGPLv3) com opção de licenciamento comercial exclusivo.*

---

## 1. Como o Ecossistema do Antigravity Funciona no BRHealth

O repositório já nasce muito bem estruturado para trabalhar com agentes de IA. Entender cada peça permite combinar tudo como blocos de LEGO:

| Peça | Onde Fica no Projeto | Quando Carrega | Para Que Serve no BRHealth |
| :--- | :--- | :--- | :--- |
| **Rules** | [`AGENTS.md`](https://github.com/MarcelDevBr/brhealth/blob/main/AGENTS.md) e `.agents/rules/*.md` | Sempre (ou por decisão do modelo) | Leis invioláveis: Hexagonal DOD, zero `unwrap()`, Clippy `-D warnings`, copyright AGPLv3, rigor LaTeX. |
| **Skills** | `.agents/skills/<nome>/SKILL.md` | Sob demanda (*Progressive Disclosure*) | "Manuais de procedimento" que ensinam o agente a fazer tarefas específicas passo a passo sem poluir o contexto. |
| **Agentes Independentes** | Lançados via subagentes ou `/teamwork` | Paralelo em background | "Desenvolvedores especialistas" que trabalham em paralelo (em branches isoladas) em frentes diferentes enquanto você acompanha. |
| **MCP Servers** | `mcp_config.json` (e o futuro `crates/brhealth-mcp`) | Quando o agente chama ferramentas externas | Dão "mãos e olhos" ao agente (GitHub, bancos de dados, e o próprio motor BRHealth acessível no ChatGPT/Gemini!). |
| **Hooks** | `hooks.json` | Em eventos do ciclo de vida do agente | Automação determinística antes/depois de edições (ex.: rodar `cargo fmt` ou bloquear `unwrap()` automaticamente). |
| **Plugins** | `plugins/<nome>/plugin.json` | Pacote único instalável | Empacotar no futuro as Skills + Rules + `brhealth-mcp` para qualquer pesquisador instalar com 1 clique. |

---

## 2. Slash Commands do Antigravity: Quando Usar Cada Um

Use estes atalhos diretamente no chat do Antigravity para mudar o "modo de operação" da IA conforme o tamanho do desafio:

| Comando | Quando Usar no BRHealth | Exemplo Real |
| :--- | :--- | :--- |
| **`/plan`** | Antes de mexer em arquitetura complexa ou criar um crate novo. | `/plan criar o crate crates/brhealth-mcp com suporte Dual-Mode stdio e Streamable HTTP` |
| **`/grill-me`** | Quando você tem uma ideia legal mas ainda quer refinar requisitos via perguntas rápidas. | `/grill-me quero criar o Piloto Automático Bioestatístico para médicos que não sabem estatística` |
| **`/teamwork`** | Quando quiser lançar **vários agentes independentes em paralelo** trabalhando juntos no mesmo objetivo! | `/teamwork executar a Sprint 1: um agente corrige MultiProtocolTransport, outro corrige Hive-Parquet cache e outro corrige DBF CP1252` |
| **`/goal`** | Para tarefas longas (ex.: deixar rodando à noite) onde o agente só para quando tudo compilar e 100% dos testes passarem. | `/goal implementar decodificadores reais CSV/JSON para todas as fontes IBGE e globais com fixtures golden` |
| **`/boost`** | Para problemas difíceis de matemática, FFI, concorrência ou arquitetura que pedem raciocínio profundo e verificação rigorosa. | `/boost projetar o motor de Record Linkage probabilístico (Fellegi-Sunter) em Rust/Arrow sem cópia` |
| **`/learn`** | Sempre que você corrigir o agente ou resolver um pepino chato (ex.: quirk do FTP DATASUS) e quiser que ele **nunca mais esqueça**. | `/learn sempre testar decodificação de DBF com acentos em CP1252 e validar que o cache inclui month` |
| **`/schedule`** | Para tarefas recorrentes ou temporizadores (ex.: checar saúde dos servidores DATASUS/IBGE ou rodar benchmark). | `/schedule toda sexta verificar se os endpoints FTP/HTTP do DATASUS e IBGE responderam 200` |
| **`/compact`** | Quando a conversa ficar longa e você quiser resumir o contexto sem perder o fio da meada. | `/compact` |

---

## 3. Novas Skills para Criar como Hobby (Aprendendo na Prática)

O projeto já possui 6 skills excelentes em `.agents/skills/` (`brhealth-core-architect`, `csap-health-economics`, `datasus-blast-decoder`, `fair-provenance-governance`, `ibge-spatial-harmonizer`, `scientific-software-quality`).

Para expandir o projeto nas **5 Frentes**, você pode criar (ou pedir para o agente criar) mais **4 Skills novas** em `.agents/skills/`:

1. **`.agents/skills/brhealth-mcp-builder/SKILL.md`**
   - *Ensina o agente:* Padrões de tools MCP em Rust (`stdio` + `Streamable HTTP`), schemas JSON claros para LLMs, formatação de respostas com guardrails e zero vazamento de dados sensíveis.
2. **`.agents/skills/datasus-source-validator/SKILL.md`**
   - *Ensina o agente:* Como criar ou auditar uma fonte `HealthDataSourceSPI` **sem nunca criar stub silencioso** — exigir fixture real, validar encoding CP1252, testar cache com `month` + `extra_filters`, e validar `num_rows() > 0`.
3. **`.agents/skills/epidemiology-guardrails/SKILL.md`**
   - *Ensina o agente:* Regras do **Piloto Automático Bioestatístico** (quando exigir padronização OMS, quando disparar alerta de $N < 20$, como escrever a explicação em 2 frases para médicos/enfermeiros sem jargão).
4. **`.agents/skills/brhealth-benchmark-runner/SKILL.md`**
   - *Ensina o agente:* Como rodar benchmarks reproduzíveis (Criterion + Python/R) comparando BRHealth contra `healthbR`, `PySUS` e `microdatasus`, gerando tabelas de tempo e pico de RAM em Markdown.

---

## 4. Ideias de Hooks e Automação para Brincar

Hooks são scripts que rodam automaticamente em eventos do agente — uma forma divertida de aprender automação determinística junto com IA:
- **Guard de Qualidade Pós-Edição:** Após editar qualquer arquivo `.rs` em `crates/`, rodar `cargo check --workspace` rápido ou checar se apareceu algum `.unwrap()` proibido em `src/`.
- **Guard de Copyright:** Verificar se todo arquivo novo criado em `crates/` ou `docs/` contém o cabeçalho perpétuo de copyright do projeto.
- **Relatório Semanal de Fontes:** Usar `/schedule` + `scripts/test_sources.py` para detectar quando o Ministério da Saúde ou IBGE mudar uma URL.

---

## 5. Trilha de Aprendizado (Hobby com Impacto Real)

Se quiser ir evoluindo passo a passo, se divertindo e vendo resultado concreto toda semana:

1. **Nível 1 — Orquestração Básica (Semana 1):** Use **`/plan`** + **`/teamwork`** para lançar 2 ou 3 agentes independentes da [lista de agentes](AGENTES_INDEPENDENTES.md) na **Sprint 1 (Blindagem P0)**. Acompanhe os agentes trabalhando em paralelo em branches separadas!
2. **Nível 2 — Criando sua Primeira Skill + MCP Local (Semana 2):** Crie a skill `brhealth-mcp-builder` e lance o agente para construir o **`crates/brhealth-mcp`** em modo `--stdio`. Conecte no próprio Antigravity ou Claude Desktop e faça perguntas em português sobre o SUS!
3. **Nível 3 — Piloto Automático Bioestatístico (Semana 3):** Use **`/grill-me`** para desenhar os guardrails estatísticos em português simples. Teste fazendo perguntas "pegadinha" (como comparar taxa bruta de cidade jovem vs. idosa) e veja o BRHealth corrigir a IA automaticamente.
4. **Nível 4 — MCP na Nuvem para ChatGPT & Gemini Web (Semana 4):** Ative o modo `--http` (**Streamable HTTP**) do `brhealth-mcp`, suba em um container gratuito/barato (Cloud Run ou Fly.io) conectado ao **`brhealth-data`** (Parquet) e teste usando `@BRHealth` direto no **Gemini Web** e **ChatGPT Web**!
5. **Nível 5 — Seu Próprio Plugin Antigravity + Studio (Mês 2+):** Empacote suas skills + `brhealth-mcp` como um **Plugin do Antigravity** e brinque construindo a interface visual no-code (**`BRHealth Studio`** em Tauri) para médicos e enfermeiros.

---

## Próxima Leitura
- 🐝 **[Catálogo de Agentes Independentes](AGENTES_INDEPENDENTES.md)** — Copie e cole os prompts para lançar agentes autônomos agora mesmo.
- 🔌 **[Especificação do `brhealth-mcp`](../ai/BRHEALTH_MCP_SPEC.md)** — Como construir o servidor MCP Dual-Mode para ChatGPT, Gemini, Claude e Ollama.
