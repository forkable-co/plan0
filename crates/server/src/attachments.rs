//! File attachments on pages. Bytes live in the configured object store (see
//! [`crate::storage`]); this module stores metadata in Postgres and streams the
//! bytes in and out. Authorization mirrors pages: `view` to read/list, `edit`
//! to upload/delete.

use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::Response;
use object_store::ObjectStoreExt;
use object_store::path::Path as StorePath;
use serde::{Deserialize, Serialize};
use tower_sessions::Session;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::AppState;
use crate::auth::require_user;
use crate::authz::{ObjType, ObjectRef};
use crate::error::AppError;

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct Attachment {
    id: Uuid,
    page_id: Uuid,
    filename: String,
    content_type: String,
    byte_size: i64,
    created_by: Uuid,
    /// RFC3339 timestamp.
    created_at: String,
}

const SELECT_META: &str = "select id, page_id, filename, content_type, byte_size, created_by, \
     to_char(created_at, 'YYYY-MM-DD\"T\"HH24:MI:SSOF') as created_at from attachments";

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct UploadQuery {
    /// Original file name, shown to users and used on download.
    filename: String,
}

/// Upload a file to a page. Requires `edit`. The raw request body is the file;
/// its `Content-Type` is recorded, and `?filename=` names it.
#[utoipa::path(
    post, path = "/v1/pages/{page_id}/attachments", tag = "attachments",
    params(("page_id" = Uuid, Path, description = "Page id"), UploadQuery),
    request_body(content = String, description = "Raw file bytes", content_type = "application/octet-stream"),
    responses((status = 201, body = Attachment), (status = 401), (status = 403), (status = 413))
)]
pub async fn upload_attachment(
    State(state): State<AppState>,
    session: Session,
    Path(page_id): Path<Uuid>,
    Query(q): Query<UploadQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<(StatusCode, Json<Attachment>), AppError> {
    let u = require_user(&session).await?;
    let page = ObjectRef::new(ObjType::Page, page_id);
    if !state.authz.check(u.tenant_id, u.user_id, "edit", page).await? {
        return Err(AppError::Forbidden);
    }

    let filename = sanitize_filename(&q.filename);
    if filename.is_empty() {
        return Err(AppError::BadRequest("filename is required"));
    }
    if body.is_empty() {
        return Err(AppError::BadRequest("empty file"));
    }
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .filter(|v| !v.is_empty())
        .unwrap_or("application/octet-stream")
        .to_string();
    let byte_size = body.len() as i64;

    // Key is tenant/page/attachment-id; the tenant prefix keeps instances and
    // tenants cleanly separated in a shared bucket.
    let id = Uuid::new_v4();
    let key = format!("{}/{}/{}", u.tenant_id, page_id, id);
    state
        .store
        .put(&StorePath::from(key.clone()), body.into())
        .await
        .map_err(anyhow::Error::from)?;

    // Record metadata; on failure, best-effort remove the just-written object so
    // we don't leak orphans.
    let insert = async {
        let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
        sqlx::query(
            "insert into attachments \
             (id, tenant_id, page_id, filename, content_type, byte_size, storage_key, created_by) \
             values ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(id)
        .bind(u.tenant_id)
        .bind(page_id)
        .bind(&filename)
        .bind(&content_type)
        .bind(byte_size)
        .bind(&key)
        .bind(u.user_id)
        .execute(&mut *tx)
        .await?;
        let row = sqlx::query_as::<_, Attachment>(sqlx::AssertSqlSafe(format!("{SELECT_META} where id = $1")))
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok::<_, AppError>(row)
    }
    .await;

    match insert {
        Ok(row) => Ok((StatusCode::CREATED, Json(row))),
        Err(e) => {
            let _ = state.store.delete(&StorePath::from(key)).await;
            Err(e)
        }
    }
}

/// List a page's attachments (metadata only). Requires `view`.
#[utoipa::path(get, path = "/v1/pages/{page_id}/attachments", tag = "attachments",
    params(("page_id" = Uuid, Path, description = "Page id")),
    responses((status = 200, body = [Attachment]), (status = 401), (status = 403)))]
pub async fn list_attachments(
    State(state): State<AppState>,
    session: Session,
    Path(page_id): Path<Uuid>,
) -> Result<Json<Vec<Attachment>>, AppError> {
    let u = require_user(&session).await?;
    let page = ObjectRef::new(ObjType::Page, page_id);
    if !state.authz.check(u.tenant_id, u.user_id, "view", page).await? {
        return Err(AppError::Forbidden);
    }
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let rows = sqlx::query_as::<_, Attachment>(sqlx::AssertSqlSafe(format!(
        "{SELECT_META} where page_id = $1 order by created_at"
    )))
    .bind(page_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(rows))
}

/// Download an attachment's bytes. Requires `view` on its page.
#[utoipa::path(get, path = "/v1/attachments/{attachment_id}", tag = "attachments",
    params(("attachment_id" = Uuid, Path, description = "Attachment id")),
    responses((status = 200, description = "File bytes"), (status = 401), (status = 403), (status = 404)))]
pub async fn download_attachment(
    State(state): State<AppState>,
    session: Session,
    Path(attachment_id): Path<Uuid>,
) -> Result<Response, AppError> {
    let u = require_user(&session).await?;
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let row: Option<(Uuid, String, String, String)> = sqlx::query_as(
        "select page_id, filename, content_type, storage_key from attachments where id = $1",
    )
    .bind(attachment_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let Some((page_id, filename, content_type, storage_key)) = row else {
        return Err(AppError::NotFound);
    };

    let page = ObjectRef::new(ObjType::Page, page_id);
    if !state.authz.check(u.tenant_id, u.user_id, "view", page).await? {
        return Err(AppError::Forbidden);
    }

    let bytes = state
        .store
        .get(&StorePath::from(storage_key))
        .await
        .map_err(anyhow::Error::from)?
        .bytes()
        .await
        .map_err(anyhow::Error::from)?;

    let disposition = format!("inline; filename=\"{}\"", sanitize_filename(&filename));
    Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .body(Body::from(bytes))
        .map_err(|e| AppError::Internal(e.into()))
}

/// Delete an attachment (metadata + bytes). Requires `edit` on its page.
#[utoipa::path(delete, path = "/v1/attachments/{attachment_id}", tag = "attachments",
    params(("attachment_id" = Uuid, Path, description = "Attachment id")),
    responses((status = 204), (status = 401), (status = 403), (status = 404)))]
pub async fn delete_attachment(
    State(state): State<AppState>,
    session: Session,
    Path(attachment_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let u = require_user(&session).await?;
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let row: Option<(Uuid, String)> =
        sqlx::query_as("select page_id, storage_key from attachments where id = $1")
            .bind(attachment_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some((page_id, storage_key)) = row else {
        return Err(AppError::NotFound);
    };
    let page = ObjectRef::new(ObjType::Page, page_id);
    if !state.authz.check(u.tenant_id, u.user_id, "edit", page).await? {
        return Err(AppError::Forbidden);
    }
    sqlx::query("delete from attachments where id = $1")
        .bind(attachment_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    // Remove the bytes after the row is gone; a leftover object is harmless.
    let _ = state.store.delete(&StorePath::from(storage_key)).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Strip path separators and control characters so a filename is safe to store
/// and to echo in a `Content-Disposition` header.
fn sanitize_filename(name: &str) -> String {
    name.trim()
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control() && *c != '"')
        .take(255)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::sanitize_filename;

    #[test]
    fn sanitize_strips_paths_and_quotes() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename("a\\b\\report.pdf"), "report.pdf");
        assert_eq!(sanitize_filename("na\"me.txt"), "name.txt");
        assert_eq!(sanitize_filename("  spaced.png  "), "spaced.png");
        assert!(sanitize_filename("///").is_empty());
    }
}
