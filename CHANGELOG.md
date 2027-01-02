# Histórico de Mudanças — BRHealth

Todas as alterações notáveis no projeto **BRHealth** serão documentadas neste arquivo.

O formato é baseado em [Keep a Changelog](https://keepachangelog.com/pt-BR/1.0.0/) e este projeto adere ao [Semantic Versioning](https://semver.org/lang/pt-BR/).

## [Não lançado]

O método e as referências de cada regra estão em [docs/DECISOES_METODOLOGICAS.md](docs/DECISOES_METODOLOGICAS.md), com a lista de resultados que precisam ser refeitos.

### Mudanças incompatíveis
- **Scripts:** saem `clean_cache.*` (use `brhealth clean-cache`), `test_sources.*` (use `cargo test -p brhealth-core --test sources`) e as versões `.sh` e `.ps1` de `run_all_tests`.
- **Colunas:** o que falta na origem é nulo. Antes havia códigos fictícios (`R99`, `Z00`, `U`, `0000000`).
- **SIA e CNES:** o mês é obrigatório.
- **Censo:** `median_household_income_brl`, que era sempre nula, deu lugar a `mean_income_per_capita_brl` e `median_income_per_capita_brl`.
- **Proporções** de CSAP e de custo evitável: sempre de 0 a 1.
- **`reconcile_historical_ibge_code`:** sem o parâmetro `reference_year`.
- **Junção espacial:** devolve todas as correspondências, com sufixo `_right` nas colunas repetidas.
- **S2:** os identificadores mudaram e agora são os do Google.
- **Moran:** exige 4 áreas; `MORAN_RANDOM_TOLERANCE` deu lugar a `MORAN_SIGNIFICANCE_LEVEL`, e o resultado traz `z_score` e `p_value`.
- **Padronização por idade:** faixa com população zero é erro.
- **TUSS:** `TussGroup` tem novas variantes (`OtherHealthProfessionals`, `DailyRatesAndFees`, `Medications`, `Unassigned`).
- **FHIR:** `Condition` e `Procedure` exigem o CNS do paciente para gerar o JSON; saem as constantes `RNDS_*_PROFILE`.
- **R:** `fetch_source()` devolve um `data.frame`.
- **Rust:** `domain::catalog` virou `sources::catalog`; saem `SourceHealthChecker`, `HealthReport`, `SourceHealthEntry` e `SourceStatus` (use `brhealth status`).
- **Rust:** `domain::application` virou `application`; saem `ResilientTransport`, `LocalCachePort` e `MemoryCache`; `sha256_raw_payload` é opcional; Arrow 60 e PyO3 0.30.
- **Java:** requer Java 22 ou mais novo e usa `libbrhealth_ffi`; o crate `brhealth-jni` foi unido ao `brhealth-ffi`. ROI com entrada inválida é `NaN`, não 0.
- **ROI:** a fração atribuível é obrigatória na linha de comando (`--attributable-fraction`) e no MCP. Antes, sem aviso, valia 50%.
- **Fontes declarativas (YAML):** conteúdo que não é Arrow IPC, coluna ausente, tipo diferente ou marcador sem valor no endereço geram erro. Antes resultavam em tabela vazia.
- **Python:** saem `__dlpack__` e `__dlpack_device__`, que sempre falhavam. Para o PyTorch, use `to_polars().select(...).to_torch()`.
- **MCP (Rust):** sai a constante `MAX_SUPPORTED_YEAR`; `dispatch_tool` e `handle_jsonrpc_request` são assíncronas; `McpServerState` e `ToolExecutionContext` têm o campo `data`.
- **CID-9 → CID-10:** 571, E810, E950, E960 e E965 devolvem nulo, porque se dividem em várias categorias.
- **IHME:** `age_group_id` passa de 8 para 16 bits.
- **Cache:** formato novo. A primeira consulta de cada base baixa de novo.

### Adicionado
- **Integridade das fontes:** `brhealth status` compara cada amostra com um retrato guardado e mostra `MUDOU` quando uma coluna some, fica vazia ou com um único valor, ou quando faltam linhas. `--save-reference` grava um retrato novo.
- **Planejamento:** [docs/PLANEJAMENTO.md](docs/PLANEJAMENTO.md) reúne andamento, próximos passos e especificações.
- **Tabela por município e ano:** `municipal_table()` em Python e R junta população, internações, CSAP e cobertura da atenção primária. Traz a taxa com intervalo e a razão padronizada por sexo e idade, igual à do R nos 295 municípios de Santa Catarina.
- **Leitos e renda na tabela municipal:** leitos de internação e de UTI (média dos 12 meses), leitos do SUS por mil habitantes, conforme o indicador E.3 da RIPSA, e renda domiciliar per capita do Censo 2022. Leitos de internação iguais aos do TabNet nos 295 municípios de Santa Catarina em 2023.
- **Limites para o usuário:** a seção 9.5 do Manual reúne o que os números não mostram e o que fazer em cada caso.
- **CNES:** colunas `total_inpatient_beds` e `total_inpatient_beds_sus`. Hospital que só aparece no arquivo de leitos entra no resultado, para nenhum leito sumir do total.
- **Censo 2022:** renda domiciliar per capita média e mediana por município.
- **População por município, sexo e idade:** nova base `datasus.popsvs`, de 2000 em diante. É a 28ª base.
- **SIH com sexo, idade e raça/cor:** colunas `sex`, `age_years` e `race_ethnicity`, também como filtro e grupo na consulta do MCP. Iguais ao TabNet nas internações por asma de Campinas, 2024.
- **Medidas epidemiológicas em Python e R:** taxa, proporção, razão de taxas, risco relativo, odds ratio, diferença de riscos, frações atribuíveis e taxa padronizada, todas com intervalo de confiança e conferidas com o R em 109 casos. RMP, excesso de mortalidade, semana epidemiológica, I de Moran e taxas suavizadas, que só existiam em Rust, também chegaram às duas linguagens.
- **Fórmulas e rastro:** `formula()` em Python e `formula_info()` em R devolvem equação em LaTeX, suposições, quando não usar e referências. Cada resultado traz os valores de entrada e a versão do programa. Veja [docs/FORMULAS.md](docs/FORMULAS.md).
- **Links do site:** os botões da página inicial abriam erro 404. Os endereços antigos da documentação agora levam à página atual, e `check_markdown.py` confere também os links para o site e para o repositório.
- **README e guia do MCP:** cada exemplo mostra o resultado real; o guia traz uma conversa completa com o assistente e o que dá para perguntar.
- **Agentes de IA:** `AGENTS.md` atualizado e quatro skills por tarefa, lidas pelo Claude Code e por outros programas. Substituem as seis skills e seis regras da fase inicial, que repetiam o `AGENTS.md` e citavam recursos que não existem mais.
- **Arquivos locais:** `read_dbc()` em Python e R e `brhealth convert` na linha de comando abrem um `.dbc` ou `.dbf` que já está no computador, com todas as colunas originais. Em Rust, `infrastructure::storage::local_table::read_local_table`.
- **Guias:** como baixar dados do DATASUS em Python, ler arquivos `.dbc` e contar internações por município.
- **Buscadores:** título e descrição próprios nas páginas principais (`docs-theme/seo.py`), links do projeto no PyPI e registros internos antigos fora do índice.
- **MCP:** `query_health_data` conta internações, óbitos e nascidos vivos direto dos arquivos do DATASUS e devolve só totais, com o SHA-256 de cada arquivo.
- **Rust:** `domain::analytics::aggregate` (contagens) e `domain::transforms::municipalities` (nomes oficiais do IBGE).
- `brhealth status` e `scripts/check_sources.py`, que baixam e leem uma amostra real de cada fonte.
- Leitura real de SINAN, SI-PNI, SISAB, SISCAN, SISVAN, BPS, Censo, PNAD, PeNSE, POF, MUNIC, CadÚnico, INMET, BDQueimadas, PRODES, SISAGUA, ERA5, WorldPop, PLISA e OpenAQ. O IHME lê o arquivo exportado pelo usuário.
- `scripts/check_docs.py`, que executa os exemplos em Python da documentação.
- Filtros na linha de comando: `brhealth fetch -f NOME=VALOR`.
- Validade do cache (30 dias), ajustável por `max_cache_days` no Python.
- Exportação do manifesto em PROV-O (`.jsonld`).
- Interface C e C++: `brhealth_fetch_source_month`, para as fontes que exigem o mês.
- **SIH:** coluna `aih_type`. O tipo 5 é a continuação de uma internação longa; exclua-o para contar internações como o TabNet.
- **SIA:** coluna `quantity_approved`, a quantidade que corresponde ao valor pago.
- **IHME:** coluna `risk_factor`.
- Teste do pacote R no macOS, no CI.
- `engine.cache.files()` no Python e `cached_files()` no R, para abrir o cache no Polars, DuckDB ou Arrow sem carregá-lo inteiro.
- Andamento do download, quando o programa roda num terminal.
- Teste semanal de todas as fontes no GitHub (`fontes.yml`).
- Páginas [Quando usar outra ferramenta](docs/ALTERNATIVAS.md) e [Planejamento e andamento](docs/PLANEJAMENTO.md).
- `examples/nova_fonte.rs`, um exemplo compilado de como acrescentar uma fonte.
- Pacote R com `fetch_source()` e `provenance()`, testado no CI.

### Desempenho
- **Arquivos `.dbc`:** lidos em blocos. No SIA de São Paulo de dezembro de 2011 (4,5 milhões de linhas), o pico de memória caiu de 2,4 GB para 0,75 GB, com o mesmo resultado.

### Corrigido
- **SISAGUA com `row_limit`:** os coliformes e a *E. coli* vinham vazios. Agora a leitura vai até o fim do arquivo para completar cada amostra. Sem `row_limit`, já estava certo.
- **Dicionário de raça/cor do SIH:** trocava parda e amarela, porque usava os códigos do SIM. No SIH, 3 é parda e 4 é amarela.
- **Documentação:** fórmulas, avisos, menus e links internos que apareciam quebrados no GitHub ou no site. `scripts/check_markdown.py` confere isso em cada pull request.
- **Cache em Python, R e C:** era lido, mas nunca gravado, e cada consulta baixava tudo de novo. Agora a cópia é gravada, compactada e conferida pelo SHA-256 antes do uso.
- **CSAP igual à Portaria SAS/MS 221/2008.** Entram A15, A16, A17.1 a A17.9, A18, A19.2, I00 a I02, B50 a B54 e B77; saem O15, O20.0 e O60; A51 a A53 passam do grupo 19 para o 1. `is_csap` do SIH é sempre calculado.
- **Datas** de SIM, SINASC, SIH e SIA, que vinham como 1970, e **óbitos** do SIH, que vinham zerados.
- **SIM:** óbito materno pela regra da razão de mortalidade materna; idade ignorada é nula.
- **SIH:** sem mês, lê o ano todo; antes trazia só janeiro. Acentos corretos (CP850).
- **SIA:** valor aprovado no lugar do apresentado; lê os meses divididos em partes.
- **CNES:** leitos de UTI somados da tabela de leitos.
- **Arquivos `.dbc` corrompidos** são recusados pelo CRC-32.
- **Municípios extintos:** 60 códigos de Goiás para o Tocantins e Pinto Bandeira, pela tabela oficial.
- **População padrão da OMS:** 85+ passa de 0,60% para 0,635%, e os pesos somam 1.
- **Moran:** só declara padrão espacial com p < 0,05.
- **CID-11:** A90, B20, C50, E40, I50, O00 e O14, pelo mapa da OMS de 2026-01.
- **Causas restritas por sexo:** listas completas da CID-10, Volume 2.
- **TUSS:** significado dos prefixos 5, 6, 7 e 9; aceita materiais de 9 dígitos.
- **ERA5:** a temperatura é a da reanálise. O Open-Meteo a ajustava pela altitude, com diferença de até 0,8 °C.
- **IHME:** valores atribuídos a um fator de risco pareciam o total da causa, porque o fator era descartado.
- **SNOMED CT:** códigos de I10 (59621000), I21 (57054005) e C61 (399068003).
- **CID-9 ↔ CID-10:** entram 011, 491 e 496; X85 corresponde a E962.
- **RxNorm:** insulina NPH (253181) e beclometasona (1347).
- **FHIR:** recusa datas inexistentes e não declara mais perfis da RNDS que não cumpre.
- **Proveniência:** o manifesto cita todos os arquivos, com o hash dos bytes recebidos.
- **Python:** `engine.ambulatory.fetch()` sempre falhava para o SIA.
- **Cache:** a segunda leitura trazia só 1.024 linhas; `clean-cache` só apaga o que o BRHealth gravou.
- **Amputações (SIGTAP):** `is_amputation_procedure` marcava hernioplastias (`0407…`) e ignorava as amputações (`0408…`). `is_dialysis_procedure` agora cobre as sessões de hemodiálise e de diálise peritoneal. Saem as constantes `PROCEDIMENTO_*`.
- **Python:** `to_polars()` funciona no Polars 2, em que devolvia uma coluna única.
- **C e C++:** a consulta devolvia só o primeiro lote de linhas.
- **Ano final das fontes:** acompanha o ano corrente. Estava fixo em 2026, e dados de 2027 seriam recusados.
- **Documentação:** guia de extensão, servidor MCP e segurança dos dados descreviam funções que não existem; foram reescritos a partir do código.
- Textos acentuados no lugar de códigos não derrubam mais o programa.

- **Documentação:** o caso de Campinas trazia números e projeções sem fonte. Agora usa dados reais do SIH, conferidos com o TabNet, e é refeito por `examples/csap_campinas_sih.py`.

### Segurança
- Dependências atualizadas: de 23 vulnerabilidades conhecidas para nenhuma (`cargo audit`).
- O site da documentação não carrega mais script de `polyfill.io`.
- MCP remoto: alertas e médias não revelam contagens suprimidas.
- O espelho de dados valida as entradas antes de usá-las no shell.

### Documentação
- **Documentação reorganizada:** README mais curto e voltado a quem usa; [Manual do Usuário](docs/MANUAL.md) completo, por tarefa, em Python, R e terminal; [lista de funcionalidades](docs/FUNCIONALIDADES.md) por interface; e página para [Rust, C++ e Java](docs/DESENVOLVEDORES.md). O guia rápido e a página da API foram unidos ao manual e à referência de Python, e os registros antigos foram para `docs/historico/`.
- **Correções na documentação:** o Rust mínimo é 1.89, não 1.85; ainda não há executável pronto para baixar; e o esquema do SIH na página de arquitetura traz as colunas reais.
- **Tipos do Python (`.pyi`):** acrescentados `evaluate_csap`, `max_cache_days` e `fetch_reanalysis`, e corrigidos os parâmetros dos acessores.

## [0.1.0] - 2026-09-11

### Adicionado
- Versão inicial do motor analítico colunar **BRHealth** em Rust 2024 sob arquitetura Hexagonal DOD.
- Suporte a 26 fontes de dados de saúde e determinantes sociais (DATASUS SIM, SINASC, SIH-SUS, SIAB/SISAB, CadÚnico, Censo IBGE, Copernicus ERA5).
- Descompressor nativo 100% Rust PKWARE Blast para arquivos `.dbc` do DATASUS.
- Decodificador colunar DBF para Apache Arrow Zero-Copy (`RecordBatch`).
- Mapeamento e harmonização territorial de códigos municipais do IBGE (Luhn Módulo 10 DV) de 1970 a 2026.
- Classificação analítica de Causas de Internações Sensíveis à Atenção Primária (CSAP — Portaria MS/SAS nº 221/2008).
- Cálculo de Anos Potenciais de Vida Perdidos (APVP / YLL) e ROI da Atenção Primária.
- Suporte a indexação espacial discreta Uber H3 e Google S2 Geometry.
- Geração de manifestos de proveniência auditáveis W3C PROV-O com hash SHA-256.
- Bindings Python via PyO3 e exportação Zero-Copy para Polars, PyArrow, Pandas e PyTorch via DLPack.
- **Normalização Transparente de IDs de Fonte**: O `SourceRegistry` aceita tanto notação com ponto (`datasus.sih`) quanto com underscore (`datasus_sih`), facilitando a migração e reduzindo erros de primeiro uso.
- **Mensagens de Erro Enriquecidas com Sugestões**: `SourceRegistry::get` calcula distância Levenshtein e sugere a fonte mais próxima quando um ID inválido é informado (ex: *"Você quis dizer 'datasus.sih'?"*), além de listar todas as fontes registradas.
- **Exceções Tipadas em Python via PyO3**: Introduzidas as exceções `BRHealthError`, `SourceNotFoundError`, `TransportError` e `ValidationError` no pacote Python `brhealth`.
- **Diagnóstico de Ambiente Python**: Adicionada a função `brhealth.check_environment()` para verificar a presença de `pyarrow`, `polars`, `pandas` e `torch`.
- **Captura Segura de Panics FFI**: Rotina `safe_catch_panic` integrada para capturar panics Rust em chamadas FFI e convertê-los em exceções Python sem abortar o processo Python/Jupyter/Colab.
- **Documentação de Governança LGPD**: Criado o documento `docs/LGPD_GOVERNANCE.md` com salvaguardas e diretrizes de proteção de dados sensíveis de saúde.
- **Arquivos de Governança de Projeto**: Adicionados `SECURITY.md`, `CONTRIBUTING.md` e `.github/dependabot.yml`.
- **CI/CD Multi-SO & Sanity**: Matriz de testes Linux, macOS e Windows, verificação de símbolos empacotados e auditoria com `cargo audit`.

### Corrigido
- **Perfil de Release FFI**: Removida a flag `panic = "abort"` do `Cargo.toml` raiz para permitir desbobinamento de pilha (*unwinding*) em bindings FFI (Python/Java).
- **Docstrings e Exemplos CLI/README**: Atualizados os comandos de exemplo para utilizar a notação canônica de fontes com ponto (`datasus.sih`).
