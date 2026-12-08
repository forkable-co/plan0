//! Email invitations: an org admin invites someone by email; the invitee
//! accepts via a tokened link, creating or signing into their account and
//! joining the org. Only a hash of the bearer token is stored.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use lettre::message::Mailbox;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tower_sessions::Session;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::AppState;
use crate::auth::{AuthResponse, hash_password, require_user, set_session, verify_password};
use crate::authz::{ObjType, ObjectRef};
use crate::email::Outgoing;
use crate::error::AppError;
use crate::members::{upsert_membership, valid_role};

const INVITE_TTL_DAYS: i64 = 7;

fn org_of(tenant_id: Uuid) -> ObjectRef {
    ObjectRef::new(ObjType::Org, tenant_id)
}

/// A fresh high-entropy bearer token (244 bits), URL-safe.
fn new_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

/// SHA-256 of the token, hex-encoded — what we store and look up by.
fn token_hash(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

#[derive(Deserialize, ToSchema)]
pub struct CreateInvite {
    email: String,
    role: String,
}

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct Invitation {
    id: Uuid,
    email: String,
    role: String,
    /// RFC3339.
    created_at: String,
    /// RFC3339.
    expires_at: String,
    accepted: bool,
}

/// Invite a person to the org by email. Requires org `manage`. Sends a tokened
/// accept link; the response never contains the raw token.
#[utoipa::path(post, path = "/v1/invitations", request_body = CreateInvite, tag = "invitations",
    responses((status = 201, body = Invitation), (status = 400), (status = 401),
              (status = 403), (status = 409)))]
pub async fn create_invite(
    State(state): State<AppState>,
    session: Session,
    Json(req): Json<CreateInvite>,
) -> Result<(StatusCode, Json<Invitation>), AppError> {
    let u = require_user(&session).await?;
    if !state.authz.check(u.tenant_id, u.user_id, "manage", org_of(u.tenant_id)).await? {
        return Err(AppError::Forbidden);
    }
    if !valid_role(&req.role) {
        return Err(AppError::BadRequest("role must be 'admin' or 'member'"));
    }
    let email = req.email.trim().to_string();
    let to: Mailbox =
        email.parse().map_err(|_| AppError::BadRequest("invalid email address"))?;

    let token = new_token();
    let hash = token_hash(&token);

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;

    // Already a member? Nothing to invite.
    let member_exists: bool = sqlx::query_scalar(
        "select exists(select 1 from memberships m join users us on us.id = m.user_id \
         where m.tenant_id = $1 and lower(us.email) = lower($2))",
    )
    .bind(u.tenant_id)
    .bind(&email)
    .fetch_one(&mut *tx)
    .await?;
    if member_exists {
        return Err(AppError::Conflict("that email is already a member"));
    }

    // One pending invite per email: drop any previous pending one, then insert.
    sqlx::query(
        "delete from invitations where tenant_id = $1 and lower(email) = lower($2) \
         and accepted_at is null",
    )
    .bind(u.tenant_id)
    .bind(&email)
    .execute(&mut *tx)
    .await?;

    let invite = sqlx::query_as::<_, Invitation>(
        "insert into invitations \
         (tenant_id, email, role, token_hash, invited_by, expires_at) \
         values ($1, $2, $3, $4, $5, now() + ($6 || ' days')::interval) \
         returning id, email, role, \
           to_char(created_at, 'YYYY-MM-DD\"T\"HH24:MI:SSOF') as created_at, \
           to_char(expires_at, 'YYYY-MM-DD\"T\"HH24:MI:SSOF') as expires_at, \
           (accepted_at is not null) as accepted",
    )
    .bind(u.tenant_id)
    .bind(&email)
    .bind(&req.role)
    .bind(&hash)
    .bind(u.user_id)
    .bind(INVITE_TTL_DAYS.to_string())
    .fetch_one(&mut *tx)
    .await?;

    // Org name + sender branding for the email.
    let (org_name, from_name, reply_to): (String, Option<String>, Option<String>) =
        sqlx::query_as("select name, email_from_name, email_reply_to from tenants where id = $1")
            .bind(u.tenant_id)
            .fetch_one(&mut *tx)
            .await?;
    tx.commit().await?;

    let app = &state.email_cfg.app_name;
    let link = format!("{}/invite/{}", state.email_cfg.base_url.trim_end_matches('/'), token);
    let reply_to = reply_to.and_then(|s| s.parse::<Mailbox>().ok());
    state
        .mailer
        .send(
            &state.email_cfg,
            Outgoing {
                to,
                from_name,
                reply_to,
                subject: format!("You're invited to {org_name} on {app}"),
                body: format!(
                    "You've been invited to join {org_name} on {app}.\n\n\
                     Accept your invitation:\n{link}\n\n\
                     This link expires in {INVITE_TTL_DAYS} days.\n"
                ),
            },
        )
        .await?;

    Ok((StatusCode::CREATED, Json(invite)))
}

/// List the org's invitations (pending and accepted). Requires org `manage`.
#[utoipa::path(get, path = "/v1/invitations", tag = "invitations",
    responses((status = 200, body = [Invitation]), (status = 401), (status = 403)))]
pub async fn list_invites(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<Vec<Invitation>>, AppError> {
    let u = require_user(&session).await?;
    if !state.authz.check(u.tenant_id, u.user_id, "manage", org_of(u.tenant_id)).await? {
        return Err(AppError::Forbidden);
    }
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let rows = sqlx::query_as::<_, Invitation>(
        "select id, email, role, \
           to_char(created_at, 'YYYY-MM-DD\"T\"HH24:MI:SSOF') as created_at, \
           to_char(expires_at, 'YYYY-MM-DD\"T\"HH24:MI:SSOF') as expires_at, \
           (accepted_at is not null) as accepted \
         from invitations where tenant_id = $1 order by created_at desc",
    )
    .bind(u.tenant_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(rows))
}

/// Revoke an invitation. Requires org `manage`.
#[utoipa::path(delete, path = "/v1/invitations/{invitation_id}", tag = "invitations",
    params(("invitation_id" = Uuid, Path, description = "Invitation id")),
    responses((status = 204), (status = 401), (status = 403)))]
pub async fn revoke_invite(
    State(state): State<AppState>,
    session: Session,
    Path(invitation_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let u = require_user(&session).await?;
    if !state.authz.check(u.tenant_id, u.user_id, "manage", org_of(u.tenant_id)).await? {
        return Err(AppError::Forbidden);
    }
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    sqlx::query("delete from invitations where id = $1")
        .bind(invitation_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TokenQuery {
    token: String,
}

#[derive(Serialize, ToSchema)]
pub struct InviteLookup {
    email: String,
    org_name: String,
    role: String,
    /// True if no account exists yet for this email (the accept form must then
    /// collect a display name and a new password).
    needs_account: bool,
}

/// Preview an invitation by token (public, unauthenticated). Returns 404 for an
/// invalid, expired, or already-accepted token (details deliberately hidden).
#[utoipa::path(get, path = "/v1/invitations/lookup", params(TokenQuery), tag = "invitations",
    responses((status = 200, body = InviteLookup), (status = 404)))]
pub async fn lookup_invite(
    State(state): State<AppState>,
    Query(q): Query<TokenQuery>,
) -> Result<Json<InviteLookup>, AppError> {
    let hash = token_hash(&q.token);
    let mut tx = state.pool.begin().await?;
    sqlx::query("select set_config('app.invite_token', $1, true)")
        .bind(&hash)
        .execute(&mut *tx)
        .await?;
    let row: Option<(String, String, String)> = sqlx::query_as(
        "select i.email, i.role, t.name from invitations i join tenants t on t.id = i.tenant_id \
         where i.token_hash = $1 and i.accepted_at is null and i.expires_at > now()",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((email, role, org_name)) = row else {
        tx.commit().await?;
        return Err(AppError::NotFound);
    };
    let has_account: bool =
        sqlx::query_scalar("select exists(select 1 from users where lower(email) = lower($1))")
            .bind(&email)
            .fetch_one(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(Json(InviteLookup { email, org_name, role, needs_account: !has_account }))
}

#[derive(Deserialize, ToSchema)]
pub struct AcceptInvite {
    token: String,
    /// Required only when creating a new account.
    #[serde(default)]
    display_name: Option<String>,
    password: String,
}

/// Accept an invitation (public). Creates the account if new (needs
/// `display_name` + `password`) or signs into the existing one (needs the
/// matching `password`), joins the org, and starts a session.
#[utoipa::path(post, path = "/v1/invitations/accept", request_body = AcceptInvite,
    tag = "invitations",
    responses((status = 200, body = AuthResponse), (status = 400), (status = 401),
              (status = 404), (status = 409)))]
pub async fn accept_invite(
    State(state): State<AppState>,
    session: Session,
    Json(req): Json<AcceptInvite>,
) -> Result<Json<AuthResponse>, AppError> {
    let hash = token_hash(&req.token);
    let mut tx = state.pool.begin().await?;
    sqlx::query("select set_config('app.invite_token', $1, true)")
        .bind(&hash)
        .execute(&mut *tx)
        .await?;

    let invite: Option<(Uuid, Uuid, String, String)> = sqlx::query_as(
        "select id, tenant_id, email, role from invitations \
         where token_hash = $1 and accepted_at is null and expires_at > now()",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((invite_id, tenant_id, email, role)) = invite else {
        return Err(AppError::NotFound);
    };

    // Existing account by email?
    let existing: Option<(Uuid, Option<String>)> =
        sqlx::query_as("select id, password_hash from users where lower(email) = lower($1)")
            .bind(&email)
            .fetch_optional(&mut *tx)
            .await?;

    let user_id = match existing {
        Some((id, stored)) => {
            let ok = stored.map(|h| verify_password(&req.password, &h)).unwrap_or(false);
            if !ok {
                return Err(AppError::Unauthorized);
            }
            id
        }
        None => {
            let display_name = req
                .display_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or(AppError::BadRequest("display_name is required for a new account"))?;
            if req.password.len() < 8 {
                return Err(AppError::BadRequest("password too short (min 8)"));
            }
            let password_hash = hash_password(&req.password)?;
            sqlx::query_scalar::<_, Uuid>(
                "insert into users (email, display_name, password_hash) \
                 values ($1, $2, $3) returning id",
            )
            .bind(&email)
            .bind(display_name)
            .bind(&password_hash)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| {
                if e.as_database_error().map(|d| d.is_unique_violation()).unwrap_or(false) {
                    AppError::Conflict("email already registered")
                } else {
                    e.into()
                }
            })?
        }
    };

    // Join the org (needs the tenant RLS scope) and consume the invitation.
    sqlx::query("select set_config('app.tenant_id', $1, true)")
        .bind(tenant_id.to_string())
        .execute(&mut *tx)
        .await?;
    upsert_membership(&mut tx, tenant_id, user_id, &role).await?;
    sqlx::query("update invitations set accepted_at = now() where id = $1")
        .bind(invite_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    set_session(&session, user_id, tenant_id).await?;
    Ok(Json(AuthResponse { user_id, tenant_id }))
}
