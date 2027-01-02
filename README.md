<div align="center">

# BRHealth

**Dados públicos de saúde do Brasil, do arquivo oficial ao indicador, com método aberto e cada número rastreável**

[![CI/CD](https://github.com/MarcelDevBr/brhealth/actions/workflows/ci.yml/badge.svg)](https://github.com/MarcelDevBr/brhealth/actions)
[![Python 3.10+](https://img.shields.io/badge/Python-3.10+-blue.svg)](https://marceldevbr.github.io/brhealth/INSTALLATION/)
[![R 4.2+](https://img.shields.io/badge/R-4.2+-blue.svg)](https://marceldevbr.github.io/brhealth/INSTALLATION/)
[![Licença: AGPL-3.0-or-later](https://img.shields.io/badge/Licen%C3%A7a-AGPL_3.0--or--later-green.svg)](https://www.gnu.org/licenses/agpl-3.0)

[**Manual do Usuário**](https://marceldevbr.github.io/brhealth/MANUAL/) · [Instalação](https://marceldevbr.github.io/brhealth/INSTALLATION/) · [Funcionalidades](https://marceldevbr.github.io/brhealth/FUNCIONALIDADES/) · [As 28 bases](https://marceldevbr.github.io/brhealth/CATALOGO_BASES/) · [Documentação completa](https://marceldevbr.github.io/brhealth/)

</div>

## Resumo

**Problema.** Os microdados do SUS são públicos, mas vêm em formatos antigos (`.dbc`), com colunas que mudam de um ano para outro. Cada pesquisa refaz essa preparação, e raramente dá para repetir o caminho de um número publicado até o arquivo de origem.

**O que é.** O BRHealth é um programa livre que baixa dados do DATASUS, do IBGE e de outras fontes, padroniza datas, municípios e códigos e calcula indicadores epidemiológicos com intervalo de confiança. Funciona em Python, R, no terminal e com assistentes de IA.

**Validação.** As contagens são comparadas com o TabNet e com a leitura independente dos mesmos arquivos; os cálculos, com o R.

**Rastreabilidade.** Cada consulta guarda o endereço, a data e o SHA-256 do arquivo oficial. Cada cálculo informa a fórmula, a referência e os valores de entrada.

**Palavras-chave:** DATASUS; Sistema Único de Saúde; epidemiologia; reprodutibilidade; dados abertos.

## Uso rápido

Os resultados abaixo são saídas reais. Para repetir, veja a [instalação](#instalação).

### 1. Uma taxa com intervalo de confiança e fonte

**Pergunta:** qual foi a mortalidade por doenças do aparelho circulatório (CID-10, I00 a I99) no Acre, em 2022?

```python
import json
import brhealth
import polars as pl

sim = brhealth.sim("AC", 2022)
obitos = sim.to_polars().filter(pl.col("underlying_cause_icd10").str.starts_with("I")).height
taxa = brhealth.rate_ci(obitos, 830_018)  # população do Censo 2022

print(f"{obitos} óbitos")
print(f"{taxa['estimate']:.1f} por 100 mil (IC 95%: {taxa['ci_low']:.1f} a {taxa['ci_high']:.1f})")
print("Método:", taxa["trace"]["references"][0])
print("Dados: ", json.loads(sim.manifest_json)["sources"][0]["uri"])
```

**Resultado:**

```text
910 óbitos
109.6 por 100 mil (IC 95%: 102.6 a 117.0)
Método: Garwood F. Biometrika 1936;28:437-442. https://doi.org/10.1093/biomet/28.3-4.437
Dados:  ftp://ftp.datasus.gov.br/dissemin/publicos/SIM/CID10/DORES/DOAC2022.dbc
```

O intervalo é o exato de Poisson, em que $x$ são os óbitos, $T$ a população e $G$ o quantil da distribuição Gama:

```math
\text{Taxa} = \frac{x}{T} \times 100.000, \qquad IC_{95\%} = \left[G_{0{,}025}(x),\; G_{0{,}975}(x+1)\right] \times \frac{100.000}{T}
```

É uma taxa **bruta**. Para comparar estados, [padronize por idade](https://marceldevbr.github.io/brhealth/MANUAL/). População: [IBGE, tabela 4714](https://sidra.ibge.gov.br/tabela/4714).

### 2. Internações evitáveis e seu custo

**Pergunta:** quais condições sensíveis à atenção primária (CSAP) mais internaram no Acre, em janeiro de 2022?

```python
import brhealth
import polars as pl

sih = brhealth.sih("AC", 2022, month=1).to_polars()
print(
    sih.filter(pl.col("is_csap"))
    .group_by("csap_group_name")
    .agg(pl.len().alias("aih"), pl.col("total_paid_amount").sum().round(2).alias("valor_pago"))
    .sort("aih", descending=True)
    .head(5)
)
```

**Resultado:**

| csap_group_name | aih | valor_pago |
|---|---:|---:|
| Doenças pulmonares | 100 | 68241.13 |
| Infecção do trato urinário | 74 | 19064.61 |
| Doenças cerebrovasculares | 47 | 74148.83 |
| Pneumonias bacterianas | 43 | 21474.18 |
| Diabetes mellitus | 42 | 44310.33 |

A classificação segue a [Portaria SAS/MS 221/2008](https://bvsms.saude.gov.br/bvs/saudelegis/sas/2008/prt0221_17_04_2008.html). AIH é a autorização de internação hospitalar.

### 3. Em R

```r
library(brhealth)

internacoes <- sih_data("AC", 2022, month = 1)
nrow(internacoes)
proportion_ci(sum(internacoes$is_csap), nrow(internacoes))[c("estimate", "ci_low", "ci_high")] |> unlist() |> round(3)
```

**Resultado:** 14,4% das AIH foram por CSAP.

```text
[1] 3977
estimate   ci_low  ci_high 
   0.144    0.134    0.156
```

### 4. No terminal

```bash
brhealth convert DOAC2022.dbc -o obitos.csv
```

**Resultado:** o arquivo do DATASUS vira uma planilha, com todas as colunas originais.

```text
✓ 4159 linhas e 87 colunas gravadas em obitos.csv
```

### 5. Com um assistente de IA

O BRHealth se liga ao assistente por **MCP**, um padrão que permite à IA usar programas. Você pergunta em português; o BRHealth baixa os arquivos do DATASUS, conta e devolve **só os totais**. Nenhum registro de paciente vai para a IA.

**Ligar**, uma vez só, no Claude Code:

```bash
claude mcp add brhealth -- brhealth mcp --stdio
```

**Perguntar:**

> Quantas internações por asma houve em Campinas em 2024, e quanto custaram?

**Resposta** (trecho de uma conversa real):

> Em 2024, o SUS pagou **533 internações por asma** (CID-10 J45 e J46) de moradores de Campinas, ao custo de **R$ 646.590,07**.
>
> | Campinas/SP (3509502) — 2024 | Internações | CSAP | Óbitos | Dias | Valor pago |
> | :--- | ---: | ---: | ---: | ---: | ---: |
> | J45 | 526 | 526 | 1 | 2.064 | R$ 641.437,63 |
> | J46 | 7 | 7 | 1 | 26 | R$ 5.152,44 |
> | Total | 533 | 533 | 2 | 2.090 | R$ 646.590,07 |
>
> **Fonte:** DATASUS/SIH, SP 2024, 12 arquivos mensais.

O total é igual ao do [TabNet](http://tabnet.datasus.gov.br/cgi/deftohtm.exe?sih/cnv/nrsp.def). A IA só escolhe o que consultar; quem conta é o BRHealth. O [guia do MCP](https://marceldevbr.github.io/brhealth/ai/BRHEALTH_MCP_SPEC/) mostra cada etapa dessa conversa, outros programas e os limites.

## Métodos e validação

| O que foi verificado | Comparado com | Resultado |
|---|---|---|
| Asma, moradores de Campinas, 2024 | TabNet | 533 internações e R$ 646.590,07, **iguais** |
| Nascidos vivos e óbitos, Campinas, 2024 | TabNet | 11.465 e 8.972, **iguais** |
| Classificação CSAP, 28.600 códigos | Pacote [csapAIH](https://doi.org/10.5123/s1679-49742019000200021), do R | **Igual**, código a código |
| Taxas, razões e intervalos, 109 casos | R (`stats`, `epitools`) | Diferença relativa de até 10⁻⁹ (10⁻⁷ em uma medida) |

- **Regras de cálculo:** fórmula, referência e limites de cada uma estão nas [Decisões Metodológicas](https://marceldevbr.github.io/brhealth/DECISOES_METODOLOGICAS/) e no [catálogo de fórmulas](https://marceldevbr.github.io/brhealth/FORMULAS/), que pode ser citado.
- **Dado ausente** fica vazio; nenhum valor é preenchido por suposição.
- **Diferenças conhecidas** em relação ao TabNet são [publicadas](https://marceldevbr.github.io/brhealth/DECISOES_METODOLOGICAS/#92-diferenças-conhecidas), inclusive as sem explicação.
- **Desempenho:** baixar e abrir um mês de internações do RJ levou 1,8 s, contra 3,7 s no healthbR, 7,4 s no microdatasus e 14,0 s no PySUS. Parte da diferença vem de entregar menos colunas; veja [como foi medido](https://marceldevbr.github.io/brhealth/BENCHMARKS/).

### Limites

- **AIH não é internação.** No SIH, uma internação longa pode gerar várias linhas. Veja [como contar](https://marceldevbr.github.io/brhealth/MANUAL/#24-cuidados-ao-contar).
- **Dados administrativos** têm sub-registro e erros de codificação, que nenhum programa corrige.
- **Colunas:** cada base traz uma seleção padronizada. Para todas as originais, use `read_dbc`.
- **Renda e leitos por município:** a renda é só a do Censo 2022, e o leito conta na cidade do hospital, não na do morador.
- **Conferência:** nem toda base pôde ser comparada com um total oficial. Veja [os limites, um a um, e o que fazer](https://marceldevbr.github.io/brhealth/MANUAL/#95-limites-que-você-precisa-conhecer).
- **Revisão estatística:** os cálculos foram conferidos com o R, mas ainda não passaram pela revisão de um estatístico externo.
- **R no Windows** não é suportado.
- Conforme a tarefa, [outra ferramenta](https://marceldevbr.github.io/brhealth/ALTERNATIVAS/) pode servir melhor.

## O que dá para fazer

| Objetivo | Recursos |
|---|---|
| **Obter dados** | 28 bases com o mesmo comando; leitura de `.dbc` e `.dbf` locais; saída em CSV, Parquet, pandas, Polars ou R |
| **Medir** | Taxas, proporções, risco relativo, odds ratio, padronização por idade, mortalidade padronizada, anos potenciais de vida perdidos, excesso de mortalidade |
| **Avaliar a atenção primária** | Internações por CSAP, com grupo, valor e dias |
| **Analisar o território** | Código IBGE de 7 dígitos, autocorrelação espacial (I de Moran), taxas suavizadas, índices H3 e S2 |
| **Traduzir códigos** | CID-9, CID-10, CID-11, SNOMED CT, SIGTAP e ATC |
| **Conferir e citar** | Dados ausentes e incoerentes, manifesto de procedência, fórmulas em LaTeX |

Serve a pesquisadores e estudantes, gestores e técnicos de saúde, cientistas de dados, jornalistas e desenvolvedores. A [lista de funcionalidades](https://marceldevbr.github.io/brhealth/FUNCIONALIDADES/) mostra o que existe em cada linguagem.

### As 28 bases

| Grupo | Bases |
|---|---|
| **DATASUS e Ministério da Saúde** | Óbitos (SIM), internações (SIH), nascimentos (SINASC), agravos (SINAN), ambulatório (SIA), estabelecimentos (CNES), vacinação (SI-PNI), atenção primária (SISAB), nutrição (SISVAN), câncer (SISCAN), preços (BPS), população por sexo e idade (POPSVS) |
| **IBGE** | Censo, PNAD Contínua, POF, PeNSE, MUNIC |
| **Clima e ambiente** | INMET, BDQueimadas, PRODES, SISAGUA, Copernicus ERA5, OpenAQ |
| **Social** | CadÚnico |
| **Internacionais** | OMS (GHO), OPAS (PLISA), IHME (GBD), WorldPop |

O IHME exige um arquivo exportado com o seu cadastro. Anos e limites de cada base estão no [catálogo](https://marceldevbr.github.io/brhealth/CATALOGO_BASES/).

## Instalação

A instalação compila o código e exige o [Rust](https://rustup.rs) 1.89 ou mais novo.

```bash
# Python (no Colab ou no Jupyter, coloque ! antes)
pip install "git+https://github.com/MarcelDevBr/brhealth.git#subdirectory=crates/brhealth-python"
pip install polars pyarrow pandas

# Terminal
cargo install --git https://github.com/MarcelDevBr/brhealth.git brhealth-cli
```

Para R, C++ e Java, veja a [Instalação](https://marceldevbr.github.io/brhealth/INSTALLATION/).

> [!WARNING]
> Por enquanto, não use `pip install brhealth`: o PyPI ainda tem a versão 0.1.0, com erros já corrigidos aqui.

## Saber mais

| Quero | Página |
|---|---|
| Seguir um passo a passo | [Baixar dados](https://marceldevbr.github.io/brhealth/guias/baixar-dados-datasus-python/) · [Ler `.dbc`](https://marceldevbr.github.io/brhealth/guias/ler-arquivo-dbc/) · [Internações por município](https://marceldevbr.github.io/brhealth/guias/internacoes-sih-por-municipio/) |
| Ver todas as funções de Python | [Referência de Python](https://marceldevbr.github.io/brhealth/PYTHON_GUIDE/) |
| Usar em Rust, C++ ou Java | [Desenvolvedores](https://marceldevbr.github.io/brhealth/DESENVOLVEDORES/) |
| Entender a arquitetura e as tecnologias | [Arquitetura](https://marceldevbr.github.io/brhealth/architecture/sdd_brhealth/) |
| Acrescentar uma base | [Guia de extensão](https://marceldevbr.github.io/brhealth/EXTENDING_BRHEALTH/) |
| Contribuir | [CONTRIBUTING.md](https://github.com/MarcelDevBr/brhealth/blob/main/CONTRIBUTING.md) |
| Ver o que mudou e o que vem | [CHANGELOG](https://github.com/MarcelDevBr/brhealth/blob/main/CHANGELOG.md) · [Planejamento](https://marceldevbr.github.io/brhealth/PLANEJAMENTO/) |

Dúvida ou erro? [Abra uma issue](https://github.com/MarcelDevBr/brhealth/issues).

## Como citar

Informe a versão usada e cite também a base de dados, com a data do acesso. O [CITATION.cff](https://github.com/MarcelDevBr/brhealth/blob/main/CITATION.cff) traz os dados do programa, e o GitHub gera a citação em *Cite this repository*.

```bibtex
@software{brhealth,
  author  = {{MarcelDevBr}},
  title   = {{BRHealth}: dados de saúde coletiva e determinantes sociais do Brasil},
  year    = {2026},
  url     = {https://github.com/MarcelDevBr/brhealth},
  note    = {Commit usado: informe aqui}
}
```

O [manual](https://marceldevbr.github.io/brhealth/MANUAL/#94-como-citar) tem um modelo de texto para a seção de métodos.

## Licença

[GNU AGPLv3](https://github.com/MarcelDevBr/brhealth/blob/main/LICENSE), com licença comercial disponível com o autor.

Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
