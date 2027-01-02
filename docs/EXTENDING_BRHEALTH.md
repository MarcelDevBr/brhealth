<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Como acrescentar uma fonte de dados

Este guia mostra como ligar uma base nova ao BRHealth. O exemplo é real e compilado a cada mudança do projeto: [`examples/nova_fonte.rs`](https://github.com/MarcelDevBr/brhealth/blob/main/examples/nova_fonte.rs) baixa e lê os **óbitos fetais do SIM**.

```bash
cargo run --release -p brhealth-core --example nova_fonte -- 2022
```

## 1. Antes de programar

Confirme três coisas, com o arquivo verdadeiro na mão:

1. **O arquivo existe** no endereço que você vai montar, para mais de um ano e mais de uma UF.
2. **As colunas mudam com o tempo?** Abra um ano antigo e um recente. No SINAN e no SISCAN, por exemplo, nomes e formatos mudam.
3. **Há dicionário oficial** dos códigos. Sem ele, não dê significado ao código: devolva o valor como veio.

## 2. O contrato

Toda fonte implementa `HealthDataSourceSPI`, em `crates/brhealth-core/src/domain/source_spi.rs`:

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

    fn maturity(&self) -> SourceMaturity { SourceMaturity::Beta }
}
```

| Método | O que devolve |
|---|---|
| `metadata` | Identificador (`orgao.base`), nome, órgão, anos publicados e se exige credencial |
| `target_schema` | As colunas e os tipos que a fonte entrega |
| `resolve_locator` | O endereço do arquivo, montado com ano, mês e UF |
| `fetch_and_decode` | Os dados já baixados, lidos e harmonizados |
| `maturity` | `Stable` só depois de conferir o resultado com o arquivo bruto |

O download passa sempre por `context.transport`. É ele que calcula o SHA-256 e registra a procedência no manifesto; quem baixa por fora perde a rastreabilidade.

## 3. Passo a passo

### 3.1 Endereço

```rust
fn resolve_locator(&self, params: &DataQueryParams) -> Result<String, PortError> {
    Ok(format!(
        "ftp://ftp.datasus.gov.br/dissemin/publicos/SIM/CID10/DOFET/DOFET{:02}.dbc",
        params.year % 100
    ))
}
```

Se a base é por estado, use `required_uf(params, "SIGLA")`; se é mensal, `required_month`. As duas devolvem um erro claro quando o parâmetro falta.

### 3.2 Leitura

```rust
ensure_supported_year(&self.metadata(), params.year)?;
let uri = self.resolve_locator(params)?;
let raw = fetch_table(context, &uri, &["CODMUNRES", "DTOBITO", "CAUSABAS"]).await?;
Ok(vec![self.harmonize(&raw)?])
```

`fetch_table` baixa, confere o CRC-32, descompacta o `.dbc` e lê só as colunas pedidas. Para bases com dado final e preliminar, use `fetch_final_or_preliminary`, que avisa quando recorre ao preliminar. CSV, ZIP e planilhas têm leitores em `sources/tabular.rs`.

### 3.3 Harmonização

```rust
fn harmonize(&self, raw: &RecordBatch) -> Result<RecordBatch, PortError> {
    require_columns(raw, "SIM fetal", &["CODMUNRES", "DTOBITO", "CAUSABAS"])?;
    let n = raw.num_rows();
    canonical_batch(
        self.target_schema(),
        vec![
            build_ibge_opt_col(raw, "CODMUNRES", n),
            build_date32_opt_col(raw, "DTOBITO", n),
            build_code_opt_col(raw, &["CAUSABAS"], n),
        ],
    )
}
```

Três regras não têm exceção:

- **Ausente continua ausente.** Campo vazio ou inválido vira `null`, nunca um valor padrão.
- **Coluna que sumiu é erro.** `require_columns` impede que uma mudança de layout vire uma coluna toda vazia.
- **Falha nunca vira tabela vazia.** Se não deu para baixar ou ler, devolva `Err`.

### 3.4 Registro

Para uma fonte só sua, registre-a no seu programa:

```rust
let mut registry = SourceRegistry::standard();
registry.register(SimFetalSource);
```

Para incluí-la no BRHealth, crie o arquivo em `crates/brhealth-core/src/sources/<órgão>/`, declare-o no `mod.rs` da pasta e acrescente-o a `create_pack_brasil` ou `create_pack_global`, em `sources/mod.rs`. Python, R, linha de comando, C e Java passam a enxergá-la sem mais mudanças.

Por fim, defina a amostra da verificação semanal em `crates/brhealth-cli/src/status/samples.rs` e grave o retrato dela:

```bash
cargo run --release -p brhealth-cli -- status datasus.sim_fetal \
  --save-reference crates/brhealth-cli/src/status/reference.json
```

## 4. Fonte declarativa, sem Rust

Se os dados já estão em **Arrow IPC (formato stream)**, basta um manifesto YAML:

```yaml
source_id: "parceiro.visitas"
display_name: "Visitas domiciliares"
maintaining_agency: "Secretaria Municipal de Saúde"
scope: "National"
scope_entity: "BRA"
category: "ClinicalMorbidity"
temporal_resolution: "Mensal"
spatial_resolution: "Municipal"
start_year: 2020
end_year: 2026
locator_template: "https://dados.exemplo.gov.br/visitas/{year}/{month}/{jurisdiction}.arrow"
schema_columns:
  - name: "municipio_ibge"
    data_type: "string"
    nullable: false
  - name: "total_visitas"
    data_type: "uint64"
```

```rust
registry.register_declarative_yaml_file("visitas.yaml")?;
// ou todos os .yaml de uma pasta:
registry.load_declarative_sources_from_dir("fontes/")?;
```

- **Marcadores do endereço:** `{year}`, `{month}`, `{jurisdiction}` e o nome de qualquer filtro extra. Marcador sem valor é erro.
- **Tipos aceitos:** `string`, `uint8`, `uint16`, `uint64`, `int32`, `int64`, `float32`, `float64`, `boolean` e `date32`.
- **Conferência:** só as colunas declaradas são entregues. Coluna ausente, tipo diferente ou arquivo em outro formato geram erro.
- **Limite:** CSV, JSON, Excel e Parquet não são lidos por esse caminho; precisam de um adaptador em Rust. O registro é feito em Rust; Python, R e a linha de comando ainda não carregam manifestos.

## 5. Outro país

Um pacote de país é uma função que devolve a lista de fontes:

```rust
pub fn create_pack_portugal() -> Vec<Arc<dyn HealthDataSourceSPI>> {
    vec![Arc::new(MinhaFontePortuguesa)]
}

registry.extend(create_pack_portugal());
```

As regras brasileiras (IBGE, CSAP, SIGTAP) não se aplicam a ele. Cada país precisa das próprias tabelas de referência.

## 6. Outro transporte ou armazenamento

As portas de saída ficam em `domain/ports/outbound.rs`:

| Porta | Para quê |
|---|---|
| `TransportPort` | Baixar bytes de um endereço (`fetch_bytes`, `fetch_stream`) |
| `DecompressorPort` | Abrir um formato compactado |
| `SyncStatePort` | Guardar a versão de cada base já baixada |

Passe a sua implementação em `SourceExecutionContext` ou `BRHealthApplicationService::new`. O cache em Parquet ainda não é substituível: fica em disco local.

## 7. O que um pull request precisa ter

- [ ] **Arquivo real de teste**, pequeno, em `crates/brhealth-core/tests/fixtures/fontes/`, com total de linhas e de ao menos uma coluna conferidos por outra ferramenta.
- [ ] **Teste de ausência:** campo vazio resulta em `null`.
- [ ] **Teste de falha:** arquivo ou coluna inexistente resulta em erro.
- [ ] **Regra de cálculo nova** documentada em [Decisões Metodológicas](DECISOES_METODOLOGICAS.md), com fórmula e fonte oficial.
- [ ] **Linha no [Catálogo de Bases](CATALOGO_BASES.md)** e no [CHANGELOG](https://github.com/MarcelDevBr/brhealth/blob/main/CHANGELOG.md).
- [ ] `python3 scripts/check_sources.py` mostra `OK` para a fonte.
- [ ] Sem `.unwrap()` nem `.expect()` em `src/`, e com o cabeçalho de direitos autorais.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` e `cargo test --workspace` passam.
