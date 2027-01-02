// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Retrato de uma tabela e comparação com um retrato anterior da mesma consulta.
//!
//! Serve para perceber que um órgão mudou o arquivo: coluna que sumiu ou ficou vazia, valor que
//! virou sempre o mesmo, linhas perdidas. Não diz se os valores estão certos.

use std::collections::HashSet;

use arrow::array::{Array, ArrayRef, AsArray};
use arrow::compute::cast;
use arrow::datatypes::{DataType, Float64Type};
use arrow::record_batch::RecordBatch;
use arrow::util::display::array_value_to_string;
use serde::{Deserialize, Serialize};

use crate::domain::ports::outbound::PortError;

/// A contagem de valores distintos para aqui: basta saber se a coluna varia.
const MAX_DISTINCT: usize = 50;
/// Queda no preenchimento, em pontos percentuais, que indica quebra.
const FILLED_DROP: f64 = 10.0;
/// Queda relativa nas linhas que indica quebra. Órgãos republicam arquivos com pequenas correções.
const ROWS_DROP: f64 = 0.05;
/// Mudança relativa na média de uma coluna numérica que indica quebra.
const MEAN_CHANGE: f64 = 0.10;

/// Resumo de uma coluna.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnProfile {
    /// Nome.
    pub name: String,
    /// Tipo do Arrow.
    pub data_type: String,
    /// Porcentagem de linhas com valor.
    pub filled_percent: f64,
    /// Valores diferentes, contados até 50.
    pub distinct: usize,
    /// Média, só em colunas numéricas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mean: Option<f64>,
}

/// O que havia no arquivo original, antes da harmonização.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RawFileProfile {
    /// Nome do arquivo.
    pub file: String,
    /// Registros declarados no cabeçalho.
    pub records: usize,
    /// Colunas publicadas.
    pub columns: Vec<String>,
}

/// Retrato do que uma fonte devolveu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableProfile {
    /// Linhas entregues.
    pub rows: usize,
    /// Colunas entregues.
    pub columns: Vec<ColumnProfile>,
    /// Arquivos originais, quando o formato os descreve (`.dbc` e `.dbf`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub raw_files: Vec<RawFileProfile>,
}

impl TableProfile {
    fn raw_records(&self) -> usize {
        self.raw_files.iter().map(|file| file.records).sum()
    }

    /// Cada registro do arquivo original virou uma linha.
    fn keeps_every_record(&self) -> bool {
        !self.raw_files.is_empty() && self.rows == self.raw_records()
    }
}

/// Diferença entre dois retratos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "severity", content = "message", rename_all = "snake_case")]
pub enum Change {
    /// Provável quebra: investigue antes de usar.
    Break(String),
    /// Mudança pequena ou esperada.
    Notice(String),
}

fn profile_column(
    name: &str,
    parts: &[&ArrayRef],
    rows: usize,
) -> Result<ColumnProfile, PortError> {
    let error = |e: arrow::error::ArrowError| PortError::TransformationError(e.to_string());
    let data_type = parts
        .first()
        .map_or(&DataType::Null, |part| part.data_type());
    let mut distinct = HashSet::new();
    let (mut filled, mut sum) = (0usize, 0.0);
    for part in parts {
        filled += part.len() - part.null_count();
        for row in (0..part.len()).filter(|row| part.is_valid(*row)) {
            if distinct.len() >= MAX_DISTINCT {
                break;
            }
            distinct.insert(array_value_to_string(part, row).map_err(error)?);
        }
        if data_type.is_numeric() {
            let numbers = cast(part, &DataType::Float64).map_err(error)?;
            sum += numbers
                .as_primitive::<Float64Type>()
                .iter()
                .flatten()
                .sum::<f64>();
        }
    }
    let round = |value: f64| (value * 1e4).round() / 1e4;
    Ok(ColumnProfile {
        name: name.to_string(),
        data_type: data_type.to_string(),
        filled_percent: round(100.0 * filled as f64 / rows.max(1) as f64),
        distinct: distinct.len(),
        mean: (data_type.is_numeric() && filled > 0).then(|| round(sum / filled as f64)),
    })
}

/// Resume os lotes de uma consulta.
///
/// # Erros
///
/// [`PortError::TransformationError`] se os lotes não tiverem as mesmas colunas.
pub fn profile(batches: &[RecordBatch]) -> Result<TableProfile, PortError> {
    let rows = batches.iter().map(RecordBatch::num_rows).sum();
    let Some(first) = batches.first() else {
        return Ok(TableProfile {
            rows,
            columns: Vec::new(),
            raw_files: Vec::new(),
        });
    };
    let schema = first.schema();
    if batches
        .iter()
        .any(|b| b.schema().fields() != schema.fields())
    {
        return Err(PortError::TransformationError(
            "Lotes da mesma consulta com colunas diferentes".into(),
        ));
    }
    let columns = schema
        .fields()
        .iter()
        .enumerate()
        .map(|(i, field)| {
            let parts: Vec<&ArrayRef> = batches.iter().map(|b| b.column(i)).collect();
            profile_column(field.name(), &parts, rows)
        })
        .collect::<Result<_, _>>()?;
    Ok(TableProfile {
        rows,
        columns,
        raw_files: Vec::new(),
    })
}

fn compare_rows(before: &TableProfile, now: &TableProfile, changes: &mut Vec<Change>) {
    if before.keeps_every_record() && !now.raw_files.is_empty() && !now.keeps_every_record() {
        changes.push(Change::Break(format!(
            "o arquivo tem {} registros e só {} linhas foram entregues",
            now.raw_records(),
            now.rows
        )));
    }
    if before.rows == now.rows {
        return;
    }
    let text = format!("linhas: {} → {}", before.rows, now.rows);
    let lost = (now.rows as f64) < before.rows as f64 * (1.0 - ROWS_DROP);
    changes.push(if lost {
        Change::Break(text)
    } else {
        Change::Notice(text)
    });
}

fn compare_column(before: &ColumnProfile, now: &ColumnProfile, changes: &mut Vec<Change>) {
    let name = &before.name;
    if before.data_type != now.data_type {
        changes.push(Change::Break(format!(
            "'{name}' mudou de tipo: {} → {}",
            before.data_type, now.data_type
        )));
        return;
    }
    if now.distinct == 0 && before.distinct > 0 {
        changes.push(Change::Break(format!("'{name}' ficou vazia")));
        return;
    }
    if now.distinct == 1 && before.distinct > 1 {
        changes.push(Change::Break(format!("'{name}' tem um único valor")));
    }
    let (old, new) = (before.filled_percent, now.filled_percent);
    if old != new {
        let text = format!("'{name}' preenchida: {old:.1}% → {new:.1}%");
        changes.push(if old - new > FILLED_DROP {
            Change::Break(text)
        } else {
            Change::Notice(text)
        });
    }
    if let (Some(old), Some(new)) = (before.mean, now.mean)
        && old != new
    {
        let text = format!("média de '{name}': {old} → {new}");
        changes.push(
            if (new - old).abs() > MEAN_CHANGE * old.abs().max(new.abs()) {
                Change::Break(text)
            } else {
                Change::Notice(text)
            },
        );
    }
}

/// Nomes que só estão na primeira lista.
fn missing<'a>(from: &'a [String], other: &[String]) -> Vec<&'a str> {
    from.iter()
        .filter(|name| !other.contains(name))
        .map(String::as_str)
        .collect()
}

fn compare_raw_files(before: &TableProfile, now: &TableProfile, changes: &mut Vec<Change>) {
    for old in &before.raw_files {
        let Some(new) = now.raw_files.iter().find(|file| file.file == old.file) else {
            changes.push(Change::Break(format!(
                "arquivo '{}' não foi lido",
                old.file
            )));
            continue;
        };
        let gone = missing(&old.columns, &new.columns);
        if !gone.is_empty() {
            changes.push(Change::Break(format!(
                "{} sem as colunas {}",
                old.file,
                gone.join(", ")
            )));
        }
        let added = missing(&new.columns, &old.columns);
        if !added.is_empty() {
            changes.push(Change::Notice(format!(
                "{} com colunas novas: {}",
                old.file,
                added.join(", ")
            )));
        }
    }
}

/// Compara o retrato de agora com o de referência. Sem diferença, a lista vem vazia.
#[must_use]
pub fn compare(before: &TableProfile, now: &TableProfile) -> Vec<Change> {
    let mut changes = Vec::new();
    compare_rows(before, now, &mut changes);
    for old in &before.columns {
        match now.columns.iter().find(|column| column.name == old.name) {
            Some(new) => compare_column(old, new, &mut changes),
            None => changes.push(Change::Break(format!("coluna '{}' sumiu", old.name))),
        }
    }
    for new in &now.columns {
        if !before.columns.iter().any(|column| column.name == new.name) {
            changes.push(Change::Notice(format!("coluna nova: '{}'", new.name)));
        }
    }
    compare_raw_files(before, now, &mut changes);
    changes
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow::array::{Float64Array, StringArray};
    use proptest::prelude::*;

    use super::*;

    fn table(sex: Vec<Option<&str>>, paid: Vec<Option<f64>>) -> TableProfile {
        let batch = RecordBatch::try_from_iter_with_nullable([
            ("sex", Arc::new(StringArray::from(sex)) as ArrayRef, true),
            ("paid", Arc::new(Float64Array::from(paid)) as ArrayRef, true),
        ])
        .unwrap();
        let half = batch.num_rows() / 2;
        profile(&[
            batch.slice(0, half),
            batch.slice(half, batch.num_rows() - half),
        ])
        .unwrap()
    }

    fn reference() -> TableProfile {
        let mut table = table(
            vec![Some("M"), Some("F"), None, Some("F")],
            vec![Some(10.0), Some(20.0), Some(30.0), Some(40.0)],
        );
        table.raw_files = vec![RawFileProfile {
            file: "RDAC2201.dbc".into(),
            records: 4,
            columns: vec!["SEXO".into(), "VAL_TOT".into()],
        }];
        table
    }

    fn breaks(now: &TableProfile) -> Vec<String> {
        compare(&reference(), now)
            .into_iter()
            .filter_map(|change| match change {
                Change::Break(text) => Some(text),
                Change::Notice(_) => None,
            })
            .collect()
    }

    #[test]
    fn profile_describes_every_column() {
        let table = reference();
        assert_eq!(table.rows, 4);
        assert_eq!(table.columns[0].filled_percent, 75.0);
        assert_eq!(
            (table.columns[0].distinct, table.columns[0].mean),
            (2, None)
        );
        assert_eq!(table.columns[1].mean, Some(25.0));
        assert_eq!(profile(&[]).unwrap().rows, 0);
    }

    #[test]
    fn empty_constant_and_sparser_columns_are_breaks() {
        let mut now = reference();
        now.columns[0].distinct = 0;
        now.columns[0].filled_percent = 0.0;
        assert_eq!(breaks(&now), ["'sex' ficou vazia"]);

        let mut now = reference();
        now.columns[0].distinct = 1;
        assert_eq!(breaks(&now), ["'sex' tem um único valor"]);

        let mut now = reference();
        now.columns[0].filled_percent = 64.0;
        assert_eq!(breaks(&now), ["'sex' preenchida: 75.0% → 64.0%"]);
        now.columns[0].filled_percent = 70.0;
        assert!(breaks(&now).is_empty());
        assert_eq!(compare(&reference(), &now).len(), 1);
    }

    #[test]
    fn missing_columns_types_and_values_are_breaks() {
        let mut now = reference();
        now.columns.remove(1);
        assert_eq!(breaks(&now), ["coluna 'paid' sumiu"]);
        assert_eq!(compare(&now, &reference()).len(), 1);

        let mut now = reference();
        now.columns[1].data_type = "Utf8".into();
        assert_eq!(breaks(&now), ["'paid' mudou de tipo: Float64 → Utf8"]);

        let mut now = reference();
        now.columns[1].mean = Some(0.25);
        assert_eq!(breaks(&now), ["média de 'paid': 25 → 0.25"]);
    }

    #[test]
    fn lost_rows_and_raw_columns_are_breaks() {
        let mut now = reference();
        now.rows = 3;
        assert_eq!(
            breaks(&now),
            [
                "o arquivo tem 4 registros e só 3 linhas foram entregues",
                "linhas: 4 → 3"
            ]
        );
        let mut now = reference();
        now.raw_files[0].columns = vec!["SEXO".into(), "NOVA".into()];
        assert_eq!(breaks(&now), ["RDAC2201.dbc sem as colunas VAL_TOT"]);
        now.raw_files.clear();
        assert_eq!(breaks(&now), ["arquivo 'RDAC2201.dbc' não foi lido"]);
    }

    proptest! {
        #[test]
        fn a_table_never_differs_from_itself(
            rows in prop::collection::vec((prop::option::of("[MF]"), prop::option::of(-1e6f64..1e6)), 0..40)
        ) {
            let sex = rows.iter().map(|(sex, _)| sex.as_deref()).collect();
            let table = table(sex, rows.iter().map(|(_, paid)| *paid).collect());
            prop_assert!(compare(&table, &table).is_empty());
            let json = serde_json::to_string(&table).unwrap();
            prop_assert_eq!(serde_json::from_str::<TableProfile>(&json).unwrap(), table);
        }
    }
}
