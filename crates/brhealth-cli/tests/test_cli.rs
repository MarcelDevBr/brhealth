// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

use std::process::Command;

#[test]
fn test_cli_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_brhealth"))
        .arg("version")
        .output()
        .expect("Falha ao invocar binário da CLI");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("BRHealth v"));
    assert!(stdout.contains("Hexagonal Data-Oriented Design"));
}

#[test]
fn test_cli_sources() {
    let output = Command::new(env!("CARGO_BIN_EXE_brhealth"))
        .arg("sources")
        .output()
        .expect("Falha ao invocar binário da CLI");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("datasus.sim"));
    assert!(stdout.contains("ibge.censo"));
    assert!(stdout.contains("global.copernicus_era5"));
}

#[test]
fn test_cli_dv() {
    let output = Command::new(env!("CARGO_BIN_EXE_brhealth"))
        .args(["dv", "355030"])
        .output()
        .expect("Falha ao invocar binário da CLI");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Dígito Verificador (DV): 8"));
    assert!(stdout.contains("3550308"));
}

#[test]
fn test_cli_csap() {
    let output = Command::new(env!("CARGO_BIN_EXE_brhealth"))
        .args(["csap", "J45"])
        .output()
        .expect("Falha ao invocar binário da CLI");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Grupo 7: Asma"));
}

#[test]
fn test_cli_roi() {
    let output = Command::new(env!("CARGO_BIN_EXE_brhealth"))
        .args([
            "roi",
            "--avoidable-cost",
            "1000000",
            "--investment",
            "200000",
            "--attributable-fraction",
            "0.5",
        ])
        .output()
        .expect("Falha ao invocar binário da CLI");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("150.00%"));
    assert!(stdout.contains("ECONÔMICAMENTE SUPERAVITÁRIO"));
}

#[test]
fn test_cli_convert_writes_csv_and_parquet_and_refuses_other_formats() {
    let input = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../brhealth-core/tests/fixtures/fontes/RDAC2201.dbc"
    );
    let dir = tempfile::tempdir().unwrap();
    let convert = |name: &str| {
        Command::new(env!("CARGO_BIN_EXE_brhealth"))
            .args(["convert", input, "-c", "N_AIH,VAL_TOT", "-o"])
            .arg(dir.path().join(name))
            .output()
            .unwrap()
    };
    assert!(convert("a.csv").status.success());
    let csv = std::fs::read_to_string(dir.path().join("a.csv")).unwrap();
    assert_eq!(csv.lines().count(), 3978);
    assert!(csv.starts_with("N_AIH,VAL_TOT\n"), "{}", &csv[..40]);

    assert!(convert("a.parquet").status.success());
    let parquet = std::fs::read(dir.path().join("a.parquet")).unwrap();
    assert!(parquet.starts_with(b"PAR1") && parquet.ends_with(b"PAR1"));

    assert!(!convert("a.xlsx").status.success());
    assert!(!dir.path().join("a.xlsx").exists());
}
