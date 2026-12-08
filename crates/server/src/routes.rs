use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};
use tower_sessions::{MemoryStore, SessionManagerLayer};

use crate::AppState;
use crate::error::AppError;
use crate::{auth, spaces};

/// Build the full application router, including the session layer.
///
/// Sessions use an in-memory store for now (fine for a single-process
/// prototype; swap for a Postgres-backed store before horizontal scaling).
pub fn build_router(state: AppState) -> Router {
    let sessions = SessionManagerLayer::new(MemoryStore::default()).with_secure(false);
    Router::new()
        .route("/health", get(health))
        .route("/v1/auth/signup", post(auth::signup))
        .route("/v1/auth/login", post(auth::login))
        .route("/v1/auth/logout", post(auth::logout))
        .route("/v1/auth/me", get(auth::me))
        .route("/v1/spaces", get(spaces::list_spaces).post(spaces::create_space))
        .with_state(state)
        .layer(sessions)
}

async fn health(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    sqlx::query("select 1").execute(&state.pool).await?;
    Ok(Json(json!({ "status": "ok" })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authz::PgAuthz;
    use axum::http::StatusCode;
    use axum_test::TestServer;
    use sqlx::PgPool;
    use uuid::Uuid;

    // End-to-end over HTTP with a real session cookie + Postgres. Ignored by
    // default; run with a server up and DATABASE_URL set (see pg.rs).
    #[tokio::test]
    #[ignore]
    async fn signup_create_and_list_spaces_enforced() -> anyhow::Result<()> {
        let url = std::env::var("DATABASE_URL").expect("DATABASE_URL for the ignored test");
        let pool = PgPool::connect(&url).await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        let state = AppState { pool: pool.clone(), authz: PgAuthz::new(pool.clone()) };

        let mut server = TestServer::new(build_router(state));
        server.save_cookies();

        // Unauthenticated write is rejected.
        server
            .post("/v1/spaces")
            .json(&json!({ "slug": "x", "name": "X" }))
            .await
            .assert_status(StatusCode::UNAUTHORIZED);

        // Sign up (creates org + admin, logs in via session cookie).
        let email = format!("a-{}@example.test", Uuid::new_v4());
        let org = format!("Org {}", Uuid::new_v4());
        server
            .post("/v1/auth/signup")
            .json(&json!({
                "email": email, "display_name": "A",
                "password": "password123", "org_name": org
            }))
            .await
            .assert_status_ok();

        // As admin, creating a space succeeds (manage on org).
        let slug = format!("s{}", Uuid::new_v4().simple());
        server
            .post("/v1/spaces")
            .json(&json!({ "slug": slug, "name": "General" }))
            .await
            .assert_status(StatusCode::CREATED);

        // And it is visible to the creator.
        let resp = server.get("/v1/spaces").await;
        resp.assert_status_ok();
        let spaces: Value = resp.json();
        let found = spaces
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["slug"] == serde_json::Value::String(slug.clone()));
        assert!(found, "created space should be listed");
        Ok(())
    }
}
