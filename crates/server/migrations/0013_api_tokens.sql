-- Personal API tokens for programmatic access. Only a SHA-256 hash of the
-- token is stored; the raw value is shown once at creation. Like invitations,
-- a second RLS policy exposes a row by its token hash (app.api_token) so the
-- bearer-auth middleware can resolve a token without a tenant context yet.

create table api_tokens (
    id           uuid primary key default gen_random_uuid(),
    tenant_id    uuid not null references tenants (id) on delete cascade,
    user_id      uuid not null references users (id) on delete cascade,
    name         text not null,
    token_hash   text not null unique,
    prefix       text not null,
    created_at   timestamptz not null default now(),
    last_used_at timestamptz,
    expires_at   timestamptz
);

create index api_tokens_user_idx on api_tokens (tenant_id, user_id, created_at);

alter table api_tokens enable row level security;
alter table api_tokens force row level security;

create policy api_tokens_access on api_tokens
    using (
        tenant_id = nullif(current_setting('app.tenant_id', true), '')::uuid
        or token_hash = nullif(current_setting('app.api_token', true), '')
    );
