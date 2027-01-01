# Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
# Licensed under the GNU Affero General Public License v3 (AGPLv3)
# or a commercial license agreement directly with the author.

"""Internações sensíveis à atenção primária de moradores de Campinas/SP em 2024.

Gera os números de docs/architecture/exemplo_analise_custos_csap.md. Baixa as AIH de São Paulo
(cerca de 2,9 milhões de registros) na primeira execução e usa o cache depois.

    python examples/csap_campinas_sih.py
"""

import brhealth
import polars as pl

MUNICIPIO = "3509502"  # Campinas/SP
POPULACAO = 1_185_977  # IBGE, estimativa de 2024 (SIDRA, tabela 6579)
GRUPO_DIABETES = 13


def resumo(df: pl.DataFrame) -> dict:
    """Totais de um conjunto de AIH."""
    return {
        "aih": df.height,
        "valor": round(df["total_paid_amount"].sum(), 2),
        "dias": df["length_of_stay_days"].sum(),
        "dias_uti": df["icu_days"].sum(),
        "obitos": df["death_outcome"].sum(),
        "amputacoes": sum(map(brhealth.is_amputation_procedure, df["procedure_sigtap"].drop_nulls())),
    }


def main() -> None:
    lote = brhealth.sih("SP", 2024)
    df = lote.to_polars().filter(pl.col("municipality_residence") == MUNICIPIO)
    csap = df.filter(pl.col("is_csap"))
    diabetes = df.filter(pl.col("csap_group_id") == GRUPO_DIABETES)

    for nome, dados in [("Todas", df), ("CSAP", csap), ("Diabetes", diabetes)]:
        print(f"{nome:<9} {resumo(dados)}")
    print(f"CSAP: {csap.height / df.height:.1%} das AIH")
    print(f"Taxa: {csap.height / POPULACAO * 10_000:.1f} por 10 mil habitantes")

    grupos = csap.group_by("csap_group_name").agg(
        pl.len().alias("aih"), pl.col("total_paid_amount").sum().round(2).alias("valor")
    )
    print(grupos.sort("aih", descending=True).head(5))

    # Investimento máximo que se paga só com AIH evitadas, para cada redução hipotética
    valor = csap["total_paid_amount"].sum()
    for reducao in (0.05, 0.13, 0.25):
        print(f"Redução de {reducao:.0%}: R$ {valor * reducao:,.2f}")

    lote.export_fair_manifest("campinas_2024.jsonld")


if __name__ == "__main__":
    main()
