//! Full-text search over pages (Postgres FTS), filtered to what the user can view.

use axum::Json;
use axum::extract::{Query, State};
use serde::{Deserialize, Serialize};
use tower_sessions::Session;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::AppState;
use crate::auth::require_user;
use crate::authz::{ObjType, ObjectRef};
use crate::error::AppError;

#[derive(Serialize, ToSchema, sqlx::FromRow)]
pub struct SearchResult {
    page_id: Uuid,
    space_id: Uuid,
    title: String,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SearchQuery {
    q: String,
}

#[utoipa::path(get, path = "/v1/search", params(SearchQuery), tag = "search",
    responses((status = 200, body = [SearchResult]), (status = 401)))]
pub async fn search(
    State(state): State<AppState>,
    session: Session,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Vec<SearchResult>>, AppError> {
    let u = require_user(&session).await?;
    if query.q.trim().is_empty() {
        return Ok(Json(vec![]));
    }
    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let rows = sqlx::query_as::<_, SearchResult>(
        "select id as page_id, space_id, title from pages \
         where to_tsvector('english', title || ' ' || body) \
               @@ websearch_to_tsquery('english', $1) \
         limit 50",
    )
    .bind(&query.q)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let mut out = Vec::new();
    for r in rows {
        let obj = ObjectRef::new(ObjType::Page, r.page_id);
        if state.authz.check(u.tenant_id, u.user_id, "view", obj).await? {
            out.push(r);
        }
    }
    Ok(Json(out))
}
