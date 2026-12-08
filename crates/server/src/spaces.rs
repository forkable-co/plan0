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
    pub(crate) id: Uuid,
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

#[derive(Deserialize, ToSchema)]
pub struct SpacePrivacy {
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
    let space =
        insert_space(&mut tx, u.tenant_id, u.user_id, &req.slug, &req.name, req.is_private).await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(space)))
}

/// Insert a space plus its `parent` (→ org) and `owner` (→ creator) tuples,
/// within an existing tenant-scoped transaction. Shared by `create_space` and
/// space templates. A duplicate slug maps to a 409.
pub(crate) async fn insert_space(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    tenant_id: Uuid,
    owner: Uuid,
    slug: &str,
    name: &str,
    is_private: bool,
) -> Result<Space, AppError> {
    let space = sqlx::query_as::<_, Space>(
        "insert into spaces (tenant_id, slug, name, is_private) values ($1, $2, $3, $4) \
         returning id, tenant_id, slug, name, is_private",
    )
    .bind(tenant_id)
    .bind(slug)
    .bind(name)
    .bind(is_private)
    .fetch_one(&mut **tx)
    .await
    .map_err(|e| {
        if e.as_database_error().map(|d| d.is_unique_violation()).unwrap_or(false) {
            AppError::Conflict("a space with that slug already exists")
        } else {
            e.into()
        }
    })?;

    sqlx::query(
        "insert into relationships \
         (tenant_id, object_type, object_id, relation, subject_type, subject_id) \
         values ($1, 'space', $2, 'parent', 'org', $3)",
    )
    .bind(tenant_id)
    .bind(space.id)
    .bind(tenant_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "insert into relationships \
         (tenant_id, object_type, object_id, relation, subject_type, subject_id) \
         values ($1, 'space', $2, 'owner', 'user', $3)",
    )
    .bind(tenant_id)
    .bind(space.id)
    .bind(owner)
    .execute(&mut **tx)
    .await?;

    Ok(space)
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

/// Mark a space restricted (private) or open. Requires `manage` on the space.
/// A restricted space no longer inherits view from the org, so general members
/// can't see it; org admins and directly-granted people still can.
#[utoipa::path(
    put, path = "/v1/spaces/{space_id}/privacy", operation_id = "set_space_privacy",
    request_body = SpacePrivacy, tag = "spaces",
    params(("space_id" = Uuid, Path, description = "Space id")),
    responses((status = 200, body = Space), (status = 401), (status = 403), (status = 404))
)]
pub async fn set_privacy(
    State(state): State<AppState>,
    session: Session,
    axum::extract::Path(space_id): axum::extract::Path<Uuid>,
    Json(req): Json<SpacePrivacy>,
) -> Result<Json<Space>, AppError> {
    let u = require_user(&session).await?;
    let space = ObjectRef::new(ObjType::Space, space_id);
    if !state.authz.check(u.tenant_id, u.user_id, "manage", space).await? {
        return Err(AppError::Forbidden);
    }
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let updated = sqlx::query_as::<_, Space>(
        "update spaces set is_private = $1 where id = $2 \
         returning id, tenant_id, slug, name, is_private",
    )
    .bind(req.is_private)
    .bind(space_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    updated.map(Json).ok_or(AppError::NotFound)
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
