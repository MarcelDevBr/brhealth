// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Serviço de Aplicação Unificado do BRHealth (*Application Service*).
//!
//! Orquestra as portas de entrada (*Inbound Ports*) ligando os casos de uso
//! do domínio puro às portas de saída (*Outbound SPIs*), mantendo a separação
//! rigorosa da Arquitetura Hexagonal DOD.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use arrow::record_batch::RecordBatch;
use async_trait::async_trait;
use chrono::Utc;

use crate::domain::analytics::csap::{CsapMetrics, compute_csap_metrics};
use crate::domain::analytics::municipal::MunicipalTableBuilder;
use crate::domain::ports::inbound::{
    CSAPAnalysisSummary, CSAPCostAnalysisPort, GlobalHarmonizationPort, MultidimensionalQueryPort,
    ProvenanceExtractionPort, SnapshotTimeTravelPort, SpatialJoinEnginePort,
};
use crate::domain::ports::outbound::{PortError, SyncStatePort};
use crate::domain::provenance::{
    DataFreshness, FairManifest, PipelineStep, SOURCE_FILES_METADATA_KEY, SourceFile,
    SourceProvenance,
};
use crate::domain::registry::SourceRegistry;
use crate::domain::source_spi::{DataQueryParams, GeographicScope, SourceExecutionContext};
use crate::domain::spatial::h3::append_h3_column;
use crate::domain::transforms::ibge::{UF_IBGE_CODES, harmonize_ibge_code, resolve_uf};
use crate::domain::transforms::ontology::MedicalOntologyHarmonizer;
use crate::domain::transforms::pipeline::{
    BatchTransformationStep, CsapEnrichmentStep, H3SpatialIndexingStep, IbgeHarmonizationStep,
    TransformationPipeline,
};

use crate::infrastructure::storage::hive_parquet::{HiveParquetStore, SnapshotRecord};
use crate::infrastructure::transport::RecordingTransport;

/// Subpasta do cache. Muda quando o conteúdo gravado por versões anteriores deixa de ser confiável.
///
/// - Até a v2, os dados tinham valores inventados no lugar dos ausentes e não traziam a procedência.
/// - Na v3, faltavam colunas (como `aih_type`) e a temperatura do ERA5 vinha ajustada pela altitude.
/// - Na v4, o SIH não trazia sexo, idade e raça/cor.
const CACHE_FORMAT: &str = "v5";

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
    /// Idade máxima do cache, em dias; além dela o dado é baixado de novo. O padrão é
    /// [`DEFAULT_CACHE_DAYS`], e `0` sempre baixa. Não vale para consultas com `as_of_snapshot`.
    pub max_cache_days: Option<u32>,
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

/// Primeiro ano com cobertura da atenção primária na API do Ministério da Saúde.
const FIRST_COVERAGE_YEAR: u16 = 2008;

/// Resultado de [`BRHealthApplicationService::municipal_table`].
#[derive(Debug, Clone)]
pub struct MunicipalTable {
    /// Uma linha por município.
    pub batch: RecordBatch,
    /// Todos os arquivos usados, com endereço e SHA-256, e as etapas.
    pub manifest: FairManifest,
    /// O que precisa ser dito junto com os números.
    pub notes: Vec<String>,
}

/// Serviço central de aplicação que implementa as portas *Inbound*.
#[derive(Clone)]
pub struct BRHealthApplicationService {
    registry: Arc<SourceRegistry>,
    context: Arc<SourceExecutionContext>,
    sync_state: Arc<dyn SyncStatePort>,
    ontology_harmonizer: Arc<MedicalOntologyHarmonizer>,
}

/// Validade padrão do cache. Os órgãos republicam arquivos com correções sem mudar o nome.
pub const DEFAULT_CACHE_DAYS: u32 = 30;

/// Dados lidos e a procedência deles.
struct Ingested {
    batches: Vec<RecordBatch>,
    files: Vec<SourceFile>,
    freshness: DataFreshness,
    from_cache: bool,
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
    /// transporte multiprotocolo (FTP/HTTP/HTTPS/file), descompressor nativo DBC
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

        let context = Arc::new(SourceExecutionContext {
            transport,
            decompressor,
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

    /// Pastas do cache local que existem: a do formato atual e as de versões anteriores.
    fn cache_stores() -> Result<Vec<HiveParquetStore>, PortError> {
        let base = crate::infrastructure::cache::default_cache_dir();
        [
            base.clone(),
            base.join("v2"),
            base.join("v3"),
            base.join(CACHE_FORMAT),
        ]
        .into_iter()
        .filter(|path| path.is_dir())
        .map(HiveParquetStore::new)
        .collect()
    }

    /// Arquivos Parquet do cache local de uma fonte, só a cópia mais recente de cada consulta.
    pub fn cached_files(
        &self,
        source_id: &str,
    ) -> Result<Vec<(SnapshotRecord, std::path::PathBuf)>, PortError> {
        self.registry.get(source_id)?; // nome errado é erro, e não lista vazia
        let dir = crate::infrastructure::cache::default_cache_dir().join(CACHE_FORMAT);
        if !dir.is_dir() {
            return Ok(Vec::new());
        }
        HiveParquetStore::new(dir)?.latest_files(source_id)
    }

    /// Remove do cache local os dados de `source_id` ou, sem ele, os de todas as fontes.
    ///
    /// Só apaga o que o BRHealth gravou; outros arquivos na mesma pasta são preservados.
    /// Retorna quantas bases foram removidas.
    pub fn clear_cache(&self, source_id: Option<&str>) -> Result<usize, PortError> {
        Self::cache_stores()?
            .iter()
            .map(|store| store.clear(source_id))
            .sum()
    }

    /// Remove do cache local os dados baixados antes de `cutoff`.
    pub fn clear_cache_older_than(
        &self,
        cutoff: chrono::DateTime<Utc>,
    ) -> Result<usize, PortError> {
        Self::cache_stores()?
            .iter()
            .map(|store| store.clear_older_than(cutoff))
            .sum()
    }

    /// Espaço em disco e número de extrações no cache local, incluindo formatos anteriores.
    pub fn cache_status(
        &self,
        source_id: Option<&str>,
    ) -> Result<crate::infrastructure::storage::hive_parquet::CacheStorageStatus, PortError> {
        let mut total = crate::infrastructure::storage::hive_parquet::CacheStorageStatus {
            total_bytes: 0,
            snapshot_count: 0,
            base_path: crate::infrastructure::cache::default_cache_dir()
                .to_string_lossy()
                .into_owned(),
        };
        for store in Self::cache_stores()? {
            let status = store.status(source_id)?;
            total.total_bytes += status.total_bytes;
            total.snapshot_count += status.snapshot_count;
        }
        Ok(total)
    }

    /// Obtém os dados do cache, se ainda valerem, ou da fonte.
    ///
    /// Se a fonte falhar e houver um cache vencido, ele é devolvido como [`DataFreshness::Stale`],
    /// com a data real do download.
    async fn ingest(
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

    /// Tabela por município e ano: população, internações, CSAP e cobertura da atenção primária.
    ///
    /// `hospital_ufs` diz em quais UF procurar internações dos moradores: vazio lê só a própria UF, e
    /// `BR` lê todas.
    /// O método está em [`crate::domain::analytics::municipal`].
    ///
    /// # Erros
    ///
    /// Além das falhas de leitura, [`PortError::ValidationError`] se o SIH do ano ainda não tiver os
    /// 12 meses, porque a taxa de um ano incompleto pareceria baixa.
    pub async fn municipal_table(
        &self,
        uf: &str,
        year: u16,
        hospital_ufs: &[String],
        options: &PipelineExecutionOptions,
    ) -> Result<MunicipalTable, PortError> {
        let (uf, uf_code) = resolve_uf(uf)?;
        let hospital_ufs = if hospital_ufs.is_empty() {
            BTreeSet::from([uf])
        } else if hospital_ufs
            .iter()
            .any(|all| all.eq_ignore_ascii_case("BR"))
        {
            UF_IBGE_CODES.iter().map(|(sigla, _)| *sigla).collect()
        } else {
            hospital_ufs
                .iter()
                .map(|other| resolve_uf(other).map(|(sigla, _)| sigla))
                .collect::<Result<_, _>>()?
        };
        let mut notes = Vec::new();
        let mut fetch = async |source: &str, place: &str| {
            let params = DataQueryParams {
                scope: GeographicScope::National {
                    iso_3166_alpha3: "BRA".into(),
                },
                jurisdiction_code: Some(place.to_string()),
                year,
                month: None,
                extra_filters: HashMap::new(),
                as_of_snapshot: None,
            };
            let result = self.execute_full_pipeline(source, &params, options).await?;
            if let stale @ DataFreshness::Stale { .. } = &result.data_freshness {
                notes.push(format!("{source} ({place}): dado {stale}"));
            }
            Ok::<_, PortError>(result)
        };

        let population = fetch("datasus.popsvs", uf).await?;
        let mut manifest = population.manifest;
        let mut table = MunicipalTableBuilder::new(uf_code, year, &population.batches)?;
        for place in &hospital_ufs {
            let admissions = fetch("datasus.sih", place).await?;
            let months = admissions.manifest.sources.len();
            if months != 12 {
                return Err(PortError::ValidationError(format!(
                    "SIH de {place} em {year}: {months} de 12 meses publicados. A taxa anual exige o ano completo"
                )));
            }
            table.add_admissions(&admissions.batches)?;
            manifest.absorb(admissions.manifest);
        }
        if year >= FIRST_COVERAGE_YEAR {
            let coverage = fetch("datasus.sisab", uf).await?;
            table.add_primary_care(&coverage.batches)?;
            manifest.absorb(coverage.manifest);
        }
        let (batch, excluded) = table.finish()?;

        if hospital_ufs.len() < UF_IBGE_CODES.len() {
            let places: Vec<&str> = hospital_ufs.iter().copied().collect();
            notes.push(format!(
                "Só entram internações em hospitais de {}. Moradores internados em outros estados ficam fora, e a taxa de cidades de divisa sai menor. Use hospital_ufs com os estados vizinhos ou \"BR\"",
                places.join(", ")
            ));
        }
        for (count, what) in [
            (
                excluded.unknown_municipality,
                "internações de município sem população no ano ficaram fora",
            ),
            (
                excluded.csap_without_sex_or_age,
                "internações por CSAP sem sexo ou idade não entram na razão padronizada",
            ),
        ] {
            if count > 0 {
                notes.push(format!("{count} {what}"));
            }
        }
        manifest.pipeline_steps.push(PipelineStep {
            step: manifest.pipeline_steps.len() + 1,
            operator: "municipal_table".into(),
            details: serde_json::json!({
                "uf": uf,
                "year": year,
                "hospital_ufs": hospital_ufs,
                "non_resident_admissions": excluded.non_residents,
                "unknown_municipality_admissions": excluded.unknown_municipality,
                "csap_without_sex_or_age": excluded.csap_without_sex_or_age,
                "formulas": ["csap_rate", "indirect_standardization"],
                "notes": notes,
            }),
        });
        Ok(MunicipalTable {
            batch,
            manifest,
            notes,
        })
    }

    /// Executa o pipeline de ponta a ponta: cache ou download, transformações, gravação no cache e
    /// manifesto FAIR (W3C PROV-O) com o hash de cada arquivo baixado.
    pub async fn execute_full_pipeline(
        &self,
        source_id: &str,
        params: &DataQueryParams,
        options: &PipelineExecutionOptions,
    ) -> Result<PipelineExecutionResult, PortError> {
        let cache_dir = options
            .cache_base_path
            .clone()
            .unwrap_or_else(crate::infrastructure::cache::default_cache_dir)
            .join(CACHE_FORMAT);
        let uf = params.jurisdiction_code.as_deref().unwrap_or("BR");
        // Um arquivo do usuário pode mudar sem mudar de nome, e já está no disco
        let store = if params.extra_filters.contains_key("local_file") {
            None
        } else {
            HiveParquetStore::new(&cache_dir)
                .inspect_err(|e| eprintln!("⚠ [BRHealth Aviso] Cache indisponível: {e}"))
                .ok()
        };

        let Ingested {
            batches: raw_batches,
            files,
            freshness: data_freshness,
            from_cache,
        } = self
            .ingest(source_id, params, options, store.as_ref())
            .await?;

        // 4. Processamento de transformações colunares via Chain of Responsibility + registro de auditoria FAIR
        let mut pipeline = TransformationPipeline::new();
        let mut pipeline_steps: Vec<PipelineStep> = Vec::new();
        let mut step_counter = 1usize;

        pipeline_steps.push(PipelineStep {
            step: step_counter,
            operator: "ingestion".into(),
            details: serde_json::json!({
                "source_id": source_id,
                "files": files.len(),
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
            && let Some(store) = &store
        {
            // Sem as transformações: elas dependem das opções de cada consulta e são refeitas na leitura
            for batch in &raw_batches {
                match store.save_batch_partitioned(
                    source_id,
                    uf,
                    params.year as i32,
                    params.month,
                    Some(&params.extra_filters),
                    batch,
                ) {
                    Ok(record) => persisted_snapshot_id = Some(record.snapshot_id.to_string()),
                    Err(e) => eprintln!("⚠ [BRHealth Aviso] Não foi possível gravar o cache: {e}"),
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
        let sources = files
            .into_iter()
            .map(|file| SourceProvenance {
                source_name: source_id.to_string(),
                scope: uf.to_string(),
                uri: file.uri,
                sha256_raw_payload: file.sha256,
                size_bytes: file.size_bytes,
                retrieved_at: file.retrieved_at,
            })
            .collect();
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
                sha256_raw_payload: Some(h.clone()),
                size_bytes: 0,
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
            csap_adm as f64 / total_adm as f64
        } else {
            0.0
        };

        let csap_cost_proportion = if total_cost > 0.0 {
            csap_cost / total_cost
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
