//! A contabilidade visível: lançamento (razonete), razão, balancete, aging, DRE, fluxo de caixa e resumo.
//! Razão e balancete vão até hoje por padrão, para recorrências futuras não entrarem.

use axum::{
    Json,
    extract::{Path, Query, State},
};
use contabil::Natureza;
use serde::Deserialize;
use serde_json::{Value, json};
use time::Date;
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
    let contas = contas_ordenadas(&db, entidade).await?;
    let movimentos = movimentos(&db, entidade, None, &ate).await?;
    let linhas = arvore(&contas, &movimentos)?;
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

/// Plano da entidade em ordem numérica (1.1.10 depois de 1.1.9).
async fn contas_ordenadas(db: &SqlitePool, entidade: i64) -> Resultado<Vec<(String, String)>> {
    let mut contas: Vec<(String, String)> = sqlx::query_as("SELECT codigo, nome FROM contas WHERE entidade_id = ?")
        .bind(entidade)
        .fetch_all(db)
        .await?;
    contas.sort_by_key(|(codigo, _)| codigo.split('.').map(|s| s.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>());
    Ok(contas)
}

/// Débitos e créditos por conta analítica no período (sem `de`: desde o início).
async fn movimentos(db: &SqlitePool, entidade: i64, de: Option<&str>, ate: &str) -> Resultado<Vec<(String, i64, i64)>> {
    Ok(sqlx::query_as(
        "SELECT p.conta_codigo,
                SUM(CASE p.lado WHEN 'D' THEN p.valor ELSE 0 END),
                SUM(CASE p.lado WHEN 'C' THEN p.valor ELSE 0 END)
         FROM partidas p JOIN lancamentos l ON l.id = p.lancamento_id
         WHERE p.entidade_id = ? AND l.data <= ? AND (? IS NULL OR l.data >= ?) GROUP BY p.conta_codigo",
    )
    .bind(entidade)
    .bind(ate)
    .bind(de)
    .bind(de)
    .fetch_all(db)
    .await?)
}

/// Linhas do plano com movimento; sintéticas somam as filhas.
fn arvore(contas: &[(String, String)], movimentos: &[(String, i64, i64)]) -> Resultado<Vec<Value>> {
    let mut linhas = Vec::new();
    for (codigo, nome) in contas {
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
    Ok(linhas)
}

fn grupo(codigo: &str) -> &str {
    codigo.split('.').next().unwrap_or("")
}

/// Receitas (grupo 4, credoras) e despesas (grupo 5, devedoras) dos movimentos.
fn resultado(movimentos: &[(String, i64, i64)]) -> (i64, i64) {
    movimentos.iter().fold((0, 0), |(r, d), (c, deb, cred)| match grupo(c) {
        "4" => (r + cred - deb, d),
        "5" => (r, d + deb - cred),
        _ => (r, d),
    })
}

#[derive(Deserialize)]
pub struct Mes {
    pub(crate) mes: Option<String>,
}

/// Primeiro e último dia do mês AAAA-MM (padrão: mês de hoje).
pub(crate) fn periodo(mes: Option<&str>) -> Resultado<(Date, Date)> {
    let inicio = match mes {
        Some(m) => data("mês", &format!("{}-01", m.trim()))
            .map_err(|_| ErroApi::Invalido("mês inválido: use AAAA-MM".into()))?,
        None => hoje().replace_day(1).expect("dia 1 existe"),
    };
    let ultimo = time::util::days_in_month(inicio.month(), inicio.year());
    Ok((inicio, inicio.replace_day(ultimo).expect("último dia existe")))
}

fn mes_de(dia: Date) -> String {
    format!("{:04}-{:02}", dia.year(), dia.month() as u8)
}

/// Demonstração do resultado do mês, por competência: receitas − despesas.
pub async fn dre(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Query(f): Query<Mes>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let (de, ate) = periodo(f.mes.as_deref())?;
    let contas: Vec<_> = contas_ordenadas(&db, entidade)
        .await?
        .into_iter()
        .filter(|(c, _)| matches!(grupo(c), "4" | "5"))
        .collect();
    let movimentos: Vec<_> = movimentos(&db, entidade, Some(&de.to_string()), &ate.to_string())
        .await?
        .into_iter()
        .filter(|(c, _, _)| matches!(grupo(c), "4" | "5"))
        .collect();
    let (receitas, despesas) = resultado(&movimentos);
    Ok(Json(json!({
        "mes": mes_de(de), "de": de.to_string(), "ate": ate.to_string(), "contas": arvore(&contas, &movimentos)?,
        "receitas": receitas, "despesas": despesas, "resultado": receitas - despesas,
    })))
}

/// Dinheiro e contas bancárias; 1.1.3 (a receber) não é caixa.
macro_rules! caixa {
    () => {
        "(p.conta_codigo = '1.1.1' OR p.conta_codigo = '1.1.2' OR p.conta_codigo LIKE '1.1.2.%')"
    };
}

async fn saldo_caixa(db: &SqlitePool, entidade: i64, ate: &str) -> Resultado<i64> {
    let sql = concat!(
        "SELECT COALESCE(SUM(CASE p.lado WHEN 'D' THEN p.valor ELSE -p.valor END), 0)
         FROM partidas p JOIN lancamentos l ON l.id = p.lancamento_id
         WHERE p.entidade_id = ? AND l.data <= ? AND ",
        caixa!()
    );
    Ok(sqlx::query_scalar(sql).bind(entidade).bind(ate).fetch_one(db).await?)
}

/// Entradas e saídas de caixa do mês, pela categoria da conta paga ou recebida.
pub async fn fluxo_caixa(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Query(f): Query<Mes>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let (de, ate) = periodo(f.mes.as_deref())?;
    let saldo_inicial = saldo_caixa(&db, entidade, &de.previous_day().expect("dia anterior").to_string()).await?;
    let sql = concat!(
        "SELECT SUM(CASE p.lado WHEN 'D' THEN p.valor ELSE -p.valor END),
                (SELECT c.nome FROM titulos_lancamentos tl JOIN titulos t ON t.id = tl.titulo_id
                 JOIN contas c ON c.entidade_id = t.entidade_id AND c.codigo = t.conta_resultado
                 WHERE tl.lancamento_id = l.id AND tl.motivo IN ('baixa', 'estorno') LIMIT 1)
         FROM partidas p JOIN lancamentos l ON l.id = p.lancamento_id
         WHERE p.entidade_id = ? AND l.data BETWEEN ? AND ? AND ",
        caixa!(),
        " GROUP BY l.id"
    );
    let linhas: Vec<(i64, Option<String>)> =
        sqlx::query_as(sql).bind(entidade).bind(de.to_string()).bind(ate.to_string()).fetch_all(&db).await?;
    // estorno anula a baixa na mesma categoria, por isso somar antes de separar
    let mut por_categoria = std::collections::BTreeMap::<String, i64>::new();
    for (delta, categoria) in linhas {
        *por_categoria.entry(categoria.unwrap_or_else(|| "Outros movimentos".into())).or_default() += delta;
    }
    let lista = |entrada: bool| {
        let mut v: Vec<(String, i64)> = por_categoria
            .iter()
            .filter(|(_, d)| if entrada { **d > 0 } else { **d < 0 })
            .map(|(c, d)| (c.clone(), d.abs()))
            .collect();
        v.sort_by_key(|item| std::cmp::Reverse(item.1));
        v
    };
    let (entradas, saidas) = (lista(true), lista(false));
    let total_entradas: i64 = entradas.iter().map(|e| e.1).sum();
    let total_saidas: i64 = saidas.iter().map(|s| s.1).sum();
    let json_lista = |v: Vec<(String, i64)>| -> Vec<Value> {
        v.into_iter().map(|(categoria, valor)| json!({ "categoria": categoria, "valor": valor })).collect()
    };
    Ok(Json(json!({
        "mes": mes_de(de), "de": de.to_string(), "ate": ate.to_string(), "saldo_inicial": saldo_inicial,
        "entradas": json_lista(entradas), "saidas": json_lista(saidas),
        "total_entradas": total_entradas, "total_saidas": total_saidas,
        "saldo_final": saldo_inicial + total_entradas - total_saidas,
    })))
}

#[derive(Deserialize)]
pub struct Dia {
    data: Option<String>,
}

/// Números da tela inicial: saldo, o que vence em 7 dias (com vencidos) e o resultado do mês.
pub async fn resumo(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Query(f): Query<Dia>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let dia = f.data.as_deref().map(|d| data("data", d)).transpose()?.unwrap_or_else(hoje);
    let limite = dia + time::Duration::days(7);
    let mut semana = Vec::new();
    for tipo in [Tipo::Pagar, Tipo::Receber] {
        let (mut total, mut quantidade, mut vencidos_total, mut vencidos_quantidade) = (0, 0, 0, 0);
        for t in titulos_em_aberto(&mut *db.acquire().await?, entidade, tipo).await? {
            let vencimento = data("vencimento", &t.vencimento)?;
            if vencimento > limite {
                continue;
            }
            total += t.saldo;
            quantidade += 1;
            if vencimento < dia {
                vencidos_total += t.saldo;
                vencidos_quantidade += 1;
            }
        }
        semana.push(json!({ "total": total, "quantidade": quantidade,
                            "vencidos_total": vencidos_total, "vencidos_quantidade": vencidos_quantidade }));
    }
    let (de, ate) = periodo(Some(&mes_de(dia)))?;
    let (receitas, despesas) = resultado(&movimentos(&db, entidade, Some(&de.to_string()), &ate.to_string()).await?);
    Ok(Json(json!({
        "data": dia.to_string(), "mes": mes_de(dia), "saldo_disponivel": saldo_caixa(&db, entidade, &dia.to_string()).await?,
        "pagar": semana[0], "receber": semana[1], "resultado_mes": receitas - despesas,
    })))
}
