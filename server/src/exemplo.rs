//! Entidade de demonstração: alguns meses de contas, pagamentos e um extrato para conciliar.
//! Valores fictícios; datas contadas a partir de hoje, para sempre haver vencidos e um mês corrente cheio.

use axum::{Json, extract::State, http::StatusCode};
use contabil::TipoEntidade;
use serde_json::Value;
use sqlx::SqlitePool;
use time::{Date, Month};

use crate::auth::Usuario;
use crate::cadastros::{NovoBanco, gravar_saldo_abertura, inserir_banco};
use crate::entidades::inserir_entidade;
use crate::erro::{ErroApi, Resultado, hoje};
use crate::extrato::{LinhaExtrato, gravar_linhas};
use crate::titulos::{NovaBaixa, NovoTitulo, Tipo, criar_titulos, gravar_baixa};

pub const NOME: &str = "Exemplo (demonstração)";

const SALDO_INICIAL: i64 = 300_000;
const ALUGUEL: i64 = 120_000;
const SALARIO: i64 = 450_000;
const LUZ: [i64; 4] = [18_740, 21_330, 19_960, 22_410];
const MERCADO: [i64; 4] = [64_380, 71_250, 58_990, 67_120];
const GELADEIRA: i64 = 270_000;
const JUROS_ATRASO: i64 = 3_160;
const TARIFA: i64 = 2_990;

/// Dia `dia` do mês `desloc` meses depois do atual (negativo = antes).
fn no_mes(hoje: Date, desloc: i32, dia: u8) -> Date {
    let indice = hoje.year() * 12 + i32::from(u8::from(hoje.month())) - 1 + desloc;
    let ano = indice.div_euclid(12);
    let mes = Month::try_from((indice.rem_euclid(12) + 1) as u8).expect("mês entre 1 e 12");
    Date::from_calendar_date(ano, mes, dia.min(mes.length(ano))).expect("dia limitado ao fim do mês")
}

fn titulo(tipo: Tipo, descricao: &str, conta: &str, centro: i64, competencia: Date, vencimento: Date, valor: i64) -> NovoTitulo {
    NovoTitulo {
        tipo,
        descricao: descricao.into(),
        contato_id: None,
        conta_resultado: conta.into(),
        conta_titulo: None,
        centro_custo_id: centro,
        competencia: competencia.to_string(),
        vencimento: vencimento.to_string(),
        valor,
        desconto_comercial: 0,
        parcelas: None,
        recorrente_meses: None,
    }
}

/// Ids dos títulos criados, na ordem dos vencimentos.
fn ids(criado: &Value) -> Vec<i64> {
    criado["titulos"].as_array().into_iter().flatten().filter_map(|t| t["id"].as_i64()).collect()
}

pub async fn criar(State(db): State<SqlitePool>, usuario: Usuario) -> Resultado<(StatusCode, Json<Value>)> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let ja_tem: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM entidades e JOIN membros m ON m.entidade_id = e.id WHERE m.usuario_id = ? AND e.nome = ?",
    )
    .bind(usuario.id)
    .bind(NOME)
    .fetch_optional(&mut *tx)
    .await?;
    if ja_tem.is_some() {
        return Err(ErroApi::Conflito("você já tem a entidade de exemplo".into()));
    }
    let u = usuario.id;
    let entidade_criada = inserir_entidade(&mut tx, u, NOME, TipoEntidade::PessoaFisica).await?;
    let e = entidade_criada["id"].as_i64().ok_or(ErroApi::Interno)?;
    let centro: i64 = sqlx::query_scalar("SELECT id FROM centros_custo WHERE entidade_id = ?")
        .bind(e)
        .fetch_one(&mut *tx)
        .await?;
    let novo_banco = NovoBanco { nome: "Banco Exemplo".into(), banco: None, agencia: None, numero: None };
    let banco = inserir_banco(&mut tx, e, u, &novo_banco).await?;
    let banco_id = banco["id"].as_i64().ok_or(ErroApi::Interno)?;
    let conta_banco = banco["conta_codigo"].as_str().ok_or(ErroApi::Interno)?.to_string();

    let h = hoje();
    gravar_saldo_abertura(&mut tx, e, u, banco_id, no_mes(h, -3, 1), SALDO_INICIAL).await?;

    let pagar = |data: Date, encargos: i64| NovaBaixa {
        data: data.to_string(),
        conta_pagamento: conta_banco.clone(),
        principal: None,
        encargos: Some(encargos),
        desconto: Some(0),
    };

    // aluguel e salário recorrentes; o aluguel de 2 meses atrás sai com 5 dias de atraso
    let mut aluguel = titulo(Tipo::Pagar, "Aluguel", "5.1.1", centro, no_mes(h, -3, 1), no_mes(h, -3, 10), ALUGUEL);
    aluguel.recorrente_meses = Some(4);
    let alugueis = ids(&criar_titulos(&mut tx, e, u, &aluguel).await?);
    let mut salario = titulo(Tipo::Receber, "Salário", "4.1.1", centro, no_mes(h, -3, 1), no_mes(h, -3, 5), SALARIO);
    salario.recorrente_meses = Some(5);
    let salarios = ids(&criar_titulos(&mut tx, e, u, &salario).await?);
    // no mês atual, pago só o que já venceu: a única vencida fica sendo a luz do mês passado
    let ja_venceu = |d: Date| d < h;
    for (i, desloc) in (-3..=0).enumerate() {
        let (dia, juros) = if desloc == -2 { (15, JUROS_ATRASO) } else { (10, 0) };
        if ja_venceu(no_mes(h, desloc, 10)) {
            gravar_baixa(&mut tx, e, u, alugueis[i], &pagar(no_mes(h, desloc, dia), juros)).await?;
        }
        if ja_venceu(no_mes(h, desloc, 5)) {
            gravar_baixa(&mut tx, e, u, salarios[i], &pagar(no_mes(h, desloc, 5), 0)).await?;
        }
    }

    // luz e mercado de cada mês; a luz do mês passado fica em aberto (vencida)
    for (i, desloc) in (-3..=0).enumerate() {
        let luz = titulo(Tipo::Pagar, "Conta de luz", "5.1.2", centro, no_mes(h, desloc, 1), no_mes(h, desloc, 15), LUZ[i]);
        let luz_id = ids(&criar_titulos(&mut tx, e, u, &luz).await?)[0];
        let mercado =
            titulo(Tipo::Pagar, "Mercado", "5.1.6", centro, no_mes(h, desloc, 1), no_mes(h, desloc, 20), MERCADO[i]);
        let mercado_id = ids(&criar_titulos(&mut tx, e, u, &mercado).await?)[0];
        if desloc != -1 && ja_venceu(no_mes(h, desloc, 15)) {
            gravar_baixa(&mut tx, e, u, luz_id, &pagar(no_mes(h, desloc, 15), 0)).await?;
        }
        if ja_venceu(no_mes(h, desloc, 20)) {
            gravar_baixa(&mut tx, e, u, mercado_id, &pagar(no_mes(h, desloc, 20), 0)).await?;
        }
    }

    // compra parcelada em 3 vezes, a partir do mês passado
    let mut geladeira = titulo(Tipo::Pagar, "Geladeira", "5.1.6", centro, no_mes(h, -1, 5), no_mes(h, -1, 25), GELADEIRA);
    geladeira.parcelas = Some(3);
    let parcelas = ids(&criar_titulos(&mut tx, e, u, &geladeira).await?);
    for (i, desloc) in (-1..=0).enumerate() {
        if ja_venceu(no_mes(h, desloc, 25)) {
            gravar_baixa(&mut tx, e, u, parcelas[i], &pagar(no_mes(h, desloc, 25), 0)).await?;
        }
    }

    // extrato do mês passado: um pagamento já lançado, uma tarifa sem lançamento e a luz ainda em aberto
    let linha = |dia: u8, valor: i64, descricao: &str| LinhaExtrato {
        data: no_mes(h, -1, dia),
        valor,
        descricao: descricao.into(),
        chave: format!("exemplo-{dia}-{valor}"),
    };
    let extrato = [
        linha(10, -ALUGUEL, "PIX ENVIADO ALUGUEL"),
        linha(15, -LUZ[2], "PAGTO CONTA ENERGIA"),
        linha(28, -TARIFA, "TARIFA PACOTE SERVICOS"),
    ];
    gravar_linhas(&mut tx, e, banco_id, &extrato).await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(entidade_criada)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meses_antes_e_depois_de_hoje() {
        let d = Date::from_calendar_date(2026, Month::January, 31).unwrap();
        assert_eq!(no_mes(d, -1, 31), Date::from_calendar_date(2025, Month::December, 31).unwrap());
        assert_eq!(no_mes(d, 1, 31), Date::from_calendar_date(2026, Month::February, 28).unwrap());
        assert_eq!(no_mes(d, -3, 1), Date::from_calendar_date(2025, Month::October, 1).unwrap());
    }
}
