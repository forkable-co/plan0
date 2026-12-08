//! Password authentication + session-backed current-user.
//!
//! Minimal but real: argon2 password hashing and a signed session carrying the
//! user and active tenant. Passkeys (webauthn-rs) are a planned follow-up.

use argon2::password_hash::{PasswordHash, SaltString};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use rand_core::OsRng;
use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use utoipa::ToSchema;
use sqlx::Row;
use tower_sessions::Session;
use uuid::Uuid;

use crate::AppState;
use crate::error::AppError;

const K_UID: &str = "uid";
const K_TID: &str = "tid";

/// The authenticated subject, resolved from the session.
#[derive(Clone, Copy)]
pub struct CurrentUser {
    pub user_id: Uuid,
    pub tenant_id: Uuid,
}

tokio::task_local! {
    /// Identity resolved from an `Authorization: Bearer` API token by the
    /// bearer-auth middleware, scoped to the current request. `require_user`
    /// falls back to this when there is no session. Unset for session requests.
    pub static BEARER_USER: Option<CurrentUser>;
}

/// Require an authenticated caller: a logged-in session, or a valid API token
/// (resolved into [`BEARER_USER`] by the middleware). Otherwise `401`.
pub async fn require_user(session: &Session) -> Result<CurrentUser, AppError> {
    let user_id: Option<Uuid> = session.get(K_UID).await.unwrap_or(None);
    let tenant_id: Option<Uuid> = session.get(K_TID).await.unwrap_or(None);
    if let (Some(user_id), Some(tenant_id)) = (user_id, tenant_id) {
        return Ok(CurrentUser { user_id, tenant_id });
    }
    // No session — fall back to a bearer-token identity if one was resolved.
    if let Ok(Some(cu)) = BEARER_USER.try_with(|cu| *cu) {
        return Ok(cu);
    }
    Err(AppError::Unauthorized)
}

pub(crate) fn hash_password(pw: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(pw.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| AppError::Internal(anyhow::anyhow!("password hashing failed")))
}

pub(crate) fn verify_password(pw: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|ph| Argon2::default().verify_password(pw.as_bytes(), &ph).is_ok())
        .unwrap_or(false)
}

fn org_slug(name: &str) -> String {
    let s = slug::slugify(name);
    if s.is_empty() { "org".into() } else { s }
}

fn is_unique_violation(e: &sqlx::Error) -> bool {
    e.as_database_error().map(|d| d.is_unique_violation()).unwrap_or(false)
}

pub(crate) async fn set_session(
    session: &Session,
    user_id: Uuid,
    tenant_id: Uuid,
) -> Result<(), AppError> {
    let err = || AppError::Internal(anyhow::anyhow!("session write failed"));
    session.insert(K_UID, user_id).await.map_err(|_| err())?;
    session.insert(K_TID, tenant_id).await.map_err(|_| err())?;
    Ok(())
}

/// Identity returned by signup/login/me.
#[derive(Serialize, ToSchema)]
pub struct AuthResponse {
    pub user_id: Uuid,
    pub tenant_id: Uuid,
}

#[derive(Deserialize, ToSchema)]
pub struct SignupReq {
    pub email: String,
    pub display_name: String,
    pub password: String,
    pub org_name: String,
}

/// Create the first user of a new org, make them its admin, and log them in.
#[utoipa::path(
    post, path = "/v1/auth/signup", request_body = SignupReq, tag = "auth",
    responses((status = 200, body = AuthResponse), (status = 400), (status = 409))
)]
pub async fn signup(
    State(state): State<AppState>,
    session: Session,
    Json(req): Json<SignupReq>,
) -> Result<Json<AuthResponse>, AppError> {
    if req.password.len() < 8 {
        return Err(AppError::BadRequest("password too short (min 8)"));
    }
    let password_hash = hash_password(&req.password)?;

    // Org (tenant) and user live outside tenant-RLS.
    let tenant_id: Uuid =
        sqlx::query_scalar("insert into tenants (slug, name) values ($1, $2) returning id")
            .bind(org_slug(&req.org_name))
            .bind(&req.org_name)
            .fetch_one(&state.pool)
            .await?;

    let user_id: Uuid = match sqlx::query_scalar(
        "insert into users (email, display_name, password_hash) values ($1, $2, $3) returning id",
    )
    .bind(&req.email)
    .bind(&req.display_name)
    .bind(&password_hash)
    .fetch_one(&state.pool)
    .await
    {
        Ok(id) => id,
        Err(e) if is_unique_violation(&e) => {
            return Err(AppError::Conflict("email already registered"));
        }
        Err(e) => return Err(e.into()),
    };

    // Membership + the org#admin tuple live under tenant-RLS.
    let mut tx = crate::db::begin_tenant(&state.pool, tenant_id).await?;
    sqlx::query("insert into memberships (tenant_id, user_id, role) values ($1, $2, 'admin')")
        .bind(tenant_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "insert into relationships \
         (tenant_id, object_type, object_id, relation, subject_type, subject_id) \
         values ($1, 'org', $2, 'admin', 'user', $3)",
    )
    .bind(tenant_id)
    .bind(tenant_id)
    .bind(user_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;

    set_session(&session, user_id, tenant_id).await?;
    Ok(Json(AuthResponse { user_id, tenant_id }))
}

#[derive(Deserialize, ToSchema)]
pub struct LoginReq {
    pub email: String,
    pub password: String,
}

#[utoipa::path(
    post, path = "/v1/auth/login", request_body = LoginReq, tag = "auth",
    responses((status = 200, body = AuthResponse), (status = 401), (status = 403))
)]
pub async fn login(
    State(state): State<AppState>,
    session: Session,
    Json(req): Json<LoginReq>,
) -> Result<Json<AuthResponse>, AppError> {
    let row = sqlx::query("select id, password_hash from users where email = $1")
        .bind(&req.email)
        .fetch_optional(&state.pool)
        .await?;
    let Some(row) = row else {
        return Err(AppError::Unauthorized);
    };
    let user_id: Uuid = row.get("id");
    let stored: Option<String> = row.get("password_hash");
    let Some(stored) = stored else {
        return Err(AppError::Unauthorized);
    };
    if !verify_password(&req.password, &stored) {
        return Err(AppError::Unauthorized);
    }

    // Discover the user's tenant. The memberships policy also permits a user's
    // own rows via app.user_id (migration 0003), so this cross-tenant lookup is
    // allowed even without a tenant context yet.
    let mut tx = state.pool.begin().await?;
    sqlx::query("select set_config('app.user_id', $1, true)")
        .bind(user_id.to_string())
        .execute(&mut *tx)
        .await?;
    let tenant_id: Option<Uuid> = sqlx::query_scalar(
        "select tenant_id from memberships where user_id = $1 order by created_at limit 1",
    )
    .bind(user_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let Some(tenant_id) = tenant_id else {
        return Err(AppError::Forbidden);
    };

    set_session(&session, user_id, tenant_id).await?;
    Ok(Json(AuthResponse { user_id, tenant_id }))
}

#[utoipa::path(
    get, path = "/v1/auth/me", tag = "auth",
    responses((status = 200, body = AuthResponse), (status = 401))
)]
pub async fn me(session: Session) -> Result<Json<AuthResponse>, AppError> {
    let u = require_user(&session).await?;
    Ok(Json(AuthResponse { user_id: u.user_id, tenant_id: u.tenant_id }))
}

pub async fn logout(session: Session) -> Result<Json<Value>, AppError> {
    session
        .flush()
        .await
        .map_err(|_| AppError::Internal(anyhow::anyhow!("session flush failed")))?;
    Ok(Json(json!({ "ok": true })))
}
