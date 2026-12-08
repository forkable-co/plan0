//! Page endpoints — resources nested under a space, authorization-enforced.

use axum::Json;
use axum::extract::{Path, State};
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
pub struct Page {
    id: Uuid,
    tenant_id: Uuid,
    space_id: Uuid,
    title: String,
    body: String,
    /// When true, the page does not inherit view/edit from its space; only
    /// direct grants and space managers reach it.
    is_private: bool,
}

#[derive(Deserialize, ToSchema)]
pub struct SetPrivacy {
    is_private: bool,
}

#[derive(Deserialize, ToSchema)]
pub struct CreatePage {
    title: String,
    #[serde(default)]
    body: String,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdatePage {
    title: String,
    body: String,
}

/// Create a page in a space. Requires `edit` on the space; writes the
/// `page#parent@space` tuple so page-level permissions inherit from the space.
#[utoipa::path(
    post, path = "/v1/spaces/{space_id}/pages", request_body = CreatePage, tag = "pages",
    params(("space_id" = Uuid, Path, description = "Parent space id")),
    responses((status = 201, body = Page), (status = 401), (status = 403))
)]
pub async fn create_page(
    State(state): State<AppState>,
    session: Session,
    Path(space_id): Path<Uuid>,
    Json(req): Json<CreatePage>,
) -> Result<(StatusCode, Json<Page>), AppError> {
    let u = require_user(&session).await?;
    let space = ObjectRef::new(ObjType::Space, space_id);
    if !state.authz.check(u.tenant_id, u.user_id, "edit", space).await? {
        return Err(AppError::Forbidden);
    }

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let page = insert_page(&mut tx, u.tenant_id, space_id, &req.title, &req.body).await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(page)))
}

/// Insert a page and its `parent` (→ space) tuple, within an existing
/// tenant-scoped transaction. Shared by `create_page` and space templates.
pub(crate) async fn insert_page(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    tenant_id: Uuid,
    space_id: Uuid,
    title: &str,
    body: &str,
) -> Result<Page, AppError> {
    let page = sqlx::query_as::<_, Page>(
        "insert into pages (tenant_id, space_id, title, body) values ($1, $2, $3, $4) \
         returning id, tenant_id, space_id, title, body, is_private",
    )
    .bind(tenant_id)
    .bind(space_id)
    .bind(title)
    .bind(body)
    .fetch_one(&mut **tx)
    .await?;
    sqlx::query(
        "insert into relationships \
         (tenant_id, object_type, object_id, relation, subject_type, subject_id) \
         values ($1, 'page', $2, 'parent', 'space', $3)",
    )
    .bind(tenant_id)
    .bind(page.id)
    .bind(space_id)
    .execute(&mut **tx)
    .await?;
    Ok(page)
}

/// List pages in a space the caller may `view`.
#[utoipa::path(
    get, path = "/v1/spaces/{space_id}/pages", tag = "pages",
    params(("space_id" = Uuid, Path, description = "Parent space id")),
    responses((status = 200, body = [Page]), (status = 401), (status = 403))
)]
pub async fn list_pages(
    State(state): State<AppState>,
    session: Session,
    Path(space_id): Path<Uuid>,
) -> Result<Json<Vec<Page>>, AppError> {
    let u = require_user(&session).await?;
    let space = ObjectRef::new(ObjType::Space, space_id);
    if !state.authz.check(u.tenant_id, u.user_id, "view", space).await? {
        return Err(AppError::Forbidden);
    }

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let all = sqlx::query_as::<_, Page>(
        "select id, tenant_id, space_id, title, body, is_private from pages \
         where space_id = $1 order by title",
    )
    .bind(space_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut visible = Vec::with_capacity(all.len());
    for p in all {
        let obj = ObjectRef::new(ObjType::Page, p.id);
        if state.authz.check(u.tenant_id, u.user_id, "view", obj).await? {
            visible.push(p);
        }
    }
    Ok(Json(visible))
}

/// Update a page's title/body. Requires `edit` on the page.
#[utoipa::path(
    put, path = "/v1/pages/{page_id}", request_body = UpdatePage, tag = "pages",
    params(("page_id" = Uuid, Path, description = "Page id")),
    responses((status = 200, body = Page), (status = 401), (status = 403), (status = 404))
)]
pub async fn update_page(
    State(state): State<AppState>,
    session: Session,
    Path(page_id): Path<Uuid>,
    Json(req): Json<UpdatePage>,
) -> Result<Json<Page>, AppError> {
    let u = require_user(&session).await?;
    let page = ObjectRef::new(ObjType::Page, page_id);
    if !state.authz.check(u.tenant_id, u.user_id, "edit", page).await? {
        return Err(AppError::Forbidden);
    }

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let updated = sqlx::query_as::<_, Page>(
        "update pages set title = $1, body = $2 where id = $3 \
         returning id, tenant_id, space_id, title, body, is_private",
    )
    .bind(&req.title)
    .bind(&req.body)
    .bind(page_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;

    updated.map(Json).ok_or(AppError::NotFound)
}

/// Mark a page private or public. Requires `edit` on the page. Making a page
/// private stops it inheriting view/edit from the space; space managers (owner /
/// org admin) still reach it, so governance access is never lost.
#[utoipa::path(
    put, path = "/v1/pages/{page_id}/privacy", request_body = SetPrivacy, tag = "pages",
    params(("page_id" = Uuid, Path, description = "Page id")),
    responses((status = 200, body = Page), (status = 401), (status = 403), (status = 404))
)]
pub async fn set_privacy(
    State(state): State<AppState>,
    session: Session,
    Path(page_id): Path<Uuid>,
    Json(req): Json<SetPrivacy>,
) -> Result<Json<Page>, AppError> {
    let u = require_user(&session).await?;
    let page = ObjectRef::new(ObjType::Page, page_id);
    if !state.authz.check(u.tenant_id, u.user_id, "edit", page).await? {
        return Err(AppError::Forbidden);
    }

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let updated = sqlx::query_as::<_, Page>(
        "update pages set is_private = $1 where id = $2 \
         returning id, tenant_id, space_id, title, body, is_private",
    )
    .bind(req.is_private)
    .bind(page_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;

    updated.map(Json).ok_or(AppError::NotFound)
}

/// Delete a page (and its access grants). Requires `edit` on the page.
#[utoipa::path(delete, path = "/v1/pages/{page_id}", tag = "pages",
    params(("page_id" = Uuid, Path, description = "Page id")),
    responses((status = 204), (status = 401), (status = 403)))]
pub async fn delete_page(
    State(state): State<AppState>,
    session: Session,
    Path(page_id): Path<Uuid>,
) -> Result<axum::http::StatusCode, AppError> {
    let u = require_user(&session).await?;
    let page = ObjectRef::new(ObjType::Page, page_id);
    if !state.authz.check(u.tenant_id, u.user_id, "edit", page).await? {
        return Err(AppError::Forbidden);
    }
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    sqlx::query("delete from relationships where object_type = 'page' and object_id = $1")
        .bind(page_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("delete from pages where id = $1")
        .bind(page_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}
