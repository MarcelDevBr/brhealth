// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Trechos reais dos arquivos publicados por cada órgão, lidos do download ao resultado.
//!
//! Os valores esperados foram conferidos à mão no arquivo de origem.

use std::collections::HashMap;
use std::io::{Cursor, Write};
use std::sync::Arc;

use arrow::record_batch::RecordBatch;
use arrow::util::display::array_value_to_string;
use brhealth_core::decoders::dbc::DbcDecompressor;
use brhealth_core::decoders::dbf::DbfDecoder;
use brhealth_core::domain::ports::outbound::{DecompressorPort, PortError};
use brhealth_core::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceExecutionContext,
};
use brhealth_core::infrastructure::transport::MockTransport;
use brhealth_core::sources::*;

macro_rules! excerpt {
    ($name:literal) => {
        include_bytes!(concat!("fixtures/fontes/", $name)).as_slice()
    };
}

const MUNICIPALITIES_URI: &str =
    "https://servicodados.ibge.gov.br/api/v1/localidades/municipios?view=nivelado";

fn query(year: u16, uf: Option<&str>, filters: &[(&str, &str)]) -> DataQueryParams {
    DataQueryParams {
        scope: GeographicScope::National {
            iso_3166_alpha3: "BRA".into(),
        },
        jurisdiction_code: uf.map(Into::into),
        year,
        month: None,
        extra_filters: filters
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect::<HashMap<_, _>>(),
        as_of_snapshot: None,
    }
}

fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// Lê a fonte com respostas registradas: `payload` no endereço principal e `others` nos demais.
async fn fetch(
    source: &dyn HealthDataSourceSPI,
    params: &DataQueryParams,
    payload: Vec<u8>,
    others: &[(&str, &[u8])],
) -> Result<RecordBatch, PortError> {
    let transport = Arc::new(MockTransport::new());
    transport.register_response(&source.resolve_locator(params)?, payload);
    for (uri, content) in others {
        transport.register_response(uri, content.to_vec());
    }
    let context = SourceExecutionContext {
        transport,
        decompressor: Arc::new(DbcDecompressor::new()?),
    };
    let mut batches = source.fetch_and_decode(params, &context).await?;
    assert_eq!(
        batches.len(),
        1,
        "o cache guarda uma só tabela por consulta"
    );
    Ok(batches.remove(0))
}

/// Uma linha como texto, só com as colunas pedidas. Nulo aparece vazio.
fn row(batch: &RecordBatch, row: usize, columns: &str) -> String {
    let cells: Vec<String> = columns
        .split(' ')
        .map(|name| {
            let column = batch.column_by_name(name).expect(name);
            array_value_to_string(column, row).unwrap()
        })
        .collect();
    cells.join("|")
}

/// Conteúdo que não é o arquivo esperado tem de virar erro, nunca tabela vazia.
async fn assert_rejects_garbage(source: &dyn HealthDataSourceSPI, params: &DataQueryParams) {
    for garbage in [
        &b""[..],
        &[0u8; 64],
        b"<html><body>Manutencao</body></html>",
    ] {
        let result = fetch(source, params, garbage.to_vec(), &[]).await;
        assert!(result.is_err(), "{}", source.metadata().id);
    }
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

#[tokio::test]
async fn test_source_mds_cadunico() {
    let source = CadUnicoDataSource::new();
    let params = query(2023, None, &[]);
    let file = excerpt!("cadunico_202212.csv").to_vec();
    let batch = fetch(&source, &params, file, &[]).await.unwrap();
    assert_eq!(batch.num_rows(), 3);
    assert_eq!(
        row(
            &batch,
            0,
            "reference_period registered_families registered_people families_in_poverty low_income_families"
        ),
        "202301|7269|16661|5865|6117"
    );
    assert_rejects_garbage(&source, &params).await;
}

#[tokio::test]
async fn test_source_ibge_pense() {
    let source = IbgePenseDataSource::new();
    let columns = "student_id school_id age_years age_group sex tobacco_use_past_30d alcohol_use_past_30d physical_activity_minutes_weekly soda_consumption_daily sample_weight";
    for (year, name, file, expected) in [
        (
            2015,
            "PENSE_AMOSTRA1_ALUNO.CSV",
            excerpt!("pense_2015.csv"),
            "110020521-1-1787-1|110020521-1|14||F|false|false|30|false|3.738463",
        ),
        (
            2019,
            "Dados/CSV/PENSE2019_MICRODADOS.csv",
            excerpt!("pense_2019.csv"),
            "1101-4-1-21|1101-4||Menos de 13 anos|F|false|false|0|false|4.3614313766",
        ),
    ] {
        let params = query(year, None, &[]);
        let batch = fetch(&source, &params, zipped(&[(name, file)]), &[])
            .await
            .unwrap();
        assert_eq!(batch.num_rows(), 3);
        assert_eq!(row(&batch, 0, columns), expected);
        assert_rejects_garbage(&source, &params).await;
    }
    assert!(source.resolve_locator(&query(2016, None, &[])).is_err());
}

/// Três domicílios de Rondônia, de cinco pessoas: cada linha do arquivo é uma pessoa.
#[tokio::test]
async fn test_source_ibge_pnad() {
    let source = IbgePnadDataSource::new();
    let mut params = query(2023, None, &[]);
    params.month = Some(2);
    let folder = source.resolve_locator(&params).unwrap();
    let listing = br#"<a href="PNADC_012023_20250815.zip">PNADC_012023_20250815.zip</a>"#;
    let file = zipped(&[("PNADC_012023.txt", excerpt!("pnadc.txt"))]);
    let uri = format!("{folder}PNADC_012023_20250815.zip");
    let others = [(uri.as_str(), file.as_slice())];
    let batch = fetch(&source, &params, listing.to_vec(), &others)
        .await
        .unwrap();
    assert_eq!(batch.num_rows(), 3);
    let columns = "head_of_household_sex per_capita_labor_income";
    assert_eq!(row(&batch, 0, columns), "M|2500.0");
    assert_eq!(row(&batch, 1, columns), "F|3500.0");
    assert_eq!(row(&batch, 2, columns), "F|0.0");
    assert_rejects_garbage(&source, &params).await;
}

/// Uma família com remédio (150,00 por mês) e três despesas pagas em 4 de 12 meses.
#[tokio::test]
async fn test_source_ibge_pof() {
    let source = IbgePofDataSource::new();
    let params = query(2018, None, &[]);
    let file = zipped(&[
        ("MORADOR.txt", excerpt!("pof_morador.txt")),
        (
            "DESPESA_INDIVIDUAL.txt",
            excerpt!("pof_despesa_individual.txt"),
        ),
    ]);
    let batch = fetch(&source, &params, file, &[]).await.unwrap();
    assert_eq!(batch.num_rows(), 1);
    let total: f64 = row(&batch, 0, "health_expenditure_total").parse().unwrap();
    let expected = 150.0 + (204.89 + 118.72 + 493.73) * 4.0 / 12.0;
    assert!((total - expected).abs() < 1e-9);
    assert_eq!(
        row(
            &batch,
            0,
            "jurisdiction_code total_monthly_income medication_expenditure health_insurance_expenditure catastrophic_expenditure_flag sample_weight"
        ),
        "11|3855.34|150.0|0.0|true|690.88373818"
    );
    assert_rejects_garbage(&source, &params).await;
}

/// Planilha mínima com a aba e as colunas da MUNIC.
fn munic_workbook() -> Vec<u8> {
    let cells = |values: [&str; 5]| -> String {
        let cells = values.map(|text| format!("<c t=\"inlineStr\"><is><t>{text}</t></is></c>"));
        format!("<row>{}</row>", cells.concat())
    };
    let sheet = format!(
        "<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>{}{}{}</sheetData></worksheet>",
        cells(["CodMun", "MSAU10", "MSAU17", "MSAU20", "MSAU2911"]),
        cells(["1100015", "Sim", "Sim", "Não", "7"]),
        cells(["1200013", "Sim", "Recusa", "Sim", "-"]),
    );
    zipped(&[
        (
            "_rels/.rels",
            b"<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>",
        ),
        (
            "xl/workbook.xml",
            "<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"Saúde\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>".as_bytes(),
        ),
        (
            "xl/_rels/workbook.xml.rels",
            b"<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet1.xml\"/></Relationships>",
        ),
        ("xl/worksheets/sheet1.xml", sheet.as_bytes()),
    ])
}

/// A edição de 2018 vem dentro de outro ZIP; a de 2021, não.
#[tokio::test]
async fn test_source_ibge_munic() {
    let source = IbgeMunicDataSource::new();
    let columns = "jurisdiction_code has_municipal_health_plan has_municipal_health_fund has_health_council primary_care_teams_count";
    for (year, file) in [
        (2018, zipped(&[("Base.xlsx", &munic_workbook())])),
        (2021, munic_workbook()),
    ] {
        let params = query(year, None, &[]);
        let batch = fetch(&source, &params, file.clone(), &[]).await.unwrap();
        assert_eq!(batch.num_rows(), 2);
        assert_eq!(row(&batch, 0, columns), "1100015|false|true|true|7");
        assert_eq!(row(&batch, 1, columns), "1200013|true||true|");
        let acre = query(year, Some("AC"), &[]);
        assert_eq!(
            fetch(&source, &acre, file, &[]).await.unwrap().num_rows(),
            1
        );
        assert_rejects_garbage(&source, &params).await;
    }
    assert!(source.resolve_locator(&query(2020, None, &[])).is_err());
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

/// Total, contagem de verdadeiros e de nulos de uma coluna.
fn column_sum(batch: &RecordBatch, name: &str) -> f64 {
    let column = batch.column_by_name(name).expect(name);
    (0..batch.num_rows())
        .filter_map(|i| {
            array_value_to_string(column, i)
                .unwrap()
                .parse::<f64>()
                .ok()
        })
        .sum()
}

fn count(batch: &RecordBatch, name: &str, value: &str) -> usize {
    let column = batch.column_by_name(name).expect(name);
    (0..batch.num_rows())
        .filter(|i| array_value_to_string(column, *i).unwrap() == value)
        .count()
}

fn dbf(bytes: &[u8]) -> RecordBatch {
    DbfDecoder::new().decode_to_record_batch(bytes).unwrap()
}

// Os valores esperados do SIM, SINASC, SIH, SIA e CNES foram somados nos arquivos originais por
// um leitor independente, escrito em Python a partir da especificação do formato.

#[tokio::test]
async fn test_source_sim() {
    let source = SimDataSource::new();
    let params = query(2022, Some("12"), &[]);
    let payload = include_bytes!("fixtures/doac2022.dbc").to_vec();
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
        include_bytes!("fixtures/doac2022.dbc").to_vec(),
    );
    assert!(source.fetch_and_decode(&params, &context).await.is_ok());
    // Dado final corrompido é erro: o preliminar não pode substituí-lo
    transport.register_response(&source.resolve_locator(&params).unwrap(), vec![0; 64]);
    assert!(source.fetch_and_decode(&params, &context).await.is_err());

    let too_old = query(1995, Some("AC"), &[]);
    assert!(source.fetch_and_decode(&too_old, &context).await.is_err());
}

#[test]
fn test_source_sinasc() {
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
async fn test_source_sih() {
    let source = SihDataSource::new();
    let january = include_bytes!("fixtures/RDAC2201.dbc").as_slice();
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
async fn test_source_siasus() {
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
    let other_table = dbf(excerpt!("cnes_lt_ac_2022_01.dbf"));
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
fn test_source_cnes() {
    let source = CnesDataSource::new();
    let facilities = dbf(excerpt!("cnes_st_ac_2022_01.dbf"));
    let beds = dbf(excerpt!("cnes_lt_ac_2022_01.dbf"));
    let batch = source.harmonize_batch(&facilities, Some(&beds)).unwrap();
    assert_eq!(batch.num_rows(), 1150);
    assert_eq!(column_sum(&batch, "total_surgical_beds"), 349.0);
    assert_eq!(column_sum(&batch, "total_clinical_beds"), 600.0);
    assert_eq!(column_sum(&batch, "total_icu_beds_sus"), 109.0);
    assert_eq!(column_sum(&batch, "total_icu_beds_non_sus"), 61.0);
    assert_eq!(count(&batch, "has_emergency_care", "true"), 68);
    assert_eq!(count(&batch, "competence_year_month", "202201"), 1150);

    let without_beds = source.harmonize_batch(&facilities, None).unwrap();
    assert_eq!(count(&without_beds, "total_icu_beds_sus", ""), 1150);

    let error = source
        .resolve_locator(&query(2022, Some("AC"), &[]))
        .unwrap_err();
    assert!(error.to_string().contains("mês"), "{error}");
}
