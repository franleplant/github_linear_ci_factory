//! Which release of the server may use a database (ADM-10).
//!
//! An older server would drop what a newer one added to a record when it saves that record again.
//! So servers of different releases never work at the same time. Those of one release can come and
//! go as they like.

use crate::{impatient, why};
use kernel::store::StoreError;
use postgres::{Client, Config, NoTls};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

/// Such as `[1, 4, 0]`.
pub type Release = [i32; 3];

fn written(r: Release) -> String {
    format!("{}.{}.{}", r[0], r[1], r[2])
}
/// Reads `1.4.0`.
pub fn read(text: &str) -> Option<Release> {
    let parts: Vec<i32> = text.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    parts.try_into().ok()
}

/// What the connection is called that says that a server is there. It is gone when the server is.
const NAME: &str = "plumbline server ";
const LOOK: Duration = Duration::from_secs(1);

#[derive(Debug, PartialEq, Eq)]
enum Now {
    Go,
    /// Older servers are still working.
    Wait(usize),
}

/// That this server is working. Others can see it for as long as this is kept.
pub struct Present {
    _leave: Sender<()>,
}

/// Waits until no server of an older release is left, telling `waiting` how many there are. Refused
/// if the database was already used by a newer one. If a newer one takes over later in spite of
/// this, `replaced` is called.
// The threads decide nothing that a proof is about.
#[allow(clippy::disallowed_methods)]
pub fn enter(
    url: &str,
    release: Release,
    waiting: impl Fn(usize),
    replaced: impl Fn(String) + Send + 'static,
) -> Result<Present, StoreError> {
    let mut config: Config = url.parse().map_err(crate::unavailable)?;
    impatient(&mut config);
    config.application_name(&format!("{NAME}{}", written(release)));
    let mut client = config.connect(NoTls).map_err(crate::unavailable)?;
    let mut told = 0;
    while let Now::Wait(n) = look(&mut client, release)? {
        if n != told {
            waiting(n);
            told = n;
        }
        thread::sleep(LOOK);
    }
    let (leave, left) = channel::<()>();
    thread::spawn(move || {
        let mut client = Some(client);
        while left.recv_timeout(LOOK * 5) == Err(RecvTimeoutError::Timeout) {
            let Some(mut c) = client.take().or_else(|| config.connect(NoTls).ok()) else { continue };
            match newest(&mut c) {
                Ok(Some(n)) if n > release => return replaced(refusal(n, release)),
                Ok(_) => client = Some(c),
                Err(_) => {}
            }
        }
    });
    Ok(Present { _leave: leave })
}

fn refusal(newest: Release, release: Release) -> String {
    format!(
        "This is release {}, and the database was already used by release {}. Start that release or a newer one. \
         To go back, restore a backup made before the upgrade into an empty database.",
        written(release),
        written(newest)
    )
}
fn newest(c: &mut Client) -> Result<Option<Release>, postgres::Error> {
    let row = c.query_opt("select version from release order by version desc limit 1", &[])?;
    Ok(row.and_then(|r| <Release>::try_from(r.get::<_, Vec<i32>>(0)).ok()))
}

fn look(c: &mut Client, release: Release) -> Result<Now, StoreError> {
    let failed = |e: postgres::Error| StoreError::Unavailable(why(&e));
    let mut tx = c.transaction().map_err(failed)?;
    // One at a time, so that of two that start together one sees the other.
    tx.batch_execute("select pg_advisory_xact_lock(7203952)").map_err(failed)?;
    let row = tx.query_opt("select version from release order by version desc limit 1", &[]).map_err(failed)?;
    let used = row.and_then(|r| <Release>::try_from(r.get::<_, Vec<i32>>(0)).ok());
    let sql = "select application_name from pg_stat_activity
               where datname = current_database() and starts_with(application_name, $1)";
    let rows = tx.query(sql, &[&NAME]).map_err(failed)?;
    let there: Vec<Release> = rows.iter().filter_map(|r| read(r.get::<_, &str>(0).strip_prefix(NAME)?)).collect();
    if let Some(newer) = there.iter().copied().chain(used).max().filter(|n| *n > release) {
        return Err(StoreError::Unavailable(refusal(newer, release)));
    }
    let older = there.iter().filter(|r| **r < release).count();
    if older > 0 {
        return Ok(Now::Wait(older));
    }
    if used != Some(release) {
        let sql = "insert into release (version) values ($1) on conflict do nothing";
        tx.execute(sql, &[&release.to_vec()]).map_err(failed)?;
    }
    tx.commit().map_err(failed)?;
    Ok(Now::Go)
}
