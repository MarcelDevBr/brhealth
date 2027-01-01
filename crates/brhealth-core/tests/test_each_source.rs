// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Testes unitários e de integração individuais para cada uma das 27 fontes do BRHealth.
//!
//! Inclui testes de fixtures reais (golden payloads) e validação *fail-closed*
//! (rejeição explícita de payloads corrompidos/vazios sem batches vazios silenciosos).

use std::collections::HashMap;
use std::sync::Arc;

use arrow::array::{
    Array, BooleanArray, Date32Array, Float32Array, Float64Array, StringArray,
    TimestampSecondArray, UInt16Array, UInt32Array, UInt64Array,
};
use brhealth_core::decoders::dbc::DbcDecompressor;
use brhealth_core::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceExecutionContext, SourceMaturity,
};
use brhealth_core::infrastructure::cache::MemoryCache;
use brhealth_core::infrastructure::state::MemorySyncState;
use brhealth_core::infrastructure::transport::MockTransport;
use brhealth_core::sources::*;

fn create_test_context() -> (SourceExecutionContext, Arc<MockTransport>) {
    let transport = Arc::new(MockTransport::new());
    let decompressor = Arc::new(DbcDecompressor::new().expect("Decompressor"));
    let cache = Arc::new(MemoryCache::new());
    let state = Arc::new(MemorySyncState::new());

    let ctx = SourceExecutionContext {
        transport: transport.clone(),
        decompressor,
        cache,
        state,
    };
    (ctx, transport)
}

fn create_sample_brazil_params() -> DataQueryParams {
    let mut extra = HashMap::new();
    extra.insert("disease".into(), "DENG".into());
    extra.insert("sub_system".into(), "PA".into());
    extra.insert("type".into(), "ST".into());
    extra.insert("exam_type".into(), "MAM".into());

    DataQueryParams {
        scope: GeographicScope::National {
            iso_3166_alpha3: "BRA".into(),
        },
        jurisdiction_code: Some("SP".into()),
        year: 2022,
        month: Some(1),
        extra_filters: extra,
        as_of_snapshot: None,
    }
}

fn create_sample_global_params() -> DataQueryParams {
    let mut extra = HashMap::new();
    extra.insert("indicator".into(), "WHOSIS_000001".into());
    extra.insert("measure".into(), "Deaths".into());
    extra.insert("grid_type".into(), "reanalysis".into());

    DataQueryParams {
        scope: GeographicScope::Supranational {
            entity: "GLOBAL".into(),
        },
        jurisdiction_code: Some("BRA".into()),
        year: 2022,
        month: Some(1),
        extra_filters: extra,
        as_of_snapshot: None,
    }
}

fn assert_metadata_and_locator(
    source: &dyn HealthDataSourceSPI,
    params: &DataQueryParams,
    expected_maturity: SourceMaturity,
) -> String {
    let meta = source.metadata();
    assert!(!meta.id.is_empty(), "ID da fonte não pode ser vazio");
    assert!(!meta.display_name.is_empty(), "Nome não pode ser vazio");
    assert!(
        !meta.maintaining_agency.is_empty(),
        "Órgão não pode ser vazio"
    );
    assert_eq!(
        source.maturity(),
        expected_maturity,
        "Maturidade incorreta para {}",
        meta.id
    );

    let schema = source.target_schema();
    assert!(!schema.fields().is_empty(), "Esquema Arrow deve ter campos");

    let locator = source
        .resolve_locator(params)
        .expect("Locator deve ser resolvido");
    assert!(!locator.is_empty(), "Locator não pode ser vazio");
    locator
}

async fn assert_fail_closed_on_corrupt_payload(
    source: &dyn HealthDataSourceSPI,
    params: &DataQueryParams,
) {
    let locator = source.resolve_locator(params).expect("Locator válido");
    let (ctx, transport) = create_test_context();

    // 1. Bytes binários corrompidos
    transport.register_response(&locator, vec![0u8; 64]);
    let res_corrupt = source.fetch_and_decode(params, &ctx).await;
    assert!(
        res_corrupt.is_err(),
        "Fonte '{}' deve retornar Err (fail-closed) para payload corrompido",
        source.metadata().id
    );

    // 2. Payload vazio
    transport.register_response(&locator, Vec::new());
    let res_empty = source.fetch_and_decode(params, &ctx).await;
    assert!(
        res_empty.is_err(),
        "Fonte '{}' deve retornar Err (fail-closed) para payload vazio",
        source.metadata().id
    );
}

// ==========================================
// 1. DATASUS (11 FONTES)
// ==========================================

#[tokio::test]
async fn test_source_datasus_sim() {
    let source = SimDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);
    assert_fail_closed_on_corrupt_payload(&source, &params).await;
}

#[tokio::test]
async fn test_source_datasus_sinasc() {
    let source = SinascDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);
    assert_fail_closed_on_corrupt_payload(&source, &params).await;
}

#[tokio::test]
async fn test_source_datasus_sih() {
    let source = SihDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);
    assert_fail_closed_on_corrupt_payload(&source, &params).await;
}

#[tokio::test]
async fn test_source_datasus_sinan() {
    let source = SinanDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);
    assert_fail_closed_on_corrupt_payload(&source, &params).await;
}

/// Botulismo 2022: arquivo nacional real, com 38 notificações.
#[tokio::test]
async fn test_source_datasus_sinan_real_file() {
    const FILE: &[u8] = include_bytes!("fixtures/BOTUBR22.dbc");
    const PRELIM: &str =
        "ftp://ftp.datasus.gov.br/dissemin/publicos/SINAN/DADOS/PRELIM/BOTUBR22.dbc";
    let source = SinanDataSource::new();
    let mut params = create_sample_brazil_params();
    params.extra_filters.insert("disease".into(), "botu".into());
    params.jurisdiction_code = None;

    let (ctx, transport) = create_test_context();
    transport.register_response(&source.resolve_locator(&params).unwrap(), FILE.to_vec());
    let all = source
        .fetch_and_decode(&params, &ctx)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(all.num_rows(), 38);
    let dates = all.column_by_name("notification_date").unwrap();
    let dates = dates.as_any().downcast_ref::<Date32Array>().unwrap();
    // Todas em 2022 (18993 = 2022-01-01)
    assert!(dates.iter().all(|d| (18993..19358).contains(&d.unwrap())));
    let ages = all.column_by_name("age_years").unwrap();
    let ages = ages.as_any().downcast_ref::<UInt16Array>().unwrap();
    assert!(ages.iter().flatten().all(|a| a < 120));

    // A soma das UFs é o arquivo nacional
    let mut total = 0;
    for uf in brhealth_core::domain::transforms::validators::VALID_BRAZILIAN_UFS {
        params.jurisdiction_code = Some(uf.into());
        total += source.fetch_and_decode(&params, &ctx).await.unwrap()[0].num_rows();
    }
    assert_eq!(total, 38);

    // Só em PRELIM: usa o preliminar e registra de onde veio
    let (ctx, transport) = create_test_context();
    transport.register_response(PRELIM, FILE.to_vec());
    let batch = source
        .fetch_and_decode(&params, &ctx)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(
        batch.schema().metadata().get("brhealth.source_uri"),
        Some(&PRELIM.to_string())
    );
}

/// SIH, SIM, SINASC e SIA trazem a data como texto; o óbito do SIH vem como número.
#[tokio::test]
async fn test_sih_real_file_dates_and_deaths() {
    let source = SihDataSource::new();
    let params = create_sample_brazil_params();
    let (ctx, transport) = create_test_context();
    transport.register_response(
        &source.resolve_locator(&params).unwrap(),
        include_bytes!("fixtures/RDAC2201.dbc").to_vec(),
    );
    let batch = source
        .fetch_and_decode(&params, &ctx)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(batch.num_rows(), 3977);

    let deaths = batch.column_by_name("death_outcome").unwrap();
    let deaths = deaths.as_any().downcast_ref::<BooleanArray>().unwrap();
    assert_eq!(deaths.true_count(), 210);

    for name in ["admission_date", "discharge_date"] {
        let dates = batch.column_by_name(name).unwrap();
        let dates = dates.as_any().downcast_ref::<Date32Array>().unwrap();
        assert_eq!(dates.null_count(), 0, "{name}");
        assert!(dates.iter().flatten().all(|d| d > 18000 && d < 19100));
    }
}

#[tokio::test]
async fn test_sim_real_file_dates() {
    let source = SimDataSource::new();
    let params = create_sample_brazil_params();
    let (ctx, transport) = create_test_context();
    transport.register_response(
        &source.resolve_locator(&params).unwrap(),
        include_bytes!("fixtures/doac2022.dbc").to_vec(),
    );
    let batch = source
        .fetch_and_decode(&params, &ctx)
        .await
        .unwrap()
        .remove(0);
    let dates = batch.column_by_name("event_date").unwrap();
    let dates = dates.as_any().downcast_ref::<Date32Array>().unwrap();
    assert_eq!(dates.null_count(), 0);
    assert!(dates.iter().all(|d| (18993..19358).contains(&d.unwrap())));
}

#[tokio::test]
async fn test_source_datasus_siasus() {
    let source = SiasusDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);
    assert_fail_closed_on_corrupt_payload(&source, &params).await;
}

#[tokio::test]
async fn test_source_datasus_cnes() {
    let source = CnesDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);
    assert_fail_closed_on_corrupt_payload(&source, &params).await;
}

/// Doses aplicadas no Acre em 1994: arquivo DBF real e anual.
#[tokio::test]
async fn test_source_datasus_sipni() {
    let source = SipniDataSource::new();
    let mut params = create_sample_brazil_params();
    assert!(source.resolve_locator(&params).is_err(), "2022 não existe");

    params.year = 1994;
    params.jurisdiction_code = Some("AC".into());
    let locator = assert_metadata_and_locator(&source, &params, SourceMaturity::Beta);
    assert_fail_closed_on_corrupt_payload(&source, &params).await;

    let (ctx, transport) = create_test_context();
    transport.register_response(&locator, include_bytes!("fixtures/DPNIAC94.DBF").to_vec());
    let batch = source
        .fetch_and_decode(&params, &ctx)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(batch.num_rows(), 1639);
    let doses = batch.column_by_name("doses_applied").unwrap();
    let doses = doses.as_any().downcast_ref::<UInt32Array>().unwrap();
    assert_eq!(arrow::compute::sum(doses), Some(247271));
    let period = batch.column_by_name("reference_period").unwrap();
    let period = period.as_any().downcast_ref::<StringArray>().unwrap();
    assert_eq!(period.value(0), "1994");
    let city = batch.column_by_name("vaccination_municipality").unwrap();
    let city = city.as_any().downcast_ref::<StringArray>().unwrap();
    assert_eq!(city.value(0), "1200054");
}

/// Trechos reais da API: o formato mudou em 2021.
#[tokio::test]
async fn test_source_datasus_sisab_api_formats() {
    let source = SisabDataSource::new();
    let mut params = create_sample_brazil_params();
    for (year, payload, teams, population) in [
        (
            2020,
            r#"[{"nuComp":"202001","sgUf":"AC","coMunicipioIbge":"120001","qtEsf":"5","qtEAbParametrizada":"0","qtPopulacao":"15,256","qtCoberturaSf":"15,256","pcCoberturaSf":"100"}]"#,
            5,
            15256,
        ),
        (
            2024,
            r#"[{"nuComp":"01/2024","sgUf":"AC","coMunicipioIbge":"120001","qtPopulacao":14021,"qtEsf":7,"qtEap30":1,"qtEap20":0,"qtCobertura":117.77}]"#,
            7,
            14021,
        ),
    ] {
        params.year = year;
        let (ctx, transport) = create_test_context();
        transport.register_response(
            &source.resolve_locator(&params).unwrap(),
            payload.as_bytes().to_vec(),
        );
        let batch = source
            .fetch_and_decode(&params, &ctx)
            .await
            .unwrap()
            .remove(0);
        let count = |name: &str| {
            let col = batch.column_by_name(name).unwrap();
            col.as_any().downcast_ref::<UInt32Array>().unwrap().value(0)
        };
        assert_eq!(count("esf_teams_count"), teams);
        assert_eq!(count("reference_population"), population);
        let period = batch.column_by_name("competence_year_month").unwrap();
        let period = period.as_any().downcast_ref::<StringArray>().unwrap();
        assert_eq!(period.value(0), format!("{year}01"));
        // Cobertura da APS e da ESF são indicadores diferentes
        let esf_is_null = batch
            .column_by_name("esf_coverage_percent")
            .unwrap()
            .is_null(0);
        let aps_is_null = batch
            .column_by_name("aps_coverage_percent")
            .unwrap()
            .is_null(0);
        assert_eq!((esf_is_null, aps_is_null), (year == 2024, year == 2020));
    }
}

#[tokio::test]
async fn test_source_datasus_sisvan() {
    let source = SisvanDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Beta);
}

#[tokio::test]
async fn test_source_datasus_siscan() {
    let source = SiscanDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Beta);
}

#[tokio::test]
async fn test_source_datasus_bps() {
    let source = BpsDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Beta);
}

#[tokio::test]
async fn test_source_datasus_sisab_golden_csv_and_fail_closed() {
    let source = SisabDataSource::new();
    let params = create_sample_brazil_params();
    let locator = assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);

    // 1. Golden fixture CSV (com código IBGE 6 dígitos -> harmonizado para 7 dígitos)
    let golden_csv = b"CO_MUNICIPIO_IBGE;SG_UF;NU_COMPETENCIA;QT_EQUIPE_SF;QT_EQUIPE_AB;QT_POPULACAO_COBERTA_SF;PC_COBERTURA_SF;QT_ATENDIMENTO_INDIVIDUAL;QT_VISITA_DOMICILIAR;QT_CONSULTA_PRENATAL\n355030;SP;202201;1420;85;5400000;47,15;982340;410220;65400\n310620;MG;202201;588;12;2028600;80,50;312000;198500;22100\n";

    let (ctx, transport) = create_test_context();
    transport.register_response(&locator, golden_csv.to_vec());

    let batches = source
        .fetch_and_decode(&params, &ctx)
        .await
        .expect("SISAB deve decodificar CSV golden");
    assert_eq!(batches.len(), 1);
    let batch = &batches[0];
    assert_eq!(batch.num_rows(), 2);

    let mun_col = batch
        .column_by_name("municipality_code")
        .unwrap()
        .as_any()
        .downcast_ref::<StringArray>()
        .unwrap();
    assert_eq!(mun_col.value(0), "3550308"); // São Paulo 6->7 dígitos
    assert_eq!(mun_col.value(1), "3106200"); // Belo Horizonte 6->7 dígitos

    let esf_col = batch
        .column_by_name("esf_teams_count")
        .unwrap()
        .as_any()
        .downcast_ref::<UInt32Array>()
        .unwrap();
    assert_eq!(esf_col.value(0), 1420);

    let cov_col = batch
        .column_by_name("esf_coverage_percent")
        .unwrap()
        .as_any()
        .downcast_ref::<Float32Array>()
        .unwrap();
    assert!((cov_col.value(0) - 47.15).abs() < 1e-2);

    // 2. Golden fixture JSON
    let golden_json = br#"{"data":[{"coMunicipioIbge":"355030","sgUf":"SP","nuCompetencia":"202201","qtEquipeSf":1420,"pcCoberturaSf":47.15}]}"#;
    transport.register_response(&locator, golden_json.to_vec());
    let json_batches = source
        .fetch_and_decode(&params, &ctx)
        .await
        .expect("SISAB deve decodificar JSON golden");
    assert_eq!(json_batches[0].num_rows(), 1);

    // 3. Fail-closed em payload corrompido
    assert_fail_closed_on_corrupt_payload(&source, &params).await;
}

// ==========================================
// 2. IBGE (5 FONTES)
// ==========================================

/// Resposta do SIDRA no formato real: a primeira linha é o cabeçalho.
fn sidra(rows: &[(&str, &str, &str)]) -> Vec<u8> {
    let mut json = String::from(r#"[{"V":"Valor","D1C":"Município (Código)","D4C":"Sexo"}"#);
    for (city, sex, value) in rows {
        json.push_str(&format!(
            r#",{{"V":"{value}","D1C":"{city}","D4C":"{sex}"}}"#
        ));
    }
    json.push(']');
    json.into_bytes()
}

#[tokio::test]
async fn test_source_ibge_censo_sidra() {
    let source = IbgeCensoDataSource::new();
    let params = create_sample_brazil_params();
    let locator = assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);
    let households = "https://apisidra.ibge.gov.br/values/t/4712/n6/in%20n3%2035/v/381/p/2022";

    let (ctx, transport) = create_test_context();
    transport.register_response(
        &locator,
        sidra(&[
            ("1200013", "6794", "14021"),
            ("1200013", "4", "7154"),
            ("1200013", "5", "6867"),
            // Município que não existia no ano: fica de fora
            ("9999999", "6794", "..."),
        ]),
    );
    transport.register_response(households, sidra(&[("1200013", "", "4461")]));

    let batch = source
        .fetch_and_decode(&params, &ctx)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(batch.num_rows(), 1);
    let value = |name: &str| {
        batch
            .column_by_name(name)
            .unwrap()
            .as_any()
            .downcast_ref::<UInt32Array>()
            .unwrap()
            .value(0)
    };
    assert_eq!(value("total_population"), 14021);
    assert_eq!(value("male_population"), 7154);
    assert_eq!(value("female_population"), 6867);
    assert_eq!(value("total_private_households"), 4461);

    let no_census = DataQueryParams {
        year: 2015,
        ..params.clone()
    };
    assert!(source.resolve_locator(&no_census).is_err());
    assert_fail_closed_on_corrupt_payload(&source, &params).await;
}

#[tokio::test]
async fn test_source_ibge_pnad() {
    let source = IbgePnadDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Beta);
}

#[tokio::test]
async fn test_source_ibge_pof() {
    let source = IbgePofDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Beta);
}

#[tokio::test]
async fn test_source_ibge_pense() {
    let source = IbgePenseDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Beta);
}

#[tokio::test]
async fn test_source_ibge_munic() {
    let source = IbgeMunicDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Beta);
}

// ==========================================
// 3. MDS (1 FONTE)
// ==========================================

#[tokio::test]
async fn test_source_mds_cadunico() {
    let source = CadUnicoDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Beta);
}

// ==========================================
// 4. AMBIENTAL / CLIMA (4 FONTES)
// ==========================================

#[tokio::test]
async fn test_source_environmental_inmet_golden_csv_null_preservation_and_fail_closed() {
    let source = InmetDataSource::new();
    let params = create_sample_brazil_params();
    let locator = assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);

    // Linha 0: completa com data, hora e lat/lon reais (Brasília A001)
    // Linha 1: sem data e sem lat/lon -> DEVE preservar nulls (nunca injetar SP -23.55 ou 2024-01-01)
    let golden_csv = b"CD_ESTACAO;DT_MEDICAO;HR_MEDICAO;VL_LATITUDE;VL_LONGITUDE;TEM_MED;TEM_MAX;TEM_MIN;UMD_MED;CHUVA;RAD_GLO\nA001;2022-07-15;12:00:00;-15,7894;-47,9258;23,4;28,1;17,2;55,0;0,0;1850,5\nA701;;;;;21,0;25,0;18,0;70,0;2,4;\n";

    let (ctx, transport) = create_test_context();
    transport.register_response(&locator, golden_csv.to_vec());

    let batches = source
        .fetch_and_decode(&params, &ctx)
        .await
        .expect("INMET deve decodificar CSV delimitado por ponto e vírgula");
    assert_eq!(batches.len(), 1);
    let batch = &batches[0];
    assert_eq!(batch.num_rows(), 2);

    let station_col = batch
        .column_by_name("station_or_grid_id")
        .unwrap()
        .as_any()
        .downcast_ref::<StringArray>()
        .unwrap();
    assert_eq!(station_col.value(0), "A001");
    assert_eq!(station_col.value(1), "A701");

    let ts_col = batch
        .column_by_name("timestamp_utc")
        .unwrap()
        .as_any()
        .downcast_ref::<TimestampSecondArray>()
        .unwrap();
    // 2022-07-15T12:00:00Z == 1657886400
    assert!(ts_col.is_valid(0));
    assert_eq!(ts_col.value(0), 1_657_886_400);
    assert!(ts_col.is_null(1), "Timestamp ausente deve permanecer nulo");

    let lat_col = batch
        .column_by_name("latitude")
        .unwrap()
        .as_any()
        .downcast_ref::<Float64Array>()
        .unwrap();
    assert!(lat_col.is_valid(0));
    assert!((lat_col.value(0) - (-15.7894)).abs() < 1e-4);
    assert!(lat_col.is_null(1), "Latitude ausente deve permanecer nula");

    let lon_col = batch
        .column_by_name("longitude")
        .unwrap()
        .as_any()
        .downcast_ref::<Float64Array>()
        .unwrap();
    assert!(lon_col.is_valid(0));
    assert!((lon_col.value(0) - (-47.9258)).abs() < 1e-4);
    assert!(lon_col.is_null(1), "Longitude ausente deve permanecer nula");

    let h3_col = batch
        .column_by_name("h3_index_res7")
        .unwrap()
        .as_any()
        .downcast_ref::<UInt64Array>()
        .unwrap();
    assert!(h3_col.is_valid(0));
    assert_ne!(h3_col.value(0), 0);
    assert!(h3_col.is_null(1), "H3 sem coordenadas deve permanecer nulo");

    let tmed_col = batch
        .column_by_name("temperature_mean_c")
        .unwrap()
        .as_any()
        .downcast_ref::<Float32Array>()
        .unwrap();
    assert!((tmed_col.value(0) - 23.4).abs() < 1e-2);

    // Fail-closed
    assert_fail_closed_on_corrupt_payload(&source, &params).await;
}

#[tokio::test]
async fn test_source_environmental_bdqueimadas() {
    let source = BdQueimadasDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Beta);
}

#[tokio::test]
async fn test_source_environmental_prodes() {
    let source = ProdesDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Beta);
}

#[tokio::test]
async fn test_source_environmental_sisagua() {
    let source = SisaguaDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Beta);
}

// ==========================================
// 5. GLOBAL / SUPRANACIONAL (6 FONTES)
// ==========================================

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
    assert_fail_closed_on_corrupt_payload(&source, &params).await;
}

#[tokio::test]
async fn test_source_global_ihme_gbd() {
    let source = IhmeGbdDataSource::new();
    let params = create_sample_global_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Beta);
}

#[tokio::test]
async fn test_source_global_copernicus_era5() {
    let source = Era5DataSource::new();
    let params = create_sample_global_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::RequiresApiKey);
}

#[tokio::test]
async fn test_source_global_worldpop() {
    let source = WorldPopDataSource::new();
    let params = create_sample_global_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Beta);
}

#[tokio::test]
async fn test_source_global_paho_plisa() {
    let source = PahoPlisaDataSource::new();
    let params = create_sample_global_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Beta);
}

#[tokio::test]
async fn test_source_global_openaq_golden_json_and_fail_closed() {
    let source = OpenAqDataSource::new();
    let params = create_sample_global_params();
    let locator = assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);

    let golden_openaq = r#"{
        "meta": { "name": "openaq-api", "found": 2 },
        "results": [
            {
                "locationId": 2178,
                "location": "Parque Dom Pedro II",
                "parameter": "pm25",
                "value": 18.5,
                "unit": "µg/m³",
                "country": "BR",
                "date": { "utc": "2022-06-10T15:00:00Z", "local": "2022-06-10T12:00:00-03:00" },
                "coordinates": { "latitude": -23.5448, "longitude": -46.6277 }
            },
            {
                "locationId": 2179,
                "location": "Pinheiros",
                "parameter": "no2",
                "value": 34.2,
                "unit": "µg/m³",
                "country": "BRA",
                "date": { "utc": "2022-06-10T16:00:00Z" },
                "coordinates": { "latitude": -23.5614, "longitude": -46.7019 }
            }
        ]
    }"#
    .as_bytes();

    let (ctx, transport) = create_test_context();
    transport.register_response(&locator, golden_openaq.to_vec());

    let batches = source
        .fetch_and_decode(&params, &ctx)
        .await
        .expect("OpenAQ deve decodificar JSON results golden");
    assert_eq!(batches.len(), 1);
    let batch = &batches[0];
    assert_eq!(batch.num_rows(), 2);

    let loc_col = batch
        .column_by_name("location_name")
        .unwrap()
        .as_any()
        .downcast_ref::<StringArray>()
        .unwrap();
    assert_eq!(loc_col.value(0), "Parque Dom Pedro II");

    let country_col = batch
        .column_by_name("country_iso3")
        .unwrap()
        .as_any()
        .downcast_ref::<StringArray>()
        .unwrap();
    assert_eq!(country_col.value(0), "BRA"); // Normalizado BR -> BRA
    assert_eq!(country_col.value(1), "BRA");

    let pol_col = batch
        .column_by_name("pollutant")
        .unwrap()
        .as_any()
        .downcast_ref::<StringArray>()
        .unwrap();
    assert_eq!(pol_col.value(0), "pm25");
    assert_eq!(pol_col.value(1), "no2");

    let val_col = batch
        .column_by_name("value_micrograms_m3")
        .unwrap()
        .as_any()
        .downcast_ref::<Float32Array>()
        .unwrap();
    assert!((val_col.value(0) - 18.5).abs() < 1e-4);

    let h3_col = batch
        .column_by_name("h3_index_res8")
        .unwrap()
        .as_any()
        .downcast_ref::<UInt64Array>()
        .unwrap();
    assert!(h3_col.is_valid(0));
    assert_ne!(h3_col.value(0), 0);

    // Fail-closed
    assert_fail_closed_on_corrupt_payload(&source, &params).await;
}
