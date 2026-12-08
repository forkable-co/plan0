//! Org membership management — the user directory the share UI grants against.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tower_sessions::Session;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::AppState;
use crate::auth::{CurrentUser, require_user};
use crate::authz::{ObjType, ObjectRef};
use crate::error::AppError;

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct Member {
    user_id: Uuid,
    email: String,
    display_name: String,
    role: String,
}

#[derive(Deserialize, ToSchema)]
pub struct AddMember {
    email: String,
    role: String,
}

pub(crate) fn valid_role(role: &str) -> bool {
    role == "admin" || role == "member"
}

fn org_of(u: &CurrentUser) -> ObjectRef {
    ObjectRef::new(ObjType::Org, u.tenant_id)
}

/// Upsert a user's org membership and keep the `org#admin`/`org#member` authz
/// tuple in sync with the single role. The transaction must already be in the
/// tenant's RLS scope. Shared by `add_member` and invitation acceptance.
pub(crate) async fn upsert_membership(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    tenant_id: Uuid,
    user_id: Uuid,
    role: &str,
) -> Result<(), AppError> {
    sqlx::query(
        "insert into memberships (tenant_id, user_id, role) values ($1, $2, $3) \
         on conflict (tenant_id, user_id) do update set role = excluded.role",
    )
    .bind(tenant_id)
    .bind(user_id)
    .bind(role)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "delete from relationships where object_type = 'org' and object_id = $1 \
         and subject_type = 'user' and subject_id = $2 and relation in ('admin','member')",
    )
    .bind(tenant_id)
    .bind(user_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "insert into relationships \
         (tenant_id, object_type, object_id, relation, subject_type, subject_id) \
         values ($1, 'org', $1, $2, 'user', $3)",
    )
    .bind(tenant_id)
    .bind(role)
    .bind(user_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// List the org's members.
#[utoipa::path(get, path = "/v1/members", tag = "members",
    responses((status = 200, body = [Member]), (status = 401), (status = 403)))]
pub async fn list_members(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<Vec<Member>>, AppError> {
    let u = require_user(&session).await?;
    if !state.authz.check(u.tenant_id, u.user_id, "view", org_of(&u)).await? {
        return Err(AppError::Forbidden);
    }
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let members = sqlx::query_as::<_, Member>(
        "select u.id as user_id, u.email, u.display_name, m.role \
         from memberships m join users u on u.id = m.user_id order by u.email",
    )
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(members))
}

/// Add an existing user (by email) to the org with a role. Requires org `manage`.
/// (Email-invite tokens for users who haven't signed up yet are a follow-up.)
#[utoipa::path(post, path = "/v1/members", request_body = AddMember, tag = "members",
    responses((status = 201, body = Member), (status = 400), (status = 401),
              (status = 403), (status = 404)))]
pub async fn add_member(
    State(state): State<AppState>,
    session: Session,
    Json(req): Json<AddMember>,
) -> Result<(StatusCode, Json<Member>), AppError> {
    let u = require_user(&session).await?;
    if !valid_role(&req.role) {
        return Err(AppError::BadRequest("role must be 'admin' or 'member'"));
    }
    if !state.authz.check(u.tenant_id, u.user_id, "manage", org_of(&u)).await? {
        return Err(AppError::Forbidden);
    }

    let user = sqlx::query_as::<_, (Uuid, String, String)>(
        "select id, email, display_name from users where email = $1",
    )
    .bind(&req.email)
    .fetch_optional(&state.pool)
    .await?;
    let Some((user_id, email, display_name)) = user else {
        return Err(AppError::NotFound);
    };

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    upsert_membership(&mut tx, u.tenant_id, user_id, &req.role).await?;
    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(Member { user_id, email, display_name, role: req.role }),
    ))
}

/// Remove a member from the org. Requires org `manage`.
#[utoipa::path(delete, path = "/v1/members/{user_id}", tag = "members",
    params(("user_id" = Uuid, Path, description = "User id")),
    responses((status = 204), (status = 401), (status = 403)))]
pub async fn remove_member(
    State(state): State<AppState>,
    session: Session,
    Path(user_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let u = require_user(&session).await?;
    if !state.authz.check(u.tenant_id, u.user_id, "manage", org_of(&u)).await? {
        return Err(AppError::Forbidden);
    }
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    sqlx::query("delete from memberships where user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "delete from relationships where object_type = 'org' and object_id = $1 \
         and subject_type = 'user' and subject_id = $2",
    )
    .bind(u.tenant_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
