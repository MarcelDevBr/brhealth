#!/usr/bin/env python3
# Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
# Licensed under the GNU Affero General Public License v3 (AGPLv3)
# or a commercial license agreement directly with the author.

"""Executa os blocos ```python da documentação e relata os que falham.

Os blocos de um arquivo rodam em ordem e compartilham as variáveis, como num notebook.
Exige `brhealth`, `polars`, `pyarrow` e `pandas` instalados e acesso à internet.

    python3 scripts/check_docs.py                        # README.md e docs/
    python3 scripts/check_docs.py docs/PYTHON_GUIDE.md   # só um arquivo

Páginas marcadas como "Registro histórico" são ignoradas. Para pular um bloco, escreva `<!-- sem-teste: motivo -->` na linha anterior.
"""

import contextlib
import io
import os
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BLOCK = re.compile(r"(<!-- sem-teste:[^\n]*-->\n)?```python\n(.*?)```", re.S)


def run_file(path: Path) -> int:
    """Executa os blocos de um arquivo e devolve quantos falharam."""
    text = path.read_text(encoding="utf-8")
    if "**Registro histórico" in text:
        return 0
    scope: dict = {"__name__": "__main__", "display": print}
    failures = ok = skipped = 0
    for match in BLOCK.finditer(text):
        line = text.count("\n", 0, match.start(2)) + 1
        if match.group(1):
            skipped += 1
            continue
        code = "\n" * (line - 1) + match.group(2)
        try:
            with contextlib.redirect_stdout(io.StringIO()):
                exec(compile(code, str(path), "exec"), scope)
            ok += 1
        except Exception as error:  # noqa: BLE001
            failures += 1
            print(f"FALHOU {path}:{line}: {type(error).__name__}: {str(error)[:300]}")
    if ok or failures or skipped:
        print(f"{path.name}: {ok} ok, {failures} com falha, {skipped} pulados")
    return failures


def main() -> int:
    if len(sys.argv) == 3 and sys.argv[1] == "--um":
        return min(run_file(Path(sys.argv[2])), 1)
    files = [Path(p).resolve() for p in sys.argv[1:]] or [
        ROOT / "README.md",
        *sorted((ROOT / "docs").glob("*.md")),
        *sorted((ROOT / "docs" / "architecture").glob("*.md")),
        *sorted((ROOT / "docs" / "ai").glob("*.md")),
        *sorted((ROOT / "docs" / "guias").glob("*.md")),
    ]
    # Um processo por arquivo, numa pasta temporária: nada é gravado no repositório
    with tempfile.TemporaryDirectory() as folder:
        env = {**os.environ, "PYTHONWARNINGS": "ignore"}

        def check(path: Path) -> int:
            done = subprocess.run(
                [sys.executable, __file__, "--um", str(path)],
                cwd=folder,
                env=env,
                capture_output=True,
                text=True,
                check=False,
            )
            # Uma só escrita por arquivo, para as saídas não se misturarem
            print(done.stdout + (done.stderr if done.returncode > 1 else ""), end="", flush=True)
            return done.returncode

        with ThreadPoolExecutor(4) as pool:
            return int(any(pool.map(check, files)))


if __name__ == "__main__":
    sys.exit(main())
