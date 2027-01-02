<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# API Python para pesquisadores

Referência curta do que cada consulta devolve e de como trabalhar com isso. Para começar do zero, veja o [Guia Rápido](PYTHON_QUICKSTART.md).

## Consultar

| Chamada | Dados |
| :--- | :--- |
| `brhealth.sim(uf, year)` | Óbitos |
| `brhealth.sih(uf, year, month)` | Internações, com CSAP. Sem mês, traz o ano todo |
| `brhealth.sisab(uf, year, month)` | Atenção primária |
| `brhealth.fetch(source_id, jurisdiction, year, month, ...)` | Qualquer uma das [27 fontes](CATALOGO_BASES.md) |
| `brhealth.read_dbc(path, columns=None, encoding=None)` | Um `.dbc` ou `.dbf` do seu computador, com todas as [colunas originais](guias/ler-arquivo-dbc.md) |

Parâmetros de `fetch()`:

| Parâmetro | Padrão | O que faz |
| :--- | :--- | :--- |
| `harmonize_ibge` | `True` | Municípios com 7 dígitos |
| `enrich_csap` | `False` | Acrescenta o grupo de CSAP |
| `extra_filters` | `None` | Filtros próprios da fonte, como `{"disease": "DENG"}` |
| `max_cache_days` | 30 | Idade máxima da cópia local. Com `0`, baixa de novo |

Vários estados e anos de uma vez, no SIH:

```python
import brhealth

engine = brhealth.Engine()
lote = engine.hospital_morbidity.fetch(jurisdictions=["AC", "RR"], years=[2021, 2022], month=1)
print(lote.shape)
```

## O lote devolvido

| Membro | Devolve |
| :--- | :--- |
| `shape`, `num_rows`, `columns`, `schema` | Dimensões, nomes e tipos |
| `head(n)`, `tail(n)`, `lote["coluna"]` | Partes do lote, sem copiar os dados |
| `to_polars()`, `to_pandas()`, `to_pyarrow()`, `to_dict()` | Conversões |
| `missing_values()`, `quality_report()` | Dados ausentes e alertas de qualidade |
| `manifest_json`, `export_fair_manifest(caminho)` | Origem dos dados. Com a extensão `.jsonld`, em W3C PROV-O |

```python
sim = brhealth.sim("AC", 2022)
print(sim.columns)
print(sim.missing_values())
idades = sim["age_years"]
```

O que falta na origem vem nulo, nunca com um valor inventado. Os nomes das colunas são os mesmos em Python, R e linha de comando:

```python
for coluna in brhealth.variables("datasus.sih"):
    print(coluna)
```

## Tratar erros

Todos herdam de `brhealth.BRHealthError`.

| Exceção | Quando |
| :--- | :--- |
| `SourceNotFoundError` | A fonte ou o arquivo não existe |
| `ValidationError` | Parâmetro inválido, como UF inexistente ou mês que falta |
| `TransportError` | A rede ou o servidor falhou |

```python
try:
    brhealth.fetch("datasus.cnes", jurisdiction="AC", year=2022)
except brhealth.ValidationError as erro:
    print(erro)  # o CNES exige o mês
```
