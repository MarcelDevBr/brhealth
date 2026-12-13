<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# `brhealth` — Native R Package (via `extendr`)

Native R bindings for the **BRHealth** high-performance Rust + Apache Arrow public health analytics engine.

> [!NOTE]
> This crate is intentionally **not** listed in the root workspace `Cargo.toml` because `extendr-api` links directly against a local R installation (`libR`).

## Prerequisites

- **R** (>= 4.2) with `jsonlite` (and optionally `arrow` for zero-copy IPC tables)
- **Rust toolchain** (`cargo` >= 1.85)
- `rextendr` (optional, for regenerating wrapper bindings during R package development)

## Installation (Local Development)

From the repository root:

```r
# Install directly from the local R package directory
install.packages("crates/brhealth-r", repos = NULL, type = "source")
```

## Quick Start

```r
library(brhealth)

# 1. Self-documenting trilingual catalog introspection (PT-BR, EN, ES)
source_info("datasus.sim", lang = "en")
source_variables("datasus.sih", lang = "pt")
source_dictionary("datasus.sim", "RACACOR", lang = "es")

# 2. High-speed epidemiological & identifier validators
is_csap(c("J450", "S060", "I10"))
validate_ibge(c("3550308", "3304557", "3550309"))
validate_cns(c("100000000000007", "700000000000005", "100000000000008"))

# 3. 1-line DATASUS ingestion shortcuts (native PKWARE Blast .dbc decompression)
sim_sp <- sim_data(uf = "SP", year = 2023)
sih_rj <- sih_data(uf = "RJ", year = 2023, month = 1, enrich_csap = TRUE)
sisab_mg <- sisab_data(uf = "MG", year = 2023)
```

## License

GNU Affero General Public License v3 (AGPLv3) or a commercial license agreement directly with the author.
Copyright (c) 2024-2026 Marcel `<MarcelDevBr>` and BRHealth Contributors.
