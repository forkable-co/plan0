-- Trello-style card affordances: a due date, colour labels, and a checklist.
-- Labels and checklist are small JSON arrays on the card (card-local, like
-- Trello's card content); defaulted so existing cards and payloads are unaffected.

alter table cards
    add column due_date  date,
    add column labels    jsonb not null default '[]'::jsonb,
    add column checklist jsonb not null default '[]'::jsonb;
