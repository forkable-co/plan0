-- Richer cards: a longer description, an optional epic grouping, and an
-- optional assignee. All nullable/defaulted so existing cards and the simple
-- create/update payloads keep working (pure kanban needs none of these).

alter table cards
    add column description text not null default '',
    add column epic_id     uuid references epics (id) on delete set null,
    add column assignee_id uuid references users (id) on delete set null;

create index cards_epic_idx on cards (epic_id);
