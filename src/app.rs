use crate::erros::AppError;

#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::postgres::PgPool,
}

impl AppState {
    pub async fn connect() -> Result<Self, AppError> {
        dotenvy::dotenv().ok();
        let db_url = std::env::var("DATABASE_URL").expect("DATABASE_URL not found");
        let db = sqlx::postgres::PgPool::connect(&db_url).await?;
        Ok(Self { db })
    }
}
