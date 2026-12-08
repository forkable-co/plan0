-- Let a user read their OWN membership rows across tenants (needed at login to
-- discover which tenant to activate), while tenant-wide member listing stays
-- scoped to app.tenant_id. The app sets app.user_id for the self-lookup.

drop policy memberships_tenant_isolation on memberships;

create policy memberships_access on memberships
    using (
        tenant_id = nullif(current_setting('app.tenant_id', true), '')::uuid
        or user_id = nullif(current_setting('app.user_id', true), '')::uuid
    );
