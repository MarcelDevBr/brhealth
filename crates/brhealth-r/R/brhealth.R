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
