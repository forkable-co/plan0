-- Pages live inside a space; tenant-scoped and RLS-guarded like everything else.

create table pages (
    id         uuid primary key default gen_random_uuid(),
    tenant_id  uuid not null references tenants (id) on delete cascade,
    space_id   uuid not null references spaces (id) on delete cascade,
    title      text not null,
    body       text not null default '',
    created_at timestamptz not null default now()
);

create index pages_space_idx on pages (tenant_id, space_id);

alter table pages enable row level security;
alter table pages force row level security;

create policy pages_tenant_isolation on pages
    using (tenant_id = nullif(current_setting('app.tenant_id', true), '')::uuid);
