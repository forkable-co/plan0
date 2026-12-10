-- Card priority for backlog ordering: 0 none, 1 low, 2 medium, 3 high, 4 urgent.

alter table cards
    add column priority integer not null default 0;
