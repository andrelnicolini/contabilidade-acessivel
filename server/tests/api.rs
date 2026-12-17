//! Testes de integração: a API inteira sobre um SQLite em memória, sem abrir porta.

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use contabil::{Centavos, Lancamento, Partida};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use server::lancamentos::{carregar_plano, gravar_lancamento};
use sqlx::SqlitePool;
use time::macros::date;
use tower::ServiceExt;

async fn req(app: &Router, metodo: &str, uri: &str, token: Option<&str>, corpo: Option<Value>) -> (StatusCode, Value) {
    let mut b = Request::builder().method(metodo).uri(uri);
    if let Some(t) = token {
        b = b.header("authorization", format!("Bearer {t}"));
    }
    let body = match corpo {
        Some(v) => {
            b = b.header("content-type", "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let resp = app.clone().oneshot(b.body(body).unwrap()).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn entrar(app: &Router, login: &str) -> String {
    let (s, v) = req(app, "POST", "/sessao", None, Some(json!({ "login": login, "senha": "senha-forte" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    v["token"].as_str().unwrap().to_string()
}

/// Banco novo, primeiro usuário "ana" criado e logado.
async fn logado() -> (Router, SqlitePool, String) {
    let db = server::conectar("sqlite::memory:").await.unwrap();
    let app = server::app(db.clone());
    let (s, v) = req(&app, "POST", "/usuarios", None,
        Some(json!({ "login": "ana", "nome": "Ana", "senha": "senha-forte" }))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let token = entrar(&app, "ana").await;
    (app, db, token)
}

async fn criar_usuario(app: &Router, token: &str, login: &str) {
    let (s, v) = req(app, "POST", "/usuarios", Some(token),
        Some(json!({ "login": login, "nome": login, "senha": "senha-forte" }))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
}

async fn criar_entidade(app: &Router, token: &str) -> i64 {
    let (s, v) = req(app, "POST", "/entidades", Some(token),
        Some(json!({ "nome": "Minha empresa", "tipo": "empresa" }))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    v["id"].as_i64().unwrap()
}

async fn usuario_id(db: &SqlitePool, login: &str) -> i64 {
    sqlx::query_scalar("SELECT id FROM usuarios WHERE login = ?").bind(login).fetch_one(db).await.unwrap()
}

/// Despesa de R$ 100 no "Geral": D 5.1.1 / C `credito`.
async fn lancar_despesa(db: &SqlitePool, entidade: i64, credito: &str) -> Result<i64, server::erro::ErroApi> {
    let usuario = usuario_id(db, "ana").await;
    let mut conn = db.acquire().await.unwrap();
    let plano = carregar_plano(&mut conn, entidade).await?;
    let l = Lancamento::novo(&plano, date!(2026 - 12 - 13), "Despesa: luz", vec![
        Partida::debito("5.1.1", Centavos(10_000)).com_centro("Geral"),
        Partida::credito(credito, Centavos(10_000)),
    ])?;
    gravar_lancamento(&mut conn, entidade, usuario, &l).await
}

// ---------- autenticação ----------

#[tokio::test]
async fn health_continua_respondendo() {
    let db = server::conectar("sqlite::memory:").await.unwrap();
    let app = server::app(db);
    let resp = app.oneshot(Request::get("/health").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn segundo_usuario_exige_login() {
    let (app, _, token) = logado().await;
    let corpo = json!({ "login": "bia", "nome": "Bia", "senha": "senha-forte" });
    let (s, _) = req(&app, "POST", "/usuarios", None, Some(corpo.clone())).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = req(&app, "POST", "/usuarios", Some(&token), Some(corpo)).await;
    assert_eq!(s, StatusCode::CREATED);
}

#[tokio::test]
async fn login_repetido_ignora_maiusculas_e_da_409() {
    let (app, _, token) = logado().await;
    let (s, _) = req(&app, "POST", "/usuarios", Some(&token),
        Some(json!({ "login": "ANA", "nome": "Outra", "senha": "senha-forte" }))).await;
    assert_eq!(s, StatusCode::CONFLICT);
}

#[tokio::test]
async fn senha_curta_e_recusada() {
    let db = server::conectar("sqlite::memory:").await.unwrap();
    let app = server::app(db);
    let (s, v) = req(&app, "POST", "/usuarios", None,
        Some(json!({ "login": "ana", "nome": "Ana", "senha": "1234567" }))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(v["erro"].as_str().unwrap().contains("8 caracteres"));
}

#[tokio::test]
async fn senha_errada_e_login_inexistente_dao_401() {
    let (app, _, _) = logado().await;
    let (s, _) = req(&app, "POST", "/sessao", None, Some(json!({ "login": "ana", "senha": "errada-123" }))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = req(&app, "POST", "/sessao", None, Some(json!({ "login": "zeca", "senha": "senha-forte" }))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn rota_sem_token_ou_com_token_inventado_da_401() {
    let (app, _, _) = logado().await;
    assert_eq!(req(&app, "GET", "/entidades", None, None).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(req(&app, "GET", "/entidades", Some("inventado"), None).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn token_expirado_da_401() {
    let (app, db, token) = logado().await;
    sqlx::query("UPDATE sessoes SET expira_em = datetime('now', '-1 minute')").execute(&db).await.unwrap();
    assert_eq!(req(&app, "GET", "/entidades", Some(&token), None).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn logout_invalida_token() {
    let (app, _, token) = logado().await;
    assert_eq!(req(&app, "DELETE", "/sessao", Some(&token), None).await.0, StatusCode::NO_CONTENT);
    assert_eq!(req(&app, "GET", "/entidades", Some(&token), None).await.0, StatusCode::UNAUTHORIZED);
}

// ---------- entidades e acesso ----------

#[tokio::test]
async fn criar_entidade_semeia_plano_e_centro_geral() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (_, contas) = req(&app, "GET", &format!("/entidades/{e}/contas"), Some(&token), None).await;
    let bancos = contas.as_array().unwrap().iter().find(|c| c["codigo"] == "1.1.2").unwrap();
    assert_eq!(bancos["natureza"], "ativo");
    assert_eq!(bancos["analitica"], true);
    let (_, centros) = req(&app, "GET", &format!("/entidades/{e}/centros-custo"), Some(&token), None).await;
    assert_eq!(centros[0]["nome"], "Geral");
    let (_, lista) = req(&app, "GET", "/entidades", Some(&token), None).await;
    assert_eq!(lista.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn nao_membro_recebe_404_em_todas_as_rotas() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    criar_usuario(&app, &token, "bia").await;
    let bia = entrar(&app, "bia").await;
    let (_, lista) = req(&app, "GET", "/entidades", Some(&bia), None).await;
    assert_eq!(lista, json!([]));
    for rota in ["contas", "centros-custo", "contatos", "contas-bancarias", "auditoria", "dre", "fluxo-caixa", "resumo"] {
        let (s, _) = req(&app, "GET", &format!("/entidades/{e}/{rota}"), Some(&bia), None).await;
        assert_eq!(s, StatusCode::NOT_FOUND, "{rota}");
    }
    let (s, _) = req(&app, "POST", &format!("/entidades/{e}/contatos"), Some(&bia), Some(json!({ "nome": "X" }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = req(&app, "PATCH", &format!("/entidades/{e}/contas/1.1.1"), Some(&bia), Some(json!({ "nome": "X" }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (b, _) = banco(&app, &token, e).await;
    let (s, _) = req(&app, "GET", &format!("/entidades/{e}/contas-bancarias/{b}/extrato"), Some(&bia), None).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = req(&app, "POST", &format!("/entidades/{e}/extrato/previa"), Some(&bia), Some(json!({ "conteudo": "a;b" }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let corpo = json!({ "backup": { "bills": [] }, "conta_pagamento": "1.1.1" });
    let (s, _) = req(&app, "POST", &format!("/entidades/{e}/importacao-antiga"), Some(&bia), Some(corpo)).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn membro_incluido_passa_a_ver() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    criar_usuario(&app, &token, "bia").await;
    let (s, _) = req(&app, "POST", &format!("/entidades/{e}/membros"), Some(&token), Some(json!({ "login": "bia" }))).await;
    assert_eq!(s, StatusCode::CREATED);
    let bia = entrar(&app, "bia").await;
    let (s, _) = req(&app, "GET", &format!("/entidades/{e}/contas"), Some(&bia), None).await;
    assert_eq!(s, StatusCode::OK);
}

// ---------- cadastros ----------

#[tokio::test]
async fn banco_cria_subconta_e_1_1_2_vira_sintetica() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let url = format!("/entidades/{e}/contas-bancarias");
    let (s, v) = req(&app, "POST", &url, Some(&token), Some(json!({ "nome": "Nubank" }))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!(v["conta_codigo"], "1.1.2.001");
    let (_, v) = req(&app, "POST", &url, Some(&token), Some(json!({ "nome": "Itaú", "agencia": "0001" }))).await;
    assert_eq!(v["conta_codigo"], "1.1.2.002");

    let (_, contas) = req(&app, "GET", &format!("/entidades/{e}/contas"), Some(&token), None).await;
    let achar = |c: &str| contas.as_array().unwrap().iter().find(|x| x["codigo"] == c).unwrap().clone();
    assert_eq!(achar("1.1.2")["analitica"], false);
    assert_eq!(achar("1.1.2.002")["nome"], "Itaú");
}

#[tokio::test]
async fn proximo_banco_segue_o_maior_numero() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (s, _) = req(&app, "POST", &format!("/entidades/{e}/contas"), Some(&token),
        Some(json!({ "codigo": "1.1.2.009", "nome": "Antigo" }))).await;
    assert_eq!(s, StatusCode::CREATED);
    let (_, v) = req(&app, "POST", &format!("/entidades/{e}/contas-bancarias"), Some(&token),
        Some(json!({ "nome": "Novo" }))).await;
    assert_eq!(v["conta_codigo"], "1.1.2.010");
}

#[tokio::test]
async fn renomear_e_inativar_banco_muda_a_subconta() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (_, v) = req(&app, "POST", &format!("/entidades/{e}/contas-bancarias"), Some(&token),
        Some(json!({ "nome": "Nubank" }))).await;
    let id = v["id"].as_i64().unwrap();
    let (s, _) = req(&app, "PATCH", &format!("/entidades/{e}/contas-bancarias/{id}"), Some(&token),
        Some(json!({ "nome": "Nubank PJ", "ativo": false }))).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    let (nome, ativo): (String, bool) =
        sqlx::query_as("SELECT nome, ativo FROM contas WHERE entidade_id = ? AND codigo = '1.1.2.001'")
            .bind(e).fetch_one(&db).await.unwrap();
    assert_eq!((nome.as_str(), ativo), ("Nubank PJ", false));
}

#[tokio::test]
async fn subconta_em_conta_com_lancamentos_e_recusada() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    lancar_despesa(&db, e, "1.1.2").await.unwrap();
    let (s, v) = req(&app, "POST", &format!("/entidades/{e}/contas-bancarias"), Some(&token),
        Some(json!({ "nome": "Nubank" }))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(v["erro"].as_str().unwrap().contains("já tem lançamentos"), "{v}");
}

#[tokio::test]
async fn subconta_em_conta_fixa_de_juros_e_recusada() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (s, v) = req(&app, "POST", &format!("/entidades/{e}/contas"), Some(&token),
        Some(json!({ "codigo": "5.2.1.01", "nome": "Juros do cartão" }))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(v["erro"].as_str().unwrap().contains("usada automaticamente"), "{v}");
}

#[tokio::test]
async fn conta_com_codigo_invalido_ou_sem_pai_e_recusada() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    for codigo in ["abc", "9.1", "5.9.9"] {
        let (s, _) = req(&app, "POST", &format!("/entidades/{e}/contas"), Some(&token),
            Some(json!({ "codigo": codigo, "nome": "X" }))).await;
        assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "{codigo}");
    }
}

#[tokio::test]
async fn contato_inativado_some_da_lista() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let url = format!("/entidades/{e}/contatos");
    let (_, v) = req(&app, "POST", &url, Some(&token), Some(json!({ "nome": "Copel", "chave_pix": "copel@pix" }))).await;
    let id = v["id"].as_i64().unwrap();
    let (s, _) = req(&app, "PATCH", &format!("{url}/{id}"), Some(&token), Some(json!({ "ativo": false }))).await;
    assert_eq!(s, StatusCode::NO_CONTENT);
    assert_eq!(req(&app, "GET", &url, Some(&token), None).await.1, json!([]));
    let (_, todos) = req(&app, "GET", &format!("{url}?inativos=true"), Some(&token), None).await;
    assert_eq!(todos[0]["chave_pix"], "copel@pix");
    assert_eq!(todos[0]["ativo"], false);
}

#[tokio::test]
async fn centro_custo_repetido_409_e_nome_vazio_422() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let url = format!("/entidades/{e}/centros-custo");
    assert_eq!(req(&app, "POST", &url, Some(&token), Some(json!({ "nome": "geral" }))).await.0, StatusCode::CONFLICT);
    assert_eq!(req(&app, "POST", &url, Some(&token), Some(json!({ "nome": "  " }))).await.0,
        StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn alterar_item_inexistente_da_404() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (s, _) = req(&app, "PATCH", &format!("/entidades/{e}/contatos/999"), Some(&token), Some(json!({ "ativo": false }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn toda_escrita_gera_auditoria() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    req(&app, "POST", &format!("/entidades/{e}/contatos"), Some(&token), Some(json!({ "nome": "Copel" }))).await;
    req(&app, "PATCH", &format!("/entidades/{e}/contas/1.1.1"), Some(&token), Some(json!({ "nome": "Cofre" }))).await;
    let (_, log) = req(&app, "GET", &format!("/entidades/{e}/auditoria"), Some(&token), None).await;
    let log = log.as_array().unwrap();
    let resumo: Vec<(&str, &str)> = log.iter().map(|l| (l["acao"].as_str().unwrap(), l["tabela"].as_str().unwrap())).collect();
    assert_eq!(resumo, [("alterar", "contas"), ("criar", "contatos"), ("criar", "entidades")]);
    assert_eq!(log[0]["usuario"], "ana");
    assert_eq!(log[0]["dados"]["nome"], "Cofre");
}

// ---------- lançamentos ----------

#[tokio::test]
async fn lancamento_gravado_fica_balanceado_e_auditado() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let id = lancar_despesa(&db, e, "2.1.1").await.unwrap();
    let desbalanceados: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM lancamentos_desbalanceados").fetch_one(&db).await.unwrap();
    assert_eq!(desbalanceados, 0);
    let partidas: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM partidas WHERE lancamento_id = ?").bind(id).fetch_one(&db).await.unwrap();
    assert_eq!(partidas, 2);
    let (_, log) = req(&app, "GET", &format!("/entidades/{e}/auditoria"), Some(&token), None).await;
    assert_eq!(log[0]["tabela"], "lancamentos");
}

#[tokio::test]
async fn lancamento_partida_e_auditoria_nao_podem_ser_alterados_nem_excluidos() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    lancar_despesa(&db, e, "2.1.1").await.unwrap();
    for sql in [
        "UPDATE lancamentos SET historico = 'x'",
        "DELETE FROM lancamentos",
        "UPDATE partidas SET valor = 1",
        "DELETE FROM partidas",
        "UPDATE auditoria SET acao = 'x'",
        "DELETE FROM auditoria",
    ] {
        assert!(sqlx::query(sql).execute(&db).await.is_err(), "{sql} deveria falhar");
    }
}

#[tokio::test]
async fn centro_custo_inativo_ou_conta_inativa_na_gravacao_e_recusado() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (_, centros) = req(&app, "GET", &format!("/entidades/{e}/centros-custo"), Some(&token), None).await;
    let geral = centros[0]["id"].as_i64().unwrap();
    req(&app, "PATCH", &format!("/entidades/{e}/centros-custo/{geral}"), Some(&token), Some(json!({ "ativo": false }))).await;
    assert!(lancar_despesa(&db, e, "2.1.1").await.is_err());

    req(&app, "PATCH", &format!("/entidades/{e}/centros-custo/{geral}"), Some(&token), Some(json!({ "ativo": true }))).await;
    req(&app, "PATCH", &format!("/entidades/{e}/contas/2.1.1"), Some(&token), Some(json!({ "ativo": false }))).await;
    assert!(lancar_despesa(&db, e, "2.1.1").await.is_err());
    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM lancamentos").fetch_one(&db).await.unwrap();
    assert_eq!(total, 0, "lançamento recusado não pode sobrar no banco");
}

// ---------- Fase 4A: títulos, baixas e relatórios ----------

async fn geral(app: &Router, token: &str, e: i64) -> i64 {
    let (_, centros) = req(app, "GET", &format!("/entidades/{e}/centros-custo"), Some(token), None).await;
    centros[0]["id"].as_i64().unwrap()
}

/// Conta de luz de R$ 1.000, competência 10/01/2026, vencimento 20/01/2026; `extra` sobrescreve campos.
async fn criar_titulo(app: &Router, token: &str, e: i64, extra: Value) -> (StatusCode, Value) {
    let mut corpo = json!({
        "tipo": "pagar", "descricao": "Luz", "conta_resultado": "5.1.1",
        "centro_custo_id": geral(app, token, e).await, "competencia": "2026-01-10",
        "vencimento": "2026-01-20", "valor": 100_000,
    });
    corpo.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    req(app, "POST", &format!("/entidades/{e}/titulos"), Some(token), Some(corpo)).await
}

async fn titulo_criado(app: &Router, token: &str, e: i64, extra: Value) -> i64 {
    let (s, v) = criar_titulo(app, token, e, extra).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    v["titulos"][0]["id"].as_i64().unwrap()
}

async fn baixar(app: &Router, token: &str, e: i64, t: i64, corpo: Value) -> (StatusCode, Value) {
    req(app, "POST", &format!("/entidades/{e}/titulos/{t}/baixas"), Some(token), Some(corpo)).await
}

async fn saldo_conta(app: &Router, token: &str, e: i64, conta: &str) -> i64 {
    let (s, v) = req(app, "GET", &format!("/entidades/{e}/razao?conta={conta}&ate=2026-12-31"), Some(token), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    v["saldo_final"].as_i64().unwrap()
}

async fn titulo(app: &Router, token: &str, e: i64, t: i64) -> Value {
    req(app, "GET", &format!("/entidades/{e}/titulos/{t}"), Some(token), None).await.1
}

async fn sem_desbalanceados(db: &SqlitePool) {
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM lancamentos_desbalanceados").fetch_one(db).await.unwrap();
    assert_eq!(n, 0, "há lançamento desbalanceado");
}

#[tokio::test]
async fn titulo_a_pagar_gera_despesa_e_passivo() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (_, v) = criar_titulo(&app, &token, e, json!({})).await;
    let l = v["lancamentos"][0].as_i64().unwrap();
    let (_, lanc) = req(&app, "GET", &format!("/entidades/{e}/lancamentos/{l}"), Some(&token), None).await;
    assert_eq!(lanc["historico"], "Despesa: Luz");
    assert_eq!(lanc["partidas"][0], json!({ "conta": "5.1.1", "nome_conta": lanc["partidas"][0]["nome_conta"],
        "lado": "debito", "valor": 100_000, "centro_custo": "Geral" }));
    assert_eq!((lanc["partidas"][1]["conta"].as_str(), lanc["partidas"][1]["lado"].as_str()), (Some("2.1.1"), Some("credito")));
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn titulo_a_receber_gera_ativo_e_receita() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    titulo_criado(&app, &token, e, json!({ "tipo": "receber", "conta_resultado": "4.1.1", "descricao": "Venda" })).await;
    assert_eq!(saldo_conta(&app, &token, e, "1.1.3").await, 100_000);
    assert_eq!(saldo_conta(&app, &token, e, "4.1.1").await, 100_000);
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn desconto_comercial_reduz_o_valor() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (_, v) = criar_titulo(&app, &token, e, json!({ "desconto_comercial": 10_000 })).await;
    assert_eq!(v["titulos"][0]["valor"], 90_000);
    assert_eq!(saldo_conta(&app, &token, e, "5.1.1").await, 90_000);
}

#[tokio::test]
async fn parcelado_gera_um_lancamento_e_n_titulos_com_sobra_na_primeira() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (s, v) = criar_titulo(&app, &token, e, json!({ "valor": 10_000, "parcelas": 3 })).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!(v["lancamentos"].as_array().unwrap().len(), 1);
    let t = v["titulos"].as_array().unwrap();
    let valores: Vec<i64> = t.iter().map(|x| x["valor"].as_i64().unwrap()).collect();
    let vencimentos: Vec<&str> = t.iter().map(|x| x["vencimento"].as_str().unwrap()).collect();
    assert_eq!(valores, [3_334, 3_333, 3_333]);
    assert_eq!(vencimentos, ["2026-01-20", "2026-02-20", "2026-03-20"]);
    let detalhe = titulo(&app, &token, e, t[2]["id"].as_i64().unwrap()).await;
    assert_eq!((detalhe["parcela"].as_i64(), detalhe["total_parcelas"].as_i64()), (Some(3), Some(3)));
    assert_eq!(saldo_conta(&app, &token, e, "2.1.1").await, 10_000);
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn recorrente_gera_um_lancamento_por_mes_com_vencimento_ajustado() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (s, v) = criar_titulo(&app, &token, e,
        json!({ "competencia": "2026-01-31", "vencimento": "2026-01-31", "recorrente_meses": 3 })).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let lancamentos = v["lancamentos"].as_array().unwrap();
    assert_eq!(lancamentos.len(), 3);
    let vencimentos: Vec<&str> = v["titulos"].as_array().unwrap().iter().map(|x| x["vencimento"].as_str().unwrap()).collect();
    assert_eq!(vencimentos, ["2026-01-31", "2026-02-28", "2026-03-31"]);
    let (_, l2) = req(&app, "GET", &format!("/entidades/{e}/lancamentos/{}", lancamentos[1]), Some(&token), None).await;
    assert_eq!((l2["data"].as_str(), l2["historico"].as_str()), (Some("2026-02-28"), Some("Despesa: Luz (2/3)")));
    assert_eq!(saldo_conta(&app, &token, e, "5.1.1").await, 300_000);
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn regras_de_criacao_invalidas_sao_recusadas() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    for extra in [
        json!({ "parcelas": 2, "recorrente_meses": 2 }),
        json!({ "parcelas": 0 }),
        json!({ "recorrente_meses": 61 }),
        json!({ "conta_resultado": "4.1.1" }),
        json!({ "tipo": "receber", "conta_resultado": "4.1.1", "conta_titulo": "2.1.1" }),
        json!({ "conta_titulo": "1.1.1" }),
        json!({ "centro_custo_id": 999 }),
        json!({ "contato_id": 999 }),
        json!({ "valor": 0 }),
        json!({ "descricao": " " }),
    ] {
        let (s, v) = criar_titulo(&app, &token, e, extra.clone()).await;
        assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "{extra} -> {v}");
    }
    let (s, v) = criar_titulo(&app, &token, e, json!({ "vencimento": "2026-02-30" })).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(v["erro"].as_str().unwrap().contains("AAAA-MM-DD"), "{v}");
    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM titulos").fetch_one(&db).await.unwrap();
    assert_eq!(total, 0, "nada pode ser gravado quando a criação é recusada");
}

#[tokio::test]
async fn titulo_e_lancamento_de_outra_entidade_dao_404() {
    let (app, _, token) = logado().await;
    let e1 = criar_entidade(&app, &token).await;
    let e2 = criar_entidade(&app, &token).await;
    let (_, v) = criar_titulo(&app, &token, e1, json!({})).await;
    let (t, l) = (v["titulos"][0]["id"].as_i64().unwrap(), v["lancamentos"][0].as_i64().unwrap());
    assert_eq!(req(&app, "GET", &format!("/entidades/{e2}/titulos/{t}"), Some(&token), None).await.0, StatusCode::NOT_FOUND);
    assert_eq!(req(&app, "GET", &format!("/entidades/{e2}/lancamentos/{l}"), Some(&token), None).await.0, StatusCode::NOT_FOUND);
    let (s, _) = baixar(&app, &token, e2, t, json!({ "data": "2026-01-20", "conta_pagamento": "1.1.1" })).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn ajustar_valor_gera_lancamento_complementar() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let t = titulo_criado(&app, &token, e, json!({})).await;
    let url = format!("/entidades/{e}/titulos/{t}");
    assert_eq!(req(&app, "PATCH", &url, Some(&token), Some(json!({ "valor": 120_000 }))).await.0, StatusCode::NO_CONTENT);
    assert_eq!(saldo_conta(&app, &token, e, "2.1.1").await, 120_000);
    req(&app, "PATCH", &url, Some(&token), Some(json!({ "valor": 90_000, "vencimento": "2026-01-25" }))).await;
    assert_eq!(saldo_conta(&app, &token, e, "5.1.1").await, 90_000);
    let d = titulo(&app, &token, e, t).await;
    assert_eq!((d["valor"].as_i64(), d["vencimento"].as_str()), (Some(90_000), Some("2026-01-25")));
    let motivos: Vec<&str> = d["lancamentos"].as_array().unwrap().iter().map(|l| l["motivo"].as_str().unwrap()).collect();
    assert_eq!(motivos, ["reconhecimento", "ajuste", "ajuste"]);
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn cancelar_estorna_e_tira_da_lista_de_abertos() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let t = titulo_criado(&app, &token, e, json!({})).await;
    let url = format!("/entidades/{e}/titulos/{t}/cancelamento");
    assert_eq!(req(&app, "POST", &url, Some(&token), Some(json!({ "data": "2026-01-15" }))).await.0, StatusCode::NO_CONTENT);
    assert_eq!(saldo_conta(&app, &token, e, "5.1.1").await, 0);
    assert_eq!(saldo_conta(&app, &token, e, "2.1.1").await, 0);
    assert_eq!(req(&app, "GET", &format!("/entidades/{e}/titulos"), Some(&token), None).await.1, json!([]));
    let (_, todos) = req(&app, "GET", &format!("/entidades/{e}/titulos?situacao=todos"), Some(&token), None).await;
    assert_eq!(todos[0]["situacao"], "cancelado");
    assert_eq!(req(&app, "POST", &url, Some(&token), Some(json!({ "data": "2026-01-15" }))).await.0,
        StatusCode::UNPROCESSABLE_ENTITY);
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn baixa_total_quita_o_titulo() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let t = titulo_criado(&app, &token, e, json!({})).await;
    let (s, v) = baixar(&app, &token, e, t, json!({ "data": "2026-01-20", "conta_pagamento": "1.1.1" })).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!((v["saldo_restante"].as_i64(), v["encargos"].as_i64()), (Some(0), Some(0)));
    assert_eq!(titulo(&app, &token, e, t).await["situacao"], "pago");
    assert_eq!(saldo_conta(&app, &token, e, "2.1.1").await, 0);
    assert_eq!(saldo_conta(&app, &token, e, "1.1.1").await, -100_000);
    let (s, _) = baixar(&app, &token, e, t, json!({ "data": "2026-01-21", "conta_pagamento": "1.1.1" })).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "título pago não aceita nova baixa");
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn baixa_parcial_deixa_saldo_e_situacao_parcial() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let t = titulo_criado(&app, &token, e, json!({})).await;
    let (_, v) = baixar(&app, &token, e, t, json!({ "data": "2026-01-20", "conta_pagamento": "1.1.1", "principal": 40_000 })).await;
    assert_eq!(v["saldo_restante"], 60_000);
    let d = titulo(&app, &token, e, t).await;
    assert_eq!((d["situacao"].as_str(), d["saldo"].as_i64()), (Some("parcial"), Some(60_000)));
    let (_, v) = baixar(&app, &token, e, t, json!({ "data": "2026-01-20", "conta_pagamento": "1.1.1" })).await;
    assert_eq!(v["principal"], 60_000);
    assert_eq!(titulo(&app, &token, e, t).await["situacao"], "pago");
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn baixa_invalida_e_recusada() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let t = titulo_criado(&app, &token, e, json!({})).await;
    for corpo in [
        json!({ "data": "2026-01-20", "conta_pagamento": "1.1.1", "principal": 100_001 }),
        json!({ "data": "2026-01-20", "conta_pagamento": "1.1.1", "principal": 0 }),
        json!({ "data": "2026-01-20", "conta_pagamento": "2.1.1" }),
        json!({ "data": "2026-01-05", "conta_pagamento": "1.1.1" }),
        json!({ "data": "2026-01-20", "conta_pagamento": "1.1.1", "desconto": 100_001 }),
        json!({ "data": "2026-01-20", "conta_pagamento": "1.1.1", "encargos": -1 }),
    ] {
        let (s, v) = baixar(&app, &token, e, t, corpo.clone()).await;
        assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "{corpo} -> {v}");
    }
    let baixas: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM baixas").fetch_one(&db).await.unwrap();
    assert_eq!(baixas, 0);
}

#[tokio::test]
async fn baixa_com_atraso_sugere_multa_e_juros() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let t = titulo_criado(&app, &token, e, json!({})).await;
    let (_, sug) = req(&app, "GET", &format!("/entidades/{e}/titulos/{t}/encargos?data=2026-02-19"), Some(&token), None).await;
    assert_eq!(sug, json!({ "saldo": 100_000, "multa": 2_000, "juros": 1_000, "total": 3_000, "dias_atraso": 30 }));
    let (_, v) = baixar(&app, &token, e, t, json!({ "data": "2026-02-19", "conta_pagamento": "1.1.1" })).await;
    assert_eq!(v["encargos"], 3_000);
    assert_eq!(saldo_conta(&app, &token, e, "5.2.1").await, 3_000);
    assert_eq!(saldo_conta(&app, &token, e, "1.1.1").await, -103_000);
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn encargos_editados_e_desconto_financeiro_vao_para_as_contas_certas() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let atrasado = titulo_criado(&app, &token, e, json!({})).await;
    baixar(&app, &token, e, atrasado, json!({ "data": "2026-02-19", "conta_pagamento": "1.1.1", "encargos": 500 })).await;
    assert_eq!(saldo_conta(&app, &token, e, "5.2.1").await, 500);
    let antecipado = titulo_criado(&app, &token, e, json!({})).await;
    baixar(&app, &token, e, antecipado, json!({ "data": "2026-01-15", "conta_pagamento": "1.1.1", "desconto": 5_000 })).await;
    assert_eq!(saldo_conta(&app, &token, e, "4.2.1").await, 5_000);
    assert_eq!(saldo_conta(&app, &token, e, "1.1.1").await, -(100_500 + 95_000));
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn recebimento_com_juros_vai_para_4_2_2_e_entra_no_banco() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (_, banco) = req(&app, "POST", &format!("/entidades/{e}/contas-bancarias"), Some(&token),
        Some(json!({ "nome": "Nubank" }))).await;
    let t = titulo_criado(&app, &token, e, json!({ "tipo": "receber", "conta_resultado": "4.1.1" })).await;
    let (s, v) = baixar(&app, &token, e, t,
        json!({ "data": "2026-02-19", "conta_pagamento": banco["conta_codigo"], "encargos": 1_500 })).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!(saldo_conta(&app, &token, e, "4.2.2").await, 1_500);
    assert_eq!(saldo_conta(&app, &token, e, "1.1.2.001").await, 101_500);
    assert_eq!(saldo_conta(&app, &token, e, "1.1.3").await, 0);
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn estornar_baixa_devolve_o_saldo() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let t = titulo_criado(&app, &token, e, json!({})).await;
    let (_, b) = baixar(&app, &token, e, t, json!({ "data": "2026-02-19", "conta_pagamento": "1.1.1" })).await;
    let url = format!("/entidades/{e}/baixas/{}/estorno", b["id"]);
    let (s, v) = req(&app, "POST", &url, Some(&token), Some(json!({ "data": "2026-02-20" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["saldo"], 100_000);
    assert_eq!(saldo_conta(&app, &token, e, "2.1.1").await, 100_000);
    assert_eq!(saldo_conta(&app, &token, e, "5.2.1").await, 0);
    assert_eq!(saldo_conta(&app, &token, e, "1.1.1").await, 0);
    let d = titulo(&app, &token, e, t).await;
    assert_eq!(d["baixas"][0]["estornada"], true);
    assert_eq!(d["lancamentos"].as_array().unwrap().last().unwrap()["motivo"], "estorno");
    assert_eq!(req(&app, "POST", &url, Some(&token), Some(json!({ "data": "2026-02-20" }))).await.0,
        StatusCode::UNPROCESSABLE_ENTITY);
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn cancelar_ou_mudar_valor_com_baixa_ativa_e_recusado() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let t = titulo_criado(&app, &token, e, json!({})).await;
    baixar(&app, &token, e, t, json!({ "data": "2026-01-20", "conta_pagamento": "1.1.1", "principal": 1_000 })).await;
    let (s, _) = req(&app, "POST", &format!("/entidades/{e}/titulos/{t}/cancelamento"), Some(&token),
        Some(json!({ "data": "2026-01-21" }))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, _) = req(&app, "PATCH", &format!("/entidades/{e}/titulos/{t}"), Some(&token), Some(json!({ "valor": 1 }))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn razao_mostra_saldo_acumulado_e_saldo_anterior() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    titulo_criado(&app, &token, e, json!({})).await;
    titulo_criado(&app, &token, e, json!({ "competencia": "2026-02-10", "valor": 50_000 })).await;
    let (_, r) = req(&app, "GET", &format!("/entidades/{e}/razao?conta=2.1.1&ate=2026-12-31"), Some(&token), None).await;
    let saldos: Vec<i64> = r["movimentos"].as_array().unwrap().iter().map(|m| m["saldo"].as_i64().unwrap()).collect();
    assert_eq!(saldos, [100_000, 150_000]);
    assert_eq!(r["natureza"], "passivo");
    let (_, r) = req(&app, "GET", &format!("/entidades/{e}/razao?conta=2.1.1&de=2026-02-01&ate=2026-12-31"), Some(&token), None).await;
    assert_eq!((r["saldo_anterior"].as_i64(), r["movimentos"].as_array().unwrap().len()), (Some(100_000), 1));
    assert_eq!(r["saldo_final"], 150_000);
    let (_, r) = req(&app, "GET", &format!("/entidades/{e}/razao?conta=2.1&ate=2026-12-31"), Some(&token), None).await;
    assert_eq!(r["saldo_final"], 150_000, "conta sintética soma as filhas");
}

#[tokio::test]
async fn balancete_fecha_e_respeita_a_data() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let t = titulo_criado(&app, &token, e, json!({})).await;
    baixar(&app, &token, e, t, json!({ "data": "2026-02-19", "conta_pagamento": "1.1.1" })).await;
    titulo_criado(&app, &token, e, json!({ "tipo": "receber", "conta_resultado": "4.1.1", "competencia": "2026-03-01" })).await;
    let (_, b) = req(&app, "GET", &format!("/entidades/{e}/balancete?ate=2026-12-31"), Some(&token), None).await;
    assert_eq!(b["total_debitos"], b["total_creditos"]);
    let conta = |b: &Value, c: &str| b["contas"].as_array().unwrap().iter().find(|x| x["codigo"] == c).cloned();
    assert_eq!(conta(&b, "5").unwrap()["saldo"], 103_000, "despesa 1.000 + juros e multa 30");
    assert_eq!(conta(&b, "5").unwrap()["analitica"], false);
    assert_eq!(conta(&b, "4.1.1").unwrap()["saldo"], 100_000);
    let (_, b) = req(&app, "GET", &format!("/entidades/{e}/balancete?ate=2026-01-31"), Some(&token), None).await;
    assert!(conta(&b, "4.1.1").is_none(), "receita de março não entra até janeiro");
    assert_eq!(conta(&b, "2.1.1").unwrap()["saldo"], 100_000);
}

#[tokio::test]
async fn aging_separa_por_faixa_de_atraso() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    titulo_criado(&app, &token, e, json!({ "vencimento": "2026-01-20" })).await;
    titulo_criado(&app, &token, e, json!({ "vencimento": "2026-03-10", "valor": 20_000 })).await;
    titulo_criado(&app, &token, e, json!({ "competencia": "2025-10-01", "vencimento": "2025-11-01", "valor": 5_000 })).await;
    titulo_criado(&app, &token, e, json!({ "tipo": "receber", "conta_resultado": "4.1.1" })).await;
    let (s, a) = req(&app, "GET", &format!("/entidades/{e}/aging?tipo=pagar&data=2026-03-01"), Some(&token), None).await;
    assert_eq!(s, StatusCode::OK, "{a}");
    let totais: Vec<i64> = a["faixas"].as_array().unwrap().iter().map(|f| f["total"].as_i64().unwrap()).collect();
    assert_eq!(totais, [20_000, 0, 100_000, 0, 5_000]);
    assert_eq!(a["total"], 125_000);
    assert_eq!(a["faixas"][2]["itens"][0]["dias"], 40);
}

// ---------- Fase 5: DRE, fluxo de caixa e resumo ----------

#[tokio::test]
async fn dre_do_mes_usa_competencia() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let t = titulo_criado(&app, &token, e, json!({ "competencia": "2026-02-05", "vencimento": "2026-01-20" })).await;
    baixar(&app, &token, e, t, json!({ "data": "2026-02-19", "conta_pagamento": "1.1.1" })).await;
    titulo_criado(&app, &token, e, json!({ "tipo": "receber", "conta_resultado": "4.1.1", "competencia": "2026-03-01" })).await;
    let (s, d) = req(&app, "GET", &format!("/entidades/{e}/dre?mes=2026-02"), Some(&token), None).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!((d["receitas"].as_i64(), d["despesas"].as_i64()), (Some(0), Some(103_000)), "despesa 1.000 + juros 30");
    assert_eq!(d["resultado"], -103_000);
    assert_eq!((d["de"].as_str(), d["ate"].as_str()), (Some("2026-02-01"), Some("2026-02-28")));
    assert!(d["contas"].as_array().unwrap().iter().all(|c| c["codigo"].as_str().unwrap() >= "4"), "só receitas e despesas");
    let (_, d) = req(&app, "GET", &format!("/entidades/{e}/dre?mes=2026-03"), Some(&token), None).await;
    assert_eq!((d["receitas"].as_i64(), d["resultado"].as_i64()), (Some(100_000), Some(100_000)));
    let (s, _) = req(&app, "GET", &format!("/entidades/{e}/dre?mes=2026-13"), Some(&token), None).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn fluxo_de_caixa_soma_baixas_por_categoria() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let pagar = titulo_criado(&app, &token, e, json!({})).await;
    let receber = titulo_criado(&app, &token, e, json!({ "tipo": "receber", "conta_resultado": "4.1.1" })).await;
    baixar(&app, &token, e, pagar, json!({ "data": "2026-02-19", "conta_pagamento": "1.1.1" })).await;
    baixar(&app, &token, e, receber, json!({ "data": "2026-02-10", "conta_pagamento": "1.1.1", "encargos": 0 })).await;
    let (s, f) = req(&app, "GET", &format!("/entidades/{e}/fluxo-caixa?mes=2026-02"), Some(&token), None).await;
    assert_eq!(s, StatusCode::OK, "{f}");
    assert_eq!(f["saldo_inicial"], 0);
    assert_eq!(f["entradas"], json!([{ "categoria": "Vendas e serviços", "valor": 100_000 }]));
    assert_eq!(f["saidas"], json!([{ "categoria": "Aluguel", "valor": 103_000 }]));
    assert_eq!(f["saldo_final"], -3_000);
    let (_, m) = req(&app, "GET", &format!("/entidades/{e}/fluxo-caixa?mes=2026-03"), Some(&token), None).await;
    assert_eq!((m["saldo_inicial"].as_i64(), m["saldo_final"].as_i64()), (Some(-3_000), Some(-3_000)), "mês sem movimento");
}

#[tokio::test]
async fn resumo_da_tela_inicial() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    titulo_criado(&app, &token, e, json!({ "competencia": "2026-03-01", "vencimento": "2026-03-08", "valor": 5_000 })).await;
    titulo_criado(&app, &token, e, json!({ "competencia": "2026-03-01", "vencimento": "2026-03-15", "valor": 20_000 })).await;
    titulo_criado(&app, &token, e, json!({ "competencia": "2026-03-01", "vencimento": "2026-03-30", "valor": 40_000 })).await;
    let (s, r) = req(&app, "GET", &format!("/entidades/{e}/resumo?data=2026-03-10"), Some(&token), None).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(r["pagar"], json!({ "total": 25_000, "quantidade": 2, "vencidos_total": 5_000, "vencidos_quantidade": 1 }));
    assert_eq!(r["receber"]["total"], 0);
    assert_eq!(r["resultado_mes"], -65_000);
    assert_eq!(r["saldo_disponivel"], 0);
}

// ---------- Fase 6: extrato, conciliação, saldo de abertura e migração ----------

/// Conta bancária "Nubank": (id, subconta 1.1.2.NNN).
async fn banco(app: &Router, token: &str, e: i64) -> (i64, String) {
    let (s, v) = req(app, "POST", &format!("/entidades/{e}/contas-bancarias"), Some(token), Some(json!({ "nome": "Nubank" }))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    (v["id"].as_i64().unwrap(), v["conta_codigo"].as_str().unwrap().to_string())
}

const OFX_EXEMPLO: &str = "OFXHEADER:100\n<OFX><BANKTRANLIST>\n\
    <STMTTRN><DTPOSTED>20261205<TRNAMT>-150.00<FITID>A1<MEMO>PIX LUZ\n\
    <STMTTRN><DTPOSTED>20261206<TRNAMT>-29,90<FITID>A2<MEMO>TARIFA\n\
    <STMTTRN><DTPOSTED>20261210<TRNAMT>3000.00<FITID>A3<MEMO>SALARIO\n\
    </BANKTRANLIST></OFX>";

async fn importar_ofx(app: &Router, token: &str, e: i64, b: i64) -> Value {
    let corpo = json!({ "formato": "ofx", "conteudo": OFX_EXEMPLO });
    let (s, v) = req(app, "POST", &format!("/entidades/{e}/contas-bancarias/{b}/extrato"), Some(token), Some(corpo)).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    v
}

async fn extrato_dezembro(app: &Router, token: &str, e: i64, b: i64) -> Value {
    let (s, v) = req(app, "GET", &format!("/entidades/{e}/contas-bancarias/{b}/extrato?mes=2026-12"), Some(token), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    v
}

fn linha<'a>(extrato: &'a Value, descricao: &str) -> &'a Value {
    extrato["linhas"].as_array().unwrap().iter().find(|l| l["descricao"] == descricao).unwrap()
}

async fn conciliar(app: &Router, token: &str, e: i64, linha: &Value, corpo: Value) -> (StatusCode, Value) {
    let id = linha["id"].as_i64().unwrap();
    req(app, "POST", &format!("/entidades/{e}/extrato/{id}/conciliacao"), Some(token), Some(corpo)).await
}

/// Conta de luz de R$ 150 com vencimento em 04/12/2026.
async fn luz_de_dezembro(app: &Router, token: &str, e: i64) -> i64 {
    titulo_criado(app, token, e, json!({ "competencia": "2026-12-01", "vencimento": "2026-12-04", "valor": 15_000 })).await
}

#[tokio::test]
async fn ofx_importado_duas_vezes_nao_duplica() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (b, _) = banco(&app, &token, e).await;
    let v = importar_ofx(&app, &token, e, b).await;
    assert_eq!((v["importadas"].clone(), v["de"].clone(), v["ate"].clone()), (json!(3), json!("2026-12-05"), json!("2026-12-10")));
    let v = importar_ofx(&app, &token, e, b).await;
    assert_eq!((v["importadas"].clone(), v["repetidas"].clone()), (json!(0), json!(3)));
    let x = extrato_dezembro(&app, &token, e, b).await;
    assert_eq!(x["linhas"].as_array().unwrap().len(), 3);
    assert_eq!(x["soma_extrato"], 300_000 - 15_000 - 2_990);
    assert_eq!(x["saldo_app"], 0);
    assert_eq!(linha(&x, "TARIFA")["situacao"], "pendente");
}

#[tokio::test]
async fn csv_importado_com_colunas_e_previa() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (b, _) = banco(&app, &token, e).await;
    let csv = "Data;Histórico;Valor\n05/12/2026;\"PIX; Luz\";-150,00\n06/12/2026;TARIFA;-29,90";
    let (s, p) = req(&app, "POST", &format!("/entidades/{e}/extrato/previa"), Some(&token), Some(json!({ "conteudo": csv }))).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    assert_eq!((p["separador"].clone(), p["linhas"][1][1].clone()), (json!(";"), json!("PIX; Luz")));
    let uri = format!("/entidades/{e}/contas-bancarias/{b}/extrato");
    let (s, _) = req(&app, "POST", &uri, Some(&token), Some(json!({ "formato": "csv", "conteudo": csv }))).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let colunas = json!({ "data": 0, "descricao": 1, "valor": 2, "cabecalho": true });
    let (s, v) = req(&app, "POST", &uri, Some(&token), Some(json!({ "formato": "csv", "conteudo": csv, "colunas": colunas }))).await;
    assert_eq!((s, v["importadas"].clone()), (StatusCode::OK, json!(2)), "{v}");
    assert_eq!(linha(&extrato_dezembro(&app, &token, e, b).await, "PIX; Luz")["valor"], -15_000);
}

#[tokio::test]
async fn extrato_sugere_baixa_ate_5_dias_e_titulo_em_aberto() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (b, conta) = banco(&app, &token, e).await;
    let luz = luz_de_dezembro(&app, &token, e).await;
    let (s, pago) = baixar(&app, &token, e, luz, json!({ "data": "2026-12-03", "conta_pagamento": conta })).await;
    assert_eq!(s, StatusCode::CREATED, "{pago}");
    titulo_criado(&app, &token, e, json!({ "descricao": "Tarifa", "competencia": "2026-12-01", "vencimento": "2026-12-07", "valor": 2_990 })).await;
    importar_ofx(&app, &token, e, b).await;
    let x = extrato_dezembro(&app, &token, e, b).await;
    let pix = &linha(&x, "PIX LUZ")["sugestoes"];
    assert_eq!(pix["lancamentos"][0]["id"], pago["lancamento_id"]);
    assert_eq!(pix["lancamentos"].as_array().unwrap().len(), 1);
    assert_eq!(linha(&x, "TARIFA")["sugestoes"]["titulos"][0]["descricao"], "Tarifa");
    let salario = &linha(&x, "SALARIO")["sugestoes"];
    assert_eq!((salario["lancamentos"].clone(), salario["titulos"].clone()), (json!([]), json!([])));
    assert_eq!(x["saldo_app"], -15_000);
}

#[tokio::test]
async fn baixa_estornada_nao_e_sugerida() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (b, conta) = banco(&app, &token, e).await;
    let luz = luz_de_dezembro(&app, &token, e).await;
    let (_, pago) = baixar(&app, &token, e, luz, json!({ "data": "2026-12-03", "conta_pagamento": conta })).await;
    let (s, v) = req(&app, "POST", &format!("/entidades/{e}/baixas/{}/estorno", pago["id"]), Some(&token),
        Some(json!({ "data": "2026-12-04" }))).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    importar_ofx(&app, &token, e, b).await;
    let x = extrato_dezembro(&app, &token, e, b).await;
    let pix = &linha(&x, "PIX LUZ")["sugestoes"];
    assert_eq!(pix["lancamentos"], json!([]));
    assert_eq!(pix["titulos"][0]["id"], luz);
}

#[tokio::test]
async fn conciliar_ligando_lancamento() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (b, conta) = banco(&app, &token, e).await;
    let luz = luz_de_dezembro(&app, &token, e).await;
    let (_, pago) = baixar(&app, &token, e, luz, json!({ "data": "2026-12-03", "conta_pagamento": conta })).await;
    importar_ofx(&app, &token, e, b).await;
    let x = extrato_dezembro(&app, &token, e, b).await;
    let ligar = json!({ "lancamento_id": pago["lancamento_id"] });
    let (s, v) = conciliar(&app, &token, e, linha(&x, "TARIFA"), ligar.clone()).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "valor diferente: {v}");
    let (s, v) = conciliar(&app, &token, e, linha(&x, "PIX LUZ"), ligar.clone()).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, _) = conciliar(&app, &token, e, linha(&x, "PIX LUZ"), ligar).await;
    assert_eq!(s, StatusCode::CONFLICT);
    let (s, _) = conciliar(&app, &token, e, linha(&x, "TARIFA"), json!({ "ignorar": true, "conta": "5.2.3" })).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "duas ações");
    let x = extrato_dezembro(&app, &token, e, b).await;
    assert_eq!(linha(&x, "PIX LUZ")["situacao"], "conciliada");
    assert_eq!(linha(&x, "PIX LUZ")["lancamento_id"], pago["lancamento_id"]);
}

#[tokio::test]
async fn conciliar_dando_baixa_no_titulo() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (b, conta) = banco(&app, &token, e).await;
    let luz = luz_de_dezembro(&app, &token, e).await;
    let receber = titulo_criado(&app, &token, e, json!({ "tipo": "receber", "conta_resultado": "4.1.1" })).await;
    importar_ofx(&app, &token, e, b).await;
    let x = extrato_dezembro(&app, &token, e, b).await;
    let (s, v) = conciliar(&app, &token, e, linha(&x, "TARIFA"), json!({ "titulo_id": receber })).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "saída com conta a receber: {v}");
    // pago um dia depois do vencimento: o banco mostra 150, então não entra juro sugerido
    let (s, v) = conciliar(&app, &token, e, linha(&x, "PIX LUZ"), json!({ "titulo_id": luz })).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let t = titulo(&app, &token, e, luz).await;
    assert_eq!(t["situacao"], "pago");
    assert_eq!((t["baixas"][0]["data"].clone(), t["baixas"][0]["encargos"].clone()), (json!("2026-12-05"), json!(0)));
    assert_eq!(saldo_conta(&app, &token, e, &conta).await, -15_000);
    assert_eq!(linha(&extrato_dezembro(&app, &token, e, b).await, "PIX LUZ")["situacao"], "conciliada");
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn conciliar_lancando_tarifa_e_salario() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (b, conta) = banco(&app, &token, e).await;
    importar_ofx(&app, &token, e, b).await;
    let x = extrato_dezembro(&app, &token, e, b).await;
    let (s, _) = conciliar(&app, &token, e, linha(&x, "TARIFA"), json!({ "conta": conta })).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "a própria conta do banco");
    let (s, v) = conciliar(&app, &token, e, linha(&x, "TARIFA"), json!({ "conta": "5.2.3" })).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = conciliar(&app, &token, e, linha(&x, "SALARIO"), json!({ "conta": "4.1.1", "historico": "Venda" })).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(saldo_conta(&app, &token, e, "5.2.3").await, 2_990);
    assert_eq!(saldo_conta(&app, &token, e, &conta).await, 300_000 - 2_990);
    let (_, l) = req(&app, "GET", &format!("/entidades/{e}/lancamentos/{}", v["lancamento_id"]), Some(&token), None).await;
    assert_eq!(l["historico"], "Venda");
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn ignorar_e_desfazer() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (b, _) = banco(&app, &token, e).await;
    importar_ofx(&app, &token, e, b).await;
    let x = extrato_dezembro(&app, &token, e, b).await;
    let tarifa = linha(&x, "TARIFA").clone();
    let desfazer = format!("/entidades/{e}/extrato/{}/desfazer", tarifa["id"]);
    let (s, _) = conciliar(&app, &token, e, &tarifa, json!({ "ignorar": true })).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(linha(&extrato_dezembro(&app, &token, e, b).await, "TARIFA")["situacao"], "ignorada");
    req(&app, "POST", &desfazer, Some(&token), None).await;
    assert_eq!(linha(&extrato_dezembro(&app, &token, e, b).await, "TARIFA")["situacao"], "pendente");
    conciliar(&app, &token, e, &tarifa, json!({ "conta": "5.2.3" })).await;
    let (s, v) = req(&app, "POST", &desfazer, Some(&token), None).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(linha(&extrato_dezembro(&app, &token, e, b).await, "TARIFA")["situacao"], "pendente");
    assert_eq!(saldo_conta(&app, &token, e, "5.2.3").await, 2_990, "desfazer não estorna");
}

#[tokio::test]
async fn saldo_de_abertura_entra_no_banco_contra_patrimonio() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (b, conta) = banco(&app, &token, e).await;
    let uri = |b: i64| format!("/entidades/{e}/contas-bancarias/{b}/saldo-abertura");
    let (s, v) = req(&app, "POST", &uri(b), Some(&token), Some(json!({ "data": "2026-11-30", "valor": 100_000 }))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!(saldo_conta(&app, &token, e, &conta).await, 100_000);
    assert_eq!(saldo_conta(&app, &token, e, "3.1").await.abs(), 100_000);
    let (s, _) = req(&app, "POST", &uri(b), Some(&token), Some(json!({ "data": "2026-11-01", "valor": 5 }))).await;
    assert_eq!(s, StatusCode::CONFLICT, "segunda vez");
    let (_, bancos) = req(&app, "GET", &format!("/entidades/{e}/contas-bancarias"), Some(&token), None).await;
    assert_eq!(bancos[0]["saldo_abertura_lancamento_id"], v["lancamento_id"]);

    let (b2, conta2) = banco(&app, &token, e).await;
    let luz = luz_de_dezembro(&app, &token, e).await;
    baixar(&app, &token, e, luz, json!({ "data": "2026-12-03", "conta_pagamento": conta2 })).await;
    let (s, _) = req(&app, "POST", &uri(b2), Some(&token), Some(json!({ "data": "2026-12-05", "valor": 5 }))).await;
    assert_eq!(s, StatusCode::CONFLICT, "depois de um movimento");
    let (s, _) = req(&app, "POST", &uri(b2), Some(&token), Some(json!({ "data": "2026-12-01", "valor": -5_000 }))).await;
    assert_eq!(s, StatusCode::CREATED);
    assert_eq!(saldo_conta(&app, &token, e, &conta2).await, -5_000 - 15_000);
    let (s, _) = req(&app, "POST", &uri(b2 + 1), Some(&token), Some(json!({ "data": "2026-12-01", "valor": 1 }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    sem_desbalanceados(&db).await;
}

fn backup_exemplo() -> Value {
    json!({
        "versao": 1,
        "bills": [
            { "id": "a1", "desc": "Aluguel", "bruto": 1000, "desconto": 0, "total": 1000, "paid": 0,
              "venc": "2026-01-10", "cat": "Aluguel", "obs": "" },
            { "id": "a2", "desc": "Fatura", "bruto": 500, "desconto": 20, "total": 480, "paid": 480,
              "venc": "2026-01-20", "cat": "Cartão", "obs": "nubank", "pays": [{ "v": 480, "d": "2026-01-15" }] },
            { "id": "a3", "desc": "Luz", "bruto": 100, "desconto": 0, "total": 100, "paid": 105,
              "venc": "2026-01-05", "cat": "", "obs": "",
              "pays": [{ "v": 60, "d": "2026-01-05" }, { "v": 45, "d": "2026-01-20" }] },
        ],
        "categorias": ["Aluguel", "Cartão"],
        "fornecedores": [{ "nome": "Imobiliária", "tipo": "PJ", "chaveTipo": "CNPJ", "chave": "12345678000199" }],
        "config": { "tema": "sistema" },
        "renda": 6000,
    })
}

async fn importar_backup(app: &Router, token: &str, e: i64, backup: Value) -> (StatusCode, Value) {
    let corpo = json!({ "backup": backup, "conta_pagamento": "1.1.1" });
    req(app, "POST", &format!("/entidades/{e}/importacao-antiga"), Some(token), Some(corpo)).await
}

async fn titulos_todos(app: &Router, token: &str, e: i64) -> Vec<Value> {
    let (_, v) = req(app, "GET", &format!("/entidades/{e}/titulos?situacao=todos"), Some(token), None).await;
    v.as_array().unwrap().clone()
}

#[tokio::test]
async fn backup_antigo_importa_tudo() {
    let (app, db, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let (s, v) = importar_backup(&app, &token, e, backup_exemplo()).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v, json!({ "contas": 3, "baixas": 3, "puladas": 0, "contatos": 1,
                          "categorias_criadas": ["5.1.4 Cartão", "5.1.5 Outros"] }));
    let titulos = titulos_todos(&app, &token, e).await;
    let achar = |d: &str| titulos.iter().find(|t| t["descricao"] == d).unwrap().clone();
    let fatura = achar("Fatura — nubank");
    assert_eq!((fatura["situacao"].clone(), fatura["valor"].clone()), (json!("pago"), json!(48_000)));
    assert_eq!((fatura["competencia"].clone(), fatura["conta_resultado"].clone()), (json!("2026-01-15"), json!("5.1.4")));
    assert_eq!(achar("Luz")["situacao"], "pago");
    assert_eq!(achar("Luz")["conta_resultado"], "5.1.5");
    let aluguel = achar("Aluguel");
    assert_eq!((aluguel["situacao"].clone(), aluguel["conta_resultado"].clone()), (json!("vencido"), json!("5.1.1")));
    assert_eq!(saldo_conta(&app, &token, e, "5.2.1").await, 500, "juros pagos a mais na luz");
    assert_eq!(saldo_conta(&app, &token, e, "1.1.1").await, -(48_000 + 10_500));
    let (_, contatos) = req(&app, "GET", &format!("/entidades/{e}/contatos"), Some(&token), None).await;
    assert_eq!((contatos[0]["nome"].clone(), contatos[0]["documento"].clone()), (json!("Imobiliária"), json!("12345678000199")));
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn backup_reimportado_pula_contas() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    importar_backup(&app, &token, e, backup_exemplo()).await;
    let (s, v) = importar_backup(&app, &token, e, backup_exemplo()).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v, json!({ "contas": 0, "baixas": 0, "puladas": 3, "contatos": 0, "categorias_criadas": [] }));
    assert_eq!(titulos_todos(&app, &token, e).await.len(), 3);
}

#[tokio::test]
async fn backup_com_conta_invalida_nao_importa_nada() {
    let (app, _, token) = logado().await;
    let e = criar_entidade(&app, &token).await;
    let mut backup = backup_exemplo();
    backup["bills"][2]["venc"] = json!("");
    let (s, v) = importar_backup(&app, &token, e, backup).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(v["erro"].as_str().unwrap().contains("conta 3 (\"Luz\")"), "{v}");
    let uri = format!("/entidades/{e}/importacao-antiga");
    let corpo = json!({ "backup": backup_exemplo(), "conta_pagamento": "2.1.1" });
    let (s, _) = req(&app, "POST", &uri, Some(&token), Some(corpo)).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "conta de pagamento fora do caixa");
    // a 1ª conta, a categoria e o contato já foram gravados quando a baixa da 2ª falha: tudo volta
    let corpo = json!({ "backup": backup_exemplo(), "conta_pagamento": "1.1.2.009" });
    let (s, v) = req(&app, "POST", &uri, Some(&token), Some(corpo)).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "{v}");
    assert!(v["erro"].as_str().unwrap().starts_with("conta \"Fatura — nubank\""), "{v}");
    assert!(titulos_todos(&app, &token, e).await.is_empty());
    let (_, contatos) = req(&app, "GET", &format!("/entidades/{e}/contatos"), Some(&token), None).await;
    assert_eq!(contatos, json!([]));
    let (_, contas) = req(&app, "GET", &format!("/entidades/{e}/contas"), Some(&token), None).await;
    assert!(!contas.to_string().contains("Cartão"), "categoria criada não ficou");
}

// ---------- Fase 7: entidade de exemplo ----------

/// "AAAA-MM" do mês passado, no fuso que o servidor usa para "hoje".
fn mes_passado() -> String {
    let hoje = server::erro::hoje();
    let (ano, mes) = if u8::from(hoje.month()) == 1 { (hoje.year() - 1, 12) } else { (hoje.year(), u8::from(hoje.month()) - 1) };
    format!("{ano}-{mes:02}")
}

#[tokio::test]
async fn exemplo_cria_entidade_com_dados_balanceados() {
    let (app, db, token) = logado().await;
    let (s, v) = req(&app, "POST", "/entidades/exemplo", Some(&token), Some(json!({}))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let e = v["id"].as_i64().unwrap();
    assert_eq!(v["nome"], "Exemplo (demonstração)");

    let (_, d) = req(&app, "GET", &format!("/entidades/{e}/dre"), Some(&token), None).await;
    assert!(d["receitas"].as_i64().unwrap() > 0 && d["despesas"].as_i64().unwrap() > 0, "{d}");
    let (_, a) = req(&app, "GET", &format!("/entidades/{e}/aging?tipo=pagar"), Some(&token), None).await;
    let vencidos: i64 = a["faixas"].as_array().unwrap()[1..].iter().map(|f| f["total"].as_i64().unwrap()).sum();
    assert!(vencidos > 0, "a luz do mês passado fica vencida: {a}");

    let (_, bancos) = req(&app, "GET", &format!("/entidades/{e}/contas-bancarias"), Some(&token), None).await;
    let b = bancos[0]["id"].as_i64().unwrap();
    let uri = format!("/entidades/{e}/contas-bancarias/{b}/extrato?mes={}", mes_passado());
    let (s, x) = req(&app, "GET", &uri, Some(&token), None).await;
    assert_eq!(s, StatusCode::OK, "{x}");
    assert_eq!(x["linhas"].as_array().unwrap().len(), 3, "{x}");
    let sugestoes = |descricao: &str, tipo: &str| linha(&x, descricao)["sugestoes"][tipo].as_array().unwrap().len();
    assert_eq!(sugestoes("PIX ENVIADO ALUGUEL", "lancamentos"), 1, "{x}");
    assert_eq!(sugestoes("PAGTO CONTA ENERGIA", "titulos"), 1, "{x}");
    assert_eq!(sugestoes("TARIFA PACOTE SERVICOS", "lancamentos") + sugestoes("TARIFA PACOTE SERVICOS", "titulos"), 0);
    sem_desbalanceados(&db).await;
}

#[tokio::test]
async fn exemplo_so_uma_vez() {
    let (app, _, token) = logado().await;
    let (s, _) = req(&app, "POST", "/entidades/exemplo", Some(&token), Some(json!({}))).await;
    assert_eq!(s, StatusCode::CREATED);
    let (s, v) = req(&app, "POST", "/entidades/exemplo", Some(&token), Some(json!({}))).await;
    assert_eq!(s, StatusCode::CONFLICT, "{v}");
}

#[tokio::test]
async fn exemplo_exige_login() {
    let (app, _, _) = logado().await;
    let (s, _) = req(&app, "POST", "/entidades/exemplo", None, Some(json!({}))).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}
