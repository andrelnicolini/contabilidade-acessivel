use axum::{
    Json,
    extract::{Path, Query, State},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{SqliteConnection, SqlitePool};

use crate::auth::Usuario;
use crate::entidades::exigir_membro;
use crate::erro::Resultado;

/// Grava uma linha de auditoria. Chamar dentro da mesma transação da escrita.
pub async fn registrar(
    conn: &mut SqliteConnection,
    entidade_id: Option<i64>,
    usuario_id: Option<i64>,
    acao: &str,
    tabela: &str,
    registro: impl ToString,
    dados: &Value,
) -> Resultado<()> {
    sqlx::query(
        "INSERT INTO auditoria (entidade_id, usuario_id, acao, tabela, registro, dados) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(entidade_id)
    .bind(usuario_id)
    .bind(acao)
    .bind(tabela)
    .bind(registro.to_string())
    .bind(dados.to_string())
    .execute(conn)
    .await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Limite {
    limite: Option<i64>,
}

type LinhaAuditoria = (i64, String, Option<String>, String, String, String, Option<String>);

/// Mais recentes primeiro.
pub async fn listar(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Query(q): Query<Limite>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let linhas: Vec<LinhaAuditoria> = sqlx::query_as(
        "SELECT a.id, a.quando, u.login, a.acao, a.tabela, a.registro, a.dados
         FROM auditoria a LEFT JOIN usuarios u ON u.id = a.usuario_id
         WHERE a.entidade_id = ? ORDER BY a.id DESC LIMIT ?",
    )
    .bind(entidade)
    .bind(q.limite.unwrap_or(100).clamp(1, 1000))
    .fetch_all(&db)
    .await?;
    let itens = linhas
        .into_iter()
        .map(|(id, quando, login, acao, tabela, registro, dados)| {
            let dados: Value = dados.and_then(|d| serde_json::from_str(&d).ok()).unwrap_or(Value::Null);
            json!({ "id": id, "quando": quando, "usuario": login, "acao": acao,
                    "tabela": tabela, "registro": registro, "dados": dados })
        })
        .collect();
    Ok(Json(Value::Array(itens)))
}
