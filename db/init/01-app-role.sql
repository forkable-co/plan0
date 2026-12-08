-- Runs once on first database init (as the superuser POSTGRES_USER).
--
-- Postgres superusers — including POSTGRES_USER — BYPASS row-level security, so
-- the application must NOT connect as the superuser or tenant isolation is
-- silently void. This creates the NOSUPERUSER role the app connects as; because
-- it is not a superuser, RLS is enforced for it.

create role plan0_app with login password 'plan0_app' nosuperuser;

-- It runs the migrations and owns the resulting tables; FORCE RLS (set in the
-- migrations) keeps even the owner subject to the policies. A production setup
-- would further split DDL (a migrate role) from DML (a runtime role) for
-- least privilege.
grant all on schema public to plan0_app;

-- The session store's migrate() issues CREATE SCHEMA IF NOT EXISTS, which needs
-- CREATE on the database. (A future migrate/runtime role split would scope this
-- to the migration role only.)
grant create on database plan0 to plan0_app;
