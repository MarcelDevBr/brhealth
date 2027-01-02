<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Como baixar dados do DATASUS em Python

Com o BRHealth, uma linha baixa os microdados do DATASUS e devolve uma tabela pronta para o pandas ou o Polars. Não é preciso entrar no FTP nem converter arquivos `.dbc`.

## Instalar

```bash
pip install "git+https://github.com/MarcelDevBr/brhealth.git#subdirectory=crates/brhealth-python"
pip install polars pyarrow pandas
```

A instalação compila o código e exige [Rust](https://rustup.rs). No Google Colab ou no Jupyter, coloque `!` antes de cada comando. A versão 0.1.0 do PyPI tem erros já corrigidos no repositório: por enquanto, não a use.

## Óbitos (SIM)

```python
import brhealth

obitos = brhealth.sim("AC", 2022).to_pandas()
print(len(obitos))
print(obitos["underlying_cause_icd10"].str[:3].value_counts().head())
```

Cada linha é um óbito. A UF é a de residência de quem morreu.

## Internações (SIH)

```python
import brhealth

internacoes = brhealth.sih("AC", 2022, month=1).to_pandas()
print(len(internacoes))
print(internacoes[["admission_date", "main_diagnosis_icd10", "total_paid_amount"]].head())
```

Sem `month`, vem o ano inteiro. Cada linha é uma AIH, e a UF é a do hospital. Veja [como contar internações por município](internacoes-sih-por-municipio.md).

## Nascimentos (SINASC)

```python
import brhealth

nascimentos = brhealth.fetch("datasus.sinasc", jurisdiction="AC", year=2022).to_pandas()
print(len(nascimentos))
print(nascimentos["delivery_type"].value_counts())
```

## Outras bases

`brhealth.fetch` aceita as 27 fontes do projeto, como SINAN, SIA, CNES e Censo. Algumas exigem o mês ou outro filtro:

```python
import brhealth

print(brhealth.Engine().list_sources())
```

O [catálogo das bases](../CATALOGO_BASES.md) mostra os anos disponíveis e os limites de cada uma.

## De onde vieram os dados

Cada tabela guarda o endereço e o SHA-256 dos arquivos usados, para citar na metodologia e repetir a análise:

```python
import brhealth

obitos = brhealth.sim("AC", 2022)
obitos.export_fair_manifest("manifesto.jsonld")
```

A primeira consulta baixa os arquivos. As seguintes usam o cache em `~/.brhealth/cache` por 30 dias. Em computador compartilhado, apague essa pasta ao terminar.

## Quando usar outra ferramenta

Estas funções entregam um conjunto de colunas padronizadas. Para ter todas as do arquivo original, baixe o `.dbc` e [abra com `read_dbc`](ler-arquivo-dbc.md), ou veja [quando usar outra ferramenta](../ALTERNATIVAS.md), como PySUS e microdatasus.
