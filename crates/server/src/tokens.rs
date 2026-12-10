//! Personal API tokens: create/list/revoke (session-managed), plus the
//! bearer-auth middleware that resolves an `Authorization: Bearer` token into a
//! request-scoped identity (see [`crate::auth::BEARER_USER`]). Only a SHA-256
//! hash of each token is stored; the raw value is returned once on creation.

use axum::Json;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use tower_sessions::Session;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::AppState;
use crate::auth::{AuthScope, BEARER_USER, BearerIdentity, CurrentUser, require_user};
use crate::error::AppError;

/// SHA-256 of the token, hex-encoded — what we store and look up by (shared `zero-auth`).
fn token_hash(token: &str) -> String {
    zero_auth::token_hash(token)
}

/// Parse a bearer token out of the Authorization header.
fn bearer_token(headers: &HeaderMap) -> Option<String> {
    let v = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    v.strip_prefix("Bearer ").map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
}

/// Resolve a raw token to its owner and granted scope, updating last-used.
/// Returns None if the token is unknown or expired (or carries an unknown
/// scope, which fails closed).
async fn resolve(state: &AppState, token: &str) -> Option<BearerIdentity> {
    let hash = token_hash(token);
    let mut tx = state.pool.begin().await.ok()?;
    sqlx::query("select set_config('app.api_token', $1, true)")
        .bind(&hash)
        .execute(&mut *tx)
        .await
        .ok()?;
    let row: Option<(Uuid, Uuid, String)> = sqlx::query_as(
        "select user_id, tenant_id, scope from api_tokens \
         where token_hash = $1 and (expires_at is null or expires_at > now())",
    )
    .bind(&hash)
    .fetch_optional(&mut *tx)
    .await
    .ok()?;
    if let Some((user_id, tenant_id, scope)) = row {
        let scope = AuthScope::parse(&scope)?; // unknown scope → deny
        let _ = sqlx::query("update api_tokens set last_used_at = now() where token_hash = $1")
            .bind(&hash)
            .execute(&mut *tx)
            .await;
        tx.commit().await.ok()?;
        Some(BearerIdentity { user: CurrentUser { user_id, tenant_id }, scope })
    } else {
        let _ = tx.commit().await;
        None
    }
}

/// Does this HTTP method change state? GET/HEAD/OPTIONS are safe; everything
/// else is treated as a write.
fn is_mutating(method: &Method) -> bool {
    !matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

/// Middleware: if the request carries a valid API token, make its identity
/// available to `require_user` for the duration of the request. Session
/// requests pass through untouched (no Authorization header → no lookup).
///
/// A **read**-scoped token may not perform state-changing requests: a mutating
/// method is rejected `403` here, so read tokens are read-only across the whole
/// REST surface, not just where a handler remembers to check. The `/v1/mcp`
/// endpoint is exempt because it multiplexes reads and writes over one POST and
/// enforces write scope per-command itself (never more permissively than this).
pub async fn bearer_auth(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let ident = match bearer_token(req.headers()) {
        Some(tok) => resolve(&state, &tok).await,
        None => None,
    };
    if let Some(b) = ident {
        if b.scope == AuthScope::Read
            && is_mutating(req.method())
            && req.uri().path() != "/v1/mcp"
        {
            return AppError::Forbidden.into_response();
        }
    }
    BEARER_USER.scope(ident, next.run(req)).await
}

#[derive(Deserialize, ToSchema)]
pub struct CreateToken {
    name: String,
    /// Optional lifetime in days; omitted means the token never expires.
    #[serde(default)]
    expires_in_days: Option<i64>,
    /// Write capability: `"read"` (default, least privilege) or `"write"`. A
    /// read token cannot mutate anything, over REST or the MCP surface.
    #[serde(default)]
    scope: Option<String>,
}

/// Returned once, on creation — the only time the raw `token` is revealed.
#[derive(Serialize, ToSchema)]
pub struct TokenCreated {
    id: Uuid,
    name: String,
    prefix: String,
    /// The secret. Store it now; it is not retrievable later.
    token: String,
    scope: String,
    created_at: String,
    expires_at: Option<String>,
}

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct TokenInfo {
    id: Uuid,
    name: String,
    prefix: String,
    scope: String,
    created_at: String,
    last_used_at: Option<String>,
    expires_at: Option<String>,
}

/// Create a personal API token. Returns the raw secret once.
#[utoipa::path(post, path = "/v1/tokens", request_body = CreateToken, tag = "tokens",
    responses((status = 201, body = TokenCreated), (status = 400), (status = 401)))]
pub async fn create_token(
    State(state): State<AppState>,
    session: Session,
    Json(req): Json<CreateToken>,
) -> Result<(StatusCode, Json<TokenCreated>), AppError> {
    let u = require_user(&session).await?;
    let name = req.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::BadRequest("token name is required"));
    }
    let scope = match req.scope.as_deref() {
        None | Some("read") => AuthScope::Read,
        Some("write") => AuthScope::Write,
        Some(_) => return Err(AppError::BadRequest("scope must be 'read' or 'write'")),
    };

    let minted = zero_auth::generate_token("plan0_");
    let (token, hash, prefix) = (minted.raw, minted.hash, minted.prefix);
    let days = req.expires_in_days.filter(|d| *d > 0);

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let (id, created_at, expires_at): (Uuid, String, Option<String>) = sqlx::query_as(
        "insert into api_tokens (tenant_id, user_id, name, token_hash, prefix, scope, expires_at) \
         values ($1, $2, $3, $4, $5, $6, case when $7::bigint is null then null \
                 else now() + ($7 || ' days')::interval end) \
         returning id, to_char(created_at, 'YYYY-MM-DD\"T\"HH24:MI:SSOF'), \
           to_char(expires_at, 'YYYY-MM-DD\"T\"HH24:MI:SSOF')",
    )
    .bind(u.tenant_id)
    .bind(u.user_id)
    .bind(&name)
    .bind(&hash)
    .bind(&prefix)
    .bind(scope.as_str())
    .bind(days)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        Json(TokenCreated {
            id,
            name,
            prefix,
            token,
            scope: scope.as_str().to_string(),
            created_at,
            expires_at,
        }),
    ))
}

/// List the caller's API tokens (never the secrets).
#[utoipa::path(get, path = "/v1/tokens", tag = "tokens",
    responses((status = 200, body = [TokenInfo]), (status = 401)))]
pub async fn list_tokens(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<Vec<TokenInfo>>, AppError> {
    let u = require_user(&session).await?;
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let rows = sqlx::query_as::<_, TokenInfo>(
        "select id, name, prefix, scope, \
           to_char(created_at, 'YYYY-MM-DD\"T\"HH24:MI:SSOF') as created_at, \
           to_char(last_used_at, 'YYYY-MM-DD\"T\"HH24:MI:SSOF') as last_used_at, \
           to_char(expires_at, 'YYYY-MM-DD\"T\"HH24:MI:SSOF') as expires_at \
         from api_tokens where user_id = $1 order by created_at desc",
    )
    .bind(u.user_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(rows))
}

/// Revoke one of the caller's API tokens.
#[utoipa::path(delete, path = "/v1/tokens/{token_id}", tag = "tokens",
    params(("token_id" = Uuid, Path, description = "Token id")),
    responses((status = 204), (status = 401), (status = 404)))]
pub async fn revoke_token(
    State(state): State<AppState>,
    session: Session,
    Path(token_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    let u = require_user(&session).await?;
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let done = sqlx::query("delete from api_tokens where id = $1 and user_id = $2")
        .bind(token_id)
        .bind(u.user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    if done.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
