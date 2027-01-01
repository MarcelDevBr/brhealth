// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Leitura das fontes declaradas em YAML: conteúdo inesperado é erro, nunca tabela vazia.

use std::sync::Arc;

use arrow::record_batch::RecordBatch;
use async_trait::async_trait;
use brhealth_core::decoders::dbc::DbcDecompressor;
use brhealth_core::domain::declarative::DeclarativeDataSource;
use brhealth_core::domain::ports::outbound::{PortError, TransportPort};
use brhealth_core::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceExecutionContext,
};

const SAMPLE_YAML: &str = r#"
source_id: "who_gho_mortality"
display_name: "WHO Global Health Observatory Mortality"
maintaining_agency: "World Health Organization"
scope: "Supranational"
scope_entity: "WHO_GLOBAL"
category: "GlobalBurdenIndicators"
locator_template: "https://ghoapi.azureedge.net/api/WHOSIS_{indicator}?year={year}"
schema_columns:
  - name: "country_code"
    data_type: "string"
    nullable: false
  - name: "year"
    data_type: "uint16"
  - name: "life_expectancy"
    data_type: "float32"
"#;

struct FixedTransport(Vec<u8>);

#[async_trait]
impl TransportPort for FixedTransport {
    async fn fetch_bytes(&self, _uri: &str) -> Result<Vec<u8>, PortError> {
        Ok(self.0.clone())
    }
}

async fn fetch(bytes: Vec<u8>) -> Result<Vec<RecordBatch>, PortError> {
    let source = DeclarativeDataSource::from_yaml_str(SAMPLE_YAML)?;
    let context = SourceExecutionContext {
        transport: Arc::new(FixedTransport(bytes)),
        decompressor: Arc::new(DbcDecompressor::default()),
    };
    let params = DataQueryParams {
        scope: GeographicScope::GlobalGrid,
        jurisdiction_code: None,
        year: 2023,
        month: None,
        extra_filters: std::collections::HashMap::from([(
            "indicator".to_string(),
            "000001".to_string(),
        )]),
        as_of_snapshot: None,
    };
    source.fetch_and_decode(&params, &context).await
}

fn ipc(batch: &RecordBatch) -> Vec<u8> {
    let mut writer =
        arrow::ipc::writer::StreamWriter::try_new(Vec::new(), &batch.schema()).unwrap();
    writer.write(batch).unwrap();
    writer.into_inner().unwrap()
}

#[tokio::test]
async fn conteudo_que_nao_e_arrow_vira_erro() {
    for bytes in [Vec::new(), b"<html>manutencao</html>".to_vec()] {
        assert!(fetch(bytes).await.is_err());
    }
}

#[tokio::test]
async fn le_as_colunas_declaradas_e_recusa_coluna_ausente() {
    use arrow::array::{ArrayRef, Float32Array, StringArray, UInt16Array};
    let country: ArrayRef = Arc::new(StringArray::from(vec!["BRA"]));
    let year: ArrayRef = Arc::new(UInt16Array::from(vec![2023]));
    let value: ArrayRef = Arc::new(Float32Array::from(vec![76.4]));
    let complete = RecordBatch::try_from_iter([
        ("extra", country.clone()),
        ("life_expectancy", value),
        ("year", year.clone()),
        ("country_code", country.clone()),
    ])
    .unwrap();
    let batches = fetch(ipc(&complete)).await.unwrap();
    assert_eq!((batches[0].num_rows(), batches[0].num_columns()), (1, 3));

    let partial = RecordBatch::try_from_iter([("country_code", country), ("year", year)]).unwrap();
    assert!(fetch(ipc(&partial)).await.is_err());
}
