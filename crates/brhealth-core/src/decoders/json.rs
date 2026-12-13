// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Decodificador nativo de payloads JSON / OData / REST para `RecordBatch` Apache Arrow.
//!
//! Suporta arrays JSON puros (`[{...}]`), envelopes OData (`{"value": [{...}]}`),
//! envelopes OpenAQ (`{"results": [{...}]}`) e envelopes REST (`{"data": [{...}]}`),
//! realizando achatamento determinístico de objetos aninhados via notação de ponto
//! (ex.: `coordinates.latitude`, `date.utc`) com inferência tipada de colunas Arrow.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use arrow::array::{ArrayRef, BooleanBuilder, Float64Builder, Int64Builder, StringBuilder};
use arrow::datatypes::{DataType, Field, Schema};
use arrow::record_batch::RecordBatch;
use serde_json::Value;

use crate::domain::ports::outbound::PortError;

/// Decodificador nativo de payloads JSON e OData para `RecordBatch` Apache Arrow.
#[derive(Debug, Default, Clone)]
pub struct JsonOdataDecoder;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InferredColumnType {
    AllNull,
    Boolean,
    Int64,
    Float64,
    Utf8,
}

impl InferredColumnType {
    fn observe(self, val: &Value) -> Self {
        match val {
            Value::Null => self,
            Value::Bool(_) => match self {
                Self::AllNull | Self::Boolean => Self::Boolean,
                _ => Self::Utf8,
            },
            Value::Number(n) => {
                if n.is_i64() {
                    match self {
                        Self::AllNull | Self::Int64 => Self::Int64,
                        Self::Float64 => Self::Float64,
                        _ => Self::Utf8,
                    }
                } else {
                    match self {
                        Self::AllNull | Self::Int64 | Self::Float64 => Self::Float64,
                        _ => Self::Utf8,
                    }
                }
            }
            Value::String(_) | Value::Array(_) | Value::Object(_) => Self::Utf8,
        }
    }

    fn to_arrow_type(self) -> DataType {
        match self {
            Self::Boolean => DataType::Boolean,
            Self::Int64 => DataType::Int64,
            Self::Float64 => DataType::Float64,
            Self::AllNull | Self::Utf8 => DataType::Utf8,
        }
    }
}

impl JsonOdataDecoder {
    /// Cria uma nova instância de `JsonOdataDecoder`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    /// Achata recursivamente um objeto JSON em um mapa plano `chave.subchave -> Value`.
    fn flatten_object(
        prefix: &str,
        obj: &serde_json::Map<String, Value>,
        out: &mut HashMap<String, Value>,
    ) {
        for (k, v) in obj {
            let full_key = if prefix.is_empty() {
                k.clone()
            } else {
                format!("{prefix}.{k}")
            };
            match v {
                Value::Object(nested) if !nested.is_empty() => {
                    Self::flatten_object(&full_key, nested, out);
                }
                other => {
                    out.insert(full_key, other.clone());
                }
            }
        }
    }

    /// Extrai o vetor de registros de um payload JSON (array direto, OData `value`, OpenAQ `results` ou `data`).
    fn extract_records(root: &Value) -> Result<&[Value], PortError> {
        match root {
            Value::Array(arr) => Ok(arr.as_slice()),
            Value::Object(map) => {
                if let Some(Value::Array(arr)) = map.get("value") {
                    Ok(arr.as_slice())
                } else if let Some(Value::Array(arr)) = map.get("results") {
                    Ok(arr.as_slice())
                } else if let Some(Value::Array(arr)) = map.get("data") {
                    Ok(arr.as_slice())
                } else {
                    Err(PortError::TabularDecodeError(
                        "Objeto JSON não possui array suportado ('value', 'results' ou 'data')"
                            .to_string(),
                    ))
                }
            }
            _ => Err(PortError::TabularDecodeError(
                "Raiz JSON inválida: esperado array ou objeto envelope".to_string(),
            )),
        }
    }

    /// Converte um `serde_json::Value` em representação textual para colunas `Utf8`.
    fn value_to_string(val: &Value) -> String {
        match val {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            other => other.to_string(),
        }
    }

    /// Decodifica um payload JSON/OData/OpenAQ em um `RecordBatch` Apache Arrow.
    ///
    /// Retorna `Err(PortError::TabularDecodeError)` se o buffer estiver vazio,
    /// não for JSON válido ou não contiver registros tabulares.
    pub fn decode_to_record_batch(&self, input: &[u8]) -> Result<RecordBatch, PortError> {
        let stripped = input.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(input);
        if stripped.is_empty() {
            return Err(PortError::TabularDecodeError(
                "Payload JSON vazio".to_string(),
            ));
        }

        let root: Value = serde_json::from_slice(stripped).map_err(|e| {
            PortError::TabularDecodeError(format!("Falha ao fazer parse do payload JSON: {e}"))
        })?;

        let records = Self::extract_records(&root)?;
        if records.is_empty() {
            return Err(PortError::TabularDecodeError(
                "Payload JSON não contém registros".to_string(),
            ));
        }

        let mut flat_rows: Vec<HashMap<String, Value>> = Vec::with_capacity(records.len());
        let mut column_order: Vec<String> = Vec::new();
        let mut seen_cols: HashSet<String> = HashSet::new();

        for (idx, item) in records.iter().enumerate() {
            let obj = item.as_object().ok_or_else(|| {
                PortError::TabularDecodeError(format!(
                    "Registro JSON na posição {idx} não é um objeto"
                ))
            })?;

            let mut flat = HashMap::with_capacity(obj.len());
            Self::flatten_object("", obj, &mut flat);

            // Mantém ordenação determinística das chaves descobertas
            let mut row_keys: Vec<&String> = flat.keys().collect();
            row_keys.sort();
            for key in row_keys {
                if seen_cols.insert(key.clone()) {
                    column_order.push(key.clone());
                }
            }

            flat_rows.push(flat);
        }

        if column_order.is_empty() {
            return Err(PortError::TabularDecodeError(
                "Registros JSON não possuem campos".to_string(),
            ));
        }

        let num_rows = flat_rows.len();
        let mut fields: Vec<Field> = Vec::with_capacity(column_order.len());
        let mut arrays: Vec<ArrayRef> = Vec::with_capacity(column_order.len());

        for col_name in &column_order {
            let mut inferred = InferredColumnType::AllNull;
            for row in &flat_rows {
                if let Some(val) = row.get(col_name) {
                    inferred = inferred.observe(val);
                }
            }

            let arrow_type = inferred.to_arrow_type();
            fields.push(Field::new(col_name, arrow_type, true));

            let col_array: ArrayRef = match inferred {
                InferredColumnType::Boolean => {
                    let mut builder = BooleanBuilder::with_capacity(num_rows);
                    for row in &flat_rows {
                        match row.get(col_name) {
                            Some(Value::Bool(b)) => builder.append_value(*b),
                            _ => builder.append_null(),
                        }
                    }
                    Arc::new(builder.finish())
                }
                InferredColumnType::Int64 => {
                    let mut builder = Int64Builder::with_capacity(num_rows);
                    for row in &flat_rows {
                        match row.get(col_name) {
                            Some(Value::Number(n)) => {
                                if let Some(v) = n.as_i64() {
                                    builder.append_value(v);
                                } else {
                                    builder.append_null();
                                }
                            }
                            _ => builder.append_null(),
                        }
                    }
                    Arc::new(builder.finish())
                }
                InferredColumnType::Float64 => {
                    let mut builder = Float64Builder::with_capacity(num_rows);
                    for row in &flat_rows {
                        match row.get(col_name) {
                            Some(Value::Number(n)) => {
                                if let Some(v) = n.as_f64() {
                                    builder.append_value(v);
                                } else {
                                    builder.append_null();
                                }
                            }
                            _ => builder.append_null(),
                        }
                    }
                    Arc::new(builder.finish())
                }
                InferredColumnType::AllNull | InferredColumnType::Utf8 => {
                    let mut builder = StringBuilder::with_capacity(num_rows, num_rows * 16);
                    for row in &flat_rows {
                        match row.get(col_name) {
                            Some(Value::Null) | None => builder.append_null(),
                            Some(val) => builder.append_value(Self::value_to_string(val)),
                        }
                    }
                    Arc::new(builder.finish())
                }
            };

            arrays.push(col_array);
        }

        let schema = Arc::new(Schema::new(fields));
        RecordBatch::try_new(schema, arrays).map_err(|e| {
            PortError::TabularDecodeError(format!("Falha ao montar RecordBatch JSON: {e}"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::{Float64Array, Int64Array, StringArray};

    #[test]
    fn test_decode_who_odata_payload() {
        let json = br#"{
            "@odata.context": "https://ghoapi.azureedge.net/api/$metadata#WHOSIS_000001",
            "value": [
                {
                    "IndicatorCode": "WHOSIS_000001",
                    "SpatialDim": "BRA",
                    "TimeDim": 2022,
                    "Dim1": "SEX_BTSX",
                    "NumericValue": 75.8,
                    "Low": 75.1,
                    "High": 76.5
                }
            ]
        }"#;

        let decoder = JsonOdataDecoder::new();
        let batch = decoder.decode_to_record_batch(json).unwrap();
        assert_eq!(batch.num_rows(), 1);

        let val_col = batch
            .column_by_name("NumericValue")
            .unwrap()
            .as_any()
            .downcast_ref::<Float64Array>()
            .unwrap();
        assert!((val_col.value(0) - 75.8).abs() < 1e-6);

        let yr_col = batch
            .column_by_name("TimeDim")
            .unwrap()
            .as_any()
            .downcast_ref::<Int64Array>()
            .unwrap();
        assert_eq!(yr_col.value(0), 2022);
    }

    #[test]
    fn test_decode_openaq_nested_results_payload() {
        let json = br#"{
            "results": [
                {
                    "location": "Parque Dom Pedro II",
                    "parameter": "pm25",
                    "value": 18.5,
                    "country": "BR",
                    "date": { "utc": "2024-01-15T12:00:00Z" },
                    "coordinates": { "latitude": -23.5448, "longitude": -46.6277 }
                }
            ]
        }"#;

        let decoder = JsonOdataDecoder::new();
        let batch = decoder.decode_to_record_batch(json).unwrap();
        assert_eq!(batch.num_rows(), 1);

        let utc_col = batch
            .column_by_name("date.utc")
            .unwrap()
            .as_any()
            .downcast_ref::<StringArray>()
            .unwrap();
        assert_eq!(utc_col.value(0), "2024-01-15T12:00:00Z");

        let lat_col = batch
            .column_by_name("coordinates.latitude")
            .unwrap()
            .as_any()
            .downcast_ref::<Float64Array>()
            .unwrap();
        assert!((lat_col.value(0) - (-23.5448)).abs() < 1e-6);
    }

    #[test]
    fn test_reject_invalid_and_empty_json() {
        let decoder = JsonOdataDecoder::new();
        assert!(matches!(
            decoder.decode_to_record_batch(b""),
            Err(PortError::TabularDecodeError(_))
        ));
        assert!(matches!(
            decoder.decode_to_record_batch(&[0u8; 64]),
            Err(PortError::TabularDecodeError(_))
        ));
        assert!(matches!(
            decoder.decode_to_record_batch(br#"{"value": []}"#),
            Err(PortError::TabularDecodeError(_))
        ));
        assert!(matches!(
            decoder.decode_to_record_batch(br#"{"unexpected": 123}"#),
            Err(PortError::TabularDecodeError(_))
        ));
    }
}
