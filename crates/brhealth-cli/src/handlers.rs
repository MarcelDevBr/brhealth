// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Handlers de execução para cada subcomando da CLI do BRHealth.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use brhealth_core::application::{BRHealthApplicationService, PipelineExecutionOptions};
use brhealth_core::decoders::dbf::header::DbfEncoding;
use brhealth_core::domain::analytics::csap::{
    classify_cid10, compute_csap_metrics, compute_primary_care_roi,
};
use brhealth_core::domain::analytics::mortality::{compute_apvp, compute_apvp_rate};
use brhealth_core::domain::source_spi::{DataQueryParams, GeographicScope};
use brhealth_core::domain::spatial::s2::{coord_to_s2_cell, s2_cell_to_coord};
use brhealth_core::domain::transforms::ibge::{calculate_ibge_dv, harmonize_ibge_code};
use brhealth_core::domain::transforms::ontology::MedicalOntologyHarmonizer;
use brhealth_core::infrastructure::storage::local_table::read_local_table;
use brhealth_core::sources::{create_pack_brasil, create_pack_global};

use crate::cli::Commands;
use crate::status::{StatusOptions, handle_status};

struct FetchRequest {
    source: String,
    uf: Option<String>,
    year: u16,
    month: Option<u8>,
    filters: Vec<(String, String)>,
    harmonize_ibge: bool,
    h3_resolution: Option<u8>,
    enrich_csap: bool,
    cache_dir: Option<PathBuf>,
    persist_cache: bool,
    max_cache_days: Option<u32>,
    out_parquet: Option<PathBuf>,
}

/// Despacha o subcomando selecionado pelo usuário para seu respectivo handler.
pub async fn dispatch(command: Commands) -> Result<(), Box<dyn std::error::Error>> {
    match command {
        Commands::Version => handle_version(),
        Commands::Sources => handle_sources(),
        Commands::Status {
            source,
            timeout,
            json,
            save_reference,
        } => {
            let options = StatusOptions {
                filter: source,
                timeout_secs: timeout,
                json,
                save_reference,
            };
            if !handle_status(options).await? {
                std::process::exit(1);
            }
        }
        Commands::Dv { code } => handle_dv(code)?,
        Commands::Csap { cid } => handle_csap(cid),
        Commands::Roi {
            avoidable_cost,
            investment,
            attributable_fraction,
        } => handle_roi(avoidable_cost, investment, attributable_fraction),
        Commands::Convert {
            input,
            output,
            columns,
            encoding,
        } => handle_convert(&input, &output, columns.as_deref(), encoding.as_deref())?,
        Commands::Fetch {
            source,
            uf,
            year,
            month,
            filters,
            harmonize_ibge,
            h3_resolution,
            enrich_csap,
            cache_dir,
            persist_cache,
            max_cache_days,
            out_parquet,
        } => {
            handle_fetch(FetchRequest {
                source,
                uf,
                year,
                month,
                filters,
                harmonize_ibge,
                h3_resolution,
                enrich_csap,
                cache_dir,
                persist_cache,
                max_cache_days,
                out_parquet,
            })
            .await?
        }
        Commands::Apvp {
            ages,
            cutoff,
            population,
        } => handle_apvp(ages, cutoff, population),
        Commands::S2 { lat, lon, level } => handle_s2(lat, lon, level)?,
        Commands::Cid9 { code } => handle_cid9(code),
        Commands::CleanCache { cargo } => handle_clean_cache(cargo)?,
        Commands::CheckEnv => handle_check_env(),
        Commands::Mcp { stdio, http } => handle_mcp(stdio, http).await?,
    }

    Ok(())
}

fn handle_version() {
    println!("┌───────────────────────────────────────────────────────────────────────────┐");
    println!("│ BRHealth v{:<63} │", env!("CARGO_PKG_VERSION"));
    println!("├───────────────────────────────────────────────────────────────────────────┤");
    println!("│ Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.   │");
    println!("│ Licença: GNU Affero General Public License v3 (AGPLv3) com opção comercial│");
    println!("│ Arquitetura: Hexagonal Data-Oriented Design (Hexagonal DOD)               │");
    println!("│ Padrão Tabular: Apache Arrow (Zero-Copy Columnar Memory)                  │");
    println!("│ Padrão Científico: FAIR Data Principles + W3C PROV-O Lineage              │");
    println!("└───────────────────────────────────────────────────────────────────────────┘");
}

fn handle_sources() {
    let br_pack = create_pack_brasil();
    let global_pack = create_pack_global();

    println!(
        "┌─────────────────────────────────────────────────────────────────────────────────────────────────────────────┐"
    );
    println!(
        "│ BRHealth Engine - Catálogo de Fontes Oficiais de Saúde Coletiva e Determinantes Sociais                     │"
    );
    println!(
        "├──────────────────────┬────────────────────────────────────────────┬──────────────────┬──────────────────────┤"
    );
    println!(
        "│ {:<20} │ {:<42} │ {:<16} │ {:<20} │",
        "IDENTIFICADOR", "NOME DA FONTE", "ÓRGÃO EMISSOR", "RESOLUÇÃO TEMPORAL"
    );
    println!(
        "├──────────────────────┼────────────────────────────────────────────┼──────────────────┼──────────────────────┤"
    );

    println!(
        "│ --- PACOTE BRASIL (DATASUS / IBGE / MINISTÉRIO DA SAÚDE) ------------------------------------------------- │"
    );
    for source in br_pack.iter() {
        let meta = source.metadata();
        println!(
            "│ {:<20} │ {:<42} │ {:<16} │ {:<20} │",
            meta.id, meta.display_name, meta.maintaining_agency, meta.temporal_resolution
        );
    }

    println!(
        "├──────────────────────┼────────────────────────────────────────────┼──────────────────┼──────────────────────┤"
    );
    println!(
        "│ --- PACOTE GLOBAL & AMBIENTAL (OMS / PAHO / IHME / COPERNICUS) ------------------------------------------- │"
    );
    for source in global_pack.iter() {
        let meta = source.metadata();
        println!(
            "│ {:<20} │ {:<42} │ {:<16} │ {:<20} │",
            meta.id, meta.display_name, meta.maintaining_agency, meta.temporal_resolution
        );
    }
    println!(
        "└──────────────────────┴────────────────────────────────────────────┴──────────────────┴──────────────────────┘"
    );
    println!(
        "Total de fontes registradas prontas para consulta: {}\n",
        br_pack.len() + global_pack.len()
    );
}

fn handle_dv(code: String) -> Result<(), Box<dyn std::error::Error>> {
    match calculate_ibge_dv(&code) {
        Ok(dv) => {
            let harmonized = harmonize_ibge_code(&code)?;
            println!("=== Validação Territorial IBGE (Luhn Módulo 10) ===");
            println!("Código original:   {}", code);
            println!("Dígito Verificador (DV): {}", dv);
            println!("Código harmonizado (7 dígitos): {}", harmonized);
            println!("Status: ✓ CÓDIGO MUNICIPAL VÁLIDO CONFORME PADRÃO IBGE");
            Ok(())
        }
        Err(err) => {
            eprintln!(
                "✗ Erro ao calcular dígito verificador para '{}': {}",
                code, err
            );
            std::process::exit(1);
        }
    }
}

fn handle_csap(cid: String) {
    match classify_cid10(&cid) {
        Some(group) => {
            println!(
                "=== Classificação Epidemiológica de Internação (Portaria MS/SAS nº 221/2008) ==="
            );
            println!("Código CID-10: {}", cid.to_uppercase());
            println!("Classificação: CONDIÇÃO SENSÍVEL À ATENÇÃO PRIMÁRIA (CSAP)");
            println!("Grupo {}: {}", group.id(), group.name());
            println!("Status: ✓ INTERNAÇÃO HOSPITALAR POTENCIALMENTE EVITÁVEL NA APS");
        }
        None => {
            println!(
                "=== Classificação Epidemiológica de Internação (Portaria MS/SAS nº 221/2008) ==="
            );
            println!("Código CID-10: {}", cid.to_uppercase());
            println!("Classificação: NÃO-CSAP (Causa geral ou não prevenível na APS)");
            println!("Status: ℹ Não integra a lista oficial brasileira de causas evitáveis");
        }
    }
}

fn handle_roi(avoidable_cost: f64, investment: f64, attributable_fraction: f64) {
    match compute_primary_care_roi(avoidable_cost, investment, attributable_fraction) {
        Ok(roi) => {
            let economizado = avoidable_cost * attributable_fraction;
            println!(
                "┌───────────────────────────────────────────────────────────────────────────┐"
            );
            println!(
                "│ Avaliação de Economia da Saúde e Retorno sobre Investimento (APS/ESF)     │"
            );
            println!(
                "├───────────────────────────────────────────────────────────────────────────┤"
            );
            println!(
                "│ • Custo Hospitalar Evitável Direto:   R$ {:>16.2}                 │",
                avoidable_cost
            );
            println!(
                "│ • Investimento Orçamentário na APS:   R$ {:>16.2}                 │",
                investment
            );
            println!(
                "│ • Fração Atribuível Epidemiológica:      {:>16.1}%                 │",
                attributable_fraction * 100.0
            );
            println!(
                "│ • Economia Líquida Estimada ao SUS:   R$ {:>16.2}                 │",
                economizado
            );
            println!(
                "│ • ROI (Retorno sobre Investimento):      {:>16.2}%                 │",
                roi * 100.0
            );
            if roi > 0.0 {
                println!(
                    "│ Status: ✓ ECONÔMICAMENTE SUPERAVITÁRIO (Gera valor líquido ao erário)     │"
                );
            } else {
                println!(
                    "│ Status: ℹ NECESSITA DE OTIMIZAÇÃO DE COBERTURA OU ALOCAÇÃO EFICIENTE      │"
                );
            }
            println!(
                "└───────────────────────────────────────────────────────────────────────────┘"
            );
        }
        Err(err) => {
            eprintln!(
                "✗ Erro no cálculo de retorno de investimento em saúde: {}",
                err
            );
            std::process::exit(1);
        }
    }
}

async fn handle_fetch(req: FetchRequest) -> Result<(), Box<dyn std::error::Error>> {
    println!("╔═══════════════════════════════════════════════════════════════════════════╗");
    println!("║         BRHealth Engine - Pipeline de Consulta e Extração Colunar         ║");
    println!("╚═══════════════════════════════════════════════════════════════════════════╝");
    println!("▸ Fonte solicitada:      {}", req.source);
    if let Some(ref jurisdiction) = req.uf {
        println!("▸ Jurisdição / UF:       {}", jurisdiction.to_uppercase());
    } else {
        println!("▸ Âmbito Geográfico:     Nacional / Consolidado");
    }
    println!("▸ Ano de Competência:    {}", req.year);
    if let Some(m) = req.month {
        println!("▸ Mês de Referência:     {:02}", m);
    }
    println!(
        "▸ Harmonização IBGE:     {}",
        if req.harmonize_ibge {
            "✓ Ativada (Luhn Módulo 10 -> 7 dígitos)"
        } else {
            "✗ Desativada"
        }
    );
    if let Some(res) = req.h3_resolution {
        println!("▸ Indexação Espacial H3: Resolução {}", res);
    }
    if req.enrich_csap {
        println!("▸ Enriquecimento CSAP:   ✓ Ativado (Portaria MS/SAS nº 221/2008)");
    }
    let resolved_cache_path = req
        .cache_dir
        .unwrap_or_else(brhealth_core::default_cache_dir);
    if req.persist_cache {
        println!(
            "▸ Cache Persistente:     ✓ Ativado ({})",
            resolved_cache_path.display()
        );
    } else {
        println!("▸ Cache Base (Leitura):  {}", resolved_cache_path.display());
    }
    println!("\n[1/3] Conectando à fonte governamental e transferindo payload...");

    let app_service = Arc::new(BRHealthApplicationService::standard_in_memory()?);

    let params = DataQueryParams {
        scope: GeographicScope::National {
            iso_3166_alpha3: "BRA".into(),
        },
        jurisdiction_code: req.uf,
        year: req.year,
        month: req.month,
        extra_filters: req.filters.into_iter().collect(),
        as_of_snapshot: None,
    };

    let options = PipelineExecutionOptions {
        harmonize_ibge: req.harmonize_ibge,
        assign_h3_resolution: req.h3_resolution,
        h3_coord_columns: None,
        enrich_csap: req.enrich_csap,
        reference_population: None,
        persist_to_cache: req.persist_cache,
        max_cache_days: req.max_cache_days,
        cache_base_path: Some(resolved_cache_path),
        custom_steps: Vec::new(),
    };

    let result = match app_service
        .execute_full_pipeline(&req.source, &params, &options)
        .await
    {
        Ok(res) => res,
        Err(err) => {
            let source = &req.source;
            let year = req.year;
            eprintln!(
                "\n┌───────────────────────────────────────────────────────────────────────────┐"
            );
            eprintln!(
                "│ ❌ FALHA NA EXECUÇÃO DA CONSULTA À FONTE DE DADOS                         │"
            );
            eprintln!(
                "└───────────────────────────────────────────────────────────────────────────┘"
            );
            eprintln!("Detalhes do Erro:");
            eprintln!("  {}\n", err);
            eprintln!("Orientações e Diagnóstico:");
            eprintln!(
                "  • Instabilidade no Servidor Oficial: Servidores do DATASUS frequentemente"
            );
            eprintln!("    apresentam lentidão ou interrupções temporárias de conexão FTP.");
            eprintln!("  • Parâmetros de Consulta: Verifique se a UF e o ano ({year}) estão");
            eprintln!("    disponíveis para a fonte '{source}'.");
            eprintln!(
                "  • Retentativas Automáticas: O BRHealth já executou retentativas com backoff."
            );
            eprintln!("    Aguarde alguns minutos e repita a requisição.");
            std::process::exit(1);
        }
    };

    let total_rows: usize = result.batches.iter().map(|b| b.num_rows()).sum();
    println!("\n[2/3] Processamento analítico colunar concluído com sucesso!");
    println!("┌───────────────────────────────────────────────────────────────────────────┐");
    println!("│ ESTATÍSTICAS DA EXTRAÇÃO (APACHE ARROW)                                   │");
    println!("├───────────────────────────────────────────────────────────────────────────┤");
    println!(
        "│ • Batches gerados em memória:  {:<42} │",
        result.batches.len()
    );
    println!("│ • Total de registros/linhas:   {:<42} │", total_rows);

    if let Some(first_batch) = result.batches.first() {
        println!(
            "│ • Colunas do esquema canônico: {:<42} │",
            first_batch.num_columns()
        );
        println!("└───────────────────────────────────────────────────────────────────────────┘");

        println!("\nEsquema de Dados Canônico (Apache Arrow):");
        for field in first_batch.schema().fields() {
            println!("  ├─ {:<32} : {:?}", field.name(), field.data_type());
        }

        if req.enrich_csap
            && let Ok(csap_metrics) = compute_csap_metrics(first_batch, None)
        {
            println!(
                "\n┌───────────────────────────────────────────────────────────────────────────┐"
            );
            println!(
                "│ MÉTRICAS EPIDEMIOLÓGICAS CSAP (PORTARIA MS/SAS Nº 221/2008)               │"
            );
            println!(
                "├───────────────────────────────────────────────────────────────────────────┤"
            );
            println!(
                "│ • Total de Internações Avaliadas: {:<39} │",
                csap_metrics.total_admissions
            );
            println!(
                "│ • Internações Evitáveis (CSAP):   {:<39} │",
                csap_metrics.csap_admissions
            );
            println!(
                "│ • Proporção de Evitabilidade:     {:<38.2}% │",
                csap_metrics.csap_proportion * 100.0
            );
            println!(
                "└───────────────────────────────────────────────────────────────────────────┘"
            );
        }
    } else {
        println!("└───────────────────────────────────────────────────────────────────────────┘");
    }

    println!("\n[3/3] Linhagem Científica e Proveniência FAIR (W3C PROV-O):");
    println!(
        "  ├─ Run UUID:          {}",
        result.manifest.execution_metadata.run_uuid
    );
    println!(
        "  ├─ Timestamp UTC:     {}",
        result.manifest.execution_metadata.timestamp_utc
    );
    println!("  ├─ Situação do dado:  {}", result.data_freshness);
    for src in &result.manifest.sources {
        println!(
            "  ├─ Fonte Oficial:     {} ({})",
            src.source_name, src.scope
        );
        println!("  │   URI:              {}", src.uri);
        println!(
            "  │   SHA-256 Bruto:    {}",
            src.sha256_raw_payload
                .as_deref()
                .unwrap_or("não calculado (só o começo do arquivo foi lido)")
        );
        println!(
            "  │   Baixado em:       {}",
            src.retrieved_at.format("%Y-%m-%d %H:%M UTC")
        );
    }
    println!(
        "  └─ Etapas Auditadas:  {} etapas registradas no manifesto",
        result.manifest.pipeline_steps.len()
    );

    if let Some(target_path) = req.out_parquet {
        if let Some(batch) = result.batches.first() {
            let file = File::create(&target_path)?;
            let mut writer =
                parquet::arrow::arrow_writer::ArrowWriter::try_new(file, batch.schema(), None)?;
            for b in &result.batches {
                writer.write(b)?;
            }
            writer.close()?;
            println!(
                "\n✓ Dados colunares exportados com sucesso em Apache Parquet: {:?}",
                target_path
            );
        } else {
            println!("\nℹ Nenhum dado retornado para exportação em Parquet.");
        }
    }

    Ok(())
}

fn handle_apvp(ages: Vec<u16>, cutoff: u16, population: Option<u64>) {
    let total_apvp = compute_apvp(&ages, cutoff);
    println!("=== Indicadores de Mortalidade Prematura (APVP / YLL) ===");
    println!("Total de óbitos analisados: {}", ages.len());
    println!("Idade limite de corte:      {} anos", cutoff);
    println!(
        "Total de APVP acumulado:    {} anos de vida perdidos",
        total_apvp
    );

    if let Some(pop) = population {
        match compute_apvp_rate(total_apvp, pop) {
            Ok(rate) => {
                println!("População sob o corte:      {}", pop);
                println!("Taxa de APVP padronizada:   {:.2} por 100.000 hab.", rate);
            }
            Err(err) => {
                eprintln!("Erro ao calcular taxa de APVP: {}", err);
                std::process::exit(1);
            }
        }
    }
}

fn handle_s2(lat: f64, lon: f64, level: u8) -> Result<(), Box<dyn std::error::Error>> {
    match coord_to_s2_cell(lat, lon, level) {
        Ok(cell_id) => {
            let (center_lat, center_lon) = s2_cell_to_coord(cell_id)?;
            println!("=== Indexação Espacial Esférica S2 Geometry ===");
            println!("Coordenadas de entrada: lat={:.6}, lon={:.6}", lat, lon);
            println!("Nível de resolução:     {}", level);
            println!("S2 CellID (decimal):    {}", cell_id);
            println!("S2 CellID (hexadecimal):0x{:016x}", cell_id);
            println!(
                "Centro da célula S2:    lat={:.6}, lon={:.6}",
                center_lat, center_lon
            );
            Ok(())
        }
        Err(err) => {
            eprintln!("Erro ao calcular célula S2: {}", err);
            std::process::exit(1);
        }
    }
}

fn handle_cid9(code: String) {
    let harmonizer = MedicalOntologyHarmonizer::new();
    match harmonizer.map_icd9_to_icd10(&code) {
        Some(icd10) => {
            println!("Código CID-9 original:  {}", code.to_uppercase());
            println!("Código CID-10 mapeado:  {}", icd10);
        }
        None => {
            eprintln!(
                "Código CID-9 '{}' não possui mapeamento direto cadastrado.",
                code
            );
            std::process::exit(1);
        }
    }
}

fn handle_clean_cache(cargo: bool) -> Result<(), Box<dyn std::error::Error>> {
    println!("Cache: {}", brhealth_core::default_cache_dir().display());
    match BRHealthApplicationService::standard_in_memory()?.clear_cache(None)? {
        0 => println!("Nenhum dado do BRHealth no cache."),
        count => println!("✓ {count} base(s) removida(s)."),
    }

    if cargo {
        println!("Executando 'cargo clean'...");
        match std::process::Command::new("cargo").arg("clean").status() {
            Ok(status) => {
                if status.success() {
                    println!("✓ 'cargo clean' concluído com sucesso.");
                } else {
                    eprintln!("Aviso: 'cargo clean' encerrou com status não-zero.");
                }
            }
            Err(err) => eprintln!("Erro ao executar 'cargo clean': {}", err),
        }
    }
    Ok(())
}

fn handle_check_env() {
    println!("┌───────────────────────────────────────────────────────────────────────────┐");
    println!("│ BRHealth — Diagnóstico do Ambiente e Infraestrutura                       │");
    println!("├───────────────────────────────────────────────────────────────────────────┤");
    println!(
        "│ Versão do Motor:       v{:<49} │",
        env!("CARGO_PKG_VERSION")
    );
    println!("│ Edição Rust:           2024                                               │");

    let cache_dir = brhealth_core::default_cache_dir();
    let cache_status = if cache_dir.exists() {
        "OK (Existe)"
    } else {
        "Pendente (Será criado sob demanda)"
    };
    println!("│ Diretório de Cache:    {:<50} │", cache_dir.display());
    println!("│ Status do Cache:       {:<50} │", cache_status);

    let data_dir = brhealth_core::default_data_dir();
    let data_status = if data_dir.exists() {
        "OK (Existe)"
    } else {
        "Pendente (Será criado sob demanda)"
    };
    println!("│ Diretório de Dados:    {:<50} │", data_dir.display());
    println!("│ Status dos Dados:      {:<50} │", data_status);

    let sources_br = brhealth_core::create_pack_brasil();
    let sources_global = brhealth_core::create_pack_global();
    let total_sources = sources_br.len() + sources_global.len();
    let source_summary = format!(
        "{} fontes ({} Brasil, {} Global)",
        total_sources,
        sources_br.len(),
        sources_global.len()
    );
    println!("│ Fontes Registradas:    {:<50} │", source_summary);
    println!("│ Licenciamento:         AGPLv3 / Comercial Exclusivo                       │");
    println!("└───────────────────────────────────────────────────────────────────────────┘");
}

async fn handle_mcp(stdio: bool, http: Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(addr) = http {
        eprintln!(
            "BRHealth MCP Streamable HTTP server listening on http://{addr} (POST /mcp, GET /api/v1/health, GET /receipt/{{id}})"
        );
        brhealth_mcp::run_http(&addr).await?;
    } else if stdio {
        brhealth_mcp::run_stdio().await?;
    } else {
        eprintln!(
            "Erro: informe '--stdio' (modo local offline) ou '--http <ADDR>' (ex: --http 127.0.0.1:8080)."
        );
        std::process::exit(1);
    }
    Ok(())
}

fn handle_convert(
    input: &Path,
    output: &Path,
    columns: Option<&[String]>,
    encoding: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let extension = output
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase());
    let to_csv = match extension.as_deref() {
        Some("csv") => true,
        Some("parquet") => false,
        _ => return Err("A saída deve terminar em .csv ou .parquet".into()),
    };
    let encoding = encoding.map(DbfEncoding::from_name).transpose()?;
    let names: Option<Vec<&str>> = columns.map(|c| c.iter().map(String::as_str).collect());
    let table = read_local_table(input, names.as_deref(), encoding)?;
    for warning in &table.warnings {
        eprintln!("⚠ {warning}");
    }

    let file = File::create(output)?;
    if to_csv {
        arrow::csv::Writer::new(file).write(&table.batch)?;
    } else {
        let mut writer =
            parquet::arrow::arrow_writer::ArrowWriter::try_new(file, table.batch.schema(), None)?;
        writer.write(&table.batch)?;
        writer.close()?;
    }
    println!(
        "✓ {} linhas e {} colunas gravadas em {}",
        table.batch.num_rows(),
        table.batch.num_columns(),
        output.display()
    );
    Ok(())
}
