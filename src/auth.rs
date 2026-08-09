use crate::app::AppState;
use crate::erros::AppError;
use axum::{extract::FromRequestParts, http::header::AUTHORIZATION};

const ADMIN_SECRET_KEY: &str = "im-the-admin";

#[derive(Debug)]
pub struct Admin;

impl FromRequestParts<AppState> for Admin {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let value = parts.headers.get(AUTHORIZATION);

        match value {
            Some(value) if value == ADMIN_SECRET_KEY => Ok(Admin),
            Some(_) => Err(AppError::Unauthorized),
            None => Err(AppError::MissingAuthorization),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Request;
    use sqlx::PgPool;

    fn parts_com_header(valor: Option<&str>) -> axum::http::request::Parts {
        let mut builder = Request::builder();
        if let Some(v) = valor {
            builder = builder.header(AUTHORIZATION, v);
        }
        let (parts, _) = builder.body(()).unwrap().into_parts();
        parts
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_extractor_admin(db: PgPool) {
        let state = AppState { db };

        // header correto → Ok
        let mut parts = parts_com_header(Some(ADMIN_SECRET_KEY));
        assert!(Admin::from_request_parts(&mut parts, &state).await.is_ok());

        // header errado → Unauthorized
        let mut parts = parts_com_header(Some("senha-errada"));
        let err = Admin::from_request_parts(&mut parts, &state)
            .await
            .expect_err("deve falhar");
        assert!(matches!(err, AppError::Unauthorized));

        // sem header → MissingAuthorization
        let mut parts = parts_com_header(None);
        let err = Admin::from_request_parts(&mut parts, &state)
            .await
            .expect_err("deve falhar");
        assert!(matches!(err, AppError::MissingAuthorization));
    }
}
