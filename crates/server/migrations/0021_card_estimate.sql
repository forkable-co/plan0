-- Story-point estimate on a card (nullable = unestimated). Enables
-- points-based sprint progress and velocity/capacity.

alter table cards
    add column estimate integer;
