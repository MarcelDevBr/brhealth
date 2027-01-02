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
  path <- test_path("../../../brhealth-core/tests/fixtures/fontes/RDAC2201.dbc")
  skip_if_not(file.exists(path), "needs the repository files")
  sih <- read_dbc(path)
  expect_equal(dim(sih), c(3977, 113))
  expect_match(provenance(sih)$sources$uri, "file:RDAC2201.dbc")
  expect_named(read_dbc(path, columns = c("SEXO", "VAL_TOT")), c("SEXO", "VAL_TOT"))
  expect_error(read_dbc(path, columns = "NADA"), "NADA")
  expect_error(read_dbc("nao_existe.dbc"), "nao_existe.dbc")
})

test_that("measures match base R", {
  expect_equal(unlist(proportion_ci(15, 148, method = "exact")[c("ci_low", "ci_high")]),
               binom.test(15, 148)$conf.int[1:2], ignore_attr = TRUE)
  expect_equal(unlist(proportion_ci(15, 148)[c("ci_low", "ci_high")]),
               prop.test(15, 148, correct = FALSE)$conf.int[1:2], ignore_attr = TRUE)
  rate <- rate_ci(123, 1e5 / 3, multiplier = 1)
  expect_equal(c(rate$ci_low, rate$ci_high), poisson.test(123, 1e5 / 3)$conf.int[1:2],
               tolerance = 1e-10)
  ratio <- rate_ratio(11, 800, 3, 1011)
  expect_equal(c(ratio$ci_low, ratio$ci_high),
               poisson.test(c(11, 3), c(800, 1011))$conf.int[1:2], tolerance = 1e-8)
  baseline <- c(95, 100, 110, 101)
  excess <- excess_mortality(130, baseline)
  expect_equal(excess$baseline_mean, mean(baseline))
  expect_equal(excess$z_score, (130 - mean(baseline)) / sd(baseline))
})

test_that("results carry their trace and invalid input is an error", {
  result <- two_by_two(30, 70, 10, 90, design = "case_control")
  expect_null(result$risk_ratio)
  expect_equal(result$odds_ratio$estimate, 30 * 90 / (70 * 10))
  expect_equal(result$trace$inputs$a, 30)
  expect_match(paste(result$trace$references, collapse = " "), "Woolf")
  expect_error(rate_ci(1.5, 100))
  expect_error(formula_info("nada"), "nada")
  expect_true("rate_ratio" %in% formula_info()$id)
  expect_equal(epi_week(c("2026-01-03", "2026-01-04")), data.frame(year = c(2025L, 2026L), week = c(53L, 1L)))
})

test_that("neighbours start at 1", {
  result <- morans_i(c(1, 2, 3, 5), list(2, c(1, 3), c(2, 4), 3))
  x <- c(1, 2, 3, 5) - mean(c(1, 2, 3, 5))
  expect_equal(result$morans_i, 4 / 6 * 2 * (x[1] * x[2] + x[2] * x[3] + x[3] * x[4]) / sum(x^2))
  expect_length(empirical_bayes_rates(c(1, 2), c(100, 200))$values, 2)
})

test_that("the municipal table refuses an unknown state", {
  expect_error(municipal_table("XX", 2022), "XX")
})
