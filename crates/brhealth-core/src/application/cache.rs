// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Cache local: formato, validade, tamanho e limpeza.

use crate::domain::ports::outbound::PortError;
use crate::infrastructure::cache::default_cache_dir;
use crate::infrastructure::storage::hive_parquet::{
    CacheStorageStatus, HiveParquetStore, SnapshotRecord,
};
use chrono::Utc;

use super::BRHealthApplicationService;

/// Subpasta do cache. Muda quando o conteúdo gravado por versões anteriores deixa de ser confiável.
///
/// - Até a v2, os dados tinham valores inventados no lugar dos ausentes e não traziam a procedência.
/// - Na v3, faltavam colunas (como `aih_type`) e a temperatura do ERA5 vinha ajustada pela altitude.
/// - Na v4, o SIH não trazia sexo, idade e raça/cor.
/// - Na v5, o CNES não trazia os leitos de internação, nem o Censo, a renda.
pub(super) const CACHE_FORMAT: &str = "v6";

/// Validade padrão do cache. Os órgãos republicam arquivos com correções sem mudar o nome.
pub const DEFAULT_CACHE_DAYS: u32 = 30;

impl BRHealthApplicationService {
    /// Pastas do cache local que existem: a do formato atual e as de versões anteriores.
    fn cache_stores() -> Result<Vec<HiveParquetStore>, PortError> {
        let base = default_cache_dir();
        [
            base.clone(),
            base.join("v2"),
            base.join("v3"),
            base.join("v4"),
            base.join("v5"),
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
        let dir = default_cache_dir().join(CACHE_FORMAT);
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
    pub fn cache_status(&self, source_id: Option<&str>) -> Result<CacheStorageStatus, PortError> {
        let mut total = CacheStorageStatus {
            total_bytes: 0,
            snapshot_count: 0,
            base_path: default_cache_dir().to_string_lossy().into_owned(),
        };
        for store in Self::cache_stores()? {
            let status = store.status(source_id)?;
            total.total_bytes += status.total_bytes;
            total.snapshot_count += status.snapshot_count;
        }
        Ok(total)
    }
}
