use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

#[derive(Debug)]
pub enum AppError {
    Database(sqlx::Error),
    Migration(sqlx::migrate::MigrateError),
    NotFound,
    MissingAuthorization,
    InternalServerError,
    UserDoesNotExist,
    UserAlreadyExists,
    InvalidCredentials,
    Conflict,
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
            AppError::MissingAuthorization => {
                (StatusCode::UNAUTHORIZED, "Header de autorização ausente").into_response()
            }
            AppError::InternalServerError => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Erro interno do servidor",
            )
                .into_response(),
            AppError::UserDoesNotExist => {
                (StatusCode::NOT_FOUND, "Usuário não encontrado").into_response()
            }
            AppError::UserAlreadyExists => {
                (StatusCode::CONFLICT, "Usuário já existe").into_response()
            }
            AppError::InvalidCredentials => {
                (StatusCode::UNAUTHORIZED, "Credenciais inválidas").into_response()
            }
            AppError::Conflict => (StatusCode::CONFLICT, "Recurso em uso").into_response(),
        }
    }
}

impl From<sqlx::Error> for AppError {
    fn from(value: sqlx::Error) -> Self {
        if value
            .as_database_error()
            .is_some_and(|err| err.is_foreign_key_violation())
        {
            AppError::Conflict
        } else {
            AppError::Database(value)
        }
    }
}

impl From<sqlx::migrate::MigrateError> for AppError {
    fn from(value: sqlx::migrate::MigrateError) -> Self {
        AppError::Migration(value)
    }
}

impl From<askama::Error> for AppError {
    fn from(_value: askama::Error) -> Self {
        AppError::InternalServerError
    }
}
