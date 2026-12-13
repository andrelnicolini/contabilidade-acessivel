use argon2::password_hash::rand_core::{OsRng, RngCore};
use argon2::password_hash::{PasswordHash, SaltString};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{HeaderMap, StatusCode, header::AUTHORIZATION, request::Parts},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::auditoria::registrar;
use crate::erro::{ErroApi, Resultado, obrigatorio};

const SENHA_MINIMA: usize = 8;

/// Usuário logado, lido do cabeçalho `Authorization: Bearer <token>`.
pub struct Usuario {
    pub id: i64,
    token: String,
}

async fn usuario_do_token(db: &SqlitePool, headers: &HeaderMap) -> Resultado<Usuario> {
    let token = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(ErroApi::NaoAutenticado)?;
    let id: Option<i64> = sqlx::query_scalar(
        "SELECT usuario_id FROM sessoes WHERE token = ? AND expira_em > datetime('now')",
    )
    .bind(token)
    .fetch_optional(db)
    .await?;
    Ok(Usuario { id: id.ok_or(ErroApi::NaoAutenticado)?, token: token.to_string() })
}

impl FromRequestParts<SqlitePool> for Usuario {
    type Rejection = ErroApi;

    async fn from_request_parts(parts: &mut Parts, db: &SqlitePool) -> Resultado<Self> {
        usuario_do_token(db, &parts.headers).await
    }
}

#[derive(Deserialize)]
pub struct NovoUsuario {
    login: String,
    nome: String,
    senha: String,
}

/// O primeiro usuário se cadastra sem login; os seguintes só por alguém logado.
pub async fn criar_usuario(
    State(db): State<SqlitePool>,
    headers: HeaderMap,
    Json(novo): Json<NovoUsuario>,
) -> Resultado<(StatusCode, Json<Value>)> {
    let login = obrigatorio("login", &novo.login)?;
    let nome = obrigatorio("nome", &novo.nome)?;
    if novo.senha.chars().count() < SENHA_MINIMA {
        return Err(ErroApi::Invalido(format!("a senha precisa de pelo menos {SENHA_MINIMA} caracteres")));
    }
    let existentes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM usuarios").fetch_one(&db).await?;
    let autor = if existentes == 0 { None } else { Some(usuario_do_token(&db, &headers).await?.id) };

    let sal = SaltString::generate(&mut OsRng);
    let hash = Argon2::default()
        .hash_password(novo.senha.as_bytes(), &sal)
        .map_err(|_| ErroApi::Interno)?
        .to_string();
    let mut tx = db.begin().await?;
    let id = sqlx::query("INSERT INTO usuarios (login, nome, senha_hash) VALUES (?, ?, ?)")
        .bind(&login)
        .bind(&nome)
        .bind(&hash)
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();
    let dados = json!({ "id": id, "login": login, "nome": nome });
    registrar(&mut tx, None, Some(autor.unwrap_or(id)), "criar", "usuarios", id, &dados).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(dados)))
}

#[derive(Deserialize)]
pub struct Credenciais {
    login: String,
    senha: String,
}

/// Login errado e senha errada dão a mesma resposta, para não revelar quais logins existem.
pub async fn entrar(State(db): State<SqlitePool>, Json(c): Json<Credenciais>) -> Resultado<Json<Value>> {
    let linha: Option<(i64, String)> = sqlx::query_as("SELECT id, senha_hash FROM usuarios WHERE login = ?")
        .bind(c.login.trim())
        .fetch_optional(&db)
        .await?;
    let (id, hash) = linha.ok_or(ErroApi::NaoAutenticado)?;
    let hash = PasswordHash::new(&hash).map_err(|_| ErroApi::Interno)?;
    Argon2::default()
        .verify_password(c.senha.as_bytes(), &hash)
        .map_err(|_| ErroApi::NaoAutenticado)?;

    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    sqlx::query("INSERT INTO sessoes (token, usuario_id, expira_em) VALUES (?, ?, datetime('now', '+30 days'))")
        .bind(&token)
        .bind(id)
        .execute(&db)
        .await?;
    Ok(Json(json!({ "token": token })))
}

pub async fn sair(State(db): State<SqlitePool>, usuario: Usuario) -> Resultado<StatusCode> {
    sqlx::query("DELETE FROM sessoes WHERE token = ?").bind(&usuario.token).execute(&db).await?;
    Ok(StatusCode::NO_CONTENT)
}
