# Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
# Licensed under the GNU Affero General Public License v3 (AGPLv3)
# or a commercial license agreement directly with the author.
"""Mostra no site os avisos escritos no formato do GitHub (`> [!NOTE]`)."""

import re

KINDS = {
    "NOTE": ("note", "Nota"),
    "TIP": ("tip", "Dica"),
    "IMPORTANT": ("info", "Importante"),
    "WARNING": ("warning", "Atenção"),
    "CAUTION": ("danger", "Cuidado"),
}
ALERT = re.compile(r"^> \[!(%s)\][ ]*\n((?:^>.*(?:\n|\Z))+)" % "|".join(KINDS), re.M)


def _admonition(match):
    kind, title = KINDS[match[1]]
    lines = [re.sub(r"^> ?", "", line) for line in match[2].rstrip("\n").split("\n")]
    # Uma primeira linha só em negrito é o título do aviso
    own_title = re.fullmatch(r"\*\*([^*\"]+)\*\*", lines[0].strip())
    if own_title and len(lines) > 1:
        title, lines = own_title[1], lines[1:]
    body = "\n".join(f"    {line}".rstrip() for line in lines)
    return f'!!! {kind} "{title}"\n\n{body}\n'


def on_page_markdown(markdown, page, config, files):
    return ALERT.sub(_admonition, markdown)
