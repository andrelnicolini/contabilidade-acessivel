use contabil::{Centavos, Lado, Lancamento, Partida, Plano};
use serde_json::json;
use sqlx::SqliteConnection;

use crate::auditoria::registrar;
use crate::erro::{ErroApi, Resultado};

/// Monta o `Plano` da entidade a partir do banco, sempre fresco, para validar
/// subcontas e lançamentos contra o que está gravado.
pub async fn carregar_plano(conn: &mut SqliteConnection, entidade_id: i64) -> Resultado<Plano> {
    let mut contas: Vec<(String, String)> =
        sqlx::query_as("SELECT codigo, nome FROM contas WHERE entidade_id = ?")
            .bind(entidade_id)
            .fetch_all(conn)
            .await?;
    // pais antes dos filhos: `adicionar` exige que a conta-pai já exista
    contas.sort_by(|a, b| (a.0.matches('.').count(), &a.0).cmp(&(b.0.matches('.').count(), &b.0)));
    let mut plano = Plano::default();
    for (codigo, nome) in contas {
        plano.adicionar(&codigo, &nome)?;
    }
    Ok(plano)
}

/// Grava um lançamento já validado (só existe balanceado) com suas partidas e a auditoria.
/// Recusa conta inativa e centro de custo inexistente ou inativo.
pub async fn gravar_lancamento(
    conn: &mut SqliteConnection,
    entidade_id: i64,
    usuario_id: i64,
    lancamento: &Lancamento,
) -> Resultado<i64> {
    // valida tudo antes de gravar: nada fica pela metade mesmo sem transação
    let mut centros: Vec<Option<i64>> = Vec::new();
    for p in lancamento.partidas() {
        let ativa: Option<bool> = sqlx::query_scalar("SELECT ativo FROM contas WHERE entidade_id = ? AND codigo = ?")
            .bind(entidade_id)
            .bind(&p.conta)
            .fetch_optional(&mut *conn)
            .await?;
        if ativa != Some(true) {
            return Err(ErroApi::Invalido(format!("a conta {} não existe ou está inativa", p.conta)));
        }
        centros.push(match &p.centro_custo {
            None => None,
            Some(nome) => Some(
                sqlx::query_scalar("SELECT id FROM centros_custo WHERE entidade_id = ? AND nome = ? AND ativo = 1")
                    .bind(entidade_id)
                    .bind(nome.trim())
                    .fetch_optional(&mut *conn)
                    .await?
                    .ok_or_else(|| {
                        ErroApi::Invalido(format!("o centro de custo {nome} não existe ou está inativo"))
                    })?,
            ),
        });
    }
    let id = sqlx::query("INSERT INTO lancamentos (entidade_id, data, historico, usuario_id) VALUES (?, ?, ?, ?)")
        .bind(entidade_id)
        .bind(lancamento.data().to_string())
        .bind(lancamento.historico())
        .bind(usuario_id)
        .execute(&mut *conn)
        .await?
        .last_insert_rowid();
    for (p, centro) in lancamento.partidas().iter().zip(centros) {
        let lado = match p.lado {
            Lado::Debito => "D",
            Lado::Credito => "C",
        };
        sqlx::query(
            "INSERT INTO partidas (lancamento_id, entidade_id, conta_codigo, lado, valor, centro_custo_id)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(id)
        .bind(entidade_id)
        .bind(&p.conta)
        .bind(lado)
        .bind(p.valor.0)
        .bind(centro)
        .execute(&mut *conn)
        .await?;
    }
    let dados = json!({ "data": lancamento.data().to_string(), "historico": lancamento.historico(),
                        "partidas": lancamento.partidas() });
    registrar(conn, Some(entidade_id), Some(usuario_id), "criar", "lancamentos", id, &dados).await?;
    Ok(id)
}

/// Remonta um lançamento gravado (para estornar), passando de novo por `Lancamento::novo`.
pub async fn carregar_lancamento(
    conn: &mut SqliteConnection,
    plano: &Plano,
    entidade_id: i64,
    id: i64,
) -> Resultado<Lancamento> {
    let (data, historico): (String, String) =
        sqlx::query_as("SELECT data, historico FROM lancamentos WHERE entidade_id = ? AND id = ?")
            .bind(entidade_id)
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(ErroApi::NaoEncontrado)?;
    let linhas: Vec<(String, String, i64, Option<String>)> = sqlx::query_as(
        "SELECT p.conta_codigo, p.lado, p.valor, c.nome FROM partidas p
         LEFT JOIN centros_custo c ON c.id = p.centro_custo_id WHERE p.lancamento_id = ? ORDER BY p.id",
    )
    .bind(id)
    .fetch_all(&mut *conn)
    .await?;
    let partidas = linhas
        .into_iter()
        .map(|(conta, lado, valor, centro_custo)| Partida {
            conta,
            lado: if lado == "D" { Lado::Debito } else { Lado::Credito },
            valor: Centavos(valor),
            centro_custo,
        })
        .collect();
    Ok(Lancamento::novo(plano, crate::erro::data("data", &data)?, historico, partidas)?)
}
