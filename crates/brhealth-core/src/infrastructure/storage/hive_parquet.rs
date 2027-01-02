// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Armazenamento colunar particionado no formato Apache Hive-Parquet com suporte a Time-Travel.
//!
//! Implementa versionamento imutável de dados analíticos com linhagem auditável,
//! permitindo leituras históricas determinísticas (`as_of_snapshot`).

use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use arrow::record_batch::RecordBatch;
use chrono::{DateTime, Utc};
use parquet::arrow::ArrowWriter;
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use parquet::basic::{Compression, ZstdLevel};
use parquet::file::properties::WriterProperties;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::ports::outbound::PortError;
use crate::domain::provenance::compute_sha256;

/// Registro de snapshot particionado para time-travel e reprodutibilidade científica.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SnapshotRecord {
    /// Identificador universal único do snapshot.
    pub snapshot_id: Uuid,
    /// Identificador do conjunto de dados (ex: `"datasus.sih"`, `"datasus.sim"`).
    pub dataset_id: String,
    /// Unidade Federativa da partição (ex: `"AC"`, `"SP"`).
    pub uf: String,
    /// Ano de competência da partição.
    pub year: i32,
    /// Mês de competência da partição (1..=12), ou `None` para fontes anuais/consolidadas.
    #[serde(default)]
    pub month: Option<u8>,
    /// Hash determinístico curto (8 hex) dos `extra_filters`, ou `None` quando sem filtros extras.
    #[serde(default)]
    pub filter_hash: Option<String>,
    /// Carimbo temporal UTC no momento da gravação.
    pub created_at: DateTime<Utc>,
    /// Quantidade de registros tabulares no lote.
    pub num_rows: usize,
    /// Caminho relativo do arquivo Parquet.
    pub file_path: String,
    /// Hash criptográfico SHA-256 do arquivo Parquet gerado.
    pub sha256_parquet: String,
}

/// Calcula um hash determinístico curto (8 dígitos hexadecimais) para um conjunto de filtros extras.
///
/// Retorna `None` quando `extra_filters` é `None` ou vazio, garantindo que consultas sem filtros
/// usem a partição `filters=default`.
#[must_use]
pub fn compute_filters_hash(extra_filters: Option<&HashMap<String, String>>) -> Option<String> {
    let filters = extra_filters?;
    if filters.is_empty() {
        return None;
    }

    let ordered: BTreeMap<&str, &str> = filters
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();

    let mut canonical = String::new();
    for (k, v) in ordered {
        canonical.push_str(k);
        canonical.push('=');
        canonical.push_str(v);
        canonical.push('\n');
    }

    let full_hex = compute_sha256(canonical.as_bytes());
    Some(full_hex.chars().take(8).collect())
}

/// Catálogo de snapshots persistido no diretório `_metadata/snapshots.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SnapshotCatalog {
    pub snapshots: Vec<SnapshotRecord>,
}

/// Adaptador de infraestrutura para armazenamento colunar Hive-Parquet.
pub struct HiveParquetStore {
    base_dir: PathBuf,
    lock: RwLock<()>,
}

impl HiveParquetStore {
    /// Cria uma nova instância apontando para o diretório base do data lakehouse local.
    pub fn new<P: AsRef<Path>>(base_dir: P) -> Result<Self, PortError> {
        let base_path = base_dir.as_ref().to_path_buf();
        fs::create_dir_all(&base_path).map_err(PortError::IoError)?;
        Ok(Self {
            base_dir: base_path,
            lock: RwLock::new(()),
        })
    }

    /// Grava um `RecordBatch` Apache Arrow em partição Hive completa (com mês e filtros) e novo snapshot imutável.
    ///
    /// O caminho gerado obedece à convenção Hive livre de colisões:
    /// `{base_dir}/{dataset_id}/uf={uf}/year={year}/month={MM|ALL}/filters={hex8|default}/snapshot={snapshot_id}/data.parquet`
    pub fn save_batch_partitioned(
        &self,
        dataset_id: &str,
        uf: &str,
        year: i32,
        month: Option<u8>,
        extra_filters: Option<&HashMap<String, String>>,
        batch: &RecordBatch,
    ) -> Result<SnapshotRecord, PortError> {
        let _guard = self.lock.write().map_err(|_| {
            PortError::CacheError("Falha de concorrência no HiveParquetStore".into())
        })?;

        let snapshot_id = Uuid::new_v4();
        let filter_hash = compute_filters_hash(extra_filters);
        let month_part = match month {
            Some(m) => format!("month={m:02}"),
            None => "month=ALL".to_string(),
        };
        let filter_part = match filter_hash.as_deref() {
            Some(h) => format!("filters={h}"),
            None => "filters=default".to_string(),
        };

        let relative_dir = PathBuf::from(dataset_id)
            .join(format!("uf={}", uf.to_uppercase()))
            .join(format!("year={year}"))
            .join(month_part)
            .join(filter_part)
            .join(format!("snapshot={snapshot_id}"));

        let full_dir = self.base_dir.join(&relative_dir);
        fs::create_dir_all(&full_dir).map_err(PortError::IoError)?;

        let relative_file = relative_dir.join("data.parquet");
        let full_file = self.base_dir.join(&relative_file);

        // Escrever arquivo Parquet com Apache ArrowWriter
        {
            let file = File::create(&full_file).map_err(PortError::IoError)?;
            let properties = WriterProperties::builder()
                .set_compression(Compression::ZSTD(ZstdLevel::default()))
                .build();
            let mut writer = ArrowWriter::try_new(file, batch.schema(), Some(properties))
                .map_err(|e| PortError::TabularDecodeError(e.to_string()))?;
            writer
                .write(batch)
                .map_err(|e| PortError::TabularDecodeError(e.to_string()))?;
            writer
                .close()
                .map_err(|e| PortError::TabularDecodeError(e.to_string()))?;
        }

        // Calcular SHA-256 do arquivo gravado
        let file_bytes = fs::read(&full_file).map_err(PortError::IoError)?;
        let sha256_parquet = compute_sha256(&file_bytes);

        let record = SnapshotRecord {
            snapshot_id,
            dataset_id: dataset_id.to_string(),
            uf: uf.to_uppercase(),
            year,
            month,
            filter_hash,
            created_at: Utc::now(),
            num_rows: batch.num_rows(),
            file_path: relative_file.to_string_lossy().to_string(),
            sha256_parquet,
        };

        // Atualizar catálogo de snapshots
        self.append_to_catalog(dataset_id, &record)?;

        Ok(record)
    }

    /// Grava um `RecordBatch` Apache Arrow em partição Hive anual sem filtros extras (atalho de conveniência).
    pub fn save_batch(
        &self,
        dataset_id: &str,
        uf: &str,
        year: i32,
        batch: &RecordBatch,
    ) -> Result<SnapshotRecord, PortError> {
        self.save_batch_partitioned(dataset_id, uf, year, None, None, batch)
    }

    /// Lê diretamente o `RecordBatch` associado a um `snapshot_id` específico.
    pub fn read_snapshot(
        &self,
        dataset_id: &str,
        snapshot_id: Uuid,
    ) -> Result<RecordBatch, PortError> {
        let catalog = self.load_catalog(dataset_id)?;
        let record = catalog
            .snapshots
            .iter()
            .find(|s| s.snapshot_id == snapshot_id)
            .ok_or_else(|| {
                PortError::ResourceNotFound(format!("Snapshot {snapshot_id} não encontrado"))
            })?;

        let full_file = self.base_dir.join(&record.file_path);
        let bytes = fs::read(&full_file).map_err(PortError::IoError)?;
        if compute_sha256(&bytes) != record.sha256_parquet {
            return Err(PortError::CacheError(format!(
                "A cópia local {} foi alterada depois de gravada",
                full_file.display()
            )));
        }

        let builder = ParquetRecordBatchReaderBuilder::try_new(bytes::Bytes::from(bytes))
            .map_err(|e| PortError::TabularDecodeError(e.to_string()))?;
        let schema = builder.schema().clone();
        let reader = builder
            .build()
            .map_err(|e| PortError::TabularDecodeError(e.to_string()))?;

        // O leitor entrega lotes de 1.024 linhas: é preciso juntar todos
        let batches = reader
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| PortError::TabularDecodeError(e.to_string()))?;

        arrow::compute::concat_batches(&schema, &batches)
            .map_err(|e| PortError::TabularDecodeError(e.to_string()))
    }

    /// Registro da cópia mais recente da partição criada até `as_of`, sem ler os dados.
    pub fn find_as_of(
        &self,
        dataset_id: &str,
        uf: &str,
        year: i32,
        month: Option<u8>,
        extra_filters: Option<&HashMap<String, String>>,
        as_of: DateTime<Utc>,
    ) -> Result<Option<SnapshotRecord>, PortError> {
        let uf = uf.to_uppercase();
        let filter_hash = compute_filters_hash(extra_filters);
        Ok(self
            .load_catalog(dataset_id)?
            .snapshots
            .into_iter()
            .filter(|s| {
                s.uf == uf
                    && s.year == year
                    && s.month == month
                    && s.filter_hash == filter_hash
                    && s.created_at <= as_of
            })
            .max_by_key(|s| s.created_at))
    }

    /// Lê a cópia mais recente da partição (`uf`, `year`, `month`, `extra_filters`) até `as_of`.
    pub fn read_as_of_partitioned(
        &self,
        dataset_id: &str,
        uf: &str,
        year: i32,
        month: Option<u8>,
        extra_filters: Option<&HashMap<String, String>>,
        as_of: DateTime<Utc>,
    ) -> Result<Option<RecordBatch>, PortError> {
        self.find_as_of(dataset_id, uf, year, month, extra_filters, as_of)?
            .map(|record| self.read_snapshot(dataset_id, record.snapshot_id))
            .transpose()
    }

    /// Lê a versão mais recente dos dados anuais sem filtros extras até o momento temporal `as_of` (atalho de conveniência).
    pub fn read_as_of(
        &self,
        dataset_id: &str,
        uf: &str,
        year: i32,
        as_of: DateTime<Utc>,
    ) -> Result<Option<RecordBatch>, PortError> {
        self.read_as_of_partitioned(dataset_id, uf, year, None, None, as_of)
    }

    /// Lista todos os snapshots registrados para o conjunto de dados especificado.
    pub fn list_snapshots(&self, dataset_id: &str) -> Result<Vec<SnapshotRecord>, PortError> {
        let catalog = self.load_catalog(dataset_id)?;
        Ok(catalog.snapshots)
    }

    /// Cópia mais recente de cada partição de uma base, com o caminho completo do Parquet.
    ///
    /// Serve para abrir o cache em outra ferramenta (Polars, DuckDB, Arrow) sem carregá-lo inteiro.
    pub fn latest_files(
        &self,
        dataset_id: &str,
    ) -> Result<Vec<(SnapshotRecord, PathBuf)>, PortError> {
        let mut latest = BTreeMap::new();
        for record in self.load_catalog(dataset_id)?.snapshots {
            let partition = (
                record.uf.clone(),
                record.year,
                record.month,
                record.filter_hash.clone(),
            );
            let newer = latest
                .get(&partition)
                .is_none_or(|kept: &SnapshotRecord| kept.created_at <= record.created_at);
            if newer {
                latest.insert(partition, record);
            }
        }
        Ok(latest
            .into_values()
            .map(|record| {
                let path = self.base_dir.join(&record.file_path);
                (record, path)
            })
            .filter(|(_, path)| path.is_file())
            .collect())
    }

    /// Bases gravadas aqui: pastas que têm o catálogo do BRHealth. Outras pastas são ignoradas.
    fn dataset_ids(&self) -> Result<Vec<String>, PortError> {
        if !self.base_dir.exists() {
            return Ok(Vec::new());
        }
        let mut ids = Vec::new();
        for entry in fs::read_dir(&self.base_dir).map_err(PortError::IoError)? {
            let entry = entry.map_err(PortError::IoError)?;
            if let Ok(id) = entry.file_name().into_string()
                && self.catalog_path(&id).is_file()
            {
                ids.push(id);
            }
        }
        Ok(ids)
    }

    /// Remove as bases gravadas pelo BRHealth, ou só `dataset_id`. Retorna quantas removeu.
    pub fn clear(&self, dataset_id: Option<&str>) -> Result<usize, PortError> {
        let _guard = self.lock.write().map_err(|_| {
            PortError::CacheError("Falha de concorrência ao limpar HiveParquetStore".into())
        })?;

        let mut removed = 0;
        for id in self.dataset_ids()? {
            if dataset_id.is_none_or(|wanted| wanted == id) {
                fs::remove_dir_all(self.base_dir.join(&id)).map_err(PortError::IoError)?;
                removed += 1;
            }
        }
        Ok(removed)
    }

    /// Remove snapshots com data de criação estritamente anterior a `cutoff`.
    /// Exclui os arquivos Parquet associados do disco e atualiza os catálogos `snapshots.json`.
    /// Retorna a contagem de snapshots removidos.
    pub fn clear_older_than(&self, cutoff: DateTime<Utc>) -> Result<usize, PortError> {
        let _guard = self.lock.write().map_err(|_| {
            PortError::CacheError("Falha de concorrência ao expirar HiveParquetStore".into())
        })?;

        let mut total_purged = 0;
        for dataset_id in self.dataset_ids()? {
            let _between_processes = self.lock_catalog(&dataset_id)?;
            let mut catalog = self.load_catalog(&dataset_id)?;
            let original_count = catalog.snapshots.len();

            let mut retained = Vec::with_capacity(original_count);
            for snap in catalog.snapshots {
                if snap.created_at < cutoff {
                    // Remover arquivo Parquet físico
                    let full_parquet = self.base_dir.join(&snap.file_path);
                    if full_parquet.exists() {
                        let _ = fs::remove_file(&full_parquet);
                        // Tentar remover diretório snapshot vazio pai
                        if let Some(parent) = full_parquet.parent() {
                            let _ = fs::remove_dir(parent);
                        }
                    }
                    total_purged += 1;
                } else {
                    retained.push(snap);
                }
            }

            if retained.len() != original_count {
                catalog.snapshots = retained;
                self.write_catalog(&dataset_id, &catalog)?;
            }
        }

        Ok(total_purged)
    }

    /// Calcula estatísticas do cache: total de bytes em disco e contagem total de snapshots.
    pub fn status(&self, dataset_id: Option<&str>) -> Result<CacheStorageStatus, PortError> {
        let mut total_bytes = 0u64;
        let mut snapshot_count = 0usize;

        fn dir_size(path: &Path, bytes: &mut u64) -> std::io::Result<()> {
            if path.is_dir() {
                for entry in fs::read_dir(path)? {
                    let entry = entry?;
                    let p = entry.path();
                    if p.is_dir() {
                        dir_size(&p, bytes)?;
                    } else if p.is_file() {
                        *bytes += entry.metadata()?.len();
                    }
                }
            }
            Ok(())
        }

        for id in self.dataset_ids()? {
            if dataset_id.is_none_or(|wanted| wanted == id) {
                dir_size(&self.base_dir.join(&id), &mut total_bytes).map_err(PortError::IoError)?;
                snapshot_count += self.load_catalog(&id)?.snapshots.len();
            }
        }

        Ok(CacheStorageStatus {
            total_bytes,
            snapshot_count,
            base_path: self.base_dir.to_string_lossy().to_string(),
        })
    }

    fn catalog_path(&self, dataset_id: &str) -> PathBuf {
        self.base_dir
            .join(dataset_id)
            .join("_metadata")
            .join("snapshots.json")
    }

    fn load_catalog(&self, dataset_id: &str) -> Result<SnapshotCatalog, PortError> {
        let path = self.catalog_path(dataset_id);
        if !path.exists() {
            return Ok(SnapshotCatalog::default());
        }

        let content = fs::read_to_string(&path).map_err(PortError::IoError)?;
        serde_json::from_str(&content).map_err(|e| {
            PortError::TabularDecodeError(format!("Erro ao desserializar catálogo: {e}"))
        })
    }

    fn append_to_catalog(
        &self,
        dataset_id: &str,
        record: &SnapshotRecord,
    ) -> Result<(), PortError> {
        let _between_processes = self.lock_catalog(dataset_id)?;
        let mut catalog = self.load_catalog(dataset_id)?;
        catalog.snapshots.push(record.clone());
        self.write_catalog(dataset_id, &catalog)
    }

    /// Trava o catálogo entre processos: dois programas podem gravar a mesma base ao mesmo tempo.
    /// A trava se solta quando o arquivo devolvido sai de escopo.
    fn lock_catalog(&self, dataset_id: &str) -> Result<File, PortError> {
        let path = self.catalog_path(dataset_id).with_extension("lock");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(PortError::IoError)?;
        }
        let file = File::create(path).map_err(PortError::IoError)?;
        file.lock().map_err(PortError::IoError)?;
        Ok(file)
    }

    /// Troca o catálogo de uma vez, para que ninguém o leia pela metade.
    fn write_catalog(&self, dataset_id: &str, catalog: &SnapshotCatalog) -> Result<(), PortError> {
        let path = self.catalog_path(dataset_id);
        let temporary = path.with_extension("tmp");
        let serialized = serde_json::to_string_pretty(catalog)
            .map_err(|e| PortError::TabularDecodeError(e.to_string()))?;
        fs::write(&temporary, serialized).map_err(PortError::IoError)?;
        fs::rename(&temporary, &path).map_err(PortError::IoError)
    }
}

/// Sumário das estatísticas do cache Hive-Parquet.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CacheStorageStatus {
    /// Tamanho total ocupado no disco em bytes.
    pub total_bytes: u64,
    /// Total de snapshots registrados.
    pub snapshot_count: usize,
    /// Caminho base do diretório de cache.
    pub base_path: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::{StringArray, UInt32Array};
    use arrow::datatypes::{DataType, Field, Schema};
    use std::sync::Arc;
    use tempfile::tempdir;

    fn create_sample_batch() -> RecordBatch {
        let names = Arc::new(StringArray::from(vec!["Acre", "Rio Branco"]));
        let codes = Arc::new(UInt32Array::from(vec![12, 1200401]));
        let schema = Arc::new(Schema::new(vec![
            Field::new("name", DataType::Utf8, false),
            Field::new("ibge_code", DataType::UInt32, false),
        ]));
        RecordBatch::try_new(schema, vec![names, codes]).unwrap()
    }

    #[test]
    fn test_concurrent_stores_keep_every_record() {
        let dir = tempdir().unwrap();
        let batch = create_sample_batch();
        std::thread::scope(|scope| {
            for year in 2000..2012 {
                let (path, batch) = (dir.path(), &batch);
                // Um store por thread, como se fossem programas diferentes
                scope.spawn(move || {
                    let store = HiveParquetStore::new(path).unwrap();
                    store.save_batch("fonte", "AC", year, batch).unwrap();
                });
            }
        });
        let store = HiveParquetStore::new(dir.path()).unwrap();
        assert_eq!(store.list_snapshots("fonte").unwrap().len(), 12);

        // Nova cópia da mesma partição: só a mais recente é listada
        let newest = store.save_batch("fonte", "AC", 2000, &batch).unwrap();
        let files = store.latest_files("fonte").unwrap();
        assert_eq!(files.len(), 12);
        assert!(
            files
                .iter()
                .any(|(r, _)| r.snapshot_id == newest.snapshot_id)
        );
        assert!(files.iter().all(|(_, path)| path.is_file()));
    }

    #[test]
    fn test_read_returns_every_row_of_large_batches() {
        let dir = tempfile::tempdir().unwrap();
        let store = HiveParquetStore::new(dir.path()).unwrap();
        let schema = arrow::datatypes::Schema::new(vec![arrow::datatypes::Field::new(
            "n",
            arrow::datatypes::DataType::Int64,
            false,
        )]);
        let batch = RecordBatch::try_new(
            std::sync::Arc::new(schema),
            vec![std::sync::Arc::new(
                arrow::array::Int64Array::from_iter_values(0..5000),
            )],
        )
        .unwrap();
        store.save_batch("datasus.sim", "AC", 2022, &batch).unwrap();
        let read = store
            .read_as_of("datasus.sim", "AC", 2022, Utc::now())
            .unwrap()
            .unwrap();
        assert_eq!(read, batch);
    }

    #[test]
    fn test_hive_parquet_save_and_time_travel() {
        let temp = tempdir().unwrap();
        let store = HiveParquetStore::new(temp.path()).unwrap();

        let batch1 = create_sample_batch();
        let record1 = store
            .save_batch("datasus.sim", "AC", 2022, &batch1)
            .unwrap();
        assert_eq!(record1.num_rows, 2);
        assert_eq!(record1.sha256_parquet.len(), 64);

        // Ler snapshot específico por UUID
        let retrieved = store
            .read_snapshot("datasus.sim", record1.snapshot_id)
            .unwrap();
        assert_eq!(retrieved.num_rows(), 2);
        assert_eq!(retrieved.num_columns(), 2);

        // Time travel as of futuro -> encontra record1
        let future = Utc::now() + chrono::Duration::hours(1);
        let found = store.read_as_of("datasus.sim", "AC", 2022, future).unwrap();
        assert!(found.is_some());

        // Time travel as of passado distante -> não encontra
        let past = Utc::now() - chrono::Duration::hours(1);
        let not_found = store.read_as_of("datasus.sim", "AC", 2022, past).unwrap();
        assert!(not_found.is_none());

        // Listar snapshots
        let all = store.list_snapshots("datasus.sim").unwrap();
        assert_eq!(all.len(), 1);
    }

    #[test]
    fn test_hive_parquet_clear_and_expiration() {
        let temp = tempdir().unwrap();
        let store = HiveParquetStore::new(temp.path()).unwrap();

        let batch = create_sample_batch();
        store.save_batch("datasus.sih", "SP", 2023, &batch).unwrap();
        store.save_batch("datasus.sim", "RJ", 2023, &batch).unwrap();

        let status = store.status(None).unwrap();
        assert_eq!(status.snapshot_count, 2);
        assert!(status.total_bytes > 0);

        // Limpeza de uma única fonte
        let removed_sih = store.clear(Some("datasus.sih")).unwrap();
        assert_eq!(removed_sih, 1);

        let status_after_sih = store.status(None).unwrap();
        assert_eq!(status_after_sih.snapshot_count, 1);

        // Limpeza total
        let removed_all = store.clear(None).unwrap();
        assert!(removed_all >= 1);

        let status_empty = store.status(None).unwrap();
        assert_eq!(status_empty.snapshot_count, 0);
    }

    #[test]
    fn test_hive_parquet_monthly_and_filter_isolation_no_collision() {
        let temp = tempdir().unwrap();
        let store = HiveParquetStore::new(temp.path()).unwrap();

        let schema = Arc::new(Schema::new(vec![
            Field::new("label", DataType::Utf8, false),
            Field::new("val", DataType::UInt32, false),
        ]));
        let batch_jan = RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(StringArray::from(vec!["JAN"])),
                Arc::new(UInt32Array::from(vec![1])),
            ],
        )
        .unwrap();
        let batch_feb = RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(StringArray::from(vec!["FEB"])),
                Arc::new(UInt32Array::from(vec![2])),
            ],
        )
        .unwrap();
        let batch_deng = RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(StringArray::from(vec!["DENG"])),
                Arc::new(UInt32Array::from(vec![10])),
            ],
        )
        .unwrap();
        let batch_chik = RecordBatch::try_new(
            schema,
            vec![
                Arc::new(StringArray::from(vec!["CHIK"])),
                Arc::new(UInt32Array::from(vec![20])),
            ],
        )
        .unwrap();

        let snap_jan = store
            .save_batch_partitioned("datasus.sih", "SP", 2023, Some(1), None, &batch_jan)
            .unwrap();
        let snap_feb = store
            .save_batch_partitioned("datasus.sih", "SP", 2023, Some(2), None, &batch_feb)
            .unwrap();

        assert!(snap_jan.file_path.contains("month=01"));
        assert!(snap_feb.file_path.contains("month=02"));

        let now = Utc::now() + chrono::Duration::seconds(5);
        let read_jan = store
            .read_as_of_partitioned("datasus.sih", "SP", 2023, Some(1), None, now)
            .unwrap()
            .unwrap();
        let read_feb = store
            .read_as_of_partitioned("datasus.sih", "SP", 2023, Some(2), None, now)
            .unwrap()
            .unwrap();
        let read_mar = store
            .read_as_of_partitioned("datasus.sih", "SP", 2023, Some(3), None, now)
            .unwrap();

        assert_eq!(
            read_jan
                .column(0)
                .as_any()
                .downcast_ref::<StringArray>()
                .unwrap()
                .value(0),
            "JAN"
        );
        assert_eq!(
            read_feb
                .column(0)
                .as_any()
                .downcast_ref::<StringArray>()
                .unwrap()
                .value(0),
            "FEB"
        );
        assert!(read_mar.is_none());

        // Isolamento por extra_filters (ex: SINAN disease=DENG vs disease=CHIK)
        let mut f_deng = HashMap::new();
        f_deng.insert("disease".to_string(), "DENG".to_string());
        let mut f_chik = HashMap::new();
        f_chik.insert("disease".to_string(), "CHIK".to_string());

        let snap_deng = store
            .save_batch_partitioned(
                "datasus.sinan",
                "SP",
                2023,
                None,
                Some(&f_deng),
                &batch_deng,
            )
            .unwrap();
        let snap_chik = store
            .save_batch_partitioned(
                "datasus.sinan",
                "SP",
                2023,
                None,
                Some(&f_chik),
                &batch_chik,
            )
            .unwrap();

        assert_ne!(snap_deng.filter_hash, snap_chik.filter_hash);

        let read_deng = store
            .read_as_of_partitioned("datasus.sinan", "SP", 2023, None, Some(&f_deng), now)
            .unwrap()
            .unwrap();
        let read_chik = store
            .read_as_of_partitioned("datasus.sinan", "SP", 2023, None, Some(&f_chik), now)
            .unwrap()
            .unwrap();

        assert_eq!(
            read_deng
                .column(0)
                .as_any()
                .downcast_ref::<StringArray>()
                .unwrap()
                .value(0),
            "DENG"
        );
        assert_eq!(
            read_chik
                .column(0)
                .as_any()
                .downcast_ref::<StringArray>()
                .unwrap()
                .value(0),
            "CHIK"
        );
    }
    #[test]
    fn test_clear_only_removes_brhealth_datasets() {
        let root = tempdir().unwrap();
        let base = root.path().join("cache");
        let store = HiveParquetStore::new(&base).unwrap();
        fs::create_dir_all(base.join("fotos")).unwrap();
        fs::write(base.join("fotos/a.txt"), "x").unwrap();
        fs::write(root.path().join("fora.txt"), "x").unwrap();
        for id in ["datasus.sim", "datasus.sih"] {
            let catalog = store.catalog_path(id);
            fs::create_dir_all(catalog.parent().unwrap()).unwrap();
            fs::write(catalog, r#"{"dataset_id":"x","snapshots":[]}"#).unwrap();
        }

        assert_eq!(store.clear(Some("..")).unwrap(), 0);
        assert_eq!(store.clear(Some("datasus.sim")).unwrap(), 1);
        assert!(base.join("datasus.sih").exists());
        assert_eq!(store.clear(None).unwrap(), 1);
        assert!(base.join("fotos/a.txt").exists());
        assert!(root.path().join("fora.txt").exists());
    }
}
