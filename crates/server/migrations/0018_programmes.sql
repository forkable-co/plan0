-- Programmes: a big body of work at the tenant level that epics (across spaces)
-- roll up into — the top of the nesting (Linear/Plane "initiative"). Tenant-
-- scoped and authorized via the org (view for members, manage for admins),
-- like groups; no per-programme tuples.

create table programmes (
    id          uuid primary key default gen_random_uuid(),
    tenant_id   uuid not null references tenants (id) on delete cascade,
    name        text not null,
    description text not null default '',
    color       text not null default 'indigo',
    status      text not null default 'active', -- planned | active | done
    starts_on   date,
    ends_on     date,
    position    double precision not null default 0,
    created_at  timestamptz not null default now()
);

create index programmes_tenant_idx on programmes (tenant_id);

alter table programmes enable row level security;
alter table programmes force row level security;

create policy programmes_tenant_isolation on programmes
    using (tenant_id = nullif(current_setting('app.tenant_id', true), '')::uuid);
