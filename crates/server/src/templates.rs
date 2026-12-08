//! Space templates — ready-made spaces for an NGO back office. Each seeds a
//! handful of starter pages and a sensible privacy preset (sensitive areas like
//! People and Compliance start restricted). Definitions are static data here;
//! creating from one is a single atomic transaction.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tower_sessions::Session;
use utoipa::ToSchema;

use crate::AppState;
use crate::auth::require_user;
use crate::authz::{ObjType, ObjectRef};
use crate::error::AppError;
use crate::pages::insert_page;
use crate::spaces::{Space, insert_space};

struct Template {
    key: &'static str,
    name: &'static str,
    description: &'static str,
    /// Sensitive areas start restricted (admins + invited people only).
    is_private: bool,
    pages: &'static [(&'static str, &'static str)],
}

const TEMPLATES: &[Template] = &[
    Template {
        key: "strategy",
        name: "Strategy & Planning",
        description: "Strategic plan, goals and board papers.",
        is_private: false,
        pages: &[
            ("Strategic plan", "# Strategic plan\n\n## Mission\n\n## 3-year goals\n\n## This year's priorities\n"),
            ("Goals & OKRs", "# Goals & OKRs\n\n| Objective | Key results | Owner | Status |\n| --- | --- | --- | --- |\n|  |  |  |  |\n"),
            ("Board papers", "# Board papers\n\n_Agendas, minutes and papers for each board meeting._\n"),
        ],
    },
    Template {
        key: "marketing",
        name: "Marketing & Communications",
        description: "Campaigns, content calendar and brand.",
        is_private: false,
        pages: &[
            ("Campaign calendar", "# Campaign calendar\n\n| Date | Channel | Campaign | Owner |\n| --- | --- | --- | --- |\n|  |  |  |  |\n"),
            ("Brand & messaging", "# Brand & messaging\n\n## Voice & tone\n\n## Key messages\n\n## Logos & assets\n"),
            ("Content backlog", "# Content backlog\n\n- [ ] \n"),
        ],
    },
    Template {
        key: "people",
        name: "People & HR",
        description: "Policies, onboarding and rosters. Restricted by default.",
        is_private: true,
        pages: &[
            ("HR policies", "# HR policies\n\n_Leave, conduct, health & safety, EAP._\n"),
            ("Onboarding checklist", "# Onboarding checklist\n\n- [ ] Contract signed\n- [ ] Accounts created\n- [ ] Induction booked\n"),
            ("Roster & leave", "# Roster & leave\n\n| Person | Role | Leave |\n| --- | --- | --- |\n|  |  |  |\n"),
        ],
    },
    Template {
        key: "compliance",
        name: "Compliance & Risk",
        description: "Policy register, risks and incidents. Restricted by default.",
        is_private: true,
        pages: &[
            ("Policy register", "# Policy register\n\n| Policy | Owner | Last reviewed | Next review |\n| --- | --- | --- | --- |\n|  |  |  |  |\n"),
            ("Risk register", "# Risk register\n\n| Risk | Likelihood | Impact | Mitigation | Owner |\n| --- | --- | --- | --- | --- |\n|  |  |  |  |  |\n"),
            ("Incident log", "# Incident log\n\n| Date | Incident | Severity | Action | Status |\n| --- | --- | --- | --- | --- |\n|  |  |  |  |  |\n"),
        ],
    },
    Template {
        key: "finance",
        name: "Finance & Operations",
        description: "Budgets, funding and procurement. Restricted by default.",
        is_private: true,
        pages: &[
            ("Budget overview", "# Budget overview\n\n## Annual budget\n\n## Actuals vs budget\n"),
            ("Funding & grants", "# Funding & grants\n\n| Funder | Grant | Amount | Reporting due | Status |\n| --- | --- | --- | --- | --- |\n|  |  |  |  |  |\n"),
            ("Procurement", "# Procurement\n\n_Suppliers, contracts and approvals._\n"),
        ],
    },
    Template {
        key: "programs",
        name: "Programs & Services",
        description: "Service delivery planning and referral pathways.",
        is_private: false,
        pages: &[
            ("Program overview", "# Program overview\n\n## Outcomes\n\n## Eligibility\n\n## Delivery model\n"),
            ("Service delivery plan", "# Service delivery plan\n\n## Activities\n\n## Schedule\n\n## Measures\n"),
            ("Referral pathways", "# Referral pathways\n\n_How clients reach the service and where we refer on._\n"),
        ],
    },
    Template {
        key: "blank",
        name: "Blank space",
        description: "An empty space to set up yourself.",
        is_private: false,
        pages: &[],
    },
];

fn find(key: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.key == key)
}

#[derive(Serialize, ToSchema)]
pub struct TemplateInfo {
    key: String,
    name: String,
    description: String,
    is_private: bool,
    /// Titles of the starter pages this template seeds.
    pages: Vec<String>,
}

/// List the available space templates. Any authenticated user may read these.
#[utoipa::path(get, path = "/v1/space-templates", tag = "spaces",
    responses((status = 200, body = [TemplateInfo]), (status = 401)))]
pub async fn list_templates(session: Session) -> Result<Json<Vec<TemplateInfo>>, AppError> {
    require_user(&session).await?;
    let infos = TEMPLATES
        .iter()
        .map(|t| TemplateInfo {
            key: t.key.into(),
            name: t.name.into(),
            description: t.description.into(),
            is_private: t.is_private,
            pages: t.pages.iter().map(|(title, _)| (*title).to_string()).collect(),
        })
        .collect();
    Ok(Json(infos))
}

#[derive(Deserialize, ToSchema)]
pub struct CreateFromTemplate {
    /// Optional name; defaults to the template's name.
    #[serde(default)]
    name: Option<String>,
    /// Optional slug; defaults to a slugified name.
    #[serde(default)]
    slug: Option<String>,
}

/// Create a space from a template: seeds its starter pages and privacy preset in
/// one transaction. Requires org `manage` (same as creating a space).
#[utoipa::path(
    post, path = "/v1/space-templates/{key}", request_body = CreateFromTemplate, tag = "spaces",
    params(("key" = String, Path, description = "Template key")),
    responses((status = 201, body = Space), (status = 401), (status = 403),
              (status = 404), (status = 409))
)]
pub async fn create_from_template(
    State(state): State<AppState>,
    session: Session,
    Path(key): Path<String>,
    Json(req): Json<CreateFromTemplate>,
) -> Result<(StatusCode, Json<Space>), AppError> {
    let u = require_user(&session).await?;
    let org = ObjectRef::new(ObjType::Org, u.tenant_id);
    if !state.authz.check(u.tenant_id, u.user_id, "manage", org).await? {
        return Err(AppError::Forbidden);
    }
    let tmpl = find(&key).ok_or(AppError::NotFound)?;

    let name = req
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(tmpl.name)
        .to_string();
    let slug = req
        .slug
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(slug::slugify)
        .unwrap_or_else(|| slug::slugify(&name));
    let slug = if slug.is_empty() { slug::slugify(tmpl.name) } else { slug };

    let mut tx = crate::db::begin_tenant(&state.pool, u.tenant_id).await?;
    let space =
        insert_space(&mut tx, u.tenant_id, u.user_id, &slug, &name, tmpl.is_private).await?;
    for (title, body) in tmpl.pages {
        insert_page(&mut tx, u.tenant_id, space.id, title, body).await?;
    }
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(space)))
}
