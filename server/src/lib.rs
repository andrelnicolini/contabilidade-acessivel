//! API do Contabilidade Acessível: login, entidades, cadastros e auditoria
//! sobre um único arquivo SQLite. Só o servidor abre o banco.

pub mod auditoria;
mod auth;
mod cadastros;
mod entidades;
pub mod erro;
mod extrato;
pub mod lancamentos;
mod migracao;
mod relatorios;
mod titulos;

use std::str::FromStr;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{get, patch, post},
};
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

/// Abre (ou cria) o banco e aplica as migrações pendentes.
pub async fn conectar(url: &str) -> Result<SqlitePool, sqlx::Error> {
    let opcoes = SqliteConnectOptions::from_str(url)?
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal);
    // banco em memória existe só dentro de uma conexão: nunca a fechar
    let em_memoria = url.contains(":memory:");
    let pool = SqlitePoolOptions::new()
        .max_connections(if em_memoria { 1 } else { 5 })
        .idle_timeout(None)
        .max_lifetime(None)
        .connect_with(opcoes)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

/// Extrato e backup chegam inteiros no corpo; o padrão do Axum (2 MB) é pouco para um ano de extrato.
const ARQUIVO_MAXIMO: usize = 10 * 1024 * 1024;

async fn saude() -> String {
    format!("ok (v{})", env!("CARGO_PKG_VERSION"))
}

pub fn app(db: SqlitePool) -> Router {
    use cadastros as c;
    Router::new()
        .route("/health", get(saude))
        .route("/usuarios", post(auth::criar_usuario))
        .route("/sessao", post(auth::entrar).delete(auth::sair))
        .route("/entidades", get(entidades::listar).post(entidades::criar))
        .route("/entidades/{id}/membros", post(entidades::incluir_membro))
        .route("/entidades/{id}/contas", get(c::listar_contas).post(c::criar_conta))
        .route("/entidades/{id}/contas/{codigo}", patch(c::alterar_conta))
        .route("/entidades/{id}/centros-custo", get(c::listar_centros).post(c::criar_centro))
        .route("/entidades/{id}/centros-custo/{item}", patch(c::alterar_centro))
        .route("/entidades/{id}/contatos", get(c::listar_contatos).post(c::criar_contato))
        .route("/entidades/{id}/contatos/{item}", patch(c::alterar_contato))
        .route("/entidades/{id}/contas-bancarias", get(c::listar_bancos).post(c::criar_banco))
        .route("/entidades/{id}/contas-bancarias/{item}", patch(c::alterar_banco))
        .route("/entidades/{id}/auditoria", get(auditoria::listar))
        .route("/entidades/{id}/titulos", get(titulos::listar).post(titulos::criar))
        .route("/entidades/{id}/titulos/{item}", get(titulos::detalhar).patch(titulos::ajustar))
        .route("/entidades/{id}/titulos/{item}/cancelamento", post(titulos::cancelar))
        .route("/entidades/{id}/titulos/{item}/encargos", get(titulos::encargos))
        .route("/entidades/{id}/titulos/{item}/baixas", post(titulos::baixar))
        .route("/entidades/{id}/baixas/{item}/estorno", post(titulos::estornar_baixa))
        .route("/entidades/{id}/lancamentos/{item}", get(relatorios::lancamento))
        .route("/entidades/{id}/razao", get(relatorios::razao))
        .route("/entidades/{id}/balancete", get(relatorios::balancete))
        .route("/entidades/{id}/aging", get(relatorios::aging))
        .route("/entidades/{id}/dre", get(relatorios::dre))
        .route("/entidades/{id}/fluxo-caixa", get(relatorios::fluxo_caixa))
        .route("/entidades/{id}/resumo", get(relatorios::resumo))
        .route("/entidades/{id}/contas-bancarias/{item}/saldo-abertura", post(c::saldo_abertura))
        .route(
            "/entidades/{id}/contas-bancarias/{item}/extrato",
            get(extrato::listar).post(extrato::importar).layer(DefaultBodyLimit::max(ARQUIVO_MAXIMO)),
        )
        .route("/entidades/{id}/extrato/previa", post(extrato::previa).layer(DefaultBodyLimit::max(ARQUIVO_MAXIMO)))
        .route("/entidades/{id}/extrato/{item}/conciliacao", post(extrato::conciliar))
        .route("/entidades/{id}/extrato/{item}/desfazer", post(extrato::desfazer))
        .route("/entidades/{id}/importacao-antiga", post(migracao::importar).layer(DefaultBodyLimit::max(ARQUIVO_MAXIMO)))
        .with_state(db)
}
