# Integridade das fontes e organização do repositório

Situação: concluída em 2027-01-02. Voltar ao [planejamento](../PLANEJAMENTO.md).

## Problema

1. **Mudança silenciosa na origem.** Um órgão pode renomear uma coluna, deixar de preenchê-la ou publicar um arquivo incompleto. A verificação anterior só notava tabela sem linhas ou datas inválidas.
2. **Repositório difícil de percorrer.** O código em Rust tem pouca repetição (1,1% das linhas, medido com jscpd em 2027-01-02), mas há scripts em três versões, testes de fontes em quatro arquivos e arquivos com responsabilidades demais.

## Parte 1: integridade das fontes

`brhealth status` tira um retrato da amostra de cada fonte e o compara com o guardado em `crates/brhealth-cli/src/status/reference.json`.

| Mudança | Resultado |
|---|---|
| Coluna sumiu ou mudou de tipo | `MUDOU` |
| Coluna que tinha valores ficou vazia ou com um único valor | `MUDOU` |
| Preenchimento caiu mais de 10 pontos percentuais | `MUDOU` |
| Média de uma coluna numérica mudou mais de 10% | `MUDOU` |
| Linhas caíram mais de 5% | `MUDOU` |
| `.dbc` ou `.dbf` com mais registros do que linhas entregues, quando antes eram iguais | `MUDOU` |
| Coluna sumiu do `.dbc` ou `.dbf` original | `MUDOU` |
| Coluna nova ou diferença menor | `OK`, com a diferença listada |

Os limites são escolhas do projeto, para tolerar as pequenas republicações dos órgãos. Não vêm de uma norma.

**Não detecta:** valor errado que mantém média e preenchimento, nem problema fora da amostra (um estado e um período por fonte).

## Parte 2: organização

- **Scripts:** uma versão de cada, em Python, que roda no Linux, no macOS e no Windows. Saem os que repetem comandos prontos: `clean_cache` (`brhealth clean-cache`) e `test_sources` (`cargo test --test sources`). A instalação continua com `.sh` e `.ps1`, porque roda antes de haver Python.
- **Testes:** por órgão, com um só simulador de rede e os trechos de arquivos reais em uma só pasta.
- **Núcleo:** `application.rs` e o catálogo divididos por assunto. O catálogo passa do domínio para `sources/`, porque depende de todas as fontes. Sai `SourceHealthChecker`, que ninguém usava.
- **Camadas:** um teste impede que uma fonte dependa da aplicação ou que o domínio dependa das camadas externas.

## Fora do escopo

- Mudar resultados de cálculo.
- Tirar fontes do catálogo.
- Padrões de projeto sem um problema que os justifique.

## Como saber que deu certo

- Duas rodadas seguidas de `brhealth status`, sem mudança na origem, não acusam nada.
- Cada tipo de quebra da tabela tem um teste.
- Todos os testes existentes continuam passando depois de cada etapa.

## O que já apareceu

- **SISAGUA:** com `row_limit`, os coliformes e a *E. coli* vinham vazios, porque os parâmetros de uma amostra ficam espalhados pelo arquivo. Em 2022, 939 das 1.000 primeiras amostras tinham esse resultado. Corrigido. Consultas sem limite estavam certas.
- **INMET, Acre, janeiro de 2022:** só 14% das horas têm medição. É da origem: seis das sete estações não registraram temperatura.
- **Colunas sempre vazias:** as demais existem no esquema, mas a origem não as publica ou o BRHealth ainda não as interpreta. O motivo está na documentação de cada fonte, no código.
