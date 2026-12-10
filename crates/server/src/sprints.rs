//! Sprints — a time-box within a space (group work by *when*, orthogonal to
//! epics). Optional: a space with no sprints is plain kanban. Authorized via
//! the parent space, like cards and epics. Dates are ISO `YYYY-MM-DD` strings.

use std::collections::HashMap;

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
pub struct Sprint {
    id: Uuid,
    tenant_id: Uuid,
    space_id: Uuid,
    name: String,
    goal: String,
    status: String,
    /// ISO date (YYYY-MM-DD), or null.
    starts_on: Option<String>,
    /// ISO date (YYYY-MM-DD), or null.
    ends_on: Option<String>,
    position: f64,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateSprint {
    name: String,
    #[serde(default)]
    goal: String,
    #[serde(default = "default_state")]
    status: String,
    #[serde(default)]
    starts_on: Option<String>,
    #[serde(default)]
    ends_on: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateSprint {
    name: String,
    goal: String,
    status: String,
    #[serde(default)]
    starts_on: Option<String>,
    #[serde(default)]
    ends_on: Option<String>,
    position: f64,
}

fn default_state() -> String {
    "upcoming".into()
}

fn valid_state(s: &str) -> bool {
    matches!(s, "upcoming" | "active" | "completed")
}

// Column list with dates rendered as ISO strings, shared by the queries below.
const RETURNING: &str = "id, tenant_id, space_id, name, goal, status, \
     to_char(starts_on, 'YYYY-MM-DD') as starts_on, \
     to_char(ends_on, 'YYYY-MM-DD') as ends_on, position";

/// Check `perm` on a sprint's parent space, by the sprint id (user-based; for the command cores).
async fn authorize_sprint(
    state: &AppState,
    user: CurrentUser,
    sprint_id: Uuid,
    perm: &str,
) -> Result<(), AppError> {
    let mut tx = crate::db::begin_tenant(&state.pool, user.tenant_id).await?;
    let space_id: Option<Uuid> = sqlx::query_scalar("select space_id from sprints where id = $1")
        .bind(sprint_id)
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

/// List a space's sprints (requires `view`). Shared by the REST handler and the command layer.
pub(crate) async fn list_sprints_core(
    state: &AppState,
    user: CurrentUser,
    space_id: Uuid,
) -> Result<Vec<Sprint>, AppError> {
    let space = ObjectRef::new(ObjType::Space, space_id);
    if !state.authz.check(user.tenant_id, user.user_id, "view", space).await? {
        return Err(AppError::Forbidden);
    }
    let mut tx = crate::db::begin_tenant(&state.pool, user.tenant_id).await?;
    let sql = format!("select {RETURNING} from sprints where space_id = $1 order by position, created_at");
    let sprints = sqlx::query_as::<_, Sprint>(sqlx::AssertSqlSafe(sql))
        .bind(space_id)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(sprints)
}

/// Create a sprint (requires `edit`). Shared by the REST handler and the command layer.
pub(crate) async fn create_sprint_core(
    state: &AppState,
    user: CurrentUser,
    space_id: Uuid,
    req: CreateSprint,
) -> Result<Sprint, AppError> {
    if !valid_state(&req.status) {
        return Err(AppError::BadRequest("status must be upcoming, active or completed"));
    }
    let space = ObjectRef::new(ObjType::Space, space_id);
    if !state.authz.check(user.tenant_id, user.user_id, "edit", space).await? {
        return Err(AppError::Forbidden);
    }
    let mut tx = crate::db::begin_tenant(&state.pool, user.tenant_id).await?;
    let sql = format!(
        "insert into sprints \
           (tenant_id, space_id, name, goal, status, starts_on, ends_on, position) \
         values ($1, $2, $3, $4, $5, cast($6 as date), cast($7 as date), \
           (select coalesce(max(position), 0) + 1 from sprints where space_id = $2)) \
         returning {RETURNING}"
    );
    let sprint = sqlx::query_as::<_, Sprint>(sqlx::AssertSqlSafe(sql))
        .bind(user.tenant_id)
        .bind(space_id)
        .bind(&req.name)
        .bind(&req.goal)
        .bind(&req.status)
        .bind(&req.starts_on)
        .bind(&req.ends_on)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(sprint)
}

/// Update a sprint (requires `edit` on its space). Shared by the REST handler and the command layer.
pub(crate) async fn update_sprint_core(
    state: &AppState,
    user: CurrentUser,
    sprint_id: Uuid,
    req: UpdateSprint,
) -> Result<Sprint, AppError> {
    if !valid_state(&req.status) {
        return Err(AppError::BadRequest("status must be upcoming, active or completed"));
    }
    authorize_sprint(state, user, sprint_id, "edit").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, user.tenant_id).await?;
    let sql = format!(
        "update sprints set name = $1, goal = $2, status = $3, \
           starts_on = cast($4 as date), ends_on = cast($5 as date), position = $6 \
         where id = $7 returning {RETURNING}"
    );
    let sprint = sqlx::query_as::<_, Sprint>(sqlx::AssertSqlSafe(sql))
        .bind(&req.name)
        .bind(&req.goal)
        .bind(&req.status)
        .bind(&req.starts_on)
        .bind(&req.ends_on)
        .bind(req.position)
        .bind(sprint_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(sprint)
}

/// Delete a sprint (requires `edit` on its space). Shared by the REST handler and the command layer.
pub(crate) async fn delete_sprint_core(
    state: &AppState,
    user: CurrentUser,
    sprint_id: Uuid,
) -> Result<(), AppError> {
    authorize_sprint(state, user, sprint_id, "edit").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, user.tenant_id).await?;
    sqlx::query("delete from sprints where id = $1").bind(sprint_id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

async fn require_sprint_space(
    state: &AppState,
    session: &Session,
    sprint_id: Uuid,
    perm: &str,
) -> Result<Uuid, AppError> {
    let u = require_user(session).await?;
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let space_id: Option<Uuid> = sqlx::query_scalar("select space_id from sprints where id = $1")
        .bind(sprint_id)
        .fetch_optional(&mut *tx)
        .await?;
    tx.commit().await?;
    let Some(space_id) = space_id else {
        return Err(AppError::NotFound);
    };
    let space = ObjectRef::new(ObjType::Space, space_id);
    if !state.authz.check(u.tenant_id, u.user_id, perm, space).await? {
        return Err(AppError::Forbidden);
    }
    Ok(u.tenant_id)
}

#[utoipa::path(get, path = "/v1/spaces/{space_id}/sprints", tag = "sprints",
    params(("space_id" = Uuid, Path, description = "Space id")),
    responses((status = 200, body = [Sprint]), (status = 401), (status = 403)))]
pub async fn list_sprints(
    State(state): State<AppState>,
    session: Session,
    Path(space_id): Path<Uuid>,
) -> Result<Json<Vec<Sprint>>, AppError> {
    let u = require_user(&session).await?;
    Ok(Json(list_sprints_core(&state, u, space_id).await?))
}

#[utoipa::path(post, path = "/v1/spaces/{space_id}/sprints", request_body = CreateSprint,
    tag = "sprints", params(("space_id" = Uuid, Path, description = "Space id")),
    responses((status = 201, body = Sprint), (status = 400), (status = 401), (status = 403)))]
pub async fn create_sprint(
    State(state): State<AppState>,
    session: Session,
    Path(space_id): Path<Uuid>,
    Json(req): Json<CreateSprint>,
) -> Result<(StatusCode, Json<Sprint>), AppError> {
    let u = require_user(&session).await?;
    Ok((StatusCode::CREATED, Json(create_sprint_core(&state, u, space_id, req).await?)))
}

#[utoipa::path(put, path = "/v1/sprints/{sprint_id}", request_body = UpdateSprint, tag = "sprints",
    params(("sprint_id" = Uuid, Path, description = "Sprint id")),
    responses((status = 200, body = Sprint), (status = 400), (status = 401), (status = 403), (status = 404)))]
pub async fn update_sprint(
    State(state): State<AppState>,
    session: Session,
    Path(sprint_id): Path<Uuid>,
    Json(req): Json<UpdateSprint>,
) -> Result<Json<Sprint>, AppError> {
    let u = require_user(&session).await?;
    Ok(Json(update_sprint_core(&state, u, sprint_id, req).await?))
}

#[utoipa::path(delete, path = "/v1/sprints/{sprint_id}", tag = "sprints",
    params(("sprint_id" = Uuid, Path, description = "Sprint id")),
    responses((status = 204), (status = 401), (status = 403), (status = 404)))]
pub async fn delete_sprint(
    State(state): State<AppState>,
    session: Session,
    Path(sprint_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    // Cards keep existing; their sprint_id is nulled by the FK (back to backlog).
    let u = require_user(&session).await?;
    delete_sprint_core(&state, u, sprint_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What to do with the sprint's unfinished (status != done) cards on close.
#[derive(Deserialize, ToSchema)]
pub struct CompleteSprint {
    /// "next" (move to `next_sprint_id`), "backlog" (clear sprint), or "keep".
    carry: String,
    #[serde(default)]
    next_sprint_id: Option<Uuid>,
}

#[utoipa::path(post, path = "/v1/sprints/{sprint_id}/complete", request_body = CompleteSprint,
    tag = "sprints", params(("sprint_id" = Uuid, Path, description = "Sprint id")),
    responses((status = 200, body = Sprint), (status = 400), (status = 401), (status = 403), (status = 404)))]
pub async fn complete_sprint(
    State(state): State<AppState>,
    session: Session,
    Path(sprint_id): Path<Uuid>,
    Json(req): Json<CompleteSprint>,
) -> Result<Json<Sprint>, AppError> {
    if !matches!(req.carry.as_str(), "next" | "backlog" | "keep") {
        return Err(AppError::BadRequest("carry must be next, backlog or keep"));
    }
    let tenant = require_sprint_space(&state, &session, sprint_id, "edit").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, tenant).await?;

    let space_id: Uuid = sqlx::query_scalar("select space_id from sprints where id = $1")
        .bind(sprint_id)
        .fetch_one(&mut *tx)
        .await?;

    // Move unfinished cards per the chosen option (finished cards stay put).
    match req.carry.as_str() {
        "next" => {
            let Some(next) = req.next_sprint_id else {
                return Err(AppError::BadRequest("next_sprint_id required when carry = next"));
            };
            // The target sprint must be a different sprint in the same space.
            let ok: Option<Uuid> =
                sqlx::query_scalar("select id from sprints where id = $1 and space_id = $2")
                    .bind(next)
                    .bind(space_id)
                    .fetch_optional(&mut *tx)
                    .await?;
            if ok.is_none() || next == sprint_id {
                return Err(AppError::BadRequest("next_sprint_id is not a sprint in this space"));
            }
            // Move the open cards and log the membership change for burndown.
            sqlx::query(
                "with moved as ( \
                   update cards set sprint_id = $1 \
                   where sprint_id = $2 and status <> 'done' \
                   returning id, sprint_id, status, estimate) \
                 insert into card_events (tenant_id, card_id, sprint_id, status, estimate) \
                 select $3, id, sprint_id, status, estimate from moved",
            )
            .bind(next)
            .bind(sprint_id)
            .bind(tenant)
            .execute(&mut *tx)
            .await?;
        }
        "backlog" => {
            sqlx::query(
                "with moved as ( \
                   update cards set sprint_id = null \
                   where sprint_id = $1 and status <> 'done' \
                   returning id, sprint_id, status, estimate) \
                 insert into card_events (tenant_id, card_id, sprint_id, status, estimate) \
                 select $2, id, sprint_id, status, estimate from moved",
            )
            .bind(sprint_id)
            .bind(tenant)
            .execute(&mut *tx)
            .await?;
        }
        _ => {}
    }

    let sql = format!("update sprints set status = 'completed' where id = $1 returning {RETURNING}");
    let sprint = sqlx::query_as::<_, Sprint>(sqlx::AssertSqlSafe(sql))
        .bind(sprint_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(sprint))
}

/// One point on the burndown: the sprint's remaining work right after an event.
#[derive(Serialize, ToSchema)]
pub struct BurndownPoint {
    at: String,
    remaining: i64,
    committed: i64,
    remaining_cards: i64,
    committed_cards: i64,
}

#[derive(Serialize, ToSchema)]
pub struct Burndown {
    starts_on: Option<String>,
    ends_on: Option<String>,
    points: Vec<BurndownPoint>,
}

#[derive(sqlx::FromRow)]
struct EventRow {
    card_id: Uuid,
    sprint_id: Option<Uuid>,
    status: String,
    estimate: i32,
    at: String,
}

#[utoipa::path(get, path = "/v1/sprints/{sprint_id}/burndown", tag = "sprints",
    params(("sprint_id" = Uuid, Path, description = "Sprint id")),
    responses((status = 200, body = Burndown), (status = 401), (status = 403), (status = 404)))]
pub async fn burndown(
    State(state): State<AppState>,
    session: Session,
    Path(sprint_id): Path<Uuid>,
) -> Result<Json<Burndown>, AppError> {
    let tenant = require_sprint_space(&state, &session, sprint_id, "view").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, tenant).await?;

    let (starts_on, ends_on): (Option<String>, Option<String>) = sqlx::query_as(
        "select to_char(starts_on, 'YYYY-MM-DD'), to_char(ends_on, 'YYYY-MM-DD') \
         from sprints where id = $1",
    )
    .bind(sprint_id)
    .fetch_one(&mut *tx)
    .await?;

    // Every event for any card that has ever been in this sprint, in order.
    let events = sqlx::query_as::<_, EventRow>(
        "select card_id, sprint_id, status, coalesce(estimate, 0) as estimate, \
                to_char(at, 'YYYY-MM-DD\"T\"HH24:MI:SSOF') as at \
         from card_events \
         where card_id in (select distinct card_id from card_events where sprint_id = $1) \
         order by at, id",
    )
    .bind(sprint_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    // Replay: each card's latest event is its current state; recompute the
    // sprint totals after every event to build the step series.
    let mut cur: HashMap<Uuid, (Option<Uuid>, String, i32)> = HashMap::new();
    let mut points = Vec::with_capacity(events.len());
    for e in events {
        cur.insert(e.card_id, (e.sprint_id, e.status, e.estimate));
        let (mut committed, mut done, mut c_cards, mut d_cards) = (0i64, 0i64, 0i64, 0i64);
        for (sid, st, est) in cur.values() {
            if *sid == Some(sprint_id) && st != "deleted" {
                committed += *est as i64;
                c_cards += 1;
                if st == "done" {
                    done += *est as i64;
                    d_cards += 1;
                }
            }
        }
        points.push(BurndownPoint {
            at: e.at,
            remaining: committed - done,
            committed,
            remaining_cards: c_cards - d_cards,
            committed_cards: c_cards,
        });
    }

    Ok(Json(Burndown { starts_on, ends_on, points }))
}
