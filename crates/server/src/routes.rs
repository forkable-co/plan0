use std::sync::Arc;
use std::time::Duration;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{StatusCode, Uri};
use axum::response::{Html, IntoResponse};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use tower_http::services::ServeDir;
use serde_json::{Value, json};
use sqlx::PgPool;
use governor::middleware::NoOpMiddleware;
use tower_governor::GovernorLayer;
use tower_governor::governor::{GovernorConfig, GovernorConfigBuilder};
use tower_governor::key_extractor::SmartIpKeyExtractor;
use tower_sessions::SessionManagerLayer;
use tower_sessions_sqlx_store::PostgresStore;

use crate::AppState;
use crate::error::AppError;
use crate::openapi::ApiDoc;
use crate::{
    attachments, auth, cards, commands, comments, epics, export, grants, groups, invitations, members, pages,
    programmes, search, settings, spaces, sprints, templates, tokens,
};
use utoipa::OpenApi;

/// Build the full application router, including the session layer.
///
/// Sessions use an in-memory store for now (fine for a single-process
/// prototype; swap for a Postgres-backed store before horizontal scaling).
/// Create the Postgres-backed session store (in the public schema, so the
/// non-superuser app role can create its table) and the session-manager layer.
pub async fn session_layer(
    pool: &PgPool,
    secure_cookies: bool,
) -> anyhow::Result<SessionManagerLayer<PostgresStore>> {
    let store = PostgresStore::new(pool.clone())
        .with_schema_name("public")
        .map_err(|e| anyhow::anyhow!("session schema: {e}"))?
        .with_table_name("sessions")
        .map_err(|e| anyhow::anyhow!("session table: {e}"))?;
    store.migrate().await?;
    Ok(SessionManagerLayer::new(store).with_secure(secure_cookies))
}

pub fn build_router(
    state: AppState,
    sessions: SessionManagerLayer<PostgresStore>,
    max_upload_bytes: usize,
    rate_limit: bool,
    web_dist: &str,
) -> Router {
    // The built SPA: real files under /assets/* are served from disk; any other
    // non-API path serves index.html (200) so the app boots and routes client-side.
    // index.html is read once at startup; if the frontend isn't built it is absent
    // and non-API paths 404, leaving the API unaffected. API prefixes always 404
    // when unmatched (never masked by the SPA shell).
    let i18n_dir = std::env::var("I18N_DIR").unwrap_or_else(|_| format!("{web_dist}/i18n"));
    let index_html = std::fs::read_to_string(format!("{web_dist}/index.html"))
        .ok()
        .map(inject_suite_widget)
        .map(inject_suite_locales)
        .map(|h| inject_suite_locales_index(h, &i18n_dir));
    let spa_fallback = move |uri: Uri| {
        let html = index_html.clone();
        async move {
            let p = uri.path();
            let is_api = p.starts_with("/v1")
                || p.starts_with("/api-docs")
                || p.starts_with("/metrics")
                || p == "/health"
                || p == "/enter";
            match html {
                Some(h) if !is_api => Html(h).into_response(),
                _ => StatusCode::NOT_FOUND.into_response(),
            }
        }
    };
    let assets_dir = format!("{web_dist}/assets");

    // Attachment upload accepts a large raw body; every other route keeps a
    // tight 1 MiB default (applied globally below).
    let upload = post(attachments::upload_attachment)
        .layer(DefaultBodyLimit::max(max_upload_bytes));

    // Credential-stuffing / token-guessing surfaces get a stricter per-IP limit
    // than the generous global one. Kept in a sub-router so the tight limiter
    // applies to exactly these routes.
    let sensitive = Router::new()
        .route("/v1/auth/signup", post(auth::signup))
        .route("/v1/auth/login", post(auth::login))
        .route("/v1/invitations/lookup", get(invitations::lookup_invite))
        .route("/v1/invitations/accept", post(invitations::accept_invite));
    let sensitive = if rate_limit {
        let cfg = Arc::new(
            GovernorConfigBuilder::default()
                .per_second(2)
                .burst_size(10)
                .key_extractor(SmartIpKeyExtractor)
                .finish()
                .expect("valid auth rate-limit config"),
        );
        spawn_limiter_cleanup(&cfg);
        sensitive.layer(GovernorLayer::new(cfg))
    } else {
        sensitive
    };

    let router = Router::new()
        .route("/health", get(health))
        .route("/api-docs/openapi.json", get(openapi_json))
        // Shared sign-in (id0). `/enter?token=` validates an id0 token, establishes
        // the session and redirects into the app (the gateway's iframe entry point);
        // `/v1/suite` serves the signed-in user's cross-product context to the shell.
        // Both no-op unless id0 is configured.
        .route("/enter", get(crate::id0::enter))
        .route("/v1/suite", get(crate::id0::suite))
        .route("/v1/auth/logout", post(auth::logout))
        .route("/v1/auth/me", get(auth::me))
        .route("/v1/spaces", get(spaces::list_spaces).post(spaces::create_space))
        .route("/v1/spaces/{space_id}/privacy", put(spaces::set_privacy))
        .route("/v1/space-templates", get(templates::list_templates))
        .route("/v1/space-templates/{key}", post(templates::create_from_template))
        .route(
            "/v1/spaces/{space_id}/pages",
            get(pages::list_pages).post(pages::create_page),
        )
        .route(
            "/v1/pages/{page_id}",
            put(pages::update_page).delete(pages::delete_page),
        )
        .route("/v1/pages/{page_id}/privacy", put(pages::set_privacy))
        .route("/v1/spaces/{space_id}", delete(spaces::delete_space))
        .route("/v1/members", get(members::list_members).post(members::add_member))
        .route("/v1/members/{user_id}", delete(members::remove_member))
        .route(
            "/v1/invitations",
            get(invitations::list_invites).post(invitations::create_invite),
        )
        .route("/v1/invitations/{invitation_id}", delete(invitations::revoke_invite))
        .route(
            "/v1/spaces/{space_id}/cards",
            get(cards::list_cards).post(cards::create_card),
        )
        .route(
            "/v1/cards/{card_id}",
            put(cards::update_card).delete(cards::delete_card),
        )
        .route(
            "/v1/spaces/{space_id}/epics",
            get(epics::list_epics).post(epics::create_epic),
        )
        .route(
            "/v1/epics/{epic_id}",
            put(epics::update_epic).delete(epics::delete_epic),
        )
        .route(
            "/v1/spaces/{space_id}/sprints",
            get(sprints::list_sprints).post(sprints::create_sprint),
        )
        .route(
            "/v1/sprints/{sprint_id}",
            put(sprints::update_sprint).delete(sprints::delete_sprint),
        )
        .route("/v1/sprints/{sprint_id}/complete", post(sprints::complete_sprint))
        .route("/v1/sprints/{sprint_id}/burndown", get(sprints::burndown))
        .route("/v1/mcp", post(commands::mcp_endpoint))
        .route(
            "/v1/programmes",
            get(programmes::list_programmes).post(programmes::create_programme),
        )
        .route("/v1/programmes/roadmap", get(programmes::roadmap))
        .route(
            "/v1/programmes/{programme_id}",
            put(programmes::update_programme).delete(programmes::delete_programme),
        )
        .route(
            "/v1/pages/{page_id}/comments",
            get(comments::list_comments).post(comments::create_comment),
        )
        .route("/v1/comments/{comment_id}", delete(comments::delete_comment))
        .route(
            "/v1/pages/{page_id}/attachments",
            get(attachments::list_attachments).merge(upload),
        )
        .route(
            "/v1/attachments/{attachment_id}",
            get(attachments::download_attachment).delete(attachments::delete_attachment),
        )
        .route(
            "/v1/settings/email",
            get(settings::get_email_settings).put(settings::update_email_settings),
        )
        .route("/v1/settings/email/test", post(settings::send_test_email))
        .route("/v1/export", get(export::export))
        .route("/v1/tokens", get(tokens::list_tokens).post(tokens::create_token))
        .route("/v1/tokens/{token_id}", delete(tokens::revoke_token))
        .route("/v1/search", get(search::search))
        .route("/v1/groups", get(groups::list_groups).post(groups::create_group))
        .route("/v1/groups/{group_id}", delete(groups::delete_group))
        .route(
            "/v1/groups/{group_id}/members",
            get(groups::list_group_members).post(groups::add_group_member),
        )
        .route(
            "/v1/groups/{group_id}/members/{user_id}",
            delete(groups::remove_group_member),
        )
        .route(
            "/v1/grants",
            get(grants::list_grants).post(grants::grant).delete(grants::revoke),
        )
        .merge(sensitive)
        // The built web SPA: hashed assets from disk, everything else → index.html.
        .nest_service("/assets", ServeDir::new(assets_dir))
        // Central-serving catalogs at <base>/i18n (base is / for plan0).
        .nest_service("/i18n", ServeDir::new(&i18n_dir))
        .fallback(spa_fallback)
        // Resolve an `Authorization: Bearer` API token into a request-scoped
        // identity that `require_user` honours (no effect on session requests).
        .layer(axum::middleware::from_fn_with_state(state.clone(), tokens::bearer_auth))
        // id0 (shared sign-in): when configured, validate an id0 bearer token and
        // establish the session. Additive — an absent/invalid token passes through
        // and password-session auth still applies. No-op unless id0 is configured.
        .layer(axum::middleware::from_fn_with_state(state.clone(), crate::id0::bearer_auth))
        .with_state(state)
        .layer(sessions)
        // Global body cap; the upload route overrides it with a larger limit.
        .layer(DefaultBodyLimit::max(1024 * 1024));

    // Generous global per-IP limiter, outermost so it sheds load before the
    // session store or handlers are touched.
    if rate_limit {
        let cfg = Arc::new(
            GovernorConfigBuilder::default()
                .per_millisecond(50) // ~20 req/s sustained per IP
                .burst_size(200)
                .key_extractor(SmartIpKeyExtractor)
                .finish()
                .expect("valid global rate-limit config"),
        );
        spawn_limiter_cleanup(&cfg);
        router.layer(GovernorLayer::new(cfg))
    } else {
        router
    }
}

/// Periodically evict stale per-IP buckets so a limiter's memory stays bounded.
fn spawn_limiter_cleanup(cfg: &Arc<GovernorConfig<SmartIpKeyExtractor, NoOpMiddleware>>) {
    let limiter = cfg.limiter().clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(60));
        loop {
            tick.tick().await;
            limiter.retain_recent();
        }
    });
}

async fn health(State(state): State<AppState>) -> Result<Json<Value>, AppError> {
    sqlx::query("select 1").execute(&state.pool).await?;
    Ok(Json(json!({ "status": "ok" })))
}

/// The OpenAPI spec, for client generation and docs.
async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

/// Inject the suite monitor-widget config into the served index.html, if configured.
///
/// When `TYPE0_WIDGET_URL` + `TYPE0_WIDGET_CHANNEL` are set, emit a
/// `window.__TYPE0_WIDGET__` global that the shared kit's `autoMountSupportWidget`
/// (@forkable-co/ui) reads to load type0's widget with telemetry — the suite's
/// per-app monitoring. Unset ⇒ returned unchanged (no widget). Values are
/// operator-set env, not user input.
fn inject_suite_widget(html: String) -> String {
    let (Ok(url), Ok(channel)) = (
        std::env::var("TYPE0_WIDGET_URL"),
        std::env::var("TYPE0_WIDGET_CHANNEL"),
    ) else {
        return html;
    };
    if url.is_empty() || channel.is_empty() {
        return html;
    }
    let telemetry = std::env::var("TYPE0_WIDGET_TELEMETRY")
        .map(|v| v != "false" && v != "0")
        .unwrap_or(true);
    let cfg = json!({ "baseUrl": url, "channelToken": channel, "telemetry": telemetry });
    let snippet = format!("<script>window.__TYPE0_WIDGET__={cfg};</script>");
    match html.rfind("</head>") {
        Some(i) => {
            let mut s = html;
            s.insert_str(i, &snippet);
            s
        }
        None => format!("{snippet}{html}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authz::PgAuthz;
    use axum::http::StatusCode;
    use axum_test::TestServer;
    use sqlx::PgPool;
    use uuid::Uuid;

    /// A signed-up admin server with one space, for the MCP test. Needs DB.
    async fn signed_up_with_space() -> anyhow::Result<(TestServer, String, Router)> {
        let url = std::env::var("DATABASE_URL").expect("DATABASE_URL for the ignored test");
        let pool = PgPool::connect(&url).await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        let sessions = session_layer(&pool, false).await?;
        let mail_store = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let state = AppState {
            pool: pool.clone(),
            authz: PgAuthz::new(pool.clone()),
            store: std::sync::Arc::new(object_store::memory::InMemory::new()),
            mailer: crate::email::Mailer::Memory(mail_store.clone()),
            email_cfg: crate::email::EmailConfig {
                app_name: "plan0".into(),
                from: "plan0 <noreply@forkable.co>".parse().unwrap(),
                base_url: "http://localhost:8080".into(),
            },
            id0: None,
        };
        let router = build_router(state, sessions, 25 * 1024 * 1024, false, "web/dist");
        let mut server = TestServer::new(router.clone());
        server.save_cookies();
        let email = format!("a-{}@example.test", Uuid::new_v4());
        let org = format!("Org {}", Uuid::new_v4());
        server
            .post("/v1/auth/signup")
            .json(&json!({ "email": email, "display_name": "A", "password": "password123", "org_name": org }))
            .await
            .assert_status_ok();
        let slug = format!("s{}", Uuid::new_v4().simple());
        let created = server.post("/v1/spaces").json(&json!({ "slug": slug, "name": "General" })).await;
        created.assert_status(StatusCode::CREATED);
        let space_id = created.json::<Value>()["id"].as_str().unwrap().to_string();
        Ok((server, space_id, router))
    }

    // The MCP surface drives the same commands as the UI, and write capability
    // comes from the API token's scope — not a client-supplied header. A
    // read-only agent cannot mutate even if it names a write command. Needs DB.
    #[tokio::test]
    #[ignore]
    async fn mcp_commands_drive_cards_with_write_scope() -> anyhow::Result<()> {
        let (server, space_id, router) = signed_up_with_space().await?;

        // Mint two tokens via the session: one read-only (the default), one write.
        let ro = server.post("/v1/tokens").json(&json!({ "name": "ro" })).await;
        ro.assert_status(StatusCode::CREATED);
        assert_eq!(ro.json::<Value>()["scope"], json!("read"), "tokens default to least privilege");
        let read_token = ro.json::<Value>()["token"].as_str().unwrap().to_string();

        let rw = server.post("/v1/tokens").json(&json!({ "name": "rw", "scope": "write" })).await;
        rw.assert_status(StatusCode::CREATED);
        assert_eq!(rw.json::<Value>()["scope"], json!("write"));
        let write_token = rw.json::<Value>()["token"].as_str().unwrap().to_string();

        // Cookieless client: authenticates purely by bearer token (the agent case).
        let api = TestServer::new(router);
        let bearer = |t: &str| format!("Bearer {t}");

        // Read token: tools/list hides writing commands.
        let list = api
            .post("/v1/mcp")
            .add_header("authorization", bearer(&read_token).as_str())
            .json(&json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}))
            .await;
        list.assert_status_ok();
        let names: Vec<String> = list.json::<Value>()["result"]["tools"]
            .as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect();
        assert!(names.contains(&"card.list".to_string()), "read command is listed for a read token");
        assert!(!names.contains(&"card.create".to_string()), "write command hidden for a read token");

        let call = json!({"jsonrpc":"2.0","id":2,"method":"tools/call",
            "params":{"name":"card.create","arguments":{"space_id": space_id, "title":"From MCP"}}});

        // Read token is denied the write command — nothing it can send grants it write.
        let denied = api
            .post("/v1/mcp")
            .add_header("authorization", bearer(&read_token).as_str())
            .json(&call)
            .await;
        assert_eq!(denied.json::<Value>()["result"]["isError"], json!(true), "read token denied the write");

        // The same read token is barred from writing over plain REST, too (403 at the gate).
        api.post(&format!("/v1/spaces/{space_id}/cards"))
            .add_header("authorization", bearer(&read_token).as_str())
            .json(&json!({ "title": "via REST" }))
            .await
            .assert_status(StatusCode::FORBIDDEN);

        // Write token: the write command succeeds.
        let ok = api
            .post("/v1/mcp")
            .add_header("authorization", bearer(&write_token).as_str())
            .json(&call)
            .await;
        ok.assert_status_ok();
        assert_eq!(ok.json::<Value>()["result"]["isError"], json!(false), "write token may create");

        // The card is really there via the normal REST read — the same single write path as the UI.
        let cards = server.get(&format!("/v1/spaces/{space_id}/cards")).await;
        cards.assert_status_ok();
        assert!(
            cards.json::<Value>().as_array().unwrap().iter().any(|c| c["title"] == json!("From MCP")),
            "the MCP-created card is visible through REST"
        );

        // Epics, sprints and programmes are on the registry too (write token).
        let epic_call = json!({"jsonrpc":"2.0","id":4,"method":"tools/call",
            "params":{"name":"epic.create","arguments":{"space_id": space_id, "title":"Epic via MCP"}}});
        let epic_ok = api.post("/v1/mcp").add_header("authorization", bearer(&write_token).as_str()).json(&epic_call).await;
        assert_eq!(epic_ok.json::<Value>()["result"]["isError"], json!(false), "epic.create over MCP");
        assert!(
            server.get(&format!("/v1/spaces/{space_id}/epics")).await.json::<Value>()
                .as_array().unwrap().iter().any(|e| e["title"] == json!("Epic via MCP")),
            "the MCP-created epic is visible through REST"
        );

        let sprint_call = json!({"jsonrpc":"2.0","id":5,"method":"tools/call",
            "params":{"name":"sprint.create","arguments":{"space_id": space_id, "name":"Sprint via MCP"}}});
        let sprint_ok = api.post("/v1/mcp").add_header("authorization", bearer(&write_token).as_str()).json(&sprint_call).await;
        assert_eq!(sprint_ok.json::<Value>()["result"]["isError"], json!(false), "sprint.create over MCP");
        assert!(
            server.get(&format!("/v1/spaces/{space_id}/sprints")).await.json::<Value>()
                .as_array().unwrap().iter().any(|s| s["name"] == json!("Sprint via MCP")),
            "the MCP-created sprint is visible through REST"
        );

        let prog_call = json!({"jsonrpc":"2.0","id":6,"method":"tools/call",
            "params":{"name":"programme.create","arguments":{"name":"Programme via MCP"}}});
        let prog_ok = api.post("/v1/mcp").add_header("authorization", bearer(&write_token).as_str()).json(&prog_call).await;
        assert_eq!(prog_ok.json::<Value>()["result"]["isError"], json!(false), "programme.create over MCP");
        assert!(
            server.get("/v1/programmes").await.json::<Value>()
                .as_array().unwrap().iter().any(|p| p["name"] == json!("Programme via MCP")),
            "the MCP-created programme is visible through REST"
        );
        Ok(())
    }

    // End-to-end over HTTP with a real session cookie + Postgres. Ignored by
    // default; run with a server up and DATABASE_URL set (see pg.rs).
    #[tokio::test]
    #[ignore]
    async fn signup_create_and_list_spaces_enforced() -> anyhow::Result<()> {
        let url = std::env::var("DATABASE_URL").expect("DATABASE_URL for the ignored test");
        let pool = PgPool::connect(&url).await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        let sessions = session_layer(&pool, false).await?;
        let mail_store = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let state = AppState {
            pool: pool.clone(),
            authz: PgAuthz::new(pool.clone()),
            store: std::sync::Arc::new(object_store::memory::InMemory::new()),
            mailer: crate::email::Mailer::Memory(mail_store.clone()),
            email_cfg: crate::email::EmailConfig {
                app_name: "plan0".into(),
                from: "plan0 <noreply@forkable.co>".parse().unwrap(),
                base_url: "http://localhost:8080".into(),
            },
            id0: None,
        };

        let router = build_router(state, sessions, 25 * 1024 * 1024, false, "web/dist");
        let mut server = TestServer::new(router.clone());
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
        let created = server
            .post("/v1/spaces")
            .json(&json!({ "slug": slug, "name": "General" }))
            .await;
        created.assert_status(StatusCode::CREATED);
        let space: Value = created.json();
        let space_id = space["id"].as_str().unwrap().to_string();

        // It is visible to the creator.
        let resp = server.get("/v1/spaces").await;
        resp.assert_status_ok();
        let spaces: Value = resp.json();
        assert!(
            spaces.as_array().unwrap().iter().any(|s| s["slug"] == json!(slug)),
            "created space should be listed"
        );

        // Create a page in the space (requires space edit) and see it listed.
        let pages_path = format!("/v1/spaces/{space_id}/pages");
        let page_resp = server
            .post(&pages_path)
            .json(&json!({ "title": "Welcome", "body": "# hi" }))
            .await;
        page_resp.assert_status(StatusCode::CREATED);
        let page: Value = page_resp.json();
        let page_id = page["id"].as_str().unwrap().to_string();

        let resp = server.get(&pages_path).await;
        resp.assert_status_ok();
        let pages: Value = resp.json();
        assert!(
            pages.as_array().unwrap().iter().any(|p| p["title"] == json!("Welcome")),
            "created page should be listed"
        );

        // Update the page body (requires page edit) and confirm it persisted.
        server
            .put(&format!("/v1/pages/{page_id}"))
            .json(&json!({ "title": "Welcome", "body": "# updated" }))
            .await
            .assert_status(StatusCode::OK);
        let pages: Value = server.get(&pages_path).await.json();
        assert!(
            pages.as_array().unwrap().iter().any(|p| p["body"] == json!("# updated")),
            "page body should be updated"
        );

        // Privacy toggles through the real column; the admin (space manager)
        // still sees a private page. Engine tests cover the hiding of non-managers.
        let priv_resp = server
            .put(&format!("/v1/pages/{page_id}/privacy"))
            .json(&json!({ "is_private": true }))
            .await;
        priv_resp.assert_status(StatusCode::OK);
        assert_eq!(priv_resp.json::<Value>()["is_private"], json!(true));
        let pages: Value = server.get(&pages_path).await.json();
        assert!(
            pages
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["id"] == json!(page_id) && p["is_private"] == json!(true)),
            "admin still sees the private page, flagged private"
        );
        server
            .put(&format!("/v1/pages/{page_id}/privacy"))
            .json(&json!({ "is_private": false }))
            .await
            .assert_status(StatusCode::OK);

        // Grant a viewer on the space, see it listed, then revoke it.
        let guest = Uuid::new_v4();
        server
            .post("/v1/grants")
            .json(&json!({
                "object_type": "space", "object_id": space_id,
                "relation": "viewer", "subject_id": guest
            }))
            .await
            .assert_status(StatusCode::CREATED);
        let resp = server
            .get("/v1/grants")
            .add_query_param("object_type", "space")
            .add_query_param("object_id", space_id.as_str())
            .await;
        resp.assert_status_ok();
        let grants: Value = resp.json();
        assert!(
            grants.as_array().unwrap().iter().any(|g| {
                g["relation"] == json!("viewer") && g["subject_id"] == json!(guest.to_string())
            }),
            "granted viewer should be listed"
        );
        server
            .delete("/v1/grants")
            .add_query_param("object_type", "space")
            .add_query_param("object_id", space_id.as_str())
            .add_query_param("relation", "viewer")
            .add_query_param("subject_id", guest.to_string())
            .await
            .assert_status(StatusCode::NO_CONTENT);

        // Members: the admin is listed; add a second user by email, then remove.
        let listed: Value = server.get("/v1/members").await.json();
        assert!(
            listed
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m["email"] == json!(email) && m["role"] == json!("admin")),
            "admin should be listed as a member"
        );
        let other_email = format!("teammate-{}@example.test", Uuid::new_v4());
        let other_id: Uuid = sqlx::query_scalar(
            "insert into users (email, display_name) values ($1, 'Teammate') returning id",
        )
        .bind(&other_email)
        .fetch_one(&pool)
        .await?;
        server
            .post("/v1/members")
            .json(&json!({ "email": other_email, "role": "member" }))
            .await
            .assert_status(StatusCode::CREATED);
        let listed: Value = server.get("/v1/members").await.json();
        assert!(
            listed
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m["email"] == json!(other_email) && m["role"] == json!("member")),
            "added member should be listed"
        );
        server
            .delete(&format!("/v1/members/{other_id}"))
            .await
            .assert_status(StatusCode::NO_CONTENT);

        // Groups: create, add a member, list, grant the group access, delete.
        let group_resp = server.post("/v1/groups").json(&json!({ "name": "Team A" })).await;
        group_resp.assert_status(StatusCode::CREATED);
        let group: Value = group_resp.json();
        let group_id = group["id"].as_str().unwrap().to_string();
        server
            .post(&format!("/v1/groups/{group_id}/members"))
            .json(&json!({ "user_id": other_id }))
            .await
            .assert_status(StatusCode::CREATED);
        let group_members: Value = server
            .get(&format!("/v1/groups/{group_id}/members"))
            .await
            .json();
        assert!(
            group_members
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m["user_id"] == json!(other_id.to_string())),
            "group member should be listed"
        );
        server
            .post("/v1/grants")
            .json(&json!({
                "object_type": "space", "object_id": space_id,
                "relation": "viewer", "subject_id": group_id, "subject_type": "group"
            }))
            .await
            .assert_status(StatusCode::CREATED);
        server
            .delete(&format!("/v1/groups/{group_id}"))
            .await
            .assert_status(StatusCode::NO_CONTENT);

        // Board cards: create, move, list, delete.
        let cards_path = format!("/v1/spaces/{space_id}/cards");
        let card_resp = server
            .post(&cards_path)
            .json(&json!({ "title": "First task" }))
            .await;
        card_resp.assert_status(StatusCode::CREATED);
        let card: Value = card_resp.json();
        let card_id = card["id"].as_str().unwrap().to_string();
        let moved = server
            .put(&format!("/v1/cards/{card_id}"))
            .json(&json!({
                "title": "First task", "status": "doing", "position": 1.0,
                "due_date": "2026-12-20", "estimate": 5, "priority": 3,
                "labels": [{ "text": "urgent", "color": "rose" }],
                "checklist": [{ "text": "spec", "done": true }]
            }))
            .await;
        moved.assert_status(StatusCode::OK);
        let moved: Value = moved.json();
        assert_eq!(moved["due_date"], json!("2026-12-20"));
        assert_eq!(moved["estimate"], json!(5));
        assert_eq!(moved["priority"], json!(3));
        assert_eq!(moved["labels"][0]["color"], json!("rose"));
        assert_eq!(moved["checklist"][0]["done"], json!(true));
        let cards: Value = server.get(&cards_path).await.json();
        assert!(
            cards.as_array().unwrap().iter().any(|c| c["status"] == json!("doing")),
            "card should have moved to doing"
        );
        server
            .delete(&format!("/v1/cards/{card_id}"))
            .await
            .assert_status(StatusCode::NO_CONTENT);

        // Epics: create one, link a card to it, list it, then delete it (the
        // FK nulls the card's epic_id rather than removing the card).
        let epic_resp = server
            .post(&format!("/v1/spaces/{space_id}/epics"))
            .json(&json!({ "title": "Onboarding", "color": "sky", "status": "active" }))
            .await;
        epic_resp.assert_status(StatusCode::CREATED);
        let epic: Value = epic_resp.json();
        let epic_id = epic["id"].as_str().unwrap().to_string();
        assert_eq!(epic["color"], json!("sky"));
        let ecard = server
            .post(&cards_path)
            .json(&json!({ "title": "Flow design", "epic_id": epic_id }))
            .await;
        ecard.assert_status(StatusCode::CREATED);
        assert_eq!(ecard.json::<Value>()["epic_id"], json!(epic_id));
        let epics: Value = server
            .get(&format!("/v1/spaces/{space_id}/epics"))
            .await
            .json();
        assert!(
            epics.as_array().unwrap().iter().any(|e| e["id"] == json!(epic_id)),
            "created epic should be listed"
        );
        server
            .delete(&format!("/v1/epics/{epic_id}"))
            .await
            .assert_status(StatusCode::NO_CONTENT);

        // Sprints: create one with dates, put a card in it, list it, delete it.
        let sprint_resp = server
            .post(&format!("/v1/spaces/{space_id}/sprints"))
            .json(&json!({
                "name": "Sprint 1", "status": "active",
                "starts_on": "2026-12-10", "ends_on": "2026-12-24"
            }))
            .await;
        sprint_resp.assert_status(StatusCode::CREATED);
        let sprint: Value = sprint_resp.json();
        let sprint_id = sprint["id"].as_str().unwrap().to_string();
        assert_eq!(sprint["starts_on"], json!("2026-12-10"));
        let scard = server
            .post(&cards_path)
            .json(&json!({ "title": "Sprint task", "sprint_id": sprint_id }))
            .await;
        scard.assert_status(StatusCode::CREATED);
        assert_eq!(scard.json::<Value>()["sprint_id"], json!(sprint_id));

        // Burndown: a second, estimated card marked done burns down. (The first
        // card stays open for the complete-sprint test below.)
        let est_card = server
            .post(&cards_path)
            .json(&json!({ "title": "Estimated", "sprint_id": sprint_id, "estimate": 3 }))
            .await;
        let est_id = est_card.json::<Value>()["id"].as_str().unwrap().to_string();
        server
            .put(&format!("/v1/cards/{est_id}"))
            .json(&json!({
                "title": "Estimated", "status": "done", "position": 1.0,
                "sprint_id": sprint_id, "estimate": 3
            }))
            .await
            .assert_status(StatusCode::OK);
        let bd: Value = server
            .get(&format!("/v1/sprints/{sprint_id}/burndown"))
            .await
            .json();
        let last = bd["points"].as_array().unwrap().last().expect("a burndown point");
        assert_eq!(last["committed"], json!(3), "committed = the estimated card");
        assert_eq!(last["remaining"], json!(0), "a done card burns down to zero");

        let sprints: Value = server
            .get(&format!("/v1/spaces/{space_id}/sprints"))
            .await
            .json();
        assert!(
            sprints.as_array().unwrap().iter().any(|s| s["id"] == json!(sprint_id)),
            "created sprint should be listed"
        );

        // Complete the sprint, carrying its open card to a next sprint.
        let next = server
            .post(&format!("/v1/spaces/{space_id}/sprints"))
            .json(&json!({ "name": "Sprint 2" }))
            .await;
        next.assert_status(StatusCode::CREATED);
        let next_id = next.json::<Value>()["id"].as_str().unwrap().to_string();
        let done = server
            .post(&format!("/v1/sprints/{sprint_id}/complete"))
            .json(&json!({ "carry": "next", "next_sprint_id": next_id }))
            .await;
        done.assert_status(StatusCode::OK);
        assert_eq!(done.json::<Value>()["status"], json!("completed"));
        let cards_after: Value = server.get(&cards_path).await.json();
        assert!(
            cards_after
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["sprint_id"] == json!(next_id)),
            "the open sprint card should carry to the next sprint"
        );
        server
            .delete(&format!("/v1/sprints/{next_id}"))
            .await
            .assert_status(StatusCode::NO_CONTENT);
        server
            .delete(&format!("/v1/sprints/{sprint_id}"))
            .await
            .assert_status(StatusCode::NO_CONTENT);

        // Programmes + roadmap: create a programme, link a fresh epic to it with
        // two cards (one done), and confirm the roadmap rolls the progress up.
        let prog_resp = server
            .post("/v1/programmes")
            .json(&json!({ "name": "Maternal Health", "color": "rose", "status": "active" }))
            .await;
        prog_resp.assert_status(StatusCode::CREATED);
        let prog_id = prog_resp.json::<Value>()["id"].as_str().unwrap().to_string();
        let pe = server
            .post(&format!("/v1/spaces/{space_id}/epics"))
            .json(&json!({ "title": "Clinic rollout", "programme_id": prog_id }))
            .await;
        pe.assert_status(StatusCode::CREATED);
        let pe_id = pe.json::<Value>()["id"].as_str().unwrap().to_string();
        assert_eq!(pe.json::<Value>()["programme_id"], json!(prog_id));
        let mut done_card = String::new();
        for i in 0..2 {
            let r = server
                .post(&cards_path)
                .json(&json!({ "title": format!("PT{i}"), "epic_id": pe_id }))
                .await;
            if i == 0 {
                done_card = r.json::<Value>()["id"].as_str().unwrap().to_string();
            }
        }
        server
            .put(&format!("/v1/cards/{done_card}"))
            .json(&json!({ "title": "PT0", "status": "done", "position": 1.0, "epic_id": pe_id }))
            .await
            .assert_status(StatusCode::OK);
        let roadmap: Value = server.get("/v1/programmes/roadmap").await.json();
        let row = roadmap
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["epic_id"] == json!(pe_id))
            .expect("epic should appear in the roadmap");
        assert_eq!(row["programme_id"], json!(prog_id));
        assert_eq!(row["total"], json!(2));
        assert_eq!(row["done"], json!(1));
        server
            .delete(&format!("/v1/programmes/{prog_id}"))
            .await
            .assert_status(StatusCode::NO_CONTENT);

        // Comments on the page.
        let comment_resp = server
            .post(&format!("/v1/pages/{page_id}/comments"))
            .json(&json!({ "body": "Looks good" }))
            .await;
        comment_resp.assert_status(StatusCode::CREATED);
        let comment: Value = comment_resp.json();
        let comment_id = comment["id"].as_str().unwrap().to_string();
        let comments: Value = server
            .get(&format!("/v1/pages/{page_id}/comments"))
            .await
            .json();
        assert!(
            comments.as_array().unwrap().iter().any(|c| c["body"] == json!("Looks good")),
            "comment should be listed"
        );
        server
            .delete(&format!("/v1/comments/{comment_id}"))
            .await
            .assert_status(StatusCode::NO_CONTENT);

        // Attachments: upload raw bytes, list, download (bytes round-trip), delete.
        let up = server
            .post(&format!("/v1/pages/{page_id}/attachments"))
            .add_query_param("filename", "notes.txt")
            .content_type("text/plain")
            .bytes(axum::body::Bytes::from_static(b"hello attachment"))
            .await;
        up.assert_status(StatusCode::CREATED);
        let att: Value = up.json();
        let att_id = att["id"].as_str().unwrap().to_string();
        assert_eq!(att["filename"], json!("notes.txt"));
        assert_eq!(att["byte_size"], json!(16));

        let atts: Value = server
            .get(&format!("/v1/pages/{page_id}/attachments"))
            .await
            .json();
        assert!(
            atts.as_array().unwrap().iter().any(|a| a["id"] == json!(att_id)),
            "uploaded attachment should be listed"
        );

        let dl = server.get(&format!("/v1/attachments/{att_id}")).await;
        dl.assert_status_ok();
        assert_eq!(dl.text(), "hello attachment", "bytes round-trip through the store");

        server
            .delete(&format!("/v1/attachments/{att_id}"))
            .await
            .assert_status(StatusCode::NO_CONTENT);
        let atts: Value = server
            .get(&format!("/v1/pages/{page_id}/attachments"))
            .await
            .json();
        assert!(
            !atts.as_array().unwrap().iter().any(|a| a["id"] == json!(att_id)),
            "deleted attachment should be gone"
        );

        // Search finds the page by title.
        let results: Value = server
            .get("/v1/search")
            .add_query_param("q", "Welcome")
            .await
            .json();
        assert!(
            results.as_array().unwrap().iter().any(|r| r["page_id"] == json!(page_id)),
            "search should find the page"
        );

        // Email settings: set a per-tenant display name + reply-to, then fire a
        // test email and confirm it was sent with the tenant overrides applied.
        server
            .put("/v1/settings/email")
            .json(&json!({ "from_name": "Acme NGO", "reply_to": "team@acme.test" }))
            .await
            .assert_status_ok();
        let es: Value = server.get("/v1/settings/email").await.json();
        assert_eq!(es["from_name"], json!("Acme NGO"));
        assert_eq!(es["reply_to"], json!("team@acme.test"));
        assert!(
            es["effective_from"].as_str().unwrap().contains("noreply@forkable.co"),
            "instance sender address is reported"
        );
        // Invalid reply-to is rejected.
        server
            .put("/v1/settings/email")
            .json(&json!({ "reply_to": "not-an-email" }))
            .await
            .assert_status(StatusCode::BAD_REQUEST);
        // Restore the valid override, then send the test email.
        server
            .put("/v1/settings/email")
            .json(&json!({ "from_name": "Acme NGO", "reply_to": "team@acme.test" }))
            .await
            .assert_status_ok();
        let test: Value = server.post("/v1/settings/email/test").await.json();
        assert_eq!(test["sent_to"], json!(email));
        let sent = mail_store.lock().unwrap().clone();
        assert_eq!(sent.len(), 1, "one test email captured");
        assert_eq!(sent[0].to, email);
        assert!(sent[0].from.contains("Acme NGO"), "tenant display name applied");
        assert!(sent[0].from.contains("noreply@forkable.co"), "instance address kept");
        assert_eq!(sent[0].reply_to.as_deref(), Some("team@acme.test"));

        // Invitations: admin invites a new person by email; the token arrives in
        // the email; a fresh browser (guest) looks it up and accepts, creating an
        // account and joining the org.
        mail_store.lock().unwrap().clear();
        let invitee = format!("invitee-{}@example.test", Uuid::new_v4());
        let inv = server
            .post("/v1/invitations")
            .json(&json!({ "email": invitee, "role": "member" }))
            .await;
        inv.assert_status(StatusCode::CREATED);
        assert_eq!(inv.json::<Value>()["accepted"], json!(false));

        // Pull the token out of the invitation email.
        let body = {
            let sent = mail_store.lock().unwrap();
            assert_eq!(sent.len(), 1, "one invitation email");
            assert_eq!(sent[0].to, invitee);
            sent[0].body.clone()
        };
        let token = body
            .split("/invite/")
            .nth(1)
            .and_then(|s| s.split_whitespace().next())
            .expect("token in email")
            .to_string();

        // A guest browser (separate cookie jar) previews and accepts.
        let mut guest = TestServer::new(router.clone());
        guest.save_cookies();
        let look = guest
            .get("/v1/invitations/lookup")
            .add_query_param("token", token.as_str())
            .await;
        look.assert_status_ok();
        let lookup: Value = look.json();
        assert_eq!(lookup["email"], json!(invitee));
        assert_eq!(lookup["needs_account"], json!(true));

        guest
            .post("/v1/invitations/accept")
            .json(&json!({
                "token": token, "display_name": "Invitee", "password": "password123"
            }))
            .await
            .assert_status_ok();
        // The guest now has a session and, as an org member, sees the space.
        guest.get("/v1/auth/me").await.assert_status_ok();
        let gspaces: Value = guest.get("/v1/spaces").await.json();
        assert!(
            gspaces.as_array().unwrap().iter().any(|s| s["id"] == json!(space_id)),
            "invited member inherits view of the org's space"
        );
        // Admin sees the invitation as accepted; the token no longer works.
        let invites: Value = server.get("/v1/invitations").await.json();
        assert!(
            invites
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["email"] == json!(invitee) && i["accepted"] == json!(true)),
            "invitation should be marked accepted"
        );
        guest
            .get("/v1/invitations/lookup")
            .add_query_param("token", token.as_str())
            .await
            .assert_status(StatusCode::NOT_FOUND);

        // Space templates + restricted spaces: admin creates a "People & HR"
        // space from the template; it seeds pages and is private, so the plain
        // member can't see it until it's opened.
        let tmpls: Value = server.get("/v1/space-templates").await.json();
        assert!(
            tmpls
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["key"] == json!("people") && t["is_private"] == json!(true)),
            "people template is listed and private"
        );
        let hr = server.post("/v1/space-templates/people").json(&json!({})).await;
        hr.assert_status(StatusCode::CREATED);
        let hr: Value = hr.json();
        let hr_id = hr["id"].as_str().unwrap().to_string();
        assert_eq!(hr["is_private"], json!(true));
        assert_eq!(hr["name"], json!("People & HR"));
        let hr_pages: Value = server.get(&format!("/v1/spaces/{hr_id}/pages")).await.json();
        assert_eq!(hr_pages.as_array().unwrap().len(), 3, "template seeded three pages");

        // Admin sees the restricted space; the invited member does not.
        let aspaces: Value = server.get("/v1/spaces").await.json();
        assert!(
            aspaces.as_array().unwrap().iter().any(|s| s["id"] == json!(hr_id)),
            "admin sees the restricted space"
        );
        let gspaces: Value = guest.get("/v1/spaces").await.json();
        assert!(
            !gspaces.as_array().unwrap().iter().any(|s| s["id"] == json!(hr_id)),
            "a plain member cannot see a restricted space"
        );

        // Opening it up lets the member see it (exercises the privacy toggle).
        server
            .put(&format!("/v1/spaces/{hr_id}/privacy"))
            .json(&json!({ "is_private": false }))
            .await
            .assert_status_ok();
        let gspaces: Value = guest.get("/v1/spaces").await.json();
        assert!(
            gspaces.as_array().unwrap().iter().any(|s| s["id"] == json!(hr_id)),
            "member sees the space once it is opened"
        );
        server.delete(&format!("/v1/spaces/{hr_id}")).await.assert_status(StatusCode::NO_CONTENT);

        // Data export: admin downloads the whole tenant as JSON.
        let exp = server.get("/v1/export").await;
        exp.assert_status_ok();
        let doc: Value = exp.json();
        assert_eq!(doc["format"], json!("plan0.export"));
        assert_eq!(doc["org"]["name"], json!(org));
        assert!(
            doc["spaces"].as_array().unwrap().iter().any(|s| {
                s["id"] == json!(space_id)
                    && s["pages"].as_array().unwrap().iter().any(|p| p["title"] == json!("Welcome"))
            }),
            "export includes the space and its page"
        );
        assert!(
            doc["members"].as_array().unwrap().iter().any(|m| m["email"] == json!(email)),
            "export includes members"
        );
        assert!(!doc["grants"].as_array().unwrap().is_empty(), "export includes the sharing graph");

        // API tokens: create one via the session, then authenticate a cookieless
        // client with it as a bearer token; revoking it ends access.
        let tok = server.post("/v1/tokens").json(&json!({ "name": "ci" })).await;
        tok.assert_status(StatusCode::CREATED);
        let token = tok.json::<Value>()["token"].as_str().unwrap().to_string();
        assert!(token.starts_with("plan0_"), "token has the expected prefix");

        let api = TestServer::new(router); // fresh, no session cookie
        api.get("/v1/spaces").await.assert_status(StatusCode::UNAUTHORIZED);
        api.get("/v1/spaces")
            .add_header("authorization", format!("Bearer {token}").as_str())
            .await
            .assert_status_ok();

        let list: Value = server.get("/v1/tokens").await.json();
        let tid = list.as_array().unwrap()[0]["id"].as_str().unwrap().to_string();
        assert_eq!(list.as_array().unwrap()[0]["prefix"], json!(&token[..12]));
        server
            .delete(&format!("/v1/tokens/{tid}"))
            .await
            .assert_status(StatusCode::NO_CONTENT);
        api.get("/v1/spaces")
            .add_header("authorization", format!("Bearer {token}").as_str())
            .await
            .assert_status(StatusCode::UNAUTHORIZED);

        // Delete the page, then the whole space.
        server
            .delete(&format!("/v1/pages/{page_id}"))
            .await
            .assert_status(StatusCode::NO_CONTENT);
        server
            .delete(&format!("/v1/spaces/{space_id}"))
            .await
            .assert_status(StatusCode::NO_CONTENT);
        let spaces: Value = server.get("/v1/spaces").await.json();
        assert!(
            spaces.as_array().unwrap().iter().all(|s| s["id"] != json!(space_id)),
            "deleted space should be gone"
        );
        Ok(())
    }

    // Rate limiting is enabled; the strict auth limiter (burst 10) must start
    // returning 429 within a rapid burst of login attempts from one IP.
    #[tokio::test]
    #[ignore]
    async fn rate_limit_blocks_auth_bursts() -> anyhow::Result<()> {
        let url = std::env::var("DATABASE_URL").expect("DATABASE_URL for the ignored test");
        let pool = PgPool::connect(&url).await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        let sessions = session_layer(&pool, false).await?;
        let state = AppState {
            pool: pool.clone(),
            authz: PgAuthz::new(pool.clone()),
            store: std::sync::Arc::new(object_store::memory::InMemory::new()),
            mailer: crate::email::Mailer::Memory(std::sync::Arc::new(std::sync::Mutex::new(
                Vec::new(),
            ))),
            email_cfg: crate::email::EmailConfig {
                app_name: "plan0".into(),
                from: "plan0 <noreply@forkable.co>".parse().unwrap(),
                base_url: "http://localhost:8080".into(),
            },
            id0: None,
        };
        let server = TestServer::new(build_router(state, sessions, 25 * 1024 * 1024, true, "web/dist"));

        let mut statuses = Vec::new();
        for _ in 0..20 {
            let r = server
                .post("/v1/auth/login")
                .add_header("x-forwarded-for", "203.0.113.7")
                .json(&json!({ "email": "nobody@example.test", "password": "x" }))
                .await;
            statuses.push(r.status_code());
        }
        assert!(
            statuses.contains(&StatusCode::TOO_MANY_REQUESTS),
            "a rapid login burst from one IP should be rate-limited, got {statuses:?}"
        );
        Ok(())
    }

    // The shared login-hardening standard: repeated password failures lock the
    // account (429), an unknown email is indistinguishable from a wrong password
    // (same 401), and clearing the lockout restores a correct login. IP rate
    // limiting is OFF here, so the only 429 can come from the lockout gate.
    // Needs DB.
    #[tokio::test]
    #[ignore]
    async fn login_lockout_and_enumeration_parity() -> anyhow::Result<()> {
        let url = std::env::var("DATABASE_URL").expect("DATABASE_URL for the login-hardening test");
        let pool = PgPool::connect(&url).await?;
        sqlx::migrate!("./migrations").run(&pool).await?;
        let sessions = session_layer(&pool, false).await?;
        let state = AppState {
            pool: pool.clone(),
            authz: PgAuthz::new(pool.clone()),
            store: std::sync::Arc::new(object_store::memory::InMemory::new()),
            mailer: crate::email::Mailer::Memory(std::sync::Arc::new(std::sync::Mutex::new(
                Vec::new(),
            ))),
            email_cfg: crate::email::EmailConfig {
                app_name: "plan0".into(),
                from: "plan0 <noreply@forkable.co>".parse().unwrap(),
                base_url: "http://localhost:8080".into(),
            },
            id0: None,
        };
        // Rate limiting disabled: isolate the lockout behaviour from the IP limiter.
        let mut server = TestServer::new(build_router(state, sessions, 25 * 1024 * 1024, false, "web/dist"));
        server.save_cookies();

        // A fresh, unique account (unique email keeps the cross-tenant
        // login_attempts row isolated from other tests). Signup logs it in.
        let email = format!("lock-{}@example.test", Uuid::new_v4());
        let org = format!("Org {}", Uuid::new_v4());
        server
            .post("/v1/auth/signup")
            .json(&json!({
                "email": email, "display_name": "A",
                "password": "password123", "org_name": org
            }))
            .await
            .assert_status_ok();

        // An email that was never registered: must look exactly like a wrong password.
        let unknown_email = format!("ghost-{}@example.test", Uuid::new_v4());
        let r_unknown = server
            .post("/v1/auth/login")
            .json(&json!({ "email": unknown_email, "password": "whatever" }))
            .await;
        r_unknown.assert_status(StatusCode::UNAUTHORIZED);

        // Fail the known account `max_failures` times with the WRONG password;
        // each attempt is a 401 (the account is not yet locked).
        let max = zero_auth::lockout::Policy::default().max_failures;
        let mut first_wrong_body: Option<String> = None;
        for i in 0..max {
            let r = server
                .post("/v1/auth/login")
                .json(&json!({ "email": email, "password": "wrongpass" }))
                .await;
            r.assert_status(StatusCode::UNAUTHORIZED);
            if i == 0 {
                first_wrong_body = Some(r.text());
            }
        }

        // Enumeration parity: unknown email and wrong password are indistinguishable
        // — same status and same body, no distinct signal of account existence.
        assert_eq!(
            r_unknown.text(),
            first_wrong_body.unwrap(),
            "unknown-email 401 must be byte-identical to a wrong-password 401"
        );

        // The next attempt trips the lockout: 429 (TooManyRequests), not 401.
        let locked = server
            .post("/v1/auth/login")
            .json(&json!({ "email": email, "password": "wrongpass" }))
            .await;
        locked.assert_status(StatusCode::TOO_MANY_REQUESTS);

        // Even the CORRECT password is refused with 429 while the account is locked.
        let locked_ok = server
            .post("/v1/auth/login")
            .json(&json!({ "email": email, "password": "password123" }))
            .await;
        locked_ok.assert_status(StatusCode::TOO_MANY_REQUESTS);

        // Clearing the lockout (as a successful login does) restores access.
        zero_auth::lockout::clear(&pool, &email.to_lowercase()).await?;
        let good = server
            .post("/v1/auth/login")
            .json(&json!({ "email": email, "password": "password123" }))
            .await;
        good.assert_status_ok();

        // Clean up the cross-tenant lockout row so the test leaves no state behind.
        zero_auth::lockout::clear(&pool, &email.to_lowercase()).await?;
        zero_auth::lockout::clear(&pool, &unknown_email.to_lowercase()).await?;
        Ok(())
    }
}


/// Inject the install's enabled-locales allowlist into the served index.html.
///
/// `SUITE_LOCALES` (comma-separated locale codes, operator-set env) emits a
/// `window.__SUITE_LOCALES__` global that the i18n runtime reads to restrict the
/// language picker to exactly the locales this install enables. Unset or empty =>
/// returned unchanged (the app offers every embedded locale). English is always
/// available regardless. Values are operator-set env, not user input.
/// Inject the central-serving locale index into the served index.html.
///
/// Central serving does not bake catalogs into the image: an init-container (the
/// 0-i18n catalog image) writes the enabled locales to the I18N_DIR volume, whose
/// `locales.json` ([{locale,name}]) we serve at <base>/i18n and also inject here as
/// `window.__SUITE_LOCALES_INDEX__` so the runtime can build the picker before any
/// catalog fetch. Absent (an embedded/standalone build) => returned unchanged and
/// the SPA uses its bundled index. The file is operator-provisioned, not user input.
fn inject_suite_locales_index(html: String, i18n_dir: &str) -> String {
    let Ok(raw) = std::fs::read_to_string(format!("{i18n_dir}/locales.json")) else {
        return html;
    };
    let raw = raw.trim();
    if raw.is_empty() || raw == "[]" {
        return html;
    }
    let snippet = format!("<script>window.__SUITE_LOCALES_INDEX__={raw};</script>");
    match html.rfind("</head>") {
        Some(i) => {
            let mut s = html;
            s.insert_str(i, &snippet);
            s
        }
        None => format!("{snippet}{html}"),
    }
}

fn inject_suite_locales(html: String) -> String {
    let Ok(raw) = std::env::var("SUITE_LOCALES") else {
        return html;
    };
    let locales: Vec<String> = raw
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    if locales.is_empty() {
        return html;
    }
    let snippet = format!(
        "<script>window.__SUITE_LOCALES__={};</script>",
        serde_json::json!(locales)
    );
    match html.rfind("</head>") {
        Some(i) => {
            let mut s = html;
            s.insert_str(i, &snippet);
            s
        }
        None => format!("{snippet}{html}"),
    }
}
