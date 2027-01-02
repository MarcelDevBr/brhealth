<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Decisões Metodológicas e Referências

Este documento registra cada regra que altera um número calculado pelo BRHealth: o que o código faz, por quê, em que fonte se apoia e como foi conferida. Serve para quem usa os resultados em pesquisa ou gestão e precisa descrever o método.

**Como ler a conferência:**

- **Conferido**: comparado com a fonte oficial ou com um programa independente, em teste automático ou em verificação registrada aqui.
- **Não conferido**: a regra está documentada, mas falta essa comparação. A lista completa está na [seção 9](#9-conferências-e-limites).

## 1. Princípios

1. **Ausente é nulo.** Um campo vazio ou ilegível na origem vira `null`. Nenhum valor é preenchido por suposição.
2. **Falha é erro.** Arquivo corrompido, layout desconhecido ou mês faltando no meio do ano interrompe a leitura, porque um total incompleto pareceria completo.
3. **Tabela oficial antes de memória.** Classificações são conferidas com o texto publicado pelo órgão responsável, e um trecho dele fica nos testes (`crates/brhealth-core/tests/fixtures/`).

## 2. Leitura dos arquivos

| Decisão | Motivo e referência | Conferência |
| :--- | :--- | :--- |
| O CRC-32 gravado no `.dbc` é verificado, e arquivo divergente é recusado. CRC zerado gera aviso. | Sem isso, um arquivo com um bit trocado era aceito com conteúdo errado. | Conferido em 8 arquivos reais. |
| A codificação do texto segue o byte de idioma do cabeçalho DBF. O SIH declara CP850. | [Tabela de páginas de código (shapelib)](https://sources.debian.org/data/main/s/shapelib/1.6.2-1/web/codepage.html) | Conferido em textos reais do SIH. |
| Idade acima de 130 anos é tratada como ausente. | Critério de plausibilidade do BRHealth. | Não se aplica. |

## 3. Sistemas do DATASUS

Os dicionários de dados estão no FTP público, a partir de `ftp://ftp.datasus.gov.br/dissemin/publicos/`.

### 3.1 SIM — mortalidade

- **Cobertura:** a partir de 1996, quando a causa básica passou à CID-10.
- **Dado preliminar:** usado só quando o final ainda não existe, e registrado no manifesto.
- **Óbito materno**, para a razão de mortalidade materna. Seja $c$ a causa básica, $G$ "morte na gravidez, parto, aborto ou até 42 dias" e $T$ "morte fora desse período":

```math
M = \begin{cases}
1 & c \in \text{O00–O95} \cup \text{O98–O99} \\
\lnot T \lor G & c \in \{\text{A34}, \text{F53}, \text{M83.0}\} \\
G & c \in \{\text{B20–B24}, \text{D39.2}, \text{E23.0}\} \\
0 & \text{caso contrário}
\end{cases}
```

O96 (morte materna tardia) e O97 (sequela) ficam fora.

**Conferência com o TabNet** ([óbitos maternos por UF de residência](http://tabnet.datasus.gov.br/cgi/deftohtm.exe?sim/cnv/mat10uf.def), consulta em 2027-01-01):

| Ano | BRHealth | TabNet | UFs iguais |
|---|---:|---:|---:|
| 2019 | 1.576 | 1.576 | 27 de 27 |
| 2021 | 3.029 | 3.030 | 26 de 27 |
| 2022 | 1.370 | 1.370 | 27 de 27 |

A diferença de 2021 é um óbito do Paraná por F53.0, registrado como ocorrido fora da gravidez e do puerpério. A [nota técnica do TabNet](http://tabnet.datasus.gov.br/cgi/sim/Ob_Mu_Id_Fertil_Mat_1996_2012.pdf) diz que, havendo inconsistência, prioriza a causa; isso explica a contagem. O BRHealth segue o critério escrito nas duas notas, que só admite F53 até 42 dias ou sem informação do período.

Referências: [CONASS, Nota Técnica 8](https://www.conass.org.br/guiainformacao/notas_tecnicas/NT-8-VIG-MORT-MATERNA.pdf); [Portaria GM/MS 1.119/2008](https://www.saude.mg.gov.br/wp-content/uploads/2025/01/Portaria1119de05062008.pdf); [Protocolos de codificações especiais em mortalidade (MS)](https://www.gov.br/saude/pt-br/centrais-de-conteudo/publicacoes/svsa/doencas-cronicas-nao-transmissiveis-dcnt/protocolos-de-codificacoes-especiais-em-mortalidade.pdf); dicionário `SIM/CID10/DOCS/Estrutura_do_SIM_2025.pdf`.

### 3.2 SIH — internações

- O arquivo reúne as internações **processadas** na competência, que podem ter ocorrido em meses anteriores.
- Sem mês, são lidas as 12 competências. Meses finais ainda não publicados geram aviso; falha no meio do ano é erro.
- **Cobertura:** a partir de 1998, quando o diagnóstico passou à CID-10.
- **Cada linha é uma AIH, não uma internação.** Nas internações de longa permanência, sai uma AIH por mês. As continuações têm `aih_type = "5"` (campo `IDENT`), e o TabNet não as conta como internações:

```math
\text{Internações} = \left|\{\, a \in \text{AIH} : \text{IDENT}(a) \neq 5 \,\}\right|
```

- O BRHealth não exclui essas linhas sozinho, porque valor pago e dias de permanência dependem delas. Filtre ao contar internações; o efeito é maior em psiquiatria e tuberculose.
- **Sexo:** `SEXO` 1 é masculino; 2 e 3 são feminino. Outro valor é nulo.
- **Idade:** `IDADE` vem na unidade de `COD_IDADE`: 1 horas, 2 dias, 3 meses, 4 anos e 5 anos acima de 100. Em anos completos:

```math
\text{idade} = \begin{cases} 0 & \text{horas, dias e 0 a 12 meses} \\ \text{IDADE} & \text{anos} \\ 100 + \text{IDADE} & \text{código 5} \end{cases}
```

- Como no TabWin, 12 meses contam como menor de 1 ano. Acima disso, ou com outra unidade, a idade é nula.
- **Raça/cor:** só a partir de 2008. No SIH, **3 é parda e 4 é amarela**, o contrário do SIM; 99 é nulo.
- Referências: dicionário `SIHSUS/200801_/Doc/IT_SIHSUS_1603.pdf` e tabelas `SEXO.CNV`, `RACACOR.CNV` e `IDADE18.CNV` do `TAB_SIH.zip`, em [SIHSUS/200801_/Auxiliar](ftp://ftp.datasus.gov.br/dissemin/publicos/SIHSUS/200801_/Auxiliar/).
- **Conferido:** Acre, 2022: 12 arquivos e 49.547 linhas. O SHA-256 de `RDAC2207.dbc`, calculado à parte, é igual ao do manifesto.

### 3.3 SIA — produção ambulatorial

- O valor informado é o **aprovado** (`PA_VALAPR`). O apresentado pelo prestador (`PA_VALPRO`) inclui glosas. As duas quantidades são informadas: `quantity_produced` (apresentada) e `quantity_approved` (aprovada). Ao dividir valor por quantidade, use a aprovada.
- O mês é obrigatório, pelo volume. Meses divididos pelo DATASUS em partes (`a`, `b`, `c`) são reunidos.
- **Cobertura:** a partir de 2008, com a tabela SIGTAP.
- Referência: dicionário `SIASUS/200801_/Doc/Informe_Tecnico_SIASUS_2019_07.pdf`.

### 3.4 CNES — estabelecimentos

- O mês é obrigatório: somar meses contaria o mesmo leito várias vezes.
- **Leitos de UTI:** códigos 51, 52, 61 a 63, 74 a 83, 85 e 86. Cuidados intermediários (64, 65 e 92 a 95) não são UTI.
- Referências: `CNES/200508_/Auxiliar/TAB_CNES.zip` (tabela `Esp_leit.CNV`); [Portaria SAES/MS 237/2020](https://www.planalto.gov.br/ccivil_03/portaria/prt/portaria%20n%c2%ba%20237-20-ms-saes.htm), para os leitos de COVID-19.

As demais fontes, com série e ressalvas, estão no [Catálogo das 28 Bases](CATALOGO_BASES.md).

## 4. Território

| Decisão | Referência | Conferência |
| :--- | :--- | :--- |
| Municípios são harmonizados para 7 dígitos. Nove códigos oficiais não seguem a regra do dígito verificador e são tratados à parte. | [API de localidades do IBGE](https://servicodados.ibge.gov.br/api/v1/localidades/municipios) | Conferido: 5.571 códigos ativos, iguais aos da tabela do DATASUS. |
| Códigos extintos são convertidos: 60 municípios de Goiás para o Tocantins, Pinto Bandeira e Fernando de Noronha (`2605459`). | Base territorial do DATASUS, jun/2026 (`ftp://ftp.datasus.gov.br/territorio/tabelas/2026/06-base_territorial_jun26.zip`); arts. 13 e 15 do [ADCT](https://www.planalto.gov.br/ccivil_03/constituicao/constituicao.htm) | Conferido com trecho oficial no teste. |
| Células S2 seguem a numeração do Google. | [Hierarquia de células S2](https://s2geometry.io/devguide/s2cell_hierarchy) | Conferido: 300 pontos iguais aos da biblioteca `s2sphere`. |
| A junção espacial devolve **todas** as linhas correspondentes, como um `INNER JOIN`. | Definição da operação. | Conferido em teste. |

A conversão de códigos extintos não redistribui população nem eventos entre municípios que se desmembraram. Para séries longas, use áreas mínimas comparáveis.

## 5. Indicadores

### 5.1 Condições Sensíveis à Atenção Primária (CSAP)

- Lista da [Portaria SAS/MS 221/2008](http://bvsms.saude.gov.br/bvs/saudelegis/sas/2008/prt0221_17_04_2008.html), pelo diagnóstico principal.
- **Conferido:** para todos os códigos de A00.0 a Z99.9, contra o anexo da Portaria.
- As proporções vão de **0 a 1** em todas as interfaces.
- O BRHealth não exclui partos do denominador automaticamente. Informe no método qual denominador usou.

### 5.2 Padronização direta por idade

```math
\text{TP} = 100.000 \sum_{k=1}^{18} w_k \frac{O_k}{P_k}, \qquad w_k = \frac{s_k}{\sum_j s_j}
```

$s_k$ são os percentuais da população padrão mundial da OMS. Os valores publicados somam 100,035 por arredondamento e por isso são divididos pela soma. A faixa de 85 anos ou mais reúne 85–89, 90–94, 95–99 e 100+ (0,635).

- Faixa com população zero é erro, porque a taxa dela é indefinida.
- Referências: OMS, *Age Standardization of Rates: A New WHO Standard*, GPE Discussion Paper 31; [tabela reproduzida pelo SEER/NCI](https://seer.cancer.gov/stdpopulations/world.who.html).
- **Conferido** com essa tabela.

### 5.3 Autocorrelação espacial (I de Moran)

- Só há "agrupamento" ou "dispersão" quando $p < 0{,}05$ (bilateral), com variância sob aleatorização. São necessárias ao menos 4 áreas.
- O valor-p usa a aproximação normal. Com poucas áreas, confirme com um teste de permutação.
- Pesos binários: cada vizinho conta 1, sem padronização por linha.
- Referências: Moran PAP. Notes on continuous stochastic phenomena. *Biometrika* 1950;37:17-23. [doi:10.2307/2332142](https://doi.org/10.2307/2332142). Cliff AD, Ord JK. *Spatial Processes: Models and Applications*. London: Pion; 1981.
- **Conferido:** I, Z e p iguais aos da biblioteca `esda` (PySAL) em duas grades de 25 áreas.

### 5.4 Taxas suavizadas (Bayes empírico global)

- Referência: Marshall RJ. Mapping disease and mortality rates using empirical Bayes estimators. *Applied Statistics* 1991;40:283-294. [doi:10.2307/2347593](https://doi.org/10.2307/2347593).
- **Conferido** com a biblioteca `esda`.

### 5.5 Semana epidemiológica

- Começa no domingo; a semana 1 é a que contém 4 de janeiro.
- **Conferido** com o campo `SEM_NOT` do SINAN (Zika): todos os 56.159 registros de 2015 e os 19.742 de 2021 coincidem. Em 2020, 19.034 coincidem e 1.734 diferem, sempre com uma semana a menos no arquivo. Não identificamos a causa.

### 5.6 Medidas com intervalo de confiança

| Medida | Intervalo | Conferido com |
| :--- | :--- | :--- |
| Proporção | Wilson (padrão) ou Clopper-Pearson | R, `prop.test` e `binom.test` |
| Taxa | Exato de Poisson (Garwood) | R, `poisson.test` |
| Razão de taxas | Exato, condicional ao total de eventos | R, `poisson.test` |
| Risco relativo e odds ratio | Katz e Woolf, na escala logarítmica | R, `epitools` |
| Diferença de riscos | Híbrido de Newcombe | Exemplo publicado no artigo e limites do R |
| Fração atribuível na população | Walter | Método delta calculado à parte no R |
| Taxa padronizada direta | Fay e Feuer (gama) | R, `epitools::ageadjust.direct` |

- **Conferido** em 109 casos, com contagens de 0 a 1 milhão e confiança de 90%, 95% e 99%. A diferença relativa máxima aceita é $10^{-9}$, e $10^{-7}$ na fração populacional. Os valores são gerados por [scripts/reference_measures.R](https://github.com/MarcelDevBr/brhealth/blob/main/scripts/reference_measures.R) e comparados a cada mudança no código.
- **Valor de p da razão de taxas:** é o dobro da menor cauda, coerente com o intervalo. O `poisson.test` do R usa outra definição bilateral, e por isso o p dele pode ser um pouco diferente.
- **RMP:** usa a aproximação de Byar, e não o intervalo exato. Com 5 óbitos, os limites diferem menos de 1% dos exatos.
- **Célula zero** na tabela 2×2: a razão fica vazia. Nenhuma correção é somada às contagens.
- **Caso-controle:** só a odds ratio é calculada.
- **Excesso de mortalidade:** a comparação é com a média simples dos períodos informados, sem corrigir tendência nem crescimento da população. O escore z usa o desvio-padrão desses períodos.
- **Amostra complexa** (PNS, PeNSE, PNAD): estes intervalos não consideram peso, estrato e conglomerado, e sairiam estreitos demais.

As equações e as referências originais estão em [Fórmulas e referências](FORMULAS.md).

### 5.7 Tabela por município e ano

`municipal_table` junta `datasus.popsvs`, `datasus.sih`, `datasus.sisab`, `datasus.cnes` e `ibge.censo`. Cada linha é um município de residência; só os leitos são contados pelo município do hospital.

- **População:** estimativa do Ministério da Saúde para 1º de julho, ajustada às projeções do IBGE. Ela difere do Censo: no Acre, em 2022, são 872.566 pessoas, e o Censo contou 830.018. Informe qual usou. Referência: nota técnica `IBGE/doc/NT-POPULACAO-RESIDENTE-2000-2024.pdf`, no [servidor do DATASUS](ftp://ftp.datasus.gov.br/dissemin/publicos/IBGE/doc/).
- **Arquivo de 2025:** o ZIP traz duas versões. O BRHealth lê `POP25.dbf`, a mais nova, que é igual à estimativa do IBGE em todos os municípios. A outra difere em quatro.
- **Taxa bruta:** CSAP por 10 mil habitantes, com intervalo exato de Poisson.
- **Razão padronizada, pelo método indireto:** observado dividido pelo esperado. O esperado aplica ao município as taxas da UF em cada sexo e em 18 faixas de idade (menor de 1, 1 a 4, de 5 em 5 anos e 80 ou mais):

```math
RP_m = \frac{O_m}{E_m}, \qquad E_m = \sum_{s,i} n_{m,s,i} \cdot \frac{\sum_k o_{k,s,i}}{\sum_k n_{k,s,i}}
```

- **Por que o método indireto:** em município pequeno, muitas faixas têm zero casos, e a padronização direta fica instável.
- **Não use para ranking.** Cada razão compara o município com a UF. Duas razões não são comparáveis entre si (Breslow e Day, 1987).
- **O intervalo é otimista.** Ele supõe internações independentes, e uma mesma pessoa pode internar várias vezes.
- **Ano incompleto é erro.** Sem os 12 meses do SIH, a taxa sairia menor do que é. O ano é o do processamento.
- **Hospitais de outros estados:** por padrão, só entram os da própria UF. Em Santa Catarina, 2023, isso deixa fora 0,9% das internações no total, mas até 37% em um município. Informe os vizinhos em `hospital_ufs`, ou `"BR"` para todos.
- **Cobertura:** média simples dos meses publicados, com o número de meses em `coverage_months`. A da ESF (até 2020) e a da APS (desde 2021) são medidas diferentes e não formam uma série. A da APS passa de 100%.
- **Leitos:** seguem o [indicador E.3 da RIPSA](http://tabnet.datasus.gov.br/tabdata/LivroIDB/2edrev/e03.pdf), que divide o número médio anual de leitos do SUS pela população no meio do ano:

```math
L_m = \frac{\frac{1}{12} \sum_{t=1}^{12} l_{m,t}}{\text{população}_m} \times 1.000
```

- **Leito de internação não inclui UTI.** O DATASUS separa os leitos complementares (`TP_LEITO` 3: UTI e cuidados intermediários) desde 2010 ([nota técnica](http://tabnet.datasus.gov.br/cgi/cnes/NT_RecursosF%C3%ADsicos.htm)). A tabela usa a mesma separação em todos os anos, e a UTI tem colunas próprias.
- **Leito não mede acesso.** O hospital atende moradores de outras cidades, e não há quantidade ideal oficial. A tabela de leitos começa em outubro de 2005, então a média anual existe desde 2006. Antes disso, é nula.
- **Casos tratados nos arquivos antigos:** em janeiro de 2006, o DF aparece dividido em regiões administrativas, somadas em Brasília; em São Paulo, 146 leitos são de hospitais ausentes do arquivo de estabelecimentos e entram pelo município informado no arquivo de leitos.
- **Conferência dos leitos:** Santa Catarina, 2023, mês a mês. Os leitos de internação, existentes e do SUS, são iguais aos do TabNet nos 295 municípios (média de 15.782 existentes e 11.297 do SUS). Os de UTI conferem com o arquivo original, lido por um programa à parte; não foram comparados com o TabNet.
- **Renda:** rendimento domiciliar per capita mensal dos moradores, média e mediana, da [tabela 10295 do SIDRA](https://sidra.ibge.gov.br/tabela/10295) (Censo 2022). São reais correntes, sem correção pela inflação.
- **Renda só de 2022.** Anos seguintes repetem o valor, com `income_year` e um aviso. Anos anteriores ficam nulos: a [tabela 3563](https://sidra.ibge.gov.br/tabela/3563), de 2010, traz a média dos domicílios, e não a dos moradores, e as duas não formam uma série.
- **Valores extremos pedem investigação.** Podem vir de como um hospital local registra as internações, e não da atenção primária.

### 5.8 Regra para cálculo novo

Um cálculo só entra no BRHealth com referência original, suposições e limites escritos, conferência com uma ferramenta independente e intervalo de confiança quando for uma estimativa. Entrada para a qual ele não vale é erro, não um número aproximado. Todo resultado traz a fórmula, os valores de entrada, as referências e a versão do programa.

## 6. Ontologias

| Tema | Decisão | Referência |
| :--- | :--- | :--- |
| CID-10 → CID-11 | Código-tronco (antes do ponto) do mapa oficial, para 27 categorias. Serve para tabulação, não para recodificar casos. | [OMS, mapas 2026-01](https://icdcdn.who.int/static/releasefiles/2026-01/mapping.zip) |
| CID-9 → CID-10 | Só converte a categoria que corresponde a **uma** categoria da CID-10. As que se dividem (571, E810, E950, E960 e E965) devolvem nulo. A lista é parcial: para séries que cruzam 1996, agrupe as causas em capítulos ou grupos em cada revisão, em vez de converter código a código. | Títulos da CID-9 do SIM (`ftp://ftp.datasus.gov.br/dissemin/publicos/SIM/CID9/TABELAS/CID9.DBF`) e [mapas GEM 2018 do CMS](https://www.cms.gov/medicare/coding-billing/icd-10-codes) |
| CID-10 → SNOMED CT | 9 categorias, todas com conceito ativo na edição internacional de 2026-07-01. Corrigidos I10, I21 e C61. O uso em sistemas exige licença da SNOMED International. | [Servidor de terminologia HL7](https://tx.fhir.org/) |
| Causas restritas por sexo | Listas 7.8.1 e 7.8.2. | [CID-10, Volume 2 (OMS, 2019)](https://icd.who.int/browse10/Content/statichtml/ICD10Volume2_en_2019.pdf) |
| TUSS | O primeiro dígito indica a tabela: 6 diárias e taxas, 7 materiais e OPME, 9 medicamentos; 1 a 5 e 8, procedimentos. A tabela 19 também tem códigos de 9 dígitos. | [ANS, dados abertos PDA-049](https://dadosabertos.ans.gov.br/FTP/PDA/terminologia_unificada_saude_suplementar_TUSS-049/) |
| Amputação (SIGTAP) | Membro inferior, fora da oncologia: `0408040106`, `0408040114`, `0408050012`, `0408050020` e `0408060042`. O último é "dedo": a tabela não separa mão de pé. Só o procedimento principal da AIH é lido; amputações dentro de cirurgias múltiplas não aparecem. | [SIGTAP, competência 12/2024](ftp://ftp2.datasus.gov.br/public/sistemas/tup/downloads/) |
| Diálise (SIGTAP) | Hemodiálise e diálise peritoneal do subgrupo `030501`, sem hemofiltração, ultrafiltração, treinamento e acompanhamento domiciliar. | [SIGTAP, competência 12/2024](ftp://ftp2.datasus.gov.br/public/sistemas/tup/downloads/) |
| RxNorm | 12 medicamentos, pelo ingrediente. | [RxNav (NLM)](https://rxnav.nlm.nih.gov/REST/) |
| FHIR | Recursos HL7 FHIR R4 base, **sem** declarar conformidade com a RNDS, cujos perfis exigem dados que o DATASUS não publica. | [FHIR R4](https://hl7.org/fhir/R4/), [guia da RNDS](https://rnds-fhir.saude.gov.br/), [RNDS no Simplifier](https://simplifier.net/redenacionaldedadosemsaude) |

**Sexo e idade incompatíveis pedem revisão, não exclusão.** A OMS descreve as listas como códigos "limitados a, ou mais prováveis em" um sexo. O sexo registrado pode estar errado ou não refletir a anatomia da pessoa, como no caso de homens trans. Por decisão do BRHealth, ficam de fora códigos que não dependem da anatomia de quem os recebe (F84.2, L70.5, Y42.4, Y76, Z30.1, Z30.3, Z30.5, Z31.1, Z31.2, Z37, Z64.0, Z64.1 e Z91.7). As regras de idade (causa perinatal acima de 1 ano, demência abaixo de 15) também são critérios do BRHealth.

## 7. Proveniência e cache

- O manifesto lista cada arquivo baixado, com endereço, data e **SHA-256 dos bytes recebidos**, e pode ser exportado em [W3C PROV-O](https://www.w3.org/TR/prov-o/) (`.jsonld`).
- O cache vale **30 dias**. No Python, `max_cache_days` muda o prazo, e `0` baixa de novo. Se a fonte falhar, a cópia vencida é devolvida com aviso e com a data real do download.
- A cópia local só é usada se o SHA-256 dela conferir; caso contrário, o dado é baixado de novo.
- O DATASUS republica arquivos. Para reproduzir um resultado, guarde o manifesto e confira os hashes.

## 8. Privacidade no MCP remoto

- Contagens abaixo de **5** são suprimidas, e nenhum alerta ou média derivada as revela.
- O recibo atesta **só o cálculo** (`scope: calculation_only`). Os valores de entrada vêm de quem chamou e não são conferidos.
- A supressão reduz o risco, mas não garante anonimização. Veja [Governança e LGPD](LGPD_GOVERNANCE.md).

## 9. Conferências e limites

### 9.1 O que foi conferido

Consultas de 2027-01-01. "Arquivo bruto" é a leitura do mesmo arquivo por um programa independente do BRHealth.

| Fonte | Recorte | BRHealth | Referência |
| :--- | :--- | :--- | :--- |
| SIA, mês em duas partes | São Paulo, 12/2011 | 4.555.085 linhas; 80.931.940 apresentadas; 79.395.731 aprovadas; R$ 369.030.406,71 | **Igual** ao [TabNet](http://tabnet.datasus.gov.br/cgi/deftohtm.exe?sia/cnv/qauf.def) |
| SIH | Moradores de Campinas, 2024 | 60.552 AIH; 60.452 sem as 100 de tipo 5 | [TabNet](http://tabnet.datasus.gov.br/cgi/deftohtm.exe?sih/cnv/nrsp.def): 60.550 AIH aprovadas e 60.450 internações. Veja 9.2 |
| Consulta do MCP | Moradores de Campinas, 2024 | 533 internações por asma (J45-J46), R$ 646.590,07 e 2 óbitos; 11.465 nascidos vivos; 8.972 óbitos, 4.351 de mulheres | **Igual** ao TabNet ([SIH](http://tabnet.datasus.gov.br/cgi/deftohtm.exe?sih/cnv/nrsp.def), [SINASC](http://tabnet.datasus.gov.br/cgi/deftohtm.exe?sinasc/cnv/nvsp.def), [SIM](http://tabnet.datasus.gov.br/cgi/deftohtm.exe?sim/cnv/obt10sp.def)) |
| SIH por sexo, idade e raça | Internações por asma (J45-J46) de moradores de Campinas, 2024 | 285 homens e 248 mulheres; 12 faixas de idade, no total e só mulheres; 256 brancas, 20 pretas e 257 pardas | **Igual** ao [TabNet](http://tabnet.datasus.gov.br/cgi/deftohtm.exe?sih/cnv/nrsp.def) em todas as células |
| População municipal | Total de cada município em 2024, 2025 e 2026 | 212.583.750, 213.421.037 e 214.211.951 pessoas | **Igual** à [tabela 6579 do IBGE](https://sidra.ibge.gov.br/tabela/6579) em todos os municípios |
| Tabela municipal, cálculo | 295 municípios de Santa Catarina, 2023 | Contagens, esperado, razão e intervalo da taxa | **Igual** à conta feita no R 4.6.2 com o epitools 0.5.10.1, a partir dos arquivos originais |
| Tabela municipal, internações | Moradores de Santa Catarina em hospitais de SC, PR e RS, 2023 | 581.226 internações e 23.562 óbitos | [TabNet](http://tabnet.datasus.gov.br/cgi/deftohtm.exe?sih/cnv/nrsc.def), com hospitais de todo o país: 582.577 e 23.610. Nenhum município acima do TabNet |
| Tabela municipal, leitos de internação | 295 municípios de Santa Catarina, cada mês de 2023 | Soma dos 12 meses: 189.386 existentes e 135.565 do SUS | **Igual** ao [TabNet](http://tabnet.datasus.gov.br/cgi/deftohtm.exe?cnes/cnv/leiintsc.def) em todos os municípios |
| Tabela municipal, renda | 295 municípios de Santa Catarina, Censo 2022 | Média e mediana | **Igual** à [tabela 10295 do SIDRA](https://sidra.ibge.gov.br/tabela/10295) |
| CSAP, classificação | 28.600 códigos, de A00 a Z99.9, com e sem subcategoria | 19 grupos | **Igual** ao [csapAIH 0.0.5.1](https://github.com/fulvionedel/csapAIH), código a código |
| CSAP, contagem | Moradores de Campinas internados em 2024 | 60.039 internações, 9.200 por CSAP | [sih-br-mcp](https://github.com/SidneyBissoli/sih-br-mcp): 60.039 e 9.190. Veja 9.2 |
| MUNIC | 2021 | Plano de saúde em 5.487 municípios, fundo em 5.548 e conselho em 5.526 | **Igual** às [tabelas 131, 133 e 139 do IBGE](https://ftp.ibge.gov.br/Perfil_Municipios/2021/Tabelas_de_Resultados/xls/) |
| PNAD Contínua | 1º trimestre de 2022 | 166.570 domicílios; pesos somam 72.492,24 mil | **Igual** ao arquivo bruto, cuja população (209.783 mil) é a da [tabela 5917 do SIDRA](https://sidra.ibge.gov.br/tabela/5917) |
| INMET | Acre, 2022 | 7 estações, 61.320 horas; 3.167,4 mm de chuva | **Igual** ao arquivo bruto |
| OpenAQ | 56 estações da CETESB, 01/2022 | 98.651 medições | **Igual** ao arquivo bruto |
| WorldPop | Brasil, 2020 | 10.171.452 células; 217.240.621 pessoas | **Igual** ao arquivo bruto. Veja 9.2 |
| ERA5 | Rio Branco, São Paulo e Brasília, 15/01/2022 | Temperatura média a menos de 0,1 °C; extremos a até 0,4 °C; chuva de 0 a 0,3 mm menor | [Cópia do ERA5 do Copernicus no Google Cloud](https://cloud.google.com/storage/docs/public-datasets/era5) |
| IHME | Exportações reais do GBD 2021 | Lidas; o fator de risco vai para `risk_factor` | Arquivos publicados por terceiros, usados só no teste local e não redistribuídos |

### 9.2 Diferenças conhecidas

- **Campinas, 2 AIH a mais.** São duas internações por insuficiência renal do hospital CNES 2081490, nas competências 08 e 10/2024. Estão completas e sem repetição no arquivo do DATASUS, mas não aparecem no TabNet. O motivo não foi identificado.
- **Campinas, consulta só em SP.** Os arquivos do SIH são por UF do hospital. Só com os de São Paulo são 60.242 internações; as outras 210 foram em outros estados. A consulta do MCP lê uma UF e avisa isso.
- **CSAP, 10 a mais que o sih-br-mcp.** São registros com código de 3 caracteres (`A15`, `A16`, `E10` e `E14`). Todas as subcategorias dessas categorias estão na Portaria, e por isso o BRHealth e o csapAIH os contam. Os outros 17 grupos são iguais.
- **Universo da CSAP.** O BRHealth calcula a proporção sobre todas as AIH lidas. O csapAIH, por padrão, exclui partos, procedimentos obstétricos e longa permanência, o que aumenta a proporção. Ao comparar estudos, confira qual universo foi usado.
- **WorldPop acima da ONU.** A soma é 4,1% maior que os 208,7 milhões estimados pela [ONU para 2020](https://population.un.org/wpp/). O arquivo usado é o **não ajustado** aos totais da ONU. Para taxas, prefira a população do IBGE.

### 9.3 O que continua sem conferência externa

- **CadÚnico:** em 12/2022, a leitura dá 41.293.865 famílias e 93.626.078 pessoas. Não achamos total oficial em formato aberto para comparar.
- **Leitos de UTI:** iguais ao arquivo bruto nos 295 municípios de Santa Catarina em 2023. Não foram comparados com o TabNet.
- **Irineópolis (SC), 2023:** a razão padronizada de CSAP é 7,8. A contagem confere com o arquivo; a causa não foi investigada.
- **CID-9 para CID-10:** a tabela é parcial e não serve para séries que cruzam 1996.
- **INMET e OpenAQ:** não há total oficial publicado. A igualdade com o arquivo bruto mostra que a leitura está certa, não que os sensores estejam.
- **Pacote R no Windows:** não é suportado. No Linux e no macOS, é testado a cada mudança.

## 10. Resultados que precisam ser refeitos

Refaça o que foi calculado com versões anteriores a estas correções e que use: datas de SIM, SINASC, SIH ou SIA; óbitos do SIH; óbito materno; CSAP, custo evitável e ROI; valores do SIA; leitos de UTI; taxas padronizadas; I de Moran; códigos extintos de Goiás e Tocantins; índices S2; amputações e diálises identificadas pela SIGTAP; a classificação TUSS; temperaturas do ERA5; exportações do IHME com fator de risco; e códigos convertidos de CID-9 ou para SNOMED CT. O detalhe de cada mudança está no [CHANGELOG](https://github.com/MarcelDevBr/brhealth/blob/main/CHANGELOG.md).

**Tamanho do efeito em um caso real.** SIH de Santa Catarina, 2023 (583.792 AIH), com a lista de CSAP da versão 0.1.0 e com a lista corrigida:

| Indicador | 0.1.0 | Corrigido |
|---|---|---|
| AIH por CSAP | 85.116 (14,6%) | 85.195 (14,6%) |
| Valor pago | R$ 140,5 milhões | R$ 142,2 milhões |
| Dias de permanência | 462.216 | 470.985 |

O total muda pouco porque os erros se compensam: faltavam 992 AIH (sobretudo tuberculose) e sobravam 913 (O15, O20 e O60). Por grupo, a diferença é grande: o grupo 1 passa de 113 para 1.215 AIH, e o grupo 19, de 2.896 para 1.873.
