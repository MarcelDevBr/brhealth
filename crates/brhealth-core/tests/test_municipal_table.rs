// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Tabela municipal com arquivos reais do Acre, 2022, sem rede.
//!
//! O ano tem 12 vezes o arquivo de janeiro do SIH. Os valores esperados vêm do R 4.6.2
//! (`epitools::ageadjust.indirect` 0.5.10.1 e `poisson.test`), a partir das colunas originais.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use arrow::array::{Array, AsArray, RecordBatch};
use arrow::datatypes::{Float64Type, UInt8Type, UInt64Type};
use brhealth_core::SourceRegistry;
use brhealth_core::application::{
    BRHealthApplicationService, MunicipalTable, PipelineExecutionOptions,
};
use brhealth_core::decoders::dbc::DbcDecompressor;
use brhealth_core::domain::ports::outbound::PortError;
use brhealth_core::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceExecutionContext,
};
use brhealth_core::infrastructure::state::MemorySyncState;
use brhealth_core::infrastructure::transport::MockTransport;
use brhealth_core::sources::datasus::PopSvsDataSource;

const POPULATION: &str = "ftp://ftp.datasus.gov.br/dissemin/publicos/IBGE/POPSVS/POPSBR22.zip";
const COVERAGE: &str = "https://relatorioaps-prd.saude.gov.br/cobertura/aps?unidadeGeografica=MUNICIPIO&coUf=12&nuCompInicio=202201&nuCompFim=202212";

const CNES: &str = "ftp://ftp.datasus.gov.br/dissemin/publicos/CNES/200508_/Dados";
const SIDRA: &str = "https://apisidra.ibge.gov.br/values/t";

/// SIH de `months` meses e CNES de `bed_months`: leitos de janeiro no 1º semestre e de julho no 2º.
fn context(months: u8, bed_months: u8) -> Arc<SourceExecutionContext> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fontes");
    let read = |name: &str| std::fs::read(fixtures.join(name)).unwrap();
    let transport = MockTransport::new();
    transport.register_response(POPULATION, read("POPSBR22.zip"));
    transport.register_response(COVERAGE, read("sisab_aps_ac_2022.json"));
    for month in 1..=months {
        transport.register_response(
            &format!("ftp://ftp.datasus.gov.br/dissemin/publicos/SIHSUS/200801_/Dados/RDAC22{month:02}.dbc"),
            read("RDAC2201.dbc"),
        );
    }
    for month in 1..=bed_months {
        let beds = if month <= 6 {
            "LTAC2201.dbc"
        } else {
            "LTAC2207.dbc"
        };
        for (table, file) in [("ST", "STAC2201.dbc"), ("LT", beds)] {
            transport.register_response(
                &format!("{CNES}/{table}/{table}AC22{month:02}.dbc"),
                read(file),
            );
        }
    }
    for (query, file) in [
        (
            "9514/n6/in%20n3%2012/v/93/p/2022/c2/all/c287/100362/c286/113635",
            "censo_populacao_ac_2022.json",
        ),
        (
            "4712/n6/in%20n3%2012/v/381/p/2022",
            "censo_domicilios_ac_2022.json",
        ),
        (
            "10295/n6/in%20n3%2012/v/13431,13534/p/2022/c2/6794/c86/95251/c58/95253",
            "censo_renda_ac_2022.json",
        ),
    ] {
        transport.register_response(&format!("{SIDRA}/{query}"), read(file));
    }
    Arc::new(SourceExecutionContext {
        transport: Arc::new(transport),
        decompressor: Arc::new(DbcDecompressor::new().unwrap()),
    })
}

async fn table(months: u8, hospital_ufs: &[String]) -> Result<MunicipalTable, PortError> {
    table_from(context(months, 12), hospital_ufs).await
}

async fn table_from(
    context: Arc<SourceExecutionContext>,
    hospital_ufs: &[String],
) -> Result<MunicipalTable, PortError> {
    let cache = tempfile::tempdir().unwrap();
    BRHealthApplicationService::new(
        Arc::new(SourceRegistry::standard()),
        context,
        Arc::new(MemorySyncState::new()),
    )
    .municipal_table(
        "AC",
        2022,
        hospital_ufs,
        &PipelineExecutionOptions {
            cache_base_path: Some(cache.path().to_path_buf()),
            ..PipelineExecutionOptions::default()
        },
    )
    .await
}

fn row_of(batch: &RecordBatch, code: &str) -> usize {
    let codes = batch["municipality_code"].as_string::<i32>();
    (0..batch.num_rows())
        .find(|row| codes.value(*row) == code)
        .unwrap()
}

#[tokio::test]
async fn matches_r_for_three_municipalities() {
    let result = table(12, &[]).await.unwrap();
    let batch = &result.batch;
    assert_eq!(batch.num_rows(), 22);
    let count = |name: &str, row| batch[name].as_primitive::<UInt64Type>().value(row);
    let real = |name: &str, row| batch[name].as_primitive::<Float64Type>().value(row);

    // população, internações, CSAP, taxa, IC, esperado, razão, IC
    let expected: [(&str, [u64; 3], [f64; 7]); 3] = [
        (
            "1200401",
            [387_008, 20_172, 2016],
            [
                52.091_946_419_7,
                49.842_607_491_9,
                54.416_634_242_2,
                3_048.321_899_38,
                0.661_347_477_906,
                0.632_790_266_017,
                0.690_861_290_078,
            ],
        ),
        (
            "1200203",
            [96_946, 5916, 864],
            [
                89.121_779_134_8,
                83.277_492_921_5,
                95.268_035_689_5,
                722.681_163_055,
                1.195_547_973_53,
                1.117_147_453_24,
                1.277_999_236_62,
            ],
        ),
        (
            "1200328",
            [9414, 132, 0],
            [
                0.0,
                0.0,
                3.918_503_775_35,
                56.238_424_114_9,
                0.0,
                0.0,
                0.065_593_2,
            ],
        ),
    ];
    for (code, counts, values) in expected {
        let row = row_of(batch, code);
        let names = ["population", "admissions", "csap_admissions"];
        assert_eq!(names.map(|name| count(name, row)), counts, "{code}");
        let names = [
            "csap_rate_10k",
            "csap_rate_ci_low",
            "csap_rate_ci_high",
            "csap_expected",
            "csap_ratio",
            "csap_ratio_ci_low",
            "csap_ratio_ci_high",
        ];
        for (name, value) in names.into_iter().zip(values) {
            let got = real(name, row);
            assert!(
                (got - value).abs() <= 1e-6 * value.max(1.0),
                "{code} {name}: {got} != {value}"
            );
        }
    }

    let capital = row_of(batch, "1200401");
    assert!((real("aps_coverage_percent", capital) - 76.869_166_67).abs() < 1e-6);
    assert!(batch["esf_coverage_percent"].is_null(capital));
    let months = batch["coverage_months"].as_primitive::<UInt8Type>();
    assert_eq!(months.value(capital), 12);
    // Município fora do relatório de cobertura: nulo, nunca zero
    let other = row_of(batch, "1200328");
    assert!(batch["aps_coverage_percent"].is_null(other));
    assert_eq!(months.value(other), 0);
}

/// Leitos contados nos arquivos originais por um leitor à parte, em Python; renda, na resposta do IBGE.
#[tokio::test]
async fn beds_and_income_match_the_original_files() {
    let batch = table(12, &[]).await.unwrap().batch;
    let names = [
        "inpatient_beds",
        "inpatient_beds_sus",
        "icu_beds",
        "icu_beds_sus",
        "inpatient_beds_sus_per_1k",
        "mean_income_per_capita_brl",
        "median_income_per_capita_brl",
    ];
    for (code, expected) in [
        (
            "1200401",
            [
                956.0,
                810.5,
                109.0,
                79.0,
                2.094_271_953_035,
                1436.01,
                833.33,
            ],
        ),
        (
            "1200203",
            [205.0, 191.0, 28.0, 10.0, 1.970_168_960_040, 905.21, 600.0],
        ),
        (
            "1200328",
            [10.0, 10.0, 0.0, 0.0, 1.062_247_716_167, 542.04, 300.0],
        ),
    ] {
        let row = row_of(&batch, code);
        for (name, value) in names.into_iter().zip(expected) {
            let got = batch[name].as_primitive::<Float64Type>().value(row);
            assert!(
                (got - value).abs() < 1e-9,
                "{code} {name}: {got} != {value}"
            );
        }
    }
    let years = batch["income_year"].as_primitive::<arrow::datatypes::UInt16Type>();
    assert!(years.iter().all(|year| year == Some(2022)));
    // 18 municípios têm leito no arquivo; nos outros quatro o zero é informação, e não falta
    let beds = batch["inpatient_beds"].as_primitive::<Float64Type>();
    assert_eq!(beds.null_count(), 0);
    assert_eq!(beds.iter().filter(|beds| *beds == Some(0.0)).count(), 4);
}

#[tokio::test]
async fn a_missing_month_of_beds_is_an_error() {
    assert!(table_from(context(12, 11), &[]).await.is_err());
}

#[tokio::test]
async fn says_what_was_left_out_and_lists_every_file() {
    let result = table(12, &[]).await.unwrap();
    assert!(
        result.notes[0].contains("hospitais de AC"),
        "{:?}",
        result.notes
    );
    // População, 12 do SIH, cobertura, 24 do CNES e 3 do Censo
    assert_eq!(result.manifest.sources.len(), 41);
    assert!(
        result
            .manifest
            .sources
            .iter()
            .all(|s| s.sha256_raw_payload.is_some())
    );
    let last = result.manifest.pipeline_steps.last().unwrap();
    assert_eq!(last.operator, "municipal_table");
    assert_eq!(last.details["hospital_ufs"], serde_json::json!(["AC"]));
}

#[tokio::test]
async fn an_incomplete_year_is_an_error() {
    let error = table(11, &[]).await.unwrap_err().to_string();
    assert!(error.contains("11 de 12 meses"), "{error}");
    assert!(table(12, &["XX".into()]).await.is_err());
    assert!(table(12, &["AC".into(), "RO".into()]).await.is_err());
}

/// Totais contados no arquivo original por um leitor à parte, em Python.
#[tokio::test]
async fn population_source_matches_the_original_file() {
    let source = PopSvsDataSource::new();
    let params = |uf: Option<&str>, year| DataQueryParams {
        scope: GeographicScope::National {
            iso_3166_alpha3: "BRA".into(),
        },
        jurisdiction_code: uf.map(Into::into),
        year,
        month: None,
        extra_filters: HashMap::new(),
        as_of_snapshot: None,
    };
    let context = context(0, 0);
    for (uf, rows, people) in [
        (Some("AC"), 3564, 872_566),
        (Some("DF"), 162, 2_952_426),
        (None, 3726, 3_824_992),
    ] {
        let batch = source
            .fetch_and_decode(&params(uf, 2022), &context)
            .await
            .unwrap()
            .remove(0);
        assert_eq!(batch.num_rows(), rows);
        let total: u32 = batch["population"]
            .as_primitive::<arrow::datatypes::UInt32Type>()
            .values()
            .iter()
            .sum();
        assert_eq!(total, people);
    }
    assert!(source.resolve_locator(&params(None, 1999)).is_err());
}
