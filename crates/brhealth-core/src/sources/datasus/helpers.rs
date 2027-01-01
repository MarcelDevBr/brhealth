// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Funções utilitárias seguras para extração colunar dos microdados DATASUS.

use arrow::array::{
    Array, ArrayRef, BooleanArray, Date32Array, Float32Array, Float64Array, Float64Builder,
    Int32Array, Int64Array, StringArray, StringBuilder, UInt8Array, UInt8Builder, UInt16Array,
    UInt16Builder, UInt32Array, UInt32Builder, new_null_array,
};
use arrow::datatypes::DataType;
use arrow::record_batch::RecordBatch;
use chrono::{Datelike, NaiveDate, TimeDelta};
use std::sync::Arc;

use crate::domain::analytics::csap::is_csap;
use crate::domain::schema::default_values::DEFAULT_IBGE_MUNICIPALITY;
use crate::domain::transforms::ibge::{harmonize_ibge_code, harmonize_ibge_code_to_buf};

#[inline]
fn get_typed_col<'a, T: 'static>(batch: &'a RecordBatch, col_name: &str) -> Option<&'a T> {
    let idx = batch.schema().index_of(col_name).ok()?;
    batch.column(idx).as_any().downcast_ref::<T>()
}

/// Extrai com segurança uma fatia de string de uma coluna do `RecordBatch`.
#[inline]
pub fn get_str_value<'a>(batch: &'a RecordBatch, col_name: &str, row: usize) -> Option<&'a str> {
    let col = get_typed_col::<StringArray>(batch, col_name)?;
    col.is_valid(row).then(|| col.value(row).trim())
}

/// Extrai uma data, em coluna `Date32` ou em texto (ver [`parse_datasus_date`]).
pub fn get_date32_value(batch: &RecordBatch, col_name: &str, row: usize) -> Option<i32> {
    match get_typed_col::<Date32Array>(batch, col_name) {
        Some(col) => col.is_valid(row).then(|| col.value(row)),
        None => get_str_value(batch, col_name, row).and_then(parse_datasus_date),
    }
}

/// Converte as datas em texto do DATASUS em dias desde 1970-01-01.
///
/// Aceita `DDMMAAAA` (SIM, SINASC), `AAAAMMDD` (SIH) e a competência `AAAAMM` (SIA), que vira o
/// primeiro dia do mês. Com anos de 1900 a 2099, os dois formatos de 8 dígitos nunca se
/// confundem: lido no formato errado, o texto teria mês 19 ou 20.
#[must_use]
pub fn parse_datasus_date(text: &str) -> Option<i32> {
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let build = |year: &str, month: &str, day: &str| {
        let year: i32 = year.parse().ok()?;
        if !(1900..=2099).contains(&year) {
            return None;
        }
        NaiveDate::from_ymd_opt(year, month.parse().ok()?, day.parse().ok()?)
    };
    let date = match text.len() {
        8 => build(&text[4..], &text[2..4], &text[..2])
            .or_else(|| build(&text[..4], &text[4..6], &text[6..])),
        6 => build(&text[..4], &text[4..], "01"),
        _ => None,
    }?;
    days_since_epoch(date)
}

fn days_since_epoch(date: NaiveDate) -> Option<i32> {
    i32::try_from((date - NaiveDate::default()).num_days()).ok()
}

/// Data no formato DD/MM/AAAA ou DD/MM/AA, em dias desde 1970-01-01.
#[must_use]
pub fn parse_slash_date(text: &str) -> Option<i32> {
    let text = text.trim();
    let format = if text.len() == 8 {
        "%d/%m/%y"
    } else {
        "%d/%m/%Y"
    };
    NaiveDate::parse_from_str(text, format)
        .ok()
        .and_then(days_since_epoch)
}

/// Mês (1 a 12) de uma data em dias desde 1970-01-01.
#[must_use]
pub fn month_of(days: i32) -> Option<u32> {
    NaiveDate::default()
        .checked_add_signed(TimeDelta::days(i64::from(days)))
        .map(|date| date.month())
}

/// Data no formato AAAA-MM-DD ou AAAA/MM/DD, com ou sem hora depois, em dias desde 1970-01-01.
#[must_use]
pub fn parse_iso_date(text: &str) -> Option<i32> {
    let day = text.trim().get(..10)?.replace('/', "-");
    NaiveDate::parse_from_str(&day, "%Y-%m-%d")
        .ok()
        .and_then(days_since_epoch)
}

/// Extrai com segurança um valor numérico de ponto flutuante `f64` do `RecordBatch`.
#[inline]
pub fn get_float64_value(batch: &RecordBatch, col_name: &str, row: usize) -> Option<f64> {
    let idx = batch.schema().index_of(col_name).ok()?;
    let col = batch.column(idx);
    if let Some(flt_col) = col.as_any().downcast_ref::<Float64Array>() {
        flt_col.is_valid(row).then(|| flt_col.value(row))
    } else if let Some(flt_col) = col.as_any().downcast_ref::<Float32Array>() {
        flt_col.is_valid(row).then(|| flt_col.value(row) as f64)
    } else if let Some(i64_col) = col.as_any().downcast_ref::<Int64Array>() {
        i64_col.is_valid(row).then(|| i64_col.value(row) as f64)
    } else if let Some(str_col) = col.as_any().downcast_ref::<StringArray>() {
        str_col
            .is_valid(row)
            .then(|| str_col.value(row).trim().parse::<f64>().ok())
            .flatten()
    } else {
        None
    }
}

/// Extrai com segurança um valor `u32` de uma coluna do `RecordBatch`.
#[inline]
pub fn get_u32_value(batch: &RecordBatch, col_name: &str, row: usize) -> Option<u32> {
    let idx = batch.schema().index_of(col_name).ok()?;
    let col = batch.column(idx);
    if let Some(u32_col) = col.as_any().downcast_ref::<UInt32Array>() {
        u32_col.is_valid(row).then(|| u32_col.value(row))
    } else if let Some(u16_col) = col.as_any().downcast_ref::<UInt16Array>() {
        u16_col.is_valid(row).then(|| u16_col.value(row) as u32)
    } else if let Some(u8_col) = col.as_any().downcast_ref::<UInt8Array>() {
        u8_col.is_valid(row).then(|| u8_col.value(row) as u32)
    } else if let Some(i64_col) = col.as_any().downcast_ref::<Int64Array>() {
        i64_col
            .is_valid(row)
            .then(|| u32::try_from(i64_col.value(row)).ok())
            .flatten()
    } else if let Some(i32_col) = col.as_any().downcast_ref::<Int32Array>() {
        i32_col
            .is_valid(row)
            .then(|| u32::try_from(i32_col.value(row)).ok())
            .flatten()
    } else if let Some(str_col) = col.as_any().downcast_ref::<StringArray>() {
        str_col
            .is_valid(row)
            .then(|| str_col.value(row).trim().parse::<u32>().ok())
            .flatten()
    } else {
        None
    }
}

/// Extrai com segurança um valor `u16` de uma coluna do `RecordBatch`.
#[inline]
pub fn get_u16_value(batch: &RecordBatch, col_name: &str, row: usize) -> Option<u16> {
    get_u32_value(batch, col_name, row).and_then(|v| u16::try_from(v).ok())
}

/// Extrai com segurança um valor `u8` de uma coluna do `RecordBatch`.
#[inline]
pub fn get_u8_value(batch: &RecordBatch, col_name: &str, row: usize) -> Option<u8> {
    get_u32_value(batch, col_name, row).and_then(|v| u8::try_from(v).ok())
}

/// Extrai com segurança um valor booleano de uma coluna do `RecordBatch`.
#[inline]
pub fn get_bool_value(batch: &RecordBatch, col_name: &str, row: usize) -> Option<bool> {
    let idx = batch.schema().index_of(col_name).ok()?;
    let col = batch.column(idx);
    if let Some(bool_col) = col.as_any().downcast_ref::<arrow::array::BooleanArray>() {
        bool_col.is_valid(row).then(|| bool_col.value(row))
    } else if let Some(str_col) = col.as_any().downcast_ref::<StringArray>() {
        if str_col.is_valid(row) {
            let s = str_col.value(row).trim().to_uppercase();
            match s.as_str() {
                "1" | "S" | "SIM" | "T" | "TRUE" => Some(true),
                "0" | "N" | "NAO" | "NÃO" | "F" | "FALSE" => Some(false),
                _ => None,
            }
        } else {
            None
        }
    } else {
        None
    }
}

/// Constrói um array de nulos de alta performance $O(1)$ para um tipo de dado.
#[inline]
pub fn build_null_col(data_type: &DataType, len: usize) -> ArrayRef {
    new_null_array(data_type, len)
}

/// Constrói uma coluna com valor constante de string sem alocações repetidas.
#[inline]
pub fn build_constant_str_col(val: &str, len: usize) -> ArrayRef {
    Arc::new(StringArray::from_iter_values(std::iter::repeat_n(val, len)))
}

/// Constrói a coluna canônica de identificador de registro (`record_id`).
pub fn build_record_id_col(
    batch: &RecordBatch,
    col_name: &str,
    prefix: &str,
    num_rows: usize,
) -> ArrayRef {
    let mut builder = StringBuilder::with_capacity(num_rows, num_rows * 12);
    let str_col = get_typed_col::<StringArray>(batch, col_name);
    for i in 0..num_rows {
        if let Some(col) = str_col
            && col.is_valid(i)
        {
            let id = col.value(i).trim();
            if !id.is_empty() {
                builder.append_value(id);
                continue;
            }
        }
        builder.append_value(format!("{prefix}_{i}"));
    }
    Arc::new(builder.finish())
}

/// Constrói a coluna canônica de município harmonizado para 7 dígitos do IBGE sem alocações em heap.
pub fn build_harmonized_ibge_col(batch: &RecordBatch, col_name: &str, num_rows: usize) -> ArrayRef {
    let mut builder = StringBuilder::with_capacity(num_rows, num_rows * 7);
    let str_col = get_typed_col::<StringArray>(batch, col_name);
    for i in 0..num_rows {
        if let Some(col) = str_col
            && col.is_valid(i)
        {
            let m = col.value(i).trim();
            if let Ok(buf) = harmonize_ibge_code_to_buf(m)
                && let Ok(s) = std::str::from_utf8(&buf)
            {
                builder.append_value(s);
                continue;
            }
        }
        builder.append_value(DEFAULT_IBGE_MUNICIPALITY);
    }
    Arc::new(builder.finish())
}

/// Constrói a coluna de município com 7 dígitos; código ausente ou inválido vira nulo.
pub fn build_ibge_opt_col(batch: &RecordBatch, col_name: &str, num_rows: usize) -> ArrayRef {
    Arc::new(StringArray::from_iter((0..num_rows).map(|i| {
        get_str_value(batch, col_name, i)
            .filter(|code| !code.trim_start_matches('0').is_empty())
            .and_then(|code| harmonize_ibge_code(code).ok())
    })))
}

/// Idade máxima aceita. Acima dela, o valor é erro de digitação na origem.
const MAX_AGE_YEARS: u16 = 130;

/// Idade em anos completos a partir do código do SINAN: unidade (1 = hora, 2 = dia, 3 = mês,
/// 4 = ano) seguida de três dígitos. Ex.: `4025` = 25 anos, `3006` = 6 meses = 0 anos.
///
/// Arquivos antigos usam letra na unidade (`H`, `D`, `M`, `A`): `A015` = 15 anos.
#[must_use]
pub fn decode_sinan_age(code: &str) -> Option<u16> {
    let value: u16 = code.get(1..).filter(|v| v.len() == 3)?.parse().ok()?;
    match code.as_bytes()[0] {
        b'1'..=b'3' | b'H' | b'D' | b'M' => Some(0),
        b'4' | b'A' => (value <= MAX_AGE_YEARS).then_some(value),
        _ => None,
    }
}

/// Constrói a coluna canônica de sexo biológico ("M", "F", "U").
pub fn build_sex_col(batch: &RecordBatch, col_name: &str, num_rows: usize) -> ArrayRef {
    let mut builder = StringBuilder::with_capacity(num_rows, num_rows * 2);
    let str_col = get_typed_col::<StringArray>(batch, col_name);
    for i in 0..num_rows {
        let s = if let Some(col) = str_col
            && col.is_valid(i)
        {
            match col.value(i).trim() {
                "1" | "M" => "M",
                "2" | "F" => "F",
                _ => "U",
            }
        } else {
            "U"
        };
        builder.append_value(s);
    }
    Arc::new(builder.finish())
}

/// Constrói a coluna canônica de raça/etnia conforme categorização do DATASUS/IBGE.
pub fn build_race_col(batch: &RecordBatch, col_name: &str, num_rows: usize) -> ArrayRef {
    let mut builder = StringBuilder::with_capacity(num_rows, num_rows * 8);
    let str_col = get_typed_col::<StringArray>(batch, col_name);
    for i in 0..num_rows {
        if let Some(col) = str_col
            && col.is_valid(i)
        {
            match col.value(i).trim() {
                "1" => builder.append_value("Branca"),
                "2" => builder.append_value("Preta"),
                "3" => builder.append_value("Amarela"),
                "4" => builder.append_value("Parda"),
                "5" => builder.append_value("Indígena"),
                _ => builder.append_null(),
            }
        } else {
            builder.append_null();
        }
    }
    Arc::new(builder.finish())
}

/// Constrói coluna `Date32` (nulo se ausente ou inválida).
pub fn build_date32_opt_col(batch: &RecordBatch, col_name: &str, num_rows: usize) -> ArrayRef {
    Arc::new(Date32Array::from_iter(
        (0..num_rows).map(|i| get_date32_value(batch, col_name, i)),
    ))
}

/// Constrói coluna `Utf8` com valor padrão caso nulo.
pub fn build_str_col(
    batch: &RecordBatch,
    col_name: &str,
    default_val: &str,
    num_rows: usize,
) -> ArrayRef {
    let mut builder = StringBuilder::with_capacity(num_rows, num_rows * default_val.len().max(6));
    let str_col = get_typed_col::<StringArray>(batch, col_name);
    for i in 0..num_rows {
        let s = if let Some(col) = str_col
            && col.is_valid(i)
        {
            col.value(i).trim()
        } else {
            default_val
        };
        builder.append_value(s);
    }
    Arc::new(builder.finish())
}

/// Constrói coluna `Utf8` opcional (nulo se ausente).
pub fn build_str_opt_col(
    batch: &RecordBatch,
    col_name: &str,
    avg_len: usize,
    num_rows: usize,
) -> ArrayRef {
    let mut builder = StringBuilder::with_capacity(num_rows, num_rows * avg_len);
    let str_col = get_typed_col::<StringArray>(batch, col_name);
    for i in 0..num_rows {
        if let Some(col) = str_col
            && col.is_valid(i)
        {
            let s = col.value(i).trim();
            if s.is_empty() {
                builder.append_null();
            } else {
                builder.append_value(s);
            }
        } else {
            builder.append_null();
        }
    }
    Arc::new(builder.finish())
}

/// Constrói coluna `UInt8` opcional (nulo se ausente).
pub fn build_u8_opt_col(batch: &RecordBatch, col_name: &str, num_rows: usize) -> ArrayRef {
    let mut builder = UInt8Builder::with_capacity(num_rows);
    for i in 0..num_rows {
        if let Some(v) = get_u8_value(batch, col_name, i) {
            builder.append_value(v);
        } else {
            builder.append_null();
        }
    }
    Arc::new(builder.finish())
}

/// Constrói coluna `UInt16` com valor padrão caso nulo.
pub fn build_u16_col(
    batch: &RecordBatch,
    col_name: &str,
    default_val: u16,
    num_rows: usize,
) -> ArrayRef {
    let mut builder = UInt16Builder::with_capacity(num_rows);
    for i in 0..num_rows {
        builder.append_value(get_u16_value(batch, col_name, i).unwrap_or(default_val));
    }
    Arc::new(builder.finish())
}

/// Constrói coluna `UInt16` opcional (nulo se ausente).
pub fn build_u16_opt_col(batch: &RecordBatch, col_name: &str, num_rows: usize) -> ArrayRef {
    let mut builder = UInt16Builder::with_capacity(num_rows);
    for i in 0..num_rows {
        if let Some(v) = get_u16_value(batch, col_name, i) {
            builder.append_value(v);
        } else {
            builder.append_null();
        }
    }
    Arc::new(builder.finish())
}

/// Constrói coluna `UInt32` com valor padrão caso nulo.
pub fn build_u32_col(
    batch: &RecordBatch,
    col_name: &str,
    default_val: u32,
    num_rows: usize,
) -> ArrayRef {
    let mut builder = UInt32Builder::with_capacity(num_rows);
    for i in 0..num_rows {
        builder.append_value(get_u32_value(batch, col_name, i).unwrap_or(default_val));
    }
    Arc::new(builder.finish())
}

/// Constrói coluna `Float64` com valor padrão caso nulo.
pub fn build_f64_col(
    batch: &RecordBatch,
    col_name: &str,
    default_val: f64,
    num_rows: usize,
) -> ArrayRef {
    let mut builder = Float64Builder::with_capacity(num_rows);
    for i in 0..num_rows {
        builder.append_value(get_float64_value(batch, col_name, i).unwrap_or(default_val));
    }
    Arc::new(builder.finish())
}

/// Constrói coluna de idade em anos calculada a partir do padrão de codificação DATASUS/SIM.
pub fn build_sim_age_col(batch: &RecordBatch, col_name: &str, num_rows: usize) -> ArrayRef {
    let mut age_builder = UInt16Builder::with_capacity(num_rows);
    for i in 0..num_rows {
        let age_val = get_str_value(batch, col_name, i).and_then(|raw_idade| {
            if raw_idade.len() == 3 {
                let unit = &raw_idade[0..1];
                let value: u16 = raw_idade[1..3].parse().unwrap_or(0);
                match unit {
                    "4" => Some(value),
                    "5" => Some(100 + value),
                    _ => Some(0),
                }
            } else {
                None
            }
        });
        if let Some(a) = age_val {
            age_builder.append_value(a);
        } else {
            age_builder.append_null();
        }
    }
    Arc::new(age_builder.finish())
}

/// Constrói coluna booleana comparando o código, em texto ou número, com `true_value`.
///
/// Coluna ausente ou valor em branco vira nulo: não informado não é o mesmo que "não".
pub fn build_computed_bool_col(
    batch: &RecordBatch,
    col_name: &str,
    true_value: &str,
    num_rows: usize,
) -> ArrayRef {
    let ints = get_typed_col::<Int64Array>(batch, col_name);
    Arc::new(BooleanArray::from_iter((0..num_rows).map(|i| {
        match ints {
            Some(col) => col
                .is_valid(i)
                .then(|| true_value.parse() == Ok(col.value(i))),
            None => get_str_value(batch, col_name, i).map(|s| s == true_value),
        }
    })))
}

/// Constrói a coluna que indica se o diagnóstico está na lista de CSAP.
///
/// Diagnóstico ausente conta como fora da lista, pois a coluna não aceita nulo.
pub fn build_csap_col(batch: &RecordBatch, col_name: &str, num_rows: usize) -> ArrayRef {
    Arc::new(BooleanArray::from_iter((0..num_rows).map(|i| {
        Some(get_str_value(batch, col_name, i).is_some_and(is_csap))
    })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::datatypes::{Field, Schema};

    fn day(y: i32, m: u32, d: u32) -> Option<i32> {
        let date = NaiveDate::from_ymd_opt(y, m, d)?;
        i32::try_from((date - NaiveDate::default()).num_days()).ok()
    }

    #[test]
    fn test_slash_and_iso_dates() {
        // 2022-01-20
        for text in ["20/01/2022", "20/01/22"] {
            assert_eq!(parse_slash_date(text), Some(19012), "{text}");
        }
        for text in ["2022-01-20", "2022/01/20 00:00:00.000"] {
            assert_eq!(parse_iso_date(text), Some(19012), "{text}");
        }
        assert_eq!(parse_slash_date("31/02/2022"), None);
        assert_eq!(parse_iso_date("2022"), None);
    }

    #[test]
    fn test_parse_datasus_date() {
        assert_eq!(parse_datasus_date("25122022"), day(2022, 12, 25));
        assert_eq!(parse_datasus_date("20221225"), day(2022, 12, 25));
        assert_eq!(parse_datasus_date("20122012"), day(2012, 12, 20));
        assert_eq!(parse_datasus_date("20111220"), day(2011, 12, 20));
        assert_eq!(parse_datasus_date("202201"), day(2022, 1, 1));
        for invalid in ["", "00000000", "31022022", "2022-1-1", "99999999", "202213"] {
            assert_eq!(parse_datasus_date(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn test_decode_sinan_age() {
        for (code, years) in [
            ("4025", Some(25)),
            ("4102", Some(102)),
            ("3006", Some(0)),
            ("A015", Some(15)),
            ("M006", Some(0)),
            ("4401", None),
            ("0", None),
            ("", None),
            ("9999", None),
        ] {
            assert_eq!(decode_sinan_age(code), years, "{code}");
        }
    }

    #[test]
    fn test_computed_bool_accepts_numbers_and_keeps_missing_as_null() {
        let batch = RecordBatch::try_new(
            Arc::new(Schema::new(vec![Field::new("M", DataType::Int64, true)])),
            vec![Arc::new(Int64Array::from(vec![Some(1), Some(0), None]))],
        )
        .unwrap();
        let col = build_computed_bool_col(&batch, "M", "1", 3);
        let expected = BooleanArray::from(vec![Some(true), Some(false), None]);
        assert_eq!(col.as_ref(), &expected as &dyn Array);
        assert_eq!(build_computed_bool_col(&batch, "X", "1", 3).null_count(), 3);
    }
}
