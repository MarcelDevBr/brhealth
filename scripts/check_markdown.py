#!/usr/bin/env python3
# Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
# Licensed under the GNU Affero General Public License v3 (AGPLv3)
# or a commercial license agreement directly with the author.
"""Confere se os arquivos .md funcionam tanto no GitHub quanto no site.

Uso: python3 scripts/check_markdown.py
"""

import re
import subprocess
import sys
from pathlib import Path

ONLY_ON_SITE = {
    r"^\s*(!!!|\?\?\?\+?) ": "aviso do MkDocs: use '> [!NOTE]'",
    r'^=== "': "abas do MkDocs não aparecem no GitHub",
    r":(octicons|material|fontawesome)-": "ícone do MkDocs não aparece no GitHub",
}
BROKEN_MATH = {
    r"\$\$": "o GitHub altera fórmulas entre $$: use um bloco ```math",
    r"\$[^$]*\\_[^$]*\$": "o GitHub não aceita '\\_' em fórmula: escreva o nome do campo entre crases",
}
SITE = "https://marceldevbr.github.io/brhealth/"
REPOSITORY = re.compile(r"https://github\.com/MarcelDevBr/brhealth/(?:blob|tree)/main/")


def to_local(target, root):
    """Traduz endereços do site e do repositório para o arquivo correspondente."""
    url, mark, anchor = target.partition("#")
    if url.startswith(SITE):
        page = url[len(SITE):].strip("/") or "README"
        if "." not in page:  # arquivos como sitemap.xml são gerados na publicação
            return f"{root / 'docs' / page}.md{mark}{anchor}"
    elif REPOSITORY.match(url):
        return f"{root / REPOSITORY.sub('', url)}{mark}{anchor}"
    return target


def without_code_blocks(text):
    """Apaga o conteúdo dos blocos de código, mantendo a contagem de linhas."""
    return re.sub(
        r"^([ >]*)(```|~~~).*?^[ >]*\2[ ]*$",
        lambda m: "\n" * m[0].count("\n"),
        text,
        flags=re.S | re.M,
    )


def slug(heading):
    """Âncora que o GitHub cria para um título."""
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading)
    text = re.sub(r"[`*]|<[^>]+>", "", text).strip().lower()
    return re.sub(r"[^\w\- ]", "", text).replace(" ", "-")


def anchors(text):
    seen, found = {}, set(re.findall(r'(?:id|name)="([^"]+)"', text))
    for heading in re.findall(r"^#{1,6}\s+(.*?)\s*$", text, re.M):
        name = slug(heading)
        count = seen.get(name, 0)
        seen[name] = count + 1
        found.add(f"{name}-{count}" if count else name)
    return found


def main():
    root = Path(__file__).resolve().parent.parent
    listed = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "*.md"],
        cwd=root, capture_output=True, text=True, check=True,
    ).stdout.split("\n")
    paths = [root / name for name in listed if name and (root / name).exists()]
    texts = {p: without_code_blocks(p.read_text(encoding="utf-8")) for p in paths}
    known = {p: anchors(t) for p, t in texts.items()}
    problems = []
    for path, text in texts.items():
        name = path.relative_to(root)
        for number, line in enumerate(text.split("\n"), 1):
            prose = re.sub(r"`[^`]*`", "", line)
            for pattern, reason in {**ONLY_ON_SITE, **BROKEN_MATH}.items():
                if re.search(pattern, prose):
                    problems.append(f"{name}:{number}: {reason}")
            for link in re.findall(r'\]\(([^)\s]+)[^)]*\)|(?:href|src)="([^"]+)"', prose):
                if re.match(r"(?![a-z]+:)[^#]*\.md(#|$)", link[1]):
                    problems.append(f"{name}:{number}: link HTML para .md dá 404 no site: use o endereço completo")
                target = to_local(link[0] or link[1], root)
                if re.match(r"[a-z]+:", target):
                    continue
                file, _, anchor = target.partition("#")
                destination = (path.parent / file).resolve() if file else path
                if not destination.exists():
                    problems.append(f"{name}:{number}: arquivo não existe: {target}")
                elif anchor and destination in known and anchor not in known[destination]:
                    problems.append(f"{name}:{number}: título não existe: {target}")
    print("\n".join(problems) or f"{len(paths)} arquivos .md conferidos, sem problemas.")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
