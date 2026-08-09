use axum::{Router, routing::get};
use tracing::info;

use crate::app::AppState;
use crate::assets::routes;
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
 (2) resolvida — header `Authorization`; ausente → 401 (`MissingAuthorization`), errado → 403 (`Unauthorized`)
 (3) pendente — FK violation: variante `Conflict` (409) vs 500 (decidir junto do user_assets)
 (4) mantido — `Admin`: extractor simples com const `ADMIN_SECRET_KEY` (auth.rs) — trocar por JWT/session depois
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
        .merge(routes())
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
