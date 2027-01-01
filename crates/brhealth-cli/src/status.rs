// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Verificação real das fontes: baixa e decodifica uma amostra de cada uma pela rede.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use arrow::array::{Array, Date32Array};
use arrow::record_batch::RecordBatch;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use brhealth_core::decoders::DbcDecompressor;
use brhealth_core::domain::source_spi::{
    DataQueryParams, GeographicScope, HealthDataSourceSPI, SourceExecutionContext, SourceMaturity,
};
use brhealth_core::infrastructure::cache::MemoryCache;
use brhealth_core::infrastructure::state::MemorySyncState;
use brhealth_core::infrastructure::transport::MultiProtocolTransport;
use brhealth_core::sources::{create_pack_brasil, create_pack_global};

/// Downloads simultâneos. Baixo de propósito, para não sobrecarregar o FTP do DATASUS.
const MAX_PARALLEL: usize = 4;

#[derive(Debug, PartialEq)]
enum Outcome {
    /// Baixou e decodificou, com esta quantidade de linhas.
    Ok(usize),
    /// Devolveu dados, mas com sinal claro de erro.
    Suspect(String),
    /// Respondeu sem nenhuma linha.
    Empty,
    Failed(String),
    /// Só com cadastro no órgão: não há o que verificar pela rede.
    NeedsAccess(String),
}

impl Outcome {
    fn label(&self) -> &'static str {
        match self {
            Self::Ok(_) => "OK",
            Self::Suspect(_) => "SUSPEITA",
            Self::Empty => "VAZIA",
            Self::Failed(_) => "ERRO",
            Self::NeedsAccess(_) => "CADASTRO",
        }
    }

    fn detail(&self) -> String {
        match self {
            Self::Ok(rows) => format!("{rows} linhas"),
            Self::Empty => "respondeu sem nenhuma linha".into(),
            Self::Suspect(msg) | Self::Failed(msg) | Self::NeedsAccess(msg) => msg.clone(),
        }
    }
}

/// Classifica o que a fonte devolveu. Não confere se os valores estão corretos.
fn classify(batches: &[RecordBatch]) -> Outcome {
    let rows = batches.iter().map(RecordBatch::num_rows).sum();
    if rows == 0 {
        return Outcome::Empty;
    }
    for batch in batches.iter().filter(|b| b.num_rows() > 0) {
        for (field, column) in batch.schema().fields().iter().zip(batch.columns()) {
            if let Some(dates) = column.as_any().downcast_ref::<Date32Array>()
                && dates.null_count() < dates.len()
                && dates.iter().flatten().all(|day| day == 0)
            {
                return Outcome::Suspect(format!(
                    "{rows} linhas, mas '{}' é sempre 1970-01-01",
                    field.name()
                ));
            }
        }
    }
    Outcome::Ok(rows)
}

/// Consulta pequena e conhecida para cada fonte.
fn sample_params(source_id: &str) -> DataQueryParams {
    let global = source_id.starts_with("global.");
    // Arquivos nacionais de vários GB são lidos só até as primeiras linhas
    let first_rows = ("row_limit", "1000");
    let (jurisdiction, year, month, extra): (_, _, _, &[(&str, &str)]) = match source_id {
        "datasus.sipni" => ("AC", 2019, Some(1), &[]),
        "datasus.sinan" => ("BR", 2022, None, &[("disease", "BOTU")]),
        "datasus.sisvan" | "datasus.siscan" | "environmental.sisagua" => {
            ("BR", 2022, None, &[first_rows])
        }
        "ibge.pnad" => ("BR", 2022, Some(1), &[first_rows]),
        // O Acre não registra compras no BPS
        "datasus.bps" => ("AL", 2022, None, &[]),
        "environmental.bdqueimadas" => ("AC", 2022, None, &[]),
        "ibge.pof" => ("AC", 2018, None, &[]),
        "ibge.pense" => ("AC", 2019, None, &[]),
        "ibge.munic" => ("AC", 2021, None, &[]),
        "environmental.prodes" => ("AC", 2022, None, &[first_rows]),
        "global.copernicus_era5" => ("AC", 2022, Some(1), &[]),
        "global.worldpop" => ("BRA", 2020, None, &[first_rows]),
        "global.openaq" => ("SP", 2022, Some(1), &[("location_id", "5243")]),
        "global.who_gho" => ("BRA", 2022, Some(1), &[("indicator", "WHOSIS_000001")]),
        _ if global => ("BRA", 2022, Some(1), &[]),
        _ => ("AC", 2022, Some(1), &[]),
    };
    DataQueryParams {
        scope: if global {
            GeographicScope::Supranational {
                entity: "GLOBAL".into(),
            }
        } else {
            GeographicScope::National {
                iso_3166_alpha3: "BRA".into(),
            }
        },
        jurisdiction_code: Some(jurisdiction.into()),
        year,
        month,
        extra_filters: extra
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect::<HashMap<_, _>>(),
        as_of_snapshot: None,
    }
}

/// Verifica as fontes e devolve `true` se todas as verificadas estão OK.
pub async fn handle_status(
    filter: Option<String>,
    timeout_secs: u64,
    json: bool,
) -> Result<bool, Box<dyn std::error::Error>> {
    let sources: Vec<Arc<dyn HealthDataSourceSPI>> = create_pack_brasil()
        .into_iter()
        .chain(create_pack_global())
        .filter(|s| {
            filter
                .as_deref()
                .is_none_or(|f| s.metadata().id.contains(f))
        })
        .collect();
    if sources.is_empty() {
        return Err(format!(
            "Nenhuma fonte corresponde a '{}'. Use 'brhealth sources' para ver a lista.",
            filter.unwrap_or_default()
        )
        .into());
    }

    let context = Arc::new(SourceExecutionContext {
        transport: Arc::new(MultiProtocolTransport::new_standard()?),
        decompressor: Arc::new(DbcDecompressor::new()?),
        cache: Arc::new(MemoryCache::new()),
        state: Arc::new(MemorySyncState::new()),
    });
    let slots = Arc::new(Semaphore::new(MAX_PARALLEL));
    let limit = Duration::from_secs(timeout_secs);

    if !json {
        println!(
            "Verificando {} fonte(s) pela rede, até {timeout_secs} s cada...\n",
            sources.len()
        );
    }

    let mut tasks = JoinSet::new();
    for (position, source) in sources.into_iter().enumerate() {
        let (context, slots) = (context.clone(), slots.clone());
        tasks.spawn(async move {
            let _slot = slots.acquire_owned().await;
            let id = source.metadata().id;
            let params = sample_params(id);
            let start = Instant::now();
            if source.maturity() == SourceMaturity::RequiresApiKey
                && let Err(e) = source.resolve_locator(&params)
            {
                let outcome = Outcome::NeedsAccess(e.to_string());
                return (position, id, outcome, start.elapsed(), String::new());
            }
            let outcome =
                match tokio::time::timeout(limit, source.fetch_and_decode(&params, &context)).await
                {
                    Ok(Ok(batches)) => classify(&batches),
                    Ok(Err(e)) => Outcome::Failed(e.to_string()),
                    Err(_) => Outcome::Failed(format!("sem resposta em {timeout_secs} s")),
                };
            let uri = source.resolve_locator(&params).unwrap_or_default();
            (position, id, outcome, start.elapsed(), uri)
        });
    }

    let mut results = Vec::new();
    while let Some(result) = tasks.join_next().await {
        results.push(result?);
    }
    results.sort_by_key(|r| r.0);
    let healthy = results
        .iter()
        .filter(|r| matches!(r.2, Outcome::Ok(_)))
        .count();
    let needs_access = results
        .iter()
        .filter(|r| matches!(r.2, Outcome::NeedsAccess(_)))
        .count();

    if json {
        let report: Vec<_> = results
            .iter()
            .map(|(_, id, outcome, elapsed, uri)| {
                serde_json::json!({
                    "source": id,
                    "status": outcome.label(),
                    "detail": outcome.detail(),
                    "elapsed_ms": elapsed.as_millis() as u64,
                    "uri": uri,
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        for (_, id, outcome, elapsed, _) in &results {
            // Só a primeira linha do erro, para manter uma fonte por linha
            let detail: String = outcome
                .detail()
                .lines()
                .next()
                .unwrap_or_default()
                .chars()
                .take(150)
                .collect();
            println!(
                "{:<9} {id:<26} {:>6.1} s  {detail}",
                outcome.label(),
                elapsed.as_secs_f32()
            );
        }
        println!("\n{healthy} de {} fontes OK.", results.len());
        if needs_access > 0 {
            println!("{needs_access} só com cadastro no órgão, sem verificação pela rede.");
        }
        println!("OK = baixou e decodificou a amostra. Não confere se os valores estão corretos.");
    }

    Ok(healthy + needs_access == results.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use arrow::datatypes::{DataType, Field, Schema};

    fn dates(values: Vec<Option<i32>>) -> RecordBatch {
        RecordBatch::try_new(
            Arc::new(Schema::new(vec![Field::new("day", DataType::Date32, true)])),
            vec![Arc::new(Date32Array::from(values))],
        )
        .unwrap()
    }

    #[test]
    fn test_classify() {
        assert_eq!(classify(&[]), Outcome::Empty);
        assert_eq!(classify(&[dates(vec![])]), Outcome::Empty);
        assert_eq!(
            classify(&[dates(vec![Some(0), Some(19000)])]),
            Outcome::Ok(2)
        );
        assert_eq!(classify(&[dates(vec![None])]), Outcome::Ok(1));
        assert_eq!(classify(&[dates(vec![Some(0), None])]).label(), "SUSPEITA");
    }
}
