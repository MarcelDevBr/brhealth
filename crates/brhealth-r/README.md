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

- **R** (>= 4.2) with `jsonlite` and `nanoarrow`
- **Rust toolchain** (`cargo` >= 1.88)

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

# 3. Data as a data.frame (missing values are NA)
sih_ac <- sih_data("AC", year = 2022, month = 1)
mean(sih_ac$is_csap, na.rm = TRUE)

# Any other source, with its own filters
dengue <- fetch_source("datasus.sinan", "AC", 2022, filters = c(disease = "DENG"))

# 4. Where the data came from: address, SHA-256 and download date of every file
provenance(sih_ac)$sources

# 5. Downloads are kept in ~/.brhealth/cache for 30 days; list the Parquet files to open them elsewhere
cached_files("datasus.sih")

# 6. A .dbc or .dbf file already on your computer, with every original column
df <- read_dbc("RDAC2201.dbc")
```

## Tests

```sh
cd crates/brhealth-r/tests
NOT_CRAN=true BRHEALTH_ONLINE_TESTS=true Rscript testthat.R   # also downloads from DATASUS
```

Built and tested on Linux and macOS. Windows
needs a `Makevars.win` that does not exist yet.

## License

GNU Affero General Public License v3 (AGPLv3) or a commercial license agreement directly with the author.
Copyright (c) 2024-2026 Marcel `<MarcelDevBr>` and BRHealth Contributors.
