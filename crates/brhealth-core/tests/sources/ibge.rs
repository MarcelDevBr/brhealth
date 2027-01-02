// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Pesquisas do IBGE.

use arrow::array::UInt32Array;
use brhealth_core::domain::source_spi::SourceMaturity;

use crate::common::*;

// 2. IBGE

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
    let income = "https://apisidra.ibge.gov.br/values/t/10295/n6/in%20n3%2035/v/13431,13534/p/2022/c2/6794/c86/95251/c58/95253";
    // Valor sigiloso é nulo
    let hidden = br#"[{"V":"Valor"},{"V":"X","D1C":"1200013","D2C":"13431"}]"#;
    transport.register_response(income, hidden.to_vec());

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
    assert!(batch["mean_income_per_capita_brl"].is_null(0));

    let no_census = DataQueryParams {
        year: 2015,
        ..params.clone()
    };
    assert!(source.resolve_locator(&no_census).is_err());
    assert_rejects_garbage(&source, &params).await;
}

/// Respostas completas da API para o Acre.
#[tokio::test]
async fn test_source_ibge_censo_income() {
    let source = IbgeCensoDataSource::new();
    let params = query(2022, Some("AC"), &[]);
    let (ctx, transport) = create_test_context();
    let base = "https://apisidra.ibge.gov.br/values/t";
    let income =
        format!("{base}/10295/n6/in%20n3%2012/v/13431,13534/p/2022/c2/6794/c86/95251/c58/95253");
    for (uri, payload) in [
        (
            source.resolve_locator(&params).unwrap(),
            excerpt!("censo_populacao_ac_2022.json"),
        ),
        (
            format!("{base}/4712/n6/in%20n3%2012/v/381/p/2022"),
            excerpt!("censo_domicilios_ac_2022.json"),
        ),
        (income.clone(), excerpt!("censo_renda_ac_2022.json")),
    ] {
        transport.register_response(&uri, payload.to_vec());
    }
    let batch = source
        .fetch_and_decode(&params, &ctx)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(batch.num_rows(), 22);
    assert_eq!(column_sum(&batch, "total_population"), 830_018.0);
    assert_eq!(
        row(
            &batch,
            0,
            "municipality_code mean_income_per_capita_brl median_income_per_capita_brl"
        ),
        "1200013|880.5|650.0"
    );

    // Variável que não foi pedida é erro
    let other = br#"[{"V":"Valor"},{"V":"1","D1C":"1200013","D2C":"999"}]"#;
    transport.register_response(&income, other.to_vec());
    assert!(source.fetch_and_decode(&params, &ctx).await.is_err());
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
