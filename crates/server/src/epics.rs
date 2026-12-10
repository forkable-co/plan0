//! Epics — large bodies of work that group cards within a space (by *what*,
//! orthogonal to sprints). Authorized via the parent space; no tuples of their
//! own, exactly like cards.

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
pub struct Epic {
    id: Uuid,
    tenant_id: Uuid,
    space_id: Uuid,
    title: String,
    description: String,
    color: String,
    status: String,
    /// Optional programme this epic rolls up into (tenant-level).
    programme_id: Option<Uuid>,
    position: f64,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateEpic {
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default = "default_color")]
    color: String,
    #[serde(default = "default_status")]
    status: String,
    #[serde(default)]
    programme_id: Option<Uuid>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateEpic {
    title: String,
    description: String,
    color: String,
    status: String,
    position: f64,
    #[serde(default)]
    programme_id: Option<Uuid>,
}

fn default_color() -> String {
    "slate".into()
}

fn default_status() -> String {
    "planned".into()
}

fn valid_status(s: &str) -> bool {
    matches!(s, "planned" | "active" | "done")
}

/// Check `perm` on an epic's parent space, by the epic id.
async fn authorize_epic(
    state: &AppState,
    user: CurrentUser,
    epic_id: Uuid,
    perm: &str,
) -> Result<(), AppError> {
    let mut tx = crate::db::begin_tenant(&state.pool, user.tenant_id).await?;
    let space_id: Option<Uuid> = sqlx::query_scalar("select space_id from epics where id = $1")
        .bind(epic_id)
        .fetch_optional(&mut *tx)
        .await?;
    tx.commit().await?;
    let Some(space_id) = space_id else {
        return Err(AppError::NotFound);
    };
    let space = ObjectRef::new(ObjType::Space, space_id);
    if !state.authz.check(user.tenant_id, user.user_id, perm, space).await? {
        return Err(AppError::Forbidden);
    }
    Ok(())
}

/// List a space's epics (requires `view`). Shared by the REST handler and the command layer.
pub(crate) async fn list_epics_core(
    state: &AppState,
    user: CurrentUser,
    space_id: Uuid,
) -> Result<Vec<Epic>, AppError> {
    let space = ObjectRef::new(ObjType::Space, space_id);
    if !state.authz.check(user.tenant_id, user.user_id, "view", space).await? {
        return Err(AppError::Forbidden);
    }
    let mut tx = crate::db::begin_tenant(&state.pool, user.tenant_id).await?;
    let epics = sqlx::query_as::<_, Epic>(
        "select id, tenant_id, space_id, title, description, color, status, programme_id, position \
         from epics where space_id = $1 order by position, created_at",
    )
    .bind(space_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(epics)
}

/// Create an epic (requires `edit`). Shared by the REST handler and the command layer.
pub(crate) async fn create_epic_core(
    state: &AppState,
    user: CurrentUser,
    space_id: Uuid,
    req: CreateEpic,
) -> Result<Epic, AppError> {
    if !valid_status(&req.status) {
        return Err(AppError::BadRequest("status must be planned, active or done"));
    }
    let space = ObjectRef::new(ObjType::Space, space_id);
    if !state.authz.check(user.tenant_id, user.user_id, "edit", space).await? {
        return Err(AppError::Forbidden);
    }
    let mut tx = crate::db::begin_tenant(&state.pool, user.tenant_id).await?;
    let epic = sqlx::query_as::<_, Epic>(
        "insert into epics \
           (tenant_id, space_id, title, description, color, status, programme_id, position) \
         values ($1, $2, $3, $4, $5, $6, $7, \
           (select coalesce(max(position), 0) + 1 from epics where space_id = $2)) \
         returning id, tenant_id, space_id, title, description, color, status, programme_id, position",
    )
    .bind(user.tenant_id)
    .bind(space_id)
    .bind(&req.title)
    .bind(&req.description)
    .bind(&req.color)
    .bind(&req.status)
    .bind(req.programme_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(epic)
}

/// Update an epic (requires `edit` on its space). Shared by the REST handler and the command layer.
pub(crate) async fn update_epic_core(
    state: &AppState,
    user: CurrentUser,
    epic_id: Uuid,
    req: UpdateEpic,
) -> Result<Epic, AppError> {
    if !valid_status(&req.status) {
        return Err(AppError::BadRequest("status must be planned, active or done"));
    }
    authorize_epic(state, user, epic_id, "edit").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, user.tenant_id).await?;
    let epic = sqlx::query_as::<_, Epic>(
        "update epics set title = $1, description = $2, color = $3, status = $4, \
                position = $5, programme_id = $6 where id = $7 \
         returning id, tenant_id, space_id, title, description, color, status, programme_id, position",
    )
    .bind(&req.title)
    .bind(&req.description)
    .bind(&req.color)
    .bind(&req.status)
    .bind(req.position)
    .bind(req.programme_id)
    .bind(epic_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(epic)
}

/// Delete an epic (requires `edit` on its space). Shared by the REST handler and the command layer.
pub(crate) async fn delete_epic_core(
    state: &AppState,
    user: CurrentUser,
    epic_id: Uuid,
) -> Result<(), AppError> {
    authorize_epic(state, user, epic_id, "edit").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, user.tenant_id).await?;
    sqlx::query("delete from epics where id = $1").bind(epic_id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

#[utoipa::path(get, path = "/v1/spaces/{space_id}/epics", tag = "epics",
    params(("space_id" = Uuid, Path, description = "Space id")),
    responses((status = 200, body = [Epic]), (status = 401), (status = 403)))]
pub async fn list_epics(
    State(state): State<AppState>,
    session: Session,
    Path(space_id): Path<Uuid>,
) -> Result<Json<Vec<Epic>>, AppError> {
    let u = require_user(&session).await?;
    Ok(Json(list_epics_core(&state, u, space_id).await?))
}

#[utoipa::path(post, path = "/v1/spaces/{space_id}/epics", request_body = CreateEpic, tag = "epics",
    params(("space_id" = Uuid, Path, description = "Space id")),
    responses((status = 201, body = Epic), (status = 400), (status = 401), (status = 403)))]
pub async fn create_epic(
    State(state): State<AppState>,
    session: Session,
    Path(space_id): Path<Uuid>,
    Json(req): Json<CreateEpic>,
) -> Result<(StatusCode, Json<Epic>), AppError> {
    let u = require_user(&session).await?;
    Ok((StatusCode::CREATED, Json(create_epic_core(&state, u, space_id, req).await?)))
}

#[utoipa::path(put, path = "/v1/epics/{epic_id}", request_body = UpdateEpic, tag = "epics",
    params(("epic_id" = Uuid, Path, description = "Epic id")),
    responses((status = 200, body = Epic), (status = 400), (status = 401), (status = 403), (status = 404)))]
pub async fn update_epic(
    State(state): State<AppState>,
    session: Session,
    Path(epic_id): Path<Uuid>,
    Json(req): Json<UpdateEpic>,
) -> Result<Json<Epic>, AppError> {
    let u = require_user(&session).await?;
    Ok(Json(update_epic_core(&state, u, epic_id, req).await?))
}

#[utoipa::path(delete, path = "/v1/epics/{epic_id}", tag = "epics",
    params(("epic_id" = Uuid, Path, description = "Epic id")),
    responses((status = 204), (status = 401), (status = 403), (status = 404)))]
pub async fn delete_epic(
    State(state): State<AppState>,
    session: Session,
    Path(epic_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    // Cards keep existing; their epic_id is set null by the FK (on delete set null).
    let u = require_user(&session).await?;
    delete_epic_core(&state, u, epic_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
