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

## Se você quer os dados, não precisa abrir o arquivo

O BRHealth baixa o `.dbc`, confere se ele está íntegro, descomprime e devolve uma tabela. Informe a base, a UF e o ano:

```python
import brhealth

tabela = brhealth.fetch("datasus.sim", jurisdiction="AC", year=2022)
df = tabela.to_pandas()  # ou .to_polars()
df.to_csv("obitos_ac_2022.csv", index=False)
```

O `.csv` abre no Excel e em qualquer outro programa. Veja como [instalar e baixar outras bases](baixar-dados-datasus-python.md).

Pela linha de comando, o resultado sai em Parquet:

```bash
brhealth fetch --source datasus.sim --uf AC --year 2022 --out-parquet obitos_ac_2022.parquet
```

## Se você já tem o arquivo no computador

O BRHealth ainda não abre um `.dbc` avulso pelo Python, pelo R nem pela linha de comando. Para isso, use:

| Linguagem | Ferramenta |
|---|---|
| Python | [readdbc](https://pypi.org/project/readdbc/) ou [PySUS](https://github.com/AlertaDengue/PySUS) |
| R | [read.dbc](https://cran.r-project.org/package=read.dbc) |
| Windows | [TabWin](https://datasus.saude.gov.br/transferencia-de-arquivos/), do próprio DATASUS |

## Problemas comuns

- **Acentos trocados:** o arquivo pode estar em CP850 ou em CP1252. O BRHealth usa a página de código indicada no próprio arquivo.
- **Arquivo corrompido:** downloads por FTP podem ser interrompidos. O BRHealth confere o CRC-32 gravado no arquivo e o recusa se não bater.
- **Falta de memória:** meses grandes do SIA e do SIH ocupam muito depois de abertos. O BRHealth lê o `.dbc` em blocos.
