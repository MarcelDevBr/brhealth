// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Serviço de Aplicação Unificado do BRHealth (*Application Service*).
//!
//! Orquestra as portas de entrada (*Inbound Ports*) ligando os casos de uso
//! do domínio puro às portas de saída (*Outbound SPIs*), mantendo a separação
//! rigorosa da Arquitetura Hexagonal DOD.

use std::sync::Arc;

use arrow::record_batch::RecordBatch;
use async_trait::async_trait;
use chrono::Utc;

use crate::domain::analytics::csap::{CsapMetrics, compute_csap_metrics};
use crate::domain::ports::inbound::{
    CSAPAnalysisSummary, CSAPCostAnalysisPort, GlobalHarmonizationPort, MultidimensionalQueryPort,
    ProvenanceExtractionPort, SnapshotTimeTravelPort, SpatialJoinEnginePort,
};
use crate::domain::ports::outbound::{PortError, SyncStatePort};
use crate::domain::provenance::{FairManifest, PipelineStep, SourceProvenance, compute_sha256};
use crate::domain::registry::SourceRegistry;
use crate::domain::source_spi::{DataQueryParams, SOURCE_URI_METADATA_KEY, SourceExecutionContext};
use crate::domain::spatial::h3::append_h3_column;
use crate::domain::transforms::ibge::harmonize_ibge_code;
use crate::domain::transforms::ontology::MedicalOntologyHarmonizer;
use crate::domain::transforms::pipeline::{
    BatchTransformationStep, CsapEnrichmentStep, H3SpatialIndexingStep, IbgeHarmonizationStep,
    TransformationPipeline,
};

use crate::infrastructure::storage::hive_parquet::HiveParquetStore;
use crate::infrastructure::transport::resilience::DataFreshness;

/// Subpasta do cache. Muda quando o conteúdo gravado por versões anteriores deixa de ser confiável.
///
/// Os dados sem esta subpasta têm datas, óbitos e CSAP errados e não são mais lidos.
const CACHE_FORMAT: &str = "v2";

/// Opções de configuração para o pipeline analítico de ponta a ponta.
#[derive(Debug, Clone, Default)]
pub struct PipelineExecutionOptions {
    /// Se verdadeiro, harmoniza colunas de códigos municipais de 6 para 7 dígitos canônicos.
    pub harmonize_ibge: bool,
    /// Se fornecido, calcula e anexa índice espacial discreto Uber H3 na resolução configurada (ex: 8).
    pub assign_h3_resolution: Option<u8>,
    /// Nomes das colunas de latitude e longitude no lote para cálculo do H3.
    pub h3_coord_columns: Option<(String, String)>,
    /// Se verdadeiro, processa e enriquece internações de morbidade hospitalar (SIH) com CSAP.
    pub enrich_csap: bool,
    /// População de referência do município/região para cálculo da Taxa Bruta de CSAP por 10.000 hab.
    pub reference_population: Option<u64>,
    /// Se verdadeiro, grava os lotes no cache local Hive-Parquet com time-travel determinístico.
    pub persist_to_cache: bool,
    /// Caminho do diretório raiz para persistência do cache Hive-Parquet.
    pub cache_base_path: Option<std::path::PathBuf>,
    /// Passos customizados adicionais de transformação colunar (Chain of Responsibility).
    pub custom_steps: Vec<Arc<dyn BatchTransformationStep>>,
}

impl PipelineExecutionOptions {
    /// Adiciona um passo customizado de transformação à cadeia.
    #[must_use]
    pub fn with_step<S: BatchTransformationStep + 'static>(mut self, step: S) -> Self {
        self.custom_steps.push(Arc::new(step));
        self
    }
}

/// Resultado consolidado da execução do pipeline analítico.
#[derive(Debug, Clone)]
pub struct PipelineExecutionResult {
    /// Lotes colunares Apache Arrow resultantes do pipeline.
    pub batches: Vec<RecordBatch>,
    /// Manifesto FAIR de linhagem científica W3C PROV-O com hashes SHA-256 brutos.
    pub manifest: FairManifest,
    /// Sumário executivo e econômico de CSAP (quando aplicável ou solicitado).
    pub csap_summary: Option<CSAPAnalysisSummary>,
    /// Identificador do snapshot histórico gravado no cache Hive-Parquet.
    pub persisted_snapshot_id: Option<String>,
    /// Indicador de frescura dos dados obtidos.
    pub data_freshness: DataFreshness,
}

/// Serviço central de aplicação que implementa as portas *Inbound*.
#[derive(Clone)]
pub struct BRHealthApplicationService {
    registry: Arc<SourceRegistry>,
    context: Arc<SourceExecutionContext>,
    sync_state: Arc<dyn SyncStatePort>,
    ontology_harmonizer: Arc<MedicalOntologyHarmonizer>,
}

/// URI de onde os dados vieram: a anotada no lote pela fonte ou, na falta dela, a padrão.
fn effective_source_uri(batches: &[RecordBatch], default: &str) -> String {
    batches
        .first()
        .and_then(|b| b.schema().metadata().get(SOURCE_URI_METADATA_KEY).cloned())
        .unwrap_or_else(|| default.to_string())
}

impl BRHealthApplicationService {
    /// Cria uma nova instância do serviço de aplicação.
    pub fn new(
        registry: Arc<SourceRegistry>,
        context: Arc<SourceExecutionContext>,
        sync_state: Arc<dyn SyncStatePort>,
    ) -> Self {
        Self {
            registry,
            context,
            sync_state,
            ontology_harmonizer: Arc::new(MedicalOntologyHarmonizer::new()),
        }
    }

    /// Constrói uma instância padrão pronta para produção com pacotes oficiais (Brasil e Global),
    /// transporte multiprotocolo (FTP/HTTP/HTTPS/file), descompressor nativo DBC, cache em memória
    /// e controle de estado persistente em disco (com fallback seguro para memória).
    pub fn standard_in_memory() -> Result<Self, PortError> {
        let registry = Arc::new(SourceRegistry::standard());
        let transport =
            Arc::new(crate::infrastructure::transport::MultiProtocolTransport::new_standard()?);
        let decompressor = Arc::new(crate::decoders::dbc::DbcDecompressor::new()?);
        let state_path = crate::infrastructure::cache::default_cache_dir().join("sync_state.json");
        let sync_state: Arc<dyn SyncStatePort> =
            match crate::infrastructure::state::DiskSyncState::open(&state_path) {
                Ok(disk_state) => Arc::new(disk_state),
                Err(_) => Arc::new(crate::infrastructure::state::MemorySyncState::new()),
            };
        let cache = Arc::new(crate::infrastructure::cache::MemoryCache::new());

        let context = Arc::new(SourceExecutionContext {
            transport,
            decompressor,
            cache,
            state: sync_state.clone(),
        });

        Ok(Self::new(registry, context, sync_state))
    }

    /// Retorna a referência ao registro de fontes.
    #[must_use]
    pub fn registry(&self) -> &Arc<SourceRegistry> {
        &self.registry
    }

    /// Retorna a referência ao contexto de execução de fontes.
    #[must_use]
    pub fn context(&self) -> &Arc<SourceExecutionContext> {
        &self.context
    }

    /// Limpa o cache Hive-Parquet particionado.
    /// Se `source_id` for informado, limpa apenas a pasta daquela fonte; caso contrário, limpa todo o diretório.
    pub fn clear_cache(&self, source_id: Option<&str>) -> Result<usize, PortError> {
        let base_path = crate::infrastructure::cache::default_cache_dir();
        let store = HiveParquetStore::new(base_path)?;
        store.clear(source_id)
    }

    /// Limpa dados de cache mais antigos que a data de corte `cutoff`.
    pub fn clear_cache_older_than(
        &self,
        cutoff: chrono::DateTime<Utc>,
    ) -> Result<usize, PortError> {
        let base_path = crate::infrastructure::cache::default_cache_dir();
        let store = HiveParquetStore::new(base_path)?;
        store.clear_older_than(cutoff)
    }

    /// Retorna as estatísticas do cache local (espaço em disco, contagem de snapshots).
    pub fn cache_status(
        &self,
        source_id: Option<&str>,
    ) -> Result<crate::infrastructure::storage::hive_parquet::CacheStorageStatus, PortError> {
        let base_path = crate::infrastructure::cache::default_cache_dir();
        let store = HiveParquetStore::new(base_path)?;
        store.status(source_id)
    }

    /// Executa o pipeline analítico de ponta a ponta:
    /// Cache Check (Hit prioritário) $\to$ Ingestão $\to$ Descompressão $\to$ Harmonização IBGE $\to$ Indexação H3 $\to$ Enriquecimento CSAP $\to$ Cache Hive-Parquet $\to$ Manifesto FAIR W3C PROV-O.
    ///
    /// Se o dado já residir no cache local Hive-Parquet, ele é retornado instantaneamente sem tráfego de rede.
    /// Em caso de ausência no cache, busca na fonte primária (ou espelhos mirrors), decodifica e grava no cache local.
    pub async fn execute_full_pipeline(
        &self,
        source_id: &str,
        params: &DataQueryParams,
        options: &PipelineExecutionOptions,
    ) -> Result<PipelineExecutionResult, PortError> {
        let source = self.registry.get(source_id)?;
        let locator = source.resolve_locator(params)?;
        let mirror_uris = source.mirror_uris(params);

        let cache_dir = options
            .cache_base_path
            .clone()
            .unwrap_or_else(crate::infrastructure::cache::default_cache_dir)
            .join(CACHE_FORMAT);
        let uf = params.jurisdiction_code.as_deref().unwrap_or("BR");
        let as_of = params.as_of_snapshot.unwrap_or_else(Utc::now);

        // 1. Verificação prioritária de Cache Local Hive-Parquet particionado (uf, year, month, extra_filters)
        let (raw_batches, data_freshness, effective_locator, raw_payload_sha256, from_cache) =
            if let Ok(store) = HiveParquetStore::new(&cache_dir)
                && let Ok(Some(cached_batch)) = store.read_as_of_partitioned(
                    source_id,
                    uf,
                    params.year as i32,
                    params.month,
                    Some(&params.extra_filters),
                    as_of,
                )
            {
                let uri = effective_source_uri(std::slice::from_ref(&cached_batch), &locator);
                (vec![cached_batch], DataFreshness::Fresh, uri, None, true)
            } else {
                // 2. Cache miss: Ingestão remota com fallback resiliente em espelhos (mirrors)
                match self.execute_query(source_id, params).await {
                    Ok(batches) => {
                        let uri = effective_source_uri(&batches, &locator);
                        (batches, DataFreshness::Fresh, uri, None, false)
                    }
                    Err(primary_err) => {
                        let mut mirror_result: Option<(Vec<RecordBatch>, String, String)> = None;
                        for (idx, mirror_uri) in mirror_uris.iter().enumerate() {
                            eprintln!(
                                "ℹ [BRHealth] Tentando espelho de contingência #{}/{} para '{}': {}",
                                idx + 1,
                                mirror_uris.len(),
                                source_id,
                                mirror_uri
                            );
                            if let Ok(bytes) = self.context.transport.fetch_bytes(mirror_uri).await
                            {
                                eprintln!(
                                    "✓ [BRHealth] Espelho conectado com sucesso. Descomprimindo e decodificando payload..."
                                );
                                let mirror_sha256 = compute_sha256(&bytes);
                                let dbf_decoder = crate::decoders::dbf::DbfDecoder::new();
                                let decoded_batch =
                                    match self.context.decompressor.decompress(&bytes) {
                                        Ok(decompressed) => {
                                            dbf_decoder.decode_to_record_batch(&decompressed)
                                        }
                                        Err(_) => dbf_decoder.decode_to_record_batch(&bytes),
                                    };

                                if let Ok(raw_batch) = decoded_batch {
                                    mirror_result =
                                        Some((vec![raw_batch], mirror_uri.clone(), mirror_sha256));
                                    break;
                                }
                            }
                        }

                        if let Some((batches, mirror_uri, mirror_sha256)) = mirror_result {
                            (
                                batches,
                                DataFreshness::Stale {
                                    cached_at: Utc::now(),
                                    reason: format!(
                                        "Obtido via mirror após falha primária: {primary_err}"
                                    ),
                                },
                                mirror_uri,
                                Some(mirror_sha256),
                                false,
                            )
                        } else if let Ok(store) = HiveParquetStore::new(&cache_dir)
                            && let Ok(Some(cached_batch)) = store.read_as_of_partitioned(
                                source_id,
                                uf,
                                params.year as i32,
                                params.month,
                                Some(&params.extra_filters),
                                Utc::now(),
                            )
                        {
                            eprintln!(
                                "⚠ [BRHealth] Rede indisponível. Servindo snapshot local em cache para '{}'.",
                                source_id
                            );
                            (
                                vec![cached_batch],
                                DataFreshness::Stale {
                                    cached_at: Utc::now(),
                                    reason: format!(
                                        "Cache stale após falha de todas as fontes: {primary_err}"
                                    ),
                                },
                                locator.clone(),
                                None,
                                true,
                            )
                        } else {
                            return Err(PortError::DegradedSource(format!(
                                "A fonte oficial '{}' está temporariamente inacessível e não há dados em cache local.\nDetalhes técnicos: {}\nSugestão: Verifique sua conexão à internet ou execute a limpeza do cache se aplicável.",
                                source_id, primary_err
                            )));
                        }
                    }
                }
            };

        // 3. Resolver hash criptográfico real SHA-256 sobre os bytes do conteúdo (nunca sobre a URL)
        let raw_bytes_sha256 = if let Some(hash) = raw_payload_sha256 {
            hash
        } else if let Some(state_ver) = self.sync_state.get_snapshot_version(source_id)
            && is_valid_sha256_hex(&state_ver)
        {
            state_ver
        } else {
            compute_batches_sha256(&raw_batches)?
        };

        // 4. Processamento de transformações colunares via Chain of Responsibility + registro de auditoria FAIR
        let mut pipeline = TransformationPipeline::new();
        let mut pipeline_steps: Vec<PipelineStep> = Vec::new();
        let mut step_counter = 1usize;

        pipeline_steps.push(PipelineStep {
            step: step_counter,
            operator: "ingestion".into(),
            details: serde_json::json!({
                "source_id": source_id,
                "uri": effective_locator,
                "from_cache": from_cache,
                "year": params.year,
                "month": params.month,
            }),
        });
        step_counter += 1;

        if options.harmonize_ibge {
            pipeline = pipeline.add_step(IbgeHarmonizationStep::new(vec![
                "municipality_code".into(),
                "residence_municipality_code".into(),
                "occurrence_municipality_code".into(),
                "CODMUNRES".into(),
                "CODMUNOCOR".into(),
                "MUNIC_RES".into(),
                "MUNIC_MOV".into(),
            ]));
            pipeline_steps.push(PipelineStep {
                step: step_counter,
                operator: "ibge_harmonization".into(),
                details: serde_json::json!({ "standard": "IBGE-7-LuhnMod10" }),
            });
            step_counter += 1;
        }

        if let (Some(res), Some((lat_col, lon_col))) = (
            options.assign_h3_resolution,
            options.h3_coord_columns.as_ref(),
        ) {
            let out_col = format!("h3_res{res}");
            pipeline = pipeline.add_step(H3SpatialIndexingStep::new(
                lat_col,
                lon_col,
                out_col.clone(),
                res,
            ));
            pipeline_steps.push(PipelineStep {
                step: step_counter,
                operator: "h3_indexing".into(),
                details: serde_json::json!({
                    "resolution": res,
                    "lat_col": lat_col,
                    "lon_col": lon_col,
                    "out_col": out_col,
                }),
            });
            step_counter += 1;
        }

        if options.enrich_csap {
            pipeline = pipeline.add_step(CsapEnrichmentStep::new());
            pipeline_steps.push(PipelineStep {
                step: step_counter,
                operator: "csap_enrichment".into(),
                details: serde_json::json!({
                    "portaria": "MS/SAS 221/2008",
                    "reference_population": options.reference_population,
                }),
            });
            step_counter += 1;
        }

        for custom_step in &options.custom_steps {
            let step_name = custom_step.name().to_string();
            pipeline = pipeline.add_shared_step(custom_step.clone());
            pipeline_steps.push(PipelineStep {
                step: step_counter,
                operator: step_name,
                details: serde_json::json!({ "kind": "custom_step" }),
            });
            step_counter += 1;
        }

        let processed_batches = pipeline.execute_batches(raw_batches.clone())?;

        // 5. Sumário de CSAP (se aplicável)
        let csap_summary = if options.enrich_csap || source_id.contains("sih") {
            self.evaluate_hospital_csap(&processed_batches).ok()
        } else {
            None
        };

        // 6. Persistência condicional em cache particionado Hive-Parquet (respeita `options.persist_to_cache`)
        let mut persisted_snapshot_id = None;
        if !from_cache
            && options.persist_to_cache
            && let Ok(store) = HiveParquetStore::new(&cache_dir)
        {
            // Sem as transformações: elas dependem das opções de cada consulta e são refeitas na leitura
            for batch in &raw_batches {
                if let Ok(snap_record) = store.save_batch_partitioned(
                    source_id,
                    uf,
                    params.year as i32,
                    params.month,
                    Some(&params.extra_filters),
                    batch,
                ) {
                    persisted_snapshot_id = Some(snap_record.snapshot_id.to_string());
                }
            }
            if let Some(ref snap_id) = persisted_snapshot_id {
                pipeline_steps.push(PipelineStep {
                    step: step_counter,
                    operator: "hive_parquet_persist".into(),
                    details: serde_json::json!({ "snapshot_id": snap_id }),
                });
            }
        }

        // 7. Emissão do manifesto criptográfico FAIR W3C PROV-O completo com passos executados
        let sources = vec![SourceProvenance {
            source_name: source_id.to_string(),
            scope: uf.to_string(),
            uri: effective_locator,
            sha256_raw_payload: raw_bytes_sha256,
            retrieved_at: Utc::now(),
        }];
        let manifest = FairManifest::new(sources, pipeline_steps);

        Ok(PipelineExecutionResult {
            batches: processed_batches,
            manifest,
            csap_summary,
            persisted_snapshot_id,
            data_freshness,
        })
    }
}

#[async_trait]
impl MultidimensionalQueryPort for BRHealthApplicationService {
    async fn execute_query(
        &self,
        source_id: &str,
        params: &DataQueryParams,
    ) -> Result<Vec<RecordBatch>, PortError> {
        let source = self.registry.get(source_id)?;
        source.fetch_and_decode(params, &self.context).await
    }
}

impl SpatialJoinEnginePort for BRHealthApplicationService {
    fn assign_h3_indices(
        &self,
        batch: &RecordBatch,
        lat_col: &str,
        lon_col: &str,
        resolution: u8,
    ) -> Result<RecordBatch, PortError> {
        let col_name = format!("h3_res{resolution}");
        append_h3_column(batch, lat_col, lon_col, &col_name, resolution)
    }
}

impl ProvenanceExtractionPort for BRHealthApplicationService {
    fn generate_manifest(
        &self,
        raw_uris: &[String],
        raw_hashes: &[String],
    ) -> Result<FairManifest, PortError> {
        let sources: Vec<SourceProvenance> = raw_uris
            .iter()
            .zip(raw_hashes.iter())
            .map(|(u, h)| SourceProvenance {
                source_name: "RawHealthDataPayload".into(),
                scope: "IngestionPayload".into(),
                uri: u.clone(),
                sha256_raw_payload: h.clone(),
                retrieved_at: Utc::now(),
            })
            .collect();

        Ok(FairManifest::new(sources, Vec::new()))
    }
}

impl SnapshotTimeTravelPort for BRHealthApplicationService {
    fn resolve_snapshot_id(
        &self,
        source_id: &str,
        as_of_snapshot: Option<&str>,
    ) -> Result<Option<String>, PortError> {
        if let Some(explicit) = as_of_snapshot {
            return Ok(Some(explicit.to_string()));
        }

        Ok(self.sync_state.get_snapshot_version(source_id))
    }
}

impl CSAPCostAnalysisPort for BRHealthApplicationService {
    fn evaluate_hospital_csap(
        &self,
        batches: &[RecordBatch],
    ) -> Result<CSAPAnalysisSummary, PortError> {
        let mut total_adm = 0;
        let mut csap_adm = 0;
        let mut total_cost = 0.0;
        let mut csap_cost = 0.0;
        let mut csap_bed_days = 0;

        for batch in batches {
            let metrics: CsapMetrics = compute_csap_metrics(batch, None)?;
            total_adm += metrics.total_admissions as usize;
            csap_adm += metrics.csap_admissions as usize;
            total_cost += metrics.total_cost;
            csap_cost += metrics.avoidable_cost;
            csap_bed_days += metrics.avoidable_days as usize;
        }

        let csap_proportion = if total_adm > 0 {
            (csap_adm as f64 / total_adm as f64) * 100.0
        } else {
            0.0
        };

        let csap_cost_proportion = if total_cost > 0.0 {
            (csap_cost / total_cost) * 100.0
        } else {
            0.0
        };

        Ok(CSAPAnalysisSummary {
            total_admissions: total_adm,
            csap_admissions: csap_adm,
            csap_proportion,
            total_cost,
            csap_avoidable_cost: csap_cost,
            csap_cost_proportion,
            csap_occupied_bed_days: csap_bed_days,
        })
    }
}

impl GlobalHarmonizationPort for BRHealthApplicationService {
    fn harmonize_municipality_code(&self, raw_code: &str) -> Result<String, PortError> {
        harmonize_ibge_code(raw_code)
    }

    fn map_icd10_to_icd11(&self, icd10_code: &str) -> Option<String> {
        self.ontology_harmonizer.map_icd10_to_icd11(icd10_code)
    }
}

/// Verifica se uma string possui o formato exato de um hash SHA-256 em hexadecimal (64 dígitos hex).
fn is_valid_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Calcula o hash criptográfico SHA-256 determinístico sobre a serialização Arrow IPC de uma coleção de `RecordBatch`.
fn compute_batches_sha256(batches: &[RecordBatch]) -> Result<String, PortError> {
    use arrow::ipc::writer::StreamWriter;
    use sha2::{Digest, Sha256};

    let mut hasher = Sha256::new();
    for batch in batches {
        let mut buffer = Vec::new();
        {
            let mut writer = StreamWriter::try_new(&mut buffer, &batch.schema()).map_err(|e| {
                PortError::TabularDecodeError(format!(
                    "Falha ao inicializar stream Arrow IPC para SHA-256: {e}"
                ))
            })?;
            writer.write(batch).map_err(|e| {
                PortError::TabularDecodeError(format!(
                    "Falha ao gravar lote Arrow IPC para SHA-256: {e}"
                ))
            })?;
            writer.finish().map_err(|e| {
                PortError::TabularDecodeError(format!(
                    "Falha ao finalizar stream Arrow IPC para SHA-256: {e}"
                ))
            })?;
        }
        hasher.update(&buffer);
    }
    Ok(format!("{:x}", hasher.finalize()))
}
