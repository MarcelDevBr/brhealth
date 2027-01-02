// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Transporte que registra cada arquivo baixado, com hash, tamanho e horário.

use std::io::{IsTerminal, Read, Write};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::Utc;
use sha2::{Digest, Sha256};

use crate::domain::ports::outbound::{PortError, TransportPort};
use crate::domain::provenance::{SourceFile, compute_sha256};

/// Sobra máxima lida após o fim da leitura para completar o hash de um arquivo.
const MAX_TAIL: u64 = 4 * 1024 * 1024;

type Log = Arc<Mutex<Vec<SourceFile>>>;

/// Linha de andamento no terminal, apagada no fim. Fora de um terminal, não escreve nada.
struct Progress {
    enabled: bool,
    /// Arquivos concluídos e bytes recebidos
    totals: Mutex<(usize, u64)>,
}

impl Progress {
    fn new() -> Self {
        Self {
            enabled: std::io::stderr().is_terminal(),
            totals: Mutex::new((0, 0)),
        }
    }

    fn add(&self, files: usize, bytes: u64, uri: &str) {
        if !self.enabled {
            return;
        }
        if let Ok(mut totals) = self.totals.lock() {
            totals.0 += files;
            totals.1 += bytes;
            let name = uri.rsplit('/').next().unwrap_or(uri);
            let name: String = name.chars().take(40).collect();
            let _ = write!(
                std::io::stderr(),
                "\r\x1b[2K↓ {} arquivo(s), {:.1} MB · {name}",
                totals.0,
                totals.1 as f64 / 1e6
            );
        }
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        if self.enabled {
            let _ = write!(std::io::stderr(), "\r\x1b[2K");
        }
    }
}

/// Envolve um transporte e anota a procedência de tudo o que passa por ele.
///
/// Cada consulta usa o próprio registrador, para que o manifesto cite só os arquivos dela.
pub struct RecordingTransport {
    inner: Arc<dyn TransportPort>,
    log: Log,
    progress: Arc<Progress>,
}

impl RecordingTransport {
    /// Cria um registrador sobre o transporte informado.
    #[must_use]
    pub fn new(inner: Arc<dyn TransportPort>) -> Self {
        Self {
            inner,
            log: Log::default(),
            progress: Arc::new(Progress::new()),
        }
    }

    /// Arquivos baixados até agora, na ordem em que terminaram.
    #[must_use]
    pub fn files(&self) -> Vec<SourceFile> {
        self.log.lock().map(|log| log.clone()).unwrap_or_default()
    }
}

fn record(log: &Log, file: SourceFile) {
    if let Ok(mut log) = log.lock() {
        log.push(file);
    }
}

#[async_trait]
impl TransportPort for RecordingTransport {
    async fn fetch_bytes(&self, uri: &str) -> Result<Vec<u8>, PortError> {
        self.progress.add(0, 0, uri);
        let bytes = self.inner.fetch_bytes(uri).await?;
        self.progress.add(1, bytes.len() as u64, uri);
        record(
            &self.log,
            SourceFile {
                uri: uri.to_string(),
                sha256: Some(compute_sha256(&bytes)),
                size_bytes: bytes.len() as u64,
                retrieved_at: Utc::now(),
            },
        );
        Ok(bytes)
    }

    async fn fetch_stream(&self, uri: &str) -> Result<Box<dyn Read + Send>, PortError> {
        Ok(Box::new(HashingReader {
            inner: self.inner.fetch_stream(uri).await?,
            hasher: Sha256::new(),
            uri: uri.to_string(),
            size: 0,
            unreported: 0,
            progress: self.progress.clone(),
            finished: false,
            failed: false,
            log: self.log.clone(),
        }))
    }
}

/// Calcula o hash enquanto os dados são lidos e o registra quando a leitura termina.
struct HashingReader {
    inner: Box<dyn Read + Send>,
    hasher: Sha256,
    uri: String,
    size: u64,
    unreported: u64,
    progress: Arc<Progress>,
    finished: bool,
    failed: bool,
    log: Log,
}

impl Read for HashingReader {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let count = self
            .inner
            .read(buffer)
            .inspect_err(|_| self.failed = true)?;
        self.hasher.update(&buffer[..count]);
        self.size += count as u64;
        self.unreported += count as u64;
        if self.unreported >= 1 << 20 {
            self.progress
                .add(0, std::mem::take(&mut self.unreported), &self.uri);
        }
        self.finished |= count == 0 && !buffer.is_empty();
        Ok(count)
    }
}

impl Drop for HashingReader {
    /// Quem lê um ZIP ou só as primeiras linhas para antes do fim. Uma sobra pequena é lida para
    /// fechar o hash; se ainda faltar muito, o arquivo é registrado sem hash, e não com um errado.
    fn drop(&mut self) {
        if self.failed || (self.size == 0 && !self.finished) {
            return;
        }
        let limit = self.size + MAX_TAIL;
        let mut buffer = [0u8; 64 * 1024];
        while !self.finished && self.size < limit {
            if self.read(&mut buffer).is_err() {
                break;
            }
        }
        self.progress.add(1, self.unreported, &self.uri);
        let hash = format!("{:x}", self.hasher.finalize_reset());
        record(
            &self.log,
            SourceFile {
                uri: std::mem::take(&mut self.uri),
                sha256: self.finished.then_some(hash),
                size_bytes: self.size,
                retrieved_at: Utc::now(),
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::transport::MockTransport;

    async fn recorder(content: Vec<u8>) -> RecordingTransport {
        let mock = MockTransport::new();
        mock.register_response("ftp://x/a", content);
        RecordingTransport::new(Arc::new(mock))
    }

    #[tokio::test]
    async fn test_bytes_and_stream_have_the_hash_of_the_file() {
        let content = vec![7u8; 200_000];
        let transport = recorder(content.clone()).await;
        transport.fetch_bytes("ftp://x/a").await.unwrap();
        let mut reader = transport.fetch_stream("ftp://x/a").await.unwrap();
        // Lê só o começo: a sobra pequena entra no hash
        reader.read_exact(&mut [0u8; 10]).unwrap();
        drop(reader);
        assert!(transport.fetch_bytes("ftp://x/ausente").await.is_err());

        let files = transport.files();
        assert_eq!(files.len(), 2);
        for file in files {
            assert_eq!(file.sha256, Some(compute_sha256(&content)));
            assert_eq!(file.size_bytes, 200_000);
        }
    }

    #[tokio::test]
    async fn test_partial_read_of_a_large_file_has_no_hash() {
        let size = usize::try_from(MAX_TAIL).unwrap() * 2;
        let transport = recorder(vec![1u8; size]).await;
        let mut reader = transport.fetch_stream("ftp://x/a").await.unwrap();
        reader.read_exact(&mut [0u8; 10]).unwrap();
        drop(reader);
        assert_eq!(transport.files()[0].sha256, None);
    }
}
