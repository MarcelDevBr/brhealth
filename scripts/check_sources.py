#!/usr/bin/env python3
# Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
# Licensed under the GNU Affero General Public License v3 (AGPLv3)
# or a commercial license agreement directly with the author.

"""
Verifica o status real de todas as fontes: baixa e decodifica uma amostra de cada uma.

Atalho para `brhealth status`. Repassa os argumentos, por exemplo:
    python3 scripts/check_sources.py              # todas
    python3 scripts/check_sources.py datasus      # só as do DATASUS
    python3 scripts/check_sources.py --json       # para automação
Sai com código 1 se alguma fonte não estiver OK.
"""

import pathlib
import subprocess
import sys

ROOT_DIR = pathlib.Path(__file__).resolve().parent.parent

if __name__ == "__main__":
    cmd = ["cargo", "run", "-q", "-p", "brhealth-cli", "--", "status", *sys.argv[1:]]
    sys.exit(subprocess.run(cmd, cwd=ROOT_DIR).returncode)
