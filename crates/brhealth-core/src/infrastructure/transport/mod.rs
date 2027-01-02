// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Adaptadores de transporte para download e leitura de dados brutos.

pub mod ftp;
pub mod health_check;
pub mod http;
pub mod inspecting;
pub mod recording;
mod stream;

pub use ftp::{AsyncFtpTransport, FtpClientConfig};
pub use health_check::{HealthReport, SourceHealthChecker, SourceHealthEntry, SourceStatus};
pub use http::{AsyncHttpTransport, HttpClientConfig};
pub use inspecting::InspectingTransport;
pub use recording::RecordingTransport;

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::sync::RwLock;

use async_trait::async_trait;

use crate::domain::ports::outbound::{PortError, TransportPort};

/// Cliente de transporte para o sistema de arquivos local (`file://` ou caminhos diretos).
#[derive(Debug, Default, Clone)]
pub struct FileTransport;

#[async_trait]
impl TransportPort for FileTransport {
    async fn fetch_bytes(&self, uri: &str) -> Result<Vec<u8>, PortError> {
        let path_str = uri.strip_prefix("file://").unwrap_or(uri);
        let path = Path::new(path_str);
        tokio::fs::read(path).await.map_err(|e| {
            PortError::TransportError(format!("Falha ao ler arquivo local em '{uri}': {e}"))
        })
    }

    async fn fetch_stream(&self, uri: &str) -> Result<Box<dyn Read + Send>, PortError> {
        let path = uri.strip_prefix("file://").unwrap_or(uri);
        let file = std::fs::File::open(path).map_err(|e| {
            PortError::TransportError(format!("Falha ao ler arquivo local em '{uri}': {e}"))
        })?;
        Ok(Box::new(file))
    }
}

/// Cliente de transporte simulado (Mock) em memória para testes unitários e reprodutibilidade.
#[derive(Debug, Default)]
pub struct MockTransport {
    responses: RwLock<HashMap<String, Vec<u8>>>,
}

impl MockTransport {
    /// Cria uma nova instância de MockTransport.
    #[must_use]
    pub fn new() -> Self {
        Self {
            responses: RwLock::new(HashMap::new()),
        }
    }

    /// Registra uma resposta simulada para uma URI específica.
    pub fn register_response(&self, uri: &str, data: Vec<u8>) {
        if let Ok(mut map) = self.responses.write() {
            map.insert(uri.to_string(), data);
        }
    }
}

#[async_trait]
impl TransportPort for MockTransport {
    async fn fetch_bytes(&self, uri: &str) -> Result<Vec<u8>, PortError> {
        let map = self.responses.read().map_err(|_| {
            PortError::TransportError("Falha de concorrência no MockTransport".into())
        })?;

        map.get(uri).cloned().ok_or_else(|| {
            PortError::ResourceNotFound(format!("Recurso não encontrado no MockTransport: {uri}"))
        })
    }
}

/// Roteador multiprotocolo de transporte que despacha requisições conforme o esquema da URI.
///
/// - `ftp://` $\to$ [`AsyncFtpTransport`]
/// - `http://` ou `https://` $\to$ [`AsyncHttpTransport`]
/// - `file://` ou caminho local sem esquema $\to$ [`FileTransport`]
/// - Esquemas desconhecidos (ex.: `s3://`, `gopher://`) retornam [`PortError::TransportError`].
#[derive(Debug, Clone)]
pub struct MultiProtocolTransport {
    ftp: AsyncFtpTransport,
    http: AsyncHttpTransport,
    file: FileTransport,
}

impl MultiProtocolTransport {
    /// Cria um roteador multiprotocolo com adaptadores explicitamente fornecidos.
    #[must_use]
    pub fn new(ftp: AsyncFtpTransport, http: AsyncHttpTransport, file: FileTransport) -> Self {
        Self { ftp, http, file }
    }

    /// Cria um roteador multiprotocolo com a configuração padrão de produção
    /// (FTP DATASUS, HTTP/HTTPS padrão e sistema de arquivos local).
    pub fn new_standard() -> Result<Self, PortError> {
        let ftp = AsyncFtpTransport::new_datasus();
        let http = AsyncHttpTransport::new_default()?;
        let file = FileTransport;
        Ok(Self::new(ftp, http, file))
    }
}

#[async_trait]
impl TransportPort for MultiProtocolTransport {
    async fn fetch_bytes(&self, uri: &str) -> Result<Vec<u8>, PortError> {
        if uri.starts_with("ftp://") {
            self.ftp.fetch_bytes(uri).await
        } else if uri.starts_with("http://") || uri.starts_with("https://") {
            self.http.fetch_bytes(uri).await
        } else if uri.starts_with("file://") || !uri.contains("://") {
            self.file.fetch_bytes(uri).await
        } else {
            Err(PortError::TransportError(format!(
                "Esquema de transporte não suportado na URI: '{uri}'"
            )))
        }
    }

    async fn fetch_stream(&self, uri: &str) -> Result<Box<dyn Read + Send>, PortError> {
        if uri.starts_with("ftp://") {
            self.ftp.fetch_stream(uri).await
        } else if uri.starts_with("http://") || uri.starts_with("https://") {
            self.http.fetch_stream(uri).await
        } else {
            self.file.fetch_stream(uri).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[tokio::test]
    async fn test_multi_protocol_routes_file_uri_and_local_path() {
        let dir = tempdir().unwrap();
        let file_path = dir.path().join("sample.bin");
        let payload = b"BRHealth-MultiProtocol-Test".to_vec();
        tokio::fs::write(&file_path, &payload).await.unwrap();

        let transport = MultiProtocolTransport::new_standard().unwrap();

        // Rota file://
        let file_uri = format!("file://{}", file_path.display());
        let fetched_uri = transport.fetch_bytes(&file_uri).await.unwrap();
        assert_eq!(fetched_uri, payload);

        // Rota caminho local direto
        let local_path = file_path.to_string_lossy().to_string();
        let fetched_local = transport.fetch_bytes(&local_path).await.unwrap();
        assert_eq!(fetched_local, payload);
    }

    #[tokio::test]
    async fn test_multi_protocol_rejects_unknown_scheme() {
        let transport = MultiProtocolTransport::new_standard().unwrap();
        let err = transport
            .fetch_bytes("gopher://example.org/datasus.dbc")
            .await
            .unwrap_err();
        match err {
            PortError::TransportError(msg) => {
                assert!(
                    msg.contains("não suportado") && msg.contains("gopher://"),
                    "Mensagem inesperada: {msg}"
                );
            }
            other => panic!("Esperado PortError::TransportError, obtido: {other:?}"),
        }
    }
}
