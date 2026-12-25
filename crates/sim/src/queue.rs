//! People queue changes for one branch, push to them, take them out, put them ahead and pause the
//! queue, while checks pass, fail and fail by chance, rules and access change, time passes, servers
//! restart and their store fails. A model written separately from the product says what each
//! version has in it and whether that is any good. The branch may only ever move to versions that
//! are, nobody innocent is thrown out, and in the end nobody is left in line (G1, G2, MQ-1 to
//! MQ-7, MQ-10, MQ-13, MQ-14, LIFE-2).

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world::{self, Pushing};
use ::queue::model::{Cause, Entry, Line, State, Test};
use files::store::Files;
use kernel::{Actor, Engine, Fault};
use objects::{Oid, Source};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub queued: usize,
    pub merged: usize,
    /// Landed in one move with others.
    pub together: usize,
    /// Taken out because a check failed on them, and because others changed the same.
    pub failed: usize,
    pub conflicts: usize,
    /// Of those that failed, how many were told which other one it was.
    pub explained: usize,
    /// Failed by chance as often as the limit allows.
    pub unlucky: usize,
    /// Failed by chance, and landed all the same.
    pub retried: usize,
    pub policy: usize,
    pub changed: usize,
    pub timed_out: usize,
    /// Tests that had to be done again, for something that changed ahead.
    pub retested: usize,
    pub overtaken: usize,
    /// Refused to queue once more without a change.
    pub worn_out: usize,
    pub by_itself: usize,
    /// Steps in the log that the TLA+ model allows.
    pub judged: usize,
}
impl Tally {
    pub fn add(&mut self, o: Tally) {
        self.queued += o.queued;
        self.merged += o.merged;
        self.together += o.together;
        self.failed += o.failed;
        self.conflicts += o.conflicts;
        self.explained += o.explained;
        self.unlucky += o.unlucky;
        self.retried += o.retried;
        self.policy += o.policy;
        self.changed += o.changed;
        self.timed_out += o.timed_out;
        self.retested += o.retested;
        self.overtaken += o.overtaken;
        self.worn_out += o.worn_out;
        self.by_itself += o.by_itself;
        self.judged += o.judged;
    }
}

const WIDE: usize = 6;
/// Every version of the repository is this many files of one line each.
type Contents = [u8; WIDE];
const NAMES: [&str; WIDE] = ["f0", "f1", "f2", "f3", "f4", "f5"];
const CHECKS: [&str; 2] = ["test", "lint"];
const REALM: &str = "queue";
const MINUTE: u64 = 60_000;
const RETRIES: usize = 1;
const OVERTAKES: u32 = 2;
const TIMES: usize = 2;
const TEST_MINUTES: u64 = 60;

fn three_ways(base: Contents, ours: Contents, theirs: Contents) -> Option<Contents> {
    let mut out = base;
    for i in 0..WIDE {
        out[i] = match (ours[i] == base[i], theirs[i] == base[i]) {
            (_, true) => ours[i],
            (true, false) => theirs[i],
            (false, false) if ours[i] == theirs[i] => ours[i],
            _ => return None,
        };
    }
    Some(out)
}

struct Pull {
    id: u64,
    branch: String,
    /// What it started from, and every commit since.
    versions: Vec<Contents>,
    head: Oid,
    approved: bool,
    objected: bool,
    auto: bool,
    merged: bool,
    closed: bool,
    /// What it had in it each time it left because a check failed or took too long.
    failures: Vec<Contents>,
    entry: Option<String>,
}
impl Pull {
    fn base(&self) -> Contents {
        self.versions[0]
    }
    fn files(&self) -> Contents {
        *self.versions.last().unwrap()
    }
    /// It failed too often to be queued with what it has in it now.
    fn is_worn_out(&self) -> bool {
        self.failures.iter().filter(|f| **f == self.files()).count() >= TIMES
    }
}
struct Waiting {
    id: String,
    pull: usize,
    priority: u8,
    urgent: bool,
    overtaken: u32,
}
struct Model {
    seed: u64,
    tip: Oid,
    main: Contents,
    pulls: Vec<Pull>,
    line: Vec<Waiting>,
    checks: BTreeSet<usize>,
    approvals: bool,
    rebase: bool,
    /// The reviewer can write.
    writes: bool,
    paused: bool,
    frozen: Option<u64>,
    /// Failures by chance, for each version and check, and the last entry in it.
    chance: BTreeMap<(Contents, usize, String), usize>,
    /// Taken out by someone, or by what they did, and not seen yet.
    expected: BTreeMap<String, Cause>,
    seen: BTreeSet<String>,
    tests: BTreeMap<String, usize>,
}
impl Model {
    /// The truth about a version, which checks find out.
    fn good(&self, f: Contents, check: usize) -> bool {
        if check == 1 {
            return !f.contains(&5);
        }
        !(0..WIDE).any(|i| (i + 1..WIDE).any(|j| self.clash((i, f[i]), (j, f[j]))))
    }
    /// Two changes that are fine by themselves and not together.
    fn clash(&self, a: (usize, u8), b: (usize, u8)) -> bool {
        let (a, b) = if a.0 < b.0 { (a, b) } else { (b, a) };
        if a.1 == 0 || b.1 == 0 || a.0 == b.0 {
            return false;
        }
        let n = (a.0 * 1000 + b.0 * 100) as u64 + u64::from(a.1) * 10 + u64::from(b.1);
        Rng(self.seed ^ (n * 7919)).one_in(9)
    }
    fn all_good(&self, f: Contents) -> bool {
        self.checks.iter().all(|c| self.good(f, *c))
    }
    /// What comes out when a pull request goes on top of something.
    fn on_top(&self, p: &Pull, onto: Contents) -> Option<Contents> {
        let whole = three_ways(p.base(), onto, p.files())?;
        if self.rebase {
            let mut at = onto;
            for w in p.versions.windows(2) {
                at = three_ways(w[0], at, w[1])?;
            }
            if at != whole {
                return None;
            }
        }
        Some(whole)
    }
    fn allowed(&self, p: &Pull) -> bool {
        (!self.approvals || (p.approved && self.writes)) && !(p.objected && self.writes)
    }
    fn is_frozen(&self, now: u64) -> bool {
        self.frozen.is_some_and(|u| now < u)
    }
    fn open(&self) -> Vec<usize> {
        (0..self.pulls.len()).filter(|i| !self.pulls[*i].merged && !self.pulls[*i].closed).collect()
    }
    /// Puts someone in line, behind the first `behind`.
    fn insert(&mut self, w: Waiting, behind: usize) {
        let mut at = behind;
        while at > 0 {
            let o = &mut self.line[at - 1];
            let passes =
                if w.urgent { !o.urgent } else { !o.urgent && w.priority > o.priority && o.overtaken < OVERTAKES };
            if !passes {
                break;
            }
            if !w.urgent {
                o.overtaken += 1;
            }
            at -= 1;
        }
        self.line.insert(at, w);
    }
    fn leaves(&mut self, entry: &str) -> usize {
        let at = self.line.iter().position(|w| w.id == entry).expect("it was in line");
        let w = self.line.remove(at);
        self.pulls[w.pull].entry = None;
        w.pull
    }
}

struct Sim {
    store: Arc<FaultyStore>,
    files: Files,
    servers: [Engine; 2],
    rng: Rng,
    now: u64,
    repo: String,
    boss: Actor,
    ada: Actor,
    bo: Actor,
    m: Model,
    t: Tally,
    runs: usize,
    events: u64,
}

pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let store = Arc::new(FaultyStore::new(seed ^ 0x40e0e, [0, 5, 15][rng.below(3)]));
    let files = Files::memory();
    let servers = [app::engine(store.clone(), files.clone()), app::engine(store.clone(), files.clone())];
    let boss = Actor { in_person: true, ..Actor::member(&world::found(&servers[0], REALM).owner, "web") };
    let ask = |who: &Actor, op: &str, input: Value, key: &str| {
        world::insist(&servers[0], REALM, who, op, input, key, MINUTE).unwrap().output
    };
    let repo = ask(&boss, "code.create", json!({ "name": "app" }), "app")["id"].as_str().unwrap().to_owned();
    let member = |name: &str| {
        let id = ask(&boss, "access.add_member", json!({ "name": name, "kind": "person" }), name)["id"].clone();
        let place = format!("repo:{repo}");
        ask(
            &boss,
            "access.give",
            json!({ "place": place, "to": { "member": id }, "level": "write" }),
            &format!("give {name}"),
        );
        Actor { in_person: true, ..Actor::member(id.as_str().unwrap(), "web") }
    };
    let (ada, bo) = (member("Ada"), member("Bo"));
    let m = Model {
        seed,
        tip: Oid([0; 20]),
        main: [0; WIDE],
        pulls: vec![],
        line: vec![],
        checks: BTreeSet::from([0]),
        approvals: false,
        rebase: false,
        writes: true,
        paused: false,
        frozen: None,
        chance: BTreeMap::new(),
        expected: BTreeMap::new(),
        seen: BTreeSet::new(),
        tests: BTreeMap::new(),
    };
    let mut s = Sim {
        store,
        files,
        servers,
        rng,
        now: MINUTE,
        repo,
        boss,
        ada,
        bo,
        m,
        t: Tally::default(),
        runs: 0,
        events: 0,
    };
    s.m.tip = s.push(&s.boss.clone(), "main", None, &[], [0; WIDE]);
    s.rule("rule");
    let most = 1 + s.rng.below(4);
    let settings = json!({ "repo": s.repo, "reason": "We agreed on it.", "most": most, "least": 1 + s.rng.below(most), "wait_minutes": s.rng.below(4),
        "at_once": 1 + s.rng.below(3), "retries": RETRIES, "overtakes": OVERTAKES, "failures": TIMES,
        "test_minutes": TEST_MINUTES });
    s.ask(&s.boss.clone(), "queue.set", settings, "settings").unwrap();
    for step in 1..=steps {
        s.now += [0, 1, 1000, MINUTE][s.rng.below(4)];
        if s.rng.one_in(60) {
            s.now += TEST_MINUTES * MINUTE;
        }
        if s.rng.one_in(15) {
            let n = s.rng.below(2);
            s.servers[n] = app::engine(s.store.clone(), s.files.clone());
        }
        s.step(step);
        s.observe(step);
    }
    s.drain(steps);
    let [_, judged, _] = world::conforms(&s.servers[0], REALM, s.now);
    assert_eq!((judged.unknown, judged.too_large), (0, 0), "seed {seed}");
    s.t.judged = usize::try_from(judged.allowed).unwrap();
    s.t
}

impl Sim {
    fn server(&mut self) -> usize {
        self.rng.below(2)
    }
    fn ask(&mut self, who: &Actor, op: &str, input: Value, key: &str) -> Result<Value, String> {
        let n = self.server();
        match world::insist(&self.servers[n], REALM, who, op, input, key, self.now) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r.message),
            Err(e) => panic!("{op}: {e:?}"),
        }
    }
    /// The same, when the model knows whether it is allowed.
    fn expect(&mut self, who: &Actor, op: &str, input: Value, step: usize, ok: bool) -> Option<Value> {
        let r = self.ask(who, op, input.clone(), &format!("{step}"));
        let seed = self.m.seed;
        assert_eq!(r.is_ok(), ok, "seed {seed}, step {step}: {op} {input}: {r:?}");
        r.ok()
    }
    /// Reads or writes as the system, until the store answers.
    fn system(&self, f: impl Fn(&mut kernel::Tx) -> Result<Value, Fault> + Send + Sync + Clone + 'static) -> Value {
        loop {
            match self.servers[0].system(REALM, "test", self.now, f.clone()) {
                Err(Fault::Store(_)) => {}
                r => return r.unwrap().output,
            }
        }
    }
    fn push(&self, who: &Actor, branch: &str, from: Option<Oid>, parents: &[Oid], files: Contents) -> Oid {
        let text = files.map(|n| n.to_string());
        let files: Vec<(&str, &str)> = NAMES.iter().zip(&text).map(|(n, t)| (*n, t.as_str())).collect();
        let p = Pushing { repo: &self.repo, branch, from, parents, files: &files };
        // What a branch is at is known, so a repeated push that did work is refused, and shows.
        loop {
            match world::push(&self.servers[0], &self.files, REALM, who, &p, self.now) {
                Ok(id) => return id,
                Err(Fault::Store(_)) => {}
                Err(e) => match self.tip(branch) {
                    Some(id) if Some(id) != from => return id,
                    _ => panic!("push: {e:?}"),
                },
            }
        }
    }
    fn tip(&self, branch: &str) -> Option<Oid> {
        let (repo, branch) = (self.repo.clone(), branch.to_owned());
        let v = self.system(move |tx| {
            let r = code::ops::find(tx, &repo)?;
            Ok(json!(::pulls::change::tip(tx, &r, &branch)?))
        });
        serde_json::from_value(v).unwrap()
    }
    fn contents(&self, commit: Oid) -> Contents {
        let repo = self.repo.clone();
        let v = self.system(move |tx| {
            let s = code::ops::find(tx, &repo)?.reader(tx)?;
            let all = s.tree(s.commit(commit).unwrap().tree).unwrap();
            let one = |e: &objects::Entry| String::from_utf8(s.blob(e.id).unwrap().to_vec()).unwrap().parse::<u8>();
            Ok(json!(all.iter().map(|e| one(e).unwrap()).collect::<Vec<_>>()))
        });
        serde_json::from_value(v).unwrap()
    }
    fn rule(&mut self, key: &str) {
        let old =
            self.ask(&self.boss.clone(), "code.rules", json!({ "repo": self.repo }), &format!("{key} old")).unwrap();
        let rule = json!({
            "pattern": "main", "queue": true, "approvals": u8::from(self.m.approvals),
            "checks": self.m.checks.iter().map(|c| CHECKS[*c]).collect::<Vec<_>>(),
            "method": if self.m.rebase { "rebase" } else { ["merge", "squash"][(self.m.seed % 2) as usize] },
        });
        let input =
            json!({ "repo": self.repo, "id": old["rules"][0]["id"], "rule": rule, "reason": "We agreed on it." });
        self.ask(&self.boss.clone(), "code.set_rule", input, key).unwrap();
    }
    fn tests(&self) -> Vec<Test> {
        let v = self.system(|tx| Ok(serde_json::to_value(tx.list::<Test>(&(), None, usize::MAX)?.items)?));
        serde_json::from_value(v).unwrap()
    }
    fn entries(&self) -> Vec<Entry> {
        let v = self.system(|tx| Ok(serde_json::to_value(tx.list::<Entry>(&(), None, usize::MAX)?.items)?));
        serde_json::from_value(v).unwrap()
    }

    fn step(&mut self, step: usize) {
        let (boss, ada, bo) = (self.boss.clone(), self.ada.clone(), self.bo.clone());
        let open = self.m.open();
        let i = if open.is_empty() { 0 } else { open[self.rng.below(open.len())] };
        let what = self.rng.below(40);
        match what {
            // A change, mostly to a file of its own.
            0..=5 if open.len() < 8 => {
                let mut files = self.m.main;
                files[self.rng.below(WIDE)] = 1 + self.rng.below(5) as u8;
                if files == self.m.main {
                    return;
                }
                let branch = format!("b{step}");
                let head = self.push(&ada, &branch, None, &[self.m.tip], files);
                let input = json!({ "repo": self.repo, "branch": branch, "title": "T", "description": "D" });
                let made = self.expect(&ada, "pulls.create", input, step, true).unwrap();
                self.m.pulls.push(Pull {
                    id: made["pull"]["id"].as_u64().unwrap(),
                    branch,
                    versions: vec![self.m.main, files],
                    head,
                    approved: false,
                    objected: false,
                    auto: false,
                    merged: false,
                    closed: false,
                    failures: vec![],
                    entry: None,
                });
            }
            // The rules change, or who may do what.
            6 => {
                match self.rng.below(4) {
                    0 => self.m.approvals = !self.m.approvals,
                    1 => self.m.rebase = !self.m.rebase,
                    _ => {
                        // Not one that the branch fails already, or everyone would pay for that.
                        let c = self.rng.below(2);
                        if !self.m.checks.remove(&c) && self.m.good(self.m.main, c) {
                            self.m.checks.insert(c);
                        }
                    }
                }
                self.rule(&format!("{step}"));
            }
            7 => {
                self.m.writes = !self.m.writes;
                let level = if self.m.writes { "write" } else { "read" };
                let input =
                    json!({ "place": format!("repo:{}", self.repo), "to": { "member": bo.member }, "level": level });
                self.expect(&boss, "access.give", input, step, true);
            }
            8 => {
                self.m.paused = !self.m.paused;
                let (op, input) = if self.m.paused {
                    ("queue.pause", json!({ "repo": self.repo, "reason": "Wait." }))
                } else {
                    ("queue.resume", json!({ "repo": self.repo }))
                };
                self.expect(&boss, op, input, step, true);
            }
            9 => {
                if self.m.is_frozen(self.now) {
                    self.expect(&boss, "queue.thaw", json!({ "repo": self.repo }), step, true);
                    self.m.frozen = None;
                } else {
                    let until = self.now + (1 + self.rng.below(5) as u64) * MINUTE;
                    let input = json!({ "repo": self.repo, "until": until, "reason": "Wait." });
                    self.expect(&boss, "queue.freeze", input, step, true);
                    self.m.frozen = Some(until);
                }
            }
            // Nobody gets past the queue.
            10 => {
                let mut files = self.m.main;
                files[0] = 1 + self.rng.below(5) as u8;
                let text = files.map(|n| n.to_string());
                let files: Vec<(&str, &str)> = NAMES.iter().zip(&text).map(|(n, t)| (*n, t.as_str())).collect();
                let tip = self.m.tip;
                let p = Pushing { repo: &self.repo, branch: "main", from: Some(tip), parents: &[tip], files: &files };
                let done = world::push(&self.servers[0], &self.files, REALM, &boss, &p, self.now);
                assert!(done.is_err());
            }
            // A run gives a result. Often enough it is wrong by chance.
            11..=22 => self.report(),
            23..=28 => self.ring(),
            _ if open.is_empty() => {}
            29..=31 => {
                let p = &self.m.pulls[i];
                let (id, head) = (p.id, p.head);
                let reviews = self.rng.one_in(4);
                let op = if reviews { "pulls.request_changes" } else { "pulls.approve" };
                self.expect(&bo, op, json!({ "pull": id, "head": head, "text": "Hm." }), step, true);
                let p = &mut self.m.pulls[i];
                (p.approved, p.objected) = (!reviews, reviews);
            }
            32 => {
                let p = &self.m.pulls[i];
                let (id, on) = (p.id, !p.auto);
                let ok = !on || p.entry.is_none();
                if self.expect(&ada, "pulls.auto_merge", json!({ "pull": id, "on": on }), step, ok).is_some() {
                    self.m.pulls[i].auto = on;
                }
            }
            // It changes, or is closed.
            33 | 34 => {
                let p = &self.m.pulls[i];
                let (id, entry) = (p.id, p.entry.clone());
                if self.rng.one_in(5) {
                    self.expect(&ada, "pulls.close", json!({ "pull": id }), step, true);
                    let p = &mut self.m.pulls[i];
                    (p.closed, p.auto) = (true, false);
                } else {
                    let mut files = p.files();
                    files[self.rng.below(WIDE)] = self.rng.below(5) as u8;
                    if files == p.files() || files == p.base() {
                        return;
                    }
                    let (branch, head) = (p.branch.clone(), p.head);
                    let head = self.push(&ada, &branch, Some(head), &[head], files);
                    let p = &mut self.m.pulls[i];
                    p.versions.push(files);
                    // What was asked for still stands. An approval was for the commits before.
                    (p.head, p.approved) = (head, false);
                }
                if let Some(e) = entry {
                    self.m.expected.insert(e, Cause::Changed);
                }
            }
            // Someone in line moves, or leaves.
            35 | 36 if !self.m.line.is_empty() => {
                let at = self.rng.below(self.m.line.len());
                let id = self.m.line[at].id.clone();
                if self.rng.one_in(4) {
                    self.expect(&ada, "queue.remove", json!({ "entry": id }), step, true);
                    self.m.expected.insert(id, Cause::ByHand);
                    return;
                }
                let (priority, urgent) = (self.rng.below(3) as u8, self.rng.one_in(5));
                let name = ["low", "normal", "high"][priority as usize];
                let same = self.m.line[at].priority == priority && self.m.line[at].urgent == urgent;
                let input = json!({ "entry": id, "priority": name,
                    "urgent": urgent, "reason": "It matters." });
                self.expect(&ada, "queue.prioritize", input.clone(), step, false);
                if self.ask(&boss, "queue.prioritize", input, &format!("{step} boss")).is_ok() {
                    let w = self.m.line.remove(at);
                    self.m.insert(Waiting { priority, urgent, ..w }, at);
                } else {
                    assert!(same);
                }
            }
            _ => {
                // People try again.
                let failed = open.iter().find(|i| !self.m.pulls[**i].failures.is_empty() && self.rng.one_in(2));
                self.queue(failed.copied().unwrap_or(i), step);
            }
        }
    }
    fn queue(&mut self, i: usize, step: usize) {
        let p = &self.m.pulls[i];
        let lands = self.m.on_top(p, self.m.main).is_some_and(|f| f != self.m.main);
        let fits = p.entry.is_none() && lands && self.m.allowed(p);
        self.t.worn_out += usize::from(fits && p.is_worn_out());
        let ok = fits && !p.is_worn_out();
        let input = json!({ "pull": p.id, "head": p.head });
        if let Some(e) = self.expect(&self.ada.clone(), "queue.add", input, step, ok) {
            self.enters(i, e["entry"]["id"].as_str().unwrap().into());
        }
    }
    fn enters(&mut self, pull: usize, id: String) {
        let end = self.m.line.len();
        self.m.insert(Waiting { id: id.clone(), pull, priority: 1, urgent: false, overtaken: 0 }, end);
        self.m.pulls[pull].entry = Some(id);
        self.t.queued += 1;
    }
    fn ring(&mut self) {
        let n = self.server();
        for timer in ["pulls.look", "queue.look"] {
            match self.servers[n].ring(REALM, timer, self.now) {
                // It is due still.
                Ok(_) | Err(Fault::Store(_)) => {}
                Err(e) => panic!("seed {}: {timer}: {e:?}", self.m.seed),
            }
        }
    }
    /// A result for some test, sometimes one that nobody waits for any more.
    fn report(&mut self) {
        let mut all = self.tests();
        if !self.rng.one_in(20) {
            all.retain(|t| t.begun && t.ended.is_none());
        }
        if all.is_empty() {
            return self.ring();
        }
        let t = &all[self.rng.below(all.len())];
        if t.checks.is_empty() {
            return;
        }
        let name = t.checks[self.rng.below(t.checks.len())].name.clone();
        self.finish(t, &name, 5);
    }
    fn finish(&mut self, t: &Test, name: &str, chance: usize) {
        let c = CHECKS.iter().position(|c| *c == name).unwrap();
        let contents = self.contents(t.commit);
        let good = self.m.good(contents, c);
        let passed = good && !(chance > 0 && self.rng.one_in(chance));
        if good && !passed {
            *self.m.chance.entry((contents, c, t.entries.last().unwrap().clone())).or_default() += 1;
        }
        self.runs += 1;
        let (repo, commit, name, run) =
            (self.repo.clone(), t.commit.to_string(), name.to_owned(), format!("run {}", self.runs));
        self.system(move |tx| {
            // An event is handled once, in its own commit.
            let known = tx.list::<Test>(&(), None, usize::MAX)?.items;
            if !known.iter().flat_map(|t| &t.checks).flat_map(|c| &c.tries).any(|t| t.run == run) {
                ::queue::result(tx, &repo, &commit, &name, passed, &run)?;
            }
            Ok(Value::Null)
        });
    }

    /// Compares everything that happened with the model.
    fn observe(&mut self, step: usize) {
        let at = format!("seed {}, step {step}", self.m.seed);
        let entries = self.entries();
        let tests = self.tests();
        self.arrivals(&entries, &tests, &at);

        // Whatever reached the branch, in the order in which it did.
        let moves = self.moves();
        for to in moves {
            assert!(!self.m.paused && !self.m.is_frozen(self.now), "{at}: merged while it should not");
            let mut landed: Vec<&Entry> = entries.iter().filter(|e| e.commit == Some(to)).collect();
            assert!(!landed.is_empty(), "{at}: {to} came from nowhere");
            landed.sort_by_key(|e| self.m.line.iter().position(|w| w.id == e.id));
            self.t.together += usize::from(landed.len() > 1);
            for (n, e) in landed.iter().enumerate() {
                // Those ahead may have left just before.
                while self.m.line[0].id != e.id {
                    let first = entries.iter().find(|e| e.id == self.m.line[0].id).unwrap();
                    assert_eq!(first.state, State::Removed, "{at}: {} merged out of turn", e.id);
                    self.left(first, &tests, &at);
                }
                assert_eq!(self.m.line[0].id, e.id, "{at}: {n} merged out of turn");
                let i = self.m.leaves(&e.id);
                let p = &self.m.pulls[i];
                assert!(!p.merged && self.m.allowed(p), "{at}: {} was not allowed to merge", p.id);
                assert_eq!(e.pulls[0].head, p.head, "{at}");
                self.m.main = self.m.on_top(p, self.m.main).unwrap_or_else(|| panic!("{at}: {} conflicts", p.id));
                (self.m.pulls[i].merged, self.m.pulls[i].auto) = (true, false);
                self.m.seen.insert(e.id.clone());
                self.t.merged += 1;
                self.t.by_itself += usize::from(e.automatic);
            }
            assert_eq!(self.contents(to), self.m.main, "{at}: the branch does not have what it should");
            assert!(self.m.all_good(self.m.main), "{at}: the branch is broken: {:?}", self.m.main);
            // A pass counts only within the limit, or if it was there before.
            for t in tests.iter().filter(|t| t.commit == to && !t.asks) {
                for c in t.checks.iter().filter(|c| c.before.is_none()) {
                    let failed = c.tries.iter().take_while(|t| !t.passed).count();
                    assert!(failed <= RETRIES, "{at}: {} passed too late", c.name);
                }
            }
            self.t.retried += usize::from(self.m.chance.keys().any(|k| k.0 == self.m.main));
            self.m.tip = to;
        }
        assert_eq!(self.tip("main"), Some(self.m.tip), "{at}");

        for e in entries.iter().filter(|e| e.state == State::Removed) {
            if !self.m.seen.contains(&e.id) {
                self.left(e, &tests, &at);
            }
        }
        assert!(self.m.expected.is_empty(), "{at}: still in line: {:?}", self.m.expected);
        self.line(&entries, &tests, &at);
        self.blame(&entries, &at);
    }
    /// Someone left without merging. Was that right?
    fn left(&mut self, e: &Entry, tests: &[Test], at: &str) {
        let test = |id: &Option<String>| tests.iter().find(|t| Some(&t.id) == id.as_ref()).expect("a test is kept");
        let r = e.removal.as_ref().unwrap();
        let i = self.m.line.iter().find(|w| w.id == e.id).unwrap().pull;
        let p = &self.m.pulls[i];
        let why = format!("{at}: {} left: {r:?}", p.id);
        if let Some(cause) = self.m.expected.remove(&e.id) {
            assert_eq!(r.cause, cause, "{why}");
            self.t.changed += usize::from(cause == Cause::Changed);
        } else {
            match r.cause {
                Cause::CheckFailed => {
                    let t = test(&r.test);
                    assert_eq!(t.entries, [e.id.as_str()], "{why}");
                    let (with, onto) = (self.contents(t.commit), self.contents(t.onto));
                    let bad: Vec<usize> = (0..2).filter(|c| r.about.contains(&CHECKS[*c].to_owned())).collect();
                    assert!(!bad.is_empty(), "{why}");
                    for c in bad {
                        assert!(self.m.good(onto, c), "{why}: it was blamed for what was there");
                        let chance = self.m.chance.get(&(with, c, e.id.clone())).copied().unwrap_or_default();
                        if self.m.good(with, c) {
                            assert!(chance > RETRIES, "{why}: it is innocent");
                            self.t.unlucky += 1;
                        }
                    }
                    self.t.failed += 1;
                }
                Cause::Conflict => {
                    let onto = self.contents(test(&r.test).onto);
                    assert_eq!(self.m.on_top(p, onto), None, "{why}");
                    self.t.conflicts += 1;
                }
                Cause::NothingLeft => {
                    let onto = self.contents(test(&r.test).onto);
                    assert_eq!(three_ways(p.base(), onto, p.files()), Some(onto), "{why}");
                }
                Cause::Policy => {
                    assert!(!self.m.allowed(p), "{why}");
                    self.t.policy += 1;
                }
                Cause::TimedOut => {
                    assert!(test(&r.test).until <= self.now, "{why}");
                    self.t.timed_out += 1;
                }
                Cause::Changed | Cause::ByHand | Cause::BranchGone => panic!("{why}: nobody did that"),
                Cause::Untried => panic!("{why}: no test names what it tried here"),
            }
        }
        self.m.seen.insert(e.id.clone());
        self.m.leaves(&e.id);
        if r.cause.is_failure() {
            let files = self.m.pulls[i].files();
            self.m.pulls[i].failures.push(files);
        }
    }
    /// Those that were queued because someone asked for that once they are ready.
    fn arrivals(&mut self, entries: &[Entry], tests: &[Test], at: &str) {
        let known: BTreeSet<&str> = self.m.line.iter().map(|w| w.id.as_str()).collect();
        let new = |e: &&Entry| !known.contains(e.id.as_str()) && !self.m.seen.contains(&e.id);
        let mut new: Vec<Entry> = entries.iter().filter(new).cloned().collect();
        // Several can come at once, and then the queue says who was first.
        let order = self.order();
        new.sort_by_key(|e| order.iter().position(|o| *o == e.id));
        for e in new {
            let i = self.m.pulls.iter().position(|p| p.id == e.pulls[0].pull).unwrap();
            // It may have left just before.
            if let Some(old) = self.m.pulls[i].entry.clone() {
                self.left(entries.iter().find(|e| e.id == old).unwrap(), tests, at);
            }
            let p = &self.m.pulls[i];
            assert!(e.automatic && p.auto && !p.is_worn_out() && p.entry.is_none(), "{at}: {} queued itself", p.id);
            assert!(self.m.allowed(p), "{at}: {} was not ready", p.id);
            self.enters(i, e.id);
        }
    }
    fn order(&self) -> Vec<String> {
        let v = self.system(|tx| {
            let mut all = vec![];
            for l in tx.list::<Line>(&(), None, usize::MAX)?.items {
                all = ::queue::line::Working::load(tx, &l.repo, &l.branch)?.unwrap().order();
            }
            Ok(json!(all))
        });
        serde_json::from_value(v).unwrap()
    }
    /// Every version the branch moved to since the last look.
    fn moves(&mut self) -> Vec<Oid> {
        let after = self.events;
        let v = self.system(move |tx| {
            let (all, to) = tx.events(after, usize::MAX)?;
            let main = |h: &&kernel::tx::Happened| h.event.kind == "branch.moved" && h.event.data["branch"] == "main";
            let all: Vec<Value> = all.iter().filter(main).map(|h| h.event.data.clone()).collect();
            Ok(json!({ "all": all, "to": to }))
        });
        self.events = v["to"].as_u64().unwrap();
        let mut out = vec![];
        for e in v["all"].as_array().unwrap() {
            let to: Oid = e["to"].as_str().unwrap().parse().unwrap();
            // The first one made the branch.
            if e["from"].as_str().is_some() {
                out.push(to);
            }
        }
        out
    }
    /// Everyone stands where they should.
    fn line(&mut self, entries: &[Entry], tests: &[Test], at: &str) {
        let mine: Vec<&str> = self.m.line.iter().map(|w| w.id.as_str()).collect();
        assert_eq!(self.order(), mine, "{at}: the order");
        for w in &self.m.line {
            let e = entries.iter().find(|e| e.id == w.id).unwrap();
            assert!(!e.state.is_final() && e.overtaken == w.overtaken && w.overtaken <= OVERTAKES, "{at}: {e:?}");
            self.t.overtaken +=
                usize::from(e.overtaken > self.m.tests.get(&format!("{} o", e.id)).copied().unwrap_or(0) as u32);
            self.m.tests.insert(format!("{} o", e.id), e.overtaken as usize);
            let before = self.m.tests.insert(e.id.clone(), e.tests as usize).unwrap_or(0);
            self.t.retested += usize::from(before > 0 && e.tests as usize > before);
        }
        // Nothing runs that nobody waits for.
        for t in tests.iter().filter(|t| t.begun && t.ended.is_none() && !t.asks) {
            assert!(t.entries.iter().all(|e| mine.contains(&e.as_str())), "{at}: {t:?}");
        }
    }
    /// Whoever was named really is at odds with the one that was removed.
    fn blame(&mut self, entries: &[Entry], at: &str) {
        for e in entries {
            let Some(r) = e.removal.as_ref().filter(|r| !r.with.is_empty()) else { continue };
            if !self.m.seen.insert(format!("{} blamed", e.id)) {
                continue;
            }
            let find = |id: u64| self.m.pulls.iter().find(|p| p.id == id).unwrap();
            let me = find(e.pulls[0].pull);
            let version = self.contents(e.pulls[0].head);
            let changed = |p: &Pull, now: Contents| -> Vec<(usize, u8)> {
                (0..WIDE).filter(|i| now[*i] != p.base()[*i]).map(|i| (i, now[i])).collect()
            };
            for other in r.with.iter().map(|o| find(*o)) {
                let theirs = changed(other, other.files());
                let mine = changed(me, version);
                let lucky = self.m.chance.keys().any(|_| r.cause == Cause::CheckFailed && self.by_chance(e));
                let clash = match r.cause {
                    Cause::CheckFailed => mine.iter().any(|a| theirs.iter().any(|b| self.m.clash(*a, *b))),
                    _ => true,
                };
                assert!(clash || lucky, "{at}: {} is not at odds with {}: {r:?}", me.id, other.id);
            }
            self.t.explained += 1;
        }
    }
    /// Whether chance had a part in what an entry's tests said.
    fn by_chance(&self, e: &Entry) -> bool {
        let mine = |t: &Test| t.entries.contains(&e.id);
        self.tests().iter().filter(|t| mine(t)).any(|t| self.m.chance.keys().any(|k| k.0 == self.contents(t.commit)))
    }

    /// Everything that holds it up comes to an end, and then so does the line.
    fn drain(&mut self, steps: usize) {
        let boss = self.boss.clone();
        if self.m.paused {
            self.m.paused = false;
            self.ask(&boss, "queue.resume", json!({ "repo": self.repo }), "last").unwrap();
        }
        for n in 1..400 {
            self.now += MINUTE;
            loop {
                let before = self.order();
                for _ in 0..30 {
                    self.ring();
                }
                self.observe(steps + n);
                if self.order() == before {
                    break;
                }
            }
            let running: Vec<Test> = self.tests().into_iter().filter(|t| t.begun && t.ended.is_none()).collect();
            if running.is_empty() && self.order().is_empty() {
                let refs = self.system(|tx| {
                    let all = tx.list::<code::model::Ref>(&(), None, usize::MAX)?.items;
                    Ok(json!(all.iter().filter(|r| r.name().starts_with("refs/queue/")).count()))
                });
                assert_eq!(refs, 0, "seed {}: versions are kept that nobody needs", self.m.seed);
                return;
            }
            for t in running {
                for c in t.checks.iter().filter(|c| c.before.is_none() && !c.tries.iter().any(|t| t.passed)) {
                    self.finish(&t, &c.name, 0);
                }
            }
            self.observe(steps + n);
        }
        let line = self.system(|tx| Ok(serde_json::to_value(tx.list::<Line>(&(), None, usize::MAX)?.items)?));
        panic!("seed {}: the line does not end: {line}", self.m.seed);
    }
}
