// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Consulta completa: leitura, transformações, gravação no cache e manifesto.

use crate::domain::ports::inbound::CSAPAnalysisSummary;
use crate::domain::ports::inbound::CSAPCostAnalysisPort;
use crate::domain::ports::outbound::PortError;
use crate::domain::provenance::{DataFreshness, FairManifest, PipelineStep, SourceProvenance};
use crate::domain::source_spi::DataQueryParams;
use crate::domain::transforms::pipeline::{
    BatchTransformationStep, CsapEnrichmentStep, H3SpatialIndexingStep, IbgeHarmonizationStep,
    TransformationPipeline,
};
use crate::infrastructure::cache::default_cache_dir;
use crate::infrastructure::storage::hive_parquet::HiveParquetStore;
use arrow::record_batch::RecordBatch;
use std::sync::Arc;

use super::BRHealthApplicationService;
use super::cache::CACHE_FORMAT;
use super::ingest::Ingested;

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

/// Anota uma etapa no manifesto, na ordem em que foi aplicada.
fn record_step(steps: &mut Vec<PipelineStep>, operator: &str, details: serde_json::Value) {
    steps.push(PipelineStep {
        step: steps.len() + 1,
        operator: operator.to_string(),
        details,
    });
}

/// Monta as transformações pedidas e anota cada uma no manifesto.
fn plan_transformations(
    options: &PipelineExecutionOptions,
    steps: &mut Vec<PipelineStep>,
) -> TransformationPipeline {
    let mut pipeline = TransformationPipeline::new();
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
        record_step(
            steps,
            "ibge_harmonization",
            serde_json::json!({ "standard": "IBGE-7-LuhnMod10" }),
        );
    }
    if let (Some(resolution), Some((lat_col, lon_col))) = (
        options.assign_h3_resolution,
        options.h3_coord_columns.as_ref(),
    ) {
        let out_col = format!("h3_res{resolution}");
        pipeline = pipeline.add_step(H3SpatialIndexingStep::new(
            lat_col,
            lon_col,
            out_col.clone(),
            resolution,
        ));
        record_step(
            steps,
            "h3_indexing",
            serde_json::json!({
                "resolution": resolution,
                "lat_col": lat_col,
                "lon_col": lon_col,
                "out_col": out_col,
            }),
        );
    }
    if options.enrich_csap {
        pipeline = pipeline.add_step(CsapEnrichmentStep::new());
        record_step(
            steps,
            "csap_enrichment",
            serde_json::json!({
                "portaria": "MS/SAS 221/2008",
                "reference_population": options.reference_population,
            }),
        );
    }
    for step in &options.custom_steps {
        record_step(
            steps,
            step.name(),
            serde_json::json!({ "kind": "custom_step" }),
        );
        pipeline = pipeline.add_shared_step(step.clone());
    }
    pipeline
}

impl BRHealthApplicationService {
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
            .unwrap_or_else(default_cache_dir)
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

        let mut steps = vec![PipelineStep {
            step: 1,
            operator: "ingestion".into(),
            details: serde_json::json!({
                "source_id": source_id,
                "files": files.len(),
                "from_cache": from_cache,
                "year": params.year,
                "month": params.month,
            }),
        }];
        let pipeline = plan_transformations(options, &mut steps);
        let processed_batches = pipeline.execute_batches(raw_batches.clone())?;

        let csap_summary = if options.enrich_csap || source_id.contains("sih") {
            self.evaluate_hospital_csap(&processed_batches).ok()
        } else {
            None
        };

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
                record_step(
                    &mut steps,
                    "hive_parquet_persist",
                    serde_json::json!({ "snapshot_id": snap_id }),
                );
            }
        }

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
        let manifest = FairManifest::new(sources, steps);

        Ok(PipelineExecutionResult {
            batches: processed_batches,
            manifest,
            csap_summary,
            persisted_snapshot_id,
            data_freshness,
        })
    }
}
