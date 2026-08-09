# Carteira de Investimentos — Rust API

API em **Rust (axum 0.8 + sqlx 0.9 + PostgreSQL)** para gerenciamento de uma carteira de investimentos com autenticação JWT via cookie e interface web (askama templates).

## Stack

| Tecnologia | Versão | Uso |
|---|---|---|
| **Rust** | edition 2024 | Linguagem |
| **axum** | 0.8 | Framework web |
| **sqlx** | 0.9 | ORM/Query builder (compile-time checked) |
| **askama** | 0.16 | Templates HTML (SSR) |
| **bigdecimal** | 0.4 | Tipos `DECIMAL` do Postgres |
| **jwt-simple** | 0.13 | JWT HS256 |
| **password-auth** | 1.0 | Hash e verificação de senhas |
| **tokio** | 1.53 | Runtime async |
| **tracing** | 0.1 | Logging estruturado |

## Pré-requisitos

- **Rust** (stable, edition 2024)
- **Docker** (Postgres 16)
- **xh** (opcional, para smoke test)

## Setup

### 1. Banco de dados (Docker)

```bash
# Iniciar container
docker start invest-postgres

# Ou (re)criar do zero
docker run -d --name invest-postgres \
  -e POSTGRES_USER=postgres \
  -e POSTGRES_PASSWORD=postgres \
  -e POSTGRES_DB=invest_db \
  -p 5432:5432 \
  -v invest_pgdata:/var/lib/postgresql/data \
  postgres:16-alpine
```

### 2. Environment

```bash
# .env (não versionado)
DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432/invest_db
```

> **Importante:** use `127.0.0.1`, nunca `localhost` — o driver do Postgres tenta resolver `localhost` para IPv6 (`[::1]:5432`), causando latência extrema no relay WSL2.

### 3. Build & run

```bash
cargo run
```

A API sobe em [`http://127.0.0.1:3000`](http://127.0.0.1:3000). As migrações são aplicadas automaticamente via `sqlx::migrate!` em startup.

## Rotas

### Páginas (SSR)

| Rota | Método | Auth | Descrição |
|---|---|---|---|
| `/hello_world` | GET | Público | "Hello, World!" |
| `/register` | GET/POST | Público | Cadastro de usuário |
| `/login` | GET/POST | Público | Login |
| `/` | GET | **Protegido** | Dashboard com carteira |
| `/auth/logout` | POST | — | Logout (redirect → `/login`) |

### API (frontend forms)

| Rota | Método | Auth | Descrição |
|---|---|---|---|
| `/portfolio/buy` | POST | **Protegido** | Comprar ativo (form: `asset_id`, `quantity`) |
| `/carteira/{asset_id}` | DELETE, POST | **Protegido** | Vender ativo (vende toda a posição) |

### API (JSON)

| Recurso | Rota | Método | Auth |
|---|---|---|---|
| Assets | `/assets` | GET | **Protegido** |
| Assets | `/assets` | POST | **Protegido** |
| Asset | `/assets/{id}` | GET | **Protegido** |
| Asset | `/assets/{id}` | PUT | **Protegido** |
| Asset | `/assets/{id}` | DELETE | **Protegido** (409 se referenciado) |
| Auth (JSON) | `/auth/register` | POST | Público |
| Auth (JSON) | `/auth/login` | POST | Público |

## Modelos do Banco

```sql
-- Ativos financeiros (ex: Bitcoin, Euro, ações)
assets(asset_id PK, name, value DECIMAL(12,4))

-- Usuários com hash de senha
users(user_id PK, username UNIQUE, password_hash)

-- Posições da carteira (muitos-para-muitos com histórico)
user_assets(asset_id PK/FK, user_id PK/FK, quantity DECIMAL(18,8),
            purchase_price DECIMAL(12,4), purchase_date DATE)
```

- **FK `RESTRICT`**: deletar um ativo referenciado em `user_assets` retorna **409 Conflict**.
- **`quantity > 0` garantido**: a query da carteira filtra posições com quantidade zero.

## Arquitetura

```
src/
├── main.rs          — bootstrap: tracing, AppState::connect, migrate!, router
├── app.rs           — AppState { db: PgPool } + connect()
├── repository.rs    — Repository { db } — CRUD + carteira (buy/sell/list) + extractor
├── assets.rs        — handlers CRUD de assets + routes()
├── auth.rs          — AuthenticatedUser extractor (JWT cookie) + register/login/logout
├── frontend.rs      — handlers SSR (dashboard, login, register, buy, sell) + routes()
├── erros.rs         — AppError enum + IntoResponse + From<sqlx::Error>
└── models.rs        — Asset, AssetPayload, UserAsset, UserRecord, UserPayload

templates/           — askama HTML templates (dashboard, login, register)
migrations/          — SQL migrations
```

## Autenticação

- **JWT HS256** armazenado no cookie `token` (HttpOnly, SameSite=Lax).
- Cookie ausente → **401** `MissingAuthorization`.
- Cookie inválido/invitável → **401** `InvalidCredentials`.
- Token válido → usuário autenticado via extractor `AuthenticatedUser` ou `Option<AuthenticatedUser>`.

## Testes

```bash
DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432/invest_db cargo test
```

Suíte: **10 testes** (`#[sqlx::test]` com DBs temporários) cobrindo:
- CRUD de assets (repository + handlers + FK → 409)
- Carteira (buy upsert, list, sell, filtro quantity > 0)
- Auth (register, login, logout, token roundtrip, extractor)
- Frontend (renderização, dashboard, hello_world)

Para usar snapshots insta:
```bash
DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432/invest_db INSTA_UPDATE=always cargo test
cargo insta review   # aceitar snapshots driftados
```

## Smoke test (HTTP)

```powershell
cargo run
.\validate_flow.ps1
```

Requer `xh` (instalar: `choco install xh` ou `winget`).

## Decisões de design

1. **`AssetPayload`** separado de `Asset` (distinto payload de escrita).
2. **Cookie `token`** (JWT HS256) — ausente/inválido → 401.
3. **FK violation** → 409 `Conflict` (via `From<sqlx::Error>`).
4. **Admin** removido — `AuthenticatedUser` é o único extractor.
5. **DELETE** de asset retorna **204** (quando OK) ou **409** (quando referenciado).

## Observações de ambiente

- **IPv6/WSL2**: sempre usar `127.0.0.1` no `DATABASE_URL`.
- **`.sqlx/`** não é versionado; clone fresco requer Postgres up para compilar.
- **Latência de testes**: com `localhost` a suíte levava ~127s; com `127.0.0.1` ~0.3–2s.

## License

Este projeto é um exercício acadêmico (DIO — Rust Fullstack).
