use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

/// Begin a transaction with `app.tenant_id` set (transaction-local), so every
/// statement runs under the tenant's row-level-security scope.
pub async fn begin_tenant(pool: &PgPool, tenant: Uuid) -> sqlx::Result<Transaction<'_, Postgres>> {
    let mut tx = pool.begin().await?;
    sqlx::query("select set_config('app.tenant_id', $1, true)")
        .bind(tenant.to_string())
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}
