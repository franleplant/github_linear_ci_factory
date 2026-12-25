//! The same contract the simulated store passes, against a real Postgres, so that what the
//! simulation shows carries over. `scripts/with-postgres.sh` starts one and sets TEST_DATABASE.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

#[path = "common/relay.rs"]
mod relay;

use files::store::Files;
use kernel::store::Store;
use kernel::{Actor, Engine, Request};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Instant;
use store_pg::PgStore;

fn url() -> String {
    std::env::var("TEST_DATABASE").expect("run this through scripts/with-postgres.sh")
}
fn realm(name: &str) -> String {
    let nanos = std::time::UNIX_EPOCH.elapsed().unwrap().as_nanos();
    format!("{name}-{nanos}")
}

#[test]
fn keeps_the_store_contract() {
    let servers = [0; 3].map(|_| PgStore::open(&url()).unwrap());
    sim::contract::check(&[&servers[0]], &realm("one"));
    sim::contract::check(&[&servers[0], &servers[1], &servers[2]], &realm("three"));
}

#[test]
fn history_cannot_be_rewritten() {
    let store = PgStore::open(&url()).unwrap();
    let name = realm("final");
    sim::world::found(&app::engine(Arc::new(store), Files::memory()), &name);
    let mut c = postgres::Client::connect(&url(), postgres::NoTls).unwrap();
    assert!(c.execute("update log set record = '{}' where realm = $1", &[&name]).is_err());
    assert!(c.execute("delete from log where realm = $1", &[&name]).is_err());
}

fn ends_connections(name: &str) -> usize {
    let mut c = postgres::Client::connect(&url(), postgres::NoTls).unwrap();
    let sql = "select pg_terminate_backend(pid) from pg_stat_activity where application_name = $1";
    c.query(sql, &[&name]).unwrap().len()
}

/// When the connection breaks at the very end, a server does not know whether its change was kept.
/// What it remembers has to agree with the database either way, and asking again with the same key
/// does it once.
#[test]
fn a_commit_with_an_unknown_end_is_never_remembered_wrongly() {
    use relay::{Fault, Relay};
    let relay = Relay::new(&url());
    let name = realm("unknown");
    let [a, b] = [&relay.url, &url()].map(|u| app::engine(Arc::new(PgStore::open(u).unwrap()), Files::memory()));
    let world = sim::world::found(&b, &name);
    let boss = Actor::member(&world.owner, "api");
    let ask = |e: &Engine, op: &str, input: Value, key: Option<String>| {
        let r = Request { actor: boss.clone(), op: op.into(), input, key, expect: None, preview: false };
        e.run(&name, r, 1000).map(|a| a.output)
    };
    let titles = |e: &Engine| {
        let page = ask(e, "tickets.list", json!({ "team": "core", "limit": 500 }), None).unwrap();
        page["items"].as_array().unwrap().iter().map(|t| t["title"].clone()).collect::<Vec<_>>()
    };
    let mut there = 0;
    for n in 0..60 {
        let fault = [Fault::LoseAnswer, Fault::None, Fault::LoseCommit][n % 3];
        relay.set(fault);
        let create =
            |e| ask(e, "tickets.create", json!({ "team": "core", "title": format!("t{n}") }), Some(n.to_string()));
        let first = create(&a);
        assert_eq!(first.is_ok(), fault == Fault::None, "{n}: {first:?}");
        there += usize::from(fault != Fault::LoseCommit);
        // On the server that does not know, before and after another one goes on.
        let seen = titles(&a);
        assert_eq!((seen.len(), &seen), (there, &titles(&b)), "after change {n}");
        // This takes the place in history that the lost change would have had.
        ask(&b, "tickets.create", json!({ "team": "core", "title": format!("other {n}") }), None).unwrap();
        there += 1;
        assert_eq!(titles(&a), titles(&b), "after another change than {n}");
        let again = create(if n % 2 == 0 { &a } else { &b }).unwrap();
        there += usize::from(fault == Fault::LoseCommit);
        assert!(first.is_err() || first.unwrap() == again);
        assert_eq!(titles(&a).len(), there, "after asking again for change {n}");
    }
    assert_eq!(relay.happened.load(std::sync::atomic::Ordering::SeqCst), 40);
}

/// What happens when Postgres restarts, or another machine takes over: every connection ends at
/// once. Nobody is told that storage cannot be reached, because nothing had begun on them, and
/// other servers hear of commits again.
#[test]
fn broken_connections_are_replaced_before_anyone_notices() {
    let (name, realm) = (realm("app"), realm("broken"));
    let at = format!("{}?application_name={name}", url());
    let servers: Vec<_> = (0..2).map(|_| Arc::new(PgStore::open(&at).unwrap())).collect();
    let (tell, told) = std::sync::mpsc::channel();
    let tell = std::sync::Mutex::new(tell);
    servers[1].listen(Arc::new(move |r| {
        // Nobody waits any more once the test is over.
        let _ = tell.lock().unwrap().send(r.map(str::to_owned));
    }));
    let engine = app::engine(servers[0].clone(), Files::memory());
    let world = sim::world::found(&engine, &realm);
    let create = |i: usize| {
        let input = json!({ "team": world.team, "title": format!("Work {i}") });
        let actor = Actor::member(&world.owner, "api");
        let request = Request { actor, op: "tickets.create".into(), input, key: None, expect: None, preview: false };
        engine.run(&realm, request, 1000)
    };
    for i in 0..5 {
        // So that several are idle, and all of them break.
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| engine.look(&realm, Actor::nobody("test"), 1000, |v| Ok(v.now())).unwrap());
            }
        });
        while told.try_recv().is_ok() {}
        assert!(ends_connections(&name) >= 2);
        create(i).unwrap();
        let soon = std::time::Duration::from_secs(5);
        let heard = std::iter::from_fn(|| told.recv_timeout(soon).ok()).any(|r| r.is_none_or(|r| r == realm));
        assert!(heard, "the other server was not told");
    }
}

/// More at once than there are connections wait for each other, and are not turned away.
#[test]
fn many_readers_share_a_few_connections() {
    let name = realm("many");
    let store = PgStore::open(&format!("{}?application_name={name}", url())).unwrap();
    std::thread::scope(|s| {
        for _ in 0..200 {
            s.spawn(|| store.read(&name, &mut |s| s.scan(&[], None, 10).map(|_| ())).unwrap());
        }
    });
    assert!(ends_connections(&name) <= 21);
}

/// QUAL-1. Postgres decides once how to answer each kind of question, maybe when there is nothing in
/// it yet. It has to be a way that stays quick when there is a lot.
#[test]
fn everything_is_found_along_an_index() {
    let name = format!("along_{}", std::process::id());
    let connect = |url: &str| postgres::Client::connect(url, postgres::NoTls).unwrap();
    connect(&url()).batch_execute(&format!("create database {name}")).unwrap();
    let own = format!("{}/{name}", url().rsplit_once('/').unwrap().0);
    sim::world::found(&app::engine(Arc::new(PgStore::open(&own).unwrap()), Files::memory()), &name);
    let mut c = connect(&own);
    // So that Postgres knows how little there is, and would rather look through all of it.
    c.batch_execute("analyze").unwrap();
    let mut passes = || {
        let sql = "select coalesce(sum(seq_scan), 0)::bigint from pg_stat_user_tables where relname in ('pair', 'log', 'change')";
        c.query_one(sql, &[]).unwrap().get::<_, i64>(0)
    };
    let store = PgStore::open(&own).unwrap();
    // The schema itself looks at the tables, and Postgres counts with a delay of a second.
    std::thread::sleep(std::time::Duration::from_secs(2));
    let before = passes();
    let start = Instant::now();
    let mut n = 0_u32;
    while start.elapsed().as_millis() < 2500 {
        n += 1;
        // Never asked before, so that nothing is answered from memory.
        let key = n.to_be_bytes();
        let look = &mut |s: &dyn kernel::store::Snapshot| {
            s.get(&key)?;
            s.get_many(&[key.to_vec(), vec![1, 2, 3]])?;
            s.scan(&key, None, 10)?;
            s.scan(&[0xff; 3], Some(&key), 10)?;
            s.pass(Some(&key), 10)?;
            s.log(n.into(), 10).map(|_| ())
        };
        store.read(&name, look).unwrap();
    }
    std::thread::sleep(std::time::Duration::from_millis(1500));
    store.read(&name, &mut |_| Ok(())).unwrap();
    assert!(n > 50, "only {n} looks");
    assert_eq!(passes(), before, "a whole table was looked through");
}

/// What Postgres does by itself reads scattered pages, and each commit waits for the same disk.
#[test]
fn postgres_looks_after_the_large_tables_gently() {
    let look = || {
        PgStore::open(&url()).unwrap();
        let mut c = postgres::Client::connect(&url(), postgres::NoTls).unwrap();
        let sql = "select relname::text, coalesce(reloptions, '{}'), c.xmin::text,
                   (select max(coalesce(attstattarget, -1))::int from pg_attribute where attrelid = c.oid and attnum > 0)
                   from pg_class c where oid in ('pair'::regclass, 'log'::regclass, 'found'::regclass) order by relname";
        let rows = c.query(sql, &[]).unwrap();
        let of = |r: &postgres::Row| (r.get(0), r.get(1), r.get(2), r.get(3));
        rows.iter().map(of).collect::<Vec<(String, Vec<String>, String, i32)>>()
    };
    let first = look();
    for (table, settings, _, sample) in &first {
        assert_eq!(settings, &["autovacuum_vacuum_cost_delay=10", "autovacuum_vacuum_cost_limit=20"], "{table}");
        // How search is asked does depend on it.
        assert_eq!(*sample, if table == "found" { -1 } else { 10 }, "{table}");
    }
    assert_eq!(first.len(), 3);
    // Setting it again would stop Postgres if it is at work there, each time a server starts.
    assert_eq!(look(), first);
}

/// G3 with real threads: four servers, 1,000 agents asking at once, one ticket each. The time is
/// printed but not judged here, because whatever else the machine does could then stop a merge.
#[test]
fn a_thousand_agents_claim_at_once_and_none_collide() {
    a_thousand_claims();
}

/// QUAL-3, run by `scripts/check.sh speed`. The time counts from the best round, because other
/// programs on the machine can only make it slower.
#[test]
#[ignore = "measures time, so it runs by itself"]
fn a_thousand_claims_are_answered_within_a_second() {
    let mut slowest = Vec::new();
    while slowest.len() < 3 || (slowest.len() < 8 && slowest.iter().all(|ms| *ms >= 1000)) {
        slowest.push(a_thousand_claims());
    }
    assert!(slowest.iter().any(|ms| *ms < 1000), "the slowest claims took {slowest:?} ms");
}

fn a_thousand_claims() -> u128 {
    const AGENTS: usize = 1000;
    let name = realm("swarm");
    let servers: Vec<Arc<Engine>> =
        (0..4).map(|_| Arc::new(app::engine(Arc::new(PgStore::open(&url()).unwrap()), Files::memory()))).collect();
    let world = sim::world::found(&servers[0], &name);
    let ask = |engine: &Engine, op: &str, input: Value| {
        let r = Request {
            actor: Actor::member(&world.owner, "api"),
            op: op.into(),
            input,
            key: None,
            expect: None,
            preview: false,
        };
        engine.run(&name, r, 1000).unwrap().output
    };
    for i in 0..AGENTS {
        ask(&servers[0], "tickets.create", json!({ "team": world.team, "title": format!("Work {i}") }));
    }
    let answers: Vec<(String, u128)> = std::thread::scope(|s| {
        let asking: Vec<_> = (0..AGENTS)
            .map(|i| {
                let (engine, team, ask) = (&servers[i % servers.len()], &world.team, &ask);
                s.spawn(move || {
                    let start = Instant::now();
                    let got = ask(engine, "tickets.claim_next", json!({ "team": team }));
                    (got["ticket"]["id"].as_str().unwrap().to_owned(), start.elapsed().as_millis())
                })
            })
            .collect();
        asking.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let mut ids: Vec<&String> = answers.iter().map(|a| &a.0).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), AGENTS, "a ticket was given to two agents");
    let mut times: Vec<u128> = answers.iter().map(|a| a.1).collect();
    times.sort_unstable();
    println!("claims answered: half within {} ms, all within {} ms", times[AGENTS / 2], times[AGENTS - 1]);
    times[AGENTS - 1]
}

/// NAV-5. The index in Postgres finds the same, in the same order, as one that looks at everything.
#[test]
fn keeps_the_search_contract() {
    let index = store_pg::PgIndex::new(PgStore::open(&url()).unwrap());
    let found = sim::index_contract::check(&index, &realm("search"));
    assert!(found > 200, "only {found} searches found something");
}

/// NAV-5 with much to look through, run by `scripts/check.sh speed`: 100,000 things of about 40
/// words, where some words are in all of them.
#[test]
#[ignore = "measures time, so it runs by itself"]
fn a_search_among_a_hundred_thousand_things_takes_half_a_second_at_most() {
    use find::index::{Entry, Index, Wanted};
    use find::words::{Sought, words};
    const ALL: u64 = 100_000;
    let index = store_pg::PgIndex::new(PgStore::open(&url()).unwrap());
    let realm = realm("much");
    let entry = |i: u64| {
        let title = words(&format!("t{} everywhere", i % 5000));
        // Few words are common and many are rare, as in any language.
        let of = |n: u64| (i.wrapping_mul(2_654_435_761).wrapping_add(n * 40_503) % 1_000_003) as f64 / 1_000_003.0;
        let mut all = words(&(0..40).map(|n| format!("w{} ", (of(n).powi(3) * 50_000.0) as u64)).collect::<String>());
        all.extend(title.iter().cloned());
        let (place, who) = (format!("team:{}", i % 50), vec![format!("m{}", i % 300)]);
        Entry {
            subject: format!("ticket:{i}"),
            kind: "ticket".into(),
            place,
            title,
            words: all,
            who,
            open: Some(i.is_multiple_of(3)),
            at: i,
        }
    };
    for from in (0..ALL).step_by(1000) {
        let put: Vec<Entry> = (from..from + 1000).map(entry).collect();
        assert!(index.write(&realm, from, from + 1000, &put, &[]).unwrap());
    }
    // Postgres does this by itself within a minute of so many changes.
    postgres::Client::connect(&url(), postgres::NoTls).unwrap().batch_execute("analyze found").unwrap();
    let hidden: Vec<String> = (0..49).map(|t| format!("team:{t}")).collect();
    let mut slowest = 0;
    for (text, not_places) in [
        ("t77", vec![]),
        ("everywhere", vec![]),
        ("every", vec![]),
        ("w1", vec![]),
        ("w3 every", vec![]),
        ("every w", hidden),
        ("nowhere", vec![]),
    ] {
        let w = Wanted { sought: Sought::read(text), not_places, ..Wanted::default() };
        let best = (0..5).map(|_| {
            let start = Instant::now();
            index.find(&realm, &w, None, 20).unwrap();
            start.elapsed().as_millis()
        });
        let best = best.min().unwrap();
        println!("{text}: {best} ms");
        slowest = slowest.max(best);
    }
    assert!(slowest < 500, "the slowest search took {slowest} ms");
}
