---
name: publicar-versao
description: Use quando for preparar ou publicar uma versão do BRHealth, mudar o número da versão, criar uma tag v* ou enviar pacotes ao PyPI ou ao GitHub Releases.
---

# Publicar uma versão

**Criar a tag `v*` publica no PyPI na hora, e a versão não pode ser substituída.** Prepare tudo, mostre o resultado e só crie ou envie a tag depois de um "sim" do mantenedor para aquela versão.

## 1. Preparar, em um branch

- **Número da versão** em todos: `Cargo.toml` (workspace), `crates/brhealth-python/pyproject.toml`, `crates/brhealth-r/DESCRIPTION`, `crates/brhealth-r/src/rust/Cargo.toml` e `CITATION.cff` (com a data). Atualize os dois `Cargo.lock`.
- **CHANGELOG:** passe "Não lançado" para a versão, com a data.
- **Textos** que dizem "na próxima versão" ou "ainda não publicado": `git grep -niE "próxima versão|ainda não (há|está)"`.
- **Tags antigas:** `git tag`. Confirme que o número ainda não existe lá nem no PyPI.

## 2. Testar

- Os comandos da seção 3 do `AGENTS.md`, mais `mkdocs build --strict`.
- **Instalação do zero:** gere o pacote, instale em um ambiente virtual novo e rode o exemplo do README.
- O pull request passou no Linux, no Windows e no macOS.

## 3. Pedir confirmação

Mostre a versão, o resumo das mudanças, o que quebra para quem já usa e o resultado dos testes. Espere.

## 4. Publicar e conferir

Depois do merge na `main`, crie e envie a tag (`docs/CICD_AND_WORKFLOWS.md`, seção 3). Acompanhe `pypi.yml` e `release.yml` e instale do PyPI em um ambiente novo. Se sair com defeito, publique um número novo; não mova a tag.
