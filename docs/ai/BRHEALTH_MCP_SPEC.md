<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Servidor MCP do BRHealth

O MCP (*Model Context Protocol*) permite que um assistente de IA chame funções do BRHealth. O cálculo é feito em Rust e volta pronto: o modelo escolhe a função e os parâmetros, mas não faz a conta.

> [!NOTE]
> **Uma função lê dados; as outras cinco, não**
>
> `query_health_data` baixa os arquivos do DATASUS e devolve **só totais**: nenhum registro de paciente vai para o assistente. Hoje cobre internações (SIH), óbitos (SIM) e nascimentos (SINASC).
>
> As outras classificam códigos e fazem contas **com os números que o assistente informar**. O recibo mostra a diferença: `"inputs_verified"` é `true` na consulta e `false` nas demais.

## 1. Como iniciar

| Modo | Comando | Para quem |
|---|---|---|
| Local | `brhealth mcp --stdio` | Claude Desktop, Antigravity e outros programas no seu computador |
| HTTP | `brhealth mcp --http 127.0.0.1:8080` | BRHealth Studio no navegador ou um servidor seu |

Configuração de um cliente local:

```json
{
  "mcpServers": {
    "brhealth": {
      "command": "brhealth",
      "args": ["mcp", "--stdio"]
    }
  }
}
```

O modo HTTP atende nestes endereços:

| Endereço | Conteúdo |
|---|---|
| `GET /` | BRHealth Studio, a interface no navegador |
| `POST /mcp` | Chamadas MCP em JSON-RPC |
| `GET /api/v1/health` | Situação do servidor |
| `GET /receipt/{id}` | Recibo de um cálculo, em HTML |

> [!CAUTION]
> **Sem senha e sem limite de uso**
>
> O modo HTTP não tem autenticação, HTTPS nem limite de requisições, e qualquer pessoa com acesso pode mandar o servidor baixar arquivos grandes. Ele faz uma consulta por vez. Use `127.0.0.1` no próprio computador. Para abrir na internet, coloque-o atrás de um proxy com HTTPS, autenticação e limite de acesso. O projeto não mantém um servidor público.

Clientes que só aceitam endereços HTTPS, como os assistentes na web, precisam dessa hospedagem. Não testamos a conexão com cada um deles.

## 2. As seis funções

Todas aceitam `lang` (`pt`, `en` ou `es`) e `explain_mode` (`concise` ou `didactic`, que acrescenta o passo a passo e o código equivalente).

### `query_health_data`
Conta internações, óbitos ou nascidos vivos de uma UF ou município em um ano.

```json
{ "dataset": "admissions", "municipality": "Campinas", "year": 2024, "cid10": "J45-J46" }
```

| Campinas/SP (3509502) — 2024 | Internações | CSAP | Óbitos | Dias | Valor pago |
|---|---:|---:|---:|---:|---:|
| Total | 533 | 533 | 2 | 2.090 | R$ 646.590,07 |

| Parâmetro | Uso |
|---|---|
| `dataset` | `admissions` (SIH), `deaths` (SIM) ou `births` (SINASC). Obrigatório |
| `year` | Ano do arquivo. Obrigatório |
| `uf`, `municipality` | Um dos dois. O município de residência aceita nome ou código, conferido na [lista do IBGE](https://servicodados.ibge.gov.br/api/docs/localidades) |
| `month` | Só internações: um mês de processamento |
| `cid10` | Códigos ou intervalos: `J45`, `J45-J46`, `I10,I11` |
| `csap_only` | Só internações: apenas condições sensíveis à atenção primária |
| `sex`, `age_min`, `age_max` | Óbitos e nascimentos. Nos nascimentos, a idade é a da mãe |
| `maternal_only` | Só óbitos maternos |
| `group_by` | `month`, `municipality`, `cause`, `chapter`, `csap_group`, `sex`, `age_band`, `race` ou `delivery_type` |
| `limit` | Maiores grupos a mostrar, até 100 (padrão: 20). O resto é somado em "Demais" |

Antes de usar o número:

- **Internações são por hospital da UF.** Moradores internados em outro estado não entram. O TabNet por residência os inclui: em Campinas, 2024, são 60.450 lá e 60.242 aqui. A diferença pesa mais em cidades de divisa.
- **O ano das internações é o do processamento da conta.** Com `group_by: "month"`, aparecem também meses do ano anterior.
- **Óbitos e nascimentos são por residência**, onde quer que tenham ocorrido.
- **Ano incompleto, dado preliminar e cópia antiga** aparecem na resposta.
- **A primeira consulta pode demorar.** Um ano de internações de São Paulo são 12 arquivos e levou cerca de 1 minuto no nosso teste. Se o assistente desistir de esperar, pergunte de novo: o que já foi baixado por completo fica no cache.
- **Pedido duvidoso é recusado.** Nome de cidade repetido, filtro que a base não tem ou parâmetro desconhecido geram `DATA_UNAVAILABLE`, e não um total sem o filtro.

### `list_sources`
Lista as 27 bases do catálogo, com cobertura e órgão. Filtro opcional `category`: `clinical`, `vital`, `socio`, `climate`, `infrastructure`, `financial` ou `global`.

### `resolve_municipality`
Confere um código IBGE de 6 ou 7 dígitos, completa o dígito verificador e converte códigos extintos. Recebe código; para consultar pelo nome, use `query_health_data`. Também confere o formato de CNS, CNES, CBO, CRM e COREN; formato válido não prova que o registro existe.

```json
{ "ibge_code": "350950" }
```

### `classify_csap`
Diz se um código da CID-10 é condição sensível à atenção primária, pela Portaria SAS/MS 221/2008. Informa também o capítulo, a compatibilidade com sexo e idade e os códigos correspondentes em outras classificações.

```json
{ "cid10": "J45", "sex": "F", "age_years": 32 }
```

### `compute_epidemiological_report`

| `indicator` | Calcula | Precisa de |
|---|---|---|
| `apvp` | Anos potenciais de vida perdidos | `ages` (idade de cada óbito); `population` é opcional e acrescenta a taxa |
| `standardized_mortality` | Mortalidade padronizada pela população padrão da OMS, com IC 95% | `observed_deaths_by_age` e `local_pop_by_age`, com 18 faixas: 0–4 até 85 ou mais |
| `primary_care_roi` | Retorno estimado do investimento em atenção primária | `avoidable_cost_brl`, `investment_brl` e `attributable_fraction` |

`attributable_fraction` é a parte do custo evitável que se supõe evitada pelo investimento. É uma **premissa do analista**, sem valor padrão: cite a fonte e teste outros valores.

```json
{
  "indicator": "primary_care_roi",
  "avoidable_cost_brl": 1000000,
  "investment_brl": 200000,
  "attributable_fraction": 0.4
}
```

### `check_data_quality`
Avalia os totais informados e avisa sobre menos de 20 eventos, mais de 10% de causas mal definidas, mais de 15% de valores ausentes, ano preliminar e comparação de taxas brutas.

## 3. O que vem na resposta

| Campo | Conteúdo |
|---|---|
| `status` | `OK` ou `DATA_UNAVAILABLE` |
| `result` | Os valores calculados |
| `verified_markdown_table` | Tabela pronta, para o assistente copiar sem alterar |
| `plain_explanation` | Explicação em linguagem simples |
| `guardrails` | Alertas metodológicos |
| `verification_receipt` | Identificador, SHA-256 do resultado e endereço do recibo |

Se falta um dado, a resposta é `DATA_UNAVAILABLE`, com a instrução de não estimar. O servidor não consegue obrigar o modelo a obedecer: **confira no recibo qualquer número que vá publicar**. Os últimos 1.024 recibos ficam na memória e somem quando o servidor para.

## 4. Privacidade

No modo HTTP, contagens de 1 a 4 eventos são ocultadas. Quando o total permitiria descobrir uma delas por subtração, outra linha também é ocultada. Isso vale dentro de cada resposta: quem cruzar várias consultas, ou baixar os arquivos públicos do DATASUS, ainda pode chegar ao número. No modo local, as contagens aparecem.

A consulta grava os microdados no cache do computador que roda o servidor (`~/.brhealth/cache`). Em máquina compartilhada, apague-os ao terminar com `brhealth clean-cache`.

 Em qualquer um dos modos, o que você escreve na conversa vai para o fornecedor do assistente: **não cole dados de pacientes**. Veja [Governança e LGPD](../LGPD_GOVERNANCE.md).

## 5. O que ainda não existe

- consulta às outras 24 bases;
- taxas por habitante na própria consulta e total do país em uma só pergunta;
- sexo e idade nas internações, que o BRHealth ainda não extrai do SIH;
- busca de CID-10 por termo clínico;
- exportação em Excel ou de pacote para artigo.
