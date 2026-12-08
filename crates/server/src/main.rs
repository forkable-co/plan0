mod authz;
mod config;
mod error;
mod routes;

use std::sync::Arc;

use sqlx::postgres::PgPoolOptions;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{EnvFilter, fmt};

use crate::authz::{Authorizer, Engine, MemStore};
use crate::config::Config;

/// Shared application state handed to every request handler.
#[derive(Clone)]
pub struct AppState {
    pub pool: sqlx::PgPool,
    /// The authorization engine — the product's core differentiator. See
    /// `authz.rs` and `docs/tech-architecture.md` (Decision 1).
    pub authz: Arc<dyn Authorizer>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenvy::dotenv();
    fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,plan0_server=debug")),
        )
        .init();

    let cfg = Config::from_env()?;

    let pool = PgPoolOptions::new()
        .max_connections(cfg.db_max_connections)
        .connect(&cfg.database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    tracing::info!("migrations applied");

    let state = AppState {
        pool,
        // The ReBAC engine behind the Authorizer seam. Relationship tuples will
        // be served by the Postgres-backed store (migration 0002_authz.sql); an
        // empty in-memory store is fail-closed in the meantime.
        authz: Arc::new(Engine::new(MemStore::new())),
    };

    let app = routes::router(state).layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(&cfg.bind_addr).await?;
    tracing::info!("listening on http://{}", cfg.bind_addr);
    axum::serve(listener, app).await?;

    Ok(())
}
