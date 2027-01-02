// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Bases do DATASUS e do Ministério da Saúde.

use arrow::array::{
    Array, BooleanArray, Date32Array, Float32Array, StringArray, UInt16Array, UInt32Array,
};
use brhealth_core::domain::ports::outbound::DecompressorPort;
use brhealth_core::domain::schema::CanonicalSchemas;
use brhealth_core::domain::source_spi::{GeographicScope, SourceMaturity};

use crate::common::*;

// 1. DATASUS

#[tokio::test]
async fn test_source_datasus_sim() {
    let source = SimDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);
    assert_rejects_garbage(&source, &params).await;
}

#[tokio::test]
async fn test_source_datasus_sinasc() {
    let source = SinascDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);
    assert_rejects_garbage(&source, &params).await;
}

#[tokio::test]
async fn test_source_datasus_sih() {
    let source = SihDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);
    assert_rejects_garbage(&source, &params).await;
}

#[tokio::test]
async fn test_source_datasus_sinan() {
    let source = SinanDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);
    assert_rejects_garbage(&source, &params).await;
}

/// Botulismo 2022: arquivo nacional real, com 38 notificações.
#[tokio::test]
async fn test_source_datasus_sinan_real_file() {
    const FILE: &[u8] = excerpt!("BOTUBR22.dbc");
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
    assert!(source.fetch_and_decode(&params, &ctx).await.is_ok());
}

/// SIH, SIM, SINASC e SIA trazem a data como texto; o óbito do SIH vem como número.
#[tokio::test]
async fn test_sih_real_file_dates_and_deaths() {
    let source = SihDataSource::new();
    let params = create_sample_brazil_params();
    let (ctx, transport) = create_test_context();
    transport.register_response(
        &source.resolve_locator(&params).unwrap(),
        excerpt!("RDAC2201.dbc").to_vec(),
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
        excerpt!("doac2022.dbc").to_vec(),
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
    assert_rejects_garbage(&source, &params).await;
}

#[tokio::test]
async fn test_source_datasus_cnes() {
    let source = CnesDataSource::new();
    let params = create_sample_brazil_params();
    assert_metadata_and_locator(&source, &params, SourceMaturity::Stable);
    assert_rejects_garbage(&source, &params).await;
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
    assert_rejects_garbage(&source, &params).await;

    let (ctx, transport) = create_test_context();
    transport.register_response(&locator, excerpt!("DPNIAC94.DBF").to_vec());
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
    assert_rejects_garbage(&source, &params).await;
}

#[tokio::test]
async fn test_source_datasus_sisvan() {
    let source = SisvanDataSource::new();
    let params = query(2023, None, &[]);
    let file = zipped(&[("sisvan.csv", excerpt!("sisvan_2023.csv"))]);
    let batch = fetch(&source, &params, file.clone(), &[]).await.unwrap();
    assert_eq!(batch.num_rows(), 3);
    assert_eq!(
        row(
            &batch,
            0,
            "assessment_date patient_municipality age_years sex weight_kg height_cm bmi who_growth_classification reference_period"
        ),
        "2023-01-06|4309506|37|F|51.0|170.0|17.65|Baixo peso|202301"
    );
    let parana = query(2023, Some("PR"), &[]);
    assert_eq!(
        fetch(&source, &parana, file, &[]).await.unwrap().num_rows(),
        1
    );
    assert!(source.resolve_locator(&query(2007, None, &[])).is_err());
    assert_rejects_garbage(&source, &params).await;
}

/// Em 2013 o separador é a vírgula; nos demais anos, o ponto e vírgula.
#[tokio::test]
async fn test_source_datasus_siscan() {
    let source = SiscanDataSource::new();
    let params = query(2013, None, &[]);
    let file = excerpt!("siscan_mamografia_2013.csv");
    let batch = fetch(&source, &params, file.to_vec(), &[]).await.unwrap();
    assert_eq!(batch.num_rows(), 3);
    let columns = "exam_id patient_municipality patient_age_years clinical_indication diagnostic_result competence_year_month";
    assert_eq!(
        row(&batch, 0, columns),
        "418|3552205|46|Rastreamento|BI-RADS 1|201310"
    );

    let semicolons = String::from_utf8_lossy(file).replace(',', ";").into_bytes();
    let other_year = query(2014, Some("MS"), &[]);
    let batch = fetch(&source, &other_year, semicolons, &[]).await.unwrap();
    assert_eq!(batch.num_rows(), 1);
    assert!(row(&batch, 0, columns).starts_with("356|5003454|70|Rastreamento|"));

    let unknown = query(2014, None, &[("exam_type", "RAIO_X")]);
    assert!(source.resolve_locator(&unknown).is_err());
    assert_rejects_garbage(&source, &params).await;
}

/// O formato mudou em 2023: codificação, datas, números e nomes das colunas.
#[tokio::test]
async fn test_source_datasus_bps() {
    let source = BpsDataSource::new();
    let cities = r#"[{"municipio-id":2701100,"municipio-nome":"Branquinha","UF-sigla":"AL","UF-nome":"Alagoas"},
        {"municipio-id":3123502,"municipio-nome":"Douradoquara","UF-sigla":"MG","UF-nome":"Minas Gerais"}]"#;
    let others = [(MUNICIPALITIES_URI, cities.as_bytes())];
    let columns =
        "procurement_date catmat_code unit_price_brl quantity_purchased buyer_jurisdiction";
    for (year, file, expected) in [
        (
            2022,
            excerpt!("bps_2022.csv"),
            "2022-01-20|268856|0.06|7500|2701100",
        ),
        (
            2025,
            excerpt!("bps_2025.csv"),
            "2025-01-02|267311|1.4659|100|3123502",
        ),
    ] {
        let params = query(year, None, &[]);
        let file = zipped(&[("bps.csv", file)]);
        let batch = fetch(&source, &params, file, &others).await.unwrap();
        assert_eq!(batch.num_rows(), 3);
        assert_eq!(row(&batch, 0, columns), expected);
    }
    assert_rejects_garbage(&source, &query(2022, None, &[])).await;
}

// Os valores esperados do SIM, SINASC, SIH, SIA e CNES foram somados nos arquivos originais por
// um leitor independente, escrito em Python a partir da especificação do formato.

#[tokio::test]
async fn test_source_datasus_sim_real_file() {
    let source = SimDataSource::new();
    let params = query(2022, Some("12"), &[]);
    let payload = excerpt!("doac2022.dbc").to_vec();
    let batch = fetch(&source, &params, payload, &[]).await.unwrap();
    assert_eq!(batch.num_rows(), 4159);
    // 10 idades ignoradas (999) e uma de 131 anos, acima do limite aceito
    assert_eq!(column_sum(&batch, "age_years"), 246_794.0 - 131.0);
    assert_eq!(count(&batch, "age_years", ""), 11);
    assert_eq!(count(&batch, "sex", "M"), 2432);
    assert_eq!(count(&batch, "sex", ""), 5);
    assert_eq!(count(&batch, "maternal_death", "true"), 5);
    assert_eq!(count(&batch, "jurisdiction_code", "1200000"), 13); // município ignorado
    assert_rejects_garbage(&source, &params).await;
}

#[tokio::test]
async fn test_vital_statistics_fall_back_to_preliminary_only_when_final_is_missing() {
    let source = SimDataSource::new();
    let params = query(2026, Some("AC"), &[]);
    let transport = Arc::new(MockTransport::new());
    let context = SourceExecutionContext {
        transport: transport.clone(),
        decompressor: Arc::new(DbcDecompressor::new().unwrap()),
    };
    transport.register_response(
        "ftp://ftp.datasus.gov.br/dissemin/publicos/SIM/PRELIM/DORES/DOAC2026.dbc",
        excerpt!("doac2022.dbc").to_vec(),
    );
    assert!(source.fetch_and_decode(&params, &context).await.is_ok());
    // Dado final corrompido é erro: o preliminar não pode substituí-lo
    transport.register_response(&source.resolve_locator(&params).unwrap(), vec![0; 64]);
    assert!(source.fetch_and_decode(&params, &context).await.is_err());

    let too_old = query(1995, Some("AC"), &[]);
    assert!(source.fetch_and_decode(&too_old, &context).await.is_err());
}

#[test]
fn test_source_datasus_sinasc_real_file() {
    let batch = SinascDataSource::new()
        .harmonize_batch(&dbf(excerpt!("sinasc_ac_2022.dbf")))
        .unwrap();
    assert_eq!(batch.num_rows(), 150);
    assert_eq!(
        row(&batch, 0, "record_id jurisdiction_code birth_date"),
        "12638|1200013|2022-01-05"
    );
    assert_eq!(column_sum(&batch, "birth_weight_grams"), 478_635.0);
    assert_eq!(count(&batch, "sex", "F"), 77);
    assert_eq!(count(&batch, "delivery_type", "Cesáreo"), 76);
    assert_eq!(count(&batch, "congenital_anomaly", "true"), 1);
    assert_eq!(count(&batch, "congenital_anomaly", "false"), 70);
    assert_eq!(count(&batch, "congenital_anomaly", ""), 79); // ignorado ou em branco
    assert_eq!(count(&batch, "apgar_1min", ""), 9);
    assert_eq!(count(&batch, "gestational_weeks", ""), 2);
}

fn sih_uri(month: u8) -> String {
    format!("ftp://ftp.datasus.gov.br/dissemin/publicos/SIHSUS/200801_/Dados/RDAC22{month:02}.dbc")
}

#[tokio::test]
async fn test_source_datasus_sih_real_file() {
    let source = SihDataSource::new();
    let january = excerpt!("RDAC2201.dbc");
    let params = DataQueryParams {
        month: Some(1),
        ..query(2022, Some("AC"), &[])
    };
    let batch = fetch(&source, &params, january.to_vec(), &[])
        .await
        .unwrap();
    assert_eq!(batch.num_rows(), 3977);
    assert!((column_sum(&batch, "total_paid_amount") - 3_547_361.84).abs() < 0.01);
    assert_eq!(column_sum(&batch, "length_of_stay_days"), 20_411.0);
    assert_eq!(column_sum(&batch, "icu_days"), 1_613.0);
    assert_eq!(count(&batch, "death_outcome", "true"), 210);
    assert_eq!(count(&batch, "aih_type", "1"), 3977); // nenhuma continuação neste mês
    // Somados no arquivo original, com as tabelas SEXO.CNV e RACACOR.CNV do TabWin
    assert_eq!(count(&batch, "sex", "F"), 2556);
    assert_eq!(count(&batch, "sex", "M"), 1421);
    assert_eq!(count(&batch, "race_ethnicity", "Parda"), 2652);
    assert_eq!(count(&batch, "race_ethnicity", "Amarela"), 108);
    assert_eq!(count(&batch, "race_ethnicity", ""), 1082);
    assert_eq!(count(&batch, "age_years", "0"), 137 + 71); // dias e meses
    assert_eq!(count(&batch, "age_years", ""), 0);
    // DIAG_SECUN vem zerado desde 2014; o diagnóstico está em DIAGSEC1
    assert_eq!(count(&batch, "secondary_diagnosis_icd10", ""), 3977 - 358);

    // Sem mês, lê o ano: aqui há duas competências publicadas
    let year = query(2022, Some("AC"), &[]);
    let (february, march) = (sih_uri(2), sih_uri(3));
    let batch = fetch(&source, &year, january.to_vec(), &[(&february, january)])
        .await
        .unwrap();
    assert_eq!(batch.num_rows(), 2 * 3977);
    // Falta fevereiro, mas há março: o ano não pode parecer completo
    let gap = fetch(&source, &year, january.to_vec(), &[(&march, january)]).await;
    assert!(gap.is_err());

    assert!(source.resolve_locator(&query(2022, None, &[])).is_err());
    let old = source
        .resolve_locator(&query(2000, Some("AC"), &[]))
        .unwrap();
    assert!(old.ends_with("/199201_200712/Dados/RDAC0001.dbc"), "{old}");
    assert_rejects_garbage(&source, &params).await;
}

#[tokio::test]
async fn test_source_datasus_siasus_real_file() {
    let source = SiasusDataSource::new();
    let batch = source
        .harmonize_batch(&dbf(excerpt!("sia_ac_2022_01.dbf")))
        .unwrap();
    assert_eq!(batch.num_rows(), 300);
    assert_eq!(column_sum(&batch, "quantity_produced"), 2_704.0);
    assert_eq!(column_sum(&batch, "quantity_approved"), 2_702.0);
    assert!((column_sum(&batch, "total_paid_amount") - 23_782.23).abs() < 0.01);
    assert_eq!(column_sum(&batch, "patient_age_years"), 11_065.0);
    assert_eq!(count(&batch, "patient_age_years", ""), 16); // idade não exigida ou inexistente
    assert_eq!(count(&batch, "patient_sex", ""), 107);
    assert_eq!(count(&batch, "patient_municipality", ""), 107); // 999999
    assert_eq!(count(&batch, "main_diagnosis_icd10", ""), 300 - 37);
    assert_eq!(count(&batch, "record_id", ""), 300); // o SIA não identifica o registro

    let error = source
        .resolve_locator(&query(2022, Some("AC"), &[]))
        .unwrap_err();
    assert!(error.to_string().contains("mês"), "{error}");
}

/// Entrega o conteúdo como está, para testar com trechos já em `.dbf`.
struct AlreadyDecompressed;

impl DecompressorPort for AlreadyDecompressed {
    fn decompress(&self, input: &[u8]) -> Result<Vec<u8>, PortError> {
        Ok(input.to_vec())
    }
}

#[tokio::test]
async fn test_siasus_reads_every_part_of_a_split_month() {
    let source = SiasusDataSource::new();
    let params = DataQueryParams {
        month: Some(1),
        ..query(2022, Some("SP"), &[])
    };
    let whole = source.resolve_locator(&params).unwrap();
    let transport = Arc::new(MockTransport::new());
    let context = SourceExecutionContext {
        transport: transport.clone(),
        decompressor: Arc::new(AlreadyDecompressed),
    };
    assert!(source.fetch_and_decode(&params, &context).await.is_err());
    for part in ["a", "b"] {
        transport.register_response(
            &whole.replace(".dbc", &format!("{part}.dbc")),
            excerpt!("sia_ac_2022_01.dbf").to_vec(),
        );
    }
    let batches = source.fetch_and_decode(&params, &context).await.unwrap();
    assert_eq!(batches[0].num_rows(), 600);
}

#[test]
fn test_changed_layout_is_an_error() {
    let other_table = dbc(excerpt!("LTAC2201.dbc"));
    assert!(SimDataSource::new().harmonize_batch(&other_table).is_err());
    assert!(
        SinascDataSource::new()
            .harmonize_batch(&other_table)
            .is_err()
    );
    assert!(SihDataSource::new().harmonize_batch(&other_table).is_err());
    assert!(
        SiasusDataSource::new()
            .harmonize_batch(&other_table)
            .is_err()
    );
    assert!(
        SinanDataSource::new()
            .harmonize_batch(&other_table)
            .is_err()
    );
    assert!(
        CnesDataSource::new()
            .harmonize_batch(&other_table, None)
            .is_err()
    );
}

#[test]
fn test_source_datasus_cnes_real_file() {
    let source = CnesDataSource::new();
    let facilities = dbc(excerpt!("STAC2201.dbc"));
    let beds = dbc(excerpt!("LTAC2201.dbc"));
    let batch = source.harmonize_batch(&facilities, Some(&beds)).unwrap();
    assert_eq!(batch.num_rows(), 1150);
    assert_eq!(column_sum(&batch, "total_surgical_beds"), 349.0);
    assert_eq!(column_sum(&batch, "total_clinical_beds"), 600.0);
    // Contados no arquivo original por um leitor à parte, em Python
    assert_eq!(column_sum(&batch, "total_inpatient_beds"), 1544.0);
    assert_eq!(column_sum(&batch, "total_inpatient_beds_sus"), 1380.0);
    assert_eq!(column_sum(&batch, "total_icu_beds_sus"), 109.0);
    assert_eq!(column_sum(&batch, "total_icu_beds_non_sus"), 61.0);
    assert_eq!(count(&batch, "has_emergency_care", "true"), 68);
    assert_eq!(count(&batch, "competence_year_month", "202201"), 1150);

    let without_beds = source.harmonize_batch(&facilities, None).unwrap();
    for column in ["total_icu_beds_sus", "total_inpatient_beds"] {
        assert_eq!(count(&without_beds, column, ""), 1150);
    }

    // Hospital que só está na tabela de leitos: nenhum leito pode sumir do total
    let partial = source
        .harmonize_batch(&facilities.slice(0, 500), Some(&beds))
        .unwrap();
    assert!(partial.num_rows() > 500);
    assert_eq!(column_sum(&partial, "total_inpatient_beds"), 1544.0);
    assert_eq!(column_sum(&partial, "total_icu_beds_non_sus"), 61.0);
    assert_eq!(count(&partial, "jurisdiction_code", ""), 0);
    let ids = partial["cnes_id"].as_any().downcast_ref::<StringArray>();
    let ids: std::collections::HashSet<_> = ids.unwrap().iter().collect();
    assert_eq!(ids.len(), partial.num_rows());

    let error = source
        .resolve_locator(&query(2022, Some("AC"), &[]))
        .unwrap_err();
    assert!(error.to_string().contains("mês"), "{error}");
}

#[tokio::test]
async fn test_sim_end_to_end_ingestion_with_fixture() {
    let compressed_bytes = excerpt!("doac2022.dbc").to_vec();

    let sim_source = SimDataSource::new();
    let params = DataQueryParams {
        scope: GeographicScope::National {
            iso_3166_alpha3: "BRA".to_string(),
        },
        jurisdiction_code: Some("AC".to_string()),
        year: 2022,
        month: None,
        extra_filters: HashMap::new(),
        as_of_snapshot: None,
    };

    let locator = sim_source.resolve_locator(&params).unwrap();
    assert!(locator.contains("DOAC2022.dbc"));

    // Monta contexto com MockTransport simulando o FTP do DATASUS
    let mock_transport = Arc::new(MockTransport::new());
    mock_transport.register_response(&locator, compressed_bytes);

    let context = SourceExecutionContext {
        transport: mock_transport,
        decompressor: Arc::new(DbcDecompressor::new().unwrap()),
    };

    let batches = sim_source
        .fetch_and_decode(&params, &context)
        .await
        .unwrap();
    assert_eq!(batches.len(), 1);

    let canonical_batch = &batches[0];
    assert_eq!(canonical_batch.num_rows(), 4159);
    assert_eq!(
        canonical_batch.schema(),
        CanonicalSchemas::canonical_mortality_schema()
    );

    // Valida colunas canônicas
    let country_col = canonical_batch.column(1);
    assert_eq!(country_col.len(), 4159);

    let juris_col = canonical_batch.column(2);
    assert_eq!(juris_col.len(), 4159);
}

#[test]
fn test_sinasc_and_sih_metadata_and_locators() {
    let sinasc = SinascDataSource::new();
    assert_eq!(sinasc.metadata().id, "datasus.sinasc");
    assert_eq!(
        sinasc.target_schema(),
        CanonicalSchemas::canonical_birth_schema()
    );

    let sinasc_params = DataQueryParams {
        scope: GeographicScope::National {
            iso_3166_alpha3: "BRA".to_string(),
        },
        jurisdiction_code: Some("SP".to_string()),
        year: 2023,
        month: None,
        extra_filters: HashMap::new(),
        as_of_snapshot: None,
    };
    let sinasc_loc = sinasc.resolve_locator(&sinasc_params).unwrap();
    assert!(sinasc_loc.contains("DNSP2023.dbc"));

    let sih = SihDataSource::new();
    assert_eq!(sih.metadata().id, "datasus.sih");
    assert_eq!(
        sih.target_schema(),
        CanonicalSchemas::canonical_hospital_morbidity_schema()
    );

    let sih_params = DataQueryParams {
        scope: GeographicScope::National {
            iso_3166_alpha3: "BRA".to_string(),
        },
        jurisdiction_code: Some("MG".to_string()),
        year: 2023,
        month: Some(7),
        extra_filters: HashMap::new(),
        as_of_snapshot: None,
    };
    let sih_loc = sih.resolve_locator(&sih_params).unwrap();
    assert!(sih_loc.contains("RDMG2307.dbc"));
}
