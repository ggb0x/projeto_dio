use axum::{Router, routing::get};
use tracing::info;

use crate::app::AppState;
use crate::erros::AppError;

mod app;
mod assets;
mod auth;
mod erros;
mod models;
mod repository;

/*
 Decisões de design (não "corrigir" silenciosamente):
 (1) resolvida — `AssetPayload` para payload de escrita (distinto de `Asset`)
 (2) resolvida — autenticação via cookie `token` (JWT HS256): ausente → 401 (`MissingAuthorization`), inválido → 401 (`InvalidCredentials`); header `Authorization` removido com o `Admin`
 (3) pendente — FK violation: variante `Conflict` (409) vs 500 (decidir junto do user_assets)
 (4) resolvida — `Admin` (header `Authorization` + const) removido; hoje `AuthenticatedUser`: extractor do JWT no cookie `token` (auth.rs)
 (5) resolvida — DELETE retorna 204 `NO_CONTENT`
*/

#[tokio::main]
async fn main() -> Result<(), AppError> {
    tracing_subscriber::fmt().init();
    info!("Iniciando aplicação");

    let app_state = AppState::connect().await?;
    sqlx::migrate!("./migrations").run(&app_state.db).await?;

    let router: Router = Router::new()
        .route("/", get(hello_world))
        .merge(assets::routes())
        .merge(auth::routes())
        .with_state(app_state); // IMPORTANTE: o estado é global para a aplicação e derivado para todas as rotas apenas com isso.

    info!("Aplicação iniciada");

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000")
        .await
        .unwrap();
    axum::serve(listener, router).await.unwrap();

    Ok(())
}

async fn hello_world() -> &'static str {
    "Hello, World!"
}
