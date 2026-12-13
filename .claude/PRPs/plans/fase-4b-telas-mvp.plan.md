# Plan: Fase 4B — Telas do fluxo do MVP (Slint)

## Summary
As primeiras telas de verdade do app, iguais em desktop, navegador e Android: login (com sessão lembrada por 30 dias), escolha de entidade, listas de contas a pagar e a receber, nova conta (avulsa, parcelada ou mensal, com cadastro rápido de contato e banco), baixa com juros e desconto sugeridos e a tela "veja o que isso gerou", com o lançamento desenhado em razonetes em T. Navegação adaptativa (abas embaixo no celular, menu lateral em tela larga), tema seguindo o sistema e as 3 correções visuais pendentes da Fase 1.

## User Story
Como usuário (eu e minha família), quero lançar uma conta, pagá-la e ver o que isso gerou na contabilidade pelo celular ou pelo PC, sem saber contabilidade e sem digitar nada duas vezes.

## Problem → Solution
App mostra só "Servidor: ok" → app usável no dia a dia para o fluxo do MVP do PRD, em cima da API da Fase 4A.

## Metadata
- **Complexity**: Large
- **Source PRD**: `.claude/PRPs/prds/contas-a-pagar-rust.prd.md`
- **PRD Phase**: 4B — Telas do fluxo do MVP
- **Estimated Files**: ~14

---

## Decisões do autor (2026-12-13)

| Tema | Decisão |
|---|---|
| Escopo | **4B = fluxo do MVP**: login, entidade, listas a pagar/receber, nova conta, baixa, razonete. **4C**: razão, balancete, aging e telas completas de cadastro |
| Navegação | **Adaptativa**: largura < 600 px → abas embaixo; senão menu lateral. Mesmas opções: A pagar, A receber, Mais |
| Login | **Lembrar por 30 dias** (o token que a API já dá); pedir senha só quando expirar ou ao sair |
| Tema | **Seguir o sistema** (claro/escuro), via `Palette` do Slint |

---

## UX Design

### Antes
```
┌────────────────────────────┐
│ Contas a pagar (teste)     │  ← sob a barra de status no Android
│ Servidor: ok (v0.1.0)      │
│ [   Testar de novo   ]     │  ← botão esticado
└────────────────────────────┘
```

### Depois (celular)
```
┌────────────────────────────┐   ┌────────────────────────────┐
│ Casa ▾            A pagar  │   │ ← Pagar: Luz               │
│ ┌────────────────────────┐ │   │ Saldo       R$ 1.000,00    │
│ │ Luz        20/01  ●Venc│ │   │ Data        [19/02/2026]   │
│ │ Copel   R$ 1.000,00    │ │   │ Pagar com   [Nubank    ▾]  │
│ ├────────────────────────┤ │   │ Valor       [1.000,00]     │
│ │ Geladeira 2/3  01/11   │ │   │ Juros/multa [30,00] ⓘ 30d  │
│ │ R$ 1.000,00            │ │   │ Desconto    [0,00]         │
│ └────────────────────────┘ │   │ Total pago  R$ 1.030,00    │
│                 [+ Nova]   │   │        [ Confirmar ]       │
├──────┬──────────┬──────────┤   └────────────────────────────┘
│A pagar│A receber│  Mais    │
└──────┴──────────┴──────────┘
        "Veja o que isso gerou"
┌────────────────────────────────────────────┐
│ Pagamento: Luz — 19/02/2026                │
│  Contas a pagar      Juros e multas pagos  │
│  D 1.000,00 │         D 30,00 │            │
│  Nubank                                    │
│           │ C 1.030,00                     │
│ Débito = para onde... (frase curta fixa)   │
└────────────────────────────────────────────┘
```
Tela larga: as mesmas telas com menu lateral à esquerda no lugar das abas.

### Interaction Changes
| Touchpoint | Before | After |
|---|---|---|
| Abrir o app | Mostra status do servidor | Login (ou direto na lista, se a sessão lembrada vale) |
| Lançar conta | — | "+ Nova": descrição, valor, contato, categoria, centro de custo, datas, forma (única/parcelada/mensal) |
| Pagar | — | Abre o título → "Pagar" → sugestão de juros pronta → Confirmar → razonete |
| Erro | — | Mensagem da API (já em português) numa faixa no topo da tela |

---

## Mandatory Reading

| Priority | File | Lines | Why |
|---|---|---|---|
| P0 | `app/src/lib.rs` | all | Padrão atual: `ehttp::fetch` + `Weak::upgrade_in_event_loop`; `url_saude` por plataforma; `android_main`; `wasm_bindgen(start)` |
| P0 | `.claude/PRPs/plans/fase-4a-titulos-api.plan.md` | Regras + Tasks 3–5 | Formatos de request/response de títulos, baixas, encargos, lançamento |
| P0 | `server/src/titulos.rs` | `NovoTitulo`, `NovaBaixa`, `Titulo::json` | Campos exatos que as telas mandam e recebem |
| P1 | `server/src/cadastros.rs` | listas e POST | Contatos, contas bancárias (subconta 1.1.2.NNN), contas (`analitica`), centros |
| P1 | `.claude/PRPs/plans/fase-1-teste-tecnico.plan.md` | Notes | Comandos de build web/APK; `JAVA_HOME`; `API_URL`; canvas |
| P1 | `contabil/src/dinheiro.rs` | all | `Centavos` Display "R$ 1.234,56" |

## External Documentation

| Topic | Source | Key Takeaway |
|---|---|---|
| Slint 1.19 | `i-slint-compiler-1.19.1` (conferido) | `Window.safe-area-insets` (Edges); std-widgets: `LineEdit`, `ComboBox`, `ListView`, `DatePickerPopup`, `Switch`, `Spinner`, `Palette.color-scheme` |
| slint-build | docs.slint.dev | `build.rs`: `slint_build::compile("ui/app.slint")`; `slint::include_modules!()` |
| android-activity 0.6 | crate | `AndroidApp::internal_data_path()` para guardar a sessão |
| web-sys | crate | `window().local_storage()` (features `Window`, `Storage`) |

```
KEY_INSIGHT: Toda chamada HTTP termina em outra thread (nativo) ou num callback JS (wasm).
APPLIES_TO: api.rs
GOTCHA: Uma função só, api::chamar(metodo, caminho, corpo, continuação), que faz ehttp::fetch e roda a continuação com slint::invoke_from_event_loop. Nenhuma tela chama ehttp direto.

KEY_INSIGHT: 401 em qualquer chamada = sessão expirou.
APPLIES_TO: api.rs, sessao.rs
GOTCHA: api::chamar trata 401 uma vez: apaga a sessão guardada e manda para a tela de login.

KEY_INSIGHT: Canvas pequeno no navegador (Fase 1).
APPLIES_TO: Task 8
GOTCHA: O Slint usa o tamanho preferido da janela; no wasm, definir o tamanho da janela pelo tamanho da aba (`window().inner_width/height`) e repetir no evento resize. index.html não muda.

KEY_INSIGHT: Valor digitado pelo brasileiro: "1.234,56", "1234,5", "1234".
APPLIES_TO: Task 1
GOTCHA: Parser puro e testado (Centavos::de_texto no contabil). Nada de f64.
```

---

## Patterns to Mirror
- **Rede**: igual a `consultar()` em `app/src/lib.rs`: `ehttp::Request`, resposta → texto → volta para a thread da interface. Agora centralizado em `api.rs`.
- **URL**: `option_env!("API_URL")` no nativo, caminho relativo no wasm (mesmo `cfg` de `url_saude`).
- **Erros da API**: corpo `{"erro": "..."}` já em português → mostrado como veio.
- **Dinheiro**: sempre `Centavos` (`i64`) da API; texto só na borda da tela (`Centavos` Display / `de_texto`).
- **Nomes**: português sem acento nos identificadores Rust; propriedades Slint em kebab-case português (`saldo-texto`).

---

## Files to Change

| File | Action | Justification |
|---|---|---|
| `contabil/src/dinheiro.rs` | UPDATE | `Centavos::de_texto(&str) -> Result<Centavos, ErroContabil>` com testes |
| `app/Cargo.toml` | UPDATE | `contabil`, `serde_json`, `time` (parsing/formatting); build-dep `slint-build`; wasm: `web-sys` (Window, Storage) |
| `app/build.rs` | CREATE | Compila `ui/app.slint` |
| `app/ui/tema.slint` | CREATE | Espaçamentos, cores de situação (vencido, pago...), tamanho de fonte |
| `app/ui/app.slint` | CREATE | `Principal`: estado de navegação, abas/menu adaptativo, faixa de erro, safe area |
| `app/ui/login.slint` | CREATE | Login e "primeiro acesso" (criar usuário) |
| `app/ui/entidades.slint` | CREATE | Lista e criação de entidade (PF/empresa) |
| `app/ui/titulos.slint` | CREATE | Lista, detalhe do título (baixas, lançamentos gerados) |
| `app/ui/novo-titulo.slint` | CREATE | Formulário de nova conta + cadastro rápido de contato |
| `app/ui/baixa.slint` | CREATE | Formulário de baixa + cadastro rápido de conta bancária |
| `app/ui/razonete.slint` | CREATE | Lançamento em razonetes em T + frase explicativa |
| `app/src/lib.rs` | UPDATE | `slint::include_modules!()`, liga callbacks às ações |
| `app/src/api.rs` | CREATE | `chamar`, URL por plataforma, token, tratamento de 401/erro |
| `app/src/sessao.rs` | CREATE | Guardar/ler/apagar `{token, entidade}`: arquivo (desktop/Android), localStorage (wasm) |
| `app/src/formato.rs` | CREATE | Datas dd/mm/aaaa ↔ AAAA-MM-DD; JSON da API → structs Slint; testes |

## NOT Building
- Razão, balancete, aging, telas de cadastro completas, editar/inativar cadastros: **Fase 4C**.
- Ajuste de valor de título pela tela: 4C. Cancelamento **entra** (botão no detalhe).
- "?" contextual e glossário: Fase 5 (aqui só a frase fixa do razonete).
- Configurar o endereço do servidor dentro do app: continua `API_URL` na compilação. `shortcut:` documentado.
- Gerenciar membros e usuários pela tela.
- Testes automatizados de interface: validação manual nas 3 plataformas + testes das funções puras.

---

## Step-by-Step Tasks

### Task 1: Funções puras testáveis
- **IMPLEMENT**:
  - `contabil::Centavos::de_texto`: aceita `1.234,56`, `1234,56`, `1234,5`, `1234`, `R$ 12,00`, espaços; recusa vazio, letras, mais de 2 casas, negativo.
  - `app/src/formato.rs`: `data_para_api("19/02/2026") -> Option<String>` ("2026-02-19"), `data_para_tela("2026-02-19") -> "19/02/2026"`, `hoje_tela()`; `situacao_texto("vencido") -> "Vencido"`.
- **VALIDATE**: `cargo test -p contabil -p app` (testes `de_texto_aceita_formatos_brasileiros`, `de_texto_recusa_lixo`, `data_ida_e_volta`, `data_invalida_e_none`).

### Task 2: Estrutura Slint + rede + sessão
- **IMPLEMENT**:
  - `build.rs` + `ui/app.slint` com `Principal` (propriedades `tela`, `erro`, `carregando`, `largo: width >= 600px`) e `slint::include_modules!()`; remover o `slint!` embutido.
  - `api.rs`: `pub fn chamar(metodo: &str, caminho: &str, corpo: Option<Value>, continuar: impl FnOnce(Result<Value, String>) + Send + 'static)`; base URL por plataforma; header `Authorization` com o token da sessão; erro de rede → "Sem conexão com o servidor"; corpo `{"erro"}` → a mensagem; 401 → limpa sessão e vai ao login.
  - `sessao.rs`: `ler() -> Option<Sessao>`, `gravar(&Sessao)`, `apagar()`; desktop: `%APPDATA%/contabilidade-acessivel/sessao.json` (ou `$HOME/.config/...`); Android: `internal_data_path()` guardado em `android_main`; wasm: `localStorage["sessao"]`.
- **GOTCHA**: `continuar` roda na thread da interface via `slint::invoke_from_event_loop`; capturar `Weak<Principal>`, nunca `Principal`.
- **VALIDATE**: app abre no desktop e cai no login (sem sessão) ou na lista (com sessão).

### Task 3: Login e entidade
- **IMPLEMENT**: `login.slint` (login, senha, botão Entrar; link "Primeiro acesso" com nome e senha ≥ 8 → `POST /usuarios` e entra). `entidades.slint` (lista de `GET /entidades`; "Nova" com nome + PF/Empresa → `POST /entidades`). Escolher entidade grava na sessão e vai para "A pagar". "Mais" → Trocar entidade, Sair (`DELETE /sessao` + apaga sessão).
- **VALIDATE**: primeiro acesso cria usuário; fechar e abrir o app entra direto; Sair volta ao login.

### Task 4: Listas de títulos e detalhe
- **IMPLEMENT** (`titulos.slint`): `GET /titulos?tipo=pagar|receber` (padrão abertos; alternador "Abertos / Todos"); cada linha: descrição (+ "2/3"), contato, vencimento dd/mm, saldo, selo de situação com cor do tema. Toque → detalhe (`GET /titulos/{t}`): dados, baixas (com "Estornar"), lista "O que isso gerou" (cada lançamento abre o razonete), botões "Pagar/Receber" (se saldo > 0) e "Cancelar conta" (se sem baixa ativa, com confirmação).
- **VALIDATE**: títulos criados pela API aparecem; estorno e cancelamento atualizam a tela.

### Task 5: Nova conta
- **IMPLEMENT** (`novo-titulo.slint`): campos descrição, valor (`de_texto`), contato (ComboBox de `GET /contatos` + "Novo contato…" que abre um campo de nome → `POST /contatos` e seleciona), categoria (ComboBox das contas **analíticas ativas** do grupo 5 ou 4, mostrando o nome, não o código), centro de custo (ComboBox, "Geral" selecionado), competência e vencimento (dd/mm/aaaa, hoje por padrão), forma: Única / Parcelada (nº) / Todo mês (nº de meses, padrão 12). Salvar → `POST /titulos` → abre o razonete do lançamento gerado.
- **GOTCHA**: listas de contato/categoria/centro carregadas uma vez por entidade e guardadas em `VecModel`; recarregar só após cadastro rápido.
- **VALIDATE**: cria avulso, parcelado 3x e mensal 12; erro da API (ex.: data inválida) aparece na faixa.

### Task 6: Baixa
- **IMPLEMENT** (`baixa.slint`): data (hoje), "Pagar com" (ComboBox: Dinheiro 1.1.1 + contas bancárias de `GET /contas-bancarias` + "Nova conta bancária…" → `POST /contas-bancarias`), valor (saldo), juros/multa (preenchido por `GET /encargos?data=` e recalculado quando a data muda; editável, mostra "N dias de atraso"), desconto, total calculado. Confirmar → `POST /baixas` → razonete.
- **VALIDATE**: pagamento com atraso mostra sugestão; parcial deixa saldo; recebimento funciona igual com textos "Receber".

### Task 7: Razonete ("veja o que isso gerou")
- **IMPLEMENT** (`razonete.slint`): `GET /lancamentos/{l}`; histórico e data; um "T" por conta (nome da conta em cima, débitos à esquerda, créditos à direita, valores formatados), quebrando em linhas no celular; abaixo, total de débitos = total de créditos e uma frase fixa curta: "Débito mostra para onde o dinheiro foi; crédito, de onde ele veio. Os dois lados sempre somam igual." Botão "Voltar".
- **VALIDATE**: despesa (2 contas), pagamento com juros (3 contas), estorno (lados invertidos).

### Task 8: Navegação adaptativa, tema e correções da Fase 1
- **IMPLEMENT**: abas embaixo quando `!largo`, menu lateral quando `largo`; padding com `safe-area-insets` (top/bottom); botões com `horizontal-stretch: 0`/alinhamento para não esticar; tema pela `Palette` (claro/escuro do sistema) com cores de situação legíveis nos dois; wasm: tamanho da janela = tamanho da aba + `resize`.
- **VALIDATE**: Android sem nada sob a barra de status; navegador ocupando a aba inteira; desktop estreito (< 600 px) mostra abas.

### Task 9: Checagem final
- **VALIDATE**: comandos abaixo + roteiro manual nas 3 plataformas.
- Atualizar PRD (4B `complete`, 4C pendente) e Notes deste plano.

---

## Testing Strategy

### Unit Tests
| Test | Input | Expected |
|---|---|---|
| `de_texto_aceita_formatos_brasileiros` | "1.234,56", "1234,5", "R$ 12", " 7 " | 123456, 123450, 1200, 700 |
| `de_texto_recusa_lixo` | "", "abc", "1,234", "-5", "1.2.3,4,5" | erro |
| `data_ida_e_volta` | "19/02/2026" | "2026-02-19" e volta |
| `data_invalida_e_none` | "30/02/2026", "2026-02-19" | None |

### Roteiro manual (desktop, navegador e Android contra o mesmo servidor)
1. Primeiro acesso → criar usuário → criar entidade "Casa" (PF).
2. Nova conta a pagar "Luz", R$ 150,00, novo contato "Copel", categoria "Contas da casa", vencimento ontem → aparece "Vencido".
3. Pagar → juros sugeridos → nova conta bancária "Nubank" → Confirmar → razonete com 3 contas.
4. No celular, a mesma conta aparece como "Pago"; estornar a baixa → volta "Vencido".
5. Geladeira 3x e salário "Todo mês" 12 em A receber.
6. Fechar e abrir: entra direto. Sair → login.

### Edge Cases Checklist
- [ ] Servidor desligado → "Sem conexão com o servidor", app não trava
- [ ] Sessão expirada (apagar no banco) → volta ao login
- [ ] Valor "abc" ou data "30/02" → mensagem antes de chamar a API
- [ ] Lista vazia → texto "Nenhuma conta em aberto" com botão "+ Nova"
- [ ] Tema escuro do sistema → textos e selos legíveis

---

## Validation Commands

```powershell
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build -p app
wasm-pack build app --release --target web --out-dir web/pkg
$env:API_URL="http://<IP-do-PC>:3000"; cargo apk build -p app
```
EXPECT: testes e clippy limpos; as 3 builds compilam.

---

## Acceptance Criteria
- [ ] Roteiro manual passa no desktop, no navegador e no Android
- [ ] Nenhuma chamada HTTP fora de `api.rs`; nenhum f64 para dinheiro
- [ ] As 3 pendências visuais da Fase 1 resolvidas
- [ ] PRD: 4B `complete`, 4C criada

## Risks
| Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|
| Widgets do Slint (ComboBox, DatePicker) desconfortáveis no toque | M | UX ruim no celular | Datas como texto dd/mm/aaaa com "hoje" preenchido; ComboBox simples; trocar depois se incomodar |
| Teclado do Android cobrindo campos | M | Formulário difícil | Formulários dentro de `ScrollView`; verificar no aparelho |
| APK debug de 200 MB demora para instalar | H | Ciclo lento de teste | Testar layout no desktop estreito; APK só no fim de cada task grande |
| Muitos `.slint` com estado espalhado | M | Difícil manter | Estado de navegação num lugar só (`Principal`); telas recebem dados por propriedades e devolvem por callbacks |

## Notes
- Confidence: 6/10. A API está pronta e testada; o risco é a parte visual e o toque no Android, que só o aparelho confirma.
- Fase 4C (relatórios e cadastros completos) será planejada depois desta.

### Resultado (2026-12-13)
- `cargo test --workspace`: 41 (contabil, +2 de `Centavos::de_texto`) + 3 (app, datas e valores) + 44 (servidor); clippy `-D warnings` limpo; wasm do contabil OK.
- **Navegador** (testado no navegador embutido, servidor real com banco temporário): primeiro acesso → entidade "Casa" → conta "Luz" R$ 150,00 com fornecedor novo "Copel" (cadastro rápido) → razonete da despesa → lista com selo "Vencido" → pagar com banco novo "Nubank" (cadastro rápido), juros/multa sugeridos R$ 4,55 por 31 dias → razonete com 3 contas → detalhe "Pago" → estorno → volta a "Vencido" → Geladeira R$ 3.000 em 3x pela tela → 3 parcelas → Sair → senha errada → servidor desligado ("Sem conexão…"). Sessão lembrada ao recarregar a página.
- **Desktop**: compila e abre sem erro (janela "Contabilidade acessível"); o fluxo não foi clicado nele — é o mesmo código Slint do navegador.
- **Android** (Galaxy Note20, via adb): tema escuro do sistema seguido; título abaixo da barra de status e abas acima da barra de navegação (safe area OK); sessão lembrada ao reabrir. Fluxo pelo toque: primeiro acesso → entidade → conta Luz R$ 150,00 → razonete → lista "Em aberto" → detalhe → pagar com Dinheiro → razonete do pagamento. **Achado e corrigido:** o teclado cobria os campos de baixo do formulário → `padding-bottom` considera `virtual-keyboard-size` e as abas somem com o teclado aberto (conferido no aparelho: dá para rolar até o Salvar). Detalhe visual: a alça do cursor do Android fica sobre o rótulo ao rolar com o campo focado (do Slint; sem efeito no uso).
- Desvios do plano:
  - Telas em 6 arquivos (`estado`, `comum`, `inicio`, `titulos`, `formularios`, `razonete`, `app`) com um `global Estado`: as telas só leem e chamam `Estado`; o Rust guarda o resto em `thread_local` (tudo roda na thread da interface).
  - `Centavos::de_texto` devolve `Option` (a tela tem a própria mensagem).
  - Razonetes empilhados em coluna em qualquer largura (Slint 1.19 não tem layout que quebra linha).
  - Navegador: canvas com `100vw/100vh !important` (o winit grava o tamanho preferido inline) e `overflow:hidden` (o `<input>` oculto do Slint criava barras de rolagem e mudava a escala).
  - Telas com rolagem usam `content-width: self.visible-width`; o contêiner das telas é um layout (num `Rectangle` elas ficavam com a largura preferida e passavam da borda).
- Limites conhecidos: juros sugeridos são do saldo inteiro; numa baixa parcial o usuário ajusta à mão. O token fica em arquivo no `%APPDATA%` (desktop), no armazenamento interno (Android) e no `localStorage` (navegador). A emulação "mobile" do navegador embutido mistura DPR (2) com a escala real (1,25) e não serve para julgar o layout estreito.
