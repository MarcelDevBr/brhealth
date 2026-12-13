# Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
# Licensed under the GNU Affero General Public License v3 (AGPLv3)
# or a commercial license agreement directly with the author.

#' Fetch SIM (Mortality Information System) Data
#'
#' Downloads, decompresses natively (PKWARE DCL / Blast), and harmonizes DATASUS
#' SIM mortality microdata using the BRHealth Rust engine.
#'
#' @param uf Two-letter Brazilian state abbreviation or 2-digit IBGE code (e.g., `"SP"`, `"35"`), or `NULL` for national scope.
#' @param year Reference year (default `2023L`).
#' @param month Optional reference month (`1L` to `12L`).
#' @param harmonize_ibge Logical; if `TRUE`, harmonizes 6-digit IBGE codes to canonical 7-digit codes.
#' @return A list containing Arrow IPC bytes or metadata/records returned by the native engine.
#' @export
sim_data <- function(uf = NULL, year = 2023L, month = NULL, harmonize_ibge = TRUE) {
  uf_arg <- if (is.null(uf)) "" else as.character(uf)
  month_arg <- if (is.null(month)) 0L else as.integer(month)
  raw_json <- .Call(
    wrap__fetch_source_json,
    "datasus.sim",
    uf_arg,
    as.integer(year),
    month_arg,
    isTRUE(harmonize_ibge),
    FALSE
  )
  jsonlite::fromJSON(raw_json, simplifyVector = TRUE)
}

#' Fetch SIH-SUS (Hospital Morbidity / AIH) Data
#'
#' Downloads, decompresses natively, and harmonizes DATASUS SIH-SUS hospital
#' admission records with optional CSAP enrichment (Portaria MS/SAS 221/2008).
#'
#' @param uf Two-letter Brazilian state abbreviation or 2-digit IBGE code, or `NULL`.
#' @param year Reference year (default `2023L`).
#' @param month Optional reference month (`1L` to `12L`).
#' @param harmonize_ibge Logical; harmonize IBGE municipality codes.
#' @param enrich_csap Logical; classify primary ICD-10 diagnosis against the Brazilian CSAP list.
#' @return A parsed summary/record structure from the native BRHealth engine.
#' @export
sih_data <- function(uf = NULL, year = 2023L, month = NULL, harmonize_ibge = TRUE, enrich_csap = TRUE) {
  uf_arg <- if (is.null(uf)) "" else as.character(uf)
  month_arg <- if (is.null(month)) 0L else as.integer(month)
  raw_json <- .Call(
    wrap__fetch_source_json,
    "datasus.sih",
    uf_arg,
    as.integer(year),
    month_arg,
    isTRUE(harmonize_ibge),
    isTRUE(enrich_csap)
  )
  jsonlite::fromJSON(raw_json, simplifyVector = TRUE)
}

#' Fetch SISAB (Primary Health Care / e-SUS APS) Data
#'
#' Retrieves Primary Health Care production and coverage indicators from SISAB.
#'
#' @param uf Two-letter Brazilian state abbreviation or 2-digit IBGE code, or `NULL`.
#' @param year Reference year (default `2023L`).
#' @param month Optional reference month (`1L` to `12L`).
#' @param harmonize_ibge Logical; harmonize IBGE municipality codes.
#' @return A parsed summary/record structure from the native BRHealth engine.
#' @export
sisab_data <- function(uf = NULL, year = 2023L, month = NULL, harmonize_ibge = TRUE) {
  uf_arg <- if (is.null(uf)) "" else as.character(uf)
  month_arg <- if (is.null(month)) 0L else as.integer(month)
  raw_json <- .Call(
    wrap__fetch_source_json,
    "datasus.sisab",
    uf_arg,
    as.integer(year),
    month_arg,
    isTRUE(harmonize_ibge),
    FALSE
  )
  jsonlite::fromJSON(raw_json, simplifyVector = TRUE)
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
