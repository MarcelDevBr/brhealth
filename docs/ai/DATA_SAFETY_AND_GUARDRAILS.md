<!--
Copyright (c) 2024-2026 Marcel <MarcelDevBr> and BRHealth Contributors.
Licensed under the GNU Affero General Public License v3 (AGPLv3)
or a commercial license agreement directly with the author.
-->

# Segurança dos dados e limites da IA

Em saúde pública, um dado inventado é pior do que nenhum. Esta página diz o que o BRHealth faz para evitar isso e, com a mesma clareza, **o que ele não faz**. As regras de cálculo e as fontes oficiais estão em [Decisões Metodológicas](../DECISOES_METODOLOGICAS.md).

## 1. Na leitura dos dados

| Regra | Como funciona |
|---|---|
| Ausente continua ausente | Campo vazio, ignorado ou inválido vira `null`, nunca um valor padrão |
| Falha é erro | Arquivo inexistente, página HTML no lugar do dado ou layout desconhecido interrompem a consulta |
| Arquivo corrompido é recusado | O CRC-32 de cada `.dbc` é conferido antes da leitura |
| Coluna que sumiu é erro | Mudança de layout não vira coluna vazia |
| Ano fora da cobertura é erro | A mensagem informa os anos publicados |
| Dado preliminar é avisado | O uso aparece na tela e no manifesto |

O manifesto W3C PROV-O registra o endereço, o SHA-256 e a data de cada arquivo baixado. Ele não é assinado: mostra se o arquivo mudou, não quem o gerou.

## 2. Na análise

O relatório de qualidade avisa sobre:

| Alerta | Limite |
|---|---|
| Poucos eventos | Menos de 20 |
| Valores ausentes | Mais de 15% numa coluna |
| Causas mal definidas (CID-10 R00–R99) | Mais de 10% |
| Taxas brutas comparadas entre populações | Quando informado |
| Ano preliminar | Quando informado |
| Inconsistência entre sexo, idade e causa | Quando informada |

Em Python, `lote.quality_report()` avalia sozinho só o **número de linhas e os valores ausentes**. Os demais alertas dependem de dados que você informa, por exemplo na função `check_data_quality` do servidor MCP.

**O BRHealth não faz por você:**

- remover ou marcar registros inconsistentes, como alta antes da internação ou causa incompatível com o sexo;
- corrigir sub-registro de óbitos ou redistribuir causas mal definidas;
- conferir se um código IBGE com dígito verificador correto pertence a um município existente;
- dizer se a sua comparação faz sentido.

## 3. No uso com assistentes de IA

O [servidor MCP](BRHEALTH_MCP_SPEC.md) reduz o risco de número inventado, mas não o elimina:

1. **A conta é do Rust.** O modelo recebe o valor pronto e uma tabela para copiar.
2. **As funções têm parâmetros definidos.** Não há SQL livre.
3. **Falta de dado gera recusa.** A resposta é `DATA_UNAVAILABLE`, com a instrução de não estimar.
4. **Cada cálculo tem um recibo**, gerado sem passar pelo modelo.
5. **Resultados observacionais trazem o aviso** de que associação não é causa.

Dois riscos continuam:

- **Números de entrada errados.** Só `query_health_data` lê os dados da fonte. Nas outras funções, se o assistente informar um total inventado, a conta sairá certa sobre um número falso. O recibo diz isso em `"inputs_verified": false`.
- **Resposta alterada no texto.** O modelo pode copiar errado ou ignorar a recusa.

Por isso, **antes de publicar**, confira o recibo e extraia os totais de entrada com o BRHealth ou o TabNet.

## 4. Privacidade

- **Modo HTTP:** contagens de 1 a 4 eventos são ocultadas. Totais e subtotais podem permitir a dedução do valor oculto; revise a tabela inteira antes de divulgar.
- **Python, R e linha de comando:** nada é ocultado. Os microdados são públicos e sem nome, mas ainda permitem identificar pessoas em municípios pequenos.
- **Dados de pacientes:** não os envie a assistentes de IA externos.

Veja [Governança e LGPD](../LGPD_GOVERNANCE.md).

## 5. Para quem contribui

Toda fonte ou função nova precisa de:

- [ ] teste mostrando que campo ausente resulta em `null`;
- [ ] teste mostrando que arquivo inválido ou ano inexistente resulta em erro;
- [ ] download por `context.transport`, para entrar no manifesto;
- [ ] total conferido com o arquivo bruto ou com uma tabela oficial;
- [ ] premissas sem valor padrão escondido.
