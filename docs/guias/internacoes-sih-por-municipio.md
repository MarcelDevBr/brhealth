<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Internações do SUS por município (SIH) em Python

Este guia conta as internações de moradores de um município, com o valor pago e os óbitos, a partir dos microdados do SIH/SUS. O exemplo usa asma em Campinas (SP) em 2024, e o resultado é igual ao do TabNet.

## Instalar

```bash
pip install "git+https://github.com/MarcelDevBr/brhealth.git#subdirectory=crates/brhealth-python"
pip install polars pyarrow pandas
```

A instalação compila o código e exige [Rust](https://rustup.rs). No Google Colab ou no Jupyter, coloque `!` antes de cada comando. A versão 0.1.0 do PyPI tem erros já corrigidos no repositório: por enquanto, não a use.

## Contar internações por causa

```python
import brhealth
import polars as pl

# Baixa os 12 meses de São Paulo: cerca de 1 minuto na primeira vez
sih = brhealth.sih("SP", 2024).to_polars()

campinas = brhealth.harmonize_ibge_code("350950")  # código com 7 dígitos
asma = sih.filter(
    (pl.col("municipality_residence") == campinas)
    & pl.col("main_diagnosis_icd10").str.slice(0, 3).is_in(["J45", "J46"])
)

print("Internações:", asma.filter(pl.col("aih_type") != "5").height)
print("Valor pago: R$", round(asma["total_paid_amount"].sum(), 2))
print("Óbitos:", asma["death_outcome"].sum())
```

Resultado: 533 internações, R$ 646.590,07 e 2 óbitos.

## Três cuidados para o número bater com o TabNet

1. **Cada linha é uma AIH, não uma internação.** Internações longas geram uma AIH por mês. Para contar internações, exclua `aih_type == "5"`. Para valores, dias e óbitos, mantenha todas.
2. **O arquivo é o da UF do hospital.** Moradores internados em outro estado estão no arquivo daquele estado. Em municípios de divisa, baixe também as UFs vizinhas.
3. **O ano é o de processamento**, não o da internação. No TabNet, compare com "Ano/mês processamento".

As regras e as conferências estão nas [Decisões Metodológicas](../DECISOES_METODOLOGICAS.md).

## Internações evitáveis (CSAP)

O BRHealth marca as internações por condições sensíveis à atenção primária, pela Portaria SAS/MS nº 221/2008, na coluna `is_csap`. Veja o [exemplo completo com Campinas](../architecture/exemplo_analise_custos_csap.md).

## Perguntar a um assistente de IA

O [servidor MCP](../ai/BRHEALTH_MCP_SPEC.md) responde a perguntas como "quantas internações por asma houve em Campinas em 2024?" com os mesmos dados, sem enviar registros de pacientes.
