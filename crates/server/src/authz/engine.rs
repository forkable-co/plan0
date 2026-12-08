//! The ReBAC check algorithm and an in-memory tuple store.

use std::collections::HashSet;

use uuid::Uuid;

use crate::authz::model::rule;
use crate::authz::{ObjType, ObjectRef};

/// Who (or what) a relation points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    /// A concrete user.
    User(Uuid),
    /// Another object (used for the `parent` relation).
    Object(ObjectRef),
    /// A userset: every subject that has `relation` on `object`
    /// (e.g. `group#member`).
    Userset { object: ObjectRef, relation: String },
}

/// A relation tuple: `object#relation@subject`, scoped to a tenant.
#[derive(Debug, Clone)]
pub struct Tuple {
    pub tenant: Uuid,
    pub object: ObjectRef,
    pub relation: String,
    pub subject: Subject,
}

#[allow(dead_code)] // tuple builders used by tests and the forthcoming Pg store
impl Tuple {
    pub fn user(tenant: Uuid, object: ObjectRef, relation: &str, user: Uuid) -> Self {
        Self { tenant, object, relation: relation.into(), subject: Subject::User(user) }
    }
    /// `child#parent@parent_object`.
    pub fn parent(tenant: Uuid, child: ObjectRef, parent: ObjectRef) -> Self {
        Self { tenant, object: child, relation: "parent".into(), subject: Subject::Object(parent) }
    }
    /// `object#relation@group#member`.
    pub fn group(tenant: Uuid, object: ObjectRef, relation: &str, group: ObjectRef) -> Self {
        Self {
            tenant,
            object,
            relation: relation.into(),
            subject: Subject::Userset { object: group, relation: "member".into() },
        }
    }
    /// `group#member@user`.
    pub fn member(tenant: Uuid, group: ObjectRef, user: Uuid) -> Self {
        Self { tenant, object: group, relation: "member".into(), subject: Subject::User(user) }
    }
}

/// The queries the engine needs. A Postgres-backed store (see
/// `migrations/0002_authz.sql`) implements the same three methods in SQL.
pub trait TupleStore {
    /// Is there a tuple `object#relation@user`?
    fn has_direct(&self, tenant: Uuid, object: ObjectRef, relation: &str, user: Uuid) -> bool;
    /// Groups granted `relation` on `object` as `group#member` usersets.
    fn usersets(&self, tenant: Uuid, object: ObjectRef, relation: &str) -> Vec<ObjectRef>;
    /// Object subjects reached from `object` via `relation` (e.g. `parent`).
    fn objects(&self, tenant: Uuid, object: ObjectRef, relation: &str) -> Vec<ObjectRef>;
    /// Is `object` marked private? A private page stops inheriting `view`/`edit`
    /// from its parent space; only direct grants and space *managers* reach it.
    /// Defaults to public for stores that don't track it.
    fn is_private(&self, _tenant: Uuid, _object: ObjectRef) -> bool {
        false
    }
}

/// Simple in-memory store, used in tests and as the reference implementation.
#[derive(Default)]
pub struct MemStore {
    tuples: Vec<Tuple>,
    /// Ids of objects (pages) marked private.
    private: HashSet<Uuid>,
}

impl MemStore {
    #[allow(dead_code)] // convenience ctor; `with` is used by the Pg store/tests
    pub fn new() -> Self {
        Self::default()
    }
    #[allow(dead_code)] // used by unit tests; the Pg store uses `with_private`
    pub fn with(tuples: Vec<Tuple>) -> Self {
        Self { tuples, private: HashSet::new() }
    }
    /// Like [`with`], but also records which object ids are private.
    pub fn with_private(tuples: Vec<Tuple>, private: HashSet<Uuid>) -> Self {
        Self { tuples, private }
    }
    #[allow(dead_code)] // incremental seeding; used once the Pg store lands
    pub fn add(&mut self, t: Tuple) {
        self.tuples.push(t);
    }
}

impl TupleStore for MemStore {
    fn has_direct(&self, tenant: Uuid, object: ObjectRef, relation: &str, user: Uuid) -> bool {
        self.tuples.iter().any(|t| {
            t.tenant == tenant
                && t.object == object
                && t.relation == relation
                && matches!(t.subject, Subject::User(u) if u == user)
        })
    }
    fn usersets(&self, tenant: Uuid, object: ObjectRef, relation: &str) -> Vec<ObjectRef> {
        self.tuples
            .iter()
            .filter_map(|t| {
                if t.tenant == tenant && t.object == object && t.relation == relation {
                    if let Subject::Userset { object: g, relation: r } = &t.subject {
                        if r == "member" {
                            return Some(*g);
                        }
                    }
                }
                None
            })
            .collect()
    }
    fn objects(&self, tenant: Uuid, object: ObjectRef, relation: &str) -> Vec<ObjectRef> {
        self.tuples
            .iter()
            .filter_map(|t| {
                if t.tenant == tenant && t.object == object && t.relation == relation {
                    if let Subject::Object(o) = &t.subject {
                        return Some(*o);
                    }
                }
                None
            })
            .collect()
    }
    fn is_private(&self, _tenant: Uuid, object: ObjectRef) -> bool {
        self.private.contains(&object.id)
    }
}

/// The authorization engine over any [`TupleStore`].
pub struct Engine<S> {
    store: S,
}

impl<S: TupleStore> Engine<S> {
    pub fn new(store: S) -> Self {
        Self { store }
    }

    pub fn check(&self, tenant: Uuid, user: Uuid, perm: &str, object: ObjectRef) -> bool {
        let mut visited = HashSet::new();
        self.check_perm(tenant, user, perm, object, &mut visited)
    }

    fn check_perm(
        &self,
        tenant: Uuid,
        user: Uuid,
        perm: &str,
        object: ObjectRef,
        visited: &mut HashSet<(ObjectRef, String)>,
    ) -> bool {
        // Boolean reachability: revisiting the same (object, perm) can't change
        // the answer, so cut cycles / diamonds here.
        if !visited.insert((object, perm.to_string())) {
            return false;
        }

        let r = rule(object.typ, perm);

        for rel in r.direct {
            if self.has_relation(tenant, user, object, rel) {
                return true;
            }
        }

        // Private override: a private page or space does not inherit
        // `view`/`edit` from its parent's `view`/`edit`. Instead those
        // permissions inherit only from the parent's `manage`, so the parent's
        // managers (space owner / org admin) retain governance access while
        // general members do not. `manage` itself is unaffected, and direct
        // grants on the object still apply (scoped guests). Public objects use
        // the static rule unchanged.
        let private_override: &[(&str, &str)] = &[("parent", "manage")];
        let via = if matches!(object.typ, ObjType::Page | ObjType::Space)
            && matches!(perm, "view" | "edit")
            && self.store.is_private(tenant, object)
        {
            private_override
        } else {
            r.via
        };

        for (tupleset, target_perm) in via {
            for parent in self.store.objects(tenant, object, tupleset) {
                if self.check_perm(tenant, user, target_perm, parent, visited) {
                    return true;
                }
            }
        }
        false
    }

    /// Does `user` hold `relation` on `object`, directly or via a group?
    fn has_relation(&self, tenant: Uuid, user: Uuid, object: ObjectRef, relation: &str) -> bool {
        if self.store.has_direct(tenant, object, relation, user) {
            return true;
        }
        let mut seen = HashSet::new();
        for group in self.store.usersets(tenant, object, relation) {
            if self.user_in_group(tenant, user, group, &mut seen) {
                return true;
            }
        }
        false
    }

    /// Transitive group membership, with a cycle guard for nested groups.
    fn user_in_group(
        &self,
        tenant: Uuid,
        user: Uuid,
        group: ObjectRef,
        seen: &mut HashSet<Uuid>,
    ) -> bool {
        if !seen.insert(group.id) {
            return false;
        }
        if self.store.has_direct(tenant, group, "member", user) {
            return true;
        }
        for sub in self.store.usersets(tenant, group, "member") {
            if self.user_in_group(tenant, user, sub, seen) {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authz::ObjType::*;

    fn id(n: u8) -> Uuid {
        Uuid::from_bytes([n; 16])
    }

    // Fixture: org O ⊃ space S ⊃ page P, in tenant T.
    //   alice  = org admin
    //   bob    = org member
    //   carol  = space S viewer (direct)
    //   dave   = page P editor (direct)
    //   erin   = member of group G; group G is viewer on space S
    //   frank  = unrelated
    fn fixture() -> (Uuid, Engine<MemStore>, [Uuid; 6], ObjectRef, ObjectRef, ObjectRef) {
        let t = id(100);
        let org = ObjectRef::new(Org, id(1));
        let space = ObjectRef::new(Space, id(2));
        let page = ObjectRef::new(Page, id(3));
        let group = ObjectRef::new(Group, id(4));
        let (alice, bob, carol, dave, erin, frank) =
            (id(10), id(11), id(12), id(13), id(14), id(15));

        let store = MemStore::with(vec![
            Tuple::parent(t, space, org),
            Tuple::parent(t, page, space),
            Tuple::user(t, org, "admin", alice),
            Tuple::user(t, org, "member", bob),
            Tuple::user(t, space, "viewer", carol),
            Tuple::user(t, page, "editor", dave),
            Tuple::group(t, space, "viewer", group),
            Tuple::member(t, group, erin),
        ]);
        (t, Engine::new(store), [alice, bob, carol, dave, erin, frank], org, space, page)
    }

    #[test]
    fn org_admin_can_view_and_edit_space_by_inheritance() {
        let (t, e, u, _o, space, _p) = fixture();
        let alice = u[0];
        assert!(e.check(t, alice, "view", space));
        assert!(e.check(t, alice, "edit", space)); // admin → org.manage → space.edit
        assert!(e.check(t, alice, "manage", space));
    }

    #[test]
    fn org_member_can_view_but_not_edit_space() {
        let (t, e, u, _o, space, _p) = fixture();
        let bob = u[1];
        assert!(e.check(t, bob, "view", space));
        assert!(!e.check(t, bob, "edit", space));
    }

    #[test]
    fn direct_space_viewer_cannot_edit() {
        let (t, e, u, _o, space, _p) = fixture();
        let carol = u[2];
        assert!(e.check(t, carol, "view", space));
        assert!(!e.check(t, carol, "edit", space));
    }

    #[test]
    fn space_grant_inherits_down_to_pages() {
        let (t, e, u, _o, _s, page) = fixture();
        let carol = u[2];
        assert!(e.check(t, carol, "view", page)); // via space.view
    }

    #[test]
    fn page_grant_does_not_bubble_up_to_space() {
        // Guest scoping: a page editor must NOT gain rights on the parent space.
        let (t, e, u, _o, space, page) = fixture();
        let dave = u[3];
        assert!(e.check(t, dave, "edit", page));
        assert!(!e.check(t, dave, "view", space));
        assert!(!e.check(t, dave, "edit", space));
    }

    #[test]
    fn group_membership_grants_access() {
        let (t, e, u, _o, space, page) = fixture();
        let erin = u[4];
        assert!(e.check(t, erin, "view", space)); // group G viewer, erin ∈ G
        assert!(e.check(t, erin, "view", page)); // and inherited down
        assert!(!e.check(t, erin, "edit", space));
    }

    #[test]
    fn unrelated_user_is_denied() {
        let (t, e, u, _o, space, page) = fixture();
        let frank = u[5];
        assert!(!e.check(t, frank, "view", space));
        assert!(!e.check(t, frank, "view", page));
    }

    #[test]
    fn grants_do_not_cross_tenants() {
        let (t, e, u, _o, space, _p) = fixture();
        let alice = u[0];
        let other_tenant = id(200);
        assert!(e.check(t, alice, "view", space));
        assert!(!e.check(other_tenant, alice, "view", space));
    }

    #[test]
    fn private_page_hides_from_space_members_but_not_managers() {
        // org O ⊃ space S ⊃ private page P.
        //   alice = org admin   (→ space.manage)
        //   olga  = space owner  (→ space.manage)
        //   carol = space viewer (inherited view only)
        //   bob   = org member   (inherited view only)
        //   dave  = direct page editor on P
        let t = id(100);
        let org = ObjectRef::new(Org, id(1));
        let space = ObjectRef::new(Space, id(2));
        let page = ObjectRef::new(Page, id(3));
        let (alice, olga, carol, bob, dave) = (id(10), id(11), id(12), id(13), id(14));

        let tuples = vec![
            Tuple::parent(t, space, org),
            Tuple::parent(t, page, space),
            Tuple::user(t, org, "admin", alice),
            Tuple::user(t, org, "member", bob),
            Tuple::user(t, space, "owner", olga),
            Tuple::user(t, space, "viewer", carol),
            Tuple::user(t, page, "editor", dave),
        ];
        let private: HashSet<Uuid> = [page.id].into_iter().collect();
        let e = Engine::new(MemStore::with_private(tuples, private));

        // Managers (org admin, space owner) still reach the private page.
        assert!(e.check(t, alice, "view", page), "org admin keeps governance view");
        assert!(e.check(t, alice, "edit", page), "org admin keeps governance edit");
        assert!(e.check(t, olga, "view", page), "space owner keeps view");
        assert!(e.check(t, olga, "edit", page), "space owner keeps edit");

        // General space members lose inherited access to a private page.
        assert!(e.check(t, carol, "view", space), "carol can still view the space");
        assert!(!e.check(t, carol, "view", page), "but not the private page");
        assert!(!e.check(t, bob, "view", page), "org member can't view private page");

        // Direct grants on the page still work.
        assert!(e.check(t, dave, "view", page), "direct editor views");
        assert!(e.check(t, dave, "edit", page), "direct editor edits");
    }

    #[test]
    fn private_space_hides_from_org_members_but_not_admins() {
        // org O ⊃ private space S ⊃ page P.
        //   alice = org admin   (→ org.manage)
        //   bob   = org member   (inherited view only)
        //   carol = direct space viewer (scoped guest)
        let t = id(100);
        let org = ObjectRef::new(Org, id(1));
        let space = ObjectRef::new(Space, id(2));
        let page = ObjectRef::new(Page, id(3));
        let (alice, bob, carol) = (id(10), id(11), id(12));

        let tuples = vec![
            Tuple::parent(t, space, org),
            Tuple::parent(t, page, space),
            Tuple::user(t, org, "admin", alice),
            Tuple::user(t, org, "member", bob),
            Tuple::user(t, space, "viewer", carol),
        ];
        let private: HashSet<Uuid> = [space.id].into_iter().collect();
        let e = Engine::new(MemStore::with_private(tuples, private));

        // Org admin still reaches the private space and its pages.
        assert!(e.check(t, alice, "view", space), "admin keeps view of private space");
        assert!(e.check(t, alice, "view", page), "and of pages inside it");

        // A plain org member no longer inherits view of a private space.
        assert!(e.check(t, bob, "view", org), "bob can still view the org");
        assert!(!e.check(t, bob, "view", space), "but not the private space");
        assert!(!e.check(t, bob, "view", page), "nor pages within it");

        // A direct space grant still works (scoped guest).
        assert!(e.check(t, carol, "view", space), "direct viewer reaches private space");
        assert!(e.check(t, carol, "view", page), "and inherits to its pages");
    }

    #[test]
    fn public_page_still_inherits_view() {
        // Same shape, but the page is NOT private: carol/bob regain inherited view.
        let t = id(100);
        let org = ObjectRef::new(Org, id(1));
        let space = ObjectRef::new(Space, id(2));
        let page = ObjectRef::new(Page, id(3));
        let (carol, bob) = (id(12), id(13));
        let e = Engine::new(MemStore::with(vec![
            Tuple::parent(t, space, org),
            Tuple::parent(t, page, space),
            Tuple::user(t, org, "member", bob),
            Tuple::user(t, space, "viewer", carol),
        ]));
        assert!(e.check(t, carol, "view", page));
        assert!(e.check(t, bob, "view", page));
    }

    #[test]
    fn nested_groups_resolve() {
        // inner ⊂ outer; outer is viewer on space; user is member of inner.
        let t = id(100);
        let org = ObjectRef::new(Org, id(1));
        let space = ObjectRef::new(Space, id(2));
        let inner = ObjectRef::new(Group, id(5));
        let outer = ObjectRef::new(Group, id(6));
        let user = id(20);
        let store = MemStore::with(vec![
            Tuple::parent(t, space, org),
            Tuple::group(t, space, "viewer", outer),
            // outer has inner as a member-userset (inner#member are outer members)
            Tuple {
                tenant: t,
                object: outer,
                relation: "member".into(),
                subject: Subject::Userset { object: inner, relation: "member".into() },
            },
            Tuple::member(t, inner, user),
        ]);
        let e = Engine::new(store);
        assert!(e.check(t, user, "view", space));
    }
}
