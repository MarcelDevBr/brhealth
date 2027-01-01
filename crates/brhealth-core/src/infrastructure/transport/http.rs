// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Cliente de transporte HTTP/HTTPS streaming Tokio para consumo de dados internacionais.
//!
//! Fornece download assíncrono para endpoints da OMS (WHO GHO Athena),
//! IHME (Global Burden of Disease), Copernicus ERA5 e WorldPop.

use std::io::Read;
use std::time::Duration;

use async_trait::async_trait;
use sha2::{Digest, Sha256};

use super::stream::channel;
use crate::domain::ports::outbound::{PortError, TransportPort};

/// Configuração do cliente HTTP.
#[derive(Debug, Clone)]
pub struct HttpClientConfig {
    /// Timeout máximo para resposta HTTP.
    /// Tempo limite de conexão e de espera por novos dados, não do download inteiro.
    pub timeout: Duration,
    /// User-Agent enviado nas requisições.
    pub user_agent: String,
    /// Número máximo de tentativas com retries e backoff exponencial.
    pub max_retries: usize,
}

impl Default for HttpClientConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(60),
            user_agent: format!("BRHealth/{} (Scientific Engine)", env!("CARGO_PKG_VERSION")),
            max_retries: 3,
        }
    }
}

/// Cliente de transporte HTTP assíncrono Tokio.
#[derive(Debug, Clone)]
pub struct AsyncHttpTransport {
    config: HttpClientConfig,
    client: reqwest::Client,
}

impl AsyncHttpTransport {
    /// Cria um novo cliente com a configuração fornecida.
    pub fn new(config: HttpClientConfig) -> Result<Self, PortError> {
        let client = reqwest::Client::builder()
            .connect_timeout(config.timeout)
            .read_timeout(config.timeout)
            .user_agent(&config.user_agent)
            .build()
            .map_err(|e| {
                PortError::TransportError(format!("Falha ao construir cliente HTTP: {e}"))
            })?;

        Ok(Self { config, client })
    }

    /// Cria um novo cliente com as configurações padrão.
    pub fn new_default() -> Result<Self, PortError> {
        Self::new(HttpClientConfig::default())
    }

    /// Executa o download de um recurso HTTP calculando simultaneamente o hash SHA-256 no voo.
    pub async fn fetch_with_sha256(&self, uri: &str) -> Result<(Vec<u8>, String), PortError> {
        let bytes = self.fetch_bytes(uri).await?;
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let hash = format!("{:x}", hasher.finalize());
        Ok((bytes, hash))
    }
}

impl AsyncHttpTransport {
    /// Faz o pedido a partir do byte `offset`, sem repetir em caso de falha.
    async fn request(&self, uri: &str, offset: u64) -> Result<reqwest::Response, PortError> {
        let mut request = self.client.get(uri);
        if offset > 0 {
            request = request.header(reqwest::header::RANGE, format!("bytes={offset}-"));
        }
        let response = request.send().await.map_err(|e| {
            PortError::TransportError(format!("Falha na requisição HTTP para '{uri}': {e}"))
        })?;
        let status = response.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Err(PortError::ResourceNotFound(uri.to_string()));
        }
        if !status.is_success() {
            return Err(PortError::TransportError(format!(
                "Servidor HTTP retornou status {status} para '{uri}'"
            )));
        }
        // Sem 206, o servidor recomeçou do zero e continuar duplicaria os dados
        if offset > 0 && status != reqwest::StatusCode::PARTIAL_CONTENT {
            return Err(PortError::TransportError(format!(
                "O servidor não permite retomar o download de '{uri}'"
            )));
        }
        Ok(response)
    }

    async fn request_with_retry(
        &self,
        uri: &str,
        offset: u64,
    ) -> Result<reqwest::Response, PortError> {
        let mut attempt = 0;
        loop {
            match self.request(uri, offset).await {
                Err(PortError::ResourceNotFound(missing)) => {
                    return Err(PortError::ResourceNotFound(missing));
                }
                Err(_) if attempt < self.config.max_retries => {
                    attempt += 1;
                    tokio::time::sleep(Duration::from_millis(100 * (1 << attempt))).await;
                }
                result => return result,
            }
        }
    }

    fn check_scheme(uri: &str) -> Result<(), PortError> {
        if uri.starts_with("http://") || uri.starts_with("https://") {
            return Ok(());
        }
        Err(PortError::TransportError(format!(
            "URI inválida para transporte HTTP: '{uri}'"
        )))
    }
}

#[async_trait]
impl TransportPort for AsyncHttpTransport {
    async fn fetch_bytes(&self, uri: &str) -> Result<Vec<u8>, PortError> {
        Self::check_scheme(uri)?;
        let mut attempt = 0;
        loop {
            let failure = match self.request_with_retry(uri, 0).await?.bytes().await {
                Ok(bytes) => return Ok(bytes.to_vec()),
                Err(e) => format!("Falha ao ler stream de resposta HTTP: {e}"),
            };
            if attempt == self.config.max_retries {
                return Err(PortError::TransportError(failure));
            }
            attempt += 1;
        }
    }

    async fn fetch_stream(&self, uri: &str) -> Result<Box<dyn Read + Send>, PortError> {
        Self::check_scheme(uri)?;
        let mut response = self.request_with_retry(uri, 0).await?;
        let (sender, reader) = channel();
        let (transport, uri) = (self.clone(), uri.to_string());
        tokio::spawn(async move {
            let mut received = 0u64;
            let mut resumes = 0;
            loop {
                match response.chunk().await {
                    Ok(None) => return,
                    Ok(Some(block)) => {
                        received += block.len() as u64;
                        if sender.send(Ok(block)).await.is_err() {
                            return;
                        }
                    }
                    Err(e) => {
                        resumes += 1;
                        let resumed = if resumes > transport.config.max_retries {
                            Err(PortError::TransportError(format!(
                                "Download de '{uri}' interrompido: {e}"
                            )))
                        } else {
                            transport.request_with_retry(&uri, received).await
                        };
                        match resumed {
                            Ok(next) => response = next,
                            Err(e) => {
                                let _ = sender.send(Err(std::io::Error::other(e))).await;
                                return;
                            }
                        }
                    }
                }
            }
        });
        Ok(Box::new(reader))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_invalid_http_uri_rejected() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let transport = AsyncHttpTransport::new_default().unwrap();
            let res = transport
                .fetch_bytes("ftp://ftp.datasus.gov.br/file.dbc")
                .await;
            assert!(res.is_err());
        });
    }

    #[test]
    fn test_client_config_defaults() {
        let config = HttpClientConfig::default();
        assert_eq!(config.max_retries, 3);
        assert!(config.user_agent.contains("BRHealth"));
    }
}
