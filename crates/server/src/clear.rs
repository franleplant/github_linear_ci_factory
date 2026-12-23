//! Deletes contents from the file store once nothing needs them: what a deleted repository had, the
//! packs that were put together into larger ones, uploads that were discarded.
//!
//! No area says what it needs. Contents are named by 64 hexadecimal digits, and whatever has such a
//! name somewhere in a record of any organization stays. So an area that keeps files in a new way
//! cannot lose them because someone forgot to say so here.

use crate::now;
use files::store::Files;
use kernel::op::ACCOUNTS;
use kernel::{Actor, Engine, Fault, View};
use std::collections::BTreeSet;
use std::time::Duration;

const HOUR: u64 = 3_600_000;
/// One of the servers looks this often.
const EVERY: u64 = 24 * HOUR;
/// What was kept in this time stays, because the record that names it may be about to be written.
const YOUNG: u64 = 24 * HOUR;
/// How long after the first look comes the second. Something that moves from one organization to
/// another in the middle of the first is found by the second.
const BETWEEN: Duration = Duration::from_secs(3600);

/// Every name of contents in these bytes, and whatever else could be one.
fn names(bytes: &[u8], mut found: impl FnMut(&str)) {
    for run in bytes.split(|b| !matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        for name in run.windows(64) {
            found(std::str::from_utf8(name).unwrap_or_default());
        }
    }
}

/// What is in the store and in no record.
pub fn unused(engine: &Engine, files: &Files) -> Result<BTreeSet<String>, Fault> {
    let mut left = BTreeSet::new();
    files.each(|h| {
        left.insert(h.to_owned());
        Ok(())
    })?;
    for realm in engine.realms()? {
        if left.is_empty() {
            break;
        }
        engine.each_value(&realm, &mut |value| {
            names(value, |name| {
                left.remove(name);
            });
        })?;
    }
    Ok(left)
}

/// Deletes what nothing needed at two looks, with `wait` between them, and was last kept before
/// `than`. Gives how many that were.
pub fn clear(engine: &Engine, files: &Files, than: u64, wait: impl FnOnce()) -> Result<usize, Fault> {
    let first = unused(engine, files)?;
    if first.is_empty() {
        return Ok(0);
    }
    wait();
    let mut gone = 0;
    for h in unused(engine, files)?.intersection(&first) {
        gone += usize::from(files.remove_older(h, than)?);
    }
    Ok(gone)
}

/// Never returns.
pub(crate) fn keep(engine: &Engine) {
    loop {
        if let Err(e) = turn(engine) {
            eprintln!("clearing up files: {e:?}");
        }
        std::thread::sleep(Duration::from_secs(3600));
    }
}
fn turn(engine: &Engine) -> Result<(), Fault> {
    let begin = |tx: &mut kernel::Tx| Ok(files::begin_clearing(tx, EVERY)?.into());
    if engine.system(ACCOUNTS, "files.clear", now(), begin)?.output != true {
        return Ok(());
    }
    let read = |v: &View| Ok(v.service::<Files>()?.clone());
    let files = engine.look(ACCOUNTS, Actor::nobody("system"), now(), read)?.0;
    clear(engine, &files, now().saturating_sub(YOUNG), || std::thread::sleep(BETWEEN))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_name_is_found_wherever_it_is() {
        let (a, b) = ("ab".repeat(32), "01".repeat(32));
        let text = format!("{{\"hash\":\"{a}\",\"other\":[\"x:{b}.png\",\"{}\"]}}", "f".repeat(63));
        let mut all = vec![];
        super::names(text.as_bytes(), |n| all.push(n.to_owned()));
        assert_eq!(all, [a, b]);
    }
}
