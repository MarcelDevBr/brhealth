# Quando usar outra ferramenta

O BRHealth não é a melhor escolha para tudo. Esta página ajuda a decidir. As informações sobre os outros projetos vêm da documentação de cada um, consultada em 2027-01-01, e podem ter mudado. Encontrou um erro? [Abra uma issue](https://github.com/MarcelDevBr/brhealth/issues).

| Se você precisa de… | Considere | Por quê |
|---|---|---|
| Todas as variáveis originais do DATASUS, já com rótulos ou de muitos arquivos de uma vez | [microdatasus](https://github.com/rfsaldanha/microdatasus), [healthbR](https://github.com/SidneyBissoli/healthbR) ou [PySUS](https://github.com/AlertaDengue/PySUS) | O `fetch` do BRHealth entrega só um conjunto harmonizado. As colunas originais vêm com `read_dbc`, um arquivo por vez e sem rótulos |
| Códigos traduzidos em rótulos, em R | [microdatasus](https://github.com/rfsaldanha/microdatasus) | É o foco do pacote |
| ANS, ANVISA ou VIGITEL | [healthbR](https://github.com/SidneyBissoli/healthbR) | O BRHealth não lê essas bases |
| Só ler um `.dbc`, com o mínimo de dependências | [datasus-rs](https://github.com/StrategicProjects/datasus-rs) ou [read_dbc](https://github.com/GustavoDorow/read_dbc) | O BRHealth também [lê](guias/ler-arquivo-dbc.md), mas estes são leitores dedicados; o segundo funciona dentro do DuckDB |
| Perguntar sobre décadas de internações, ou o país inteiro, num assistente de IA | [sih-br-mcp](https://github.com/SidneyBissoli/sih-br-mcp) | Traz os totais prontos. O MCP do BRHealth consulta uma UF e um ano por vez, e baixa os arquivos na primeira pergunta |
| Classificar CSAP no seu próprio banco, em R | [csapAIH](https://github.com/fulvionedel/csapAIH) | Referência da área; também exclui partos e longa permanência |
| Só tabelas de CID-10, SIGTAP ou TUSS | [br-health-kit](https://github.com/arielff3/br-health-kit) | Tabelas de referência em TypeScript |
| Um total rápido, sem programar | [TabNet](https://datasus.saude.gov.br/informacoes-de-saude-tabnet/) | É a tabulação oficial |
| Trabalhar no Windows com R | Os pacotes em R acima | O pacote R do BRHealth ainda não funciona no Windows |

## Quando o BRHealth faz sentido

- Você quer **saber de onde veio cada número**: endereço, data e SHA-256 de cada arquivo.
- Você junta **saúde, população e ambiente** e quer municípios e datas no mesmo padrão.
- Você precisa do **mesmo resultado em Python, R e linha de comando**.
- Você quer indicadores prontos, com a regra e a referência [documentadas](DECISOES_METODOLOGICAS.md).

A comparação de tempo e memória está em [Desempenho](BENCHMARKS.md).
