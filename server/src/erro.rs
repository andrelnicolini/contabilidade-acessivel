use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use contabil::ErroContabil;
use serde_json::json;

/// Erro devolvido pela API como `{"erro": "mensagem em português"}`.
#[derive(Debug)]
pub enum ErroApi {
    NaoAutenticado,
    /// Também usado para entidade de que o usuário não é membro: não revela que existe.
    NaoEncontrado,
    Conflito(String),
    Invalido(String),
    Interno,
}

pub type Resultado<T> = Result<T, ErroApi>;

impl IntoResponse for ErroApi {
    fn into_response(self) -> Response {
        let (status, mensagem) = match self {
            Self::NaoAutenticado => (StatusCode::UNAUTHORIZED, "faça login para continuar".into()),
            Self::NaoEncontrado => (StatusCode::NOT_FOUND, "não encontrado".into()),
            Self::Conflito(m) => (StatusCode::CONFLICT, m),
            Self::Invalido(m) => (StatusCode::UNPROCESSABLE_ENTITY, m),
            Self::Interno => (StatusCode::INTERNAL_SERVER_ERROR, "erro interno; tente de novo".into()),
        };
        (status, Json(json!({ "erro": mensagem }))).into_response()
    }
}

impl From<ErroContabil> for ErroApi {
    fn from(e: ErroContabil) -> Self {
        Self::Invalido(e.to_string())
    }
}

impl From<sqlx::Error> for ErroApi {
    fn from(e: sqlx::Error) -> Self {
        if let Some(db) = e.as_database_error() {
            if db.is_unique_violation() {
                return Self::Conflito("já existe um cadastro com esses dados".into());
            }
            if db.is_foreign_key_violation() {
                return Self::Invalido("referência a um cadastro que não existe".into());
            }
        }
        eprintln!("erro de banco: {e}");
        Self::Interno
    }
}

/// Texto obrigatório, sem espaços nas pontas.
pub fn obrigatorio(campo: &str, valor: &str) -> Resultado<String> {
    let valor = valor.trim();
    if valor.is_empty() {
        return Err(ErroApi::Invalido(format!("preencha o campo {campo}")));
    }
    Ok(valor.to_string())
}

/// Data no formato AAAA-MM-DD, como o app manda e o banco guarda.
pub fn data(campo: &str, texto: &str) -> Resultado<time::Date> {
    time::Date::parse(texto.trim(), time::macros::format_description!("[year]-[month]-[day]"))
        .map_err(|_| ErroApi::Invalido(format!("data inválida em {campo}: use AAAA-MM-DD")))
}

/// shortcut: fuso fixo de Brasília (UTC-3), trocar por fuso da entidade se houver usuário em outro fuso.
pub fn hoje() -> time::Date {
    let brasilia = time::UtcOffset::from_hms(-3, 0, 0).expect("fuso válido");
    time::OffsetDateTime::now_utc().to_offset(brasilia).date()
}
