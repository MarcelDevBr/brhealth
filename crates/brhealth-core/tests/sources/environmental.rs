// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Clima, queimadas, desmatamento e água.

use crate::common::*;

/// Cada linha do arquivo é um parâmetro; no resultado, cada linha é uma amostra.
#[tokio::test]
async fn test_source_environmental_sisagua() {
    let source = SisaguaDataSource::new();
    let params = query(2023, Some("AC"), &[]);
    let file = zipped(&[("agua.csv", excerpt!("sisagua_2023.csv"))]);
    let batch = fetch(&source, &params, file, &[]).await.unwrap();
    assert_eq!(batch.num_rows(), 2);
    let columns = "municipality_code free_residual_chlorine_mg_l turbidity_ntu total_coliforms_detected escherichia_coli_detected";
    // "MENOR_LQ" não é um valor: fica nulo
    assert_eq!(row(&batch, 0, columns), "1200401||||");
    assert_eq!(row(&batch, 1, columns), "1200252|0.6|3.0||");
    assert_rejects_garbage(&source, &params).await;
}

/// Os parâmetros de uma amostra ficam espalhados pelo arquivo: o limite não pode esvaziá-los.
#[tokio::test]
async fn test_sisagua_row_limit_keeps_every_parameter() {
    let source = SisaguaDataSource::new();
    let file = zipped(&[("agua.csv", excerpt!("sisagua_2022.csv"))]);
    let columns = "free_residual_chlorine_mg_l turbidity_ntu total_coliforms_detected escherichia_coli_detected fluoride_mg_l";
    let all = fetch(&source, &query(2022, None, &[]), file.clone(), &[])
        .await
        .unwrap();
    assert_eq!(all.num_rows(), 2);
    assert_eq!(row(&all, 1, columns), "0.18|3.0|true|true|0.06");
    let limited = query(2022, None, &[("row_limit", "1")]);
    let first = fetch(&source, &limited, file, &[]).await.unwrap();
    assert_eq!(first.num_rows(), 1);
    assert_eq!(row(&first, 0, columns), "1.84|1.2|false|false|");
}

#[tokio::test]
async fn test_source_environmental_bdqueimadas() {
    let source = BdQueimadasDataSource::new();
    let params = query(2022, None, &[]);
    let cities = r#"[{"municipio-id":1400704,"municipio-nome":"Uiramutã","UF-sigla":"RR","UF-nome":"Roraima"}]"#;
    let file = zipped(&[("focos.csv", excerpt!("bdqueimadas_2022.csv"))]);
    let others = [(MUNICIPALITIES_URI, cities.as_bytes())];
    let batch = fetch(&source, &params, file, &others).await.unwrap();
    assert_eq!(batch.num_rows(), 3);
    let columns = "municipality_code latitude longitude detection_timestamp_utc biome_name";
    assert_eq!(
        row(&batch, 0, columns),
        "1400704|4.22817|-60.18431|2022-01-11T17:15:00Z|Amazônia"
    );
    assert!(row(&batch, 1, columns).starts_with('|'), "fora da lista");
    assert_rejects_garbage(&source, &params).await;
}

/// O serviço corta as respostas: a leitura segue até uma página vazia.
#[tokio::test]
async fn test_source_environmental_prodes_reads_every_page() {
    let source = ProdesDataSource::new();
    let params = query(2024, None, &[]);
    let base = source.resolve_locator(&params).unwrap();
    let file = excerpt!("prodes.csv");
    let lines: Vec<&[u8]> = file.split_inclusive(|&byte| byte == b'\n').collect();
    let (header, first, second) = (lines[0], lines[1], lines[2]);
    let pages = [
        [header, first].concat(),
        [header, second].concat(),
        header.to_vec(),
    ];
    let uris: Vec<String> = (0..3).map(|i| format!("{base}&startIndex={i}")).collect();
    let others: Vec<(&str, &[u8])> = uris
        .iter()
        .zip(&pages)
        .map(|(uri, page)| (uri.as_str(), page.as_slice()))
        .collect();
    let batch = fetch(&source, &params, Vec::new(), &others).await.unwrap();
    assert_eq!(batch.num_rows(), 2);
    let columns = "jurisdiction_code deforested_area_sq_km detection_date";
    assert_eq!(row(&batch, 0, columns), "PA|0.1297|2008-07-13");
    assert_eq!(row(&batch, 1, columns), "PA|0.0144|2024-08-07");

    let limited = query(2024, None, &[("row_limit", "1")]);
    let first_page = format!("{}&startIndex=0", source.resolve_locator(&limited).unwrap());
    let others = [(first_page.as_str(), file)];
    let batch = fetch(&source, &limited, Vec::new(), &others).await.unwrap();
    assert_eq!(batch.num_rows(), 1);

    let broken = [(uris[0].as_str(), &b"<html></html>"[..])];
    assert!(fetch(&source, &params, Vec::new(), &broken).await.is_err());
}

#[tokio::test]
async fn test_source_environmental_inmet() {
    let source = InmetDataSource::new();
    let params = query(2022, Some("DF"), &[]);
    let name = "INMET_CO_DF_A001_BRASILIA_01-01-2022_A_31-12-2022.CSV";
    let file = zipped(&[(name, excerpt!("inmet_A001_2022.csv"))]);
    let batch = fetch(&source, &params, file.clone(), &[]).await.unwrap();
    assert_eq!(batch.num_rows(), 2);
    let columns = "station_or_grid_id timestamp_utc latitude temperature_mean_c temperature_max_c relative_humidity_percent precipitation_total_mm solar_radiation_kj_m2";
    assert_eq!(
        row(&batch, 1, columns),
        "A001|2022-01-01T01:00:00Z|-15.78944444|19.0|19.5|92.0|0.4|"
    );
    let acre = query(2022, Some("AC"), &[]);
    assert_eq!(
        fetch(&source, &acre, file, &[]).await.unwrap().num_rows(),
        0
    );
    assert_rejects_garbage(&source, &params).await;
}
