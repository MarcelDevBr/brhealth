# Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
# Licensed under the GNU Affero General Public License v3 (AGPLv3)
# or a commercial license agreement directly with the author.

test_that("validators follow the official lists", {
  expect_identical(is_csap(c("J450", "S060", "A150")), c(TRUE, FALSE, TRUE))
  expect_identical(validate_ibge(c("3550308", "3550309")), c(TRUE, FALSE))
})

test_that("unknown sources are an R error", {
  expect_error(fetch_source("datasus.nada", "AC", 2022), "datasus.nada")
  expect_error(source_info("datasus.nada"))
  expect_error(cached_files("datasus.nada"), "datasus.nada")
})

test_that("SIH returns rows, missing values and provenance", {
  skip_on_cran()
  skip_if(Sys.getenv("BRHEALTH_ONLINE_TESTS") != "true", "needs the DATASUS server")
  sih <- sih_data("AC", 2022, 1)
  # Totais lidos do RDAC2201.dbc por um leitor independente
  expect_s3_class(sih, "data.frame")
  expect_equal(nrow(sih), 3977)
  expect_equal(sum(sih$is_csap), 574)
  expect_match(provenance(sih)$sources$uri, "RDAC2201.dbc")
  expect_true(all(file.exists(cached_files("datasus.sih")$path)))
})

test_that("read_dbc keeps the original columns of a local file", {
  path <- test_path("../../../brhealth-core/tests/fixtures/RDAC2201.dbc")
  skip_if_not(file.exists(path), "needs the repository files")
  sih <- read_dbc(path)
  expect_equal(dim(sih), c(3977, 113))
  expect_match(provenance(sih)$sources$uri, "file:RDAC2201.dbc")
  expect_named(read_dbc(path, columns = c("SEXO", "VAL_TOT")), c("SEXO", "VAL_TOT"))
  expect_error(read_dbc(path, columns = "NADA"), "NADA")
  expect_error(read_dbc("nao_existe.dbc"), "nao_existe.dbc")
})
