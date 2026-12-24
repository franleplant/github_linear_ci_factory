//! Deleting an organization (ACC-13): whatever happens around it and whenever servers and the
//! database fail, it is closed, open or gone for everyone alike.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods, clippy::disallowed_types)]

use access::account::model::{Account, Belongs, Listed};
use files::store::Files;
use kernel::op::{ACCOUNTS, RefusalCode};
use kernel::store::Store;
use kernel::{Actor, Engine, Fault, View};
use serde_json::{Value, json};
use sim::accounts;
use sim::faults::FaultyStore;
use sim::rng::Rng;
use sim::world::{ask, found, insist};
use std::sync::Arc;

const DAY: u64 = 86_400_000;
const ORGS: [&str; 2] = ["red", "blue"];

struct Site {
    engine: Engine,
    store: Arc<FaultyStore>,
    now: u64,
    key: u64,
}
impl Site {
    fn new(seed: u64, every: usize) -> Self {
        let store = Arc::new(FaultyStore::new(seed, every));
        let engine = app::engine(store.clone(), Files::memory());
        Site { engine, store, now: 100, key: 0 }
    }
    fn run(&mut self, realm: &str, who: &Actor, op: &str, input: Value) -> Result<Value, Fault> {
        self.now += 1;
        self.key += 1;
        insist(&self.engine, realm, who, op, input, &self.key.to_string(), self.now).map(|r| r.output)
    }
    /// Lets time pass, and everything that works by itself do so until nothing is left. What the
    /// database refused is tried again, as the server does.
    fn wait(&mut self, time: u64) {
        self.now += time;
        for _ in 0..200 {
            let mut busy = false;
            for realm in self.engine.realms().unwrap() {
                for name in ["accounts", "erasing"] {
                    let work = self.engine.registry().workers[name];
                    busy |= work(&self.engine, &realm, self.now).unwrap_or(true);
                }
            }
            if !busy {
                return;
            }
            // Longer than a worker keeps what it took.
            self.now += 61_000;
        }
        panic!("it never ends");
    }
    fn look<T>(&self, realm: &str, f: impl Fn(&View) -> Result<T, Fault>) -> T {
        self.engine.look(realm, Actor::nobody("system"), self.now, |v| v.as_system("a test", &f)).unwrap().0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Is {
    Open,
    Closed(u64),
    Gone,
}

fn why(r: Result<Value, Fault>) -> (RefusalCode, String) {
    match r {
        Err(Fault::Refused(r)) => (r.code, r.message),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_deleted_organization_stops_can_be_restored_and_is_erased() {
    let seeds = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(30);
    let (mut restored, mut erased) = (0, 0);
    for seed in 0..seeds {
        let mut s = Site::new(seed, 9);
        let mut rng = Rng(seed);
        let mut owners = Vec::new();
        for org in ORGS {
            let owner = found(&s.engine, org).owner;
            s.store.calm.store(true, std::sync::atomic::Ordering::Relaxed);
            accounts::account(&s.engine, org, "Owner", 10);
            s.store.calm.store(false, std::sync::atomic::Ordering::Relaxed);
            let owner = Actor { in_person: true, ..Actor::member(&owner, "web") };
            let ben = json!({ "name": "Ben", "kind": "person", "role": "admin" });
            let ben = s.run(org, &owner, "access.add_member", ben).unwrap()["id"].as_str().unwrap().to_owned();
            owners.push((owner, Actor { in_person: true, ..Actor::member(&ben, "web") }));
        }
        let person = Actor { in_person: true, ..Actor::member("account-of-owner", "web") };
        let mut is = [Is::Open; 2];
        let mut tickets = [0; 2];
        for step in 0..40 {
            let at = format!("seed {seed}, step {step}");
            let o = rng.below(2);
            let (org, (owner, ben)) = (ORGS[o], &owners[o]);
            match rng.below(6) {
                0 => {
                    let name = json!({ "name": "Org" });
                    assert!(s.run(org, ben, "access.delete_organization", name.clone()).is_err(), "{at}");
                    assert!(s.run(org, owner, "access.delete_organization", json!({ "name": "org" })).is_err());
                    let program = Actor { in_person: false, ..owner.clone() };
                    assert!(s.run(org, &program, "access.delete_organization", name.clone()).is_err(), "{at}");
                    let r = s.run(org, owner, "access.delete_organization", name);
                    assert_eq!(r.is_ok(), is[o] == Is::Open, "{at}: {r:?}");
                    if let Ok(r) = r {
                        is[o] = Is::Closed(r["restorable_until"].as_u64().unwrap());
                    }
                }
                1 => {
                    let r = s.run(ACCOUNTS, &person, "account.restore_organization", json!({ "org": org }));
                    s.wait(0);
                    if let Is::Closed(until) = is[o]
                        && s.now < until
                        && r.is_ok()
                    {
                        is[o] = Is::Open;
                        restored += 1;
                    }
                }
                2 => s.wait(DAY * rng.below(20) as u64),
                _ => {
                    let new = json!({ "team": "core", "title": "Something" });
                    let r = s.run(org, ben, "tickets.create", new);
                    tickets[o] += usize::from(r.is_ok());
                    assert_eq!(r.is_ok(), is[o] == Is::Open, "{at}: {r:?}");
                }
            }
            s.wait(0);
            for (o, org) in ORGS.iter().enumerate() {
                if let Is::Closed(until) = is[o]
                    && until <= s.now
                {
                    is[o] = Is::Gone;
                    erased += 1;
                }
                let (owner, ben) = &owners[o];
                let count = ask(&s.engine, org, ben, "tickets.list", json!({ "team": "core" }), None, s.now);
                let listed = s.look(ACCOUNTS, |v| v.get::<Listed>(&(*org).to_owned()));
                let mine = s.look(ACCOUNTS, |v| v.get::<Belongs>(&("account-of-owner".into(), (*org).to_owned())));
                match is[o] {
                    Is::Open => {
                        assert_eq!(
                            count.unwrap().output["items"].as_array().unwrap().len().min(25),
                            tickets[o].min(25),
                            "{at}"
                        );
                        assert_eq!(listed.unwrap().closing, None, "{at}");
                    }
                    Is::Closed(until) => {
                        // Neither an operation nor a look past them shows anything, to anyone.
                        let (code, words) = why(count.map(|r| r.output));
                        assert_eq!(code, RefusalCode::Forbidden);
                        assert!(words.contains("being deleted"), "{words}");
                        for who in [owner, ben, &Actor::nobody("web")] {
                            let level =
                                s.engine.look(org, who.clone(), s.now, |v| v.level(&kernel::Scope::team("core")));
                            assert_eq!(level.unwrap().0, kernel::Level::None, "{at}");
                        }
                        for kind in s.engine.registry().timers.keys() {
                            assert!(!s.engine.ring(org, kind, s.now + DAY).unwrap(), "{at}: {kind} went on");
                        }
                        assert_eq!(listed.unwrap().closing, Some(until), "{at}");
                    }
                    Is::Gone => {
                        assert!(!s.engine.realms().unwrap().contains(&(*org).to_owned()), "{at}");
                        s.store
                            .read(org, &mut |x| {
                                assert_eq!((x.scan(&[], None, 1)?.len(), x.log(0, 1)?.len()), (0, 0), "{at}");
                                Ok(())
                            })
                            .unwrap();
                        assert!(listed.is_none() && mine.is_none(), "{at}");
                    }
                }
            }
        }
        for (o, org) in ORGS.iter().enumerate() {
            if is[o] == Is::Gone {
                s.now += DAY;
                let again = json!({ "name": "Someone else's", "handle": org });
                let (_, words) = why(s.run(ACCOUNTS, &person, "account.create_organization", again));
                assert!(words.contains("deleted"), "{words}");
            }
        }
    }
    assert!(restored > 5 && erased > 5, "{restored} restored and {erased} erased");
}

/// ACC-13: the last owner hands the organization over or deletes it before they can go.
#[test]
fn the_last_owner_can_go_once_the_organization_is_deleted() {
    let mut s = Site::new(1, 0);
    let owner = Actor { in_person: true, ..Actor::member(&found(&s.engine, "red").owner, "web") };
    accounts::account(&s.engine, "red", "Owner", 10);
    let person = Actor { in_person: true, ..Actor::member("account-of-owner", "web") };
    let there = |s: &Site| s.look(ACCOUNTS, |v| v.get::<Account>(&"account-of-owner".to_owned())).is_some();

    s.run(ACCOUNTS, &person, "account.delete", json!({})).unwrap();
    s.wait(2000);
    let me = s.run(ACCOUNTS, &person, "account.me", json!({})).unwrap();
    assert_eq!(me["deletion"]["needs_owner"], json!(["red"]), "{me}");
    s.run("red", &owner, "access.delete_organization", json!({ "name": "Org" })).unwrap();
    assert!(there(&s));
    s.run(ACCOUNTS, &person, "account.delete", json!({})).unwrap();
    s.wait(2000);
    assert!(!there(&s));
}
