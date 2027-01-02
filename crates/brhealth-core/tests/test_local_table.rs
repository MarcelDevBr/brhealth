// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

use std::path::{Path, PathBuf};

use arrow::array::{Array, AsArray};
use arrow::datatypes::{DataType, Int64Type};
use brhealth_core::decoders::DbcDecompressor;
use brhealth_core::decoders::dbf::header::DbfEncoding;
use brhealth_core::domain::ports::outbound::PortError;
use brhealth_core::infrastructure::storage::local_table::read_local_table;
use proptest::prelude::*;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/fontes")
        .join(name)
}

fn temp_file(dir: &tempfile::TempDir, name: &str, bytes: &[u8]) -> PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

/// Tabela com uma coluna de texto de 8 bytes, uma numérica de 4 e uma data.
fn small_dbf(language: u8, records: &[&[u8; 21]]) -> Vec<u8> {
    let mut dbf = vec![0u8; 32];
    dbf[0] = 0x03;
    dbf[4..8].copy_from_slice(&u32::try_from(records.len()).unwrap().to_le_bytes());
    dbf[8..10].copy_from_slice(&129u16.to_le_bytes());
    dbf[10..12].copy_from_slice(&21u16.to_le_bytes());
    dbf[29] = language;
    for (name, kind, length) in [("NOME", b'C', 8), ("IDADE", b'N', 4), ("DATA", b'D', 8)] {
        let mut field = [0u8; 32];
        field[..name.len()].copy_from_slice(name.as_bytes());
        field[11] = kind;
        field[16] = length;
        dbf.extend_from_slice(&field);
    }
    dbf.push(0x0D);
    for record in records {
        dbf.extend_from_slice(*record);
    }
    dbf.push(0x1A);
    dbf
}

#[test]
fn test_reads_every_original_column_of_real_files() {
    for (name, rows, columns) in [("doac2022.dbc", 4159, 0), ("RDAC2201.dbc", 3977, 113)] {
        let table = read_local_table(&fixture(name), None, None).unwrap();
        assert_eq!(table.batch.num_rows(), rows, "{name}");
        if columns > 0 {
            assert_eq!(table.batch.num_columns(), columns, "{name}");
        }
        assert!(table.warnings.is_empty(), "{name}: {:?}", table.warnings);
        assert_eq!(table.manifest.sources[0].uri, format!("file:{name}"));
    }
}

#[test]
fn test_dbc_and_its_dbf_give_the_same_table_whatever_the_extension() {
    let dir = tempfile::tempdir().unwrap();
    let dbc = std::fs::read(fixture("RDAC2201.dbc")).unwrap();
    let dbf = DbcDecompressor::new()
        .unwrap()
        .decompress_dbc(&dbc)
        .unwrap();
    let expected = read_local_table(&fixture("RDAC2201.dbc"), None, None).unwrap();
    for (name, bytes) in [
        ("a.DBF", &dbf),
        ("trocado.dbc", &dbf),
        ("trocado.dbf", &dbc),
    ] {
        let table = read_local_table(&temp_file(&dir, name, bytes), None, None).unwrap();
        assert_eq!(table.batch, expected.batch, "{name}");
    }
}

#[test]
fn test_selects_columns_and_names_the_missing_ones() {
    let path = fixture("doac2022.dbc");
    let table = read_local_table(&path, Some(&["SEXO", "CAUSABAS"]), None).unwrap();
    assert_eq!(table.batch.num_columns(), 2);
    let error = read_local_table(&path, Some(&["SEXO", "NADA"]), None).unwrap_err();
    assert!(matches!(error, PortError::ValidationError(_)));
    let text = error.to_string();
    assert!(
        text.contains("arquivo: NADA.") && text.contains("CAUSABAS"),
        "{text}"
    );
}

#[test]
fn test_truncated_files_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let dbc = std::fs::read(fixture("RDAC2201.dbc")).unwrap();
    let dbf = DbcDecompressor::new()
        .unwrap()
        .decompress_dbc(&dbc)
        .unwrap();
    for (name, bytes) in [("a.dbc", &dbc), ("a.dbf", &dbf)] {
        let path = temp_file(&dir, name, &bytes[..bytes.len() / 2]);
        assert!(read_local_table(&path, None, None).is_err(), "{name}");
    }
}

#[test]
fn test_other_files_are_refused_with_a_clear_message() {
    let dir = tempfile::tempdir().unwrap();
    let can = b"VERSION \"1.0\"\n\nNS_ :\n\nBS_:\n\nBU_: ECU\n\nBO_ 100 Motor: 8 ECU\n".repeat(200);
    for bytes in [&can[..], b"", b"SEXO;IDADE\n1;30\n", &[0u8; 500]] {
        let error = read_local_table(&temp_file(&dir, "x.dbc", bytes), None, None).unwrap_err();
        assert!(error.to_string().contains("do DATASUS"), "{error}");
    }
    let missing = read_local_table(&dir.path().join("nao_existe.dbc"), None, None).unwrap_err();
    assert!(missing.to_string().contains("nao_existe.dbc"), "{missing}");
}

#[test]
fn test_unreadable_values_are_null_and_reported() {
    let dir = tempfile::tempdir().unwrap();
    let dbf = small_dbf(
        0,
        &[
            b" Ana       3020220131",
            b" Bia     ****20221399",
            b" Caio        00000000",
            b"*Apagado   9920220101",
        ],
    );
    let table = read_local_table(&temp_file(&dir, "p.dbf", &dbf), None, None).unwrap();
    assert_eq!(table.batch.num_rows(), 3);
    assert_eq!(table.batch.column(1).data_type(), &DataType::Int64);
    let ages = table.batch.column(1).as_primitive::<Int64Type>();
    assert_eq!(ages.value(0), 30);
    assert_eq!(ages.null_count(), 2);
    assert_eq!(table.batch.column(2).null_count(), 2);
    // Em branco e data zerada são ausência, não erro
    assert_eq!(table.warnings.len(), 2, "{:?}", table.warnings);
    assert!(table.warnings[0].contains("IDADE: 1 "));
    assert!(table.warnings[1].contains("DATA: 1 "));
}

#[test]
fn test_encoding_can_be_overridden() {
    let dir = tempfile::tempdir().unwrap();
    // "JOSÉ" em CP850, num arquivo que não declara a codificação
    let path = temp_file(&dir, "p.dbf", &small_dbf(0, &[b" JOS\x90      3020220131"]));
    let name = |encoding| {
        let table = read_local_table(&path, None, encoding).unwrap();
        table
            .batch
            .column(0)
            .as_string::<i32>()
            .value(0)
            .to_string()
    };
    assert_ne!(name(None), "JOSÉ");
    assert_eq!(name(Some(DbfEncoding::from_name("CP850").unwrap())), "JOSÉ");
    assert!(DbfEncoding::from_name("utf-9").is_err());
}

proptest! {
    #[test]
    fn test_arbitrary_bytes_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..2000)) {
        let dir = tempfile::tempdir().unwrap();
        let _ = read_local_table(&temp_file(&dir, "x.dbc", &bytes), None, None);
    }

    #[test]
    fn test_damaged_start_never_panics(position in 0usize..4000, value in any::<u8>()) {
        let dir = tempfile::tempdir().unwrap();
        let mut bytes = std::fs::read(fixture("BOTUBR22.dbc")).unwrap();
        bytes[position] = value;
        let _ = read_local_table(&temp_file(&dir, "x.dbc", &bytes), None, None);
    }
}
