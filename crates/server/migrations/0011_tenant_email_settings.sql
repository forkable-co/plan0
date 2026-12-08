-- Per-tenant email branding. The sending transport and the default sender
-- address are instance-level (env; see src/email.rs). A tenant may override the
-- sender *display name* and a *reply-to* address — the envelope address stays
-- the instance's, so SPF/DKIM keep working. Null means "use the instance
-- default". The tenants table is the registry (not RLS-scoped); callers scope
-- by id = tenant_id.
alter table tenants add column email_from_name text;
alter table tenants add column email_reply_to text;
