mod auth;
mod authz;
mod config;
mod db;
mod error;
mod grants;
mod pages;
mod routes;
mod spaces;

use sqlx::postgres::PgPoolOptions;
use tower_http::trace::TraceLayer;
use tracing_subscriber::{EnvFilter, fmt};

use crate::authz::PgAuthz;
use crate::config::Config;

/// Shared application state handed to every request handler.
#[derive(Clone)]
pub struct AppState {
    pub pool: sqlx::PgPool,
    /// Postgres-backed ReBAC authorizer — the product's core differentiator.
    /// Enforced in the space handlers; see `docs/tech-architecture.md`.
    pub authz: PgAuthz,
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

    let authz = PgAuthz::new(pool.clone());
    let state = AppState { pool, authz };

    let app = routes::build_router(state).layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(&cfg.bind_addr).await?;
    tracing::info!("listening on http://{}", cfg.bind_addr);
    axum::serve(listener, app).await?;

    Ok(())
}
