<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Desempenho

Medições de 1º de janeiro de 2027. O método e os comandos para repetir estão em [`benchmarks/README.md`](https://github.com/MarcelDevBr/brhealth/blob/main/benchmarks/README.md).

## 1. Comparação com outras ferramentas

**O que foi medido:** o tempo entre pedir um dado do DATASUS e ter a tabela na memória, sem cache. São cinco rodadas, com processo novo em cada uma e as ferramentas se revezando.

### Mortalidade (SIM), Acre, 2022

| Ferramenta | Mediana (s) | Mín.–máx. (s) | Memória (MiB) | Linhas | Colunas |
|---|---:|---:|---:|---:|---:|
| BRHealth (Python) | 0.48 | 0.46–0.54 | 100 | 4159 | 11 |
| BRHealth (R) | 0.48 | 0.46–0.50 | 82 | 4159 | 11 |
| PySUS, do DATASUS | 10.80 | 10.70–12.97 | 317 | 4159 | 87 |
| PySUS, do espelho | 12.12 | 11.92–13.35 | 321 | 4159 | 87 |
| healthbR | 0.85 | 0.83–0.88 | 100 | 4159 | 90 |
| microdatasus | 2.01 | 1.96–2.06 | 154 | 4159 | 100 |

### Internações (SIH), Rio de Janeiro, janeiro de 2024

| Ferramenta | Mediana (s) | Mín.–máx. (s) | Memória (MiB) | Linhas | Colunas |
|---|---:|---:|---:|---:|---:|
| BRHealth (Python) | 1.82 | 1.76–2.18 | 197 | 73046 | 13 |
| BRHealth (R) | 1.77 | 1.75–1.85 | 180 | 73046 | 15 |
| PySUS, do DATASUS | 13.98 | 13.71–16.12 | 720 | 73046 | 113 |
| PySUS, do espelho | 15.24 | 14.89–16.23 | 709 | 73046 | 113 |
| healthbR | 3.73 | 3.71–3.80 | 259 | 73046 | 116 |
| microdatasus | 7.37 | 7.21–7.46 | 425 | 73046 | 121 |

Todas as ferramentas devolveram o mesmo número de linhas.

### Como ler estes números

- **O BRHealth entrega menos colunas.** Ele lê e devolve só as 11 a 15 colunas harmonizadas; as outras devolvem de 87 a 121. Parte da vantagem de tempo e de memória vem disso. Se você precisa de uma variável fora desse conjunto, use outra ferramenta.
- **O trabalho feito não é igual.** O BRHealth confere o CRC-32, padroniza códigos e registra a procedência. O microdatasus traduz os códigos em rótulos. O PySUS consulta um catálogo antes de baixar e converte o arquivo para Parquet.
- **A rede pesa.** Os tempos incluem o servidor do DATASUS num único dia e numa única conexão.
- **São duas bases e uma máquina.** Não generalize para arquivos muito maiores nem para outras bases.
- **Sem cache, só a primeira consulta é comparada.** Nas seguintes, todas podem usar cópias locais, e isso não foi medido.

### Ambiente

| Item | Versão |
|---|---|
| Processador | AMD Ryzen 9 7900X3D, 12 núcleos |
| Memória | 16 GB |
| Sistema | Linux 7.3.11, x86-64 |
| Python e R | 3.14 e 4.6 |
| BRHealth | código posterior à versão 0.1.0, compilado com `--release` |
| PySUS | 2.12.4 |
| healthbR | 0.4.0 |
| microdatasus | 3.0.0 |

No PySUS, "do DATASUS" é `source='origin'` e "do espelho" é `source='catalog'`. Nos dois casos, a consulta pede `origin='FTP'` e, no SIH, `group='RD'`; sem isso ele junta outros arquivos. Os autores das ferramentas podem corrigir o uso delas em [`run_race.py`](https://github.com/MarcelDevBr/brhealth/blob/main/benchmarks/run_race.py).

## 2. Medições internas

Medem só o processamento, com o arquivo já na memória. Cada valor é a estimativa do Criterion 0.8, com intervalo de confiança de 95%.

### Leitura do SIM do Acre de 2022 (4.159 óbitos, 323 KiB)

| Etapa | Tempo | IC 95% |
|---|---:|---:|
| Descompactar o `.dbc`, com CRC-32 | 5,96 ms | 5,79–6,16 |
| Ler o `.dbf` para Arrow, todas as colunas | 3,45 ms | 3,42–3,49 |
| As duas etapas | 8,44 ms | 8,31–8,56 |

### Cálculos e validações

| Operação | Tempo | Por item |
|---|---:|---:|
| Dígito verificador do IBGE, 10 mil códigos | 116 µs | 12 ns |
| CNS, 10 mil números | 87 µs | 9 ns |
| TUSS, 10 mil códigos | 170 µs | 17 ns |
| Classificação CSAP e taxas dos 19 grupos, 10 mil diagnósticos | 1,42 ms | 142 ns |
| IC 95% de Byar, 10 mil taxas | 70 µs | 7 ns |
| Índice H3 de uma coordenada | — | 258 ns |
| Paciente e diagnóstico em FHIR | — | 3,4 µs |

A classificação CSAP ficou cerca de três vezes mais lenta do que na versão 0.1.0, que levava 0,44 ms. A lista antiga estava errada; a atual segue a Portaria SAS/MS 221/2008 código a código.
