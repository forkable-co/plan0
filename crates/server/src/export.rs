//! Tenant data export — no lock-in. An org admin can download the organisation's
//! entire content as a single JSON document: spaces, pages (with comments and
//! attachment metadata), board cards, members, groups, and the sharing graph.
//! Attachment bytes live in the object store and are referenced by id, not
//! inlined. Everything runs under the tenant's RLS scope.

use axum::body::Body;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::Response;
use serde_json::{Value, json};
use tower_sessions::Session;
use uuid::Uuid;

use crate::AppState;
use crate::auth::require_user;
use crate::authz::{ObjType, ObjectRef};
use crate::error::AppError;

/// Download the full tenant export as JSON. Requires org `manage`.
#[utoipa::path(get, path = "/v1/export", tag = "settings",
    responses((status = 200, description = "Full tenant export as JSON"),
              (status = 401), (status = 403)))]
pub async fn export(
    State(state): State<AppState>,
    session: Session,
) -> Result<Response, AppError> {
    let u = require_user(&session).await?;
    let org = ObjectRef::new(ObjType::Org, u.tenant_id);
    if !state.authz.check(u.tenant_id, u.user_id, "manage", org).await? {
        return Err(AppError::Forbidden);
    }

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;

    let (slug, name): (String, String) =
        sqlx::query_as("select slug, name from tenants where id = $1")
            .bind(u.tenant_id)
            .fetch_one(&mut *tx)
            .await?;

    let exported_at: String =
        sqlx::query_scalar("select to_char(now(), 'YYYY-MM-DD\"T\"HH24:MI:SSOF')")
            .fetch_one(&mut *tx)
            .await?;

    let members: Vec<(Uuid, String, String, String)> = sqlx::query_as(
        "select u.id, u.email, u.display_name, m.role from memberships m \
         join users u on u.id = m.user_id where m.tenant_id = $1 order by u.email",
    )
    .bind(u.tenant_id)
    .fetch_all(&mut *tx)
    .await?;

    let groups: Vec<(Uuid, String)> =
        sqlx::query_as("select id, name from groups order by name")
            .fetch_all(&mut *tx)
            .await?;

    let spaces: Vec<(Uuid, String, String, bool)> =
        sqlx::query_as("select id, slug, name, is_private from spaces order by name")
            .fetch_all(&mut *tx)
            .await?;

    let pages: Vec<(Uuid, Uuid, String, String, bool)> = sqlx::query_as(
        "select id, space_id, title, body, is_private from pages order by title",
    )
    .fetch_all(&mut *tx)
    .await?;

    let cards: Vec<(Uuid, Uuid, String, String, f64)> = sqlx::query_as(
        "select id, space_id, title, status, position from cards order by status, position",
    )
    .fetch_all(&mut *tx)
    .await?;

    let comments: Vec<(Uuid, Uuid, Uuid, String, String)> = sqlx::query_as(
        "select id, page_id, author_id, body, \
           to_char(created_at, 'YYYY-MM-DD\"T\"HH24:MI:SSOF') from comments order by created_at",
    )
    .fetch_all(&mut *tx)
    .await?;

    let attachments: Vec<(Uuid, Uuid, String, String, i64)> = sqlx::query_as(
        "select id, page_id, filename, content_type, byte_size from attachments \
         order by created_at",
    )
    .fetch_all(&mut *tx)
    .await?;

    // The sharing graph (owner/editor/viewer/admin/member grants and group
    // memberships); `parent` structural tuples are omitted as derivable.
    let grants: Vec<(String, Uuid, String, String, Uuid, String)> = sqlx::query_as(
        "select object_type, object_id, relation, subject_type, subject_id, subject_relation \
         from relationships where relation <> 'parent' order by object_type, relation",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    // Stitch into a nested document.
    let comments_json = |page_id: Uuid| -> Vec<Value> {
        comments
            .iter()
            .filter(|c| c.1 == page_id)
            .map(|c| json!({ "id": c.0, "author_id": c.2, "body": c.3, "created_at": c.4 }))
            .collect()
    };
    let attachments_json = |page_id: Uuid| -> Vec<Value> {
        attachments
            .iter()
            .filter(|a| a.1 == page_id)
            .map(|a| json!({ "id": a.0, "filename": a.2, "content_type": a.3, "byte_size": a.4 }))
            .collect()
    };

    let spaces_json: Vec<Value> = spaces
        .iter()
        .map(|s| {
            let pages_json: Vec<Value> = pages
                .iter()
                .filter(|p| p.1 == s.0)
                .map(|p| {
                    json!({
                        "id": p.0, "title": p.2, "body": p.3, "is_private": p.4,
                        "comments": comments_json(p.0),
                        "attachments": attachments_json(p.0),
                    })
                })
                .collect();
            let cards_json: Vec<Value> = cards
                .iter()
                .filter(|c| c.1 == s.0)
                .map(|c| json!({ "id": c.0, "title": c.2, "status": c.3, "position": c.4 }))
                .collect();
            json!({
                "id": s.0, "slug": s.1, "name": s.2, "is_private": s.3,
                "pages": pages_json, "cards": cards_json,
            })
        })
        .collect();

    let doc = json!({
        "format": "plan0.export",
        "version": 1,
        "exported_at": exported_at,
        "org": { "id": u.tenant_id, "slug": slug, "name": name },
        "members": members.iter().map(|m| json!({
            "id": m.0, "email": m.1, "display_name": m.2, "role": m.3
        })).collect::<Vec<_>>(),
        "groups": groups.iter().map(|g| json!({ "id": g.0, "name": g.1 })).collect::<Vec<_>>(),
        "spaces": spaces_json,
        "grants": grants.iter().map(|g| json!({
            "object_type": g.0, "object_id": g.1, "relation": g.2,
            "subject_type": g.3, "subject_id": g.4, "subject_relation": g.5
        })).collect::<Vec<_>>(),
    });

    let bytes = serde_json::to_vec_pretty(&doc).map_err(|e| AppError::Internal(e.into()))?;
    let filename = format!("plan0-export-{}.json", slug);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::CONTENT_DISPOSITION, format!("attachment; filename=\"{filename}\""))
        .body(Body::from(bytes))
        .map_err(|e| AppError::Internal(e.into()))
}
