/// Runtime configuration, read from the environment (see `.env.example`).
pub struct Config {
    pub database_url: String,
    pub bind_addr: String,
    pub db_max_connections: u32,
    /// Mark session cookies Secure (HTTPS-only). Enable in production.
    pub secure_cookies: bool,
    /// Maximum attachment upload size, in bytes (default 25 MiB).
    pub max_upload_bytes: usize,
    /// Per-IP rate limiting. Default on; disable behind a gateway that already
    /// rate-limits (`RATE_LIMIT=false`).
    pub rate_limit: bool,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            database_url: std::env::var("DATABASE_URL")
                .map_err(|_| anyhow::anyhow!("DATABASE_URL must be set"))?,
            bind_addr: std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into()),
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
        })
    }
}
