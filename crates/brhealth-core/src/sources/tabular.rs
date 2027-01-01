// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Leitura de arquivos CSV e ZIP, possivelmente enormes, e montagem da tabela Arrow.

use std::borrow::Cow;
use std::io::{self, BufRead, BufReader, Read};

use arrow::array::{
    ArrayBuilder, ArrayRef, BooleanBuilder, Date32Builder, Float32Builder, Float64Builder,
    StringBuilder, TimestampSecondBuilder, UInt8Builder, UInt16Builder, UInt32Builder,
    UInt64Builder,
};
use arrow::datatypes::{DataType, SchemaRef};
use arrow::record_batch::RecordBatch;
use csv::ByteRecord;
use encoding_rs::{Encoding, UTF_8, WINDOWS_1252};
use flate2::Crc;
use flate2::bufread::DeflateDecoder;

use crate::domain::ports::outbound::{PortError, TransportPort};
use crate::domain::source_spi::{DataQueryParams, with_source_uri};
use crate::domain::transforms::ibge::resolve_uf;

/// Filtro extra que limita a leitura às primeiras linhas aproveitadas, útil para amostras.
pub const ROW_LIMIT_FILTER: &str = "row_limit";

/// Uma célula da tabela de saída.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell<'a> {
    Null,
    Text(Cow<'a, str>),
    Number(f64),
    Index(u64),
    Flag(bool),
    /// Dias desde 1970-01-01.
    Days(i32),
    /// Segundos desde 1970-01-01 UTC.
    Seconds(i64),
}

impl<'a> From<&'a str> for Cell<'a> {
    fn from(text: &'a str) -> Self {
        Self::Text(Cow::Borrowed(text))
    }
}

impl From<String> for Cell<'_> {
    fn from(text: String) -> Self {
        Self::Text(Cow::Owned(text))
    }
}

impl<'a> From<Cow<'a, str>> for Cell<'a> {
    fn from(text: Cow<'a, str>) -> Self {
        Self::Text(text)
    }
}

impl From<f64> for Cell<'_> {
    fn from(number: f64) -> Self {
        Self::Number(number)
    }
}

impl From<bool> for Cell<'_> {
    fn from(flag: bool) -> Self {
        Self::Flag(flag)
    }
}

impl<'a, T: Into<Cell<'a>>> From<Option<T>> for Cell<'a> {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

enum Column {
    Text(StringBuilder),
    Flag(BooleanBuilder),
    Days(Date32Builder),
    Seconds(TimestampSecondBuilder),
    U8(UInt8Builder),
    U16(UInt16Builder),
    U32(UInt32Builder),
    U64(UInt64Builder),
    F32(Float32Builder),
    F64(Float64Builder),
}

/// Converte para inteiro sem sinal. Negativo, fração ou valor grande demais viram nulo.
fn whole<T: TryFrom<u64>>(number: f64) -> Option<T> {
    (number >= 0.0 && number.fract() == 0.0 && number < 9e15)
        .then(|| T::try_from(number as u64).ok())
        .flatten()
}

/// Monta um `RecordBatch` linha a linha, na ordem das colunas do esquema.
pub struct BatchWriter {
    schema: SchemaRef,
    columns: Vec<Column>,
    rows: usize,
}

impl BatchWriter {
    pub fn new(schema: SchemaRef) -> Result<Self, PortError> {
        let columns = schema
            .fields()
            .iter()
            .map(|field| match field.data_type() {
                DataType::Utf8 => Ok(Column::Text(StringBuilder::new())),
                DataType::Boolean => Ok(Column::Flag(BooleanBuilder::new())),
                DataType::Date32 => Ok(Column::Days(Date32Builder::new())),
                DataType::Timestamp(_, zone) => Ok(Column::Seconds(
                    TimestampSecondBuilder::new().with_timezone_opt(zone.clone()),
                )),
                DataType::UInt8 => Ok(Column::U8(UInt8Builder::new())),
                DataType::UInt16 => Ok(Column::U16(UInt16Builder::new())),
                DataType::UInt32 => Ok(Column::U32(UInt32Builder::new())),
                DataType::UInt64 => Ok(Column::U64(UInt64Builder::new())),
                DataType::Float32 => Ok(Column::F32(Float32Builder::new())),
                DataType::Float64 => Ok(Column::F64(Float64Builder::new())),
                other => Err(PortError::SchemaMismatch(format!(
                    "Tipo sem suporte na coluna '{}': {other}",
                    field.name()
                ))),
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            schema,
            columns,
            rows: 0,
        })
    }

    #[must_use]
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Acrescenta uma linha.
    pub fn push<'a>(&mut self, cells: impl IntoIterator<Item = Cell<'a>>) -> Result<(), PortError> {
        let mut filled = 0;
        for (i, cell) in cells.into_iter().enumerate() {
            let Some(column) = self.columns.get_mut(i) else {
                return Err(self.mismatch(i));
            };
            match (column, cell) {
                (Column::Text(b), Cell::Text(text)) => {
                    // O Arrow endereça o texto de uma coluna com 32 bits
                    if b.values_slice().len() + text.len() > i32::MAX as usize {
                        return Err(PortError::TransformationError(
                            "Resultado grande demais para uma só tabela: filtre por UF ou por mês"
                                .into(),
                        ));
                    }
                    b.append_value(text);
                }
                (Column::Text(b), Cell::Null) => b.append_null(),
                (Column::Flag(b), Cell::Flag(flag)) => b.append_value(flag),
                (Column::Flag(b), Cell::Null) => b.append_null(),
                (Column::Days(b), Cell::Days(days)) => b.append_value(days),
                (Column::Days(b), Cell::Null) => b.append_null(),
                (Column::Seconds(b), Cell::Seconds(seconds)) => b.append_value(seconds),
                (Column::Seconds(b), Cell::Null) => b.append_null(),
                (Column::U8(b), Cell::Number(n)) => b.append_option(whole(n)),
                (Column::U8(b), Cell::Null) => b.append_null(),
                (Column::U16(b), Cell::Number(n)) => b.append_option(whole(n)),
                (Column::U16(b), Cell::Null) => b.append_null(),
                (Column::U32(b), Cell::Number(n)) => b.append_option(whole(n)),
                (Column::U32(b), Cell::Null) => b.append_null(),
                (Column::U64(b), Cell::Index(index)) => b.append_value(index),
                (Column::U64(b), Cell::Null) => b.append_null(),
                (Column::F32(b), Cell::Number(n)) => b.append_value(n as f32),
                (Column::F32(b), Cell::Null) => b.append_null(),
                (Column::F64(b), Cell::Number(n)) => b.append_value(n),
                (Column::F64(b), Cell::Null) => b.append_null(),
                _ => return Err(self.mismatch(i)),
            }
            filled = i + 1;
        }
        if filled != self.columns.len() {
            return Err(self.mismatch(filled));
        }
        self.rows += 1;
        Ok(())
    }

    fn mismatch(&self, position: usize) -> PortError {
        let name = self
            .schema
            .fields()
            .get(position)
            .map(|f| f.name().as_str());
        PortError::SchemaMismatch(format!(
            "Linha incompatível com o esquema na coluna '{}'",
            name.unwrap_or("além da última")
        ))
    }

    pub fn finish(self) -> Result<RecordBatch, PortError> {
        fn done(mut builder: impl ArrayBuilder) -> ArrayRef {
            ArrayBuilder::finish(&mut builder)
        }
        let columns = self
            .columns
            .into_iter()
            .map(|column| match column {
                Column::Text(b) => done(b),
                Column::Flag(b) => done(b),
                Column::Days(b) => done(b),
                Column::Seconds(b) => done(b),
                Column::U8(b) => done(b),
                Column::U16(b) => done(b),
                Column::U32(b) => done(b),
                Column::U64(b) => done(b),
                Column::F32(b) => done(b),
                Column::F64(b) => done(b),
            })
            .collect();
        RecordBatch::try_new(self.schema, columns)
            .map_err(|e| PortError::TransformationError(e.to_string()))
    }
}

fn read_error(e: impl std::fmt::Display) -> PortError {
    PortError::TabularDecodeError(format!("Falha ao ler o arquivo: {e}"))
}

/// Codificação do texto na origem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextEncoding {
    Utf8,
    Latin1,
}

impl TextEncoding {
    #[must_use]
    pub fn decode(self, bytes: &[u8]) -> Cow<'_, str> {
        let encoding: &'static Encoding = match self {
            Self::Utf8 => UTF_8,
            Self::Latin1 => WINDOWS_1252,
        };
        encoding.decode_without_bom_handling(bytes).0
    }
}

/// CSV com cabeçalho, lido em sequência.
pub struct CsvTable<R> {
    reader: csv::Reader<R>,
    header: Vec<String>,
    record: ByteRecord,
    encoding: TextEncoding,
}

impl<R: Read> CsvTable<R> {
    pub fn new(reader: R, delimiter: u8, encoding: TextEncoding) -> Result<Self, PortError> {
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(delimiter)
            .flexible(true)
            .buffer_capacity(256 * 1024)
            .from_reader(reader);
        let header = reader
            .byte_headers()
            .map_err(read_error)?
            .iter()
            .map(|name| {
                encoding
                    .decode(name)
                    .trim_start_matches('\u{feff}')
                    .trim()
                    .to_uppercase()
            })
            .collect();
        Ok(Self {
            reader,
            header,
            record: ByteRecord::new(),
            encoding,
        })
    }

    /// Posição de uma coluna obrigatória. A ausência indica arquivo ou layout inesperado.
    pub fn column(&self, name: &str) -> Result<usize, PortError> {
        self.find_column(|header| header == name).ok_or_else(|| {
            PortError::TabularDecodeError(format!("Coluna '{name}' não encontrada no arquivo"))
        })
    }

    /// Posição da primeira coluna cujo nome, em maiúsculas, satisfaz a condição.
    pub fn find_column(&self, matches: impl Fn(&str) -> bool) -> Option<usize> {
        self.header.iter().position(|name| matches(name))
    }

    /// Avança para a próxima linha. Devolve `false` no fim do arquivo.
    pub fn advance(&mut self) -> Result<bool, PortError> {
        self.reader
            .read_byte_record(&mut self.record)
            .map_err(read_error)
    }

    /// Texto da coluna sem espaços nas pontas; vazio é ausente.
    #[must_use]
    pub fn text(&self, column: usize) -> Option<Cow<'_, str>> {
        let bytes = self.record.get(column)?.trim_ascii();
        (!bytes.is_empty()).then(|| self.encoding.decode(bytes))
    }

    #[must_use]
    pub fn number(&self, column: usize) -> Option<f64> {
        parse_number(&self.text(column)?)
    }

    /// Compara sem converter o texto: serve para descartar linhas depressa.
    #[must_use]
    pub fn equals(&self, column: usize, value: &str) -> bool {
        self.record
            .get(column)
            .is_some_and(|bytes| bytes.trim_ascii() == value.as_bytes())
    }
}

impl<R: Read> CsvTable<BufReader<R>> {
    /// Abre um CSV separado por vírgula ou por ponto e vírgula, conforme o cabeçalho.
    pub fn detect(reader: R, encoding: TextEncoding) -> Result<Self, PortError> {
        let mut reader = BufReader::with_capacity(256 * 1024, reader);
        let start = reader.fill_buf().map_err(read_error)?;
        let header = start.split(|&byte| byte == b'\n').next().unwrap_or(start);
        let delimiter = if header.contains(&b';') { b';' } else { b',' };
        Self::new(reader, delimiter, encoding)
    }
}

/// Número com ponto ou vírgula decimal: `17,65`, `,4`, `1.234,5`.
#[must_use]
pub fn parse_number(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.contains(',') {
        text.replace('.', "").replace(',', ".").parse().ok()
    } else {
        text.parse().ok()
    }
    .filter(|number: &f64| number.is_finite())
}

/// Número no padrão brasileiro, em que o ponto só separa milhares: `7.500`, `R$ 1.234,56`.
#[must_use]
pub fn parse_brazilian_number(text: &str) -> Option<f64> {
    text.trim_start_matches("R$")
        .trim()
        .replace('.', "")
        .replace(',', ".")
        .parse()
        .ok()
        .filter(|number: &f64| number.is_finite())
}

/// Conteúdo do primeiro arquivo de um ZIP, lido em sequência e conferido pelo CRC-32.
///
/// Dispensa o índice no fim do ZIP, e por isso serve para arquivos de vários GB ainda
/// em download.
pub struct ZipEntry<R> {
    inflate: DeflateDecoder<BufReader<R>>,
    crc: Crc,
    /// `None` quando o CRC vem depois dos dados.
    expected_crc: Option<u32>,
    finished: bool,
}

impl<R: Read> ZipEntry<R> {
    pub fn open(reader: R) -> Result<Self, PortError> {
        let invalid =
            |e: &dyn std::fmt::Display| PortError::DecompressionError(format!("ZIP inválido: {e}"));
        let mut reader = BufReader::with_capacity(256 * 1024, reader);
        let mut header = [0u8; 30];
        reader.read_exact(&mut header).map_err(|e| invalid(&e))?;
        let short = |at: usize| u16::from_le_bytes([header[at], header[at + 1]]);
        if header[..4] != *b"PK\x03\x04" {
            return Err(invalid(&"assinatura ausente"));
        }
        if short(8) != 8 {
            return Err(invalid(&format!("método {} sem suporte", short(8))));
        }
        let skip = u64::from(short(26)) + u64::from(short(28));
        let skipped =
            io::copy(&mut reader.by_ref().take(skip), &mut io::sink()).map_err(|e| invalid(&e))?;
        if skipped != skip {
            return Err(invalid(&"cabeçalho incompleto"));
        }
        let crc_follows_data = short(6) & 0b1000 != 0;
        let crc = u32::from_le_bytes([header[14], header[15], header[16], header[17]]);
        Ok(Self {
            inflate: DeflateDecoder::new(reader),
            crc: Crc::new(),
            expected_crc: (!crc_follows_data).then_some(crc),
            finished: false,
        })
    }

    fn check_crc(&mut self) -> io::Result<()> {
        let expected = match self.expected_crc {
            Some(crc) => crc,
            None => {
                let mut word = [0u8; 4];
                self.inflate.get_mut().read_exact(&mut word)?;
                if word == *b"PK\x07\x08" {
                    self.inflate.get_mut().read_exact(&mut word)?;
                }
                u32::from_le_bytes(word)
            }
        };
        if expected != self.crc.sum() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "ZIP corrompido ou incompleto (CRC-32 não confere)",
            ));
        }
        Ok(())
    }
}

impl<R: Read> Read for ZipEntry<R> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if self.finished || output.is_empty() {
            return Ok(0);
        }
        let n = self.inflate.read(output)?;
        self.crc.update(&output[..n]);
        if n == 0 {
            self.check_crc()?;
            self.finished = true;
        }
        Ok(n)
    }
}

/// Percorre as linhas de um texto sem convertê-las. `visit` devolve `false` para parar.
///
/// Só a quebra de linha é retirada: em arquivos de largura fixa, espaços no fim são campos vazios.
pub fn for_each_line(
    reader: impl Read,
    mut visit: impl FnMut(&[u8]) -> Result<bool, PortError>,
) -> Result<(), PortError> {
    let mut reader = BufReader::with_capacity(256 * 1024, reader);
    let mut line = Vec::new();
    while reader.read_until(b'\n', &mut line).map_err(read_error)? > 0 {
        let content = line.strip_suffix(b"\n").unwrap_or(&line);
        if !visit(content.strip_suffix(b"\r").unwrap_or(content))? {
            break;
        }
        line.clear();
    }
    Ok(())
}

/// Baixa `uri` e processa o conteúdo em uma thread própria, registrando a origem no resultado.
pub async fn read_remote(
    transport: &dyn TransportPort,
    uri: &str,
    decode: impl FnOnce(Box<dyn Read + Send>) -> Result<RecordBatch, PortError> + Send + 'static,
) -> Result<RecordBatch, PortError> {
    let reader = transport.fetch_stream(uri).await?;
    with_source_uri(run_blocking(move || decode(reader)).await?, uri)
}

/// Executa um processamento demorado sem travar as demais tarefas assíncronas.
pub async fn run_blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, PortError> + Send + 'static,
) -> Result<T, PortError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| PortError::TransformationError(format!("Falha no processamento: {e}")))?
}

/// UF pedida, como (sigla, código IBGE). `None` significa o país inteiro.
pub fn uf_filter(
    params: &DataQueryParams,
) -> Result<Option<(&'static str, &'static str)>, PortError> {
    match params.jurisdiction_code.as_deref() {
        None => Ok(None),
        Some(all) if ["BR", "BRA"].iter().any(|br| all.eq_ignore_ascii_case(br)) => Ok(None),
        Some(uf) => resolve_uf(uf).map(Some),
    }
}

/// Mês pedido, no formato AAAAMM.
#[must_use]
pub fn month_filter(params: &DataQueryParams) -> Option<String> {
    params
        .month
        .map(|month| format!("{}{month:02}", params.year))
}

pub fn row_limit(params: &DataQueryParams) -> Result<usize, PortError> {
    match params.extra_filters.get(ROW_LIMIT_FILTER) {
        None => Ok(usize::MAX),
        Some(text) => text.parse().map_err(|_| {
            PortError::ValidationError(format!("'{ROW_LIMIT_FILTER}' inválido: '{text}'"))
        }),
    }
}

/// Recusa anos que a fonte não publica, em vez de devolver uma tabela vazia.
pub fn check_year(
    source: &str,
    params: &DataQueryParams,
    available: &[u16],
) -> Result<(), PortError> {
    if available.contains(&params.year) {
        return Ok(());
    }
    let list: Vec<String> = available.iter().map(u16::to_string).collect();
    Err(PortError::ResourceNotFound(format!(
        "{source} não tem dados de {}. Anos disponíveis: {}",
        params.year,
        list.join(", ")
    )))
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write;
    use std::sync::Arc;

    use arrow::array::{Array, AsArray};
    use arrow::datatypes::{Field, Schema, UInt8Type};
    use proptest::prelude::*;
    use zip::write::SimpleFileOptions;

    use super::*;

    pub(crate) fn zip_with(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        for (name, content) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(content).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn unzip(bytes: &[u8]) -> Result<Vec<u8>, String> {
        let mut output = Vec::new();
        ZipEntry::open(bytes)
            .map_err(|e| e.to_string())?
            .read_to_end(&mut output)
            .map_err(|e| e.to_string())?;
        Ok(output)
    }

    #[test]
    fn test_zip_entry_detects_truncation_and_corruption() {
        let content: Vec<u8> = (0..50_000u32).flat_map(|i| (i * i).to_le_bytes()).collect();
        let zip = zip_with(&[("a.bin", &content)]);
        assert_eq!(unzip(&zip).unwrap(), content);
        for size in [10, 30, 200, zip.len() / 2] {
            assert!(unzip(&zip[..size]).is_err(), "{size} bytes");
        }
        let mut corrupt = zip.clone();
        let middle = zip.len() / 2;
        corrupt[middle] ^= 1;
        assert!(unzip(&corrupt).is_err());
        assert!(unzip(b"<html>pagina de erro, bem longa mesmo</html>").is_err());
    }

    /// Monta o ZIP à mão com o CRC depois dos dados, como nos arquivos do SISVAN e do BPS.
    #[test]
    fn test_zip_entry_with_trailing_crc() {
        let content = b"CO_MUNICIPIO_IBGE;SG_UF\r\n120040;AC\r\n";
        let mut deflate =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        deflate.write_all(content).unwrap();
        let packed = deflate.finish().unwrap();
        let mut crc = Crc::new();
        crc.update(content);
        for signature in [&b"PK\x07\x08"[..], b""] {
            let mut zip = b"PK\x03\x04\x14\0\x08\x08\x08\0".to_vec();
            zip.extend([0u8; 16]);
            zip.extend([1, 0, 0, 0, b'a']);
            zip.extend(&packed);
            zip.extend(signature);
            zip.extend(crc.sum().to_le_bytes());
            assert_eq!(unzip(&zip).unwrap(), content);
            let at = zip.len() - 1;
            zip[at] ^= 1;
            assert!(unzip(&zip).is_err());
        }
    }

    #[test]
    fn test_csv_table() {
        let text =
            b"\"UF\";Munic\xedpio;valor\r\n\"AC\";\" Bras\xedl\xe9ia \";\"17,65\"\r\nSP;;\r\n";
        let mut table = CsvTable::new(&text[..], b';', TextEncoding::Latin1).unwrap();
        let (uf, city) = (
            table.column("UF").unwrap(),
            table.column("MUNICÍPIO").unwrap(),
        );
        assert!(table.column("CEP").is_err());
        assert!(table.advance().unwrap());
        assert!(table.equals(uf, "AC"));
        assert_eq!(table.text(city).unwrap(), "Brasíléia");
        assert_eq!(table.number(2), Some(17.65));
        assert!(table.advance().unwrap());
        assert_eq!((table.text(city), table.number(2)), (None, None));
        assert!(!table.advance().unwrap());
    }

    #[test]
    fn test_writer_rejects_wrong_rows_and_nulls_out_of_range() {
        let schema = Arc::new(Schema::new(vec![
            Field::new("name", DataType::Utf8, false),
            Field::new("age", DataType::UInt8, true),
        ]));
        let mut writer = BatchWriter::new(schema.clone()).unwrap();
        for age in [40.0, 300.0, -1.0, 1.5] {
            writer.push(["a".into(), Cell::Number(age)]).unwrap();
        }
        assert_eq!(writer.rows(), 4);
        let batch = writer.finish().unwrap();
        let ages = batch.column(1).as_primitive::<UInt8Type>();
        assert_eq!((ages.value(0), ages.null_count()), (40, 3));

        let mut writer = BatchWriter::new(schema.clone()).unwrap();
        assert!(writer.push(["a".into()]).is_err());
        let mut writer = BatchWriter::new(schema.clone()).unwrap();
        assert!(writer.push([Cell::Number(1.0), Cell::Null]).is_err());
        let mut writer = BatchWriter::new(schema).unwrap();
        writer.push([Cell::Null, Cell::Null]).unwrap();
        assert!(writer.finish().is_err(), "nulo em coluna obrigatória");
    }

    #[test]
    fn test_detects_delimiter() {
        for text in ["A;B,C\n1;2", "A,B\n1,2"] {
            let mut table = CsvTable::detect(text.as_bytes(), TextEncoding::Utf8).unwrap();
            assert!(table.advance().unwrap());
            assert_eq!(table.number(1), Some(2.0), "{text}");
        }
    }

    #[test]
    fn test_brazilian_numbers() {
        for (text, number) in [
            ("7.500", 7500.0),
            ("R$ 3,7800", 3.78),
            ("R$ 1.234,56", 1234.56),
            ("R$ 9.876,", 9876.0),
        ] {
            assert_eq!(parse_brazilian_number(text), Some(number), "{text}");
        }
        assert_eq!(parse_brazilian_number("-"), None);
    }

    proptest! {
        #[test]
        fn prop_parse_number_accepts_comma_and_point(number in -1e6f64..1e6) {
            let text = format!("{number:.3}");
            let expected: f64 = text.parse().unwrap();
            prop_assert_eq!(parse_number(&text), Some(expected));
            prop_assert_eq!(parse_number(&text.replace('.', ",")), Some(expected));
        }
    }
}
