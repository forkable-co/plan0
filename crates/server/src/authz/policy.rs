//! plan0's authorization schema, as a [`zero_authz::Policy`].
//!
//! This is the product policy the shared engine never sees: which relations
//! grant which permission on each object type, and how permissions inherit. The
//! engine (`zero_authz::Engine`) walks relationships; `Plan0Policy` decides what
//! a relationship *means*.
//!
//! The behavioural spec for this policy lives in `zero-authz`'s
//! `tests/plan0_policy.rs` — plan0's original engine tests, ported verbatim.

use zero_authz::{AttrLookup, Policy, Rule};

/// plan0's Org ⊃ Space ⊃ Page model.
pub struct Plan0Policy;

impl Policy for Plan0Policy {
    fn rule(&self, typ: &str, perm: &str, attrs: &dyn AttrLookup) -> Rule {
        // A private space/page no longer inherits view/edit from its parent's
        // view/edit — only from its parent's `manage`, so the parent's managers
        // (space owner / org admin) keep governance access while general members
        // do not. `manage` itself and direct grants on the object are unaffected.
        let private = attrs.flag("private");
        match (typ, perm) {
            // Org (tenant root).
            ("org", "manage") => Rule::new(&["admin"], &[]),
            ("org", "view") => Rule::new(&["admin", "member"], &[]),

            // Space — inherits from its parent org.
            ("space", "view") if private => {
                Rule::new(&["owner", "editor", "viewer"], &[("parent", "manage")])
            }
            ("space", "edit") if private => Rule::new(&["owner", "editor"], &[("parent", "manage")]),
            ("space", "view") => Rule::new(&["owner", "editor", "viewer"], &[("parent", "view")]),
            ("space", "edit") => Rule::new(&["owner", "editor"], &[("parent", "manage")]),
            ("space", "manage") => Rule::new(&["owner"], &[("parent", "manage")]),

            // Page — inherits from its parent space.
            ("page", "view") if private => Rule::new(&["editor", "viewer"], &[("parent", "manage")]),
            ("page", "edit") if private => Rule::new(&["editor"], &[("parent", "manage")]),
            ("page", "view") => Rule::new(&["editor", "viewer"], &[("parent", "view")]),
            ("page", "edit") => Rule::new(&["editor"], &[("parent", "edit")]),
            // Only those who can manage the parent space can manage a page (used
            // to authorise granting/revoking access on the page).
            ("page", "manage") => Rule::new(&[], &[("parent", "manage")]),

            // Unknown (type, permission): deny (fail-closed).
            _ => Rule::deny(),
        }
    }
}
