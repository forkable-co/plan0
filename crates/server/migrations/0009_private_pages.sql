-- Private pages: a page marked private stops inheriting view/edit from its
-- parent space. Only direct grants and space managers (owner / org admin) reach
-- it. The authorization engine reads this flag via PgAuthz::load_tenant.
alter table pages add column is_private boolean not null default false;
