//! The command layer: plan0's state changes as named, documented, write-scoped commands, plus the MCP
//! surface over them.
//!
//! Each command routes through the *same* core logic the REST handlers use (see `cards.rs`), so an agent
//! driving plan0 over MCP goes through the identical authz, RLS and burndown-event path as the UI — there
//! is no second, weaker write path. The registry is exposed as MCP tools at `POST /v1/mcp`, gated by the
//! caller's authentication (session or API token) and an explicit write scope.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Value, json};
use tower_sessions::Session;
use uuid::Uuid;
use zero_command::{Command, CommandError, CommandMeta, Registry};

use crate::AppState;
use crate::auth::{CurrentUser, require_user_scoped};
use crate::cards::{CreateCard, UpdateCard, create_card_core, delete_card_core, list_cards_core, update_card_core};
use crate::epics::{CreateEpic, UpdateEpic, create_epic_core, delete_epic_core, list_epics_core, update_epic_core};
use crate::programmes::{CreateProgramme, UpdateProgramme, create_programme_core, delete_programme_core, list_programmes_core, update_programme_core};
use crate::sprints::{CreateSprint, UpdateSprint, create_sprint_core, delete_sprint_core, list_sprints_core, update_sprint_core};
use crate::error::AppError;

/// What a command runs against: the shared app state and the authenticated caller.
pub struct CmdCtx {
    pub state: AppState,
    pub user: CurrentUser,
}

/// Map a domain error to a command error (which the MCP layer renders as a tool error).
fn cmd_err(e: AppError) -> CommandError {
    match e {
        AppError::BadRequest(m) => CommandError::BadParams(m.to_string()),
        AppError::Unauthorized | AppError::Forbidden => CommandError::Denied,
        AppError::NotFound => CommandError::NotFound,
        AppError::Conflict(m) => CommandError::Failed(m.to_string()),
        AppError::Db(e) => CommandError::Failed(e.to_string()),
        AppError::Internal(e) => CommandError::Failed(e.to_string()),
        AppError::TooManyRequests(_) => CommandError::Failed("too many requests".to_string()),
    }
}

fn params<T: for<'de> Deserialize<'de>>(v: Value) -> Result<T, CommandError> {
    serde_json::from_value(v).map_err(|e| CommandError::BadParams(e.to_string()))
}

fn value<T: serde::Serialize>(v: T) -> Result<Value, CommandError> {
    serde_json::to_value(v).map_err(|e| CommandError::Failed(e.to_string()))
}

#[derive(Deserialize)]
struct SpaceParams {
    space_id: Uuid,
}
#[derive(Deserialize)]
struct CreateParams {
    space_id: Uuid,
    #[serde(flatten)]
    card: CreateCard,
}
#[derive(Deserialize)]
struct UpdateParams {
    card_id: Uuid,
    #[serde(flatten)]
    card: UpdateCard,
}
#[derive(Deserialize)]
struct CardIdParams {
    card_id: Uuid,
}
#[derive(Deserialize)]
struct EpicCreateParams {
    space_id: Uuid,
    #[serde(flatten)]
    epic: CreateEpic,
}
#[derive(Deserialize)]
struct EpicUpdateParams {
    epic_id: Uuid,
    #[serde(flatten)]
    epic: UpdateEpic,
}
#[derive(Deserialize)]
struct EpicIdParams {
    epic_id: Uuid,
}
#[derive(Deserialize)]
struct SprintCreateParams {
    space_id: Uuid,
    #[serde(flatten)]
    sprint: CreateSprint,
}
#[derive(Deserialize)]
struct SprintUpdateParams {
    sprint_id: Uuid,
    #[serde(flatten)]
    sprint: UpdateSprint,
}
#[derive(Deserialize)]
struct SprintIdParams {
    sprint_id: Uuid,
}
#[derive(Deserialize)]
struct ProgrammeCreateParams {
    #[serde(flatten)]
    programme: CreateProgramme,
}
#[derive(Deserialize)]
struct ProgrammeUpdateParams {
    programme_id: Uuid,
    #[serde(flatten)]
    programme: UpdateProgramme,
}
#[derive(Deserialize)]
struct ProgrammeIdParams {
    programme_id: Uuid,
}

struct CardList;
#[async_trait::async_trait]
impl Command<CmdCtx> for CardList {
    fn meta(&self) -> CommandMeta {
        CommandMeta { id: "card.list", summary: "List the cards in a space", params: "{ space_id }", writes: false }
    }
    async fn run(&self, ctx: &CmdCtx, p: Value) -> Result<Value, CommandError> {
        let p: SpaceParams = params(p)?;
        let cards = list_cards_core(&ctx.state, ctx.user, p.space_id).await.map_err(cmd_err)?;
        value(cards)
    }
}

struct CardCreate;
#[async_trait::async_trait]
impl Command<CmdCtx> for CardCreate {
    fn meta(&self) -> CommandMeta {
        CommandMeta {
            id: "card.create",
            summary: "Create a card in a space",
            params: "{ space_id, title, status?, description?, epic_id?, sprint_id?, assignee_id?, estimate?, priority? }",
            writes: true,
        }
    }
    async fn run(&self, ctx: &CmdCtx, p: Value) -> Result<Value, CommandError> {
        let p: CreateParams = params(p)?;
        let card = create_card_core(&ctx.state, ctx.user, p.space_id, p.card).await.map_err(cmd_err)?;
        value(card)
    }
}

struct CardUpdate;
#[async_trait::async_trait]
impl Command<CmdCtx> for CardUpdate {
    fn meta(&self) -> CommandMeta {
        CommandMeta {
            id: "card.update",
            summary: "Update a card's fields (title, status, sprint, estimate, priority, labels, …)",
            params: "{ card_id, title, status, position, description?, epic_id?, sprint_id?, assignee_id?, due_date?, estimate?, priority?, labels?, checklist? }",
            writes: true,
        }
    }
    async fn run(&self, ctx: &CmdCtx, p: Value) -> Result<Value, CommandError> {
        let p: UpdateParams = params(p)?;
        let card = update_card_core(&ctx.state, ctx.user, p.card_id, p.card).await.map_err(cmd_err)?;
        value(card)
    }
}

struct CardDelete;
#[async_trait::async_trait]
impl Command<CmdCtx> for CardDelete {
    fn meta(&self) -> CommandMeta {
        CommandMeta { id: "card.delete", summary: "Delete a card", params: "{ card_id }", writes: true }
    }
    async fn run(&self, ctx: &CmdCtx, p: Value) -> Result<Value, CommandError> {
        let p: CardIdParams = params(p)?;
        delete_card_core(&ctx.state, ctx.user, p.card_id).await.map_err(cmd_err)?;
        Ok(json!({ "deleted": true }))
    }
}

struct EpicList;
#[async_trait::async_trait]
impl Command<CmdCtx> for EpicList {
    fn meta(&self) -> CommandMeta {
        CommandMeta { id: "epic.list", summary: "List the epics in a space", params: "{ space_id }", writes: false }
    }
    async fn run(&self, ctx: &CmdCtx, p: Value) -> Result<Value, CommandError> {
        let p: SpaceParams = params(p)?;
        value(list_epics_core(&ctx.state, ctx.user, p.space_id).await.map_err(cmd_err)?)
    }
}

struct EpicCreate;
#[async_trait::async_trait]
impl Command<CmdCtx> for EpicCreate {
    fn meta(&self) -> CommandMeta {
        CommandMeta {
            id: "epic.create",
            summary: "Create an epic in a space",
            params: "{ space_id, title, description?, color?, status?, programme_id? }",
            writes: true,
        }
    }
    async fn run(&self, ctx: &CmdCtx, p: Value) -> Result<Value, CommandError> {
        let p: EpicCreateParams = params(p)?;
        value(create_epic_core(&ctx.state, ctx.user, p.space_id, p.epic).await.map_err(cmd_err)?)
    }
}

struct EpicUpdate;
#[async_trait::async_trait]
impl Command<CmdCtx> for EpicUpdate {
    fn meta(&self) -> CommandMeta {
        CommandMeta {
            id: "epic.update",
            summary: "Update an epic (title, status, colour, programme, …)",
            params: "{ epic_id, title, description, color, status, position, programme_id? }",
            writes: true,
        }
    }
    async fn run(&self, ctx: &CmdCtx, p: Value) -> Result<Value, CommandError> {
        let p: EpicUpdateParams = params(p)?;
        value(update_epic_core(&ctx.state, ctx.user, p.epic_id, p.epic).await.map_err(cmd_err)?)
    }
}

struct EpicDelete;
#[async_trait::async_trait]
impl Command<CmdCtx> for EpicDelete {
    fn meta(&self) -> CommandMeta {
        CommandMeta { id: "epic.delete", summary: "Delete an epic", params: "{ epic_id }", writes: true }
    }
    async fn run(&self, ctx: &CmdCtx, p: Value) -> Result<Value, CommandError> {
        let p: EpicIdParams = params(p)?;
        delete_epic_core(&ctx.state, ctx.user, p.epic_id).await.map_err(cmd_err)?;
        Ok(json!({ "deleted": true }))
    }
}

struct SprintList;
#[async_trait::async_trait]
impl Command<CmdCtx> for SprintList {
    fn meta(&self) -> CommandMeta {
        CommandMeta { id: "sprint.list", summary: "List the sprints in a space", params: "{ space_id }", writes: false }
    }
    async fn run(&self, ctx: &CmdCtx, p: Value) -> Result<Value, CommandError> {
        let p: SpaceParams = params(p)?;
        value(list_sprints_core(&ctx.state, ctx.user, p.space_id).await.map_err(cmd_err)?)
    }
}

struct SprintCreate;
#[async_trait::async_trait]
impl Command<CmdCtx> for SprintCreate {
    fn meta(&self) -> CommandMeta {
        CommandMeta {
            id: "sprint.create",
            summary: "Create a sprint in a space",
            params: "{ space_id, name, goal?, status?, starts_on?, ends_on? }",
            writes: true,
        }
    }
    async fn run(&self, ctx: &CmdCtx, p: Value) -> Result<Value, CommandError> {
        let p: SprintCreateParams = params(p)?;
        value(create_sprint_core(&ctx.state, ctx.user, p.space_id, p.sprint).await.map_err(cmd_err)?)
    }
}

struct SprintUpdate;
#[async_trait::async_trait]
impl Command<CmdCtx> for SprintUpdate {
    fn meta(&self) -> CommandMeta {
        CommandMeta {
            id: "sprint.update",
            summary: "Update a sprint (name, goal, dates, status)",
            params: "{ sprint_id, name, goal, status, starts_on?, ends_on?, position }",
            writes: true,
        }
    }
    async fn run(&self, ctx: &CmdCtx, p: Value) -> Result<Value, CommandError> {
        let p: SprintUpdateParams = params(p)?;
        value(update_sprint_core(&ctx.state, ctx.user, p.sprint_id, p.sprint).await.map_err(cmd_err)?)
    }
}

struct SprintDelete;
#[async_trait::async_trait]
impl Command<CmdCtx> for SprintDelete {
    fn meta(&self) -> CommandMeta {
        CommandMeta { id: "sprint.delete", summary: "Delete a sprint", params: "{ sprint_id }", writes: true }
    }
    async fn run(&self, ctx: &CmdCtx, p: Value) -> Result<Value, CommandError> {
        let p: SprintIdParams = params(p)?;
        delete_sprint_core(&ctx.state, ctx.user, p.sprint_id).await.map_err(cmd_err)?;
        Ok(json!({ "deleted": true }))
    }
}

struct ProgrammeList;
#[async_trait::async_trait]
impl Command<CmdCtx> for ProgrammeList {
    fn meta(&self) -> CommandMeta {
        CommandMeta { id: "programme.list", summary: "List the tenant's programmes", params: "{}", writes: false }
    }
    async fn run(&self, ctx: &CmdCtx, _p: Value) -> Result<Value, CommandError> {
        value(list_programmes_core(&ctx.state, ctx.user).await.map_err(cmd_err)?)
    }
}

struct ProgrammeCreate;
#[async_trait::async_trait]
impl Command<CmdCtx> for ProgrammeCreate {
    fn meta(&self) -> CommandMeta {
        CommandMeta {
            id: "programme.create",
            summary: "Create a tenant-level programme",
            params: "{ name, description?, color?, status?, starts_on?, ends_on? }",
            writes: true,
        }
    }
    async fn run(&self, ctx: &CmdCtx, p: Value) -> Result<Value, CommandError> {
        let p: ProgrammeCreateParams = params(p)?;
        value(create_programme_core(&ctx.state, ctx.user, p.programme).await.map_err(cmd_err)?)
    }
}

struct ProgrammeUpdate;
#[async_trait::async_trait]
impl Command<CmdCtx> for ProgrammeUpdate {
    fn meta(&self) -> CommandMeta {
        CommandMeta {
            id: "programme.update",
            summary: "Update a programme",
            params: "{ programme_id, name, description, color, status, starts_on?, ends_on?, position }",
            writes: true,
        }
    }
    async fn run(&self, ctx: &CmdCtx, p: Value) -> Result<Value, CommandError> {
        let p: ProgrammeUpdateParams = params(p)?;
        value(update_programme_core(&ctx.state, ctx.user, p.programme_id, p.programme).await.map_err(cmd_err)?)
    }
}

struct ProgrammeDelete;
#[async_trait::async_trait]
impl Command<CmdCtx> for ProgrammeDelete {
    fn meta(&self) -> CommandMeta {
        CommandMeta { id: "programme.delete", summary: "Delete a programme", params: "{ programme_id }", writes: true }
    }
    async fn run(&self, ctx: &CmdCtx, p: Value) -> Result<Value, CommandError> {
        let p: ProgrammeIdParams = params(p)?;
        delete_programme_core(&ctx.state, ctx.user, p.programme_id).await.map_err(cmd_err)?;
        Ok(json!({ "deleted": true }))
    }
}

/// Build plan0's command registry. Adding a command here exposes it to the UI-equivalent automation
/// surface and to MCP agents in one line.
pub fn registry() -> Registry<CmdCtx> {
    let mut r = Registry::new();
    r.register(Arc::new(CardList))
        .register(Arc::new(CardCreate))
        .register(Arc::new(CardUpdate))
        .register(Arc::new(CardDelete))
        .register(Arc::new(EpicList))
        .register(Arc::new(EpicCreate))
        .register(Arc::new(EpicUpdate))
        .register(Arc::new(EpicDelete))
        .register(Arc::new(SprintList))
        .register(Arc::new(SprintCreate))
        .register(Arc::new(SprintUpdate))
        .register(Arc::new(SprintDelete))
        .register(Arc::new(ProgrammeList))
        .register(Arc::new(ProgrammeCreate))
        .register(Arc::new(ProgrammeUpdate))
        .register(Arc::new(ProgrammeDelete));
    r
}

/// MCP endpoint (Streamable-HTTP style, request/response). One JSON-RPC message in, one out. The caller
/// must be authenticated (session or `Authorization: Bearer` API token). Write capability is the
/// credential's own: an interactive session has full authority, while an API token writes only if it was
/// granted `write` scope — so a read-only agent cannot mutate even if it knows a command id, and cannot
/// grant itself write access (there is no client-supplied scope to spoof).
pub async fn mcp_endpoint(
    State(state): State<AppState>,
    session: Session,
    Json(req): Json<Value>,
) -> Result<Json<Value>, AppError> {
    let (user, scope) = require_user_scoped(&session).await?;
    let allow_writes = scope.can_write();
    let reg = registry();
    let ctx = CmdCtx { state: state.clone(), user };
    let info = zero_command::mcp::ServerInfo { name: "plan0", version: env!("CARGO_PKG_VERSION") };
    let resp = zero_command::mcp::handle_rpc(&reg, &ctx, allow_writes, &info, &req)
        .await
        .unwrap_or(Value::Null);
    Ok(Json(resp))
}
