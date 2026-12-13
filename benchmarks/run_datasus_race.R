#!/usr/bin/env Rscript
# Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
# Licensed under the GNU Affero General Public License v3 (AGPLv3)
# or a commercial license agreement directly with the author.

# Corrida do DATASUS (R): BRHealth (R/Rust) vs. healthbR vs. microdatasus
#
# Harness reprodutível para medição de latência (wall-clock) e consumo de memória
# (VmHWM em Linux / delta de gc()) em extração e processamento de microdados do SIM/DATASUS.
# Pacotes não instalados são ignorados graciosamente com instruções de instalação.

suppressWarnings(suppressMessages({
  args <- commandArgs(trailingOnly = TRUE)
}))

parse_arg <- function(flag, default) {
  idx <- which(args == flag)
  if (length(idx) > 0 && idx[1] < length(args)) {
    return(args[idx[1] + 1])
  }
  default
}

uf <- parse_arg("--uf", "AC")
year <- as.integer(parse_arg("--year", "2022"))
runs <- as.integer(parse_arg("--runs", "3"))
warmup <- as.integer(parse_arg("--warmup", "1"))
output_path <- parse_arg("--output", "")

get_linux_vmhwm_mb <- function() {
  status_file <- "/proc/self/status"
  if (!file.exists(status_file)) {
    return(NA_real_)
  }
  lines <- readLines(status_file, warn = FALSE)
  hwm <- grep("^VmHWM:", lines, value = TRUE)
  if (length(hwm) == 0) {
    return(NA_real_)
  }
  kb <- as.numeric(gsub("[^0-9]", "", hwm[1]))
  kb / 1024.0
}

measure_r_task <- function(fn, warmup = 1L, runs = 3L) {
  rows <- NA_integer_
  for (i in seq_len(warmup)) {
    rows <- fn()
  }
  gc(verbose = FALSE, reset = TRUE)
  timings_ms <- numeric(runs)
  for (i in seq_len(runs)) {
    t0 <- proc.time()[["elapsed"]]
    rows <- fn()
    t1 <- proc.time()[["elapsed"]]
    timings_ms[i] <- (t1 - t0) * 1000.0
  }
  gc_stats <- gc(verbose = FALSE)
  # Coluna 6 ("max used (Mb)") soma Ncells + Vcells
  max_r_mb <- sum(gc_stats[, 6])
  list(
    median_ms = stats::median(timings_ms),
    mean_ms = mean(timings_ms),
    min_ms = min(timings_ms),
    max_r_mb = max_r_mb,
    vmhwm_mb = get_linux_vmhwm_mb(),
    rows = rows
  )
}

make_result <- function(competitor, task, status, runs = 0L,
                        median_ms = NA_real_, mean_ms = NA_real_, min_ms = NA_real_,
                        max_r_mb = NA_real_, vmhwm_mb = NA_real_,
                        rows = NA_integer_, note = "") {
  data.frame(
    competitor = competitor,
    task = task,
    status = status,
    runs = as.integer(runs),
    median_ms = as.numeric(median_ms),
    mean_ms = as.numeric(mean_ms),
    min_ms = as.numeric(min_ms),
    max_r_mb = as.numeric(max_r_mb),
    vmhwm_mb = as.numeric(vmhwm_mb),
    rows = as.integer(rows),
    note = note,
    stringsAsFactors = FALSE
  )
}

results <- list()
task_label <- sprintf("SIM fetch + harmonize (%s/%d)", uf, year)

# 1. BRHealth (R / Rust native engine)
if (requireNamespace("brhealth", quietly = TRUE)) {
  tryCatch({
    m <- measure_r_task(function() {
      res <- brhealth::sim_data(uf = uf, year = year, harmonize_ibge = TRUE)
      if (is.data.frame(res)) nrow(res) else length(res)
    }, warmup = warmup, runs = runs)
    results[[length(results) + 1]] <- make_result(
      competitor = "BRHealth (R/Rust)",
      task = task_label,
      status = "OK",
      runs = runs,
      median_ms = m$median_ms,
      mean_ms = m$mean_ms,
      min_ms = m$min_ms,
      max_r_mb = m$max_r_mb,
      vmhwm_mb = m$vmhwm_mb,
      rows = m$rows,
      note = "Rust PKWARE DCL Blast + Arrow + Hive-Parquet cache"
    )
  }, error = function(e) {
    results[[length(results) + 1]] <<- make_result(
      competitor = "BRHealth (R/Rust)",
      task = task_label,
      status = "SKIPPED",
      note = paste("Falha em execução (offline/cache):", conditionMessage(e))
    )
  })
} else {
  results[[length(results) + 1]] <- make_result(
    competitor = "BRHealth (R/Rust)",
    task = task_label,
    status = "SKIPPED",
    note = "Não instalado. Instale via `R CMD INSTALL crates/brhealth-r`."
  )
}

# 2. healthbR
if (requireNamespace("healthbR", quietly = TRUE)) {
  tryCatch({
    m <- measure_r_task(function() {
      df <- healthbR::sim_data(year = year, uf = uf)
      nrow(df)
    }, warmup = warmup, runs = runs)
    results[[length(results) + 1]] <- make_result(
      competitor = "healthbR",
      task = task_label,
      status = "OK",
      runs = runs,
      median_ms = m$median_ms,
      mean_ms = m$mean_ms,
      min_ms = m$min_ms,
      max_r_mb = m$max_r_mb,
      vmhwm_mb = m$vmhwm_mb,
      rows = m$rows,
      note = as.character(utils::packageVersion("healthbR"))
    )
  }, error = function(e) {
    results[[length(results) + 1]] <<- make_result(
      competitor = "healthbR",
      task = task_label,
      status = "SKIPPED",
      note = paste("Falha em execução:", conditionMessage(e))
    )
  })
} else {
  results[[length(results) + 1]] <- make_result(
    competitor = "healthbR",
    task = task_label,
    status = "SKIPPED",
    note = "Não instalado. Instale via `install.packages('healthbR')` ou `remotes::install_github('sidneybissoli/healthbR')`."
  )
}

# 3. microdatasus
if (requireNamespace("microdatasus", quietly = TRUE)) {
  tryCatch({
    m <- measure_r_task(function() {
      raw <- microdatasus::fetch_datasus(
        year_start = year,
        year_end = year,
        uf = uf,
        information_system = "SIM-DO"
      )
      proc <- microdatasus::process_sim(raw)
      nrow(proc)
    }, warmup = warmup, runs = runs)
    results[[length(results) + 1]] <- make_result(
      competitor = "microdatasus",
      task = task_label,
      status = "OK",
      runs = runs,
      median_ms = m$median_ms,
      mean_ms = m$mean_ms,
      min_ms = m$min_ms,
      max_r_mb = m$max_r_mb,
      vmhwm_mb = m$vmhwm_mb,
      rows = m$rows,
      note = as.character(utils::packageVersion("microdatasus"))
    )
  }, error = function(e) {
    results[[length(results) + 1]] <<- make_result(
      competitor = "microdatasus",
      task = task_label,
      status = "SKIPPED",
      note = paste("Falha em execução:", conditionMessage(e))
    )
  })
} else {
  results[[length(results) + 1]] <- make_result(
    competitor = "microdatasus",
    task = task_label,
    status = "SKIPPED",
    note = "Não instalado. Instale via `remotes::install_github('rfsaldanha/microdatasus')`."
  )
}

df_out <- do.call(rbind, results)

fmt_num <- function(x) {
  ifelse(is.na(x), "—", sprintf("%.3f", x))
}
fmt_int <- function(x) {
  ifelse(is.na(x), "—", format(x, big.mark = ",", trim = TRUE))
}

sys_info <- Sys.info()
header <- c(
  "## Corrida do DATASUS — R Harness",
  "",
  sprintf("- **Host**: `%s %s (%s)`", sys_info[["sysname"]], sys_info[["release"]], sys_info[["machine"]]),
  sprintf("- **R**: `%s`", R.version.string),
  sprintf("- **Escopo**: `SIM %s/%d` (`warmup=%d`, `runs=%d`)", uf, year, warmup, runs),
  "",
  "| Competitor | Task | Status | Runs | Median (ms) | Mean (ms) | Min (ms) | Max R Heap (MiB) | VmHWM (MiB) | Rows | Notes |",
  "|---|---|---|---:|---:|---:|---:|---:|---:|---:|---|"
)

rows_md <- apply(df_out, 1, function(r) {
  sprintf(
    "| %s | %s | `%s` | %s | %s | %s | %s | %s | %s | %s | %s |",
    r[["competitor"]],
    r[["task"]],
    r[["status"]],
    r[["runs"]],
    fmt_num(as.numeric(r[["median_ms"]])),
    fmt_num(as.numeric(r[["mean_ms"]])),
    fmt_num(as.numeric(r[["min_ms"]])),
    fmt_num(as.numeric(r[["max_r_mb"]])),
    fmt_num(as.numeric(r[["vmhwm_mb"]])),
    fmt_int(as.integer(r[["rows"]])),
    r[["note"]]
  )
})

report <- paste(c(header, rows_md, ""), collapse = "\n")
cat(report)

if (nzchar(output_path)) {
  dir.create(dirname(output_path), recursive = TRUE, showWarnings = FALSE)
  writeLines(report, con = output_path, useBytes = TRUE)
}
