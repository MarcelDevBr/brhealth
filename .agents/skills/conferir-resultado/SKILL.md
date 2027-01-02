---
name: conferir-resultado
description: Use quando um número do BRHealth não bater com o TabNet, TabWin, outro programa ou artigo, quando alguém perguntar de onde veio um valor, ou antes de afirmar que um resultado está correto.
---

# Conferir um resultado

Não mude o código até saber de que lado está a diferença. Ela costuma ser de critério, não de leitura.

## Ordem

1. **Mesma pergunta dos dois lados:** ano, local, CID, causa principal ou qualquer posição.
2. **Causas conhecidas** (tabela abaixo), uma por vez, medindo quanto cada uma explica.
3. **Arquivo bruto lido por outro programa** (TabWin, PySUS, `read.dbc`). Igual: a leitura está certa e a diferença é de critério. Diferente: é defeito, e a skill `fonte-de-dados` continua.
4. **Registre** em `docs/DECISOES_METODOLOGICAS.md`: 9.1 se ficou igual, 9.2 se a diferença tem tamanho conhecido. Se a causa não foi achada, escreva isso.

## Causas conhecidas

| Base | Causa | O que fazer |
|---|---|---|
| SIH | Cada linha é uma **AIH**. As de tipo 5 continuam uma internação longa, e o TabNet não as conta como internação | Filtre `aih_type != "5"` para contar; mantenha-as para valor e dias |
| SIH | Os arquivos são pela **UF do hospital** | Para moradores, leia também outras UFs; pesa em cidades de divisa, como Chapecó |
| SIH | O mês é o de **processamento**, não o de internação | Veja qual o TabNet usa naquela tabela |
| Todas | **Residência** ou **ocorrência** | `municipality_residence` ou `municipality_hospital`, no SIH |
| Todas | Arquivo **republicado** ou preliminar | Compare o SHA-256 e a data. O cache vale 30 dias |
| CSAP | **Universo**: o csapAIH exclui partos e longa permanência por padrão | Compare com o mesmo denominador |
| CSAP | Código de 3 letras, como `E10` | O BRHealth conta se todas as subcategorias estão na Portaria |
| Qualquer | Resultado feito com a **0.1.0** | Refaça: veja a seção 10 das Decisões Metodológicas |

## De onde veio um valor

`docs/MANUAL.md`, seção 9.3, tem o código pronto. O caminho: `manifest_json` dá o endereço e o SHA-256; `record_id` dá a linha (`CONTADOR` no SIM e no SINASC, `N_AIH` no SIH); `trace` dá a fórmula e as entradas.

## Como relatar

Os dois números, a diferença, quanto cada causa explica e o que ficou sem explicação. Só escreva "igual" se for igual.
