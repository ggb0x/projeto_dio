use crate::app::AppState;
use crate::auth::AuthenticatedUser;
use crate::erros::AppError;
use crate::models::{Asset, AssetPayload};
use crate::repository::Repository;
use axum::{Json, Router, extract::Path, http::StatusCode, routing::get};
use tracing::info;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/assets", get(list_assets).post(create_asset))
        .route(
            "/assets/{id}",
            get(find_asset).put(update_asset).delete(delete_asset),
        )
}

async fn list_assets(_: AuthenticatedUser, repo: Repository) -> Result<Json<Vec<Asset>>, AppError> {
    let assets = repo.list_assets().await?;
    info!("Listando todos os ativos");
    Ok(Json(assets))
}

async fn create_asset(
    _: AuthenticatedUser,
    repo: Repository,
    Json(payload): Json<AssetPayload>,
) -> Result<(StatusCode, Json<Asset>), AppError> {
    let asset = repo.create_asset(payload).await?;
    info!("Ativo criado com sucesso");
    Ok((StatusCode::CREATED, Json(asset)))
}

async fn find_asset(
    _: AuthenticatedUser,
    repo: Repository,
    Path(id): Path<i32>,
) -> Result<Json<Asset>, AppError> {
    let asset = repo.find_asset(id).await?;
    info!("Buscando ativo");
    match asset {
        Some(asset) => {
            info!("Ativo encontrado com sucesso");
            Ok(Json(asset))
        }
        None => {
            info!("Ativo não encontrado");
            Err(AppError::NotFound)
        }
    }
}

async fn update_asset(
    _: AuthenticatedUser,
    repo: Repository,
    Path(id): Path<i32>,
    Json(payload): Json<AssetPayload>,
) -> Result<Json<Asset>, AppError> {
    let asset = repo.update_asset(id, payload).await?;
    match asset {
        Some(asset) => {
            info!("Ativo atualizado com sucesso");
            Ok(Json(asset))
        }
        None => {
            info!("Ativo não encontrado");
            Err(AppError::NotFound)
        }
    }
}

async fn delete_asset(
    _: AuthenticatedUser,
    repo: Repository,
    Path(id): Path<i32>,
) -> Result<StatusCode, AppError> {
    let deleted = repo.delete_asset(id).await?;
    match deleted {
        true => {
            info!("Ativo deletado com sucesso");
            Ok(StatusCode::NO_CONTENT)
        }
        false => {
            info!("Ativo não encontrado");
            Err(AppError::NotFound)
        }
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
    async fn test_handlers_assets(db: PgPool) {
        // create → 201 + snapshot
        let (status, Json(asset)) = create_asset(
            AuthenticatedUser::new(1, "tester".into()),
            Repository::from(db.clone()),
            Json(payload("Bitcoin", 10)),
        )
        .await
        .expect("cria");
        assert_eq!(status, StatusCode::CREATED);
        insta::assert_json_snapshot!("create", asset);

        // list + snapshot
        let Json(assets) = list_assets(
            AuthenticatedUser::new(1, "tester".into()),
            Repository::from(db.clone()),
        )
        .await
        .expect("lista");
        assert_eq!(assets.len(), 1);
        insta::assert_json_snapshot!("list", assets);

        // update existente + snapshot
        let Json(atualizado) = update_asset(
            AuthenticatedUser::new(1, "tester".into()),
            Repository::from(db.clone()),
            Path(asset.asset_id),
            Json(payload("Bitcoin Cash", 20)),
        )
        .await
        .expect("atualiza");
        insta::assert_json_snapshot!("update", atualizado);

        // find inexistente → 404
        let err = find_asset(
            AuthenticatedUser::new(1, "tester".into()),
            Repository::from(db.clone()),
            Path(999),
        )
        .await
        .expect_err("deve falhar");
        assert!(matches!(err, AppError::NotFound));

        // update inexistente → 404
        let err = update_asset(
            AuthenticatedUser::new(1, "tester".into()),
            Repository::from(db.clone()),
            Path(999),
            Json(payload("X", 1)),
        )
        .await
        .expect_err("deve falhar");
        assert!(matches!(err, AppError::NotFound));

        // delete existente → 204
        let status = delete_asset(
            AuthenticatedUser::new(1, "tester".into()),
            Repository::from(db.clone()),
            Path(asset.asset_id),
        )
        .await
        .expect("deleta");
        assert_eq!(status, StatusCode::NO_CONTENT);

        // delete referenciado em user_assets → Conflict (FK)
        let dono = Repository::from(db.clone())
            .create_user("dono", "hash")
            .await
            .expect("cria user");
        let (_, Json(ouro)) = create_asset(
            AuthenticatedUser::new(1, "tester".into()),
            Repository::from(db.clone()),
            Json(payload("Ouro", 100)),
        )
        .await
        .expect("cria");

        sqlx::query!(
            "INSERT INTO user_assets (asset_id, user_id, quantity, purchase_price, purchase_date)
             VALUES ($1, $2, $3, $4, CURRENT_DATE)",
            ouro.asset_id,
            dono.user_id,
            BigDecimal::from(1),
            BigDecimal::from(100),
        )
        .execute(&db)
        .await
        .expect("seed user_assets");

        let err = delete_asset(
            AuthenticatedUser::new(1, "tester".into()),
            Repository::from(db.clone()),
            Path(ouro.asset_id),
        )
        .await
        .expect_err("deve falhar por FK");
        assert!(matches!(err, AppError::Conflict));

        // delete inexistente → 404
        let err = delete_asset(
            AuthenticatedUser::new(1, "tester".into()),
            Repository::from(db),
            Path(asset.asset_id),
        )
        .await
        .expect_err("deve falhar");
        assert!(matches!(err, AppError::NotFound));
    }
}
