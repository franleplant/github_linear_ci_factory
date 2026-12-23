//! Writes everything in the database to files, and reads it back into an empty one (ADM-10).
//!
//! All of it is read in one transaction, so it is the state at one moment, and servers go on
//! meanwhile. The files are what Postgres's own `COPY … (FORMAT BINARY)` writes, compressed.

use crate::{PgStore, unavailable};
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use kernel::log::LogRecord;
use kernel::store::{Store, StoreError};
use postgres::{IsolationLevel, NoTls};
use std::fs::File;
use std::io;
use std::path::Path;

/// Each file with what is in it, and where that goes.
const TABLES: [(&str, &str, &str); 3] = [
    ("realm.gz", "select id, version from realm", "realm (id, version)"),
    ("pair.gz", "select realm, key, value from pair", "pair (realm, key, value)"),
    ("log.gz", "select realm, seq, record from log order by realm, seq", "log (realm, seq, record)"),
];
pub const FILES: [&str; 3] = [TABLES[0].0, TABLES[1].0, TABLES[2].0];

fn disk(e: io::Error) -> StoreError {
    // The driver reports its own errors this way while copying.
    match e.get_ref().and_then(|e| e.downcast_ref::<postgres::Error>()) {
        Some(e) => StoreError::Unavailable(crate::why(e)),
        None => StoreError::Unavailable(e.to_string()),
    }
}

/// How far the log of one organization goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct End {
    pub realm: String,
    pub seq: u64,
    pub hash: String,
}

impl PgStore {
    /// Writes to `folder`, and says how far each organization's log goes in what was written.
    pub fn save(&self, folder: &Path) -> Result<Vec<End>, StoreError> {
        let mut client = self.config.connect(NoTls).map_err(unavailable)?;
        let mut tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .map_err(unavailable)?;
        let sql = "select distinct on (realm) realm, record::text from log order by realm, seq desc";
        let mut ends = Vec::new();
        for row in tx.query(sql, &[]).map_err(unavailable)? {
            let last: LogRecord =
                serde_json::from_str(row.get(1)).map_err(|e| StoreError::Unavailable(e.to_string()))?;
            ends.push(End { realm: row.get(0), seq: last.seq, hash: last.hash });
        }
        for (name, what, _) in TABLES {
            let mut from = tx.copy_out(&format!("copy ({what}) to stdout (format binary)")).map_err(unavailable)?;
            let mut to = GzEncoder::new(File::create(folder.join(name)).map_err(disk)?, Compression::fast());
            io::copy(&mut from, &mut to).map_err(disk)?;
            to.finish().and_then(|f| f.sync_all()).map_err(disk)?;
        }
        Ok(ends)
    }

    /// Whether nobody has used this database yet.
    pub fn is_empty(&self) -> Result<bool, StoreError> {
        self.with(&self.writes, |c, _, _| {
            let row = c.query_one("select not exists (select 1 from realm) and not exists (select 1 from log)", &[]);
            Ok(row.map_err(unavailable)?.get(0))
        })
    }

    /// Reads back what [`PgStore::save`] wrote, all of it or nothing. The database has to be empty.
    pub fn load(&self, folder: &Path) -> Result<(), StoreError> {
        let mut client = self.config.connect(NoTls).map_err(unavailable)?;
        let mut tx = client.transaction().map_err(unavailable)?;
        for (name, _, to) in TABLES {
            let mut from = GzDecoder::new(File::open(folder.join(name)).map_err(disk)?);
            let mut to = tx.copy_in(&format!("copy {to} from stdin (format binary)")).map_err(unavailable)?;
            io::copy(&mut from, &mut to).map_err(disk)?;
            to.finish().map_err(unavailable)?;
        }
        tx.commit().map_err(unavailable)?;
        // Without this, Postgres does not know yet how much there is, and plans badly.
        client.batch_execute("analyze").map_err(unavailable)
    }

    /// Reads every log from the start. Gives where each ends, or says which was altered and where.
    pub fn verify(&self) -> Result<Vec<End>, StoreError> {
        const STRETCH: usize = 5000;
        let mut ends = Vec::new();
        for realm in self.realms()? {
            let mut end = End { realm: realm.clone(), seq: 0, hash: String::new() };
            loop {
                let mut records = Vec::new();
                self.read(&realm, &mut |s| {
                    records = s.log(end.seq, STRETCH)?;
                    Ok(())
                })?;
                for r in &records {
                    let sound =
                        r.seq == end.seq + 1 && r.previous == end.hash && r.compute_hash().is_ok_and(|h| h == r.hash);
                    if !sound {
                        return Err(StoreError::Unavailable(format!(
                            "the history of {realm} was altered at position {}",
                            end.seq + 1
                        )));
                    }
                    (end.seq, end.hash) = (r.seq, r.hash.clone());
                }
                if records.len() < STRETCH {
                    break;
                }
            }
            ends.push(end);
        }
        Ok(ends)
    }
}
