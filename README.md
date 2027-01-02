<div align="center">

# BRHealth

**Dados do DATASUS, do IBGE e de outras fontes de saúde do Brasil, prontos para analisar em Python, R ou no terminal**

[![CI/CD](https://github.com/MarcelDevBr/brhealth/actions/workflows/ci.yml/badge.svg)](https://github.com/MarcelDevBr/brhealth/actions)
[![Python 3.10+](https://img.shields.io/badge/Python-3.10+-blue.svg)](https://marceldevbr.github.io/brhealth/INSTALLATION/)
[![R 4.2+](https://img.shields.io/badge/R-4.2+-blue.svg)](https://marceldevbr.github.io/brhealth/INSTALLATION/)
[![Licença: AGPL-3.0-or-later](https://img.shields.io/badge/Licen%C3%A7a-AGPL_3.0--or--later-green.svg)](https://www.gnu.org/licenses/agpl-3.0)

[**Manual do Usuário**](https://marceldevbr.github.io/brhealth/MANUAL/) · [Instalação](https://marceldevbr.github.io/brhealth/INSTALLATION/) · [Funcionalidades](https://marceldevbr.github.io/brhealth/FUNCIONALIDADES/) · [As 27 bases](https://marceldevbr.github.io/brhealth/CATALOGO_BASES/) · [Documentação completa](https://marceldevbr.github.io/brhealth/)

</div>

Você pede a base, o estado e o ano. O BRHealth baixa da fonte oficial, abre o `.dbc`, padroniza datas e municípios e devolve uma tabela.

**Exemplo:** quais internações evitáveis mais ocorreram no Acre em janeiro de 2022, e quanto custaram?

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

| Grupo | AIH | Valor pago (R$) |
|---|---:|---:|
| Doenças pulmonares | 100 | 68.241,13 |
| Infecção do trato urinário | 74 | 19.064,61 |
| Doenças cerebrovasculares | 47 | 74.148,83 |
| Pneumonias bacterianas | 43 | 21.474,18 |
| Diabetes mellitus | 42 | 44.310,33 |

## Para quem é

| Você é | O BRHealth ajuda a |
|---|---|
| **Pesquisador ou estudante** | Baixar microdados, calcular indicadores e citar a origem exata de cada número |
| **Gestor ou técnico de saúde** | Medir internações evitáveis, mortalidade e custos do seu município |
| **Cientista de dados** | Levar dados do SUS direto para pandas, Polars ou R |
| **Jornalista** | Conferir números e perguntar em português, por um assistente de IA |
| **Desenvolvedor** | Embutir tudo isso em sistemas Rust, C++ ou Java |

## O que dá para fazer

- **Baixar 27 bases** com o mesmo comando, e reaproveitar o que já foi baixado.
- **Abrir arquivos `.dbc` e `.dbf`** que você já tem e convertê-los para CSV ou Parquet.
- **Achar internações evitáveis (CSAP)**, com grupo, valor pago e dias de internação.
- **Calcular indicadores:** anos potenciais de vida perdidos, mortalidade padronizada por idade, taxas, risco relativo e odds ratio com intervalo de confiança.
- **Corrigir códigos de município** do IBGE, de 6 para 7 dígitos, e agrupar pontos no mapa (H3 e S2).
- **Consultar códigos** de doenças (CID-9, CID-10, CID-11, SNOMED), procedimentos (SIGTAP) e medicamentos (ATC).
- **Conferir a qualidade:** dados ausentes, alertas e registros incoerentes.
- **Rastrear cada número:** do resultado até a linha do arquivo oficial, com endereço, data e SHA-256.
- **Citar a fórmula:** equação em LaTeX, suposições e referência original de [cada cálculo](https://marceldevbr.github.io/brhealth/FORMULAS/).
- **Perguntar a um assistente de IA**, que recebe só totais, nunca registros de pacientes.

A [lista de funcionalidades](https://marceldevbr.github.io/brhealth/FUNCIONALIDADES/) mostra o que existe em Python, R, terminal, IA e Rust.

### As 27 bases

| Grupo | Bases |
|---|---|
| **DATASUS e Ministério da Saúde** | Óbitos (SIM), internações (SIH), nascimentos (SINASC), agravos (SINAN), ambulatório (SIA), estabelecimentos (CNES), vacinação (SI-PNI), atenção primária (SISAB), nutrição (SISVAN), câncer (SISCAN), preços (BPS) |
| **IBGE** | Censo, PNAD Contínua, POF, PeNSE, MUNIC |
| **Clima e ambiente** | INMET, BDQueimadas, PRODES, SISAGUA, Copernicus ERA5, OpenAQ |
| **Social** | CadÚnico |
| **Internacionais** | OMS (GHO), OPAS (PLISA), IHME (GBD), WorldPop |

O IHME exige um arquivo exportado com o seu cadastro. Anos e limites de cada base estão no [catálogo](https://marceldevbr.github.io/brhealth/CATALOGO_BASES/).

## Instalar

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

## Usar

**Python**

```python
import brhealth

obitos = brhealth.sim("AC", 2022).to_pandas()
dengue = brhealth.fetch("datasus.sinan", jurisdiction="AC", year=2022, extra_filters={"disease": "DENG"}).to_pandas()
print(len(obitos), len(dengue))
```

**R**

```r
library(brhealth)
internacoes <- sih_data("AC", 2022, month = 1)
mean(internacoes$is_csap)
```

**Terminal**

```bash
brhealth fetch --source datasus.sim --uf AC --year 2022 --out-parquet obitos.parquet
brhealth convert DOAC2022.dbc -o obitos.csv
```

**Assistente de IA (MCP)**, aqui no Claude Code:

```bash
claude mcp add brhealth -- brhealth mcp --stdio
```

Depois, pergunte: *"Quantas internações por asma houve em Campinas em 2024?"*

O [Manual do Usuário](https://marceldevbr.github.io/brhealth/MANUAL/) explica cada tarefa em Python, R e terminal.

## Por que confiar

- **Conferido com o TabNet:** em Campinas, em 2024, os totais são iguais para asma (533 internações, R$ 646.590,07), nascimentos (11.465) e óbitos (8.972).
- **Método aberto:** cada regra tem referência oficial, conferência e limites nas [Decisões Metodológicas](https://marceldevbr.github.io/brhealth/DECISOES_METODOLOGICAS/).
- **Cálculos conferidos com o R:** 109 casos de taxas, razões e intervalos, comparados a cada mudança no código.
- **Nada inventado:** o que falta na origem fica vazio.
- **Rápido:** baixar e abrir um mês de internações do RJ levou 1,8 s, contra 3,7 s no healthbR, 7,4 s no microdatasus e 14,0 s no PySUS. Parte da diferença vem de entregar menos colunas; veja [como foi medido](https://marceldevbr.github.io/brhealth/BENCHMARKS/).

## Limites

- Cada base traz uma seleção de colunas padronizadas. Para todas as colunas originais, use `read_dbc`.
- No SIH, cada linha é uma AIH, e uma internação longa pode ter várias. O manual explica [como contar](https://marceldevbr.github.io/brhealth/MANUAL/#24-cuidados-ao-contar).
- O pacote de R não funciona no Windows.
- Conforme a tarefa, [outra ferramenta](https://marceldevbr.github.io/brhealth/ALTERNATIVAS/) pode servir melhor.

## Saber mais

| Quero | Página |
|---|---|
| Seguir um passo a passo | [Baixar dados](https://marceldevbr.github.io/brhealth/guias/baixar-dados-datasus-python/) · [Ler `.dbc`](https://marceldevbr.github.io/brhealth/guias/ler-arquivo-dbc/) · [Internações por município](https://marceldevbr.github.io/brhealth/guias/internacoes-sih-por-municipio/) |
| Ver todas as funções de Python | [Referência de Python](https://marceldevbr.github.io/brhealth/PYTHON_GUIDE/) |
| Usar em Rust, C++ ou Java | [Desenvolvedores](https://marceldevbr.github.io/brhealth/DESENVOLVEDORES/) |
| Entender a arquitetura e as tecnologias | [Arquitetura](https://marceldevbr.github.io/brhealth/architecture/sdd_brhealth/) |
| Acrescentar uma base | [Guia de extensão](https://marceldevbr.github.io/brhealth/EXTENDING_BRHEALTH/) |
| Contribuir | [CONTRIBUTING.md](https://github.com/MarcelDevBr/brhealth/blob/main/CONTRIBUTING.md) |
| Ver o que mudou e o que vem | [CHANGELOG](https://github.com/MarcelDevBr/brhealth/blob/main/CHANGELOG.md) · [Próximos passos](https://marceldevbr.github.io/brhealth/ROADMAP/) |

Dúvida ou erro? [Abra uma issue](https://github.com/MarcelDevBr/brhealth/issues).

## Citação e licença

Para citar, use o [CITATION.cff](https://github.com/MarcelDevBr/brhealth/blob/main/CITATION.cff) e cite também a base de dados.

Licença [GNU AGPLv3](https://github.com/MarcelDevBr/brhealth/blob/main/LICENSE), com licença comercial disponível com o autor.

Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
