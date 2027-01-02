# Planejamento e andamento

Um só lugar para o que está sendo feito, o que vem depois e por quê. Atualizado em 2027-01-02. Não há datas prometidas.

| Procura | Está em |
|---|---|
| O que já foi entregue | [CHANGELOG](https://github.com/MarcelDevBr/brhealth/blob/main/CHANGELOG.md) |
| Regras de cálculo e conferências | [Decisões Metodológicas](DECISOES_METODOLOGICAS.md) |
| O detalhe de um trabalho grande | A especificação dele, na seção 2 |

## 1. Em andamento

### Leitos e renda na tabela municipal

- [x] Leitos de internação e de UTI, do CNES
- [x] Renda domiciliar per capita, do Censo 2022
- [x] Conferência com o TabNet e com os arquivos originais

## 2. Especificações

Todo trabalho grande tem um arquivo em `docs/planejamento/`, escrito antes do código.

| Especificação | Situação |
|---|---|
| [Integridade das fontes e organização do repositório](planejamento/2027-01-02-integridade-e-organizacao.md) | Concluída |

**Como criar uma:** arquivo `AAAA-MM-DD-assunto.md` com o problema, o que será feito, o que fica de fora e como saber que deu certo. Depois, uma linha nesta tabela. Quando terminar, a situação muda para "Concluída" e o arquivo permanece, como registro da decisão.

## 3. Próximos passos

Em ordem de prioridade.

1. **Publicar a versão 0.2.0.** O PyPI ainda distribui a 0.1.0, que tem erros de datas, óbitos e CSAP já corrigidos aqui.
2. **Clima na tabela municipal.** Leitos e renda já entraram.
3. **MCP:** taxas por habitante e mais bases na consulta.
4. **Variáveis originais no `fetch`.** Hoje ele só traz as harmonizadas; as originais exigem baixar o arquivo e usar `read_dbc`.
5. **Pacote R no Windows.**

## 4. Conferências em aberto

Os usuários encontram estes limites no [Manual, seção 9.5](MANUAL.md#95-limites-que-você-precisa-conhecer).

- CID-9 para CID-10: a tabela é parcial. Não use em séries que cruzam 1996.
- Leitos de UTI: falta comparar com o TabNet.
- CadÚnico: falta um total oficial aberto para comparar.
- Campinas, 2024: duas internações estão no arquivo do DATASUS e não aparecem no TabNet.
- Irineópolis (SC), 2023: a razão padronizada de CSAP é 7,8. A contagem confere com o arquivo; a causa não foi investigada.

## 5. Ideias, sem compromisso

- Consultas em SQL sobre o cache local.
- Novas bases: ANS, ANVISA, VIGITEL e PNS.
- MCP hospedado e uso direto no navegador.

Sugestões são bem-vindas nas [issues](https://github.com/MarcelDevBr/brhealth/issues).
