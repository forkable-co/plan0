//! Database helpers.
//!
//! Tenant scoping (setting `app.tenant_id` for Row-Level Security) lives in the shared `zero-tenant`
//! crate from `0-libs`, so every 0-suite app opens tenant work the same way. Re-exported here so call
//! sites keep using `crate::db::begin_tenant`.
pub use zero_tenant::begin_tenant;
