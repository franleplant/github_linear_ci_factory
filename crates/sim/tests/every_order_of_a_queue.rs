//! Every order of events, up to a bound, on the shipped code of the merge queue (G1, G2, MQ-3 to
//! MQ-7, MQ-10, MQ-14, LIFE-2): pull requests come, get new commits, are taken out and put ahead, the
//! queue is paused, and checks pass, fail, fail by chance and take too long, at any moment.
//!
//! What is real: the engine, the timers, the branch and its rules, pull requests and the queue. What
//! is made up is the clock and what runs the checks. The queue does each thing in one commit, so there
//! is no moment in the middle of one at which a server could die or another could come in.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use files::store::Files;
use kernel::store::{Realm, Snapshot};
use kernel::{Actor, Engine, Fault};
use objects::{Oid, Source};
use serde_json::{Value, json};
use sim::every::{World, every, rows};
use sim::faults::FaultyStore;
use sim::world::{self, Pushing};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

const REALM: &str = "r";
const MINUTE: u64 = 60_000;
const START: u64 = 1_000_000_000_000;
/// Only a test that takes too long waits for longer.
const SOON: u64 = 20 * MINUTE;
const WIDE: usize = 4;
/// Every version is this many files of one digit each.
type Contents = [u8; WIDE];
/// How often a check is tried again.
const RETRIES: u8 = 1;
/// How often someone in line can be overtaken.
const OVERTAKES: u64 = 1;

/// A change: what its files say before and after, and after one more commit.
#[derive(Clone, Copy)]
struct Change {
    file: usize,
    says: u8,
    then: u8,
}
/// The truth, which the check finds out. A 9 is wrong wherever it is, and an 8 in one file does not go
/// together with an 8 in another.
fn good(c: Contents) -> bool {
    !c.contains(&9) && c.iter().filter(|n| **n == 8).count() < 2
}

struct Site {
    store: Arc<FaultyStore>,
    server: Engine,
    owner: Actor,
    repo: String,
    changes: Vec<Change>,
    /// What is in each commit, once someone looked.
    known: Mutex<BTreeMap<String, Contents>>,
    /// The second commit of each pull request, there to be pushed.
    next: Vec<Oid>,
}

/// How often what can happen does, in one history.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Left {
    /// A check fails although nothing is wrong.
    chances: u8,
    /// A test takes too long.
    slow: u8,
    pushes: u8,
    removals: u8,
    ahead: u8,
    pauses: u8,
    /// Someone queues again what left.
    again: u8,
}

#[derive(Clone)]
struct Going {
    site: Arc<Site>,
    realm: Arc<Realm>,
    now: u64,
    left: Left,
    pulls: Vec<Pull>,
    main: Contents,
    /// How often each version failed by chance, for the last entry in it.
    unlucky: BTreeMap<(Contents, String), u8>,
    paused: bool,
    runs: usize,
    turns: usize,
    broken: Option<String>,
}
#[derive(Clone, Debug, Default)]
struct Pull {
    id: u64,
    head: String,
    pushed: bool,
    /// It was asked for, and nobody took that back.
    entry: Option<String>,
    /// Someone took it out, or did what takes it out.
    may_leave: bool,
    asked: u8,
    /// Whose turn it was when it was queued, and whether someone put it ahead since.
    turn: usize,
    raised: bool,
    merged: bool,
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn is_open(entry: &Value) -> bool {
    entry["ended"].is_null()
}

impl Going {
    fn start(changes: &[Change], settings: Value, left: Left) -> Self {
        let store = Arc::new(FaultyStore::new(0, 0));
        let files = Files::memory();
        let server = app::engine(store.clone(), files.clone());
        let owner = Actor { in_person: true, ..Actor::member(&world::found(&server, REALM).owner, "web") };
        let ask = |op: &str, input: Value| world::ask(&server, REALM, &owner, op, input, None, START).unwrap().output;
        let repo = text(&ask("code.create", json!({ "name": "app" }))["id"]).to_owned();
        let push = |branch: &str, from: Option<Oid>, parent: Option<Oid>, c: Contents, at: u64| {
            let says = c.map(|n| n.to_string());
            let names = ["f0", "f1", "f2", "f3"];
            let files_: Vec<(&str, &str)> = names.iter().zip(&says).map(|(n, t)| (*n, t.as_str())).collect();
            let parents: Vec<Oid> = parent.into_iter().collect();
            let p = Pushing { repo: &repo, branch, from, parents: &parents, files: &files_ };
            world::push(&server, &files, REALM, &owner, &p, at).unwrap()
        };
        let tip = push("main", None, None, [0; WIDE], START);
        let rule = json!({ "pattern": "main", "queue": true, "approvals": 0, "checks": ["test"], "method": "squash" });
        let old = ask("code.rules", json!({ "repo": repo }))["rules"][0]["id"].clone();
        ask("code.set_rule", json!({ "repo": repo, "id": old, "rule": rule, "reason": "We agreed on it." }));
        let mut set = json!({ "repo": repo, "reason": "We agreed on it.", "retries": RETRIES, "test_minutes": 60 });
        set.as_object_mut().unwrap().extend(settings.as_object().unwrap().clone());
        ask("queue.set", set);
        let (mut pulls, mut next) = (vec![], vec![]);
        for (n, c) in changes.iter().enumerate() {
            let with = |says: u8| {
                let mut all = [0; WIDE];
                all[c.file] = says;
                all
            };
            let branch = format!("b{n}");
            let head = push(&branch, None, Some(tip), with(c.says), START + n as u64);
            // It is in the repository already, on a branch that nobody looks at.
            next.push(push(&format!("later{n}"), None, Some(head), with(c.then), START + 100 + n as u64));
            let made = ask("pulls.create", json!({ "repo": repo, "branch": branch, "title": "T", "description": "D" }));
            pulls.push(Pull { id: made["pull"]["id"].as_u64().unwrap(), head: head.to_string(), ..Pull::default() });
        }
        let now = START + 1000;
        for _ in 0..200 {
            for kind in server.timers_due(REALM, now).unwrap() {
                server.ring(REALM, kind, now).unwrap();
            }
        }
        let realm = store.inner().moment(REALM);
        let known = Mutex::default();
        let site = Arc::new(Site { store, server, owner, repo, changes: changes.to_vec(), known, next });
        Going {
            site,
            realm,
            now,
            left,
            pulls,
            main: [0; WIDE],
            unlucky: BTreeMap::new(),
            paused: false,
            runs: 0,
            turns: 0,
            broken: None,
        }
    }
    fn with(&self, name: impl Into<String>, change: impl FnOnce(&mut Self)) -> (String, Self) {
        let mut then = self.clone();
        change(&mut then);
        (name.into(), then)
    }
    /// Does something from here, and looks at what came of it. What it is for is noted before.
    fn then<T>(&self, note: impl FnOnce(&mut Self), f: impl FnOnce(&Site) -> T) -> (T, Self) {
        self.site.store.inner().go_back(REALM, self.realm.clone());
        let answer = f(&self.site);
        let mut then = Going { realm: self.site.store.inner().moment(REALM), ..self.clone() };
        note(&mut then);
        then.look(self);
        (answer, then)
    }
    fn say(&self, op: &str, input: Value, note: impl FnOnce(&mut Self)) -> Option<(Value, Self)> {
        let ask = |s: &Site| world::ask(&s.server, REALM, &s.owner, op, input.clone(), None, self.now);
        match self.then(note, ask) {
            (Ok(a), then) => Some((a.output, then)),
            (Err(Fault::Refused(_)), _) => None,
            (Err(f), _) => panic!("{op} {input}: {f:?}"),
        }
    }
    fn contents(&self, commit: &str) -> Contents {
        if let Some(c) = self.site.known.lock().unwrap().get(commit) {
            return *c;
        }
        self.site.store.inner().go_back(REALM, self.realm.clone());
        let (repo, id) = (self.site.repo.clone(), commit.parse::<Oid>().unwrap());
        let read = |v: &kernel::View| {
            let s = code::ops::find(v, &repo)?.reader(v)?;
            let all = s.tree(s.commit(id).unwrap().tree).unwrap();
            let one = |e: &objects::Entry| String::from_utf8(s.blob(e.id).unwrap().to_vec()).unwrap().parse().unwrap();
            Ok(all.iter().map(one).collect::<Vec<u8>>())
        };
        let all = self.site.server.look(REALM, self.site.owner.clone(), self.now, read).unwrap().0;
        let all: Contents = all.try_into().unwrap();
        self.site.known.lock().unwrap().insert(commit.into(), all);
        all
    }
    fn wrong_if(&mut self, bad: bool, what: impl FnOnce() -> String) {
        if bad && self.broken.is_none() {
            self.broken = Some(what());
        }
    }
    /// What the last event changed: where the branch went, and who left the line.
    fn look(&mut self, before: &Self) {
        let new = self.realm.log(before.realm.log_end(), usize::MAX).unwrap();
        let entries = rows(&self.realm, "queue_entry");
        let tests = rows(&self.realm, "queue_test");
        for e in new.iter().flat_map(|r| &r.events) {
            if e.kind != "branch.moved" || e.data["branch"] != "main" {
                continue;
            }
            let to = text(&e.data["to"]);
            self.wrong_if(before.paused && self.paused, || "It merges while it is paused".into());
            let mut now = self.main;
            let mut landed: Vec<&Value> = entries.iter().filter(|e| e["commit"] == to).collect();
            self.wrong_if(landed.is_empty(), || "The branch moved, and nothing merged".into());
            // An earlier group can have had the very same commit, with an entry that left since.
            let holds = |t: &&Value| landed.iter().all(|l| t["entries"].as_array().unwrap().contains(&l["id"]));
            let group = tests.iter().find(|t| t["commit"] == to && t["asks"] == false && holds(t));
            let group = group.expect("it was tested");
            let place = |l: &Value| group["entries"].as_array().unwrap().iter().position(|e| *e == l["id"]);
            landed.sort_by_key(|l| place(l));
            let turns: Vec<&Pull> = landed.iter().map(|l| &self.pulls[self.of(l)]).collect();
            let mixed = turns.windows(2).any(|w| !w[0].raised && w[0].turn > w[1].turn);
            self.wrong_if(mixed, || "Those that merge together are not in the order in which they came".into());
            for l in landed {
                let n = self.of(l);
                let p = self.pulls[n].clone();
                self.wrong_if(p.merged, || format!("{n} merges twice"));
                self.wrong_if(p.may_leave, || format!("{n} merges although it was taken out"));
                self.wrong_if(l["pulls"][0]["head"] != p.head.as_str(), || format!("{n} merges with old commits"));
                let first = |e: &Value| is_open(e) && self.pulls[self.of(e)].turn < p.turn;
                let early = !p.raised && entries.iter().any(first);
                self.wrong_if(early, || format!("{n} merges before its turn"));
                now[self.site.changes[n].file] = self.says(n);
                self.pulls[n].merged = true;
            }
            let has = self.contents(to);
            self.wrong_if(has != now, || format!("The branch has {has:?} and should have {now:?}"));
            self.wrong_if(!good(has), || format!("The branch is broken: {has:?}"));
            self.main = has;
        }
        for e in entries.iter().filter(|e| !is_open(e)) {
            let n = self.of(e);
            if self.pulls[n].entry.as_deref() != Some(text(&e["id"])) {
                continue;
            }
            self.pulls[n].entry = None;
            if std::mem::take(&mut self.pulls[n].may_leave) || e["state"] == "merged" {
                continue;
            }
            let r = &e["removal"];
            let test = tests.iter().find(|t| t["id"] == r["test"]);
            let why = format!("{n} was put out for {}", r["cause"]);
            match (text(&r["cause"]), test) {
                ("check_failed", Some(t)) => {
                    let with = self.contents(text(&t["commit"]));
                    let onto = self.contents(text(&t["onto"]));
                    let chance = self.unlucky.get(&(with, text(&e["id"]).to_owned())).copied().unwrap_or(0);
                    self.wrong_if(good(with) && chance <= RETRIES, || format!("{why}, and nothing is wrong with it"));
                    self.wrong_if(!good(onto), || format!("{why}, and it was like that before"));
                    self.wrong_if(t["entries"].as_array().unwrap().len() > 1, || format!("{why}, untested by itself"));
                }
                ("conflict" | "nothing_left", Some(t)) => {
                    let onto = self.contents(text(&t["onto"]));
                    let there = onto[self.site.changes[n].file];
                    self.wrong_if(there == 0, || format!("{why}, and nothing else changed that file"));
                    let same = there == self.says(n);
                    self.wrong_if(same != (r["cause"] == "nothing_left"), || format!("{why}, which is not so"));
                }
                ("timed_out", Some(t)) => {
                    let until = t["until"].as_u64();
                    self.wrong_if(until > Some(self.now), || format!("{why}, and there was time left"));
                }
                _ => self.wrong_if(true, || format!("{why}, and nobody did that")),
            }
        }
        // Whom it names has to be the one.
        for e in entries.iter() {
            for other in e["removal"]["with"].as_array().into_iter().flatten() {
                let (a, b) = (self.of(e), self.pulls.iter().position(|p| Some(p.id) == other.as_u64()).unwrap());
                let (a, b) = (self.site.changes[a], self.site.changes[b]);
                let clash = a.file == b.file || [a.says, a.then].contains(&8) && [b.says, b.then].contains(&8);
                let chance = !self.unlucky.is_empty();
                self.wrong_if(!clash && !chance, || "It blames one that has nothing to do with it".into());
            }
        }
    }
    fn of(&self, entry: &Value) -> usize {
        self.pulls.iter().position(|p| Some(p.id) == entry["pulls"][0]["pull"].as_u64()).unwrap()
    }
    fn says(&self, n: usize) -> u8 {
        let c = self.site.changes[n];
        if self.pulls[n].pushed { c.then } else { c.says }
    }

    /// Tests whose check somebody still runs.
    fn running(&self) -> Vec<Value> {
        let mut all = rows(&self.realm, "queue_test").to_vec();
        all.retain(|t| {
            let c = &t["checks"][0];
            let tries = c["tries"].as_array().map_or(0, Vec::len);
            let passed = c["tries"].as_array().into_iter().flatten().any(|t| t["passed"] == true);
            t["begun"] == true && t["ended"].is_null() && c["before"].is_null() && !passed && tries <= RETRIES as usize
        });
        all
    }
    fn result(&self, t: &Value, passed: bool, note: impl FnOnce(&mut Self)) -> Self {
        let (repo, commit) = (self.site.repo.clone(), text(&t["commit"]).to_owned());
        let (run, now) = (format!("run {}", self.runs), self.now);
        let counted = |s: &mut Self| {
            s.runs += 1;
            note(s);
        };
        let (done, then) = self.then(counted, |s| {
            s.server.system(REALM, "test", now, move |tx| {
                queue::result(tx, &repo, &commit, "test", passed, &run)?;
                Ok(Value::Null)
            })
        });
        done.unwrap();
        then
    }
    fn due(e: &Value) -> u64 {
        e["due"].as_u64().max(e["until"].as_u64()).unwrap()
    }
    /// What still rings, and matters here.
    fn alarms(&self) -> Vec<Value> {
        let known = &self.site.server.registry().timers;
        let counts = |e: &&Value| known.contains_key(text(&e["kind"])) && Self::due(e) <= self.now + 61 * MINUTE;
        rows(&self.realm, "effect").iter().filter(counts).cloned().collect()
    }
}

/// Ids in the order in which they are met, times from now, and commits by what is in them.
struct Plain<'a> {
    of: &'a Going,
    ids: Vec<String>,
}
impl Plain<'_> {
    fn id(&mut self, id: &str) -> String {
        let n = self.ids.iter().position(|i| i == id).unwrap_or(self.ids.len());
        if n == self.ids.len() {
            self.ids.push(id.into());
        }
        format!("#{n}")
    }
    fn time(&self, v: &Value) -> u64 {
        v.as_u64().unwrap_or(0).saturating_sub(self.of.now)
    }
    fn commit(&mut self, v: &Value) -> String {
        format!("{}{:?}", self.id(text(v)), self.of.contents(text(v)))
    }
}

impl World for Going {
    fn key(&self) -> String {
        let mut p = Plain { of: self, ids: vec![] };
        let mut out = format!("{:?}{:?}{}", self.left, self.broken, self.paused);
        let entries = rows(&self.realm, "queue_entry");
        let tests = rows(&self.realm, "queue_test");
        let refs = rows(&self.realm, "ref");
        let main = refs.iter().find(|r| r["name"] == "refs/heads/main").expect("the branch is there");
        out += &p.commit(&main["target"]);
        for q in &self.pulls {
            let before = self.pulls.iter().filter(|o| o.entry.is_some() && o.turn < q.turn).count();
            let turn = q.entry.is_some().then_some((before, q.raised));
            let e = entries.iter().find(|e| q.entry.as_deref() == Some(text(&e["id"])));
            let e = e.map(|e| {
                json!([
                    p.id(text(&e["id"])),
                    e["state"],
                    e["priority"],
                    e["urgent"],
                    e["overtaken"],
                    p.time(&e["at"]),
                    e["tests"] != 0
                ])
            });
            let failed = entries.iter().filter(|e| self.pulls[self.of(e)].id == q.id && !is_open(e));
            let failed: Vec<&Value> = failed.map(|e| &e["removal"]["cause"]).collect();
            out += &format!("{}{}{}{}{turn:?}{e:?}{failed:?}", q.pushed, q.asked, q.merged, q.may_leave);
        }
        let mut order: Vec<Value> = vec![];
        for l in rows(&self.realm, "merge_queue").iter() {
            for w in l["waiting"].as_array().unwrap() {
                out += &p.id(text(w));
            }
            out += &format!("{}{}", l["paused"].is_null(), p.time(&l["alarm"]));
            order.extend(l["groups"].as_array().unwrap().clone());
        }
        let searches = rows(&self.realm, "queue_search");
        for s in searches.iter() {
            out += &format!("{}{}{}", p.id(text(&s["entry"])), s["good"], s["bad"]);
            for a in s["ahead"].as_array().unwrap() {
                out += &format!("{}{}", a[0], p.commit(&a[1]));
            }
            order.push(s["test"].clone());
        }
        // Tests that ended count by what they said about contents.
        for id in &order {
            let Some(t) = tests.iter().find(|t| t["id"] == *id) else { continue };
            let entries: Vec<String> = t["entries"].as_array().unwrap().iter().map(|e| p.id(text(e))).collect();
            out += &format!("{entries:?}{}{}", p.commit(&t["onto"]), p.commit(&t["commit"]));
            out += &format!("{}{}{}{}", t["begun"], t["trouble"], t["passed"], p.time(&t["until"]));
        }
        let mut said = BTreeSet::new();
        for t in tests.iter() {
            let last = t["entries"].as_array().and_then(|e| e.last()).map(text).unwrap_or_default().to_owned();
            // What an entry that left was tested on is of no use to any other.
            if entries.iter().any(|e| e["id"] == last.as_str() && is_open(e)) || order.contains(&t["id"]) {
                for c in t["checks"].as_array().unwrap() {
                    let tries: Vec<&Value> = c["tries"].as_array().unwrap().iter().map(|t| &t["passed"]).collect();
                    let of = self.contents(text(&t["commit"]));
                    said.insert(format!("{of:?}{}{}{}{tries:?}", p.id(&last), t["asks"], c["before"].is_null()));
                }
            }
        }
        for r in rows(&self.realm, "check_result").iter() {
            let of = tests.iter().find(|t| t["tree"] == r["tree"]).map(|t| self.contents(text(&t["commit"])));
            said.insert(format!("{of:?}{}", r["passed"]));
        }
        let mut alarms: Vec<String> =
            self.alarms().iter().map(|e| format!("{}{}", e["kind"], Self::due(e).saturating_sub(self.now))).collect();
        alarms.sort();
        alarms.dedup();
        out + &format!("{said:?}{alarms:?}")
    }
    fn next(&self) -> Vec<(String, Self)> {
        let mut out = vec![];
        let (alarms, key) = (self.alarms(), self.key());
        for kind in self.site.server.registry().timers.keys() {
            let due = |all: &[Value]| all.iter().any(|e| e["kind"] == *kind && Self::due(e) <= self.now);
            if due(&alarms) {
                let mut then = self.clone();
                // Those that change nothing belong to the same event.
                while due(&then.alarms()) && then.key() == key {
                    then = then.then(|_| {}, |s| s.server.ring(REALM, kind, self.now).unwrap()).1;
                }
                out.push((format!("the timer {kind} rings"), then));
            }
        }
        for t in self.running() {
            let of = self.contents(text(&t["commit"]));
            let last = text(t["entries"].as_array().unwrap().last().unwrap()).to_owned();
            if good(of) {
                out.push((format!("{of:?} passes"), self.result(&t, true, |_| {})));
                if self.left.chances > 0 {
                    let then = self.result(&t, false, |s| {
                        s.left.chances -= 1;
                        *s.unlucky.entry((of, last)).or_default() += 1;
                    });
                    out.push((format!("{of:?} fails by chance"), then));
                }
            } else {
                out.push((format!("{of:?} fails"), self.result(&t, false, |_| {})));
            }
        }
        for (n, p) in self.pulls.iter().enumerate() {
            if p.entry.is_none() && !p.merged && (p.asked == 0 || self.left.again > 0) {
                match self.say("queue.add", json!({ "pull": p.id, "head": p.head }), |_| {}) {
                    Some((e, mut then)) => {
                        then.turns += 1;
                        then.pulls[n].entry = Some(text(&e["entry"]["id"]).to_owned());
                        (then.pulls[n].turn, then.pulls[n].raised) = (then.turns, false);
                        then.left.again -= u8::from(p.asked > 0);
                        then.pulls[n].asked = 1;
                        out.push((format!("{n} is queued"), then));
                    }
                    None => out.push(self.with(format!("{n} cannot be queued"), |s| {
                        s.left.again -= u8::from(p.asked > 0);
                        s.pulls[n].asked = 1;
                    })),
                }
            }
            if self.left.pushes > 0 && !p.pushed && !p.merged {
                let to = self.site.next[n].to_string();
                let moves = json!([{ "name": format!("refs/heads/b{n}"), "from": p.head, "to": to }]);
                let done = self.say("code.push", json!({ "repo": self.site.repo, "moves": moves }), |s| {
                    s.left.pushes -= 1;
                    s.pulls[n].may_leave = p.entry.is_some();
                    (s.pulls[n].pushed, s.pulls[n].head) = (true, to.clone());
                });
                out.push((format!("{n} gets another commit"), done.expect("anyone can push to their branch").1));
            }
            let Some(entry) = &p.entry else { continue };
            if self.left.removals > 0 {
                let done = self.say("queue.remove", json!({ "entry": entry }), |s| {
                    s.left.removals -= 1;
                    s.pulls[n].may_leave = true;
                });
                out.extend(done.map(|d| (format!("{n} is taken out"), d.1)));
            }
            if self.left.ahead > 0 {
                let input = json!({ "entry": entry, "priority": "high", "urgent": false, "reason": "It matters." });
                let done = self.say("queue.prioritize", input, |s| {
                    s.left.ahead -= 1;
                    s.pulls[n].raised = true;
                });
                out.extend(done.map(|d| (format!("{n} is put ahead"), d.1)));
            }
        }
        let repo = &self.site.repo;
        if self.left.pauses > 0 && !self.paused {
            let done = self.say("queue.pause", json!({ "repo": repo, "reason": "Wait." }), |s| {
                s.left.pauses -= 1;
                s.paused = true;
            });
            out.extend(done.map(|d| ("the queue is paused".into(), d.1)));
        }
        if self.paused {
            let done = self.say("queue.resume", json!({ "repo": repo }), |s| s.paused = false);
            out.push(("the queue goes on".into(), done.expect("a pause can be ended").1));
        }
        let next = alarms.iter().map(Self::due).filter(|d| *d > self.now).min();
        if let Some(t) = next {
            let long = t - self.now > SOON;
            let on_time = !alarms.iter().any(|e| Self::due(e) <= self.now);
            if on_time && (!long || self.left.slow > 0 && !self.running().is_empty()) {
                out.push(self.with(format!("{} seconds pass", (t - self.now) / 1000), |s| {
                    s.now = t;
                    s.left.slow -= u8::from(long);
                }));
            }
        }
        out
    }
    fn wrong(&self) -> Option<String> {
        if self.broken.is_some() {
            return self.broken.clone();
        }
        let entries = rows(&self.realm, "queue_entry");
        let alarms = self.alarms();
        let quiet = !alarms.iter().any(|e| Self::due(e) <= self.now);
        for (n, p) in self.pulls.iter().enumerate() {
            let open: Vec<&Value> = entries.iter().filter(|e| is_open(e) && self.of(e) == n).collect();
            if open.len() > usize::from(p.entry.is_some()) {
                return Some(format!("{n} is in line, and nobody asked for that"));
            }
            if quiet && p.may_leave {
                return Some(format!("{n} is still in line after it was taken out"));
            }
        }
        let limit = rows(&self.realm, "merge_queue").iter().filter_map(|l| l["settings"]["overtakes"].as_u64()).max();
        if limit.is_some() && entries.iter().any(|e| e["overtaken"].as_u64() > limit) {
            return Some("Someone was overtaken too often".into());
        }
        let ends =
            |t: &Value| alarms.iter().any(|e| e["kind"] == "queue.look" && Some(Self::due(e)) <= t["until"].as_u64());
        if quiet && self.running().iter().any(|t| !ends(t)) {
            return Some("A test may take too long, and nobody will notice".into());
        }
        // Everything that was due was done, so whoever is in line waits for something that comes.
        let waits = entries.iter().any(is_open) && !self.paused;
        let comes = !self.running().is_empty() || alarms.iter().any(|e| Self::due(e) <= self.now + SOON);
        if quiet && waits && !comes {
            return Some("Someone is in line, and nothing will happen".into());
        }
        if quiet && !self.paused && !entries.iter().any(is_open) && self.running().is_empty() {
            if rows(&self.realm, "ref").iter().any(|r| text(&r["name"]).starts_with("refs/queue/")) {
                return Some("A version is kept that nobody needs".into());
            }
            if entries.iter().any(|e| e["removal"]["asking"] == true) {
                return Some("Someone is told that the cause is being found out, and it is not".into());
            }
        }
        None
    }
    fn at_rest(&self) -> bool {
        self.pulls.iter().all(|p| p.entry.is_none() && p.asked > 0)
            && !self.paused
            && self.running().is_empty()
            && !self.alarms().iter().any(|e| Self::due(e) <= self.now + SOON)
    }
}

fn go(changes: &[Change], settings: Value, left: Left, least: usize) {
    let start = Going::start(changes, settings, left);
    let seen = every(start, 60_000).unwrap_or_else(|wrong| panic!("{left:?}: {wrong}"));
    println!("{left:?} {seen:?}");
    assert!(seen.states > least && seen.at_rest > 1, "it reached too little to say anything: {seen:?}");
}
const FINE: Change = Change { file: 0, says: 1, then: 2 };
const FINE_TOO: Change = Change { file: 1, says: 1, then: 2 };
/// Wrong, and then repaired.
const WRONG: Change = Change { file: 2, says: 9, then: 1 };
/// These two do not go together, and nobody can tell from the files.
const LEFT: Change = Change { file: 1, says: 8, then: 1 };
const RIGHT: Change = Change { file: 2, says: 8, then: 1 };
fn two_at_once() -> Value {
    json!({ "most": 2, "least": 1, "wait_minutes": 0, "at_once": 2, "overtakes": OVERTAKES })
}
const NONE: Left = Left { chances: 0, slow: 0, pushes: 0, removals: 0, ahead: 0, pauses: 0, again: 0 };

/// The first two change the same, and the last does what the first did.
const OTHER: Change = Change { file: 0, says: 3, then: 1 };
const SAME: Change = Change { file: 0, says: 1, then: 3 };

#[test]
fn a_bad_one_is_found_in_every_order_and_nobody_else_leaves() {
    go(&[FINE, WRONG, FINE_TOO], two_at_once(), NONE, 2000);
    go(&[LEFT, FINE, RIGHT], two_at_once(), NONE, 2000);
    go(&[FINE, OTHER, SAME], two_at_once(), NONE, 250);
}
#[test]
fn bad_luck_puts_nobody_out_in_any_order_unless_it_comes_twice() {
    go(&[FINE, FINE_TOO], two_at_once(), Left { chances: 2, again: 1, ..NONE }, 800);
    go(&[LEFT, RIGHT], two_at_once(), Left { chances: 1, ..NONE }, 300);
}
#[test]
fn new_commits_and_leaving_are_seen_in_every_order() {
    go(&[FINE, WRONG], two_at_once(), Left { pushes: 1, again: 1, removals: 1, ..NONE }, 7000);
    go(&[LEFT, RIGHT], two_at_once(), Left { pushes: 1, again: 1, ..NONE }, 1500);
}
#[test]
fn going_ahead_loses_nobody_in_any_order() {
    // One test at a time, so that more of them wait and can be overtaken.
    let with = |limit: u64| json!({ "most": 2, "least": 1, "wait_minutes": 0, "at_once": 1, "overtakes": limit });
    go(&[FINE, FINE_TOO, WRONG], with(OVERTAKES), Left { ahead: 1, ..NONE }, 7000);
    // Being put ahead once is already too often.
    go(&[FINE, FINE_TOO], with(0), Left { ahead: 1, ..NONE }, 200);
}
#[test]
fn nothing_merges_while_it_is_paused_in_any_order() {
    go(&[FINE, WRONG], two_at_once(), Left { pauses: 1, slow: 1, ..NONE }, 7000);
}
