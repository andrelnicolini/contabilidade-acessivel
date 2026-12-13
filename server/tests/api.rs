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
    for rota in ["contas", "centros-custo", "contatos", "contas-bancarias", "auditoria"] {
        let (s, _) = req(&app, "GET", &format!("/entidades/{e}/{rota}"), Some(&bia), None).await;
        assert_eq!(s, StatusCode::NOT_FOUND, "{rota}");
    }
    let (s, _) = req(&app, "POST", &format!("/entidades/{e}/contatos"), Some(&bia), Some(json!({ "nome": "X" }))).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = req(&app, "PATCH", &format!("/entidades/{e}/contas/1.1.1"), Some(&bia), Some(json!({ "nome": "X" }))).await;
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
