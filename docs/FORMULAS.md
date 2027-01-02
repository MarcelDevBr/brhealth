<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.

Página gerada por scripts/formulas_page.py. Edite o formulas.yaml, não este arquivo.
-->

# Fórmulas e referências

Cada cálculo do BRHealth, com a equação, o que ela supõe, quando não usar, a referência original e com o que foi conferido. O programa devolve o mesmo conteúdo: `brhealth.formula("rate")` em Python e `formula_info("rate")` em R.

Como usar cada função: [Manual do Usuário](MANUAL.md#6-calcular-indicadores). Como a conferência é feita: [Decisões Metodológicas](DECISOES_METODOLOGICAS.md#56-medidas-com-intervalo-de-confiança).

## Proporção com intervalo de Wilson

```math
\hat p = \frac{x}{n}, \quad IC = \frac{\hat p + \frac{z^2}{2n} \pm z\sqrt{\frac{\hat p(1-\hat p)}{n} + \frac{z^2}{4n^2}}}{1 + \frac{z^2}{n}}
```

- **Função:** `proportion_ci`. **Código da fórmula:** `proportion_wilson`.
- **Termos:** `x`: pessoas com a condição; `n`: total de pessoas; `z`: quantil da normal para a confiança escolhida.
- **Supõe:** Amostra aleatória simples; Respostas independentes.
- **Quando não usar:** Amostra complexa, com peso, estrato e conglomerado, como PNS e PeNSE.
- **Conferido com:** R 4.6.2, prop.test(correct = FALSE).
- **Referências:**
    - Wilson EB. J Am Stat Assoc 1927;22:209-212. <https://doi.org/10.1080/01621459.1927.10502953>

## Proporção com intervalo exato de Clopper e Pearson

```math
\hat p = \frac{x}{n}, \quad IC = \left[B_{\alpha/2}(x, n-x+1),\; B_{1-\alpha/2}(x+1, n-x)\right]
```

- **Função:** `proportion_ci(method="exact")`. **Código da fórmula:** `proportion_exact`.
- **Termos:** `x`: pessoas com a condição; `n`: total de pessoas; `B`: quantil da distribuição Beta.
- **Supõe:** Amostra aleatória simples; Respostas independentes.
- **Quando não usar:** Amostra complexa. O intervalo é conservador, mais largo que o de Wilson.
- **Conferido com:** R 4.6.2, binom.test.
- **Referências:**
    - Clopper CJ, Pearson ES. Biometrika 1934;26:404-413. <https://doi.org/10.1093/biomet/26.4.404>

## Taxa com intervalo exato de Poisson

```math
\text{Taxa} = \frac{x}{T} k, \quad IC = \left[G_{\alpha/2}(x),\; G_{1-\alpha/2}(x+1)\right] \frac{k}{T}
```

- **Função:** `rate_ci`. **Código da fórmula:** `rate`.
- **Termos:** `x`: eventos; `T`: população ou pessoas-tempo; `k`: base da taxa (como 100.000); `G`: quantil da distribuição Gama.
- **Supõe:** Eventos independentes; Risco constante no período.
- **Quando não usar:** Doença transmissível em surto ou vários eventos da mesma pessoa. O intervalo sai estreito demais.
- **Conferido com:** R 4.6.2, poisson.test.
- **Referências:**
    - Garwood F. Biometrika 1936;28:437-442. <https://doi.org/10.1093/biomet/28.3-4.437>

## Razão de taxas

```math
RT = \frac{x_1/T_1}{x_0/T_0}, \quad x_1 \mid x_1+x_0 \sim \text{Binomial}\left(\frac{RT \cdot T_1}{RT \cdot T_1+T_0}\right)
```

- **Função:** `rate_ratio`. **Código da fórmula:** `rate_ratio`.
- **Termos:** `x_1`: eventos no grupo de interesse; `T_1`: população do grupo de interesse; `x_0`: eventos na referência; `T_0`: população da referência.
- **Supõe:** Eventos independentes; Grupos sem pessoas em comum.
- **Quando não usar:** Grupos com idades diferentes. Padronize antes por idade.
- **Conferido com:** R 4.6.2, poisson.test (intervalo) e pbinom (valor de p).
- **Referências:**
    - Przyborowski J, Wilenski H. Biometrika 1940;31:313-323. <https://doi.org/10.1093/biomet/31.3-4.313>

## Medidas de associação da tabela 2×2

```math
RR = \frac{a/n_1}{c/n_0}, \quad OR = \frac{ad}{bc}, \quad DR = \frac{a}{n_1} - \frac{c}{n_0}, \quad FA_e = 1 - \frac{1}{RR}, \quad FA_p = 1 - \frac{c/n_0}{(a+c)/n}
```

- **Função:** `two_by_two`. **Código da fórmula:** `two_by_two`.
- **Termos:** `a`: expostos com o desfecho; `b`: expostos sem o desfecho; `c`: não expostos com o desfecho; `d`: não expostos sem o desfecho; `n_1`: a + b; `n_0`: c + d; `n`: total.
- **Supõe:** Pessoas independentes; Sem confundimento (são medidas brutas); Contagens suficientes: os intervalos de RR e OR são aproximados.
- **Quando não usar:** Dados pareados ou confundimento importante. Em caso-controle, só a odds ratio é válida.
- **Conferido com:** R 4.6.2, epitools 0.5-10.1 (RR e OR), exemplo publicado de Newcombe e método delta numérico (fração populacional).
- **Referências:**
    - RR: Katz D et al. Biometrics 1978;34:469. <https://doi.org/10.2307/2530610>
    - OR: Woolf B. Ann Hum Genet 1955;19:251-253. <https://doi.org/10.1111/j.1469-1809.1955.tb01348.x>
    - Diferença: Newcombe RG. Stat Med 1998;17:873-890. <https://doi.org/10.1002/(SICI)1097-0258(19980430)17:8%3C873::AID-SIM779%3E3.0.CO;2-I>
    - Frações atribuíveis: Walter SD. Int J Epidemiol 1978;7:175-182. <https://doi.org/10.1093/ije/7.2.175>

## Taxa padronizada por idade (método direto)

```math
\text{TP} = k \sum_i \frac{s_i}{\sum_j s_j} \cdot \frac{x_i}{n_i}
```

- **Função:** `standardized_rate`. **Código da fórmula:** `standardized_rate`.
- **Termos:** `x_i`: eventos na faixa i; `n_i`: população da faixa i; `s_i`: população padrão da faixa i; `k`: base da taxa.
- **Supõe:** Eventos independentes; Mesmas faixas de idade nas três listas.
- **Quando não usar:** A relação entre os lugares muda com a idade. Mostre também as taxas por faixa.
- **Conferido com:** R 4.6.2, epitools 0.5-10.1, ageadjust.direct.
- **Referências:**
    - Intervalo: Fay MP, Feuer EJ. Stat Med 1997;16:791-801. <https://doi.org/10.1002/(SICI)1097-0258(19970415)16:7%3C791::AID-SIM500%3E3.0.CO;2-%23>
    - População padrão da OMS: GPE Discussion Paper 31, reproduzida em <https://seer.cancer.gov/stdpopulations/world.who.html>

## Razão de mortalidade padronizada (método indireto)

```math
RMP = \frac{O}{E}, \quad IC_{95\%}: \text{aproximação de Byar}
```

- **Função:** `smr`. **Código da fórmula:** `smr`.
- **Termos:** `O`: óbitos observados; `E`: óbitos esperados pelas taxas da população de referência.
- **Supõe:** Óbitos independentes; Esperado conhecido sem erro.
- **Quando não usar:** Comparar duas RMP entre si. Cada uma usa a estrutura etária do próprio lugar.
- **Conferido com:** R 4.6.2, fórmula de Byar e comparação com poisson.test.
- **Referências:**
    - Breslow NE, Day NE. Statistical Methods in Cancer Research, vol. II. IARC Scientific Publications 82. Lyon: IARC; 1987.

## Excesso de mortalidade e P-score

```math
\Delta = O - \bar B, \quad P = 100 \cdot \frac{O - \bar B}{\bar B}
```

- **Função:** `excess_mortality`. **Código da fórmula:** `excess_mortality`.
- **Termos:** `O`: óbitos observados; `B`: óbitos nos períodos de comparação.
- **Supõe:** Os períodos de comparação representam o esperado; Mesma cobertura de registro nos anos.
- **Quando não usar:** Há tendência ou crescimento da população. A média simples não corrige isso; modele o esperado.
- **Conferido com:** R 4.6.2, mean e sd.
- **Referências:**
    - Karlinsky A, Kobak D. eLife 2021;10:e69336. <https://doi.org/10.7554/eLife.69336>

## Autocorrelação espacial (I de Moran)

```math
I = \frac{N}{W} \cdot \frac{\sum_i \sum_j w_{ij}(x_i-\bar x)(x_j-\bar x)}{\sum_i (x_i-\bar x)^2}
```

- **Função:** `morans_i`. **Código da fórmula:** `morans_i`.
- **Termos:** `x_i`: valor na área i; `w_ij`: 1 se as áreas são vizinhas e 0 se não são; `N`: número de áreas; `W`: soma dos pesos.
- **Supõe:** Variância sob aleatorização; Valor de p pela normal, com muitas áreas.
- **Quando não usar:** Poucas áreas (confirme por permutação) ou taxas de populações muito desiguais (suavize antes).
- **Conferido com:** esda (PySAL).
- **Referências:**
    - Moran PAP. Biometrika 1950;37:17-23. <https://doi.org/10.1093/biomet/37.1-2.17>
    - Cliff AD, Ord JK. Spatial Processes. London: Pion; 1981.

## Taxas suavizadas (Bayes empírico global)

```math
\hat\theta_i = m + C_i (r_i - m), \quad C_i = \frac{s^2 - m/\bar n}{s^2 - m/\bar n + m/n_i}
```

- **Função:** `empirical_bayes_rates`. **Código da fórmula:** `empirical_bayes`.
- **Termos:** `r_i`: taxa bruta da área i; `m`: taxa global; `s^2`: variância ponderada das taxas; `n_i`: população da área i.
- **Supõe:** As áreas têm riscos parecidos com a média global.
- **Quando não usar:** O interesse é o valor observado de uma área. A taxa suavizada é uma estimativa, não o dado registrado.
- **Conferido com:** esda (PySAL).
- **Referências:**
    - Marshall RJ. Appl Stat 1991;40:283-294. <https://doi.org/10.2307/2347593>

## Anos potenciais de vida perdidos

```math
\text{APVP} = \sum_i d_i (L - a_i), \quad a_i < L
```

- **Função:** `compute_apvp`, só em Python e no terminal. **Código da fórmula:** `apvp`.
- **Termos:** `a_i`: idade no óbito; `d_i`: óbitos nessa idade; `L`: idade limite.
- **Supõe:** A idade limite é uma convenção e deve ser informada.
- **Quando não usar:** Comparar lugares com estruturas etárias diferentes sem padronizar.
- **Conferido com:** Cálculo manual nos testes.
- **Referências:**
    - Romeder JM, McWhinnie JR. Int J Epidemiol 1977;6:143-151. <https://doi.org/10.1093/ije/6.2.143>

## Taxa de internações evitáveis (CSAP)

```math
\text{Taxa} = \frac{\text{internações por CSAP}}{\text{população}} \times 10.000
```

- **Função:** `Engine().evaluate_csap`, só em Python. **Código da fórmula:** `csap_rate`.
- **Termos:** `CSAP`: diagnóstico principal nos 19 grupos da Portaria 221/2008.
- **Supõe:** Cada linha do SIH é uma AIH e não uma pessoa.
- **Quando não usar:** Há muita internação fora do SUS, que o SIH não registra.
- **Conferido com:** csapAIH 0.0.5.1, em 28.600 códigos.
- **Referências:**
    - Portaria SAS/MS 221, de 17 de abril de 2008. <http://bvsms.saude.gov.br/bvs/saudelegis/sas/2008/prt0221_17_04_2008.html>

## Razão padronizada por sexo e idade (método indireto)

```math
RP_m = \frac{O_m}{E_m}, \quad E_m = \sum_{s,i} n_{m,s,i} \cdot \frac{\sum_k o_{k,s,i}}{\sum_k n_{k,s,i}}
```

- **Função:** `municipal_table`. **Código da fórmula:** `indirect_standardization`.
- **Termos:** `O_m`: internações por CSAP de moradores do município m; `E_m`: internações esperadas pelas taxas da UF; `n`: população; `o`: internações por CSAP; `s`: sexo; `i`: faixa de idade (18 faixas); `k`: municípios da UF.
- **Supõe:** Internações independentes. Reinternações tornam o intervalo estreito demais; A UF é uma referência adequada; População estimada sem erro.
- **Quando não usar:** Comparar dois municípios entre si ou fazer ranking. Cada razão compara o município com a UF, pela estrutura etária dele. Em município pequeno, o intervalo é largo.
- **Conferido com:** R, função ageadjust.indirect do pacote epitools.
- **Referências:**
    - Breslow NE, Day NE. Statistical Methods in Cancer Research, vol. II. IARC Scientific Publications 82. Lyon: IARC; 1987.

## Leitos de internação do SUS por mil habitantes

```math
L_m = \frac{\frac{1}{12} \sum_{t=1}^{12} l_{m,t}}{\text{população}_m} \times 1.000
```

- **Função:** `municipal_table`. **Código da fórmula:** `sus_beds_rate`.
- **Termos:** `l`: leitos de internação do SUS no município m; `t`: mês do CNES.
- **Supõe:** O cadastro do CNES está atualizado; População estimada sem erro.
- **Quando não usar:** Tratar o valor como acesso da população local. O leito é contado no município do hospital, que também atende moradores de outros lugares. Não há padrão oficial de quantidade ideal.
- **Conferido com:** TabNet (CNES), nos 295 municípios de Santa Catarina em 2023.
- **Referências:**
    - RIPSA. Indicadores básicos para a saúde no Brasil, 2. ed. Brasília: OPAS; 2008. Ficha E.3. <http://tabnet.datasus.gov.br/tabdata/LivroIDB/2edrev/e03.pdf>
    - DATASUS. CNES, Recursos Físicos, Notas Técnicas. <http://tabnet.datasus.gov.br/cgi/cnes/NT_RecursosF%C3%ADsicos.htm>

## Retorno do investimento em atenção primária

```math
\text{ROI} = \frac{\alpha C - I}{I}
```

- **Função:** `compute_roi`, só em Python e no terminal. **Código da fórmula:** `roi`.
- **Termos:** `C`: custo evitável; `I`: investimento; `alpha`: fração do custo que se supõe evitar.
- **Supõe:** O valor de alpha é uma suposição de quem analisa.
- **Quando não usar:** Não há estudo que sustente alpha. Mostre mais de um cenário.
- **Conferido com:** Cálculo manual nos testes.
- **Referências:**
    - Definição contábil de retorno sobre o investimento. Não há referência oficial para alpha.
