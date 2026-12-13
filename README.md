# Contabilidade acessível

Controle de contas a pagar e a receber com **contabilidade de verdade por baixo** (partidas dobradas, razonetes, balancete, centros de custo) e uma interface feita para quem **não** é da área: telas enxutas e explicação em cada termo contábil.

Um único código em **Rust** roda no **Windows**, no **Android** e no **navegador**, e todos usam o mesmo banco de dados num servidor próprio.

> 🚧 **Em construção.** A Fase 1 (teste técnico) está concluída; as regras contábeis vêm a seguir. Veja o [roteiro](#roteiro).

## Por que existe

Apps de finanças pessoais escondem a contabilidade; sistemas para empresas a mostram de um jeito denso demais para iniciantes. Este projeto busca o meio-termo: registrar uma informação **uma vez só**, de qualquer dispositivo, e enxergar o efeito contábil dela explicado em linguagem simples.

O domínio (contabilidade, inventários e controles internos) é a especialidade do autor. O código foi escrito com assistência de IA (Claude), a partir de requisitos e regras definidos pelo autor.

## Arquitetura

```
app/      Interface em Slint (Rust) → desktop, APK Android e WASM
server/   API em Axum (Rust) → hoje: GET /health e a versão web
```

Próximos crates: `core` (regras contábeis, dinheiro em centavos, lançamento só existe balanceado) e PostgreSQL no `server`. Decisões e motivos estão no [PRD](.claude/PRPs/prds/contas-a-pagar-rust.prd.md).

## Como rodar

Pré-requisitos: [Rust](https://rustup.rs) (no Windows, com o Visual Studio Build Tools C++).

```powershell
# 1. Servidor (deixe rodando; use a raiz do projeto)
cargo run -p server

# 2. Desktop, em outro terminal
cargo run -p app

# 3. Navegador
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
wasm-pack build app --release --target web --out-dir web/pkg
# abra http://127.0.0.1:3000
```

**Android** (precisa de Android SDK, NDK r30+, um JDK com `JAVA_HOME` definido e `cargo install cargo-apk`):

```powershell
rustup target add aarch64-linux-android
$env:API_URL = "http://<IP-DO-PC>:3000"   # o celular precisa alcançar o PC
cargo apk run -p app --target aarch64-linux-android --lib
```

O passo a passo completo, com os problemas encontrados e como foram resolvidos, está no [plano da Fase 1](.claude/PRPs/plans/fase-1-teste-tecnico.plan.md).

## Roteiro

| # | Fase | Status |
|---|------|--------|
| 1 | Teste técnico: Slint + Axum nas 3 plataformas | ✅ concluída |
| 2 | Núcleo contábil: dinheiro, plano de contas, partidas dobradas, juros/desconto | ⏳ |
| 3 | Servidor e banco: PostgreSQL, login, cadastros, trilha de auditoria | ⏳ |
| 4 | Contas a pagar/receber + razonetes, razão, balancete, aging | ⏳ |
| 5 | DRE, fluxo de caixa, painel inicial (BI) e ajuda contextual | ⏳ |
| 6 | Conciliação bancária (OFX/CSV) e importação do app antigo | ⏳ |
| 7 | Instalador, APK e versão web para demonstração | ⏳ |

## App antigo (Electron)

A versão anterior, um app Electron com HTML único, continua na raiz (`index.html`, `main.js`, `package.json`) até a migração terminar. Para rodá-la: `npm install` e depois `npm start`.
