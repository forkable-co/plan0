-- Comments on pages; tenant-scoped + RLS, authorized via the parent page.

create table comments (
    id         uuid primary key default gen_random_uuid(),
    tenant_id  uuid not null references tenants (id) on delete cascade,
    page_id    uuid not null references pages (id) on delete cascade,
    author_id  uuid not null references users (id) on delete cascade,
    body       text not null,
    created_at timestamptz not null default now()
);

create index comments_page_idx on comments (tenant_id, page_id, created_at);

alter table comments enable row level security;
alter table comments force row level security;

create policy comments_tenant_isolation on comments
    using (tenant_id = nullif(current_setting('app.tenant_id', true), '')::uuid);
