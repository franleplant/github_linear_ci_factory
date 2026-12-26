-- Plumbline's whole storage. What the pairs mean is up to the kernel; Postgres provides durability,
-- replication, backup, and one lock per organization.
create table if not exists realm (
  id text primary key
);
-- Every commit moves an organization's state on by one version, and notes for a while which keys it
-- changed, so that other servers know what of theirs is out of date.
alter table realm add column if not exists version bigint not null default 0;
create table if not exists change (
  realm text not null,
  version bigint not null,
  keys bytea[] not null,
  primary key (realm, version)
);
create table if not exists pair (
  realm text not null,
  key bytea not null,
  value bytea not null,
  primary key (realm, key)
);
create table if not exists log (
  realm text not null,
  seq bigint not null,
  record jsonb not null,
  primary key (realm, seq)
);
-- What one person or agent did, newest first.
create index if not exists log_by_member on log (realm, (record->'actor'->>'member'), seq);
-- Every release of the server that has used this database.
create table if not exists release (
  version int[] primary key,
  since timestamptz not null default now()
);
-- History is never rewritten, not even by a mistake in Plumbline (G13). It only goes as a whole, with
-- the organization it is about, and whoever erases that says so in the same transaction.
create or replace function log_is_final() returns trigger language plpgsql as $$
begin
  if tg_op = 'DELETE' and current_setting('plumbline.erases', true) = 'an organization' then
    return null;
  end if;
  raise exception 'log records cannot be changed or removed';
end $$;
create or replace trigger log_is_final before update or delete or truncate on log
  for each statement execute function log_is_final();
-- Where search looks. It only follows the log, so it can be dropped at any time and is made again.
create table if not exists found (
  realm text not null,
  subject text not null,
  kind text not null,
  place text not null,
  words tsvector not null,
  who text[] not null,
  open boolean,
  at bigint not null,
  primary key (realm, subject)
);
create index if not exists found_words on found using gin (words);
create index if not exists found_latest on found (realm, at desc);
create table if not exists found_to (
  realm text primary key,
  version integer not null,
  seq bigint not null
);
-- Postgres looks over a table by itself when enough of it changed. With its usual settings it reads
-- as fast as the disk can, 30,000 scattered pages for the statistics alone, and until that is over
-- each commit waits for the disk too. Here it reads a little and then rests. How these tables are
-- asked does not depend on statistics, except for `found`, so a small sample is enough.
do $$
declare
  t text;
  c record;
begin
  foreach t in array array['pair', 'log', 'found'] loop
    -- Only once, because this stops Postgres if it is at work there.
    if not exists (select from pg_class where oid = t::regclass and 'autovacuum_vacuum_cost_limit=20' = any(reloptions)) then
      execute format('alter table %I set (autovacuum_vacuum_cost_delay = 10, autovacuum_vacuum_cost_limit = 20)', t);
    end if;
  end loop;
  for c in select attrelid::regclass as of, attname from pg_attribute
    where attrelid in ('pair'::regclass, 'log'::regclass) and attnum > 0 and not attisdropped and attstattarget is distinct from 10
  loop
    execute format('alter table %s alter column %I set statistics 10', c.of, c.attname);
  end loop;
end $$;
