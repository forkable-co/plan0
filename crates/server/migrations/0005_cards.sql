-- Board cards live in a space; authorized via the space (no per-card tuples).
-- `status` is the board column; `position` orders cards (float for easy moves).

create table cards (
    id         uuid primary key default gen_random_uuid(),
    tenant_id  uuid not null references tenants (id) on delete cascade,
    space_id   uuid not null references spaces (id) on delete cascade,
    title      text not null,
    status     text not null default 'todo',
    position   double precision not null default 0,
    created_at timestamptz not null default now()
);

create index cards_space_idx on cards (tenant_id, space_id);

alter table cards enable row level security;
alter table cards force row level security;

create policy cards_tenant_isolation on cards
    using (tenant_id = nullif(current_setting('app.tenant_id', true), '')::uuid);
