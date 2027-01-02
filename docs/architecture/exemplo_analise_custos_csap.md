# Caso de uso: internações evitáveis e seu custo em Campinas/SP (2024)

Este exemplo responde a uma pergunta de gestão municipal: **quantas internações de moradores poderiam ser evitadas pela atenção primária, e quanto o SUS pagou por elas?** Todos os números vêm do SIH e são refeitos com um comando:

```bash
python examples/csap_campinas_sih.py
```

Na primeira vez, o script baixa as AIH de São Paulo de 2024 (cerca de 2,9 milhões de registros). Consulta de 2027-01-01.

## 1. O que foi medido

- **Condições Sensíveis à Atenção Primária (CSAP):** diagnósticos dos 19 grupos da [Portaria SAS/MS 221/2008](http://bvsms.saude.gov.br/bvs/saudelegis/sas/2008/prt0221_17_04_2008.html). A construção da lista está em [Alfradique et al., 2009](https://doi.org/10.1590/s0102-311x2009000600016).
- **Fonte:** arquivos reduzidos da AIH (`RDSP2401` a `RDSP2412`), pelo município de **residência** do paciente.
- **Valor:** soma de `VAL_TOT`, o que o SUS pagou pela AIH. Não é o custo real do hospital.

```math
\text{Custo evitável} = \sum_{i \in \text{CSAP}} \text{Valor total}_i \qquad \text{Taxa} = \frac{N_{\text{CSAP}}}{\text{População}} \times 10.000
```

## 2. Resultados

| Moradores de Campinas, 2024 | Todas as AIH | CSAP | Diabetes (grupo 13) |
|---|---:|---:|---:|
| AIH | 60.340 | 9.264 | 403 |
| Valor pago | R$ 128.753.523,61 | R$ 18.266.536,63 | R$ 596.884,47 |
| Dias de permanência | 344.924 | 66.330 | 2.754 |
| Óbitos | 3.432 | 558 | 19 |
| Amputações de membro inferior | 329 | 61 | 56 |

As CSAP foram **15,4%** das AIH, ou **78,1 por 10 mil habitantes** (população de 1.185.977, [IBGE, estimativa de 2024](https://sidra.ibge.gov.br/tabela/6579)).

| Grupos com mais AIH | AIH | Valor pago |
|---|---:|---:|
| Doenças cerebrovasculares | 1.429 | R$ 3,68 milhões |
| Doenças pulmonares | 1.415 | R$ 2,60 milhões |
| Infecção do trato urinário | 1.192 | R$ 1,01 milhão |
| Insuficiência cardíaca | 1.093 | R$ 3,70 milhões |
| Infecção da pele e tecido subcutâneo | 646 | R$ 0,58 milhão |

### Conferência com o TabNet

O script lê só os hospitais de São Paulo. Somando os demais estados, onde também há moradores de Campinas internados, o total de diabetes é **igual** ao do [TabNet](http://tabnet.datasus.gov.br/cgi/deftohtm.exe?sih/cnv/nrsp.def):

| Diabetes, 2024 | BRHealth, só SP | BRHealth, todas as UFs | TabNet |
|---|---:|---:|---:|
| AIH | 403 | 405 | 405 |
| Valor pago | R$ 596.884,47 | R$ 600.633,04 | R$ 600.633,04 |
| Dias de permanência | 2.754 | 2.773 | 2.773 |
| Óbitos | 19 | 19 | 19 |

Somando todas as causas, o BRHealth tem 60.552 AIH e o TabNet, 60.550. As duas a mais são internações por insuficiência renal presentes no arquivo do DATASUS, mas não no TabNet ([detalhes](../DECISOES_METODOLOGICAS.md#92-diferenças-conhecidas)). O TabNet mostra também 60.450 **internações**, medida que exclui as AIH de longa permanência (`aih_type = "5"`).

## 3. Quanto a atenção primária poderia evitar

O custo evitável é um **teto**: nem toda CSAP deixa de acontecer com boa atenção primária. O retorno depende de uma redução $\alpha$, que é uma hipótese de quem faz a conta:

```math
\text{ROI} = \frac{\alpha \cdot \text{Custo evitável} - \text{Investimento}}{\text{Investimento}}
```

| Redução suposta ($\alpha$) | Valor de AIH evitado por ano |
|---:|---:|
| 5% | R$ 913 mil |
| 13% | R$ 2,37 milhões |
| 25% | R$ 4,57 milhões |

Esse valor é também o investimento anual que se pagaria **só** com AIH evitadas. Acima dele, o ROI desta conta é negativo, embora ela ignore os demais ganhos.

Os 13% têm uma referência: municípios brasileiros com alta cobertura da Saúde da Família tiveram taxas de internação por doenças crônicas sensíveis 13% menores que os de baixa cobertura ([Macinko et al., 2010](https://doi.org/10.1377/hlthaff.2010.0251)). É uma associação entre municípios de 1999 a 2007, e não a previsão do efeito em Campinas. Os outros dois valores só mostram a sensibilidade do resultado.

## 4. Limites

- Só há internações pagas pelo SUS. Planos de saúde e particulares ficam fora.
- Uma pessoa internada duas vezes conta duas vezes. Internações longas podem gerar mais de uma AIH.
- Só o procedimento principal é lido. Amputações dentro de cirurgias múltiplas não aparecem.
- O código SIGTAP de amputação de dedo (`0408060042`) não separa mão de pé.
- Hemodiálise ambulatorial, medicamentos, reabilitação e perda de renda não entram na conta.
- A taxa é bruta. Para comparar municípios, padronize por idade.
