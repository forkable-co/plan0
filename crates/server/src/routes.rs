use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::AppState;
use crate::error::AppError;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/v1/spaces", get(list_spaces))
        .with_state(state)
}

/// Liveness + database connectivity probe.
async fn health(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    sqlx::query("select 1").execute(&state.pool).await?;
    Ok(Json(json!({ "status": "ok" })))
}

#[derive(Serialize, sqlx::FromRow)]
struct Space {
    id: Uuid,
    tenant_id: Uuid,
    slug: String,
    name: String,
    is_private: bool,
}

/// Lists spaces for the tenant named in the `x-tenant-id` header, demonstrating
/// the per-request tenant-isolation pattern: we set `app.tenant_id` as a
/// transaction-local GUC, so Postgres row-level security filters rows to the
/// active tenant — even if application code forgets a `WHERE tenant_id`.
///
/// (Tenant resolution is a stub here; real requests will derive the tenant from
/// the authenticated session + subdomain, not a client-supplied header.)
async fn list_spaces(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<Space>>, AppError> {
    let tenant_id = headers
        .get("x-tenant-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(AppError::BadRequest("missing or invalid x-tenant-id header"))?;

    let mut tx = state.pool.begin().await?;
    sqlx::query("select set_config('app.tenant_id', $1, true)")
        .bind(tenant_id.to_string())
        .execute(&mut *tx)
        .await?;

    let spaces = sqlx::query_as::<_, Space>(
        "select id, tenant_id, slug, name, is_private from spaces order by name",
    )
    .fetch_all(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(spaces))
}
