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
