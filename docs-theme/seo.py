# Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
# Licensed under the GNU Affero General Public License v3 (AGPLv3)
# or a commercial license agreement directly with the author.
"""Título e descrição que o Google mostra para cada página do site.

Ficam aqui, e não no topo de cada arquivo, para não virarem uma tabela quando
o Markdown é lido no GitHub.
"""

from pathlib import Path

# página: (título, descrição de até 170 caracteres)
PAGES = {
    "README.md": (
        "BRHealth: dados do DATASUS e do IBGE em Python e R",
        "Baixe e analise dados do DATASUS, do IBGE e de outras fontes de saúde em Python, R ou linha de comando: SIM, SIH, SINASC, SIA, CNES e SINAN. Gratuito e de código aberto.",
    ),
    "guias/baixar-dados-datasus-python.md": (
        "Como baixar dados do DATASUS em Python",
        "Passo a passo para baixar óbitos (SIM), internações (SIH) e nascimentos (SINASC) do DATASUS em Python, direto para pandas ou Polars, sem converter arquivos .dbc.",
    ),
    "guias/ler-arquivo-dbc.md": (
        "Como ler arquivos .dbc do DATASUS",
        "O que é o arquivo .dbc do DATASUS, como abrir em Python ou R, converter para CSV e resolver acentos trocados e arquivos corrompidos.",
    ),
    "guias/internacoes-sih-por-municipio.md": (
        "Internações do SUS por município (SIH) em Python",
        "Conte internações, valor pago e óbitos por município com os microdados do SIH/SUS em Python. Exemplo de asma em Campinas, com resultado igual ao TabNet.",
    ),
    "INSTALLATION.md": (
        "Instalar o BRHealth em Python, R e linha de comando",
        "Como instalar o BRHealth para usar dados do DATASUS e do IBGE em Python, R, linha de comando, C++ e Java, no Linux, macOS e Windows.",
    ),
    "MANUAL.md": (
        "Manual do BRHealth: dados do SUS em Python, R e terminal",
        "Manual completo: baixar dados do DATASUS e do IBGE, abrir .dbc, exportar para Excel, calcular internações evitáveis e mortalidade e citar a fonte.",
    ),
    "FUNCIONALIDADES.md": (
        "O que o BRHealth faz em Python, R e no terminal",
        "Lista completa de funções do BRHealth para dados do DATASUS e do IBGE, com o que existe em Python, R, terminal, assistentes de IA e Rust.",
    ),
    "FORMULAS.md": (
        "Fórmulas de epidemiologia com referência e LaTeX",
        "Taxa, prevalência, risco relativo, odds ratio, RMP, APVP e padronização por idade: equação em LaTeX, suposições, quando não usar e referência original.",
    ),
    "DESENVOLVEDORES.md": (
        "Dados do DATASUS em Rust, C++ e Java",
        "Como usar o BRHealth em sistemas Rust, C++ e Java para ler dados do DATASUS, classificar CSAP e validar municípios do IBGE.",
    ),
    "PYTHON_GUIDE.md": (
        "Guia completo de Python para DATASUS e IBGE",
        "Todas as funções do BRHealth em Python, com exemplos para Google Colab e Jupyter usando dados do DATASUS, do IBGE e de clima.",
    ),
    "DECISOES_METODOLOGICAS.md": (
        "Metodologia: regras de cálculo e conferência com o TabNet",
        "Regras de cálculo, referências oficiais e conferência com o TabNet para óbitos, internações, CSAP, APVP e taxas padronizadas.",
    ),
    "architecture/exemplo_analise_custos_csap.md": (
        "Internações evitáveis (CSAP) e seu custo em Campinas",
        "Exemplo com dados reais do SIH 2024: internações por condições sensíveis à atenção primária (Portaria 221/2008) e seu custo em Campinas, SP.",
    ),
    "CATALOGO_BASES.md": (
        "Bases de dados de saúde do Brasil: 28 fontes oficiais",
        "Catálogo de 28 bases de saúde: SIM, SIH, SINASC, SINAN, SIA, CNES, SISVAN, Censo, PNAD, INMET, OMS e outras, com anos disponíveis e limites.",
    ),
    "ALTERNATIVAS.md": (
        "PySUS, microdatasus, healthbR ou BRHealth: qual usar",
        "Comparação entre ferramentas para dados do DATASUS, como PySUS, microdatasus e healthbR, e quando escolher cada uma.",
    ),
    "BENCHMARKS.md": (
        "Desempenho: BRHealth, PySUS, microdatasus e healthbR",
        "Tempo para baixar e abrir internações do SIH com BRHealth, healthbR, microdatasus e PySUS, e como a medição foi feita.",
    ),
    "ai/BRHEALTH_MCP_SPEC.md": (
        "Servidor MCP para dados do DATASUS",
        "Ligue um assistente de IA aos dados do DATASUS por MCP: internações (SIH), óbitos (SIM) e nascimentos (SINASC) em totais, com fonte e SHA-256.",
    ),
    "ai/DATA_SAFETY_AND_GUARDRAILS.md": (
        "Segurança dos dados no servidor MCP",
        "Como o servidor MCP do BRHealth protege os dados: só totais, supressão de contagens pequenas e recusa de pedidos duvidosos.",
    ),
    "LGPD_GOVERNANCE.md": (
        "LGPD e microdados de saúde",
        "Cuidados com a LGPD ao usar microdados públicos de saúde do DATASUS com o BRHealth.",
    ),
}

# Registros internos antigos: continuam no site, mas fora dos buscadores.
NOT_INDEXED = {
    "historico/AGENTES_INDEPENDENTES.md",
    "historico/AGENTIC_FRAMEWORK_PLAYBOOK.md",
    "historico/AGENT_ACTIVITY_LOG.md",
    "historico/ANTIGRAVITY_DEV_PLAYBOOK.md",
    "historico/BRHealth_Analise_Tecnica.md",
    "historico/QA_AUDIT_REPORT.md",
    "historico/RESEARCH_LOG.md",
    "historico/ROADMAP_MELHORIAS.md",
    "historico/STATUS_BOARD.md",
    "historico/backlog_pendencias_implementacao.md",
    "historico/ideia.md",
}


# Endereço antigo -> página atual. Mantém vivos os links salvos e os do Google.
MOVED = {
    "PYTHON_QUICKSTART": "MANUAL.md",
    "USAGE_GUIDE": "MANUAL.md",
    "python_guide": "PYTHON_GUIDE.md",
    "BRHealth_API_Python_Ciencia_de_Dados": "PYTHON_GUIDE.md",
    "BRHealth_Analise_Tecnica": "historico/BRHealth_Analise_Tecnica.md",
    "ROADMAP_MELHORIAS": "historico/ROADMAP_MELHORIAS.md",
    "ROADMAP": "PLANEJAMENTO.md",
    "STATUS_BOARD": "historico/STATUS_BOARD.md",
    "academic/AGENTIC_FRAMEWORK_PLAYBOOK": "historico/AGENTIC_FRAMEWORK_PLAYBOOK.md",
    "academic/QA_AUDIT_REPORT": "historico/QA_AUDIT_REPORT.md",
    "academic/RESEARCH_LOG": "historico/RESEARCH_LOG.md",
    "ai/AGENTES_INDEPENDENTES": "historico/AGENTES_INDEPENDENTES.md",
    "ai/ANTIGRAVITY_DEV_PLAYBOOK": "historico/ANTIGRAVITY_DEV_PLAYBOOK.md",
    "architecture/backlog_pendencias_implementacao": "historico/backlog_pendencias_implementacao.md",
    "architecture/ideia": "historico/ideia.md",
    "logs/AGENT_ACTIVITY_LOG": "historico/AGENT_ACTIVITY_LOG.md",
}


def on_files(files, config):
    """Falha se uma página listada aqui foi renomeada ou apagada."""
    existing = {file.src_uri for file in files}
    missing = (PAGES.keys() | NOT_INDEXED | set(MOVED.values())) - existing
    if missing:
        raise ValueError(f"docs-theme/seo.py cita páginas que não existem: {sorted(missing)}")
    return files


def on_page_context(context, page, config, nav):
    source = page.file.src_uri
    if source in PAGES:
        page.meta["seo_title"], page.meta["description"] = PAGES[source]
    if source == "FUNCIONALIDADES.md":
        page.meta["hide"] = ["toc"]  # a tabela precisa da largura toda
    if source in NOT_INDEXED:
        page.meta["robots"] = "noindex"
    return context


def on_post_build(config):
    """Cria uma página de redirecionamento em cada endereço antigo."""
    for old, page in MOVED.items():
        url = f"{config['site_url']}{page.removesuffix('.md')}/"
        target = Path(config["site_dir"]) / old / "index.html"
        if target.exists():  # sistemas que não diferenciam maiúsculas
            continue
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(
            f'<!doctype html><html lang="pt-BR"><meta charset="utf-8"><title>Página movida</title>'
            f'<link rel="canonical" href="{url}"><meta http-equiv="refresh" content="0; url={url}">'
            f'<p>Esta página mudou para <a href="{url}">{url}</a>.</p></html>',
            encoding="utf-8",
        )
