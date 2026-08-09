# CONTEXT — projeto_dio (compact portável entre sessões)

> Colar este arquivo (ou seu conteúdo) em qualquer sessão nova do opencode para retomar o contexto completo.
> Atualizar a seção "Estado recente" ao fim de cada trabalho.

---

## 1. O PROJETO

API em **Rust (axum 0.8 + sqlx 0.9 + PostgreSQL)**, edição 2024, que expõe CRUD de "assets" (ativos financeiros).

- **Diretório**: `/mnt/c/projetos/projeto_dio`
- **Stack**: axum, tokio, sqlx (postgres), bigdecimal, askama, serde, tower-http, tracing, dotenvy
- **Banco**: Postgres 16-alpine em Docker
  - container: `invest-postgres` (porta `5432`, user/pass/db: `postgres`/`postgres`/`invest_db`)
  - subir: `docker start invest-postgres` (ou `docker run -d --name invest-postgres -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=invest_db -p 5432:5432 -v invest_pgdata:/var/lib/postgresql/data postgres:16-alpine`)
  - `docker.ps1` contém o mesmo comando (para WSL/Windows)
- **Envs**: `.env` com `DATABASE_URL` (carregado via dotenvy)
- **Migrações**: `migrations/20260805223014_init.{up,down}.sql` — cria `assets`, `users`, `user_assets` (FK RESTRICT, PK composta)
- **Rotas**: `GET/POST /assets`, `GET/PUT/DELETE /assets/{id}` — servidor em `127.0.0.1:3000`
- **Estado git**: commit inicial feito — `feat: CRUD estável de assets com camada Admin e testes (sqlx::test + insta)`; **em trabalho**: JWT auth (cookie `token`), `.sqlx/` e `.cargo/Config.toml` removidos do git (`.sqlx`, `.cargo` no gitignore)

### Código atual

- `src/main.rs` — bootstrap: tracing, `AppState::connect`, `sqlx::migrate!`, router com `/` (hello) + `routes()`; listener em 127.0.0.1:3000; bloco de decisões de design (linhas 15-22)
- `src/app.rs` — `AppState { db: PgPool }` + `connect()`
- `src/repository.rs` — `Repository { db }` com CRUD + carteira (`list_user_assets`/`buy_user_asset`/`sell_user_asset`) + extractor `FromRequestParts<AppState>`; `From<PgPool>` em `#[cfg(test)]`
- `src/assets.rs` — handlers CRUD (privados) + `routes()` público; testes de handler com insta
- `src/auth.rs` — extractor `AuthenticatedUser` (JWT HS256 via cookie `token`, `CookieJar::from_headers`, expõe `id()`); handlers `register`/`login`/`logout` + `routes()`; `Admin` removido
- `src/erros.rs` — `AppError` (Database, Migration, NotFound, MissingAuthorization, InternalServerError, UserDoesNotExist → 404, UserAlreadyExists → 409, InvalidCredentials → 401, Conflict → 409; `From<sqlx::Error>` mapeia FK violation → `Conflict`)
- `src/models.rs` — `Asset` (Serialize, FromRow) + `AssetPayload` (Deserialize), `UserPayload`, `UserRecord`, `UserAsset` (Serialize, FromRow: asset_id, name, value, quantity, purchase_price)
- `src/frontend.rs` — páginas askama: `/login`, `/register`, `/` dashboard (protegido, PRG), `/hello_world`; `POST /portfolio/buy` e `POST/DELETE /carteira/{asset_id}` (vender) requiring `AuthenticatedUser`

### Decisões de design (comentários em main.rs:15-22)

1. **resolvida** — `AssetPayload` para payload de escrita (distinto de `Asset`)
2. **resolvida** — cookie `token` (JWT HS256): ausente → 401 (`MissingAuthorization`), inválido → 401 (`InvalidCredentials`)
3. **pendente** — FK violation no delete de asset referenciado em `user_assets`: variante `Conflict` (409) ou 500? (hoje: cai em `Database` → 500)
4. **resolvida** — `Admin` (header `Authorization` + const) removido; hoje `AuthenticatedUser`: extractor do JWT no cookie `token` (auth.rs)
5. **resolvida** — DELETE retorna 204 `NO_CONTENT`

---

## 2. ESTADO DO AMBIENTE OPENCODE

### Config global (única fonte de MCPs)

- **Arquivo**: `~/.config/opencode/opencode.json` — provider `llama.cpp` (baseURL `http://127.0.0.1:8080/v1`), model `llama.cpp/Qwen3.6-35B-A3B-UD-IQ4_XS.gguf`, LSP powershell
- **7 MCPs** (todos `type: local`, `enabled: true`, timeout 15s exceto reddit 30s):
  `playwright` (msedge + profile `prezao-farmer`), `duckduckgo`, `github` (docker, token GITHUB_PERSONAL_ACCESS_TOKEN hardcoded no config!), `memory` (MEMORY_FILE_PATH=~/.local/share/opencode/memory.jsonl), `filesystem` (roots: /mnt/c/projetos, /home/ggb0x, /mnt/c/Users/Arthur/night-clean), `sandbox` (/usr/local/bin/sandbox-mcp), `reddit` (reddirect)
- Configs locais dos projetos (brain, net-farming, rewards, treinamento_rust, projeto_dio) **não** definem MCPs — só model/provider/LSP próprios

### BUG 1 — Duplicação de processos MCP (conhecido, issue #29939)

- opencode 1.18.15 cria **1 instância por diretório** envolvido (cwd + diretório da sessão retomada) e **cada instância spawna os 7 MCPs** → 14+ processos, RAM alta, profile do Edge sob risco
- **Solução**: abrir o opencode **a partir do diretório da sessão** (`cd <dir> && opencode`); cada diretório = 1 instância = 1 conjunto
- Matar duplicados manualmente: `ps --ppid <opencode_pid> -o pid,cmd` e `kill` no conjunto mais antigo (funciona, não respawna)

### BUG 2 — filesystem MCP só enxerga o workspace (protocolo roots)

- `server-filesystem` **v2026.7.10** substitui os roots da config pelos roots que o cliente envia (protocolo MCP roots, dist/index.js:574-613)
- O opencode envia o **cwd como root** → os roots configurados no opencode.json são IGNORADOS
- Sintoma: `filesystem_*` funciona para o diretório onde o opencode foi aberto, e nega todo o resto (`Access denied ... not in <cwd>`)
- **Solução**: abrir o opencode no diretório que se quer ler via MCP (ex.: `cd /mnt/c/projetos/projeto_dio && opencode`)
- Teste standalone: `echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}' | node ~/.npm/_npx/<hash>/node_modules/.bin/mcp-server-filesystem <dirs...>`

### Histórico de sessões

- ~120 sessões antigas deletadas; só a atual permanece (`ses_04d1dc519ffeXrp2sNdCHu9O9d`, "Tutor para projeto de ativos", dir `/home/ggb0x`)
- Sessão tiktok (`ses_07427d671ffeDHe9tE4TZtchDX`) foi deletada por acidente (erro de transposição TZ/ZT na lista de exclusão), recuperada via forense de páginas livres do SQLite, restaurada com 29 placeholders, e **deletada em seguida por estar corrompida** (a pedido do usuário)
- Banco: `~/.local/share/opencode/opencode.db` (agora com 1 sessão)

---

## 3. INSTRUÇÕES PARA SESSÃO NOVA

0. **Distinguir SEMPRE ambiente Windows vs WSL a cada passo**: o bash nativo do opencode é WSL (`/mnt/c/...`); muitas ferramentas do usuário estão no Windows. Decidir explicitamente onde cada comando roda — ex.: `cargo`/`cargo-insta` são do Windows (`cargo.exe`, PowerShell), Docker/Postgres via relay WSL2, arquivos no WSL via `/mnt/c/`.
1. Antes de trabalhar, conferir: postgres rodando (`docker ps | grep invest-postgres`), `.env` presente
2. Usar MCP `filesystem` com paths **dentro de `/mnt/c/projetos/projeto_dio`** (root atual do workspace); para outras áreas, usar tools nativas read/glob/grep ou reabrir o opencode no diretório
3. Não rodar `opencode` de diretório diferente do da sessão que se quer continuar (evita duplicação de MCPs)
4. Compilar: `cargo build`; rodar: `cargo run` (espera postgres em 5432)
5. Testar: `$env:DATABASE_URL="postgres://postgres:postgres@127.0.0.1:5432/invest_db"; $env:INSTA_UPDATE="always"; cargo test` (PowerShell) — requer postgres em 5432
6. Se o token GitHub estiver exposto no config, considerar mover para variável de ambiente

## 4. ESTADO RECENTE (atualizar aqui)

- 2026-08-08: config universal verificada (única fonte de MCPs); bugs 1 e 2 diagnosticados e documentados; compact criado.
- 2026-08-08: testes unitários implementados (12 fns com `#[sqlx::test]`), insta snapshots, `Admin` com `#[derive(Debug)]`.
- 2026-08-09: testes agrupados (12 → 3 `#[sqlx::test]`): `test_crud_assets`, `test_handlers_assets`, `test_extractor_admin`. Snapshots regenerados com nomes novos. `InternalServerError` com `#[allow(dead_code)]`. Decisões (4) Admin e (5) DELETE 204 registradas em main.rs. AGENTS.md reescrito com arquitetura completa.
- 2026-08-09: Diagnóstico da latência de testes: identificada tentativa de resolução IPv6 (`[::1]:5432`) no driver Postgres quando `DATABASE_URL` usa `localhost`, gerando lag massivo no relay do Docker WSL2. A alteração para `127.0.0.1` reduziu o tempo total da suíte de testes de **127.09s** para **0.32s** (3 testes passando).
- 2026-08-09: Decisão (2) implementada em erros.rs (`Unauthorized` → 403; `MissingAuthorization` → 401) — auth.rs e testes intactos (assert por variante, não por status). Validado via curl/xh: 405 POST /assets/1, 401 sem header, 403 header errado, 200 header certo. `.env` trocado para `127.0.0.1`; comentário de decisões do main.rs (linhas 15-22) e AGENTS.md/CONTEXT.md atualizados; `cargo-insta` instalado (cargo do Windows, `cargo.exe`); `.sqlx/` decidido versionado (clone fresco compila offline).
- 2026-08-09: JWT auth completo: `Admin` removido (header `Authorization`), `AuthenticatedUser` (JWT HS256 no cookie `token`, `CookieJar::from_headers`) nos 4 handlers de /assets; handlers `register`/`login`/`logout` + rotas em `routes()`; variantes `UserDoesNotExist`/`UserAlreadyExists`/`InvalidCredentials` em erros.rs; migration rename `password` → `password_hash`. Testes: `test_auth_handlers` (register ok/dup, login ok/errada/inexistente) e `test_extractor_authenticated_user` (sem/inválido/válido cookie, pool lazy sem DB) — suíte 5 testes ok. `.sqlx/` e `.cargo/Config.toml` removidos do git (gitignore): clone fresco exige Postgres up para build (offline só com `cargo sqlx prepare` local). AGENTS.md/CONTEXT.md/main.rs atualizados.
- 2026-08-09: Regra registrada (memória + CONTEXT.md): distinguir SEMPRE ambiente Windows vs WSL a cada passo — bash nativo é WSL, cargo/cargo-insta/Docker rodam via Windows/relay.
- 2026-08-09 (Aula 7/8 — carteira): `UserAsset` em models.rs (+`purchase_price`); `Repository::{list_user_assets (JOIN), buy_user_asset (UPSERT ON CONFLICT), sell_user_asset (DELETE)}`; dashboard via askama (`templates/dashboard.html`) em `/` (protegido, lucro/prejuízo calculado no handler); `/hello_world` público; `POST /portfolio/buy` e `POST /carteira/{asset_id}` (vender, + DELETE) PRG; `AuthenticatedUser::id()` exposta. Suíte: 11 testes OK em ~1.78s. `validate_flow.ps1` estendido (hello_world/buy/sell/401). Decisão (3) FK já implementada (`user_assets` RESTRICT → `AppError::Conflict` 409).
- [próximo trabalho aqui]

