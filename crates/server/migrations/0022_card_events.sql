-- Append-only log of a card's burndown-relevant state after each change
-- (sprint membership, status, estimate). The source of truth for sprint
-- burndown, and reusable later for an activity feed. `card_id` is intentionally
-- NOT a foreign key, so history survives a card's deletion.

create table card_events (
    id         bigserial primary key,
    tenant_id  uuid not null references tenants (id) on delete cascade,
    card_id    uuid not null,
    sprint_id  uuid,                 -- membership AFTER the change (null = none)
    status     text not null,        -- todo | doing | done | deleted
    estimate   integer,              -- points after the change
    at         timestamptz not null default now()
);

create index card_events_card_idx on card_events (tenant_id, card_id, at, id);
create index card_events_sprint_idx on card_events (tenant_id, sprint_id);

alter table card_events enable row level security;
alter table card_events force row level security;

create policy card_events_tenant_isolation on card_events
    using (tenant_id = nullif(current_setting('app.tenant_id', true), '')::uuid);
