// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Consultas, rede simulada e leitura de resultados, em comum para todas as fontes.

use std::io::{Cursor, Write};

use arrow::util::display::array_value_to_string;
use brhealth_core::decoders::dbf::DbfDecoder;
use brhealth_core::domain::source_spi::{GeographicScope, SourceMaturity};

pub use std::collections::HashMap;
pub use std::sync::Arc;

pub use arrow::record_batch::RecordBatch;
pub use brhealth_core::decoders::dbc::DbcDecompressor;
pub use brhealth_core::domain::ports::outbound::{DecompressorPort, PortError};
pub use brhealth_core::domain::source_spi::{
    DataQueryParams, HealthDataSourceSPI, SourceExecutionContext,
};
pub use brhealth_core::infrastructure::transport::MockTransport;
pub use brhealth_core::sources::*;

pub fn create_test_context() -> (SourceExecutionContext, Arc<MockTransport>) {
    let transport = Arc::new(MockTransport::new());
    let decompressor = Arc::new(DbcDecompressor::new().expect("Decompressor"));

    let ctx = SourceExecutionContext {
        transport: transport.clone(),
        decompressor,
    };
    (ctx, transport)
}

pub fn create_sample_brazil_params() -> DataQueryParams {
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

pub fn create_sample_global_params() -> DataQueryParams {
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

pub fn assert_metadata_and_locator(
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

macro_rules! excerpt {
    ($name:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/fontes/",
            $name
        ))
        .as_slice()
    };
}

pub const MUNICIPALITIES_URI: &str =
    "https://servicodados.ibge.gov.br/api/v1/localidades/municipios?view=nivelado";

pub fn query(year: u16, uf: Option<&str>, filters: &[(&str, &str)]) -> DataQueryParams {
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

pub fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// Lê a fonte com respostas registradas: `payload` no endereço principal e `others` nos demais.
pub async fn fetch(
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
pub fn row(batch: &RecordBatch, row: usize, columns: &str) -> String {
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
pub async fn assert_rejects_garbage(source: &dyn HealthDataSourceSPI, params: &DataQueryParams) {
    for garbage in [
        &b""[..],
        &[0u8; 64],
        b"<html><body>Manutencao</body></html>",
    ] {
        let result = fetch(source, params, garbage.to_vec(), &[]).await;
        assert!(result.is_err(), "{}", source.metadata().id);
    }
}

/// Total, contagem de verdadeiros e de nulos de uma coluna.
pub fn column_sum(batch: &RecordBatch, name: &str) -> f64 {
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

pub fn count(batch: &RecordBatch, name: &str, value: &str) -> usize {
    let column = batch.column_by_name(name).expect(name);
    (0..batch.num_rows())
        .filter(|i| array_value_to_string(column, *i).unwrap() == value)
        .count()
}

pub fn dbf(bytes: &[u8]) -> RecordBatch {
    DbfDecoder::new().decode_to_record_batch(bytes).unwrap()
}

/// Lê um `.dbc` inteiro.
pub fn dbc(bytes: &[u8]) -> RecordBatch {
    let mut table = Vec::new();
    DbcDecompressor::new()
        .unwrap()
        .decompress_chunks(bytes, &mut |chunk| {
            table.extend_from_slice(chunk);
            Ok(())
        })
        .unwrap();
    dbf(&table)
}

pub(crate) use excerpt;
