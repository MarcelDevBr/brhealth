# Incubadora — Análise de Questionários Likert & TCP (Teoria do Comportamento Planejado)

> **Status:** Arquivado fora do escopo principal do **BRHealth** por decisão de Produto (PO) em 2026-12-13.
>
> **Motivo:** O **BRHealth** mantém foco estrito em **dados de saúde coletiva, epidemiologia, economia da saúde (SUS/DATASUS/IBGE), geoprocessamento e interoperabilidade clínica**. Este protótipo de análise psicométrica/questionários (estatística descritiva, **Alfa de Cronbach**, correlações **Pearson** e **Spearman** voltadas a escalas Likert e **Teoria do Comportamento Planejado - TCP**) foi separado aqui para inspirar um **futuro projeto independente** dedicado a pesquisa com formulários/questionários!
>
> *Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.*

## Conteúdo Preservado
- [`survey.rs`](survey.rs): Implementação pura em Rust (com docstrings em LaTeX, `proptest` e interpretações trilíngues `PT-BR/EN/ES`) contendo:
  - `compute_descriptive_stats` (média, DP, mediana, Q1, Q3, IIQ, min, max);
  - `compute_cronbach_alpha` (Alfa de Cronbach + classificação George & Mallery);
  - `compute_pearson_r` e `compute_spearman_rho` (com empate médio).
