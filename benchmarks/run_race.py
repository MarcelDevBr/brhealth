#!/usr/bin/env python3
# Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
# Licensed under the GNU Affero General Public License v3 (AGPLv3)
# or a commercial license agreement directly with the author.

"""Compara o tempo entre pedir um dado do DATASUS e ter a tabela na memória.

Cada medição roda num processo novo, com a pasta pessoal vazia, para nenhuma ferramenta usar
cache. As ferramentas se revezam a cada rodada, para a oscilação da rede atingir todas. O tempo
é medido dentro do processo e não inclui abrir o interpretador nem carregar a biblioteca.

    python benchmarks/run_race.py --pysus-python CAMINHO/python --r-libs CAMINHO/biblioteca

Ferramenta que não estiver instalada aparece como falha, com o motivo.
"""

import argparse
import json
import os
import statistics
import subprocess
import sys
import tempfile

TASKS = {
    "SIM AC 2022": {"system": "sim", "uf": "AC", "year": 2022, "month": None},
    "SIH RJ 01/2024": {"system": "sih", "uf": "RJ", "year": 2024, "month": 1},
}

PYTHON = """
import json, resource, time
{setup}
start = time.perf_counter()
{code}
seconds = time.perf_counter() - start
memory = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / 1024
print("RESULT" + json.dumps([seconds, memory, df.shape[0], df.shape[1]]))
"""

R = """
suppressMessages({{ {setup} }})
start <- proc.time()[["elapsed"]]
df <- suppressMessages({{ {code} }})
seconds <- proc.time()[["elapsed"]] - start
hwm <- grep("VmHWM", readLines("/proc/self/status"), value = TRUE)
memory <- as.numeric(gsub("[^0-9]", "", hwm)) / 1024
cat(sprintf("RESULT[%f, %f, %d, %d]\\n", seconds, memory, nrow(df), ncol(df)))
"""


def programs(task: dict, args: argparse.Namespace) -> dict[str, list[str]]:
    """Comando de cada ferramenta para uma tarefa."""
    system, uf, year, month = task["system"], task["uf"], task["year"], task["month"]
    py_month = f", month={month}" if month else ""
    r_months = f", month_start = {month}, month_end = {month}" if month else ""
    micro = {"sim": "SIM-DO", "sih": "SIH-RD"}[system]

    def python(exe: str, setup: str, code: str) -> list[str]:
        return [exe, "-W", "ignore", "-c", PYTHON.format(setup=setup, code=code)]

    def r(setup: str, code: str) -> list[str]:
        return ["Rscript", "-e", R.format(setup=setup, code=code)]

    def pysus(source: str) -> list[str]:
        # Sem o grupo, junta as internações (RD) com outros arquivos do SIH
        group = ", group='RD'" if system == "sih" else ""
        call = (
            f"df = pysus.{system}('{uf}', {year}{py_month}{group}, source='{source}', "
            # Sem a origem, o catálogo devolve também o arquivo nacional de outro portal
            "origin='FTP', as_dataframe=True, show_progress=False)"
        )
        return python(args.pysus_python, "import pysus", call)

    healthbr = f"healthbR::{system}_data(year = {year}{py_month}, uf = '{uf}', cache = FALSE"
    return {
        "BRHealth (Python)": python(
            sys.executable,
            "import brhealth, pandas, pyarrow",
            f"df = brhealth.fetch('datasus.{system}', '{uf}', {year}{py_month}).to_pandas()",
        ),
        "BRHealth (R)": r(
            "library(brhealth)", f"brhealth::{system}_data('{uf}', {year}{py_month})"
        ),
        "PySUS, do DATASUS": pysus("origin"),
        "PySUS, do espelho": pysus("catalog"),
        "healthbR": r(
            "library(healthbR)",
            healthbr + (", source = 'datasus')" if system == "sih" else ")"),
        ),
        "microdatasus": r(
            "library(microdatasus)",
            f"process_{system}(fetch_datasus(year_start = {year}, year_end = {year}"
            f"{r_months}, uf = '{uf}', information_system = '{micro}'))",
        ),
    }


def measure(command: list[str], args: argparse.Namespace) -> list[float] | str:
    """Roda uma vez. Devolve [segundos, MiB, linhas, colunas] ou o motivo da falha."""
    with tempfile.TemporaryDirectory(dir=args.tmp) as home:
        env = {**os.environ, "HOME": home, "XDG_CACHE_HOME": f"{home}/.cache"}
        if args.r_libs:
            env["R_LIBS"] = os.path.abspath(args.r_libs)
        try:
            done = subprocess.run(
                command,
                env=env,
                cwd=home,
                capture_output=True,
                text=True,
                timeout=args.timeout,
                check=False,
            )
        except (subprocess.TimeoutExpired, FileNotFoundError) as error:
            return type(error).__name__
    for line in done.stdout.splitlines():
        if "RESULT[" in line:
            return json.loads(line.split("RESULT", 1)[1])
    return (done.stderr.strip().splitlines() or ["sem resultado"])[-1][:200]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--runs", type=int, default=5)
    parser.add_argument("--timeout", type=int, default=300, help="segundos por medição")
    parser.add_argument("--pysus-python", default=sys.executable, help="Python com o PySUS")
    parser.add_argument("--r-libs", help="pasta com os pacotes de R")
    parser.add_argument("--tmp", help="onde criar as pastas pessoais temporárias")
    parser.add_argument("--task", choices=TASKS, help="mede só esta tarefa")
    args = parser.parse_args()

    for name, task in TASKS.items():
        if args.task not in (None, name):
            continue
        commands = programs(task, args)
        results: dict[str, list] = {tool: [] for tool in commands}
        for _ in range(args.runs):
            for tool, command in commands.items():
                results[tool].append(measure(command, args))
        print(f"\n### {name}\n")
        print("| Ferramenta | Mediana (s) | Mín.–máx. (s) | Memória (MiB) | Linhas | Colunas |")
        print("|---|---:|---:|---:|---:|---:|")
        for tool, runs in results.items():
            ok = [run for run in runs if isinstance(run, list)]
            if not ok:
                print(f"| {tool} | falhou: {runs[0]} | | | | |")
                continue
            seconds = [run[0] for run in ok]
            memory = statistics.median(run[1] for run in ok)
            note = f" ({len(ok)} de {len(runs)})" if len(ok) < len(runs) else ""
            print(
                f"| {tool}{note} | {statistics.median(seconds):.2f} | "
                f"{min(seconds):.2f}–{max(seconds):.2f} | {memory:.0f} | {ok[0][2]} | {ok[0][3]} |",
                flush=True,
            )


if __name__ == "__main__":
    main()
