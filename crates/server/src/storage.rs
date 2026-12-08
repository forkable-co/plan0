//! Pluggable attachment storage. The backend is chosen per instance by the
//! admin via `STORAGE_BACKEND` — `s3` (default-recommended for production),
//! `local` (zero-config default, a directory on disk), or `memory` (tests).
//!
//! All backends are the one [`object_store::ObjectStore`] trait, so adding GCS
//! or Azure later is a few lines here and nothing elsewhere.
//!
//! Env:
//!   STORAGE_BACKEND     s3 | local | memory          (default: local)
//!   STORAGE_LOCAL_PATH  directory for the local backend (default: ./data/attachments)
//!   S3_BUCKET           bucket name                   (required for s3)
//!   S3_REGION           region                        (e.g. ap-southeast-2)
//!   S3_ENDPOINT         custom endpoint               (MinIO / R2 / etc., optional)
//!   S3_ALLOW_HTTP       true to allow plaintext http  (local MinIO, optional)
//!   AWS_ACCESS_KEY_ID / AWS_SECRET_ACCESS_KEY / AWS_SESSION_TOKEN   (via object_store's from_env)

use std::sync::Arc;

use anyhow::Context;
use object_store::ObjectStore;
use object_store::aws::AmazonS3Builder;
use object_store::local::LocalFileSystem;
use object_store::memory::InMemory;

/// A handle to the configured attachment store, cheap to clone.
pub type Store = Arc<dyn ObjectStore>;

/// Build the attachment store from the environment. Called once at startup.
pub fn from_env() -> anyhow::Result<Store> {
    let backend = std::env::var("STORAGE_BACKEND").unwrap_or_else(|_| "local".into());
    let store: Store = match backend.as_str() {
        "s3" => {
            let bucket = std::env::var("S3_BUCKET")
                .context("S3_BUCKET must be set when STORAGE_BACKEND=s3")?;
            let mut builder = AmazonS3Builder::from_env().with_bucket_name(bucket);
            if let Ok(region) = std::env::var("S3_REGION") {
                builder = builder.with_region(region);
            }
            if let Ok(endpoint) = std::env::var("S3_ENDPOINT") {
                builder = builder.with_endpoint(endpoint);
            }
            if env_flag("S3_ALLOW_HTTP") {
                builder = builder.with_allow_http(true);
            }
            Arc::new(builder.build().context("invalid S3 configuration")?)
        }
        "local" => {
            let path =
                std::env::var("STORAGE_LOCAL_PATH").unwrap_or_else(|_| "./data/attachments".into());
            std::fs::create_dir_all(&path)
                .with_context(|| format!("creating local storage dir {path}"))?;
            Arc::new(LocalFileSystem::new_with_prefix(&path)?)
        }
        "memory" => Arc::new(InMemory::new()),
        other => anyhow::bail!("unknown STORAGE_BACKEND {other:?} (expected s3, local, or memory)"),
    };
    tracing::info!(backend, "attachment storage configured");
    Ok(store)
}

fn env_flag(key: &str) -> bool {
    std::env::var(key).map(|v| v == "true" || v == "1").unwrap_or(false)
}
