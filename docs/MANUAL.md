<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Manual do Usuário

Este manual mostra, tarefa por tarefa, como usar o BRHealth em **Python**, em **R** e no **terminal**. Não é preciso ler em ordem.

| Quero… | Seção |
|---|---|
| Instalar | [1](#1-instalar) |
| Baixar dados do DATASUS, do IBGE ou de clima | [2](#2-baixar-dados) |
| Saber o que significa cada coluna e cada código | [3](#3-entender-as-colunas-e-os-códigos) |
| Abrir um arquivo `.dbc` que já tenho | [4](#4-abrir-um-arquivo-dbc) |
| Salvar em CSV, Excel ou Parquet | [5](#5-salvar-o-resultado) |
| Calcular internações evitáveis, mortalidade, taxas e risco relativo | [6](#6-calcular-indicadores) |
| Trabalhar com municípios e mapas | [7](#7-municípios-e-mapas) |
| Converter códigos de doenças, procedimentos e remédios | [8](#8-doenças-procedimentos-e-medicamentos) |
| Conferir a qualidade, rastrear um valor até a fonte e citar | [9](#9-qualidade-e-origem-dos-dados) |
| Saber o que os números não mostram, antes de publicar | [9.5](#95-limites-que-você-precisa-conhecer) |
| Gerenciar os arquivos baixados | [10](#10-arquivos-guardados-no-computador) |
| Perguntar a um assistente de IA | [11](#11-usar-com-um-assistente-de-ia) |
| Ver todos os comandos do terminal | [12](#12-comandos-do-terminal) |
| Resolver um erro | [13](#13-problemas-comuns) |

## Antes de começar

Cinco ideias bastam para usar tudo:

- **Fonte:** cada base tem um nome, como `datasus.sim` (óbitos) ou `ibge.censo`. São 28, listadas no [catálogo](CATALOGO_BASES.md).
- **Consulta:** você informa a fonte, a UF, o ano e, em algumas bases, o mês.
- **Colunas padronizadas:** os nomes vêm em inglês e são os mesmos em Python, R e terminal. Municípios têm sempre 7 dígitos.
- **Dado ausente fica vazio.** O BRHealth nunca preenche com um valor inventado.
- **Cache:** o que foi baixado fica guardado por 30 dias. A primeira consulta usa a internet; as seguintes são quase imediatas.

---

## 1. Instalar

Hoje a instalação compila o código e exige o [Rust](https://rustup.rs) 1.89 ou mais novo.

**Python** (no Colab ou no Jupyter, coloque `!` antes):

```bash
pip install "git+https://github.com/MarcelDevBr/brhealth.git#subdirectory=crates/brhealth-python"
pip install polars pyarrow pandas
```

**R** (Linux e macOS), numa cópia do repositório:

```r
install.packages(c("jsonlite", "nanoarrow"))
install.packages("crates/brhealth-r", repos = NULL, type = "source")
```

**Terminal:**

```bash
cargo install --git https://github.com/MarcelDevBr/brhealth.git brhealth-cli
```

> [!WARNING]
> Não use por enquanto o `pip install brhealth`. Ele traz a versão 0.1.0, com erros já corrigidos no repositório: datas trocadas, óbitos zerados e lista de CSAP incompleta.

Passo a passo por sistema operacional, C++ e Java: [Instalação](INSTALLATION.md).

---

## 2. Baixar dados

### 2.1 As três bases mais usadas

**Python**

```python
import brhealth

obitos = brhealth.sim("AC", 2022)                 # SIM
internacoes = brhealth.sih("AC", 2022, month=1)   # SIH; sem month, o ano todo
nascimentos = brhealth.fetch("datasus.sinasc", jurisdiction="AC", year=2022)

df = internacoes.to_pandas()   # ou .to_polars(), .to_pyarrow()
print(df.head())
```

**R**

```r
library(brhealth)

obitos <- sim_data("AC", 2022)
internacoes <- sih_data("AC", 2022, month = 1)
nascimentos <- fetch_source("datasus.sinasc", "AC", 2022)
head(internacoes)
```

**Terminal**

```bash
brhealth fetch --source datasus.sih --uf AC --year 2022 --month 1 --enrich-csap --out-parquet internacoes.parquet
```

### 2.2 Qualquer outra base

Use `fetch` com o nome da fonte. Algumas pedem o mês ou um filtro próprio:

```python
import brhealth

dengue = brhealth.fetch("datasus.sinan", jurisdiction="AC", year=2022, extra_filters={"disease": "DENG"})
leitos = brhealth.fetch("datasus.cnes", jurisdiction="AC", year=2024, month=1)   # mês obrigatório
censo = brhealth.fetch("ibge.censo", jurisdiction="AC", year=2022)
clima = brhealth.fetch("environmental.inmet", jurisdiction="AC", year=2023)
oms = brhealth.fetch("global.who_gho", year=2020)

for nome, tabela in [("dengue", dengue), ("leitos", leitos), ("censo", censo), ("clima", clima), ("oms", oms)]:
    print(nome, tabela.shape)
```

```r
dengue <- fetch_source("datasus.sinan", "AC", 2022, filters = c(disease = "DENG"))
leitos <- fetch_source("datasus.cnes", "AC", 2024, month = 1)
```

```bash
brhealth fetch --source datasus.sinan --uf AC --year 2022 -f disease=DENG --out-parquet dengue.parquet
```

Parâmetros de `fetch` em Python:

| Parâmetro | Padrão | O que faz |
|---|---|---|
| `source_id` | | Nome da fonte. Obrigatório |
| `jurisdiction` | `None` | UF, ou país nas bases internacionais |
| `year`, `month` | `2024`, `None` | Período |
| `extra_filters` | `None` | Filtros próprios da fonte, descritos no [catálogo](CATALOGO_BASES.md) |
| `enrich_csap` | `False` | Acrescenta o grupo de internação evitável |
| `harmonize_ibge` | `True` | Municípios com 7 dígitos |
| `assign_h3` | `None` | Resolução H3, nas fontes com latitude e longitude |
| `max_cache_days` | `30` | Idade máxima da cópia local; `0` baixa de novo |

### 2.3 Vários estados ou anos

No SIH, uma chamada só:

```python
import brhealth

motor = brhealth.Engine()
sih = motor.hospital_morbidity.fetch(jurisdictions=["AC", "RR"], years=[2021, 2022], month=1)
print(sih.shape)
```

Nas outras bases, junte as tabelas:

```python
import brhealth
import polars as pl

obitos = pl.concat([brhealth.sim(uf, 2022).to_polars() for uf in ["AC", "RR", "AP"]])
print(obitos.height)
```

```r
obitos <- do.call(rbind, lapply(c("AC", "RR", "AP"), sim_data, year = 2022))
```

### 2.4 Cuidados ao contar

- **SIH: cada linha é uma AIH, não uma internação.** Para contar internações, exclua `aih_type == "5"` (continuação de internação longa). Para somar valores e dias, mantenha todas.
- **SIH: o arquivo é o da UF do hospital.** Moradores internados em outro estado estão no arquivo daquele estado.
- **SIH: o ano é o do processamento da conta**, não o da internação.
- **SIH: sexo e idade vêm em `sex` e `age_years`.** Menores de 1 ano têm idade 0. Raça/cor (`race_ethnicity`) só existe a partir de 2008 e pode faltar em muitas internações: informe quantas ficaram sem ela.
- **SIM e SINASC são por UF de residência.**
- **Anos recentes podem ser preliminares** e mudar na próxima publicação do DATASUS.

Um exemplo completo, igual ao TabNet: [Internações por município](guias/internacoes-sih-por-municipio.md).

---

## 3. Entender as colunas e os códigos

```python
import brhealth

print(brhealth.info("datasus.sih")["caveats"])          # ressalvas da base

for coluna in brhealth.variables("datasus.sih")[:3]:    # nome original, nome no BRHealth e descrição
    print(coluna["name"], "->", coluna["canonical_name"], ":", coluna["description"])

print(brhealth.dictionary("datasus.sim", "RACACOR")[:2])  # códigos e rótulos
print(brhealth.decode_label("RACACOR", "4"))              # Parda
```

```r
source_info("datasus.sih")$caveats
source_variables("datasus.sih")
source_dictionary("datasus.sim", "RACACOR")
```

Os textos existem em português, inglês e espanhol: acrescente `lang="en"` ou `lang="es"`.

---

## 4. Abrir um arquivo .dbc

Para arquivos que você já baixou, com todas as colunas originais:

<!-- sem-teste: usa um arquivo do leitor -->
```python
import brhealth

df = brhealth.read_dbc("DOAC2022.dbc").to_pandas()
```

```r
df <- read_dbc("DOAC2022.dbc")
```

```bash
brhealth convert DOAC2022.dbc -o obitos.csv
```

Seleção de colunas, acentos trocados e arquivos corrompidos: [Ler arquivos .dbc](guias/ler-arquivo-dbc.md).

---

## 5. Salvar o resultado

```python
import brhealth

df = brhealth.sim("AC", 2022).to_pandas()

df.to_csv("obitos.csv", index=False)                                                     # para outros programas
df.to_csv("obitos_excel.csv", sep=";", decimal=",", encoding="utf-8-sig", index=False)   # para o Excel em português
df.to_parquet("obitos.parquet")                                                          # menor e mais rápido
```

Em R, use `write.csv2(df, "obitos.csv", row.names = FALSE)` para o Excel em português. No terminal, `--out-parquet` já grava o arquivo.

O Excel mostra no máximo 1.048.576 linhas e apaga zeros à esquerda de códigos. Guarde sempre uma cópia em Parquet ou CSV.

---

## 6. Calcular indicadores

### 6.1 Internações evitáveis (CSAP)

São as internações por condições sensíveis à atenção primária, nos 19 grupos da Portaria SAS/MS nº 221/2008.

```python
import brhealth

sih = brhealth.sih("AC", 2022, month=1)
m = brhealth.Engine().evaluate_csap(sih, reference_population=830_018)   # Acre, Censo 2022

print(f"{m['csap_admissions']} de {m['total_admissions']} AIH ({m['csap_proportion']:.1%})")
print(f"Valor pago: R$ {m['avoidable_cost']:,.2f}")
print(f"Taxa: {m['csap_rate_per_10k']:.2f} por 10 mil habitantes")
```

Resultado: 574 de 3.977 AIH (14,4%), R$ 460.529,10 e 6,92 por 10 mil habitantes no mês.

Para um código só:

```python
import brhealth

print(brhealth.is_csap("J45.0"))                                # True
print(brhealth.csap_group_name(brhealth.classify_cid10("J45.0")))   # Asma
```

```r
mean(internacoes$is_csap)
is_csap(c("J450", "S060"))   # TRUE FALSE
```

```bash
brhealth csap J45.0
```

```math
\text{Taxa de CSAP} = \left( \frac{\sum_{i \in \text{CSAP}} N_i}{\text{População}} \right) \times 10.000
```

### 6.2 Retorno do investimento em atenção primária

```python
import brhealth

roi = brhealth.compute_roi(avoidable_cost=500_000.0, investment=100_000.0, attributable_fraction=0.45)
print(f"{roi:.0%}")   # 125%
```

```bash
brhealth roi --avoidable-cost 500000 --investment 100000 --attributable-fraction 0.45
```

```math
\text{ROI} = \frac{(\alpha \cdot \text{Custo evitável}) - \text{Investimento}}{\text{Investimento}}
```

O valor de $\alpha$ é a parte do custo que você **supõe** evitar. Não há número oficial: cite a referência e mostre mais de um cenário.

### 6.3 Anos potenciais de vida perdidos (APVP)

```python
import brhealth

anos = brhealth.compute_apvp([14, 22, 35, 48, 62, 68, 73, 81], cutoff_age=70)
print(anos, brhealth.compute_apvp_rate(anos, population=50_000))

print(brhealth.compute_batch_apvp(brhealth.sim("AC", 2022), "age_years"))   # todos os óbitos da tabela
```

```bash
brhealth apvp 35 42 18 55 62 --cutoff 70 --population 100000
```

```math
\text{APVP} = \sum_{i=1}^{n} d_i \cdot (L - a_i), \quad a_i < L
```

Aqui $a_i$ é a idade do óbito, $d_i$ o número de óbitos nessa idade e $L$ a idade limite, 70 anos por padrão. Informe na publicação o limite usado. Na taxa, a população é a que está abaixo desse limite.

### 6.4 Mortalidade padronizada por idade

Permite comparar lugares com idades diferentes, usando a população padrão da OMS. Informe óbitos e população nas 18 faixas de 0 a 4 até 85 anos ou mais:

```python
import brhealth

obitos = [10] * 18
populacao = [3000] * 18
print(round(brhealth.compute_age_standardized_mortality_rate(obitos, populacao), 2))   # por 100 mil habitantes
```

### 6.5 Taxas, proporções e razões com intervalo de confiança

```python
import brhealth

# 55 óbitos em 42 mil habitantes, por 100 mil
taxa = brhealth.rate_ci(55, 42_000, multiplier=100_000)
print(f"{taxa['estimate']:.1f} (IC 95%: {taxa['ci_low']:.1f} a {taxa['ci_high']:.1f})")

# 15 pessoas com a condição entre 148 examinadas
print(brhealth.proportion_ci(15, 148)["estimate"])

# A taxa do município é maior que a da região?
razao = brhealth.rate_ratio(55, 42_000, 310, 390_000)
print(razao["estimate"], razao["ci_low"], razao["ci_high"], razao["p_value"])

# Taxa padronizada por idade, nas 18 faixas da OMS, com intervalo
print(brhealth.standardized_rate([10] * 18, [3000] * 18)["ci_high"])
```

```r
taxa <- rate_ci(55, 42000, multiplier = 1e5)
sprintf("%.1f (IC 95%%: %.1f a %.1f)", taxa$estimate, taxa$ci_low, taxa$ci_high)
```

### 6.6 Risco relativo e odds ratio

Informe as quatro contagens e o **desenho do estudo**, que define quais medidas são válidas:

```python
import brhealth

# Expostos: 30 com a doença e 70 sem. Não expostos: 10 com e 90 sem.
t = brhealth.two_by_two(30, 70, 10, 90, design="cohort")
print("Risco relativo:", t["risk_ratio"])
print("Odds ratio:", t["odds_ratio"])
print("Diferença de riscos:", t["risk_difference"])
for nota in t["notes"]:
    print("Atenção:", nota)
```

`design` pode ser `"cohort"` (coorte), `"cross_sectional"` (transversal) ou `"case_control"` (caso-controle). Em caso-controle, só a odds ratio aparece, porque o risco não pode ser estimado. São medidas **brutas**, sem ajuste por idade, sexo ou outro fator. Com uma célula zero, a razão fica vazia: o BRHealth não soma 0,5 às contagens sem avisar.

### 6.7 Mortalidade observada e esperada

```python
import datetime
import brhealth

rmp = brhealth.smr(observed=120, expected=100.0)
print(rmp["smr"], rmp["ci95_low"], rmp["ci95_high"])

excesso = brhealth.excess_mortality(observed=130, baseline=[95, 100, 110, 101])
print(f"{excesso['excess_deaths']:.0f} óbitos a mais ({excesso['p_score']:.0f}%)")

print(brhealth.epi_week(datetime.date(2026, 1, 3)))   # (2025, 53): ano e semana epidemiológica
```

### 6.8 Agrupamento no mapa

`morans_i` diz se áreas vizinhas têm valores parecidos, e `empirical_bayes_rates` suaviza taxas de municípios pequenos. Em Python, as posições dos vizinhos começam em 0; em R, em 1.

```python
import brhealth

vizinhos = [[1], [0, 2], [1, 3], [2, 4], [3]]   # cinco áreas em linha
print(brhealth.morans_i([1.0, 2.0, 3.0, 5.0, 6.0], vizinhos)["p_value"])
print(brhealth.empirical_bayes_rates([1, 12, 30], [900, 15_000, 40_000])["values"])
```

### 6.9 Comparar municípios

Uma linha por município, com população, internações, CSAP, cobertura da atenção primária, leitos e renda:

```python
import brhealth

tabela = brhealth.municipal_table("AC", 2022)
print(tabela.to_polars().select(
    "municipality_name", "population", "csap_admissions", "csap_rate_10k", "csap_ratio"
))
```

```r
tabela <- municipal_table("AC", 2022)
head(tabela[c("municipality_name", "population", "csap_rate_10k", "csap_ratio")])
```

| Coluna | Significado |
|---|---|
| `csap_rate_10k` | Internações evitáveis por 10 mil habitantes, com intervalo em `csap_rate_ci_low` e `csap_rate_ci_high` |
| `csap_expected` | Quantas haveria se o município tivesse as taxas da UF em cada sexo e idade |
| `csap_ratio` | Observadas divididas pelas esperadas. 1,20 é 20% acima do esperado; também tem intervalo |
| `aps_coverage_percent`, `esf_coverage_percent` | Cobertura média no ano: APS desde 2021, ESF até 2020 |
| `coverage_months` | Meses de cobertura usados na média |
| `inpatient_beds`, `inpatient_beds_sus` | Leitos de internação, todos e só do SUS, sem a UTI. Média dos 12 meses, desde 2006 |
| `icu_beds`, `icu_beds_sus` | Leitos de UTI, todos e só do SUS. Média dos 12 meses |
| `inpatient_beds_sus_per_1k` | Leitos de internação do SUS por mil habitantes |
| `mean_income_per_capita_brl`, `median_income_per_capita_brl` | Renda domiciliar por pessoa, média e mediana, em reais por mês |
| `income_year` | Ano da renda: sempre o Censo 2022 |

- **Cidade de divisa:** por padrão, só entram hospitais do próprio estado. Inclua os vizinhos: `municipal_table("SC", 2023, hospital_ufs=["SC", "PR", "RS"])`. `["BR"]` lê o país inteiro e demora bem mais.
- **Não faça ranking com `csap_ratio`.** Ela compara cada município com o estado, não um com o outro.
- **Município pequeno** tem intervalo largo. Mostre o intervalo junto com o número.
- **Leito é do município do hospital;** internação, do município onde a pessoa mora. Cidade sem leito tem 0, e os moradores dela se internam em outra.
- **A renda é de 2022, para qualquer ano a partir dele.** Antes de 2022, fica vazia: o Censo 2010 mediu de outro jeito. O valor não é corrigido pela inflação.
- **O ano precisa estar completo.** Com menos de 12 meses publicados, a função dá erro.

Antes de publicar, veja os [limites](#95-limites-que-você-precisa-conhecer). Método: [Decisões Metodológicas, 5.7](DECISOES_METODOLOGICAS.md#57-tabela-por-município-e-ano).

### 6.10 Ver e citar a fórmula

```python
import brhealth

f = brhealth.formula("rate_ratio")
print(f["latex"])         # equação pronta para o artigo
print(f["assumptions"])   # o que precisa valer
print(f["avoid_when"])    # quando não usar
print(f["references"])    # referência original
```

`brhealth.formulas()` lista todas. Em R, `formula_info()`. As mesmas informações estão em [Fórmulas e referências](FORMULAS.md), e a conferência de cada indicador, em [Decisões Metodológicas](DECISOES_METODOLOGICAS.md).

---

## 7. Municípios e mapas

O DATASUS usa 6 dígitos, e o IBGE, 7. Nas tabelas do BRHealth isso já vem resolvido. Para os seus próprios dados:

```python
import brhealth

print(brhealth.harmonize_ibge_code("355030"))               # 3550308
print(brhealth.validate_ibge_code("3550309"))               # False: dígito errado
print(brhealth.reconcile_historical_ibge_code("520210"))    # 1702109: Araguaína, hoje no Tocantins
```

```r
validate_ibge(c("3550308", "3550309"))   # TRUE FALSE
```

```bash
brhealth dv 355030
```

Para agrupar pontos no mapa sem polígonos, converta latitude e longitude em células H3 ou S2:

```python
import brhealth

celula = brhealth.latlng_to_h3(-23.55052, -46.633308, resolution=8)
print(hex(celula), len(brhealth.h3_grid_disk(celula, k=1)))   # a célula e as 6 vizinhas
print(brhealth.coord_to_s2_cell(-23.55052, -46.633308, level=12))
```

---

## 8. Doenças, procedimentos e medicamentos

```python
import brhealth

print(brhealth.icd10_chapter("I10")["title_pt"])          # Doenças do aparelho circulatório
print(brhealth.map_icd9_to_icd10("493"))                  # J45
print(brhealth.map_icd10_to_icd11("I10"))                 # BA00
print(brhealth.map_icd10_to_snomed("I10"))                # 59621000
print(brhealth.lookup_atc("A10BA02"))                     # Metformina
print(brhealth.parse_sigtap_code("0303140151"))           # grupo, subgrupo, forma, sequência e dígito
print(brhealth.is_dialysis_procedure("0305010107"))
```

As conversões entre classificações são **parciais**: um código sem correspondência segura devolve `None`. Não use a de CID-9 para CID-10 em séries que cruzam 1996; compare por grupos de causas.

Para achar registros a revisar, como parto em homem:

```python
import brhealth

try:
    brhealth.validate_biological_consistency("O80", sex="M", age_years=30)
except ValueError as erro:
    print(erro)
```

O erro indica um registro a **revisar**, não a excluir.

---

## 9. Qualidade e origem dos dados

### 9.1 Dados ausentes e alertas

```python
import brhealth

sim = brhealth.sim("AC", 2022)
print(sim.missing_values()["race_ethnicity"])
for alerta in sim.quality_report()["warnings"]:
    print(alerta["title"], "-", alerta["explanation"])
```

Nem todo alerta é problema: o grupo de CSAP, por exemplo, fica vazio em toda internação que não é CSAP.

### 9.2 De onde veio cada número

Toda tabela guarda o endereço, a data e o SHA-256 dos arquivos usados. Anexe esse manifesto ao seu trabalho:

```python
import brhealth

brhealth.sim("AC", 2022).export_fair_manifest("origem.jsonld")   # padrão W3C PROV-O
```

```r
provenance(obitos)$sources
```

Com o SHA-256, outra pessoa confirma que usou o mesmo arquivo. Isso importa porque o DATASUS corrige arquivos já publicados.

### 9.3 Rastrear um valor até a fonte

Qualquer pessoa pode refazer o caminho, sem confiar no BRHealth:

1. O manifesto dá o **endereço** e o **SHA-256** do arquivo oficial.
2. O `record_id` identifica o **registro** dentro dele.
3. Cada cálculo traz em `trace` a **fórmula**, os **valores de entrada** e a **referência**.

Exemplo: de onde veio a causa de um óbito?

```python
import hashlib, json, pathlib, urllib.request
import brhealth

obitos = brhealth.sim("AC", 2022)
registro = obitos.to_pandas().iloc[0]
fonte = json.loads(obitos.manifest_json)["sources"][0]

# Baixe o arquivo direto do DATASUS e confira se é o mesmo
conteudo = urllib.request.urlopen(fonte["uri"]).read()
print(fonte["uri"], hashlib.sha256(conteudo).hexdigest() == fonte["sha256_raw_payload"])
pathlib.Path("original.dbc").write_bytes(conteudo)

# Ache a mesma linha no arquivo original
original = brhealth.read_dbc("original.dbc").to_pandas()
linha = original[original["CONTADOR"].astype(str).str.strip() == registro["record_id"]].iloc[0]
print(registro["underlying_cause_icd10"], "<-", linha["CAUSABAS"])
```

| Base | `record_id` corresponde a |
|---|---|
| SIM e SINASC | `CONTADOR` |
| SIH | `N_AIH`. Uma internação longa repete o número em meses diferentes |

O arquivo original também pode ser aberto em outro programa, como o TabWin, o PySUS ou o `read.dbc` do R. Se o SHA-256 for diferente, o DATASUS republicou o arquivo depois da sua consulta.

E o rastro de um cálculo:

```python
import json
import brhealth

print(json.dumps(brhealth.rate_ci(55, 42_000)["trace"], indent=2, ensure_ascii=False))
```

### 9.4 Como citar

Cite a **base de dados** e o **BRHealth**. A citação da base sai do próprio programa, e a do BRHealth está em [CITATION.cff](https://github.com/MarcelDevBr/brhealth/blob/main/CITATION.cff):

```python
import brhealth

print(brhealth.info("datasus.sih")["citation"])
```

### 9.5 Limites que você precisa conhecer

Leia antes de publicar um resultado. Se algum se aplica ao seu estudo, declare no texto.

**Tabela por município** ([seção 6.9](#69-comparar-municípios))

| Limite | O que fazer |
|---|---|
| A renda existe só para 2022. Anos seguintes repetem o valor; anteriores ficam vazios | Informe que é do Censo 2022, sem correção pela inflação |
| O leito conta na cidade do hospital, que também atende gente de fora | Não use como medida de acesso dos moradores |
| Leitos dependem de cada hospital manter o cadastro (CNES) em dia | Investigue saltos de um ano para outro |
| Os leitos de UTI conferem com o arquivo do DATASUS, mas não foram comparados com o TabNet | Compare com o TabNet se a UTI for central no estudo |
| Por padrão, só entram internações em hospitais do próprio estado | Em cidade de divisa, inclua os estados vizinhos |
| Um valor extremo pode vir do jeito como o hospital registra. Em Irineópolis (SC), 2023, `csap_ratio` é 7,8: a contagem está certa, mas a causa não foi investigada | Verifique o hospital local antes de concluir algo sobre a atenção primária |

**Bases e códigos**

| Limite | O que fazer |
|---|---|
| CadÚnico: não achamos um total oficial aberto para comparar | Confira o total com o órgão antes de publicar |
| Conversão de CID-9 para CID-10: é parcial | Não use em séries que cruzam 1996; compare por grupos de causas |
| SIH: em Campinas, 2024, duas internações em 60.452 estão no arquivo do DATASUS e não no TabNet, sem motivo conhecido | Diferenças muito pequenas podem não ser erro seu |
| INMET e OpenAQ: não há total oficial. A leitura está certa, mas isso não garante os sensores | Procure falhas e valores estranhos na série |

A lista completa do que foi e do que não foi conferido está em [Decisões Metodológicas, seção 9](DECISOES_METODOLOGICAS.md#9-conferências-e-limites).

---

## 10. Arquivos guardados no computador

Ficam em `~/.brhealth/cache` (no Windows, `%USERPROFILE%\.brhealth\cache`), em Parquet. Para usar outra pasta, defina a variável `BRHEALTH_CACHE_DIR`. No terminal, a gravação só acontece com `--persist-cache`.

```python
import brhealth

cache = brhealth.Engine().cache
print(cache.status())                      # pasta, tamanho e quantidade
print(len(cache.files("datasus.sim")))     # arquivos de uma base
cache.clear_older_than(days=60)            # apaga os antigos
```

`cache.clear("datasus.sim")` apaga uma base, e `cache.clear()`, tudo. Em R, `cached_files("datasus.sim")` lista os arquivos.

> [!WARNING]
> **Os arquivos contêm microdados**
>
> Em computador compartilhado, apague-os ao terminar. Ao publicar, oculte contagens pequenas, que podem identificar pessoas. Veja [Governança e LGPD](LGPD_GOVERNANCE.md).

Para juntar muitos estados e anos sem encher a memória, abra os arquivos do cache direto no Polars ou no DuckDB, como no [guia de Python](PYTHON_GUIDE.md#23-gestão-e-inspeção-do-cache-hive-parquet).

---

## 11. Usar com um assistente de IA

O BRHealth funciona como servidor MCP. O assistente pergunta, o BRHealth baixa e conta, e **só os totais** voltam, nunca registros de pacientes:

> **Você:** Quantas internações por asma houve em Campinas em 2024?
>
> **Assistente:** 533 internações, com R$ 646.590,07 pagos pelo SUS.

No Claude Code:

```bash
claude mcp add brhealth -- brhealth mcp --stdio
```

Consulta internações, óbitos e nascimentos. O guia [Servidor MCP](ai/BRHEALTH_MCP_SPEC.md) mostra essa conversa passo a passo, o que dá para perguntar, outros programas e os limites.

---

## 12. Comandos do terminal

`brhealth <comando> --help` mostra todas as opções.

| Comando | O que faz |
|---|---|
| `brhealth sources` | Lista as 28 fontes |
| `brhealth status [texto]` | Baixa uma amostra de cada fonte, mostra quais respondem e avisa se colunas ou linhas mudaram |
| `brhealth fetch` | Baixa uma base e, com `--out-parquet`, grava o resultado |
| `brhealth convert ARQUIVO -o SAIDA` | Converte `.dbc` ou `.dbf` para CSV ou Parquet |
| `brhealth csap CID` | Diz se um CID-10 é internação evitável e o grupo |
| `brhealth roi` | Retorno do investimento em atenção primária |
| `brhealth apvp IDADES` | Anos potenciais de vida perdidos |
| `brhealth dv CODIGO` | Completa o código do município |
| `brhealth cid9 CODIGO` | Converte CID-9 em CID-10 |
| `brhealth s2 --lat LAT --lon LON` | Célula S2 de um ponto |
| `brhealth mcp --stdio` | Servidor para assistentes de IA; com `--http 127.0.0.1:8080`, abre também uma página no navegador |
| `brhealth clean-cache` | Apaga os arquivos guardados |
| `brhealth check-env` | Mostra pastas e estado do programa |
| `brhealth version` | Versão e licença |

---

## 13. Problemas comuns

Em Python, todos os erros de consulta herdam de `brhealth.BRHealthError`:

```python
import brhealth

try:
    brhealth.fetch("datasus.cnes", jurisdiction="AC", year=2022)
except brhealth.ValidationError as erro:
    print(erro)   # o CNES exige o mês
```

| O que apareceu | O que fazer |
|---|---|
| `ValidationError` | Falta o mês ou um filtro, ou a UF ou o ano não existe na base. A mensagem diz qual |
| `SourceNotFoundError` | Nome de fonte errado, ou o DATASUS ainda não publicou o período. Confira com `brhealth sources` |
| `TransportError` | A internet ou o servidor da fonte falhou. Tente de novo; `brhealth status` mostra quais respondem |
| Aviso de dado desatualizado | A fonte falhou e veio a cópia guardada, com a data dela |
| `ValueError: Código IBGE inválido` | O código precisa ter 6 ou 7 números |
| A tabela não tem o método que eu uso no pandas | Converta antes com `.to_pandas()` ou `.to_polars()` |
| Memória insuficiente | Baixe por mês ou por UF e use o cache, como na [seção 10](#10-arquivos-guardados-no-computador) |
| O número não bate com o TabNet | Veja os [cuidados ao contar](#24-cuidados-ao-contar) e as [diferenças conhecidas](DECISOES_METODOLOGICAS.md#92-diferenças-conhecidas) |
| Erro ao instalar | [Solução de problemas da instalação](INSTALLATION.md#8-solução-de-problemas-comuns-troubleshooting) |

Não resolveu? [Abra uma issue](https://github.com/MarcelDevBr/brhealth/issues) com o comando usado e a mensagem completa.
