use crate::erros::AppError;
use crate::models::UserPayload;
use crate::{app::AppState, repository::Repository};
use std::convert::Infallible;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect};
use axum::routing::post;
use axum::{Json, Router, extract::FromRequestParts};
use axum_extra::extract::CookieJar;
use axum_extra::extract::cookie::{Cookie, SameSite};
use jwt_simple::prelude::{HS256Key, Claims, Duration as JwtDuration};
use jwt_simple::algorithms::MACLike;
use password_auth::{self, VerifyError};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

//-----------------------------------------------------------------------------------------------------

const SECRET_KEY: &[u8] = b"im-so-secret";
pub struct UnauthenticatedUser {
    username: String,
    password: String,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct AuthenticatedUser {
    username: String,
    user_id: i32,
}

impl AuthenticatedUser {
    pub fn id(&self) -> i32 {
        self.user_id
    }

    pub fn username(&self) -> &str {
        &self.username
    }
}

#[derive(Serialize, Deserialize)]
pub struct UserClaims {
    pub user_id: i32,
    pub username: String,
}

impl From<AuthenticatedUser> for UserClaims {
    fn from(user: AuthenticatedUser) -> Self {
        UserClaims {
            user_id: user.user_id,
            username: user.username,
        }
    }
}

impl UnauthenticatedUser {
    pub fn new(username: &str, password: &str) -> Self {
        Self {
            username: username.to_string(),
            password: password.to_string(),
        }
    }

    pub async fn authenticate(&self, repo: &Repository) -> Result<AuthenticatedUser, AppError> {
        let user = match repo.find_user_by_username(&self.username).await? {
            Some(user) => user,
            None => return Err(AppError::UserDoesNotExist),
        };

        match password_auth::verify_password(&self.password, &user.password_hash) {
            Ok(_) => Ok(AuthenticatedUser {
                username: user.username,
                user_id: user.user_id,
            }),
            Err(VerifyError::PasswordInvalid) => Err(AppError::InvalidCredentials),
            Err(VerifyError::Parse(_)) => {
                panic!("Erro ao fazer parse da hash")
            }
        }
    }

    pub async fn register(&self, repo: &Repository) -> Result<AuthenticatedUser, AppError> {
        let password_hash = password_auth::generate_hash(&self.password);
        match repo.create_user(&self.username, &password_hash).await {
            Ok(record) => Ok(AuthenticatedUser::new(record.user_id, record.username)),
            Err(e)
                if e.as_database_error()
                    .is_some_and(|err| err.is_unique_violation()) =>
            {
                Err(AppError::UserAlreadyExists)
            }
            Err(e) => Err(e.into()),
        }
    }
}

impl AuthenticatedUser {
    pub fn new(user_id: i32, username: String) -> Self {
        Self { user_id, username }
    }

    pub fn auth_token(&self) -> Result<String, AppError> {
        let key = HS256Key::from_bytes(SECRET_KEY);
        let custom_claims = UserClaims::from(self.clone());
        let claims = Claims::with_custom_claims(custom_claims, JwtDuration::from_mins(10));
        key.authenticate(claims)
            .map_err(|_| AppError::InternalServerError)
    }

    pub fn from_auth_token(token: &str) -> Result<Self, AppError> {
        let key = HS256Key::from_bytes(SECRET_KEY);
        let claims = key
            .verify_token::<UserClaims>(token, None)
            .map_err(|_| AppError::InvalidCredentials)?;
        Ok(AuthenticatedUser {
            user_id: claims.custom.user_id,
            username: claims.custom.username,
        })
    }
}

impl FromRequestParts<AppState> for AuthenticatedUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let jar = CookieJar::from_headers(&parts.headers);

        match jar.get("token") {
            Some(cookie) => Self::from_auth_token(cookie.value()),
            None => Err(AppError::MissingAuthorization),
        }
    }
}

impl FromRequestParts<AppState> for Option<AuthenticatedUser> {
    type Rejection = Infallible;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(AuthenticatedUser::from_request_parts(parts, state)
            .await
            .ok())
    }
}

pub async fn register(
    repo: Repository,
    jar: CookieJar,
    Json(payload): Json<UserPayload>,
) -> Result<(StatusCode, CookieJar, Json<AuthenticatedUser>), AppError> {
    let unauthenticated = UnauthenticatedUser::new(&payload.username, &payload.password);
    let authenticated = unauthenticated.register(&repo).await?;
    let token = authenticated.auth_token()?;

    let cookie = Cookie::build(("token", token))
        .http_only(true)
        .same_site(SameSite::Lax)
        .build();

    Ok((StatusCode::CREATED, jar.add(cookie), Json(authenticated)))
}

pub async fn login(
    repo: Repository,
    jar: CookieJar,
    Json(payload): Json<UserPayload>,
) -> Result<(CookieJar, Json<AuthenticatedUser>), AppError> {
    let unauthenticated = UnauthenticatedUser::new(&payload.username, &payload.password);
    let authenticated = unauthenticated.authenticate(&repo).await?;
    let token = authenticated.auth_token()?;

    let cookie = Cookie::build(("token", token))
        .http_only(true)
        .same_site(SameSite::Lax)
        .build();

    Ok((jar.add(cookie), Json(authenticated)))
}

pub async fn logout(jar: CookieJar) -> (CookieJar, Redirect) {
    let cookie = Cookie::build(("token", ""))
        .path("/")
        .http_only(true)
        .max_age(Duration::seconds(0))
        .expires(time::OffsetDateTime::UNIX_EPOCH)
        .build();
    (jar.remove(cookie), Redirect::to("/login"))
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        .route("/auth/logout", post(logout))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{Request, header::COOKIE};
    use sqlx::postgres::{PgPool, PgPoolOptions};

    fn payload(username: &str, password: &str) -> UserPayload {
        UserPayload {
            username: username.into(),
            password: password.into(),
        }
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_auth_handlers(db: PgPool) {
        // register ok → 201 + token no cookie
        let (status, jar, Json(user)) = register(
            Repository::from(db.clone()),
            CookieJar::new(),
            Json(payload("alice", "senha123")),
        )
        .await
        .expect("registra");
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(user.username, "alice");
        assert!(jar.get("token").is_some());

        // register duplicado → UserAlreadyExists
        let err = register(
            Repository::from(db.clone()),
            CookieJar::new(),
            Json(payload("alice", "outra")),
        )
        .await
        .expect_err("deve falhar");
        assert!(matches!(err, AppError::UserAlreadyExists));

        // login ok → token no cookie
        let (jar, Json(user)) = login(
            Repository::from(db.clone()),
            CookieJar::new(),
            Json(payload("alice", "senha123")),
        )
        .await
        .expect("loga");
        assert_eq!(user.username, "alice");
        assert!(jar.get("token").is_some());

        // login senha errada → InvalidCredentials
        let err = login(
            Repository::from(db.clone()),
            CookieJar::new(),
            Json(payload("alice", "senha-errada")),
        )
        .await
        .expect_err("deve falhar");
        assert!(matches!(err, AppError::InvalidCredentials));

        // login usuário inexistente → UserDoesNotExist
        let err = login(
            Repository::from(db),
            CookieJar::new(),
            Json(payload("bob", "senha123")),
        )
        .await
        .expect_err("deve falhar");
        assert!(matches!(err, AppError::UserDoesNotExist));
    }

    fn parts_com_cookie(valor: Option<&str>) -> axum::http::request::Parts {
        let mut builder = Request::builder();
        if let Some(v) = valor {
            builder = builder.header(COOKIE, format!("token={v}"));
        }
        let (parts, _) = builder.body(()).unwrap().into_parts();
        parts
    }

    #[tokio::test]
    async fn test_extractor_authenticated_user() {
        let state = AppState {
            db: PgPoolOptions::new()
                .max_connections(1)
                .connect_lazy("postgres://postgres:postgres@127.0.0.1:5432/invest_db")
                .expect("pool"),
        };

        // sem cookie → MissingAuthorization
        let mut parts = parts_com_cookie(None);
        let err = AuthenticatedUser::from_request_parts(&mut parts, &state)
            .await
            .expect_err("deve falhar");
        assert!(matches!(err, AppError::MissingAuthorization));

        // cookie inválido → InvalidCredentials
        let mut parts = parts_com_cookie(Some("token-invalido"));
        let err = AuthenticatedUser::from_request_parts(&mut parts, &state)
            .await
            .expect_err("deve falhar");
        assert!(matches!(err, AppError::InvalidCredentials));

        // cookie válido → Ok
        let token = AuthenticatedUser::new(1, "alice".to_string())
            .auth_token()
            .expect("gera token");
        let mut parts = parts_com_cookie(Some(&token));
        let decoded = AuthenticatedUser::from_request_parts(&mut parts, &state)
            .await
            .expect("extrai");
        assert_eq!(decoded.user_id, 1);
        assert_eq!(decoded.username, "alice");
    }

    #[test]
    fn test_token_roundtrip() {
        let user = AuthenticatedUser::new(42, "alice".to_string());

        let token = user.auth_token().expect("gera token");
        let decoded = AuthenticatedUser::from_auth_token(&token).expect("valida token");

        assert_eq!(decoded.user_id, 42);
        assert_eq!(decoded.username, "alice");
    }
}
