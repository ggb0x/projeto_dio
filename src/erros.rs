use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

#[derive(Debug)]
pub enum AppError {
    Database(sqlx::Error),
    Migration(sqlx::migrate::MigrateError),
    NotFound,
    Unauthorized,
    MissingAuthorization,
    #[allow(dead_code)] // TODO: usar em handlers futuros (ex.: fallback genérico)
    InternalServerError,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self {
            AppError::Database(e) => {
                (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
            }
            AppError::Migration(e) => {
                (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response()
            }
            AppError::NotFound => (StatusCode::NOT_FOUND, "Recurso não encontrado").into_response(),
            AppError::Unauthorized => (StatusCode::FORBIDDEN, "Não autorizado").into_response(),
            AppError::MissingAuthorization => {
                (StatusCode::UNAUTHORIZED, "Header de autorização ausente").into_response()
            }
            AppError::InternalServerError => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Erro interno do servidor",
            )
                .into_response(),
        }
    }
}

impl From<sqlx::Error> for AppError {
    fn from(value: sqlx::Error) -> Self {
        AppError::Database(value)
    }
}

impl From<sqlx::migrate::MigrateError> for AppError {
    fn from(value: sqlx::migrate::MigrateError) -> Self {
        AppError::Migration(value)
    }
}
