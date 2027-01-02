<div align="center">

# BRHealth

**Dados do DATASUS, do IBGE e de outras fontes de saúde do Brasil em Python, R e linha de comando**

[![CI/CD](https://github.com/MarcelDevBr/brhealth/actions/workflows/ci.yml/badge.svg)](https://github.com/MarcelDevBr/brhealth/actions)
[![License: AGPL-3.0-or-later](https://img.shields.io/badge/License-AGPL_3.0--or--later-blue.svg)](https://www.gnu.org/licenses/agpl-3.0)
[![Rust: 2024 Edition](https://img.shields.io/badge/Rust-2024_Edition-orange.svg)](https://www.rust-lang.org/)
[![Apache Arrow](https://img.shields.io/badge/Apache_Arrow-60.3-brightgreen.svg)](https://arrow.apache.org/)
[![W3C PROV-O](https://img.shields.io/badge/FAIR-W3C_PROV--O-blueviolet.svg)](https://www.w3.org/TR/prov-o/)
[![Clippy: Zero Warnings](https://img.shields.io/badge/Clippy-Strict_Zero_Warnings-success.svg)](https://github.com/rust-lang/rust-clippy)

</div>

---

## 📌 Navegação Rápida na Documentação

| Guia | Público-Alvo | Descrição |
| :--- | :--- | :--- |
| 🏥 **[Portal de Documentação (com Menus)](https://marceldevbr.github.io/brhealth/)** | **Todos** | **Portal central com menus interativos por tópicos, mapa de leitura e catálogo unificado.** |
| ⚡ **[Guia Rápido de Python (Quickstart)](https://marceldevbr.github.io/brhealth/PYTHON_QUICKSTART/)** | Cientistas de Dados | Receitas práticas "como faço para...", cookbook e **Cheat Sheet de Bolso** com todas as funções. |
| 📖 **[Guia de Instalação Modular](https://marceldevbr.github.io/brhealth/INSTALLATION/)** | Pesquisadores, Devs | Instalação desacoplada: Core (Rust puro), Python (Polars/PyTorch), R, C++20 e Java 22+. |
| 🚀 **[Manual de Utilização Geral](https://marceldevbr.github.io/brhealth/USAGE_GUIDE/)** | Bioestatísticos, Gestores | Manual prático completo: CLI, Python, R, Rust e formulações científicas em LaTeX. |
| 🧩 **[Guia de Extensão e SPI](https://marceldevbr.github.io/brhealth/EXTENDING_BRHEALTH/)** | Engenheiros, Arquitetos | Como criar novos adaptadores `HealthDataSourceSPI`, Country Packs e decodificadores. |
| 📐 **[Documento de Design de Software (SDD)](https://marceldevbr.github.io/brhealth/architecture/sdd_brhealth/)** | Arquitetos de Sistemas | Modelo C4, especificação matemática, layout de memória contígua e W3C PROV-O. |
| 📐 **[Decisões Metodológicas](https://marceldevbr.github.io/brhealth/DECISOES_METODOLOGICAS/)** | Pesquisadores | Regra de cálculo, referência oficial e conferência de cada indicador, e o que falta conferir. |
| 📚 **[Catálogo das 27 Bases](https://marceldevbr.github.io/brhealth/CATALOGO_BASES/)** | **Todos** | Origem, anos disponíveis e limites de cada fonte. |
| 🤖 **[Servidor MCP](https://marceldevbr.github.io/brhealth/ai/BRHEALTH_MCP_SPEC/)** | Quem usa assistentes de IA | Consulta de internações, óbitos e nascimentos, cálculos, como ligar a um assistente e os limites. |

---

## Visão Geral

O **BRHealth** baixa, padroniza e analisa dados públicos de saúde do Brasil: óbitos (SIM), internações (SIH), nascimentos (SINASC), agravos (SINAN), produção ambulatorial (SIA), estabelecimentos (CNES), Censo, PNAD e outras, num total de 27 bases. Ele lê os arquivos `.dbc` do DATASUS sem programas externos e calcula indicadores como CSAP, APVP e taxas padronizadas. O motor é escrito em Rust, sobre o Apache Arrow.

**Comece por aqui:**

- [Como baixar dados do DATASUS em Python](https://marceldevbr.github.io/brhealth/guias/baixar-dados-datasus-python/)
- [Como ler arquivos .dbc do DATASUS](https://marceldevbr.github.io/brhealth/guias/ler-arquivo-dbc/)
- [Internações do SUS por município (SIH) em Python](https://marceldevbr.github.io/brhealth/guias/internacoes-sih-por-municipio/)

O projeto é **modular por design**: o núcleo colunar em Rust opera de forma puramente independente, oferecendo interfaces de primeira classe para **Python** e **R** (para epidemiologia e ciência de dados), além de bindings nativos para **C++20** e **Java 22+/Kotlin (Project Panama FFM)** para microsserviços e sistemas hospitalares.

---

## Arquitetura: Hexagonal Data-Oriented Design (Hexagonal DOD)

```text
               +-------------------------------------------------------------+
               |                       INBOUND PORTS                         |
               |     (CLI / Python PyO3 / Arrow C-API / Java 22+ Panama)     |
               +------------------------------+------------------------------+
                                              |
                                              v
+------------------------------------------------------------------------------------------+
|                                     DOMAIN CORE                                          |
|                       (Puro - Zero I/O, Zero Unwraps, 64-bit Aligned)                    |
|                                                                                          |
|   +-----------------------+   +-----------------------+   +--------------------------+   |
|   |   Canonical Schemas   |   |   Spatial Indexing    |   |     IBGE Harmonizer      |   |
|   |     (Apache Arrow)    |   |    (Uber H3 & S2)     |   |   (Luhn Modulo 10 DV)    |   |
|   +-----------------------+   +-----------------------+   +--------------------------+   |
|                                                                                          |
|   +----------------------------------------------------------------------------------+   |
|   |                       Health Economics & CSAP Analytics                          |   |
|   |              (Portaria MS/SAS nº 221/2008 - 19 Grupos de Causas,                 |   |
|   |                  Custos Evitáveis, Dias Evitáveis e ROI da APS)                  |   |
|   +----------------------------------------------------------------------------------+   |
|                                                                                          |
|   +----------------------------------------------------------------------------------+   |
|   |                         FAIR Cryptographic Lineage                               |   |
|   |                (W3C PROV-O JSON-LD, SHA-256 On-the-Fly Hashing)                  |   |
|   +----------------------------------------------------------------------------------+   |
+------------------------------------------------------------------------------------------+
                                              |
                                              v
               +-------------------------------------------------------------+
               |                       OUTBOUND PORTS                        |
               |          HealthDataSourceSPI / Transport / Decompressor     |
               +------------------------------+------------------------------+
                                              |
                                              v
+------------------------------------------------------------------------------------------+
|                               ADAPTERS & INFRASTRUCTURE                                  |
|                                                                                          |
|   +-------------------------+   +------------------------+   +-----------------------+   |
|   |  Native Blast Decoder   |   |  Country Pack Brasil   |   |  Hive-Parquet Storage |   |
|   |    (PKWARE DCL .dbc)    |   |  (SIM, SINASC, SIH)    |   |     (Time-Travel)     |   |
|   +-------------------------+   +------------------------+   +-----------------------+   |
|                                                                                          |
|   +----------------------------------------------------------------------------------+   |
|   |                       Zero-Copy Arrow C Data Interface                           |   |
|   |              (Ponteiros FFI diretos para Python / C++20 / Java 22+)              |   |
|   +----------------------------------------------------------------------------------+   |
+------------------------------------------------------------------------------------------+
```

---

## Principais Capacidades

### 1. Descompressor DATASUS Blast PKWARE DCL 100% Nativo
- Decodificação limpa em Rust seguro sem binários externos (`dbc2dbf`) ou bibliotecas C legadas.
- Cada arquivo é conferido pelo CRC-32; os corrompidos são recusados.
- Tempos medidos e comparação com outras ferramentas em [Benchmarks](https://marceldevbr.github.io/brhealth/BENCHMARKS/).

### 2. Harmonização Territorial IBGE (1970–2026)
- Validação e cálculo canônico do Dígito Verificador (DV) via **Luhn Módulo 10**.
- Tabela imutável de transições históricas municipais (desmembramentos e fusões).

### 3. Indexação Espacial Discreta Uber H3 e Google S2 Geometry
- Resoluções configuráveis (ex: Resolução H3 8 para células de $\sim 0.7\text{ km}^2$; Nível S2 10 para células municipais).
- Funções vetorizadas sobre colunas de coordenadas (`append_h3_column`, `append_s2_column`).
- Análise de vizinhança em anel concêntrico (`grid_disk`) e *spatial joins* colunares contíguos em Arrow (`spatial_join_on_index`).

### 4. Catálogo Unificado de 27 Fontes Oficiais de Dados
- **Country Pack Brasil (`pack_brasil`)**:
  - **DATASUS / MS**: SIM (Mortalidade), SINASC (Nascidos Vivos), SIH (Internações), SINAN (Agravos), SIASUS (Ambulatorial), CNES (Leitos e Unidades), SI-PNI (Vacinas), SISVAN (Nutrição), SISCAN (Câncer), BPS (Preços de Medicamentos).
  - **IBGE & MDS**: Censo Demográfico, PNAD Contínua, POF (Orçamentos Familiares), PeNSE (Saúde Escolar), MUNIC (Gestão Municipal), CadÚnico (Vulnerabilidade Social).
  - **Clima, Ambiente e Saneamento**: INMET (Meteorologia), BDQueimadas / INPE (Focos de Calor), PRODES / INPE (Desmatamento), SISAGUA / SNIS (Qualidade da Água).
- **Country Pack Global (`pack_global`)**:
  - **WHO GHO** (Indicadores Globais da OMS / ODS 3)
  - **IHME GBD** (Carga Global de Doenças - DALYs, YLLs, YLDs)
  - **Copernicus ERA5** (Reanálise Climática Planetária em Grade)
  - **WorldPop** (População em Grade Georreferenciada de 100m)
  - **PAHO / OPAS PLISA** (Vigilância de Arboviroses das Américas)
  - **OpenAQ** (Monitoramento de Qualidade do Ar e Poluentes)

### 5. Bioestatística, Epidemiologia e Mortalidade Prematura (APVP / YLL)
- Cálculo formal dos **Anos Potenciais de Vida Perdidos** (APVP / *Years of Life Lost* - YLL):
  ```math
  \text{APVP} = \sum_{i=1}^{n} d_i \cdot (L - a_i)
  ```
- Taxa padronizada de APVP por 100.000 habitantes e Padronização Direta de Mortalidade com a População Padrão da OMS.

### 6. Analítica de CSAP e Economia da Saúde
- Classificação completa dos **19 Grupos de Causas** da **Portaria MS/SAS nº 221/2008**.
- Taxa Bruta de CSAP por 10.000 habitantes:
  ```math
  \text{Taxa Bruta CSAP} = \left( \frac{\sum_{i \in \text{CSAP}} N_i}{\text{População}} \right) \times 10.000
  ```
- Custos hospitalares evitáveis (soma de `VAL_TOT`) e dias evitáveis (soma de `DIAS_PERM`).
- Retorno sobre Investimento (ROI) em Saúde Coletiva na Atenção Primária à Saúde:
  ```math
  \text{ROI}_{\text{APS}} = \frac{(\alpha \cdot \text{Custo Evitável}) - \text{Investimento}_{\text{APS}}}{\text{Investimento}_{\text{APS}}}
  ```

### 7. Governança FAIR e Rastreabilidade Criptográfica
- Linhagem científica rastreável com manifestos **W3C PROV-O** em JSON-LD e hashes SHA-256 calculados no voo.
- Armazenamento particionado em **Apache Hive-Parquet** com suporte a consultas históricas reproduzíveis bit a bit (`as_of_snapshot`).

---

## ⚡ Guia de Início Rápido (Quickstart)

### 1. Cientistas de Dados (Python / Polars / PyTorch)

#### Instalação do Pacote

```bash
pip install "git+https://github.com/MarcelDevBr/brhealth.git#subdirectory=crates/brhealth-python"
pip install polars pyarrow pandas   # opcionais, para converter as tabelas
```

> [!WARNING]
> A versão 0.1.0 do PyPI e do GitHub Releases é de setembro de 2026 e **não tem** as correções descritas no [CHANGELOG](https://github.com/MarcelDevBr/brhealth/blob/main/CHANGELOG.md): datas do SIM como 1970, óbitos do SIH zerados, lista de CSAP incompleta, entre outras. Até a próxima versão ser publicada, instale a partir do repositório.

No Google Colab ou no Jupyter, coloque `!` antes de cada comando. A instalação compila o código e exige [Rust](https://rustup.rs).

#### Exemplo Prático

```python
import brhealth
import polars as pl

# Óbitos do Acre em 2022: baixa do DATASUS na primeira vez e usa o cache depois
sim = brhealth.sim("AC", 2022)
df = sim.to_polars()  # ou .to_pandas() e .to_pyarrow()
print(df.group_by("sex").agg(pl.len()))

# Internações de janeiro de 2022, com a classificação de CSAP
sih = brhealth.sih("AC", 2022, month=1)
metricas = brhealth.Engine().evaluate_csap(sih)
print(f"CSAP: {metricas['csap_proportion']:.1%} das AIH")
print(f"Valor pago: R$ {metricas['avoidable_cost']:,.2f}")

# Endereço, data e SHA-256 de cada arquivo usado, em W3C PROV-O
sih.export_fair_manifest("manifesto.jsonld")
```

> Para a documentação exaustiva com todos os exemplos executáveis em Google Colab e Jupyter, consulte o [Guia Completo de Python](https://marceldevbr.github.io/brhealth/PYTHON_GUIDE/) e a pasta [`examples/`](https://github.com/MarcelDevBr/brhealth/blob/main/examples/README.md).

---

### 2. Bioestatísticos e Epidemiologistas (R)

```r
install.packages(c("jsonlite", "nanoarrow"))
# Na raiz do repositório; exige Rust instalado. Testado no Linux.
install.packages("crates/brhealth-r", repos = NULL, type = "source")
```

```r
library(brhealth)
library(dplyr)

# Validações
validate_ibge(c("3550308", "3550309"))  # TRUE FALSE
is_csap(c("J450", "S060"))              # TRUE FALSE

# Internações do Acre em janeiro de 2022, como data.frame (o que falta é NA)
sih <- sih_data("AC", year = 2022, month = 1)

sih |>
  filter(is_csap) |>
  group_by(csap_group_name) |>
  summarise(aih = n(), valor = sum(total_paid_amount, na.rm = TRUE)) |>
  arrange(desc(aih)) |>
  head()

# Endereço, data e SHA-256 de cada arquivo usado
provenance(sih)$sources
```

---

### 3. Gestores de Saúde e Vigilância Epidemiológica (CLI)

#### Instalação Rápida (Binários Pré-compilados)

O BRHealth disponibiliza binários nativos de alta performance para **Linux** (x86_64 glibc/musl e ARM64), **macOS** (Apple Silicon e Intel) e **Windows** (x86_64).

**Via Script One-Liner:**
```bash
# Linux e macOS (extrai o binário correto e instala em ~/.local/bin ou ~/.cargo/bin)
# Instala a versão 0.1.0: veja o aviso acima
curl -fsSL https://raw.githubusercontent.com/MarcelDevBr/brhealth/main/scripts/install.sh | bash
```

**No Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/MarcelDevBr/brhealth/main/scripts/install.ps1 | iex
```

**Via `cargo-binstall` (download binário sem compilar):**
```bash
cargo binstall brhealth-cli
```

**Download Direto:**
Você também pode baixar os arquivos compactados (`.tar.gz` ou `.zip`) e seus manifestos de hash SHA-256 diretamente na página de [GitHub Releases](https://github.com/MarcelDevBr/brhealth/releases).

**Compilação a partir dos fontes (Rust):**
```bash
cargo install --path crates/brhealth-cli
```

#### Uso da CLI

```bash
# Validar município do IBGE
brhealth dv 355030

# Classificar internação sob a Portaria 221/2008
brhealth csap J45.0

# Avaliar ROI da Atenção Primária (ESF)
brhealth roi --avoidable-cost 500000 --investment 100000 --attributable-fraction 0.50

# Calcular APVP (Anos Potenciais de Vida Perdidos)
brhealth apvp 35 42 18 55 62 --cutoff 70 --population 100000

# Baixar, enriquecer e exportar Parquet do SIH (gravando em ~/.brhealth/data/)
brhealth fetch --source datasus.sih --uf RJ --year 2023 --month 3 --enrich-csap --out-parquet ~/.brhealth/data/sih_rj.parquet
```

---

### 4. Engenheiros de Sistemas (Rust / `brhealth-core`)

```rust
use brhealth_core::domain::analytics::csap::{classify_cid10, compute_primary_care_roi, CsapGroup};
use brhealth_core::domain::transforms::ibge::calculate_ibge_dv;
use brhealth_core::domain::spatial::h3::coord_to_h3_index;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Validação de DV do IBGE
    let dv = calculate_ibge_dv("355030")?;
    println!("São Paulo: 355030{}", dv);

    // Classificação de CSAP
    let group = classify_cid10("J45.0");
    assert_eq!(group, Some(CsapGroup::Asma));

    // Indexação H3
    let cell = coord_to_h3_index(-23.55052, -46.633308, 8)?;
    println!("Célula H3: {:#x}", cell);

    // Retorno sobre Investimento na APS
    let roi = compute_primary_care_roi(500_000.0, 100_000.0, 0.40)?;
    println!("ROI: {:.1}%", roi * 100.0);

    Ok(())
}
```

---

## Estrutura do Workspace Cargo

```text
brhealth/
├── Cargo.toml                         # Workspace raiz (LTO fat, opt-level 3)
├── docs/                              # Documentação oficial completa
│   ├── INSTALLATION.md                # Guia de instalação multiplataforma
│   ├── USAGE_GUIDE.md                 # Manual de utilização e fórmulas científicas
│   ├── EXTENDING_BRHEALTH.md          # Guia de extensão de fontes e SPI
│   ├── CICD_AND_WORKFLOWS.md          # Engenharia de CI/CD, esteiras e automação
│   └── architecture/                  # SDD e backlog arquitetural
├── bindings/
│   ├── cpp/include/brhealth.hpp       # Header C++20 RAII
│   └── jvm/BRHealthEngine.java        # Interface Java 22+ (Foreign Function & Memory API)
└── crates/
    ├── brhealth-core/                 # Domínio Puro, Inbound/Outbound Ports, SPI e 27 Fontes
    ├── brhealth-cli/                  # CLI nativo de alta performance
    ├── brhealth-ffi/                  # Interface C para C, C++20 e Java 22+ (Arrow C Data Interface)
    ├── brhealth-mcp/                  # Servidor MCP para agentes de IA
    ├── brhealth-python/               # Bindings PyO3 e Acessores Semânticos
    └── brhealth-r/                    # Pacote R (fora do workspace Cargo)
```

---

## Compilação e Validação

```bash
# Compilar todo o workspace em modo release
cargo build --release --workspace

# Executar suíte completa de testes 
cargo test --workspace

# Executar doc-tests executáveis
cargo test --workspace --doc

# Validar com Clippy estrito (Zero Warnings)
cargo clippy --workspace --all-targets -- -D warnings

# Executar micro-benchmarks científicos com Criterion
cargo bench -p brhealth-core
```

---

## Licenciamento e Direitos Autorais

```text
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
```

O projeto é licenciado sob a **GNU Affero General Public License v3 (AGPLv3)** com modelo de duplo licenciamento comercial exclusivo do criador.
