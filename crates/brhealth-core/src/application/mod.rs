// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Serviço de Aplicação Unificado do BRHealth (*Application Service*).
//!
//! Orquestra as portas de entrada (*Inbound Ports*) ligando os casos de uso
//! do domínio puro às portas de saída (*Outbound SPIs*), mantendo a separação
//! rigorosa da Arquitetura Hexagonal DOD.

mod cache;
mod ingest;
mod municipal;
mod pipeline;
mod ports;

use crate::domain::ports::outbound::{PortError, SyncStatePort};
use crate::domain::registry::SourceRegistry;
use crate::domain::source_spi::SourceExecutionContext;
use crate::domain::transforms::ontology::MedicalOntologyHarmonizer;
use crate::infrastructure::cache::default_cache_dir;
use std::sync::Arc;

pub use cache::DEFAULT_CACHE_DAYS;
pub use municipal::MunicipalTable;
pub use pipeline::{PipelineExecutionOptions, PipelineExecutionResult};

/// Serviço central de aplicação que implementa as portas *Inbound*.
#[derive(Clone)]
pub struct BRHealthApplicationService {
    registry: Arc<SourceRegistry>,
    context: Arc<SourceExecutionContext>,
    sync_state: Arc<dyn SyncStatePort>,
    ontology_harmonizer: Arc<MedicalOntologyHarmonizer>,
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
        let state_path = default_cache_dir().join("sync_state.json");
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
}
