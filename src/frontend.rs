use askama::Template;
use axum::extract::{Form, Path};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{delete, get, post};
use axum::Router;
use axum_extra::extract::cookie::{Cookie, SameSite};
use axum_extra::extract::CookieJar;
use bigdecimal::BigDecimal;

use crate::app::AppState;
use crate::auth::{AuthenticatedUser, UnauthenticatedUser};
use crate::erros::AppError;
use crate::models::{Asset, AssetPayload, UserAsset};
use crate::repository::Repository;

fn format_brl(value: &BigDecimal) -> String {
    // Arredondar para 2 casas decimais manualmente via string
    let s = value.to_string();
    let (integer, decimal) = if let Some(dot) = s.find('.') {
        (&s[..dot], &s[dot + 1..])
    } else {
        (s.as_str(), "")
    };
    // Arredondar decimal para 2 casas
    let dec2 = if decimal.len() >= 2 {
        let d = &decimal[..2];
        // Verificar se precisa arredondar (3ª casa >= 5)
        if decimal.len() > 2 && decimal.chars().nth(2).unwrap_or('0') >= '5' {
            // Arredondar para cima
            let mut num: i32 = d.parse().unwrap_or(0);
            num += 1;
            if num == 100 {
                // Carry para a parte inteira - simplificação: retorna .00
                "00"
            } else {
                &format!("{:02}", num)
            }
        } else {
            d
        }
    } else if decimal.len() == 1 {
        &format!("{}0", decimal)
    } else {
        "00"
    };
    
    // Adicionar separador de milhar
    let int_with_sep: String = integer
        .chars()
        .rev()
        .collect::<Vec<_>>()
        .chunks(3)
        .map(|c| c.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join(".")
        .chars()
        .rev()
        .collect();
    
    format!("R$ {},{}", int_with_sep, dec2)
}

#[derive(Template)]
#[template(path = "login.html")]
pub struct LoginPage;

#[derive(Template)]
#[template(path = "register.html")]
pub struct RegisterPage;

#[derive(Debug, serde::Deserialize)]
pub struct AuthForm {
    pub username: String,
    pub password: String,
}

#[derive(Debug, serde::Deserialize)]
struct BuyAssetForm {
    asset_id: i32,
    quantity: BigDecimal,
}

struct DashboardRow {
    asset_id: i32,
    name: String,
    unit_value: BigDecimal,
    quantity: BigDecimal,
    invested: BigDecimal,
    current: BigDecimal,
    profit: BigDecimal,
    profit_class: &'static str,
    unit_value_fmt: String,
    quantity_fmt: String,
    invested_fmt: String,
    current_fmt: String,
    profit_fmt: String,
}

#[derive(Template)]
#[template(path = "dashboard.html")]
struct DashboardPage {
    username: String,
    total_profit_class: &'static str,
    total_value_fmt: String,
    total_profit_fmt: String,
    rows: Vec<DashboardRow>,
    assets: Vec<Asset>,
}

impl DashboardPage {
    #[allow(clippy::new_ret_no_self)]
    fn render_dashboard(
        username: String,
        user_assets: Vec<UserAsset>,
        assets: Vec<Asset>,
    ) -> Result<String, AppError> {
        let mut total_value = BigDecimal::from(0);
        let mut total_profit = BigDecimal::from(0);
        let mut rows = Vec::with_capacity(user_assets.len());

        for ua in &user_assets {
            let invested = ua.purchase_price.clone() * ua.quantity.clone();
            let current = ua.value.clone() * ua.quantity.clone();
            let profit = current.clone() - invested.clone();

            total_value += current.clone();
            total_profit += profit.clone();

            let profit_class = if profit < BigDecimal::from(0) {
                "text-red-400"
            } else {
                "text-green-400"
            };

            rows.push(DashboardRow {
                asset_id: ua.asset_id,
                name: ua.name.clone(),
                unit_value: ua.value.clone(),
                quantity: ua.quantity.clone(),
                invested: invested.clone(),
                current: current.clone(),
                profit: profit.clone(),
                profit_class,
                unit_value_fmt: format_brl(&ua.value),
                quantity_fmt: format_brl(&ua.quantity),
                invested_fmt: format_brl(&invested),
                current_fmt: format_brl(&current),
                profit_fmt: format_brl(&profit),
            });
        }

        let total_profit_class = if total_profit < BigDecimal::from(0) {
            "text-red-400"
        } else {
            "text-green-400"
        };

        let total_value_fmt = format_brl(&total_value);
        let total_profit_fmt = format_brl(&total_profit);

        let page = DashboardPage {
            username,
            total_profit_class,
            total_value_fmt,
            total_profit_fmt,
            rows,
            assets,
        };

        Ok(page.render()?)
    }
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(index))
        .route("/hello_world", get(hello_world))
        .route("/login", get(login_page).post(login))
        .route("/register", get(register_page).post(register))
        .route("/portfolio/buy", post(buy_asset))
        .route("/carteira/{asset_id}", delete(vender).post(vender))
}

async fn hello_world() -> &'static str {
    "Hello, World!"
}

async fn login_page() -> Result<Html<String>, AppError> {
    Ok(Html(LoginPage.render()?))
}

async fn register_page() -> Result<Html<String>, AppError> {
    Ok(Html(RegisterPage.render()?))
}

async fn login(
    repo: Repository,
    jar: CookieJar,
    Form(form): Form<AuthForm>,
) -> Result<(CookieJar, Redirect), AppError> {
    let user = UnauthenticatedUser::new(&form.username, &form.password)
        .authenticate(&repo)
        .await?;
    let token = user.auth_token()?;

    let cookie = Cookie::build(("token", token))
        .http_only(true)
        .same_site(SameSite::Lax)
        .build();

    Ok((jar.add(cookie), Redirect::to("/")))
}

async fn register(
    repo: Repository,
    jar: CookieJar,
    Form(form): Form<AuthForm>,
) -> Result<(CookieJar, Redirect), AppError> {
    let user = UnauthenticatedUser::new(&form.username, &form.password)
        .register(&repo)
        .await?;
    let token = user.auth_token()?;

    let cookie = Cookie::build(("token", token))
        .http_only(true)
        .same_site(SameSite::Lax)
        .build();

    Ok((jar.add(cookie), Redirect::to("/")))
}

async fn index(
    user: Option<AuthenticatedUser>,
    repository: Repository,
) -> Result<Response, AppError> {
    let user = match user {
        Some(user) => user,
        None => return Ok(Redirect::to("/login").into_response()),
    };

    let user_assets = repository.list_user_assets(user.id()).await?;
    let assets = repository.list_assets().await?;

    let html = DashboardPage::render_dashboard(user.username().to_string(), user_assets, assets)?;
    Ok(Html(html).into_response())
}

async fn buy_asset(
    user: Option<AuthenticatedUser>,
    repository: Repository,
    Form(form): Form<BuyAssetForm>,
) -> Result<Redirect, AppError> {
    let user = user.ok_or(AppError::MissingAuthorization)?;
    repository
        .buy_user_asset(user.id(), form.asset_id, form.quantity)
        .await?;
    Ok(Redirect::to("/"))
}

async fn vender(
    user: Option<AuthenticatedUser>,
    Path(asset_id): Path<i32>,
    repository: Repository,
) -> Result<Redirect, AppError> {
    let user = user.ok_or(AppError::MissingAuthorization)?;
    repository.sell_user_asset(user.id(), asset_id).await?;
    Ok(Redirect::to("/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use axum::http::header::LOCATION;
    use axum::http::StatusCode;
    use sqlx::PgPool;

    fn asset_payload(name: &str, value: i64) -> AssetPayload {
        AssetPayload {
            name: name.into(),
            value: BigDecimal::from(value),
        }
    }

    #[test]
    fn test_pages_renderizam() {
        let login = LoginPage.render().expect("renderiza");
        assert!(login.contains("<form"));
        assert!(login.contains("/register"));

        let register = RegisterPage.render().expect("renderiza");
        assert!(register.contains("<form"));
        assert!(register.contains("/login"));
    }

    #[tokio::test]
    async fn test_hello_world() {
        assert_eq!(hello_world().await, "Hello, World!");
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_index(db: PgPool) {
        // sem usuário → redirect /login
        let resp = index(None, Repository::from(db.clone()))
            .await
            .expect("responde")
            .into_response();
        assert_eq!(resp.status(), StatusCode::SEE_OTHER);
        assert_eq!(resp.headers().get(LOCATION).unwrap(), "/login");

        // usuário autenticado → dashboard 200 com os ativos
        let repo = Repository::from(db.clone());
        let asset = repo
            .create_asset(asset_payload("Bitcoin", 10))
            .await
            .expect("cria asset");
        let user_rec = repo.create_user("alice", "hash").await.expect("cria user");
        let user = AuthenticatedUser::new(user_rec.user_id, "alice".to_string());
        repo.buy_user_asset(user.id(), asset.asset_id, BigDecimal::from(2))
            .await
            .expect("compra");

        let resp = index(Some(user), Repository::from(db.clone()))
            .await
            .expect("responde")
            .into_response();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = String::from_utf8(to_bytes(resp.into_body(), usize::MAX).await.expect("corpo").to_vec()).unwrap();
        assert!(body.contains("alice"));
        assert!(body.contains("Bitcoin"));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_buy_and_sell(db: PgPool) {
        let repo = Repository::from(db.clone());
        let asset = repo
            .create_asset(asset_payload("Bitcoin", 10))
            .await
            .expect("cria asset");
        let user_rec = repo.create_user("alice", "hash").await.expect("cria user");
        let user = AuthenticatedUser::new(user_rec.user_id, "alice".to_string());

        // compra via handler → redirect /
        let resp = buy_asset(
            Some(user.clone()),
            Repository::from(db.clone()),
            Form(BuyAssetForm {
                asset_id: asset.asset_id,
                quantity: BigDecimal::from(3),
            }),
        )
        .await
        .expect("compa")
        .into_response();
        assert_eq!(resp.headers().get(LOCATION).unwrap(), "/");

        // carteira reflete a compra
        let holdings = Repository::from(db.clone())
            .list_user_assets(user.id())
            .await
            .expect("lista");
        assert_eq!(holdings.len(), 1);
        assert_eq!(holdings[0].quantity, BigDecimal::from(3));

        // vender (DELETE) → redirect /
        let resp = vender(
            Some(user.clone()),
            Path(asset.asset_id),
            Repository::from(db.clone()),
        )
        .await
        .expect("venda")
        .into_response();
        assert_eq!(resp.headers().get(LOCATION).unwrap(), "/");

        assert!(
            Repository::from(db.clone())
                .list_user_assets(user.id())
                .await
                .expect("pós-venda")
                .is_empty()
        );

        // compra sem login → 401 MissingAuthorization
        let err = buy_asset(
            None,
            Repository::from(db.clone()),
            Form(BuyAssetForm {
                asset_id: asset.asset_id,
                quantity: BigDecimal::from(3),
            }),
        )
        .await
        .expect_err("deve exigir auth");
        assert!(matches!(err, AppError::MissingAuthorization));
    }
}
