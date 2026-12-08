-- Groups (teams). Membership and grants to a group are relationship tuples
-- (`group#member@user`, and `object#relation@group#member`), so no extra tables.

create table groups (
    id         uuid primary key default gen_random_uuid(),
    tenant_id  uuid not null references tenants (id) on delete cascade,
    name       text not null,
    created_at timestamptz not null default now()
);

create index groups_tenant_idx on groups (tenant_id);

alter table groups enable row level security;
alter table groups force row level security;

create policy groups_tenant_isolation on groups
    using (tenant_id = nullif(current_setting('app.tenant_id', true), '')::uuid);
