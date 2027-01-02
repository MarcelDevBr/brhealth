// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Fontes internacionais.

use std::io::Write;

use arrow::array::{Float64Array, StringArray, UInt16Array};
use brhealth_core::domain::source_spi::SourceMaturity;

use crate::common::*;

// 3. GLOBAL / SUPRANACIONAL

#[tokio::test]
async fn test_source_global_who_gho_golden_odata_and_fail_closed() {
    let source = WhoGhoDataSource::new();
    let params = create_sample_global_params();
    let locator = assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);

    let golden_odata = br#"{
        "@odata.context": "https://ghoapi.azureedge.net/api/$metadata#WHOSIS_000001",
        "value": [
            {
                "IndicatorCode": "WHOSIS_000001",
                "IndicatorName": "Life expectancy at birth (years)",
                "SpatialDim": "BRA",
                "TimeDim": 2022,
                "Dim1": "SEX_BTSX",
                "NumericValue": 75.85,
                "Low": 75.20,
                "High": 76.50,
                "SDGTarget": "3.4"
            },
            {
                "IndicatorCode": "WHOSIS_000001",
                "IndicatorName": "Life expectancy at birth (years)",
                "SpatialDim": "ARG",
                "TimeDim": 2022,
                "Dim1": "SEX_FMLE",
                "NumericValue": 79.30,
                "Low": 78.70,
                "High": 79.90,
                "SDGTarget": "3.4"
            }
        ]
    }"#;

    let (ctx, transport) = create_test_context();
    transport.register_response(&locator, golden_odata.to_vec());

    let batches = source
        .fetch_and_decode(&params, &ctx)
        .await
        .expect("WHO GHO deve decodificar OData JSON golden");
    assert_eq!(batches.len(), 1);
    let batch = &batches[0];
    assert_eq!(batch.num_rows(), 2);

    let country_col = batch
        .column_by_name("country_iso3")
        .unwrap()
        .as_any()
        .downcast_ref::<StringArray>()
        .unwrap();
    assert_eq!(country_col.value(0), "BRA");
    assert_eq!(country_col.value(1), "ARG");

    let yr_col = batch
        .column_by_name("reference_year")
        .unwrap()
        .as_any()
        .downcast_ref::<UInt16Array>()
        .unwrap();
    assert_eq!(yr_col.value(0), 2022);

    let val_col = batch
        .column_by_name("numeric_value")
        .unwrap()
        .as_any()
        .downcast_ref::<Float64Array>()
        .unwrap();
    assert!((val_col.value(0) - 75.85).abs() < 1e-6);

    // Fail-closed
    assert_rejects_garbage(&source, &params).await;
}

#[tokio::test]
async fn test_source_global_copernicus_era5() {
    let source = Era5DataSource::new();
    let params = query(2022, Some("AC"), &[]);
    let file = excerpt!("era5_rio_branco_202201.json").to_vec();
    let batch = fetch(&source, &params, file, &[]).await.unwrap();
    assert_eq!(batch.num_rows(), 2);
    assert_eq!(
        row(
            &batch,
            0,
            "timestamp_utc temperature_mean_c temperature_max_c relative_humidity_percent precipitation_total_mm solar_radiation_kj_m2"
        ),
        "2022-01-01T00:00:00Z|28.3|33.4|82.0|0.1|23870.0"
    );
    assert_rejects_garbage(&source, &params).await;
}

#[tokio::test]
async fn test_source_global_worldpop() {
    let source = WorldPopDataSource::new();
    let params = query(2020, Some("BRA"), &[]);
    let file = zipped(&[("bra.csv", excerpt!("worldpop_bra_2020.csv"))]);
    let batch = fetch(&source, &params, file, &[]).await.unwrap();
    assert_eq!(batch.num_rows(), 3);
    let people: f64 = row(&batch, 0, "estimated_population_count")
        .parse()
        .unwrap();
    let density: f64 = row(&batch, 0, "population_density_sq_km").parse().unwrap();
    assert!((people - 0.102_581_74).abs() < 1e-6);
    // A célula tem 30 segundos de arco: perto do equador, cerca de 0,85 km²
    assert!((people / density - 0.85).abs() < 0.01);
    assert!(
        source
            .resolve_locator(&query(2021, Some("BRA"), &[]))
            .is_err()
    );
    assert_rejects_garbage(&source, &params).await;
}

#[tokio::test]
async fn test_source_global_paho_plisa() {
    let source = PahoPlisaDataSource::new();
    let params = query(2016, Some("BRA"), &[]);
    let file = zipped(&[("national.csv", excerpt!("opendengue_v1_3.csv"))]);
    let batch = fetch(&source, &params, file, &[]).await.unwrap();
    assert_eq!(batch.num_rows(), 2, "só o Brasil em 2016");
    assert_eq!(
        row(
            &batch,
            0,
            "country_iso3 epidemiological_week total_cases period_start period_end"
        ),
        "BRA|1|72350|2016-01-03|2016-01-09"
    );
    assert_rejects_garbage(&source, &params).await;
}

#[tokio::test]
async fn test_source_global_openaq() {
    let source = OpenAqDataSource::new();
    let mut params = query(2022, None, &[("location_id", "5220")]);
    assert!(source.resolve_locator(&params).is_err(), "falta o mês");
    params.month = Some(1);
    let key = "records/csv.gz/locationid=5220/year=2022/month=01/location-5220-20220103.csv.gz";
    let listing = format!("<ListBucketResult><Key>{key}</Key></ListBucketResult>");
    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gzip.write_all(excerpt!("openaq_5220_20220103.csv"))
        .unwrap();
    let file = gzip.finish().unwrap();
    let uri = format!("https://openaq-data-archive.s3.amazonaws.com/{key}");
    let others = [(uri.as_str(), file.as_slice())];
    let batch = fetch(&source, &params, listing.into_bytes(), &others)
        .await
        .unwrap();
    assert_eq!(batch.num_rows(), 2);
    let columns = "location_name timestamp_utc pollutant value_micrograms_m3";
    assert_eq!(
        row(&batch, 0, columns),
        "Jacareí-5220|2022-01-03T13:00:00Z|o3|14.0"
    );
    assert_rejects_garbage(&source, &params).await;
}

/// Linhas no formato de exportações reais de 2021 e 2023. Os termos do IHME não permitem incluir
/// o arquivo no repositório.
#[tokio::test]
async fn test_source_global_ihme_gbd_exported_file() {
    let source = IhmeGbdDataSource::new();
    assert!(source.resolve_locator(&query(2021, None, &[])).is_err());
    let params = query(2021, None, &[("local_file", "gbd.zip")]);
    let csv = b"measure_id,measure_name,location_id,location_name,sex_id,sex_name,age_id,age_name,cause_id,cause_name,metric_id,metric_name,year,val,upper,lower\n\
        1,Deaths,135,Brazil,3,Both,22,All ages,294,All causes,1,Number,2021,1700000.5,1,1\n\
        1,Deaths,135,Brazil,3,Both,22,All ages,294,All causes,3,Rate,2021,780.25,1,1\n\
        1,Deaths,135,Brazil,3,Both,22,All ages,294,All causes,1,Number,2020,1500000,1,1\n";
    for file in [csv.to_vec(), zipped(&[("gbd.csv", csv)])] {
        let batch = fetch(&source, &params, file, &[]).await.unwrap();
        assert_eq!(batch.num_rows(), 2);
        let columns = "location_name metric_value metric_rate_per_100k";
        assert_eq!(row(&batch, 0, columns), "Brazil|1700000.5|");
        assert_eq!(row(&batch, 1, columns), "Brazil||780.25");
    }

    // Exportação por fator de risco: o valor é a parcela atribuída, não o total
    let risk = b"measure,location,sex,age,cause,rei,metric,year,val,upper,lower\n\
        Deaths,Brazil,Both,All ages,All causes,Alcohol use,Percent,2021,0.02,1,1\n\
        Deaths,Brazil,Both,All ages,All causes,Alcohol use,Number,2021,90000,1,1\n";
    let batch = fetch(&source, &params, risk.to_vec(), &[]).await.unwrap();
    assert_eq!(
        row(&batch, 0, "metric_value risk_factor"),
        "90000.0|Alcohol use"
    );
    assert_eq!(batch.num_rows(), 1);
    assert_rejects_garbage(&source, &params).await;
}
