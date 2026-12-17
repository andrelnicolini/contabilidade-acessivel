//! App único (desktop, navegador e Android). As telas ficam em `ui/*.slint`; aqui elas
//! são ligadas à API. Tudo roda na thread da interface: as respostas chegam por `api`.

#[cfg(target_family = "wasm")]
use wasm_bindgen::prelude::*;

use std::cell::RefCell;

use contabil::Centavos;
use serde_json::{Value, json};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

mod ajuda;
mod api;
mod cadastros;
mod conciliacao;
mod contabilidade;
mod formato;
mod importar;
mod inicio;
mod sessao;
#[cfg(not(any(target_family = "wasm", target_os = "android")))]
mod servidor_local;

slint::include_modules!();

/// O que só o Rust precisa guardar: sessão, cadastros da entidade e o título aberto.
#[derive(Default)]
struct Local {
    sessao: Value, // {token, entidade, entidade_nome}
    contas: Value,
    contatos: Value,
    centros: Value,
    bancos: Value,
    titulo: Value,
    // o que cada posição das listas de escolha representa
    contatos_ids: Vec<Option<i64>>,
    categorias: Vec<String>,
    centros_ids: Vec<i64>,
    pagamento: Vec<String>,
    // "Voltar": telas de onde se veio; `origem` entra na pilha quando a tela nova abre de fato
    pilha: Vec<String>,
    origem: Option<String>,
    razao_conta: String,
    cadastros: Value,  // a lista aberta em Mais › cadastros
    cad_chave: String, // id (ou código, nas categorias) do item em edição
    cad_pai: String,   // grupo da categoria nova
    dre_mes: String,   // AAAA-MM na tela do DRE
    dre_de: String,    // período do DRE, para o razão de uma conta dele
    dre_ate: String,
    fluxo_mes: String,
    bancos_ids: Vec<i64>,        // posição da lista de bancos de Importar e Conciliação → id
    csv_banco: i64,              // CSV à espera do mapeamento de colunas
    csv_conteudo: String,
    conc_mes: String,            // AAAA-MM na conciliação
    conc: Value,                 // extrato do mês aberto
    conc_linha_id: i64,          // linha aberta no painel
    conc_sugestoes: Vec<Value>,  // corpo da conciliação de cada sugestão
    conc_contas: Vec<String>,    // códigos da lista "lançar em"
}

thread_local! {
    static JANELA: RefCell<Option<slint::Weak<Principal>>> = const { RefCell::new(None) };
    static LOCAL: RefCell<Local> = RefCell::new(Local::default());
}

fn local<R>(f: impl FnOnce(&mut Local) -> R) -> R {
    LOCAL.with(|l| f(&mut l.borrow_mut()))
}

fn ui<R: Default>(f: impl FnOnce(Estado) -> R) -> R {
    match JANELA.with(|j| j.borrow().as_ref().and_then(|w| w.upgrade())) {
        Some(t) => f(t.global::<Estado>()),
        None => R::default(),
    }
}

fn modelo<T: Clone + 'static>(itens: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(itens))
}

fn textos(itens: impl IntoIterator<Item = String>) -> ModelRc<SharedString> {
    modelo(itens.into_iter().map(SharedString::from).collect())
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn n(v: &Value) -> i64 {
    v.as_i64().unwrap_or_default()
}

fn lista(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn ent(caminho: &str) -> String {
    format!("/entidades/{}{caminho}", local(|l| n(&l.sessao["entidade"])))
}

fn hoje_api() -> String {
    formato::data_para_api(&formato::hoje()).unwrap_or_default()
}

fn ir(tela: &str) {
    let atual = ui(|e| e.get_tela().to_string());
    local(|l| {
        if let Some(origem) = l.origem.take().filter(|o| o != tela && *o == atual) {
            l.pilha.push(origem);
        }
    });
    ui(|e| {
        e.set_erro("".into());
        e.set_tela(tela.into());
    });
}

/// A próxima tela aberta empilha esta para o "Voltar"; se a busca falhar, nada é empilhado.
fn daqui() {
    let atual = ui(|e| e.get_tela().to_string());
    local(|l| l.origem = Some(atual));
}

const DATA_INVALIDA: &str = "Data inválida. Use dia/mês/ano, por exemplo 05/03/2026.";

fn data_ou_erro(texto: &str) -> Option<String> {
    let data = formato::data_para_api(texto);
    if data.is_none() {
        mostrar_erro(DATA_INVALIDA);
    }
    data
}

// ---------- usados por `api` ----------

fn token() -> Option<String> {
    local(|l| l.sessao["token"].as_str().map(String::from))
}

fn ocupado(sim: bool) {
    ui(|e| e.set_ocupado(sim));
}

fn mostrar_erro(msg: &str) {
    local(|l| l.origem = None);
    ui(|e| e.set_erro(msg.into()));
}

/// 401 sem sessão é o login que falhou; com sessão, ela venceu. Decidir pela requisição, e não pela
/// tela, porque várias buscas da mesma sessão vencida respondem 401 juntas.
fn sem_sessao(com_sessao: bool) {
    esquecer_sessao();
    let msg = if com_sessao {
        "Sua sessão expirou. Entre de novo."
    } else {
        "Login ou senha incorretos. (Só o primeiro usuário pode se cadastrar sozinho.)"
    };
    ui(|e| {
        e.set_tela("login".into());
        e.set_erro(msg.into());
    });
}

// ---------- login e entidade ----------

/// Apaga token e entidade; o endereço do servidor fica lembrado no aparelho.
fn esquecer_sessao() {
    local(|l| {
        let servidor = l.sessao["servidor"].clone();
        *l = Local::default();
        if servidor.is_null() {
            sessao::apagar();
        } else {
            l.sessao = json!({ "servidor": servidor });
            sessao::gravar(&l.sessao);
        }
    });
}

/// Confere e guarda o endereço digitado no login (no navegador não há campo: falso só se inválido).
fn usar_servidor() -> bool {
    if cfg!(target_family = "wasm") {
        return true;
    }
    let digitado = ui(|e| e.get_servidor().to_string());
    let Some(endereco) = formato::endereco_servidor(&digitado) else {
        mostrar_erro("Digite o endereço do servidor, como 192.168.0.10:3000");
        return false;
    };
    local(|l| {
        l.sessao = json!({ "servidor": endereco });
        sessao::gravar(&l.sessao);
    });
    true
}

fn iniciar() {
    let guardada = sessao::ler();
    local(|l| l.sessao = guardada.clone());
    #[cfg(not(target_family = "wasm"))]
    let servidor = guardada["servidor"].as_str().unwrap_or(api::PADRAO).to_string();
    #[cfg(target_family = "wasm")]
    let servidor = String::new();
    ui(|e| {
        e.set_hoje(formato::hoje().into());
        e.set_pode_escolher_servidor(cfg!(not(target_family = "wasm")));
        e.set_servidor(servidor.into());
    });
    if guardada["token"].is_null() {
        ir("login");
    } else if let Some(id) = guardada["entidade"].as_i64() {
        abrir_entidade(id, s(&guardada["entidade_nome"]));
    } else {
        carregar_entidades();
    }
}

fn entrar(login: String, senha: String) {
    if !usar_servidor() {
        return;
    }
    api::post("/sessao", json!({ "login": login, "senha": senha }), |v| {
        local(|l| {
            l.sessao["token"] = v["token"].clone();
            sessao::gravar(&l.sessao);
        });
        carregar_entidades();
    });
}

fn sair() {
    api::delete("/sessao");
    esquecer_sessao();
    ir("login");
}

fn carregar_entidades() {
    api::get("/entidades", |v| {
        let itens = lista(&v)
            .iter()
            .map(|e| Entidade { id: n(&e["id"]) as i32, nome: s(&e["nome"]).into(), tipo: s(&e["tipo"]).into() })
            .collect();
        ui(|e| {
            e.set_tem_exemplo(lista(&v).iter().any(|e| e["nome"] == EXEMPLO));
            e.set_entidades(modelo(itens));
        });
        ir("entidades");
    });
}

/// Nome dado pelo servidor à entidade de `POST /entidades/exemplo`.
const EXEMPLO: &str = "Exemplo (demonstração)";

fn criar_entidade(nome: String, empresa: bool) {
    let tipo = if empresa { "empresa" } else { "pessoa_fisica" };
    api::post("/entidades", json!({ "nome": nome, "tipo": tipo }), |v| abrir_entidade(n(&v["id"]), s(&v["nome"])));
}

fn abrir_entidade(id: i64, nome: String) {
    local(|l| {
        l.sessao["entidade"] = json!(id);
        l.sessao["entidade_nome"] = json!(nome);
        sessao::gravar(&l.sessao);
    });
    ui(|e| e.set_entidade_nome(nome.into()));
    recarregar_locais();
    abrir_aba("inicio".into());
}

/// Cadastros ativos que os formulários usam nos seletores.
fn recarregar_locais() {
    api::get(&ent("/contas"), |v| local(|l| l.contas = v));
    api::get(&ent("/contatos"), |v| local(|l| l.contatos = v));
    api::get(&ent("/centros-custo"), |v| local(|l| l.centros = v));
    api::get(&ent("/contas-bancarias"), |v| local(|l| l.bancos = v));
}

fn nome_conta(codigo: &str) -> String {
    local(|l| {
        lista(&l.contas).iter().find(|c| c["codigo"] == codigo).map(|c| s(&c["nome"])).unwrap_or_else(|| codigo.into())
    })
}

// ---------- listas e detalhe ----------

fn abrir_aba(aba: String) {
    local(|l| {
        l.pilha.clear();
        l.origem = None;
    });
    ui(|e| e.set_aba(aba.as_str().into()));
    match aba.as_str() {
        "inicio" => inicio::carregar(),
        "mais" => ir("mais"),
        "contabil" => ir("contabilidade"),
        _ => carregar_titulos(),
    }
}

fn carregar_titulos() {
    let (aba, todos) = ui(|e| (e.get_aba().to_string(), e.get_todos()));
    let situacao = if todos { "todos" } else { "abertos" };
    api::get(&ent(&format!("/titulos?tipo={aba}&situacao={situacao}")), |v| {
        let itens = lista(&v).iter().map(resumo).collect();
        ui(|e| e.set_titulos(modelo(itens)));
        ir("lista");
    });
}

fn resumo(t: &Value) -> Titulo {
    let mut detalhe = Vec::new();
    if let Some(c) = t["contato"].as_str() {
        detalhe.push(c.to_string());
    }
    detalhe.push(format!("vence {}", formato::data_para_tela(&s(&t["vencimento"]))));
    if n(&t["total_parcelas"]) > 1 {
        detalhe.push(format!("parcela {}/{}", n(&t["parcela"]), n(&t["total_parcelas"])));
    }
    let saldo = n(&t["saldo"]);
    Titulo {
        id: n(&t["id"]) as i32,
        descricao: s(&t["descricao"]).into(),
        detalhe: detalhe.join(" · ").into(),
        // pago ou cancelado: mostra o valor original em vez de R$ 0,00
        saldo: formato::reais(if saldo > 0 { saldo } else { n(&t["valor"]) }).into(),
        situacao: s(&t["situacao"]).into(),
        situacao_texto: formato::situacao(t["situacao"].as_str().unwrap_or_default()).into(),
    }
}

fn titulo_aberto() -> i64 {
    local(|l| n(&l.titulo["id"]))
}

fn abrir_titulo(id: i64) {
    api::get(&ent(&format!("/titulos/{id}")), |t| {
        let linha = |rotulo: &str, valor: String| Linha { rotulo: rotulo.into(), valor: valor.into() };
        let mut dados = vec![
            linha("Valor", formato::reais(n(&t["valor"]))),
            linha("Falta pagar", formato::reais(n(&t["saldo"]))),
            linha("Vencimento", formato::data_para_tela(&s(&t["vencimento"]))),
            linha("Data da compra/venda", formato::data_para_tela(&s(&t["competencia"]))),
            linha("Categoria", nome_conta(&s(&t["conta_resultado"]))),
            linha("Centro de custo", s(&t["centro_custo"])),
        ];
        if let Some(c) = t["contato"].as_str() {
            dados.insert(4, linha("Contato", c.into()));
        }
        if n(&t["total_parcelas"]) > 1 {
            dados.push(linha("Parcela", format!("{} de {}", n(&t["parcela"]), n(&t["total_parcelas"]))));
        }
        let baixas: Vec<BaixaFeita> = lista(&t["baixas"])
            .iter()
            .map(|b| {
                let mut texto = format!(
                    "{} · {} · {}",
                    formato::data_para_tela(&s(&b["data"])),
                    nome_conta(&s(&b["conta_pagamento"])),
                    formato::reais(n(&b["principal"]))
                );
                if n(&b["encargos"]) > 0 {
                    texto += &format!(" + juros e multa {}", formato::reais(n(&b["encargos"])));
                }
                if n(&b["desconto"]) > 0 {
                    texto += &format!(" − desconto {}", formato::reais(n(&b["desconto"])));
                }
                if b["estornada"] == true {
                    texto += " (desfeito)";
                }
                BaixaFeita {
                    id: n(&b["id"]) as i32,
                    texto: texto.into(),
                    estornada: b["estornada"] == true,
                    lancamento: n(&b["lancamento_id"]) as i32,
                }
            })
            .collect();
        let gerados = lista(&t["lancamentos"])
            .iter()
            .map(|g| Gerado {
                id: n(&g["id"]) as i32,
                texto: format!("{} · {}", formato::data_para_tela(&s(&g["data"])), s(&g["historico"])).into(),
            })
            .collect();
        let cancelado = t["situacao"] == "cancelado";
        let tipo = s(&t["tipo"]);
        let pode_cancelar = !cancelado && baixas.iter().all(|b| b.estornada);
        let pode_baixar = !cancelado && n(&t["saldo"]) > 0;
        ui(|e| {
            e.set_titulo(resumo(&t));
            e.set_titulo_dados(modelo(dados));
            e.set_titulo_baixas(modelo(baixas));
            e.set_titulo_gerados(modelo(gerados));
            e.set_pode_baixar(pode_baixar);
            e.set_pode_cancelar(pode_cancelar);
            e.set_pode_editar(!cancelado);
            e.set_titulo_tipo(tipo.into());
        });
        local(|l| l.titulo = t);
        ir("detalhe");
    });
}

fn cancelar_titulo() {
    let id = titulo_aberto();
    api::post(&ent(&format!("/titulos/{id}/cancelamento")), json!({ "data": hoje_api() }), move |_| abrir_titulo(id));
}

fn estornar_baixa(baixa: i64) {
    let id = titulo_aberto();
    api::post(&ent(&format!("/baixas/{baixa}/estorno")), json!({ "data": hoje_api() }), move |_| abrir_titulo(id));
}

/// Reabre a tela anterior buscando os dados de novo (podem ter mudado); sem anterior, a da aba.
fn voltar() {
    let (anterior, aba) = (local(|l| l.pilha.pop()), ui(|e| e.get_aba().to_string()));
    match anterior.as_deref() {
        Some("detalhe") => abrir_titulo(titulo_aberto()),
        Some("lista") => carregar_titulos(),
        Some("balancete") => contabilidade::carregar_balancete(),
        Some("razao") => contabilidade::carregar_razao(),
        Some("vencidos") => contabilidade::carregar_vencidos(),
        Some("cadastros") => cadastros::carregar(),
        Some("dre") => contabilidade::carregar_dre(),
        Some("fluxo") => contabilidade::carregar_fluxo(),
        Some("inicio") => inicio::carregar(),
        Some("conciliacao") => conciliacao::carregar(),
        Some(t @ ("contabilidade" | "mais" | "glossario" | "importar" | "linha-extrato")) => ir(t),
        _ => abrir_aba(aba),
    }
}

// ---------- razonete ----------

fn ver_lancamento(id: i64) {
    api::get(&ent(&format!("/lancamentos/{id}")), |v| {
        let mut contas: Vec<(String, Vec<SharedString>, Vec<SharedString>)> = Vec::new();
        let mut total = 0;
        for p in lista(&v["partidas"]) {
            let nome = s(&p["nome_conta"]);
            let valor = SharedString::from(formato::reais(n(&p["valor"])));
            let i = contas.iter().position(|c| c.0 == nome).unwrap_or_else(|| {
                contas.push((nome, Vec::new(), Vec::new()));
                contas.len() - 1
            });
            if p["lado"] == "debito" {
                total += n(&p["valor"]);
                contas[i].1.push(valor);
            } else {
                contas[i].2.push(valor);
            }
        }
        let razonetes = contas
            .into_iter()
            .map(|(conta, d, c)| Razonete { conta: conta.into(), debitos: modelo(d), creditos: modelo(c) })
            .collect();
        let total = formato::reais(total);
        ui(|e| {
            e.set_lancamento_titulo(
                format!("{} — {}", s(&v["historico"]), formato::data_para_tela(&s(&v["data"]))).into(),
            );
            e.set_lancamento_total(format!("Débitos {total} = Créditos {total}").into());
            e.set_razonetes(modelo(razonetes));
        });
        ir("razonete");
    });
}

// ---------- nova conta ----------

fn preencher_contatos(escolher: Option<i64>) {
    let (nomes, i) = local(|l| {
        l.contatos_ids = std::iter::once(None).chain(lista(&l.contatos).iter().map(|c| c["id"].as_i64())).collect();
        let nomes: Vec<String> =
            std::iter::once("(nenhum)".to_string()).chain(lista(&l.contatos).iter().map(|c| s(&c["nome"]))).collect();
        let i = l.contatos_ids.iter().position(|id| *id == escolher).unwrap_or(0);
        (nomes, i)
    });
    ui(|e| {
        e.set_contatos(textos(nomes));
        e.set_contato_i(i as i32);
    });
}

fn nova_conta() {
    let grupo = if ui(|e| e.get_aba()) == "pagar" { "5." } else { "4." };
    let (categorias, centros, geral) = local(|l| {
        let contas: Vec<&Value> = lista(&l.contas)
            .iter()
            .filter(|c| c["analitica"] == true && c["ativo"] == true && s(&c["codigo"]).starts_with(grupo))
            .collect();
        l.categorias = contas.iter().map(|c| s(&c["codigo"])).collect();
        l.centros_ids = lista(&l.centros).iter().map(|c| n(&c["id"])).collect();
        let centros: Vec<String> = lista(&l.centros).iter().map(|c| s(&c["nome"])).collect();
        let geral = centros.iter().position(|c| c == "Geral").unwrap_or(0);
        (contas.iter().map(|c| s(&c["nome"])).collect::<Vec<_>>(), centros, geral)
    });
    preencher_contatos(None);
    ui(|e| {
        e.set_hoje(formato::hoje().into());
        e.set_categorias(textos(categorias));
        e.set_categoria_i(0);
        e.set_centros(textos(centros));
        e.set_centro_i(geral as i32);
    });
    ir("novo");
}

fn novo_contato(nome: String) {
    api::post(&ent("/contatos"), json!({ "nome": nome }), |criado| {
        api::get(&ent("/contatos"), move |v| {
            local(|l| l.contatos = v);
            preencher_contatos(criado["id"].as_i64());
        });
    });
}

fn salvar_conta(f: NovaConta) {
    let Some(valor) = Centavos::de_texto(&f.valor) else {
        return mostrar_erro("Valor inválido. Escreva, por exemplo, 150,00.");
    };
    let (Some(competencia), Some(vencimento)) =
        (formato::data_para_api(&f.competencia), formato::data_para_api(&f.vencimento))
    else {
        return mostrar_erro(DATA_INVALIDA);
    };
    let quantidade: Option<u32> = match f.forma {
        0 => None,
        _ => match f.quantidade.trim().parse() {
            Ok(q) => Some(q),
            Err(_) => return mostrar_erro("Quantidade inválida: use um número, como 3."),
        },
    };
    let (aba, contato_i, categoria_i, centro_i) =
        ui(|e| (e.get_aba().to_string(), e.get_contato_i(), e.get_categoria_i(), e.get_centro_i()));
    let escolhas = local(|l| {
        Some((
            l.contatos_ids.get(contato_i as usize).copied().flatten(),
            l.categorias.get(categoria_i as usize)?.clone(),
            *l.centros_ids.get(centro_i as usize)?,
        ))
    });
    let Some((contato, categoria, centro)) = escolhas else {
        return mostrar_erro("Escolha a categoria e o centro de custo.");
    };
    let mut corpo = json!({
        "tipo": aba, "descricao": f.descricao.as_str(), "contato_id": contato, "conta_resultado": categoria,
        "centro_custo_id": centro, "competencia": competencia, "vencimento": vencimento, "valor": valor.0,
    });
    match f.forma {
        1 => corpo["parcelas"] = json!(quantidade),
        2 => corpo["recorrente_meses"] = json!(quantidade),
        _ => {}
    }
    api::post(&ent("/titulos"), corpo, |v| ver_lancamento(n(&v["lancamentos"][0])));
}

// ---------- baixa ----------

fn preencher_pagamento(escolher: Option<String>) {
    let (nomes, i) = local(|l| {
        l.pagamento =
            std::iter::once("1.1.1".to_string()).chain(lista(&l.bancos).iter().map(|b| s(&b["conta_codigo"]))).collect();
        let nomes: Vec<String> =
            std::iter::once("Dinheiro".to_string()).chain(lista(&l.bancos).iter().map(|b| s(&b["nome"]))).collect();
        let i = l.pagamento.iter().position(|c| Some(c) == escolher.as_ref()).unwrap_or(0);
        (nomes, i)
    });
    ui(|e| {
        e.set_contas_pagamento(textos(nomes));
        e.set_conta_pagamento_i(i as i32);
    });
}

fn abrir_baixa() {
    let saldo = local(|l| n(&l.titulo["saldo"]));
    let hoje = formato::hoje();
    preencher_pagamento(None);
    ui(|e| {
        e.set_baixa_saldo(formato::reais(saldo).into());
        e.set_baixa_data(hoje.as_str().into());
        e.set_baixa_valor(formato::campo(saldo).into());
        e.set_baixa_encargos("".into());
        e.set_baixa_desconto("".into());
        e.set_baixa_atraso("".into());
    });
    ir("baixa");
    data_baixa_mudou(hoje);
}

/// Com data válida, busca a sugestão de juros e multa do dia (o usuário pode mudar o valor).
fn data_baixa_mudou(texto: String) {
    let Some(data) = formato::data_para_api(&texto) else { return };
    let id = titulo_aberto();
    api::get(&ent(&format!("/titulos/{id}/encargos?data={data}")), |v| {
        let (total, dias) = (n(&v["total"]), n(&v["dias_atraso"]));
        ui(|e| {
            e.set_baixa_encargos(if total > 0 { formato::campo(total) } else { String::new() }.into());
            e.set_baixa_atraso(if dias > 0 { format!("{dias} dias de atraso") } else { String::new() }.into());
        });
    });
}

fn total_baixa(valor: &str, encargos: &str, desconto: &str) -> SharedString {
    match (formato::valor(valor), formato::valor(encargos), formato::valor(desconto)) {
        (Some(v), Some(e), Some(d)) => formato::reais(v + e - d).into(),
        _ => "—".into(),
    }
}

fn confirmar_baixa() {
    let (data, valor, encargos, desconto, i) = ui(|e| {
        (e.get_baixa_data(), e.get_baixa_valor(), e.get_baixa_encargos(), e.get_baixa_desconto(), e.get_conta_pagamento_i())
    });
    let Some(data) = data_ou_erro(&data) else { return };
    let (Some(principal), Some(encargos), Some(desconto)) =
        (formato::valor(&valor), formato::valor(&encargos), formato::valor(&desconto))
    else {
        return mostrar_erro("Valor inválido. Escreva, por exemplo, 150,00.");
    };
    let conta = local(|l| l.pagamento.get(i as usize).cloned()).unwrap_or_else(|| "1.1.1".into());
    let corpo = json!({ "data": data, "conta_pagamento": conta, "principal": principal,
                        "encargos": encargos, "desconto": desconto });
    let id = titulo_aberto();
    api::post(&ent(&format!("/titulos/{id}/baixas")), corpo, |v| ver_lancamento(n(&v["lancamento_id"])));
}

fn novo_banco(nome: String) {
    api::post(&ent("/contas-bancarias"), json!({ "nome": nome }), |criado| {
        api::get(&ent("/contas"), |v| local(|l| l.contas = v));
        api::get(&ent("/contas-bancarias"), move |v| {
            local(|l| l.bancos = v);
            preencher_pagamento(criado["conta_codigo"].as_str().map(String::from));
        });
    });
}

// ---------- início ----------

fn ligar(e: Estado) {
    e.on_voltar(voltar);
    e.on_abrir_aba(|a| abrir_aba(a.into()));
    e.on_entrar(|l, s| entrar(l.into(), s.into()));
    e.on_criar_usuario(|login, nome, senha| {
        if !usar_servidor() {
            return;
        }
        let (login, senha) = (login.to_string(), senha.to_string());
        let corpo = json!({ "login": login, "nome": nome.as_str(), "senha": senha });
        api::post("/usuarios", corpo, move |_| entrar(login, senha));
    });
    e.on_sair(sair);
    e.on_escolher_entidade(|ent| abrir_entidade(ent.id.into(), ent.nome.into()));
    e.on_criar_entidade(|nome, empresa| criar_entidade(nome.into(), empresa));
    e.on_criar_exemplo(|| api::post("/entidades/exemplo", json!({}), |v| abrir_entidade(n(&v["id"]), s(&v["nome"]))));
    e.on_trocar_entidade(carregar_entidades);
    e.on_recarregar(carregar_titulos);
    e.on_abrir_titulo(|id| {
        daqui();
        abrir_titulo(id.into());
    });
    e.on_cancelar_titulo(cancelar_titulo);
    e.on_estornar_baixa(|b| estornar_baixa(b.into()));
    e.on_ver_lancamento(|l| {
        daqui();
        ver_lancamento(l.into());
    });
    e.on_nova_conta(|| {
        daqui();
        nova_conta();
    });
    e.on_novo_contato(|nome| novo_contato(nome.into()));
    e.on_salvar_conta(salvar_conta);
    e.on_abrir_baixa(|| {
        daqui();
        abrir_baixa();
    });
    e.on_data_baixa_mudou(|t| data_baixa_mudou(t.into()));
    e.on_novo_banco(|nome| novo_banco(nome.into()));
    e.on_total_baixa(|v, j, d| total_baixa(&v, &j, &d));
    e.on_confirmar_baixa(confirmar_baixa);
    contabilidade::ligar(&e);
    cadastros::ligar(&e);
    inicio::ligar(&e);
    ajuda::ligar(&e);
    importar::ligar(&e);
    conciliacao::ligar(&e);
}

#[cfg_attr(target_family = "wasm", wasm_bindgen(start))]
pub fn run() {
    let tela = Principal::new().expect("falha ao criar a janela");
    JANELA.with(|j| *j.borrow_mut() = Some(tela.as_weak()));
    ligar(tela.global::<Estado>());
    #[cfg(not(any(target_family = "wasm", target_os = "android")))]
    servidor_local::iniciar_se_preciso(sessao::ler()["servidor"].as_str().unwrap_or(api::PADRAO));
    iniciar();
    tela.run().expect("falha no loop da interface");
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    if let Some(pasta) = app.internal_data_path() {
        sessao::definir_pasta(pasta);
    }
    slint::android::init(app).expect("falha ao iniciar Slint no Android");
    run();
}
