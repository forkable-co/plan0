-- Sprints: a time-box within a space (group work by *when*, orthogonal to
-- epics). Entirely optional — a space with no sprints is plain kanban.
-- Authorized via the parent space, like cards and epics.

create table sprints (
    id         uuid primary key default gen_random_uuid(),
    tenant_id  uuid not null references tenants (id) on delete cascade,
    space_id   uuid not null references spaces (id) on delete cascade,
    name       text not null,
    goal       text not null default '',
    status     text not null default 'upcoming', -- upcoming | active | completed
    starts_on  date,
    ends_on    date,
    position   double precision not null default 0,
    created_at timestamptz not null default now()
);

create index sprints_space_idx on sprints (tenant_id, space_id);

alter table sprints enable row level security;
alter table sprints force row level security;

create policy sprints_tenant_isolation on sprints
    using (tenant_id = nullif(current_setting('app.tenant_id', true), '')::uuid);
