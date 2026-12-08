//! Authorization — the product's core differentiator.
//!
//! A small Zanzibar-style ReBAC engine: permissions are defined as unions of
//! direct relations plus inheritance through a tupleset relation (`parent`) to a
//! parent object's permission. Relations can be granted to a user directly or to
//! a group (`group#member`), which covers teams and scoped guest access.
//!
//! The algorithm (`engine`) is pure and unit-tested over a `TupleStore`; the
//! in-memory store is used in tests, and a Postgres-backed store (migration
//! `0002_authz.sql`) is the next step. Everything app-facing depends only on the
//! [`Authorizer`] trait, so the managed tier could later swap in SpiceDB.

mod engine;
mod model;

// Public surface of the authz module (some consumed only by tests / the
// forthcoming Postgres store).
#[allow(unused_imports)]
pub use engine::{Engine, MemStore, Subject, Tuple, TupleStore};

use uuid::Uuid;

/// The kinds of object the model knows about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ObjType {
    Org,
    Space,
    Page,
    Group,
}

impl ObjType {
    // Used by the forthcoming Postgres-backed tuple store.
    #[allow(dead_code)]
    pub fn as_str(self) -> &'static str {
        match self {
            ObjType::Org => "org",
            ObjType::Space => "space",
            ObjType::Page => "page",
            ObjType::Group => "group",
        }
    }
}

/// A reference to a specific object instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObjectRef {
    pub typ: ObjType,
    pub id: Uuid,
}

impl ObjectRef {
    pub fn new(typ: ObjType, id: Uuid) -> Self {
        Self { typ, id }
    }
}

/// App-facing authorization seam. `check` answers: within `tenant`, may
/// `subject` perform `permission` on `object`? Fail-closed by contract.
pub trait Authorizer: Send + Sync {
    fn check(&self, tenant: Uuid, subject: Uuid, permission: &str, object: ObjectRef) -> bool;
}

/// Fail-closed placeholder (denies everything). Kept as a fallback.
#[allow(dead_code)]
pub struct DenyAll;

impl Authorizer for DenyAll {
    fn check(&self, _tenant: Uuid, _subject: Uuid, _permission: &str, _object: ObjectRef) -> bool {
        false
    }
}
