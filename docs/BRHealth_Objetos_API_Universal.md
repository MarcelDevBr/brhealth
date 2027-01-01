<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Guia Unificado da API e Resolução de Fontes com Cache — BRHealth (Agnóstico à Linguagem)

Esta documentação descreve a **API conceitual, o modelo de resolução transparente de dados e o catálogo de fontes** do **BRHealth**, de forma **independente de linguagem de programação** (Rust, Python, C/C++, Java, R).

---

## 1. Princípio Arquitetural: Interface Única e Transparente

No BRHealth, **o usuário e as bibliotecas clientes interagem com as fontes de dados através de uma interface conceitual idêntica e unificada**, independentemente de onde o dado físico resida. 

O consumidor da API **não gerencia manualmente arquivos locais baixados (`.dbc`, `.dbf`, `.csv`)**, caminhos temporários no sistema de arquivos ou fluxos de download manuais. 

### 1.1. Política de Atualização e Cache do Core

- **Cache primeiro, por 30 dias**: se a cópia local tem até 30 dias, ela é usada sem acessar a rede. Passado o prazo, o dado é baixado de novo.
- **Prazo ajustável**: no Python, `brhealth.fetch(..., max_cache_days=N)`. Com `0`, baixa sempre.
- **Contingência**: se a fonte falhar, a cópia vencida é devolvida com aviso e com a data real do download no manifesto.

```mermaid
flowchart TD
    REQ["fetch(source_id, jurisdiction, year, month)"] --> HAS{"Há cópia local dentro do prazo?"}
    HAS -- Sim --> HIT["Lê o cache"]
    HAS -- Não --> REMOTE["Baixa da fonte oficial"]
    REMOTE --> OK{"A fonte respondeu?"}
    OK -- Sim --> STORE["Decodifica, grava no cache e registra o SHA-256"]
    OK -- Não --> OLD{"Há cópia vencida?"}
    OLD -- Sim --> STALE["Devolve a cópia com aviso"]
    OLD -- Não --> ERR["Erro"]
    HIT --> OUT["RecordBatch Apache Arrow"]
    STORE --> OUT
    STALE --> OUT
```

1. **Localização Canônica de Cache**: O cache particionado não usa pastas voláteis como `/tmp`. Ele reside na pasta persistente do usuário (`$HOME/.brhealth/cache` ou variável `BRHEALTH_CACHE_DIR`), particionado por fonte, UF e ano sob o padrão **Hive-Parquet** (`{dataset}/uf={UF}/year={ANO}/snapshot={UUID}/data.parquet`).
2. **Governança de Ciclo de Vida do Cache**: O core oferece operações explícitas para invalidar ou limpar o cache:
   - Limpeza total do cache ou de uma fonte específica (`engine.cache.clear(source_id)`).
   - Limpeza seletiva de dados mais antigos que uma data ou dias de corte (`engine.cache.clear_older_than(days=30)`).

---

## 2. Operações de Gestão de Cache no Core (`engine.cache`)

O motor disponibiliza um sub-objeto de gerenciamento de cache:

| Operação | Parâmetros | Descrição |
| :--- | :--- | :--- |
| **`clear()`** | `[source_id]` | Remove todos os dados em cache. Se `source_id` for informado, limpa apenas a partição daquela fonte (ex: `"datasus.sih"`). |
| **`clear_older_than()`** | `cutoff_date` ou `days` | Remove snapshots e arquivos de dados cujos carimbos de criação sejam anteriores à data ou quantidade de dias de corte (ex: `days=60` ou `cutoff="2025-01-01"`). |
| **`status()`** | `[source_id]` | Retorna o tamanho total ocupado em disco, contagem de snapshots salvos e intervalo de datas das fontes cacheadas. |

---

## 3. Fontes e Acessores

As 27 fontes, com os anos que cada uma aceita, estão no [Catálogo das Bases](CATALOGO_BASES.md). Todas funcionam com `fetch(source_id, ...)`. Estas também têm um acessor próprio:

| Acessor | Fontes |
| :--- | :--- |
| `engine.hospital_morbidity` | SIH |
| `engine.vital_statistics` | SIM e SINASC |
| `engine.notifications` | SINAN, pelo agravo (`disease="DENG"`) |
| `engine.ambulatory` | SIA e CNES, que exigem o mês |
| `engine.demographics` | Censo e pesquisas do IBGE |
| `engine.environmental` | INMET, BDQueimadas, PRODES e SISAGUA |
| `engine.social` | CadÚnico |
| `engine.global_climate` | ERA5 |

---

## 4. Exemplos Conceituais de Uso da API

### 4.1. Consulta Unificada em Python

```python
import brhealth

# 1. Inicializa o motor analítico
engine = brhealth.Engine()

# 2. Chamada padrão: usa o cache de até 30 dias ou baixa da fonte oficial
batch_ac = engine.hospital_morbidity.fetch(
    jurisdiction="AC",
    year=2022,
    month=1,
    harmonize_ibge=True  # padroniza municípios para 7 dígitos canônicos
)

# 3. Baixar de novo, ignorando o cache:
batch_novo = brhealth.fetch("datasus.sih", jurisdiction="AC", year=2022, month=1, max_cache_days=0)

# 4. Gestão e Limpeza Explícita de Cache:
# Limpar registros do cache com mais de 60 dias:
engine.cache.clear_older_than(days=60)

# Limpar apenas os dados cacheados do SIH:
engine.cache.clear(source_id="datasus.sih")

# Para apagar todo o cache local: engine.cache.clear()

# 5. Interoperabilidade direta Zero-Copy para Ciência de Dados
df_polars = batch_ac.to_polars()
tabela_arrow = batch_ac.to_pyarrow()
df_pandas = batch_ac.to_pandas()
```

### 4.2. Consulta Unificada em Rust (`brhealth-core`)

```rust
use chrono::Utc;
use brhealth_core::application::{BRHealthApplicationService, PipelineExecutionOptions};
use brhealth_core::domain::source_spi::{DataQueryParams, GeographicScope};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Instanciar o serviço de aplicação
    let app = BRHealthApplicationService::standard_in_memory()?;

    // 2. Parâmetros de consulta
    let params = DataQueryParams {
        scope: GeographicScope::National { iso_3166_alpha3: "BRA".into() },
        jurisdiction_code: Some("MG".into()),
        year: 2024,
        month: Some(1),
        extra_filters: Default::default(),
        as_of_snapshot: None,
    };

    // 3. Opções de execução (persistência e atualização automática)
    let options = PipelineExecutionOptions {
        force_download: true, // Ignora o cache (o padrão é usar a cópia de até 30 dias)
        persist_to_cache: true,
        harmonize_ibge: true,
        enrich_csap: true,
        ..Default::default()
    };

    // 4. Execução: busca oficial, persiste em cache e emite manifesto FAIR
    let result = app.execute_full_pipeline("datasus.sih", &params, &options).await?;
    println!("Total de registros: {}", result.batches[0].num_rows());

    // 5. Limpeza explícita do cache quando desejado
    app.clear_cache(Some("datasus.sih"))?;

    Ok(())
}
```

---

## 5. Estrutura Canônica de Dados e Metadados do Objeto Retornado

Independentemente da fonte consultada, a saída é encapsulada em um contêiner colunar contíguo **Apache Arrow `RecordBatch`**, contendo:

1. **Schema Rigoroso de Tipos**: Tipagem forte (inteiros de 32/64 bits, floats, timestamps, strings UTF-8 ou dicionários categóricos) sem perda de precisão ou truncamento.
2. **Municípios com 7 dígitos**, com o dígito verificador do IBGE.
3. **Manifesto de proveniência**: endereço, data e SHA-256 de cada arquivo baixado, e as etapas aplicadas. Pode ser exportado em W3C PROV-O.
