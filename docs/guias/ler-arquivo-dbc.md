<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Como ler arquivos .dbc do DATASUS

O `.dbc` é o formato em que o DATASUS publica microdados como SIM, SIH, SINASC e SINAN. É uma tabela DBF comprimida com o algoritmo PKWARE DCL ("blast"). Excel, pandas e programas que abrem DBF não leem esse arquivo diretamente.

> [!NOTE]
> **Não confunda**
>
> Existem outros formatos com a extensão `.dbc`, como os de redes CAN de veículos e os do Visual FoxPro. Esta página trata só do `.dbc` do DATASUS.

## Abrir um arquivo que já está no computador

Em Python:

<!-- sem-teste: usa um arquivo do leitor -->
```python
import brhealth

tabela = brhealth.read_dbc("DOAC2022.dbc")
df = tabela.to_pandas()  # ou .to_polars()
```

Em R:

```r
library(brhealth)
df <- read_dbc("DOAC2022.dbc")
```

Veja como [instalar o BRHealth](../INSTALLATION.md). A função também lê `.dbf` e mantém **todas as colunas, com os nomes e os códigos originais**. Para ler só algumas, o que economiza memória em arquivos grandes:

<!-- sem-teste: usa um arquivo do leitor -->
```python
tabela = brhealth.read_dbc("DOAC2022.dbc", columns=["SEXO", "CAUSABAS"])
```

## Converter .dbc para CSV ou Excel

Pela linha de comando, sem programar:

```bash
brhealth convert DOAC2022.dbc -o obitos.csv
brhealth convert DOAC2022.dbc -o obitos.parquet
```

O Excel em português espera ponto e vírgula e vírgula decimal. Para abrir com dois cliques, grave assim em Python:

<!-- sem-teste: usa um arquivo do leitor -->
```python
df.to_csv("obitos.csv", sep=";", decimal=",", encoding="utf-8-sig", index=False)
```

> [!WARNING]
> O Excel apaga os zeros à esquerda de códigos como `01` e mostra no máximo 1.048.576 linhas. Use-o para consultar, não para guardar os dados.

## Baixar e ler de uma vez

Se você ainda não tem o arquivo, informe a base, a UF e o ano. O BRHealth baixa do DATASUS e lê:

```python
import brhealth

df = brhealth.sim("AC", 2022).to_pandas()
```

Neste caso as colunas vêm **padronizadas**, com nomes como `underlying_cause_icd10` e municípios com 7 dígitos. Veja [como baixar dados do DATASUS](baixar-dados-datasus-python.md).

## Problemas comuns

- **Acentos trocados:** o arquivo pode declarar a codificação errada ou nenhuma. Tente `encoding="cp850"` ou `encoding="cp1252"`.
- **Arquivo corrompido ou incompleto:** o BRHealth confere o CRC-32 gravado no `.dbc` e recusa o arquivo se não bater. Baixe-o de novo.
- **Aviso de valores ilegíveis:** um campo numérico ou de data continha outra coisa. O valor fica vazio, e o aviso diz a coluna e a quantidade.
- **Falta de memória:** peça só as colunas de que precisa, com `columns`.

## Como foi conferido

Três arquivos reais (óbitos do Acre em 2022, internações do Acre em janeiro de 2022 e botulismo em 2022) foram lidos também com o `datasus-dbc` e o `dbfread`, que não usam código do BRHealth. Os 816.896 valores são iguais.
