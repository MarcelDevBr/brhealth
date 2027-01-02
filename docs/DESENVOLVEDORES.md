<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# BRHealth em Rust, C++ e Java

Para embutir o BRHealth em outro sistema. Para analisar dados em Python, R ou no terminal, veja o [Manual do Usuário](MANUAL.md). A instalação de cada linguagem está em [Instalação](INSTALLATION.md), e o desenho interno, em [Arquitetura](architecture/sdd_brhealth.md).

## 1. Rust (`brhealth-core`)

Adicione a dependência ao seu `Cargo.toml`:

```toml
[dependencies]
brhealth-core = { path = "crates/brhealth-core" }
arrow = "60.3"
tokio = { version = "1.0", features = ["full"] }
```

### Cálculos e classificações

```rust
use std::sync::Arc;
use brhealth_core::domain::analytics::csap::{
    classify_cid10, compute_csap_metrics, compute_primary_care_roi, CsapGroup
};
use brhealth_core::domain::analytics::mortality::{compute_apvp, compute_apvp_rate};
use brhealth_core::domain::transforms::ibge::{calculate_ibge_dv, harmonize_ibge_code};
use brhealth_core::domain::transforms::ontology::{Icd10Code, MedicalOntologyHarmonizer};
use brhealth_core::domain::spatial::h3::coord_to_h3_index;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Validação territorial do IBGE (Luhn Módulo 10)
    let raw_ibge = "355030";
    let dv = calculate_ibge_dv(raw_ibge)?;
    let codigo_harmonizado = harmonize_ibge_code(raw_ibge)?;
    println!("Município canônico: {} (DV: {})", codigo_harmonizado, dv);

    // 2. Ontologia Médica Tipada e Zero-Alocação
    let code = Icd10Code::parse("J45.0")?;
    println!("Código: {}, Capítulo: {:?}", code.as_str(), code.chapter());

    // 3. Classificação de CSAP (Portaria MS/SAS nº 221/2008)
    if let Some(grupo) = classify_cid10("J45.0") {
        assert_eq!(grupo, CsapGroup::Asma);
        println!("CSAP detectada: Grupo {} ({})", grupo.id(), grupo.name());
    }

    // 4. Cálculo de Retorno sobre Investimento da Atenção Primária
    let custo_evitavel = 1_000_000.0;
    let investimento_aps = 200_000.0;
    let fracao_atribuivel = 0.50; // 50% de eficácia da APS
    let roi = compute_primary_care_roi(custo_evitavel, investimento_aps, fracao_atribuivel)?;
    println!("ROI da APS: {:.1}%", roi * 100.0); // 150.0%

    // 5. Mortalidade Prematura (APVP / YLL)
    let idades = vec![25, 34, 49, 18, 61];
    let total_apvp = compute_apvp(&idades, 70);
    let taxa_apvp = compute_apvp_rate(total_apvp, 50_000)?;
    println!("Total APVP: {} anos perdidos | Taxa: {:.2} por 100k hab.", total_apvp, taxa_apvp);

    // 6. Indexação Espacial Uber H3
    let lat = -23.55052;
    let lon = -46.633308;
    let h3_index = coord_to_h3_index(lat, lon, 8)?;
    println!("Célula H3 Res 8: {:#x}", h3_index);

    Ok(())
}
```

### Baixar dados

```rust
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

Para abrir um `.dbc` que já está no computador, use `infrastructure::storage::local_table::read_local_table`.

### Módulos que só o Rust oferece por completo

| Módulo | O que faz |
|---|---|
| `domain::analytics::epidemiology` | Semana epidemiológica, razão de mortalidade padronizada (RMP) e excesso de mortalidade |
| `domain::analytics::linkage` | Relacionamento probabilístico de registros e pseudonimização |
| `domain::analytics::aggregate` | Contagens de internações, óbitos e nascimentos por grupo |
| `domain::spatial::autocorrelation` | I de Moran com teste de significância e suavização bayesiana empírica |
| `domain::spatial::join` | Junção de tabelas por célula H3 ou S2 |
| `domain::transforms::fhir` | `Condition` e `Procedure` em HL7 FHIR R4 |
| `domain::transforms::validators` | CNS, CNES, CBO, CRM e COREN |
| `domain::transforms::supplementary` | TUSS, guias TISS e registro de operadora na ANS |
| `domain::transforms::municipalities` | Lista oficial de municípios do IBGE, por nome ou código |
| `domain::declarative` | Fontes novas descritas em YAML |

Para acrescentar uma base, veja o [guia de extensão](EXTENDING_BRHEALTH.md).

---

## 2. C++20 (`bindings/cpp/include/brhealth.hpp`)

O wrapper C++20 oferece conformidade total com o padrão RAII (*Resource Acquisition Is Initialization*), liberando ponteiros do Apache Arrow automaticamente.

```cpp
#include "bindings/cpp/include/brhealth.hpp"
#include <iostream>

int main() {
    std::cout << "BRHealth Version: " << brhealth::version() << std::endl;

    // 1. Validação IBGE
    uint8_t dv = brhealth::calculate_ibge_dv("355030");
    std::cout << "DV São Paulo: " << static_cast<int>(dv) << std::endl;

    // 2. Classificação de CSAP
    auto csap = brhealth::classify_csap("J45.0");
    if (csap.has_value()) {
        std::cout << "Grupo CSAP: " << static_cast<int>(*csap) << std::endl;
    }

    // 3. Indexação H3
    uint64_t cell_h3 = brhealth::latlng_to_h3(-23.55052, -46.633308, 8);
    std::cout << "H3 Index: 0x" << std::hex << cell_h3 << std::dec << std::endl;

    // 4. Ingestão Colunar com Arrow C Data Interface
    brhealth::Client client;
    brhealth::ArrowRecordBatch batch = client.fetch_mortality("SP", 2022);
    std::cout << "Linhas carregadas via C Data Interface: " << batch.num_rows() << std::endl;

    // SIA e CNES exigem o mês, no quarto argumento
    brhealth::ArrowRecordBatch cnes = client.fetch_source("datasus.cnes", "AC", 2022, 1);
    std::cout << "Estabelecimentos no Acre: " << cnes.num_rows() << std::endl;

    return 0;
}
```

---

## 3. Java 22 ou mais novo (`bindings/jvm/BRHealthEngine.java`)

Usa a *Foreign Function & Memory API*, definitiva desde o Java 22 ([JEP 454](https://openjdk.org/jeps/454)), e a mesma biblioteca do C++ (`brhealth-ffi`):

```java
import br.health.BRHealthEngine;

public class Main {
    public static void main(String[] args) throws Throwable {
        String libPath = "target/release/libbrhealth_ffi.so"; // ou .dylib / .dll

        try (BRHealthEngine engine = new BRHealthEngine(libPath)) {
            // 1. Cálculo de DV do IBGE
            int dv = engine.calculateIbgeDv("355030");
            System.out.println("DV São Paulo: " + dv); // 8

            // 2. Classificação de CSAP
            int grupoCsap = engine.classifyCsap("J45.0");
            System.out.println("Grupo CSAP: " + grupoCsap); // 7

            // 3. Indexação H3
            long h3Index = engine.latLngToH3(-23.55052, -46.633308, (byte) 8);
            System.out.printf("H3 Cell ID: 0x%x%n", h3Index);

            // 4. Retorno sobre Investimento
            double roi = engine.computePrimaryCareRoi(500000.0, 100000.0, 0.50);
            System.out.printf("ROI APS: %.1f%%%n", roi * 100.0); // 150.0%
        }
    }
}
```
