use std::convert::Infallible;

use axum::extract::FromRequestParts;
use sqlx::postgres::PgPool;

use crate::{
    app::AppState,
    models::{Asset, AssetPayload, UserRecord},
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

    /* pub async fn find_user(&self, id: i32) -> Result<Option<UserRecord>, sqlx::Error> {
        let user = sqlx::query_as!(UserRecord, "SELECT * FROM users WHERE user_id = $1", id)
            .fetch_optional(&self.db)
            .await?;

        Ok(user)
    } */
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
    }
}
