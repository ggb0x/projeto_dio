use bigdecimal::BigDecimal;

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
pub struct Asset {
    pub asset_id: i32,
    pub name: String,
    pub value: BigDecimal,
}

#[derive(serde::Deserialize)]
pub struct AssetPayload {
    pub name: String,
    pub value: BigDecimal,
}
