# Plan: Fase 1 — Teste técnico (Slint + Axum em desktop, Android e navegador)

## Summary
Provar, antes de investir no produto, que um único código Rust de interface (Slint) roda no Windows, num APK Android e no navegador (WASM), e que as três versões conversam com um servidor Axum rodando no PC. O entregável é um "olá" de ponta a ponta: a tela mostra a resposta de `GET /health`.

## User Story
Como autor do projeto, quero ver a mesma tela Rust funcionando no notebook, no celular e no navegador buscando dados do meu servidor, para ter certeza de que a arquitetura do PRD é viável antes de escrever a contabilidade.

## Problem → Solution
Arquitetura escolhida no papel, sem nada instalado no PC → workspace Cargo com `server` (Axum) e `app` (Slint) compilando e rodando nas 3 plataformas.

## Metadata
- **Complexity**: Medium (poucos arquivos, mas 3 toolchains novas)
- **Source PRD**: `.claude/PRPs/prds/contas-a-pagar-rust.prd.md`
- **PRD Phase**: 1 — Teste técnico
- **Estimated Files**: 8 criados, 0 alterados no app antigo

---

## UX Design

### Before
N/A: não existe app Rust.

### After
```
┌──────────────────────────────┐
│  Contas a pagar (teste)      │
│                              │
│  Servidor: ok (v0.1.0)       │   ← texto vindo de GET /health
│  [ Testar de novo ]          │
└──────────────────────────────┘
Erro de rede → "Servidor: sem conexão (<mensagem>)"
```

### Interaction Changes
| Touchpoint | Before | After | Notes |
|---|---|---|---|
| Abrir o app | — | Busca `/health` ao abrir | Mesma tela nas 3 plataformas |
| Botão "Testar de novo" | — | Refaz a chamada | Prova que callbacks + rede funcionam |

---

## Mandatory Reading

O repositório não tem código Rust; o app atual (`index.html`, Electron) **não** é tocado nesta fase.

| Priority | File | Lines | Why |
|---|---|---|---|
| P0 | `.claude/PRPs/prds/contas-a-pagar-rust.prd.md` | Technical Approach, Phase 1 | Decisões já tomadas (Slint, Axum, servidor no PC, só online) |
| P2 | `package.json` | all | Mostra que o app antigo continua na raiz; não remover nada dele |

## External Documentation

| Topic | Source | Key Takeaway |
|---|---|---|
| Versão do Slint | https://crates.io/api/v1/crates/slint | Estável atual: **1.19.1** (2026-11-24) |
| Slint Android | https://docs.slint.dev/latest/docs/slint/guide/platforms/mobile/android/ | `crate-type = ["cdylib"]`; feature `backend-android-activity-06`; entrada `android_main(app: slint::android::AndroidApp)` com `#[unsafe(no_mangle)]`; **NDK r30+**, compileSdk 35, **minSdk 26**; build com `cargo apk run --target aarch64-linux-android --lib` (alternativas: cargo-apk2, xbuild via git, cargo-ndk+Gradle) |
| Slint Web | https://docs.slint.dev/latest/docs/slint/guide/platforms/web/ | `wasm-bindgen = "0.2"` só para wasm; `#[cfg_attr(target_family = "wasm", wasm_bindgen(start))]`; `wasm-pack build --release --target web`; **exige `<canvas id="canvas">`**; servir por HTTP, não `file://` |

```
KEY_INSIGHT: NDK antigo (< r30) faz o app Slint fechar ao abrir.
APPLIES_TO: Task 0 (instalação) e Task 5 (APK)
GOTCHA: Instalar exatamente "ndk;30.x" pelo sdkmanager; se só houver NDK antigo, FORCE_SKIA_BUILD=1 (lento).

KEY_INSIGHT: A documentação do Slint não fala de HTTP/async.
APPLIES_TO: Task 3 (chamada de rede)
GOTCHA: Usar o crate `ehttp` (callback; ureq no nativo, fetch no wasm) e voltar para a thread da UI com `slint::Weak::upgrade_in_event_loop`. Isso NÃO foi confirmado em wasm/Android, e confirmar é exatamente o objetivo deste teste.

KEY_INSIGHT: Android 9+ bloqueia HTTP sem TLS por padrão.
APPLIES_TO: Task 5
GOTCHA: No Cargo.toml do app: `[package.metadata.android.application] uses_cleartext_traffic = true` e permissão `android.permission.INTERNET`. Se o cargo-apk ignorar essas chaves, usar xbuild ou cargo-apk2.
```

---

## Patterns to Mirror

Projeto novo (greenfield): não há padrões Rust no repositório. Convenções definidas aqui passam a valer para as próximas fases:

- **Nomes de domínio em português** (`saude`, `Principal`), nomes técnicos do Rust/biblioteca em inglês (`main`, `run`, `Router`).
- **Erros**: `expect("motivo")` só na inicialização; nos handlers e nos callbacks de rede, o erro vira texto na tela (nunca panic na thread da UI).
- **Logging**: `eprintln!` com o endereço do servidor ao subir. Nada de crate de log nesta fase.
- **Testes**: a Fase 1 é validada manualmente nas 3 plataformas; testes automatizados começam na Fase 2 (`core`).
- **Configuração**: um único valor, o endereço da API, via `option_env!("API_URL")` em tempo de compilação, com padrão `http://127.0.0.1:3000`. No wasm, usar caminho relativo (`/health`), porque o site é servido pelo próprio Axum.

---

## Files to Change

| File | Action | Justification |
|---|---|---|
| `Cargo.toml` | CREATE | Workspace com `server` e `app` |
| `.gitignore` | CREATE | `target/`, `node_modules/`, `dist/`, `app/web/pkg/` |
| `server/Cargo.toml` | CREATE | axum, tokio, tower-http (fs) |
| `server/src/main.rs` | CREATE | `GET /health` + servir `app/web/` |
| `app/Cargo.toml` | CREATE | slint, ehttp, wasm-bindgen (wasm), metadados Android |
| `app/src/lib.rs` | CREATE | Tela Slint + chamada de rede + entradas Android e wasm |
| `app/src/main.rs` | CREATE | Entrada desktop: `app::run()` |
| `app/web/index.html` | CREATE | `<canvas id="canvas">` + carregar `pkg/app.js` |

Nenhum arquivo do app Electron (`index.html`, `main.js`, `package.json`) é alterado ou movido.

## NOT Building

- Crate `core`, banco de dados, PostgreSQL, login (Fases 2 e 3).
- Instalador Windows, APK assinado para distribuição (Fase 7).
- Arquivos `.slint` separados e `build.rs`: o macro `slint::slint!` basta para uma tela. Shortcut: trocar para `.slint` + `slint-build` quando houver mais de uma tela (Fase 4).
- JSON/serde na resposta de `/health`: texto puro basta.
- CORS: desnecessário, porque o wasm é servido pela mesma origem do Axum.

---

## Step-by-Step Tasks

### Task 0: Preparar o PC (o usuário aprova cada instalação)
- **ACTION**: Instalar as ferramentas que faltam. Hoje existe só o Java 21; Rust, git, Android SDK/NDK e Tailscale estão ausentes.
- **IMPLEMENT**:
  ```powershell
  winget install --id Git.Git -e
  winget install --id Rustlang.Rustup -e
  # novo terminal
  rustup target add wasm32-unknown-unknown aarch64-linux-android
  cargo install wasm-pack cargo-apk
  ```
  Android sem o Android Studio: baixar os "command-line tools" em developer.android.com/studio (seção "Command line tools only"), extrair em `%LOCALAPPDATA%\Android\Sdk\cmdline-tools\latest`, e então:
  ```powershell
  sdkmanager "platform-tools" "platforms;android-35" "build-tools;35.0.0" "ndk;30.0.16248370"
  [Environment]::SetEnvironmentVariable("ANDROID_HOME", "$env:LOCALAPPDATA\Android\Sdk", "User")
  [Environment]::SetEnvironmentVariable("ANDROID_NDK_ROOT", "$env:LOCALAPPDATA\Android\Sdk\ndk\30.0.16248370", "User")
  ```
  Depois: `git init` na raiz do projeto.
- **GOTCHA**: O rustup no Windows pede o "Visual Studio Build Tools (C++)". Aceitar a instalação sugerida. O download do Android SDK + NDK passa de 3 GB. O Tailscale só é necessário para testar o celular fora da rede de casa (instalar no PC e no celular). O `sdkmanager` lista a versão exata do NDK r30 disponível (`sdkmanager --list | findstr ndk`); ajustar o número se for diferente.
- **VALIDATE**: `cargo --version`, `wasm-pack --version`, `cargo apk --version`, `adb --version` respondem.

### Task 1: Workspace e .gitignore
- **ACTION**: Criar `Cargo.toml` na raiz e `.gitignore`.
- **IMPLEMENT**:
  ```toml
  [workspace]
  resolver = "3"
  members = ["server", "app"]
  ```
  `.gitignore`: `target/`, `node_modules/`, `dist/`, `app/web/pkg/`.
- **GOTCHA**: `resolver = "3"` exige Rust edition 2024. Os dois crates usam `edition = "2024"` (padrão do `cargo new` atual).
- **VALIDATE**: `cargo metadata --no-deps` lista os dois membros (depois das Tasks 2 e 3).

### Task 2: Servidor Axum
- **ACTION**: `cargo new server`, depois na pasta `server`: `cargo add axum`, `cargo add tokio --features full`, `cargo add tower-http --features fs`.
- **IMPLEMENT** (`server/src/main.rs`):
  ```rust
  use axum::{routing::get, Router};
  use tower_http::services::ServeDir;

  async fn saude() -> String {
      format!("ok (v{})", env!("CARGO_PKG_VERSION"))
  }

  #[tokio::main]
  async fn main() {
      let app = Router::new()
          .route("/health", get(saude))
          .fallback_service(ServeDir::new("app/web"));
      // 0.0.0.0 para o celular alcançar o PC pela rede local/Tailscale
      let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
          .await
          .expect("porta 3000 ocupada");
      eprintln!("servidor em http://0.0.0.0:3000");
      axum::serve(listener, app).await.expect("servidor caiu");
  }
  ```
- **GOTCHA**: `ServeDir::new("app/web")` é relativo à pasta de onde o servidor é executado: rodar sempre da raiz (`cargo run -p server`). Na primeira execução, o Firewall do Windows pergunta se libera a porta: permitir em "redes privadas".
- **VALIDATE**: `cargo run -p server` e, em outro terminal, `curl.exe http://127.0.0.1:3000/health` devolve `ok (v0.1.0)`.

### Task 3: Tela Slint compartilhada + chamada de rede
- **ACTION**: `cargo new app --lib`; na pasta `app`: `cargo add slint@1.19 --features backend-android-activity-06`, `cargo add ehttp`, `cargo add wasm-bindgen --target 'cfg(target_family = "wasm")'`.
- **IMPLEMENT** (`app/Cargo.toml`, além das dependências):
  ```toml
  [lib]
  crate-type = ["cdylib", "rlib"]
  ```
  `app/src/lib.rs`:
  ```rust
  #[cfg(target_family = "wasm")]
  use wasm_bindgen::prelude::*;

  slint::slint! {
      import { Button, VerticalBox } from "std-widgets.slint";
      export component Principal inherits Window {
          title: "Contas a pagar (teste)";
          in property <string> status: "Servidor: consultando…";
          callback testar();
          VerticalBox {
              Text { text: "Contas a pagar (teste)"; font-size: 20px; }
              Text { text: root.status; }
              Button { text: "Testar de novo"; clicked => { root.testar(); } }
          }
      }
  }

  // No navegador o site é servido pelo próprio servidor: caminho relativo basta.
  #[cfg(target_family = "wasm")]
  fn url_saude() -> String {
      "/health".into()
  }

  #[cfg(not(target_family = "wasm"))]
  fn url_saude() -> String {
      format!("{}/health", option_env!("API_URL").unwrap_or("http://127.0.0.1:3000"))
  }

  fn consultar(tela: &Principal) {
      tela.set_status("Servidor: consultando…".into());
      let fraca = tela.as_weak();
      ehttp::fetch(ehttp::Request::get(url_saude()), move |r| {
          let texto = match r {
              Ok(resp) if resp.ok => format!("Servidor: {}", resp.text().unwrap_or("?")),
              Ok(resp) => format!("Servidor: erro HTTP {}", resp.status),
              Err(e) => format!("Servidor: sem conexão ({e})"),
          };
          // no nativo o callback roda em outra thread; volta para a da interface
          let _ = fraca.upgrade_in_event_loop(move |t| t.set_status(texto.into()));
      });
  }

  #[cfg_attr(target_family = "wasm", wasm_bindgen(start))]
  pub fn run() {
      let tela = Principal::new().expect("falha ao criar a janela");
      let fraca = tela.as_weak();
      tela.on_testar(move || {
          if let Some(t) = fraca.upgrade() {
              consultar(&t);
          }
      });
      consultar(&tela);
      tela.run().expect("falha no loop da interface");
  }

  #[cfg(target_os = "android")]
  #[unsafe(no_mangle)]
  fn android_main(app: slint::android::AndroidApp) {
      slint::android::init(app).expect("falha ao iniciar Slint no Android");
      run();
  }
  ```
- **IMPORTS**: `wasm_bindgen::prelude::*` só no wasm; o resto vem do macro `slint!`.
- **GOTCHA**: No wasm, `tela.run()` retorna na hora (o loop é do navegador); isso é esperado. Se `upgrade_in_event_loop` falhar no wasm, trocar por `slint::invoke_from_event_loop` ou chamar `set_status` direto (no wasm tudo roda numa thread só). Registrar em Notes o que funcionou. Mudar `API_URL` exige recompilar (`option_env!` é lido na compilação).
- **VALIDATE**: `cargo build -p app` sem erros.

### Task 4: Entrada desktop
- **ACTION**: Criar `app/src/main.rs`.
- **IMPLEMENT**: `fn main() { app::run(); }`
- **GOTCHA**: Para esconder o console no Windows: `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` no topo. Opcional nesta fase.
- **VALIDATE**: Com o servidor rodando, `cargo run -p app` abre a janela com "Servidor: ok (v0.1.0)". Parando o servidor e clicando em "Testar de novo", aparece "sem conexão".

### Task 5: APK Android
- **ACTION**: Acrescentar os metadados Android em `app/Cargo.toml` e gerar o APK.
- **IMPLEMENT**:
  ```toml
  [package.metadata.android]
  package = "dev.contasapagar.teste"
  build_targets = ["aarch64-linux-android"]

  [package.metadata.android.sdk]
  min_sdk_version = 26
  target_sdk_version = 35

  [package.metadata.android.application]
  label = "Contas a pagar"
  uses_cleartext_traffic = true

  [[package.metadata.android.uses_permission]]
  name = "android.permission.INTERNET"
  ```
  Descobrir o IP do PC (`ipconfig`, IPv4 do Wi-Fi, ou o IP 100.x do Tailscale) e compilar:
  ```powershell
  $env:API_URL = "http://<IP-DO-PC>:3000"
  cargo apk run -p app --target aarch64-linux-android --lib
  ```
- **GOTCHA**: Celular com "Depuração USB" ligada em Opções do desenvolvedor. `127.0.0.1` dentro do celular é o próprio celular: sempre usar o IP do PC. Se o cargo-apk falhar com o NDK r30, usar xbuild: `cargo install --git https://github.com/rust-mobile/xbuild.git`, depois `x build --platform android --arch arm64 --format apk`.
- **VALIDATE**: O app abre no celular e mostra "Servidor: ok (v0.1.0)" com o celular no mesmo Wi-Fi do PC.

### Task 6: Versão navegador
- **ACTION**: Gerar o wasm e a página.
- **IMPLEMENT** (`app/web/index.html`):
  ```html
  <!DOCTYPE html>
  <html lang="pt-BR">
  <head><meta charset="utf-8"><title>Contas a pagar</title>
  <style>html,body{margin:0;height:100%}canvas{width:100%;height:100%}</style></head>
  <body>
  <canvas id="canvas"></canvas>
  <script type="module">import init from "./pkg/app.js"; init();</script>
  </body>
  </html>
  ```
  ```powershell
  wasm-pack build app --release --target web --out-dir web/pkg
  cargo run -p server
  ```
- **GOTCHA**: Este HTML é só o "suporte" exigido pelo Slint (um canvas) e não muda mais; toda a tela continua em Rust, o que atende ao "não quero ficar mexendo em HTML". `--out-dir` é relativo à pasta do crate (`app/`), por isso fica em `app/web/pkg`. O nome `app.js` vem do nome do crate.
- **VALIDATE**: http://127.0.0.1:3000 no navegador mostra a mesma tela com "Servidor: ok (v0.1.0)".

### Task 7: Registrar o resultado
- **ACTION**: Anotar em "Notes" deste plano: o que funcionou, a ferramenta Android usada, o tamanho do APK e do wasm, e o tempo de abertura. Atualizar o PRD (Fase 1 → `complete`, ou registrar o bloqueio).
- **VALIDATE**: O PRD reflete o resultado; a decisão "Slint segue ou troca" está registrada no Decisions Log.

---

## Testing Strategy

### Unit Tests
Nenhum nesta fase: só há uma rota trivial e uma tela. Testes automatizados começam na Fase 2, com as regras contábeis.

### Edge Cases Checklist
- [ ] Servidor desligado → mensagem "sem conexão", app não fecha
- [ ] Servidor religado → "Testar de novo" volta a "ok"
- [ ] Celular fora do Wi-Fi sem Tailscale → "sem conexão" (esperado)
- [ ] Navegador acessando por outro PC da rede (`http://<IP-DO-PC>:3000`) → funciona

---

## Validation Commands

### Static Analysis
```powershell
cargo clippy --workspace -- -D warnings
```
EXPECT: Zero avisos

### Build
```powershell
cargo build --workspace
```
EXPECT: Compila

### Manual Validation
- [ ] Desktop: `cargo run -p server` + `cargo run -p app` → "Servidor: ok (v0.1.0)"
- [ ] Android: `cargo apk run ...` → mesma mensagem no celular
- [ ] Navegador: `wasm-pack build ...` + http://127.0.0.1:3000 → mesma mensagem
- [ ] Os três abertos ao mesmo tempo contra o mesmo servidor

---

## Acceptance Criteria
- [ ] As 3 builds abrem e mostram o texto vindo do servidor no PC (critério do PRD)
- [ ] `cargo clippy` sem avisos
- [ ] App antigo (Electron) intacto
- [ ] Resultado e decisão registrados no PRD

## Completion Checklist
- [ ] Nenhum arquivo fora da lista "Files to Change" criado
- [ ] Erros de rede aparecem na tela, sem panic
- [ ] Nada de banco, login ou `core` adiantado

## Risks
| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| cargo-apk não lida com NDK r30 / Slint 1.19 | M | Atrasa o Android | Alternativas documentadas: xbuild (git), cargo-apk2, cargo-ndk+Gradle |
| `ehttp` + `upgrade_in_event_loop` não funciona no wasm | M | Tela não atualiza no navegador | Fallback descrito na Task 3 |
| Firewall do Windows bloqueia a porta 3000 | H | Celular não conecta | Liberar em redes privadas na primeira execução |
| Instalação do Rust/Android falha ou é pesada (~3 GB+) | M | Atrasa o início | Task 0 primeiro, validar cada ferramenta |
| Slint inviável em alguma plataforma | L | Revisar o PRD | É o objetivo da fase: decidir cedo, antes do `core` |

## Notes
- Ambiente em 2026-12-13: só o OpenJDK 21 instalado; sem Rust, git, Android SDK/NDK, PostgreSQL e Tailscale.
- **Task 0 concluída (2026-12-13):** rustc 1.100.1, alvos wasm32 e aarch64-linux-android, wasm-pack 0.15.1, cargo-apk 0.10.0, MSVC Build Tools 2022, git 2.56 (`git init -b main` feito). Android SDK em **`C:\Android\Sdk`** (não em `%LOCALAPPDATA%`), com platform-tools, platforms;android-35, build-tools;35.0.0, ndk;30.0.16248370; `ANDROID_HOME`/`ANDROID_NDK_ROOT` definidas no usuário. O `sdkmanager.bat` agora é obsoleto e quebra nomes com `;`: usar `C:\Android\Sdk\cmdline-tools\latest\bin\android.exe --no-metrics --sdk=C:\Android\Sdk sdk install '<pacote>'`. O MSVC só instalou após reiniciar o PC (erro 1618 antes). `adb` não está no PATH (fica em `C:\Android\Sdk\platform-tools`). Tailscale ainda não instalado (só necessário para o celular fora de casa).
- **Resultado da implementação (2026-12-13, branch `fase-1/teste-tecnico`):**
  - Desktop ✅: janela "Contas a pagar (teste)" mostra "Servidor: ok (v0.1.0)". `ehttp` + `upgrade_in_event_loop` funciona.
  - Navegador ✅: http://127.0.0.1:3000 mostra o mesmo texto; `upgrade_in_event_loop` funciona no wasm sem fallback. O erro "Using exceptions for control flow" no console é normal do winit. `app_bg.wasm` = 4,9 MB (release). A janela ocupa só o tamanho preferido no canto do canvas (ajuste visual para a Fase 4).
  - Android ✅: `cargo apk build` (cargo-apk 0.10 + NDK r30) gera `target/debug/apk/app.apk` (206 MB, debug). Instalado via `adb install -r` num Galaxy Note20 Ultra (SM-N986B): mostra "Servidor: ok (v0.1.0)" via Wi-Fi (`API_URL=http://192.168.1.23:3000`), sem crash. Pendências visuais para a Fase 4: título sob a barra de status (respeitar safe area, ver docs mobile/general do Slint) e botão esticando na vertical. Exige `JAVA_HOME` apontando para um JDK com `javac` (definido no usuário: JDK 21 Adoptium); sem isso o build do Slint pega um Java 8 sem `javac` e falha.
  - Desvios do plano: o executável desktop chama `contas-a-pagar` (`[[bin]]`) para evitar colisão de `.pdb` com a lib `app`; `slint!` exige `#[edition = "1.19"]`; versões resolvidas: axum 0.8.9, tokio 1.54, tower-http 0.7.1, ehttp 0.8.0, wasm-bindgen 0.2.130.
  - `cargo clippy --workspace -- -D warnings` limpo.
- A documentação do Android do Slint tem um aviso de "versão não lançada/antiga"; os requisitos (NDK r30, minSdk 26) podem mudar. Conferir na hora da Task 5.
- A licença do Slint é "GPL-3.0 OU Royalty-free 2.0 OU Software 3.0"; os termos da royalty-free não foram lidos. Ler antes de publicar o portfólio (Fase 7).
- Confidence: 6/10. O Android é a maior incógnita.
