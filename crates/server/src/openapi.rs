//! The OpenAPI document, assembled from the `#[utoipa::path]` annotations on the
//! handlers. Served at `/api-docs/openapi.json`; the frontend generates its
//! typed client from it.

use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(title = "plan0 API", version = "0.0.0"),
    paths(
        crate::auth::signup,
        crate::auth::login,
        crate::auth::me,
        crate::spaces::create_space,
        crate::spaces::list_spaces,
        crate::spaces::set_privacy,
        crate::spaces::delete_space,
        crate::templates::list_templates,
        crate::templates::create_from_template,
        crate::pages::create_page,
        crate::pages::list_pages,
        crate::pages::update_page,
        crate::pages::set_privacy,
        crate::pages::delete_page,
        crate::members::list_members,
        crate::members::add_member,
        crate::members::remove_member,
        crate::grants::grant,
        crate::grants::revoke,
        crate::grants::list_grants,
        crate::cards::list_cards,
        crate::cards::create_card,
        crate::cards::update_card,
        crate::cards::delete_card,
        crate::epics::list_epics,
        crate::epics::create_epic,
        crate::epics::update_epic,
        crate::epics::delete_epic,
        crate::sprints::list_sprints,
        crate::sprints::create_sprint,
        crate::sprints::update_sprint,
        crate::sprints::delete_sprint,
        crate::comments::list_comments,
        crate::comments::create_comment,
        crate::comments::delete_comment,
        crate::attachments::upload_attachment,
        crate::attachments::list_attachments,
        crate::attachments::download_attachment,
        crate::attachments::delete_attachment,
        crate::settings::get_email_settings,
        crate::settings::update_email_settings,
        crate::settings::send_test_email,
        crate::export::export,
        crate::tokens::create_token,
        crate::tokens::list_tokens,
        crate::tokens::revoke_token,
        crate::invitations::create_invite,
        crate::invitations::list_invites,
        crate::invitations::revoke_invite,
        crate::invitations::lookup_invite,
        crate::invitations::accept_invite,
        crate::search::search,
        crate::groups::list_groups,
        crate::groups::create_group,
        crate::groups::delete_group,
        crate::groups::list_group_members,
        crate::groups::add_group_member,
        crate::groups::remove_group_member,
    ),
    components(schemas(
        crate::auth::AuthResponse,
        crate::auth::SignupReq,
        crate::auth::LoginReq,
        crate::spaces::Space,
        crate::spaces::CreateSpace,
        crate::spaces::SpacePrivacy,
        crate::templates::TemplateInfo,
        crate::templates::CreateFromTemplate,
        crate::pages::Page,
        crate::pages::CreatePage,
        crate::pages::UpdatePage,
        crate::pages::SetPrivacy,
        crate::members::Member,
        crate::members::AddMember,
        crate::grants::GrantReq,
        crate::grants::GrantRow,
        crate::cards::Card,
        crate::cards::CreateCard,
        crate::cards::UpdateCard,
        crate::epics::Epic,
        crate::epics::CreateEpic,
        crate::epics::UpdateEpic,
        crate::sprints::Sprint,
        crate::sprints::CreateSprint,
        crate::sprints::UpdateSprint,
        crate::comments::Comment,
        crate::comments::CreateComment,
        crate::attachments::Attachment,
        crate::settings::EmailSettings,
        crate::settings::UpdateEmailSettings,
        crate::settings::TestResult,
        crate::invitations::CreateInvite,
        crate::invitations::Invitation,
        crate::invitations::InviteLookup,
        crate::invitations::AcceptInvite,
        crate::tokens::CreateToken,
        crate::tokens::TokenCreated,
        crate::tokens::TokenInfo,
        crate::search::SearchResult,
        crate::groups::Group,
        crate::groups::CreateGroup,
        crate::groups::GroupMember,
        crate::groups::AddGroupMember,
    )),
    tags(
        (name = "auth", description = "Authentication"),
        (name = "spaces", description = "Spaces"),
        (name = "pages", description = "Pages"),
        (name = "members", description = "Org membership"),
        (name = "grants", description = "Access grants"),
        (name = "cards", description = "Board cards"),
        (name = "epics", description = "Epics"),
        (name = "sprints", description = "Sprints"),
        (name = "comments", description = "Page comments"),
        (name = "attachments", description = "Page file attachments"),
        (name = "search", description = "Search"),
        (name = "groups", description = "Groups / teams"),
        (name = "settings", description = "Tenant settings"),
        (name = "invitations", description = "Email invitations"),
        (name = "tokens", description = "Personal API tokens")
    )
)]
pub struct ApiDoc;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_has_core_paths() {
        let doc = serde_json::to_value(ApiDoc::openapi()).unwrap();
        let paths = doc["paths"].as_object().expect("paths object");
        for p in ["/v1/auth/login", "/v1/spaces", "/v1/spaces/{space_id}/pages"] {
            assert!(paths.contains_key(p), "spec should document {p}");
        }
    }
}
