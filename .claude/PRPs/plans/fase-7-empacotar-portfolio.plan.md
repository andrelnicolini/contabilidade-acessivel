# Plan: Fase 7 — Empacotar para portfólio

## Summary
Deixar o projeto pronto para alguém de fora baixar, abrir e entender em até 15 minutos:
- um instalador Windows em que o app abre o servidor sozinho;
- um APK que serve para qualquer servidor, com o endereço digitado na tela de login;
- a versão web, que já é servida pelo próprio servidor;
- um botão "dados de exemplo" para ver o app cheio logo de cara;
- uma Release no GitHub montada por GitHub Actions;
- um README novo, com prints, arquitetura, guia do Tailscale e o aviso de que o código foi escrito com IA.

## User Story
Como recrutador ou pessoa curiosa, quero instalar o app no Windows (ou no celular), ver dados de exemplo e entender a contabilidade por trás, sem compilar nada, para avaliar o projeto em poucos minutos.
Como autor, quero o mesmo instalador e o mesmo APK para o meu uso diário, com o celular acessando o PC pelo Tailscale.

## Problem → Solution
Hoje, para usar o app, é preciso compilar com Rust, iniciar o servidor num terminal na raiz do repositório e compilar um APK com o endereço do servidor embutido. O README fala da Fase 1 e de PostgreSQL. Não há CI.
Depois desta fase: baixa-se o instalador ou o APK da Release, abre-se o app e cria-se a entidade de exemplo. O README mostra o que o app faz e como funciona por dentro, e os testes rodam a cada PR.

## Metadata
- **Complexity**: Large (servidor, app, empacotamento, CI e documentação; cerca de 20 arquivos)
- **Source PRD**: `.claude/PRPs/prds/contas-a-pagar-rust.prd.md`
- **PRD Phase**: 7 — Empacotar para portfólio
- **Estimated Files**: 20 (8 novos, 4 movidos)

## Decisões do autor (2026-12-16)
| Pergunta | Escolha |
|---|---|
| Servidor no instalador Windows | O app liga o servidor: um instalador só; ao abrir no PC, o app inicia o servidor junto se não houver um rodando |
| Endereço do servidor no app | Campo "Servidor" na tela de login, lembrado no aparelho; o navegador não tem o campo (usa o próprio site) |
| Dados de exemplo | Botão na tela de entidades cria "Exemplo (demonstração)" com meses de contas, pagamentos e um extrato para conciliar; os prints saem dela |
| Arquivos do app antigo (Electron) na raiz | Mover para `legado/`, com nota no README |
| Download | Release no GitHub montada por GitHub Actions numa tag `v*`; CI de testes em cada push/PR |

### Decisões derivadas (Claude; o autor confere no fim)
| Ponto | Escolha | Por quê |
|---|---|---|
| Onde fica o banco do servidor embutido | `%APPDATA%\contabilidade-acessivel\contas.db`, a mesma pasta da `sessao.json` | A pasta de instalação (Program Files) não é gravável; o banco sobrevive a atualizar ou desinstalar o app |
| Quando o app sobe o servidor | Só no PC (não no navegador nem no Android), e só se o endereço configurado for local (`127.0.0.1`/`localhost`) e nada responder em `/health` | `cargo run -p server` em desenvolvimento continua valendo: o app acha o servidor rodando e não sobe outro |
| Porta e interface do servidor embutido | `0.0.0.0:3000`, igual ao `server` | O celular precisa alcançar o PC. O Windows pergunta pelo firewall na 1ª vez; o README avisa |
| Fechar o app no PC | Fecha também o servidor embutido | Aceito para portfólio. Para o celular usar o PC sem o app aberto, rodar `server.exe` (vai no instalador) |
| Formato do endereço digitado | Aceita `192.168.0.10:3000`, `http://…`, com ou sem `/` no fim; sem porta, assume 3000 | Menos erro de digitação no celular |
| Entidade de exemplo | Rota `POST /entidades/exemplo`, montada no servidor numa transação, com as funções internas já existentes; 409 se o usuário já tiver uma | Uma chamada só, testável; não cria lixo repetido |
| Datas do exemplo | Relativas a hoje (3 meses para trás até 1 mês à frente) | Os prints e quem testa veem "vencidos", "a pagar em 7 dias" e um DRE do mês sempre preenchidos |
| Ferramenta do instalador | `cargo-packager`, formato NSIS (.exe) | Feito para apps Rust; não exige WiX; inclui pastas de recurso (a versão web) |
| Assinatura do APK da Release | Chave de debug do próprio runner (sem segredo no repositório) | Basta para instalar com "fontes desconhecidas"; Play Store está fora do escopo (PRD) |
| Id do APK | `dev.contabilidadeacessivel.app`, rótulo "Contabilidade acessível" | `dev.contasapagar.teste` parece rascunho. O APK de teste antigo fica instalado à parte; o README manda desinstalar |
| Versão | `1.0.0` nos três crates; tag `v1.0.0` | Fecha o roteiro do PRD |

---

## UX Design

### Before
```
Recrutador: clona o repositório → instala Rust, wasm-pack, Android SDK → compila 3 coisas
            → abre um terminal para o servidor → cria tudo à mão para ver alguma tela.
Celular: APK compilado com o IP do PC dentro.
```

### After
```
Release v1.0.0
  ├ Contabilidade-acessivel_1.0.0_x64-setup.exe   (app + server.exe + versão web)
  ├ contabilidade-acessivel-1.0.0.apk
  └ contabilidade-acessivel-web-1.0.0.zip

┌ Entrar ─────────────────────────────┐      ┌ De quem são as contas? ─────────────┐
│ Servidor  [192.168.0.10:3000      ] │      │ Casa                    Pessoa física│
│ Login     [                       ] │  →   │ [Criar dados de exemplo]             │
│ Senha     [                       ] │      │ Cria "Exemplo (demonstração)" com    │
│ [Entrar]                            │      │ contas, pagamentos e um extrato.     │
└─────────────────────────────────────┘      └──────────────────────────────────────┘
(no navegador o campo Servidor não aparece; no PC já vem 127.0.0.1:3000)
```

### Interaction Changes
| Touchpoint | Before | After | Notes |
|---|---|---|---|
| Abrir o app no PC | Falha "Sem conexão" se o servidor não estiver rodando | O app inicia o servidor e entra normalmente | Só se o endereço for local |
| Login | Login e senha | + "Servidor" (PC e Android) | Lembrado mesmo depois de "Sair" |
| Entidades | Só "Nova" | + "Criar dados de exemplo" | Some se o usuário já tem a entidade de exemplo (409 vira aviso) |
| GitHub | Nada para baixar; sem CI | Release com 3 arquivos; testes em cada PR | Release só numa tag criada pelo autor |

---

## Mandatory Reading

| Priority | File | Lines | Why |
|---|---|---|---|
| P0 | `server/src/main.rs` | all | Hoje abre `contas.db` e `app/web` relativos à pasta atual; vira `server::servir` |
| P0 | `server/src/lib.rs` | 26-60 | `conectar`, `app`, `/health`, onde entram a rota nova e `servir` |
| P0 | `app/src/api.rs` | 1-20 | `base()` fixo na compilação; passa a ler o endereço salvo |
| P0 | `app/src/sessao.rs` | all | Onde o endereço fica guardado; `apagar()` no "Sair" não pode perder o servidor |
| P0 | `app/src/lib.rs` | `iniciar`, `entrar`, `sair`, `sem_sessao`, `run`, `android_main` | Pontos onde o endereço e o servidor embutido entram |
| P1 | `server/src/entidades.rs` | 34-73 | `criar`: o exemplo cria a entidade do mesmo jeito |
| P1 | `server/src/titulos.rs` | `criar_titulos`, `gravar_baixa`, `NovoTitulo`, `NovaBaixa` | Reusados pelo exemplo (já `pub(crate)` desde a Fase 6) |
| P1 | `server/src/extrato.rs` | 216-258 | Gravação das linhas do extrato (`INSERT OR IGNORE …`); separar para o exemplo reusar |
| P1 | `server/src/cadastros.rs` | `criar_banco`, `saldo_abertura` | Extrair funções internas para o exemplo |
| P1 | `server/src/migracao.rs` | handler `importar` | Modelo de rota que monta muitos títulos numa transação, com auditoria |
| P1 | `app/ui/inicio.slint` | 18-93 | `TelaLogin`, `TelaEntidades` |
| P1 | `app/Cargo.toml` | all | Metadados do Android, alvos por plataforma; recebe `[package.metadata.packager]` |
| P2 | `README.md` | all | Reescrito inteiro |
| P2 | `.gitignore` | all | A linha `index.html` era do app antigo e ignora qualquer `index.html` novo |

## External Documentation

| Topic | Source | Key Takeaway |
|---|---|---|
| cargo-packager | https://github.com/crabnebula-dev/cargo-packager · https://docs.crabnebula.dev/packager/configuration | `cargo install cargo-packager --locked`; config em `[package.metadata.packager]`; formato `nsis`; `resources` vão ao lado do .exe; não compila sozinho: usar `before-packaging-command` |
| NSIS no Windows | https://v2.tauri.app/distribute/windows-installer/ | O bundler da mesma família baixa o NSIS 3 quando falta; confirmar na 1ª execução local (ver GOTCHA da Task 8) |
| NDK no GitHub Actions | https://github.com/nttld/setup-ndk · https://github.com/actions/runner-images | Fixar o NDK (r30, igual ao do autor) e exportar `ANDROID_NDK_ROOT`; o SDK já vem no runner |

```
KEY_INSIGHT: cargo-apk gera e assina o APK e depois entra em pânico ("Bin is not compatible with Cdylib") porque também tenta o [[bin]] de desktop.
APPLIES_TO: Tasks 9 e 10
GOTCHA: usar `cargo apk build -p app --release --lib` (o README da Fase 1 já usava `--lib`); sem `--lib` o passo do CI falha mesmo com o APK pronto.

KEY_INSIGHT: o `rfd` no Linux puxa GTK3; Slint/winit no Linux pedem libs de sistema.
APPLIES_TO: Task 10 (CI)
GOTCHA: rodar testes e clippy num runner windows-latest (a plataforma do autor) evita instalar pacotes apt.
```

---

## Patterns to Mirror

### NAMING_CONVENTION
```rust
// SOURCE: server/src/lib.rs:52-60: rotas em português, kebab-case, sob /entidades
.route("/entidades", get(entidades::listar).post(entidades::criar))
.route("/entidades/{id}/contas-bancarias/{item}", patch(c::alterar_banco))
```
A rota nova fica em `/entidades/exemplo`, registrada **antes** de `/entidades/{id}…`. O axum 0.8 prioriza o segmento literal, mas declarar antes deixa isso claro na leitura.

### ERROR_HANDLING
```rust
// SOURCE: server/src/extrato.rs (conciliar): regra violada → 409/422 com frase em português
return Err(ErroApi::Conflito("esta linha já foi conciliada; desfaça antes de conciliar de novo".into()));
```
No app, o erro chega pela faixa vermelha (`mostrar_erro`), sem tratamento extra.

### LOGGING_PATTERN
```rust
// SOURCE: server/src/main.rs:13: o servidor só fala no console ao subir
eprintln!("servidor em http://0.0.0.0:3000 (banco: {url})");
```
O servidor embutido não tem console (o app usa `windows_subsystem = "windows"`). Se ele não conseguir subir, o app mostra o erro na faixa vermelha.

### REPOSITORY_PATTERN
```rust
// SOURCE: server/src/migracao.rs (importar): uma transação, funções internas, auditoria no fim
let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
let criado = criar_titulos(&mut tx, entidade, usuario.id, &novo).await?;
gravar_baixa(&mut tx, entidade, usuario.id, titulo, &baixa).await?;
registrar(&mut tx, Some(entidade), Some(usuario.id), "importar", "titulos", 0, &resposta).await?;
tx.commit().await?;
```

### SERVICE_PATTERN
```rust
// SOURCE: app/src/lib.rs (criar_entidade): ação da tela → api::post → abrir a entidade criada
api::post("/entidades", json!({ "nome": nome, "tipo": tipo }), |v| abrir_entidade(n(&v["id"]), s(&v["nome"])));
```

### TEST_STRUCTURE
```rust
// SOURCE: server/tests/api.rs (backup_antigo_importa_tudo)
#[tokio::test]
async fn backup_antigo_importa_tudo() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (s, v) = importar_backup(&app, &token, e, backup_exemplo()).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    ...
    sem_desbalanceados(&db).await;
}
```
Testes puros ficam em `#[cfg(test)] mod tests` do próprio módulo (ex.: `app/src/formato.rs`).

---

## Files to Change

| File | Action | Justification |
|---|---|---|
| `legado/index.html`, `legado/main.js`, `legado/package.json`, `legado/package-lock.json` | MOVE (`git mv`) | Decisão do autor |
| `.gitignore` | UPDATE | Tirar `index.html` e `pkg` soltos (eram do Electron); manter `node_modules/`, `dist/`, `app/web/pkg/` |
| `server/src/lib.rs` | UPDATE | `pub async fn servir(url_banco, pasta_web, endereco)`; `mod exemplo;`; rota `/entidades/exemplo` |
| `server/src/main.rs` | UPDATE | Só lê `DATABASE_URL`/`WEB_DIR` e chama `server::servir` |
| `server/src/exemplo.rs` | CREATE | Entidade de exemplo (dados relativos a hoje) |
| `server/src/entidades.rs`, `server/src/cadastros.rs`, `server/src/extrato.rs` | UPDATE | Extrair `inserir_entidade`, `inserir_banco`, `gravar_saldo_abertura`, `gravar_linhas` dos handlers |
| `server/tests/api.rs` | UPDATE | Testes do exemplo |
| `app/Cargo.toml` | UPDATE | `server` + `tokio` só no desktop; id/rótulo do Android; `[package.metadata.packager]`; versão 1.0.0 |
| `app/src/servidor_local.rs` | CREATE | Sobe o servidor embutido no PC quando precisa |
| `app/src/api.rs` | UPDATE | `base()` lê o endereço salvo (fora do navegador) |
| `app/src/formato.rs` | UPDATE | `endereco_servidor(texto) -> Option<String>` + teste |
| `app/src/sessao.rs` | UPDATE | `pasta()` exportada para o servidor embutido |
| `app/src/lib.rs` | UPDATE | Endereço no login e no "Sair"; botão de exemplo; chamar o servidor local em `run()` |
| `app/ui/estado.slint`, `app/ui/inicio.slint` | UPDATE | Campo "Servidor" no login; botão "Criar dados de exemplo" |
| `app/src/ajuda.rs` | UPDATE | Texto de "login" e "entidades" citando o servidor e o exemplo |
| `app/icone.png`, `scripts/icone.py`, `scripts/empacotar.ps1` | CREATE | Ícone do instalador e passo de build antes do empacotamento |
| `contabil/Cargo.toml`, `server/Cargo.toml` | UPDATE | Versão 1.0.0 |
| `.github/workflows/ci.yml` | CREATE | Testes + clippy em push e PR |
| `.github/workflows/release.yml` | CREATE | Instalador, APK e zip web numa tag `v*`, anexados à Release |
| `docs/prints/*` | CREATE | Prints do README |
| `README.md` | UPDATE (reescrever) | Portfólio: o que é, prints, baixar e usar, Tailscale, arquitetura, como compilar, aviso de IA |
| `.claude/PRPs/prds/contas-a-pagar-rust.prd.md` | UPDATE | Fase 7 `in-progress` → `complete` no fim; decisões no log |

## NOT Building

- Hospedar uma demonstração pública na internet (o PRD fixa servidor no PC do autor).
- Assinatura de código do instalador Windows (o SmartScreen avisa "editor desconhecido"; o README explica "Mais informações → Executar assim mesmo").
- APK assinado com chave própria e publicação em loja.
- Servidor como serviço do Windows, que rodaria com o app fechado (o `server.exe` no instalador resolve para quem quiser).
- Atualização automática do app.
- Instalador para Linux ou macOS.

---

## Step-by-Step Tasks

### Task 1: Arquivos do app antigo em `legado/`
- **ACTION**: `git mv index.html main.js package.json package-lock.json legado/`; acertar `.gitignore`.
- **IMPLEMENT**: no `.gitignore`, remover as linhas `index.html` e `pkg` e manter `target/`, `node_modules/`, `dist/`, `app/web/pkg/` e `contas.db*`. Conferir com `git status --ignored` que `app/web/index.html` continua versionado e que `legado/` entra.
- **GOTCHA**: `dist/` e `node_modules/` (saída do Electron) continuam na raiz, ignorados. Não apagar: são do autor.
- **VALIDATE**: `git status` mostra 4 renomeações; `cargo build --workspace` não muda.

### Task 2: `server::servir` e caminhos configuráveis
- **ACTION**: tirar a subida do servidor de `main.rs` e pôr em `lib.rs`.
- **IMPLEMENT**:
  ```rust
  /// Abre o banco, aplica as migrações e atende em `endereco` (ex.: "0.0.0.0:3000"), servindo a versão web de `pasta_web`.
  pub async fn servir(url_banco: &str, pasta_web: &std::path::Path, endereco: &str) -> std::io::Result<()>
  ```
  Erros de banco e de porta voltam como `io::Error` com frase em português. Dentro, chamar `conectar`, montar `app(db).fallback_service(ServeDir::new(pasta_web))`, fazer `TcpListener::bind` e `axum::serve`.
  `main.rs` passa a ler `DATABASE_URL` (padrão `sqlite:contas.db`) e `WEB_DIR`. Se `WEB_DIR` não vier, usa `app/web` quando a pasta existir, senão a pasta `web` ao lado do `server.exe`, como no instalador. Depois chama `servir(...)` com `0.0.0.0:3000`, mantém o `eprintln!` e encerra com mensagem em caso de erro.
- **MIRROR**: LOGGING_PATTERN.
- **IMPORTS**: `tower_http::services::ServeDir` passa de `main.rs` para `lib.rs`.
- **GOTCHA**: SQLite com caminho absoluto no Windows. `sqlite:C:/…` falhou na Fase 6 com "unable to open database file". Montar a URL como `sqlite://` + caminho com `/` (ex.: `sqlite://C:/Users/x/AppData/Roaming/contabilidade-acessivel/contas.db`) e testar no PC antes de seguir. Se ainda falhar, abrir com `SqliteConnectOptions::new().filename(caminho)` numa variante `conectar_arquivo(&Path)`.
- **VALIDATE**: `cargo run -p server` da raiz abre a versão web em http://127.0.0.1:3000 como antes; os testes passam.

### Task 3: Rota da entidade de exemplo
- **ACTION**: criar `server/src/exemplo.rs` com `pub async fn criar(State, Usuario) -> Resultado<(StatusCode, Json<Value>)>` e registrar `.route("/entidades/exemplo", post(exemplo::criar))`.
- **IMPLEMENT**: uma transação `BEGIN IMMEDIATE`:
  1. 409 se o usuário já for membro de uma entidade chamada `Exemplo (demonstração)`.
  2. Criar a entidade pessoa física com esse nome, como `entidades::criar` faz: extrair o corpo dele para `pub(crate) async fn inserir_entidade(tx, usuario, nome, tipo) -> Resultado<i64>` e reusar.
  3. Criar a conta bancária "Banco Exemplo" com `inserir_banco`, extraída do handler `criar_banco` do mesmo jeito.
  4. Lançar o saldo de abertura de R$ 3.000,00 no primeiro dia de 3 meses atrás. Para isso, extrair de `cadastros::saldo_abertura` a função `pub(crate) gravar_saldo_abertura`.
  5. Criar os títulos com `criar_titulos`, a partir de `hoje()`:
     - aluguel mensal de R$ 1.200 (recorrente, 4 meses), categoria de moradia;
     - luz e mercado de cada mês, com valores fixos diferentes;
     - salário a receber de R$ 4.500 (recorrente);
     - uma compra parcelada em 3 vezes.
  6. Dar baixas com `gravar_baixa` nos meses passados pelo Banco Exemplo, deixando em aberto uma conta vencida (para "Vencidos") e as do mês que vem. Uma das baixas sai com atraso e encargos, para o razonete mostrar juros.
  7. Gravar o extrato do mês atual com `extrato::gravar_linhas`, separada de `importar` nesta task: uma linha igual a uma baixa já feita (sugestão "Ligar"), uma tarifa de R$ 29,90 sem lançamento (para "Lançar") e uma linha igual a uma conta em aberto (sugestão "Dar baixa").
  8. Registrar a auditoria `criar` em `entidades` com `{"exemplo": true}`.

  A resposta é `{id, nome, tipo}`, igual a `POST /entidades`, com status 201. Os valores ficam em `const` no topo do módulo, com um comentário dizendo que são fictícios.
- **MIRROR**: REPOSITORY_PATTERN, NAMING_CONVENTION.
- **GOTCHA**:
  - A competência não pode ser depois da baixa.
  - Datas no futuro não recebem baixa.
  - Todas as datas saem de `hoje()` com `time`; não fixar ano.
  - Usar só categorias que existem no plano PF (conferir os códigos 4.x/5.x em `contabil/src/plano.rs`); não criar contas.
- **VALIDATE**: os testes da Task 4.

### Task 4: Testes de integração do exemplo
- **IMPLEMENT** em `server/tests/api.rs`:
  - `exemplo_cria_entidade_com_dados_balanceados`: 201; a entidade aparece em `GET /entidades`; o DRE do mês tem receitas e despesas maiores que zero; há título vencido na rota de vencidos da Fase 4A; o extrato do mês tem 3 linhas, e pelo menos uma tem sugestão de lançamento e outra de título; `sem_desbalanceados`.
  - `exemplo_so_uma_vez`: a segunda chamada devolve 409.
  - `exemplo_exige_login`: sem token, 401.
- **VALIDATE**: `cargo test -p server`.

### Task 5: Endereço do servidor no app
- **ACTION**: o endereço passa a ser lido em tempo de execução, fora do navegador.
- **IMPLEMENT**:
  - `formato::endereco_servidor(texto) -> Option<String>`: tira espaços e `/` do fim; põe `http://` se faltar; põe `:3000` se não houver porta; recusa texto vazio ou com espaço no meio. Testes: `"192.168.0.10"` → `"http://192.168.0.10:3000"`; `"http://pc.tail1234.ts.net:3000/"` → sem a barra; `"https://x:8443"` fica igual; `""` → `None`.
  - `sessao.json` ganha a chave `servidor`. Em `lib.rs`:
    - `sair()` e `sem_sessao()` regravam `{ "servidor": … }` no lugar de apagar tudo;
    - `entrar` grava o servidor digitado antes de chamar `/sessao`.
  - `api::base()`, fora do WASM, devolve `crate::local(|l| s(&l.sessao["servidor"]))`; se estiver vazio, usa `option_env!("API_URL")` e, por fim, `http://127.0.0.1:3000`. Para o retorno, `String` em vez de `&'static str`.
  - Tela: `Estado.pode-escolher-servidor: bool` (falso no WASM) e `Estado.servidor: string`. Em `TelaLogin`, o campo "Servidor (ex.: 192.168.0.10:3000)" fica antes do Login. `entrar`/`criar-usuario` passam a ler o servidor do Estado, sem mudar a assinatura dos callbacks.
- **MIRROR**: SERVICE_PATTERN.
- **GOTCHA**: o token vale só no servidor que o emitiu. Ao trocar o endereço, descartar o token salvo, que já é o efeito do `sair`.
- **VALIDATE**: teste unitário de `endereco_servidor`; `cargo build -p app`; WASM compila sem o campo.

### Task 6: Servidor embutido no PC
- **ACTION**: criar `app/src/servidor_local.rs` com `#[cfg(not(any(target_family = "wasm", target_os = "android")))]` e dependências só desse alvo em `app/Cargo.toml`:
  ```toml
  [target.'cfg(not(any(target_family = "wasm", target_os = "android")))'.dependencies]
  server = { path = "../server" }
  tokio = { version = "1", features = ["rt-multi-thread", "net"] }
  ```
- **IMPLEMENT**: `pub fn iniciar_se_preciso(endereco: &str)`:
  - se o host não for `127.0.0.1`/`localhost`, retorna;
  - se `TcpStream::connect_timeout(127.0.0.1:porta, 300 ms)` conectar, retorna (já há servidor);
  - senão, cria a pasta `%APPDATA%\contabilidade-acessivel` (a mesma lógica de `sessao.rs`, exportada como `sessao::pasta()`);
  - abre um `std::thread` com um runtime tokio que roda `server::servir(url, &exe_dir.join("web"), "0.0.0.0:porta")`;
  - se `servir` falhar (porta ocupada por outro programa, banco ilegível), manda a mensagem para a tela com `slint::invoke_from_event_loop(|| mostrar_erro(...))`.

  Chamar em `run()` antes de `iniciar()`, com o endereço salvo. Nessa ordem a 1ª chamada da API pode chegar antes do servidor estar pronto: esperar a porta aceitar conexão (até 5 s, `connect` a cada 100 ms) dentro de `iniciar_se_preciso` antes de devolver.
- **GOTCHA**:
  - `server` puxa axum e sqlx para o app de desktop; o executável cresce. Aceito.
  - Em `cargo run -p app` sem servidor rodando, o app usa o banco de `%APPDATA%` e não o `contas.db` da raiz. O README de desenvolvimento manda iniciar `cargo run -p server` antes.
  - Na 1ª vez, o firewall do Windows pergunta sobre `contas-a-pagar.exe`. Quem só usa no PC pode negar; o celular precisa de "Permitir".
- **VALIDATE**: com `server` parado, `cargo run -p app --release` entra e cria dados em `%APPDATA%\contabilidade-acessivel\contas.db`; com `cargo run -p server` rodando, o app não sobe outro (sem erro de porta).

### Task 7: Botão "Criar dados de exemplo"
- **IMPLEMENT**:
  - `Estado.criar-exemplo()`; em `TelaEntidades`, um `Button` "Criar dados de exemplo" com uma nota curta, mostrado só se nenhuma entidade se chamar "Exemplo (demonstração)". Para isso, `Estado.tem-exemplo: bool`, preenchido em `carregar_entidades`.
  - Rust: `api::post("/entidades/exemplo", json!({}), |v| abrir_entidade(n(&v["id"]), s(&v["nome"])))`.
  - `ajuda.rs`: completar os textos de "entidades" (o exemplo) e de "login" (o servidor).
- **VALIDATE**: no navegador, o botão cria a entidade e abre o Início com números diferentes de zero.

### Task 8: Instalador Windows (`cargo-packager`)
- **ACTION**: configurar em `app/Cargo.toml`:
  ```toml
  [package.metadata.packager]
  product-name = "Contabilidade acessível"
  identifier = "dev.contabilidadeacessivel.app"
  formats = ["nsis"]
  before-packaging-command = "powershell -File scripts/empacotar.ps1"
  binaries = [{ path = "contas-a-pagar", main = true }, { path = "server", main = false }]
  resources = [{ src = "web", target = "web" }]
  icons = ["icone.png"]
  out-dir = "../target/instalador"
  ```
  O nome exato das chaves deve ser conferido na referência de configuração do cargo-packager na hora de implementar: o esquema mudou entre versões.
- **IMPLEMENT**:
  - `scripts/empacotar.ps1`: `wasm-pack build app --release --target web --out-dir web/pkg`, depois `cargo build --release -p app -p server`, e copia `server.exe` para onde o packager procura os binários (`target/release`).
  - `app/icone.png` (256×256): gerar uma vez com `scripts/icone.py`, um script Python sem dependência (zlib + struct; o Pillow não está instalado), com um razonete "T" simples em cor sólida, e versionar o PNG.
- **GOTCHA**:
  - Se o cargo-packager não baixar o NSIS sozinho, instalar com `winget install NSIS.NSIS` localmente e com `choco install nsis` no CI.
  - Acentos em `product-name` e no nome do arquivo: se o NSIS reclamar, usar "Contabilidade acessivel" só no nome do arquivo.
- **VALIDATE**: `cargo packager --release -p app` gera `target/instalador/*-setup.exe`. Instalar numa pasta nova, abrir pelo menu Iniciar, entrar, criar o exemplo, abrir `http://127.0.0.1:3000` no navegador (versão web vinda da pasta `web` instalada) e desinstalar.

### Task 9: APK para qualquer servidor
- **IMPLEMENT**: em `app/Cargo.toml`, `[package.metadata.android] package = "dev.contabilidadeacessivel.app"` e `label = "Contabilidade acessível"`. Build: `cargo apk build -p app --release --lib`.
- **GOTCHA**:
  - Sem `[package.metadata.android.signing.release]`, o cargo-apk pode recusar o build `--release`. Nesse caso, apontar `signing.release` para o keystore de debug (`~/.android/debug.keystore`, senha `android`), no CI gerado pelo próprio runner com `keytool`.
  - Não versionar keystore.
- **VALIDATE**: o APK instala no celular do autor; com o servidor do PC e o endereço do Tailscale digitado no login, entra e lista as entidades.

### Task 10: GitHub Actions
- **IMPLEMENT**:
  - `.github/workflows/ci.yml`: `on: [push, pull_request]`, `runs-on: windows-latest`, `dtolnay/rust-toolchain@stable` com `clippy`, `Swatinem/rust-cache@v2`, depois `cargo test --workspace` e `cargo clippy --workspace --all-targets -- -D warnings`.
  - `.github/workflows/release.yml`: `on: push: tags: ['v*']`, com `permissions: contents: write`.
    - Job `windows`: toolchain + `wasm32-unknown-unknown`, `cargo install wasm-pack cargo-packager --locked`, `cargo packager --release -p app`, zip de `app/web` (com `pkg`) como `contabilidade-acessivel-web-<versão>.zip` (`Compress-Archive`). Faz upload dos dois.
    - Job `android`: `ubuntu-latest`, `nttld/setup-ndk@v1` (r30), toolchain + `aarch64-linux-android`, `cargo install cargo-apk --locked`, `cargo apk build -p app --release --lib`. Faz upload do `.apk`.
    - Job `release`: precisa dos dois; baixa os artefatos e cria a Release da tag com `gh release create "$GITHUB_REF_NAME" … --generate-notes` (`GH_TOKEN: ${{ github.token }}`).
- **GOTCHA**:
  - No job do Android, o build script do `aws-lc-sys` (via TLS do `ehttp`) precisa do clang do NDK. O `cargo apk` já exporta CC e CXX, mas confirmar no 1º run.
  - Criar a tag dispara uma publicação: só quando o autor pedir.
- **VALIDATE**: o CI passa no PR da Fase 7. A Release é testada pelo autor criando `v1.0.0` (ver Notes).

### Task 11: Prints e README
- **ACTION**: gerar os prints com o exemplo e reescrever o README.
- **IMPLEMENT**:
  - **Prints** (em `docs/prints/`, nomes em português), feitos na versão web pelo painel do navegador, com a entidade de exemplo:
    - `inicio`, `a-pagar`, `razonete`, `dre`, `conciliacao`, em 900×640;
    - `celular`, em 375×812.

    As capturas do painel saem em JPG na pasta de resultados das ferramentas: copiar como `.jpg` e citar assim no README, sem converter.
  - **README** (pt-BR):
    1. Título e uma frase; prints lado a lado.
    2. O que dá para fazer (6–8 itens, linguagem simples).
    3. **Baixar e usar em 5 minutos**: Windows (instalador → abrir → Primeiro acesso → Criar dados de exemplo; aviso do SmartScreen e do firewall); navegador (`http://<IP-do-PC>:3000`); celular (APK, fontes desconhecidas, endereço do servidor).
    4. **Usar fora de casa com Tailscale**, passo a passo:
       - instalar no PC e no celular e entrar na mesma conta;
       - copiar o endereço `100.x.y.z` ou o nome `pc.tailnet.ts.net` do PC;
       - digitar `endereço:3000` no login do app.

       Avisar que o PC precisa estar ligado, com o app aberto ou o `server.exe` rodando.
    5. **Como funciona por dentro**: diagrama ASCII (app Slint, que roda no PC, no Android e no navegador → HTTP/JSON → servidor Axum → SQLite); os três crates; regras-chave (centavos, lançamento só balanceado, imutável e com estorno, auditoria); links para o PRD e os planos.
    6. **Backup**: copiar `contas.db` de `%APPDATA%\contabilidade-acessivel`.
    7. **Compilar do código-fonte**: o que já está no README e no plano da Fase 1, atualizado, com `--lib` no APK e `cargo run -p server` antes do app.
    8. Roteiro com as 7 fases concluídas.
    9. **Sobre o código**: aviso de "vibecode", com o domínio e as regras do autor e o código escrito com IA (Claude).
    10. App antigo em `legado/`.
- **GOTCHA**: não citar PostgreSQL. Os links para as Releases usam `/releases/latest`, que só funciona depois da 1ª tag: dizer isso no PR.
- **VALIDATE**: os links internos do README abrem (prints e PRD); o autor segue o passo a passo "Baixar e usar" do zero e cronometra (meta ≤ 15 min; sinal de sucesso do PRD).

### Task 12: Versão e PRD
- **IMPLEMENT**: `version = "1.0.0"` nos três `Cargo.toml` (o `/health` mostra a versão); no PRD, a Fase 7 fica `complete` com o link deste plano e as decisões entram no log; a seção "Resultado" vai no fim deste plano.
- **VALIDATE**: `cargo test --workspace`; `curl http://127.0.0.1:3000/health` → `ok (v1.0.0)`.

---

## Testing Strategy

### Unit Tests
| Test | Input | Expected Output | Edge Case? |
|---|---|---|---|
| `endereco_servidor` | `"192.168.0.10"` | `Some("http://192.168.0.10:3000")` | não |
| `endereco_servidor` | `" http://pc.ts.net:3000/ "` | `Some("http://pc.ts.net:3000")` | sim |
| `endereco_servidor` | `"https://x:8443"` | igual | sim |
| `endereco_servidor` | `""`, `"a b"` | `None` | sim |

### Integration Tests (`server/tests/api.rs`)
| Test | Expected |
|---|---|
| `exemplo_cria_entidade_com_dados_balanceados` | 201; DRE do mês com receita e despesa; um vencido; extrato com sugestões dos dois tipos; nada desbalanceado |
| `exemplo_so_uma_vez` | segunda chamada → 409 |
| `exemplo_exige_login` | sem token → 401 |

### Edge Cases Checklist
- [ ] Porta 3000 ocupada por outro programa → o app mostra o erro, sem travar
- [ ] Endereço inválido no login → mensagem, sem chamada
- [ ] "Sair" mantém o servidor digitado
- [ ] Exemplo criado perto da virada do mês (datas relativas continuam válidas)
- [ ] Instalador em pasta com espaço e acento (Program Files)
- [ ] Desinstalar não apaga o banco em `%APPDATA%`

---

## Validation Commands

### Static Analysis
```powershell
cargo clippy --workspace --all-targets -- -D warnings
```
EXPECT: nenhum aviso

### Full Test Suite
```powershell
cargo test --workspace
```
EXPECT: todos passam (123 de hoje + os novos)

### Builds
```powershell
wasm-pack build app --release --target web --out-dir web/pkg
cargo packager --release -p app
cargo apk build -p app --release --lib
```
EXPECT: `target/instalador/*-setup.exe`, `target/release/apk/*.apk`, `app/web/pkg/`

### Manual Validation
- [ ] Instalar o .exe numa máquina sem Rust (ou com `contas.db` fora do caminho): abrir, Primeiro acesso, Criar dados de exemplo, navegar pelas telas
- [ ] `http://127.0.0.1:3000` com o app aberto mostra a versão web
- [ ] Celular na mesma rede (ou Tailscale): APK com o endereço do PC entra
- [ ] README do zero em ≤ 15 min (autor)
- [ ] CI verde no PR

---

## Acceptance Criteria
- [ ] Tasks 1–12 concluídas
- [ ] Testes e clippy limpos; CI verde
- [ ] Instalador, APK e zip web gerados localmente
- [ ] README com prints e guia do Tailscale
- [ ] Release só criada quando o autor pedir a tag

## Completion Checklist
- [ ] Rotas e nomes em português, como no resto
- [ ] Nenhum segredo ou keystore no repositório
- [ ] `shortcut:` anotado onde houver limite conhecido
- [ ] Prints sem dados reais (só a entidade de exemplo)

## Risks
| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| cargo-packager com configuração diferente da documentada / NSIS ausente | M | M | Conferir a referência na versão instalada; NSIS via winget/choco |
| SQLite recusar caminho absoluto do Windows | M | H | `sqlite://` + barras normais, ou `SqliteConnectOptions::filename` (Task 2) |
| Build do APK no CI falhar por toolchain C (aws-lc-sys) | M | M | NDK fixado; se insistir, gerar o APK no PC do autor e anexar à Release à mão |
| SmartScreen e firewall assustarem quem testa | A | B | README explica os dois avisos |
| App fechado derruba o acesso do celular | A | B | Documentado; `server.exe` no instalador para uso contínuo |

## Notes
- A PR da Fase 7 nasce da branch da Fase 6 (`fase-7/empacotar-portfolio` a partir de `fase-6/conciliacao-migracao`), como a da Fase 6 nasceu da 5.
- Criar a tag `v1.0.0` publica a Release; fica para o autor pedir, de preferência depois de juntar as PRs 5, 6 e 7 ao `main`.
- O exemplo usa a mesma API que o resto: o que aparece nos prints é exatamente o que o app faz.

---

## Resultado (2026-12-16)

Feito:
- **Legado.** Os arquivos do app Electron foram para `legado/`. O `.gitignore` já estava certo: as linhas `index.html` e `pkg` eram da pasta `app/web`.
- **Servidor.**
  - `server::servir` passou para a lib.
  - Fora do repositório, o `server.exe` usa o banco de `%APPDATA%` (o mesmo do app) e a pasta `web` ao lado do executável.
  - `sqlite://C:/…` funciona no Windows; foi testado com `sqlite:`, `sqlite://` e `sqlite:///`.
- **Dados de exemplo.**
  - Rota `POST /entidades/exemplo` em `exemplo.rs`, reaproveitando `inserir_entidade`, `inserir_banco`, `gravar_saldo_abertura` e `gravar_linhas`, que foram separadas dos handlers.
  - No mês atual só fica pago o que já venceu; a única conta vencida é a luz do mês passado.
  - O extrato fica no mês passado, que já está fechado, para as três sugestões aparecerem em qualquer dia.
  - 3 testes de integração e 1 unitário (`no_mes`).
- **App.**
  - Campo "Servidor" no login, fora do navegador, com `endereco_servidor` testado. O endereço continua salvo depois de "Sair".
  - `servidor_local.rs` liga o servidor no PC; testado com `APPDATA` de teste: o banco foi criado e `/health` respondeu.
  - Botão "Criar dados de exemplo", testado no navegador.
- **Instalador.** `cargo packager --release -p app` gerou o `.exe` NSIS com 14 MB. O NSIS foi baixado sozinho, a instalação é por usuário, e o pacote inclui o app, `server.exe` e `web/`.
- **APK.** `cargo apk build -p app --release --lib` gerou um APK de 12 MB, assinado. O id é `dev.contabilidadeacessivel.app` e o rótulo é "Contabilidade acessível".
- **CI e Release.** `ci.yml` (Windows) e `release.yml` (tag `v*`) foram escritos, mas ainda não rodaram no GitHub.
- **Documentação.** README novo, com 6 prints em `docs/prints/` (JPG), e versão 1.0.0 nos três crates.

Desvios do plano:
- Os prints ficaram em `.jpg`, tirados da própria captura do painel, sem conversão.
- O nome do arquivo do instalador é `contas-a-pagar_<versão>_x64-setup.exe`, que vem do binário. O nome mostrado no Windows é "Contabilidade acessível".
- O espaço em disco acabou no meio: 27 GB eram de `target/debug`. Foi apagado só o cache incremental, e as compilações seguintes rodaram com `CARGO_INCREMENTAL=0`.

Falta:
- O autor instalar o `.exe`, o APK no celular e cronometrar o README do zero.
- O CI rodar no PR.
- A tag `v1.0.0`, quando o autor pedir.
