<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Protocolo de Reprodutibilidade — Benchmarks BRHealth ("Corrida do DATASUS")

Este diretório reúne os scripts de comparação reprodutível entre o **BRHealth** e as ferramentas de referência do ecossistema brasileiro de dados em saúde coletiva (**PySUS**, **healthbR** e **microdatasus**), em complemento aos micro-benchmarks nativos em Rust/Criterion definidos em [`crates/brhealth-core/benches/core_benchmarks.rs`](../crates/brhealth-core/benches/core_benchmarks.rs).

---

## 1. Verificação Criptográfica da Fixture Canônica (FAIR / W3C PROV-O)

Todos os benchmarks locais de descompressão `.dbc` e decodificação DBF CP1252 utilizam a fixture real do **Sistema de Informações sobre Mortalidade (SIM/DATASUS — Acre, 2022, 4.159 óbitos)**:

| Atributo | Valor |
|---|---|
| Arquivo | `crates/brhealth-core/tests/fixtures/doac2022.dbc` |
| Tamanho comprimido (`.dbc`) | `330.228 bytes` (~323 KiB) |
| Tamanho descomprimido (`.dbf`) | `2.040.728 bytes` (~2,04 MiB, 4.159 linhas × 86+ colunas) |
| Hash **SHA-256** esperado | `04a015b690068baeb42e7e83165e3b9de43f2881bebdf46f0eea5ad0b9984a51` |

Antes de iniciar qualquer sessão de benchmark, valide a integridade do artefato:

```bash
sha256sum crates/brhealth-core/tests/fixtures/doac2022.dbc
```

---

## 2. Captura Obrigatória de Hardware e Toolchain

Para garantir auditabilidade científica (Software Paper / Track T1), registre o ambiente de execução antes de publicar medições:

```bash
uname -a
lscpu | grep -E "Model name|Architecture|CPU\(s\)|Thread|Core|MHz"
free -h
rustc --version
cargo --version
python3 --version
Rscript --version
```

---

## 3. Regras de Cache (Cold vs. Warm)

1. **Micro-benchmarks de CPU (Criterion / Rust)**:
   - Executados inteiramente em memória sobre buffers pré-carregados (eliminando variância de disco e rede).
   - O Criterion realiza fase explícita de *warm-up* antes de coletar amostras e reporta intervalo de confiança bootstrap de 95% (`[low, est, high]`).
2. **Corrida Local de Descompressão (`.dbc` → Arrow / DataFrame)**:
   - Executar com `--warmup 1 --runs 5` para isolar o custo computacional (page cache aquecido).
   - Para medir **cold start de disco** (Linux com permissão root), esvazie o page cache antes da rodada ou reinicie o processo entre medições.
3. **Corrida de Ingestão Completa (Rede + Cache-First)**:
   - **Cold cache**: remova o cache local (`rm -rf ~/.brhealth/cache` e diretórios equivalentes dos competidores) antes de medir o tempo ponta a ponta (FTP/HTTP + descompressão + gravação Parquet).
   - **Warm cache**: mantenha o cache Hive-Parquet preenchido para medir latência de recarga Zero-Copy em pipelines iterativos de pesquisa.

---

## 4. Comandos de Execução

### 4.1 Micro-benchmarks Nativos (Rust / Criterion)

```bash
# Modo rápido (ideal para validação em desenvolvimento / CI local)
cargo bench -p brhealth-core --bench core_benchmarks -- --sample-size 20 --measurement-time 2 --warm-up-time 1

# Modo publicação (100 amostras padrão do Criterion)
cargo bench -p brhealth-core --bench core_benchmarks
```

### 4.2 Corrida em Python: BRHealth vs. PySUS

```bash
python3 benchmarks/run_datasus_race.py --runs 5 --warmup 1
# Para salvar a tabela Markdown gerada:
python3 benchmarks/run_datasus_race.py --runs 5 --warmup 1 --output target/bench_python.md
```

### 4.3 Corrida em R: BRHealth vs. `healthbR` vs. `microdatasus`

```bash
Rscript benchmarks/run_datasus_race.R --uf AC --year 2022 --runs 3 --warmup 1
# Para salvar a tabela Markdown gerada:
Rscript benchmarks/run_datasus_race.R --uf AC --year 2022 --runs 3 --warmup 1 --output target/bench_r.md
```

---

## 5. Política de Transparência Científica

- **Zero números inventados**: resultados publicados em [`docs/BENCHMARKS.md`](../docs/BENCHMARKS.md) devem provir exclusivamente de execuções reais com registro de hardware, versão do compilador e data.
- **Degradação graciosa**: competidores não instalados são marcados como `SKIPPED` com o comando exato de instalação, nunca simulados ou extrapolados.
