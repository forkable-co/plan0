-- Epics: a large body of work that groups cards within a space, by *what* the
-- work is (orthogonal to sprints, which group by *when*). Authorized via the
-- parent space, like cards — no tuples of their own.

create table epics (
    id          uuid primary key default gen_random_uuid(),
    tenant_id   uuid not null references tenants (id) on delete cascade,
    space_id    uuid not null references spaces (id) on delete cascade,
    title       text not null,
    description text not null default '',
    color       text not null default 'slate',
    status      text not null default 'planned', -- planned | active | done
    position    double precision not null default 0,
    created_at  timestamptz not null default now()
);

create index epics_space_idx on epics (tenant_id, space_id);

alter table epics enable row level security;
alter table epics force row level security;

create policy epics_tenant_isolation on epics
    using (tenant_id = nullif(current_setting('app.tenant_id', true), '')::uuid);
