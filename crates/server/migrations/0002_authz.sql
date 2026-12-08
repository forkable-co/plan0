-- Relationship tuples for the ReBAC authorizer (object#relation@subject),
-- tenant-scoped and guarded by row-level security like every other table.
--
-- subject_relation = '' means a direct subject (a user, or a parent object);
-- a non-empty value (e.g. 'member') denotes a userset such as group#member.

create table relationships (
    tenant_id        uuid not null references tenants (id) on delete cascade,
    object_type      text not null,                 -- 'org' | 'space' | 'page' | 'group'
    object_id        uuid not null,
    relation         text not null,                 -- e.g. 'owner','editor','viewer','member','parent'
    subject_type     text not null,                 -- 'user' | 'org' | 'space' | 'page' | 'group'
    subject_id       uuid not null,
    subject_relation text not null default '',      -- '' = direct; else userset relation (e.g. 'member')
    created_at       timestamptz not null default now(),
    primary key (tenant_id, object_type, object_id, relation, subject_type, subject_id, subject_relation)
);

-- Forward lookups: "who/what has <relation> on this object?"
create index relationships_object_idx
    on relationships (tenant_id, object_type, object_id, relation);

-- Reverse lookups: "what does this subject appear on?" (for listing / revocation)
create index relationships_subject_idx
    on relationships (tenant_id, subject_type, subject_id);

alter table relationships enable row level security;
alter table relationships force row level security;

create policy relationships_tenant_isolation on relationships
    using (tenant_id = nullif(current_setting('app.tenant_id', true), '')::uuid);
