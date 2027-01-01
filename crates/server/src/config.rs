/// Runtime configuration, read from the environment (see `.env.example`).
pub struct Config {
    pub database_url: String,
    pub bind_addr: String,
    /// Directory of the built web SPA to serve (index.html + assets/). Default
    /// `web/dist`; the container image sets it to the baked-in copy.
    pub web_dist: String,
    pub db_max_connections: u32,
    /// Mark session cookies Secure (HTTPS-only). Enable in production.
    pub secure_cookies: bool,
    /// Maximum attachment upload size, in bytes (default 25 MiB).
    pub max_upload_bytes: usize,
    /// Per-IP rate limiting. Default on; disable behind a gateway that already
    /// rate-limits (`RATE_LIMIT=false`).
    pub rate_limit: bool,
    /// id0 (shared sign-in) client config, when configured. `None` → plan0 runs
    /// its own password login only; `Some` → it ALSO accepts id0 bearer tokens.
    pub id0: Option<Id0Config>,
    /// Who may frame plan0. When set (`FRAME_ANCESTORS`, e.g.
    /// `'self' https://suite.example.org`), plan0 sends `Content-Security-Policy:
    /// frame-ancestors <value>` so the suite shell can embed it in an iframe. Unset
    /// ⇒ `X-Frame-Options: DENY`, the safe default for a standalone deployment.
    pub frame_ancestors: Option<String>,
}

/// Config for accepting id0 identity tokens. plan0 validates them against the
/// provider's JWKS — either a URL to fetch at startup (`ID0_JWKS_URL`, e.g.
/// `https://id.example.org/realms/forkable/protocol/openid-connect/certs`), or the
/// JWKS pasted inline (`ID0_JWKS_JSON`). The URL is preferred: no paste, and it
/// tracks key material. Present only when one of the two is set.
pub struct Id0Config {
    /// The JWKS as JSON, if configured inline.
    pub jwks_json: Option<String>,
    /// The JWKS URL to fetch at startup, if configured.
    pub jwks_url: Option<String>,
    /// Expected token issuer (`ID0_ISSUER`, default `id0`).
    pub issuer: String,
    /// Expected token audience (`ID0_AUDIENCE`, default `0-suite`).
    pub audience: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            database_url: std::env::var("DATABASE_URL")
                .map_err(|_| anyhow::anyhow!("DATABASE_URL must be set"))?,
            bind_addr: std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into()),
            web_dist: std::env::var("WEB_DIST").unwrap_or_else(|_| "web/dist".into()),
            db_max_connections: std::env::var("DB_MAX_CONNECTIONS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(10),
            secure_cookies: std::env::var("SECURE_COOKIES")
                .map(|v| v == "true" || v == "1")
                .unwrap_or(false),
            max_upload_bytes: std::env::var("MAX_UPLOAD_BYTES")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(25 * 1024 * 1024),
            rate_limit: std::env::var("RATE_LIMIT")
                .map(|v| !(v == "false" || v == "0"))
                .unwrap_or(true),
            id0: {
                let jwks_json = std::env::var("ID0_JWKS_JSON").ok().filter(|s| !s.is_empty());
                let jwks_url = std::env::var("ID0_JWKS_URL").ok().filter(|s| !s.is_empty());
                (jwks_json.is_some() || jwks_url.is_some()).then(|| Id0Config {
                    jwks_json,
                    jwks_url,
                    issuer: std::env::var("ID0_ISSUER").unwrap_or_else(|_| "id0".into()),
                    audience: std::env::var("ID0_AUDIENCE").unwrap_or_else(|_| "0-suite".into()),
                })
            },
            frame_ancestors: std::env::var("FRAME_ANCESTORS").ok().filter(|s| !s.is_empty()),
        })
    }
}
