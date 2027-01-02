# Scripts do BRHealth

Todos funcionam no Linux, no macOS e no Windows (`python` no lugar de `python3`), menos onde indicado.

| Script | O que faz | Internet |
|---|---|---|
| `run_all_tests.py` | Formatação, Clippy, testes em Rust e conferência dos `.md` | Não |
| `check_sources.py [texto]` | O mesmo que `brhealth status`: baixa uma amostra de cada fonte e a compara com a referência | Sim |
| `check_docs.py` | Executa os exemplos em Python da documentação, com o pacote `brhealth` instalado | Sim |
| `check_markdown.py` | Confere links, títulos e fórmulas dos `.md`, no GitHub e no site | Não |
| `formulas_page.py` | Gera `docs/FORMULAS.md` a partir de `formulas.yaml`; `--check` só confere. Precisa de PyYAML | Não |
| `reference_measures.R` | Gera os valores do R com que os testes comparam as medidas | Não |
| `install.sh`, `install.ps1` | Instalam a linha de comando: o primeiro no Linux e no macOS, o segundo no Windows | Sim |

## Testar uma fonte ou um grupo

Com trechos de arquivos reais, sem internet. O texto filtra pelo nome do teste:

```bash
cargo test -p brhealth-core --test sources                # todas
cargo test -p brhealth-core --test sources datasus        # só o DATASUS
cargo test -p brhealth-core --test sources datasus_sih    # só o SIH
```

Esses testes **não** mostram se a fonte está no ar. Para isso:

```bash
brhealth status             # todas
brhealth status datasus     # só o DATASUS
```

| Resultado | Significado |
|---|---|
| `OK` | Baixou, leu e continua como a referência |
| `MUDOU` | Colunas ou linhas diferentes da referência |
| `SUSPEITA` | Todas as datas de uma coluna são 1970-01-01 |
| `VAZIA` | Respondeu sem nenhuma linha |
| `ERRO` | Não baixou ou não leu |
| `CADASTRO` | A fonte exige cadastro, caso do IHME |

`OK` não quer dizer que os valores foram conferidos: veja [Decisões Metodológicas](../docs/DECISOES_METODOLOGICAS.md).

## Limpar o cache

```bash
brhealth clean-cache            # apaga só o que o BRHealth gravou
brhealth clean-cache --cargo    # apaga também a pasta target/
```
