<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Como repetir as medições de desempenho

Os resultados publicados estão em [docs/BENCHMARKS.md](../docs/BENCHMARKS.md).

## Comparação com outras ferramentas

`run_race.py` mede o tempo entre pedir um dado do DATASUS e ter a tabela na memória, no BRHealth (Python e R), PySUS, healthbR e microdatasus.

```bash
# PySUS num ambiente separado, para não misturar dependências
python3 -m venv target/race/py
target/race/py/bin/pip install pysus

# Pacotes de R numa pasta só para a comparação
mkdir -p target/race/rlib
export R_LIBS=target/race/rlib
Rscript -e 'install.packages("remotes", repos = "https://cloud.r-project.org")'
Rscript -e 'remotes::install_github(c("SidneyBissoli/healthbR", "rfsaldanha/microdatasus"))'
R CMD INSTALL --library=target/race/rlib crates/brhealth-r

# O Python que roda o script precisa ter o brhealth, compilado com --release
python benchmarks/run_race.py --runs 5 \
  --pysus-python "$PWD/target/race/py/bin/python" --r-libs target/race/rlib
```

Como a medição é feita:

- **Processo novo e pasta pessoal vazia** em cada rodada, para nenhuma ferramenta usar cache.
- **As ferramentas se revezam**, para a oscilação da rede atingir todas.
- **O tempo** não inclui abrir o interpretador nem carregar a biblioteca.
- **A memória** é o pico do processo inteiro.
- **Ferramenta que falha** aparece com o motivo, nunca com um tempo estimado.

Não rode compilações nem downloads ao mesmo tempo. Ao publicar, informe data, máquina, versões e o número de colunas, que difere entre as ferramentas.

## Medições internas

Medem só o processamento, com o arquivo já na memória:

```bash
cargo bench -p brhealth-core --bench core_benchmarks
```

O arquivo usado é o SIM do Acre de 2022 (`crates/brhealth-core/tests/fixtures/fontes/doac2022.dbc`), com SHA-256 `04a015b690068baeb42e7e83165e3b9de43f2881bebdf46f0eea5ad0b9984a51`.
