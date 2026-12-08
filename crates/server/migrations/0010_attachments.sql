-- File attachments on pages. Bytes live in an object store (S3 / local FS /
-- in-memory, chosen per instance — see src/storage.rs); this table holds only
-- the metadata and the storage key. Tenant-scoped + RLS, authorized via the
-- parent page.

create table attachments (
    id           uuid primary key default gen_random_uuid(),
    tenant_id    uuid not null references tenants (id) on delete cascade,
    page_id      uuid not null references pages (id) on delete cascade,
    filename     text not null,
    content_type text not null,
    byte_size    bigint not null,
    storage_key  text not null,
    created_by   uuid not null references users (id) on delete cascade,
    created_at   timestamptz not null default now()
);

create index attachments_page_idx on attachments (tenant_id, page_id, created_at);

alter table attachments enable row level security;
alter table attachments force row level security;

create policy attachments_tenant_isolation on attachments
    using (tenant_id = nullif(current_setting('app.tenant_id', true), '')::uuid);
