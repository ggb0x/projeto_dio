use std::convert::Infallible;

use axum::extract::FromRequestParts;
use bigdecimal::BigDecimal;
use sqlx::postgres::PgPool;

use crate::{
    app::AppState,
    models::{Asset, AssetPayload, UserAsset, UserRecord},
};

pub struct Repository {
    db: PgPool,
}

impl Repository {
    pub async fn create_asset(&self, payload: AssetPayload) -> Result<Asset, sqlx::Error> {
        let asset = sqlx::query_as!(
            Asset,
            "INSERT INTO assets (name, value) VALUES ($1, $2) RETURNING asset_id, name, value",
            payload.name,
            payload.value
        )
        .fetch_one(&self.db)
        .await?;

        Ok(asset)
    }

    pub async fn list_assets(&self) -> Result<Vec<Asset>, sqlx::Error> {
        let assets: Vec<Asset> = sqlx::query_as!(Asset, "SELECT * FROM assets")
            .fetch_all(&self.db)
            .await?;

        Ok(assets)
    }

    pub async fn find_asset(&self, id: i32) -> Result<Option<Asset>, sqlx::Error> {
        let asset = sqlx::query_as!(Asset, "SELECT * FROM assets WHERE asset_id = $1", id)
            .fetch_optional(&self.db)
            .await?;

        Ok(asset)
    }

    pub async fn update_asset(
        &self,
        id: i32,
        payload: AssetPayload,
    ) -> Result<Option<Asset>, sqlx::Error> {
        let asset = sqlx::query_as!(
            Asset,
            "UPDATE assets SET name = $1, value = $2 WHERE asset_id = $3 RETURNING asset_id, name, value",
            payload.name,
            payload.value,
            id
        )
        .fetch_optional(&self.db)
        .await?;

        Ok(asset)
    }

    pub async fn delete_asset(&self, id: i32) -> Result<bool, sqlx::Error> {
        let result = sqlx::query!("DELETE FROM assets WHERE asset_id = $1", id)
            .execute(&self.db)
            .await?;

        Ok(result.rows_affected() > 0)
    }

    //--------------------------------------------------------------------------------------------

    pub async fn create_user(
        &self,
        username: &str,
        password_hash: &str,
    ) -> Result<UserRecord, sqlx::Error> {
        let user = sqlx::query_as!(
            UserRecord,
            "INSERT INTO users (username, password_hash) VALUES ($1, $2) RETURNING username, user_id, password_hash",
            username,
            password_hash
        )
        .fetch_one(&self.db)
        .await?;

        Ok(user)
    }

    pub async fn find_user_by_username(
        &self,
        username: &str,
    ) -> Result<Option<UserRecord>, sqlx::Error> {
        let user = sqlx::query_as!(
            UserRecord,
            "SELECT * FROM users WHERE username = $1",
            username
        )
        .fetch_optional(&self.db)
        .await?;

        Ok(user)
    }

    pub async fn list_user_assets(&self, user_id: i32) -> Result<Vec<UserAsset>, sqlx::Error> {
        sqlx::query_as!(
            UserAsset,
            r#"
            SELECT ua.asset_id, a.name AS name, a.value AS value, ua.quantity AS quantity, ua.purchase_price AS purchase_price
            FROM user_assets ua
            JOIN assets a ON a.asset_id = ua.asset_id
            WHERE ua.user_id = $1 AND ua.quantity > 0
            ORDER BY a.name
            "#,
            user_id
        )
        .fetch_all(&self.db)
        .await
    }

    pub async fn buy_user_asset(
        &self,
        user_id: i32,
        asset_id: i32,
        quantity: BigDecimal,
    ) -> Result<(), sqlx::Error> {
        sqlx::query!(
            r#"
            INSERT INTO user_assets (asset_id, user_id, quantity, purchase_price, purchase_date)
            VALUES ($1, $2, $3, (SELECT value FROM assets WHERE asset_id = $1), CURRENT_DATE)
            ON CONFLICT (asset_id, user_id) DO UPDATE SET
                quantity = user_assets.quantity + EXCLUDED.quantity,
                purchase_price = EXCLUDED.purchase_price,
                purchase_date = EXCLUDED.purchase_date
            "#,
            asset_id,
            user_id,
            quantity,
        )
        .execute(&self.db)
        .await?;

        Ok(())
    }

    pub async fn sell_user_asset(
        &self,
        user_id: i32,
        asset_id: i32,
    ) -> Result<bool, sqlx::Error> {
        let result = sqlx::query!(
            "DELETE FROM user_assets WHERE user_id = $1 AND asset_id = $2",
            user_id,
            asset_id,
        )
        .execute(&self.db)
        .await?;

        Ok(result.rows_affected() > 0)
    }
}

impl FromRequestParts<AppState> for Repository {
    type Rejection = Infallible;

    async fn from_request_parts(
        _parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(Self {
            db: state.db.clone(),
        })
    }
}

#[cfg(test)]
impl From<PgPool> for Repository {
    fn from(db: PgPool) -> Self {
        Self { db }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bigdecimal::BigDecimal;
    use sqlx::PgPool;

    fn payload(name: &str, value: i64) -> AssetPayload {
        AssetPayload {
            name: name.into(),
            value: BigDecimal::from(value),
        }
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_crud_assets(db: PgPool) {
        let repo = Repository::from(db);

        // create
        let asset = repo
            .create_asset(payload("Bitcoin", 10))
            .await
            .expect("cria");
        assert_eq!(asset.asset_id, 1);
        assert_eq!(asset.name, "Bitcoin");
        assert_eq!(asset.value, BigDecimal::from(10));

        // list
        let lista = repo.list_assets().await.expect("lista");
        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0].asset_id, asset.asset_id);

        // find inexistente
        assert!(repo.find_asset(999).await.expect("consulta").is_none());

        // update existente
        let atualizado = repo
            .update_asset(asset.asset_id, payload("Bitcoin Cash", 20))
            .await
            .expect("atualiza");
        assert!(atualizado.is_some());
        let atualizado = atualizado.unwrap();
        assert_eq!(atualizado.name, "Bitcoin Cash");
        assert_eq!(atualizado.value, BigDecimal::from(20));

        // update inexistente
        assert!(
            repo.update_asset(999, payload("X", 1))
                .await
                .expect("nenhum")
                .is_none()
        );

        // delete existente
        assert!(repo.delete_asset(asset.asset_id).await.expect("deleta"));

        // delete inexistente (já removido)
        assert!(
            !repo
                .delete_asset(asset.asset_id)
                .await
                .expect("já deletado")
        );

        // delete com FK em user_assets → FK violation
        let dono = repo
            .create_user("dono", "hash")
            .await
            .expect("cria user");
        let ouro = repo.create_asset(payload("Ouro", 100)).await.expect("cria");

        sqlx::query!(
            "INSERT INTO user_assets (asset_id, user_id, quantity, purchase_price, purchase_date)
             VALUES ($1, $2, $3, $4, CURRENT_DATE)",
            ouro.asset_id,
            dono.user_id,
            BigDecimal::from(1),
            BigDecimal::from(100),
        )
        .execute(&repo.db)
        .await
        .expect("seed user_assets");

        let err = repo
            .delete_asset(ouro.asset_id)
            .await
            .expect_err("deve falhar por FK");
        assert!(err
            .as_database_error()
            .is_some_and(|e| e.is_foreign_key_violation()));
    }

    #[sqlx::test(migrations = "./migrations")]
    async fn test_carteira(db: PgPool) {
        let repo = Repository::from(db);
        let dono = repo.create_user("dono", "hash").await.expect("u");
        let bitcoin = repo.create_asset(payload("Bitcoin", 10)).await.expect("cria asset");

        // compra inicial
        repo.buy_user_asset(dono.user_id, bitcoin.asset_id, BigDecimal::from(2))
            .await
            .expect("compra");

        let holdings = repo.list_user_assets(dono.user_id).await.expect("lista");
        assert_eq!(holdings.len(), 1);
        assert_eq!(holdings[0].name, "Bitcoin");
        assert_eq!(holdings[0].quantity, BigDecimal::from(2));
        assert_eq!(holdings[0].value, BigDecimal::from(10)); // lucro/prejuízo deriva disso na Aula 8

        // acumula (upsert): +3 unidades
        repo.buy_user_asset(dono.user_id, bitcoin.asset_id, BigDecimal::from(3))
            .await
            .expect("compra 2");
        let h2 = repo.list_user_assets(dono.user_id).await.expect("lista 2");
        assert_eq!(h2[0].quantity, BigDecimal::from(5));

        // vende tudo (remove a posição)
        assert!(repo
            .sell_user_asset(dono.user_id, bitcoin.asset_id)
            .await
            .expect("venda"));
        let h3 = repo.list_user_assets(dono.user_id).await.expect("pós-venda");
        assert!(h3.is_empty());
        assert!(
            !repo
                .sell_user_asset(dono.user_id, 999)
                .await
                .expect("venda inexistente")
        );
    }
}
