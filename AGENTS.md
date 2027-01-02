# Diretrizes de Engenharia — BRHealth

O **BRHealth** lê dados públicos de saúde (DATASUS, IBGE e outros), harmoniza e calcula indicadores. O núcleo é em Rust, com Apache Arrow, e é usado em Python, R, linha de comando, MCP, C++ e Java. Os resultados vão para artigos científicos: **um número errado é pior que um erro na tela.**

Este arquivo vale para pessoas e para qualquer agente de IA.

## 1. Regras obrigatórias

### Dados
1. **Ausente é nulo.** Nunca preencha com valor padrão ou fictício.
2. **Falha é erro.** Arquivo, coluna ou mês faltando devolve `Err`, nunca tabela vazia nem total parcial.
3. **Fonte oficial antes de memória.** Códigos, listas e fórmulas vêm do texto publicado pelo órgão ou do artigo original, com link. Não escreva de cabeça.
4. **Não remova fontes do catálogo.** Se uma parar, conserte.
5. **Rastreio.** Todo download passa por `context.transport`, que calcula o SHA-256 para o manifesto. Todo cálculo devolve fórmula, entradas, referências e versão em `trace`.

### Arquitetura (Hexagonal DOD)
6. **`domain/` é puro:** sem rede, disco, `tokio` ou dependência das camadas externas. `tests/test_architecture.rs` confere isso e as dependências das outras camadas.
7. **Fonte nova** implementa `HealthDataSourceSPI`, sem mudar o núcleo.
8. **Entre linguagens**, tabelas passam pela **Arrow C Data Interface**, sem cópia intermediária em JSON ou CSV. Resultados pequenos de cálculo podem ser JSON.
9. **Decodificadores nativos:** `.dbc` e `.dbf` são lidos em Rust seguro, sem programa externo nem biblioteca em C.
10. **CPU pesada** dentro de código assíncrono vai para `tokio::task::spawn_blocking`.

### Código
11. **Sem `.unwrap()` nem `.expect()` em `src/`.** Propague `Result<T, PortError>`.
12. **Clippy sem avisos**, com `-D warnings`. O GitHub usa o Rust estável mais novo, que pode acusar o que o seu não acusa.
13. **SOLID e simplicidade:** funções curtas, uma responsabilidade, nada que ninguém use.
14. **Cabeçalho de direitos autorais** em todo arquivo novo de código:
    ```rust
    // Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
    // Licensed under the GNU Affero General Public License v3 (AGPLv3)
    // or a commercial license agreement directly with the author.
    ```
    A licença é AGPLv3, com licença comercial exclusiva do autor. Dependência nova precisa ser compatível com as duas.

### Testes
15. **Meta de 100% de cobertura** em `domain/` e nos decodificadores: testes unitários, de propriedades (`proptest`) e doc-tests nas funções públicas.
16. **Decodificador binário** também é testado com arquivo vazio, truncado e aleatório, e nunca entra em pânico.
17. **Sem rede nos testes.** Use trechos de arquivos reais em `crates/brhealth-core/tests/fixtures/`. Não desligue testes com `#[ignore]`.
18. **Número novo precisa de conferência independente:** R, TabNet, tabela oficial ou exemplo publicado. Comparar o BRHealth com ele mesmo não conta.

### Documentação
19. **Fórmulas em LaTeX** na docstring e, se for indicador, em `formulas.yaml`.
20. **Os `.md` são lidos no GitHub e no site.** Use `> [!NOTE]` para avisos e blocos ```` ```math ```` para equações, nunca cifrão duplo nem `!!!`.
21. **Mudou o comportamento?** Atualize o [CHANGELOG](CHANGELOG.md) e a página correspondente. Regra de cálculo vai em [Decisões Metodológicas](docs/DECISOES_METODOLOGICAS.md).
22. **Só afirme o que foi testado.** O que não foi conferido é declarado como limite.

## 2. Onde fica cada coisa

| Caminho | O que é |
|---|---|
| `crates/brhealth-core/src/domain/` | Cálculos, classificações, esquemas e contratos (`ports/`, `source_spi.rs`) |
| `crates/brhealth-core/src/decoders/` | Leitura de `.dbc`, `.dbf`, CSV, JSON e NetCDF |
| `crates/brhealth-core/src/sources/` | Uma fonte por arquivo, por órgão. `catalog/`: descrição, colunas e dicionários |
| `crates/brhealth-core/src/application/` | O serviço que junta tudo: cache, leitura, transformações e tabela municipal |
| `crates/brhealth-core/src/infrastructure/` | Download, cache e estado |
| `crates/brhealth-core/tests/sources/` | Testes das fontes, um arquivo por órgão |
| `crates/brhealth-core/tests/fixtures/` | `fontes/`: trechos de arquivos dos órgãos. `referencia/`: tabelas oficiais e valores do R |
| `crates/brhealth-python/`, `crates/brhealth-r/` | Pacotes de Python e R. **O R tem o próprio `Cargo.lock`**, em `src/rust/` |
| `crates/brhealth-cli/`, `crates/brhealth-mcp/` | Linha de comando e servidor para IA |
| `crates/brhealth-ffi/`, `bindings/` | Interface C, usada por C++ e Java |
| `docs/PLANEJAMENTO.md` | Andamento, próximos passos e especificações (`docs/planejamento/`). Atualize ao começar e ao terminar um trabalho |
| `docs/` | Site e manual. `docs/historico/` é registro antigo: não siga como instrução |
| `incubadora/` | Código guardado para uso futuro, fora da compilação |

## 3. Antes de concluir

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 scripts/check_markdown.py      # se mexeu em .md
python3 scripts/check_docs.py          # se mexeu em exemplos ou na API de Python
python3 scripts/formulas_page.py --check   # se mexeu em formulas.yaml (precisa de PyYAML)
brhealth status                        # se mexeu em fontes: baixa uma amostra real
```

Os três primeiros e o `check_markdown.py` rodam juntos com `python3 scripts/run_all_tests.py`. Os testes usam arquivos guardados e **não** mostram se uma fonte está no ar.

O repositório é **público**: não inclua dados pessoais, credenciais nem arquivos de terceiros sem licença. Commits seguem *Conventional Commits*, em português.

## 4. Skills e agente

Ficam em `.agents/skills/`. O Claude Code as lê por `.claude/skills`, um atalho para a mesma pasta.

| Tarefa | Use |
|---|---|
| Criar ou mudar indicador, fórmula ou classificação | `calculo-epidemiologico` |
| Criar ou consertar uma fonte ou um leitor de arquivo | `fonte-de-dados` |
| Número diferente do TabNet ou de outro programa; rastrear um valor | `conferir-resultado` |
| Publicar uma versão | `publicar-versao` |
| Revisar o método e as referências de uma mudança | agente `revisor-metodologico` (`.claude/agents/`) |
