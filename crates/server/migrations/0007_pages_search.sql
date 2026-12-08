-- Full-text search index over page title + body (Postgres FTS; no extension).
create index pages_search_idx
    on pages using gin (to_tsvector('english', title || ' ' || body));
