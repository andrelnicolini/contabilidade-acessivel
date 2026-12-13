# Plan: Fase 2 — Núcleo contábil (crate `contabil`)

## Summary
Criar um crate Rust puro, sem banco e sem interface, com as regras contábeis do produto: dinheiro em centavos, plano de contas padrão (PF e empresa), lançamento em partidas dobradas que **só existe balanceado**, cálculo sugerido de multa e juros, e os quatro eventos do dia a dia (reconhecer despesa/receita, baixar pagamento/recebimento) com os dois tipos de desconto. Tudo coberto por testes com nomes em português, legíveis pelo autor.

## User Story
Como contador e autor do projeto, quero que as regras contábeis fiquem num lugar só, testadas e impossíveis de violar, para que o servidor e a interface nunca gravem ou mostrem um lançamento errado.

## Problem → Solution
App atual: lançamentos recalculados na hora, nomes de conta fixos, dinheiro em `float`, checagem de balanceamento falsa (`index.html:1923-1927`) → crate `contabil` com tipos que tornam o erro impossível de representar e testes que provam cada regra.

## Metadata
- **Complexity**: Medium
- **Source PRD**: `.claude/PRPs/prds/contas-a-pagar-rust.prd.md`
- **PRD Phase**: 2 — Núcleo contábil
- **Estimated Files**: 8 (7 criados, 1 alterado)

---

## Decisões do autor (2026-12-13)

| Tema | Decisão |
|---|---|
| Plano de contas | Modelo enxuto, 5 grupos, 3 níveis, mesmo esqueleto PF/empresa, editável depois |
| Juros e multa | Sugeridos (multa 2%, juros simples 1% a.m. pro rata dia, como no app atual); o valor final é o que o usuário confirma na baixa; vão para 5.2 Despesas financeiras |
| Descontos | **Comercial** (incondicional, na nota) reduz a própria despesa/receita no reconhecimento; **financeiro** (condicional, por pagar antes) vai para receita financeira (4.2) na baixa de pagamento ou despesa financeira (5.2) na baixa de recebimento |
| Centro de custo | **Obrigatório** em toda partida de conta de resultado (grupos 4 e 5); proibido nas demais. O modelo traz o centro padrão "Geral" (o cadastro de centros é da Fase 3) |
| Regime | Competência fixa (PRD) |

---

## UX Design
N/A: mudança interna. Nenhuma tela muda nesta fase.

---

## Mandatory Reading

| Priority | File | Lines | Why |
|---|---|---|---|
| P0 | `index.html` | 1884-1912 | Regras atuais de lançamento (competência, pagamento, juros/multa como excesso, desconto obtido) que o núcleo substitui |
| P0 | `index.html` | 1370-1380 | Fórmula atual de encargos: `multa = saldo × multa%`, `juros = saldo × juros% × (atraso/30)` |
| P1 | `index.html` | 965, 1653 | Categorias e nomes de conta atuais (viram o plano PF) |
| P1 | `app/src/lib.rs` | all | Convenções já adotadas: nomes de domínio em português, `edition = "2024"` |
| P2 | `Cargo.toml` | all | Workspace a alterar |

## External Documentation

| Topic | Source | Key Takeaway |
|---|---|---|
| Crate `time` | https://docs.rs/time | `time::Date` + `Date::from_calendar_date`; diferença entre datas: `(b - a).whole_days()`; macro `time::macros::date!` (feature `macros`) para testes |

```
KEY_INSIGHT: Não nomear o crate como `core`.
APPLIES_TO: Task 1
GOTCHA: `core` é o nome do crate base do Rust; `use core::...` fica ambíguo. Por isso o crate se chama `contabil`.

KEY_INSIGHT: Arredondar uma vez só, no fim.
APPLIES_TO: Task 5 (encargos)
GOTCHA: Calcular juros com inteiros (i128) e arredondar meio-centavo para longe de zero só no resultado final; nunca passar por f64.
```

---

## Patterns to Mirror

Do código da Fase 1 (`app/src/lib.rs`, `server/src/main.rs`):

- **Nomes**: domínio em português sem acento nos identificadores (`Lancamento`, `Partida`, `centro_custo`, `saldo`); termos do Rust/bibliotecas em inglês.
- **Erros**: nada de `panic!`/`unwrap` em código de biblioteca. Funções que podem falhar retornam `Result<_, ErroContabil>`; `ErroContabil` é um `enum` com `impl Display` em português (mensagens que a interface vai mostrar). Sem `thiserror`: são poucas variantes, `Display` escrito à mão.
- **Logging**: nenhum (biblioteca pura).
- **Testes**: módulo `#[cfg(test)] mod tests` no fim de cada arquivo; nome do teste descreve a regra em português (`lancamento_desbalanceado_e_rejeitado`).
- **Visibilidade**: campos de `Lancamento` privados; só se constrói por `Lancamento::novo`, que valida. Leitura por métodos (`partidas()`, `data()`, `historico()`).

---

## Files to Change

| File | Action | Justification |
|---|---|---|
| `Cargo.toml` | UPDATE | `members = ["server", "app", "contabil"]` |
| `contabil/Cargo.toml` | CREATE | Dependência única: `time` (feature `macros` só em dev-dependencies) |
| `contabil/src/lib.rs` | CREATE | Módulos + `ErroContabil` + reexports |
| `contabil/src/dinheiro.rs` | CREATE | `Centavos` |
| `contabil/src/plano.rs` | CREATE | `Natureza`, `Conta`, `Plano`, modelos PF/empresa |
| `contabil/src/lancamento.rs` | CREATE | `Lado`, `Partida`, `Lancamento` balanceado |
| `contabil/src/encargos.rs` | CREATE | Multa e juros sugeridos |
| `contabil/src/eventos.rs` | CREATE | Reconhecer e baixar despesa/receita |

## NOT Building

- Persistência, API, telas (Fases 3 e 4).
- Saldo de cada conta a pagar, parcelas, recorrência (entidade "título" é da Fase 4; aqui só a regra de cada baixa).
- Razão, balancete, DRE (Fases 4 e 5): exigem os lançamentos gravados.
- Cadastro de centros de custo e de subcontas automáticas por banco/contato (Fase 3); o núcleo só valida códigos que recebe.
- Juros compostos, índices de correção, regime de caixa.
- `serde`: entra na Fase 3, quando houver o que serializar.

---

## Step-by-Step Tasks

### Task 1: Crate e workspace
- **ACTION**: `cargo new contabil --lib --vcs none`; incluir em `members`; `cargo add time` e `cargo add time --dev --features macros` (dentro de `contabil/`). Apagar o `contabil/Cargo.lock` se for criado.
- **IMPLEMENT**: `lib.rs`:
  ```rust
  pub mod dinheiro; pub mod plano; pub mod lancamento; pub mod encargos; pub mod eventos;
  pub use dinheiro::Centavos;
  pub use plano::{Conta, Natureza, Plano, TipoEntidade};
  pub use lancamento::{Lado, Lancamento, Partida};

  #[derive(Debug, Clone, PartialEq, Eq)]
  pub enum ErroContabil {
      ValorInvalido(String),          // zero/negativo onde não pode
      PoucasPartidas,                 // menos de 2
      Desbalanceado { debitos: Centavos, creditos: Centavos },
      ContaInexistente(String),
      ContaSintetica(String),         // conta que tem filhas não recebe lançamento
      CentroCustoObrigatorio(String), // conta de resultado sem centro de custo
      CentroCustoIndevido(String),    // conta patrimonial com centro de custo
      CodigoInvalido(String),         // plano: código duplicado ou sem conta-pai
  }
  impl std::fmt::Display for ErroContabil { /* mensagens em português */ }
  impl std::error::Error for ErroContabil {}
  ```
- **VALIDATE**: `cargo build -p contabil`.

### Task 2: `Centavos`
- **IMPLEMENT**: `#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)] pub struct Centavos(pub i64);` com `Add`, `Sub`, `Neg`, `AddAssign`, `std::iter::Sum`, `Centavos::reais(i64)` e `Display` em pt-BR: `R$ 1.234,56`, `-R$ 0,05`.
- **GOTCHA**: Separador de milhar a cada 3 dígitos só na parte inteira; negativo com o sinal antes de "R$".
- **VALIDATE**: testes `formata_em_reais`, `formata_negativo_e_milhar`, `soma_de_iterador`.

### Task 3: Plano de contas
- **IMPLEMENT**:
  ```rust
  pub enum Natureza { Ativo, Passivo, PatrimonioLiquido, Receita, Despesa }
  impl Natureza {
      pub fn devedora(self) -> bool { matches!(self, Ativo | Despesa) }  // saldo normal a débito
      pub fn de_resultado(self) -> bool { matches!(self, Receita | Despesa) }
  }
  pub struct Conta { pub codigo: String, pub nome: String, pub natureza: Natureza }
  pub enum TipoEntidade { PessoaFisica, Empresa }
  pub struct Plano { contas: Vec<Conta> }
  impl Plano {
      pub fn modelo(tipo: TipoEntidade) -> Plano;
      pub fn adicionar(&mut self, codigo: &str, nome: &str) -> Result<(), ErroContabil>; // herda natureza do pai
      pub fn conta(&self, codigo: &str) -> Option<&Conta>;
      pub fn analitica(&self, codigo: &str) -> bool; // não existe conta com prefixo "codigo."
      pub fn contas(&self) -> &[Conta];
  }
  ```
  Natureza vem do primeiro dígito: 1 Ativo, 2 Passivo, 3 PL, 4 Receita, 5 Despesa. `adicionar` exige pai existente (código sem o último segmento) e código inédito.
  **Modelo Empresa** (analíticas em negrito):
  `1 Ativo` › `1.1 Circulante` › **1.1.1 Caixa**, **1.1.2 Bancos**, **1.1.3 Clientes a receber** · `2 Passivo` › `2.1 Circulante` › **2.1.1 Fornecedores a pagar**, **2.1.2 Empréstimos e cartões** · `3 Patrimônio líquido` › **3.1 Capital**, **3.2 Resultados acumulados** · `4 Receitas` › `4.1 Vendas e serviços` › **4.1.1 Vendas e serviços**; `4.2 Receitas financeiras` › **4.2.1 Descontos obtidos**, **4.2.2 Juros recebidos** · `5 Despesas` › `5.1 Operacionais` › **5.1.1 Aluguel**, **5.1.2 Energia, água e internet**, **5.1.3 Outras despesas operacionais**; `5.2 Financeiras` › **5.2.1 Juros e multas pagos**, **5.2.2 Descontos concedidos**, **5.2.3 Tarifas bancárias**.
  **Modelo PF**: mesmos códigos, nomes: 1.1.1 Dinheiro, 1.1.2 Contas bancárias, 1.1.3 Valores a receber, 2.1.1 Contas a pagar, 2.1.2 Cartão e empréstimos, 3.1 Patrimônio pessoal, 3.2 Resultados acumulados, 4.1.1 Salário e renda, 5.1.1 Moradia, 5.1.2 Contas da casa, 5.1.3 Saúde, 5.1.4 Educação, 5.1.5 Transporte, 5.1.6 Outros (categorias do app atual, `index.html:965`); 4.2.x e 5.2.x iguais à empresa.
  Códigos fixos usados pelos eventos: `pub const DESCONTOS_OBTIDOS: &str = "4.2.1"; JUROS_RECEBIDOS = "4.2.2"; JUROS_MULTAS_PAGOS = "5.2.1"; DESCONTOS_CONCEDIDOS = "5.2.2";` e `pub const CENTRO_CUSTO_PADRAO: &str = "Geral";`.
- **GOTCHA**: "Analítica" é calculada, não armazenada: adicionar `1.1.2.001 Banco X` torna `1.1.2` sintética automaticamente. Comparar por prefixo com o ponto (`"1.1.2."`) para `1.1.2` não confundir com `1.1.20`.
- **VALIDATE**: testes `modelos_tem_as_contas_dos_eventos`, `natureza_vem_do_grupo`, `adicionar_exige_pai`, `adicionar_rejeita_duplicada`, `conta_com_filha_deixa_de_ser_analitica`, `prefixo_nao_confunde_1_1_2_com_1_1_20`.

### Task 4: Lançamento balanceado
- **IMPLEMENT**:
  ```rust
  pub enum Lado { Debito, Credito }
  pub struct Partida { pub conta: String, pub lado: Lado, pub valor: Centavos, pub centro_custo: Option<String> }
  pub struct Lancamento { data: time::Date, historico: String, partidas: Vec<Partida> }
  impl Lancamento {
      pub fn novo(plano: &Plano, data: time::Date, historico: impl Into<String>, partidas: Vec<Partida>)
          -> Result<Lancamento, ErroContabil>;
      pub fn data(&self) -> time::Date; pub fn historico(&self) -> &str; pub fn partidas(&self) -> &[Partida];
  }
  ```
  Validações em ordem: ≥ 2 partidas; cada valor > 0; conta existe; conta é analítica; centro de custo presente (não vazio) se `de_resultado`, ausente caso contrário; soma dos débitos == soma dos créditos.
  Atalhos para os eventos: `Partida::debito(conta, valor)`, `Partida::credito(conta, valor)`, `.com_centro(cc)`.
- **GOTCHA**: Partidas com valor zero são filtradas **pelos eventos** antes de chamar `novo` (ex.: baixa sem juros); `novo` as rejeita para ninguém gravar linha vazia.
- **VALIDATE**: testes `lancamento_balanceado_e_aceito`, `lancamento_desbalanceado_e_rejeitado`, `uma_partida_so_e_rejeitada`, `valor_zero_ou_negativo_e_rejeitado`, `conta_sintetica_nao_recebe_lancamento`, `despesa_sem_centro_de_custo_e_rejeitada`, `banco_com_centro_de_custo_e_rejeitado`, `conta_inexistente_e_rejeitada`.

### Task 5: Encargos sugeridos
- **IMPLEMENT**:
  ```rust
  pub struct Taxas { pub multa_bp: i64, pub juros_mes_bp: i64 }  // basis points: 200 = 2%
  impl Default for Taxas { fn default() -> Self { Taxas { multa_bp: 200, juros_mes_bp: 100 } } }
  pub struct Encargos { pub multa: Centavos, pub juros: Centavos }
  pub fn sugerir(saldo: Centavos, vencimento: Date, pagamento: Date, taxas: Taxas) -> Encargos;
  ```
  Sem atraso (pagamento ≤ vencimento) ou saldo ≤ 0 → zero. `multa = arred(saldo × multa_bp / 10_000)`; `juros = arred(saldo × juros_mes_bp × dias / (10_000 × 30))`, com i128 e arredondamento meio-centavo para longe de zero. Mesma fórmula do app atual (`index.html:1376-1377`).
- **VALIDATE**: testes `sem_atraso_sem_encargos`, `um_dia_de_atraso` (R$ 1.000,00 → multa R$ 20,00, juros R$ 0,33), `trinta_dias_e_um_mes_de_juros` (→ juros R$ 10,00), `arredonda_meio_centavo_para_cima`.

### Task 6: Eventos (competência)
- **IMPLEMENT** (todas retornam `Result<Lancamento, ErroContabil>`; `cc` = centro de custo):
  ```rust
  pub fn reconhecer_despesa(plano, data, conta_despesa, conta_a_pagar, valor_bruto, desconto_comercial, cc)
  // D conta_despesa (bruto − desconto comercial) [cc] / C conta_a_pagar (mesmo valor)
  pub fn baixar_pagamento(plano, data, conta_a_pagar, conta_banco, principal, juros_multa, desconto_financeiro, cc)
  // D conta_a_pagar principal / D 5.2.1 juros_multa [cc] / C conta_banco (principal + juros − desconto) / C 4.2.1 desconto [cc]
  pub fn reconhecer_receita(plano, data, conta_receita, conta_a_receber, valor_bruto, desconto_comercial, cc)
  // D conta_a_receber / C conta_receita (bruto − desconto comercial) [cc]
  pub fn baixar_recebimento(plano, data, conta_a_receber, conta_banco, principal, juros_recebidos, desconto_concedido, cc)
  // D conta_banco (principal + juros − desconto) / D 5.2.2 desconto [cc] / C conta_a_receber principal / C 4.2.2 juros [cc]
  ```
  Regras: `desconto_comercial < valor_bruto`; `principal > 0`; `desconto_financeiro <= principal + juros` (o caixa nunca fica negativo); partidas de valor zero são omitidas; histórico gerado em português ("Pagamento de …").
  O **saldo em aberto** do título (para baixa parcial) é controlado na Fase 4; aqui `principal` é o quanto da obrigação está sendo quitado.
- **VALIDATE**: testes
  - `despesa_com_desconto_comercial_reconhece_o_liquido`
  - `pagamento_simples_debita_fornecedor_e_credita_banco`
  - `pagamento_com_juros_vai_para_despesa_financeira`
  - `pagamento_com_desconto_financeiro_vai_para_receita_financeira`
  - `baixa_parcial_em_duas_vezes_quita_o_reconhecido` (reconhece 1.000; paga 400 + 600; soma dos débitos em 2.1.1 = 1.000)
  - `recebimento_com_juros_e_desconto_espelha_o_pagamento`
  - `desconto_comercial_igual_ao_valor_e_rejeitado`
  - Todos os lançamentos gerados passam por `Lancamento::novo`, então o balanceamento é garantido por construção.

---

## Testing Strategy

### Unit Tests
Os ~30 testes listados nas Tasks 2–6. Todos com valores em reais legíveis (`Centavos::reais(1_000)`), datas por `date!(2026-01-10)`.

### Edge Cases Checklist
- [ ] Valor zero/negativo em todo ponto de entrada
- [ ] Meio centavo no arredondamento
- [ ] Atraso de 0, 1, 30 e 365 dias
- [ ] Código `1.1.2` versus `1.1.20`
- [ ] Desconto maior ou igual ao valor
- [ ] Centro de custo vazio (`Some("")`) tratado como ausente

---

## Validation Commands

```powershell
cargo test -p contabil
cargo clippy --workspace -- -D warnings
cargo build --workspace
```
EXPECT: todos os testes passam; zero avisos; `app` e `server` seguem compilando.

Teste de compatibilidade (o crate será usado pelo app no celular e no navegador):
```powershell
cargo build -p contabil --target wasm32-unknown-unknown
cargo build -p contabil --target aarch64-linux-android
```
EXPECT: compila nos dois alvos (só `time` como dependência).

---

## Acceptance Criteria
- [ ] Nenhum `Lancamento` desbalanceado pode ser construído (não há caminho público que pule `novo`)
- [ ] Os 4 eventos cobrem juros/multa, desconto comercial e desconto financeiro conforme as decisões acima
- [ ] Testes passam, clippy limpo, compila para wasm e Android
- [ ] PRD: Fase 2 marcada `complete` e decisões registradas

## Completion Checklist
- [ ] Mensagens de erro em português, prontas para a interface
- [ ] Nenhum `f64` em valores monetários
- [ ] Nada de persistência, serde ou interface adiantados

## Risks
| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| Regra contábil divergente do entendimento do autor | M | Retrabalho nas Fases 3–4 | Testes com nomes descritivos; o autor revisa a lista de testes e os lançamentos esperados antes do commit |
| Plano de contas modelo precisar mudar | M | Baixo agora | Códigos usados pelos eventos estão em constantes; `adicionar` permite estender |
| `time` não compilar para wasm/Android | L | Baixo | Testado na validação; alternativa: data como dias desde 1970 (`i32`) |

## Notes
- Confidence: 8/10. Domínio bem definido, sem dependências externas relevantes.
- **Resultado da implementação (2026-12-13, branch `fase-2/nucleo-contabil`):** 33 testes passando; `cargo clippy --workspace --all-targets -D warnings` limpo; compila para `wasm32-unknown-unknown` e `aarch64-linux-android` (`time 0.3.55` é a única dependência).
  - **Desvio do plano:** os eventos recebem structs (`Reconhecimento`, `Baixa`) em vez de 7–8 parâmetros soltos, para ficar legível e passar no lint `too_many_arguments` do clippy. Cada evento ganhou o campo `descricao`, usado no histórico ("Despesa: …", "Pagamento: …").
  - Testes extras além do plano: `um_ano_de_atraso`, `saldo_zero_ou_taxa_negativa_nao_gera_encargo`, `receita_com_desconto_comercial_reconhece_o_liquido`, `desconto_financeiro_maior_que_o_devido_e_rejeitado`, `baixa_sem_centro_de_custo_com_juros_e_rejeitada`.
  - Limite conhecido: os eventos usam códigos fixos (4.2.1, 4.2.2, 5.2.1, 5.2.2). Se o usuário criar subcontas debaixo delas, essas contas viram sintéticas e a baixa com juros/desconto passa a dar erro. Resolver na Fase 3 (configuração por entidade) se for necessário.
- O README provisório escrito antes desta fase continua **não commitado** na árvore de trabalho (o usuário pediu para pular). Decidir no commit da Fase 2 se entra junto.
