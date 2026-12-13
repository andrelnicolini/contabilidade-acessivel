# Plan: Fase 4C — Telas de contabilidade e cadastros (Slint)

## Summary
Telas para o que a API da 4A já entrega e a 4B não mostra: balancete com toque para o razão, vencidos por faixa de atraso (aging), cadastros completos (fornecedores e clientes, contas bancárias, categorias do plano de contas, centros de custo) com editar e inativar, e edição do título (descrição, vencimento e valor, com o ajuste contábil visível). **Nenhuma mudança no servidor.**

## User Story
Como pessoa que usa o app no dia a dia, quero ver o balancete, o razão de cada conta e o que está vencido, e arrumar os cadastros sem digitar tudo de novo, para entender minha situação e corrigir erros sem apagar histórico.

## Problem → Solution
Na 4B só dá para lançar, pagar e ver o razonete de um lançamento; cadastro só se cria (rápido, no formulário) e título não se edita → aba **Contabilidade** com balancete, razão e vencidos; **Mais** com os quatro cadastros (lista, criar, editar, inativar/reativar); botão **Editar** no detalhe do título.

## Metadata
- **Complexity**: Large (só cliente; API pronta)
- **Source PRD**: `.claude/PRPs/prds/contas-a-pagar-rust.prd.md`
- **PRD Phase**: 4C — Telas de contabilidade e cadastros
- **Estimated Files**: 10 (2 novos .slint, 2 novos .rs, 6 alterados)

## Decisões do autor (2026-12-13)
| Pergunta | Escolha |
|---|---|
| Navegação | Nova aba **Contabilidade**: A pagar · A receber · Contabilidade · Mais |
| Aging | Tela própria "Vencidos" na Contabilidade, alternando a pagar / a receber |
| Plano de contas | Criar categoria (código gerado sozinho), renomear, inativar; grupos do topo e contas do app ficam travados (a API já recusa) |

---

## UX Design

### Antes
```
[A pagar] [A receber] [Mais]
Mais: Trocar de entidade · Sair
Detalhe do título: Pagar · Cancelar conta
```

### Depois (celular)
```
[A pagar] [A receber] [Contabilidade] [Mais]

Contabilidade                     Balancete  (até [13/12/2026])
  Balancete              ›          1 Ativo                 R$ 1.200,00
  Vencidos a pagar       ›            1.1 Disponível        R$ 1.200,00
  Vencidos a receber     ›              1.1.1 Dinheiro      R$   350,00 ›
                                    ...
                                    Débitos R$ X = Créditos R$ X

Razão: Dinheiro (1.1.1)            Vencidos a pagar   (em [13/12/2026])
  de [01/12/2026] até [13/12/2026]   A vencer    R$ 300,00   (2)  ›
  Saldo anterior      R$ 500,00      1 a 30 dias R$ 150,00   (1)  ›
  05/12 Pagamento: Luz  -150,00      31 a 60     R$   0,00
        saldo 350,00          ›      ...
  Saldo final         R$ 350,00      Total       R$ 450,00
  (toque no movimento → razonete)    (toque na faixa → títulos; título → detalhe)

Mais                               Fornecedores e clientes        [+ Novo]
  Fornecedores e clientes  ›         [ ] Mostrar inativos
  Contas bancárias         ›         Copel                       ›
  Categorias               ›         Padaria do João (inativo)   ›
  Centros de custo         ›
  Trocar de entidade               Editar: Copel
  Sair                               Nome / CPF ou CNPJ / E-mail / Telefone / Pix
                                     [Salvar]  [Inativar | Reativar]

Detalhe do título: [Pagar] [Editar] [Cancelar conta]
Editar conta: Descrição / Vencimento / Valor (travado se já tem pagamento,
  com o aviso "estorne o pagamento antes de mudar o valor") → Salvar
  → mudou o valor? abre o razonete do ajuste ("Luz (ajuste de valor)")
```

### Interaction Changes
| Touchpoint | Antes | Depois | Notes |
|---|---|---|---|
| Abas | 3 | 4 (Contabilidade) | Menu lateral no largo ganha o mesmo item |
| Balancete | — | Lista com recuo por `nivel`; só analíticas são tocáveis (→ razão) | A API já omite contas sem movimento |
| Razão | — | Período de/até; movimento → razonete do lançamento | Voltar do razonete volta ao razão |
| Vencidos | — | 5 faixas com total e quantidade; faixa expande os títulos; título → detalhe | Voltar do detalhe volta aos vencidos |
| Cadastros | só criação rápida | lista + novo + editar + inativar/reativar | "Excluir" não existe: inativar |
| Categorias | — | contas de 4 e 5 com recuo; "+ categoria" nos grupos de 2º nível (4.1, 5.1, 5.2…) | código = próximo irmão livre |
| Título | só pagar/cancelar | Editar descrição, vencimento, valor | valor muda via lançamento de ajuste |

---

## Mandatory Reading
| Priority | File | Lines | Why |
|---|---|---|---|
| P0 | `app/src/lib.rs` | 41-116, 185-347, 520-547 | helpers (`local`, `ui`, `modelo`, `textos`, `s`, `n`, `lista`, `ent`, `ir`), padrão de tela, `voltar`, `ligar` |
| P0 | `app/ui/estado.slint` | all | o `global Estado` que toda tela lê e chama |
| P0 | `app/ui/app.slint` | all | abas, menu lateral, roteamento por `Estado.tela`, teclado/área segura |
| P0 | `server/src/relatorios.rs` | all | formatos de `/razao`, `/balancete`, `/aging`, `/lancamentos/{id}` |
| P0 | `server/src/cadastros.rs` | 24-160, 231-430 | campos de PATCH (`nome`, `ativo`; contato também `documento`, `email`, `telefone`, `chave_pix`), `?inativos=true`, regras de subconta |
| P1 | `server/src/titulos.rs` | 404-460 | `PATCH /titulos/{id}` `{valor, vencimento, descricao}` e o lançamento de ajuste |
| P1 | `app/ui/titulos.slint`, `app/ui/comum.slint`, `app/ui/formularios.slint` | all | `Cabecalho`, `Campo`, `LinhaTocavel`, `Selo`, `ListaComNovo`, ScrollView com `content-width` |
| P2 | `contabil/src/plano.rs` | 60-130 | planos padrão (PF e empresa) e os códigos |

## External Documentation
Nenhuma pesquisa nova: os mesmos recursos do Slint 1.19 da 4B (ListView, ScrollView, ComboBox, CheckBox, LineEdit). Árvore = lista plana com recuo `nivel * 16px` (Slint não tem TreeView).

---

## Patterns to Mirror

### TELA (Rust): buscar → preencher Estado → `ir(tela)`
// SOURCE: app/src/lib.rs `abrir_titulo` / `carregar_titulos`
```rust
api::get(&ent(&format!("/titulos/{id}")), move |t| {
    ui(|e| { e.set_titulo(resumo(&t)); /* ... */ });
    ir("detalhe");
});
```

### ERRO
`api.rs` já mostra o `{"erro"}` do servidor no banner e trata 401/sem rede; a continuação só roda no sucesso. Validação local (data, valor) usa `mostrar_erro("...")` antes de chamar a API, como `salvar_conta`.

### TELA (Slint)
// SOURCE: app/ui/titulos.slint `TelaDetalhe`
`Cabecalho { texto: ...; }` + `ScrollView { content-width: self.visible-width; VerticalLayout { ... } }` + `LinhaTocavel` para itens tocáveis.

### TESTE
// SOURCE: app/src/formato.rs `#[cfg(test)]` — funções puras com asserts curtos.

---

## Files to Change
| File | Action | Justification |
|---|---|---|
| `app/ui/estado.slint` | UPDATE | structs `ContaBalancete`, `Movimento`, `Faixa`, `ItemCadastro`, `Campos`; propriedades e callbacks novos |
| `app/ui/contabilidade.slint` | CREATE | `TelaContabilidade` (menu), `TelaBalancete`, `TelaRazao`, `TelaVencidos` |
| `app/ui/cadastros.slint` | CREATE | `TelaCadastros` (lista do tipo escolhido), `TelaEditarCadastro`, `TelaEditarTitulo` |
| `app/ui/app.slint` | UPDATE | aba/menu "Contabilidade"; rotas das telas novas |
| `app/ui/inicio.slint` | UPDATE | `TelaMais` com os 4 cadastros acima de "Trocar de entidade" |
| `app/ui/titulos.slint` | UPDATE | botão "Editar" no detalhe (se não cancelado) |
| `app/src/contabilidade.rs` | CREATE | balancete, razão, vencidos |
| `app/src/cadastros.rs` | CREATE | listar/criar/editar/inativar dos 4 cadastros; editar título |
| `app/src/lib.rs` | UPDATE | `mod`; pilha de "voltar"; `ligar` dos callbacks; helpers `pub(crate)` |
| `app/src/formato.rs` | UPDATE | `proximo_codigo`, `faixa` (rótulo), testes |

## NOT Building
- Mudanças no servidor (a API da 4A cobre tudo).
- DRE, fluxo de caixa, indicadores, glossário e "?" (Fase 5).
- Editar competência, categoria, centro ou contato de título já lançado (a API não permite; corrigir = cancelar e lançar de novo).
- Extrato por contato.
- Renomear entidade, membros da entidade, trocar senha.
- Subconta de conta que já tem lançamento ou de conta usada pelo app (a API recusa; a tela só oferece "+ categoria" nos grupos de 2º nível de 4 e 5).
- Exportar relatórios (PDF/CSV).

---

## Step-by-Step Tasks

### Task 1: Funções puras
- **ACTION**: `formato.rs`
- **IMPLEMENT**:
  - `proximo_codigo(pai: &str, codigos: &[&str]) -> String`: maior filho direto de `pai` + 1 (`5.1` com `5.1.1..5.1.6` → `5.1.7`; sem filhos → `pai.1`); compara número, não texto (`5.1.10` > `5.1.9`).
  - `faixa(chave) -> &str`: `a_vencer` "A vencer", `1_30` "1 a 30 dias", `31_60` "31 a 60 dias", `61_90` "61 a 90 dias", `mais_90` "Mais de 90 dias".
- **VALIDATE**: testes `proximo_codigo_*` (vazio, sequência, 9→10, ignora netos e outros pais).

### Task 2: Navegação
- **ACTION**: `app.slint`, `estado.slint`, `lib.rs`
- **IMPLEMENT**:
  - Aba e item de menu `Contabilidade` (chave `contabil`); `abrir_aba("contabil")` → `ir("contabilidade")`.
  - Trocar `voltar_para: String` por `pilha: Vec<String>` em `Local`: quem abre uma tela de dentro de outra empilha a origem; `voltar()` desempilha e reabre recarregando (`detalhe` → `abrir_titulo`, `razao` → `carregar_razao`, `vencidos` → `carregar_vencidos`, `cadastros` → `carregar_cadastros`, `balancete` → `carregar_balancete`); pilha vazia → tela da aba. `abrir_aba` limpa a pilha.
  - Fluxos da 4B (baixa → detalhe, razonete → detalhe/lista) passam pela pilha sem mudar de comportamento.
- **GOTCHA**: 4 abas em 360 px: "Contabilidade" é o rótulo maior; se cortar no celular, usar "Contábil" ou fonte menor na aba.
- **VALIDATE**: lista → detalhe → razonete → voltar → voltar volta à lista.

### Task 3: Balancete e razão
- **ACTION**: `contabilidade.rs`, `contabilidade.slint`
- **IMPLEMENT**:
  - `GET /balancete?ate=` → `[ContaBalancete{codigo, nome, nivel, saldo (reais), analitica}]` + linha "Débitos R$ X = Créditos R$ X". Campo "até" (padrão hoje) com "Atualizar".
  - Toque numa analítica → `GET /razao?conta&de&ate` (padrão: 1º dia do mês até hoje) → "Nome (código)", saldo anterior, `[Movimento{data, historico, valor com sinal, saldo, lancamento}]`, saldo final. Campos de/até + "Atualizar".
  - Toque num movimento → razonete do lançamento, com `razao` na pilha.
- **GOTCHA**: saldo vem no sentido da natureza e pode ser negativo (mostrar "-"). Sintéticas não tocáveis.
- **VALIDATE**: balancete fecha; razão de Dinheiro confere com os pagamentos.

### Task 4: Vencidos
- **ACTION**: `contabilidade.rs`, `contabilidade.slint`
- **IMPLEMENT**: `GET /aging?tipo=pagar|receber&data=` → 5 `Faixa{nome, total, quantidade, aberta, itens:[Titulo]}` + total. Toque na faixa expande/recolhe; toque no título → `abrir_titulo` com `vencidos` na pilha. Título "Vencidos a pagar"/"a receber".
- **VALIDATE**: conta vencida cai na faixa certa; pagar e voltar tira o título dos vencidos.

### Task 5: Cadastros (lista, novo, editar, inativar)
- **ACTION**: `cadastros.rs`, `cadastros.slint`, `inicio.slint`
- **IMPLEMENT**:
  - Um tipo por vez (`contatos`, `contas-bancarias`, `contas`, `centros-custo`): lista com "Mostrar inativos" (`?inativos=true`) e `[ItemCadastro{chave (id ou código), nome, detalhe, ativo, nivel, grupo}]`.
  - Editar: `Campos{nome, documento, email, telefone, pix}` — só contato mostra os extras; `PATCH` só com o que mudou; botão Inativar/Reativar manda `{ativo}`.
  - Novo: contato (com extras), centro e banco → `POST` com nome.
  - Categorias: contas de 4 e 5 com recuo (de `/contas?inativos=true`); "+ categoria" nos grupos de 2º nível → pede o nome → `POST /contas {codigo: proximo_codigo(..), nome}`. Contas de 1, 2 e 3 não aparecem (bancos ficam em Contas bancárias).
  - Depois de salvar: lista recarregada e caches de `Local` (contatos, centros, bancos, contas) recarregados para os formulários da 4B.
- **GOTCHA**: inativar banco também inativa a conta contábil dele (o servidor faz); categoria inativa já some do seletor da nova conta (filtro por `ativo`).
- **VALIDATE**: renomear "Copel" aparece na nova conta; inativar some do seletor e volta com "Mostrar inativos"; categoria nova aparece no seletor.

### Task 6: Editar título
- **ACTION**: `cadastros.rs`, `cadastros.slint`, `titulos.slint`
- **IMPLEMENT**: "Editar" no detalhe (não cancelado) → descrição, vencimento, valor (desabilitado + aviso se há pagamento ativo). Salvar → `PATCH /titulos/{id}` só com o que mudou; mudou o valor → razonete do lançamento `ajuste` mais recente do detalhe; senão volta ao detalhe.
- **GOTCHA**: valor via `formato::valor` (centavos), data via `data_para_api`; recusar valor ≤ 0 na tela.
- **VALIDATE**: Luz 150 → 180 mostra D Moradia 30 / C Contas a pagar 30; 180 → 150 mostra o inverso.

### Task 7: Checagem final
- `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `wasm-pack build app`, `cargo apk build -p app --lib`.
- Roteiro manual no navegador e no celular.

---

## Testing Strategy

### Unit Tests
| Test | Input | Expected Output | Edge Case? |
|---|---|---|---|
| proximo_codigo sem filhos | `5.2`, [] | `5.2.1` | sim |
| proximo_codigo sequência | `5.1`, [5.1.1..5.1.6] | `5.1.7` | não |
| proximo_codigo 9→10 | `5.1`, [5.1.9, 5.1.10] | `5.1.11` | sim |
| proximo_codigo ignora netos e outros pais | `5.1`, [5.1.2, 5.1.2.1, 5.2.5] | `5.1.3` | sim |
| faixa | `31_60` | "31 a 60 dias" | não |

### Roteiro manual (navegador e celular, mesmo servidor)
1. Luz 150 vencida há 40 dias e Aluguel 1.000 a vencer → Vencidos a pagar: 31–60 = 150, A vencer = 1.000.
2. Pagar Luz com Dinheiro → balancete fecha; razão de Dinheiro mostra o pagamento; toque abre o razonete; voltar volta ao razão.
3. Editar Aluguel: valor 1.100 → razonete do ajuste de 100; balancete reflete.
4. Cadastros: renomear fornecedor, inativar e reativar; novo centro "Carro"; nova categoria "Pets" em despesas → aparece no seletor da nova conta.
5. Celular: 4 abas cabem; formulários de cadastro com teclado aberto rolam até Salvar.
6. Refazer o roteiro curto da 4B (nova conta → razonete → voltar; pagar → razonete → voltar) para conferir a pilha.

### Edge Cases Checklist
- [ ] Balancete de entidade nova: "Nada lançado até esta data."
- [ ] Razão de período sem movimento: só saldos.
- [ ] Data inválida nos filtros: mensagem local, sem chamar a API.
- [ ] Editar valor de título com pagamento: campo travado com aviso.
- [ ] Nome vazio ao salvar cadastro: o servidor recusa; o banner mostra.
- [ ] Sem rede no meio da edição: banner, nada perdido na tela.

---

## Validation Commands
```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
wasm-pack build app --target web --out-dir web/pkg
API_URL=http://<ip-do-pc>:3000 cargo apk build -p app --lib
```
EXPECT: tudo verde; roteiro manual ok no navegador e no celular.

---

## Acceptance Criteria
- [ ] Aba Contabilidade com balancete → razão → razonete e vencidos a pagar/receber
- [ ] 4 cadastros com listar, criar, editar e inativar/reativar; nova categoria com código automático
- [ ] Editar título (descrição, vencimento, valor) com o ajuste visível no razonete
- [ ] Voltar sempre retorna à tela de origem
- [ ] Testes e clippy limpos; testado no navegador e no celular

## Completion Checklist
- [ ] Mesmo padrão de tela/estado da 4B (um `global Estado`, Rust na thread da UI)
- [ ] Erros pelo banner existente; validação local só de data/valor
- [ ] Nada apagado: só inativar
- [ ] Sem mudança no servidor

## Risks
| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| 4 abas não cabem em celular de 360 px | M | L | rótulo "Contábil" ou fonte menor; conferir no aparelho |
| Pilha de voltar quebra fluxos da 4B | M | M | trocar `voltar_para` pela pilha numa tarefa só (Task 2) e refazer o roteiro da 4B |
| `lib.rs` crescer demais | M | L | telas novas em `contabilidade.rs` e `cadastros.rs` |
| Balancete grande lento no ListView | L | L | planos têm dezenas de contas |

## Notes
- Saldos do razão e do balancete já vêm com sinal pela natureza da conta (`relatorios::assinado`); a tela só formata.
- O balancete da API omite contas sem movimento; a tela de Categorias usa `/contas`, não o balancete.
- O ajuste de valor gera lançamento ligado ao título com relação `ajuste`; ele já aparece em "O que isso gerou" no detalhe.

### Resultado (2026-12-13)
- Sem mudança no servidor. Cliente: `contabilidade.rs` e `cadastros.rs` novos; `lib.rs` com a pilha do "Voltar" (`daqui()` marca a origem; `ir()` só empilha quando a tela nova abre, então busca que falha não deixa lixo na pilha); `api::patch`; `formato::{proximo_codigo, faixa}` com testes.
- **Navegador** (servidor real, banco temporário): Contabilidade → Vencidos a pagar (A vencer R$ 1.000; 31–60 dias R$ 150, 40 dias de atraso) → faixa → título → pagar com juros sugeridos → razonete → Voltar → detalhe → Voltar → vencidos já sem a conta paga. Balancete fecha (R$ 1.305 = R$ 1.305) → Dinheiro → razão com saldo anterior/final → movimento → razonete → Voltar → razão → Voltar → balancete. Editar Aluguel 1.000 → 1.100 → razonete do ajuste (D Moradia / C Contas a pagar R$ 100). Fornecedor: renomear, telefone, inativar (some), "Mostrar inativos" (aparece com "(inativo)"), reativar. Categoria "Pets" em "Despesas do dia a dia" → código 5.1.7 automático → aparece no seletor da nova conta. Voltar da nova conta volta à lista (fluxo da 4B).
- Desvios do plano: detalhe e baixa usam o tipo do título (`titulo-tipo`), não a aba, porque o detalhe também abre pelos vencidos; aba do celular com rótulo "Contábil" (menu lateral usa "Contabilidade"); edição de contato envia todos os campos (vazio apaga o que havia — resolve o `shortcut` de `alterar_contato`).
- Limites: o código da categoria nova lê todas as contas (inclusive inativas) na hora de salvar; duas pessoas criando categoria no mesmo grupo ao mesmo tempo podem colidir — o servidor recusa e a segunda tenta de novo.
- **Celular** (Android, tema escuro): as 4 abas cabem ("Contábil"); balancete legível com recuo; formulário de contato com teclado aberto mostra o último campo e o Salvar.
- **Bug achado no celular e corrigido**: ao abrir com o token de outro banco, várias buscas respondiam 401 juntas; a primeira levava ao login e as seguintes, já vendo a tela de login, diziam "Login ou senha incorretos" sem o usuário ter digitado nada. Agora `sem_sessao` decide pela requisição (levava token = sessão expirou; não levava = senha errada) e zera o estado local. Senha errada conferida no celular; a mensagem de sessão expirada não foi reproduzida depois da correção.
