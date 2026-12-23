//! Losing the machine with the database, in the recommended installation: a second Postgres that
//! has every commit before anyone is told of it, and servers that know both addresses (QUAL-5).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use files::store::Files;
use kernel::store::Store;
use kernel::{Actor, Fault, Request};
use serde_json::json;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use store_pg::PgStore;

/// One of Postgres's own programs, which refuse to run as root.
fn postgres(program: &str) -> Command {
    let bin = PathBuf::from(std::env::var("POSTGRES_BIN").expect("run this through scripts/with-postgres.sh"));
    let root = Command::new("id").arg("-u").output().unwrap().stdout == b"0\n";
    let mut c = if root {
        let mut c = Command::new("setpriv");
        c.args(["--reuid=postgres", "--regid=postgres", "--clear-groups"]).arg(bin.join(program));
        c
    } else {
        Command::new(bin.join(program))
    };
    c.current_dir("/").stdout(Stdio::null()).stderr(Stdio::null());
    c
}
fn must(c: &mut Command) {
    assert!(c.status().unwrap().success(), "{c:?}");
}

struct Machine {
    data: PathBuf,
    port: u16,
}
impl Machine {
    fn start(&self, settings: &str) {
        let how = format!("-p {} -k {} -c listen_addresses=127.0.0.1 {settings}", self.port, self.data.display());
        must(postgres("pg_ctl").args(["-w", "-l", "/dev/null", "-o", &how, "start", "-D"]).arg(&self.data));
    }
    fn first_process(&self) -> String {
        let all = std::fs::read_to_string(self.data.join("postmaster.pid")).unwrap();
        all.lines().next().unwrap().to_owned()
    }
    /// Stops or continues what receives commits from the other machine.
    fn receiving(&self, signal: &str) {
        must(Command::new("pkill").args([signal, "-f", "walreceiver", "-P", &self.first_process()]));
    }
    /// Every process at once and without a word, and then its disk.
    fn lose(&self) {
        let first = self.first_process();
        let children = Command::new("pgrep").args(["-P", &first]).output().unwrap();
        let children = String::from_utf8(children.stdout).unwrap();
        must(Command::new("kill").arg("-9").arg(&first).args(children.lines()));
        std::fs::remove_dir_all(&self.data).unwrap();
    }
}
impl Drop for Machine {
    fn drop(&mut self) {
        let _ = postgres("pg_ctl").args(["-m", "immediate", "stop", "-D"]).arg(&self.data).status();
        let _ = std::fs::remove_dir_all(&self.data);
    }
}

fn two_machines(at: &Path) -> [Machine; 2] {
    let from = 20_000 + u16::try_from(std::process::id() % 9000).unwrap();
    let [a, b] = [0, 1].map(|n| Machine { data: at.join(format!("{n}")), port: from + n });
    must(postgres("initdb").args(["-U", "plumbline", "-A", "trust", "-D"]).arg(&a.data));
    // Any other machine has to have each commit on disk before it counts.
    a.start("-c synchronous_standby_names='*' -c synchronous_commit=local");
    let port = a.port.to_string();
    must(
        postgres("pg_basebackup")
            .args(["-h", "127.0.0.1", "-p", &port, "-U", "plumbline", "-R", "-X", "stream", "-D"])
            .arg(&b.data),
    );
    // Once it has taken over it is alone. Putting a third in its place is up to whoever operates it.
    b.start("-c synchronous_standby_names=''");
    let mut c = postgres::Client::connect(
        &format!("host=127.0.0.1 port={port} user=plumbline dbname=postgres"),
        postgres::NoTls,
    )
    .unwrap();
    while c
        .query_one("select count(*) from pg_stat_replication where sync_state = 'sync'", &[])
        .unwrap()
        .get::<_, i64>(0)
        == 0
    {
        std::thread::sleep(Duration::from_millis(50));
    }
    c.batch_execute("alter system set synchronous_commit = on").unwrap();
    [a, b]
}

#[test]
fn nothing_shown_as_saved_is_lost_with_a_machine() {
    // Not in TMPDIR, which the postgres user may not be able to enter.
    let at = PathBuf::from(format!("/tmp/plumbline-loss-{}", std::process::id()));
    std::fs::create_dir_all(&at).unwrap();
    must(Command::new("chmod").arg("777").arg(&at));
    let [first, second] = two_machines(&at);
    let url = format!(
        "host=127.0.0.1,127.0.0.1 port={},{} user=plumbline dbname=postgres target_session_attrs=read-write \
         options='-c synchronous_commit=on'",
        first.port, second.port
    );
    let servers = [0; 2].map(|_| app::engine(Arc::new(PgStore::open(&url).unwrap()), Files::memory()));
    let world = sim::world::found(&servers[0], "acme");

    let (stop, saved) = (AtomicBool::new(false), Mutex::new(BTreeSet::new()));
    let (failures, start) = (AtomicUsize::new(0), Instant::now());
    let ms = || u64::try_from(start.elapsed().as_millis()).unwrap();
    // When each answer came, to see for how long there was none.
    let (answers, lost_at) = (Mutex::new(Vec::new()), AtomicU64::new(0));
    std::thread::scope(|s| {
        for w in 0..8 {
            let (engine, world, stop, saved, failures, answers) =
                (&servers[w % 2], &world, &stop, &saved, &failures, &answers);
            s.spawn(move || {
                for n in 0.. {
                    let title = format!("{w} {n}");
                    // The same request with the same key until there is an answer, as every client does.
                    let id = loop {
                        let r = Request {
                            actor: Actor::member(&world.owner, "api"),
                            op: "tickets.create".into(),
                            input: json!({ "team": world.team, "title": title }),
                            key: Some(title.clone()),
                            expect: None,
                            preview: false,
                        };
                        match engine.run("acme", r, 1000) {
                            Ok(r) => break r.output["id"].as_str().unwrap().to_owned(),
                            Err(Fault::Store(_)) => {
                                failures.fetch_add(1, Ordering::SeqCst);
                                std::thread::sleep(Duration::from_millis(50));
                            }
                            Err(e) => panic!("{e:?}"),
                        }
                    };
                    saved.lock().unwrap().insert((title, id));
                    answers.lock().unwrap().push(ms());
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                }
            });
        }
        std::thread::sleep(Duration::from_secs(2));
        lost_at.store(ms(), Ordering::SeqCst);
        // The other machine falls behind just before. What it has not got yet must not have been
        // answered: without waiting for it, this is where commits would be lost.
        second.receiving("-STOP");
        std::thread::sleep(Duration::from_millis(300));
        first.lose();
        // What waits in its connection is lost as well, as it would be on the way between machines.
        second.receiving("-TERM");
        second.receiving("-CONT");
        must(postgres("pg_ctl").args(["-w", "promote", "-D"]).arg(&second.data));
        std::thread::sleep(Duration::from_secs(3));
        stop.store(true, Ordering::SeqCst);
    });

    let (saved, lost_at) = (saved.into_inner().unwrap(), lost_at.into_inner());
    let mut answers = answers.into_inner().unwrap();
    answers.sort_unstable();
    let before = answers.iter().filter(|t| **t < lost_at).count();
    let gap = answers.windows(2).map(|w| w[1] - w[0]).max().unwrap();
    println!(
        "{before} saved before the loss and {} after it, {} requests repeated, none answered for {gap} ms",
        answers.len() - before,
        failures.load(Ordering::SeqCst)
    );
    assert!(before > 100 && answers.len() - before > 100);

    // A server that was not there before, so that nothing comes from memory.
    let store = Arc::new(PgStore::open(&url).unwrap());
    store.verify().unwrap();
    let engine = app::engine(store.clone(), Files::memory());
    let boss = Actor::member(&world.owner, "api");
    let all: Vec<tickets::model::Ticket> = engine
        .look("acme", boss, 1000, |v| Ok(v.list::<tickets::model::Ticket>(&(), None, usize::MAX)?.items))
        .unwrap()
        .0;
    let found: BTreeSet<(String, String)> = all.iter().map(|t| (t.title.clone(), t.id.clone())).collect();
    assert_eq!(found, saved, "what was answered and what is there differ");
    assert_eq!(all.len(), saved.len(), "something was done twice");
    assert!(store.realms().unwrap().contains(&"acme".to_owned()));
}
