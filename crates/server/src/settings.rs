//! Tenant settings. Currently the per-tenant email branding (sender display
//! name + reply-to) and a "send test email" action to verify the instance's
//! transport. Admin-only (org `manage`).

use axum::Json;
use axum::extract::State;
use lettre::message::Mailbox;
use serde::{Deserialize, Serialize};
use tower_sessions::Session;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::AppState;
use crate::auth::require_user;
use crate::authz::{ObjType, ObjectRef};
use crate::email::Outgoing;
use crate::error::AppError;

#[derive(Serialize, ToSchema)]
pub struct EmailSettings {
    /// Tenant override for the sender display name (null = instance default).
    from_name: Option<String>,
    /// Tenant override for the reply-to address (null = none).
    reply_to: Option<String>,
    /// The instance's sender address (read-only; set by the admin via env).
    effective_from: String,
    /// The instance product name.
    app_name: String,
}

#[derive(Deserialize, ToSchema)]
pub struct UpdateEmailSettings {
    /// New display name, or null to clear (use the instance default).
    #[serde(default)]
    from_name: Option<String>,
    /// New reply-to address, or null to clear. Validated as an email address.
    #[serde(default)]
    reply_to: Option<String>,
}

fn org_of(tenant_id: Uuid) -> ObjectRef {
    ObjectRef::new(ObjType::Org, tenant_id)
}

/// Read the tenant's email settings. Requires org `manage`.
#[utoipa::path(get, path = "/v1/settings/email", tag = "settings",
    responses((status = 200, body = EmailSettings), (status = 401), (status = 403)))]
pub async fn get_email_settings(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<EmailSettings>, AppError> {
    let u = require_user(&session).await?;
    if !state.authz.check(u.tenant_id, u.user_id, "manage", org_of(u.tenant_id)).await? {
        return Err(AppError::Forbidden);
    }
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let (from_name, reply_to): (Option<String>, Option<String>) =
        sqlx::query_as("select email_from_name, email_reply_to from tenants where id = $1")
            .bind(u.tenant_id)
            .fetch_one(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(Json(EmailSettings {
        from_name,
        reply_to,
        effective_from: state.email_cfg.from.to_string(),
        app_name: state.email_cfg.app_name.clone(),
    }))
}

/// Update the tenant's email settings. Requires org `manage`.
#[utoipa::path(put, path = "/v1/settings/email", request_body = UpdateEmailSettings,
    tag = "settings",
    responses((status = 200, body = EmailSettings), (status = 400), (status = 401), (status = 403)))]
pub async fn update_email_settings(
    State(state): State<AppState>,
    session: Session,
    Json(req): Json<UpdateEmailSettings>,
) -> Result<Json<EmailSettings>, AppError> {
    let u = require_user(&session).await?;
    if !state.authz.check(u.tenant_id, u.user_id, "manage", org_of(u.tenant_id)).await? {
        return Err(AppError::Forbidden);
    }

    // Normalise empty strings to null; validate reply-to as an address.
    let from_name = req.from_name.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let reply_to = req.reply_to.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if let Some(rt) = &reply_to {
        rt.parse::<Mailbox>().map_err(|_| AppError::BadRequest("reply_to is not a valid email address"))?;
    }

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    sqlx::query("update tenants set email_from_name = $1, email_reply_to = $2 where id = $3")
        .bind(&from_name)
        .bind(&reply_to)
        .bind(u.tenant_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(Json(EmailSettings {
        from_name,
        reply_to,
        effective_from: state.email_cfg.from.to_string(),
        app_name: state.email_cfg.app_name.clone(),
    }))
}

#[derive(Serialize, ToSchema)]
pub struct TestResult {
    sent_to: String,
}

/// Send a test email to the caller's own address, exercising the full pipeline
/// (instance transport + tenant overrides). Requires org `manage`.
#[utoipa::path(post, path = "/v1/settings/email/test", tag = "settings",
    responses((status = 200, body = TestResult), (status = 401), (status = 403)))]
pub async fn send_test_email(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<TestResult>, AppError> {
    let u = require_user(&session).await?;
    if !state.authz.check(u.tenant_id, u.user_id, "manage", org_of(u.tenant_id)).await? {
        return Err(AppError::Forbidden);
    }

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let (email, from_name, reply_to): (String, Option<String>, Option<String>) = sqlx::query_as(
        "select u.email, t.email_from_name, t.email_reply_to \
         from users u, tenants t where u.id = $1 and t.id = $2",
    )
    .bind(u.user_id)
    .bind(u.tenant_id)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    let to: Mailbox = email
        .parse()
        .map_err(|_| AppError::Internal(anyhow::anyhow!("your account email is not valid")))?;
    let reply_to = reply_to.and_then(|s| s.parse::<Mailbox>().ok());
    let app = &state.email_cfg.app_name;

    state
        .mailer
        .send(
            &state.email_cfg,
            Outgoing {
                to,
                from_name,
                reply_to,
                subject: format!("{app}: test email"),
                body: format!(
                    "This is a test message from your {app} instance.\n\n\
                     If you received it, outbound email is configured correctly.\n"
                ),
            },
        )
        .await?;

    Ok(Json(TestResult { sent_to: email }))
}
