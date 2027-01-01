// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Junções Espaciais Vetorizadas em Memória Contígua (Apache Arrow).
//!
//! Executa *Spatial Joins* colunares de altíssimo desempenho baseados em chaves discretas
//! inteiras `UInt64` (células hexagonais Uber H3 ou quadrículas Google S2), cruzando
//! eventos de saúde com matrizes climáticas (ERA5 / INMET) sem intersecções geométricas lentas.

use std::collections::HashMap;
use std::sync::Arc;

use arrow::array::{Array, AsArray, RecordBatch, UInt64Array};
use arrow::datatypes::{DataType, Field, Schema};

use crate::domain::ports::outbound::PortError;

/// Executa um Spatial Join interno (*Inner Join*) entre dois lotes colunares baseado em chave espacial `UInt64`.
///
/// Cruza, por exemplo, registros de notificação de arboviroses com séries climáticas
/// na mesma célula.
///
/// Cada linha da esquerda aparece uma vez para cada linha da direita com a mesma chave, como no
/// `INNER JOIN` do SQL. Se o lote direito tem várias linhas por célula (por exemplo, uma por dia),
/// agregue-o antes para não contar eventos repetidos. Chaves nulas não se combinam. Colunas do
/// lote direito com nome já usado recebem o sufixo `_right`.
pub fn spatial_join_on_index(
    left_batch: &RecordBatch,
    right_batch: &RecordBatch,
    index_col_name: &str,
) -> Result<RecordBatch, PortError> {
    let left_col = left_batch.column_by_name(index_col_name).ok_or_else(|| {
        PortError::ValidationError(format!(
            "Coluna de índice '{index_col_name}' não encontrada no lote esquerdo"
        ))
    })?;
    let right_col = right_batch.column_by_name(index_col_name).ok_or_else(|| {
        PortError::ValidationError(format!(
            "Coluna de índice '{index_col_name}' não encontrada no lote direito"
        ))
    })?;

    if left_col.data_type() != &DataType::UInt64 || right_col.data_type() != &DataType::UInt64 {
        return Err(PortError::ValidationError(
            "Spatial Join discreto requer coluna de chave do tipo UInt64 (H3 ou S2)".into(),
        ));
    }

    let left_keys = left_col.as_primitive::<arrow::datatypes::UInt64Type>();
    let right_keys = right_col.as_primitive::<arrow::datatypes::UInt64Type>();

    // Todas as linhas do lote direito em cada célula
    let mut right_index: HashMap<u64, Vec<u64>> = HashMap::with_capacity(right_batch.num_rows());
    for (row, key) in (0u64..).zip(right_keys.iter()) {
        if let Some(key) = key {
            right_index.entry(key).or_default().push(row);
        }
    }

    let mut left_rows = Vec::new();
    let mut right_rows = Vec::new();
    for (row, key) in (0u64..).zip(left_keys.iter()) {
        for &right_row in key.and_then(|k| right_index.get(&k)).into_iter().flatten() {
            left_rows.push(row);
            right_rows.push(right_row);
        }
    }
    let left_rows = UInt64Array::from(left_rows);
    let right_rows = UInt64Array::from(right_rows);

    let left_schema = left_batch.schema();
    let mut fields: Vec<Arc<Field>> = left_schema.fields().to_vec();
    let mut columns = Vec::with_capacity(left_batch.num_columns() + right_batch.num_columns());
    let take = |column: &dyn Array, rows: &UInt64Array| {
        arrow::compute::take(column, rows, None)
            .map_err(|e| PortError::TransformationError(e.to_string()))
    };
    for column in left_batch.columns() {
        columns.push(take(column.as_ref(), &left_rows)?);
    }
    for (field, column) in right_batch
        .schema()
        .fields()
        .iter()
        .zip(right_batch.columns())
    {
        if field.name() == index_col_name {
            continue;
        }
        let mut name = field.name().clone();
        while fields.iter().any(|existing| *existing.name() == name) {
            name.push_str("_right");
        }
        fields.push(Arc::new(field.as_ref().clone().with_name(name)));
        columns.push(take(column.as_ref(), &right_rows)?);
    }

    RecordBatch::try_new(Arc::new(Schema::new(fields)), columns)
        .map_err(|e| PortError::TransformationError(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::array::{Float32Array, StringArray};

    #[test]
    fn test_spatial_join_on_index() {
        let left_schema = Arc::new(Schema::new(vec![
            Field::new("h3_index", DataType::UInt64, false),
            Field::new("disease", DataType::Utf8, false),
        ]));
        let left_keys = Arc::new(UInt64Array::from(vec![100, 200, 300]));
        let left_diseases = Arc::new(StringArray::from(vec!["DENG", "CHIK", "ZIKA"]));
        let left = RecordBatch::try_new(left_schema, vec![left_keys, left_diseases]).unwrap();

        let right_schema = Arc::new(Schema::new(vec![
            Field::new("h3_index", DataType::UInt64, false),
            Field::new("temp_c", DataType::Float32, false),
        ]));
        let right_keys = Arc::new(UInt64Array::from(vec![200, 300, 400]));
        let right_temps = Arc::new(Float32Array::from(vec![28.5, 30.2, 22.1]));
        let right = RecordBatch::try_new(right_schema, vec![right_keys, right_temps]).unwrap();

        let joined = spatial_join_on_index(&left, &right, "h3_index").unwrap();
        assert_eq!(joined.num_rows(), 2); // 200 e 300 coincidem
        assert_eq!(joined.num_columns(), 3); // h3_index, disease, temp_c
        assert_eq!(joined.schema().field(2).name(), "temp_c");
    }
    #[test]
    fn test_spatial_join_keeps_every_match_and_every_column() {
        let batch = |keys: Vec<Option<u64>>, values: Vec<f32>| {
            let schema = Schema::new(vec![
                Field::new("h3_index", DataType::UInt64, true),
                Field::new("value", DataType::Float32, false),
            ]);
            RecordBatch::try_new(
                Arc::new(schema),
                vec![
                    Arc::new(UInt64Array::from(keys)),
                    Arc::new(Float32Array::from(values)),
                ],
            )
            .unwrap()
        };
        let left = batch(vec![Some(1), None, Some(2)], vec![10.0, 20.0, 30.0]);
        let right = batch(vec![Some(1), Some(1), None], vec![1.5, 2.5, 3.5]);

        let joined = spatial_join_on_index(&left, &right, "h3_index").unwrap();
        assert_eq!(joined.num_rows(), 2);
        let right_values = joined
            .column_by_name("value_right")
            .unwrap()
            .as_primitive::<arrow::datatypes::Float32Type>();
        assert_eq!(right_values.values(), &[1.5, 2.5]);

        let none = spatial_join_on_index(&left, &batch(vec![Some(9)], vec![0.0]), "h3_index");
        let none = none.unwrap();
        assert_eq!((none.num_rows(), none.num_columns()), (0, 3));
    }
}
