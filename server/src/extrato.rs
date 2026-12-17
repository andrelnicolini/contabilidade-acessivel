//! Extrato bancário: leitura de OFX e CSV, importação por conta bancária e conciliação
//! de cada linha com o lançamento que movimentou o banco.

use std::collections::HashMap;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use contabil::{Centavos, Lancamento, Natureza, Partida};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{SqliteConnection, SqlitePool};
use time::{Date, Month};

use crate::auditoria::registrar;
use crate::auth::Usuario;
use crate::entidades::exigir_membro;
use crate::erro::{ErroApi, Resultado, data};
use crate::lancamentos::{carregar_plano, gravar_lancamento};
use crate::relatorios::{Mes, periodo};
use crate::titulos::{NovaBaixa, gravar_baixa};

/// Uma linha do extrato. Valor com sinal: + entrou no banco, − saiu.
#[derive(Debug, PartialEq)]
pub struct LinhaExtrato {
    pub data: Date,
    pub valor: i64,
    pub descricao: String,
    pub chave: String,
}

/// Qual coluna do CSV é o quê (a partir de 0).
#[derive(Deserialize)]
pub struct Colunas {
    pub data: usize,
    pub descricao: usize,
    pub valor: usize,
    #[serde(default)]
    pub cabecalho: bool,
}

/// Valor como os bancos escrevem: `-150.00`, `-150,00`, `1.234,56`, `150,00-`, `R$ 12`.
fn valor_extrato(texto: &str) -> Option<i64> {
    let mut t: String = texto.chars().filter(|c| !c.is_whitespace()).collect();
    t = t.trim_start_matches("R$").to_string();
    let mut negativo = false;
    if let Some(r) = t.strip_prefix('-') {
        negativo = true;
        t = r.to_string();
    } else if let Some(r) = t.strip_prefix('+') {
        t = r.to_string();
    } else if let Some(r) = t.strip_suffix('-') {
        negativo = true;
        t = r.to_string();
    }
    let t = t.trim_start_matches("R$");
    // sem vírgula e um único ponto com 1–2 casas: o ponto é decimal (padrão do OFX)
    let ponto_decimal = !t.contains(',')
        && t.split_once('.').is_some_and(|(i, f)| {
            !i.is_empty() && (1..=2).contains(&f.len()) && f.bytes().all(|b| b.is_ascii_digit())
        });
    let centavos = if ponto_decimal {
        Centavos::de_texto(&t.replacen('.', ",", 1))?.0
    } else {
        Centavos::de_texto(t)?.0
    };
    Some(if negativo { -centavos } else { centavos })
}

/// `AAAAMMDD…` (OFX, com ou sem hora e fuso), `DD/MM/AAAA` (ou `DD/MM/AA`) e `AAAA-MM-DD`.
fn data_extrato(texto: &str) -> Option<Date> {
    let t = texto.trim();
    let partes: Vec<&str>;
    let (ano, mes, dia) = match t.get(..8) {
        Some(c) if c.bytes().all(|b| b.is_ascii_digit()) => (&c[..4], &c[4..6], &c[6..]),
        _ => {
            partes = if t.contains('/') { t.split('/').collect() } else { t.split('-').collect() };
            match partes[..] {
                [d, m, a] if t.contains('/') => (a, m, d),
                [a, m, d] => (a, m, d),
                _ => return None,
            }
        }
    };
    let mut ano: i32 = ano.parse().ok()?;
    if ano < 100 {
        ano += 2000;
    }
    Date::from_calendar_date(ano, Month::try_from(mes.parse::<u8>().ok()?).ok()?, dia.parse().ok()?).ok()
}

/// Texto de uma tag SGML (`<TRNAMT>-150.00`), com ou sem `</TRNAMT>`.
fn tag<'a>(bloco: &'a str, nome: &str) -> Option<&'a str> {
    let abre = format!("<{nome}>");
    let resto = &bloco[bloco.find(&abre)? + abre.len()..];
    let fim = resto.find(['<', '\n', '\r']).unwrap_or(resto.len());
    Some(resto[..fim].trim()).filter(|v| !v.is_empty())
}

/// Sem FITID, a chave é "data|valor|descrição|n": linhas iguais no mesmo arquivo continuam distintas.
fn com_chaves(lidas: Vec<(Date, i64, String, Option<String>)>) -> Vec<LinhaExtrato> {
    let mut vistas: HashMap<String, u32> = HashMap::new();
    lidas
        .into_iter()
        .map(|(data, valor, descricao, fitid)| {
            let chave = fitid.unwrap_or_else(|| {
                let base = format!("{data}|{valor}|{descricao}");
                let n = vistas.entry(base.clone()).or_default();
                *n += 1;
                format!("{base}|{}", *n - 1)
            });
            LinhaExtrato { data, valor, descricao, chave }
        })
        .collect()
}

/// OFX 1.x (SGML) ou 2.x (XML): um movimento por `<STMTTRN>`. Movimento de valor zero é pulado.
pub fn ler_ofx(texto: &str) -> Result<Vec<LinhaExtrato>, String> {
    let mut lidas = Vec::new();
    for (i, bloco) in texto.split("<STMTTRN>").skip(1).enumerate() {
        let bloco = bloco.split("</STMTTRN>").next().unwrap_or(bloco);
        let bloco = bloco.split("</BANKTRANLIST>").next().unwrap_or(bloco);
        let erro = |campo: &str| format!("movimento {}: {campo} ilegível", i + 1);
        let data = tag(bloco, "DTPOSTED").and_then(data_extrato).ok_or_else(|| erro("data"))?;
        let valor = tag(bloco, "TRNAMT").and_then(valor_extrato).ok_or_else(|| erro("valor"))?;
        if valor == 0 {
            continue;
        }
        let descricao = tag(bloco, "MEMO").or_else(|| tag(bloco, "NAME")).or_else(|| tag(bloco, "TRNTYPE"));
        lidas.push((data, valor, descricao.unwrap_or_default().to_string(), tag(bloco, "FITID").map(String::from)));
    }
    if lidas.is_empty() {
        return Err("o arquivo não tem movimentos de extrato (OFX)".into());
    }
    Ok(com_chaves(lidas))
}

/// `;` se a primeira linha tem mais `;` que `,`.
pub fn separador(texto: &str) -> char {
    let linha = texto.lines().next().unwrap_or_default();
    if linha.matches(';').count() > linha.matches(',').count() { ';' } else { ',' }
}

/// Divide uma linha de CSV respeitando aspas (`"PIX, Fulano"`, `""` = aspas dentro do campo).
pub fn dividir_csv(linha: &str, sep: char) -> Vec<String> {
    let mut campos = vec![String::new()];
    let mut aspas = false;
    let mut letras = linha.chars().peekable();
    while let Some(c) = letras.next() {
        let atual = campos.last_mut().expect("sempre há um campo");
        match c {
            '"' if aspas && letras.peek() == Some(&'"') => {
                letras.next();
                atual.push('"');
            }
            '"' => aspas = !aspas,
            c if c == sep && !aspas => campos.push(String::new()),
            c => atual.push(c),
        }
    }
    campos.into_iter().map(|c| c.trim().to_string()).collect()
}

/// shortcut: uma coluna de valor com sinal; débito e crédito em colunas separadas não é aceito —
/// adicionar coluna "crédito" quando um banco do autor exigir.
pub fn ler_csv(texto: &str, c: &Colunas) -> Result<Vec<LinhaExtrato>, String> {
    let sep = separador(texto);
    let linhas: Vec<(usize, &str)> =
        texto.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()).skip(usize::from(c.cabecalho)).collect();
    let mut lidas = Vec::new();
    for (i, (n, linha)) in linhas.iter().enumerate() {
        let campos = dividir_csv(linha, sep);
        let campo = |k: usize| campos.get(k).map(String::as_str).unwrap_or_default();
        match (data_extrato(campo(c.data)), valor_extrato(campo(c.valor))) {
            (Some(_), Some(0)) => {}
            (Some(data), Some(valor)) => lidas.push((data, valor, campo(c.descricao).to_string(), None)),
            // rodapé como "Saldo final" na última linha
            _ if i + 1 == linhas.len() && !lidas.is_empty() => {}
            _ => {
                return Err(format!(
                    "linha {}: não consegui ler a data (coluna {}) e o valor (coluna {})",
                    n + 1,
                    c.data + 1,
                    c.valor + 1
                ));
            }
        }
    }
    if lidas.is_empty() {
        return Err("o arquivo não tem linhas de extrato".into());
    }
    Ok(com_chaves(lidas))
}

// ---------- rotas ----------

/// Subconta contábil (1.1.2.NNN) da conta bancária; 404 se não for da entidade.
async fn conta_do_banco(conn: &mut SqliteConnection, entidade: i64, banco: i64) -> Resultado<String> {
    sqlx::query_scalar("SELECT conta_codigo FROM contas_bancarias WHERE entidade_id = ? AND id = ?")
        .bind(entidade)
        .bind(banco)
        .fetch_optional(conn)
        .await?
        .ok_or(ErroApi::NaoEncontrado)
}

#[derive(Deserialize)]
pub struct Arquivo {
    formato: String,
    conteudo: String,
    colunas: Option<Colunas>,
}

/// Grava as linhas novas; as que já existem (mesma chave) são contadas como repetidas.
pub async fn importar(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, banco)): Path<(i64, i64)>,
    Json(a): Json<Arquivo>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    conta_do_banco(&mut tx, entidade, banco).await?;
    let linhas = match (a.formato.as_str(), &a.colunas) {
        ("ofx", _) => ler_ofx(&a.conteudo),
        ("csv", Some(c)) => ler_csv(&a.conteudo, c),
        ("csv", None) => Err("diga quais colunas do CSV são a data, a descrição e o valor".into()),
        _ => Err("o formato deve ser ofx ou csv".into()),
    }
    .map_err(ErroApi::Invalido)?;
    let importadas = gravar_linhas(&mut tx, entidade, banco, &linhas).await?;
    let dia = |d: Option<Date>| d.map(|d| d.to_string());
    let resposta = json!({
        "importadas": importadas, "repetidas": linhas.len() as u64 - importadas,
        "de": dia(linhas.iter().map(|l| l.data).min()), "ate": dia(linhas.iter().map(|l| l.data).max()),
    });
    let dados = json!({ "formato": a.formato, "importadas": importadas, "repetidas": resposta["repetidas"] });
    registrar(&mut tx, Some(entidade), Some(usuario.id), "importar", "extrato_linhas", banco, &dados).await?;
    tx.commit().await?;
    Ok(Json(resposta))
}

/// Grava as linhas no extrato do banco; as de chave já vista são ignoradas. Devolve quantas entraram.
pub(crate) async fn gravar_linhas(
    tx: &mut SqliteConnection,
    entidade: i64,
    banco: i64,
    linhas: &[LinhaExtrato],
) -> Resultado<u64> {
    let mut importadas = 0;
    for l in linhas {
        importadas += sqlx::query(
            "INSERT OR IGNORE INTO extrato_linhas (entidade_id, conta_bancaria_id, data, valor, descricao, chave)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(entidade)
        .bind(banco)
        .bind(l.data.to_string())
        .bind(l.valor)
        .bind(&l.descricao)
        .bind(&l.chave)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    }
    Ok(importadas)
}

#[derive(Deserialize)]
pub struct Conteudo {
    conteudo: String,
}

/// As 5 primeiras linhas do CSV já divididas, para o app montar a escolha de colunas.
pub async fn previa(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Json(c): Json<Conteudo>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let sep = separador(&c.conteudo);
    let linhas: Vec<Vec<String>> =
        c.conteudo.lines().filter(|l| !l.trim().is_empty()).take(5).map(|l| dividir_csv(l, sep)).collect();
    Ok(Json(json!({ "separador": sep.to_string(), "linhas": linhas })))
}

/// Lançamentos que movimentaram a conta do banco no mesmo valor, a até 5 dias, ainda não ligados
/// a outra linha e que não sejam baixa estornada nem o próprio estorno. Com `id`, confere só esse.
async fn lancamentos_candidatos(
    conn: &mut SqliteConnection,
    entidade: i64,
    conta: &str,
    dia: &str,
    valor: i64,
    id: Option<i64>,
) -> Resultado<Vec<(i64, String, String, i64)>> {
    Ok(sqlx::query_as(
        "SELECT l.id, l.data, l.historico, SUM(CASE p.lado WHEN 'D' THEN p.valor ELSE -p.valor END) AS efeito
         FROM lancamentos l JOIN partidas p ON p.lancamento_id = l.id
         WHERE l.entidade_id = ? AND p.conta_codigo = ? AND ABS(julianday(l.data) - julianday(?)) <= 5
           AND (? IS NULL OR l.id = ?)
           AND l.id NOT IN (SELECT lancamento_id FROM extrato_linhas WHERE lancamento_id IS NOT NULL)
           AND l.id NOT IN (SELECT lancamento_id FROM baixas WHERE estorno_lancamento_id IS NOT NULL)
           AND l.id NOT IN (SELECT estorno_lancamento_id FROM baixas WHERE estorno_lancamento_id IS NOT NULL)
         GROUP BY l.id HAVING efeito = ?
         ORDER BY ABS(julianday(l.data) - julianday(?)), l.id",
    )
    .bind(entidade)
    .bind(conta)
    .bind(dia)
    .bind(id)
    .bind(id)
    .bind(valor)
    .bind(dia)
    .fetch_all(conn)
    .await?)
}

/// Títulos em aberto do tipo certo com saldo igual ao valor da linha e vencimento a até 5 dias.
async fn titulos_candidatos(
    conn: &mut SqliteConnection,
    entidade: i64,
    dia: &str,
    valor: i64,
) -> Resultado<Vec<(i64, String, String, i64, String)>> {
    let tipo = if valor < 0 { "pagar" } else { "receber" };
    Ok(sqlx::query_as(
        "SELECT * FROM (
            SELECT t.id, t.descricao, t.vencimento,
                t.valor - COALESCE((SELECT SUM(b.principal) FROM baixas b
                    WHERE b.titulo_id = t.id AND b.estorno_lancamento_id IS NULL), 0) AS saldo, t.tipo
            FROM titulos t
            WHERE t.entidade_id = ? AND t.tipo = ? AND t.cancelado = 0
              AND ABS(julianday(t.vencimento) - julianday(?)) <= 5)
         WHERE saldo = ? ORDER BY vencimento, id",
    )
    .bind(entidade)
    .bind(tipo)
    .bind(dia)
    .bind(valor.abs())
    .fetch_all(conn)
    .await?)
}

type LinhaGravada = (i64, String, i64, String, Option<i64>, bool);

/// Linhas do mês com situação e, nas pendentes, as sugestões de correspondência.
pub async fn listar(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, banco)): Path<(i64, i64)>,
    Query(f): Query<Mes>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let (de, ate) = periodo(f.mes.as_deref())?;
    let mut conn = db.acquire().await?;
    let conta = conta_do_banco(&mut conn, entidade, banco).await?;
    let saldo_app: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(CASE p.lado WHEN 'D' THEN p.valor ELSE -p.valor END), 0)
         FROM partidas p JOIN lancamentos l ON l.id = p.lancamento_id
         WHERE p.entidade_id = ? AND p.conta_codigo = ? AND l.data <= ?",
    )
    .bind(entidade)
    .bind(&conta)
    .bind(ate.to_string())
    .fetch_one(&mut *conn)
    .await?;
    let gravadas: Vec<LinhaGravada> = sqlx::query_as(
        "SELECT id, data, valor, descricao, lancamento_id, ignorada FROM extrato_linhas
         WHERE conta_bancaria_id = ? AND data BETWEEN ? AND ? ORDER BY data, id",
    )
    .bind(banco)
    .bind(de.to_string())
    .bind(ate.to_string())
    .fetch_all(&mut *conn)
    .await?;
    let mut linhas = Vec::new();
    for (id, dia, valor, descricao, lancamento, ignorada) in gravadas {
        let situacao = match (lancamento, ignorada) {
            (Some(_), _) => "conciliada",
            (None, true) => "ignorada",
            (None, false) => "pendente",
        };
        let mut linha = json!({ "id": id, "data": dia, "valor": valor, "descricao": descricao,
                                "situacao": situacao, "lancamento_id": lancamento });
        if situacao == "pendente" {
            let lancs = lancamentos_candidatos(&mut conn, entidade, &conta, &dia, valor, None).await?;
            let tits = titulos_candidatos(&mut conn, entidade, &dia, valor).await?;
            linha["sugestoes"] = json!({
                "lancamentos": lancs.into_iter().map(|(id, data, historico, valor)|
                    json!({ "id": id, "data": data, "historico": historico, "valor": valor })).collect::<Vec<_>>(),
                "titulos": tits.into_iter().map(|(id, descricao, vencimento, saldo, tipo)|
                    json!({ "id": id, "descricao": descricao, "vencimento": vencimento, "saldo": saldo, "tipo": tipo }))
                    .collect::<Vec<_>>(),
            });
        }
        linhas.push(linha);
    }
    let soma: i64 = linhas.iter().filter_map(|l| l["valor"].as_i64()).sum();
    Ok(Json(json!({ "conta": conta, "de": de.to_string(), "ate": ate.to_string(),
                    "saldo_app": saldo_app, "soma_extrato": soma, "linhas": linhas })))
}

/// Exatamente uma ação: ligar a um lançamento, dar baixa num título, lançar numa conta ou ignorar.
#[derive(Deserialize, serde::Serialize)]
pub struct Conciliacao {
    lancamento_id: Option<i64>,
    titulo_id: Option<i64>,
    encargos: Option<i64>,
    desconto: Option<i64>,
    conta: Option<String>,
    centro_custo_id: Option<i64>,
    historico: Option<String>,
    #[serde(default)]
    ignorar: bool,
}

type LinhaParaConciliar = (String, i64, String, String, Option<i64>, bool);

/// O valor da linha é o que movimentou o banco e nunca muda: a baixa feita daqui usa encargos 0
/// quando o usuário não informa, em vez da sugestão automática de juros.
pub async fn conciliar(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, linha)): Path<(i64, i64)>,
    Json(c): Json<Conciliacao>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let escolhas = [c.lancamento_id.is_some(), c.titulo_id.is_some(), c.conta.is_some(), c.ignorar];
    if escolhas.iter().filter(|e| **e).count() != 1 {
        return Err(ErroApi::Invalido(
            "escolha uma ação: ligar a um lançamento, dar baixa numa conta, lançar numa categoria ou ignorar".into(),
        ));
    }
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let (dia, valor, descricao, conta_banco, ligada, ignorada): LinhaParaConciliar = sqlx::query_as(
        "SELECT e.data, e.valor, e.descricao, b.conta_codigo, e.lancamento_id, e.ignorada
         FROM extrato_linhas e JOIN contas_bancarias b ON b.id = e.conta_bancaria_id
         WHERE e.entidade_id = ? AND e.id = ?",
    )
    .bind(entidade)
    .bind(linha)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ErroApi::NaoEncontrado)?;
    if ligada.is_some() || ignorada {
        return Err(ErroApi::Conflito("esta linha já foi conciliada; desfaça antes".into()));
    }
    let lancamento = if let Some(id) = c.lancamento_id {
        if lancamentos_candidatos(&mut tx, entidade, &conta_banco, &dia, valor, Some(id)).await?.is_empty() {
            return Err(ErroApi::Invalido(
                "este lançamento não movimentou o banco neste valor a até 5 dias desta linha, ou já está ligado".into(),
            ));
        }
        Some(id)
    } else if let Some(titulo) = c.titulo_id {
        let tipo: String = sqlx::query_scalar("SELECT tipo FROM titulos WHERE entidade_id = ? AND id = ?")
            .bind(entidade)
            .bind(titulo)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(ErroApi::NaoEncontrado)?;
        match (valor < 0, tipo.as_str()) {
            (true, "receber") => return Err(ErroApi::Invalido("esta linha é uma saída; escolha uma conta a pagar".into())),
            (false, "pagar") => return Err(ErroApi::Invalido("esta linha é uma entrada; escolha uma conta a receber".into())),
            _ => {}
        }
        // o banco movimentou principal + encargos − desconto
        let (encargos, desconto) = (c.encargos.unwrap_or(0), c.desconto.unwrap_or(0));
        let baixa = NovaBaixa {
            data: dia.clone(),
            conta_pagamento: conta_banco.clone(),
            principal: Some(valor.abs() - encargos + desconto),
            encargos: Some(encargos),
            desconto: Some(desconto),
        };
        gravar_baixa(&mut tx, entidade, usuario.id, titulo, &baixa).await?["lancamento_id"].as_i64()
    } else if let Some(conta) = c.conta.as_deref().map(str::trim) {
        if conta == conta_banco {
            return Err(ErroApi::Invalido("escolha outra conta; esta é a do próprio banco".into()));
        }
        let centro: Option<String> = if Natureza::do_codigo(conta).is_some_and(Natureza::de_resultado) {
            let nome = sqlx::query_scalar(
                "SELECT nome FROM centros_custo WHERE entidade_id = ? AND ativo = 1
                   AND (id = ? OR (? IS NULL AND nome = 'Geral'))",
            )
            .bind(entidade)
            .bind(c.centro_custo_id)
            .bind(c.centro_custo_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or_else(|| ErroApi::Invalido("escolha um centro de custo ativo desta entidade".into()))?;
            Some(nome)
        } else {
            None
        };
        let v = Centavos(valor.abs());
        let (mut contra, banco) = if valor < 0 {
            (Partida::debito(conta, v), Partida::credito(&conta_banco, v))
        } else {
            (Partida::credito(conta, v), Partida::debito(&conta_banco, v))
        };
        if let Some(nome) = &centro {
            contra = contra.com_centro(nome);
        }
        let historico = c.historico.as_deref().map(str::trim).filter(|h| !h.is_empty()).unwrap_or(&descricao);
        let plano = carregar_plano(&mut tx, entidade).await?;
        let l = Lancamento::novo(&plano, data("data", &dia)?, historico, vec![contra, banco])?;
        Some(gravar_lancamento(&mut tx, entidade, usuario.id, &l).await?)
    } else {
        None
    };
    sqlx::query("UPDATE extrato_linhas SET lancamento_id = ?, ignorada = ? WHERE id = ?")
        .bind(lancamento)
        .bind(c.ignorar)
        .bind(linha)
        .execute(&mut *tx)
        .await?;
    let resposta = json!({ "linha": linha, "lancamento_id": lancamento, "ignorada": c.ignorar });
    let dados = json!({ "pedido": c, "lancamento_id": lancamento });
    registrar(&mut tx, Some(entidade), Some(usuario.id), "conciliar", "extrato_linhas", linha, &dados).await?;
    tx.commit().await?;
    Ok(Json(resposta))
}

/// Só desliga a linha; o lançamento continua no razão (para anular, estorne a baixa).
pub async fn desfazer(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, linha)): Path<(i64, i64)>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let (antes,): (Option<i64>,) =
        sqlx::query_as("SELECT lancamento_id FROM extrato_linhas WHERE entidade_id = ? AND id = ?")
            .bind(entidade)
            .bind(linha)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(ErroApi::NaoEncontrado)?;
    sqlx::query("UPDATE extrato_linhas SET lancamento_id = NULL, ignorada = 0 WHERE id = ?")
        .bind(linha)
        .execute(&mut *tx)
        .await?;
    let resposta = json!({ "linha": linha, "lancamento_desligado": antes });
    registrar(&mut tx, Some(entidade), Some(usuario.id), "desfazer", "extrato_linhas", linha, &resposta).await?;
    tx.commit().await?;
    Ok(Json(resposta))
}

#[cfg(test)]
mod testes {
    use super::*;
    use time::macros::date;

    #[test]
    fn valor_extrato_aceita_formatos() {
        for (texto, centavos) in [
            ("-150.00", -15_000),
            ("-150,00", -15_000),
            ("1.234,56", 123_456),
            ("150,00-", -15_000),
            ("R$ 12", 1_200),
            ("+3000", 300_000),
            ("1234.5", 123_450),
            ("1.234", 123_400),
            ("0,00", 0),
        ] {
            assert_eq!(valor_extrato(texto), Some(centavos), "{texto}");
        }
    }

    #[test]
    fn valor_extrato_recusa() {
        for texto in ["abc", "1,234", "", "12,3,4"] {
            assert_eq!(valor_extrato(texto), None, "{texto}");
        }
    }

    #[test]
    fn data_extrato_aceita_formatos() {
        for texto in ["20261205", "20261205120000[-3:BRT]", "05/12/2026", "05/12/26", "2026-12-05"] {
            assert_eq!(data_extrato(texto), Some(date!(2026 - 12 - 05)), "{texto}");
        }
        assert_eq!(data_extrato("31/02/2026"), None);
    }

    const OFX: &str = "OFXHEADER:100\nDATA:OFXSGML\nCHARSET:1252\n\n<OFX><BANKMSGSRSV1><STMTTRNRS><STMTRS>\n<BANKTRANLIST>\n\
        <STMTTRN>\n<TRNTYPE>DEBIT\n<DTPOSTED>20261202120000[-3:BRT]\n<TRNAMT>-150.00\n<FITID>A1\n<MEMO>PIX ENVIADO\n\
        <STMTTRN>\n<TRNTYPE>FEE\n<DTPOSTED>20261205\n<TRNAMT>-29,90\n<FITID>A2\n<NAME>TARIFA</NAME>\n</STMTTRN>\n\
        <STMTTRN>\n<TRNTYPE>CREDIT\n<DTPOSTED>20261210\n<TRNAMT>3000.00\n<FITID>A3\n<MEMO>SALARIO\n\
        </BANKTRANLIST>\n<LEDGERBAL><BALAMT>2820.10\n</LEDGERBAL></STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>";

    #[test]
    fn ofx_sgml_le_movimentos() {
        let linhas = ler_ofx(OFX).unwrap();
        let resumo: Vec<_> = linhas.iter().map(|l| (l.data, l.valor, l.descricao.as_str(), l.chave.as_str())).collect();
        assert_eq!(resumo, vec![
            (date!(2026 - 12 - 02), -15_000, "PIX ENVIADO", "A1"),
            (date!(2026 - 12 - 05), -2_990, "TARIFA", "A2"),
            (date!(2026 - 12 - 10), 300_000, "SALARIO", "A3"),
        ]);
    }

    #[test]
    fn ofx_sem_movimento_ou_com_valor_ilegivel_e_erro() {
        assert!(ler_ofx("OFXHEADER:100\n<OFX></OFX>").is_err());
        let erro = ler_ofx("<STMTTRN><DTPOSTED>20261201<TRNAMT>abc").unwrap_err();
        assert!(erro.contains("movimento 1"), "{erro}");
    }

    fn colunas() -> Colunas {
        Colunas { data: 0, descricao: 1, valor: 2, cabecalho: true }
    }

    #[test]
    fn csv_com_aspas_e_rodape() {
        let csv = "Data;Histórico;Valor\n02/12/2026;\"PIX; Fulano\";-150,00\n\n03/12/2026;SALDO DO DIA;0,00\n\
                   05/12/2026;TARIFA;-29,90\nSaldo final;;1.230,00";
        let linhas = ler_csv(csv, &colunas()).unwrap();
        assert_eq!(linhas.len(), 2);
        assert_eq!(linhas[0].descricao, "PIX; Fulano");
        assert_eq!(linhas[1].valor, -2_990);
    }

    #[test]
    fn csv_linhas_iguais_tem_chaves_diferentes() {
        let csv = "Data,Histórico,Valor\n05/12/2026,TARIFA,-1.50\n05/12/2026,TARIFA,-1.50";
        let linhas = ler_csv(csv, &colunas()).unwrap();
        assert_eq!(linhas[0].chave, "2026-12-05|-150|TARIFA|0");
        assert_eq!(linhas[1].chave, "2026-12-05|-150|TARIFA|1");
    }

    #[test]
    fn csv_coluna_inexistente_e_erro() {
        let csv = "Data;Histórico;Valor\n02/12/2026;PIX;-150,00\n03/12/2026;PIX;-10,00";
        let erro = ler_csv(csv, &Colunas { valor: 9, ..colunas() }).unwrap_err();
        assert!(erro.starts_with("linha 2:"), "{erro}");
    }
}
