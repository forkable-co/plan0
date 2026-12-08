//! Groups (teams). Membership is a `group#member@user` relationship tuple;
//! granting a group access is handled by the grants API (subject_type = group).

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
pub struct Group {
    id: Uuid,
    tenant_id: Uuid,
    name: String,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateGroup {
    name: String,
}

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct GroupMember {
    user_id: Uuid,
    email: String,
    display_name: String,
}

#[derive(Deserialize, ToSchema)]
pub struct AddGroupMember {
    user_id: Uuid,
}

fn org_of(u: &CurrentUser) -> ObjectRef {
    ObjectRef::new(ObjType::Org, u.tenant_id)
}

async fn require_org(state: &AppState, u: &CurrentUser, perm: &str) -> Result<(), AppError> {
    if state.authz.check(u.tenant_id, u.user_id, perm, org_of(u)).await? {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

#[utoipa::path(get, path = "/v1/groups", tag = "groups",
    responses((status = 200, body = [Group]), (status = 401), (status = 403)))]
pub async fn list_groups(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<Vec<Group>>, AppError> {
    let u = require_user(&session).await?;
    require_org(&state, &u, "view").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let groups = sqlx::query_as::<_, Group>("select id, tenant_id, name from groups order by name")
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(groups))
}

#[utoipa::path(post, path = "/v1/groups", request_body = CreateGroup, tag = "groups",
    responses((status = 201, body = Group), (status = 401), (status = 403)))]
pub async fn create_group(
    State(state): State<AppState>,
    session: Session,
    Json(req): Json<CreateGroup>,
) -> Result<(StatusCode, Json<Group>), AppError> {
    let u = require_user(&session).await?;
    require_org(&state, &u, "manage").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let group = sqlx::query_as::<_, Group>(
        "insert into groups (tenant_id, name) values ($1, $2) returning id, tenant_id, name",
    )
    .bind(u.tenant_id)
    .bind(&req.name)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(group)))
}

#[utoipa::path(delete, path = "/v1/groups/{group_id}", tag = "groups",
    params(("group_id" = Uuid, Path, description = "Group id")),
    responses((status = 204), (status = 401), (status = 403)))]
pub async fn delete_group(
    State(state): State<AppState>,
    session: Session,
    Path(group_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let u = require_user(&session).await?;
    require_org(&state, &u, "manage").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    // Remove the group's memberships and any grants made to the group.
    sqlx::query(
        "delete from relationships where (object_type = 'group' and object_id = $1) \
         or (subject_type = 'group' and subject_id = $1)",
    )
    .bind(group_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("delete from groups where id = $1")
        .bind(group_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/v1/groups/{group_id}/members", tag = "groups",
    params(("group_id" = Uuid, Path, description = "Group id")),
    responses((status = 200, body = [GroupMember]), (status = 401), (status = 403)))]
pub async fn list_group_members(
    State(state): State<AppState>,
    session: Session,
    Path(group_id): Path<Uuid>,
) -> Result<Json<Vec<GroupMember>>, AppError> {
    let u = require_user(&session).await?;
    require_org(&state, &u, "view").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let members = sqlx::query_as::<_, GroupMember>(
        "select u.id as user_id, u.email, u.display_name \
         from relationships r join users u on u.id = r.subject_id \
         where r.object_type = 'group' and r.object_id = $1 \
           and r.relation = 'member' and r.subject_type = 'user' order by u.email",
    )
    .bind(group_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(members))
}

#[utoipa::path(post, path = "/v1/groups/{group_id}/members", request_body = AddGroupMember,
    tag = "groups", params(("group_id" = Uuid, Path, description = "Group id")),
    responses((status = 201), (status = 401), (status = 403)))]
pub async fn add_group_member(
    State(state): State<AppState>,
    session: Session,
    Path(group_id): Path<Uuid>,
    Json(req): Json<AddGroupMember>,
) -> Result<StatusCode, AppError> {
    let u = require_user(&session).await?;
    require_org(&state, &u, "manage").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    sqlx::query(
        "insert into relationships \
         (tenant_id, object_type, object_id, relation, subject_type, subject_id) \
         values ($1, 'group', $2, 'member', 'user', $3) on conflict do nothing",
    )
    .bind(u.tenant_id)
    .bind(group_id)
    .bind(req.user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::CREATED)
}

#[utoipa::path(delete, path = "/v1/groups/{group_id}/members/{user_id}", tag = "groups",
    params(("group_id" = Uuid, Path, description = "Group id"),
           ("user_id" = Uuid, Path, description = "User id")),
    responses((status = 204), (status = 401), (status = 403)))]
pub async fn remove_group_member(
    State(state): State<AppState>,
    session: Session,
    Path((group_id, user_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, AppError> {
    let u = require_user(&session).await?;
    require_org(&state, &u, "manage").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    sqlx::query(
        "delete from relationships where object_type = 'group' and object_id = $1 \
         and relation = 'member' and subject_type = 'user' and subject_id = $2",
    )
    .bind(group_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
