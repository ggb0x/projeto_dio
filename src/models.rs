use bigdecimal::BigDecimal;

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
pub struct Asset {
    pub asset_id: i32,
    pub name: String,
    pub value: BigDecimal,
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
pub struct UserAsset {
    pub asset_id: i32,
    pub name: String,
    pub value: BigDecimal,
    pub quantity: BigDecimal,
    pub purchase_price: BigDecimal,
}

#[derive(serde::Deserialize)]
pub struct AssetPayload {
    pub name: String,
    pub value: BigDecimal,
}

#[derive(Debug, sqlx::FromRow)]
pub struct UserRecord {
    pub username: String,
    pub user_id: i32,
    pub password_hash: String,
}

#[derive(serde::Deserialize)]
pub struct UserPayload {
    pub username: String,
    pub password: String,
}
