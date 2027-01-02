<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# BRHealth: dados do DATASUS e do IBGE em Python e R

<p align="center">
  <strong>Baixe e analise óbitos (SIM), internações (SIH), nascimentos (SINASC) e outras 24 bases de saúde, ambiente e população, sem converter arquivos .dbc.</strong>
</p>

<p align="center">
  <a href="PYTHON_QUICKSTART.md"><img src="https://img.shields.io/badge/python-3.10%20%7C%203.11%20%7C%203.12%20%7C%203.13%20%7C%203.14-blue.svg" alt="Python Version"></a>
  <a href="USAGE_GUIDE.md"><img src="https://img.shields.io/badge/rust-2024%20edition-orange.svg" alt="Rust Edition"></a>
  <a href="architecture/sdd_brhealth.md"><img src="https://img.shields.io/badge/apache%20arrow-contiguous%2064--byte-red.svg" alt="Apache Arrow"></a>
  <a href="https://github.com/MarcelDevBr/brhealth/blob/main/LICENSE"><img src="https://img.shields.io/badge/License-AGPLv3-green.svg" alt="License"></a>
  <a href="architecture/sdd_brhealth.md"><img src="https://img.shields.io/badge/FAIR-W3C%20PROV--O-purple.svg" alt="FAIR Principles"></a>
</p>

<p align="center">
  <a href="PYTHON_QUICKSTART.md" class="md-button md-button--primary">⚡ Começar com Python</a>
  <a href="USAGE_GUIDE.md" class="md-button">📖 Manual Completo</a>
  <a href="INSTALLATION.md" class="md-button">📦 Instalação</a>
  <a href="https://github.com/MarcelDevBr/brhealth" class="md-button">⭐ Repositório no GitHub</a>
</p>

---

## Guias práticos

- [Como baixar dados do DATASUS em Python](guias/baixar-dados-datasus-python.md)
- [Como ler arquivos .dbc do DATASUS](guias/ler-arquivo-dbc.md)
- [Internações do SUS por município (SIH) em Python](guias/internacoes-sih-por-municipio.md)
- [Perguntar a um assistente de IA sobre dados do DATASUS (MCP)](ai/BRHEALTH_MCP_SPEC.md)

---

## 🧭 Pilares do Motor Analítico

<div class="grid cards" markdown>

-   __⚡ Descompressão Blast DCL Nativa__

    ---

    Decodificação de arquivos comprimidos `.dbc` e `.dbf` do DATASUS 100% nativa em Rust. Elimina dependências legadas externas em C e conecta com **Polars**, **Pandas** e **PyArrow** via Zero-Copy.

    [:octicons-arrow-right-24: Ver Guia de Ingestão](PYTHON_QUICKSTART.md#21-ingestao-automatizada-e-cache-first-sem-download-manual)

-   __🏥 CSAP & Economia da Saúde__

    ---

    Classificação colunar nos 19 grupos da **Portaria MS/SAS nº 221/2008**, apuração de taxas por 10.000 hab., custos hospitalares evitáveis e cálculo do **ROI da Atenção Primária**.

    [:octicons-arrow-right-24: Ver Guia de CSAP](PYTHON_QUICKSTART.md#23-identificar-csap-e-calcular-roi-hospitalar)

-   __📊 Bioestatística & Mortalidade Prematura__

    ---

    Cálculo de Anos Potenciais de Vida Perdidos (**APVP / YLL**), Padronização Direta com a População Mundial da OMS (18 faixas quinquenais) e validação de consistência biológica de microdados.

    [:octicons-arrow-right-24: Ver Bioestatística](PYTHON_QUICKSTART.md#24-calcular-apvp-e-taxa-padronizada-de-mortalidade)

-   __🗺️ Geoprocessamento & Grades Discretas__

    ---

    Harmonização de municípios **IBGE** (algoritmo de Luhn Módulo 10, reconciliação 1970–2026), indexação hexagonal **Uber H3** e esférica **Google S2** para detecção de clusters e hotspots.

    [:octicons-arrow-right-24: Ver Geoprocessamento](PYTHON_QUICKSTART.md#25-indexação-espacial-com-uber-h3-e-google-s2)

</div>

---

## 🎯 Por Onde Começar? (Selecione seu Perfil)

```
                       ┌─────────────────────────────────────┐
                       │      QUAL É O SEU OBJETIVO?         │
                       └──────────────────┬──────────────────┘
                                          │
         ┌────────────────────────────────┼────────────────────────────────┐
         ▼                                ▼                                ▼
  [ Cientista de Dados ]       [ Epidemiologista / Gestor ]      [ Engenheiro de Software ]
  • Quer ler DBC sem dor       • Quer calcular CSAP e ROI        • Quer entender a arquitetura
  • Usa Polars / Pandas        • Quer APVP e taxas OMS           • Hexagonal DOD em Rust
  • Quer modelos em ML         • Precisa de dados do IBGE        • Zero-Copy FFI C-API
         │                                │                                │
         ▼                                ▼                                ▼
  [⚡ Python Quickstart]         [📊 Guia de CSAP & Métricas]     [📐 SDD & Arquitetura]
```

- 🔬 **Cientistas de Dados & Pesquisadores**:  
  Inicie pelo [**⚡ Guia Rápido de Python (Quickstart)**](PYTHON_QUICKSTART.md) e pelo [**📘 Guia Definitivo de Python**](PYTHON_GUIDE.md).
- 🏥 **Epidemiologistas, Bioestatísticos & Gestores Públicos**:  
  Consulte o [**Manual Prático de Uso**](USAGE_GUIDE.md) e o estudo de [**Custos Hospitalares de CSAP**](architecture/exemplo_analise_custos_csap.md).
- ⚙️ **Engenheiros de Dados & Desenvolvedores de Sistemas**:  
  Consulte o [**Guia de Instalação Modular**](INSTALLATION.md), o [**Software Design Document (SDD)**](architecture/sdd_brhealth.md) e o guia de [**Extensão de Novas Fontes (SPI)**](EXTENDING_BRHEALTH.md).

---

## 📚 Menu da Documentação por Domínio

???+ note "🐍 1. Ecossistema Python e Ciência de Dados"
    - [⚡ Guia Rápido de Python (Quickstart & Cookbook)](PYTHON_QUICKSTART.md): Receitas práticas de 3 linhas, "Como faço para..." e Cheat Sheet de bolso.
    - [📘 Guia Definitivo do BRHealth em Python](PYTHON_GUIDE.md): Manual completo, com exemplos.
    - [📋 API de Dados para Pesquisadores](BRHealth_API_Python_Ciencia_de_Dados.md): Consultas, conversões, qualidade dos dados e erros.
    - [📂 Scripts de Exemplo na pasta examples/](https://github.com/MarcelDevBr/brhealth/tree/main/examples): Códigos executáveis prontos para uso (Python e Rust).

???+ note "🏥 2. Bioestatística, Epidemiologia e Economia da Saúde"
    - [📐 Decisões Metodológicas e Referências](DECISOES_METODOLOGICAS.md): Regras de cálculo, fontes oficiais, conferências feitas e o que ainda falta conferir.
    - [📑 Manual Geral de Utilização e Métricas Científicas](USAGE_GUIDE.md): Formulações em LaTeX da Portaria MS/SAS nº 221/2008, ROI em saúde coletiva, APVP e padronização direta da OMS.
    - [💰 Estudo Analítico de Custos Hospitalares de CSAP](architecture/exemplo_analise_custos_csap.md): Campinas/SP em 2024, com dados reais do SIH conferidos no TabNet.
    - [🧬 Ontologias Médicas e Terminologias Clínicas](PYTHON_GUIDE.md#7-ontologias-médicas-farmácia-e-validação-biológica): Mapeamentos CID-9 $\to$ CID-10 $\to$ CID-11 $\to$ SNOMED-CT, SIGTAP e farmacologia ATC/RxNorm.

???+ note "🗺️ 3. Geoprocessamento e Harmonização Territorial"
    - [🏛️ Harmonização Territorial do IBGE](PYTHON_GUIDE.md#3-harmonização-e-validação-territorial-ibge): Validação por Luhn Módulo 10, conversão de 6 para 7 dígitos e reconciliação histórica (1970–2026).
    - [⬢ Grades Espaciais Discretas (Uber H3 & Google S2)](PYTHON_GUIDE.md#6-geoprocessamento-e-indexação-espacial-uber-h3--google-s2): Indexação de eventos de saúde para agregação territorial e detecção de hotspots.

???+ note "💾 4. Leitura dos Arquivos e Cache"
    - [📥 Leitura de `.dbc` e `.dbf`](DECISOES_METODOLOGICAS.md#2-leitura-dos-arquivos): conferência por CRC-32, acentos e valores ausentes.
    - [🗄️ Cache e proveniência](BRHealth_Objetos_API_Universal.md): prazo de 30 dias, limpeza e manifesto.

???+ note "🌐 5. Catálogo Federado de Fontes (27 Fontes)"
    - Conexão nativa com bases nacionais e globais:
      - **DATASUS**: SIM, SIH, SINASC, SINAN, SIA, CNES, SI-PNI, SISAB, SISVAN, SISCAN, BPS.
      - **IBGE**: Censo Demográfico, PNAD Contínua, POF, PENSE, MUNIC.
      - **Clima & Meio Ambiente**: INMET, BDQueimadas, PRODES, Siságua.
      - **Social**: MDS CadÚnico.
      - **Internacional**: WHO GHO, Copernicus ERA5, OpenAQ, PAHO PLISA, IHME GBD, WorldPop.
    - [🔌 Guia de Extensão de Novas Fontes (SPI)](EXTENDING_BRHEALTH.md): Como implementar novas fontes com a trait assíncrona `HealthDataSourceSPI`.

???+ note "🏛️ 6. Engenharia de Software, Arquitetura e Governança FAIR"
    - [🏗️ Software Design Document (SDD)](architecture/sdd_brhealth.md): Especificação completa da Arquitetura Hexagonal DOD, C Data Interface FFI e gestão de buffers.
    - [🔒 Governança de Dados e Conformidade com a LGPD](LGPD_GOVERNANCE.md): Enquadramento legal, cuidados ao publicar e ocultação de contagens pequenas.
    - [🌐 Linhagem Criptográfica FAIR (W3C PROV-O)](architecture/sdd_brhealth.md#manifesto-fair-e-grafo-w3c-prov-o): Geração de manifestos JSON-LD com hashes SHA-256 de dados brutos.
    - [🔄 CI/CD e Automação](CICD_AND_WORKFLOWS.md): Pipelines de testes automatizados e empacotamento.
    - [🏎️ Benchmarks](BENCHMARKS.md): tempos medidos e comparação com PySUS, healthbR e microdatasus.
    - [📚 Catálogo Técnico das 27 Bases](CATALOGO_BASES.md): Fichas técnicas completas (maturidade, cobertura, dicionários do SUS e exemplos em Python, R e linha de comando).
    - [Quando usar outra ferramenta](ALTERNATIVAS.md) e [o que vem a seguir](ROADMAP.md).

???+ note "🤖 7. Assistentes de IA (MCP)"
    - [🔌 Servidor MCP](ai/BRHEALTH_MCP_SPEC.md): como ligar o BRHealth a um assistente, as seis funções e o que ele não faz.
    - [🛡️ Segurança dos dados e limites da IA](ai/DATA_SAFETY_AND_GUARDRAILS.md): o que o BRHealth confere, o que não confere e o que revisar antes de publicar.

??? note "🗂️ 8. Registros Históricos"
    Guardam como o projeto foi planejado e feito. Não descrevem o estado atual.

    - [Visão inicial](architecture/ideia.md)
    - [Plano de melhorias de 2026](ROADMAP_MELHORIAS.md)
    - [Análise técnica da versão 0.1.0](BRHealth_Analise_Tecnica.md)
    - [Painel de status](STATUS_BOARD.md)
    - [Lacunas de implementação](architecture/backlog_pendencias_implementacao.md)
    - [Auditoria de qualidade](academic/QA_AUDIT_REPORT.md)
    - [Playbook do Antigravity](ai/ANTIGRAVITY_DEV_PLAYBOOK.md) e [catálogo de agentes](ai/AGENTES_INDEPENDENTES.md)
    - [Atividades dos agentes](logs/AGENT_ACTIVITY_LOG.md), [diário de pesquisa](academic/RESEARCH_LOG.md) e [lições do processo](academic/AGENTIC_FRAMEWORK_PLAYBOOK.md)

---

<div align="center">
  <sub>BRHealth • Aceleração Científica para a Saúde Pública Brasileira • Licenciado sob AGPLv3</sub>
</div>
