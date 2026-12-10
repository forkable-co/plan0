//! Programmes — tenant-level bodies of work that epics (across spaces) roll up
//! into. Authorized via the org: any member may view, admins (org `manage`)
//! mutate, like groups. The roadmap rolls epic progress up per programme, and
//! only includes epics from spaces the caller may view.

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
pub struct Programme {
    id: Uuid,
    tenant_id: Uuid,
    name: String,
    description: String,
    color: String,
    status: String,
    starts_on: Option<String>,
    ends_on: Option<String>,
    position: f64,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateProgramme {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default = "default_color")]
    color: String,
    #[serde(default = "default_status")]
    status: String,
    #[serde(default)]
    starts_on: Option<String>,
    #[serde(default)]
    ends_on: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateProgramme {
    name: String,
    description: String,
    color: String,
    status: String,
    #[serde(default)]
    starts_on: Option<String>,
    #[serde(default)]
    ends_on: Option<String>,
    position: f64,
}

/// One epic in the roadmap roll-up, with its card progress and home space.
#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct RoadmapEpic {
    epic_id: Uuid,
    programme_id: Option<Uuid>,
    title: String,
    color: String,
    status: String,
    space_id: Uuid,
    space_name: String,
    total: i64,
    done: i64,
}

fn default_color() -> String {
    "indigo".into()
}
fn default_status() -> String {
    "active".into()
}
fn valid_status(s: &str) -> bool {
    matches!(s, "planned" | "active" | "done")
}

const RETURNING: &str = "id, tenant_id, name, description, color, status, \
     to_char(starts_on, 'YYYY-MM-DD') as starts_on, \
     to_char(ends_on, 'YYYY-MM-DD') as ends_on, position";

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

/// List all programmes (requires org `view`). Shared by the REST handler and the command layer.
pub(crate) async fn list_programmes_core(state: &AppState, user: CurrentUser) -> Result<Vec<Programme>, AppError> {
    require_org(state, &user, "view").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, user.tenant_id).await?;
    let sql = format!("select {RETURNING} from programmes order by position, created_at");
    let rows = sqlx::query_as::<_, Programme>(sqlx::AssertSqlSafe(sql)).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(rows)
}

/// Create a programme (requires org `manage`). Shared by the REST handler and the command layer.
pub(crate) async fn create_programme_core(
    state: &AppState,
    user: CurrentUser,
    req: CreateProgramme,
) -> Result<Programme, AppError> {
    if !valid_status(&req.status) {
        return Err(AppError::BadRequest("status must be planned, active or done"));
    }
    require_org(state, &user, "manage").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, user.tenant_id).await?;
    let sql = format!(
        "insert into programmes \
           (tenant_id, name, description, color, status, starts_on, ends_on, position) \
         values ($1, $2, $3, $4, $5, cast($6 as date), cast($7 as date), \
           (select coalesce(max(position), 0) + 1 from programmes)) \
         returning {RETURNING}"
    );
    let row = sqlx::query_as::<_, Programme>(sqlx::AssertSqlSafe(sql))
        .bind(user.tenant_id)
        .bind(&req.name)
        .bind(&req.description)
        .bind(&req.color)
        .bind(&req.status)
        .bind(&req.starts_on)
        .bind(&req.ends_on)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(row)
}

/// Update a programme (requires org `manage`). Shared by the REST handler and the command layer.
pub(crate) async fn update_programme_core(
    state: &AppState,
    user: CurrentUser,
    programme_id: Uuid,
    req: UpdateProgramme,
) -> Result<Programme, AppError> {
    if !valid_status(&req.status) {
        return Err(AppError::BadRequest("status must be planned, active or done"));
    }
    require_org(state, &user, "manage").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, user.tenant_id).await?;
    let sql = format!(
        "update programmes set name = $1, description = $2, color = $3, status = $4, \
           starts_on = cast($5 as date), ends_on = cast($6 as date), position = $7 \
         where id = $8 returning {RETURNING}"
    );
    let row = sqlx::query_as::<_, Programme>(sqlx::AssertSqlSafe(sql))
        .bind(&req.name)
        .bind(&req.description)
        .bind(&req.color)
        .bind(&req.status)
        .bind(&req.starts_on)
        .bind(&req.ends_on)
        .bind(req.position)
        .bind(programme_id)
        .fetch_optional(&mut *tx)
        .await?;
    tx.commit().await?;
    row.ok_or(AppError::NotFound)
}

/// Delete a programme (requires org `manage`). Shared by the REST handler and the command layer.
pub(crate) async fn delete_programme_core(
    state: &AppState,
    user: CurrentUser,
    programme_id: Uuid,
) -> Result<(), AppError> {
    require_org(state, &user, "manage").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, user.tenant_id).await?;
    sqlx::query("delete from programmes where id = $1").bind(programme_id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

#[utoipa::path(get, path = "/v1/programmes", tag = "programmes",
    responses((status = 200, body = [Programme]), (status = 401), (status = 403)))]
pub async fn list_programmes(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<Vec<Programme>>, AppError> {
    let u = require_user(&session).await?;
    Ok(Json(list_programmes_core(&state, u).await?))
}

#[utoipa::path(post, path = "/v1/programmes", request_body = CreateProgramme, tag = "programmes",
    responses((status = 201, body = Programme), (status = 400), (status = 401), (status = 403)))]
pub async fn create_programme(
    State(state): State<AppState>,
    session: Session,
    Json(req): Json<CreateProgramme>,
) -> Result<(StatusCode, Json<Programme>), AppError> {
    let u = require_user(&session).await?;
    Ok((StatusCode::CREATED, Json(create_programme_core(&state, u, req).await?)))
}

#[utoipa::path(put, path = "/v1/programmes/{programme_id}", request_body = UpdateProgramme,
    tag = "programmes", params(("programme_id" = Uuid, Path, description = "Programme id")),
    responses((status = 200, body = Programme), (status = 400), (status = 401), (status = 403), (status = 404)))]
pub async fn update_programme(
    State(state): State<AppState>,
    session: Session,
    Path(programme_id): Path<Uuid>,
    Json(req): Json<UpdateProgramme>,
) -> Result<Json<Programme>, AppError> {
    let u = require_user(&session).await?;
    Ok(Json(update_programme_core(&state, u, programme_id, req).await?))
}

#[utoipa::path(delete, path = "/v1/programmes/{programme_id}", tag = "programmes",
    params(("programme_id" = Uuid, Path, description = "Programme id")),
    responses((status = 204), (status = 401), (status = 403)))]
pub async fn delete_programme(
    State(state): State<AppState>,
    session: Session,
    Path(programme_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    // Epics survive with programme_id nulled (FK on delete set null).
    let u = require_user(&session).await?;
    delete_programme_core(&state, u, programme_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Roadmap roll-up: every programme-linked epic the caller can see (by space
/// view), with card totals. The frontend groups these under the programmes.
#[utoipa::path(get, path = "/v1/programmes/roadmap", tag = "programmes",
    responses((status = 200, body = [RoadmapEpic]), (status = 401), (status = 403)))]
pub async fn roadmap(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<Vec<RoadmapEpic>>, AppError> {
    let u = require_user(&session).await?;
    require_org(&state, &u, "view").await?;

    // Spaces the caller may view (honours private spaces), as in list_spaces.
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let space_ids: Vec<Uuid> = sqlx::query_scalar("select id from spaces")
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    let mut visible = Vec::new();
    for id in space_ids {
        let obj = ObjectRef::new(ObjType::Space, id);
        if state.authz.check(u.tenant_id, u.user_id, "view", obj).await? {
            visible.push(id);
        }
    }

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let rows = sqlx::query_as::<_, RoadmapEpic>(
        "select e.id as epic_id, e.programme_id, e.title, e.color, e.status, \
                e.space_id, s.name as space_name, \
                count(c.id) as total, \
                count(c.id) filter (where c.status = 'done') as done \
         from epics e \
         join spaces s on s.id = e.space_id \
         left join cards c on c.epic_id = e.id \
         where e.programme_id is not null and e.space_id = any($1) \
         group by e.id, s.name \
         order by e.position, e.created_at",
    )
    .bind(&visible)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(rows))
}
