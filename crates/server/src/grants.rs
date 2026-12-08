//! Granting and revoking access — how teams and scoped guests get permissions.
//!
//! A grant writes a relationship tuple (`object#relation@user`); a revoke
//! removes it. Both require `manage` on the target object, so only owners/admins
//! can change who has access.

use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tower_sessions::Session;
use uuid::Uuid;

use crate::AppState;
use crate::auth::{CurrentUser, require_user};
use crate::authz::{ObjType, ObjectRef};
use crate::error::AppError;
use utoipa::{IntoParams, ToSchema};

fn default_subject_type() -> String {
    "user".into()
}

/// '' for a user subject, 'member' for a group userset.
fn subject_relation_for(subject_type: &str) -> &'static str {
    if subject_type == "group" { "member" } else { "" }
}

#[derive(Deserialize, ToSchema)]
pub struct GrantReq {
    object_type: String,
    object_id: Uuid,
    relation: String,
    subject_id: Uuid,
    #[serde(default = "default_subject_type")]
    subject_type: String,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct GrantKey {
    object_type: String,
    object_id: Uuid,
    relation: String,
    subject_id: Uuid,
    #[serde(default = "default_subject_type")]
    subject_type: String,
}

fn parse_object(object_type: &str, object_id: Uuid) -> Result<ObjectRef, AppError> {
    let typ = ObjType::from_tag(object_type).ok_or(AppError::BadRequest("unknown object_type"))?;
    Ok(ObjectRef::new(typ, object_id))
}

/// Only these (object type, relation) pairs may be granted to a user. Structural
/// relations (`parent`) and group usersets are intentionally excluded.
fn relation_grantable(typ: ObjType, relation: &str) -> bool {
    matches!(
        (typ, relation),
        (ObjType::Org, "admin")
            | (ObjType::Org, "member")
            | (ObjType::Space, "owner")
            | (ObjType::Space, "editor")
            | (ObjType::Space, "viewer")
            | (ObjType::Page, "editor")
            | (ObjType::Page, "viewer")
    )
}

async fn require_manage(
    state: &AppState,
    u: CurrentUser,
    object: ObjectRef,
) -> Result<(), AppError> {
    if state.authz.check(u.tenant_id, u.user_id, "manage", object).await? {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

#[utoipa::path(post, path = "/v1/grants", request_body = GrantReq, tag = "grants",
    responses((status = 201), (status = 400), (status = 401), (status = 403)))]
pub async fn grant(
    State(state): State<AppState>,
    session: Session,
    Json(req): Json<GrantReq>,
) -> Result<StatusCode, AppError> {
    let u = require_user(&session).await?;
    let object = parse_object(&req.object_type, req.object_id)?;
    if !relation_grantable(object.typ, &req.relation) {
        return Err(AppError::BadRequest("relation not grantable on this object type"));
    }
    if req.subject_type != "user" && req.subject_type != "group" {
        return Err(AppError::BadRequest("subject_type must be 'user' or 'group'"));
    }
    require_manage(&state, u, object).await?;

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    sqlx::query(
        "insert into relationships \
         (tenant_id, object_type, object_id, relation, subject_type, subject_id, subject_relation) \
         values ($1, $2, $3, $4, $5, $6, $7) on conflict do nothing",
    )
    .bind(u.tenant_id)
    .bind(object.typ.as_str())
    .bind(object.id)
    .bind(&req.relation)
    .bind(&req.subject_type)
    .bind(req.subject_id)
    .bind(subject_relation_for(&req.subject_type))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::CREATED)
}

#[utoipa::path(delete, path = "/v1/grants", params(GrantKey), tag = "grants",
    responses((status = 204), (status = 401), (status = 403)))]
pub async fn revoke(
    State(state): State<AppState>,
    session: Session,
    Query(req): Query<GrantKey>,
) -> Result<StatusCode, AppError> {
    let u = require_user(&session).await?;
    let object = parse_object(&req.object_type, req.object_id)?;
    require_manage(&state, u, object).await?;

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    sqlx::query(
        "delete from relationships where tenant_id = $1 and object_type = $2 and object_id = $3 \
         and relation = $4 and subject_type = $5 and subject_id = $6 and subject_relation = $7",
    )
    .bind(u.tenant_id)
    .bind(object.typ.as_str())
    .bind(object.id)
    .bind(&req.relation)
    .bind(&req.subject_type)
    .bind(req.subject_id)
    .bind(subject_relation_for(&req.subject_type))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct GrantQuery {
    object_type: String,
    object_id: Uuid,
}

#[derive(Serialize, sqlx::FromRow, ToSchema)]
pub struct GrantRow {
    relation: String,
    subject_type: String,
    subject_id: Uuid,
    subject_relation: String,
}

/// List the relationship tuples on an object (requires `manage`).
#[utoipa::path(get, path = "/v1/grants", params(GrantQuery), tag = "grants",
    responses((status = 200, body = [GrantRow]), (status = 401), (status = 403)))]
pub async fn list_grants(
    State(state): State<AppState>,
    session: Session,
    Query(q): Query<GrantQuery>,
) -> Result<Json<Vec<GrantRow>>, AppError> {
    let u = require_user(&session).await?;
    let object = parse_object(&q.object_type, q.object_id)?;
    require_manage(&state, u, object).await?;

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let rows = sqlx::query_as::<_, GrantRow>(
        "select relation, subject_type, subject_id, subject_relation from relationships \
         where object_type = $1 and object_id = $2 order by relation, subject_id",
    )
    .bind(object.typ.as_str())
    .bind(object.id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(rows))
}
