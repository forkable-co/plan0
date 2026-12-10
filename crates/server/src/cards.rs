//! Board cards — a simple kanban per space (columns: todo / doing / done).
//! Authorized via the parent space; cards carry no tuples of their own.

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

/// A coloured label on a card (Trello-style). `color` is a palette token.
#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct Label {
    #[serde(default)]
    text: String,
    color: String,
}

/// One checklist item on a card.
#[derive(Serialize, Deserialize, ToSchema, Clone)]
pub struct ChecklistItem {
    text: String,
    #[serde(default)]
    done: bool,
}

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct Card {
    id: Uuid,
    tenant_id: Uuid,
    space_id: Uuid,
    title: String,
    status: String,
    position: f64,
    description: String,
    /// Optional epic this card is grouped under (by *what* the work is).
    epic_id: Option<Uuid>,
    /// Optional sprint this card is placed in (by *when*); null = backlog.
    sprint_id: Option<Uuid>,
    /// Optional member the card is assigned to.
    assignee_id: Option<Uuid>,
    /// Optional due date (ISO YYYY-MM-DD).
    due_date: Option<String>,
    /// Optional story-point estimate (null = unestimated).
    estimate: Option<i32>,
    /// Priority for backlog ordering: 0 none … 4 urgent.
    priority: i32,
    #[sqlx(json)]
    labels: Vec<Label>,
    #[sqlx(json)]
    checklist: Vec<ChecklistItem>,
}

#[derive(Deserialize, ToSchema)]
pub struct CreateCard {
    title: String,
    #[serde(default = "default_status")]
    status: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    epic_id: Option<Uuid>,
    #[serde(default)]
    sprint_id: Option<Uuid>,
    #[serde(default)]
    assignee_id: Option<Uuid>,
    #[serde(default)]
    estimate: Option<i32>,
    #[serde(default)]
    priority: i32,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateCard {
    title: String,
    status: String,
    position: f64,
    #[serde(default)]
    description: String,
    #[serde(default)]
    epic_id: Option<Uuid>,
    #[serde(default)]
    sprint_id: Option<Uuid>,
    #[serde(default)]
    assignee_id: Option<Uuid>,
    #[serde(default)]
    due_date: Option<String>,
    #[serde(default)]
    estimate: Option<i32>,
    #[serde(default)]
    priority: i32,
    #[serde(default)]
    labels: Vec<Label>,
    #[serde(default)]
    checklist: Vec<ChecklistItem>,
}

fn default_status() -> String {
    "todo".into()
}

fn valid_status(s: &str) -> bool {
    matches!(s, "todo" | "doing" | "done")
}

/// Append a card's burndown-relevant state after a change to the event log, in
/// the current transaction. Keeping it in-tx means the log never diverges from
/// the card table. See the `card_events` migration and the burndown endpoint.
pub(crate) async fn log_card_event(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    tenant: Uuid,
    card_id: Uuid,
    sprint_id: Option<Uuid>,
    status: &str,
    estimate: Option<i32>,
) -> Result<(), AppError> {
    sqlx::query(
        "insert into card_events (tenant_id, card_id, sprint_id, status, estimate) \
         values ($1, $2, $3, $4, $5)",
    )
    .bind(tenant)
    .bind(card_id)
    .bind(sprint_id)
    .bind(status)
    .bind(estimate)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn require_space(
    state: &AppState,
    session: &Session,
    space_id: Uuid,
    perm: &str,
) -> Result<Uuid, AppError> {
    let u = require_user(session).await?;
    let space = ObjectRef::new(ObjType::Space, space_id);
    if !state.authz.check(u.tenant_id, u.user_id, perm, space).await? {
        return Err(AppError::Forbidden);
    }
    Ok(u.tenant_id)
}

#[utoipa::path(get, path = "/v1/spaces/{space_id}/cards", tag = "cards",
    params(("space_id" = Uuid, Path, description = "Space id")),
    responses((status = 200, body = [Card]), (status = 401), (status = 403)))]
pub async fn list_cards(
    State(state): State<AppState>,
    session: Session,
    Path(space_id): Path<Uuid>,
) -> Result<Json<Vec<Card>>, AppError> {
    let tenant = require_space(&state, &session, space_id, "view").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, tenant).await?;
    let cards = sqlx::query_as::<_, Card>(
        "select id, tenant_id, space_id, title, status, position, \
                description, epic_id, sprint_id, assignee_id, \
                to_char(due_date, 'YYYY-MM-DD') as due_date, estimate, priority, \
                labels, checklist \
         from cards where space_id = $1 order by position, created_at",
    )
    .bind(space_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(cards))
}

#[utoipa::path(post, path = "/v1/spaces/{space_id}/cards", request_body = CreateCard, tag = "cards",
    params(("space_id" = Uuid, Path, description = "Space id")),
    responses((status = 201, body = Card), (status = 400), (status = 401), (status = 403)))]
pub async fn create_card(
    State(state): State<AppState>,
    session: Session,
    Path(space_id): Path<Uuid>,
    Json(req): Json<CreateCard>,
) -> Result<(StatusCode, Json<Card>), AppError> {
    if !valid_status(&req.status) {
        return Err(AppError::BadRequest("status must be todo, doing or done"));
    }
    let tenant = require_space(&state, &session, space_id, "edit").await?;
    let mut tx = crate::db::begin_tenant(&state.pool, tenant).await?;
    let card = sqlx::query_as::<_, Card>(
        "insert into cards \
           (tenant_id, space_id, title, status, description, epic_id, sprint_id, \
            assignee_id, estimate, priority, position) \
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, \
           (select coalesce(max(position), 0) + 1 from cards where space_id = $2)) \
         returning id, tenant_id, space_id, title, status, position, \
                   description, epic_id, sprint_id, assignee_id, \
                   to_char(due_date, 'YYYY-MM-DD') as due_date, estimate, priority, \
                   labels, checklist",
    )
    .bind(tenant)
    .bind(space_id)
    .bind(&req.title)
    .bind(&req.status)
    .bind(&req.description)
    .bind(req.epic_id)
    .bind(req.sprint_id)
    .bind(req.assignee_id)
    .bind(req.estimate)
    .bind(req.priority)
    .fetch_one(&mut *tx)
    .await?;
    log_card_event(&mut tx, tenant, card.id, card.sprint_id, &card.status, card.estimate).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(card)))
}

#[utoipa::path(put, path = "/v1/cards/{card_id}", request_body = UpdateCard, tag = "cards",
    params(("card_id" = Uuid, Path, description = "Card id")),
    responses((status = 200, body = Card), (status = 400), (status = 401), (status = 403), (status = 404)))]
pub async fn update_card(
    State(state): State<AppState>,
    session: Session,
    Path(card_id): Path<Uuid>,
    Json(req): Json<UpdateCard>,
) -> Result<Json<Card>, AppError> {
    if !valid_status(&req.status) {
        return Err(AppError::BadRequest("status must be todo, doing or done"));
    }
    let u = require_user(&session).await?;
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let space_id: Option<Uuid> =
        sqlx::query_scalar("select space_id from cards where id = $1")
            .bind(card_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(space_id) = space_id else {
        return Err(AppError::NotFound);
    };
    let space = ObjectRef::new(ObjType::Space, space_id);
    if !state.authz.check(u.tenant_id, u.user_id, "edit", space).await? {
        return Err(AppError::Forbidden);
    }
    let card = sqlx::query_as::<_, Card>(
        "update cards set title = $1, status = $2, position = $3, \
                description = $4, epic_id = $5, sprint_id = $6, assignee_id = $7, \
                due_date = cast($8 as date), estimate = $9, priority = $10, \
                labels = $11, checklist = $12 \
         where id = $13 \
         returning id, tenant_id, space_id, title, status, position, \
                   description, epic_id, sprint_id, assignee_id, \
                   to_char(due_date, 'YYYY-MM-DD') as due_date, estimate, priority, \
                   labels, checklist",
    )
    .bind(&req.title)
    .bind(&req.status)
    .bind(req.position)
    .bind(&req.description)
    .bind(req.epic_id)
    .bind(req.sprint_id)
    .bind(req.assignee_id)
    .bind(&req.due_date)
    .bind(req.estimate)
    .bind(req.priority)
    .bind(sqlx::types::Json(&req.labels))
    .bind(sqlx::types::Json(&req.checklist))
    .bind(card_id)
    .fetch_one(&mut *tx)
    .await?;
    log_card_event(
        &mut tx,
        u.tenant_id,
        card.id,
        card.sprint_id,
        &card.status,
        card.estimate,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(card))
}

#[utoipa::path(delete, path = "/v1/cards/{card_id}", tag = "cards",
    params(("card_id" = Uuid, Path, description = "Card id")),
    responses((status = 204), (status = 401), (status = 403), (status = 404)))]
pub async fn delete_card(
    State(state): State<AppState>,
    session: Session,
    Path(card_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let u = require_user(&session).await?;
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let space_id: Option<Uuid> =
        sqlx::query_scalar("select space_id from cards where id = $1")
            .bind(card_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(space_id) = space_id else {
        return Err(AppError::NotFound);
    };
    let space = ObjectRef::new(ObjType::Space, space_id);
    if !state.authz.check(u.tenant_id, u.user_id, "edit", space).await? {
        return Err(AppError::Forbidden);
    }
    sqlx::query("delete from cards where id = $1")
        .bind(card_id)
        .execute(&mut *tx)
        .await?;
    // A tombstone event drops the card from any sprint's remaining work.
    log_card_event(&mut tx, u.tenant_id, card_id, None, "deleted", None).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
