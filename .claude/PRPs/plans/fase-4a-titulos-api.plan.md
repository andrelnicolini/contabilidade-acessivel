# Plan: Fase 4A — Títulos, baixas e contabilidade visível (API)

## Summary
Contas a pagar e a receber no servidor: título avulso, parcelado e recorrente; baixa total ou parcial com juros, multa e desconto sugeridos e editáveis; cancelamento e estorno de baixa; e os relatórios que tornam a contabilidade visível (lançamento com partidas para o razonete, razão, balancete e aging). Tudo pela API, com testes. As telas Slint ficam na Fase 4B, sobre esta API pronta.

## User Story
Como usuário, quero lançar uma conta a pagar ou a receber uma vez só (mesmo parcelada ou mensal), dar baixa quando pagar e ver na hora o que isso gerou na contabilidade, para entender minha situação sem redigitar nada.

## Problem → Solution
Servidor só com cadastros e uma função interna de gravar lançamento → endpoints de títulos e baixas que geram os lançamentos automaticamente pelo crate `contabil`, mais razão, balancete e aging prontos para as telas.

## Metadata
- **Complexity**: Large
- **Source PRD**: `.claude/PRPs/prds/contas-a-pagar-rust.prd.md`
- **PRD Phase**: 4A — Pagar/receber + contabilidade visível (API)
- **Estimated Files**: ~12

---

## Decisões do autor (2026-12-13)

| Tema | Decisão |
|---|---|
| Divisão | Fase 4 vira **4A (API)** e **4B (telas)** |
| Parcelado | **Total na compra**: um reconhecimento pelo valor total na data da compra; N títulos (parcelas) com vencimentos mensais, todos ligados ao mesmo lançamento |
| Recorrente | **Gerar N meses na hora** (padrão 12, máximo 60): cada ocorrência é um título com reconhecimento próprio na sua competência (mês a mês). Valor de cada mês ajustável antes da baixa |
| Correções | **Cancelar título** (sem baixa ativa) e **estornar baixa** (título volta a ter saldo); ambos por lançamento inverso, visível no razão |
| Herdadas | Competência fixa; juros/multa sugeridos e editáveis; desconto comercial reduz a despesa/receita, financeiro vai para 4.2.1/5.2.2; centro de custo obrigatório no resultado |

---

## Regras contábeis (o que cada ação grava)

| Ação | Lançamento | Observação |
|---|---|---|
| Criar título a pagar | D despesa (bruto − desc. comercial) [cc] / C conta do título | `contabil::eventos::reconhecer_despesa` |
| Criar título a receber | D conta do título / C receita [cc] | `reconhecer_receita` |
| Parcelado em N | **1** lançamento pelo total; N títulos | parcela = total / N; os centavos que sobram vão na **1ª** parcela |
| Recorrente N meses | N lançamentos, cada um na data de competência do mês | vencimento e competência avançam 1 mês; dia 31 vira o último dia do mês |
| Baixa de pagamento | D título principal; D 5.2.1 encargos [cc]; C banco; C 4.2.1 desconto [cc] | `baixar_pagamento` |
| Baixa de recebimento | D banco; D 5.2.2 desconto [cc]; C título; C 4.2.2 juros [cc] | `baixar_recebimento` |
| Estornar baixa | Inverso exato do lançamento da baixa, na data do estorno | baixa fica marcada como estornada; saldo volta |
| Cancelar título | Inverso do reconhecimento **pelo valor do título**, na data do cancelamento | só sem baixa ativa; em parcelado, cancela só aquela parcela |
| Ajustar valor | Lançamento complementar pela diferença (para mais: reconhecimento; para menos: inverso) | só sem baixa ativa; muda `valor` do título |

Conta do título: padrão **2.1.1** (pagar) e **1.1.3** (receber); o usuário pode escolher outra analítica do mesmo grupo (ex.: 2.1.2 Cartão e empréstimos). Conta da baixa: qualquer conta analítica ativa sob **1.1.1** (dinheiro) ou **1.1.2** (bancos).

Situação do título (calculada, não gravada): `cancelado` > `pago` (saldo 0) > `parcial` (tem baixa ativa) > `vencido` (vencimento < hoje) > `aberto`. Saldo = valor − Σ principal das baixas não estornadas.

---

## UX Design
N/A: só API. As telas vêm na 4B. Os formatos de resposta já pensam nelas: o razão traz saldo acumulado por linha (razonete), e toda resposta de criação ou baixa traz os IDs dos lançamentos gerados ("veja o que isso gerou").

---

## Mandatory Reading

| Priority | File | Lines | Why |
|---|---|---|---|
| P0 | `contabil/src/eventos.rs` | all | `Reconhecimento`, `Baixa` e as 4 funções de evento; partidas de valor zero são descartadas |
| P0 | `contabil/src/encargos.rs` | all | `sugerir(saldo, vencimento, pagamento, taxas)`; `Taxas::default()` = 2% multa, 1% juros/mês |
| P0 | `server/src/lancamentos.rs` | all | `carregar_plano`, `gravar_lancamento` (valida tudo antes de gravar; audita) |
| P0 | `server/src/cadastros.rs` | all | Padrão de handler: `exigir_membro` → validar → `db.begin()` → gravar → `registrar` → commit |
| P1 | `server/src/erro.rs` | all | `ErroApi`, `Resultado`, `obrigatorio` |
| P1 | `server/tests/api.rs` | 1-80 | Helpers `req`, `logado`, `criar_entidade`, `lancar_despesa` |
| P1 | `server/migrations/0001_inicial.sql` | all | Tabelas `lancamentos`, `partidas`, triggers de imutabilidade |

## External Documentation

| Topic | Source | Key Takeaway |
|---|---|---|
| sqlx 0.9 | `Pool::begin_with("BEGIN IMMEDIATE")` (conferido no código do sqlx-core 0.9.1) | Trava de escrita desde o início da transação |
| time 0.3 | features `parsing`, `formatting`, `macros` | `Date::parse(s, format_description!("[year]-[month]-[day]"))`; `Date::Display` já sai `2026-12-13` |

```
KEY_INSIGHT: Baixa lê o saldo e grava na mesma transação; duas baixas ao mesmo tempo poderiam ler o mesmo saldo.
APPLIES_TO: Task 4
GOTCHA: Usar db.begin_with("BEGIN IMMEDIATE") nas escritas de títulos e baixas: o SQLite serializa a escrita desde o início.

KEY_INSIGHT: Estorno precisa do Lancamento original, mas no banco só existem partidas.
APPLIES_TO: Task 1 e 4
GOTCHA: carregar_lancamento remonta via Lancamento::novo (revalida tudo); estorno = Lancamento::estorno, que troca D↔C e passa de novo por Lancamento::novo.

KEY_INSIGHT: Datas vêm do JSON como texto.
APPLIES_TO: todas as tasks com data
GOTCHA: Receber String e converter com um helper `data(campo, &str) -> Resultado<Date>` que devolve 422 "data inválida em {campo}: use AAAA-MM-DD". Não usar o serde do time (evita mais uma feature e mensagens em inglês).

KEY_INSIGHT: Conta de resultado inativa ou sintética.
APPLIES_TO: Task 3
GOTCHA: Já coberto: Lancamento::novo recusa sintética, gravar_lancamento recusa inativa. Não duplicar a checagem.
```

---

## Patterns to Mirror
- **Handler** (`server/src/cadastros.rs`, `criar_centro`): `exigir_membro(&db, entidade, usuario.id)` primeiro; validações que devolvem 422 antes de abrir transação; `registrar(&mut tx, Some(entidade), Some(usuario.id), "criar", "tabela", id, &dados)` antes do `commit`.
- **Título de outra entidade**: buscar sempre `WHERE entidade_id = ? AND id = ?`; não achou → `ErroApi::NaoEncontrado`.
- **Respostas**: JSON com centavos inteiros (`"valor": 30000`) e datas `"AAAA-MM-DD"`.
- **Testes** (`server/tests/api.rs`): nome em português descrevendo a regra; um banco em memória por teste.
- **Regras puras** vão para `contabil` com teste unitário lá; o servidor só orquestra.

---

## Files to Change

| File | Action | Justification |
|---|---|---|
| `contabil/src/lancamento.rs` | UPDATE | `Lancamento::estorno(&self, plano, data) -> Result<Lancamento>` |
| `contabil/src/datas.rs` | CREATE | `somar_meses(data, n)` com dia limitado ao fim do mês |
| `contabil/src/parcelas.rs` | CREATE | `dividir(total, n) -> Vec<Centavos>` (sobra na 1ª) |
| `contabil/src/lib.rs` | UPDATE | Declarar e reexportar os novos módulos |
| `server/Cargo.toml` | UPDATE | `time` com `parsing`, `formatting`, `macros` |
| `server/migrations/0002_titulos.sql` | CREATE | Tabelas `titulos` e `baixas` |
| `server/src/titulos.rs` | CREATE | Criar (avulso/parcelado/recorrente), listar, detalhar, ajustar, cancelar, sugerir encargos, baixar, estornar baixa |
| `server/src/relatorios.rs` | CREATE | Lançamento (partidas), razão, balancete, aging |
| `server/src/lancamentos.rs` | UPDATE | `carregar_lancamento(conn, entidade, id) -> Lancamento` |
| `server/src/erro.rs` | UPDATE | Helper `data(campo, texto)` |
| `server/src/lib.rs` | UPDATE | Rotas novas |
| `server/tests/api.rs` | UPDATE | Testes de títulos, baixas, estornos e relatórios |

## NOT Building
- Telas (Fase 4B), DRE e fluxo de caixa (Fase 5), conciliação (Fase 6).
- Taxas de juros/multa configuráveis por entidade: usa `Taxas::default()`; o usuário edita o valor sugerido na baixa.
- Editar conta, centro de custo ou contato de um título já criado: cancelar e lançar de novo.
- Baixa em lote, adiantamentos, compensação entre pagar e receber.
- Paginação: listas limitadas a 500 itens por filtro de período. `shortcut:` documentado no código.

---

## Step-by-Step Tasks

### Task 1: Regras puras no `contabil`
- **IMPLEMENT**:
  - `datas::somar_meses(data: Date, meses: u32) -> Date`: mesmo dia no mês alvo, limitado ao último dia (31/01 + 1 = 28/02 ou 29/02).
  - `parcelas::dividir(total: Centavos, n: u32) -> Result<Vec<Centavos>, ErroContabil>`: n ≥ 1 e total > 0; parcela = total / n, sobra somada à 1ª; soma sempre igual ao total.
  - `Lancamento::estorno(&self, plano: &Plano, data: Date) -> Result<Lancamento, ErroContabil>`: mesmas partidas com lado trocado, histórico `"Estorno: {original}"`, passando por `Lancamento::novo`.
- **VALIDATE**: testes `dia_31_vira_fim_do_mes`, `fevereiro_bissexto`, `doze_meses_vira_o_ano`, `parcelas_somam_o_total_e_sobra_vai_na_primeira` (100,00 em 3 → 33,34 + 33,33 + 33,33), `zero_parcelas_e_recusado`, `estorno_inverte_lados_e_continua_balanceado`.

### Task 2: Schema
- **IMPLEMENT** `migrations/0002_titulos.sql` (STRICT):
  ```sql
  CREATE TABLE titulos (
    id INTEGER PRIMARY KEY, entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    tipo TEXT NOT NULL CHECK (tipo IN ('pagar','receber')),
    contato_id INTEGER REFERENCES contatos(id), descricao TEXT NOT NULL,
    conta_resultado TEXT NOT NULL, conta_titulo TEXT NOT NULL,
    centro_custo_id INTEGER NOT NULL REFERENCES centros_custo(id),
    competencia TEXT NOT NULL, vencimento TEXT NOT NULL,
    valor INTEGER NOT NULL CHECK (valor > 0),
    grupo INTEGER, parcela INTEGER NOT NULL DEFAULT 1, total_parcelas INTEGER NOT NULL DEFAULT 1,
    lancamento_id INTEGER NOT NULL REFERENCES lancamentos(id),
    cancelado_lancamento_id INTEGER REFERENCES lancamentos(id),
    criado_em TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY (entidade_id, conta_resultado) REFERENCES contas(entidade_id, codigo),
    FOREIGN KEY (entidade_id, conta_titulo) REFERENCES contas(entidade_id, codigo)) STRICT;
  CREATE INDEX titulos_por_vencimento ON titulos (entidade_id, tipo, vencimento);
  CREATE TABLE baixas (
    id INTEGER PRIMARY KEY, titulo_id INTEGER NOT NULL REFERENCES titulos(id),
    data TEXT NOT NULL, conta_pagamento TEXT NOT NULL,
    principal INTEGER NOT NULL CHECK (principal > 0),
    encargos INTEGER NOT NULL DEFAULT 0 CHECK (encargos >= 0),
    desconto INTEGER NOT NULL DEFAULT 0 CHECK (desconto >= 0),
    lancamento_id INTEGER NOT NULL REFERENCES lancamentos(id),
    estorno_lancamento_id INTEGER REFERENCES lancamentos(id),
    criado_em TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP) STRICT;
  CREATE INDEX baixas_por_titulo ON baixas (titulo_id);
  ```
  `grupo` = id do primeiro título do parcelamento/recorrência (para listar "parcela 3 de 10").
- **VALIDATE**: migração roda nos testes existentes (24 continuam passando).

### Task 3: Criar, listar, detalhar, ajustar e cancelar títulos
- **IMPLEMENT** (`titulos.rs`), rotas sob `/entidades/{id}/titulos`:
  - `POST` corpo:
    `{tipo, descricao, contato_id?, conta_resultado, conta_titulo?, centro_custo_id, competencia, vencimento, valor, desconto_comercial?, parcelas?, recorrente_meses?}`
    - `parcelas` e `recorrente_meses` são exclusivos (os dois → 422); `parcelas` 1..=120, `recorrente_meses` 1..=60.
    - Conta do resultado: grupo 5 para pagar, 4 para receber; conta do título: padrão 2.1.1/1.1.3, e se informada deve começar com `2.` (pagar) ou `1.1.3` (receber) → senão 422.
    - Contato e centro de custo devem ser da entidade e ativos → senão 422.
    - Transação `BEGIN IMMEDIATE`; `carregar_plano`; reconhecimento via `contabil`; `gravar_lancamento`; insere títulos; uma linha de auditoria por título.
    - Resposta 201: `{ "titulos": [{id, parcela, vencimento, valor}], "lancamentos": [ids] }`.
  - `GET ?tipo=&situacao=&de=&ate=` (filtro por vencimento; padrão: todos os abertos/vencidos/parciais) → lista com `saldo`, `situacao`, `contato` (nome), `parcela`, `total_parcelas`. `shortcut: LIMIT 500, paginar quando alguém passar disso`.
  - `GET /{t}` → título + baixas (com `estornada`) + IDs de todos os lançamentos ligados.
  - `PATCH /{t} {valor?, vencimento?, descricao?}`: valor só sem baixa ativa e não cancelado → lançamento complementar (data = competência do título); vencimento e descrição sem efeito contábil. Audita.
  - `POST /{t}/cancelamento {data}`: só sem baixa ativa e não cancelado → inverso pelo valor; grava `cancelado_lancamento_id`. Audita.
- **VALIDATE**: testes `titulo_a_pagar_gera_despesa_e_passivo`, `titulo_a_receber_gera_ativo_e_receita`, `desconto_comercial_reduz_o_valor`, `parcelado_gera_um_lancamento_e_n_titulos_com_sobra_na_primeira`, `recorrente_gera_um_lancamento_por_mes_com_vencimento_ajustado`, `parcelas_e_recorrencia_juntos_e_recusado`, `conta_de_resultado_do_grupo_errado_e_recusada`, `titulo_de_outra_entidade_da_404`, `ajustar_valor_gera_lancamento_complementar`, `cancelar_estorna_e_tira_da_lista_de_abertos`.

### Task 4: Baixas e estornos
- **IMPLEMENT**:
  - `GET /entidades/{id}/titulos/{t}/encargos?data=AAAA-MM-DD` → `{saldo, multa, juros, total, dias_atraso}` via `encargos::sugerir` (o que a tela mostra antes de confirmar).
  - `POST /entidades/{id}/titulos/{t}/baixas {data, conta_pagamento, principal?, encargos?, desconto?}`:
    - `principal` padrão = saldo; `encargos` padrão = sugestão do dia; `desconto` padrão 0.
    - Recusa (422): título cancelado ou pago; principal > saldo; desconto > principal; conta de pagamento fora de 1.1.1/1.1.2; data da baixa antes da competência.
    - `BEGIN IMMEDIATE`; evento `baixar_pagamento`/`baixar_recebimento`; `gravar_lancamento`; insere baixa; audita.
    - Resposta 201: `{id, lancamento_id, saldo_restante}`.
  - `POST /entidades/{id}/baixas/{b}/estorno {data}`: só se não estornada; `carregar_lancamento` + `estorno`; grava `estorno_lancamento_id`; audita. Resposta com o novo saldo do título.
- **VALIDATE**: testes `baixa_total_quita_o_titulo`, `baixa_parcial_deixa_saldo_e_situacao_parcial`, `baixa_maior_que_saldo_e_recusada`, `baixa_com_atraso_sugere_multa_e_juros` (R$ 1.000 com 30 dias: multa 20,00 + juros 10,00), `encargos_editados_pelo_usuario_prevalecem`, `desconto_financeiro_vai_para_4_2_1`, `recebimento_com_juros_vai_para_4_2_2`, `estornar_baixa_devolve_o_saldo`, `estornar_duas_vezes_e_recusado`, `cancelar_titulo_com_baixa_ativa_e_recusado`, e em todos: `lancamentos_desbalanceados` vazia.

### Task 5: Contabilidade visível
- **IMPLEMENT** (`relatorios.rs`), sob `/entidades/{id}`:
  - `GET /lancamentos/{l}` → `{id, data, historico, partidas: [{conta, nome_conta, lado: "debito"|"credito", valor, centro_custo}]}` (o razonete do "veja o que isso gerou").
  - `GET /razao?conta=&de=&ate=` → `{conta, nome, natureza, saldo_anterior, movimentos: [{data, lancamento_id, historico, debito, credito, saldo}], saldo_final}`. Conta sintética soma todas as filhas (prefixo `conta.`). Saldo com o sinal da natureza (devedora: D − C; credora: C − D).
  - `GET /balancete?ate=` → cada conta com movimento ou filhas com movimento: `{codigo, nome, nivel, analitica, debitos, creditos, saldo}`; sintéticas somam as filhas; rodapé `{total_debitos, total_creditos}` (iguais por construção; o teste confere).
  - `GET /aging?tipo=pagar|receber&data=` (padrão hoje) → faixas `a_vencer`, `1_30`, `31_60`, `61_90`, `mais_90` com total e itens `{titulo_id, contato, descricao, vencimento, dias, saldo}`; mais o total geral.
- **VALIDATE**: testes `razao_mostra_saldo_acumulado`, `razao_de_conta_sintetica_soma_as_filhas`, `balancete_fecha_debitos_iguais_a_creditos`, `balancete_ate_data_ignora_lancamentos_posteriores`, `aging_separa_por_faixa_de_atraso`, `lancamento_de_outra_entidade_da_404`.

### Task 6: Checagem final
- **VALIDATE**: comandos abaixo; manual: subir o servidor, criar título parcelado em 3x, pagar a 1ª parcela com atraso, conferir razão de 2.1.1 e balancete pelo navegador ou curl.
- Atualizar PRD (fase 4A `complete`) e as Notes deste plano.

---

## Testing Strategy

### Edge Cases Checklist
- [ ] Parcela de valor que não divide exato (sobra na 1ª)
- [ ] Recorrência começando dia 31 e passando por fevereiro
- [ ] Baixa no mesmo dia do vencimento: sem encargos
- [ ] Baixa parcial seguida de baixa do restante → `pago`
- [ ] Estorno de baixa de título já pago → volta para `parcial`/`aberto`
- [ ] Título, baixa ou lançamento de outra entidade → 404
- [ ] Data inválida (`2026-02-30`, `13/12/2026`) → 422 com mensagem em português
- [ ] Conta de pagamento inativa → 422 (já coberto por `gravar_lancamento`)

---

## Validation Commands

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p contabil --target wasm32-unknown-unknown
```
EXPECT: tudo passa; zero avisos; `contabil` segue compilando para wasm.

---

## Acceptance Criteria
- [ ] Todas as tasks concluídas e testes passando
- [ ] Nenhuma ação deixa `lancamentos_desbalanceados` com linhas
- [ ] Toda escrita auditada na mesma transação
- [ ] Nenhuma rota devolve dados de outra entidade
- [ ] PRD: fase 4A `complete`; fase 4B pronta para planejar

## Risks
| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| Razão e balancete lentos com muitos lançamentos | L | Telas lentas | Índice `partidas_por_conta` já existe; uso familiar fica em milhares de linhas |
| Regra de situação divergente entre lista e detalhe | M | Status errado na tela | Uma função só (`situacao`) usada pelos dois |
| Recorrente de 60 meses gera 60 lançamentos de uma vez | L | Razão poluído com o futuro | Razão e balancete filtram por data (`ate`); padrão hoje |

## Notes
- Confidence: 7/10. As regras contábeis já estão prontas e testadas no `contabil`; o trabalho é orquestrar e consultar.
- Fase 4B (telas Slint) será planejada depois desta, já com os formatos de resposta definidos aqui. Inclui as correções visuais pendentes da Fase 1 (safe area no Android, botão esticando, canvas pequeno no navegador).

### Resultado (2026-12-13)
- `cargo test --workspace`: 39 (contabil) + 44 (server/tests/api.rs, 20 novos) passando; clippy `-D warnings` limpo; `contabil` compila para wasm.
- Manual (servidor real, banco temporário): geladeira R$ 3.000 em 3x → 1 lançamento e 3 títulos; 1ª parcela paga com 15 dias de atraso → sugestão multa R$ 20,00 + juros R$ 5,00; razão de 2.1.1 com saldo 3.000 → 2.000; balancete fechando; aging com as parcelas 2 e 3 nas faixas 31–60 e 1–30.
- Desvios do plano:
  - `somar_meses` e `dividir` ficaram juntos em `contabil/src/parcelas.rs` (um módulo de calendário em vez de dois).
  - Em vez de `lancamento_id`/`cancelado_lancamento_id` em `titulos`, uma tabela `titulos_lancamentos (titulo_id, lancamento_id, motivo)` guarda tudo o que o título gerou (reconhecimento, ajuste, cancelamento, baixa, estorno) — é o que a tela "veja o que isso gerou" lê; `titulos.cancelado` virou um flag.
  - Encargos sugeridos na baixa são calculados sobre o valor pago (baixa parcial paga juros proporcionais).
- Limites conhecidos: estornar uma baixa cuja conta ou centro de custo foi inativado depois é recusado (reativar, estornar, inativar de novo); a lista de títulos corta em 500 antes do filtro de situação; "hoje" usa fuso fixo de Brasília; o app não impede caixa negativo (o razão mostra).

