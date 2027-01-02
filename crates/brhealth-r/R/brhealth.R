# Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
# Licensed under the GNU Affero General Public License v3 (AGPLv3)
# or a commercial license agreement directly with the author.

#' Fetch a BRHealth data source
#'
#' Downloads, decodes and harmonizes one source with the BRHealth Rust engine.
#'
#' @param source_id Canonical source ID (e.g., `"datasus.sim"`).
#' @param uf Two-letter Brazilian state abbreviation, or `NULL` where the source accepts it.
#' @param year Reference year.
#' @param month Optional reference month (`1L` to `12L`).
#' @param harmonize_ibge Logical; if `TRUE`, converts municipality codes to 7 digits.
#' @param enrich_csap Logical; adds the group of the Brazilian list of ambulatory care sensitive
#'   conditions (Portaria SAS/MS 221/2008).
#' @param filters Named character vector of source-specific filters (e.g., `c(disease = "DENG")`).
#' @return A `data.frame`. Use [provenance()] to read the address, date and SHA-256 of every file
#'   it came from. Missing values are `NA`.
#' @export
fetch_source <- function(source_id, uf = NULL, year, month = NULL,
                         harmonize_ibge = TRUE, enrich_csap = FALSE, filters = NULL) {
  result <- .Call(
    wrap__fetch_source,
    as.character(source_id),
    if (is.null(uf)) "" else as.character(uf),
    as.integer(year),
    if (is.null(month)) 0L else as.integer(month),
    isTRUE(harmonize_ibge),
    isTRUE(enrich_csap),
    as.character(names(filters)),
    as.character(filters)
  )
  if (inherits(result, "error")) stop(result)
  if (nzchar(result$stale)) warning(source_id, ": dado ", result$stale, call. = FALSE)
  data <- as.data.frame(result$data)
  attr(data, "brhealth_manifest") <- result$manifest
  data
}

#' Municipality-by-year table
#'
#' One row per municipality: resident population, SUS admissions, admissions for primary care
#' sensitive conditions (CSAP) with crude rate per 10,000 and 95% interval, ratio standardized by
#' sex and age against the state (indirect method), deaths, days, cost, primary care coverage,
#' hospital and ICU beds (12-month mean, by hospital municipality) and household income per capita
#' (2022 Census, for 2022 onwards).
#' The year must have all 12 SIH months published.
#'
#' @param uf State abbreviation.
#' @param year Year of processing in SIH (2000 or later).
#' @param hospital_ufs States where admissions of residents are searched. Default: only `uf`, which
#'   understates border municipalities. Use the neighbouring states or `"BR"` for all.
#' @return A `data.frame`. Warnings say what was left out; [provenance()] lists every file used.
#' @export
municipal_table <- function(uf, year, hospital_ufs = NULL) {
  result <- .Call(
    wrap__municipal_table_r,
    as.character(uf),
    as.integer(year),
    as.character(hospital_ufs)
  )
  if (inherits(result, "error")) stop(result)
  for (text in result$notes) warning("municipal_table: ", text, call. = FALSE)
  data <- as.data.frame(result$data)
  attr(data, "brhealth_manifest") <- result$manifest
  data
}

#' Read a DATASUS .dbc or .dbf file from your computer
#'
#' Keeps every column with its original name and codes, with no harmonization. Damaged or
#' incomplete files are an error. Values that do not match the declared type become `NA`, with a
#' warning.
#'
#' @param path Path to the `.dbc` or `.dbf` file.
#' @param columns Optional character vector with the columns to read.
#' @param encoding Optional text encoding, `"cp850"` or `"cp1252"`, to replace the one declared in
#'   the file when accents come out wrong.
#' @return A `data.frame`. [provenance()] gives the file name and its SHA-256.
#' @export
read_dbc <- function(path, columns = NULL, encoding = NULL) {
  result <- .Call(
    wrap__read_dbc_file,
    path.expand(path),
    as.character(columns),
    if (is.null(encoding)) "" else as.character(encoding)
  )
  if (inherits(result, "error")) stop(result)
  for (text in result$warnings) warning(basename(path), ": ", text, call. = FALSE)
  data <- as.data.frame(result$data)
  attr(data, "brhealth_manifest") <- result$manifest
  data
}

#' List the local Parquet files of a source
#'
#' Every download is kept in the local cache (`~/.brhealth/cache`). Use the paths to open the data
#' without loading it all, for example with `arrow::open_dataset()` or DuckDB.
#'
#' @param source_id Canonical source ID (e.g., `"datasus.sih"`).
#' @return A `data.frame` with one row per query (latest copy only), or an empty one.
#' @export
cached_files <- function(source_id) {
  result <- .Call(wrap__cached_files_json, as.character(source_id))
  if (inherits(result, "error")) stop(result)
  files <- jsonlite::fromJSON(result)
  if (length(files) == 0) data.frame(path = character()) else files
}

#' Read the provenance of data returned by BRHealth
#'
#' Subsetting or transforming a `data.frame` may drop the manifest; read it from the original.
#'
#' @param data A `data.frame` returned by [fetch_source()], its shortcuts or [read_dbc()].
#' @return A list with the engine version, the source files (address, SHA-256, download date) and
#'   the processing steps.
#' @export
provenance <- function(data) {
  manifest <- attr(data, "brhealth_manifest", exact = TRUE)
  if (is.null(manifest)) stop("'data' has no BRHealth manifest")
  jsonlite::fromJSON(manifest)
}

#' Mortality (SIM), hospital admissions (SIH) and primary care (SISAB) shortcuts
#'
#' @inheritParams fetch_source
#' @return See [fetch_source()].
#' @export
sim_data <- function(uf = NULL, year, harmonize_ibge = TRUE) {
  fetch_source("datasus.sim", uf, year, harmonize_ibge = harmonize_ibge)
}

#' @rdname sim_data
#' @export
sih_data <- function(uf, year, month = NULL, harmonize_ibge = TRUE, enrich_csap = TRUE) {
  fetch_source("datasus.sih", uf, year, month, harmonize_ibge, enrich_csap)
}

#' @rdname sim_data
#' @export
sisab_data <- function(uf = NULL, year, month = NULL, harmonize_ibge = TRUE) {
  fetch_source("datasus.sisab", uf, year, month, harmonize_ibge)
}

#' Inspect Self-Documenting Metadata for a BRHealth Data Source
#'
#' @param source_id Canonical source ID (e.g., `"datasus.sim"`, `"datasus.sih"`, `"ibge.censo"`).
#' @param lang Language code: `"pt"`, `"en"`, or `"es"` (default `"pt"`).
#' @return A named list with source metadata, localized methodological caveats, and citation.
#' @export
source_info <- function(source_id, lang = "pt") {
  raw_json <- .Call(wrap__source_info_json, as.character(source_id), as.character(lang))
  jsonlite::fromJSON(raw_json, simplifyVector = TRUE)
}

#' List Canonical Arrow Variables for a BRHealth Data Source
#'
#' @param source_id Canonical source ID (e.g., `"datasus.sim"`).
#' @param lang Language code: `"pt"`, `"en"`, or `"es"` (default `"pt"`).
#' @return A `data.frame` describing each variable's raw name, canonical name, Arrow type, and description.
#' @export
source_variables <- function(source_id, lang = "pt") {
  raw_json <- .Call(wrap__source_variables_json, as.character(source_id), as.character(lang))
  jsonlite::fromJSON(raw_json, simplifyVector = TRUE)
}

#' Retrieve Official SUS Controlled Dictionary for a Categorical Column
#'
#' @param source_id Canonical source ID (e.g., `"datasus.sim"`).
#' @param column Official SUS or canonical column name (e.g., `"SEXO"`, `"RACACOR"`, `"CAR_INT"`).
#' @param lang Language code: `"pt"`, `"en"`, or `"es"` (default `"pt"`).
#' @return A `data.frame` with columns `code` and localized `label` (plus PT/EN/ES labels).
#' @export
source_dictionary <- function(source_id, column, lang = "pt") {
  raw_json <- .Call(
    wrap__source_dictionary_json,
    as.character(source_id),
    as.character(column),
    as.character(lang)
  )
  jsonlite::fromJSON(raw_json, simplifyVector = TRUE)
}

#' Classify ICD-10 Codes Against the Brazilian CSAP List (Portaria MS/SAS 221/2008)
#'
#' @param cid Character vector of ICD-10 diagnosis codes (e.g., `c("J450", "S060")`).
#' @return Logical vector indicating whether each code is an Ambulatory Care Sensitive Condition (CSAP).
#' @export
is_csap <- function(cid) {
  vapply(as.character(cid), function(code) {
    .Call(wrap__is_csap_r, code)
  }, logical(1), USE.NAMES = FALSE)
}

#' Validate IBGE Municipality Codes (6 or 7 Digits, Luhn Modulo 10)
#'
#' @param code Character or integer vector of IBGE municipality codes (e.g., `c("3550308", "3304557")`).
#' @return Logical vector indicating whether each code is valid.
#' @export
validate_ibge <- function(code) {
  vapply(as.character(code), function(c) {
    .Call(wrap__validate_ibge_r, c)
  }, logical(1), USE.NAMES = FALSE)
}

#' Validate Brazilian National Health Card (CNS) Numbers (15 Digits, Modulo 11)
#'
#' @param code Character vector of 15-digit CNS numbers.
#' @return Logical vector indicating whether each CNS number is valid.
#' @export
validate_cns <- function(code) {
  vapply(as.character(code), function(c) {
    .Call(wrap__validate_cns_r, c)
  }, logical(1), USE.NAMES = FALSE)
}

# Números com 17 dígitos significativos, para o Rust receber exatamente o valor do R
run_calculation <- function(name, inputs) {
  inputs <- inputs[!vapply(inputs, is.null, logical(1))]
  json <- jsonlite::toJSON(inputs, auto_unbox = TRUE, digits = I(17), always_decimal = FALSE)
  result <- .Call(wrap__calculate_json, name, as.character(json))
  if (inherits(result, "error")) stop(result)
  jsonlite::fromJSON(result)
}

#' Epidemiological measures with confidence intervals
#'
#' Every result carries `trace`: the formula, its references, the inputs and the BRHealth version,
#' so that anyone can redo the calculation. See [formula_info()] for assumptions and limits.
#'
#' @param events,reference_events Number of events (a vector, one per age group, in
#'   `standardized_rate()`, or one per area in `empirical_bayes_rates()`).
#' @param total Number of people.
#' @param person_time,reference_person_time Population or person-time.
#' @param populations Population of each age group or area.
#' @param standard Standard population of each age group. `NULL` uses the 18 WHO groups.
#' @param a,b Exposed with and without the outcome.
#' @param c,d Unexposed with and without the outcome.
#' @param design `"cohort"`, `"cross_sectional"` or `"case_control"`. It defines which measures
#'   are valid.
#' @param method `"wilson"` or `"exact"` (Clopper-Pearson).
#' @param multiplier Base of the rate, such as 100000.
#' @param confidence Confidence level.
#' @param observed Observed deaths.
#' @param expected Expected deaths.
#' @param baseline Deaths in the comparison periods.
#' @param values Value of each area.
#' @param neighbors List with the positions of the neighbours of each area, starting at 1.
#' @return A list.
#' @name measures
NULL

#' @rdname measures
#' @export
proportion_ci <- function(events, total, confidence = 0.95, method = "wilson") {
  run_calculation("proportion", list(events = events, total = total, confidence = confidence,
                                     method = method))
}

#' @rdname measures
#' @export
rate_ci <- function(events, person_time, multiplier = 1e5, confidence = 0.95) {
  run_calculation("rate", list(events = events, person_time = person_time,
                               multiplier = multiplier, confidence = confidence))
}

#' @rdname measures
#' @export
rate_ratio <- function(events, person_time, reference_events, reference_person_time,
                       confidence = 0.95) {
  run_calculation("rate_ratio", list(events = events, person_time = person_time,
                                     reference_events = reference_events,
                                     reference_person_time = reference_person_time,
                                     confidence = confidence))
}

#' @rdname measures
#' @export
two_by_two <- function(a, b, c, d, design, confidence = 0.95) {
  run_calculation("two_by_two", list(a = a, b = b, c = c, d = d, design = design,
                                     confidence = confidence))
}

#' @rdname measures
#' @export
standardized_rate <- function(events, populations, standard = NULL, multiplier = 1e5,
                              confidence = 0.95) {
  run_calculation("standardized_rate", list(
    events = I(events), populations = I(populations),
    standard = if (is.null(standard)) NULL else I(standard),
    multiplier = multiplier, confidence = confidence
  ))
}

#' @rdname measures
#' @export
smr <- function(observed, expected) {
  run_calculation("smr", list(observed = observed, expected = expected))
}

#' @rdname measures
#' @export
excess_mortality <- function(observed, baseline) {
  run_calculation("excess_mortality", list(observed = observed, baseline = I(baseline)))
}

#' @rdname measures
#' @export
morans_i <- function(values, neighbors) {
  positions <- unlist(neighbors)
  if (any(positions < 1)) stop("neighbors starts at 1")
  run_calculation("morans_i", list(values = I(values),
                                   neighbors = lapply(neighbors, function(n) I(as.integer(n) - 1L))))
}

#' @rdname measures
#' @export
empirical_bayes_rates <- function(events, populations, multiplier = 1e5) {
  run_calculation("empirical_bayes", list(events = I(events), populations = I(populations),
                                          multiplier = multiplier))
}

#' Epidemiological week of a date
#'
#' @param date A `Date` vector or text in the `YYYY-MM-DD` format.
#' @return A `data.frame` with `year` and `week`.
#' @export
epi_week <- function(date) {
  weeks <- lapply(as.character(date), function(d) {
    result <- .Call(wrap__epi_week_r, d)
    if (inherits(result, "error")) stop(result)
    result
  })
  data.frame(year = vapply(weeks, `[`, integer(1), 1L), week = vapply(weeks, `[`, integer(1), 2L))
}

#' Formula of an indicator
#'
#' @param id Formula identifier. `NULL` lists all of them.
#' @return A list with the LaTeX equation, terms, assumptions, when to avoid it, references and how
#'   it was verified; or a `data.frame` with the available formulas.
#' @export
formula_info <- function(id = NULL) {
  result <- .Call(wrap__formula_json, if (is.null(id)) "" else as.character(id))
  if (inherits(result, "error")) stop(result)
  jsonlite::fromJSON(result)
}
