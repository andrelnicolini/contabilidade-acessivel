# Plan: Fase 6 — Conciliação bancária e migração do app antigo

## Summary
Três entradas de dados reais, todas pelo servidor: (1) importar o extrato de uma conta bancária (OFX ou CSV com mapeamento de colunas) e conciliar cada linha — ligar a um lançamento que já movimentou o banco, dar baixa num título em aberto ou lançar avulso a partir da linha; (2) saldo de abertura por conta bancária, contra Patrimônio; (3) importar o JSON do "EXPORTAR BACKUP" do app antigo (`index.html`) como títulos, baixas, categorias e contatos, numa transação só. No app, uma tela "Importar" em Mais (só desktop e navegador) e uma tela "Conciliação" por banco e mês.

## User Story
Como pessoa que já usa o app antigo e tem conta em banco, quero trazer meu histórico e o extrato do banco sem redigitar, e ver linha a linha o que já está lançado, para confiar que o saldo do app é o saldo real.

## Problem → Solution
Histórico preso no `localStorage` do app antigo; extrato do banco só no site do banco; nada confere o saldo do app com o do banco → um backup importado de uma vez, extrato importado por arquivo, cada linha conciliada (ou lançada dali mesmo) e o saldo do banco no app comparável ao do extrato.

## Metadata
- **Complexity**: Large (servidor + app, ~16 arquivos, 1 dependência nova no app)
- **Source PRD**: `.claude/PRPs/prds/contas-a-pagar-rust.prd.md`
- **PRD Phase**: 6 — Conciliação + migração
- **Estimated Files**: 16 (7 novos)

## Decisões do autor (2026-12-14)
| Pergunta | Escolha |
|---|---|
| Linha do extrato sem correspondência | Lançar a partir da linha: baixa de título em aberto sugerido, ou lançamento avulso escolhendo a conta de contrapartida (ex.: 5.2.3 Tarifas); também "ignorar" |
| Saldo inicial dos bancos | Sim: "saldo de abertura" por conta bancária numa data, D 1.1.2.NNN / C 3.1 (inverso se negativo) |
| Categorias "Cartão" e "Empréstimo" do backup | Despesa, como no app antigo: viram subcontas de 5.1 com código automático |
| Conta das baixas importadas do backup | Uma conta (Dinheiro ou banco) escolhida na tela de importação para todas |
| Como o arquivo chega ao app | Seletor de arquivo do sistema (crate `rfd`) no desktop e no navegador; no celular a importação não aparece |
| Tolerância da sugestão | Mesma conta bancária, valor exato ao centavo, datas a até 5 dias |
| Arquivos de exemplo | O autor manda depois; plano segue o padrão OFX 1.x/2.x e CSV com mapeamento; os arquivos reais viram testes na implementação |

### Decisões derivadas (Claude; o autor confere no fim)
| Ponto | Escolha | Por quê |
|---|---|---|
| Competência do título importado | `min(vencimento, data do 1º pagamento)` | O app antigo usa o vencimento como competência, mas a API recusa baixa antes da competência; conta paga adiantada quebraria a importação |
| Valor pago acima do total no app antigo | Vira `encargos` (juros e multa pagos, 5.2.1) na baixa | É o que o app antigo já fazia (`index.html:1900-1908`) |
| Pagamento antigo sem data (`paid > 0` sem `pays`) | Data = vencimento | Mesma regra do app antigo (`index.html:1895`) |
| Desconto do app antigo | Desconto comercial (reduz a despesa) | Desconto dado na criação da conta; regra da Fase 2 |
| Observação (`obs`) do app antigo | Vai ao fim da descrição: `"Luz — obs"` | O título não tem campo de observação; "sem perda" |
| Fornecedores Pix | Viram contatos (nome, chave Pix; CPF/CNPJ vai também para documento); mesmo nome já cadastrado é pulado | As contas antigas não apontam para fornecedor: o título importado fica sem contato |
| Importar o mesmo backup de novo | Contas já importadas (pelo `id` antigo) são puladas; só as novas entram | Permite importar um backup mais recente sem duplicar. Conta antiga que mudou depois de importada não é atualizada (shortcut) |
| `config` e `renda` do backup | Ignorados | Aparência não existe no app novo; renda é para fluxo previsto (pós-v1) |
| Linha conciliada | Guarda o `lancamento_id` que movimentou o banco; desfazer só desliga (não estorna) | Lançamentos são imutáveis; estorno continua pelas rotas existentes |

---

## UX Design

### Before
```
Mais: Contatos · Bancos · Categorias · Centros de custo · Glossário
Banco cadastrado começa com saldo zero; nada compara com o extrato.
Histórico do app antigo: só no app antigo.
```

### After
```
Mais: ... · Importar · Conciliação (só PC e navegador)

┌ ← Voltar  Importar ─────────────────────┐
│ Extrato do banco                          │
│   Conta: [Nubank 1.1.2.001 ▾]             │
│   [Escolher arquivo OFX ou CSV]           │
│ Backup do app antigo                      │
│   Pagar as contas pagas com: [Dinheiro ▾] │
│   [Escolher arquivo .json]                │
│ ✓ 312 contas, 290 pagamentos, 4 contatos  │
│   e 2 categorias novas importadas         │
└───────────────────────────────────────────┘

CSV escolhido → mapeamento:
┌ ← Voltar  Colunas do CSV ────────────────┐
│ Prévia: Data;Histórico;Valor;Saldo        │
│         02/12/2026;PIX ENVIADO;-150,00;…  │
│ Data:      [1 · Data ▾]                   │
│ Descrição: [2 · Histórico ▾]              │
│ Valor:     [3 · Valor ▾]                  │
│ [Importar]                                │
└───────────────────────────────────────────┘

┌ ← Voltar  Conciliação · Nubank ──────────┐
│        ←  dezembro de 2026  →             │
│ No app em 31/12: R$ 1.230,00              │
│ Soma do extrato no mês: −R$ 450,00        │
│ 02/12 PIX ENVIADO        −150,00 ✓ ligada │
│ 05/12 TARIFA PACOTE       −29,90 ● pendente│ → painel
│ 10/12 SALARIO          +3.000,00 ● pendente│
└───────────────────────────────────────────┘
Painel da linha pendente:
  Já lançado: "Pagamento: Luz 03/12 R$ 150"  [Ligar]
  Em aberto:  "Luz venc. 04/12 R$ 150"       [Dar baixa]
  Lançar:     conta [5.2.3 Tarifas ▾] centro [Geral ▾] [Lançar]
  [Ignorar]
Linha ligada/ignorada: [Ver lançamento] [Desfazer]

Mais › Bancos › (editar banco): + "Saldo de abertura": data, valor, [Gravar]
```

### Interaction Changes
| Touchpoint | Before | After | Notes |
|---|---|---|---|
| Mais | 5 itens | + "Importar" e "Conciliação" | escondidos no Android (`pode-importar`) |
| Editar banco | nome/banco/agência/número | + saldo de abertura | só antes de qualquer movimento na subconta |
| Escolher arquivo | — | janela do sistema | `rfd`; no navegador, `AsyncFileDialog` |
| Linha pendente | — | painel com 4 ações | sugestões vêm prontas do servidor |

---

## Mandatory Reading

| Priority | File | Lines | Why |
|---|---|---|---|
| P0 | `server/src/titulos.rs` | 172-318, 504-595 | `criar` e `baixar`: serão divididos em função interna + handler fino |
| P0 | `server/src/lancamentos.rs` | all | `carregar_plano`, `gravar_lancamento` (valida conta ativa e centro) |
| P0 | `server/src/cadastros.rs` | 81-110, 324-400 | `inserir_conta` (regras de subconta), `criar_banco` (1.1.2.NNN) |
| P0 | `server/tests/api.rs` | 1-80, 370-412 | `req`, `logado`, `criar_entidade`, `geral`, `titulo_criado`, `baixar`, `saldo_conta`, `sem_desbalanceados` |
| P0 | `index.html` | 1440-1452, 1386-1394, 1890-1910, 1779-1810, 2102-2106 | formato das contas (`bills`), pagamentos (`pays`), fornecedores e o JSON exportado |
| P1 | `server/src/erro.rs` | all | `ErroApi`, `Resultado`, `data()`, `obrigatorio()`, `hoje()` |
| P1 | `server/src/relatorios.rs` | razão e fluxo | consulta de saldo por conta, modelo de handler de leitura |
| P1 | `contabil/src/dinheiro.rs` | 18-40 | `Centavos::de_texto` (formato BR, sem sinal) |
| P1 | `contabil/src/lancamento.rs` | 30-80 | `Partida::debito/credito/com_centro`, validações (sintética, centro obrigatório só em resultado) |
| P1 | `app/src/lib.rs` | 20-130, 228-241, 357-370, 581-642 | `Local`, `ui`, `local`, `ir`, `daqui`, `abrir_aba`, `voltar`, `ligar` |
| P1 | `app/src/contabilidade.rs` | all | padrão de tela com mês e setas (`abrir_dre`, `mudar_mes_dre`) |
| P1 | `app/src/cadastros.rs` | all | padrão de cadastro e de seletores (`categorias`, `pagamento`) |
| P2 | `app/src/formato.rs` | 26-62, 86-100 | `reais`, `valor`, `proximo_codigo`, `mes_somar`, `mes_por_extenso` |
| P2 | `app/ui/contabilidade.slint`, `app/ui/cadastros.slint`, `app/ui/estado.slint` | all | componentes, structs e callbacks a imitar |

## External Documentation

| Topic | Source | Key Takeaway |
|---|---|---|
| OFX | Especificação OFX 1.6 / 2.x (padrão aberto) | Bancos BR mandam OFX 1.x em SGML: cabeçalho `OFXHEADER:100` + `CHARSET:1252`, tags sem fechamento (`<TRNAMT>-150.00`). Cada movimento é um `<STMTTRN>` com `TRNTYPE`, `DTPOSTED` (AAAAMMDD[hhmmss][.xxx][fuso]), `TRNAMT` (ponto decimal, às vezes vírgula), `FITID` (id único do banco), `MEMO` e/ou `NAME` |
| rfd | docs.rs/rfd | Desktop: `rfd::FileDialog::new().add_filter(..).pick_file()` (bloqueia; ok na thread da interface no Windows/Linux). Navegador: `rfd::AsyncFileDialog::new().pick_file().await` → `handle.read().await` (bytes); rodar com `wasm_bindgen_futures::spawn_local` |

```
KEY_INSIGHT: OFX de banco brasileiro é quase sempre SGML (sem </TAG>) e Windows-1252.
APPLIES_TO: Task 2 (leitor de OFX) e Task 9 (decodificar bytes no app)
GOTCHA: não usar parser XML; ler tag a tag. Valor pode vir "-150.00" ou "-150,00".

KEY_INSIGHT: rfd tem API síncrona no desktop e só assíncrona no WASM; no Android não há suporte.
APPLIES_TO: Task 9
GOTCHA: declarar rfd só para cfg(not(target_os = "android")); no WASM precisa de wasm-bindgen-futures.
```

---

## Patterns to Mirror

### NAMING_CONVENTION
```rust
// SOURCE: server/src/lib.rs:47-74 — rotas em português, kebab-case, sob /entidades/{id}
.route("/entidades/{id}/contas-bancarias/{item}", patch(c::alterar_banco))
.route("/entidades/{id}/titulos/{item}/baixas", post(titulos::baixar))
```

### ERROR_HANDLING
```rust
// SOURCE: server/src/titulos.rs:530-541 — validação vira ErroApi::Invalido (422) com frase em português
if principal <= 0 || principal > t.saldo {
    return Err(ErroApi::Invalido(format!(
        "o valor da baixa deve ser maior que zero e no máximo o saldo de {}",
        Centavos(t.saldo)
    )));
}
```

### LOGGING_PATTERN
```rust
// SOURCE: server/src/erro.rs:47 — só erro de banco inesperado vai ao console; o resto é resposta 4xx
eprintln!("erro de banco: {e}");
```
Auditoria é o "log" do domínio: toda escrita chama `registrar(&mut tx, Some(entidade), Some(usuario.id), "criar", "<tabela>", id, &json)` na mesma transação (`server/src/titulos.rs:308`).

### REPOSITORY_PATTERN
```rust
// SOURCE: server/src/titulos.rs:220-227 — transação de escrita sempre BEGIN IMMEDIATE; SQL é texto fixo
let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
let centro: String =
    sqlx::query_scalar("SELECT nome FROM centros_custo WHERE entidade_id = ? AND id = ? AND ativo = 1")
        .bind(entidade)
        .bind(n.centro_custo_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ErroApi::Invalido("escolha um centro de custo ativo desta entidade".into()))?;
```
SQL variável só com `concat!` (macro `select_titulos!`, `titulos.rs:80-97`); `format!` em SQL é recusado pelo sqlx 0.9.

### SERVICE_PATTERN
```rust
// SOURCE: server/src/titulos.rs:504-512 — handler: exigir_membro → validar → transação → registrar → commit
pub async fn baixar(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, id)): Path<(i64, i64)>,
    Json(b): Json<NovaBaixa>,
) -> Resultado<(StatusCode, Json<Value>)> {
    exigir_membro(&db, entidade, usuario.id).await?;
```

### TEST_STRUCTURE
```rust
// SOURCE: server/tests/api.rs:553-568 (forma) — banco em memória, helpers, sem_desbalanceados no fim
#[tokio::test]
async fn baixa_total_quita_o_titulo() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let t = titulo_criado(&app, &token, e, json!({})).await;
    let (s, v) = baixar(&app, &token, e, t, json!({ "data": "2026-01-20", "conta_pagamento": "1.1.1" })).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    ...
    sem_desbalanceados(&db).await;
}
```
Testes puros (leitores de OFX/CSV/backup) ficam em `#[cfg(test)] mod testes` no próprio módulo, como em `contabil/src/*.rs`.

### APP_SCREEN_PATTERN
```rust
// SOURCE: app/src/contabilidade.rs:36-40 — abrir tela: daqui() → carregar → ir(tela) no sucesso
e.on_abrir_dre(|| {
    daqui();
    abrir_dre(formato::mes_atual());
});
e.on_mudar_mes_dre(|n| abrir_dre(local(|l| formato::mes_somar(&l.dre_mes, n))));
```

---

## Files to Change

| File | Action | Justification |
|---|---|---|
| `server/migrations/0003_conciliacao.sql` | CREATE | `extrato_linhas`, `migracao_origem`, coluna `saldo_abertura_lancamento_id` em `contas_bancarias` |
| `server/src/extrato.rs` | CREATE | Leitores de OFX e CSV (puros, com testes) + rotas de importação, listagem e conciliação |
| `server/src/migracao.rs` | CREATE | Leitor do backup antigo (puro, com testes) + rota de importação |
| `server/src/titulos.rs` | UPDATE | Separar `criar_titulos(tx, …)` e `gravar_baixa(tx, …)` dos handlers, para extrato e migração reusarem |
| `server/src/cadastros.rs` | UPDATE | Rota de saldo de abertura; `inserir_conta` vira `pub(crate)` |
| `server/src/lib.rs` | UPDATE | Módulos e rotas novas; limite de corpo maior nas rotas de arquivo |
| `server/tests/api.rs` | UPDATE | Testes de integração (ver Testing Strategy); rotas novas no teste de não membro |
| `contabil/src/plano.rs` | UPDATE | Receber `proximo_codigo` (hoje em `app/src/formato.rs`) para servidor e app usarem a mesma regra |
| `app/src/formato.rs` | UPDATE | Tirar `proximo_codigo` (usar o do `contabil`); `texto_do_arquivo(bytes)` |
| `app/Cargo.toml` | UPDATE | `rfd` (fora do Android) e `wasm-bindgen-futures` (WASM) |
| `app/src/importar.rs` | CREATE | Escolher arquivo, mapeamento do CSV, enviar extrato e backup |
| `app/src/conciliacao.rs` | CREATE | Tela de conciliação, painel da linha, saldo de abertura |
| `app/src/lib.rs` | UPDATE | `Local` (estado da importação/conciliação), `mod`s, `ligar` |
| `app/src/cadastros.rs` | UPDATE | Usar `contabil::plano::proximo_codigo` |
| `app/ui/importar.slint` | CREATE | Telas Importar, Colunas do CSV e Conciliação |
| `app/ui/estado.slint`, `app/ui/app.slint`, `app/ui/cadastros.slint` | UPDATE | Structs/props/callbacks; rotas; itens de Mais; saldo de abertura no editar banco |
| `app/src/ajuda.rs` | UPDATE | Textos do "?" das telas novas + termos "Conciliação", "Extrato", "Saldo de abertura", "OFX" |

## NOT Building

- Importação pelo celular (decisão do autor).
- Atualizar título já importado quando o backup antigo mudou depois (só entram contas novas).
- `config` e `renda` do backup antigo; contas a receber do app antigo (ele não tem).
- CSV com débito e crédito em colunas separadas (só uma coluna de valor com sinal). `shortcut:` anotado no leitor; melhorar quando um banco do autor exigir.
- Conferir o saldo informado no OFX (`LEDGERBAL`) automaticamente; a tela mostra só o saldo do app e a soma das linhas.
- Regras automáticas ("toda linha TARIFA vai para 5.2.3"), conciliação de cartão de crédito, transferência entre bancos como ação própria (dá para lançar avulso contra o outro banco).
- Desfazer conciliação estornando lançamentos (desfazer só desliga; estorno segue nas telas existentes).

---

## Step-by-Step Tasks

### Task 1: Migração 0003
- **ACTION**: criar `server/migrations/0003_conciliacao.sql`.
- **IMPLEMENT**:
```sql
-- Fase 6: extrato importado, conciliação e migração do app antigo.
-- Valor com sinal: + entrou no banco, − saiu. Uma linha é conciliada quando aponta para o
-- lançamento que movimentou o banco; "ignorada" é decisão do usuário (ex.: linha informativa).
CREATE TABLE extrato_linhas (
    id INTEGER PRIMARY KEY,
    entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    conta_bancaria_id INTEGER NOT NULL REFERENCES contas_bancarias(id),
    data TEXT NOT NULL,
    valor INTEGER NOT NULL CHECK (valor <> 0),
    descricao TEXT NOT NULL,
    -- FITID no OFX; no CSV "data|valor|descrição|nº da repetição": reimportar não duplica
    chave TEXT NOT NULL,
    lancamento_id INTEGER REFERENCES lancamentos(id),
    ignorada INTEGER NOT NULL DEFAULT 0,
    importado_em TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (conta_bancaria_id, chave)
) STRICT;
CREATE INDEX extrato_por_data ON extrato_linhas (conta_bancaria_id, data);
-- um lançamento concilia no máximo uma linha
CREATE UNIQUE INDEX extrato_lancamento_unico ON extrato_linhas (lancamento_id) WHERE lancamento_id IS NOT NULL;

-- Conta do app antigo já importada: reimportar o backup pula estas.
CREATE TABLE migracao_origem (
    entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    origem_id TEXT NOT NULL,
    titulo_id INTEGER NOT NULL REFERENCES titulos(id),
    PRIMARY KEY (entidade_id, origem_id)
) STRICT;

ALTER TABLE contas_bancarias ADD COLUMN saldo_abertura_lancamento_id INTEGER REFERENCES lancamentos(id);
```
- **MIRROR**: comentários de `0002_titulos.sql` (o porquê, em português).
- **GOTCHA**: `ADD COLUMN` com `REFERENCES` exige DEFAULT NULL (é o padrão) — ok. Não editar 0001/0002 (sqlx confere o checksum).
- **VALIDATE**: `cargo test -p server` sobe o banco em memória com as 3 migrações.

### Task 2: Leitores de extrato (puros)
- **ACTION**: criar `server/src/extrato.rs` com a parte pura primeiro.
- **IMPLEMENT**:
  - `pub struct LinhaExtrato { pub data: Date, pub valor: i64, pub descricao: String, pub chave: String }`
  - `fn valor_extrato(texto: &str) -> Option<i64>`: tira espaços e `R$`; sinal `-`/`+` na frente (ou `-` no fim, comum em CSV: `150,00-`); se tem `,` → `Centavos::de_texto` no resto; senão, se tem um único `.` com 1–2 dígitos depois → ponto decimal (`"1234.5"`); senão `Centavos::de_texto`. Aplica o sinal. Zero → `None`.
  - `fn data_extrato(texto: &str) -> Option<Date>`: aceita `AAAAMMDD…` (OFX: só os 8 primeiros dígitos), `DD/MM/AAAA`, `AAAA-MM-DD`.
  - `pub fn ler_ofx(texto: &str) -> Result<Vec<LinhaExtrato>, String>`: para cada trecho entre `<STMTTRN>` e `</STMTTRN>` (ou o próximo `<STMTTRN>`/`</BANKTRANLIST>`), lê `DTPOSTED`, `TRNAMT`, `FITID`, `MEMO`, `NAME` com `fn tag(bloco, "TRNAMT") -> Option<&str>` (texto após `<TAG>` até o próximo `<` ou fim de linha, trim). Descrição = `MEMO`, senão `NAME`, senão `TRNTYPE`. Chave = `FITID`; sem FITID → mesma chave do CSV. Nenhuma linha → `Err("o arquivo não tem movimentos de extrato (OFX)")`. Linha com data/valor ilegível → `Err("movimento N: ...")` (não pula calado).
  - `pub struct Colunas { pub data: usize, pub descricao: usize, pub valor: usize, pub cabecalho: bool }`
  - `pub fn ler_csv(texto: &str, c: &Colunas) -> Result<Vec<LinhaExtrato>, String>`: separador = `;` se a 1ª linha tem mais `;` que `,`, senão `,`; campo entre aspas pode conter o separador (`"PIX, Fulano"`) — dividir respeitando aspas; pula linha vazia e a 1ª se `cabecalho`; a última linha é pulada se data ou valor forem ilegíveis (rodapé "Saldo"); qualquer outra ilegível → `Err("linha N: ...")`. Chave = `format!("{data}|{valor}|{descricao}|{k}")` onde `k` conta repetições idênticas no mesmo arquivo (duas tarifas iguais no mesmo dia são duas linhas).
  - `pub fn dividir_csv(linha: &str, sep: char) -> Vec<String>` (pública: a rota de prévia usa).
- **MIRROR**: testes em `#[cfg(test)] mod testes` como `contabil/src/dinheiro.rs`.
- **IMPORTS**: `contabil::Centavos`, `time::{Date, Month}`.
- **GOTCHA**: `Centavos::de_texto` recusa sinal e ponto decimal — por isso `valor_extrato` trata antes. `shortcut: CSV com débito/crédito em colunas separadas não é aceito; adicionar coluna "crédito" quando um banco do autor exigir`.
- **VALIDATE**: testes unitários (tabela em Testing Strategy).

### Task 3: Separar criar título e baixa em funções internas
- **ACTION**: em `server/src/titulos.rs`, mover o corpo de `criar` (da validação até o último `registrar`) para `pub(crate) async fn criar_titulos(tx: &mut SqliteConnection, entidade: i64, usuario: i64, n: &NovoTitulo) -> Resultado<Value>` e o de `baixar` para `pub(crate) async fn gravar_baixa(tx: &mut SqliteConnection, entidade: i64, usuario: i64, titulo: i64, b: &NovaBaixa) -> Resultado<Value>`. Os handlers ficam: `exigir_membro` → `begin_with("BEGIN IMMEDIATE")` → função → `commit`.
- **IMPLEMENT**: `NovoTitulo` e `NovaBaixa` ganham `pub(crate)` nos campos (a migração e a conciliação montam o literal). Validações que hoje ficam antes da transação (datas, `obrigatorio`, regras de conta) entram na função, que é chamada já dentro da transação.
- **MIRROR**: assinatura de `relacionar`/`buscar_titulo` (recebem `&mut SqliteConnection`).
- **GOTCHA**: não mudar respostas nem mensagens: os 47 testes atuais do servidor têm de passar sem alteração. `Usuario` não é necessário dentro: passar `usuario.id`.
- **VALIDATE**: `cargo test -p server` verde sem mexer em teste existente.

### Task 4: Rotas de extrato e conciliação
- **ACTION**: completar `server/src/extrato.rs` com os handlers e registrar em `lib.rs`.
- **IMPLEMENT**:
  - `POST /entidades/{id}/contas-bancarias/{item}/extrato` corpo `{ "formato": "ofx" | "csv", "conteudo": "<texto>", "colunas": { data, descricao, valor, cabecalho } }` (colunas só no CSV; índices a partir de 0). Confere que a conta bancária é da entidade e ativa (404 se não for da entidade). Lê, e numa transação `INSERT OR IGNORE` cada linha; responde `{ "importadas": n, "repetidas": m, "de": "AAAA-MM-DD", "ate": "AAAA-MM-DD" }`. Erro do leitor → 422 com a mensagem. Auditoria uma vez: `registrar(.., "importar", "extrato_linhas", conta_bancaria_id, &json!({importadas, repetidas, formato}))`.
  - `POST /entidades/{id}/extrato/previa` corpo `{ "conteudo": "<texto>" }` → `{ "separador": ";", "linhas": [[..campos..], ...] }` com as 5 primeiras linhas divididas (o app monta os seletores com isso). Só leitura, mas exige membro.
  - `GET /entidades/{id}/contas-bancarias/{item}/extrato?mes=AAAA-MM` →
    ```json
    { "conta": "1.1.2.001", "saldo_app": <saldo da subconta no último dia do mês>,
      "soma_extrato": <soma das linhas do mês>,
      "linhas": [{ "id", "data", "valor", "descricao", "situacao": "conciliada"|"ignorada"|"pendente",
                   "lancamento_id", "sugestoes": { "lancamentos": [{id, data, historico, valor}],
                                                    "titulos": [{id, descricao, vencimento, saldo, tipo}] } }] }
    ```
    Sugestões só para pendentes. **Lançamentos**: com partida na subconta do banco, efeito líquido no banco (D = +, C = −) igual ao valor da linha, `|data − data da linha| <= 5`, que não estejam ligados a outra linha, e que não sejam baixa estornada nem estorno de baixa (`NOT IN (SELECT lancamento_id FROM baixas WHERE estorno_lancamento_id IS NOT NULL)` e `NOT IN (SELECT estorno_lancamento_id FROM baixas WHERE estorno_lancamento_id IS NOT NULL)`). **Títulos**: não cancelados, saldo = |valor|, tipo `pagar` se valor < 0 senão `receber`, `|vencimento − data| <= 5`. Diferença de datas em SQL: `ABS(julianday(a) - julianday(b)) <= 5`. Mês inválido → 422 (como DRE).
  - `POST /entidades/{id}/extrato/{linha}/conciliacao` — exatamente um de:
    - `{ "lancamento_id": n }` → confere a regra da sugestão (mesmo valor no banco; data até 5 dias; livre) e liga.
    - `{ "titulo_id": n, "encargos": opc, "desconto": opc }` → `gravar_baixa` com `data` = data da linha, `conta_pagamento` = subconta do banco. **Regra**: o banco movimentou |valor| = principal + encargos − desconto, logo `principal = |valor| − encargos + desconto`. Sem encargos/desconto: principal = |valor| e `encargos: Some(0)` explícito (não deixar a sugestão automática de juros mudar o valor que saiu do banco). Liga a linha ao `lancamento_id` da baixa. Tipo do título incompatível com o sinal → 422 "esta linha é uma saída; escolha uma conta a pagar" (ou "entrada … a receber").
    - `{ "conta": "5.2.3", "centro_custo_id": opc, "historico": opc }` → lançamento avulso: saída (valor < 0) = D conta / C banco; entrada = D banco / C conta. Se a conta for 4.x/5.x, centro = o informado ou o "Geral" da entidade (o `contabil` recusa resultado sem centro e centro fora de resultado — só passar centro quando for 4/5). Histórico padrão = descrição da linha. Conta = a própria subconta do banco → 422. `gravar_lancamento` já recusa sintética/inativa.
    - `{ "ignorar": true }` → `ignorada = 1`.
    Linha já conciliada/ignorada → 409 "esta linha já foi conciliada; desfaça antes" (checar dentro da transação `BEGIN IMMEDIATE`). Auditoria `registrar(.., "conciliar", "extrato_linhas", linha, &corpo_com_lancamento_id)`.
  - `POST /entidades/{id}/extrato/{linha}/desfazer` → `lancamento_id = NULL, ignorada = 0`; auditoria `"desfazer"`. O app avisa: "o lançamento continua no razão; para anular, estorne a baixa".
  - `extrato_linhas` não é imutável (só lançamentos/partidas/auditoria são).
- **MIRROR**: `titulos::baixar` (validações e respostas), `relatorios::dre` (mês e 422).
- **IMPORTS**: `crate::{auditoria::registrar, entidades::exigir_membro, erro::*, lancamentos::*, titulos::{gravar_baixa, NovaBaixa}}`, `contabil::{Lancamento, Partida, Centavos}`.
- **GOTCHA**: o corpo do OFX/CSV pode passar do limite padrão do Axum (2 MB): nas rotas de extrato e de migração usar `.layer(DefaultBodyLimit::max(10 * 1024 * 1024))` (`axum::extract::DefaultBodyLimit`). SQL fixo (sem `format!`). Datas em texto comparam bem; diferença de dias via `julianday`.
- **VALIDATE**: testes de integração da Task 8.

### Task 5: Saldo de abertura
- **ACTION**: em `server/src/cadastros.rs`, `POST /entidades/{id}/contas-bancarias/{item}/saldo-abertura` corpo `{ "data": "AAAA-MM-DD", "valor": <centavos, com sinal> }`.
- **IMPLEMENT**: banco da entidade (404); `valor != 0` (422); recusa (409) se `saldo_abertura_lancamento_id` já existe ou se a subconta já tem qualquer partida com data ≤ `data` ("o saldo de abertura tem de ser anterior a todo movimento desta conta"). Lançamento: positivo = D subconta / C 3.1; negativo (cheque especial) = D 3.1 / C subconta; histórico `"Saldo de abertura: <nome do banco>"`. Grava, atualiza `saldo_abertura_lancamento_id`, auditoria `"saldo_abertura"`. Listar bancos passa a devolver `saldo_abertura_lancamento_id`.
- **MIRROR**: `criar_banco` (transação, auditoria).
- **GOTCHA**: 3.1 é analítica nos dois modelos (PF "Patrimônio pessoal", empresa "Capital"); se o autor criar filhas em 3.1, `gravar_lancamento` recusa por conta sintética com o erro padrão — basta. `shortcut: saldo de abertura errado não se corrige por aqui; corrigir com lançamento avulso na conciliação até haver estorno genérico de lançamento`.
- **VALIDATE**: teste `saldo_de_abertura_entra_no_banco_contra_patrimonio`.

### Task 6: Leitor do backup antigo (puro)
- **ACTION**: criar `server/src/migracao.rs`, parte pura.
- **IMPLEMENT**:
  - `pub struct ContaAntiga { pub id: String, pub descricao: String, pub categoria: String, pub vencimento: Date, pub bruto: i64, pub desconto: i64, pub pagamentos: Vec<(Date, i64)> }`, `pub struct FornecedorAntigo { pub nome: String, pub chave_pix: Option<String>, pub documento: Option<String> }`, `pub struct Backup { pub contas: Vec<ContaAntiga>, pub categorias: Vec<String>, pub fornecedores: Vec<FornecedorAntigo> }`.
  - `pub fn ler_backup(v: &Value) -> Result<Backup, String>`: exige `bills` array (senão "este arquivo não é um backup do app antigo"). Por conta: `id` (string ou número → texto), `desc` (+ `" — " + obs` se `obs` não vazio), `cat` (vazio → "Outros"), `venc` (AAAA-MM-DD), `bruto` (ou `total` se não houver), `desconto` (0 se ausente). Dinheiro: `fn centavos(f64) -> i64 = (f * 100.0).round() as i64` — único ponto com float, comentado ("o app antigo guardava reais em float; arredondar ao centavo"). Pagamentos: `pays` ordenados por data; sem `pays` e `paid > 0` → `[(venc, paid)]`. Erro em qualquer conta → `Err("conta N (\"desc\"): motivo")` — nada é importado pela metade.
  - Fornecedor: `nome`, `chave` → `chave_pix`; se `chaveTipo` for `"CPF"` ou `"CNPJ"`, também `documento`.
  - `pub fn baixas_da_conta(c: &ContaAntiga) -> Vec<(Date, i64 /*principal*/, i64 /*encargos*/)>`: total = bruto − desconto; percorre os pagamentos: principal = min(v, total − já pago), encargos = v − principal. Pagamento que só tem encargos (principal 0, conta já quitada) → soma os encargos à baixa anterior (a API exige principal > 0). Mesma regra de `index.html:1897-1905`.
  - `pub fn competencia(c: &ContaAntiga) -> Date` = min(vencimento, 1ª data de pagamento).
- **MIRROR**: testes puros no próprio módulo.
- **GOTCHA**: JSON vem com `f64` (ex.: `0.1 + 0.2`); sempre arredondar. Desconto ≥ bruto o app antigo recusava (`index.html:1448`), mas tratar como erro por conta.
- **VALIDATE**: testes unitários (Testing Strategy).

### Task 7: Rota de migração
- **ACTION**: `POST /entidades/{id}/importacao-antiga` corpo `{ "backup": <o JSON inteiro>, "conta_pagamento": "1.1.1" | "1.1.2.NNN" }`.
- **IMPLEMENT**: tudo numa transação `BEGIN IMMEDIATE` (falhou uma conta → nada entra):
  1. `conta_pagamento` sob 1.1.1 ou 1.1.2 (mesma checagem de `baixar`).
  2. Categorias: para cada nome em `categorias` ∪ categorias usadas nas contas: procura conta analítica ativa sob `5.` com o mesmo nome (sem maiúsculas e sem espaços nas pontas); não achou → cria sob `5.1` com `contabil::plano::proximo_codigo("5.1", códigos existentes)` via `inserir_conta` (5.1 é sintética, sem lançamento). Guarda o mapa nome → código.
  3. Fornecedores → `INSERT INTO contatos` (pula se já existe contato ativo com o mesmo nome, sem maiúsculas); auditoria por contato como em `criar_contato`.
  4. Contas: pula as que já estão em `migracao_origem`; para cada nova: `criar_titulos(tx, .., NovoTitulo { tipo: Pagar, descricao, contato_id: None, conta_resultado: mapa[cat], conta_titulo: None, centro_custo_id: <Geral>, competencia, vencimento, valor: bruto, desconto_comercial: desconto, parcelas: None, recorrente_meses: None })`; depois cada baixa de `baixas_da_conta` com `gravar_baixa(.., NovaBaixa { data, conta_pagamento, principal: Some(p), encargos: Some(e), desconto: Some(0) })`; `INSERT INTO migracao_origem`.
  5. Resposta `{ "contas": n, "baixas": m, "puladas": k, "contatos": c, "categorias_criadas": ["5.1.7 Cartão", ...] }`; auditoria `registrar(.., "importar", "migracao_origem", entidade, &resposta)`.
- **MIRROR**: `criar` (centro "Geral": `SELECT id FROM centros_custo WHERE entidade_id = ? AND nome = 'Geral' AND ativo = 1`; ausente → 422 "ative o centro de custo Geral para importar").
- **GOTCHA**: baixa com data antes da competência é recusada pela API — por isso `competencia()` usa o 1º pagamento. Corpo grande → `DefaultBodyLimit` da Task 4.
- **VALIDATE**: testes da Task 8.

### Task 8: Testes de integração
- **ACTION**: em `server/tests/api.rs`, novos testes (ver tabela) e as rotas novas no `nao_membro_recebe_404_em_todas_as_rotas` (GET extrato de um banco e POST importacao-antiga).
- **IMPLEMENT**: helper `banco(app, token, e) -> (i64, String)` que cria "Nubank" e devolve id e código; constantes `OFX_EXEMPLO` (SGML, 3 movimentos, um com vírgula decimal), `CSV_EXEMPLO` (`;`, cabeçalho, `"PIX, Fulano"` entre aspas, rodapé de saldo) e `BACKUP_EXEMPLO` com 3 contas (uma aberta, uma paga adiantada, uma paga com juros e com `obs`), categorias com "Cartão", 1 fornecedor.
- **MIRROR**: TEST_STRUCTURE; terminar com `sem_desbalanceados(&db)`.
- **VALIDATE**: `cargo test -p server`.

### Task 9: App — dependências e escolha de arquivo
- **ACTION**: `app/Cargo.toml` (versões com `cargo add`):
```toml
[target.'cfg(not(target_os = "android"))'.dependencies]
rfd = "<atual>"

[target.'cfg(target_family = "wasm")'.dependencies]
wasm-bindgen-futures = "0.4"
```
  Em `app/src/importar.rs`: `fn escolher_arquivo(extensoes: &'static [&'static str], continuar: impl FnOnce(String) + 'static)`:
  - desktop: `rfd::FileDialog::new().add_filter("arquivo", extensoes).pick_file()` → `std::fs::read` → `continuar(formato::texto_do_arquivo(bytes))`;
  - WASM: `wasm_bindgen_futures::spawn_local(async move { if let Some(h) = rfd::AsyncFileDialog::new().add_filter(..).pick_file().await { continuar(formato::texto_do_arquivo(h.read().await)) } })`;
  - Android: a função não compila (`#[cfg(not(target_os = "android"))]`); `Estado.pode-importar` = `!cfg!(target_os = "android")`.
  `formato::texto_do_arquivo(bytes: Vec<u8>) -> String`: UTF-8 (tirando BOM); se inválido, cada byte vira `char` (Latin-1). `shortcut: Windows-1252 difere do Latin-1 em 0x80–0x9F (aspas curvas, €); trocar por encoding_rs se aparecer texto estranho no extrato`. Teste unitário com "SALÁRIO" em Latin-1 e em UTF-8.
- **GOTCHA**: no desktop `pick_file()` bloqueia a thread da interface enquanto a janela está aberta — aceitável (modal). Erro de leitura → `mostrar_erro("Não consegui ler o arquivo.")`. O APK não pode puxar `rfd`.
- **VALIDATE**: `cargo build -p app`, `wasm-pack build app --dev --target web --out-dir web/pkg` e, se o ambiente Android estiver pronto, `cargo apk build -p app --lib`.

### Task 10: App — tela Importar e mapeamento do CSV
- **ACTION**: `app/ui/importar.slint` (`TelaImportar`, `TelaColunasCsv`), callbacks em `estado.slint`, rotas em `app.slint`, item "Importar" em `TelaMais` (visível só com `pode-importar`).
- **IMPLEMENT**: Importar mostra seletor de banco (`Local.bancos`, igual a `pagamento` da baixa) e seletor da conta de pagamento do backup (Dinheiro + bancos). "Escolher arquivo OFX ou CSV": `.ofx` → POST extrato direto; `.csv` → POST `/extrato/previa`, guarda o texto em `Local`, monta 3 ComboBox com `"N · <cabeçalho>"` e abre `colunas-csv`; chute inicial: coluna cujo cabeçalho contém "data" / "hist", "descr" ou "lanç" / "valor". "Importar" → POST com `colunas`. Sucesso → abre a conciliação do banco no mês de `ate`, com aviso "N linhas importadas (M já existiam)". Backup: "Escolher arquivo .json" → `serde_json::from_str` no app (erro → "Este arquivo não é um backup do app antigo.") → POST `importacao-antiga` → resumo na própria tela.
- **MIRROR**: APP_SCREEN_PATTERN; seletores como em `cadastros.rs`.
- **GOTCHA**: não guardar o arquivo em propriedade Slint (texto grande); fica em `Local`. Telas em `ScrollView` com `content-width: self.visible-width`; não usar `width` e `min-width` juntos.
- **VALIDATE**: manual (Validation).

### Task 11: App — tela Conciliação e saldo de abertura
- **ACTION**: `app/src/conciliacao.rs` + `TelaConciliacao` em `importar.slint`; item "Conciliação" em Mais (seletor de banco no topo da tela); "Saldo de abertura" no editar banco (`cadastros.slint`).
- **IMPLEMENT**: Conciliação: seletor de banco + mês com ← → (como DRE, `formato::mes_somar`); cabeçalho "No app em <último dia>: R$" e "Soma do extrato no mês: R$"; lista de linhas com data, descrição, valor e situação. Tocar linha pendente abre painel (mesmo padrão do painel do "?") com: sugestões de lançamento ("Ligar"), de título ("Dar baixa"), "Lançar" (ComboBox de contas analíticas ativas, exceto o próprio banco; ComboBox de centro, padrão Geral, só para contas 4/5) e "Ignorar". Linha conciliada/ignorada: "Ver lançamento" (razonete existente) e "Desfazer". Toda ação → POST → recarrega o mês. Saldo de abertura: campos data e valor (aceita "-" na frente) e "Gravar"; some quando `saldo_abertura_lancamento_id` existe (mostra "Saldo de abertura lançado" + "Ver lançamento").
- **MIRROR**: `abrir_dre`/`mudar_mes_dre`; razonete; formulário de baixa.
- **GOTCHA**: `formato::valor` não aceita sinal — tirar o `-` antes e negar. Pilha do Voltar: abrir conciliação com `daqui()`; depois de ação, recarregar sem empilhar.
- **VALIDATE**: manual.

### Task 12: Ajuda, glossário, `proximo_codigo`, PRD
- **ACTION**: mover `proximo_codigo` para `contabil/src/plano.rs` (com o teste que existir em `app/src/formato.rs`) e usar no app e na migração; textos do "?" de `importar`, `colunas-csv`, `conciliacao` em `app/src/ajuda.rs` (o teste de cobertura de `ajuda.rs` exige texto para toda tela); termos "Conciliação", "Extrato", "Saldo de abertura", "OFX". Ao final, seção "Resultado" neste plano e PRD da Fase 6 → `complete`.
- **VALIDATE**: `cargo test --workspace`; clippy.

---

## Testing Strategy

### Unit Tests (`server/src/extrato.rs`, `server/src/migracao.rs`, `contabil/src/plano.rs`, `app/src/formato.rs`)

| Test | Input | Expected Output | Edge Case? |
|---|---|---|---|
| valor_extrato_aceita_formatos | `-150.00`, `-150,00`, `1.234,56`, `150,00-`, `R$ 12`, `+3000` | −15000, −15000, 123456, −15000, 1200, 300000 | sim |
| valor_extrato_recusa | `abc`, `0,00`, `1,234` | None | sim |
| ofx_sgml_le_movimentos | OFX 1.x sem fechamento, `DTPOSTED` com hora e fuso | 3 linhas, datas e FITID certos, descrição do MEMO | sim |
| ofx_sem_movimento_e_erro | cabeçalho sem STMTTRN | Err | sim |
| csv_com_aspas_e_rodape | `;`, cabeçalho, `"PIX, Fulano"`, última linha "Saldo" | linhas sem o rodapé; descrição com vírgula | sim |
| csv_linhas_iguais_tem_chaves_diferentes | duas tarifas iguais no mesmo dia | chaves `…|0` e `…|1` | sim |
| csv_coluna_inexistente_e_erro | índice 9 numa linha de 3 campos | Err "linha 2: …" | sim |
| backup_sem_bills_e_recusado | `{}` | Err | sim |
| baixas_da_conta_separa_juros | total 100, pays 60 e 45 | (60,0), (40,5) | sim |
| pagamento_so_de_juros_soma_na_anterior | total 100, pays 100 e 3 | (100,3) | sim |
| pagamento_sem_data_usa_vencimento | `paid: 50`, sem `pays` | [(venc, 50)] | sim |
| competencia_e_o_menor_entre_venc_e_pagamento | venc 20/01, pago 15/01 | 15/01 | sim |
| reais_em_float_arredondam | `0.1 + 0.2` | 30 | sim |
| texto_do_arquivo_aceita_latin1 | bytes Latin-1 de "SALÁRIO" | "SALÁRIO" | sim |

### Integration Tests (`server/tests/api.rs`)

| Test | Expected |
|---|---|
| ofx_importado_duas_vezes_nao_duplica | 1ª: importadas 3; 2ª: importadas 0, repetidas 3 |
| csv_importado_com_colunas | linhas com valor e descrição certos; GET do mês lista pendentes |
| extrato_sugere_baixa_existente_ate_5_dias | baixa de R$ 150 em 03/12 no banco; linha −150 em 05/12 sugere o lançamento; linha em 10/12 não |
| baixa_estornada_nao_e_sugerida | baixa + estorno: nenhuma sugestão |
| conciliar_ligando_lancamento | situação "conciliada"; o mesmo lançamento não sugere para outra linha; ligar 2ª vez → 409 |
| conciliar_dando_baixa_no_titulo | título de R$ 150 vence 04/12; linha −150 em 05/12 → título pago, baixa na data da linha, encargos 0, saldo do banco −150 |
| baixa_pela_linha_recusa_tipo_trocado | linha de entrada + título a pagar → 422 |
| conciliar_lancando_tarifa | linha −29,90 + conta 5.2.3 → D 5.2.3 (centro Geral) / C banco; DRE do mês mostra a tarifa |
| ignorar_e_desfazer | ignorada → desfazer → pendente; lançamento ligado continua no razão após desfazer |
| saldo_de_abertura_entra_no_banco_contra_patrimonio | +1.000 → razão do banco 1.000, 3.1 credor; 2ª vez → 409; banco com movimento anterior → 409; negativo inverte |
| backup_antigo_importa_tudo | 3 títulos, baixas certas (juros em 5.2.1, adiantada aceita), "Cartão" vira 5.1.7, contato criado, `obs` na descrição; `sem_desbalanceados` |
| backup_reimportado_pula_contas | 2ª importação: contas 0, puladas 3 |
| backup_com_conta_invalida_nao_importa_nada | 1 conta sem `venc` → 422 e nenhum título novo |
| nao_membro_recebe_404 (ampliado) | extrato e importacao-antiga → 404 |

### Edge Cases Checklist
- [x] Arquivo vazio / sem movimentos → 422 com frase
- [x] Arquivo grande (≥ 2 MB) → `DefaultBodyLimit` 10 MB
- [x] Valor com vírgula, ponto, sinal no fim, R$
- [x] Linhas idênticas no mesmo arquivo; reimportação
- [x] Acesso por não membro → 404
- [x] Baixa estornada não sugere; lançamento já ligado não sugere
- [x] Duas conciliações da mesma linha ao mesmo tempo → `BEGIN IMMEDIATE` + checagem dentro da transação

---

## Validation Commands

### Static Analysis
```bash
cargo clippy --workspace --all-targets -- -D warnings
```
EXPECT: limpo

### Unit + Integration Tests
```bash
cargo test --workspace
```
EXPECT: todos passam (os 95 atuais sem alteração + os novos)

### Builds das plataformas
```bash
cargo build -p app
wasm-pack build app --dev --target web --out-dir web/pkg
API_URL=http://<ip-do-pc>:3000 cargo apk build -p app --lib   # confirma que rfd não entra no Android
```
EXPECT: os três compilam

### Database Validation
```bash
cargo run -p server   # aplica a 0003 — testar numa cópia do contas.db, nunca no do autor sem backup
```
EXPECT: migração aplicada; `SELECT * FROM lancamentos_desbalanceados` vazio

### Manual Validation (navegador em http://localhost:3000 e desktop)
- [ ] Mais › Importar não aparece no APK; aparece no desktop e no navegador
- [ ] Importar um OFX de exemplo → conciliação abre no mês certo; reimportar não duplica
- [ ] CSV: seletores vêm com o chute certo; trocar coluna muda o resultado
- [ ] Linha pendente: ligar, dar baixa, lançar tarifa, ignorar, desfazer; "Ver lançamento" abre o razonete
- [ ] Saldo de abertura + extrato do mês: "No app em 31/12" bate com o saldo final do extrato do banco
- [ ] Backup antigo real do autor (cópia): números do resumo batem com o app antigo (total pago, em aberto por categoria)

---

## Acceptance Criteria
- [ ] Extrato de um mês do autor (OFX ou CSV) importado e todas as linhas conciliadas ou ignoradas
- [ ] Saldo do banco no app = saldo final do extrato no último dia do mês
- [ ] Backup atual importado sem perda: mesmas contas, mesmos totais pagos e em aberto, observações preservadas
- [ ] `lancamentos_desbalanceados` vazio depois de tudo
- [ ] Testes e clippy limpos; builds desktop, web e APK

## Completion Checklist
- [ ] Handlers seguem `exigir_membro` → transação `BEGIN IMMEDIATE` → `registrar` → commit
- [ ] Mensagens de erro em português, 422/409/404 como o resto da API
- [ ] SQL em texto fixo
- [ ] Nenhum float fora de `migracao::centavos`
- [ ] Atalhos com `shortcut:` (CSV débito/crédito, Windows-1252, saldo de abertura errado, título importado não atualiza)
- [ ] Textos novos em `ajuda.rs` para o autor revisar
- [ ] Seção "Resultado" neste plano; PRD atualizado

## Risks
| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| OFX/CSV do banco do autor foge do padrão | Alta | Média | Leitor tolerante + mensagens com número da linha; arquivos reais viram testes assim que chegarem |
| Backup antigo com dados inesperados (campo faltando, valores estranhos) | Média | Alta | Tudo numa transação; erro aponta a conta; testar com cópia do backup real antes |
| `rfd` não compila no WASM/Android do jeito esperado | Média | Média | Dependência por `cfg`; validar os 3 builds na Task 9 antes das telas |
| Arquivo grande trava a interface | Baixa | Baixa | Leitura acontece no servidor; app só envia texto |
| Separar `criar`/`baixar` quebrar comportamento | Baixa | Alta | Os 47 testes do servidor passam sem mudança antes de seguir |

## Notes
- O valor de uma linha do extrato é o que **movimentou o banco**; a conciliação nunca muda esse valor. Por isso a baixa feita a partir da linha usa `encargos: 0` quando o usuário não informa, em vez da sugestão automática de juros.
- O app antigo só tem contas a pagar: não há contas a receber para importar.
- A Fase 6 não depende da Fase 5 (PRD: "with 5"); a Fase 5 está no PR andrelnicolini/contabilidade-acessivel#1.

## Resultado (2026-12-16)

- Tarefas 1–12 feitas. `cargo test --workspace` com 123 testes passando: 14 unitários e 59 de integração no servidor, além dos do `contabil` e do app. `cargo clippy --workspace --all-targets -- -D warnings` limpo. O `wasm-pack build` e o `cargo apk build` compilam. O `cargo-apk` gera e assina o APK e só depois encerra com "Bin is not compatible with Cdylib", porque tenta empacotar também o binário de desktop.
- Conferido no navegador (WASM) com um banco de teste:
  - importar OFX; importar CSV em Latin-1 com `;` dentro de aspas, com as colunas adivinhadas pelo cabeçalho;
  - backup antigo, que criou a categoria Cartão;
  - na conciliação: dar baixa pela linha, lançar uma linha, ver o lançamento, desfazer;
  - saldo de abertura negativo (D Patrimônio / C banco).
- No navegador do app o seletor de arquivos do sistema não aparece. O teste entregou o arquivo ao `<input type=file>` do `rfd` por script. No PC (janela nativa) o seletor não foi aberto de verdade.
- Correção achada no teste: "Voltar" do razonete aberto pela linha do extrato caía em Mais. A tela `linha-extrato` entrou no `voltar()`.
- Fora do que o plano pedia: o painel "lançar" não tem escolha de centro de custo; o servidor usa "Geral" nas contas 4 e 5. A conta sugerida é a primeira despesa (saída) ou a primeira receita (entrada), e o usuário troca na lista.
