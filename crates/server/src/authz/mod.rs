//! Authorization — the product's core differentiator.
//!
//! A small Zanzibar-style ReBAC model: permissions are unions of direct
//! relations plus inheritance through a tupleset relation (`parent`) to a parent
//! object's permission. Relations can be granted to a user directly or to a
//! group (`group#member`), covering teams and scoped guest access.
//!
//! The relationship *walk* is shared across the 0 suite in the `zero-authz`
//! crate; this module holds what is plan0's own:
//!
//! - [`ObjType`] / [`ObjectRef`] — plan0's object model (Org/Space/Page/Group),
//!   used throughout the handlers.
//! - [`policy`] — [`Plan0Policy`], plan0's schema: which relations grant which
//!   permission on which type, and how permissions inherit (including the
//!   privacy override). This is the ~60 lines the substrate never sees.
//! - [`pg`] — the Postgres adapter ([`PgAuthz`]): loads a tenant's tuples (under
//!   row-level security) into a `zero_authz::MemStore` and evaluates them with
//!   `zero_authz::Engine` + [`Plan0Policy`]. A future SpiceDB-backed adapter
//!   would expose the same `check` shape.

pub mod pg;
mod policy;

pub use pg::PgAuthz;
pub use policy::Plan0Policy;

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
