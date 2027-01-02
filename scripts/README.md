# Scripts Operacionais e de Automação Multiplataforma - BRHealth

Este diretório reúne os scripts operacionais e executáveis para verificação contínua da qualidade analítica, testes de fontes de dados e manutenção de caches do **BRHealth**, projetados para funcionar de forma **100% agnóstica de sistema operacional (Linux, macOS e Windows)**.

---

## Modos de Execução por Sistema Operacional

O BRHealth oferece três formas equivalentes e independentes de executar os testes e tarefas de manutenção:

| Plataforma | Modo Recomendado | Alternativa Shell Nativa |
|---|---|---|
| **Universal (Qualquer OS)** | `python3 scripts/<script>.py` | Binário CLI `brhealth` / `cargo` |
| **Linux / macOS** | `./scripts/<script>.sh` | `python3 scripts/<script>.py` |
| **Windows (PowerShell)** | `.\scripts\<script>.ps1` | `python scripts\<script>.py` |
| **Windows (CMD)** | `python scripts\<script>.py` | `cargo run -p brhealth-cli -- ...` |

---

## 1. Execução Completa da Suíte de Testes

Executa o pipeline completo de validação do workspace: compilação estática, clippy rigoroso com `-D warnings`, testes unitários, testes de integração dos country packs, bindings Python (PyCapsule), doc-tests matemáticos, testes granulares das 28 fontes e testes da CLI binária.

```bash
# Universal (Linux, macOS, Windows)
python3 scripts/run_all_tests.py

# Linux / macOS (Bash)
./scripts/run_all_tests.sh

# Windows (PowerShell)
.\scripts\run_all_tests.ps1
```

---

## Status das Fontes (rede real)

Baixa e decodifica uma amostra de cada fonte e mostra `OK`, `SUSPEITA`, `VAZIA`, `ERRO` ou `CADASTRO` (a fonte exige um cadastro seu, como o IHME). Sai com código 1 se alguma falhar, o que permite agendar no CI. `OK` não garante que os valores estejam corretos.

```bash
python3 scripts/check_sources.py            # todas as fontes
python3 scripts/check_sources.py datasus    # filtra pelo identificador
cargo run -p brhealth-cli -- status --json  # saída para automação
```

O `test_sources.py` é diferente: usa dados simulados e não acessa a rede.

---

## 2. Limpeza de Caches Analíticos

Remove com segurança e de forma idempotente os caches analíticos persistentes na pasta do usuário (`~/.brhealth/cache` no Linux/macOS ou `%USERPROFILE%\.brhealth\cache` no Windows), particionamentos Hive-Parquet e eventuais artefatos temporários legados. Os caches do BRHealth são intencionalmente alocados no diretório do usuário para **garantir persistência entre reinicializações da máquina**.

```bash
# 1. Modo Universal via Python (Linux, macOS, Windows)
python3 scripts/clean_cache.py            # Preserva a pasta target/
python3 scripts/clean_cache.py --cargo    # Limpa também com 'cargo clean'

# 2. Modo Nativo Rust via CLI BRHealth (Zero dependências externas)
cargo run -p brhealth-cli -- clean-cache
cargo run -p brhealth-cli -- clean-cache --cargo

# 3. Linux / macOS (Bash)
./scripts/clean_cache.sh
./scripts/clean_cache.sh --cargo

# 4. Windows (PowerShell)
.\scripts\clean_cache.ps1
.\scripts\clean_cache.ps1 -Cargo
```

---

## 3. Situação Real das Fontes

Baixa e lê uma amostra de cada fonte direto da origem. Exige internet.

```bash
python3 scripts/check_sources.py           # todas as fontes
python3 scripts/check_sources.py datasus   # só o DATASUS
brhealth status                            # o mesmo, pela linha de comando
```

Resultados: `OK` (baixou, leu e continua como a referência), `MUDOU` (colunas ou linhas diferentes da referência), `SUSPEITA`, `VAZIA`, `ERRO` e `CADASTRO` (a fonte exige cadastro, caso do IHME). `OK` não quer dizer que todos os valores foram conferidos: veja [Decisões Metodológicas](../docs/DECISOES_METODOLOGICAS.md).

## 4. Testes por Fonte sem Internet (28 Fontes)

Usa trechos gravados no repositório. Não mostra se a fonte está no ar.

Permite testar de forma isolada, por grupo ou exaustiva cada uma das **28 fontes oficiais** suportadas pelo motor analítico BRHealth (DATASUS, IBGE, MDS, órgãos ambientais e fontes globais/supranacionais).

```bash
# Universal (Linux, macOS, Windows)
python3 scripts/test_sources.py --list               # Listar todas as 28 fontes
python3 scripts/test_sources.py --all                # Testar todas as 28 fontes
python3 scripts/test_sources.py --pack brasil        # Testar 21 fontes nacionais
python3 scripts/test_sources.py --pack global        # Testar 6 fontes globais
python3 scripts/test_sources.py datasus.sim          # Testar fonte individual SIM
python3 scripts/test_sources.py ibge.censo           # Testar fonte individual Censo
python3 scripts/test_sources.py copernicus_era5      # Testar fonte individual ERA5

# Linux / macOS (Bash)
./scripts/test_sources.sh --all
./scripts/test_sources.sh --pack datasus
./scripts/test_sources.sh datasus.sim

# Windows (PowerShell)
.\scripts\test_sources.ps1 -All
.\scripts\test_sources.ps1 -Pack ibge
.\scripts\test_sources.ps1 -Source datasus.sim

# Nativamente via Cargo (Qualquer OS)
cargo test --test test_each_source test_source_datasus_sim
cargo test --test test_each_source test_source_ibge_censo
cargo test --test test_real_excerpts test_source_global_copernicus_era5
```

---

## Licença e Direitos Autorais

Todos os scripts são licenciados sob a **GNU Affero General Public License v3 (AGPLv3)**.  
*Copyright (c) 2024-2027 Marcel <MarcelDevBr> and BRHealth Contributors.*

## Exemplos da documentação

`check_docs.py` executa os blocos de Python do README e de `docs/`, com dados reais. Precisa do `brhealth` instalado e de internet.

```bash
python3 scripts/check_docs.py
```

`check_markdown.py` confere links, títulos e sintaxe, para os textos funcionarem no GitHub e no site. Não precisa de internet e roda nos pull requests.

```bash
python3 scripts/check_markdown.py
```
