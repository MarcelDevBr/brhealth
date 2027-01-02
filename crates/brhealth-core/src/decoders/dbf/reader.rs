// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Decodificador colunar de tabelas DBF diretamente para Apache Arrow `RecordBatch`.
//!
//! Constrói vetores de memória contígua alinhados a 64 bytes sem serializações intermediárias,
//! oferecendo suporte nativo para strings aparadas, inteiros, floats, datas e booleanos.

use std::sync::Arc;

use arrow::array::{
    ArrayRef, BooleanBuilder, Date32Builder, Float64Builder, Int64Builder, StringBuilder,
};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use chrono::NaiveDate;

use crate::decoders::dbf::header::{DbfEncoding, DbfFieldDescriptor, DbfFieldType, DbfHeader};
use crate::domain::ports::outbound::PortError;

fn is_blank(raw: &[u8]) -> bool {
    raw.iter().all(|b| *b == 0 || b.is_ascii_whitespace())
}

enum ColumnBuilder {
    Utf8(StringBuilder),
    Int64(Int64Builder),
    Float64(Float64Builder),
    Date32(Date32Builder),
    Boolean(BooleanBuilder),
}

impl ColumnBuilder {
    fn new(desc: &DbfFieldDescriptor, capacity: usize) -> Self {
        match desc.field_type {
            DbfFieldType::Character | DbfFieldType::Other(_) => Self::Utf8(
                StringBuilder::with_capacity(capacity, capacity * desc.length),
            ),
            DbfFieldType::Numeric => {
                if desc.decimal_count == 0 {
                    Self::Int64(Int64Builder::with_capacity(capacity))
                } else {
                    Self::Float64(Float64Builder::with_capacity(capacity))
                }
            }
            DbfFieldType::Float => Self::Float64(Float64Builder::with_capacity(capacity)),
            DbfFieldType::Date => Self::Date32(Date32Builder::with_capacity(capacity)),
            DbfFieldType::Logical => Self::Boolean(BooleanBuilder::with_capacity(capacity)),
        }
    }

    /// Acrescenta o valor; o que falta ou não pode ser lido vira nulo.
    ///
    /// Devolve `false` se havia conteúdo que não corresponde ao tipo declarado do campo.
    fn append_value(&mut self, raw_bytes: &[u8], encoding: DbfEncoding) -> bool {
        let text = || std::str::from_utf8(raw_bytes).map(str::trim).ok();
        match self {
            Self::Utf8(builder) => {
                let text = encoding.decode(raw_bytes);
                let trimmed = text.trim_end_matches('\0').trim_end();
                builder.append_option((!trimmed.is_empty()).then_some(trimmed));
                true
            }
            Self::Int64(builder) => {
                let value = text().and_then(|t| t.parse::<i64>().ok());
                builder.append_option(value);
                value.is_some() || is_blank(raw_bytes)
            }
            Self::Float64(builder) => {
                let value = text().and_then(|t| t.parse::<f64>().ok());
                builder.append_option(value);
                value.is_some() || is_blank(raw_bytes)
            }
            Self::Date32(builder) => {
                let days = text().filter(|t| t.len() == 8).and_then(|t| {
                    let date = NaiveDate::parse_from_str(t, "%Y%m%d").ok()?;
                    let epoch = NaiveDate::from_ymd_opt(1970, 1, 1)?;
                    i32::try_from(date.signed_duration_since(epoch).num_days()).ok()
                });
                builder.append_option(days);
                // Data zerada é a forma usual de gravar "sem data"
                days.is_some() || is_blank(raw_bytes) || raw_bytes.iter().all(|b| *b == b'0')
            }
            Self::Boolean(builder) => {
                let value = match raw_bytes.iter().find(|&&b| b != b' ') {
                    Some(b'T' | b't' | b'Y' | b'y') => Some(true),
                    Some(b'F' | b'f' | b'N' | b'n') => Some(false),
                    _ => None,
                };
                builder.append_option(value);
                value.is_some() || is_blank(raw_bytes) || raw_bytes == b"?"
            }
        }
    }

    fn finish(self) -> ArrayRef {
        match self {
            Self::Utf8(mut b) => Arc::new(b.finish()),
            Self::Int64(mut b) => Arc::new(b.finish()),
            Self::Float64(mut b) => Arc::new(b.finish()),
            Self::Date32(mut b) => Arc::new(b.finish()),
            Self::Boolean(mut b) => Arc::new(b.finish()),
        }
    }
}

/// Decodificador de tabelas dBase/DBF para Apache Arrow.
#[derive(Debug, Default, Clone)]
pub struct DbfDecoder;

impl DbfDecoder {
    /// Cria uma nova instância de `DbfDecoder`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Deriva o esquema canônico Arrow (`Arc<Schema>`) a partir dos descritores DBF.
    #[must_use]
    pub fn build_arrow_schema(header: &DbfHeader) -> Arc<Schema> {
        let fields: Vec<Field> = header
            .fields
            .iter()
            .map(|f| {
                let data_type = match f.field_type {
                    DbfFieldType::Character | DbfFieldType::Other(_) => DataType::Utf8,
                    DbfFieldType::Numeric => {
                        if f.decimal_count == 0 {
                            DataType::Int64
                        } else {
                            DataType::Float64
                        }
                    }
                    DbfFieldType::Float => DataType::Float64,
                    DbfFieldType::Date => DataType::Date32,
                    DbfFieldType::Logical => DataType::Boolean,
                };
                Field::new(&f.name, data_type, true)
            })
            .collect();

        Arc::new(Schema::new(fields))
    }

    /// Converte um buffer com uma tabela DBF completa em um `RecordBatch` Apache Arrow.
    ///
    /// # Erros
    ///
    /// Retorna `PortError::TabularDecodeError` caso o cabeçalho DBF seja corrompido,
    /// os dados estejam truncados ou ocorra falha na montagem do `RecordBatch`.
    pub fn decode_to_record_batch(&self, input: &[u8]) -> Result<RecordBatch, PortError> {
        Self::decode(input, None, None)
    }

    /// Lê só as colunas pedidas e, se houver filtro, só as linhas em que a coluna tem um dos valores dados.
    ///
    /// Colunas pedidas que não existem no arquivo são ignoradas, pois o layout muda entre anos.
    ///
    /// # Erros
    ///
    /// Além dos erros de [`Self::decode_to_record_batch`], retorna `PortError::TabularDecodeError`
    /// se a coluna do filtro não existir: sem ela, o resultado traria linhas não pedidas.
    pub fn decode_columns(
        &self,
        input: &[u8],
        columns: &[&str],
        row_filter: Option<(&str, &[&str])>,
    ) -> Result<RecordBatch, PortError> {
        Self::decode(input, Some(columns), row_filter)
    }

    fn decode(
        input: &[u8],
        columns: Option<&[&str]>,
        row_filter: Option<RowFilter<'_>>,
    ) -> Result<RecordBatch, PortError> {
        let mut reader = DbfStreamReader::new(columns, row_filter);
        reader.push(input)?;
        reader.finish()
    }
}

/// Coluna e valores aceitos nela.
type RowFilter<'a> = (&'a str, &'a [&'a str]);

/// Reserva inicial quando ainda não se sabe o tamanho da tabela.
const INITIAL_CAPACITY: usize = 4096;

struct OpenTable {
    header: DbfHeader,
    filter_range: Option<std::ops::Range<usize>>,
    builders: Vec<ColumnBuilder>,
    /// Por coluna, quantos valores não correspondem ao tipo declarado
    unreadable: Vec<usize>,
    remaining: usize,
}

/// Tabela lida e o que ficou de fora dela.
#[derive(Debug, Clone)]
pub struct DbfTable {
    /// Dados lidos
    pub batch: RecordBatch,
    /// Registros que o cabeçalho declara e que não estão no arquivo
    pub missing_records: usize,
    /// Colunas com valores que não correspondem ao tipo declarado, e quantos; no lote, são nulos
    pub unreadable: Vec<(String, usize)>,
}

/// Leitor de DBF por blocos: guarda só as colunas pedidas, e não o arquivo inteiro.
pub struct DbfStreamReader<'a> {
    columns: Option<&'a [&'a str]>,
    row_filter: Option<RowFilter<'a>>,
    encoding: Option<DbfEncoding>,
    /// Cabeçalho ou registro que ainda não chegou inteiro
    pending: Vec<u8>,
    table: Option<OpenTable>,
}

impl<'a> DbfStreamReader<'a> {
    /// Prepara a leitura. Sem `columns`, lê todas; as regras são as de [`DbfDecoder::decode_columns`].
    #[must_use]
    pub fn new(columns: Option<&'a [&'a str]>, row_filter: Option<RowFilter<'a>>) -> Self {
        Self {
            columns,
            row_filter,
            encoding: None,
            pending: Vec::new(),
            table: None,
        }
    }

    /// Usa esta codificação de texto em vez da declarada no cabeçalho.
    #[must_use]
    pub fn with_encoding(mut self, encoding: Option<DbfEncoding>) -> Self {
        self.encoding = encoding;
        self
    }

    /// Recebe o próximo bloco do arquivo, de qualquer tamanho.
    ///
    /// # Erros
    ///
    /// Retorna `PortError::TabularDecodeError` se o cabeçalho for inválido ou faltar a coluna do filtro.
    pub fn push(&mut self, chunk: &[u8]) -> Result<(), PortError> {
        if let Some(table) = &mut self.table {
            table.read(&mut self.pending, chunk, self.row_filter);
            return Ok(());
        }
        self.pending.extend_from_slice(chunk);
        let complete = match self.pending.get(8..10) {
            Some(size) => self.pending.len() >= usize::from(u16::from_le_bytes([size[0], size[1]])),
            None => false,
        };
        if complete && self.pending.len() >= 32 {
            let start = std::mem::take(&mut self.pending);
            let mut table = self.open(&start)?;
            let body = &start[table.header.header_size..];
            table.read(&mut self.pending, body, self.row_filter);
            self.table = Some(table);
        }
        Ok(())
    }

    fn open(&self, start: &[u8]) -> Result<OpenTable, PortError> {
        let mut header = DbfHeader::parse(start)?;
        header.encoding = self.encoding.unwrap_or(header.encoding);
        let filter_range = match self.row_filter {
            None => None,
            Some((name, _)) => {
                let field = header
                    .fields
                    .iter()
                    .find(|f| f.name == name)
                    .ok_or_else(|| {
                        PortError::TabularDecodeError(format!(
                            "Coluna de filtro '{name}' não existe no arquivo DBF"
                        ))
                    })?;
                let start = 1 + field.offset;
                Some(start..start + field.length)
            }
        };
        if let Some(columns) = self.columns {
            header.fields.retain(|f| columns.contains(&f.name.as_str()));
        }
        // O contador do cabeçalho não é confiável: um arquivo que não é DBF pode declarar
        // bilhões de registros. A reserva de memória se limita ao que já chegou.
        let available = (start.len() - header.header_size) / header.record_size;
        let capacity = header.records_count.min(available.max(INITIAL_CAPACITY));
        Ok(OpenTable {
            builders: header
                .fields
                .iter()
                .map(|f| ColumnBuilder::new(f, capacity))
                .collect(),
            unreadable: vec![0; header.fields.len()],
            remaining: header.records_count,
            filter_range,
            header,
        })
    }

    /// Monta o lote com o que foi lido. Um registro final incompleto é ignorado.
    ///
    /// # Erros
    ///
    /// Retorna `PortError::TabularDecodeError` se o cabeçalho não chegou inteiro.
    pub fn finish(self) -> Result<RecordBatch, PortError> {
        self.finish_with_report().map(|table| table.batch)
    }

    /// Como [`Self::finish`], e informa o que não pôde ser lido.
    ///
    /// # Erros
    ///
    /// Os de [`Self::finish`].
    pub fn finish_with_report(self) -> Result<DbfTable, PortError> {
        let table = match self.table {
            Some(table) => table,
            None => self.open(&self.pending)?,
        };
        let schema = DbfDecoder::build_arrow_schema(&table.header);
        let columns: Vec<ArrayRef> = table
            .builders
            .into_iter()
            .map(ColumnBuilder::finish)
            .collect();
        let unreadable = table
            .header
            .fields
            .iter()
            .zip(table.unreadable)
            .filter(|(_, count)| *count > 0)
            .map(|(field, count)| (field.name.clone(), count))
            .collect();
        let batch = RecordBatch::try_new(schema, columns).map_err(|e| {
            PortError::TabularDecodeError(format!(
                "Falha na criação do RecordBatch Apache Arrow a partir do DBF: {e}"
            ))
        })?;
        Ok(DbfTable {
            batch,
            missing_records: table.remaining,
            unreadable,
        })
    }
}

impl OpenTable {
    fn read(&mut self, pending: &mut Vec<u8>, mut data: &[u8], filter: Option<RowFilter<'_>>) {
        let size = self.header.record_size;
        if !pending.is_empty() {
            let (head, rest) = data.split_at(data.len().min(size - pending.len()));
            pending.extend_from_slice(head);
            data = rest;
            if pending.len() < size {
                return;
            }
            self.append(pending, filter);
            pending.clear();
        }
        let records = data.chunks_exact(size);
        let tail = records.remainder();
        for record in records {
            self.append(record, filter);
        }
        pending.extend_from_slice(tail);
    }

    fn append(&mut self, record: &[u8], filter: Option<RowFilter<'_>>) {
        // Depois do último registro declarado, só há o marcador de fim do arquivo
        if self.remaining == 0 {
            return;
        }
        self.remaining -= 1;

        // Byte 0 indica o status: 0x20 (' ') = válido, 0x2A ('*') = excluído
        if record[0] == b'*' {
            return;
        }
        if let (Some(range), Some((_, accepted))) = (&self.filter_range, filter) {
            let value = record
                .get(range.clone())
                .map_or(&[][..], <[u8]>::trim_ascii);
            if !accepted.iter().any(|a| a.as_bytes() == value) {
                return;
            }
        }
        for ((builder, field), unreadable) in self
            .builders
            .iter_mut()
            .zip(&self.header.fields)
            .zip(&mut self.unreadable)
        {
            let start = 1 + field.offset;
            let raw = record.get(start..start + field.length).unwrap_or(&[]);
            if !builder.append_value(raw, self.header.encoding) {
                *unreadable += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::{Array, StringArray};

    #[test]
    fn test_absurd_record_count_does_not_exhaust_memory() {
        let mut dbf = build_single_char_field_dbf("A", 200, &[b"x"]);
        dbf[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        let batch = DbfDecoder::new().decode_to_record_batch(&dbf).unwrap();
        assert_eq!(batch.num_rows(), 1);
    }

    #[test]
    fn test_decode_columns_projects_and_filters() {
        let dbf = build_single_char_field_dbf("UF", 4, &[b"12", b"35", b"AC"]);
        let decoder = DbfDecoder::new();
        let batch = decoder
            .decode_columns(&dbf, &["UF", "INEXISTENTE"], Some(("UF", &["12", "AC"])))
            .unwrap();
        assert_eq!((batch.num_rows(), batch.num_columns()), (2, 1));
        assert!(
            decoder
                .decode_columns(&dbf, &["UF"], Some(("OUTRA", &["12"])))
                .is_err()
        );
    }

    fn build_single_char_field_dbf(field_name: &str, field_len: u8, rows: &[&[u8]]) -> Vec<u8> {
        let header_size: u16 = 32 + 32 + 1; // 32B header + 1 field descriptor + 0x0D terminator
        let record_size: u16 = 1 + u16::from(field_len); // 1B delete flag + field bytes
        let records_count = rows.len() as u32;

        let mut buf = vec![0u8; usize::from(header_size)];
        buf[0] = 0x03; // dBase III
        buf[4..8].copy_from_slice(&records_count.to_le_bytes());
        buf[8..10].copy_from_slice(&header_size.to_le_bytes());
        buf[10..12].copy_from_slice(&record_size.to_le_bytes());

        // Field descriptor at offset 32..64
        let name_bytes = field_name.as_bytes();
        let copy_len = name_bytes.len().min(11);
        buf[32..32 + copy_len].copy_from_slice(&name_bytes[..copy_len]);
        buf[32 + 11] = b'C';
        buf[32 + 16] = field_len;
        buf[64] = 0x0D; // Header terminator

        for row in rows {
            buf.push(b' '); // Active record
            let mut field_buf = vec![b' '; usize::from(field_len)];
            let n = row.len().min(usize::from(field_len));
            field_buf[..n].copy_from_slice(&row[..n]);
            buf.extend_from_slice(&field_buf);
        }

        buf
    }

    #[test]
    fn test_declared_code_page_is_respected() {
        // Bytes do campo AUD_JUST do SIH de Santa Catarina (RDSC2501.dbc), que declara CP850.
        let mut dbf = build_single_char_field_dbf("AUD_JUST", 12, &[b"CIR\xA3RGICA"]);
        let read = |dbf: &[u8]| {
            let batch = DbfDecoder::new().decode_to_record_batch(dbf).unwrap();
            let col = batch.column(0).as_any().downcast_ref::<StringArray>();
            col.unwrap().value(0).to_string()
        };
        dbf[29] = 0x02;
        assert_eq!(read(&dbf), "CIRúRGICA");
        dbf[29] = 0x03;
        assert_eq!(read(&dbf), "CIR£RGICA");
    }

    #[test]
    fn test_cp850_covers_the_whole_upper_half() {
        let bytes: Vec<u8> = (0x80..=0xFF).collect();
        let text = DbfEncoding::Cp850.decode(&bytes);
        assert_eq!(text.chars().count(), 128);
        assert!(text.starts_with("Çüéâ") && text.ends_with("■\u{a0}"));
    }

    #[test]
    fn test_dbf_decodes_windows_1252_portuguese_accents() {
        // Bytes reais em Windows-1252 / ISO-8859-1 (DATASUS legado):
        // "São Paulo" -> S, 0xE3 ('ã'), o, ' ', P, a, u, l, o
        // "Coração"   -> C, o, r, a, 0xE7 ('ç'), 0xE3 ('ã'), o
        // "Atenção"   -> A, t, e, n, 0xE7 ('ç'), 0xE3 ('ã'), o
        // "Óbito"     -> 0xD3 ('Ó'), b, i, t, o
        let rows: Vec<&[u8]> = vec![
            b"S\xE3o Paulo",
            b"Cora\xE7\xE3o",
            b"Aten\xE7\xE3o",
            b"\xD3bito",
        ];

        let dbf_bytes = build_single_char_field_dbf("DESCRICAO", 16, &rows);
        let decoder = DbfDecoder::new();
        let batch = decoder.decode_to_record_batch(&dbf_bytes).unwrap();

        assert_eq!(batch.num_rows(), 4);
        let col = batch
            .column(0)
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap();

        assert_eq!(col.value(0), "São Paulo");
        assert_eq!(col.value(1), "Coração");
        assert_eq!(col.value(2), "Atenção");
        assert_eq!(col.value(3), "Óbito");

        // Garantir ausência total de caracteres de substituição U+FFFD
        for i in 0..col.len() {
            assert!(!col.value(i).contains('\u{FFFD}'));
        }
    }
}
