-- A card may be placed in a sprint (by *when*), independently of its epic.
-- Nullable: a card with no sprint sits in the backlog.

alter table cards
    add column sprint_id uuid references sprints (id) on delete set null;

create index cards_sprint_idx on cards (sprint_id);
