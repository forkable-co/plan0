//! Authorization — the product's core differentiator.
//!
//! A small Zanzibar-style ReBAC engine: permissions are unions of direct
//! relations plus inheritance through a tupleset relation (`parent`) to a parent
//! object's permission. Relations can be granted to a user directly or to a
//! group (`group#member`), covering teams and scoped guest access.
//!
//! - [`engine`] is the pure, unit-tested check algorithm over a [`TupleStore`].
//! - [`MemStore`] is the in-memory reference store (tests, small sets).
//! - [`pg`] is the Postgres adapter ([`PgAuthz`]): it loads a tenant's tuples
//!   (under row-level security) and evaluates them with the same engine. A
//!   future SpiceDB-backed adapter would expose the same `check` shape.

mod engine;
mod model;
pub mod pg;

#[allow(unused_imports)] // module's public surface; some used only by tests
pub use engine::{Engine, MemStore, Subject, Tuple, TupleStore};
pub use pg::PgAuthz;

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
    #[allow(dead_code)] // used when writing tuples (forthcoming)
    pub fn as_str(self) -> &'static str {
        match self {
            ObjType::Org => "org",
            ObjType::Space => "space",
            ObjType::Page => "page",
            ObjType::Group => "group",
        }
    }

    /// Parse a stored object-type tag; unknown tags return `None`.
    pub fn from_tag(s: &str) -> Option<ObjType> {
        Some(match s {
            "org" => ObjType::Org,
            "space" => ObjType::Space,
            "page" => ObjType::Page,
            "group" => ObjType::Group,
            _ => return None,
        })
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
