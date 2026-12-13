// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Decodificador nativo de arquivos CSV/DSV para `RecordBatch` Apache Arrow.
//!
//! Suporta inferência automática de esquema, detecção de delimitadores `,` e `;`,
//! remoção transparente de BOM UTF-8 e rejeição estrita (*fail-closed*) de payloads
//! vazios, truncados ou corrompidos.

use std::io::Cursor;
use std::sync::Arc;

use arrow::compute::concat_batches;
use arrow::csv::ReaderBuilder;
use arrow::csv::reader::Format;
use arrow::record_batch::RecordBatch;

use crate::domain::ports::outbound::PortError;

/// Decodificador tabular nativo de payloads CSV para Apache Arrow.
#[derive(Debug, Default, Clone)]
pub struct CsvDecoder {
    delimiter: Option<u8>,
    has_header: bool,
    infer_max_records: usize,
}

impl CsvDecoder {
    /// Cria uma nova instância de `CsvDecoder` com inferência automática de delimitador (`,` ou `;`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            delimiter: None,
            has_header: true,
            infer_max_records: 1000,
        }
    }

    /// Define explicitamente o delimitador de colunas (ex.: `b','` ou `b';'`).
    #[must_use]
    pub fn with_delimiter(mut self, delimiter: u8) -> Self {
        self.delimiter = Some(delimiter);
        self
    }

    /// Define se a primeira linha contém os nomes das colunas (padrão: `true`).
    #[must_use]
    pub fn with_header(mut self, has_header: bool) -> Self {
        self.has_header = has_header;
        self
    }

    /// Remove BOM UTF-8 (`0xEF 0xBB 0xBF`) caso presente no início do buffer.
    fn strip_bom(input: &[u8]) -> &[u8] {
        input.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(input)
    }

    /// Valida que o payload representa texto tabular legível (sem bytes NUL ou lixo binário).
    fn validate_and_normalize_text(input: &[u8]) -> Result<String, PortError> {
        let stripped = Self::strip_bom(input);
        if stripped.is_empty() {
            return Err(PortError::TabularDecodeError(
                "Payload CSV vazio".to_string(),
            ));
        }

        if stripped.contains(&0u8) {
            return Err(PortError::TabularDecodeError(
                "Payload CSV corrompido: contém bytes NUL binários".to_string(),
            ));
        }

        let text = match std::str::from_utf8(stripped) {
            Ok(s) => s.to_string(),
            Err(_) => {
                // Fallback seguro para ISO-8859-1 / Windows-1252 comum em bases brasileiras (INMET, IBGE, SISAB)
                let (decoded, _, _) = encoding_rs::WINDOWS_1252.decode(stripped);
                decoded.into_owned()
            }
        };

        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(PortError::TabularDecodeError(
                "Payload CSV contém apenas espaços em branco".to_string(),
            ));
        }

        // Rejeita payloads com caracteres de controle não-tabulares (indicativo de arquivo binário)
        if trimmed
            .chars()
            .any(|c| c.is_control() && c != '\n' && c != '\r' && c != '\t')
        {
            return Err(PortError::TabularDecodeError(
                "Payload CSV inválido: contém caracteres de controle binários".to_string(),
            ));
        }

        Ok(text)
    }

    /// Detecta o delimitador (`,` ou `;`) a partir da linha de cabeçalho fora de aspas.
    fn detect_delimiter(text: &str) -> u8 {
        let first_line = text
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("");

        let mut in_quotes = false;
        let mut commas: usize = 0;
        let mut semicolons: usize = 0;

        for ch in first_line.chars() {
            match ch {
                '"' => in_quotes = !in_quotes,
                ',' if !in_quotes => commas += 1,
                ';' if !in_quotes => semicolons += 1,
                _ => {}
            }
        }

        if semicolons > commas { b';' } else { b',' }
    }

    /// Decodifica um buffer CSV completo para um único `RecordBatch` Apache Arrow.
    ///
    /// Retorna `Err(PortError::TabularDecodeError)` se o payload estiver vazio,
    /// corrompido, sem colunas válidas ou sem registros de dados.
    pub fn decode_to_record_batch(&self, input: &[u8]) -> Result<RecordBatch, PortError> {
        let text = Self::validate_and_normalize_text(input)?;
        let delimiter = self
            .delimiter
            .unwrap_or_else(|| Self::detect_delimiter(&text));

        let format = Format::default()
            .with_header(self.has_header)
            .with_delimiter(delimiter);

        let bytes = text.as_bytes();
        let mut infer_cursor = Cursor::new(bytes);
        let (schema, _) = format
            .infer_schema(&mut infer_cursor, Some(self.infer_max_records))
            .map_err(|e| {
                PortError::TabularDecodeError(format!("Falha ao inferir schema CSV: {e}"))
            })?;

        if schema.fields().is_empty() {
            return Err(PortError::TabularDecodeError(
                "Schema CSV inferido não possui colunas".to_string(),
            ));
        }

        let schema_arc = Arc::new(schema);
        let read_cursor = Cursor::new(bytes);
        let reader = ReaderBuilder::new(schema_arc.clone())
            .with_header(self.has_header)
            .with_delimiter(delimiter)
            .build(read_cursor)
            .map_err(|e| {
                PortError::TabularDecodeError(format!("Falha ao construir leitor CSV Arrow: {e}"))
            })?;

        let mut batches = Vec::new();
        for batch_res in reader {
            let batch = batch_res.map_err(|e| {
                PortError::TabularDecodeError(format!("Erro ao ler lote CSV Arrow: {e}"))
            })?;
            if batch.num_rows() > 0 {
                batches.push(batch);
            }
        }

        if batches.is_empty() {
            return Err(PortError::TabularDecodeError(
                "Payload CSV não contém registros de dados".to_string(),
            ));
        }

        if batches.len() == 1 {
            batches.into_iter().next().ok_or_else(|| {
                PortError::TabularDecodeError("Lote CSV inesperado vazio".to_string())
            })
        } else {
            concat_batches(&schema_arc, &batches).map_err(|e| {
                PortError::TabularDecodeError(format!("Falha ao concatenar lotes CSV: {e}"))
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::{Float64Array, Int64Array, StringArray};

    #[test]
    fn test_decode_comma_csv_with_bom() {
        let mut data = vec![0xEF, 0xBB, 0xBF];
        data.extend_from_slice(
            b"CD_MUN,POP,RENDA\n3550308,11451245,3500.5\n3304557,6211223,2900.0\n",
        );

        let decoder = CsvDecoder::new();
        let batch = decoder.decode_to_record_batch(&data).unwrap();
        assert_eq!(batch.num_rows(), 2);
        assert_eq!(batch.num_columns(), 3);

        let pop_col = batch
            .column_by_name("POP")
            .unwrap()
            .as_any()
            .downcast_ref::<Int64Array>()
            .unwrap();
        assert_eq!(pop_col.value(0), 11_451_245);

        let renda_col = batch
            .column_by_name("RENDA")
            .unwrap()
            .as_any()
            .downcast_ref::<Float64Array>()
            .unwrap();
        assert!((renda_col.value(0) - 3500.5).abs() < 1e-6);
    }

    #[test]
    fn test_decode_semicolon_csv() {
        let data = b"CD_ESTACAO;DT_MEDICAO;TEM_MED\nA701;2024-01-15;25.4\nA702;2024-01-16;22.1\n";
        let decoder = CsvDecoder::new();
        let batch = decoder.decode_to_record_batch(data).unwrap();
        assert_eq!(batch.num_rows(), 2);

        let est_col = batch
            .column_by_name("CD_ESTACAO")
            .unwrap()
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap();
        assert_eq!(est_col.value(0), "A701");
    }

    #[test]
    fn test_reject_empty_and_binary_corrupt_csv() {
        let decoder = CsvDecoder::new();
        assert!(matches!(
            decoder.decode_to_record_batch(b""),
            Err(PortError::TabularDecodeError(_))
        ));
        assert!(matches!(
            decoder.decode_to_record_batch(&[0u8; 64]),
            Err(PortError::TabularDecodeError(_))
        ));
        assert!(matches!(
            decoder.decode_to_record_batch(b"COL1,COL2\n"),
            Err(PortError::TabularDecodeError(_))
        ));
    }
}
