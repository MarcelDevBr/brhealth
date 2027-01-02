#!/usr/bin/env python3
# Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
# Licensed under the GNU Affero General Public License v3 (AGPLv3)
# or a commercial license agreement directly with the author.

"""
Roda as conferências exigidas antes de concluir uma mudança, no Linux, no macOS e no Windows.

Para na primeira falha e sai com código 1. Não acessa as fontes: para isso, `brhealth status`.
"""

import pathlib
import subprocess
import sys

ROOT_DIR = pathlib.Path(__file__).resolve().parent.parent

STEPS = [
    ("Formatação", ["cargo", "fmt", "--all", "--check"]),
    ("Clippy", ["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"]),
    ("Testes e exemplos do Rust", ["cargo", "test", "--workspace"]),
    ("Links e títulos dos .md", [sys.executable, "scripts/check_markdown.py"]),
]


def main() -> int:
    for title, command in STEPS:
        print(f"\n== {title}: {' '.join(command)}", flush=True)
        if subprocess.run(command, cwd=ROOT_DIR).returncode != 0:
            print(f"\nFALHOU: {title}")
            return 1
    print("\nTudo certo.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
