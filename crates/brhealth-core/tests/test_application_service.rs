// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use tempfile::tempdir;

use brhealth_core::SourceRegistry;
use brhealth_core::decoders::dbc::DbcDecompressor;
use brhealth_core::domain::application::{BRHealthApplicationService, PipelineExecutionOptions};
use brhealth_core::domain::ports::outbound::{
    LocalCachePort, PortError, SyncStatePort, TransportPort,
};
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

struct MockCache;

impl LocalCachePort for MockCache {
    fn exists(&self, _key: &str) -> bool {
        false
    }
    fn read(&self, _key: &str) -> Result<Vec<u8>, PortError> {
        Err(PortError::CacheError("Miss".into()))
    }
    fn write(&self, _key: &str, _data: &[u8]) -> Result<(), PortError> {
        Ok(())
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
        cache: Arc::new(MockCache),
        state: sync_state.clone() as Arc<dyn SyncStatePort>,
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

    // Verificar que o SHA-256 do manifesto é um hash real do conteúdo e NÃO o hash da URL
    let source_prov = &result.manifest.sources[0];
    assert_eq!(source_prov.sha256_raw_payload.len(), 64);
    let url_only_hash =
        brhealth_core::domain::provenance::compute_sha256(source_prov.uri.as_bytes());
    assert_ne!(
        source_prov.sha256_raw_payload, url_only_hash,
        "SHA-256 no FairManifest não deve ser o hash da string da URL"
    );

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
        cache: Arc::new(MockCache),
        state: sync_state.clone() as Arc<dyn SyncStatePort>,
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

#[tokio::test]
async fn test_manifest_real_sha256_pipeline_steps_persist_flag_and_mirror_fallback() {
    use arrow::array::StringArray;
    use arrow::datatypes::{DataType, Field, Schema};
    use arrow::record_batch::RecordBatch;
    use brhealth_core::domain::provenance::compute_sha256;
    use brhealth_core::domain::source_spi::{HealthDataSourceSPI, SourceCategory, SourceMetadata};
    use std::sync::atomic::{AtomicUsize, Ordering};

    // Constrói um arquivo DBF mínimo válido em memória (sem depender de fixture em disco)
    fn build_minimal_dbf(value: &str) -> Vec<u8> {
        let field_len: u8 = 12;
        let header_size: u16 = 32 + 32 + 1;
        let record_size: u16 = 1 + u16::from(field_len);
        let mut buf = vec![0u8; usize::from(header_size)];
        buf[0] = 0x03;
        buf[4..8].copy_from_slice(&1u32.to_le_bytes());
        buf[8..10].copy_from_slice(&header_size.to_le_bytes());
        buf[10..12].copy_from_slice(&record_size.to_le_bytes());
        buf[32..36].copy_from_slice(b"CITY");
        buf[32 + 11] = b'C';
        buf[32 + 16] = field_len;
        buf[64] = 0x0D;
        buf.push(b' ');
        let mut row = vec![b' '; usize::from(field_len)];
        let bytes = value.as_bytes();
        let n = bytes.len().min(usize::from(field_len));
        row[..n].copy_from_slice(&bytes[..n]);
        buf.extend_from_slice(&row);
        buf
    }

    struct MirrorTestSource {
        primary_calls: Arc<AtomicUsize>,
    }

    #[async_trait::async_trait]
    impl HealthDataSourceSPI for MirrorTestSource {
        fn metadata(&self) -> SourceMetadata {
            SourceMetadata {
                id: "test.mirror_source",
                display_name: "Mirror Test Source",
                maintaining_agency: "Test",
                scope: GeographicScope::National {
                    iso_3166_alpha3: "BRA".into(),
                },
                category: SourceCategory::VitalStatistics,
                temporal_resolution: "Monthly",
                spatial_resolution: "Municipality",
                supported_years: 2020..=2025,
                requires_authentication: false,
            }
        }

        fn target_schema(&self) -> Arc<Schema> {
            Arc::new(Schema::new(vec![Field::new("CITY", DataType::Utf8, true)]))
        }

        fn resolve_locator(&self, _params: &DataQueryParams) -> Result<String, PortError> {
            Ok("ftp://primary.example.invalid/data.dbf".into())
        }

        fn mirror_uris(&self, _params: &DataQueryParams) -> Vec<String> {
            vec!["https://mirror.example.test/data.dbf".into()]
        }

        async fn fetch_and_decode(
            &self,
            _params: &DataQueryParams,
            _context: &SourceExecutionContext,
        ) -> Result<Vec<RecordBatch>, PortError> {
            self.primary_calls.fetch_add(1, Ordering::SeqCst);
            Err(PortError::TransportError(
                "Primary intentionally unavailable".into(),
            ))
        }
    }

    struct MirrorTransport {
        mirror_payload: Vec<u8>,
    }

    #[async_trait::async_trait]
    impl TransportPort for MirrorTransport {
        async fn fetch_bytes(&self, uri: &str) -> Result<Vec<u8>, PortError> {
            if uri == "https://mirror.example.test/data.dbf" {
                Ok(self.mirror_payload.clone())
            } else {
                Err(PortError::TransportError(format!("Unexpected URI: {uri}")))
            }
        }
    }

    let dbf_payload = build_minimal_dbf("Recife");
    let expected_raw_sha256 = compute_sha256(&dbf_payload);
    let primary_calls = Arc::new(AtomicUsize::new(0));

    let tmp = tempdir().unwrap();
    let cache_dir = tmp.path().join("no_persist_cache");
    let sync_state = Arc::new(brhealth_core::infrastructure::state::MemorySyncState::new());

    let mut registry = SourceRegistry::new();
    registry.register(MirrorTestSource {
        primary_calls: primary_calls.clone(),
    });

    let context = Arc::new(SourceExecutionContext {
        transport: Arc::new(MirrorTransport {
            mirror_payload: dbf_payload,
        }),
        decompressor: Arc::new(DbcDecompressor::new().unwrap()),
        cache: Arc::new(MockCache),
        state: sync_state.clone() as Arc<dyn SyncStatePort>,
    });

    let app_service = BRHealthApplicationService::new(Arc::new(registry), context, sync_state);

    let params = DataQueryParams {
        scope: GeographicScope::National {
            iso_3166_alpha3: "BRA".into(),
        },
        jurisdiction_code: Some("PE".into()),
        year: 2023,
        month: Some(5),
        extra_filters: HashMap::new(),
        as_of_snapshot: None,
    };

    let options = PipelineExecutionOptions {
        harmonize_ibge: true,
        persist_to_cache: false,
        cache_base_path: Some(cache_dir.clone()),
        ..Default::default()
    };

    let result = app_service
        .execute_full_pipeline("test.mirror_source", &params, &options)
        .await
        .unwrap();

    // 1. Primary deve ter sido chamado exatamente UMA vez (nunca rechamado após sucesso do mirror)
    assert_eq!(primary_calls.load(Ordering::SeqCst), 1);

    // 2. Dados decodificados diretamente do mirror
    assert_eq!(result.batches.len(), 1);
    let col = result.batches[0]
        .column(0)
        .as_any()
        .downcast_ref::<StringArray>()
        .unwrap();
    assert_eq!(col.value(0), "Recife");

    // 3. Manifesto FAIR contém SHA-256 real dos bytes do mirror (não hash da URL) e pipeline_steps preenchido
    assert_eq!(result.manifest.sources.len(), 1);
    assert_eq!(
        result.manifest.sources[0].sha256_raw_payload,
        expected_raw_sha256
    );
    assert_ne!(
        result.manifest.sources[0].sha256_raw_payload,
        compute_sha256(result.manifest.sources[0].uri.as_bytes())
    );
    assert!(!result.manifest.pipeline_steps.is_empty());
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

    // 4. persist_to_cache: false deve ser respeitado (nenhum snapshot persistido)
    assert!(result.persisted_snapshot_id.is_none());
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
        cache: Arc::new(MockCache),
        state: sync_state.clone(),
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
