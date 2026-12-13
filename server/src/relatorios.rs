//! A contabilidade visível: lançamento (razonete), razão, balancete e aging.
//! Razão e balancete vão até hoje por padrão, para recorrências futuras não entrarem.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use contabil::Natureza;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use crate::auth::Usuario;
use crate::entidades::exigir_membro;
use crate::erro::{ErroApi, Resultado, data, hoje};
use crate::titulos::{Tipo, titulos_em_aberto};

/// Saldo no sentido da natureza: devedora soma débitos, credora soma créditos.
fn assinado(devedora: bool, debito: i64, credito: i64) -> i64 {
    if devedora { debito - credito } else { credito - debito }
}

fn devedora(codigo: &str) -> Resultado<bool> {
    Natureza::do_codigo(codigo).map(Natureza::devedora).ok_or(ErroApi::Interno)
}

/// Partidas de um lançamento, com nomes, para desenhar o razonete em T.
pub async fn lancamento(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, id)): Path<(i64, i64)>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let (data, historico): (String, String) =
        sqlx::query_as("SELECT data, historico FROM lancamentos WHERE entidade_id = ? AND id = ?")
            .bind(entidade)
            .bind(id)
            .fetch_optional(&db)
            .await?
            .ok_or(ErroApi::NaoEncontrado)?;
    let linhas: Vec<(String, String, String, i64, Option<String>)> = sqlx::query_as(
        "SELECT p.conta_codigo, c.nome, p.lado, p.valor, cc.nome FROM partidas p
         JOIN contas c ON c.entidade_id = p.entidade_id AND c.codigo = p.conta_codigo
         LEFT JOIN centros_custo cc ON cc.id = p.centro_custo_id
         WHERE p.lancamento_id = ? ORDER BY p.id",
    )
    .bind(id)
    .fetch_all(&db)
    .await?;
    let partidas: Vec<Value> = linhas
        .into_iter()
        .map(|(conta, nome, lado, valor, centro)| {
            json!({ "conta": conta, "nome_conta": nome, "valor": valor, "centro_custo": centro,
                    "lado": if lado == "D" { "debito" } else { "credito" } })
        })
        .collect();
    Ok(Json(json!({ "id": id, "data": data, "historico": historico, "partidas": partidas })))
}

#[derive(Deserialize)]
pub struct FiltroRazao {
    conta: String,
    de: Option<String>,
    ate: Option<String>,
}

/// Movimentos de uma conta com saldo acumulado; conta sintética soma as filhas.
pub async fn razao(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Query(f): Query<FiltroRazao>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let conta = f.conta.trim();
    let de = f.de.as_deref().map(|d| data("de", d)).transpose()?.map(|d| d.to_string());
    let ate = f.ate.as_deref().map(|d| data("até", d)).transpose()?.unwrap_or_else(hoje).to_string();
    let nome: String = sqlx::query_scalar("SELECT nome FROM contas WHERE entidade_id = ? AND codigo = ?")
        .bind(entidade)
        .bind(conta)
        .fetch_optional(&db)
        .await?
        .ok_or_else(|| ErroApi::Invalido(format!("a conta {conta} não existe")))?;
    let devedora = devedora(conta)?;
    let linhas: Vec<(String, i64, String, String, i64)> = sqlx::query_as(
        "SELECT l.data, l.id, l.historico, p.lado, p.valor FROM partidas p
         JOIN lancamentos l ON l.id = p.lancamento_id
         WHERE p.entidade_id = ? AND (p.conta_codigo = ? OR p.conta_codigo LIKE ?) AND l.data <= ?
         ORDER BY l.data, l.id, p.id",
    )
    .bind(entidade)
    .bind(conta)
    .bind(format!("{conta}.%"))
    .bind(&ate)
    .fetch_all(&db)
    .await?;
    let mut saldo_anterior = 0;
    let mut saldo = 0;
    let mut movimentos = Vec::new();
    for (dia, lancamento, historico, lado, valor) in linhas {
        let (debito, credito) = if lado == "D" { (valor, 0) } else { (0, valor) };
        if de.as_deref().is_some_and(|de| dia.as_str() < de) {
            saldo_anterior += assinado(devedora, debito, credito);
            saldo = saldo_anterior;
            continue;
        }
        saldo += assinado(devedora, debito, credito);
        movimentos.push(json!({ "data": dia, "lancamento_id": lancamento, "historico": historico,
                                "debito": debito, "credito": credito, "saldo": saldo }));
    }
    Ok(Json(json!({
        "conta": conta, "nome": nome, "natureza": Natureza::do_codigo(conta), "de": de, "ate": ate,
        "saldo_anterior": saldo_anterior, "movimentos": movimentos, "saldo_final": saldo,
    })))
}

#[derive(Deserialize)]
pub struct Ate {
    ate: Option<String>,
}

/// Débitos, créditos e saldo por conta até a data; sintéticas somam as filhas.
pub async fn balancete(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Query(f): Query<Ate>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let ate = f.ate.as_deref().map(|d| data("até", d)).transpose()?.unwrap_or_else(hoje).to_string();
    let mut contas: Vec<(String, String)> = sqlx::query_as("SELECT codigo, nome FROM contas WHERE entidade_id = ?")
        .bind(entidade)
        .fetch_all(&db)
        .await?;
    // 1.1.10 depois de 1.1.9
    contas.sort_by_key(|(codigo, _)| codigo.split('.').map(|s| s.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>());
    let movimentos: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT p.conta_codigo,
                SUM(CASE p.lado WHEN 'D' THEN p.valor ELSE 0 END),
                SUM(CASE p.lado WHEN 'C' THEN p.valor ELSE 0 END)
         FROM partidas p JOIN lancamentos l ON l.id = p.lancamento_id
         WHERE p.entidade_id = ? AND l.data <= ? GROUP BY p.conta_codigo",
    )
    .bind(entidade)
    .bind(&ate)
    .fetch_all(&db)
    .await?;
    let mut linhas = Vec::new();
    for (codigo, nome) in &contas {
        let prefixo = format!("{codigo}.");
        let (debitos, creditos) = movimentos
            .iter()
            .filter(|(c, _, _)| c == codigo || c.starts_with(&prefixo))
            .fold((0, 0), |(d, c), (_, md, mc)| (d + md, c + mc));
        if debitos == 0 && creditos == 0 {
            continue;
        }
        linhas.push(json!({
            "codigo": codigo, "nome": nome, "nivel": codigo.matches('.').count() + 1,
            "analitica": !contas.iter().any(|(outra, _)| outra.starts_with(&prefixo)),
            "debitos": debitos, "creditos": creditos, "saldo": assinado(devedora(codigo)?, debitos, creditos),
        }));
    }
    let total_debitos: i64 = movimentos.iter().map(|m| m.1).sum();
    let total_creditos: i64 = movimentos.iter().map(|m| m.2).sum();
    Ok(Json(json!({
        "ate": ate, "contas": linhas, "total_debitos": total_debitos, "total_creditos": total_creditos,
    })))
}

#[derive(Deserialize)]
pub struct FiltroAging {
    tipo: Tipo,
    data: Option<String>,
}

const FAIXAS: [&str; 5] = ["a_vencer", "1_30", "31_60", "61_90", "mais_90"];

/// Títulos com saldo por faixa de atraso na data.
pub async fn aging(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Query(f): Query<FiltroAging>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let dia = f.data.as_deref().map(|d| data("data", d)).transpose()?.unwrap_or_else(hoje);
    let titulos = titulos_em_aberto(&mut *db.acquire().await?, entidade, f.tipo).await?;
    let mut faixas: Vec<(i64, Vec<Value>)> = vec![(0, Vec::new()); FAIXAS.len()];
    for t in titulos {
        let dias = (dia - data("vencimento", &t.vencimento)?).whole_days();
        let faixa = match dias {
            ..=0 => 0,
            1..=30 => 1,
            31..=60 => 2,
            61..=90 => 3,
            _ => 4,
        };
        faixas[faixa].0 += t.saldo;
        faixas[faixa].1.push(json!({ "titulo_id": t.id, "contato": t.contato, "descricao": t.descricao,
                                     "vencimento": t.vencimento, "dias": dias.max(0), "saldo": t.saldo }));
    }
    let total: i64 = faixas.iter().map(|(t, _)| t).sum();
    let faixas: Vec<Value> = FAIXAS
        .iter()
        .zip(faixas)
        .map(|(nome, (total, itens))| json!({ "faixa": nome, "total": total, "itens": itens }))
        .collect();
    Ok(Json(json!({ "data": dia.to_string(), "tipo": f.tipo, "total": total, "faixas": faixas })))
}
