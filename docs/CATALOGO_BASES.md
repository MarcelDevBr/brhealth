<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Catálogo Vivo das 27 Fontes de Dados Oficiais — BRHealth

> **Versão do Catálogo:** 27 fontes determinísticas registradas em `SourceRegistry::standard()` (**21 Country Pack Brasil + 6 Country Pack Global**), extraídas diretamente de [`crates/brhealth-core/src/sources/`](file:///home/marcel/Desenvolvimento/Projetos/brhealth/crates/brhealth-core/src/sources/mod.rs) e [`crates/brhealth-core/src/domain/catalog.rs`](file:///home/marcel/Desenvolvimento/Projetos/brhealth/crates/brhealth-core/src/domain/catalog.rs).  
> **Padrões Garantidos:** Memória colunar Apache Arrow Zero-Copy, nulidade estrita (*zero defaults fictícios*), aliases equivalentes com ponto (`.`) ou sublinhado (`_`, ex.: `datasus.sim` $\equiv$ `datasus_sim`) e proveniência criptográfica **W3C PROV-O + SHA-256**.

---

## 1. Visão Geral por Pacote e Maturidade

| Pacote (`Country Pack`) | Domínios Cobertos | Total de Fontes | `Stable` | `Beta` | `RequiresApiKey` |
| :--- | :--- | :---: | :---: | :---: | :---: |
| **Brasil (`pack_br`)** | DATASUS (11), IBGE (5), MDS (1), Clima/Ambiente (4) | **21** | 9 | 12 | 0 |
| **Global (`pack_global`)** | OMS, OPAS, IHME, Copernicus ERA5, WorldPop, OpenAQ | **6** | 2 | 3 | 1 |
| **Total Oficial** | **7 categorias epidemiológicas e socioambientais** | **27** | **11** | **15** | **1** |

**Legenda de Maturidade (`SourceMaturity`):**
- **`Stable`**: Decodificação nativa (PKWARE DCL/Blast, DBF CP1252, CSV ou JSON/OData), harmonização canônica e testes *golden* validados.
- **`Beta`**: Adaptador oficial registrado com schema canônico Arrow em evolução de cobertura de formatos/endpoints.
- **`RequiresApiKey`**: Requer credenciais ou chave de API configuradas no ambiente de execução (ex.: Copernicus CDS / OpenAQ v3).

---

## 2. Country Pack Brasil (21 Fontes)

### 2.1 DATASUS — Estatísticas Vitais, Morbidade, Atenção Primária e Infraestrutura (11 Fontes)

| ID Canônico | Nome Oficial (`display_name`) | Órgão Mantenedor | Maturidade | Resolução Temporal | Série Suportada | Principais Ressalvas Metodológicas (`caveats`) |
| :--- | :--- | :--- | :---: | :--- | :---: | :--- |
| `datasus.sim` | Sistema de Informações sobre Mortalidade (SIM/DATASUS) | Ministério da Saúde (Brasil) | `Stable` | Diária / Anual | 1979–2024 | Anos mais recentes podem ser preliminares; audite causas mal definidas (CID-10 `R00–R99`) e padronize por idade em comparações inter-regionais. |
| `datasus.sinasc` | Sistema de Informações sobre Nascidos Vivos (SINASC/DATASUS) | Ministério da Saúde (Brasil) | `Stable` | Diária / Anual | 1994–2024 | Verifique completude de escolaridade materna, raça/cor e consultas pré-natal, especialmente antes de 2011 (revisão da DNV). |
| `datasus.sih` | Sistema de Informações Hospitalares (SIHSUS RD/AIH - DATASUS) | Ministério da Saúde (Brasil) | `Stable` | Mensal / Competência | 1998–2024 | Cobre exclusivamente internações financiadas pelo SUS (AIH), excluindo saúde suplementar; um mesmo paciente pode gerar múltiplas AIHs/ano. |
| `datasus.sinan` | SINAN - Sistema de Informação de Agravos de Notificação | DATASUS / Ministério da Saúde | `Stable` | Diária / Semanal / Mensal | 1998–2026 | Sujeito a atraso de digitação, encerramento tardio de casos e subnotificação durante picos epidêmicos. |
| `datasus.siasus` | SIASUS - Sistema de Informações Ambulatoriais do SUS | DATASUS / Ministério da Saúde | `Stable` | Mensal | 1994–2026 | Volume elevado de produção ambulatorial (BPA/APAC); verifique regras de competência e notas técnicas da tabela SIGTAP antes de séries longas. |
| `datasus.cnes` | CNES - Cadastro Nacional de Estabelecimentos de Saúde | DATASUS / Ministério da Saúde | `Stable` | Mensal | 2005–2026 | Cadastro mensal de estabelecimentos, leitos e equipes; filtre por competência (`ano/mês`) e distinga leitos SUS de não-SUS. |
| `datasus.sisab` | Sistema de Informação em Saúde para a Atenção Básica (SISAB / e-SUS APS) | Ministério da Saúde (SAPS / DATASUS - Brasil) | `Stable` | Mensal | 2013–2026 | Mudanças metodológicas de financiamento federal (Previne Brasil / cofinanciamento APS) afetam séries temporais de cadastro e cobertura. |
| `datasus.sipni` | SI-PNI / RNDS - Sistema de Informações do Programa Nacional de Imunizações | DATASUS / CGPNI / Ministério da Saúde | `Beta` | Diária / Mensal | 1994–2026 | Transição histórica de registros agregados para nominais (SI-PNI $\to$ RNDS); verifique quebras de série e completude por dose/município. |
| `datasus.sisvan` | SISVAN - Sistema de Vigilância Alimentar e Nutricional | Ministério da Saúde / SAPS | `Beta` | Mensal / Anual | 2008–2026 | Cobertura concentrada em usuários da APS e beneficiários de programas sociais; avalie representatividade populacional antes de inferências municipais. |
| `datasus.siscan` | SISCAN / SISMAMA / SISCOLO - Sistema de Informação do Câncer | INCA / DATASUS / Ministério da Saúde | `Beta` | Mensal | 2013–2026 | Integra rastreamento citopatológico e mamográfico (transição SISCOLO/SISMAMA $\to$ SISCAN); audite adesão estadual nos anos iniciais. |
| `datasus.bps` | BPS / CMED - Banco de Preços em Saúde e Fármacos | Ministério da Saúde / Anvisa | `Beta` | Mensal / Semestral | 2000–2026 | Registros de compras públicas (BPS) e preços regulados (CMED); padronize apresentações farmacêuticas e deflacione séries monetárias. |

### 2.2 IBGE — Demografia, Inquéritos Domiciliares e Capacidade Municipal (5 Fontes)

| ID Canônico | Nome Oficial (`display_name`) | Órgão Mantenedor | Maturidade | Resolução Temporal | Série Suportada | Principais Ressalvas Metodológicas (`caveats`) |
| :--- | :--- | :--- | :---: | :--- | :---: | :--- |
| `ibge.censo` | IBGE Censo Demográfico | Instituto Brasileiro de Geografia e Estatística (IBGE) | `Stable` | Decenal | 1970–2026 | Periodicidade decenal (Censo 2020 adiado para 2022); utilize estimativas ou projeções oficiais para denominadores intercensitários. |
| `ibge.pnad` | IBGE PNAD Contínua - Pesquisa Nacional por Amostra de Domicílios | Instituto Brasileiro de Geografia e Estatística (IBGE) | `Beta` | Trimestral | 2012–2026 | Amostragem probabilística complexa (estratos, conglomerados e pesos amostrais); considere desenho amostral ao inferir variâncias. |
| `ibge.pof` | Pesquisa de Orçamentos Familiares (POF) | Instituto Brasileiro de Geografia e Estatística (IBGE) | `Beta` | Quinquenal | 2002–2026 | Periodicidade plurianual (ex.: 2002–2003, 2008–2009, 2017–2018); aplique pesos domiciliares e atenção a deflatores regionais. |
| `ibge.pense` | Pesquisa Nacional de Saúde do Escolar (PeNSE) | IBGE / Ministério da Saúde | `Beta` | Trienal | 2009–2026 | Edições específicas (2009, 2012, 2015, 2019); mudanças no público-alvo escolar entre edições exigem cuidado em tendências temporais. |
| `ibge.munic` | Pesquisa de Informações Básicas Municipais (MUNIC) | Instituto Brasileiro de Geografia e Estatística (IBGE) | `Beta` | Bienal | 1999–2026 | Bloco temático de saúde/gestão varia entre edições; verifique disponibilidade do módulo específico por ano. |

### 2.3 MDS — Determinantes Sociais e Vulnerabilidade (1 Fonte)

| ID Canônico | Nome Oficial (`display_name`) | Órgão Mantenedor | Maturidade | Resolução Temporal | Série Suportada | Principais Ressalvas Metodológicas (`caveats`) |
| :--- | :--- | :--- | :---: | :--- | :---: | :--- |
| `mds.cadunico` | CadÚnico - Cadastro Único para Programas Sociais | Ministério do Desenvolvimento e Assistência Social (MDS) | `Beta` | Mensal | 2003–2026 | Base administrativa de famílias de baixa renda; ciclos de averiguação cadastral e atualizações bienais impactam contagens mensais. |

### 2.4 Clima, Meio Ambiente e Saúde Planetária no Brasil (4 Fontes)

| ID Canônico | Nome Oficial (`display_name`) | Órgão Mantenedor | Maturidade | Resolução Temporal | Série Suportada | Principais Ressalvas Metodológicas (`caveats`) |
| :--- | :--- | :--- | :---: | :--- | :---: | :--- |
| `environmental.inmet` | INMET - Estações Meteorológicas de Superfície | Instituto Nacional de Meteorologia (INMET / MAPA) | `Stable` | Horária / Diária | 1961–2026 | Estações automáticas podem apresentar lacunas horárias/diárias por falha de sensor; audite taxas de nulidade (`missing_values()`) antes de agregações. |
| `environmental.bdqueimadas` | BDQueimadas - Focos de Calor e Fumaça por Satélite | Instituto Nacional de Pesquisas Espaciais (INPE / MCTI) | `Beta` | Diária / Satelital | 1998–2026 | Contagem de focos depende do satélite de referência (ex.: AQUA_M-T); não misture múltiplos satélites sem filtro em séries históricas. |
| `environmental.prodes` | Monitoramento de Desmatamento por Satélite (PRODES / INPE) | Instituto Nacional de Pesquisas Espaciais (INPE / MCTI) | `Beta` | Anual | 1988–2026 | Ano PRODES compreende agosto do ano anterior a julho do ano de referência; harmonize janela temporal ao cruzar com morbimortalidade. |
| `environmental.sisagua` | SISAGUA - Vigilância da Qualidade da Água para Consumo Humano | Ministério da Saúde / SVSA | `Beta` | Mensal | 2007–2026 | Frequência de monitoramento varia conforme porte municipal e tipo de solução de abastecimento (SAA/SAC/SAI). |

---

## 3. Country Pack Global (6 Fontes)

| ID Canônico | Nome Oficial (`display_name`) | Órgão Mantenedor | Maturidade | Resolução Temporal | Série Suportada | Principais Ressalvas Metodológicas (`caveats`) |
| :--- | :--- | :--- | :---: | :--- | :---: | :--- |
| `global.who_gho` | WHO GHO - Global Health Observatory | World Health Organization (OMS / WHO) | `Stable` | Anual | 1950–2026 | Indicadores reportados e modelados por Estados-Membros; inspecione intervalos de incerteza (`low`/`high`) e estratos de sexo/idade antes de comparar países. |
| `global.openaq` | OpenAQ Global Air Quality Monitoring | OpenAQ Community / EPA / EEA | `Stable` | Horário e Diário | 2015–2026 | Rede heterogênea de estações de referência e sensores de baixo custo; a API v3 em produção requer `OPENAQ_API_KEY` e auditoria de cobertura espacial. |
| `global.copernicus_era5` | Copernicus ERA5-Land Reanalysis | European Centre for Medium-Range Weather Forecasts (ECMWF) | `RequiresApiKey` | Horária / Diária / Mensal | 1950–2026 | Requer credenciais do Copernicus Climate Data Store (CDS API); grade regular `0.1°` (~9 km) indexável para H3 Res 7. |
| `global.ihme_gbd` | IHME GBD - Global Burden of Disease Study | Institute for Health Metrics and Evaluation (IHME / Univ. Washington) | `Beta` | Anual | 1990–2026 | Estimativas modeladas (DALYs, YLLs, YLDs) sujeitas a revisões entre ciclos GBD (ex.: GBD 2019 vs. GBD 2021); sempre cite o ciclo utilizado. |
| `global.paho_plisa` | PAHO / OPAS PLISA - Plataforma de Informação de Saúde das Américas | Organização Pan-Americana da Saúde (OPAS / PAHO) | `Beta` | Semanal | 2014–2026 | Indicadores epidemiológicos semanais (ex.: arboviroses nas Américas); sujeitos a consolidação retrospectiva pelos Ministérios da Saúde membros. |
| `global.worldpop` | WorldPop - High Resolution Population Mapping | WorldPop Project / University of Southampton | `Beta` | Anual | 2000–2026 | Grade demográfica modelada de 100 m (mapeável para H3 Res 8); verifique se a série selecionada é *UN-adjusted* antes de usar como denominador. |

---

## 4. Exemplos Lado a Lado: Python, R, CLI e Linguagem Natural (`@BRHealth` MCP)

### 4.1 Ingestão e Análise em 1 Linha (Python vs. R vs. CLI)

**Python (API 1-Linha + Arrow Zero-Copy):**
```python
import brhealth

# 1. Atalhos ergonômicos de 1 linha (SIM, SIH com CSAP, SISAB)
df_sim = brhealth.sim(uf="SP", year=2023).to_polars()
df_sih = brhealth.sih(uf="MG", year=2023, month=1, enrich_csap=True).to_pandas()
df_aps = brhealth.sisab(uf="RJ", year=2023).to_pyarrow()

# 2. Qualquer uma das 27 fontes via fetch() + auditoria automática de qualidade
batch = brhealth.fetch("global.who_gho", jurisdiction="BRA", year=2022)
print(batch.missing_values())
print(batch.quality_report(lang="pt"))

# 3. Catálogo auto-documentado e decodificador trilíngue (PT/EN/ES)
meta = brhealth.info("datasus.sim", lang="pt")
cols = brhealth.variables("datasus.sih", lang="en")
raca = brhealth.dictionary("datasus.sim", "RACACOR", lang="es")
sexo = brhealth.decode_label("SEXO", "2", lang="en")  # -> "Female"
```

**R (`brhealth-r` via `extendr`):**
```r
library(brhealth)

# 1. Ingestão nativa (descompressão .dbc em Rust)
sim_sp <- sim_data(uf = "SP", year = 2023L)
sih_mg <- sih_data(uf = "MG", year = 2023L, month = 1L, enrich_csap = TRUE)
aps_rj <- sisab_data(uf = "RJ", year = 2023L)

# 2. Introspecção do catálogo e dicionários oficiais do SUS
meta <- source_info("datasus.sim", lang = "pt")
vars <- source_variables("datasus.sih", lang = "en")
dict <- source_dictionary("datasus.sim", "RACACOR", lang = "pt")

# 3. Validações e classificações vetorizadas em Rust
is_csap(c("J450", "I10", "S060"))        # TRUE, TRUE, FALSE
validate_ibge(c("3550308", "3304557"))   # TRUE, TRUE
```

**CLI Nativa (`brhealth`):**
```bash
# Listar todas as 27 fontes oficiais registradas
brhealth sources

# Executar pipeline completo (ingestão + IBGE 7 dígitos + H3 + CSAP + Parquet + PROV-O)
brhealth fetch --source datasus.sih --uf SP --year 2023 --month 1 --enrich-csap --h3-resolution 8 --out-parquet sih_sp_2023_01.parquet

# Consultas epidemiológicas e econômicas instantâneas
brhealth csap J45
brhealth dv 355030
brhealth apvp 35 42 18 55 --cutoff 70 --population 100000
brhealth roi --avoidable-cost 1500000 --investment 500000 --attributable-fraction 0.50

# Iniciar servidor MCP (local offline LGPD ou HTTP para Gemini/ChatGPT Web)
brhealth mcp --stdio
brhealth mcp --http 127.0.0.1:8080
```

### 4.2 Linguagem Natural via `@BRHealth` MCP (Gemini Web, ChatGPT Web, Claude Desktop)

Todas as respostas via `brhealth-mcp` são **100% determinísticas em Rust**, acompanhadas de tabela verificada (*verbatim*), guardrails bioestatísticos automáticos e **Recibo de Auditoria 1-Clique (W3C PROV-O + SHA-256)**:

| Cenário | Prompt em Linguagem Natural | Ferramenta MCP Acionada |
| :--- | :--- | :--- |
| **Explorar Catálogo** | *"Liste todas as fontes de dados climáticos e ambientais disponíveis no BRHealth em inglês."* | `list_sources(category="climate", lang="en")` |
| **Harmonizar Território & SUS** | *"Valide o código IBGE histórico `520210` em 1985 (transição GO/TO) e o CNES `2077485`."* | `resolve_municipality(ibge_code="520210", reference_year=1985, cnes="2077485")` |
| **Classificar CSAP & Ontologia** | *"O CID-10 `J45` é CSAP? Verifique consistência para sexo feminino, 32 anos, e mapeie para CID-11 e SNOMED-CT."* | `classify_csap(cid10="J45", sex="F", age_years=32)` |
| **Bioestatística & Economia** | *"Calcule o APVP (corte 70 anos) e o IC 95% de Poisson para óbitos com idades [28, 41, 55, 62] em uma população de 50.000 hab. (ano 2023) em modo didático."* | `compute_epidemiological_report(indicator="apvp", ages=[28,41,55,62], population=50000, year=2023, explain_mode="didactic")` |
| **Auditoria de Qualidade** | *"Avalie os guardrails bioestatísticos para um município com 14 óbitos em 2024 e 18% de causas mal definidas (R00–R99)."* | `check_data_quality(total_rows=14, event_count=14, year=2024, ill_defined_causes_pct=18.0)` |
| **Análise Primária / TCC** | *"Calcule o Alfa de Cronbach para estes 3 itens da minha escala Likert de Intenção Comportamental (TCP)."* | `analyze_research_survey(analysis_type="cronbach_alpha", items=[...])` |

---

## 5. Tabela de Referência Rápida: Dicionários Oficiais do SUS (`PT-BR / EN / ES`)

Extraído literalmente de `brhealth_core::domain::catalog::source_dictionary` e `decode_sus_label`. Todos os nomes aceitam também seus aliases canônicos (`sex`, `race_ethnicity`, `education`, `admission_type`, `closure_outcome`, `gestational_status`).

### 5.1 `SEXO` (Alias: `sex`, `patient_sex`)

| Código | Português (`pt`) | English (`en`) | Español (`es`) |
| :---: | :--- | :--- | :--- |
| `1` *(ou `M`)* | Masculino | Male | Masculino |
| `2` *(ou `F`)* | Feminino | Female | Femenino |
| `0` / `9` *(ou `I`)* | Ignorado | Unknown | Ignorado |

### 5.2 `RACACOR` (Alias: `RACA_COR`, `race_ethnicity`)

| Código | Português (`pt`) | English (`en`) | Español (`es`) |
| :---: | :--- | :--- | :--- |
| `1` | Branca | White | Blanca |
| `2` | Preta | Black | Negra |
| `3` | Amarela | Asian (Yellow) | Amarilla (Asiática) |
| `4` | Parda | Brown (Parda / Mixed) | Parda (Mestiza) |
| `5` | Indígena | Indigenous | Indígena |
| `9` | Ignorado | Unknown | Ignorado |

### 5.3 `ESC` (Alias: `ESC2010`, `ESCOLARIDADE`, `education`)

| Código | Português (`pt`) | English (`en`) | Español (`es`) |
| :---: | :--- | :--- | :--- |
| `1` | Nenhuma | None | Ninguna |
| `2` | 1 a 3 anos | 1 to 3 years | 1 a 3 años |
| `3` | 4 a 7 anos | 4 to 7 years | 4 a 7 años |
| `4` | 8 a 11 anos | 8 to 11 years | 8 a 11 años |
| `5` | 12 anos e mais | 12 years or more | 12 años o más |
| `9` | Ignorado | Unknown | Ignorado |

### 5.4 `CAR_INT` — Caráter da Internação SIH-SUS (Alias: `admission_type`)

| Código | Português (`pt`) | English (`en`) | Español (`es`) |
| :---: | :--- | :--- | :--- |
| `01` *(ou `1`)* | Eletivo | Elective | Electivo |
| `02` *(ou `2`)* | Urgência | Urgency / Emergency | Urgencia |
| `03` *(ou `3`)* | Acidente no local de trabalho ou a serviço da empresa | Occupational accident | Accidente laboral |
| `04` *(ou `4`)* | Acidente no trajeto para o trabalho | Commuting accident | Accidente en el trayecto laboral |
| `05` *(ou `5`)* | Outros tipos de acidente de trânsito | Other traffic accident | Otros accidentes de tránsito |
| `06` *(ou `6`)* | Outros tipos de lesões e envenenamentos por agentes químicos ou físicos | Other injuries and poisonings by chemical or physical agents | Otras lesiones y envenenamientos por agentes químicos o físicos |

### 5.5 `EVOLUCAO` — Evolução do Caso SINAN (Alias: `closure_outcome`)

| Código | Português (`pt`) | English (`en`) | Español (`es`) |
| :---: | :--- | :--- | :--- |
| `1` | Cura | Cure / Recovery | Curación |
| `2` | Óbito pelo agravo notificado | Death due to notified condition | Defunción por el evento notificado |
| `3` | Óbito por outras causas | Death from other causes | Defunción por otras causas |
| `9` | Ignorado | Unknown | Ignorado |

### 5.6 `CS_GESTANT` — Idade Gestacional SINAN (Alias: `gestational_status`) *(Bônus Oficial)*

| Código | Português (`pt`) | English (`en`) | Español (`es`) |
| :---: | :--- | :--- | :--- |
| `1` | 1º Trimestre | 1st Trimester | 1.er Trimestre |
| `2` | 2º Trimestre | 2nd Trimester | 2.º Trimestre |
| `3` | 3º Trimestre | 3rd Trimester | 3.er Trimestre |
| `4` | Idade gestacional ignorada | Unknown gestational age | Edad gestacional ignorada |
| `5` | Não | Not pregnant | No embarazada |
| `6` | Não se aplica | Not applicable | No aplica |
| `9` | Ignorado | Unknown | Ignorado |
