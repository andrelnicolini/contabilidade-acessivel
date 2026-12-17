# Contas a pagar — Contabilidade acessível (reescrita em Rust)

## Problem Statement

Pessoas sem formação contábil (indivíduos, famílias e pequenos negócios) controlam suas contas em ferramentas que ou escondem a contabilidade (apps de finanças pessoais) ou a mostram de forma densa demais (ERPs para PME). No app atual, a mesma informação precisa ser digitada em várias telas, os dados ficam presos em um único dispositivo e os conceitos contábeis (partidas dobradas, razonetes, centros de custo) não aparecem. O custo: retrabalho diário, dados divergentes entre dispositivos e nenhuma compreensão real da situação financeira.

## Evidence

- Relato do autor (usuário diário do app atual): "digitar a mesma coisa em várias telas"; tela inicial "confusa, com muitas informações".
- Código atual: os lançamentos contábeis são recalculados na hora a partir das contas, com nomes de conta fixos (`index.html:1884`); não há plano de contas nem centro de custo como dado.
- Código atual: a verificação de partidas dobradas é falsa, porque débito e crédito usam a mesma fórmula e a tela sempre mostra "BALANCEADO" (`index.html:1923-1927`).
- Código atual: dados em `localStorage` por dispositivo; não há sincronização entre desktop e celular.
- Público amplo (iniciantes, PMEs, escritórios contábeis): suposição, a validar com o uso próprio e com feedback de recrutadores e clientes.

## Proposed Solution

Um app multiplataforma (desktop, Android e navegador) com interface única em Rust (Slint) que conversa com um servidor Rust (Axum + SQLite) rodando no PC do autor. Toda informação é digitada uma vez e referenciada por ID (contato, conta bancária, conta contábil, centro de custo). Cada baixa de conta a pagar ou a receber gera automaticamente lançamentos em partida dobrada, garantidos pelo domínio (débitos = créditos), e o app mostra esses lançamentos de forma visual (razonetes em T), com explicação contextual ("?") para leigos. Escolhemos servidor central conectado (sem modo offline) por ser o caminho mais simples para um banco unificado.

## Key Hypothesis

Acreditamos que mostrar os lançamentos contábeis de forma visual e explicada fará um iniciante entender a própria situação financeira.
Saberemos que acertamos quando o autor usar o app no dia a dia por 1 mês sem voltar ao app antigo.

## What We're NOT Building

- Nota fiscal, SPED e obrigações fiscais: fora do público de iniciantes e muito complexo.
- Folha de pagamento: outro domínio.
- Integração direta com bancos (Open Finance): exige instituição regulada; usaremos importação OFX/CSV.
- Modo offline com sincronização posterior: dobraria o escopo; o app só funciona conectado.
- Suporte a grandes empresas: fora do público agora.
- App iOS e publicação nas lojas: basta APK, instalador desktop e versão web.
- Escolha de regime contábil: competência fixa.

## Success Metrics

| Metric | Target | How Measured |
|--------|--------|--------------|
| Uso diário real | 30 dias seguidos sem usar o app antigo | Autoavaliação do autor |
| Digitação única | Nenhum dado cadastrado em mais de uma tela | Revisão dos fluxos: todo campo repetido é um seletor de cadastro |
| Integridade contábil | 100% dos lançamentos balanceados | Constraint no banco + testes do `core` |
| Mesmo dado em todo lugar | Alteração no desktop aparece no celular ao recarregar | Teste manual em 2 dispositivos |
| Pronto para portfólio | Rodar localmente seguindo o README em ≤ 15 min | Teste do README do zero |

## Open Questions

- [ ] O Slint compila o mesmo código para Android e para WASM com uma interface deste tamanho? (validar na Fase 1)
- [ ] Autenticação: usuário e senha simples com sessão é suficiente para acesso via Tailscale?
- [ ] Conteúdo dos módulos de conhecimento: quem escreve os textos? (sugestão: o autor, que é o especialista do domínio)
- [ ] Formato exato dos OFX/CSV dos bancos que o autor usa (precisa de arquivos de exemplo)
- [ ] Modelo de plano de contas simplificado: qual estrutura para PF e para empresa? (o autor define)

---

## Users & Context

**Primary User**
- **Who**: qualquer pessoa sem formação contábil que controla finanças pessoais e/ou de um pequeno negócio; na v1, o próprio autor e a família.
- **Current behavior**: usa o app Electron atual, um dispositivo por vez, digitando dados repetidos.
- **Trigger**: chega uma conta, entra um recebimento ou é preciso entender "para onde foi o dinheiro".
- **Success state**: registra uma vez, de qualquer dispositivo, e entende o impacto contábil sem precisar saber contabilidade.

**Job to Be Done**
Quando eu penso em contabilidade, quero que as informações sejam acessíveis, para agilizar o dia a dia e entender mais facilmente as situações.

**Non-Users**
Grandes empresas e escritórios que precisam de obrigações fiscais (SPED, NF-e).

**Portfolio audience**
Empresas, escritórios contábeis e clientes de freelance. O diferencial mostrado é o domínio do autor em contabilidade, inventários e controles; o código é declaradamente escrito com IA (vibecode).

---

## Solution Detail

### Core Capabilities (MoSCoW)

| Priority | Capability | Rationale |
|----------|------------|-----------|
| Must | Cadastros únicos: entidades (PF/empresa), contatos, contas bancárias, plano de contas (modelo pronto e editável), centros de custo | Base do "digitar uma vez só" |
| Must | Contas a pagar: parcelas, recorrência, baixa parcial, juros, multa e desconto | Núcleo do app atual |
| Must | Contas a receber (mesmos recursos) | Necessário para DRE e fluxo de caixa |
| Must | Partida dobrada automática + razonetes em T + razão + balancete | Diferencial central: contabilidade visível |
| Must | Conciliação bancária via OFX/CSV | Pedido explícito |
| Must | DRE e fluxo de caixa realizado | Leitura da situação |
| Must | Tela inicial de BI com 3 a 5 indicadores e detalhamento ao clicar | Substitui a tela inicial confusa |
| Must | "?" contextual em cada tela + glossário | Contabilidade acessível |
| Must | Login de usuário | Dados no servidor exigem autenticação |
| Must | Trilha de auditoria (quem alterou o quê e quando) | Controles internos; ponto forte do autor |
| Must | Aging de vencidos | Consulta barata sobre dados existentes |
| Must | Importar o backup JSON do app atual | Migração sem redigitar |
| Should | Fluxo de caixa previsto | Depende de A/B/C estáveis |
| Should | Papéis (dono, familiar, contador somente leitura) | Útil, não bloqueia a v1 |
| Should | Inventário/estoque (custo médio, inventário físico versus sistema) | Ponto forte do autor; dobra o escopo, por isso vem na v2 |
| Could | Trilhas de aprendizado, anexos de comprovante, aprovação de pagamento, Pix (chave/QR), exportar Excel/PDF, avisos de vencimento, orçamento planejado versus realizado | Melhorias após validar a hipótese |
| Won't | NF-e/SPED, folha, Open Finance, offline, iOS, escolha de regime | Ver "What We're NOT Building" |

### MVP Scope

Uma entidade com plano de contas padrão; cadastrar contato e conta bancária; lançar uma conta a pagar e uma a receber; dar baixa; ver o lançamento em partida dobrada no razonete; ver o balancete; tudo pelo desktop e pelo celular contra o mesmo servidor.

### User Flow

Login → tela inicial (a pagar esta semana, saldo, resultado do mês) → "Nova conta a pagar" (escolher contato, conta contábil e centro de custo já cadastrados) → baixa → o app mostra "veja o que isso gerou na contabilidade" (razonete em T + "?" explicando débito e crédito).

---

## Technical Approach

**Feasibility**: MEDIUM. O domínio é bem conhecido; os riscos são o Slint em mobile/web e o servidor caseiro.

**Architecture Notes**
- Workspace Cargo com 3 crates: `contabil` (domínio: dinheiro em centavos `i64`, `Lancamento` que só se constrói balanceado, regras de baixa, juros e desconto), `server` (Axum + `sqlx` + SQLite) e `app` (Slint: desktop, Android e WASM). `contabil` é compartilhado, então as regras são escritas uma vez só.
- Sem modo offline: o app sempre chama a API, e só o servidor abre o arquivo do SQLite. Por isso o banco é unificado entre todos os dispositivos.
- Banco relacional normalizado: cada campo repetido vira chave estrangeira, o que resolve o "digitar uma vez".
- Partidas dobradas garantidas em duas camadas: tipo no `core` + checagem no banco (soma de débitos = soma de créditos por lançamento, via trigger ou checagem na transação).
- Auditoria: tabela de eventos gravada na mesma transação de cada escrita.
- Hospedagem: servidor + arquivo SQLite (`contas.db`) no PC do autor; backup = copiar o arquivo; o celular acessa fora de casa via Tailscale (grátis).
- Competência fixa: o lançamento de despesa/receita ocorre na data de competência; a baixa movimenta caixa/banco contra contas a pagar/receber.

**Technical Risks**

| Risk | Likelihood | Mitigation |
|------|------------|------------|
| Slint Android/WASM com limitações para esta interface | M | Fase 1 é um teste técnico: uma tela com login e lista nas 3 plataformas antes de tudo |
| Servidor no PC desligado = app inacessível | H | Aceito para portfólio; documentar no README; trocar por nuvem depois |
| Autor não domina Rust, o que dificulta revisar o código | H | `core` com testes legíveis em português descrevendo regras contábeis; o autor valida as regras, não a sintaxe |
| Erros de arredondamento em juros/desconto | M | Centavos inteiros + testes de casos-limite no `core` |
| Formatos OFX/CSV variam por banco | M | Começar com os bancos do autor; o importador CSV aceita mapeamento de colunas |

---

## Implementation Phases

<!--
  STATUS: pending | in-progress | complete
  PARALLEL: phases that can run concurrently (e.g., "with 3" or "-")
  DEPENDS: phases that must complete first (e.g., "1, 2" or "-")
  PRP: link to generated plan file once created
-->

| # | Phase | Description | Status | Parallel | Depends | PRP Plan |
|---|-------|-------------|--------|----------|---------|----------|
| 1 | Teste técnico | Workspace + Slint "olá" em desktop, Android e WASM chamando um endpoint Axum | complete | - | - | [fase-1-teste-tecnico.plan.md](../plans/fase-1-teste-tecnico.plan.md) |
| 2 | Núcleo contábil (`contabil`) | Dinheiro, plano de contas padrão, lançamento balanceado, regras de baixa, juros e desconto, com testes | complete | with 3 | 1 | [fase-2-nucleo-contabil.plan.md](../plans/fase-2-nucleo-contabil.plan.md) |
| 3 | Servidor e banco | Schema SQLite, migrações, login, CRUD de cadastros, auditoria | complete | with 2 | 1 | [fase-3-servidor-banco.plan.md](../plans/fase-3-servidor-banco.plan.md) |
| 4A | Pagar/receber + contabilidade visível (API) | Títulos avulsos, parcelados e recorrentes; baixas, cancelamento e estorno; lançamento, razão, balancete e aging via API | complete | - | 2, 3 | [fase-4a-titulos-api.plan.md](../plans/fase-4a-titulos-api.plan.md) |
| 4B | Telas do fluxo do MVP | Telas Slint: login lembrado, entidade, listas a pagar/receber, nova conta (avulsa/parcelada/mensal), baixa, razonete; navegação adaptativa; correções visuais da Fase 1 | complete | - | 4A | [fase-4b-telas-mvp.plan.md](../plans/fase-4b-telas-mvp.plan.md) |
| 4C | Telas de contabilidade e cadastros | Razão, balancete, aging, cadastros completos (editar/inativar), ajuste de valor | complete | - | 4B | [fase-4c-telas-contabilidade-cadastros.plan.md](../plans/fase-4c-telas-contabilidade-cadastros.plan.md) |
| 5 | Relatórios + BI + ajuda | DRE, fluxo de caixa realizado, tela inicial com indicadores, "?" e glossário | complete | with 6 | 4 | [fase-5-relatorios-bi-ajuda.plan.md](../plans/fase-5-relatorios-bi-ajuda.plan.md) |
| 6 | Conciliação + migração | Importação OFX/CSV e conciliação; importar o backup JSON do app atual | complete | with 5 | 4 | [fase-6-conciliacao-migracao.plan.md](../plans/fase-6-conciliacao-migracao.plan.md) |
| 7 | Empacotar para portfólio | Instalador Windows, APK, build web, README com prints e guia do Tailscale | complete | - | 5, 6 | [fase-7-empacotar-portfolio.plan.md](../plans/fase-7-empacotar-portfolio.plan.md) |

### Phase Details

**Phase 1: Teste técnico**
- **Goal**: provar que Slint + Axum funciona nas 3 plataformas antes de investir.
- **Scope**: workspace Cargo; endpoint `/health`; tela Slint que mostra a resposta; build desktop, APK e WASM.
- **Success signal**: as 3 builds abrem e mostram dados vindos do servidor no PC.

**Phase 2: Núcleo contábil**
- **Goal**: regras contábeis corretas e testadas, independentes de interface e banco.
- **Scope**: tipos `Centavos`, `Conta`, `Lancamento` (só existe balanceado), plano de contas padrão PF e empresa, cálculo de baixa parcial, juros, multa e desconto.
- **Success signal**: testes passam, incluindo os casos-limite de arredondamento e baixa parcial.

**Phase 3: Servidor e banco**
- **Goal**: banco unificado e seguro.
- **Scope**: migrações `sqlx`; tabelas de entidades, contatos, contas bancárias, plano de contas, centros de custo, usuários, auditoria; login com hash de senha; checagem de balanceamento no banco.
- **Success signal**: CRUD via API; tentativa de gravar um lançamento desbalanceado é rejeitada pelo banco.

**Phase 4: Pagar/receber + contabilidade visível**
- **Goal**: o núcleo de valor do produto.
- **Scope**: telas e endpoints de contas a pagar e a receber, parcelas, recorrência, baixa; razonetes em T; razão; balancete; aging.
- **Success signal**: o fluxo do MVP funciona do desktop e do celular sobre o mesmo dado.

**Phase 5: Relatórios + BI + ajuda**
- **Goal**: entender a situação sem saber contabilidade.
- **Scope**: DRE; fluxo de caixa realizado; tela inicial com 3 a 5 indicadores e detalhamento ao clicar; "?" por tela; glossário.
- **Success signal**: a tela inicial cabe em uma tela de celular sem rolagem; cada termo contábil tem uma explicação.

**Phase 6: Conciliação + migração**
- **Goal**: dados reais do banco e do app antigo, sem redigitar.
- **Scope**: importar OFX e CSV (com mapeamento de colunas); sugerir correspondência por valor e data; importar o JSON do "Salvar tudo" do app atual.
- **Success signal**: o extrato de um mês do autor é conciliado; o backup atual é importado sem perda.

**Phase 7: Empacotar para portfólio**
- **Goal**: qualquer recrutador consegue ver e entender.
- **Scope**: instalador Windows, APK, build web servida pelo próprio Axum, README com prints, arquitetura e aviso de vibecode.
- **Success signal**: README seguido do zero em ≤ 15 min.

### Parallelism Notes

As Fases 2 e 3 só dependem da estrutura da Fase 1 e não tocam os mesmos arquivos (`core/` versus `server/`). As Fases 5 e 6 dependem apenas da 4 e são independentes entre si (relatórios versus importação).

---

## Decisions Log

| Decision | Choice | Alternatives | Rationale |
|----------|--------|--------------|-----------|
| Linguagem | Rust (app e servidor) | Manter Electron/HTML | Pedido do autor; portfólio |
| Interface | Slint | Dioxus, egui, Tauri | Um código para desktop, Android e WASM, sem HTML/webview; egui é fraco no mobile |
| Backend | Axum + SQLite + sqlx (decidido 2026-12-13; antes PostgreSQL) | PostgreSQL, Supabase | Banco unificado via servidor único; nada para instalar; backup é copiar um arquivo; uso familiar fica muito abaixo do limite de escrita do SQLite. SQL mantido portável para migrar a PostgreSQL se houver muitos usuários |
| Conectividade | Só online | Offline-first com sincronização | Offline dobraria o escopo |
| Hospedagem | PC do autor + Tailscale | Nuvem grátis (Neon/Render) | Orçamento zero; portfólio |
| Regime contábil | Competência fixa | Caixa; escolher por entidade | Mais correto e mais simples |
| Plano de contas | Modelo pronto simplificado e editável | Montado do zero | Iniciantes não sabem montar |
| Banco/integração | OFX/CSV | Open Finance | Open Finance exige instituição regulada |
| Dinheiro | Centavos `i64` | `f64` (atual) | Evita erro de arredondamento |
| Autoria do código | Claude escreve; declarado como vibecode | Autor escreve | Foco nos pontos fortes do autor (domínio) |
| Inventário | v2 | v1 | Dobra o escopo; validar a hipótese antes |
| Descontos (Fase 2) | Comercial reduz a despesa/receita; financeiro vai para resultado financeiro na baixa | Tudo como "Descontos obtidos" | Separação contábil correta e mais didática |
| Juros e multa (Fase 2) | Sugeridos (2% + 1% a.m. pro rata), editáveis na baixa | Só o excesso pago | Mantém a ajuda do app atual sem impor o valor |
| Centro de custo (Fase 2) | Obrigatório em contas de resultado; padrão "Geral" | Opcional | Relatórios por centro sempre fecham |
| Telas da Fase 4 | 4B fluxo do MVP; 4C relatórios e cadastros | Tudo na 4B | Usar o app no dia a dia mais cedo |
| Navegação (Fase 4B) | Adaptativa: abas embaixo < 600 px, menu lateral acima | Abas em tudo | Não parecer app de celular esticado no PC |
| Sessão (Fase 4B) | Lembrada por 30 dias no aparelho | Senha sempre | Uso diário em família |
| Tema (Fase 4B) | Segue o sistema (claro/escuro) | Só claro | Sem configuração para o usuário |
| Navegação (Fase 4C) | Quarta aba "Contabilidade" (balancete, razão, vencidos); cadastros em Mais | Tudo em Mais | Balancete a um toque |
| Aging (Fase 4C) | Tela "Vencidos" própria, por faixa | Resumo no topo das listas | Não mexer nas listas da 4B |
| Plano de contas (Fase 4C) | Criar categoria com código automático, renomear, inativar | Só renomear/inativar | Usuário não precisa saber o que é código contábil |
| Divisão da Fase 4 | 4A API e 4B telas | Fase única | Validar as regras antes de desenhar telas; cada metade cabe numa sessão |
| Parcelado (Fase 4) | Total reconhecido na compra; N títulos de parcela | Despesa por parcela | Competência correta |
| Recorrente (Fase 4) | Gerar N meses na hora, cada um na sua competência | Um mês por vez | Aparece no aging e na previsão |
| Correções (Fase 4) | Cancelar título e estornar baixa por lançamento inverso | Só cancelar sem baixa | Lançamentos imutáveis; erro tem conserto visível no razão |
| Acesso (Fase 3) | Por entidade: usuário só vê entidades de que é membro | Todos veem tudo | Separar dados pessoais e da empresa entre pessoas |
| Contatos no plano (Fase 3) | Conta única 2.1.1/1.1.3; saldo por contato vem do título | Subconta por contato | Plano enxuto para iniciantes |
| Bancos no plano (Fase 3) | Subconta automática 1.1.2.NNN por conta bancária | Conta única | Saldo por banco e conciliação (Fase 6) |
| Exclusão (Fase 3) | Inativar; lançamentos e auditoria imutáveis (correção por estorno) | Apagar | Não quebrar histórico nem a trilha de auditoria |
| Nome do crate de regras | `contabil` | `core` | `core` colide com o crate base do Rust |
| Conciliação (Fase 6) | Linha sem par é lançada dali: baixa de título sugerido ou lançamento avulso; ou ignorada | Só ligar a baixas existentes | Fecha o extrato sem trocar de tela |
| Saldo inicial (Fase 6) | Saldo de abertura por banco: D 1.1.2.NNN / C 3.1 | Sem saldo inicial | Saldo do app comparável ao do extrato |
| Migração (Fase 6) | "Cartão"/"Empréstimo" viram despesa 5.1.x; baixas antigas saem de uma conta escolhida na importação | Mapear categoria a categoria; sempre Dinheiro | Sem redigitar; o app antigo não tem o detalhe |
| Arquivos (Fase 6) | Seletor do sistema (`rfd`) no desktop e no navegador; sem importação no celular | Colar texto | Importar é tarefa de mesa, uma vez por mês |
| Sugestão de par (Fase 6) | Mesmo banco, valor exato, até 5 dias | Mesmo dia | Compensação de boleto e fins de semana |
| Servidor no PC (Fase 7) | O app do PC liga o servidor embutido se nada responde no endereço local; banco em %APPDATA% | Instalar servidor à parte ou como serviço | Um instalador, nenhum terminal; `server.exe` incluso para uso sem janela |
| Endereço do servidor (Fase 7) | Campo "Servidor" no login, lembrado no aparelho | Endereço fixo no build | Um APK só serve para qualquer PC, na rede ou no Tailscale |
| Demonstração (Fase 7) | Botão "Criar dados de exemplo" (rota `POST /entidades/exemplo`, datas relativas a hoje) | Banco de exemplo pronto | Sempre há vencidos e mês corrente cheio; mesma API do resto |
| Distribuição (Fase 7) | Release no GitHub por Actions numa tag `v*`; APK assinado com chave de teste | Build à mão; loja | Sem segredo no repositório; loja fora do escopo |
| Slint segue? (Fase 1) | Sim: desktop, navegador e Android validados | Trocar de UI | O mesmo código rodou nas 3 plataformas contra o mesmo servidor |

---

## Research Summary

**Market Context**
Apps de finanças pessoais (Mobills, Organizze, YNAB, Actual Budget) são simples, mas escondem a contabilidade; sistemas para PME (Conta Azul, Nibo, Granatum, Omie) têm contabilidade, centro de custo e DRE, mas a interface é densa. O meio-termo (contabilidade real com interface que ensina) é pouco atendido. Baseado em conhecimento prévio, sem pesquisa nova; precisa ser validado.

**Technical Context**
O app atual é um único `index.html` (~2.160 linhas) em Electron com `localStorage` por usuário. Já tem: login multiusuário com hash de senha, contas com parcelas/recorrência/baixa, categorias, fornecedores/Pix, razão, balancete, aging, BI, previsão por renda, exportação/importação JSON. Problemas a não repetir: partidas dobradas recalculadas (não gravadas) e checagem falsa (`index.html:1923`), dinheiro em `float`, nomes de conta fixos, dados soltos sem chaves.

---

*Generated: 2026-12-13 09:19*
*Status: DRAFT - needs validation*
