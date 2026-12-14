# Contexto do projeto "Contabilidade acessível para todos"

> Cole este texto inteiro na outra IA. No fim há um espaço para escrever o que você quer dela.

---

Você vai me ajudar num projeto de software que já está em andamento. Leia todo este contexto antes de responder. Responda sempre em **português do Brasil**. Se algo aqui não bastar para responder com segurança, pergunte antes de supor.

## 1. O que é o produto

Reescrita em **Rust** de um app de "Contas a pagar" que hoje é um Electron com um único `index.html` (~2.160 linhas, dados em `localStorage`). O novo app se chama **"Contabilidade acessível para todos"** e também é projeto de portfólio.

- **Problema:** pessoas sem formação contábil (indivíduos, famílias, pequenos negócios) usam apps que escondem a contabilidade ou ERPs densos demais. No app antigo a mesma informação é digitada várias vezes, os dados ficam presos num dispositivo e os conceitos contábeis não aparecem (e a checagem de partidas dobradas era falsa).
- **Solução:** um app único (desktop, Android e navegador) que fala com um servidor no PC do autor. Tudo é digitado uma vez e referenciado por ID. Cada conta lançada e cada pagamento geram lançamentos em **partida dobrada** automaticamente, mostrados de forma visual (razonetes em T) e explicados em linguagem simples.
- **Hipótese:** mostrar a contabilidade de forma visual e explicada faz um iniciante entender a própria situação financeira. Sucesso = o autor usar 30 dias seguidos sem voltar ao app antigo.
- **Público:** quem não sabe contabilidade; na v1, o próprio autor e a família. O autor é especialista no domínio (contabilidade, inventários, controles internos) e não domina Rust: o código é escrito por IA e isso é declarado ("vibecode").
- **Fora do escopo:** NF-e/SPED, folha, Open Finance (usaremos OFX/CSV), modo offline, iOS/lojas, grandes empresas, escolha de regime (competência fixa).

## 2. Arquitetura

- Workspace Cargo com 3 crates:
  - `contabil` — regras de domínio puras: dinheiro em centavos (`Centavos(i64)`, nunca float), plano de contas padrão, `Lancamento` que só se constrói balanceado, regras de baixa, juros/multa e desconto, parcelas.
  - `server` — **Axum 0.8 + sqlx + SQLite**. Só o servidor abre o banco (`contas.db`), por isso os dados são os mesmos em todos os aparelhos. Também serve a versão web do app (`app/web`). Escuta em `0.0.0.0:3000`; o celular acessa pela rede local ou Tailscale.
  - `app` — **Slint 1.19** (um só código para desktop, Android e WASM) + `ehttp` para chamar a API.
- Sem modo offline: o app sempre chama a API.
- Autenticação: usuário e senha, sessão por token Bearer lembrada 30 dias no aparelho. Só o primeiro usuário se cadastra sozinho. Acesso por entidade: cada usuário só vê as entidades das quais é membro (não membro recebe 404).
- Hospedagem: PC do autor; backup = copiar o arquivo do SQLite.

## 3. Regras contábeis (decididas pelo autor — respeite)

- **Competência fixa:** a despesa/receita é reconhecida na data da compra ou do serviço; o pagamento (baixa) só movimenta caixa/banco contra contas a pagar/receber.
- **Partida dobrada garantida em duas camadas:** pelo tipo em `contabil` e no banco (a view `lancamentos_desbalanceados` deve estar sempre vazia).
- **Lançamentos, partidas e auditoria são imutáveis** (triggers bloqueiam UPDATE/DELETE). Erro se corrige por **estorno** (lançamento inverso). Cadastros não se apagam: **inativam**.
- **Plano de contas** pronto e editável, um modelo para pessoa física e outro para empresa. Pessoa física: `1 Ativo › 1.1 Disponível › 1.1.1 Dinheiro, 1.1.2 Contas bancárias (subcontas 1.1.2.NNN automáticas por banco), 1.1.3 Valores a receber`; `2 Passivo › 2.1 Dívidas › 2.1.1 Contas a pagar, 2.1.2 Cartão e empréstimos`; `3 Patrimônio`; `4 Receitas › 4.1 Rendas…, 4.2 Receitas financeiras (4.2.1 descontos obtidos, 4.2.2 juros recebidos)`; `5 Despesas › 5.1 Despesas do dia a dia (5.1.1 Moradia … 5.1.6 Outros), 5.2 Despesas financeiras (5.2.1 juros e multas pagos, 5.2.2 descontos concedidos, 5.2.3 tarifas)`. Contatos não viram subconta (o saldo por contato vem do título).
- **Categoria nova** ganha código automático (maior filho + 1); não se cria subconta em conta que já tem lançamentos nem nas contas fixas de juros/desconto.
- **Juros e multa:** sugeridos (2% de multa + 1% ao mês pro rata) e editáveis na baixa.
- **Descontos:** comercial reduz a despesa/receita; financeiro vai para resultado financeiro na baixa.
- **Centro de custo:** obrigatório nas contas de resultado; padrão "Geral".
- **Parcelado:** o total é reconhecido na compra; gera N títulos de parcela. **Recorrente:** gera N meses na hora, cada um na sua competência.
- **Ajuste de valor** de um título gera lançamento de ajuste pela diferença.
- **Caixa** (para fluxo de caixa e saldo disponível) = `1.1.1` + `1.1.2` e filhas; `1.1.3` não é caixa.

## 4. Banco (SQLite, migrações em `server/migrations`)

`usuarios`, `sessoes`, `entidades`, `membros`, `contas` (plano), `centros_custo`, `contatos`, `contas_bancarias`, `lancamentos`, `partidas` (lado `D`/`C`, valor em centavos, centro de custo), `auditoria` (gravada na mesma transação de cada escrita), `titulos` (pagar/receber; situação e saldo são **calculados**, nunca gravados), `baixas` (com `estorno_lancamento_id`), `titulos_lancamentos` (motivo: reconhecimento, ajuste, cancelamento, baixa, estorno). Datas como texto `AAAA-MM-DD`; tabelas `STRICT`.

## 5. API (todas sob `/entidades/{id}`, exceto login)

- `POST /usuarios`, `POST|DELETE /sessao`, `GET|POST /entidades`, `POST /entidades/{id}/membros`
- Cadastros (GET lista com `?inativos=true`, POST cria, PATCH `{nome, ativo, …}` — `""` apaga um campo, `null` mantém): `contas` (`/contas/{codigo}`), `centros-custo`, `contatos`, `contas-bancarias`; `GET auditoria`
- Títulos: `GET|POST titulos` (filtros `tipo`, `situacao`, `de`, `ate`), `GET|PATCH titulos/{id}`, `POST titulos/{id}/cancelamento`, `GET titulos/{id}/encargos?data=` (sugestão de juros), `POST titulos/{id}/baixas`, `POST baixas/{id}/estorno`
- Relatórios: `GET lancamentos/{id}` (razonete), `razao?conta&de&ate`, `balancete?ate`, `aging?tipo&data` (faixas a vencer / 1–30 / 31–60 / 61–90 / +90), `dre?mes=AAAA-MM`, `fluxo-caixa?mes=AAAA-MM`, `resumo?data=` (números da tela inicial)
- Erros: 401 sem sessão, 404 não membro ou não existe, 409 conflito, 422 dado inválido, sempre com mensagem em português.

## 6. App (Slint)

- Telas em `app/ui/*.slint`, um `global Estado` em `estado.slint` com todas as propriedades e callbacks; o Rust (`app/src/*.rs`) preenche e responde. Tudo roda na thread da interface.
- Navegação adaptativa: menu lateral se a janela tem ≥ 600 px; abas embaixo no celular. Abas: **Início, Pagar, Receber, Contábil, Mais**, mais um botão **"?"** que explica a tela atual.
- Pilha do "Voltar": `daqui()` marca a tela atual como origem; `ir(tela)` só empilha quando a tela nova abre de fato; `abrir_aba` limpa a pilha; `voltar()` recarrega a tela anterior.
- Telas: login, entidades, Início (saldo disponível, a pagar em 7 dias com vencidos, resultado do mês, a receber em 7 dias), listas a pagar/receber, detalhe, nova conta (avulsa/parcelada/mensal), baixa, razonete, editar título, Contábil (DRE do mês, fluxo de caixa, balancete, razão, vencidos), cadastros (contatos, bancos, categorias, centros de custo), glossário.
- Textos de ajuda e glossário ficam em `app/src/ajuda.rs` (rascunho para o autor revisar).
- Cuidados de Slint já aprendidos: telas em `ScrollView` usam `content-width: self.visible-width`; o contêiner das telas é um `VerticalLayout`; evitar binding loop com `root.width`; no Android, padding inferior = `max(safe-area-insets.bottom, virtual-keyboard-size.height)` e abas escondidas com o teclado aberto; não usar `width` e `min-width` juntos.
- sqlx 0.9 recusa SQL montado com `format!`: use texto fixo (`concat!`).

## 7. Fases (PRD em `.claude/PRPs/prds/contas-a-pagar-rust.prd.md`, planos em `.claude/PRPs/plans/`)

| # | Fase | Status |
|---|---|---|
| 1 | Teste técnico Slint + Axum em desktop, Android e web | completa |
| 2 | Núcleo contábil (`contabil`) | completa |
| 3 | Servidor e banco | completa |
| 4A | Títulos, baixas e contabilidade visível (API) | completa |
| 4B | Telas do fluxo do MVP | completa |
| 4C | Telas de contabilidade e cadastros | completa |
| 5 | Relatórios (DRE, fluxo de caixa), tela Início, "?" e glossário | completa (não testada no celular) |
| 6 | Conciliação + migração: importar OFX e CSV (com mapeamento de colunas), sugerir correspondência por valor e data, importar o JSON de backup do app antigo | **próxima** |
| 7 | Empacotar para portfólio: instalador Windows, APK, build web, README com prints e guia do Tailscale | pendente |

Depois da v1 (não agora): fluxo de caixa previsto, papéis (dono/familiar/contador), inventário/estoque.

Pendências conhecidas: conferir a Fase 5 no celular (5 abas + "?" podem ficar apertadas em telas de 360 px); o autor revisar os textos de ajuda; o README está desatualizado de propósito até a Fase 7.

## 8. Como trabalhamos (siga)

- **Fluxo PRP:** cada fase tem um plano (`*.plan.md`) com as decisões do autor, tarefas, testes e, ao final, uma seção "Resultado"; o PRD marca a fase `in-progress`/`complete`.
- **Menor mudança completa:** nada de abstração, opção ou código "para depois" que ninguém pediu; reutilize o que já existe; comente só o porquê. Atalho com limite conhecido leva um comentário `shortcut: <limite>, <quando melhorar>`.
- **Testes:** regra nova não trivial deixa um teste. Servidor: testes de integração em `server/tests/api.rs` (SQLite em memória). Antes de entregar: `cargo test --workspace` e `cargo clippy --workspace --all-targets -- -D warnings` limpos.
- **Código, nomes, mensagens e comentários em português.**
- **Commits** só quando o autor pedir; push só com permissão explícita. Mensagens no estilo `feat: fase N - descrição`.
- O autor valida regras contábeis, não sintaxe: explique decisões em linguagem simples.

Comandos úteis:
```bash
cargo run -p server                                          # servidor + web em http://localhost:3000
cargo run -p app                                             # app desktop
wasm-pack build app --dev --target web --out-dir web/pkg     # versão web
API_URL=http://<ip-do-pc>:3000 cargo apk build -p app --lib  # APK Android
```

---

## O que eu quero de você

[Escreva aqui o pedido. Exemplos: "revise o plano da Fase 6", "sugira o formato de importação CSV", "critique a UX da tela Início para leigos", "revise os textos do glossário".]
