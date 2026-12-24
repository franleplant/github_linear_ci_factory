//! People write, change and close tickets in teams that not everyone can read, and lose and get
//! back access, while two servers read the log into one index, and the store and the index fail.
//! A model says what everyone finds (NAV-5, G8).

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world;
use ::find::index::{Entry, Hit, InMemory, Index, Unavailable, Wanted};
use files::store::Files;
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub found: usize,
    /// It would have been found by someone who can read it.
    pub hidden: usize,
    /// The index named something that was no longer so.
    pub old: usize,
    pub failed: u64,
}

const REALM: &str = "find";
const WORDS: [&str; 6] = ["lamp", "lamps", "door", "till", "Café", "retryLimit"];
/// What people look for, and which of the words above it finds.
const SOUGHT: [(&str, &[&str]); 6] = [
    ("lamp", &["lamp", "lamps"]),
    ("lamps", &["lamps"]),
    ("cafe", &["Café"]),
    ("limit", &["retryLimit"]),
    ("retryl", &["retryLimit"]),
    ("do", &["door"]),
];

/// Fails one time in six: before anything was done, or after all of it was.
struct Faulty {
    index: InMemory,
    rng: Mutex<Rng>,
    failed: AtomicU64,
}
impl Faulty {
    fn fails(&self) -> Option<bool> {
        #[allow(clippy::unwrap_used)]
        let mut rng = self.rng.lock().unwrap();
        rng.one_in(6).then(|| {
            self.failed.fetch_add(1, Ordering::Relaxed);
            rng.one_in(2)
        })
    }
}
impl Index for Faulty {
    fn read_to(&self, realm: &str) -> Result<u64, Unavailable> {
        self.index.read_to(realm)
    }
    fn write(&self, realm: &str, from: u64, to: u64, put: &[Entry], gone: &[String]) -> Result<bool, Unavailable> {
        let fails = self.fails();
        if fails == Some(true) {
            return Err(Unavailable("before".into()));
        }
        let done = self.index.write(realm, from, to, put, gone);
        if fails.is_some() { Err(Unavailable("after".into())) } else { done }
    }
    fn find(&self, realm: &str, w: &Wanted, after: Option<&Hit>, limit: usize) -> Result<Vec<Hit>, Unavailable> {
        self.index.find(realm, w, after, limit)
    }
}

struct T {
    subject: String,
    id: String,
    title: BTreeSet<&'static str>,
    private: bool,
    open: bool,
}

pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let mut tally = Tally::default();
    let store = Arc::new(FaultyStore::new(seed, 6));
    let index =
        Arc::new(Faulty { index: InMemory::default(), rng: Mutex::new(Rng(seed + 1)), failed: AtomicU64::new(0) });
    let engine = || {
        app::engine(Arc::<FaultyStore>::clone(&store), Files::memory())
            .with(::find::Indexed(Arc::<Faulty>::clone(&index)))
    };
    let servers: [Engine; 2] = [engine(), engine()];
    let mut asked = 0;
    let mut ask = |rng: &mut Rng, who: &Actor, op: &str, input: Value| {
        asked += 1;
        match world::insist(&servers[rng.below(2)], REALM, who, op, input, &format!("k{asked}"), 10) {
            Ok(r) => r.output,
            Err(e) => panic!("seed {seed}: {op}: {e:?}"),
        }
    };
    let boss = Actor::member(&world::found(&servers[0], REALM).owner, "web");
    let ada = ask(&mut rng, &boss, "access.add_member", json!({ "name": "Ada", "kind": "person" }));
    let ada = Actor::member(ada["id"].as_str().unwrap_or_default(), "web");
    ask(&mut rng, &boss, "access.create_team", json!({ "name": "H", "handle": "h", "visibility": "private" }));
    let (mut all, mut ada_reads): (Vec<T>, bool) = (vec![], false);

    for step in 0..steps {
        let title: BTreeSet<&str> = (0..1 + rng.below(2)).map(|_| WORDS[rng.below(WORDS.len())]).collect();
        let text = title.iter().copied().collect::<Vec<_>>().join(" ");
        let some = rng.below(all.len().max(1));
        match rng.below(7) {
            5 if !all.is_empty() => {
                // To where other people can or cannot read it.
                let t = &mut all[some];
                t.private = !t.private;
                let team = if t.private { "h" } else { "core" };
                ask(&mut rng, &boss, "tickets.move", json!({ "ticket": t.id, "team": team }));
            }
            0 | 1 if all.len() < 12 => {
                let private = rng.one_in(2);
                let team = if private { "h" } else { "core" };
                let t = ask(&mut rng, &boss, "tickets.create", json!({ "team": team, "title": text }));
                let id = t["id"].as_str().unwrap_or_default().to_owned();
                all.push(T { subject: format!("ticket:{id}"), id, title, private, open: true });
            }
            2 if !all.is_empty() => {
                ask(&mut rng, &boss, "tickets.update", json!({ "ticket": all[some].id, "title": text }));
                all[some].title = title;
            }
            3 if !all.is_empty() => {
                let t = &mut all[some];
                let op = if t.open { "tickets.cancel" } else { "tickets.reopen" };
                let mut input = json!({ "ticket": t.id });
                if t.open {
                    input["reason"] = json!("So");
                }
                ask(&mut rng, &boss, op, input);
                t.open = !t.open;
            }
            4 => {
                ada_reads = !ada_reads;
                let level = if ada_reads { "read" } else { "none" };
                ask(
                    &mut rng,
                    &boss,
                    "access.give",
                    json!({ "place": "team:h", "to": { "member": ada.member }, "level": level }),
                );
            }
            _ => {}
        }
        // Reading may stop anywhere, and sometimes it catches up.
        let caught_up = rng.one_in(2);
        let mut quiet = 0;
        for _ in 0..if caught_up { usize::MAX } else { rng.below(3) } {
            match ::find::follow::work(&servers[rng.below(2)], REALM, 10) {
                Ok(false) => quiet += 1,
                Ok(true) | Err(Fault::Store(_)) => quiet = 0,
                Err(e) => panic!("seed {seed}: {e:?}"),
            }
            if quiet == 2 {
                break;
            }
        }
        for (who, reads) in [(&boss, true), (&ada, ada_reads)] {
            let (text, finds) = SOUGHT[rng.below(SOUGHT.len())];
            let open = [None, Some(true), Some(false)][rng.below(3)];
            let (mut found, mut after) = (vec![], Value::Null);
            loop {
                let input = json!({ "text": text, "kinds": ["ticket"], "open": open, "limit": 3, "after": after });
                let page = ask(&mut rng, who, "search.find", input);
                found.extend(page["items"].as_array().cloned().unwrap_or_default());
                after = page["next"].clone();
                if after.is_null() {
                    break;
                }
            }
            let fits = |t: &&T| t.title.iter().any(|w| finds.contains(w)) && open.is_none_or(|o| o == t.open);
            let should: BTreeSet<&str> =
                all.iter().filter(fits).filter(|t| reads || !t.private).map(|t| t.subject.as_str()).collect();
            let got: BTreeSet<&str> = found.iter().filter_map(|f| f["subject"].as_str()).collect();
            assert_eq!(got.len(), found.len(), "seed {seed}, step {step}: found twice");
            for f in &found {
                let t = all.iter().find(|t| f["subject"] == t.subject.as_str());
                let shown = t.is_some_and(|t| {
                    (reads || !t.private) && f["title"] == t.title.iter().copied().collect::<Vec<_>>().join(" ")
                });
                assert!(shown, "seed {seed}, step {step}: {f} was shown to {}", who.member);
            }
            if caught_up {
                assert_eq!(got, should, "seed {seed}, step {step}: {text} by {}", who.member);
                tally.found += got.len();
                tally.hidden += all.iter().filter(fits).filter(|t| !reads && t.private).count();
            } else {
                tally.old += got.symmetric_difference(&should).count();
            }
        }
    }
    tally.failed = index.failed.load(Ordering::Relaxed);
    tally
}
