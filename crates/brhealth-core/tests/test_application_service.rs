// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use tempfile::tempdir;

use brhealth_core::SourceRegistry;
use brhealth_core::application::{BRHealthApplicationService, PipelineExecutionOptions};
use brhealth_core::decoders::dbc::DbcDecompressor;
use brhealth_core::domain::ports::outbound::{PortError, TransportPort};
use brhealth_core::domain::source_spi::{DataQueryParams, GeographicScope, SourceExecutionContext};
use brhealth_core::infrastructure::state::disk::DiskSyncState;
use brhealth_core::sources::datasus::SimDataSource;

struct FixtureTransport {
    data: Vec<u8>,
}

#[async_trait::async_trait]
impl TransportPort for FixtureTransport {
    async fn fetch_bytes(&self, _uri: &str) -> Result<Vec<u8>, PortError> {
        Ok(self.data.clone())
    }
}

#[tokio::test]
async fn test_application_service_full_pipeline_with_sim() {
    let mut fixture_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    fixture_path.push("tests/fixtures/doac2022.dbc");

    if !fixture_path.exists() {
        return;
    }

    let compressed_bytes = fs::read(&fixture_path).expect("Falha ao ler fixture");
    let expected_sha256 = brhealth_core::domain::provenance::compute_sha256(&compressed_bytes);
    let expected_size = compressed_bytes.len() as u64;

    let tmp = tempdir().unwrap();
    let state_file = tmp.path().join("state.db");
    let sync_state = Arc::new(DiskSyncState::open(&state_file).unwrap());

    let mut registry = SourceRegistry::new();
    registry.register(SimDataSource::new());

    let context = Arc::new(SourceExecutionContext {
        transport: Arc::new(FixtureTransport {
            data: compressed_bytes,
        }),
        decompressor: Arc::new(DbcDecompressor::new().unwrap()),
    });

    let app_service = BRHealthApplicationService::new(Arc::new(registry), context, sync_state);

    let params = DataQueryParams {
        scope: GeographicScope::National {
            iso_3166_alpha3: "BRA".into(),
        },
        jurisdiction_code: Some("AC".into()),
        year: 2022,
        month: None,
        extra_filters: HashMap::new(),
        as_of_snapshot: None,
    };

    let cache_dir = tmp.path().join("hive_cache");
    let options = PipelineExecutionOptions {
        harmonize_ibge: true,
        assign_h3_resolution: None,
        h3_coord_columns: None,
        enrich_csap: false,
        reference_population: Some(830_000),
        persist_to_cache: true,
        max_cache_days: None,
        cache_base_path: Some(cache_dir.clone()),
        custom_steps: Vec::new(),
    };

    let result = app_service
        .execute_full_pipeline("datasus.sim", &params, &options)
        .await
        .unwrap();

    assert!(!result.manifest.sources.is_empty());
    assert!(
        !result.manifest.pipeline_steps.is_empty(),
        "FairManifest deve registrar os passos executados no pipeline"
    );
    assert!(
        result
            .manifest
            .pipeline_steps
            .iter()
            .any(|s| s.operator == "ingestion")
    );
    assert!(
        result
            .manifest
            .pipeline_steps
            .iter()
            .any(|s| s.operator == "ibge_harmonization")
    );

    // O hash do manifesto é o do arquivo como foi baixado
    let source_prov = &result.manifest.sources[0];
    assert_eq!(source_prov.sha256_raw_payload, Some(expected_sha256));
    assert_eq!(source_prov.size_bytes, expected_size);

    assert_eq!(result.batches.len(), 1);
    assert!(result.batches[0].num_rows() > 0);
    assert!(result.persisted_snapshot_id.is_some());
    assert!(cache_dir.exists());
}

#[tokio::test]
async fn test_application_service_with_custom_pipeline_step() {
    use arrow::array::StringArray;
    use arrow::datatypes::{DataType, Field, Schema};
    use arrow::record_batch::RecordBatch;
    use brhealth_core::domain::transforms::CustomTransformationStep;
    use std::sync::Arc;

    let mut fixture_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    fixture_path.push("tests/fixtures/doac2022.dbc");

    if !fixture_path.exists() {
        return;
    }

    let compressed_bytes = fs::read(&fixture_path).expect("Falha ao ler fixture");

    let tmp = tempdir().unwrap();
    let state_file = tmp.path().join("state_custom.db");
    let sync_state = Arc::new(DiskSyncState::open(&state_file).unwrap());

    let mut registry = SourceRegistry::new();
    registry.register(SimDataSource::new());

    let context = Arc::new(SourceExecutionContext {
        transport: Arc::new(FixtureTransport {
            data: compressed_bytes,
        }),
        decompressor: Arc::new(DbcDecompressor::new().unwrap()),
    });

    let app_service = BRHealthApplicationService::new(Arc::new(registry), context, sync_state);

    let params = DataQueryParams {
        scope: GeographicScope::National {
            iso_3166_alpha3: "BRA".into(),
        },
        jurisdiction_code: Some("AC".into()),
        year: 2022,
        month: None,
        extra_filters: HashMap::new(),
        as_of_snapshot: None,
    };

    // Adiciona um passo customizado no pipeline analítico via Chain of Responsibility
    let custom_step = CustomTransformationStep::new("AddAuditMarker", |batch| {
        let num_rows = batch.num_rows();
        let mut fields = batch.schema().fields().to_vec();
        fields.push(Arc::new(Field::new("audit_marker", DataType::Utf8, false)));
        let mut cols = batch.columns().to_vec();
        cols.push(Arc::new(StringArray::from_iter_values(
            std::iter::repeat_n("VERIFIED_OK", num_rows),
        )));
        RecordBatch::try_new(Arc::new(Schema::new(fields)), cols)
            .map_err(|e| brhealth_core::PortError::TransformationError(e.to_string()))
    });

    let options = PipelineExecutionOptions::default().with_step(custom_step);

    let result = app_service
        .execute_full_pipeline("datasus.sim", &params, &options)
        .await
        .unwrap();

    assert_eq!(result.batches.len(), 1);
    let out_batch = &result.batches[0];
    assert!(out_batch.column_by_name("audit_marker").is_some());
    let marker_col = out_batch
        .column_by_name("audit_marker")
        .unwrap()
        .as_any()
        .downcast_ref::<StringArray>()
        .unwrap();
    assert_eq!(marker_col.value(0), "VERIFIED_OK");
    assert!(
        result
            .manifest
            .pipeline_steps
            .iter()
            .any(|s| s.operator == "AddAuditMarker")
    );
}

/// Transporte que pode sair do ar no meio do teste e conta os downloads.
struct FlakyTransport {
    online: AtomicBool,
    downloads: AtomicUsize,
}

#[async_trait::async_trait]
impl TransportPort for FlakyTransport {
    async fn fetch_bytes(&self, _uri: &str) -> Result<Vec<u8>, PortError> {
        if !self.online.load(Ordering::SeqCst) {
            return Err(PortError::TransportError("servidor fora do ar".into()));
        }
        self.downloads.fetch_add(1, Ordering::SeqCst);
        Ok(include_bytes!("fixtures/RDAC2201.dbc").to_vec())
    }
}

#[tokio::test]
async fn test_cache_expiry_stale_fallback_and_provenance() {
    use brhealth_core::DataFreshness;
    use brhealth_core::domain::provenance::compute_sha256;
    use brhealth_core::infrastructure::state::MemorySyncState;
    use brhealth_core::sources::SihDataSource;

    let tmp = tempdir().unwrap();
    let transport = Arc::new(FlakyTransport {
        online: AtomicBool::new(false),
        downloads: AtomicUsize::new(0),
    });
    let mut registry = SourceRegistry::new();
    registry.register(SihDataSource::new());
    let state = Arc::new(MemorySyncState::new());
    let context = Arc::new(SourceExecutionContext {
        transport: transport.clone(),
        decompressor: Arc::new(DbcDecompressor::new().unwrap()),
    });
    let service = BRHealthApplicationService::new(Arc::new(registry), context, state);
    let params = |month, as_of_snapshot| DataQueryParams {
        scope: GeographicScope::National {
            iso_3166_alpha3: "BRA".into(),
        },
        jurisdiction_code: Some("AC".into()),
        year: 2022,
        month,
        extra_filters: HashMap::new(),
        as_of_snapshot,
    };
    let fetch = async |month, as_of, max_cache_days| {
        let options = PipelineExecutionOptions {
            persist_to_cache: true,
            max_cache_days,
            cache_base_path: Some(tmp.path().join("cache")),
            ..Default::default()
        };
        service
            .execute_full_pipeline("datasus.sih", &params(month, as_of), &options)
            .await
    };
    let downloads = || transport.downloads.load(Ordering::SeqCst);

    // Sem rede e sem cópia local: erro
    assert!(fetch(Some(1), None, None).await.is_err());

    transport.online.store(true, Ordering::SeqCst);
    let before = chrono::Utc::now();
    let first = fetch(Some(1), None, None).await.unwrap();
    assert_eq!(downloads(), 1);
    let file = &first.manifest.sources[0];
    assert_eq!(
        file.sha256_raw_payload,
        Some(compute_sha256(include_bytes!("fixtures/RDAC2201.dbc")))
    );

    // Dentro da validade, vem do cache e cita o download original
    let cached = fetch(Some(1), None, None).await.unwrap();
    assert_eq!(downloads(), 1);
    assert_eq!(cached.manifest.sources, first.manifest.sources);
    assert_eq!(cached.data_freshness, DataFreshness::Fresh);

    // Vencido, baixa de novo
    fetch(Some(1), None, Some(0)).await.unwrap();
    assert_eq!(downloads(), 2);

    // Vencido e sem rede, devolve a cópia e avisa
    transport.online.store(false, Ordering::SeqCst);
    let stale = fetch(Some(1), None, Some(0)).await.unwrap();
    assert!(matches!(
        stale.data_freshness,
        DataFreshness::Stale { cached_at, .. } if cached_at > before
    ));

    // Uma data passada sem cópia local é erro, mesmo com rede: o dado de hoje não é o daquela data
    transport.online.store(true, Ordering::SeqCst);
    assert!(fetch(Some(1), Some(before), None).await.is_err());
    assert!(fetch(Some(1), Some(chrono::Utc::now()), None).await.is_ok());
    assert_eq!(downloads(), 2);

    // Cópia alterada no disco: não é usada, e o dado é baixado de novo
    let store = brhealth_core::infrastructure::storage::hive_parquet::HiveParquetStore::new(
        cache_root(&tmp.path().join("cache")),
    )
    .unwrap();
    let (_, path) = store.latest_files("datasus.sih").unwrap().remove(0);
    let mut bytes = std::fs::read(&path).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    std::fs::write(&path, bytes).unwrap();
    let again = fetch(Some(1), None, None).await.unwrap();
    assert_eq!(downloads(), 3);
    assert_eq!(again.batches[0].num_rows(), 3977);

    // O ano inteiro cita os 12 arquivos
    let year = fetch(None, None, None).await.unwrap();
    assert_eq!(year.manifest.sources.len(), 12);
    assert!(year.manifest.sources[11].uri.ends_with("RDAC2212.dbc"));
}

/// Subpasta do formato atual, a única criada num cache novo.
fn cache_root(base: &std::path::Path) -> std::path::PathBuf {
    let mut dirs = std::fs::read_dir(base).unwrap();
    dirs.next().unwrap().unwrap().path()
}

/// A CSAP acompanha a consulta atual, e não as opções de quem gravou o cache.
#[tokio::test]
async fn test_sih_csap_is_independent_of_cached_options() {
    use arrow::array::{AsArray, RecordBatch};
    use brhealth_core::domain::analytics::csap::is_csap;
    use brhealth_core::sources::SihDataSource;

    let tmp = tempdir().unwrap();
    let mut registry = SourceRegistry::new();
    registry.register(SihDataSource::new());
    let sync_state = Arc::new(DiskSyncState::open(tmp.path().join("state.db")).unwrap());
    let context = Arc::new(SourceExecutionContext {
        transport: Arc::new(FixtureTransport {
            data: include_bytes!("fixtures/RDAC2201.dbc").to_vec(),
        }),
        decompressor: Arc::new(DbcDecompressor::new().unwrap()),
    });
    let service = BRHealthApplicationService::new(Arc::new(registry), context, sync_state);
    let params = DataQueryParams {
        scope: GeographicScope::National {
            iso_3166_alpha3: "BRA".into(),
        },
        jurisdiction_code: Some("AC".into()),
        year: 2022,
        month: Some(1),
        extra_filters: Default::default(),
        as_of_snapshot: None,
    };
    let fetch = async |enrich_csap: bool| -> RecordBatch {
        let options = PipelineExecutionOptions {
            enrich_csap,
            persist_to_cache: true,
            cache_base_path: Some(tmp.path().join("cache")),
            ..Default::default()
        };
        let mut result = service
            .execute_full_pipeline("datasus.sih", &params, &options)
            .await
            .unwrap();
        result.batches.remove(0)
    };

    let enriched = fetch(true).await;
    let plain = fetch(false).await;
    assert!(enriched.column_by_name("csap_group_id").is_some());
    assert!(plain.column_by_name("csap_group_id").is_none());
    for batch in [&enriched, &plain] {
        let flags = batch.column_by_name("is_csap").unwrap().as_boolean();
        let diagnoses = batch.column_by_name("main_diagnosis_icd10").unwrap();
        let diagnoses = diagnoses.as_string::<i32>();
        assert_eq!(flags.len(), 3977);
        assert!((0..flags.len()).all(|i| flags.value(i) == is_csap(diagnoses.value(i))));
        // Conferido com o anexo da Portaria, linha a linha
        assert_eq!(flags.true_count(), 574);
    }
}
