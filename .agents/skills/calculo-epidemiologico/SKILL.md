---
name: calculo-epidemiologico
description: Use quando for planejar, acrescentar, alterar ou corrigir qualquer indicador, medida, teste estatístico, fórmula ou classificação do BRHealth, em Rust, Python ou R, como taxa, risco, odds ratio, NNT, intervalo de confiança, padronização, CSAP, APVP ou ROI.
---

# Cálculo epidemiológico

Um cálculo só entra com referência original, limites escritos e conferência independente. Sem um dos três, pare e diga o que falta.

## Passos

1. **Referência.** Ache o artigo original ou a norma oficial e confirme o DOI ou o link. Anote suposições e quando **não** usar.
2. **Valores de referência primeiro.** Acrescente os casos a `scripts/reference_measures.R`, gere `crates/brhealth-core/tests/fixtures/referencia/measures_r.csv` e inclua-os em `tests/test_measures_r.rs`. Anote a versão do R e do pacote. Se o artigo traz um exemplo numérico, teste-o também.
3. **Função pura** em `crates/brhealth-core/src/domain/analytics/` (`measures.rs` para medidas), com LaTeX na docstring, teste unitário e `proptest`.
4. **Catálogo:** entrada em `analytics/formulas.yaml`, com todos os campos (`latex`, `terms`, `assumptions`, `avoid_when`, `references`, `verified_with`).
5. **Rastro:** um ramo em `calculate()`, em `analytics/calculation.rs`. É ele que põe o `trace` no resultado.
6. **Python:** `crates/brhealth-python/src/statistics.rs`, registro em `src/lib.rs` e assinatura em `brhealth.pyi`.
7. **R:** função em `crates/brhealth-r/R/brhealth.R`, que chama `calculate_json`; `NAMESPACE`; teste em `tests/testthat/`. O R **não** passa pelo `brhealth-ffi`. Dependência nova no núcleo exige `cargo update -p brhealth-core` em `crates/brhealth-r/src/rust`.
8. **Documentação:** `python3 scripts/formulas_page.py` gera `docs/FORMULAS.md` (não edite à mão). Depois, `docs/MANUAL.md`, `docs/FUNCIONALIDADES.md`, `docs/PYTHON_GUIDE.md`, `docs/DECISOES_METODOLOGICAS.md` e `CHANGELOG.md`.

## Decisões

| Situação | Faça |
|---|---|
| É uma estimativa | Devolva estimativa e intervalo de confiança, nunca só o valor de p |
| Entrada em que o método não vale | Erro, ou campo nulo com o motivo em `notes` |
| Denominador zero ou célula zero | Não some 0,5 em silêncio |
| Amostra com peso (PNS, PeNSE, PNAD) | Não use fórmula de amostra simples |
| Parâmetro sem fonte, como a fração atribuível | O usuário informa; não há valor padrão |
| Lista oficial (CSAP, CID, SIGTAP) | Compare com um trecho do texto oficial em `tests/fixtures/referencia/` |
| Resultado antigo muda | Registre em Decisões Metodológicas, seção 10 |
