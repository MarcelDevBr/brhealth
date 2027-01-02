# O que vem a seguir

Lista curta do que falta, em 2027-01-01. O que já foi feito está no [CHANGELOG](https://github.com/MarcelDevBr/brhealth/blob/main/CHANGELOG.md), e as conferências, nas [Decisões Metodológicas](DECISOES_METODOLOGICAS.md#9-conferências-e-limites). Não há datas prometidas.

## Próximos passos

- **Publicar a versão 0.2.0.** O PyPI ainda distribui a 0.1.0, que tem erros de datas, óbitos e CSAP já corrigidos aqui.
- **Variáveis originais no `fetch`.** Hoje ele só traz as harmonizadas; as originais exigem baixar o arquivo e usar `read_dbc`.
- **Pacote R no Windows.**
- **Tabela por município e ano**, juntando internações, população e cobertura da atenção primária.
- **MCP:** taxas por habitante e mais bases na consulta.

## Conferências em aberto

- CID-9 para CID-10: a tabela é parcial. Não use em séries que cruzam 1996.
- CadÚnico: falta um total oficial aberto para comparar.
- Campinas, 2024: duas internações estão no arquivo do DATASUS e não aparecem no TabNet.

## Ideias, sem compromisso

- Consultas em SQL sobre o cache local.
- Novas bases: ANS, ANVISA, VIGITEL e PNS.
- MCP hospedado e uso direto no navegador.

Sugestões são bem-vindas nas [issues](https://github.com/MarcelDevBr/brhealth/issues).
