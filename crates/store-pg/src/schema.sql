-- Plumbline's whole storage. What the pairs mean is up to the kernel; Postgres provides durability,
-- replication, backup, and one lock per organization.
create table if not exists realm (
  id text primary key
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
-- History is never rewritten, not even by a mistake in Plumbline (G13).
create or replace function log_is_final() returns trigger language plpgsql as $$
begin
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
