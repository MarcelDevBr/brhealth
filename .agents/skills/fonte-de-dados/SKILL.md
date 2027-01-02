---
name: fonte-de-dados
description: Use quando uma fonte do BRHealth falhar, vier vazia ou com colunas erradas, quando o endereço ou o layout do DATASUS, IBGE ou outro órgão mudar, ao acrescentar uma base nova ou ao mexer nos leitores de .dbc e .dbf.
---

# Fonte de dados

O arquivo real manda. Baixe e abra antes de mudar o código: nem o dicionário nem a memória garantem o layout de cada ano.

## Fonte que parou

1. **Veja o erro real:** `brhealth status` ou `python3 scripts/check_sources.py`. `cargo test --test sources` usa arquivos guardados e não serve para isso.
2. **Descubra a camada:**

| Sintoma | Provável causa |
|---|---|
| 404, redirecionamento ou pasta vazia | O endereço mudou. Liste a pasta ou a página oficial |
| Falha às vezes | Servidor do órgão instável. Tente mais tarde antes de mexer |
| Erro de coluna | O layout mudou naquele ano. Compare um ano antigo e um recente |
| CRC-32 ou fim inesperado | Download incompleto. Apague o cache e repita |
| `MUDOU` | A origem mudou ou o leitor quebrou. Abra o arquivo original antes de aceitar com `--save-reference` |
| `SUSPEITA` ou coluna toda nula | Nome ou formato do campo mudou |
| Acentos trocados | Codificação: o DATASUS usa CP850 em parte dos arquivos |

3. **Conserte sem perder os anos antigos.** Se o layout varia, aceite os dois.
4. **Não troque a fonte oficial** por cópia de terceiros, não devolva tabela vazia e não tire a fonte do catálogo.

## Fonte nova

Siga `docs/EXTENDING_BRHEALTH.md`, que tem o contrato, um exemplo compilado e a lista do que o pull request precisa ter. Copie o padrão de uma fonte parecida em `crates/brhealth-core/src/sources/`.

## Antes de concluir

- Teste no arquivo do órgão, em `tests/sources/`. Trecho pequeno do arquivo **real** em `tests/fixtures/fontes/`, com linhas e soma de uma coluna conferidas por **outro programa**.
- Teste de campo vazio (`null`) e de coluna ausente (erro).
- `brhealth status` mostra `OK`. Isso só diz que leu: confira também um total com o publicado (skill `conferir-resultado`).
- Fonte nova: amostra em `crates/brhealth-cli/src/status/samples.rs` e retrato gravado com `brhealth status <id> --save-reference crates/brhealth-cli/src/status/reference.json`. Coluna vazia no retrato precisa de motivo escrito na fonte.
- `docs/CATALOGO_BASES.md` e `CHANGELOG.md` atualizados.

## Leitores de .dbc e .dbf

Ficam em `decoders/blast`, `decoders/dbc.rs` e `decoders/dbf`. O `.dbc` é um DBF comprimido com PKWARE DCL (janela de até 4.096 bytes), e o CRC-32 é conferido. Entrada vazia, truncada ou aleatória devolve `Err`, sem pânico nem laço infinito. Confira a mudança com `tests/sources/`.
