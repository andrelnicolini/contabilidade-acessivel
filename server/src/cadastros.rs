//! Cadastros digitados uma vez e referenciados no resto do app:
//! plano de contas, centros de custo, contatos e contas bancárias.
//! Nada é apagado: "excluir" é inativar (`ativo = false`).

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use contabil::{Centavos, Lancamento, Natureza, Partida};
use contabil::plano::{DESCONTOS_CONCEDIDOS, DESCONTOS_OBTIDOS, JUROS_MULTAS_PAGOS, JUROS_RECEBIDOS};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{SqliteConnection, SqlitePool};

use crate::auditoria::registrar;
use crate::auth::Usuario;
use crate::entidades::exigir_membro;
use crate::erro::{ErroApi, Resultado, data, obrigatorio};
use crate::lancamentos::{carregar_plano, gravar_lancamento};

const CONTA_BANCOS: &str = "1.1.2";
/// Contas que os eventos de baixa usam pelo código: não podem virar sintéticas.
const CONTAS_FIXAS: [&str; 4] = [DESCONTOS_OBTIDOS, JUROS_RECEBIDOS, JUROS_MULTAS_PAGOS, DESCONTOS_CONCEDIDOS];

type Criado = Resultado<(StatusCode, Json<Value>)>;

#[derive(Deserialize)]
pub struct Filtro {
    #[serde(default)]
    inativos: bool,
}

#[derive(Deserialize, Serialize)]
pub struct Alteracao {
    nome: Option<String>,
    ativo: Option<bool>,
}

fn nome_opcional(nome: &Option<String>) -> Resultado<Option<String>> {
    nome.as_deref().map(|n| obrigatorio("nome", n)).transpose()
}

fn encontrou(linhas: u64) -> Resultado<()> {
    if linhas == 0 { Err(ErroApi::NaoEncontrado) } else { Ok(()) }
}

// ---------- plano de contas ----------

pub async fn listar_contas(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Query(f): Query<Filtro>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let todas: Vec<(String, String, bool)> =
        sqlx::query_as("SELECT codigo, nome, ativo FROM contas WHERE entidade_id = ? ORDER BY codigo")
            .bind(entidade)
            .fetch_all(&db)
            .await?;
    let itens = todas
        .iter()
        .filter(|(_, _, ativo)| *ativo || f.inativos)
        .map(|(codigo, nome, ativo)| {
            let prefixo = format!("{codigo}.");
            json!({
                "codigo": codigo,
                "nome": nome,
                "natureza": Natureza::do_codigo(codigo),
                "analitica": !todas.iter().any(|(outro, _, _)| outro.starts_with(&prefixo)),
                "ativo": ativo,
            })
        })
        .collect();
    Ok(Json(Value::Array(itens)))
}

/// Valida no `Plano` e grava. A conta-pai não pode ser fixa nem já ter lançamentos,
/// porque ao ganhar subconta ela vira sintética e deixa de aceitar lançamentos.
pub(crate) async fn inserir_conta(conn: &mut SqliteConnection, entidade: i64, codigo: &str, nome: &str) -> Resultado<()> {
    let mut plano = carregar_plano(conn, entidade).await?;
    if let Some((pai, _)) = codigo.rsplit_once('.') {
        if CONTAS_FIXAS.contains(&pai) {
            return Err(ErroApi::Invalido(format!(
                "a conta {pai} é usada automaticamente pelo app e não pode ter subcontas"
            )));
        }
        let usada: Option<i64> =
            sqlx::query_scalar("SELECT 1 FROM partidas WHERE entidade_id = ? AND conta_codigo = ? LIMIT 1")
                .bind(entidade)
                .bind(pai)
                .fetch_optional(&mut *conn)
                .await?;
        if usada.is_some() {
            return Err(ErroApi::Invalido(format!(
                "a conta {pai} já tem lançamentos; crie as subcontas antes de lançar nela"
            )));
        }
    }
    plano.adicionar(codigo, nome)?;
    sqlx::query("INSERT INTO contas (entidade_id, codigo, nome) VALUES (?, ?, ?)")
        .bind(entidade)
        .bind(codigo)
        .bind(nome)
        .execute(conn)
        .await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct NovaConta {
    codigo: String,
    nome: String,
}

pub async fn criar_conta(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Json(nova): Json<NovaConta>,
) -> Criado {
    exigir_membro(&db, entidade, usuario.id).await?;
    let codigo = nova.codigo.trim();
    let nome = obrigatorio("nome", &nova.nome)?;
    let mut tx = db.begin().await?;
    inserir_conta(&mut tx, entidade, codigo, &nome).await?;
    let dados = json!({ "codigo": codigo, "nome": nome });
    registrar(&mut tx, Some(entidade), Some(usuario.id), "criar", "contas", codigo, &dados).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(dados)))
}

pub async fn alterar_conta(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, codigo)): Path<(i64, String)>,
    Json(alt): Json<Alteracao>,
) -> Resultado<StatusCode> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let nome = nome_opcional(&alt.nome)?;
    let mut tx = db.begin().await?;
    let r = sqlx::query(
        "UPDATE contas SET nome = COALESCE(?, nome), ativo = COALESCE(?, ativo) WHERE entidade_id = ? AND codigo = ?",
    )
    .bind(nome)
    .bind(alt.ativo)
    .bind(entidade)
    .bind(&codigo)
    .execute(&mut *tx)
    .await?;
    encontrou(r.rows_affected())?;
    registrar(&mut tx, Some(entidade), Some(usuario.id), "alterar", "contas", &codigo, &json!(alt)).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------- centros de custo ----------

pub async fn listar_centros(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Query(f): Query<Filtro>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let linhas: Vec<(i64, String, bool)> = sqlx::query_as(
        "SELECT id, nome, ativo FROM centros_custo WHERE entidade_id = ? AND (ativo = 1 OR ?) ORDER BY nome",
    )
    .bind(entidade)
    .bind(f.inativos)
    .fetch_all(&db)
    .await?;
    let itens = linhas.into_iter().map(|(id, nome, ativo)| json!({ "id": id, "nome": nome, "ativo": ativo }));
    Ok(Json(Value::Array(itens.collect())))
}

#[derive(Deserialize)]
pub struct NovoCentro {
    nome: String,
}

pub async fn criar_centro(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Json(novo): Json<NovoCentro>,
) -> Criado {
    exigir_membro(&db, entidade, usuario.id).await?;
    let nome = obrigatorio("nome", &novo.nome)?;
    let mut tx = db.begin().await?;
    let id = sqlx::query("INSERT INTO centros_custo (entidade_id, nome) VALUES (?, ?)")
        .bind(entidade)
        .bind(&nome)
        .execute(&mut *tx)
        .await?
        .last_insert_rowid();
    let dados = json!({ "id": id, "nome": nome });
    registrar(&mut tx, Some(entidade), Some(usuario.id), "criar", "centros_custo", id, &dados).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(dados)))
}

pub async fn alterar_centro(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, item)): Path<(i64, i64)>,
    Json(alt): Json<Alteracao>,
) -> Resultado<StatusCode> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let nome = nome_opcional(&alt.nome)?;
    let mut tx = db.begin().await?;
    let r = sqlx::query(
        "UPDATE centros_custo SET nome = COALESCE(?, nome), ativo = COALESCE(?, ativo) WHERE entidade_id = ? AND id = ?",
    )
    .bind(nome)
    .bind(alt.ativo)
    .bind(entidade)
    .bind(item)
    .execute(&mut *tx)
    .await?;
    encontrou(r.rows_affected())?;
    registrar(&mut tx, Some(entidade), Some(usuario.id), "alterar", "centros_custo", item, &json!(alt)).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------- contatos (fornecedores e clientes) ----------

#[derive(Deserialize, Serialize)]
pub struct Contato {
    nome: Option<String>,
    documento: Option<String>,
    email: Option<String>,
    telefone: Option<String>,
    chave_pix: Option<String>,
    ativo: Option<bool>,
}

type LinhaContato = (i64, String, Option<String>, Option<String>, Option<String>, Option<String>, bool);

pub async fn listar_contatos(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Query(f): Query<Filtro>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let linhas: Vec<LinhaContato> = sqlx::query_as(
        "SELECT id, nome, documento, email, telefone, chave_pix, ativo FROM contatos
         WHERE entidade_id = ? AND (ativo = 1 OR ?) ORDER BY nome",
    )
    .bind(entidade)
    .bind(f.inativos)
    .fetch_all(&db)
    .await?;
    let itens = linhas.into_iter().map(|(id, nome, documento, email, telefone, chave_pix, ativo)| {
        json!({ "id": id, "nome": nome, "documento": documento, "email": email,
                "telefone": telefone, "chave_pix": chave_pix, "ativo": ativo })
    });
    Ok(Json(Value::Array(itens.collect())))
}

pub async fn criar_contato(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Json(c): Json<Contato>,
) -> Criado {
    exigir_membro(&db, entidade, usuario.id).await?;
    let nome = obrigatorio("nome", c.nome.as_deref().unwrap_or_default())?;
    let mut tx = db.begin().await?;
    let id = sqlx::query(
        "INSERT INTO contatos (entidade_id, nome, documento, email, telefone, chave_pix) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(entidade)
    .bind(&nome)
    .bind(&c.documento)
    .bind(&c.email)
    .bind(&c.telefone)
    .bind(&c.chave_pix)
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();
    let dados = json!({ "id": id, "nome": nome, "documento": c.documento, "email": c.email,
                        "telefone": c.telefone, "chave_pix": c.chave_pix });
    registrar(&mut tx, Some(entidade), Some(usuario.id), "criar", "contatos", id, &dados).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(dados)))
}

/// Campo ausente fica como está. shortcut: não dá para limpar um campo opcional (só trocar), resolver na tela de edição da Fase 4 se fizer falta.
pub async fn alterar_contato(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, item)): Path<(i64, i64)>,
    Json(c): Json<Contato>,
) -> Resultado<StatusCode> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let nome = nome_opcional(&c.nome)?;
    let mut tx = db.begin().await?;
    let r = sqlx::query(
        "UPDATE contatos SET nome = COALESCE(?, nome), documento = COALESCE(?, documento),
         email = COALESCE(?, email), telefone = COALESCE(?, telefone),
         chave_pix = COALESCE(?, chave_pix), ativo = COALESCE(?, ativo)
         WHERE entidade_id = ? AND id = ?",
    )
    .bind(nome)
    .bind(&c.documento)
    .bind(&c.email)
    .bind(&c.telefone)
    .bind(&c.chave_pix)
    .bind(c.ativo)
    .bind(entidade)
    .bind(item)
    .execute(&mut *tx)
    .await?;
    encontrou(r.rows_affected())?;
    registrar(&mut tx, Some(entidade), Some(usuario.id), "alterar", "contatos", item, &json!(c)).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------- contas bancárias (cada uma vira subconta de 1.1.2) ----------

#[derive(Deserialize)]
pub struct NovoBanco {
    pub(crate) nome: String,
    pub(crate) banco: Option<String>,
    pub(crate) agencia: Option<String>,
    pub(crate) numero: Option<String>,
}

type LinhaBanco = (i64, String, Option<String>, Option<String>, Option<String>, String, bool, Option<i64>);

pub async fn listar_bancos(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Query(f): Query<Filtro>,
) -> Resultado<Json<Value>> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let linhas: Vec<LinhaBanco> = sqlx::query_as(
        "SELECT id, nome, banco, agencia, numero, conta_codigo, ativo, saldo_abertura_lancamento_id FROM contas_bancarias
         WHERE entidade_id = ? AND (ativo = 1 OR ?) ORDER BY nome",
    )
    .bind(entidade)
    .bind(f.inativos)
    .fetch_all(&db)
    .await?;
    let itens = linhas.into_iter().map(|(id, nome, banco, agencia, numero, conta_codigo, ativo, abertura)| {
        json!({ "id": id, "nome": nome, "banco": banco, "agencia": agencia, "numero": numero,
                "conta_codigo": conta_codigo, "ativo": ativo, "saldo_abertura_lancamento_id": abertura })
    });
    Ok(Json(Value::Array(itens.collect())))
}

pub async fn criar_banco(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path(entidade): Path<i64>,
    Json(novo): Json<NovoBanco>,
) -> Criado {
    exigir_membro(&db, entidade, usuario.id).await?;
    let mut tx = db.begin().await?;
    let dados = inserir_banco(&mut tx, entidade, usuario.id, &novo).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(dados)))
}

/// Conta bancária com a sua subconta em 1.1.2; devolve o que a rota devolve.
pub(crate) async fn inserir_banco(
    tx: &mut SqliteConnection,
    entidade: i64,
    usuario: i64,
    novo: &NovoBanco,
) -> Resultado<Value> {
    let nome = obrigatorio("nome", &novo.nome)?;
    let filhas: Vec<String> =
        sqlx::query_scalar("SELECT codigo FROM contas WHERE entidade_id = ? AND codigo LIKE '1.1.2.%'")
            .bind(entidade)
            .fetch_all(&mut *tx)
            .await?;
    let ultimo = filhas
        .iter()
        .filter_map(|c| c.strip_prefix("1.1.2.")?.parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    let codigo = format!("{CONTA_BANCOS}.{:03}", ultimo + 1);
    inserir_conta(&mut *tx, entidade, &codigo, &nome).await?;
    let id = sqlx::query(
        "INSERT INTO contas_bancarias (entidade_id, nome, banco, agencia, numero, conta_codigo)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(entidade)
    .bind(&nome)
    .bind(&novo.banco)
    .bind(&novo.agencia)
    .bind(&novo.numero)
    .bind(&codigo)
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();
    let dados = json!({ "id": id, "nome": nome, "banco": novo.banco, "agencia": novo.agencia,
                        "numero": novo.numero, "conta_codigo": codigo });
    registrar(&mut *tx, Some(entidade), Some(usuario), "criar", "contas_bancarias", id, &dados).await?;
    Ok(dados)
}

/// Nome e situação andam junto com a subconta contábil do banco.
pub async fn alterar_banco(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, item)): Path<(i64, i64)>,
    Json(alt): Json<Alteracao>,
) -> Resultado<StatusCode> {
    exigir_membro(&db, entidade, usuario.id).await?;
    let nome = nome_opcional(&alt.nome)?;
    let mut tx = db.begin().await?;
    let r = sqlx::query(
        "UPDATE contas_bancarias SET nome = COALESCE(?, nome), ativo = COALESCE(?, ativo)
         WHERE entidade_id = ? AND id = ?",
    )
    .bind(&nome)
    .bind(alt.ativo)
    .bind(entidade)
    .bind(item)
    .execute(&mut *tx)
    .await?;
    encontrou(r.rows_affected())?;
    sqlx::query(
        "UPDATE contas SET nome = COALESCE(?, nome), ativo = COALESCE(?, ativo)
         WHERE entidade_id = ? AND codigo = (SELECT conta_codigo FROM contas_bancarias WHERE id = ?)",
    )
    .bind(&nome)
    .bind(alt.ativo)
    .bind(entidade)
    .bind(item)
    .execute(&mut *tx)
    .await?;
    registrar(&mut tx, Some(entidade), Some(usuario.id), "alterar", "contas_bancarias", item, &json!(alt)).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct SaldoAbertura {
    data: String,
    valor: i64,
}

/// Quanto já havia no banco antes de começar a usar o app: D banco / C 3.1 Patrimônio
/// (inverso se negativo, como cheque especial).
/// shortcut: saldo de abertura errado não se corrige por aqui; corrigir com lançamento avulso
/// na conciliação até haver estorno genérico de lançamento.
pub async fn saldo_abertura(
    State(db): State<SqlitePool>,
    usuario: Usuario,
    Path((entidade, item)): Path<(i64, i64)>,
    Json(s): Json<SaldoAbertura>,
) -> Criado {
    exigir_membro(&db, entidade, usuario.id).await?;
    let dia = data("data", &s.data)?;
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;
    let dados = gravar_saldo_abertura(&mut tx, entidade, usuario.id, item, dia, s.valor).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(dados)))
}

/// Lança o saldo inicial do banco `item` contra o patrimônio (3.1), antes de todo movimento dele.
pub(crate) async fn gravar_saldo_abertura(
    tx: &mut SqliteConnection,
    entidade: i64,
    usuario: i64,
    item: i64,
    dia: time::Date,
    valor: i64,
) -> Resultado<Value> {
    if valor == 0 {
        return Err(ErroApi::Invalido("informe um saldo diferente de zero".into()));
    }
    let (nome, conta, abertura): (String, String, Option<i64>) = sqlx::query_as(
        "SELECT nome, conta_codigo, saldo_abertura_lancamento_id FROM contas_bancarias WHERE entidade_id = ? AND id = ?",
    )
    .bind(entidade)
    .bind(item)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ErroApi::NaoEncontrado)?;
    if abertura.is_some() {
        return Err(ErroApi::Conflito("esta conta já tem saldo de abertura".into()));
    }
    let movimento_antes: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM partidas p JOIN lancamentos l ON l.id = p.lancamento_id
         WHERE p.entidade_id = ? AND p.conta_codigo = ? AND l.data <= ? LIMIT 1",
    )
    .bind(entidade)
    .bind(&conta)
    .bind(dia.to_string())
    .fetch_optional(&mut *tx)
    .await?;
    if movimento_antes.is_some() {
        return Err(ErroApi::Conflito(
            "o saldo de abertura tem de ser anterior a todo movimento desta conta; escolha uma data mais antiga".into(),
        ));
    }
    let v = Centavos(valor.abs());
    let partidas = if valor > 0 {
        vec![Partida::debito(&conta, v), Partida::credito("3.1", v)]
    } else {
        vec![Partida::debito("3.1", v), Partida::credito(&conta, v)]
    };
    let plano = carregar_plano(&mut *tx, entidade).await?;
    let l = Lancamento::novo(&plano, dia, format!("Saldo de abertura: {nome}"), partidas)?;
    let lid = gravar_lancamento(&mut *tx, entidade, usuario, &l).await?;
    sqlx::query("UPDATE contas_bancarias SET saldo_abertura_lancamento_id = ? WHERE id = ?")
        .bind(lid)
        .bind(item)
        .execute(&mut *tx)
        .await?;
    let dados = json!({ "data": dia.to_string(), "valor": valor, "lancamento_id": lid });
    registrar(&mut *tx, Some(entidade), Some(usuario), "saldo_abertura", "contas_bancarias", item, &dados).await?;
    Ok(dados)
}
