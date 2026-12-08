use uuid::Uuid;

/// A resource an action is checked against. Fully qualified by tenant and scope
/// so the authorizer can resolve inherited grants (org → space → page).
#[derive(Debug, Clone)]
pub enum Resource {
    Tenant(Uuid),
    Space { tenant: Uuid, space: Uuid },
}

/// The authorization seam — the product's core differentiator.
///
/// v1 target: an embedded, Zanzibar-style ReBAC engine backed by Postgres
/// relationship tuples (see `docs/tech-architecture.md`, Decision 1). The
/// managed tier may later swap in SpiceDB behind this same trait. Everything
/// else in the app depends only on this interface, never on the implementation.
pub trait Authorizer: Send + Sync {
    fn check(&self, subject: Uuid, action: &str, resource: &Resource) -> bool;
}

/// Fail-closed placeholder until the ReBAC engine lands: denies everything.
pub struct DenyAll;

impl Authorizer for DenyAll {
    fn check(&self, _subject: Uuid, _action: &str, _resource: &Resource) -> bool {
        false
    }
}
