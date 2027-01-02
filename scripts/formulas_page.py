# Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
# Licensed under the GNU Affero General Public License v3 (AGPLv3)
# or a commercial license agreement directly with the author.
"""Gera docs/FORMULAS.md a partir do catálogo que o programa usa.

Uso: python3 scripts/formulas_page.py          grava a página
     python3 scripts/formulas_page.py --check  falha se ela estiver desatualizada
"""

import re
import sys
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "crates/brhealth-core/src/domain/analytics/formulas.yaml"
PAGE = ROOT / "docs/FORMULAS.md"
CALLS = {
    "proportion_wilson": "`proportion_ci`",
    "proportion_exact": '`proportion_ci(method="exact")`',
    "rate": "`rate_ci`",
    "empirical_bayes": "`empirical_bayes_rates`",
    "apvp": "`compute_apvp`, só em Python e no terminal",
    "csap_rate": "`Engine().evaluate_csap`, só em Python",
    "indirect_standardization": "`municipal_table`",
    "sus_beds_rate": "`municipal_table`",
    "roi": "`compute_roi`, só em Python e no terminal",
}
HEADER = """<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.

Página gerada por scripts/formulas_page.py. Edite o formulas.yaml, não este arquivo.
-->

# Fórmulas e referências

Cada cálculo do BRHealth, com a equação, o que ela supõe, quando não usar, a referência original e com o que foi conferido. O programa devolve o mesmo conteúdo: `brhealth.formula("rate")` em Python e `formula_info("rate")` em R.

Como usar cada função: [Manual do Usuário](MANUAL.md#6-calcular-indicadores). Como a conferência é feita: [Decisões Metodológicas](DECISOES_METODOLOGICAS.md#56-medidas-com-intervalo-de-confiança).
"""


def link(text):
    """Transforma o endereço da referência em link."""
    return re.sub(r"(https?://\S+)", lambda m: f"<{quote(m[1])}>", text)


def quote(url):
    return url.replace("<", "%3C").replace(">", "%3E").replace("#", "%23") if "doi.org" in url else url


def render():
    parts = [HEADER]
    for f in yaml.safe_load(SOURCE.read_text(encoding="utf-8")):
        terms = "; ".join(f"`{name}`: {meaning}" for name, meaning in f["terms"].items())
        parts.append(
            f"""
## {f["name"]}

```math
{f["latex"]}
```

- **Função:** {CALLS.get(f["id"], f"`{f['id']}`")}. **Código da fórmula:** `{f["id"]}`.
- **Termos:** {terms}.
- **Supõe:** {"; ".join(f["assumptions"])}.
- **Quando não usar:** {f["avoid_when"]}
- **Conferido com:** {f["verified_with"]}.
- **Referências:**
"""
            + "".join(f"    - {link(r)}\n" for r in f["references"])
        )
    return "".join(parts)


if __name__ == "__main__":
    page = render()
    if "--check" not in sys.argv:
        PAGE.write_text(page, encoding="utf-8")
    elif PAGE.read_text(encoding="utf-8") != page:
        sys.exit("docs/FORMULAS.md está desatualizado: rode python3 scripts/formulas_page.py")
