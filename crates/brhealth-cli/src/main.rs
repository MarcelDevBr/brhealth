// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Interface de Linha de Comando (CLI) nativa de alta performance para o motor BRHealth.
//!
//! Fornece ferramentas analíticas para consulta de fontes em saúde pública,
//! validação territorial do IBGE, classificação de CSAP e auditoria FAIR/PROV-O.

mod cli;
mod handlers;
mod status;

use std::process::ExitCode;

use clap::Parser;

use cli::Cli;

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match handlers::dispatch(cli.command).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Erro: {error}");
            ExitCode::FAILURE
        }
    }
}
