// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! A amostra que o `brhealth status` pede a cada fonte.

use std::collections::HashMap;

use brhealth_core::domain::source_spi::{DataQueryParams, GeographicScope};

/// Consulta pequena e conhecida para cada fonte.
pub fn sample_params(source_id: &str) -> DataQueryParams {
    let global = source_id.starts_with("global.");
    // Arquivos nacionais de vários GB são lidos só até as primeiras linhas
    let first_rows = ("row_limit", "1000");
    let (jurisdiction, year, month, extra): (_, _, _, &[(&str, &str)]) = match source_id {
        "datasus.sipni" => ("AC", 2019, Some(1), &[]),
        "datasus.sinan" => ("BR", 2022, None, &[("disease", "BOTU")]),
        "datasus.sisvan" | "datasus.siscan" | "environmental.sisagua" => {
            ("BR", 2022, None, &[first_rows])
        }
        "ibge.pnad" => ("BR", 2022, Some(1), &[first_rows]),
        // O Acre não registra compras no BPS
        "datasus.bps" => ("AL", 2022, None, &[]),
        "environmental.bdqueimadas" => ("AC", 2022, None, &[]),
        "ibge.pof" => ("AC", 2018, None, &[]),
        "ibge.pense" => ("AC", 2019, None, &[]),
        "ibge.munic" => ("AC", 2021, None, &[]),
        "environmental.prodes" => ("AC", 2022, None, &[first_rows]),
        "global.copernicus_era5" => ("AC", 2022, Some(1), &[]),
        "global.worldpop" => ("BRA", 2020, None, &[first_rows]),
        "global.openaq" => ("SP", 2022, Some(1), &[("location_id", "5243")]),
        "global.who_gho" => ("BRA", 2022, Some(1), &[("indicator", "WHOSIS_000001")]),
        _ if global => ("BRA", 2022, Some(1), &[]),
        _ => ("AC", 2022, Some(1), &[]),
    };
    DataQueryParams {
        scope: if global {
            GeographicScope::Supranational {
                entity: "GLOBAL".into(),
            }
        } else {
            GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            }
        },
        jurisdiction_code: Some(jurisdiction.into()),
        year,
        month,
        extra_filters: extra
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect::<HashMap<_, _>>(),
        as_of_snapshot: None,
    }
}
