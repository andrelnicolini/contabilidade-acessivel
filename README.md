# Contabilidade acessível

Controle de contas a pagar e a receber com **contabilidade de verdade por baixo** (partidas dobradas, razonetes, balancete, DRE, conciliação bancária) e uma interface feita para quem **não** é da área: telas enxutas e cada termo contábil explicado em linguagem simples.

Um único código em **Rust** roda no **Windows**, no **Android** e no **navegador**, e todos usam o mesmo banco de dados, num servidor que fica no seu PC.

| Início | A pagar | O que um pagamento gerou na contabilidade |
|---|---|---|
| ![Tela inicial](docs/prints/inicio.jpg) | ![Contas a pagar](docs/prints/a-pagar.jpg) | ![Razonete](docs/prints/razonete.jpg) |

| DRE do mês | Conciliação bancária | No celular |
|---|---|---|
| ![DRE](docs/prints/dre.jpg) | ![Conciliação](docs/prints/conciliacao.jpg) | ![Celular](docs/prints/celular.jpg) |

*(Prints da entidade "Exemplo (demonstração)": valores inventados.)*

## O que dá para fazer

- Lançar contas a pagar e a receber: avulsas, parceladas ou que se repetem todo mês.
- Pagar e receber, inclusive com atraso: o app sugere juros e multa e permite desconto.
- Ver, em cada conta, o que ela gerou na contabilidade, em razonetes (o "T" de débito e crédito).
- Acompanhar o mês: saldo disponível, o que vence nos próximos 7 dias, DRE, fluxo de caixa, balancete, vencidos por faixa de atraso.
- Importar o extrato do banco (OFX ou CSV) e conciliar cada linha com um toque, aceitando as sugestões.
- Separar as contas por entidade (você, sua casa, sua empresa) e por centro de custo.
- Usar no PC, no celular e no navegador ao mesmo tempo, com os mesmos dados.
- Tocar em "?" em qualquer tela para saber o que ela mostra, e abrir o glossário.

## Baixar e usar em 5 minutos

Os arquivos ficam na página de [Releases](../../releases/latest).

**Windows**
1. Baixe `contas-a-pagar_<versão>_x64-setup.exe` e abra. O Windows pode avisar "editor desconhecido" (o instalador não é assinado): clique em **Mais informações → Executar assim mesmo**.
2. Abra **Contabilidade acessível** pelo menu Iniciar. O app liga sozinho o servidor deste PC.
3. Na 1ª vez, o Firewall do Windows pergunta se o app pode usar a rede. Para usar só no PC, tanto faz; para o celular acessar, clique em **Permitir**.
4. Toque em **Primeiro acesso? Criar usuário**, crie o seu e depois toque em **Criar dados de exemplo**. O extrato de exemplo fica no mês passado: na conciliação, toque em ← para vê-lo.

**Navegador** (outro computador ou o celular, na mesma rede): com o app aberto no PC, abra `http://<IP-do-PC>:3000`.

**Celular Android**
1. Baixe `contabilidade-acessivel-<versão>.apk` no celular e instale (o Android pede para permitir "fontes desconhecidas").
2. No login, em **Servidor**, digite o endereço do PC, como `192.168.0.10:3000`.

Os dados ficam no PC, em `%APPDATA%\contabilidade-acessivel\contas.db`. **Backup** é copiar esse arquivo com o app fechado. Desinstalar o app não apaga o banco.

## Usar fora de casa com Tailscale

O [Tailscale](https://tailscale.com) cria uma rede privada entre os seus aparelhos, sem abrir portas no roteador.

1. Instale o Tailscale no PC e no celular e entre com a **mesma conta** nos dois.
2. No PC, veja o endereço dele no app do Tailscale: algo como `100.101.102.103` ou o nome `meu-pc.tailnet-xyz.ts.net`.
3. No login do app no celular, em **Servidor**, digite esse endereço com `:3000`, como `100.101.102.103:3000`.

O PC precisa estar ligado e com o servidor rodando: o app aberto ou, para deixar sem janela, o `server.exe` da pasta de instalação (o mesmo banco do app).

## Como funciona por dentro

```
  App (Slint, Rust)                     Servidor (Axum, Rust)           Banco
  ┌──────────────────────┐   HTTP/JSON  ┌──────────────────────────┐   ┌────────┐
  │ Windows  · Android   │ ───────────▶ │ login, cadastros, títulos│ ─▶│ SQLite │
  │ Navegador (WASM)     │ ◀─────────── │ lançamentos, relatórios  │   └────────┘
  └──────────────────────┘              │ extrato, auditoria       │
                                        └──────────────────────────┘
```

| Crate | O que faz |
|---|---|
| `contabil/` | Regras contábeis puras: dinheiro em centavos, plano de contas, partidas dobradas, juros e desconto, parcelas |
| `server/` | API e versão web; só ele abre o banco |
| `app/` | Interface em Slint, compilada para desktop, APK e WASM |

Regras que o código garante:
- Dinheiro sempre em centavos inteiros, nunca em ponto flutuante.
- Um lançamento só existe se débitos = créditos; o banco ainda confere por uma view (`lancamentos_desbalanceados`).
- Lançamento não se edita nem se apaga: corrige-se com estorno.
- Toda alteração fica registrada numa trilha de auditoria.
- Despesa e receita são reconhecidas pela data da compra ou do serviço (competência), não pela data do pagamento.

As decisões e os motivos estão no [PRD](.claude/PRPs/prds/contas-a-pagar-rust.prd.md) e nos planos de cada fase em [`.claude/PRPs/plans/`](.claude/PRPs/plans/).

## Compilar a partir do código

Pré-requisitos: [Rust](https://rustup.rs) (no Windows, com o Visual Studio Build Tools C++).

```powershell
# 1. Servidor (deixe rodando, a partir da raiz do projeto; usa contas.db da raiz)
cargo run -p server

# 2. Desktop, em outro terminal (se nenhum servidor estiver rodando, ele liga um com o banco de %APPDATA%)
cargo run -p app

# 3. Navegador
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
wasm-pack build app --release --target web --out-dir web/pkg
# abra http://127.0.0.1:3000

# Testes
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

**Instalador Windows**: `cargo install cargo-packager --locked` e depois `cargo packager --release -p app` (gera `target/instalador/*-setup.exe`; o NSIS é baixado sozinho).

**Android** (precisa de Android SDK, NDK r30+, um JDK com `JAVA_HOME` e `cargo install cargo-apk`):

```powershell
rustup target add aarch64-linux-android
cargo apk run -p app --target aarch64-linux-android --lib   # instala no celular ligado por USB
```

O `--lib` é necessário: sem ele o cargo-apk também tenta o executável do PC. Para um APK de release, defina `CARGO_APK_RELEASE_KEYSTORE` e `CARGO_APK_RELEASE_KEYSTORE_PASSWORD` e use `cargo apk build -p app --release --lib`.

Uma tag `v*` no GitHub dispara o [workflow de release](.github/workflows/release.yml), que gera o instalador, o APK e a versão web em zip e cria a Release.

## Roteiro

| # | Fase | Status |
|---|------|--------|
| 1 | Teste técnico: Slint + Axum nas 3 plataformas | ✅ |
| 2 | Núcleo contábil: dinheiro, plano de contas, partidas dobradas, juros/desconto | ✅ |
| 3 | Servidor e banco: SQLite, login, cadastros, trilha de auditoria | ✅ |
| 4 | Contas a pagar/receber + razonetes, razão, balancete, aging | ✅ |
| 5 | DRE, fluxo de caixa, painel inicial e ajuda contextual | ✅ |
| 6 | Conciliação bancária (OFX/CSV) e importação do app antigo | ✅ |
| 7 | Instalador, APK, versão web e dados de exemplo | ✅ |

## Sobre o código

O domínio (contabilidade, inventários e controles internos) é a especialidade do autor, que definiu os requisitos, as regras contábeis e validou o resultado. O código foi escrito com IA (Claude), no estilo "vibecode": revisado e testado, mas não digitado à mão.

## App antigo (Electron)

A versão anterior, um app Electron com HTML único, está em [`legado/`](legado/). Para rodá-la: `cd legado`, `npm install` e `npm start`. Os dados dela podem ser trazidos para cá em **Mais → Importar extrato ou backup**.
