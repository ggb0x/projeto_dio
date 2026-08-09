# AGENTS.md

Rust API (axum 0.8 + sqlx 0.9 + PostgreSQL, edition 2024) with CRUD for "assets".

## Setup & run

- Postgres 16 in Docker, container `invest-postgres`, db `invest_db`, user/pass `postgres`/`postgres`, port 5432.
  - Start: `docker start invest-postgres`; recreate: `wsl docker run -d --name invest-postgres -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=invest_db -p 5432:5432 -v invest_pgdata:/var/lib/postgresql/data postgres:16-alpine` (also in `docker.ps1`).
- `.env` with `DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432/invest_db` is gitignored — a fresh clone must recreate it before building.
  - **Gotcha importante**: Use sempre `127.0.0.1` em vez de `localhost`. O driver de postgres/sqlx tenta resolver `localhost` para IPv6 (`[::1]:5432`), o que causa timeout/latência extrema via WSL2 relay (aumentando o tempo de teste de ~0.3s para ~127s).
- `cargo build` requires Postgres up: the `query_as!`/`query!` macros in `src/repository.rs` are compile-time checked against the live DB. Offline mode available via `cargo sqlx prepare` (generates `.sqlx/` cache).
  - `.sqlx/` is **versioned** (committed): a fresh clone compiles offline out of the box.
  - Offline build: `$env:SQLX_OFFLINE="true"; cargo build` (uses `.sqlx/` instead of live DB).
  - Regenerate cache after query changes: `cargo sqlx prepare` (requires Postgres up).
- `cargo run`: applies pending migrations via `sqlx::migrate!` (main.rs:26) and serves on `127.0.0.1:3000`.

## Architecture

- `src/main.rs` — bootstrap, router, `/` hello; design decisions in comment block (lines 15-22).
- `src/app.rs` — `AppState { db: PgPool }` + `connect()`.
- `src/repository.rs` — `Repository { db: PgPool }` with CRUD methods + `FromRequestParts<AppState>` extractor. `From<PgPool>` impl behind `#[cfg(test)]`.
- `src/assets.rs` — CRUD handlers (private fns) + `routes()` returning `Router<AppState>`.
- `src/auth.rs` — `Admin` extractor (`FromRequestParts<AppState>`) validating `Authorization` header against `ADMIN_SECRET_KEY` const.
- `src/erros.rs` — `AppError` enum with `IntoResponse` + `From<sqlx::Error>` + `From<MigrateError>`.
- `src/models.rs` — `Asset` (Serialize, FromRow) + `AssetPayload` (Deserialize).
- Routes: `GET/POST /assets`, `GET/PUT/DELETE /assets/{id}` (axum 0.8 syntax: `{id}`, not `:id`).
- `DECIMAL` columns map to `bigdecimal::BigDecimal`.
- Migrations in `migrations/`; don't edit applied ones (sqlx checksum mismatch) — add new `migrations/<timestamp>_*.{up,down}.sql`.

## Tests

- 3 `#[sqlx::test]` fns (1 per module), each getting its own temporary DB from sqlx's test harness.
  - `repository::tests::test_crud_assets` — full CRUD cycle at repository level, pure asserts.
  - `assets::tests::test_handlers_assets` — handlers called directly (bypassing HTTP); happy paths validated with `insta::assert_json_snapshot!` (named: `create`, `list`, `update`), error paths with `matches!(err, AppError::*)`.
  - `auth::tests::test_extractor_admin` — `Admin::from_request_parts` with correct/wrong/missing header.
- **Trade-off**: grouped tests (3 DBs instead of 12) + `127.0.0.1` reduzem o tempo de execução da suíte de ~127s para **~0.32s**.
- Run: `$env:DATABASE_URL="postgres://postgres:postgres@127.0.0.1:5432/invest_db"; $env:INSTA_UPDATE="always"; cargo test` (Windows/PowerShell). Requires Postgres up.
- Snapshots in `src/snapshots/` (insta), versioned. Workflow: plain `cargo test` fails on drift (`.snap.new`), then `cargo insta review`/`accept`/`reject` (needs `cargo install cargo-insta`; run in PowerShell with Windows cargo). `INSTA_UPDATE=always` only for regenerating baselines.
- `dev-dependencies`: `insta` (features: `json`).

## Conventions & gotchas

- **IPv6 / WSL2 Relay**: Usar `127.0.0.1` no `DATABASE_URL` (não `localhost`). Resolução de `localhost` para IPv6 (`[::1]`) falha ou gera lag massivo no relay do Docker WSL2.
- Comments and log messages are in Portuguese; error bodies are plain text, not JSON.
- `user_assets` FKs are `ON DELETE RESTRICT`: deleting an asset referenced there raises an FK violation that currently lands in `AppError::Database` → 500.
- Open design decisions (comment in main.rs:15-22, do not "fix" silently):
  - (1) resolvida — `AssetPayload` para payload de escrita (distinto de `Asset`)
  - (2) resolvida — header `Authorization`; ausente → 401 (`MissingAuthorization`), errado → 403 (`Unauthorized`); a variante é o erro semântico, o status HTTP vive em erros.rs
  - (3) pendente — FK violation → variante `Conflict` (409) vs 500 (hoje cai em `Database` → 500)
  - (4) mantido — `Admin`: extractor simples com const `ADMIN_SECRET_KEY` — trocar por JWT/session depois
  - (5) resolvida — DELETE retorna 204 `NO_CONTENT`
- `CONTEXT.md` holds session/environment context — read it for non-repo operational notes.

