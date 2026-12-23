//! Keeps everything in Postgres.
//!
//! `transact` locks the organization's row before it reads, so every server takes turns and no
//! server needs to be the leader. A server that dies loses its connection, and with it the lock.

mod index;

pub use index::PgIndex;

use kernel::log::LogRecord;
use kernel::store::{Decide, Look, Pairs, Snapshot, Store, StoreError};
use postgres::types::ToSql;
use postgres::{Client, Config, IsolationLevel, NoTls, Statement, Transaction};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

pub struct PgStore {
    config: Config,
    idle: Mutex<Vec<Connection>>,
}

/// Statements already prepared on a connection, so that most reads take one round trip.
type Prepared = RefCell<BTreeMap<&'static str, Statement>>;

struct Connection {
    client: Client,
    prepared: Prepared,
}

fn unavailable(e: postgres::Error) -> StoreError {
    StoreError::Unavailable(e.to_string())
}

impl PgStore {
    /// Connects and creates the tables if they are not there.
    pub fn open(url: &str) -> Result<Self, StoreError> {
        let config: Config = url.parse().map_err(unavailable)?;
        let store = PgStore { config, idle: Mutex::default() };
        // Two servers may start at once, and `create if not exists` is not safe against that.
        let sql = format!("begin; select pg_advisory_xact_lock(7203951); {} commit;", include_str!("schema.sql"));
        store.with(|c, _| c.batch_execute(&sql).map_err(unavailable))?;
        Ok(store)
    }

    fn with<T>(&self, f: impl FnOnce(&mut Client, &Prepared) -> Result<T, StoreError>) -> Result<T, StoreError> {
        let idle = self.idle.lock().unwrap_or_else(PoisonError::into_inner).pop();
        let mut connection = match idle.filter(|c| !c.client.is_closed()) {
            Some(c) => c,
            None => {
                Connection { client: self.config.connect(NoTls).map_err(unavailable)?, prepared: Prepared::default() }
            }
        };
        let result = f(&mut connection.client, &connection.prepared);
        // After a failure the connection may be in any state, so it is not used again.
        if result.is_ok() {
            self.idle.lock().unwrap_or_else(PoisonError::into_inner).push(connection);
        }
        result
    }
}

struct Reader<'a, 'b> {
    tx: RefCell<&'a mut Transaction<'b>>,
    realm: &'a str,
    prepared: &'a Prepared,
}

/// The first key after every key that starts with `prefix`, if there is one.
fn end_of(prefix: &[u8]) -> Option<Vec<u8>> {
    let last = prefix.iter().rposition(|b| *b != 0xff)?;
    let mut end = prefix[..=last].to_vec();
    end[last] += 1;
    Some(end)
}
fn count(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

impl Reader<'_, '_> {
    fn rows(&self, sql: &'static str, with: &[&(dyn ToSql + Sync)]) -> Result<Vec<postgres::Row>, StoreError> {
        let mut tx = self.tx.borrow_mut();
        let known = self.prepared.borrow().get(sql).cloned();
        let statement = match known {
            Some(s) => s,
            None => {
                let s = tx.prepare(sql).map_err(unavailable)?;
                self.prepared.borrow_mut().insert(sql, s.clone());
                s
            }
        };
        tx.query(&statement, with).map_err(unavailable)
    }
}

impl Snapshot for Reader<'_, '_> {
    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>, StoreError> {
        let rows = self.rows("select value from pair where realm = $1 and key = $2", &[&self.realm, &key])?;
        Ok(rows.first().map(|r| r.get(0)))
    }
    fn get_many(&self, keys: &[Vec<u8>]) -> Result<Pairs, StoreError> {
        let rows =
            self.rows("select key, value from pair where realm = $1 and key = any($2)", &[&self.realm, &keys])?;
        Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
    }
    fn scan(&self, prefix: &[u8], after: Option<&[u8]>, limit: usize) -> Result<Pairs, StoreError> {
        let rows = self.rows(
            "select key, value from pair where realm = $1 and key >= $2 and ($3::bytea is null or key > $3)
             and ($4::bytea is null or key < $4) order by key limit $5",
            &[&self.realm, &after.filter(|a| *a > prefix).unwrap_or(prefix), &after, &end_of(prefix), &count(limit)],
        )?;
        Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
    }
    fn log(&self, after: u64, limit: usize) -> Result<Vec<LogRecord>, StoreError> {
        let after = i64::try_from(after).unwrap_or(i64::MAX);
        let rows = self.rows(
            "select record::text from log where realm = $1 and seq > $2 order by seq limit $3",
            &[&self.realm, &after, &count(limit)],
        )?;
        rows.iter()
            .map(|r| serde_json::from_str(r.get(0)).map_err(|e| StoreError::Unavailable(e.to_string())))
            .collect()
    }
}

impl Store for PgStore {
    fn transact(&self, realm: &str, decide: &mut Decide) -> Result<(), StoreError> {
        self.with(|client, prepared| {
            let mut tx = client.transaction().map_err(unavailable)?;
            let lock = "select 1 from realm where id = $1 for update";
            if tx.query(lock, &[&realm]).map_err(unavailable)?.is_empty() {
                tx.execute("insert into realm values ($1) on conflict do nothing", &[&realm]).map_err(unavailable)?;
                tx.query(lock, &[&realm]).map_err(unavailable)?;
            }
            // Each statement sees what was committed before it, and holding the lock means that
            // nothing is committed to this organization until we are done.
            let Some(commit) = decide(&Reader { tx: RefCell::new(&mut tx), realm, prepared })? else {
                return tx.rollback().map_err(unavailable);
            };
            let (mut keys, mut values, mut gone) = (Vec::new(), Vec::new(), Vec::new());
            for (k, v) in &commit.writes {
                match v {
                    Some(v) => {
                        keys.push(k.as_slice());
                        values.push(v.as_slice());
                    }
                    None => gone.push(k.as_slice()),
                }
            }
            tx.execute("delete from pair where realm = $1 and key = any($2)", &[&realm, &gone]).map_err(unavailable)?;
            tx.execute(
                "insert into pair select $1, * from unnest($2::bytea[], $3::bytea[])
                 on conflict (realm, key) do update set value = excluded.value",
                &[&realm, &keys, &values],
            )
            .map_err(unavailable)?;
            let (mut seqs, mut texts) = (Vec::new(), Vec::new());
            for r in &commit.records {
                seqs.push(i64::try_from(r.seq).map_err(|e| StoreError::Unavailable(e.to_string()))?);
                texts.push(serde_json::to_string(r).map_err(|e| StoreError::Unavailable(e.to_string()))?);
            }
            tx.execute(
                "insert into log select $1, seq, record::jsonb from unnest($2::bigint[], $3::text[]) as r (seq, record)",
                &[&realm, &seqs, &texts],
            )
            .map_err(unavailable)?;
            // If the connection drops here, it may or may not have been committed.
            tx.commit().map_err(|e| match e.code() {
                Some(_) => StoreError::Unavailable(e.to_string()),
                None => StoreError::Unknown(e.to_string()),
            })
        })
    }

    fn read(&self, realm: &str, look: &mut Look) -> Result<(), StoreError> {
        self.with(|client, prepared| {
            let mut tx = client
                .build_transaction()
                .isolation_level(IsolationLevel::RepeatableRead)
                .read_only(true)
                .start()
                .map_err(unavailable)?;
            look(&Reader { tx: RefCell::new(&mut tx), realm, prepared })?;
            tx.commit().map_err(unavailable)
        })
    }

    fn realms(&self) -> Result<Vec<String>, StoreError> {
        // A realm that was only asked about has a row to lock and no log.
        let sql = "select id from realm where exists (select 1 from log where realm = id) order by id collate \"C\"";
        self.with(|client, _| Ok(client.query(sql, &[]).map_err(unavailable)?.iter().map(|r| r.get(0)).collect()))
    }
}
