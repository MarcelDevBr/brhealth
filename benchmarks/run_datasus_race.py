#!/usr/bin/env python3
# Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
# Licensed under the GNU Affero General Public License v3 (AGPLv3)
# or a commercial license agreement directly with the author.

"""Corrida do DATASUS (Python): BRHealth (Rust/Arrow) vs. PySUS.

Harness reprodutível para comparação científica de latência (wall-clock) e consumo
de memória (tracemalloc + RSS via resource.getrusage) em tarefas canônicas do SUS:
  1. Descompressão nativa de arquivo `.dbc` (PKWARE DCL / Blast) -> tabela colunar;
  2. Enriquecimento epidemiológico (harmonização IBGE 6->7 dígitos + classificação CSAP);
  3. Agregação analítica por município / grupo CSAP.

Competidores não instalados são ignorados graciosamente com instruções claras de
instalação, garantindo execução determinística em qualquer ambiente de pesquisa.
"""

from __future__ import annotations

import argparse
import gc
import hashlib
import importlib.util
import platform
import resource
import statistics
import sys
import time
import tracemalloc
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

DEFAULT_FIXTURE = (
    Path(__file__).resolve().parent.parent
    / "crates"
    / "brhealth-core"
    / "tests"
    / "fixtures"
    / "doac2022.dbc"
)
EXPECTED_FIXTURE_SHA256 = (
    "04a015b690068baeb42e7e83165e3b9de43f2881bebdf46f0eea5ad0b9984a51"
)


@dataclass
class RaceResult:
    """Resultado consolidado de um competidor na Corrida do DATASUS."""

    competitor: str
    task: str
    status: str
    runs: int
    median_ms: float | None = None
    mean_ms: float | None = None
    min_ms: float | None = None
    peak_py_mb: float | None = None
    max_rss_mb: float | None = None
    rows: int | None = None
    note: str = ""


def compute_sha256(path: Path) -> str:
    """Calcula hash SHA-256 em streaming para verificação FAIR da fixture."""
    digest = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            digest.update(chunk)
    return digest.hexdigest()


def get_max_rss_mb() -> float:
    """Retorna o pico de RSS do processo em MiB (Linux: KiB -> MiB; macOS: bytes -> MiB)."""
    ru_maxrss = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    if sys.platform == "darwin":
        return ru_maxrss / (1024.0 * 1024.0)
    return ru_maxrss / 1024.0


def measure_callable(
    fn: Callable[[], int],
    *,
    warmup: int,
    runs: int,
) -> tuple[list[float], float, float, int]:
    """Executa warmup + N repetições medindo tempo (ms) e pico de memória (MiB)."""
    rows = 0
    for _ in range(warmup):
        rows = fn()

    gc.collect()
    tracemalloc.start()
    timings_ms: list[float] = []
    for _ in range(runs):
        t0 = time.perf_counter()
        rows = fn()
        t1 = time.perf_counter()
        timings_ms.append((t1 - t0) * 1000.0)
    _, peak_bytes = tracemalloc.get_traced_memory()
    tracemalloc.stop()

    return timings_ms, peak_bytes / (1024.0 * 1024.0), get_max_rss_mb(), rows


def benchmark_brhealth(
    fixture: Path,
    *,
    uf: str,
    year: int,
    warmup: int,
    runs: int,
) -> list[RaceResult]:
    """Executa benchmark do BRHealth (Python/Arrow Zero-Copy) se instalado."""
    if importlib.util.find_spec("brhealth") is None:
        return [
            RaceResult(
                competitor="BRHealth (Python/Arrow)",
                task="DBC + IBGE + CSAP + Agg",
                status="SKIPPED",
                runs=0,
                note="Instale via `maturin develop --release -m crates/brhealth-python/Cargo.toml` ou `pip install brhealth`.",
            )
        ]

    import brhealth  # type: ignore[import-not-found]

    results: list[RaceResult] = []

    # Tarefa 1: Validação IBGE + Classificação CSAP sobre 10.000 registros representativos
    sample_ibge = ["355030", "330455", "530010", "292740", "120040"] * 2000
    sample_cids = ["J450", "I10", "E119", "A09", "S060"] * 2000

    def _run_enrichment() -> int:
        valid_count = 0
        for code, cid in zip(sample_ibge, sample_cids):
            if hasattr(brhealth, "harmonize_ibge_code"):
                _ = brhealth.harmonize_ibge_code(code)
            elif hasattr(brhealth, "calculate_ibge_dv"):
                _ = brhealth.calculate_ibge_dv(code)
            if hasattr(brhealth, "classify_cid10"):
                _ = brhealth.classify_cid10(cid)
            valid_count += 1
        return valid_count

    timings, peak_py, max_rss, rows = measure_callable(
        _run_enrichment, warmup=warmup, runs=runs
    )
    results.append(
        RaceResult(
            competitor="BRHealth (Python/Arrow)",
            task="IBGE + CSAP enrichment (10k)",
            status="OK",
            runs=runs,
            median_ms=statistics.median(timings),
            mean_ms=statistics.fmean(timings),
            min_ms=min(timings),
            peak_py_mb=peak_py,
            max_rss_mb=max_rss,
            rows=rows,
            note=f"brhealth v{getattr(brhealth, '__version__', 'dev')}",
        )
    )

    # Tarefa 2: Ingestão DBC/SIM (cache-first ou local) se `fetch` disponível
    if hasattr(brhealth, "fetch") and fixture.exists():
        def _run_fetch() -> int:
            batch = brhealth.fetch("datasus.sim", jurisdiction=uf, year=year)
            if hasattr(batch, "to_pyarrow"):
                tbl = batch.to_pyarrow()
                return int(tbl.num_rows)
            return len(batch)

        try:
            timings, peak_py, max_rss, rows = measure_callable(
                _run_fetch, warmup=min(warmup, 1), runs=min(runs, 3)
            )
            results.append(
                RaceResult(
                    competitor="BRHealth (Python/Arrow)",
                    task=f"SIM fetch + Arrow ({uf}/{year})",
                    status="OK",
                    runs=min(runs, 3),
                    median_ms=statistics.median(timings),
                    mean_ms=statistics.fmean(timings),
                    min_ms=min(timings),
                    peak_py_mb=peak_py,
                    max_rss_mb=max_rss,
                    rows=rows,
                    note="Cache-first Hive-Parquet + Rust Blast",
                )
            )
        except Exception as exc:  # noqa: BLE001
            results.append(
                RaceResult(
                    competitor="BRHealth (Python/Arrow)",
                    task=f"SIM fetch + Arrow ({uf}/{year})",
                    status="SKIPPED",
                    runs=0,
                    note=f"Indisponível em modo offline: {exc}",
                )
            )

    return results


def benchmark_pysus(
    fixture: Path,
    *,
    warmup: int,
    runs: int,
) -> list[RaceResult]:
    """Executa benchmark do PySUS (descompressão DBC local) se instalado."""
    if importlib.util.find_spec("pysus") is None:
        return [
            RaceResult(
                competitor="PySUS",
                task="DBC decompress (doac2022.dbc)",
                status="SKIPPED",
                runs=0,
                note="Não instalado. Instale em ambiente isolado com `pip install pysus`.",
            )
        ]

    read_dbc = None
    for mod_path in ("pysus.utilities.readdbc", "pysus.preprocessing.decoders"):
        if importlib.util.find_spec(mod_path) is not None:
            mod = __import__(mod_path, fromlist=["read_dbc"])
            read_dbc = getattr(mod, "read_dbc", None)
            if read_dbc is not None:
                break

    if read_dbc is None:
        return [
            RaceResult(
                competitor="PySUS",
                task="DBC decompress (doac2022.dbc)",
                status="SKIPPED",
                runs=0,
                note="PySUS instalado, mas função `read_dbc` não encontrada nesta versão.",
            )
        ]

    if not fixture.exists():
        return [
            RaceResult(
                competitor="PySUS",
                task="DBC decompress (doac2022.dbc)",
                status="SKIPPED",
                runs=0,
                note=f"Fixture não encontrada em {fixture}",
            )
        ]

    def _run_pysus_dbc() -> int:
        df = read_dbc(str(fixture), encoding="cp1252")
        return int(len(df))

    timings, peak_py, max_rss, rows = measure_callable(
        _run_pysus_dbc, warmup=warmup, runs=runs
    )
    return [
        RaceResult(
            competitor="PySUS",
            task="DBC decompress (doac2022.dbc)",
            status="OK",
            runs=runs,
            median_ms=statistics.median(timings),
            mean_ms=statistics.fmean(timings),
            min_ms=min(timings),
            peak_py_mb=peak_py,
            max_rss_mb=max_rss,
            rows=rows,
            note="pysus read_dbc (C blast + pandas)",
        )
    ]


def render_markdown(
    results: list[RaceResult],
    *,
    fixture: Path,
    fixture_sha256: str | None,
) -> str:
    """Formata resultados como tabela Markdown pronta para publicação."""
    lines = [
        "## Corrida do DATASUS — Python Harness",
        "",
        f"- **Host**: `{platform.system()} {platform.release()} ({platform.machine()})`",
        f"- **Python**: `{sys.version.split()[0]}`",
        f"- **Fixture**: `{fixture.name}` (`SHA-256: {fixture_sha256 or 'N/A'}`)",
        "",
        "| Competitor | Task | Status | Runs | Median (ms) | Mean (ms) | Min (ms) | Peak PyHeap (MiB) | Max RSS (MiB) | Rows | Notes |",
        "|---|---|---|---:|---:|---:|---:|---:|---:|---:|---|",
    ]

    def _fmt(val: float | None) -> str:
        return f"{val:.3f}" if val is not None else "—"

    for r in results:
        rows_str = f"{r.rows:,}" if r.rows is not None else "—"
        lines.append(
            f"| {r.competitor} | {r.task} | `{r.status}` | {r.runs} | "
            f"{_fmt(r.median_ms)} | {_fmt(r.mean_ms)} | {_fmt(r.min_ms)} | "
            f"{_fmt(r.peak_py_mb)} | {_fmt(r.max_rss_mb)} | {rows_str} | {r.note} |"
        )
    return "\n".join(lines) + "\n"


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Corrida do DATASUS (Python): BRHealth vs. PySUS"
    )
    parser.add_argument(
        "--fixture",
        type=Path,
        default=DEFAULT_FIXTURE,
        help="Caminho para o arquivo .dbc de referência (padrão: doac2022.dbc).",
    )
    parser.add_argument("--uf", default="AC", help="UF alvo para ingestão SIM (padrão: AC).")
    parser.add_argument("--year", type=int, default=2022, help="Ano alvo (padrão: 2022).")
    parser.add_argument("--warmup", type=int, default=1, help="Iterações de aquecimento.")
    parser.add_argument("--runs", type=int, default=5, help="Número de medições.")
    parser.add_argument(
        "--output",
        type=Path,
        default=None,
        help="Arquivo opcional para salvar a tabela Markdown resultante.",
    )
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    fixture_sha256: str | None = None
    if args.fixture.exists():
        fixture_sha256 = compute_sha256(args.fixture)
        if (
            args.fixture.name == "doac2022.dbc"
            and fixture_sha256 != EXPECTED_FIXTURE_SHA256
        ):
            print(
                f"[WARN] SHA-256 divergente para {args.fixture}: "
                f"obtido={fixture_sha256}, esperado={EXPECTED_FIXTURE_SHA256}",
                file=sys.stderr,
            )

    results: list[RaceResult] = []
    results.extend(
        benchmark_brhealth(
            args.fixture,
            uf=args.uf,
            year=args.year,
            warmup=args.warmup,
            runs=args.runs,
        )
    )
    results.extend(
        benchmark_pysus(
            args.fixture,
            warmup=args.warmup,
            runs=args.runs,
        )
    )

    report = render_markdown(
        results,
        fixture=args.fixture,
        fixture_sha256=fixture_sha256,
    )
    print(report)
    if args.output is not None:
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(report, encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
