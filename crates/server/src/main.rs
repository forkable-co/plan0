mod attachments;
mod auth;
mod authz;
mod cards;
mod commands;
mod comments;
mod config;
mod db;
mod email;
mod epics;
mod error;
mod export;
mod grants;
mod groups;
mod id0;
mod invitations;
mod members;
mod openapi;
mod pages;
mod programmes;
mod routes;
mod search;
mod settings;
mod spaces;
mod sprints;
mod storage;
mod templates;
mod tokens;

use std::time::Duration;

use axum::http::{HeaderName, HeaderValue, header};
use axum::routing::get;
use axum_prometheus::PrometheusMetricLayer;
use sqlx::postgres::PgPoolOptions;
use tower_http::compression::CompressionLayer;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;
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
    /// Attachment bytes store (S3 / local FS / memory), chosen per instance.
    pub store: crate::storage::Store,
    /// Outbound email transport (smtp / log / memory), chosen per instance.
    pub mailer: crate::email::Mailer,
    /// Instance email sender defaults; tenants override name/reply-to.
    pub email_cfg: crate::email::EmailConfig,
    /// When set, plan0 also accepts id0-issued bearer tokens (validated against
    /// id0's JWKS). `None` → password login only. The `id0::bearer_auth`
    /// middleware uses this; password-session auth is unchanged.
    pub id0: Option<std::sync::Arc<id0::Verifier>>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Emit the OpenAPI spec and exit (no DB needed) — used for client codegen.
    if std::env::args().any(|a| a == "--dump-openapi") {
        use utoipa::OpenApi;
        println!("{}", serde_json::to_string_pretty(&openapi::ApiDoc::openapi())?);
        return Ok(());
    }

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
    let store = storage::from_env()?;
    let mailer = email::Mailer::from_env()?;
    let email_cfg = email::EmailConfig::from_env()?;
    let sessions = routes::session_layer(&pool, cfg.secure_cookies).await?;

    // id0 (shared sign-in): when configured, build the JWKS verifier once at
    // startup so plan0 ALSO accepts id0 bearer tokens. Off by default — password
    // login only. (Fetches ID0_JWKS_URL now, so a bad URL fails fast at boot.)
    let id0 = match &cfg.id0 {
        Some(c) => {
            let v = id0::Verifier::from_config(c).await?;
            tracing::info!("id0 client enabled: accepting id0 bearer tokens");
            Some(std::sync::Arc::new(v))
        }
        None => {
            tracing::info!(
                "id0 client disabled (neither ID0_JWKS_URL nor ID0_JWKS_JSON set): password login only"
            );
            None
        }
    };
    let state = AppState { pool, authz, store, mailer, email_cfg, id0 };

    // HTTP metrics (request count + latency histograms), exposed at /metrics
    // for Prometheus. The reverse proxy only forwards /v1 and /api-docs, so
    // /metrics is reachable only inside the deployment (scrape it internally).
    let (prometheus_layer, metric_handle) = PrometheusMetricLayer::pair();

    // Frame-embedding policy (see cfg.frame_ancestors): an allowlist needs CSP
    // frame-ancestors; with none configured, fall back to X-Frame-Options: DENY.
    let frame_layer = match cfg.frame_ancestors.as_deref().filter(|s| !s.is_empty()) {
        Some(fa) => SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_str(&format!("frame-ancestors {fa}"))?,
        ),
        None => SetResponseHeaderLayer::overriding(
            HeaderName::from_static("x-frame-options"),
            HeaderValue::from_static("DENY"),
        ),
    };

    let app = routes::build_router(state, sessions, cfg.max_upload_bytes, cfg.rate_limit, &cfg.web_dist)
        .route(
            "/metrics",
            get(move || {
                let handle = metric_handle.clone();
                async move { handle.render() }
            }),
        )
        .layer(prometheus_layer)
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        // Framing policy: standalone, deny all framing (clickjacking-safe). When the
        // suite deploys plan0, it sets FRAME_ANCESTORS to the shell origin so only the
        // shell may embed it — sent as CSP frame-ancestors (X-Frame-Options can't
        // express an allowlist).
        .layer(frame_layer)
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        ))
        .layer(CompressionLayer::new())
        .layer(TimeoutLayer::with_status_code(
            axum::http::StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(30),
        ))
        .layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(&cfg.bind_addr).await?;
    tracing::info!("listening on http://{}", cfg.bind_addr);
    // Connect-info so the rate limiter can fall back to the peer IP when no
    // forwarding header is present (e.g. running without a reverse proxy).
    axum::serve(listener, app.into_make_service_with_connect_info::<std::net::SocketAddr>())
        .await?;

    Ok(())
}
