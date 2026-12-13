# Plan: Fase 3 — Servidor e banco (SQLite)

## Summary
Transformar o servidor Axum da Fase 1 num backend de verdade: banco SQLite com migrações, login com senha (argon2) e sessão, entidades com acesso por usuário, cadastros (plano de contas, centros de custo, contatos, contas bancárias), gravação de lançamentos vindos do crate `contabil` e trilha de auditoria. Tudo testado por testes de integração que chamam a API sem abrir porta.

## User Story
Como usuário (eu e minha família), quero cadastrar uma vez meus fornecedores, bancos, contas e centros de custo num servidor único, com login próprio, para que qualquer dispositivo veja os mesmos dados e fique registrado quem alterou o quê.

## Problem → Solution
Servidor só com `/health` e dados do app atual presos no `localStorage` → API com banco SQLite único, autenticação, cadastros normalizados (cada dado digitado uma vez) e auditoria.

## Metadata
- **Complexity**: Large
- **Source PRD**: `.claude/PRPs/prds/contas-a-pagar-rust.prd.md`
- **PRD Phase**: 3 — Servidor e banco
- **Estimated Files**: ~13

---

## Decisões do autor (2026-12-13)

| Tema | Decisão |
|---|---|
| Banco | **SQLite** (arquivo `contas.db`), via `sqlx`; SQL mantido portável para PostgreSQL |
| Acesso | **Por entidade**: cada usuário vê só as entidades em que é membro; quem cria a entidade vira membro e pode incluir outros por login |
| Contatos | **Conta contábil única** (2.1.1 / 1.1.3); fornecedor e cliente no mesmo cadastro; saldo por contato virá do título (Fase 4) |
| Bancos | **Subconta automática** por conta bancária: 1.1.2.001, 1.1.2.002… |
| Exclusão | **Inativar** (`ativo = 0`): some das listas, continua no banco. Sem DELETE nesta fase |
| Lançamentos | **Imutáveis** no banco (trigger bloqueia UPDATE/DELETE); correção será por estorno (Fase 4) |

---

## UX Design
N/A: só API. As telas que usam esta API são da Fase 4.

---

## Mandatory Reading

| Priority | File | Lines | Why |
|---|---|---|---|
| P0 | `server/src/main.rs` | all | Servidor atual: `/health`, `ServeDir("app/web")`, bind `0.0.0.0:3000` — manter tudo isso |
| P0 | `contabil/src/plano.rs` | all | `Plano::modelo`, `adicionar`, `analitica`, constantes de contas e `CENTRO_CUSTO_PADRAO` |
| P0 | `contabil/src/lancamento.rs` | all | `Lancamento::novo` (único jeito de criar), `Partida`, `Lado` |
| P1 | `contabil/src/lib.rs` | all | `ErroContabil` com mensagens em português (viram respostas 422) |
| P1 | `.claude/PRPs/plans/fase-2-nucleo-contabil.plan.md` | Notes | Limite: contas fixas 4.2.x/5.2.x não podem ganhar subcontas |

## External Documentation

| Topic | Source | Key Takeaway |
|---|---|---|
| sqlx + SQLite | https://docs.rs/sqlx | Features `runtime-tokio`, `sqlite`, `migrate`, `time`. `SqlitePoolOptions` + `SqliteConnectOptions::from_str(url)?.create_if_missing(true).foreign_keys(true)`; `sqlx::migrate!("./migrations").run(&pool)` |
| argon2 | https://docs.rs/argon2 | `Argon2::default().hash_password(senha, &SaltString::generate(&mut OsRng))` e `verify_password` com `PasswordHash::new` |
| axum 0.8 | https://docs.rs/axum | Rotas com `{id}` (não `:id`); extractor próprio via `FromRequestParts`; testes com `tower::ServiceExt::oneshot` |

```
KEY_INSIGHT: Usar sqlx::query (checado em tempo de execução), não query! (macro).
APPLIES_TO: todas as tasks de banco
GOTCHA: query! exige DATABASE_URL ou cache offline na compilação; atrapalha o build do app e do CI. Os testes de integração cobrem o SQL.

KEY_INSIGHT: SQLite não tem constraint adiada para checar balanceamento no COMMIT.
APPLIES_TO: Task 6
GOTCHA: A garantia de débitos = créditos vem do tipo `contabil::Lancamento` (só existe balanceado) + função única `gravar_lancamento` + view `lancamentos_desbalanceados` verificada nos testes. Triggers impedem alterar/apagar depois.

KEY_INSIGHT: Lancamento NÃO pode implementar Deserialize.
APPLIES_TO: Task 1
GOTCHA: Deserialize criaria um Lancamento sem passar por `Lancamento::novo`, furando a validação. Só Serialize.

KEY_INSIGHT: foreign_keys vem desligado no SQLite.
APPLIES_TO: Task 2
GOTCHA: ligar em SqliteConnectOptions (.foreign_keys(true)), senão as FKs do schema são ignoradas.
```

---

## Patterns to Mirror

- **Nomes** (de `contabil/` e `server/src/main.rs`): domínio em português sem acento nos identificadores (`entidade_id`, `centro_custo`, `gravar_lancamento`); rotas em português com hífen (`/contas-bancarias`, `/centros-custo`).
- **Erros**: biblioteca devolve `Result`; o servidor converte num `ErroApi` com `IntoResponse` → JSON `{"erro": "mensagem em português"}`. `ErroContabil` → 422; não autenticado → 401; entidade de que o usuário não é membro → **404** (não revela que existe); conflito (login repetido) → 409; banco → 500 com mensagem genérica (detalhe só no `eprintln!`).
- **Logging**: `eprintln!` só para erro 500 e para a linha de inicialização, como na Fase 1.
- **Testes**: nomes em português descrevendo a regra (`nao_membro_recebe_404`), como em `contabil`.
- **Dinheiro**: sempre `Centavos` (`i64`) no banco (`INTEGER`) e no JSON (número de centavos).

---

## Files to Change

| File | Action | Justification |
|---|---|---|
| `contabil/Cargo.toml` | UPDATE | `serde` (derive) e `time` com feature `serde` |
| `contabil/src/*.rs` | UPDATE | `Serialize`/`Deserialize` em `Centavos`, `Natureza`, `Conta`, `TipoEntidade`, `Lado`, `Partida`; só `Serialize` em `Lancamento` |
| `server/Cargo.toml` | UPDATE | sqlx, serde, serde_json, argon2, rand, contabil; dev: tower, http-body-util |
| `server/migrations/0001_inicial.sql` | CREATE | Schema completo |
| `server/src/lib.rs` | CREATE | `pub fn app(pool) -> Router` (rotas, estado) e `conectar(url)` |
| `server/src/main.rs` | UPDATE | Só lê `DATABASE_URL` (padrão `sqlite:contas.db`), conecta, migra e sobe `app` |
| `server/src/erro.rs` | CREATE | `ErroApi` + conversões |
| `server/src/auth.rs` | CREATE | Usuários, sessão, extractor `Usuario` |
| `server/src/auditoria.rs` | CREATE | `registrar(tx, ...)` + `GET /auditoria` |
| `server/src/entidades.rs` | CREATE | Entidades, membros, checagem de acesso |
| `server/src/cadastros.rs` | CREATE | Plano de contas, centros de custo, contatos, contas bancárias |
| `server/src/lancamentos.rs` | CREATE | `carregar_plano`, `gravar_lancamento` |
| `server/tests/api.rs` | CREATE | Testes de integração |
| `.gitignore` | UPDATE | `contas.db*` |

## NOT Building

- Títulos (contas a pagar/receber), baixas, parcelas, telas: Fase 4.
- Endpoint para lançamento manual: lançamentos nascem dos eventos na Fase 4; aqui só a função de gravar + testes.
- Papéis (dono/familiar/contador): Should do PRD; todo membro pode tudo na entidade.
- DELETE físico, estorno, troca de senha, recuperação de senha.
- HTTPS: tráfego fica na rede de casa ou dentro do Tailscale (que já criptografa). Shortcut documentado no README na Fase 7.

---

## Step-by-Step Tasks

### Task 1: serde no `contabil`
- **ACTION**: `cargo add serde --features derive -p contabil`; trocar `time` para `features = ["serde"]` (manter `macros` em dev).
- **IMPLEMENT**: `#[derive(Serialize, Deserialize)]` em `Centavos` (como número: `#[serde(transparent)]`), `Natureza`, `Conta`, `TipoEntidade`, `Lado`, `Partida`; `#[derive(Serialize)]` em `Lancamento`. Enums em `snake_case` (`#[serde(rename_all = "snake_case")]`).
- **GOTCHA**: nada de `Deserialize` em `Lancamento` (ver KEY_INSIGHT).
- **VALIDATE**: `cargo test -p contabil` continua com 33 testes passando; compila para wasm.

### Task 2: Schema e conexão
- **ACTION**: `cargo add -p server sqlx --features runtime-tokio,sqlite,migrate,time`, `serde --features derive`, `serde_json`, `argon2`, `rand`, `contabil --path ../contabil`, `time`; dev: `tower --features util`, `http-body-util`.
- **IMPLEMENT** `migrations/0001_inicial.sql` (todas as tabelas `STRICT`):
  ```sql
  CREATE TABLE usuarios (id INTEGER PRIMARY KEY, login TEXT NOT NULL UNIQUE COLLATE NOCASE,
    nome TEXT NOT NULL, senha_hash TEXT NOT NULL, criado_em TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP) STRICT;
  CREATE TABLE sessoes (token TEXT PRIMARY KEY, usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    expira_em TEXT NOT NULL) STRICT;
  CREATE TABLE entidades (id INTEGER PRIMARY KEY, nome TEXT NOT NULL,
    tipo TEXT NOT NULL CHECK (tipo IN ('pessoa_fisica','empresa')),
    criado_em TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP) STRICT;
  CREATE TABLE membros (entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id), PRIMARY KEY (entidade_id, usuario_id)) STRICT;
  CREATE TABLE contas (entidade_id INTEGER NOT NULL REFERENCES entidades(id), codigo TEXT NOT NULL,
    nome TEXT NOT NULL, natureza TEXT NOT NULL, ativo INTEGER NOT NULL DEFAULT 1,
    PRIMARY KEY (entidade_id, codigo)) STRICT;
  CREATE TABLE centros_custo (id INTEGER PRIMARY KEY, entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    nome TEXT NOT NULL, ativo INTEGER NOT NULL DEFAULT 1, UNIQUE (entidade_id, nome)) STRICT;
  CREATE TABLE contatos (id INTEGER PRIMARY KEY, entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    nome TEXT NOT NULL, documento TEXT, email TEXT, telefone TEXT, chave_pix TEXT,
    ativo INTEGER NOT NULL DEFAULT 1) STRICT;
  CREATE TABLE contas_bancarias (id INTEGER PRIMARY KEY, entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    nome TEXT NOT NULL, banco TEXT, agencia TEXT, numero TEXT, conta_codigo TEXT NOT NULL,
    ativo INTEGER NOT NULL DEFAULT 1,
    FOREIGN KEY (entidade_id, conta_codigo) REFERENCES contas(entidade_id, codigo)) STRICT;
  CREATE TABLE lancamentos (id INTEGER PRIMARY KEY, entidade_id INTEGER NOT NULL REFERENCES entidades(id),
    data TEXT NOT NULL, historico TEXT NOT NULL, usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    criado_em TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP) STRICT;
  CREATE TABLE partidas (id INTEGER PRIMARY KEY, lancamento_id INTEGER NOT NULL REFERENCES lancamentos(id),
    entidade_id INTEGER NOT NULL, conta_codigo TEXT NOT NULL,
    lado TEXT NOT NULL CHECK (lado IN ('D','C')), valor INTEGER NOT NULL CHECK (valor > 0),
    centro_custo_id INTEGER REFERENCES centros_custo(id),
    FOREIGN KEY (entidade_id, conta_codigo) REFERENCES contas(entidade_id, codigo)) STRICT;
  CREATE TABLE auditoria (id INTEGER PRIMARY KEY, entidade_id INTEGER REFERENCES entidades(id),
    usuario_id INTEGER REFERENCES usuarios(id), quando TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    acao TEXT NOT NULL, tabela TEXT NOT NULL, registro TEXT NOT NULL, dados TEXT) STRICT;
  CREATE TRIGGER lancamentos_imutaveis BEFORE UPDATE ON lancamentos BEGIN SELECT RAISE(ABORT, 'lançamentos não podem ser alterados; faça um estorno'); END;
  CREATE TRIGGER lancamentos_sem_exclusao BEFORE DELETE ON lancamentos BEGIN SELECT RAISE(ABORT, 'lançamentos não podem ser excluídos; faça um estorno'); END;
  CREATE TRIGGER partidas_imutaveis BEFORE UPDATE ON partidas BEGIN SELECT RAISE(ABORT, 'partidas não podem ser alteradas'); END;
  CREATE TRIGGER partidas_sem_exclusao BEFORE DELETE ON partidas BEGIN SELECT RAISE(ABORT, 'partidas não podem ser excluídas'); END;
  CREATE TRIGGER auditoria_somente_inclusao BEFORE UPDATE ON auditoria BEGIN SELECT RAISE(ABORT, 'auditoria não pode ser alterada'); END;
  CREATE TRIGGER auditoria_sem_exclusao BEFORE DELETE ON auditoria BEGIN SELECT RAISE(ABORT, 'auditoria não pode ser excluída'); END;
  CREATE VIEW lancamentos_desbalanceados AS
    SELECT lancamento_id, SUM(CASE lado WHEN 'D' THEN valor ELSE -valor END) AS diferenca
    FROM partidas GROUP BY lancamento_id HAVING diferenca <> 0;
  ```
  `lib.rs`: `pub async fn conectar(url: &str) -> Result<SqlitePool, sqlx::Error>` com `create_if_missing(true)`, `foreign_keys(true)`, `journal_mode(Wal)`, e roda `migrate!`.
- **GOTCHA**: `sqlite::memory:` cria um banco por conexão: nos testes usar `max_connections(1)`.
- **VALIDATE**: `cargo build -p server`; teste `migracao_cria_tabelas`.

### Task 3: Erros e autenticação
- **IMPLEMENT**:
  - `erro.rs`: `pub enum ErroApi { NaoAutenticado, NaoEncontrado, Conflito(String), Invalido(String), Interno }` + `IntoResponse` + `From<ErroContabil>` (→ Invalido) + `From<sqlx::Error>` (→ Interno, com `eprintln!`).
  - `auth.rs`:
    - `POST /usuarios {login, nome, senha}`: permitido sem login **só se ainda não há usuários** (primeiro acesso); depois exige estar logado. Senha ≥ 8 caracteres; login repetido → 409. Hash argon2.
    - `POST /sessao {login, senha}` → `{token}`; token = 32 bytes aleatórios em hex; expira em 30 dias. Senha errada e login inexistente → mesma resposta 401.
    - `DELETE /sessao` → apaga o token.
    - Extractor `Usuario { id, login }` lendo `Authorization: Bearer <token>` não expirado.
- **GOTCHA**: argon2 é lento de propósito; nos testes, um único usuário por teste basta.
- **VALIDATE**: testes `primeiro_usuario_sem_login`, `segundo_usuario_exige_login`, `login_com_senha_errada_401`, `rota_sem_token_401`, `logout_invalida_token`.

### Task 4: Entidades e acesso
- **IMPLEMENT** (`entidades.rs`):
  - `POST /entidades {nome, tipo}`: em uma transação, cria a entidade, insere o criador em `membros`, grava `Plano::modelo(tipo)` em `contas` e o centro `CENTRO_CUSTO_PADRAO`; audita.
  - `GET /entidades`: só as que o usuário é membro.
  - `POST /entidades/{id}/membros {login}`: inclui outro usuário; audita.
  - `async fn exigir_membro(pool, entidade_id, usuario_id) -> Result<(), ErroApi>`: não membro → `NaoEncontrado` (404). Toda rota `/entidades/{id}/...` chama isto primeiro.
- **VALIDATE**: testes `criar_entidade_semeia_plano_e_centro_geral`, `nao_membro_recebe_404`, `membro_incluido_passa_a_ver`.

### Task 5: Cadastros
- **IMPLEMENT** (`cadastros.rs`), todos sob `/entidades/{id}`, auditando cada escrita (acao `criar`/`alterar`, `dados` = JSON do registro):
  - **Contas**: `GET /contas` (com campo calculado `analitica`); `POST /contas {codigo, nome}`: carrega o `Plano`, chama `plano.adicionar` (valida código, pai, natureza) e **recusa se a conta-pai já tem partidas** ("a conta X já tem lançamentos; crie a subconta antes de lançar"); também recusa subconta sob 4.2.1, 4.2.2, 5.2.1, 5.2.2 (contas fixas dos eventos). `PATCH /contas/{codigo} {nome?, ativo?}`.
  - **Centros de custo**: `GET`, `POST {nome}`, `PATCH /centros-custo/{cc} {nome?, ativo?}`. Nome repetido → 409.
  - **Contatos**: `GET` (só ativos; `?inativos=true` traz todos), `POST {nome, documento?, email?, telefone?, chave_pix?}`, `PATCH /contatos/{c}`.
  - **Contas bancárias**: `POST {nome, banco?, agencia?, numero?}` cria a subconta `1.1.2.NNN` (próximo número livre, 3 dígitos) com o nome da conta bancária, na mesma transação; `GET`; `PATCH {nome?, ativo?}` (renomear muda também o nome da subconta).
- **GOTCHA**: 1.1.2 deixa de ser analítica depois do primeiro banco; se 1.1.2 já tiver partidas, o cadastro do banco é recusado pela mesma regra da conta-pai.
- **VALIDATE**: testes `banco_cria_subconta_e_1_1_2_vira_sintetica`, `subconta_em_conta_com_lancamentos_e_recusada`, `subconta_em_conta_fixa_de_juros_e_recusada`, `contato_inativado_some_da_lista`, `centro_custo_repetido_409`, `toda_escrita_gera_auditoria`.

### Task 6: Lançamentos e auditoria
- **IMPLEMENT**:
  - `lancamentos.rs`: `pub async fn carregar_plano(conn, entidade_id) -> Result<Plano, ErroApi>` (contas ordenadas por quantidade de segmentos e código, passando por `Plano::adicionar`); `pub async fn gravar_lancamento(tx, entidade_id, usuario_id, &Lancamento) -> Result<i64, ErroApi>` (resolve nome do centro de custo → id ativo da entidade; insere cabeçalho e partidas; audita).
  - `auditoria.rs`: `pub async fn registrar(tx, entidade_id: Option<i64>, usuario_id, acao, tabela, registro, dados: serde_json::Value)`; `GET /entidades/{id}/auditoria?limite=100` (mais recentes primeiro).
- **VALIDATE**: testes `lancamento_gravado_fica_balanceado` (view vazia), `lancamento_nao_pode_ser_alterado_nem_excluido` (UPDATE/DELETE direto falha), `centro_custo_inexistente_na_gravacao_e_recusado`.

### Task 7: main.rs e checagem final
- **IMPLEMENT**: `main.rs` lê `DATABASE_URL` (padrão `sqlite:contas.db`), `conectar`, `app(pool)`, bind `0.0.0.0:3000`, `/health` e `ServeDir("app/web")` continuam funcionando. Incluir `contas.db*` no `.gitignore`.
- **VALIDATE**: subir o servidor; `/health` responde; app desktop da Fase 1 continua mostrando "Servidor: ok".

---

## Testing Strategy

### Integration Tests (`server/tests/api.rs`)
Cada teste: `conectar("sqlite::memory:")` (1 conexão) → `app(pool)` → requisições com `oneshot`. Helper `async fn logado() -> (Router, token)`.

### Edge Cases Checklist
- [ ] Token expirado ou inventado → 401
- [ ] Entidade de outro usuário → 404 em todas as rotas
- [ ] Login com maiúsculas/minúsculas diferentes (COLLATE NOCASE)
- [ ] Senha curta → 422
- [ ] Banco 1.1.2.999 → próximo número continua correto
- [ ] UPDATE/DELETE direto em lançamento, partida ou auditoria → abortado pelo trigger

---

## Validation Commands

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p contabil --target wasm32-unknown-unknown
```
EXPECT: tudo passa; zero avisos; `contabil` segue compilando para wasm.

### Manual Validation
- [ ] `cargo run -p server` cria `contas.db` na raiz e responde `/health`
- [ ] `cargo run -p app` continua mostrando "Servidor: ok"

---

## Acceptance Criteria
- [ ] Todas as tasks concluídas e testes passando
- [ ] Nenhum endpoint de entidade acessível por não membro
- [ ] Toda escrita gera linha de auditoria na mesma transação
- [ ] Lançamentos, partidas e auditoria imutáveis no banco
- [ ] PRD: Fase 3 `complete`

## Risks
| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| Escopo grande para uma fase | M | Atraso | Ordem das tasks permite parar após a Task 4 com algo funcional |
| HTTP sem TLS na rede local expõe senha no Wi-Fi | M | Senha capturada por alguém na mesma rede | Usar via Tailscale fora de casa; HTTPS na Fase 7 |
| argon2 deixa testes lentos | L | CI mais lento | Um usuário por teste |
| Divergência entre `Plano` em memória e tabela `contas` | L | Validação errada | Plano sempre recarregado do banco antes de validar (`carregar_plano`) |

## Notes
- Confidence: 7/10. Muitas peças, mas cada uma é padrão.

### Resultado (2026-12-13)
- `cargo test --workspace`: 33 (contabil) + 24 (server/tests/api.rs) passando; clippy `-D warnings` limpo; `contabil` compila para wasm.
- Manual: `server.exe` criou `contas.db`, `/health` ok, `/` (página wasm) 200, fluxo usuário → sessão → entidade → banco (1.1.2.001) → auditoria com UTF-8 correto.
- Desvios do plano:
  - Coluna `natureza` removida de `contas`: sai do código (`Natureza::do_codigo`), um dado a menos para ficar inconsistente.
  - `argon2` 0.5 com o `OsRng` dele para sal e token; sem o crate `rand`.
  - `Lancamento` sem `Serialize` (não foi preciso; evita a feature `serde` do `time`).
  - `gravar_lancamento` valida todas as partidas antes de gravar, então nada fica pela metade mesmo sem transação.
  - `POST /usuarios` checa o token antes de abrir a transação: com banco em memória (1 conexão) a ordem inversa travava 30 s.
  - Listas de contas também aceitam `?inativos=true`, como os outros cadastros.
  - `[profile.dev.package.argon2]` com `opt-level = 3` no workspace: testes de 30 s para 0,5 s.
- Limites conhecidos: login inexistente responde um pouco mais rápido que senha errada (dá para descobrir logins medindo o tempo); PATCH de contato não limpa campo opcional (só troca); renomear a subconta de um banco direto em `/contas` não renomeia o banco.
- O README menciona PostgreSQL (escrito antes desta decisão) e o roteiro está desatualizado; o usuário optou por deixar o README como está por enquanto.
