//! The static authorization model: how each permission is computed.
//!
//! A [`Rule`] grants a permission if the subject holds any of the `direct`
//! relations on the object, OR if, following a `via` tupleset relation (always
//! `parent` here) to a parent object, the subject holds the named permission
//! there. This is the Zanzibar "userset rewrite", kept deliberately small.

use crate::authz::ObjType;

pub struct Rule {
    /// Relations on *this* object that grant the permission directly.
    pub direct: &'static [&'static str],
    /// Inheritance: (tupleset relation to follow, permission to check on target).
    pub via: &'static [(&'static str, &'static str)],
}

/// Resolve the rule for `(object type, permission)`. Unknown permissions get an
/// empty rule, so they are denied (fail-closed).
pub fn rule(typ: ObjType, perm: &str) -> Rule {
    use ObjType::*;
    match (typ, perm) {
        // Org (tenant root).
        (Org, "manage") => Rule { direct: &["admin"], via: &[] },
        (Org, "view") => Rule { direct: &["admin", "member"], via: &[] },

        // Space — inherits from its parent org.
        (Space, "view") => Rule {
            direct: &["owner", "editor", "viewer"],
            via: &[("parent", "view")],
        },
        (Space, "edit") => Rule {
            direct: &["owner", "editor"],
            via: &[("parent", "manage")],
        },
        (Space, "manage") => Rule {
            direct: &["owner"],
            via: &[("parent", "manage")],
        },

        // Page — inherits from its parent space.
        (Page, "view") => Rule {
            direct: &["editor", "viewer"],
            via: &[("parent", "view")],
        },
        (Page, "edit") => Rule {
            direct: &["editor"],
            via: &[("parent", "edit")],
        },
        // Only those who can manage the parent space can manage a page (used to
        // authorise granting/revoking access on the page).
        (Page, "manage") => Rule {
            direct: &[],
            via: &[("parent", "manage")],
        },

        _ => Rule { direct: &[], via: &[] },
    }
}
