// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Leitura de um arquivo `.dbc` ou `.dbf` do DATASUS que já está no computador.

use std::path::Path;

use arrow::record_batch::RecordBatch;
use chrono::Utc;

use crate::decoders::DbcDecompressor;
use crate::decoders::dbf::header::{DbfEncoding, DbfHeader};
use crate::decoders::dbf::reader::DbfStreamReader;
use crate::domain::ports::outbound::PortError;
use crate::domain::provenance::{FairManifest, PipelineStep, SourceProvenance, compute_sha256};

/// Tabela lida de um arquivo local.
#[derive(Debug, Clone)]
pub struct LocalTable {
    /// Dados, com os nomes de coluna e os códigos originais do arquivo
    pub batch: RecordBatch,
    /// Nome, tamanho e SHA-256 do arquivo lido
    pub manifest: FairManifest,
    /// O que o usuário precisa saber antes de usar os dados
    pub warnings: Vec<String>,
}

/// Lê um `.dbc` ou `.dbf` do DATASUS sem alterar nomes, códigos ou valores.
///
/// O formato é reconhecido pelo conteúdo, não pela extensão. Sem `columns`, lê todas as colunas;
/// sem `encoding`, usa a codificação declarada no arquivo. Registros marcados como excluídos no
/// DBF são ignorados, e textos vazios são nulos.
///
/// # Erros
///
/// - `PortError::IoError` se o arquivo não puder ser aberto;
/// - `PortError::TabularDecodeError` se não for uma tabela do DATASUS ou se um `.dbf` estiver incompleto;
/// - `PortError::DecompressionError` se o `.dbc` estiver corrompido;
/// - `PortError::ValidationError` se uma coluna pedida não existir.
pub fn read_local_table(
    path: &Path,
    columns: Option<&[&str]>,
    encoding: Option<DbfEncoding>,
) -> Result<LocalTable, PortError> {
    let bytes = std::fs::read(path).map_err(|e| {
        std::io::Error::new(
            e.kind(),
            format!("não foi possível abrir '{}': {e}", path.display()),
        )
    })?;
    let header = parse_header(&bytes)?;
    if let Some(columns) = columns {
        check_columns(&header, columns)?;
    }

    let mut reader = DbfStreamReader::new(columns, None).with_encoding(encoding);
    let compressed = is_compressed(&bytes[header.header_size..]);
    if compressed {
        DbcDecompressor::new()?.decompress_dbc_chunks(&bytes, &mut |chunk| reader.push(chunk))?;
    } else {
        reader.push(&bytes)?;
    }
    let table = reader.finish_with_report()?;

    let mut warnings = Vec::new();
    if table.missing_records > 0 {
        let message = format!(
            "o cabeçalho declara {} registros, e faltam {}",
            header.records_count, table.missing_records
        );
        // No .dbc, a descompressão chegou ao fim e o CRC-32 já foi conferido: a diferença é da
        // origem. O .dbf não tem como provar que está inteiro.
        if !compressed {
            return Err(PortError::TabularDecodeError(format!(
                "Arquivo .dbf incompleto: {message}. Baixe o arquivo de novo"
            )));
        }
        warnings.push(message);
    }
    warnings.extend(table.unreadable.iter().map(|(column, count)| {
        format!(
            "coluna {column}: {count} valores não correspondem ao tipo declarado e ficaram vazios"
        )
    }));

    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let manifest = FairManifest::new(
        vec![SourceProvenance {
            source_name: "local_file".into(),
            scope: name.clone(),
            // Só o nome: a pasta pode revelar dados pessoais quando o manifesto for publicado
            uri: format!("file:{}", name.replace(' ', "%20")),
            sha256_raw_payload: Some(compute_sha256(&bytes)),
            size_bytes: bytes.len() as u64,
            retrieved_at: Utc::now(),
        }],
        vec![PipelineStep {
            step: 1,
            operator: "local_file_read".into(),
            details: serde_json::json!({
                "format": if compressed { "dbc" } else { "dbf" },
                "encoding": format!("{:?}", encoding.unwrap_or(header.encoding)),
                "columns": columns,
                "warnings": warnings,
            }),
        }],
    );
    Ok(LocalTable {
        batch: table.batch,
        manifest,
        warnings,
    })
}

/// O corpo do `.dbc` é o CRC-32 (4 bytes) seguido do fluxo PKWARE DCL, que começa pelo modo dos
/// literais (0 ou 1) e pelo tamanho do dicionário (4 a 6). No `.dbf`, são bytes de texto.
fn is_compressed(body: &[u8]) -> bool {
    matches!(body.get(4..6), Some([0 | 1, 4..=6]))
}

fn parse_header(bytes: &[u8]) -> Result<DbfHeader, PortError> {
    let not_datasus = || {
        PortError::TabularDecodeError(
            "O arquivo não é uma tabela .dbc ou .dbf do DATASUS, ou o começo dele está corrompido"
                .into(),
        )
    };
    let header = DbfHeader::parse(bytes).map_err(|_| not_datasus())?;
    let fields_size: usize = header.fields.iter().map(|f| f.length).sum();
    let valid_names = header.fields.iter().all(|f| {
        !f.name.is_empty()
            && f.name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    });
    if header.fields.is_empty() || !valid_names || fields_size + 1 != header.record_size {
        return Err(not_datasus());
    }
    Ok(header)
}

fn check_columns(header: &DbfHeader, columns: &[&str]) -> Result<(), PortError> {
    let available: Vec<&str> = header.fields.iter().map(|f| f.name.as_str()).collect();
    let missing: Vec<&str> = columns
        .iter()
        .copied()
        .filter(|c| !available.contains(c))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(PortError::ValidationError(format!(
        "Colunas que não existem no arquivo: {}. Disponíveis: {}",
        missing.join(", "),
        available.join(", ")
    )))
}
