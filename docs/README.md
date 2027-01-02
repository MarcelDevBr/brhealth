<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# BRHealth: dados do DATASUS e do IBGE em Python e R

<p align="center">
  <strong>Baixe e analise óbitos (SIM), internações (SIH), nascimentos (SINASC) e outras 25 bases de saúde, ambiente e população, sem converter arquivos .dbc.</strong>
</p>

<p align="center">
  <a href="https://marceldevbr.github.io/brhealth/MANUAL/" class="md-button md-button--primary">Manual do Usuário</a>
  <a href="https://marceldevbr.github.io/brhealth/INSTALLATION/" class="md-button">Instalação</a>
  <a href="https://marceldevbr.github.io/brhealth/FUNCIONALIDADES/" class="md-button">Funcionalidades</a>
  <a href="https://github.com/MarcelDevBr/brhealth" class="md-button">GitHub</a>
</p>

```python
import brhealth

internacoes = brhealth.sih("AC", 2022, month=1).to_pandas()
print(internacoes[["admission_date", "main_diagnosis_icd10", "is_csap"]].head())
```

**Resultado:**

```text
  admission_date main_diagnosis_icd10  is_csap
0     2021-12-27                 J189    False
1     2021-12-26                 T888    False
2     2022-01-13                 F068    False
3     2022-01-14                 F203    False
4     2022-01-16                  F29    False
```

`is_csap` marca as internações por condições sensíveis à atenção primária. O [README](https://github.com/MarcelDevBr/brhealth#uso-rápido) traz mais exemplos com resultado, inclusive com [assistente de IA](ai/BRHEALTH_MCP_SPEC.md#exemplo-completo-da-pergunta-à-resposta).

## Por onde começar

| Você quer | Leia |
|---|---|
| Aprender a usar, tarefa por tarefa | [Manual do Usuário](MANUAL.md) |
| Saber tudo o que ele faz | [Funcionalidades](FUNCIONALIDADES.md) |
| Saber quais dados existem | [Catálogo das 28 bases](CATALOGO_BASES.md) |
| Ver a fórmula e a referência de cada cálculo | [Fórmulas e referências](FORMULAS.md) |
| Conferir um número na fonte oficial | [Rastrear um valor](MANUAL.md#93-rastrear-um-valor-até-a-fonte) |
| Usar em um artigo ou relatório | [Decisões Metodológicas](DECISOES_METODOLOGICAS.md) |
| Perguntar a um assistente de IA | [Servidor MCP](ai/BRHEALTH_MCP_SPEC.md) |
| Embutir em um sistema | [Desenvolvedores](DESENVOLVEDORES.md) |

## Guias práticos

- [Como baixar dados do DATASUS em Python](guias/baixar-dados-datasus-python.md)
- [Como ler arquivos .dbc do DATASUS](guias/ler-arquivo-dbc.md)
- [Internações do SUS por município (SIH) em Python](guias/internacoes-sih-por-municipio.md)
- [Custo das internações evitáveis em Campinas](architecture/exemplo_analise_custos_csap.md)
- [Códigos prontos na pasta examples](https://github.com/MarcelDevBr/brhealth/tree/main/examples)

## Referência

- [Python: todas as funções](PYTHON_GUIDE.md)
- [Cache e objetos devolvidos](BRHealth_Objetos_API_Universal.md)
- [Desempenho](BENCHMARKS.md) e [quando usar outra ferramenta](ALTERNATIVAS.md)
- [Governança e LGPD](LGPD_GOVERNANCE.md) e [segurança no uso com IA](ai/DATA_SAFETY_AND_GUARDRAILS.md)

## Arquitetura e desenvolvimento

- [Arquitetura e tecnologias](architecture/sdd_brhealth.md)
- [Rust, C++ e Java](DESENVOLVEDORES.md)
- [Acrescentar uma base](EXTENDING_BRHEALTH.md)
- [Testes e publicação](CICD_AND_WORKFLOWS.md)
- [Planejamento e andamento](PLANEJAMENTO.md)

## Registros históricos

Contam como o projeto foi planejado e feito. **Não descrevem o estado atual.**

- [Visão inicial](historico/ideia.md)
- [Plano de melhorias de 2026](historico/ROADMAP_MELHORIAS.md)
- [Análise técnica da versão 0.1.0](historico/BRHealth_Analise_Tecnica.md)
- [Painel de status](historico/STATUS_BOARD.md) e [lacunas de implementação](historico/backlog_pendencias_implementacao.md)
- [Auditoria de qualidade](historico/QA_AUDIT_REPORT.md) e [diário de pesquisa](historico/RESEARCH_LOG.md)
- [Atividades dos agentes](historico/AGENT_ACTIVITY_LOG.md), [catálogo de agentes](historico/AGENTES_INDEPENDENTES.md), [playbook do Antigravity](historico/ANTIGRAVITY_DEV_PLAYBOOK.md) e [lições do processo](historico/AGENTIC_FRAMEWORK_PLAYBOOK.md)
