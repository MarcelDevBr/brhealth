// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Transporte que anota o que cada `.dbc` ou `.dbf` declara ter: registros e colunas.

use std::io::Read;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use crate::decoders::dbf::header::DbfHeader;
use crate::domain::integrity::RawFileProfile;
use crate::domain::ports::outbound::{PortError, TransportPort};

/// Envolve um transporte e guarda o cabeçalho das tabelas do DATASUS que passam por ele.
pub struct InspectingTransport {
    inner: Arc<dyn TransportPort>,
    files: Mutex<Vec<RawFileProfile>>,
}

impl InspectingTransport {
    /// Cria um inspetor sobre o transporte informado.
    #[must_use]
    pub fn new(inner: Arc<dyn TransportPort>) -> Self {
        Self {
            inner,
            files: Mutex::default(),
        }
    }

    /// Tabelas vistas até agora, em ordem de nome.
    #[must_use]
    pub fn files(&self) -> Vec<RawFileProfile> {
        let mut files = self.files.lock().map(|f| f.clone()).unwrap_or_default();
        files.sort_by(|a, b| a.file.cmp(&b.file));
        files
    }
}

/// O cabeçalho do `.dbc` é o do DBF, sem compressão, com outro byte no lugar do terminador.
fn describe(uri: &str, bytes: &[u8]) -> Option<RawFileProfile> {
    let file = uri.rsplit('/').next()?;
    let extension = file.rsplit('.').next()?.to_ascii_lowercase();
    if !matches!(extension.as_str(), "dbc" | "dbf") {
        return None;
    }
    let size = usize::from(u16::from_le_bytes([*bytes.get(8)?, *bytes.get(9)?]));
    let mut header = bytes.get(..size)?.to_vec();
    *header.last_mut()? = 0x0D;
    let header = DbfHeader::parse(&header).ok()?;
    Some(RawFileProfile {
        file: file.to_string(),
        records: header.records_count,
        columns: header.fields.into_iter().map(|field| field.name).collect(),
    })
}

#[async_trait]
impl TransportPort for InspectingTransport {
    async fn fetch_bytes(&self, uri: &str) -> Result<Vec<u8>, PortError> {
        let bytes = self.inner.fetch_bytes(uri).await?;
        if let (Some(file), Ok(mut files)) = (describe(uri, &bytes), self.files.lock()) {
            files.push(file);
        }
        Ok(bytes)
    }

    async fn fetch_stream(&self, uri: &str) -> Result<Box<dyn Read + Send>, PortError> {
        self.inner.fetch_stream(uri).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::transport::MockTransport;

    #[tokio::test]
    async fn test_describes_datasus_tables_only() {
        let dbc = include_bytes!("../../../tests/fixtures/fontes/RDAC2201.dbc");
        let mock = MockTransport::new();
        for uri in ["ftp://x/RDAC2201.dbc", "https://x/dados.json"] {
            mock.register_response(uri, dbc.to_vec());
        }
        mock.register_response("ftp://x/quebrado.dbc", vec![1; 9]);
        let transport = InspectingTransport::new(Arc::new(mock));
        for uri in [
            "ftp://x/quebrado.dbc",
            "https://x/dados.json",
            "ftp://x/RDAC2201.dbc",
        ] {
            transport.fetch_bytes(uri).await.unwrap();
        }
        let files = transport.files();
        assert_eq!(files.len(), 1);
        assert_eq!((files[0].records, files[0].columns.len()), (3977, 113));
    }
}
