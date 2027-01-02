<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Testes automáticos e publicação de versões

O projeto usa cinco workflows do GitHub Actions, na pasta `.github/workflows/`:

| Arquivo | Quando roda | O que faz |
|---|---|---|
| `ci.yml` | Push e pull request na `main`; tags `v*` | Confere formatação, testes, pacotes e segurança |
| `docs.yml` | Push na `main` que altere `docs/` ou `mkdocs.yml`; manual | Publica o site da documentação |
| `pypi.yml` | Tags `v*`; manual | Gera os pacotes Python e publica no PyPI |
| `release.yml` | Tags `v*`; manual | Gera os executáveis da linha de comando |
| `brhealth-data-mirror.yml` | Dia 5 de cada mês; manual | Gera um Parquet de exemplo com hash e índice |

O Dependabot (`.github/dependabot.yml`) propõe atualizações semanais de dependências. As do Arrow e do Parquet vêm juntas, porque precisam da mesma versão.

## 1. Testes (`ci.yml`)

| Verificação | O que garante |
|---|---|
| Formatting & Strict Clippy Gate | Código formatado e sem avisos do Clippy |
| Test Suite & Doc-Tests | Testes do Rust e exemplos da documentação do código |
| Python Package & Symbol Sanity Check | O pacote Python compila, instala e exporta as funções |
| R Package Build & Tests | O pacote R compila, instala e passa nos testes |
| Supply Chain Security Audit | Nenhuma dependência com falha conhecida na base RustSec |
| Benchmarks Compilation Check | As medições de desempenho ainda compilam |

Em pull requests e tags, os testes em Rust rodam no Linux, no macOS e no Windows; em push na `main`, só no Linux. O pacote R é testado no Linux e no macOS; o Python, só no Linux.

Mudanças que só tocam `docs/`, arquivos `.md` da raiz ou notebooks não disparam esse workflow. Um push novo cancela a execução anterior do mesmo branch.

> [!NOTE]
> **Os testes não acessam a internet**
>
> Eles usam trechos de arquivos reais guardados no repositório, para não falhar quando o DATASUS está fora do ar. Por isso, **não mostram se um endereço mudou**. Para isso, há o teste semanal da seção 5; no seu computador, rode `python3 scripts/check_sources.py`.

O Clippy do GitHub usa sempre a versão estável mais nova do Rust e pode apontar avisos que a sua versão local não tem. Rode `rustup update` antes de enviar.

## 2. Como rodar tudo no seu computador

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo bench --workspace --no-run

python3 scripts/check_sources.py   # baixa uma amostra de cada base
python3 scripts/check_docs.py      # roda os exemplos em Python da documentação
python3 scripts/check_markdown.py  # confere links, títulos e fórmulas dos arquivos .md
mkdocs build --strict              # confere o site e os links internos
```

## 3. Como publicar uma versão

1. Atualize o número da versão nos arquivos `Cargo.toml` e passe as mudanças de "Não lançado" para a nova versão no `CHANGELOG.md`.
2. Rode os comandos da seção 2.
3. Depois do merge na `main`, crie e envie a tag:

    ```bash
    git tag v0.2.0
    git push origin v0.2.0
    ```

A tag dispara `pypi.yml` e `release.yml`. **Versão publicada no PyPI não pode ser substituída**: um erro exige um número novo.

| Destino | Plataformas |
|---|---|
| PyPI e GitHub Releases, pacotes Python | Linux x86-64 e ARM64, macOS Intel e Apple Silicon, Windows x86-64, mais o código-fonte |
| GitHub Releases, linha de comando | As mesmas, mais Linux x86-64 estático (musl) |

A publicação no PyPI usa *Trusted Publishing*: não há senha guardada no repositório. Cada executável acompanha o SHA-256 em `SHA256SUMS.txt`, que confirma se o download está íntegro. Os arquivos não são assinados.

O pacote R não é publicado por workflow. Ele é instalado direto do repositório, como mostra a [Instalação](INSTALLATION.md).

## 4. Espelho de dados (`brhealth-data-mirror.yml`)

Baixa uma base, grava em Parquet e gera `manifest.sha256` e `index.json`. O resultado fica 90 dias como artefato da execução.

Sem parâmetros, usa o SIM do Acre de dois anos atrás, o mais recente que costuma ter dado final. Na execução manual, escolha fonte, UF, ano e mês. O envio ao Cloudflare R2 ou ao Hugging Face só ocorre se as credenciais estiverem cadastradas no repositório.

## 5. Status das fontes (`fontes.yml`)

Toda segunda-feira, baixa e lê uma amostra de cada base. Se alguma falhar, tenta de novo depois de 10 minutos. Se a falha continuar, a execução fica vermelha e o resumo mostra qual fonte mudou. Também pode ser iniciado à mão. O IHME não é testado, porque exige cadastro.

Cada amostra é comparada com um retrato guardado em `crates/brhealth-cli/src/status/reference.json`: colunas, preenchimento, variedade de valores, médias e número de linhas. `MUDOU` quer dizer que algo sumiu, esvaziou ou caiu muito. Os limites estão na [especificação](planejamento/2027-01-02-integridade-e-organizacao.md).

**Quando aparecer `MUDOU`:** abra o arquivo original. Se o erro é nosso, corrija. Se o órgão mudou de propósito, aceite o retrato novo só daquela fonte e explique no commit:

```bash
cargo run --release -p brhealth-cli -- status datasus.sim \
  --save-reference crates/brhealth-cli/src/status/reference.json
```

## 6. Falhas de segurança em dependências

Se o `cargo audit` acusar uma falha, atualize a dependência. Só registre uma exceção em `.cargo/audit.toml` se não houver correção, com o motivo e o prazo no próprio arquivo.
