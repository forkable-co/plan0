-- Email invitations: let an org admin invite someone by email before they have
-- an account. We store only a hash of the bearer token (a DB leak must not yield
-- usable tokens). The invitee accepts unauthenticated, so — like the membership
-- self-policy (0003) — a second RLS policy exposes a row by its token hash when
-- the app sets app.invite_token, without needing a tenant context.

create table invitations (
    id          uuid primary key default gen_random_uuid(),
    tenant_id   uuid not null references tenants (id) on delete cascade,
    email       text not null,
    role        text not null,
    token_hash  text not null unique,
    invited_by  uuid not null references users (id) on delete cascade,
    created_at  timestamptz not null default now(),
    expires_at  timestamptz not null,
    accepted_at timestamptz
);

create index invitations_tenant_idx on invitations (tenant_id, created_at);
-- At most one pending invite per email per tenant.
create unique index invitations_pending_email
    on invitations (tenant_id, lower(email)) where accepted_at is null;

alter table invitations enable row level security;
alter table invitations force row level security;

create policy invitations_access on invitations
    using (
        tenant_id = nullif(current_setting('app.tenant_id', true), '')::uuid
        or token_hash = nullif(current_setting('app.invite_token', true), '')
    );
