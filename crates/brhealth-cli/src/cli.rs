// Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
// Licensed under the GNU Affero General Public License v3 (AGPLv3)
// or a commercial license agreement directly with the author.

//! Definições de argumentos e subcomandos Clap da CLI nativa do BRHealth.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use brhealth_core::domain::spatial::s2::DEFAULT_S2_MUNICIPAL_LEVEL;

#[derive(Parser)]
#[command(
    name = "brhealth",
    author = "Marcel <MarcelDevBr>",
    version,
    about = "BRHealth - Motor Analítico Colunar de Alta Performance para Saúde Coletiva",
    long_about = "Motor colunar em Apache Arrow para processamento analítico de dados do SUS, IBGE e determinantes sociais."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Exibe a versão e os metadados de licenciamento e copyright do BRHealth.
    Version,

    /// Lista todas as fontes de dados de saúde e determinantes sociais registradas.
    Sources,

    /// Verifica o status das fontes, baixando e decodificando uma amostra real de cada uma.
    Status {
        /// Só as fontes cujo identificador contém este texto (ex: datasus, ibge, sinan).
        source: Option<String>,

        /// Tempo máximo por fonte, em segundos.
        #[arg(long, default_value_t = 90)]
        timeout: u64,

        /// Saída em JSON.
        #[arg(long)]
        json: bool,

        /// Grava neste arquivo como as amostras estão agora, em vez de comparar com a referência.
        #[arg(long, value_name = "ARQUIVO")]
        save_reference: Option<std::path::PathBuf>,
    },

    /// Calcula e valida o Dígito Verificador (DV) do IBGE pelo algoritmo de Luhn Módulo 10.
    Dv {
        /// Código municipal do IBGE com 6 dígitos (ex: 355030 para São Paulo).
        code: String,
    },

    /// Classifica um código CID-10 conforme os 19 grupos de CSAP (Portaria MS/SAS nº 221/2008).
    Csap {
        /// Código CID-10 a ser classificado (ex: J45, I10, E10).
        cid: String,
    },

    /// Calcula o Retorno sobre Investimento (ROI) em Saúde Coletiva na Atenção Primária.
    Roi {
        /// Custo hospitalar direto evitável em reais (R$).
        #[arg(long)]
        avoidable_cost: f64,

        /// Investimento orçamentário na Estratégia Saúde da Família em reais (R$).
        #[arg(long)]
        investment: f64,

        /// Fração do custo evitável que se supõe evitada pelo investimento (0 a 1). É premissa sua: cite a fonte.
        #[arg(long)]
        attributable_fraction: f64,
    },

    /// Executa pipeline analítico colunar completo (ingestão, H3, CSAP, FAIR W3C PROV-O).
    Fetch {
        /// Identificador da fonte de dados (ex: datasus.sim, datasus.sih, ibge.censo, global.copernicus_era5).
        #[arg(short, long)]
        source: String,

        /// Sigla da Unidade Federativa (ex: AC, SP, RJ) ou código de jurisdição.
        #[arg(short, long)]
        uf: Option<String>,

        /// Ano de competência dos dados (ex: 2022).
        #[arg(short, long, default_value_t = 2022)]
        year: u16,

        /// Mês de competência dos dados (opcional, 1 a 12).
        #[arg(short, long)]
        month: Option<u8>,

        /// Filtro próprio da fonte, repetível (ex: -f disease=DENG, -f exam_type=CITO_COLO, -f row_limit=1000).
        #[arg(short, long = "filter", value_name = "NOME=VALOR", value_parser = parse_filter)]
        filters: Vec<(String, String)>,

        /// Habilita harmonização de códigos municipais do IBGE para 7 dígitos canônicos.
        #[arg(long, default_value_t = true)]
        harmonize_ibge: bool,

        /// Resolução Uber H3 para indexação espacial discreta (0 a 15).
        #[arg(long)]
        h3_resolution: Option<u8>,

        /// Habilita enriquecimento de causas de internação sensíveis à atenção primária (CSAP).
        #[arg(long, default_value_t = false)]
        enrich_csap: bool,

        /// Diretório base de cache persistente particionado Hive-Parquet (padrão: ~/.brhealth/cache).
        #[arg(long)]
        cache_dir: Option<PathBuf>,

        /// Habilita persistência determinística no cache local Hive-Parquet na pasta HOME.
        #[arg(long, default_value_t = false)]
        persist_cache: bool,

        /// Idade máxima do cache em dias; além dela, baixa de novo. 0 sempre baixa (padrão: 30).
        #[arg(long, value_name = "DIAS")]
        max_cache_days: Option<u32>,

        /// Caminho para exportação do resultado colunar em formato Apache Parquet.
        #[arg(short, long)]
        out_parquet: Option<PathBuf>,
    },

    /// Converte um arquivo .dbc ou .dbf do DATASUS que já está no computador para CSV ou Parquet.
    Convert {
        /// Arquivo .dbc ou .dbf.
        input: PathBuf,

        /// Arquivo de saída; a extensão (.csv ou .parquet) define o formato.
        #[arg(short, long)]
        output: PathBuf,

        /// Só estas colunas, separadas por vírgula (ex: SEXO,CAUSABAS).
        #[arg(short, long, value_delimiter = ',')]
        columns: Option<Vec<String>>,

        /// Codificação do texto (cp850 ou cp1252), se os acentos saírem trocados.
        #[arg(long)]
        encoding: Option<String>,
    },

    /// Calcula os Anos Potenciais de Vida Perdidos (APVP / YLL) para idades de óbito prematuro.
    Apvp {
        /// Idades de óbito separadas por espaço (ex: 35 42 18 55).
        #[arg(required = true, num_args = 1..)]
        ages: Vec<u16>,

        /// Idade limite de corte de morte prematura (padrão: 70 anos).
        #[arg(short, long, default_value_t = 70)]
        cutoff: u16,

        /// População de referência para cálculo da taxa por 100.000 hab.
        #[arg(short, long)]
        population: Option<u64>,
    },

    /// Converte latitude e longitude em um identificador S2 CellId de 64 bits.
    S2 {
        /// Latitude geográfica em graus decimais (-90 a 90).
        #[arg(long, allow_hyphen_values = true)]
        lat: f64,

        /// Longitude geográfica em graus decimais (-180 a 180).
        #[arg(long, allow_hyphen_values = true)]
        lon: f64,

        /// Nível de resolução da célula S2 (0 a 30, padrão: 10 - nível municipal).
        #[arg(short, long, default_value_t = DEFAULT_S2_MUNICIPAL_LEVEL)]
        level: u8,
    },

    /// Mapeia código histórico da CID-9 para o equivalente canônico na CID-10.
    Cid9 {
        /// Código CID-9 (ex: 250, 401, 410, 493, E819).
        code: String,
    },

    /// Limpa os caches temporários analíticos e de teste do BRHealth de forma multiplataforma.
    CleanCache {
        /// Executa também 'cargo clean' para limpar a pasta target/ de compilação.
        #[arg(long, default_value_t = false)]
        cargo: bool,
    },

    /// Diagnóstico do ambiente, diretórios de armazenamento e status do motor.
    CheckEnv,

    /// Inicia o servidor MCP (Model Context Protocol) em modo local (--stdio) ou remoto (--http <ADDR>).
    Mcp {
        /// Executa o servidor MCP via stdin/stdout (local/offline LGPD: Claude Desktop, Antigravity, Ollama).
        #[arg(long, default_value_t = false)]
        stdio: bool,

        /// Executa o servidor MCP Streamable HTTP via axum (ex: 127.0.0.1:8080). Sem autenticação: não exponha à internet.
        #[arg(long)]
        http: Option<String>,
    },
}

fn parse_filter(text: &str) -> Result<(String, String), String> {
    text.split_once('=')
        .map(|(name, value)| (name.trim().to_string(), value.trim().to_string()))
        .ok_or_else(|| format!("use NOME=VALOR em vez de '{text}'"))
}
