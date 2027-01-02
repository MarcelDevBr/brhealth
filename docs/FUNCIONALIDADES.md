<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Funcionalidades

Tudo o que o BRHealth faz e onde cada função está disponível. Célula vazia quer dizer que a função não existe naquela interface. Para aprender a usar, veja o [Manual do Usuário](MANUAL.md).

As colunas mostram o nome da função em Python e em R, o comando do terminal (depois de `brhealth`) e a função do [servidor MCP](ai/BRHEALTH_MCP_SPEC.md), para assistentes de IA.

## Dados

| O que faz | Python | R | Terminal | IA (MCP) | Rust |
|---|---|---|---|---|---|
| Listar as 28 fontes | `Engine().list_sources()` |  | `sources` | `list_sources` | ✓ |
| Baixar qualquer base | `fetch` | `fetch_source` | `fetch` |  | ✓ |
| Atalhos para óbitos, internações e atenção primária | `sim`, `sih`, `sisab` | `sim_data`, `sih_data`, `sisab_data` |  |  |  |
| Contar internações, óbitos e nascimentos, só totais |  |  |  | `query_health_data` | ✓ |
| Abrir `.dbc` e `.dbf` do computador | `read_dbc` | `read_dbc` | `convert` |  | ✓ |
| Exportar | pandas, Polars, PyArrow | `data.frame` | CSV, Parquet |  | Arrow, Parquet |
| Testar se as fontes respondem |  |  | `status` |  |  |
| Ver e limpar o cache | `Engine().cache` | `cached_files` (só ver) | `clean-cache` |  | ✓ |

## Entender os dados

| O que faz | Python | R | Terminal | IA (MCP) | Rust |
|---|---|---|---|---|---|
| Descrição, ressalvas e citação da base | `info` | `source_info` |  |  | ✓ |
| Colunas e nomes originais | `variables` | `source_variables` |  |  | ✓ |
| Dicionário de códigos (pt, en, es) | `dictionary`, `decode_label` | `source_dictionary` |  |  | ✓ |
| Dados ausentes e alertas | `missing_values`, `quality_report` |  |  | `check_data_quality` | ✓ |
| Origem com SHA-256 | `manifest_json`, `export_fair_manifest` | `provenance` | manifesto do `fetch` | na resposta | ✓ |

## Indicadores

| O que faz | Python | R | Terminal | IA (MCP) | Rust |
|---|---|---|---|---|---|
| Internação evitável (CSAP) por CID-10 | `is_csap`, `classify_cid10` | `is_csap` | `csap` | `classify_csap` | ✓ |
| Resumo de CSAP: taxa, custo e dias | `Engine().evaluate_csap` |  |  |  | ✓ |
| Tabela por município e ano | `municipal_table` | `municipal_table` |  |  | ✓ |
| Retorno do investimento (ROI) | `compute_roi` |  | `roi` | `compute_epidemiological_report` | ✓ |
| Anos potenciais de vida perdidos | `compute_apvp`, `compute_apvp_rate`, `compute_batch_apvp` |  | `apvp` | `compute_epidemiological_report` | ✓ |
| Mortalidade padronizada por idade | `compute_age_standardized_mortality_rate` |  |  | `compute_epidemiological_report` | ✓ |
| Taxa e proporção com intervalo de confiança | `rate_ci`, `proportion_ci` | `rate_ci`, `proportion_ci` |  |  | ✓ |
| Razão de taxas | `rate_ratio` | `rate_ratio` |  |  | ✓ |
| Risco relativo, odds ratio e frações atribuíveis | `two_by_two` | `two_by_two` |  |  | ✓ |
| Taxa padronizada com intervalo | `standardized_rate` | `standardized_rate` |  |  | ✓ |
| RMP e excesso de mortalidade | `smr`, `excess_mortality` | `smr`, `excess_mortality` |  |  | ✓ |
| Semana epidemiológica | `epi_week` | `epi_week` |  |  | ✓ |
| Fórmula, suposições e referências | `formula`, `formulas` | `formula_info` |  |  | ✓ |
| Relacionar registros sem identificador comum |  |  |  |  | ✓ |

## Território

| O que faz | Python | R | Terminal | IA (MCP) | Rust |
|---|---|---|---|---|---|
| Validar município | `validate_ibge_code` | `validate_ibge` |  | `resolve_municipality` | ✓ |
| Completar o código para 7 dígitos | `harmonize_ibge_code`, `calculate_ibge_dv` |  | `dv` | `resolve_municipality` | ✓ |
| Município que mudou de código | `reconcile_historical_ibge_code` |  |  |  | ✓ |
| Células H3 | `latlng_to_h3`, `h3_to_latlng`, `h3_grid_disk`, `h3_grid_distance` |  |  |  | ✓ |
| Células S2 | `coord_to_s2_cell`, `s2_cell_to_coord` |  | `s2` |  | ✓ |
| I de Moran e suavização bayesiana | `morans_i`, `empirical_bayes_rates` | `morans_i`, `empirical_bayes_rates` |  |  | ✓ |
| Junção espacial |  |  |  |  | ✓ |

## Códigos de saúde

| O que faz | Python | R | Terminal | IA (MCP) | Rust |
|---|---|---|---|---|---|
| Capítulo da CID-10 | `icd10_chapter` |  |  |  | ✓ |
| CID-9 e CID-10 | `map_icd9_to_icd10`, `map_icd10_to_icd9` |  | `cid9` |  | ✓ |
| CID-10 para CID-11 e SNOMED CT | `map_icd10_to_icd11`, `map_icd10_to_snomed` |  |  |  | ✓ |
| Procedimentos SIGTAP, amputação e diálise | `parse_sigtap_code`, `is_amputation_procedure`, `is_dialysis_procedure` |  |  |  | ✓ |
| Medicamentos ATC e RxNorm | `lookup_atc`, `map_atc_to_rxnorm` |  |  |  | ✓ |
| Coerência entre doença, sexo e idade | `validate_biological_consistency` |  |  |  | ✓ |
| Cartão Nacional de Saúde (CNS) |  | `validate_cns` |  |  | ✓ |
| CNES, CBO, CRM, COREN, TUSS e ANS |  |  |  |  | ✓ |
| Exportar em HL7 FHIR R4 |  |  |  |  | ✓ |

## Extensão

| O que faz | Python | R | Terminal | IA (MCP) | Rust |
|---|---|---|---|---|---|
| Nova base em Rust ou YAML |  |  |  |  | ✓ |
| Servidor para assistentes de IA |  |  | `mcp` |  |  |

## C++ e Java

As duas linguagens têm parte das funções: dígito verificador do IBGE, CSAP, H3 e ROI. Em C++ também é possível baixar dados. Veja [Desenvolvedores](DESENVOLVEDORES.md).

## Limites

- As conversões entre CID-9, CID-10, CID-11, SNOMED, ATC e RxNorm são **parciais**. Sem correspondência segura, o resultado é vazio.
- O pacote de R funciona no Linux e no macOS, não no Windows.
- No MCP, a consulta aos dados cobre só internações, óbitos e nascimentos.
- Na tabela por município, a renda é só a do Censo 2022, e o leito conta na cidade do hospital.
- Validar um código confere o formato e o dígito, não se o cadastro está ativo.

A lista completa, com o que fazer em cada caso, está no [Manual, seção 9.5](MANUAL.md#95-limites-que-você-precisa-conhecer). As regras de cálculo e as referências oficiais estão em [Decisões Metodológicas](DECISOES_METODOLOGICAS.md).
