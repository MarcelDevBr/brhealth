<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Servidor MCP do BRHealth

O MCP (*Model Context Protocol*) permite que um assistente de IA chame funções do BRHealth. O cálculo é feito em Rust e volta pronto: o modelo escolhe a função e os parâmetros, mas não faz a conta.

!!! warning "O servidor não busca dados do DATASUS"
    Ele classifica códigos e calcula indicadores **com os números que o assistente informar**. Não consulta o SIM, o SIH nem outra base. Para extrair dados, use [Python, R ou a linha de comando](../USAGE_GUIDE.md) e leve os totais ao assistente.

    O recibo de cada cálculo confirma a conta, não a origem dos números: por isso traz `"inputs_verified": false`.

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

!!! danger "Sem senha e sem limite de uso"
    O modo HTTP não tem autenticação, HTTPS nem limite de requisições. Use `127.0.0.1` no próprio computador. Para abrir na internet, coloque-o atrás de um proxy com HTTPS, autenticação e limite de acesso. O projeto não mantém um servidor público.

Clientes que só aceitam endereços HTTPS, como os assistentes na web, precisam dessa hospedagem. Não testamos a conexão com cada um deles.

## 2. As cinco funções

Todas aceitam `lang` (`pt`, `en` ou `es`) e `explain_mode` (`concise` ou `didactic`, que acrescenta o passo a passo e o código equivalente).

### `list_sources`
Lista as 27 bases do catálogo, com cobertura e órgão. Filtro opcional `category`: `clinical`, `vital`, `socio`, `climate`, `infrastructure`, `financial` ou `global`.

### `resolve_municipality`
Confere um código IBGE de 6 ou 7 dígitos, completa o dígito verificador e converte códigos extintos. **Recebe código, não nome de cidade.** Também confere o formato de CNS, CNES, CBO, CRM e COREN; formato válido não prova que o registro existe.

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

No modo HTTP, contagens de 1 a 4 eventos são ocultadas. No modo local, aparecem. Em qualquer um dos modos, o que você escreve na conversa vai para o fornecedor do assistente: **não cole dados de pacientes**. Veja [Governança e LGPD](../LGPD_GOVERNANCE.md).

## 5. O que ainda não existe

- consulta às bases pelo assistente;
- busca de município por nome e de CID-10 por termo clínico;
- exportação em Excel ou de pacote para artigo.
