-- Link epics up to a programme (optional). `on delete set null` keeps the epic
-- (and its cards) when a programme is removed.

alter table epics
    add column programme_id uuid references programmes (id) on delete set null;

create index epics_programme_idx on epics (programme_id);
