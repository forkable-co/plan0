//! Space endpoints — the first authorization-enforced resource.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tower_sessions::Session;
use uuid::Uuid;

use crate::AppState;
use crate::auth::require_user;
use crate::authz::{ObjType, ObjectRef};
use crate::error::AppError;
use utoipa::ToSchema;

#[derive(Serialize, sqlx::FromRow, ToSchema)]
pub struct Space {
    id: Uuid,
    tenant_id: Uuid,
    slug: String,
    name: String,
    is_private: bool,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateSpace {
    slug: String,
    name: String,
    #[serde(default)]
    is_private: bool,
}

/// Create a space. Requires `manage` on the org; writes the `parent` and
/// `owner` relationship tuples so the creator (and inheritance) take effect.
#[utoipa::path(
    post, path = "/v1/spaces", request_body = CreateSpace, tag = "spaces",
    responses((status = 201, body = Space), (status = 401), (status = 403))
)]
pub async fn create_space(
    State(state): State<AppState>,
    session: Session,
    Json(req): Json<CreateSpace>,
) -> Result<(StatusCode, Json<Space>), AppError> {
    let u = require_user(&session).await?;
    let org = ObjectRef::new(ObjType::Org, u.tenant_id);
    if !state.authz.check(u.tenant_id, u.user_id, "manage", org).await? {
        return Err(AppError::Forbidden);
    }

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let space = sqlx::query_as::<_, Space>(
        "insert into spaces (tenant_id, slug, name, is_private) values ($1, $2, $3, $4) \
         returning id, tenant_id, slug, name, is_private",
    )
    .bind(u.tenant_id)
    .bind(&req.slug)
    .bind(&req.name)
    .bind(req.is_private)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        "insert into relationships \
         (tenant_id, object_type, object_id, relation, subject_type, subject_id) \
         values ($1, 'space', $2, 'parent', 'org', $3)",
    )
    .bind(u.tenant_id)
    .bind(space.id)
    .bind(u.tenant_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "insert into relationships \
         (tenant_id, object_type, object_id, relation, subject_type, subject_id) \
         values ($1, 'space', $2, 'owner', 'user', $3)",
    )
    .bind(u.tenant_id)
    .bind(space.id)
    .bind(u.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(space)))
}

/// List the spaces in the tenant the current user may `view`.
#[utoipa::path(
    get, path = "/v1/spaces", tag = "spaces",
    responses((status = 200, body = [Space]), (status = 401))
)]
pub async fn list_spaces(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<Vec<Space>>, AppError> {
    let u = require_user(&session).await?;

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let all = sqlx::query_as::<_, Space>(
        "select id, tenant_id, slug, name, is_private from spaces order by name",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut visible = Vec::with_capacity(all.len());
    for s in all {
        let obj = ObjectRef::new(ObjType::Space, s.id);
        if state.authz.check(u.tenant_id, u.user_id, "view", obj).await? {
            visible.push(s);
        }
    }
    Ok(Json(visible))
}

/// Delete a space and everything in it (pages, cards, grants). Requires `manage`.
#[utoipa::path(delete, path = "/v1/spaces/{space_id}", tag = "spaces",
    params(("space_id" = Uuid, Path, description = "Space id")),
    responses((status = 204), (status = 401), (status = 403)))]
pub async fn delete_space(
    State(state): State<AppState>,
    session: Session,
    axum::extract::Path(space_id): axum::extract::Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let u = require_user(&session).await?;
    let space = ObjectRef::new(ObjType::Space, space_id);
    if !state.authz.check(u.tenant_id, u.user_id, "manage", space).await? {
        return Err(AppError::Forbidden);
    }
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    // Grants on the space's pages, then on the space itself.
    sqlx::query(
        "delete from relationships where object_type = 'page' \
         and object_id in (select id from pages where space_id = $1)",
    )
    .bind(space_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("delete from relationships where object_type = 'space' and object_id = $1")
        .bind(space_id)
        .execute(&mut *tx)
        .await?;
    // Removing the space cascades its pages and cards (FK on delete cascade).
    sqlx::query("delete from spaces where id = $1")
        .bind(space_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
