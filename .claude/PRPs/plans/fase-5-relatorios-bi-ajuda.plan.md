# Plan: Fase 5 — Relatórios, tela inicial (BI) e ajuda

## Summary
Três relatórios novos no servidor (DRE do mês, fluxo de caixa realizado do mês e um resumo para a tela inicial) e, no app, uma primeira aba "Início" com 4 indicadores tocáveis, telas de DRE e fluxo de caixa com troca de mês por setas, um botão "?" que explica a tela atual e um glossário. Tudo lê o que as Fases 4A–4C já gravam (partidas, títulos, baixas); nenhuma tabela nova.

## User Story
Como pessoa sem formação contábil, quero abrir o app e ver em uma tela quanto tenho, o que vence nesta semana e se o mês está no azul, e tocar para entender o detalhe com explicações simples, para saber minha situação sem estudar contabilidade.

## Problem → Solution
App abre numa lista "A pagar"; não há DRE, fluxo de caixa nem explicação dos termos → app abre no "Início" com 4 números; cada um leva ao detalhe; DRE e fluxo na aba Contábil; "?" em toda tela e glossário.

## Metadata
- **Complexity**: Large (servidor + app, ~13 arquivos)
- **Source PRD**: `.claude/PRPs/prds/contas-a-pagar-rust.prd.md`
- **PRD Phase**: 5 — Relatórios + BI + ajuda
- **Estimated Files**: 13 (3 novos)

## Decisões do autor (2026-12-13)
| Pergunta | Escolha |
|---|---|
| Onde fica a tela inicial | Nova 1ª aba "Início"; o app abre nela. Celular com 5 abas de rótulo curto: Início, Pagar, Receber, Contábil, Mais |
| Indicadores | Saldo disponível; A pagar nos próximos 7 dias (com vencidos); Resultado do mês; A receber nos próximos 7 dias |
| Período do DRE e do fluxo | Por mês, com setas ← →; abre no mês atual |
| Textos do "?" e glossário | Claude rascunha num arquivo só (`app/src/ajuda.rs`); o autor revisa |

---

## UX Design

### Before
```
Entrar → entidade → [A pagar | A receber | Contábil | Mais]   (abre em A pagar)
Contábil: Balancete · Vencidos a pagar · Vencidos a receber
Nenhuma explicação de termo
```

### After
```
Entrar → entidade → [Início | Pagar | Receber | Contábil | Mais]   (abre em Início)

┌ Início ─────────────── Casa ┐
│ Saldo disponível   R$ 2.345 ›│ → Balancete
│ A pagar em 7 dias  R$ 1.150 ›│ → lista A pagar
│   2 vencidas (R$ 150)        │
│ Resultado de dez.  +R$ 845  ›│ → DRE do mês
│   "Sobrou" / "Faltou"        │
│ A receber em 7 dias R$ 0    ›│ → lista A receber
└──────────────────────── (?) ┘

Contábil: DRE do mês · Fluxo de caixa · Balancete · Vencidos a pagar · Vencidos a receber

┌ ← Voltar  DRE                ┐      ┌ ← Voltar  Fluxo de caixa ┐
│   ←  dezembro de 2026  →     │      │   ←  dezembro de 2026  → │
│ 4 Receitas         R$ 3.000  │      │ Saldo no início  R$ 500  │
│   4.1.1 Salário    R$ 3.000 ›│      │ Entradas                 │
│ 5 Despesas         R$ 2.155  │      │   Salário e renda R$3.000│
│   5.1.1 Moradia    R$ 1.100 ›│      │ Saídas                   │
│   ...                        │      │   Contas da casa  R$ 155 │
│ Resultado: sobrou  R$ 845    │      │ Saldo no fim   R$ 3.345  │
└──────────────────────────────┘      └──────────────────────────┘

(?) abre um painel: explicação da tela + botão "Glossário"
Mais → Glossário (lista de termos: Débito, Crédito, Razonete, Balancete, DRE, Competência...)
```

### Interaction Changes
| Touchpoint | Before | After | Notes |
|---|---|---|---|
| Depois de escolher entidade | Lista A pagar | Início | `abrir_aba("inicio")` |
| Abas | 4 | 5 (rótulos curtos no celular) | menu lateral mantém nomes longos |
| Toque em indicador | — | abre o detalhe | usa a pilha do Voltar da 4C |
| DRE: conta analítica | — | razão da conta no mês escolhido | razão com de/até do mês |
| "?" | — | painel com texto da tela atual | botão flutuante; some com teclado |
| Glossário | — | tela própria, a partir do "?" e de Mais | |

---

## Mandatory Reading
| Priority | File | Lines | Why |
|---|---|---|---|
| P0 | `server/src/relatorios.rs` | all | `assinado`, `devedora`, árvore do balancete, padrão de handler (`exigir_membro`, `data()`, `hoje()`) |
| P0 | `server/tests/api.rs` | 1-80, 699-740 | helpers `logado`, `criar_entidade`, `titulo_criado`, `baixar`; testes de balancete/aging |
| P0 | `app/src/contabilidade.rs` | all | padrão de tela de relatório no app (abrir com `daqui()`, carregar, montar modelo) |
| P0 | `app/src/lib.rs` | `Local`, `ir`, `daqui`, `abrir_aba`, `voltar`, `ligar` | navegação e pilha |
| P1 | `app/ui/contabilidade.slint` | all | `TelaBalancete` (recuo por nível), `FiltroData`, `Par` |
| P1 | `app/ui/app.slint` | abas e rotas | onde entram aba, rotas e o "?" |
| P1 | `server/migrations/0002_titulos.sql` | all | `titulos_lancamentos.motivo`, `baixas` |
| P2 | `contabil/src/plano.rs` | 1-130 | códigos: 1.1.1 dinheiro/caixa, 1.1.2(.NNN) bancos, 1.1.3 a receber, 4 receitas, 5 despesas |
| P2 | `app/src/formato.rs` | all | `data_para_tela`, `hoje`, moeda; onde entram helpers de mês |

## External Documentation
Nenhuma pesquisa externa: só padrões internos (Axum/sqlx/Slint já usados).

---

## Patterns to Mirror

### HANDLER (servidor)
```rust
// SOURCE: server/src/relatorios.rs (balancete)
pub async fn balancete(State(db): State<SqlitePool>, usuario: Usuario, Path(entidade): Path<i64>, Query(f): Query<Ate>)
    -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let ate = f.ate.as_deref().map(|d| data("até", d)).transpose()?.unwrap_or_else(hoje).to_string();
```

### SALDO PELA NATUREZA
```rust
// SOURCE: server/src/relatorios.rs:18
fn assinado(devedora: bool, debito: i64, credito: i64) -> i64 { if devedora { debito - credito } else { credito - debito } }
```

### ÁRVORE COM SINTÉTICAS (balancete)
Ordenar códigos numericamente (`split('.')` → `u32`), somar filhas por prefixo `"{codigo}."`, pular contas sem movimento, `nivel = pontos + 1`, `analitica = nenhuma outra começa com o prefixo`.

### TESTE DE API
```rust
// SOURCE: server/tests/api.rs:699
let (app, _, token) = logado().await;
let e = criar_entidade(&app, &token).await;
let t = titulo_criado(&app, &token, e, json!({})).await;
baixar(&app, &token, e, t, json!({ "data": "2026-02-19", "conta_pagamento": "1.1.1" })).await;
let (_, b) = req(&app, "GET", &format!("/entidades/{e}/balancete?ate=2026-12-31"), Some(&token), None).await;
```

### TELA DE RELATÓRIO NO APP
```rust
// SOURCE: app/src/contabilidade.rs
// abrir: daqui(); preencher filtros padrão; carregar_x();
// carregar_x: api::get(&caminho, |v| { monta o modelo; ir("x"); });
```

---

## Files to Change
| File | Action | Justification |
|---|---|---|
| `server/src/relatorios.rs` | UPDATE | `dre`, `fluxo_caixa`, `resumo` + helper de mês |
| `server/src/lib.rs` | UPDATE | 3 rotas |
| `server/tests/api.rs` | UPDATE | testes dos 3 endpoints |
| `app/src/formato.rs` | UPDATE | `mes_somar`, `mes_por_extenso` + testes |
| `app/src/inicio.rs` | CREATE | resumo/indicadores da aba Início |
| `app/src/contabilidade.rs` | UPDATE | DRE, fluxo, razão com período |
| `app/src/ajuda.rs` | CREATE | textos do "?" por tela + glossário + teste de cobertura |
| `app/src/lib.rs` | UPDATE | módulos, aba "inicio", abrir no Início, voltar, ligar |
| `app/ui/estado.slint` | UPDATE | structs/propriedades/callbacks novos |
| `app/ui/inicio.slint` | UPDATE | `TelaInicio`; "Glossário" em Mais |
| `app/ui/contabilidade.slint` | UPDATE | `TelaDre`, `TelaFluxo`, `SeletorMes`; itens novos no menu Contábil |
| `app/ui/ajuda.slint` | CREATE | painel do "?" e `TelaGlossario` |
| `app/ui/app.slint` | UPDATE | 5ª aba, rotas, botão "?" e painel |

## NOT Building
- Fluxo de caixa **previsto** (é "Should" no PRD; fica para depois).
- DRE por centro de custo, comparação entre meses, gráficos.
- Filtro de período livre no DRE/fluxo (decidido: só mês).
- Indicadores configuráveis, cache de resumo, notificações.
- Trilhas de aprendizado/módulos de conhecimento (são "Could").

---

## Step-by-Step Tasks

### Task 1: Endpoint DRE
- **ACTION**: `GET /entidades/{id}/dre?mes=AAAA-MM` em `relatorios.rs`; rota em `lib.rs`.
- **IMPLEMENT**:
  - `struct Mes { mes: Option<String> }`; helper `fn periodo(mes: Option<&str>) -> Resultado<(Date, Date)>` (1º e último dia; padrão: mês de `hoje()`; inválido → `ErroApi::Invalido("mês deve ser AAAA-MM")`). Último dia = 1º do mês seguinte − 1 dia.
  - Partidas de contas `4` e `5` (e filhas) com `l.data BETWEEN de AND ate`, agrupadas por conta (mesma SQL do balancete + filtro de data e de grupo).
  - Árvore igual ao balancete, só de 4 e 5; `valor` = `assinado(devedora, d, c)` (receita credora, despesa devedora).
  - Resposta: `{ mes, de, ate, contas:[{codigo,nome,nivel,analitica,valor}], receitas, despesas, resultado }` com `resultado = receitas - despesas`.
- **MIRROR**: HANDLER, ÁRVORE, SALDO PELA NATUREZA. Extrair a montagem da árvore do balancete numa função compartilhada se ficar idêntica (sem mudar a resposta do balancete).
- **GOTCHA**: cancelamento e ajuste já geram lançamentos inversos/complementares → entram sozinhos. Valor negativo é possível: mostrar com sinal.
- **VALIDATE**: teste `dre_do_mes_usa_competencia` — despesa de fevereiro 1.000 + baixa com juros 30 em fevereiro; receita em março: `dre?mes=2026-02` → despesas 103.000, receitas 0, resultado −103.000; `mes=2026-03` → receitas 100.000; `mes=2026-13` → 400.

### Task 2: Endpoint fluxo de caixa realizado
- **ACTION**: `GET /entidades/{id}/fluxo-caixa?mes=AAAA-MM`.
- **IMPLEMENT**:
  - Contas de caixa = `1.1.1` e `1.1.2` com filhas (`conta = '1.1.1' OR conta = '1.1.2' OR conta LIKE '1.1.2.%'`) — não usar `1.1` inteiro, porque `1.1.3` é a receber.
  - `saldo_inicial` = soma D−C dessas contas com `l.data < de`.
  - Por lançamento do mês: `delta = D−C` nessas contas (ignorar delta 0 = transferência entre caixas).
  - Categoria: se o lançamento está em `titulos_lancamentos` com motivo `baixa`/`estorno`, nome da `conta_resultado` do título (JOIN `contas`); senão `"Outros movimentos"`.
  - Somar por categoria com sinal; separar em `entradas` (soma > 0) e `saidas` (soma < 0, valor positivo), cada `[{categoria, valor}]` ordenado por valor desc; `total_entradas`, `total_saidas`, `saldo_final = saldo_inicial + entradas - saidas`.
- **GOTCHA**: estorno de baixa gera delta oposto na mesma categoria — por isso somar por categoria antes de separar.
- **VALIDATE**: teste `fluxo_de_caixa_soma_baixas_por_categoria` — pagar 1.030 (com juros) em fev, receber 1.000 em fev: entradas `[Vendas e serviços: 100.000]`, saídas `[Aluguel: 103.000]`, `saldo_final = saldo_inicial - 3.000`; mês sem movimento → saldo_inicial = saldo_final.

### Task 3: Endpoint resumo
- **ACTION**: `GET /entidades/{id}/resumo?data=AAAA-MM-DD` (padrão hoje).
- **IMPLEMENT**:
  - `saldo_disponivel`: D−C das contas de caixa até `data` (mesma regra da Task 2).
  - `pagar` e `receber`: de `titulos_em_aberto(tipo)` com `vencimento <= data + 7` → `{ total, quantidade, vencidos_total, vencidos_quantidade }` (vencido = `vencimento < data`).
  - `resultado_mes`: mesmo cálculo do DRE para o mês de `data` (reaproveitar a função da Task 1 que devolve receitas/despesas).
  - Resposta: `{ data, mes, saldo_disponivel, pagar:{...}, receber:{...}, resultado_mes }`.
- **VALIDATE**: teste `resumo_da_tela_inicial` com data fixa: título vencido + um em 5 dias + um em 20 dias → pagar soma só os dois primeiros, `vencidos_quantidade` 1; saldo e resultado conferem com fluxo e DRE. Incluir as 3 rotas no teste `nao_membro_recebe_404_em_todas_as_rotas`.

### Task 4: Helpers de mês no app
- **ACTION**: `formato.rs`: `pub fn mes_somar(mes: &str, n: i32) -> String` ("2026-01", −1 → "2025-12") e `pub fn mes_por_extenso(mes) -> String` ("2026-12" → "dezembro de 2026"); mês atual a partir de `hoje()`.
- **VALIDATE**: teste `meses` cobrindo virada de ano nos dois sentidos e nome.

### Task 5: Aba Início
- **ACTION**: `app/src/inicio.rs` + `TelaInicio` em `inicio.slint`; aba "inicio" primeira em `app.slint` (lateral "Início", celular "Início"); rótulos do celular ficam `Início, Pagar, Receber, Contábil, Mais`.
- **IMPLEMENT**:
  - `estado.slint`: `struct Indicador { titulo, valor, detalhe: string, alerta: bool, acao: string }`; `in property <[Indicador]> indicadores`; `callback abrir-indicador(string)`.
  - `inicio::carregar()` → GET `/resumo` → 4 indicadores. Detalhe: "2 vencidas (R$ 150,00)" com `alerta` quando há vencidos; resultado: "Sobrou" / "Faltou" e `alerta` quando negativo.
  - Ações: `saldo` → balancete; `pagar`/`receber` → lista do tipo; `resultado` → DRE do mês atual.
  - `lib.rs`: depois de escolher a entidade, `abrir_aba("inicio")`; `abrir_aba` trata "inicio" → `inicio::carregar()`; `voltar()` com pilha vazia na aba inicio → Início.
- **GOTCHA**: indicadores que levam à lista devem usar `daqui()` e carregar a lista sem `abrir_aba` (que limpa a pilha), para o Voltar retornar ao Início; a aba destacada continua "Início".
- **VALIDATE**: no celular, Início cabe sem rolagem (critério do PRD) e as 5 abas cabem.

### Task 6: Telas DRE e fluxo de caixa
- **ACTION**: `contabilidade.rs` + `contabilidade.slint`.
- **IMPLEMENT**:
  - `SeletorMes`: botões ← e → e o nome do mês no meio; `callback mudar(int)`.
  - Estado: `dre-mes` (AAAA-MM), `dre-mes-nome`, `dre-contas: [ContaBalancete]` (reusar struct; `saldo` = valor formatado), `dre-receitas`, `dre-despesas`, `dre-resultado`, `dre-sobrou: bool`; `fluxo-mes`, `fluxo-mes-nome`, `fluxo-inicial`, `fluxo-final`, `fluxo-entradas`/`fluxo-saidas` (`[{nome, valor}]`), totais.
  - Menu Contábil: "DRE do mês — Sobrou ou faltou?" e "Fluxo de caixa — Por onde o dinheiro entrou e saiu" antes de Balancete.
  - DRE: conta analítica → razão da conta no mês (`de` = 1º dia, `ate` = último dia); o `abrir-razao` atual usa 1º do mês até hoje, então criar variante com período.
- **VALIDATE**: ← → trocam o mês e recarregam; Voltar do razão volta ao DRE no mesmo mês.

### Task 7: "?" e glossário
- **ACTION**: `app/src/ajuda.rs`, `app/ui/ajuda.slint`, `app.slint`.
- **IMPLEMENT**:
  - `pub fn texto(tela: &str) -> &'static str` com match para todas as telas listadas no comentário de `estado.slint` (login, entidades, inicio, lista, detalhe, nova, baixa, razonete, contabilidade, balancete, razao, vencidos, dre, fluxo, mais, cadastros, cadastro, editar-titulo, glossario); `_ =>` texto genérico.
  - `pub const GLOSSARIO: &[(&str, &str)]`: Ativo, Passivo, Patrimônio, Receita, Despesa, Débito, Crédito, Partida dobrada, Lançamento, Razonete, Razão, Balancete, DRE, Fluxo de caixa, Competência, Centro de custo, Conta sintética/analítica, Juros e multa, Desconto, Estorno, Vencidos (aging), Saldo. Frases curtas, exemplos domésticos (conta de luz, salário).
  - Estado: `ajuda-aberta: bool`, `ajuda-texto: string`, `callback abrir-ajuda()`, `glossario: [Termo{nome, texto}]`, `callback abrir-glossario()`.
  - `app.slint`: botão redondo "?" flutuante no canto inferior direito, acima das abas, escondido no login e com teclado aberto; painel sobreposto (fundo escurecido, toque fora fecha) com o texto e botões "Glossário" e "Fechar". "Glossário" também em Mais. Glossário é tela (`ir("glossario")`, com Voltar).
- **GOTCHA**: o botão não pode cobrir "Salvar"/último item: espaço extra no fim das telas roláveis; validar no celular. Acessibilidade: `accessible-role: button; accessible-label: "Ajuda desta tela"`.
- **VALIDATE**: teste `toda_tela_tem_ajuda` — lista de telas repetida no teste: nenhuma cai no texto genérico; glossário sem termo repetido.

### Task 8: Fechamento
- Atualizar o comentário de telas em `estado.slint`, o PRD (Fase 5 → complete ao final) e este plano com "Resultado".

---

## Testing Strategy

### Unit Tests
| Test | Input | Expected Output | Edge Case? |
|---|---|---|---|
| `dre_do_mes_usa_competencia` | despesa fev + juros, receita mar | fev: −103.000; mar: +100.000 | mês inválido → 400 |
| `fluxo_de_caixa_soma_baixas_por_categoria` | baixa a pagar e a receber | entradas/saídas por categoria; saldos fecham | mês sem movimento |
| `resumo_da_tela_inicial` | vencido, 5 dias, 20 dias | só ≤ 7 dias; 1 vencido | sem títulos → zeros |
| `meses` | "2026-01" −1, "2026-12" +1 | "2025-12", "2027-01", "dezembro de 2026" | virada de ano |
| `toda_tela_tem_ajuda` | lista de telas | nenhum texto genérico | glossário sem repetidos |

### Edge Cases Checklist
- [ ] Mês sem movimento (DRE mostra "Nada lançado neste mês"; fluxo mostra saldo inicial = final)
- [ ] Resultado negativo ("Faltou", cor de alerta)
- [ ] Entidade PJ (1.1 Circulante inclui 1.1.3: não entra no caixa)
- [ ] Conta bancária com subconta 1.1.2.NNN entra no caixa
- [ ] Estorno de baixa no fluxo
- [ ] Usuário não membro → 404 nos 3 endpoints

---

## Validation Commands
```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
wasm-pack build app --dev --target web --out-dir web/pkg
API_URL=http://192.168.1.23:3000 cargo apk build -p app --lib
```
EXPECT: tudo verde; APK instala.

### Manual Validation
- [ ] Navegador: entrar → Início com 4 números; cada toque abre o detalhe e Voltar volta ao Início.
- [ ] DRE: ← → trocam o mês; conta → razão do mês → Voltar.
- [ ] Fluxo de caixa: saldo inicial + entradas − saídas = saldo final = saldo disponível do Início (mês atual).
- [ ] "?" em várias telas mostra o texto certo; Glossário abre do "?" e de Mais.
- [ ] Celular: 5 abas cabem; Início sem rolagem; "?" não cobre botões; some com teclado.

## Acceptance Criteria
- [ ] Tasks 1–8 concluídas; testes e clippy limpos
- [ ] Início cabe numa tela de celular sem rolagem
- [ ] Todo termo contábil usado nas telas está no glossário

## Risks
| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| 5 abas não cabem no celular | M | M | Rótulos curtos; se ainda apertar, fonte menor só na barra |
| Botão "?" cobre conteúdo | M | M | Espaço extra no fim das telas; testar no celular |
| Categoria do fluxo para lançamento sem título | L | L | "Outros movimentos"; a conciliação (Fase 6) vai criar esses casos |
| Textos de ajuda imprecisos | M | M | Arquivo único para o autor revisar |

## Notes
- Fases 5 e 6 são independentes; a 6 (OFX/CSV e migração do JSON) pode ser planejada depois desta.
- O resumo é um endpoint só, para a tela inicial abrir com uma requisição.

## Resultado (2026-12-14)
- Servidor: `dre`, `fluxo_caixa`, `resumo` em `relatorios.rs`; a árvore do balancete virou `contas_ordenadas` + `movimentos` + `arvore`, compartilhadas (resposta do balancete igual). 3 testes novos + as 3 rotas no teste de não membro (47 testes).
- App: `inicio.rs`, `ajuda.rs` (textos e glossário para o autor revisar; teste de cobertura), DRE e fluxo em `contabilidade.rs`, `formato::{mes_somar, mes_por_extenso, mes_atual}` com teste.
- Navegador (banco temporário com nov/dez): Início R$ 4.920 / R$ 1.150 (2 contas, 1 vencida) / R$ 1.670 sobrou / R$ 0; DRE dez e nov com setas; categoria → razão de 01/11 a 30/11 → Voltar mantém novembro → Voltar volta ao Início; fluxo dez 2.000 + 3.000 − 80 = 4.920 = saldo do Início; "?" com o texto da tela; Glossário pelo "?" e Voltar.
- Desvios do plano: o "?" não flutua sobre o conteúdo (cobria o último item em tela estreita): fica no fim da barra de abas do celular e como "? Ajuda desta tela" no menu lateral. Indicadores de pagar/receber levam à própria aba (não empilham o Início). Títulos encurtados para "A pagar em 7 dias" / "A receber em 7 dias". Erro do servidor para mês inválido é 422 (padrão do projeto), não 400.
- Celular: não testado (o autor pulou). A emulação estreita do navegador mostrou as 5 abas + "?" apertadas em 360 px; conferir no aparelho na próxima vez.
