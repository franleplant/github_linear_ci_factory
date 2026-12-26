//! Keeps everything in Postgres.
//!
//! `transact` locks the organization's row before it reads, so every server takes turns and no
//! server needs to be the leader. A server that dies loses its connection, and with it the lock.

mod bell;
mod index;
mod known;
pub mod release;
pub mod save;

use bell::Bell;
pub use index::PgIndex;
use kernel::log::LogRecord;
use kernel::store::{Decide, Heard, Look, Pairs, REMEMBERED, Snapshot, Store, StoreError, Whether};
use known::Known;
use postgres::types::ToSql;
use postgres::{Client, Config, NoTls, SimpleQueryMessage, Statement};
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

pub struct PgStore {
    config: Config,
    /// For looking, and for changing things. Apart, because every command of an organization waits
    /// for the one that is being carried out, and that one must not wait for those who only look.
    reads: Pool,
    writes: Pool,
    bell: Bell,
    known: Mutex<BTreeMap<String, Arc<Mutex<Known>>>>,
}

/// How much a server remembers of what it read, in all, and of how many organizations at once.
const REMEMBER: usize = 256 << 20;
const ORGANIZATIONS: usize = 64;

/// How many connections one server uses at most, apart from two for [`Bell`]. Postgres allows 100
/// in all if nobody changed that.
const READS: usize = 16;
const WRITES: usize = 6;
/// How long to wait for one of them before saying that storage cannot be reached.
const PATIENCE: Duration = Duration::from_secs(10);

/// Connections that are used in turn. Whoever waits longest gets the next.
struct Pool {
    most: usize,
    now: Mutex<Places>,
}
#[derive(Default)]
struct Places {
    idle: Vec<Connection>,
    /// Idle or in use.
    open: usize,
    /// Each gets a connection, or a place to open one.
    waiting: VecDeque<Sender<Option<Connection>>>,
}
impl Pool {
    fn new(most: usize) -> Self {
        Pool { most, now: Mutex::default() }
    }
    fn now(&self) -> MutexGuard<'_, Places> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// A connection, or nothing if the caller may open one.
    fn take(&self) -> Result<Option<Connection>, StoreError> {
        let told = {
            let mut p = self.now();
            if let Some(c) = p.idle.pop() {
                return Ok(Some(c));
            }
            if p.open < self.most {
                p.open += 1;
                return Ok(None);
            }
            let (tell, told) = channel();
            p.waiting.push_back(tell);
            told
        };
        if let Ok(c) = told.recv_timeout(PATIENCE) {
            return Ok(c);
        }
        // Given only while the pool is locked, so it is either here by now or never comes.
        let _now = self.now();
        told.try_recv().map_err(|_| StoreError::Unavailable("every connection to the database is in use".into()))
    }
    fn give_back(&self, mut c: Option<Connection>) {
        let mut p = self.now();
        while let Some(next) = p.waiting.pop_front() {
            match next.send(c) {
                Ok(()) => return,
                // They gave up.
                Err(back) => c = back.0,
            }
        }
        match c {
            Some(c) => p.idle.push(c),
            None => p.open -= 1,
        }
    }
    /// Closes all that nobody uses.
    fn close_idle(&self) {
        let mut p = self.now();
        p.open -= p.idle.len();
        p.idle.clear();
    }
}

/// Statements already prepared on a connection, so that most reads take one round trip.
type Prepared = RefCell<BTreeMap<&'static str, Statement>>;

struct Connection {
    client: Client,
    prepared: Prepared,
}

fn unavailable(e: postgres::Error) -> StoreError {
    StoreError::Unavailable(why(&e))
}
/// What Postgres itself says about it, if it said anything.
fn why(e: &postgres::Error) -> String {
    e.as_db_error().map_or_else(|| e.to_string(), |d| d.message().to_owned())
}

/// What every connection begins with. Everything asked for here goes along an index, whatever is
/// asked, so Postgres works out how once for each statement. Left to itself it does so each time,
/// which takes longer than most of the answers.
const READY: &str = "set plan_cache_mode = force_generic_plan; set enable_seqscan = off; set enable_bitmapscan = off;
    prepare version (text) as select version from realm where id = $1;
    prepare version_to_change (text) as select version from realm where id = $1 for update;";

/// Notices within seconds that the machine at the other end is gone, where the system's own
/// settings would wait for minutes or hours. What the address says itself comes first.
fn impatient(config: &mut Config) {
    if config.get_connect_timeout().is_none() {
        config.connect_timeout(Duration::from_secs(5));
    }
    if config.get_tcp_user_timeout().is_none() {
        config.tcp_user_timeout(Duration::from_secs(10));
    }
    if config.get_keepalives_interval().is_none() {
        config.keepalives_idle(Duration::from_secs(5));
        config.keepalives_interval(Duration::from_secs(2));
        config.keepalives_retries(3);
    }
}

impl PgStore {
    /// Connects and creates the tables if they are not there.
    pub fn open(url: &str) -> Result<Self, StoreError> {
        let mut config: Config = url.parse().map_err(unavailable)?;
        impatient(&mut config);
        let bell = Bell::new(&config);
        let (reads, writes) = (Pool::new(READS), Pool::new(WRITES));
        let store = PgStore { config, reads, writes, bell, known: Mutex::default() };
        // Two servers may start at once, and `create if not exists` is not safe against that.
        let sql = format!("begin; select pg_advisory_xact_lock(7203951); {} commit;", include_str!("schema.sql"));
        // Not one of the connections kept for later, which need the tables from the start.
        store.config.connect(NoTls).and_then(|mut c| c.batch_execute(&sql)).map_err(unavailable)?;
        Ok(store)
    }

    /// What this server knows of an organization.
    fn known(&self, realm: &str) -> Arc<Mutex<Known>> {
        let mut all = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = all.get(realm) {
            return Arc::clone(known);
        }
        if all.len() >= ORGANIZATIONS {
            all.clear();
        }
        let known = Arc::new(Mutex::new(Known::default()));
        all.insert(realm.to_owned(), Arc::clone(&known));
        for k in all.values() {
            k.lock().unwrap_or_else(PoisonError::into_inner).limit(REMEMBER / all.len());
        }
        known
    }

    /// After a connection broke, another machine may have taken over, and if it was behind, what
    /// is known here never happened for it.
    fn forget(&self) {
        self.known.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }

    /// Runs `f` on a connection of its own. `f` sets the flag once it has begun something that must
    /// not be repeated. If an old connection turns out to be broken before that, as all of them are
    /// after Postgres restarted or another machine took over, a new one is tried.
    fn with<T>(
        &self,
        pool: &Pool,
        mut f: impl FnMut(&mut Client, &Prepared, &mut bool) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let old = pool.take()?;
        // Gives the place back however this ends, also when `f` panics.
        let mut place = Place { pool, keep: None };
        if let Some(mut c) = old {
            let mut begun = false;
            match f(&mut c.client, &c.prepared, &mut begun) {
                Err(_) if !begun => {
                    self.forget();
                    pool.close_idle();
                }
                // After a failure the connection may be in any state, so it is not used again.
                result => {
                    if result.is_err() {
                        self.forget();
                    }
                    place.keep = result.is_ok().then_some(c);
                    return result;
                }
            }
        }
        let mut client = self.config.connect(NoTls).map_err(unavailable)?;
        client.batch_execute(READY).map_err(unavailable)?;
        let mut c = Connection { client, prepared: Prepared::default() };
        let result = f(&mut c.client, &c.prepared, &mut false);
        if result.is_err() {
            self.forget();
        }
        place.keep = result.is_ok().then_some(c);
        result
    }
}

/// One of the connections that may be open.
struct Place<'a> {
    pool: &'a Pool,
    keep: Option<Connection>,
}
impl Drop for Place<'_> {
    fn drop(&mut self) {
        self.pool.give_back(self.keep.take());
    }
}

/// One version of an organization's state.
struct Reader<'a> {
    client: RefCell<&'a mut Client>,
    realm: &'a str,
    prepared: &'a Prepared,
    known: Arc<Mutex<Known>>,
    version: u64,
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

fn version(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

/// Begins a transaction and reads the version it sees, in one trip. Nothing if there is no such
/// organization yet.
fn begin(client: &mut Client, how: &str, version: &str, realm: &str) -> Result<Option<u64>, StoreError> {
    let realm = realm.replace('\'', "''");
    let sql = format!("begin {how}; execute {version} ('{realm}')");
    let rows = client.simple_query(&sql).map_err(unavailable)?;
    let row = rows.iter().find_map(|m| if let SimpleQueryMessage::Row(r) = m { r.get(0) } else { None });
    Ok(row.and_then(|v| v.parse().ok()))
}

impl<'a> Reader<'a> {
    fn new(
        client: &'a mut Client,
        prepared: &'a Prepared,
        realm: &'a str,
        known: Arc<Mutex<Known>>,
        version: u64,
    ) -> Result<Self, StoreError> {
        let r = Reader { client: RefCell::new(client), realm, prepared, known, version };
        r.catch_up()?;
        Ok(r)
    }
    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// Drops what others changed since this server last looked.
    fn catch_up(&self) -> Result<(), StoreError> {
        let from = self.known().at();
        if from >= self.version {
            return Ok(());
        }
        let rows = self.changes(from)?;
        let mut known = self.known();
        // Someone else may have caught up meanwhile, and then knows at least as much.
        if known.at() == from {
            let all = rows.len() as u64 == self.version - from;
            let keys: Vec<Vec<&[u8]>> = rows.iter().map(|r| r.get(0)).collect();
            known.catch_up(all.then(|| keys.iter().flatten().copied()), self.version);
        }
        Ok(())
    }
    /// What each commit after version `from` wrote. Fewer rows than commits if it is too long ago.
    fn changes(&self, from: u64) -> Result<Vec<postgres::Row>, StoreError> {
        if from >= self.version || self.version - from > REMEMBERED {
            return Ok(vec![]);
        }
        self.rows(
            "select keys from change where realm = $1 and version > $2 and version <= $3",
            &[&self.realm, &from.cast_signed(), &self.version.cast_signed()],
        )
    }
    fn rows(&self, sql: &'static str, with: &[&(dyn ToSql + Sync)]) -> Result<Vec<postgres::Row>, StoreError> {
        let mut client = self.client.borrow_mut();
        let known = self.prepared.borrow().get(sql).cloned();
        let statement = match known {
            Some(s) => s,
            None => {
                let s = client.prepare(sql).map_err(unavailable)?;
                self.prepared.borrow_mut().insert(sql, s.clone());
                s
            }
        };
        client.query(&statement, with).map_err(unavailable)
    }
}

impl Snapshot for Reader<'_> {
    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>, StoreError> {
        let known = self.known().get(key, self.version);
        if let Some(value) = known {
            return Ok(value.map(|v| v.to_vec()));
        }
        let rows = self.rows("select value from pair where realm = $1 and key = $2", &[&self.realm, &key])?;
        let value: Option<&[u8]> = rows.first().map(|r| r.get(0));
        self.known().learn(key, value, self.version);
        Ok(value.map(<[u8]>::to_vec))
    }
    fn get_many(&self, keys: &[Vec<u8>]) -> Result<Pairs, StoreError> {
        let mut found = Vec::new();
        let mut unknown = Vec::new();
        {
            let mut known = self.known();
            for k in keys {
                match known.get(k, self.version) {
                    Some(v) => found.extend(v.map(|v| (k.clone(), v.to_vec()))),
                    None => unknown.push(k.as_slice()),
                }
            }
        }
        if unknown.is_empty() {
            return Ok(found);
        }
        let rows =
            self.rows("select key, value from pair where realm = $1 and key = any($2)", &[&self.realm, &unknown])?;
        let new: BTreeMap<&[u8], &[u8]> = rows.iter().map(|r| (r.get(0), r.get(1))).collect();
        let mut known = self.known();
        for k in unknown {
            known.learn(k, new.get(k).copied(), self.version);
        }
        found.extend(new.into_iter().map(|(k, v)| (k.to_vec(), v.to_vec())));
        Ok(found)
    }
    fn scan(&self, prefix: &[u8], after: Option<&[u8]>, limit: usize) -> Result<Pairs, StoreError> {
        let known = self.known().scan(prefix, after, limit, self.version);
        if let Some(pairs) = known {
            return Ok(pairs.to_vec());
        }
        // The first key after `after` is the same with a zero at its end.
        let next = after.filter(|a| *a >= prefix).map(|a| [a, &[0]].concat());
        let from = next.as_deref().unwrap_or(prefix);
        let rows = match end_of(prefix) {
            Some(end) => self.rows(
                "select key, value from pair where realm = $1 and key >= $2 and key < $3 order by key limit $4",
                &[&self.realm, &from, &end, &count(limit)],
            ),
            None => self.rows(
                "select key, value from pair where realm = $1 and key >= $2 order by key limit $3",
                &[&self.realm, &from, &count(limit)],
            ),
        }?;
        let pairs: Arc<Pairs> = Arc::new(rows.iter().map(|r| (r.get(0), r.get(1))).collect());
        self.known().learn_scan(prefix, after, limit, Arc::clone(&pairs), self.version);
        Ok(pairs.to_vec())
    }
    fn pass(&self, after: Option<&[u8]>, limit: usize) -> Result<Pairs, StoreError> {
        let rows = self.rows(
            "select key, value from pair where realm = $1 and key > $2 order by key limit $3",
            &[&self.realm, &after.unwrap_or_default(), &count(limit)],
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
    fn log_by(&self, member: &str, before: u64, limit: usize) -> Result<Vec<LogRecord>, StoreError> {
        let before = i64::try_from(before).unwrap_or(i64::MAX);
        let rows = self.rows(
            "select record::text from log where realm = $1 and record->'actor'->>'member' = $2 and seq < $3 order by seq desc limit $4",
            &[&self.realm, &member, &before, &count(limit)],
        )?;
        rows.iter()
            .map(|r| serde_json::from_str(r.get(0)).map_err(|e| StoreError::Unavailable(e.to_string())))
            .collect()
    }
    fn version(&self) -> u64 {
        self.version
    }
    fn written(&self, since: u64) -> Result<Option<Vec<Vec<u8>>>, StoreError> {
        let rows = self.changes(since)?;
        let all = rows.len() as u64 == self.version.saturating_sub(since);
        Ok(all.then(|| rows.iter().flat_map(|r| r.get::<_, Vec<Vec<u8>>>(0)).collect()))
    }
}

impl Store for PgStore {
    fn transact(&self, realm: &str, decide: &mut Decide) -> Result<(), StoreError> {
        let done = self.with(&self.writes, |client, prepared, begun| {
            let version = match begin(client, "", "version_to_change", realm)? {
                Some(v) => v,
                None => {
                    let sql = "insert into realm (id) values ($1) on conflict do nothing";
                    client.execute(sql, &[&realm]).map_err(unavailable)?;
                    let sql = "select version from realm where id = $1 for update";
                    self::version(client.query_one(sql, &[&realm]).map_err(unavailable)?.get(0))
                }
            };
            *begun = true;
            let known = self.known(realm);
            // Each statement sees what was committed before it, and holding the lock means that
            // nothing is committed to this organization until we are done.
            let reader = Reader::new(client, prepared, realm, Arc::clone(&known), version)?;
            let Some(commit) = decide(&reader)? else {
                return client.batch_execute("rollback").map(|()| false).map_err(unavailable);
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
            let (mut seqs, mut texts) = (Vec::new(), Vec::new());
            for r in &commit.records {
                seqs.push(i64::try_from(r.seq).map_err(|e| StoreError::Unavailable(e.to_string()))?);
                texts.push(serde_json::to_string(r).map_err(|e| StoreError::Unavailable(e.to_string()))?);
            }
            let to = version + 1;
            // All in one trip. No key is both written and removed.
            reader.rows(
                "with gone as (delete from pair where realm = $1 and key = any($2)),
                 kept as (insert into pair select $1, * from unnest($3::bytea[], $4::bytea[])
                          on conflict (realm, key) do update set value = excluded.value),
                 moved as (update realm set version = $5 where id = $1),
                 noted as (insert into change values ($1, $5, $2::bytea[] || $3::bytea[])),
                 old as (delete from change where realm = $1 and version <= $5 - $6)
                 insert into log select $1, seq, record::jsonb from unnest($7::bigint[], $8::text[]) as r (seq, record)",
                &[&realm, &gone, &keys, &values, &to.cast_signed(), &REMEMBERED.cast_signed(), &seqs, &texts],
            )?;
            // If the connection drops here, it may or may not have been committed.
            client.batch_execute("commit").map_err(|e| match e.code() {
                Some(_) => unavailable(e),
                None => StoreError::Unknown(e.to_string()),
            })?;
            known.lock().unwrap_or_else(PoisonError::into_inner).commit(&commit.writes, to);
            Ok(true)
        });
        if matches!(done, Ok(true) | Err(StoreError::Unknown(_))) {
            self.bell.ring(realm);
        }
        done.map(|_| ())
    }

    fn read(&self, realm: &str, look: &mut Look) -> Result<(), StoreError> {
        self.with(&self.reads, |client, prepared, begun| {
            let version = begin(client, "isolation level repeatable read read only", "version", realm)?;
            *begun = true;
            // Before the first command there is nothing to know.
            let known = version.map_or_else(|| Arc::new(Mutex::new(Known::default())), |_| self.known(realm));
            look(&Reader::new(client, prepared, realm, known, version.unwrap_or(0))?)?;
            client.batch_execute("commit").map_err(unavailable)
        })
    }

    fn erase(&self, realm: &str, whether: &mut Whether) -> Result<bool, StoreError> {
        let done = self.with(&self.writes, |client, prepared, begun| {
            let Some(version) = begin(client, "", "version_to_change", realm)? else {
                return client.batch_execute("rollback").map(|()| false).map_err(unavailable);
            };
            *begun = true;
            let known = self.known(realm);
            if !whether(&Reader::new(client, prepared, realm, known, version)?)? {
                return client.batch_execute("rollback").map(|()| false).map_err(unavailable);
            }
            client.batch_execute("set local plumbline.erases = 'an organization'").map_err(unavailable)?;
            for sql in [
                "delete from pair where realm = $1",
                "delete from change where realm = $1",
                "delete from log where realm = $1",
                "delete from found where realm = $1",
                "delete from found_to where realm = $1",
                "update realm set version = version + 1 where id = $1",
            ] {
                client.execute(sql, &[&realm]).map_err(unavailable)?;
            }
            client.batch_execute("commit").map_err(|e| match e.code() {
                Some(_) => unavailable(e),
                None => StoreError::Unknown(e.to_string()),
            })?;
            Ok(true)
        });
        self.forget();
        done
    }
    fn realms(&self) -> Result<Vec<String>, StoreError> {
        // A realm that was only asked about has a row to lock and no log.
        let sql = "select id from realm where exists (select 1 from log where realm = id) order by id collate \"C\"";
        self.with(&self.reads, |client, _, _| {
            Ok(client.query(sql, &[]).map_err(unavailable)?.iter().map(|r| r.get(0)).collect())
        })
    }
    fn listen(&self, heard: Heard) {
        self.bell.listen(heard);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever comes when a place is free again does not overtake those who already wait.
    #[test]
    fn places_go_to_whoever_waits_longest() {
        let pool = Pool::new(1);
        assert!(pool.take().unwrap().is_none());
        let order = Mutex::new(Vec::new());
        std::thread::scope(|s| {
            for n in 0..5 {
                let (pool, order) = (&pool, &order);
                s.spawn(move || {
                    assert!(pool.take().unwrap().is_none());
                    order.lock().unwrap().push(n);
                    pool.give_back(None);
                });
                while pool.now().waiting.len() <= n {
                    std::thread::yield_now();
                }
            }
            pool.give_back(None);
        });
        assert_eq!(order.into_inner().unwrap(), [0, 1, 2, 3, 4]);
        assert_eq!(pool.now().open, 0);
    }
    #[test]
    fn a_place_given_to_someone_who_left_goes_to_the_next() {
        let pool = Pool::new(1);
        assert!(pool.take().unwrap().is_none());
        drop({
            let (tell, told) = channel();
            pool.now().waiting.push_back(tell);
            told
        });
        pool.give_back(None);
        assert_eq!(pool.now().open, 0);
        assert!(pool.take().unwrap().is_none());
    }
}
