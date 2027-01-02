// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Verificação real das fontes: baixa e decodifica uma amostra de cada uma pela rede e compara com
//! o retrato guardado em `reference.json`.

mod outcome;
mod samples;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use brhealth_core::decoders::DbcDecompressor;
use brhealth_core::domain::integrity::{TableProfile, profile};
use brhealth_core::domain::ports::outbound::{PortError, TransportPort};
use brhealth_core::domain::source_spi::{
    HealthDataSourceSPI, SourceExecutionContext, SourceMaturity,
};
use brhealth_core::infrastructure::transport::{InspectingTransport, MultiProtocolTransport};
use brhealth_core::sources::{create_pack_brasil, create_pack_global};

use outcome::{Outcome, classify};
use samples::sample_params;

/// Downloads simultâneos. Baixo de propósito, para não sobrecarregar o FTP do DATASUS.
const MAX_PARALLEL: usize = 4;

/// Retrato de cada fonte, pelo identificador.
type Reference = BTreeMap<String, TableProfile>;

/// Opções do comando.
pub struct StatusOptions {
    pub filter: Option<String>,
    pub timeout_secs: u64,
    pub json: bool,
    /// Arquivo em que o retrato de agora é gravado, no lugar da comparação.
    pub save_reference: Option<PathBuf>,
}

struct Check {
    id: &'static str,
    outcome: Outcome,
    profile: Option<TableProfile>,
    elapsed: Duration,
    uri: String,
}

fn embedded_reference() -> Result<Reference, serde_json::Error> {
    serde_json::from_str(include_str!("reference.json"))
}

/// Baixa a amostra e tira o retrato dela.
async fn inspect(
    source: &dyn HealthDataSourceSPI,
    transport: Arc<dyn TransportPort>,
    limit: Duration,
    reference: Option<&TableProfile>,
) -> Result<(Outcome, TableProfile), PortError> {
    let params = sample_params(source.metadata().id);
    let transport = Arc::new(InspectingTransport::new(transport));
    let context = SourceExecutionContext {
        transport: transport.clone(),
        decompressor: Arc::new(DbcDecompressor::new()?),
    };
    let batches = tokio::time::timeout(limit, source.fetch_and_decode(&params, &context))
        .await
        .map_err(|_| {
            PortError::TransportError(format!("sem resposta em {} s", limit.as_secs()))
        })??;
    let mut now = profile(&batches)?;
    now.raw_files = transport.files();
    Ok((classify(&batches, &now, reference), now))
}

async fn check(
    source: Arc<dyn HealthDataSourceSPI>,
    transport: Arc<dyn TransportPort>,
    limit: Duration,
    reference: Option<TableProfile>,
) -> Check {
    let start = Instant::now();
    let id = source.metadata().id;
    let locator = source.resolve_locator(&sample_params(id));
    let (outcome, profile) = match &locator {
        Err(e) if source.maturity() == SourceMaturity::RequiresApiKey => {
            (Outcome::NeedsAccess(e.to_string()), None)
        }
        _ => match inspect(source.as_ref(), transport, limit, reference.as_ref()).await {
            Ok((outcome, profile)) => (outcome, Some(profile)),
            Err(e) => (Outcome::Failed(e.to_string()), None),
        },
    };
    Check {
        id,
        outcome,
        profile,
        elapsed: start.elapsed(),
        uri: locator.unwrap_or_default(),
    }
}

fn select_sources(filter: Option<&str>) -> Result<Vec<Arc<dyn HealthDataSourceSPI>>, String> {
    let sources: Vec<_> = create_pack_brasil()
        .into_iter()
        .chain(create_pack_global())
        .filter(|s| filter.is_none_or(|f| s.metadata().id.contains(f)))
        .collect();
    if sources.is_empty() {
        return Err(format!(
            "Nenhuma fonte corresponde a '{}'. Use 'brhealth sources' para ver a lista.",
            filter.unwrap_or_default()
        ));
    }
    Ok(sources)
}

fn print_json(checks: &[Check]) -> Result<(), serde_json::Error> {
    let report: Vec<_> = checks
        .iter()
        .map(|check| {
            serde_json::json!({
                "source": check.id,
                "status": check.outcome.label(),
                "detail": check.outcome.detail(),
                "changes": check.outcome.changes(),
                "elapsed_ms": check.elapsed.as_millis() as u64,
                "uri": check.uri,
                "profile": check.profile,
            })
        })
        .collect();
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn print_text(checks: &[Check], healthy: usize, needs_access: usize) {
    for check in checks {
        // Só a primeira linha do erro, para manter uma fonte por linha
        let detail = check.outcome.detail();
        let detail: String = detail
            .lines()
            .next()
            .unwrap_or("")
            .chars()
            .take(150)
            .collect();
        println!(
            "{:<9} {:<26} {:>6.1} s  {detail}",
            check.outcome.label(),
            check.id,
            check.elapsed.as_secs_f32()
        );
        for change in check.outcome.changes() {
            println!("{:>10}- {change}", "");
        }
    }
    println!("\n{healthy} de {} fontes OK.", checks.len());
    if needs_access > 0 {
        println!("{needs_access} só com cadastro no órgão, sem verificação pela rede.");
    }
    println!(
        "OK = baixou, leu e a amostra continua como a de referência: colunas, preenchimento e \
         linhas.\nNão confere se os valores estão corretos."
    );
}

/// Grava os retratos de agora, mantendo os das fontes que não foram verificadas ou falharam.
fn save(path: &Path, checks: &[Check]) -> Result<(), Box<dyn std::error::Error>> {
    let mut reference: Reference = if path.exists() {
        serde_json::from_str(&std::fs::read_to_string(path)?)?
    } else {
        Reference::new()
    };
    for check in checks {
        if let (Outcome::Ok { .. }, Some(profile)) = (&check.outcome, &check.profile) {
            reference.insert(check.id.to_string(), profile.clone());
        }
    }
    std::fs::write(path, serde_json::to_string_pretty(&reference)? + "\n")?;
    Ok(())
}

/// Verifica as fontes e devolve `true` se todas as verificadas estão OK.
pub async fn handle_status(options: StatusOptions) -> Result<bool, Box<dyn std::error::Error>> {
    let sources = select_sources(options.filter.as_deref())?;
    let saving = options.save_reference.is_some();
    let mut reference = if saving {
        Reference::new()
    } else {
        embedded_reference()?
    };
    let transport: Arc<dyn TransportPort> = Arc::new(MultiProtocolTransport::new_standard()?);
    let slots = Arc::new(Semaphore::new(MAX_PARALLEL));
    let limit = Duration::from_secs(options.timeout_secs);
    if !options.json {
        println!(
            "Verificando {} fonte(s) pela rede, até {} s cada...\n",
            sources.len(),
            options.timeout_secs
        );
    }

    let mut tasks = JoinSet::new();
    for (position, source) in sources.into_iter().enumerate() {
        let (transport, slots) = (transport.clone(), slots.clone());
        let reference = reference.remove(source.metadata().id);
        tasks.spawn(async move {
            let _slot = slots.acquire_owned().await;
            (position, check(source, transport, limit, reference).await)
        });
    }
    let mut checks = tasks.join_all().await;
    checks.sort_by_key(|(position, _)| *position);
    let checks: Vec<Check> = checks.into_iter().map(|(_, check)| check).collect();

    let count = |wanted: fn(&Outcome) -> bool| checks.iter().filter(|c| wanted(&c.outcome)).count();
    let healthy = count(|o| matches!(o, Outcome::Ok { .. }));
    let needs_access = count(|o| matches!(o, Outcome::NeedsAccess(_)));
    if options.json {
        print_json(&checks)?;
    } else {
        print_text(&checks, healthy, needs_access);
    }
    if let Some(path) = &options.save_reference {
        save(path, &checks)?;
    }
    Ok(healthy + needs_access == checks.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Toda fonte aberta tem retrato, e todo retrato é de uma fonte do catálogo.
    #[test]
    fn test_reference_covers_every_open_source() {
        let reference = embedded_reference().unwrap();
        let sources = select_sources(None).unwrap();
        let without: Vec<_> = sources
            .iter()
            .filter(|s| s.maturity() != SourceMaturity::RequiresApiKey)
            .map(|s| s.metadata().id)
            .filter(|id| !reference.contains_key(*id))
            .collect();
        assert!(without.is_empty(), "sem referência: {without:?}");
        for (id, profile) in &reference {
            assert!(sources.iter().any(|s| s.metadata().id == id), "{id}");
            assert!(profile.rows > 0, "{id} sem linhas");
        }
    }
}
