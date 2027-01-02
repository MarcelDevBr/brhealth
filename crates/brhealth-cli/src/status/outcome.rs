// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Classificação do que cada fonte devolveu.

use arrow::array::{Array, Date32Array};
use arrow::record_batch::RecordBatch;
use brhealth_core::domain::integrity::{Change, TableProfile, compare};

#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// Baixou e decodificou. Traz as mudanças pequenas desde a referência.
    Ok {
        rows: usize,
        notices: Vec<String>,
    },
    /// Devolveu dados, mas diferentes da referência de um jeito que indica quebra.
    Changed(Vec<String>),
    /// Devolveu dados, mas com sinal claro de erro.
    Suspect(String),
    /// Respondeu sem nenhuma linha.
    Empty,
    Failed(String),
    /// Só com cadastro no órgão: não há o que verificar pela rede.
    NeedsAccess(String),
}

impl Outcome {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Ok { .. } => "OK",
            Self::Changed(_) => "MUDOU",
            Self::Suspect(_) => "SUSPEITA",
            Self::Empty => "VAZIA",
            Self::Failed(_) => "ERRO",
            Self::NeedsAccess(_) => "CADASTRO",
        }
    }

    /// Resumo em uma linha.
    pub fn detail(&self) -> String {
        match self {
            Self::Ok { rows, .. } => format!("{rows} linhas"),
            Self::Changed(breaks) => format!("{} diferença(s) da referência", breaks.len()),
            Self::Empty => "respondeu sem nenhuma linha".into(),
            Self::Suspect(msg) | Self::Failed(msg) | Self::NeedsAccess(msg) => msg.clone(),
        }
    }

    /// Diferenças da referência, uma por item.
    pub fn changes(&self) -> &[String] {
        match self {
            Self::Ok { notices, .. } => notices,
            Self::Changed(breaks) => breaks,
            _ => &[],
        }
    }
}

/// Coluna de datas em que todas são 1970-01-01, sinal de data não lida.
fn epoch_only_column(batch: &RecordBatch) -> Option<String> {
    let schema = batch.schema();
    schema
        .fields()
        .iter()
        .zip(batch.columns())
        .find(|(_, column)| {
            column
                .as_any()
                .downcast_ref::<Date32Array>()
                .is_some_and(|dates| {
                    dates.null_count() < dates.len() && dates.iter().flatten().all(|day| day == 0)
                })
        })
        .map(|(field, _)| field.name().clone())
}

/// Classifica o que a fonte devolveu. Não confere se os valores estão corretos.
pub fn classify(
    batches: &[RecordBatch],
    now: &TableProfile,
    reference: Option<&TableProfile>,
) -> Outcome {
    if now.rows == 0 {
        return Outcome::Empty;
    }
    if let Some(column) = batches.iter().find_map(epoch_only_column) {
        return Outcome::Suspect(format!(
            "{} linhas, mas '{column}' é sempre 1970-01-01",
            now.rows
        ));
    }
    let (mut breaks, mut notices) = (Vec::new(), Vec::new());
    for change in reference.map(|r| compare(r, now)).unwrap_or_default() {
        match change {
            Change::Break(text) => breaks.push(text),
            Change::Notice(text) => notices.push(text),
        }
    }
    if breaks.is_empty() {
        Outcome::Ok {
            rows: now.rows,
            notices,
        }
    } else {
        Outcome::Changed(breaks)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use arrow::array::ArrayRef;
    use brhealth_core::domain::integrity::profile;

    use super::*;

    fn check(values: Vec<Option<i32>>, reference: Option<&TableProfile>) -> Outcome {
        let column = Arc::new(Date32Array::from(values)) as ArrayRef;
        let batch = RecordBatch::try_from_iter_with_nullable([("day", column, true)]).unwrap();
        let now = profile(std::slice::from_ref(&batch)).unwrap();
        classify(&[batch], &now, reference)
    }

    #[test]
    fn test_classify_without_reference() {
        assert_eq!(check(vec![], None), Outcome::Empty);
        assert_eq!(check(vec![Some(0), Some(19000)], None).label(), "OK");
        assert_eq!(check(vec![None], None).label(), "OK");
        assert_eq!(check(vec![Some(0), None], None).label(), "SUSPEITA");
    }

    #[test]
    fn test_classify_against_reference() {
        let column = Arc::new(Date32Array::from(vec![19000, 19001])) as ArrayRef;
        let reference =
            profile(&[RecordBatch::try_from_iter_with_nullable([("day", column, true)]).unwrap()])
                .unwrap();
        let same = check(vec![Some(19000), Some(19001)], Some(&reference));
        assert_eq!((same.label(), same.changes().len()), ("OK", 0));
        let emptied = check(vec![None, None], Some(&reference));
        assert_eq!(emptied.label(), "MUDOU");
        assert_eq!(emptied.changes(), ["'day' ficou vazia"]);
    }
}
