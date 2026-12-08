//! Postgres-backed authorization: loads a tenant's relationship tuples (under
//! row-level security) and evaluates them with the pure [`Engine`].
//!
//! This prototype loads a tenant's tuples per check; a production version would
//! push the walk into SQL (recursive CTE) and/or cache. Correctness lives in the
//! engine and its tests; this adapter only maps rows → tuples.

use std::collections::HashSet;

use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::authz::{Engine, MemStore, ObjType, ObjectRef, Subject, Tuple};

#[derive(Clone)]
pub struct PgAuthz {
    pool: PgPool,
}

impl PgAuthz {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Within `tenant`, may `subject` perform `permission` on `object`?
    pub async fn check(
        &self,
        tenant: Uuid,
        subject: Uuid,
        permission: &str,
        object: ObjectRef,
    ) -> anyhow::Result<bool> {
        let store = self.load_tenant(tenant).await?;
        Ok(Engine::new(store).check(tenant, subject, permission, object))
    }

    /// Load every relationship tuple for a tenant into a [`MemStore`]. The query
    /// runs with `app.tenant_id` set, so RLS also scopes the rows (defence in
    /// depth alongside the explicit `tenant` argument).
    async fn load_tenant(&self, tenant: Uuid) -> anyhow::Result<MemStore> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("select set_config('app.tenant_id', $1, true)")
            .bind(tenant.to_string())
            .execute(&mut *tx)
            .await?;

        let rows = sqlx::query(
            "select object_type, object_id, relation, subject_type, subject_id, subject_relation \
             from relationships",
        )
        .fetch_all(&mut *tx)
        .await?;

        // Pages and spaces marked private: their view/edit no longer inherit
        // from the parent's view/edit (only from its manage). Ids are globally
        // unique, so one set keyed by id serves both types.
        let private_rows = sqlx::query(
            "select id from pages where is_private = true \
             union all select id from spaces where is_private = true",
        )
        .fetch_all(&mut *tx)
        .await?;
        let private: HashSet<Uuid> = private_rows.iter().map(|r| r.get("id")).collect();

        tx.commit().await?;

        let mut tuples = Vec::with_capacity(rows.len());
        for row in rows {
            let object_type: String = row.get("object_type");
            let Some(otyp) = ObjType::from_tag(&object_type) else {
                continue; // unknown type: ignore rather than trust
            };
            let object = ObjectRef::new(otyp, row.get("object_id"));
            let relation: String = row.get("relation");
            let subject_type: String = row.get("subject_type");
            let subject_id: Uuid = row.get("subject_id");
            let subject_relation: String = row.get("subject_relation");

            let subject = if subject_type == "user" {
                Subject::User(subject_id)
            } else if let Some(styp) = ObjType::from_tag(&subject_type) {
                let sobj = ObjectRef::new(styp, subject_id);
                if subject_relation.is_empty() {
                    Subject::Object(sobj)
                } else {
                    Subject::Userset { object: sobj, relation: subject_relation }
                }
            } else {
                continue;
            };

            tuples.push(Tuple { tenant, object, relation, subject });
        }
        Ok(MemStore::with_private(tuples, private))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authz::ObjType::*;

    // Integration test — needs a running Postgres via DATABASE_URL. Ignored by
    // default so `cargo test` stays DB-free; run with:
    //   docker compose up -d --wait
    //   DATABASE_URL=postgres://plan0_app:plan0_app@localhost/plan0 \
    //     cargo test -p plan0-server -- --ignored
    #[tokio::test]
    #[ignore]
    async fn check_through_postgres_with_rls() -> anyhow::Result<()> {
        let url = std::env::var("DATABASE_URL").expect("DATABASE_URL for the ignored test");
        let pool = PgPool::connect(&url).await?;
        sqlx::migrate!("./migrations").run(&pool).await?;

        let tenant = Uuid::new_v4();
        let org = ObjectRef::new(Org, Uuid::new_v4());
        let space = ObjectRef::new(Space, Uuid::new_v4());
        let alice = Uuid::new_v4();
        let frank = Uuid::new_v4();

        // Seed within a tenant-scoped transaction (RLS WITH CHECK needs the GUC).
        let mut tx = pool.begin().await?;
        sqlx::query("insert into tenants (id, slug, name) values ($1, $2, 'T')")
            .bind(tenant)
            .bind(tenant.to_string())
            .execute(&mut *tx)
            .await?;
        sqlx::query("select set_config('app.tenant_id', $1, true)")
            .bind(tenant.to_string())
            .execute(&mut *tx)
            .await?;
        // space#parent@org, org#admin@alice
        insert_tuple(&mut tx, tenant, space, "parent", "org", org.id, "").await?;
        insert_tuple(&mut tx, tenant, org, "admin", "user", alice, "").await?;
        tx.commit().await?;

        let authz = PgAuthz::new(pool.clone());
        assert!(authz.check(tenant, alice, "view", space).await?, "admin inherits space.view");
        assert!(authz.check(tenant, alice, "edit", space).await?, "admin inherits space.edit");
        assert!(!authz.check(tenant, frank, "view", space).await?, "stranger denied");
        assert!(
            !authz.check(Uuid::new_v4(), alice, "view", space).await?,
            "other tenant sees no tuples"
        );

        // Cleanup (explicit, under RLS).
        let mut tx = pool.begin().await?;
        sqlx::query("select set_config('app.tenant_id', $1, true)")
            .bind(tenant.to_string())
            .execute(&mut *tx)
            .await?;
        sqlx::query("delete from relationships").execute(&mut *tx).await?;
        sqlx::query("delete from tenants where id = $1").bind(tenant).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn insert_tuple(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        tenant: Uuid,
        object: ObjectRef,
        relation: &str,
        subject_type: &str,
        subject_id: Uuid,
        subject_relation: &str,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "insert into relationships \
             (tenant_id, object_type, object_id, relation, subject_type, subject_id, subject_relation) \
             values ($1,$2,$3,$4,$5,$6,$7)",
        )
        .bind(tenant)
        .bind(object.typ.as_str())
        .bind(object.id)
        .bind(relation)
        .bind(subject_type)
        .bind(subject_id)
        .bind(subject_relation)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }
}
