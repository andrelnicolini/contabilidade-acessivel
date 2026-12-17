use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use contabil::{Plano, TipoEntidade, plano::CENTRO_CUSTO_PADRAO};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{SqliteConnection, SqlitePool};

use crate::auditoria::registrar;
use crate::auth::Usuario;
use crate::erro::{ErroApi, Resultado, obrigatorio};

/// Toda rota `/entidades/{id}/...` passa por aqui primeiro.
/// Quem não é membro recebe 404, sem saber se a entidade existe.
pub async fn exigir_membro(db: &SqlitePool, entidade_id: i64, usuario_id: i64) -> Resultado<()> {
    let membro: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM membros WHERE entidade_id = ? AND usuario_id = ?")
            .bind(entidade_id)
            .bind(usuario_id)
            .fetch_optional(db)
            .await?;
    membro.map(|_| ()).ok_or(ErroApi::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct NovaEntidade {
    nome: String,
    tipo: TipoEntidade,
}

/// Cria a entidade já com o plano de contas modelo e o centro de custo padrão.
pub async fn criar(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Json(nova): Json<NovaEntidade>,
) -> Resultado<(StatusCode, Json<Value>)> {
    let nome = obrigatorio("nome", &nova.nome)?;
    let mut tx = db.begin().await?;
    let dados = inserir_entidade(&mut tx, usuario.id, &nome, nova.tipo).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(dados)))
}

/// Entidade, membro, plano modelo e centro Geral; devolve `{id, nome, tipo}`.
pub(crate) async fn inserir_entidade(
    tx: &mut SqliteConnection,
    usuario: i64,
    nome: &str,
    tipo_entidade: TipoEntidade,
) -> Resultado<Value> {
    let tipo = match tipo_entidade {
        TipoEntidade::PessoaFisica => "pessoa_fisica",
        TipoEntidade::Empresa => "empresa",
    };
    let id = sqlx::query("INSERT INTO entidades (nome, tipo) VALUES (?, ?)")
        .bind(nome)
        .bind(tipo)
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();
    sqlx::query("INSERT INTO membros (entidade_id, usuario_id) VALUES (?, ?)")
        .bind(id)
        .bind(usuario)
        .execute(&mut *tx)
        .await?;
    for conta in Plano::modelo(tipo_entidade).contas() {
        sqlx::query("INSERT INTO contas (entidade_id, codigo, nome) VALUES (?, ?, ?)")
            .bind(id)
            .bind(&conta.codigo)
            .bind(&conta.nome)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("INSERT INTO centros_custo (entidade_id, nome) VALUES (?, ?)")
        .bind(id)
        .bind(CENTRO_CUSTO_PADRAO)
        .execute(&mut *tx)
        .await?;
    let dados = json!({ "id": id, "nome": nome, "tipo": tipo });
    registrar(&mut *tx, Some(id), Some(usuario), "criar", "entidades", id, &dados).await?;
    Ok(dados)
}

pub async fn listar(State(db): State<SqlitePool>, usuario: Usuario) -> Resultado<Json<Value>> {
    let linhas: Vec<(i64, String, String)> = sqlx::query_as(
        "SELECT e.id, e.nome, e.tipo FROM entidades e
         JOIN membros m ON m.entidade_id = e.id WHERE m.usuario_id = ? ORDER BY e.nome",
    )
    .bind(usuario.id)
    .fetch_all(&db)
    .await?;
    let itens = linhas.into_iter().map(|(id, nome, tipo)| json!({ "id": id, "nome": nome, "tipo": tipo }));
    Ok(Json(Value::Array(itens.collect())))
}

#[derive(Deserialize)]
pub struct NovoMembro {
    login: String,
}

pub async fn incluir_membro(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Json(novo): Json<NovoMembro>,
) -> Resultado<StatusCode> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let login = novo.login.trim();
    let mut tx = db.begin().await?;
    let membro: i64 = sqlx::query_scalar("SELECT id FROM usuarios WHERE login = ?")
        .bind(login)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| ErroApi::Invalido(format!("não existe usuário com o login {login}")))?;
    sqlx::query("INSERT INTO membros (entidade_id, usuario_id) VALUES (?, ?)")
        .bind(entidade)
        .bind(membro)
        .execute(&mut *tx)
        .await?;
    let dados = json!({ "usuario_id": membro, "login": login });
    registrar(&mut tx, Some(entidade), Some(usuario.id), "criar", "membros", membro, &dados).await?;
    tx.commit().await?;
    Ok(StatusCode::CREATED)
}
