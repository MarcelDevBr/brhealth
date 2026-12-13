<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Benchmarks & Avaliação de Desempenho Científico — BRHealth

Este documento consolida a metodologia experimental, a especificação exata de hardware/toolchain, os **resultados reais medidos em Rust/Criterion** no motor `brhealth-core` e o protocolo reprodutível de comparação competitiva (**"Corrida do DATASUS"**) frente a **PySUS**, **healthbR** e **microdatasus**.

> **Compromisso de Integridade Científica**: Todos os tempos e vazões reportados abaixo foram medidos diretamente nesta máquina via `cargo bench` (Criterion v0.8.2). Nenhum dado de competidores externos é simulado ou interpolado; comparações diretas são executadas exclusivamente pelos scripts reprodutíveis em [`benchmarks/`](../benchmarks/README.md).

---

## 1. Ambiente de Execução (Hardware & Toolchain)

| Componente | Especificação Medida |
|---|---|
| **CPU** | AMD Ryzen 9 7900X3D 12-Core Processor (24 threads, até 5.66 GHz) |
| **Arquitetura / OS** | `x86_64` — Linux `7.3.7-arch1-1` (`PREEMPT_DYNAMIC`) |
| **Memória RAM** | 14 GiB |
| **Rust / Cargo** | `rustc 1.97.1 (8bab26f4f 2026-07-14)` / `cargo 1.97.1` |
| **Perfil de Compilação** | `bench` (`--release`, otimizado) |
| **Harness Estatístico** | Criterion `0.8.2` (`--sample-size 20 --measurement-time 2 --warm-up-time 1`) |
| **Python / R (Harnesses)** | Python `3.14.10` / R `4.6.2 (2026-10-29)` |
| **Fixture Canônica `.dbc`** | `crates/brhealth-core/tests/fixtures/doac2022.dbc` (SIM Acre 2022, 4.159 óbitos, 323 KiB comprimidos → 2,04 MiB DBF) |
| **SHA-256 da Fixture (FAIR)** | `04a015b690068baeb42e7e83165e3b9de43f2881bebdf46f0eea5ad0b9984a51` |

---

## 2. Metodologia de Medição

1. **Isolamento de I/O nos Micro-benchmarks de CPU**: Os buffers de entrada (incluindo o arquivo real `doac2022.dbc`, lotes de 10.000 identificadores e matriz Likert $N = 100, k = 15$) são carregados antes do laço de medição, utilizando `std::hint::black_box` para impedir eliminação de código morto (*dead-code elimination*) pelo compilador LLVM.
2. **Estimação Estatística (Bootstrap IC 95%)**: O Criterion executa aquecimento explícito (`1.0 s`) seguido de coleta amostral com regressão linear sobre iterações, reportando `[limite inferior, estimativa pontual, limite superior]` ao nível de confiança de 95%.
3. **Vazão (*Throughput*)**: Expressa em `MiB/s` (bytes comprimidos de `.dbc` ou bytes descomprimidos de `.dbf`) e `Melem/s` (milhões de registros validados/classificados por segundo).

Comando exato executado nesta rodada:

```bash
cargo bench -p brhealth-core --bench core_benchmarks -- --sample-size 20 --measurement-time 2 --warm-up-time 1
```

---

## 3. Resultados Reais Medidos (`brhealth-core` / Criterion)

### 3.1 Descompressão Nativa DATASUS `.dbc` (PKWARE DCL / Blast) & DBF CP1252 → Apache Arrow

Fixture real: `doac2022.dbc` (SIM/DATASUS Acre 2022 — **4.159 registros × 86+ colunas**).

| Benchmark | Tempo IC 95% `[low, est, high]` | Vazão Medida (`est`) | Interpretação Operacional |
|---|---|---|---|
| `dbc_blast_decompress_doac2022` | `[6.083 ms, 6.101 ms, 6.120 ms]` | **51.65 MiB/s** (entrada `.dbc`) | Descompressão 100% Rust segura (~327 MiB/s de saída `.dbf`) sem binários C externos |
| `dbf_cp1252_to_arrow_doac2022` | `[3.412 ms, 3.423 ms, 3.438 ms]` | **568.55 MiB/s** (entrada `.dbf`) | Decodificação CP1252 → Apache Arrow `RecordBatch` alinhado a 64 bytes |
| `dbc_end_to_end_arrow_doac2022` | `[8.236 ms, 8.270 ms, 8.305 ms]` | **38.10 MiB/s** (entrada `.dbc`) | Pipeline ponta a ponta `.dbc` → `RecordBatch` (**~503.000 linhas/s**) |
| `blast_empty_stream` | `[64.81 ns, 64.97 ns, 65.17 ns]` | — | Overhead mínimo de inicialização do decodificador Blast |

### 3.2 Validadores de Identificadores Brasileiros de Saúde (Lote de $N = 10.000$ códigos)

| Benchmark | Tempo IC 95% `[low, est, high]` | Vazão Medida (`est`) | Custo por Registro |
|---|---|---|---|
| `ibge_luhn_10k` (IBGE 7 dígitos, Luhn Mod-10) | `[88.45 µs, 88.82 µs, 89.24 µs]` | **112.58 Melem/s** | ~8.88 ns/código |
| `cns_mod11_10k` (CNS 15 dígitos, Módulo 11) | `[89.72 µs, 90.47 µs, 91.48 µs]` | **110.53 Melem/s** | ~9.05 ns/código |
| `tuss_8digit_10k` (TUSS 8 dígitos + classificação) | `[231.35 µs, 231.95 µs, 232.51 µs]` | **43.11 Melem/s** | ~23.20 ns/código |
| `combined_ibge_cns_tuss_10k` (Validação tripla) | `[406.29 µs, 408.30 µs, 410.19 µs]` | **24.49 Melem/s** | ~40.83 ns/tripla |
| `calculate_ibge_dv_sao_paulo` (unitário) | `[8.57 ns, 8.58 ns, 8.59 ns]` | — | ~8.58 ns/chamada |

### 3.3 Bioestatística, CSAP (Portaria 221/2008) & Intervalos de Confiança de Poisson/Byar (95%)

| Benchmark | Tempo IC 95% `[low, est, high]` | Vazão Medida (`est`) | Escopo |
|---|---|---|---|
| `classify_10k_and_byar_group_rates` | `[434.27 µs, 436.33 µs, 438.16 µs]` | **22.92 Melem/s** | Classificação CSAP de 10.000 CID-10 + 19 taxas com IC 95% Byar |
| `byar_poisson_ci95_10k_strata` | `[69.85 µs, 70.15 µs, 70.44 µs]` | **142.56 Melem/s** | 10.000 cálculos de taxa epidemiológica + IC 95% Poisson/Byar |
| `classify_cid10_batch` (8 CIDs canônicos) | `[324.74 ns, 325.79 ns, 327.06 ns]` | — | ~40.72 ns/CID-10 |

### 3.4 Psicometria de Pesquisas Primárias (TCC / TCP — $N = 100, k = 15$), Espacial H3 & HL7 FHIR R4 / RNDS

| Benchmark | Tempo IC 95% `[low, est, high]` | Escopo |
|---|---|---|
| `cronbach_alpha_n100_k15` | `[2.275 µs, 2.284 µs, 2.297 µs]` | Alfa de Cronbach ($\alpha$) em matriz Likert $100 \times 15$ |
| `spearman_rho_n100_tied_likert` | `[1.858 µs, 1.868 µs, 1.878 µs]` | Correlação de Spearman ($\rho$) com *midranks* exatos para empates ($N = 100$) |
| `cronbach_and_spearman_tcp_pipeline` | `[4.156 µs, 4.170 µs, 4.182 µs]` | Pipeline completo de confiabilidade + associação TCP ($N = 100, k = 15$) |
| `patient_and_condition_validate_serialize` | `[3.035 µs, 3.045 µs, 3.057 µs]` | Validação CNS/IBGE/CID-10/CSAP + serialização JSON HL7 FHIR R4 / RNDS (`BRIndividuo-1.0` + `BRDiagnosticoAvaliado`) |
| `coord_to_h3_res8` | `[251.33 ns, 251.87 ns, 252.41 ns]` | Indexação espacial hexagonal Uber H3 resolução 8 |

---

## 4. Protocolo "Corrida do DATASUS" vs. `PySUS`, `healthbR` e `microdatasus`

Para comparações ponta a ponta em ambientes de usuários Python e R, o repositório fornece dois harnesses reprodutíveis com verificação SHA-256 e medição de latência (`wall-clock`) + pico de memória (`tracemalloc` / `ru_maxrss` / `VmHWM`):

- **Python (`BRHealth` vs. `PySUS`)**: [`benchmarks/run_datasus_race.py`](../benchmarks/run_datasus_race.py)
- **R (`BRHealth` vs. `healthbR` vs. `microdatasus`)**: [`benchmarks/run_datasus_race.R`](../benchmarks/run_datasus_race.R)
- **Protocolo completo (cache frio/quente, instalação e auditabilidade)**: [`benchmarks/README.md`](../benchmarks/README.md)

### Resumo Arquitetural Comparativo

| Dimensão | BRHealth | PySUS (Python) | healthbR (R) | microdatasus (R) |
|---|---|---|---|---|
| **Descompressor `.dbc`** | Rust 100% nativo (PKWARE DCL / Blast, seguro em memória) | Biblioteca C legada (`blast` / `readdbc`) | Binário/wrapper C/R | Wrapper R (`read.dbc` em C) |
| **Formato em Memória** | Apache Arrow `RecordBatch` (Zero-Copy C Data Interface) | Pandas / Parquet | `tibble` / Arrow | `data.frame` |
| **Validação Sanitária** | Zero-alloc nativa (IBGE Luhn, CNS Mod-11, TUSS, CID-10/CSAP) | Parcial / externa | Parcial / externa | Pós-processamento R |
| **Proveniência FAIR** | Manifesto W3C PROV-O + SHA-256 nativo | Não nativo | Não nativo | Não nativo |
| **Interoperabilidade RNDS** | HL7 FHIR R4 (`Patient`, `Condition`, `Encounter`, `Procedure`) | — | — | — |

---

## 5. Resumo Pronto para Citação (Software Paper — Track T1)

O trecho abaixo pode ser adaptado diretamente para a seção *Performance Evaluation* de artigos científicos (JOSS, *SoftwareX*, *Cadernos de Saúde Pública* ou *Epidemiologia e Serviços de Saúde*):

> *On a 12-core AMD Ryzen 9 7900X3D workstation (Linux x86_64, Rust 1.97.1, Criterion 0.8.2), the native Rust PKWARE DCL (Blast) decoder and CP1252 DBF-to-Arrow pipeline in `brhealth-core` decompressed and materialized a real DATASUS SIM mortality file (`doac2022.dbc`, 4,159 records, 86+ columns, SHA-256 `04a015b6...`) into a 64-byte-aligned Apache Arrow `RecordBatch` in **8.27 ms** (95% CI: 8.24–8.30 ms; ~503,000 rows/s), with DBF-to-Arrow decoding alone reaching **568.55 MiB/s**. Deterministic zero-allocation health identifier validators sustained **112.58 Melem/s** for 7-digit IBGE Luhn checks, **110.53 Melem/s** for 15-digit CNS Modulo-11 checks, and **43.11 Melem/s** for 8-digit TUSS classification. Epidemiological CSAP classification (Ordinance MS/SAS 221/2008) combined with Byar 95% Poisson confidence intervals processed 10,000 diagnoses in **436.33 µs** (22.92 Melem/s), while primary-survey psychometric pipelines (Cronbach's $\alpha$ and tie-adjusted Spearman $\rho$ on $N = 100, k = 15$ Likert matrices) completed in **4.17 µs**, and validated HL7 FHIR R4/RNDS JSON serialization (`Patient` + `Condition`) completed in **3.05 µs** per pair.*
