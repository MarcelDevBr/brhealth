// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Leitura dos dados: do cache, se ainda valer, ou da fonte.

use crate::domain::ports::outbound::PortError;
use crate::domain::provenance::{DataFreshness, SOURCE_FILES_METADATA_KEY, SourceFile};
use crate::domain::source_spi::{DataQueryParams, SourceExecutionContext};
use crate::infrastructure::storage::hive_parquet::{HiveParquetStore, SnapshotRecord};
use crate::infrastructure::transport::RecordingTransport;
use arrow::record_batch::RecordBatch;
use chrono::Utc;
use std::sync::Arc;

use super::BRHealthApplicationService;
use super::cache::DEFAULT_CACHE_DAYS;
use super::pipeline::PipelineExecutionOptions;

/// Dados lidos e a procedência deles.
pub(super) struct Ingested {
    pub(super) batches: Vec<RecordBatch>,
    pub(super) files: Vec<SourceFile>,
    pub(super) freshness: DataFreshness,
    pub(super) from_cache: bool,
}

/// Procedência gravada no lote quando ele foi baixado.
fn source_files_of(batch: &RecordBatch) -> Result<Vec<SourceFile>, PortError> {
    match batch.schema().metadata().get(SOURCE_FILES_METADATA_KEY) {
        Some(json) => serde_json::from_str(json)
            .map_err(|e| PortError::CacheError(format!("Procedência ilegível no cache: {e}"))),
        None => Ok(Vec::new()),
    }
}

fn with_source_files(batch: RecordBatch, files: &[SourceFile]) -> Result<RecordBatch, PortError> {
    let json =
        serde_json::to_string(files).map_err(|e| PortError::TransformationError(e.to_string()))?;
    let mut schema = batch.schema().as_ref().clone();
    schema
        .metadata
        .insert(SOURCE_FILES_METADATA_KEY.to_string(), json);
    batch
        .with_schema(Arc::new(schema))
        .map_err(|e| PortError::TransformationError(e.to_string()))
}

impl BRHealthApplicationService {
    /// Obtém os dados do cache, se ainda valerem, ou da fonte.
    ///
    /// Se a fonte falhar e houver um cache vencido, ele é devolvido como [`DataFreshness::Stale`],
    /// com a data real do download.
    pub(super) async fn ingest(
        &self,
        source_id: &str,
        params: &DataQueryParams,
        options: &PipelineExecutionOptions,
        store: Option<&HiveParquetStore>,
    ) -> Result<Ingested, PortError> {
        let uf = params.jurisdiction_code.as_deref().unwrap_or("BR");
        let cached = match store {
            None => None,
            Some(store) => store
                .find_as_of(
                    source_id,
                    uf,
                    i32::from(params.year),
                    params.month,
                    Some(&params.extra_filters),
                    params.as_of_snapshot.unwrap_or_else(Utc::now),
                )?
                .map(|record| (store, record)),
        };
        let read = |store: &HiveParquetStore, record: &SnapshotRecord, freshness| {
            let batch = store.read_snapshot(source_id, record.snapshot_id)?;
            Ok::<_, PortError>(Ingested {
                files: source_files_of(&batch)?,
                batches: vec![batch],
                freshness,
                from_cache: true,
            })
        };

        if let Some(as_of) = params.as_of_snapshot {
            return match cached {
                Some((store, record)) => read(store, &record, DataFreshness::Fresh),
                // Baixar agora entregaria o dado de hoje como se fosse o daquela data
                None => Err(PortError::ResourceNotFound(format!(
                    "'{source_id}': não há cópia local salva até {}",
                    as_of.format("%Y-%m-%d %H:%M UTC")
                ))),
            };
        }
        let max_age =
            chrono::Duration::days(options.max_cache_days.unwrap_or(DEFAULT_CACHE_DAYS).into());
        if let Some((store, record)) = &cached
            && Utc::now() - record.created_at < max_age
        {
            match read(store, record, DataFreshness::Fresh) {
                Ok(copy) => return Ok(copy),
                Err(e) => eprintln!("⚠ [BRHealth Aviso] {e}. Baixando de novo."),
            }
        }

        let recorder = Arc::new(RecordingTransport::new(self.context.transport.clone()));
        let context = SourceExecutionContext {
            transport: recorder.clone(),
            decompressor: self.context.decompressor.clone(),
        };
        let source = self.registry.get(source_id)?;
        match source.fetch_and_decode(params, &context).await {
            Ok(batches) => {
                let files = recorder.files();
                // Um lote só: as interfaces e o cache tratam cada consulta como uma tabela
                let batch = match <[RecordBatch; 1]>::try_from(batches) {
                    Ok([batch]) => batch,
                    Err(batches) => {
                        let schema = batches
                            .first()
                            .map_or_else(|| source.target_schema(), RecordBatch::schema);
                        arrow::compute::concat_batches(&schema, &batches)
                            .map_err(|e| PortError::TransformationError(e.to_string()))?
                    }
                };
                Ok(Ingested {
                    batches: vec![with_source_files(batch, &files)?],
                    files,
                    freshness: DataFreshness::Fresh,
                    from_cache: false,
                })
            }
            Err(failure) => match &cached {
                Some((store, record)) => {
                    eprintln!(
                        "⚠ [BRHealth Aviso] '{source_id}' falhou ({failure}). Usando a cópia local de {}.",
                        record.created_at.format("%Y-%m-%d")
                    );
                    let freshness = DataFreshness::Stale {
                        cached_at: record.created_at,
                        reason: failure.to_string(),
                    };
                    read(store, record, freshness)
                }
                None => Err(match failure {
                    PortError::TransportError(_) | PortError::IoError(_) => {
                        PortError::DegradedSource(format!(
                            "A fonte '{source_id}' está inacessível e não há cópia local: {failure}"
                        ))
                    }
                    other => other,
                }),
            },
        }
    }
}
