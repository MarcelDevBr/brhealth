# BRHealth: Software Design Description (SDD)
## Documento de Especificação Arquitetural e Design de Sistema

**Document ID:** SDD-BRHEALTH-001  
**Versão:** 0.1.0-Draft  
**Data:** 2026-09-09  
**Autor Principal e Arquiteto:** Marcel (`MarcelDevBr`)  
**Licença:** GNU Affero General Public License v3 (AGPL-3.0-or-later) / Commercial Dual-Licensing  
**Status:** Implementado; descreve o código atual  

---

## Sumário

1. [Introdução e Objetivos do Sistema](#1-introdução-e-objetivos-do-sistema)
2. [Arquitetura Geral e Modelo C4](#2-arquitetura-geral-e-modelo-c4)
   - [2.1 Nível 1: Diagrama de Contexto](#21-nível-1-diagrama-de-contexto)
   - [2.2 Nível 2: Diagrama de Containers](#22-nível-2-diagrama-de-containers)
   - [2.3 Nível 3: Diagrama de Componentes (Hexagonal DOD)](#23-nível-3-diagrama-de-componentes-hexagonal-dod)
3. [Design de Domínio e Contratos SPI](#3-design-de-domínio-e-contratos-spi)
   - [3.1 Trait HealthDataSourceSPI](#31-trait-healthdatasourcespi)
   - [3.2 Schemas Canônicos Apache Arrow](#32-schemas-canônicos-apache-arrow)
4. [Módulos de Desempenho Crítico e Algoritmos](#4-módulos-de-desempenho-crítico-e-algoritmos)
   - [4.1 Descompressor Blast Nativo em Rust (PKWARE DCL)](#41-descompressor-blast-nativo-em-rust-pkware-dcl)
   - [4.2 Harmonizador Territorial do IBGE (Algoritmo Módulo 10 Luhn)](#42-harmonizador-territorial-do-ibge-algoritmo-módulo-10-luhn)
   - [4.3 Indexação Espacial Discreta H3/S2](#43-indexação-espacial-discreta-h3s2)
5. [Governança Científica e Princípios FAIR](#5-governança-científica-e-princípios-fair)
   - [5.1 Modelo de Linhagem W3C PROV-O](#51-modelo-de-linhagem-w3c-prov-o)
   - [5.2 Time-Travel e Snapshots Determinísticos](#52-time-travel-e-snapshots-determinísticos)
6. [Módulo de Economia da Saúde e Vigilância (CSAP)](#6-módulo-de-economia-da-saúde-e-vigilância-csap)
7. [Estrutura do Cargo Workspace e Engenharia de Build](#7-estrutura-do-cargo-workspace-e-engenharia-de-build)

---

## 1. Introdução e Objetivos do Sistema

O **BRHealth** é um motor analítico colunar de alta performance desenvolvido em Rust para ingestão, decodificação, harmonização e consulta de dados massivos de saúde pública, determinantes sociais e saúde planetária.

### 1.1 Objetivos de Engenharia
- **Desempenho:** memória contígua em Apache Arrow e decodificação em lotes. Os tempos medidos estão em [Benchmarks](../BENCHMARKS.md).
- **Independência de Binários Legados:** Eliminação total de wrappers C externos para arquivos `.dbc` do DATASUS através de um descompressor PKWARE DCL puro em Rust.
- **Zero-Copy Cross-Language:** Exportação direta para ecossistemas analíticos (Polars, PyArrow, C++20, Java 22+ Project Panama) via Arrow C Data Interface.
- **Rigor FAIR e Reprodutibilidade:** Emissão automática de grafos de linhagem W3C PROV-O com hash criptográfico SHA-256 no voo.

---

## 2. Arquitetura Geral e Modelo C4

### 2.1 Nível 1: Diagrama de Contexto

```mermaid
C4Context
    title Diagrama de Contexto do Sistema BRHealth (C4 Level 1)

    Person(researcher, "Pesquisador / Bioestatístico", "Realiza estudos longitudinais e ecológicos em Python ou R")
    Person(manager, "Gestor do SUS / Prefeito", "Monitora salas de situação, custos hospitalares e CSAP")
    Person(ai_eng, "Engenheiro de IA em Saúde", "Treina modelos fundacionais de saúde com PyTorch/JAX")

    System(brhealth, "BRHealth Platform", "Motor colunar de alto desempenho para saúde coletiva e determinantes sociais")

    System_Ext(datasus, "DATASUS (MS)", "Repositórios FTP/HTTP: SIM, SINASC, SIH, SINAN, CNES, SIA")
    System_Ext(ibge, "IBGE / IPEA", "Censo Demográfico, PNAD, Malhas Territoriais, Geometrias")
    System_Ext(climate_apis, "Provedores Ambientais", "INMET, BDQueimadas/INPE, Copernicus ERA5, SISAGUA")
    System_Ext(who_ihme, "Bases Internacionais", "WHO GHO, IHME Global Burden of Disease, OPAS PLISA")

    Rel(researcher, brhealth, "Executa análises epidemiológicas via", "Python / Polars / R")
    Rel(manager, brhealth, "Calcula indicadores via", "BRHealth Studio / linha de comando")
    Rel(ai_eng, brhealth, "Converte colunas numéricas em tensores via", "Polars / PyTorch")

    Rel(brhealth, datasus, "Consome microdados brutos via", "FTP / HTTP assíncrono")
    Rel(brhealth, ibge, "Extrai limites e demografia via", "HTTP / Shapefile / Parquet")
    Rel(brhealth, climate_apis, "Baixa dados em grade e estações via", "REST / NetCDF / OGC")
    Rel(brhealth, who_ihme, "Harmoniza indicadores globais via", "REST / OData")
```

### 2.2 Nível 2: Diagrama de Containers

```mermaid
C4Container
    title Diagrama de Containers do Ecossistema BRHealth (C4 Level 2)

    Container(core, "brhealth-core (Rust)", "Rust 2024", "Domínio puro, schemas canônicos Arrow, decodificadores nativos e SPI")
    Container(py_lib, "brhealth-python", "PyO3 / Maturin", "Bindings idiomáticos Python com suporte nativo a Polars e PyArrow")
    Container(ffi_lib, "brhealth-ffi", "C-ABI / C++20", "Exportação plana C-ABI e headers para C++ moderno")
    Container(jvm_lib, "BRHealthEngine.java", "Java 22+ FFM", "Classe Java que chama a biblioteca brhealth-ffi")

    ContainerDb(cache_hive, "Local Storage Cache", "Apache Parquet / Hive", "Armazenamento particionado em disco")
    ContainerDb(disk_sync, "Sync & Provenance Store", "JSON Atômico (DiskSyncState)", "Controle de versões de snapshots, hashes SHA-256 e grafo PROV-O")

    Rel(py_lib, core, "Invoca funções internas e recebe ponteiros Arrow via", "In-Process FFI Zero-Copy")
    Rel(ffi_lib, core, "Expõe C-ABI a partir de", "Static / Shared Lib")
    Rel(jvm_lib, ffi_lib, "Chama funções nativas via", "Foreign Function & Memory API")

    Rel(core, cache_hive, "Lê e grava snapshots particionados via", "Arrow Parquet Writer / Reader")
    Rel(core, disk_sync, "Persiste metadados de auditoria e time-travel via", "JSON atômico com locking")
```

### 2.3 Nível 3: Diagrama de Componentes (Hexagonal DOD)

```mermaid
flowchart TD
    subgraph DrivingAdapters["Driving Adapters (Inbound)"]
        pyAdapter["PyO3 Engine Wrapper"]
        ffiAdapter["C-ABI Export Functions"]
        panamaAdapter["Java FFM Bridge"]
    end

    subgraph InboundPorts["Inbound Ports (Application Services)"]
        queryPort["MultidimensionalQueryPort"]
        spatialPort["SpatialJoinEnginePort"]
        provPort["ProvenanceExtractionPort"]
        timeTravelPort["SnapshotTimeTravelPort"]
        csapPort["CSAPCostAnalysisPort"]
    end

    subgraph DomainKernel["Domain Kernel (Rust Puro)"]
        canonicalSchemas["Canonical Arrow Schemas"]
        spiRegistry["Source Registry & Pack Manager"]
        ibgeHarmonizer["IBGE Luhn Mod10 Harmonizer"]
        cidMapper["CID-10 / CID-11 / SNOMED Cross-Mapper"]
        h3Indexer["Uber H3 / S2 Grid Indexer"]
        provEmitter["W3C PROV-O Manifest Generator"]
    end

    subgraph SourceSPI["Outbound Ports / HealthDataSourceSPI"]
        spiContract["HealthDataSourceSPI Trait"]
        transportContract["TransportPort"]
        decompressContract["DecompressorPort"]
        syncContract["SyncStatePort"]
    end

    subgraph DrivenAdapters["Driven Adapters (Infraestrutura)"]
        blastDecoder["Native Blast PKWARE DCL Decompressor"]
        dbfDecoder["Fast DBF to Arrow RecordBatch"]
        tokioFtp["Resilient Tokio FTP Client"]
        tokioHttp["Tokio HTTP Streaming Client"]
        hiveCache["Hive-Parquet Cache (usado pela camada application)"]
        packBR["Country Pack Brasil (SIM, SIH, SINAN, IBGE)"]
        packGlobal["Country Pack Global (WHO, ERA5, WorldPop)"]
    end

    DrivingAdapters --> InboundPorts
    InboundPorts --> DomainKernel
    DomainKernel --> SourceSPI
    SourceSPI --> DrivenAdapters
```

---

## 3. Design de Domínio e Contratos SPI

### 3.1 Trait HealthDataSourceSPI

Toda fonte de dados implementa o contrato desacoplado `HealthDataSourceSPI`:

```rust
#[async_trait]
pub trait HealthDataSourceSPI: Send + Sync + 'static {
    fn metadata(&self) -> SourceMetadata;
    fn target_schema(&self) -> Arc<Schema>;
    fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError>;
    async fn fetch_and_decode(
        &self,
        params: &DataQueryParams,
        context: &SourceExecutionContext,
    ) -> Result<Vec<RecordBatch>, PortError>;
    fn maturity(&self) -> SourceMaturity;
}
```

Um exemplo completo e compilado está no [guia de extensão](../EXTENDING_BRHEALTH.md).

### 3.2 Schemas Canônicos Apache Arrow

Os schemas canônicos definem a estrutura formal unificada para cada domínio temático:

#### 1. Estatísticas Vitais (Mortalidade - SIM)
- `record_id`: Utf8 (não nulo)
- `country_iso3`: Utf8 ("BRA")
- `jurisdiction_code`: Utf8 (Código canônico do município de 7 dígitos)
- `h3_index_res8`: UInt64 (Célula espacial discreta H3)
- `event_date`: Date32 (Data do óbito)
- `underlying_cause_icd10`: Utf8 (Causa básica CID-10 validada)
- `underlying_cause_icd11`: Utf8 (Causa mapeada CID-11)
- `age_years`: UInt16 (Idade calculada em anos)
- `sex`: Utf8 ("M", "F", "U")
- `race_ethnicity`: Utf8 (Raça/cor padronizada IBGE)
- `maternal_death`: Boolean (Indicador de morte materna)

#### 2. Morbidade Hospitalar (SIHSUS - RD/AIH)
- `record_id`: Utf8
- `municipality_residence`: Utf8 (7 dígitos)
- `municipality_hospital`: Utf8 (7 dígitos)
- `admission_date`: Date32
- `discharge_date`: Date32
- `length_of_stay_days`: UInt16
- `main_diagnosis_icd10`: Utf8
- `secondary_diagnosis_icd10`: Utf8
- `procedure_sigtap`: Utf8 (Código SIGTAP de 10 dígitos)
- `total_paid_amount`: Float64 (Valor total pago na AIH)
- `icu_days`: UInt16 (Dias em UTI)
- `death_outcome`: Boolean (Desfecho em óbito)
- `is_csap`: Boolean (Indicador de Condição Sensível à Atenção Primária)
- `aih_type`: Utf8 (Tipo da AIH; `5` é continuação de internação longa)
- `sex`: Utf8 (`M` ou `F`)
- `age_years`: UInt16 (anos completos; 0 para menores de 1 ano)
- `race_ethnicity`: Utf8 (a partir de 2008)
- `csap_group_id` e `csap_group_name`: grupo de CSAP, de 1 a 19 (com `enrich_csap`)

---

## 4. Módulos de Desempenho Crítico e Algoritmos

### 4.1 Descompressor Blast Nativo em Rust (PKWARE DCL)

Os arquivos `.dbc` do DATASUS utilizam o algoritmo **PKWARE Data Compression Library (DCL)**, baseado em codificação canônica de Huffman com janela circular deslizante de 4096 bytes:

```text
Entrada Binária (.dbc)
  │
  ▼
BitReader (Leitura de bits em streaming)
  │
  ├─► Bit = 0: Byte Literal (8 bits diretos) ──► Janela Deslizante (4096B) ──► Buffer de Saída
  │
  └─► Bit = 1: Sequência Repetida
        ├─► Decodifica Símbolo de Tamanho (Huffman) + Bits Extras
        ├─► Decodifica Símbolo de Distância (Huffman) + Bits Extras
        └─► Cópia Circular do Dicionário (Zero-Allocation) ──► Buffer de Saída
```

A implementação opera inteiramente em memória contígua com bounds-checking seguro do Rust, eliminando riscos de buffer overflow presentes em códigos C legados.

### 4.2 Harmonizador Territorial do IBGE (Algoritmo Módulo 10 Luhn)

A transformação de códigos municipais legados de 6 dígitos para o padrão canônico de 7 dígitos do IBGE é calculada matematicamente:

Seja $D = [d_1, d_2, d_3, d_4, d_5, d_6]$ e $W = [1, 2, 1, 2, 1, 2]$:
1. $p_i = d_i \times w_i$
2. $s_i = \lfloor p_i / 10 \rfloor + (p_i \pmod{10})$
3. $S = \sum_{i=1}^{6} s_i$
4. $R = S \pmod{10}$
5. $\text{DV} = (10 - R) \pmod{10}$

O motor contém tabelas estáticas mapeadas em tempo de compilação para reconciliar municípios criados por emancipação e desmembramentos territoriais entre 1970 e 2026.

### 4.3 Indexação Espacial Discreta H3/S2

Substituição de intersecções geométricas pesadas (polígonos GIS) por chaves discretas inteiras de 64 bits (`uint64`):
- Resolução H3 7 (~1,2 km de raio médio): Adequada para análises municipais e climatológicas.
- Resolução H3 8 (~460 m de raio médio): Ideal para vigilância epidemiológica intraurbana e identificação de clusters residenciais de arboviroses.

---

## 5. Governança Científica e Princípios FAIR

### 5.1 Modelo de Linhagem W3C PROV-O

Cada consulta gera um manifesto no padrão W3C PROV-O, disponível em Python e em R. A linha de comando mostra o resumo na tela, e o Parquet exportado leva a origem de cada arquivo nos metadados (`brhealth.source_files`):

- **`prov:Activity`**: a execução, com UUIDv4 e data em UTC.
- **`prov:used`**: cada arquivo baixado, com endereço, data e SHA-256. O hash fica vazio quando só o começo do arquivo foi lido.
- **`prov:wasAssociatedWith`**: a versão do `brhealth-core` e a do compilador Rust.

O manifesto não é assinado.

### 5.2 Time-Travel e Snapshots Determinísticos

O DATASUS corrige arquivos já publicados. Por isso, cada gravação no cache vira um snapshot próprio, que não é sobrescrito:

```text
{cache}/{fonte}/uf=SP/year=2024/month=01/filters=default/snapshot={uuid}/data.parquet
```

Com `as_of_snapshot`, a consulta usa o snapshot mais recente até a data informada. Só é possível voltar a datas em que o dado foi baixado neste computador.

---

## 6. Módulo de Economia da Saúde e Vigilância (CSAP)

Implementação nativa dos critérios da **Portaria MS/SAS nº 221/2008**:
- 19 grupos diagnósticos de CSAP (doenças preveníveis por imunização, gastroenterites infecciosas, anemia, deficiências nutricionais, infecções de ouvido/nariz/garganta, pneumonias bacterianas, asma, doenças pulmonares, hipertensão, angina, insuficiência cardíaca, doenças cerebrovasculares, diabetes mellitus, epilepsias, infecção do trato urinário, infecções de pele, doença inflamatória pélvica feminina, úlcera gastrointestinal e doenças relacionadas ao pré-natal).
- Cálculo automatizado de:
  - Custo hospitalar direto evitável (soma de `VAL_TOT`).
  - Diárias de leito hospitalar ocupadas por causas evitáveis.
  - Taxas de amputação de membros inferiores por diabetes descompensado (`PROC_REA` SIGTAP).
  - Projeção de Retorno sobre Investimento (ROI) com fortalecimento da Estratégia Saúde da Família (ESF).

---

## 7. Estrutura do Cargo Workspace e Engenharia de Build

### Tecnologias

| Área | Tecnologia | Para quê |
|---|---|---|
| Linguagem | Rust, edição 2024 (1.89 ou mais novo) | Núcleo, terminal e servidor |
| Dados em memória e disco | Apache Arrow e Parquet 60.3 | Tabelas colunares, troca sem cópia e cache |
| Rede | `tokio` e `reqwest` com `rustls` | Downloads assíncronos por HTTP; o FTP tem cliente próprio |
| Arquivos do DATASUS | Descompressor PKWARE DCL e leitor DBF próprios | `.dbc` e `.dbf` sem programas externos |
| Outros formatos | `csv`, `calamine`, `zip`, `flate2`, `encoding_rs` | CSV, planilhas, compactados, CRC-32 e acentos |
| Espacial | `h3o` e implementação própria do S2 | Células H3 e S2 |
| Proveniência | `sha2` e JSON-LD | SHA-256 e W3C PROV-O |
| Fontes declarativas | `serde_yaml` | Bases novas descritas em YAML |
| Terminal e MCP | `clap` e `axum` | Comandos e servidor HTTP |
| Python | PyO3 0.30 (`abi3-py310`) e `maturin` | Um pacote para Python 3.10 ou mais novo |
| R | `extendr` 0.9, `arrow_extendr` e `nanoarrow` | Pacote nativo |
| C, C++ e Java | C ABI, C++20 e Foreign Function & Memory API | Uso em outros sistemas |
| Testes | `proptest` e `criterion` | Testes por propriedade e desempenho |

### Estrutura de Diretórios do Workspace
```text
brhealth/
├── Cargo.toml                         # Workspace raiz e perfis LTO
├── docs/architecture/                 # Especificações arquiteturais e SDD
├── bindings/
│   ├── cpp/include/brhealth.hpp       # Header C++20 RAII
│   └── jvm/BRHealthEngine.java        # Interface Java 22+ (FFM)
├── crates/
│   ├── brhealth-core/                 # Domínio Puro, Inbound/Outbound Ports, SPI e 28 Fontes Oficiais
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── application/           # BRHealthApplicationService
│   │       │   ├── cache.rs           # Formato, validade e limpeza do cache
│   │       │   ├── ingest.rs          # Leitura do cache ou da fonte
│   │       │   ├── pipeline.rs        # Transformações e manifesto
│   │       │   ├── municipal.rs       # Tabela por município e ano
│   │       │   └── ports.rs           # Portas de entrada do domínio
│   │       ├── domain/
│   │       │   ├── declarative.rs     # Fontes definidas por manifesto YAML
│   │       │   ├── integrity.rs       # Retrato de uma tabela e comparação com o anterior
│   │       │   ├── provenance.rs      # FAIR W3C PROV-O & SHA-256 Hashing
│   │       │   ├── registry.rs        # Source Registry & Pack Manager
│   │       │   ├── analytics/
│   │       │   │   ├── csap.rs        # CSAP Portaria 221/2008 & Primary Care ROI
│   │       │   │   ├── epidemiology.rs # Semana epidemiológica, RMP e excesso de mortalidade
│   │       │   │   ├── guardrails.rs  # IC 95% e alertas de qualidade
│   │       │   │   ├── linkage.rs     # Relacionamento de registros e pseudonimização
│   │       │   │   └── mortality.rs   # APVP / YLL & Age-Standardized Rates
│   │       │   ├── spatial/
│   │       │   │   ├── autocorrelation.rs # I de Moran, com teste de significância
│   │       │   │   ├── h3.rs          # Uber H3 Hexagonal Discrete Indexing
│   │       │   │   ├── s2.rs          # Google S2 Geometry Discrete Indexing
│   │       │   │   └── join.rs        # Columnar Vectorized Spatial Joins
│   │       │   ├── transforms/
│   │       │   │   ├── ibge.rs        # Luhn Modulo 10 DV & Transições 1970-2026
│   │       │   │   ├── ontology.rs    # CID-9 <-> CID-10 <-> CID-11, SNOMED & Consistência
│   │       │   │   ├── sigtap.rs      # SUS SIGTAP 10 Dígitos & Eventos Sentinela
│   │       │   │   ├── fhir.rs        # HL7 FHIR R4
│   │       │   │   ├── validators.rs  # CNS, CNES, CBO, CRM, COREN e TUSS
│   │       │   │   └── pharmacy.rs    # OMS ATC & RxNorm Active Ingredient Mapping
│   │       │   └── ports/
│   │       │       ├── inbound.rs     # Driving Ports (Query, Spatial, Prov, CSAP, etc.)
│   │       │       └── outbound.rs    # Outbound SPI Traits
│   │       ├── decoders/
│   │       │   ├── blast/             # Descompressor Nativo PKWARE DCL
│   │       │   ├── dbc.rs             # Arquivo .dbc: cabeçalho, conteúdo e CRC-32
│   │       │   ├── csv.rs, json.rs    # Leitores tabulares
│   │       │   ├── dbf/               # Fast DBF para Arrow RecordBatch
│   │       │   ├── geoarrow.rs        # Apache GeoArrow Points
│   │       │   └── netcdf.rs          # Matrizes Climáticas em Grade
│   │       ├── infrastructure/
│   │       │   ├── transport/         # Tokio FTP DATASUS, HTTP Streaming, Local File
│   │       │   ├── state/             # Disk Sync State (Auditoria JSON Atômica com Locking)
│   │       │   └── storage/           # Hive-Parquet Cache com Time-Travel
│   │       └── sources/               # 28 fontes (22 do Brasil e 6 globais), uma por arquivo
│   │           └── catalog/           # Descrição, colunas e dicionários de cada fonte
│   │   └── tests/
│   │       ├── sources/               # Testes das fontes, um arquivo por órgão
│   │       └── fixtures/              # fontes/ (arquivos dos órgãos) e referencia/ (tabelas oficiais e R)
│   ├── brhealth-cli/                  # CLI Nativo de Alta Performance (Subcomandos analíticos)
│   ├── brhealth-ffi/                  # C-ABI plana e Arrow C Data Interface
│   ├── brhealth-python/               # Bindings PyO3 e Acessores Semânticos
│   ├── brhealth-mcp/                  # Servidor MCP
│   └── brhealth-r/                    # Pacote R
├── AGENTS.md                          # Regras do projeto, para pessoas e agentes de IA
├── .agents/skills/                    # Skills por tarefa
└── .claude/                           # Atalho para as skills e agente revisor
```

### Otimizações do Compilador em Release
```toml
[profile.release]
opt-level = 3
lto = "fat"
codegen-units = 1
strip = true
```
