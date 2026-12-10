//! Comments on pages. Anyone who can `view` the page may comment; a comment is
//! deletable by its author or anyone who can `edit` the page.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tower_sessions::Session;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::AppState;
use crate::auth::require_user;
use crate::authz::{ObjType, ObjectRef};
use crate::error::AppError;

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct Comment {
    id: Uuid,
    page_id: Uuid,
    author_id: Uuid,
    author_name: String,
    body: String,
    /// RFC3339 timestamp.
    created_at: String,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateComment {
    body: String,
}

const LIST_SQL: &str = "select c.id, c.page_id, c.author_id, u.display_name as author_name, \
     c.body, to_char(c.created_at, 'YYYY-MM-DD\"T\"HH24:MI:SSOF') as created_at \
     from comments c join users u on u.id = c.author_id";

#[utoipa::path(get, path = "/v1/pages/{page_id}/comments", tag = "comments",
    params(("page_id" = Uuid, Path, description = "Page id")),
    responses((status = 200, body = [Comment]), (status = 401), (status = 403)))]
pub async fn list_comments(
    State(state): State<AppState>,
    session: Session,
    Path(page_id): Path<Uuid>,
) -> Result<Json<Vec<Comment>>, AppError> {
    let u = require_user(&session).await?;
    let page = ObjectRef::new(ObjType::Page, page_id);
    if !state.authz.check(u.tenant_id, u.user_id, "view", page).await? {
        return Err(AppError::Forbidden);
    }
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let comments = sqlx::query_as::<_, Comment>(sqlx::AssertSqlSafe(format!(
        "{LIST_SQL} where c.page_id = $1 order by c.created_at"
    )))
    .bind(page_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(comments))
}

#[utoipa::path(post, path = "/v1/pages/{page_id}/comments", request_body = CreateComment,
    tag = "comments", params(("page_id" = Uuid, Path, description = "Page id")),
    responses((status = 201, body = Comment), (status = 401), (status = 403)))]
pub async fn create_comment(
    State(state): State<AppState>,
    session: Session,
    Path(page_id): Path<Uuid>,
    Json(req): Json<CreateComment>,
) -> Result<(StatusCode, Json<Comment>), AppError> {
    let u = require_user(&session).await?;
    let page = ObjectRef::new(ObjType::Page, page_id);
    if !state.authz.check(u.tenant_id, u.user_id, "view", page).await? {
        return Err(AppError::Forbidden);
    }
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let id: Uuid = sqlx::query_scalar(
        "insert into comments (tenant_id, page_id, author_id, body) values ($1, $2, $3, $4) \
         returning id",
    )
    .bind(u.tenant_id)
    .bind(page_id)
    .bind(u.user_id)
    .bind(&req.body)
    .fetch_one(&mut *tx)
    .await?;
    let comment = sqlx::query_as::<_, Comment>(sqlx::AssertSqlSafe(format!("{LIST_SQL} where c.id = $1")))
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(comment)))
}

#[utoipa::path(delete, path = "/v1/comments/{comment_id}", tag = "comments",
    params(("comment_id" = Uuid, Path, description = "Comment id")),
    responses((status = 204), (status = 401), (status = 403), (status = 404)))]
pub async fn delete_comment(
    State(state): State<AppState>,
    session: Session,
    Path(comment_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let u = require_user(&session).await?;
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let row: Option<(Uuid, Uuid)> =
        sqlx::query_as("select page_id, author_id from comments where id = $1")
            .bind(comment_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((page_id, author_id)) = row else {
        return Err(AppError::NotFound);
    };
    let page = ObjectRef::new(ObjType::Page, page_id);
    let allowed = author_id == u.user_id
        || state.authz.check(u.tenant_id, u.user_id, "edit", page).await?;
    if !allowed {
        return Err(AppError::Forbidden);
    }
    sqlx::query("delete from comments where id = $1")
        .bind(comment_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
