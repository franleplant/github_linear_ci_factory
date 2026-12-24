//! People and agents propose changes to one branch, push to them, review them and merge them,
//! while the branch's rules and people's access change, on two servers whose store fails. A model
//! written separately from the product says what each pull request still needs, and what the
//! branch then has in it (G2, PR-3 to PR-6, PR-15, LIFE-1).

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world;
use code::packs::Packs;
use files::store::Files;
use kernel::{Actor, Fault};
use objects::{Commit, Entry, Kind, Mode, Object, Oid, Person};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub opened: usize,
    pub merged: usize,
    /// Merged by itself, once the last thing it needed was there.
    pub by_itself: usize,
    pub waived: usize,
    /// Tried to merge, and refused because something was missing.
    pub held: usize,
    /// Approvals that did not count, for the reviewer or their version.
    pub discounted: usize,
    /// Merged under a rule that asks for approvals, or for a check.
    pub approved: usize,
    pub checked: usize,
    pub conflicts: usize,
}
impl Tally {
    pub fn add(&mut self, o: Tally) {
        self.opened += o.opened;
        self.merged += o.merged;
        self.by_itself += o.by_itself;
        self.waived += o.waived;
        self.held += o.held;
        self.discounted += o.discounted;
        self.approved += o.approved;
        self.checked += o.checked;
        self.conflicts += o.conflicts;
    }
}

/// Every version of the repository is four files of one line each.
type Contents = [u8; 4];
const NAMES: [&str; 4] = ["f0", "f1", "f2", "f3"];
const CHECKS: [&str; 2] = ["test", "lint"];
const REALM: &str = "pulls";

/// The members, in the order in which the model numbers them.
const BOSS: usize = 0;
const BO: usize = 1;
/// Agents that answer to Bo.
const CY: usize = 2;
const DI: usize = 3;
/// A person who can only read.
const EVE: usize = 4;
const SPONSOR: [Option<usize>; 5] = [None, None, Some(BO), Some(BO), None];

struct Made {
    parents: Vec<Oid>,
    files: Contents,
    by: Option<usize>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Draft,
    Open,
    Merged,
    Closed,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Verdict {
    Approve,
    Changes,
    Comment,
}
struct Review {
    id: u64,
    by: usize,
    verdict: Verdict,
    head: Oid,
    answered: bool,
    aside: bool,
}
struct Pull {
    id: u64,
    branch: usize,
    author: usize,
    state: State,
    heads: Vec<Oid>,
    contributors: BTreeSet<usize>,
    reviews: Vec<Review>,
    auto: Option<usize>,
    after: Vec<u64>,
}
impl Pull {
    fn head(&self) -> Oid {
        *self.heads.last().unwrap()
    }
    fn is_open(&self) -> bool {
        matches!(self.state, State::Draft | State::Open)
    }
}
#[derive(Clone)]
struct Rule {
    id: String,
    report_only: bool,
    approvals: usize,
    /// Approvals by agents count: never, always, or for the first two files.
    agents: usize,
    same_sponsor: bool,
    not_by_askers: bool,
    keep: bool,
    check: Option<usize>,
    method: &'static str,
    linear: bool,
    bypass: bool,
}
#[derive(Default)]
struct Model {
    main: Option<Oid>,
    commits: BTreeMap<Oid, Made>,
    branches: BTreeMap<usize, Oid>,
    pulls: Vec<Pull>,
    rules: Vec<Rule>,
    passed: BTreeMap<(Contents, usize), bool>,
    /// Who has write access of their own.
    write: [bool; 5],
}

fn three_ways(base: Contents, ours: Contents, theirs: Contents) -> Option<Contents> {
    let mut out = base;
    for i in 0..4 {
        out[i] = match (ours[i] == base[i], theirs[i] == base[i]) {
            (_, true) => ours[i],
            (true, false) => theirs[i],
            (false, false) if ours[i] == theirs[i] => ours[i],
            _ => return None,
        };
    }
    Some(out)
}

impl Model {
    fn files(&self, c: Oid) -> Contents {
        self.commits[&c].files
    }
    fn history(&self, of: Oid) -> BTreeSet<Oid> {
        let mut seen = BTreeSet::new();
        let mut open = vec![of];
        while let Some(c) = open.pop() {
            if seen.insert(c) {
                open.extend(&self.commits[&c].parents);
            }
        }
        seen
    }
    fn main(&self) -> Oid {
        self.main.unwrap()
    }
    /// The commits a proposal adds, newest first. They are one line, because no branch here takes
    /// anything in.
    fn own(&self, head: Oid) -> Vec<Oid> {
        let there = self.history(self.main());
        let mut out = vec![];
        let mut at = head;
        while !there.contains(&at) {
            out.push(at);
            at = self.commits[&at].parents[0];
        }
        out
    }
    fn parted(&self, head: Oid) -> Oid {
        self.own(head).last().map_or(head, |c| self.commits[c].parents[0])
    }
    fn may_write(&self, who: usize) -> bool {
        who == BOSS || (self.write[who] && SPONSOR[who].is_none_or(|s| self.write[s]))
    }
    fn active(&self) -> impl Iterator<Item = &Rule> {
        self.rules.iter().filter(|r| !r.report_only)
    }
    fn method(&self) -> &'static str {
        // Kept in the order in which they were set.
        match self.active().filter(|r| !r.method.is_empty()).last() {
            Some(r) => r.method,
            None if self.active().any(|r| r.linear) => "squash",
            None => "merge",
        }
    }
    /// What the branch would have in it.
    fn result(&self, p: &Pull) -> Option<Contents> {
        three_ways(self.files(self.parted(p.head())), self.files(self.main()), self.files(p.head()))
    }
    /// Whether someone's approval of what is there now counts for a rule, going by itself.
    fn counts(&self, p: &Pull, r: &Rule, by: usize, touched: &[usize]) -> bool {
        let team = |who: usize| SPONSOR[who].unwrap_or(who);
        let is_agent = SPONSOR[by].is_some();
        self.may_write(by)
            && !p.contributors.contains(&by)
            && SPONSOR[by].is_none_or(|s| !p.contributors.contains(&s))
            && (!is_agent || r.agents == 1 || (r.agents == 2 && touched.iter().all(|i| *i < 2)))
            && (r.same_sponsor || !is_agent || !p.contributors.iter().any(|c| team(*c) == team(by)))
            && (!r.not_by_askers || is_agent || !p.contributors.iter().any(|c| SPONSOR[*c] == Some(by)))
    }
    /// Whether they may set aside what an agent holds up: their approval would count for every rule.
    fn may_let_go(&self, p: &Pull, review: &Review, by: usize) -> bool {
        let (was, is) = (self.files(self.parted(p.head())), self.files(p.head()));
        let touched: Vec<usize> = (0..4).filter(|i| was[*i] != is[*i]).collect();
        let alone = SPONSOR[by].is_none() && self.may_write(by) && !p.contributors.contains(&by);
        review.verdict == Verdict::Changes
            && SPONSOR[review.by].is_some()
            && p.author != by
            && if self.active().next().is_none() {
                alone
            } else {
                self.active().all(|r| self.counts(p, r, by, &touched))
            }
    }
    /// How many approvals count for a rule, out of how many.
    fn approvals(&self, p: &Pull, r: &Rule) -> (usize, usize) {
        let touched: Vec<usize> = match self.result(p) {
            Some(files) => (0..4).filter(|i| files[*i] != self.files(self.main())[*i]).collect(),
            None => vec![],
        };
        let team = |who: usize| SPONSOR[who].unwrap_or(who);
        let mut all: Vec<&Review> = latest(p).into_iter().filter(|r| r.verdict == Verdict::Approve).collect();
        all.sort_by_key(|x| (SPONSOR[x.by].is_some(), x.id));
        let (mut stand_behind, mut counted) = (BTreeSet::new(), BTreeSet::new());
        let mut good = 0;
        for a in &all {
            let ok = self.counts(p, r, a.by, &touched)
                && (r.keep || a.head == p.head())
                && SPONSOR[a.by].is_none_or(|s| !counted.contains(&s))
                && (r.same_sponsor || !stand_behind.contains(&team(a.by)));
            if ok {
                stand_behind.insert(team(a.by));
                counted.insert(a.by);
                good += 1;
            }
        }
        (good, all.len())
    }
    /// What it still needs. `waived`: Boss merges without approvals, where that is allowed.
    fn needs(&self, p: &Pull, waived: bool) -> BTreeSet<&'static str> {
        let mut out = BTreeSet::new();
        if p.state == State::Draft {
            out.insert("draft");
        }
        let result = self.result(p);
        let now = self.files(self.main());
        match result {
            None => drop(out.insert("conflicts")),
            Some(files) if files == now => drop(out.insert("nothing_to_merge")),
            Some(files) => {
                let mut at = Some(now);
                if self.method() == "rebase" {
                    for c in self.own(p.head()).into_iter().rev() {
                        let before = self.files(self.commits[&c].parents[0]);
                        at = at.and_then(|at| three_ways(before, at, self.files(c)));
                    }
                }
                if self.method() == "rebase" && at != Some(files) {
                    out.insert("commits");
                } else {
                    if self.method() == "merge" && self.active().any(|r| r.linear) {
                        out.insert("commits");
                    }
                    for c in self.active().filter_map(|r| r.check) {
                        match self.passed.get(&(files, c)) {
                            Some(true) => {}
                            Some(false) => drop(out.insert("check_failed")),
                            None => drop(out.insert("check_waiting")),
                        }
                    }
                }
            }
        }
        if latest(p).iter().any(|r| r.verdict == Verdict::Changes && self.may_write(r.by)) {
            out.insert("changes_requested");
        }
        for r in self.active().filter(|r| !(waived && r.bypass)) {
            if self.approvals(p, r).0 < r.approvals {
                out.insert("approvals");
            }
        }
        if p.after.iter().any(|a| self.pull(*a).state != State::Merged) {
            out.insert("before");
        }
        out
    }
    /// Something waits on whoever wrote it.
    fn needs_work(&self, p: &Pull) -> bool {
        let needs = self.needs(p, false);
        let unanswered =
            |r: &&Review| r.verdict == Verdict::Changes && self.may_write(r.by) && !r.answered && r.head == p.head();
        ["draft", "conflicts", "nothing_to_merge", "commits", "check_failed"].iter().any(|n| needs.contains(n))
            || latest(p).iter().any(unanswered)
    }
    fn pull(&self, id: u64) -> &Pull {
        self.pulls.iter().find(|p| p.id == id).unwrap()
    }
    /// Whether `a` waits for `b`, through any number of others.
    fn waits_for(&self, a: u64, b: u64) -> bool {
        a == b || self.pull(a).after.iter().any(|x| self.waits_for(*x, b))
    }
    /// The branch of a proposal has other commits now.
    fn takes_up(&mut self, i: usize, head: Oid) {
        let by: Vec<usize> = self.own(head).iter().filter_map(|c| self.commits[c].by).collect();
        self.pulls[i].heads.push(head);
        self.pulls[i].contributors.extend(by);
    }
    /// The branch has it.
    fn lands(&mut self, i: usize, commit: Oid) {
        let files = self.result(&self.pulls[i]).unwrap();
        let mut parents = vec![self.main()];
        if self.method() == "merge" {
            parents.push(self.pulls[i].head());
        }
        self.commits.insert(commit, Made { parents, files, by: None });
        self.main = Some(commit);
        self.pulls[i].state = State::Merged;
        self.pulls[i].auto = None;
    }
}
/// The last thing each reviewer decided, unless it was set aside.
fn latest(p: &Pull) -> Vec<&Review> {
    let mut last: BTreeMap<usize, &Review> = BTreeMap::new();
    for r in p.reviews.iter().filter(|r| r.verdict != Verdict::Comment) {
        last.insert(r.by, r);
    }
    last.into_values().filter(|r| !r.aside).collect()
}

fn blob(n: u8) -> Object {
    Object::new(Kind::Blob, format!("{n}\n").into_bytes())
}
fn tree(files: Contents) -> Object {
    let entry = |i: usize| Entry { mode: Mode::File, name: NAMES[i].into(), id: blob(files[i]).id() };
    Object::from_tree((0..4).map(entry).collect())
}

fn until<T>(mut f: impl FnMut() -> Result<T, Fault>) -> Result<T, Fault> {
    loop {
        match f() {
            Err(Fault::Store(_)) => {}
            answer => return answer,
        }
    }
}

pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let store = Arc::new(FaultyStore::new(seed ^ 0x9011, [0, 4, 12][rng.below(3)]));
    let files = Files::memory();
    let server = || app::engine(store.clone(), files.clone());
    let mut servers = [server(), server()];
    let ask = |s: &kernel::Engine, who: &Actor, op: &str, input: Value, key: &str, now: u64| {
        world::insist(s, REALM, who, op, input, key, now)
    };

    // Boss, Bo, two agents of Bo's, and Eve.
    let mut boss = Actor::member(&world::found(&servers[0], REALM).owner, "web");
    boss.in_person = true;
    let mut who = vec![boss.clone()];
    for (n, name) in ["Bo", "Cy", "Di", "Eve"].iter().enumerate() {
        let sponsor = SPONSOR[n + 1].map(|s| json!({ "member": who[s].member }));
        let input =
            json!({ "name": name, "kind": if sponsor.is_some() { "agent" } else { "person" }, "sponsor": sponsor });
        let m = ask(&servers[0], &boss, "access.add_member", input, name, 1).unwrap().output;
        let mut a = Actor::member(m["id"].as_str().unwrap(), "web");
        a.in_person = sponsor.is_none();
        who.push(a);
    }
    let made = ask(&servers[0], &boss, "code.create", json!({ "name": "app" }), "app", 1).unwrap().output;
    let repo = made["id"].as_str().unwrap().to_owned();
    let mut m = Model { write: [true, true, true, true, false], ..Model::default() };
    let give = |s: &kernel::Engine, n: usize, write: bool, key: &str, now: u64| {
        let level = if write { "write" } else { "read" };
        let input = json!({ "place": format!("repo:{repo}"), "to": { "member": who[n].member }, "level": level });
        ask(s, &boss, "access.give", input, key, now).unwrap();
    };
    for n in [BO, CY, DI] {
        give(&servers[0], n, true, &format!("give {n}"), 1);
    }

    // Puts a commit in the repository and moves a branch to it.
    let push = |s: &kernel::Engine, by: usize, branch: &str, from: Option<Oid>, c: &Made, step: usize| {
        let now = 1000 + step as u64;
        let t = tree(c.files);
        let me = Person { name: "Someone".into(), email: "a@x".into(), at: step as i64, zone: 0 };
        let commit = Object::from_commit(&Commit {
            tree: t.id(),
            parents: c.parents.clone(),
            author: me.clone(),
            committer: me,
            signature: None,
            message: format!("step {step}"),
        });
        let id = commit.id();
        let mut all: Vec<Object> = c.files.iter().map(|n| blob(*n)).collect();
        all.extend([t, commit]);
        let pack = Packs::new(files.clone()).keep(&repo, &all).unwrap();
        let received = until(|| {
            let pack = pack.clone();
            s.act(REALM, "code.receive", who[by].clone(), now, move |tx| {
                Ok(code::ops::push::received(tx, pack, vec![])?.id.into())
            })
        });
        let received = received.map(|r| r.output).ok();
        let moves = json!([{ "name": format!("refs/heads/{branch}"), "from": from, "to": id }]);
        let input = json!({ "repo": repo, "moves": moves, "received": received });
        let done = ask(s, &who[by], "code.push", input, &format!("push {step}"), now);
        (id, done.map(|r| r.output))
    };
    let first = Made { parents: vec![], files: [0; 4], by: None };
    let (id, done) = push(&servers[0], BOSS, "main", None, &first, 0);
    done.unwrap();
    m.commits.insert(id, first);
    m.main = Some(id);

    let mut tally = Tally::default();
    for step in 1..=steps {
        let at = || format!("seed {seed}, step {step}");
        let now = 1000 + step as u64;
        let key = format!("{step}");
        let s = rng.below(2);
        if rng.one_in(15) {
            servers[s] = server();
        }
        // Mostly about something that can still change.
        let open: Vec<usize> = (0..m.pulls.len()).filter(|i| m.pulls[*i].is_open()).collect();
        let i = if open.is_empty() || rng.one_in(8) { rng.below(m.pulls.len()) } else { open[rng.below(open.len())] };

        // Now and then someone looks at what is missing, and does the next thing about it.
        let wants = m.pulls.get(i).filter(|_| rng.one_in(2)).map(|p| m.needs(p, false)).unwrap_or_default();
        let turn = match wants.first() {
            Some(&"approvals") => 13,
            Some(&"before") => 100,
            Some(&"changes_requested") => 17,
            Some(&"check_waiting" | &"check_failed") => 3,
            Some(&"draft") => 18,
            Some(_) => 7,
            _ => rng.below(24),
        };
        let by = if turn > 21 && rng.one_in(2) { BOSS } else { [BOSS, BO, BO, CY, DI, EVE][rng.below(6)] };
        let writes = m.may_write(by);
        // What the actor asks for, and whether the model lets them.
        let expect = |op: &str, input: Value, ok: bool| {
            let answer = ask(&servers[s], &who[by], op, input.clone(), &key, now);
            match answer {
                Ok(r) if ok => Some(r.output),
                Err(Fault::Refused(_)) if !ok => None,
                other => panic!("{}: {op} {input} by {by} should be {ok}: {:?}", at(), other.map(|r| r.output)),
            }
        };
        match turn {
            // A rule is set, changed or ended.
            0 | 1 => {
                let r = Rule {
                    id: String::new(),
                    report_only: rng.one_in(5),
                    approvals: [0, 1, 1, 1, 2][rng.below(5)],
                    agents: rng.below(3),
                    same_sponsor: rng.one_in(3),
                    not_by_askers: rng.one_in(3),
                    keep: rng.one_in(3),
                    check: rng.one_in(2).then(|| rng.below(2)),
                    method: ["", "merge", "squash", "rebase"][rng.below(4)],
                    linear: rng.one_in(4),
                    bypass: rng.one_in(2),
                };
                let old = (m.rules.len() > 1 || (!m.rules.is_empty() && rng.one_in(3))).then(|| m.rules.remove(0).id);
                if let Some(id) = old.as_ref().filter(|_| rng.one_in(3)) {
                    let input = json!({ "repo": repo, "id": id, "reason": "We agreed on it." });
                    ask(&servers[s], &boss, "code.remove_rule", input, &key, now).unwrap();
                } else {
                    let agents = [json!("never"), json!("always"), json!({ "within": ["f0", "f1"] })][r.agents].clone();
                    let input = json!({ "repo": repo, "id": old, "reason": "We agreed on it.", "rule": {
                        "pattern": "main", "report_only": r.report_only, "approvals": r.approvals,
                        "review": { "agents": agents, "same_sponsor": r.same_sponsor,
                            "not_by_askers": r.not_by_askers, "keep": r.keep },
                        "checks": r.check.iter().map(|c| CHECKS[*c]).collect::<Vec<_>>(),
                        "method": (!r.method.is_empty()).then_some(r.method), "linear": r.linear,
                        "bypass": if r.bypass { json!([{ "member": boss.member }]) } else { json!([]) },
                    } });
                    let made = ask(&servers[s], &boss, "code.set_rule", input, &key, now).unwrap().output;
                    m.rules.push(Rule { id: made["id"].as_str().unwrap().into(), ..r });
                }
            }
            // Someone's access changes.
            2 => {
                let n = [BO, CY, DI][rng.below(3)];
                m.write[n] = !m.write[n] || rng.one_in(3);
                give(&servers[s], n, m.write[n], &key, now);
            }
            // A check reports, mostly on what a pull request would leave on the branch.
            3..=5 => {
                let on = m.pulls.get(i).and_then(|p| m.result(p)).unwrap_or(m.files(m.main()));
                let (c, passed) = (rng.below(2), !rng.one_in(5));
                let tree = tree(on).id();
                until(|| {
                    let repo = repo.clone();
                    servers[s].system(REALM, "test", now, move |tx| {
                        let repo = code::ops::find(tx, &repo)?;
                        code::checks::report(tx, &repo, tree, CHECKS[c], passed, "run")?;
                        Ok(Value::Null)
                    })
                })
                .unwrap();
                m.passed.insert((on, c), passed);
            }
            // Someone pushes past every pull request, if the rules let them.
            6 => {
                let mut files = m.files(m.main());
                files[rng.below(4)] = rng.below(6) as u8;
                let c = Made { parents: vec![m.main()], files, by: None };
                let (id, done) = push(&servers[s], BOSS, "main", m.main, &c, step);
                if done.is_ok() {
                    m.commits.insert(id, c);
                    m.main = Some(id);
                }
            }
            // Someone pushes to a branch, or starts it again from the main one.
            7..=10 => {
                let again = !wants.is_empty();
                let b = if again { m.pulls[i].branch } else { rng.below(4) };
                let old = m.branches.get(&b).copied();
                if old.is_some() && !again && rng.one_in(12) {
                    let input = json!({ "repo": repo, "moves": [{ "name": format!("refs/heads/t{b}"), "from": old }] });
                    if expect("code.push", input, writes).is_some() {
                        m.branches.remove(&b);
                    }
                } else {
                    let parent = old.filter(|_| !again && !rng.one_in(4)).unwrap_or(m.main());
                    let mut files = m.files(parent);
                    // Mostly each to their own file, so that not everything conflicts.
                    files[if rng.one_in(3) { rng.below(4) } else { b }] = rng.below(6) as u8;
                    let c = Made { parents: vec![parent], files, by: Some(by) };
                    let (id, done) = push(&servers[s], by, &format!("t{b}"), old, &c, step);
                    assert_eq!(done.is_ok(), writes, "{}: {by} pushed: {done:?}", at());
                    if writes {
                        m.commits.insert(id, c);
                        m.branches.insert(b, id);
                        for i in 0..m.pulls.len() {
                            if m.pulls[i].is_open() && m.pulls[i].branch == b {
                                m.takes_up(i, id);
                            }
                        }
                    }
                }
            }
            11 | 12 => {
                let b = rng.below(4);
                let head = m.branches.get(&b).copied();
                let free = !m.pulls.iter().any(|p| p.is_open() && p.branch == b);
                let ok = head.is_some_and(|h| free && !m.own(h).is_empty());
                let draft = rng.one_in(4);
                let input = json!({ "repo": repo, "branch": format!("t{b}"), "title": "T", "description": "D", "draft": draft, "unsure": {} });
                if let Some(made) = expect("pulls.create", input, ok) {
                    m.pulls.push(Pull {
                        id: made["pull"]["id"].as_u64().unwrap(),
                        branch: b,
                        author: by,
                        state: if draft { State::Draft } else { State::Open },
                        heads: vec![],
                        contributors: BTreeSet::new(),
                        reviews: vec![],
                        auto: None,
                        after: vec![],
                    });
                    m.takes_up(m.pulls.len() - 1, head.unwrap());
                    tally.opened += 1;
                }
            }
            _ if m.pulls.is_empty() => {}
            // It does not wait any more.
            100 => {
                let p = &m.pulls[i];
                let ok = (writes || p.author == by) && p.state != State::Merged;
                if expect("pulls.edit", json!({ "pull": p.id, "after": [] }), ok).is_some() {
                    m.pulls[i].after = vec![];
                }
            }
            13..=16 => {
                let p = &m.pulls[i];
                let verdict =
                    [Verdict::Approve, Verdict::Approve, Verdict::Approve, Verdict::Changes, Verdict::Comment]
                        [rng.below(5)];
                let head = if rng.one_in(4) { p.heads[rng.below(p.heads.len())] } else { p.head() };
                let ok =
                    verdict == Verdict::Comment || (p.is_open() && !(verdict == Verdict::Approve && p.author == by));
                let op = match verdict {
                    Verdict::Approve => "pulls.approve",
                    Verdict::Changes => "pulls.request_changes",
                    Verdict::Comment => "pulls.remark",
                };
                if let Some(r) = expect(op, json!({ "pull": p.id, "head": head, "text": "Hm." }), ok) {
                    let id = r["reviews"].as_array().unwrap().last().unwrap()["id"].as_u64().unwrap();
                    m.pulls[i].reviews.push(Review { id, by, verdict, head, answered: false, aside: false });
                }
            }
            17 => {
                let p = &m.pulls[i];
                match rng.below(3) {
                    // A review is set aside.
                    0 if !p.reviews.is_empty() => {
                        let n = rng.below(p.reviews.len());
                        let review = &p.reviews[n];
                        let ok = p.is_open() && (by == BOSS || by == review.by || m.may_let_go(p, review, by));
                        let input = json!({ "pull": p.id, "review": p.reviews[n].id, "reason": "It is settled." });
                        if expect("pulls.set_aside_review", input, ok).is_some() {
                            m.pulls[i].reviews[n].aside = true;
                        }
                    }
                    // Someone is asked to look again.
                    1 => {
                        let n = rng.below(5);
                        let ok = p.is_open() && (writes || p.author == by);
                        let input = json!({ "pull": p.id, "who": [{ "member": who[n].member }] });
                        if expect("pulls.ask_review", input, ok).is_some() {
                            m.pulls[i].reviews.iter_mut().filter(|r| r.by == n).for_each(|r| r.answered = true);
                        }
                    }
                    // It has to wait for another one.
                    _ => {
                        let other = m.pulls[rng.below(m.pulls.len())].id;
                        let after = if rng.one_in(2) { vec![] } else { vec![other] };
                        let circle = after.iter().any(|a| m.waits_for(*a, p.id));
                        let ok = (writes || p.author == by) && p.state != State::Merged && !circle;
                        let input = json!({ "pull": p.id, "after": after });
                        if expect("pulls.edit", input, ok).is_some() {
                            m.pulls[i].after = after;
                        }
                    }
                }
            }
            18 => {
                let p = &m.pulls[i];
                let may = writes || p.author == by;
                let there = m.branches.get(&p.branch).copied();
                let free = !m.pulls.iter().any(|o| o.is_open() && o.branch == p.branch);
                let (op, from, to) = [
                    ("pulls.ready", State::Draft, State::Open),
                    ("pulls.unready", State::Open, State::Draft),
                    ("pulls.close", p.state, State::Closed),
                    ("pulls.reopen", State::Closed, State::Open),
                    ("pulls.ready", State::Draft, State::Open),
                ][rng.below(5)];
                let ok = may
                    && p.state == from
                    && (to != State::Closed || p.is_open())
                    && (op != "pulls.reopen" || (there.is_some() && free));
                if expect(op, json!({ "pull": p.id }), ok).is_some() {
                    m.pulls[i].state = to;
                    if to != State::Open {
                        m.pulls[i].auto = None;
                    }
                    if let Some(h) = there.filter(|h| op == "pulls.reopen" && *h != m.pulls[i].head()) {
                        m.takes_up(i, h);
                    }
                }
            }
            19 | 20 => {
                let on = !rng.one_in(4);
                let p = &m.pulls[i];
                let ok = if on { writes && p.state == State::Open } else { writes || p.author == by };
                if expect("pulls.auto_merge", json!({ "pull": p.id, "on": on }), ok).is_some() {
                    m.pulls[i].auto = on.then_some(by);
                }
            }
            21 => {
                let p = &m.pulls[i];
                let ok = p.is_open() && (writes || p.author == by);
                expect("pulls.try_merge", json!({ "pull": p.id }), ok);
            }
            _ => {
                let p = &m.pulls[i];
                let waive = by == BOSS && rng.one_in(2);
                let needs = m.needs(p, waive);
                let ok = writes && p.state == State::Open && needs.is_empty();
                tally.held += usize::from(writes && p.state == State::Open && !needs.is_empty());
                let input = json!({ "pull": p.id, "head": p.head(), "bypass": waive.then_some("It cannot wait.") });
                if let Some(d) = expect("pulls.merge", input, ok) {
                    tally.checked += usize::from(m.active().any(|r| r.check.is_some()));
                    tally.approved += usize::from(m.active().any(|r| r.approvals > 0));
                    tally.waived += usize::from(!m.needs(p, false).is_empty());
                    tally.merged += 1;
                    assert_eq!(d["pull"]["landed"]["method"], m.method(), "{}", at());
                    m.lands(i, d["pull"]["landed"]["commit"].as_str().unwrap().parse().unwrap());
                }
            }
        }

        // Whatever waits for later happens now, or a few steps on.
        let settled = !rng.one_in(3);
        if settled {
            while until(|| servers[rng.below(2)].ring(REALM, "pulls.look", now)).unwrap() {}
        }

        // Those that merged by themselves, in the order they did: each was ready when it did.
        let look =
            |op: &str, input: Value| world::ask(&servers[s], REALM, &who[EVE], op, input, None, now).unwrap().output;
        loop {
            let next = m.pulls.iter().position(|p| {
                p.auto.is_some_and(|a| m.may_write(a))
                    && look("pulls.get", json!({ "pull": p.id }))["pull"]["landed"]["before"] == m.main().to_string()
            });
            let Some(i) = next else { break };
            let p = &m.pulls[i];
            let d = look("pulls.get", json!({ "pull": p.id }));
            let needs = m.needs(p, false);
            assert!(p.state == State::Open && needs.is_empty(), "{}: {} merged and needed {needs:?}", at(), p.id);
            assert_eq!(d["pull"]["landed"]["by"]["member"], who[p.auto.unwrap()].member, "{}", at());
            tally.checked += usize::from(m.active().any(|r| r.check.is_some()));
            tally.approved += usize::from(m.active().any(|r| r.approvals > 0));
            m.lands(i, d["pull"]["landed"]["commit"].as_str().unwrap().parse().unwrap());
            tally.by_itself += 1;
        }

        // Everything is as the model says.
        let seen = look("code.branches", json!({ "repo": repo }));
        let main = seen["items"].as_array().unwrap().iter().find(|b| b["name"] == "main").unwrap()["commit"].clone();
        assert_eq!(main, m.main().to_string(), "{}: main is somewhere else", at());
        let (engine, files) = (&servers[s], m.files(m.main()));
        let (is, _) = engine
            .look(REALM, who[EVE].clone(), now, |v| {
                let r = code::ops::find(v, &repo)?.reader(v)?;
                objects::Source::commit(&r, m.main()).map(|c| c.tree).map_err(code::packs::fault)
            })
            .unwrap();
        assert_eq!(is, tree(files).id(), "{}: main has something else in it", at());
        for p in &m.pulls {
            let d = look("pulls.get", json!({ "pull": p.id }));
            let state = ["draft", "open", "merged", "closed"][p.state as usize];
            assert_eq!(d["pull"]["state"], state, "{}: pull request {}", at(), p.id);
            assert_eq!(d["pull"]["head"], p.head().to_string(), "{}: pull request {}", at(), p.id);
            if !p.is_open() {
                continue;
            }
            let needs = m.needs(p, false);
            let said: BTreeSet<&str> =
                d["needed"].as_array().unwrap().iter().map(|n| n["what"].as_str().unwrap()).collect();
            assert_eq!(said, needs, "{}: pull request {}", at(), p.id);
            for r in m.active() {
                let (good, all) = m.approvals(p, r);
                tally.discounted += all - good;
            }
            tally.conflicts += usize::from(needs.contains("conflicts"));
            if settled {
                assert_eq!(d["pull"]["needs_work"], m.needs_work(p), "{}: pull request {}", at(), p.id);
                let stuck = needs.is_empty() && p.auto.is_some_and(|a| m.may_write(a));
                assert!(!stuck, "{}: pull request {} is ready and did not merge", at(), p.id);
            }
        }
    }
    tally
}
