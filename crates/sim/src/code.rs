//! People and agents push to one repository, its rules change, checks report, and a queue lands
//! changes, on two servers whose store fails. A model written separately from the product says
//! which moves of a branch are allowed (G1, CODE-8).

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world;
use app::Signing;
use code::gate::{self, Merge, Move, Through};
use code::packs::Packs;
use files::store::Files;
use kernel::{Actor, Fault};
use objects::{Commit, Entry, Kind, Mode, Object, Oid, Person};
use serde_json::{Value, json};
use signatures::Signer;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub moved: usize,
    pub refused: usize,
    /// Moves of a branch whose rules require a check, which it had passed.
    pub checked: usize,
    /// Refused for want of a check and nothing else.
    pub unchecked: usize,
    pub queued: usize,
    pub waived: usize,
    /// Changes made on screen, and those refused because someone else had changed the same file.
    pub edited: usize,
    pub overtaken: usize,
    /// Refused for want of a signature, whatever else was missing.
    pub unsigned: usize,
    /// Refused only because the change touches critical code.
    pub critical: usize,
}

/// One rule, as the model keeps it.
#[derive(Clone)]
struct Rule {
    main_only: bool,
    report_only: bool,
    check: Option<&'static str>,
    queue: bool,
    approvals: u32,
    /// This many if the change touches critical code.
    critical: u32,
    linear: bool,
    signed: bool,
    managers: bool,
    rewrite: bool,
    delete: bool,
    /// The boss can waive approvals.
    bypass: bool,
}
struct Made {
    parents: Vec<Oid>,
    tree: Oid,
    /// What the file that says who owns code has in it.
    owners: usize,
    text: usize,
    signed: bool,
}
fn files_with(text: usize, owners: usize) -> [Object; 5] {
    let text = Object::new(Kind::Blob, format!("{text}").into_bytes());
    let owned = Object::new(Kind::Blob, format!("* @owner{owners}").into_bytes());
    let critical = Object::new(Kind::Blob, b"a.txt -- it says how much".to_vec());
    let file = |name: &str, o: &Object| Entry { mode: Mode::File, name: name.into(), id: o.id() };
    let folder = Object::from_tree(vec![file("critical", &critical)]);
    let mut entries = vec![file("a.txt", &text), Entry { mode: Mode::Folder, name: ".forge".into(), id: folder.id() }];
    if owners > 0 {
        entries.push(file("CODEOWNERS", &owned));
    }
    [Object::from_tree(entries), text, owned, critical, folder]
}
struct Model {
    default: String,
    commits: BTreeMap<Oid, Made>,
    order: Vec<Oid>,
    branches: BTreeMap<String, Oid>,
    rules: Vec<(String, Rule)>,
    passed: BTreeMap<(Oid, &'static str), bool>,
}
impl Model {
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
    /// The first branch pushed becomes the default one.
    fn is_first(&self, how: &How) -> bool {
        self.branches.is_empty() && *how == How::Push
    }
    /// Whether a move is allowed, and whether a missing check is the only thing against it.
    fn allows(&self, branch: &str, to: Option<Oid>, how: &How, by: By) -> (bool, bool) {
        self.judge(branch, to, how, by, true)
    }
    /// `critical` is off to see what would be allowed if no code were critical.
    fn judge(&self, branch: &str, to: Option<Oid>, how: &How, by: By, critical: bool) -> (bool, bool) {
        let from = self.branches.get(branch).copied();
        let default = if self.is_first(how) { branch } else { &self.default };
        let covering: Vec<&Rule> =
            self.rules.iter().map(|r| &r.1).filter(|r| !r.report_only && (!r.main_only || branch == "main")).collect();
        let Some(to) = to else {
            return (
                branch != default
                    && covering.iter().all(|r| r.delete)
                    && covering.iter().all(|r| !r.managers || by.boss),
                false,
            );
        };
        let new = self.history(to);
        let old = from.map(|f| self.history(f)).unwrap_or_default();
        let base = if from.is_some() {
            old.clone()
        } else {
            self.branches.get(default).map(|m| self.history(*m)).unwrap_or_default()
        };
        let before = from.or_else(|| self.branches.get(default).copied());
        let touches = critical && before.is_some_and(|b| self.commits[&b].text != self.commits[&to].text);
        let (mut other, mut check) = (true, true);
        for r in &covering {
            let waived = r.bypass && matches!(how, How::Merge { waive: true, .. });
            let approvals = match how {
                How::Push => 0,
                How::Merge { approvals, .. } => *approvals,
            };
            other &= !r.queue || matches!(how, How::Merge { queue: true, .. });
            other &= waived || approvals >= if touches { r.approvals.max(r.critical) } else { r.approvals };
            other &= !r.managers || by.boss || *how != How::Push;
            other &= r.rewrite || from.is_none_or(|f| new.contains(&f));
            other &= !r.linear || new.difference(&base).all(|c| self.commits[c].parents.len() < 2);
            other &= !r.signed || new.difference(&base).all(|c| self.commits[c].signed);
            if let Some(c) = r.check {
                check &= self.passed.get(&(self.commits[&to].tree, c)) == Some(&true);
            }
        }
        if branch == default || !covering.is_empty() {
            // Which code is critical is said from the first commit on, and that needs accepting too.
            let same = before.is_some_and(|b| self.commits[&b].owners == self.commits[&to].owners);
            let accepted = match how {
                // The first contents of all bring their rules. After that it takes a person.
                How::Push => by.boss && (by.person || before.is_none()),
                How::Merge { rules_accepted, .. } => *rules_accepted,
            };
            other &= same || accepted;
        }
        (other && check, other && !check)
    }
}
/// Whether the one who manages the repository moves a branch, and whether with their own sign-in.
#[derive(Clone, Copy)]
struct By {
    boss: bool,
    person: bool,
}
#[derive(PartialEq, Clone, Debug)]
enum How {
    Push,
    Merge { queue: bool, approvals: u32, waive: bool, rules_accepted: bool },
}

const REALM: &str = "code";
const CHECKS: [&str; 2] = ["test", "lint"];

/// Repeats something until the store answers, as a worker does after a restart.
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
    let store = Arc::new(FaultyStore::new(seed ^ 0x5eed, [0, 4, 12][rng.below(3)]));
    let files = Files::memory();
    let signing = || Signing::with(Signer::from_seed(&[1; 32]).unwrap()).unwrap();
    let server = || app::engine(store.clone(), files.clone()).with(signing());
    let mut servers = [server(), server()];
    let boss = Actor::member(&world::found(&servers[0], REALM).owner, "git");
    let ask = |s: &kernel::Engine, who: &Actor, op: &str, input: Value, key: String, now: u64| {
        // Rules are set on screen, by a person.
        let who = Actor { in_person: who.in_person || op.ends_with("_rule"), ..who.clone() };
        world::insist(s, REALM, &who, op, input, &key, now)
    };
    let m = ask(&servers[0], &boss, "access.add_member", json!({ "name": "Ada", "kind": "agent" }), "ada".into(), 1);
    let ada = Actor::member(m.unwrap().output["id"].as_str().unwrap(), "git");
    let made = ask(&servers[0], &boss, "code.create", json!({ "name": "app" }), "app".into(), 1).unwrap().output;
    let repo = made["id"].as_str().unwrap().to_owned();
    let give = json!({ "place": format!("repo:{repo}"), "to": { "member": ada.member }, "level": "write" });
    ask(&servers[0], &boss, "access.give", give, "give".into(), 1).unwrap();

    let key = Signer::from_seed(&[2; 32]).unwrap();
    let known = json!({ "name": "Ada's", "key": key.key().unwrap().text, "member": ada.member });
    ask(&servers[0], &boss, "code.add_key", known, "key".into(), 1).unwrap();

    let mut m = Model {
        default: "main".into(),
        commits: BTreeMap::new(),
        order: vec![],
        branches: BTreeMap::new(),
        rules: vec![],
        passed: BTreeMap::new(),
    };
    let mut tally = Tally::default();
    for step in 0..steps {
        let at = || format!("seed {seed}, step {step}");
        let now = 1000 + step as u64;
        let s = rng.below(2);
        if rng.one_in(15) {
            servers[s] = server();
        }
        let is_boss = rng.one_in(3);
        let by = By { boss: is_boss, person: is_boss && rng.one_in(2) };
        let who = &Actor { in_person: by.person, ..if is_boss { boss.clone() } else { ada.clone() } };
        let branch = ["main", "main", "topic", "wip"][rng.below(4)].to_owned();

        match rng.below(10) {
            // A rule is set, changed or ended.
            0 => {
                let new = Rule {
                    main_only: rng.one_in(2),
                    report_only: rng.one_in(4),
                    check: rng.one_in(2).then(|| CHECKS[rng.below(2)]),
                    queue: rng.one_in(4),
                    approvals: [0, 0, 0, 1, 2][rng.below(5)],
                    critical: [0, 0, 0, 0, 1, 2][rng.below(6)],
                    linear: rng.one_in(4),
                    signed: rng.one_in(4),
                    managers: rng.one_in(4),
                    rewrite: rng.one_in(2),
                    delete: rng.one_in(2),
                    bypass: rng.one_in(2),
                };
                let change =
                    if m.rules.len() > 2 || rng.one_in(3) { m.rules.first().map(|r| r.0.clone()) } else { None };
                if let Some(id) = change.as_ref().filter(|_| rng.one_in(2)) {
                    let input = json!({ "repo": repo, "id": id, "reason": "We agreed on it." });
                    ask(&servers[s], &boss, "code.remove_rule", input, format!("{step}"), now).unwrap();
                    m.rules.remove(0);
                    continue;
                }
                let input = json!({ "repo": repo, "id": change, "reason": "We agreed on it.", "rule": {
                    "pattern": if new.main_only { "main" } else { "**" }, "report_only": new.report_only,
                    "push": if new.managers { "managers" } else { "writers" }, "queue": new.queue,
                    "checks": new.check.into_iter().collect::<Vec<_>>(), "approvals": new.approvals, "critical": { "approvals": new.critical }, "linear": new.linear, "signed": new.signed,
                    "allow_rewrite": new.rewrite, "allow_delete": new.delete,
                    "bypass": if new.bypass { json!([{ "member": boss.member }]) } else { json!([]) },
                } });
                assert!(ask(&servers[s], &ada, "code.set_rule", input.clone(), format!("{step} no"), now).is_err());
                let r = ask(&servers[s], &boss, "code.set_rule", input, format!("{step}"), now).unwrap().output;
                m.rules.retain(|(id, _)| Some(id) != change.as_ref());
                m.rules.push((r["id"].as_str().unwrap().into(), new));
                // The product keeps them by identifier. The order makes no difference to either.
                m.rules.sort_by(|a, b| a.0.cmp(&b.0));
                continue;
            }
            // A check reports on some version, now and then changing what it said.
            1 | 2 => {
                if let Some(c) = m.order.get(rng.below(m.order.len())) {
                    let (tree, check, passed) = (m.commits[c].tree, CHECKS[rng.below(2)], !rng.one_in(4));
                    let repo = repo.clone();
                    until(|| {
                        let repo = repo.clone();
                        servers[s].system(REALM, "test", now, move |tx| {
                            let repo = code::ops::find(tx, &repo)?;
                            code::checks::report(tx, &repo, tree, check, passed, "run")?;
                            Ok(Value::Null)
                        })
                    })
                    .unwrap();
                    m.passed.insert((tree, check), passed);
                }
                continue;
            }
            // Someone edits a file on screen, on the branch or on a new one, having looked at it now
            // or earlier.
            3 => {
                let Some(tip) = m.branches.get(&branch).copied() else { continue };
                let saw = if rng.one_in(2) { tip } else { m.order[rng.below(m.order.len())] };
                let beside = ["main", "topic", "wip"][rng.below(3)];
                let beside = (rng.one_in(3) && !m.branches.contains_key(beside)).then(|| beside.to_owned());
                let parent = if beside.is_some() { saw } else { tip };
                let (text, owners) = (rng.below(6), m.commits[&parent].owners);
                let tree = files_with(text, owners)[0].id();
                let overtaken = m.commits[&saw].text != m.commits[&parent].text;
                let same = m.commits[&parent].text == text;
                // Stands for the commit until it is known.
                let new = Object::new(Kind::Blob, format!("edit {step}").into_bytes()).id();
                m.commits.insert(new, Made { parents: vec![parent], tree, owners, text, signed: true });
                let to = beside.clone().unwrap_or_else(|| branch.clone());
                let (allowed, _) = m.allows(&to, Some(new), &How::Push, by);
                let made = m.commits.remove(&new).unwrap();
                let input = json!({ "repo": repo, "branch": branch, "from": saw, "new_branch": beside, "message": "Edit",
                    "changes": [{ "do": "write", "path": "a.txt", "text": format!("{text}") }] });
                match ask(&servers[s], who, "code.edit", input, format!("{step}"), now) {
                    Ok(r) => {
                        assert!(allowed && !overtaken && !same, "{}: an edit of {to} was allowed", at());
                        let id: Oid = r.output["commit"].as_str().unwrap().parse().unwrap();
                        m.commits.insert(id, made);
                        m.order.push(id);
                        m.branches.insert(to, id);
                        tally.edited += 1;
                    }
                    Err(Fault::Refused(r)) => {
                        assert!(!allowed || overtaken || same, "{}: an edit of {to} was refused: {}", at(), r.message);
                        tally.overtaken += usize::from(overtaken);
                    }
                    Err(other) => panic!("{}: {other:?}", at()),
                }
                continue;
            }
            _ => {}
        }

        // A branch moves: to a new commit, an old one, or nowhere.
        let from = m.branches.get(&branch).copied();
        let mut received = None;
        let to = if rng.one_in(12) {
            None
        } else if m.order.is_empty() || !rng.one_in(3) {
            let mut parents: Vec<Oid> = from.filter(|_| !rng.one_in(6)).into_iter().collect();
            if !m.order.is_empty() && rng.one_in(4) {
                parents.push(m.order[rng.below(m.order.len())]);
                parents.dedup();
            }
            // Few different contents, so that a check can have passed on them before.
            let owners = match parents.first() {
                Some(p) if !rng.one_in(8) => m.commits[p].owners,
                _ => rng.below(2),
            };
            let (text, signed) = (rng.below(6), !rng.one_in(3));
            let [tree, a, owned, critical, folder] = files_with(text, owners);
            let ada = Person { name: "Ada".into(), email: "a@x".into(), at: step as i64, zone: 0 };
            let mut c = Commit {
                tree: tree.id(),
                parents: parents.clone(),
                author: ada.clone(),
                committer: ada,
                signature: None,
                message: format!("step {step}"),
            };
            if signed {
                c.signature = key.sign(&Object::from_commit(&c).data);
            }
            let c = Object::from_commit(&c);
            let id = c.id();
            let pack = Packs::new(files.clone()).keep(&repo, &[a, owned, critical, folder, tree.clone(), c]).unwrap();
            received = Some(
                until(|| {
                    let pack = pack.clone();
                    servers[s].act(REALM, "code.receive", who.clone(), now, move |tx| {
                        Ok(code::ops::push::received(tx, pack, vec![])?.id.into())
                    })
                })
                .unwrap()
                .output,
            );
            m.commits.insert(id, Made { parents, tree: tree.id(), owners, text, signed });
            Some(id)
        } else {
            Some(m.order[rng.below(m.order.len())])
        };
        let how = if received.is_some() || to.is_none() || rng.one_in(2) {
            How::Push
        } else {
            How::Merge {
                queue: rng.one_in(2),
                approvals: rng.below(3) as u32,
                waive: rng.one_in(3),
                rules_accepted: rng.one_in(2),
            }
        };
        if to == from {
            // Nothing to do, whatever the rules say. New objects stay out until they are needed.
            if let (Some(c), true) = (to, received.is_some()) {
                m.commits.remove(&c);
            }
            continue;
        }
        let (allowed, only_check) = m.allows(&branch, to, &how, by);
        let name = format!("refs/heads/{branch}");
        let moves = Move { name: name.clone(), from, to };
        let answer = match &how {
            How::Push => {
                let input = json!({ "repo": repo, "moves": [moves], "received": received });
                ask(&servers[s], who, "code.push", input, format!("{step}"), now)
            }
            How::Merge { queue, approvals, waive, rules_accepted } => {
                // Whoever asks for a merge counts approvals for each rule, by whether critical code changes.
                let before = m.branches.get(&branch).or_else(|| m.branches.get(&m.default));
                let touched = before.zip(to).map(|(before, to)| {
                    until(|| {
                        servers[s].look(REALM, boss.clone(), now, |v| {
                            gate::critical_touched(&code::ops::find(v, &repo)?.reader(v)?, *before, to)
                        })
                    })
                });
                let critical = touched.is_some_and(|t| !t.unwrap().0.is_empty());
                let asks = |r: &Rule| if critical { r.approvals.max(r.critical) } else { r.approvals };
                let have = |r: &&(String, Rule)| *approvals >= asks(&r.1);
                let merge = Merge {
                    untrusted: None,
                    queue: *queue,
                    approved: m.rules.iter().filter(have).map(|r| r.0.clone()).collect(),
                    evidenced: m.rules.iter().map(|r| r.0.clone()).collect(),
                    waived_by: waive.then(|| boss.member.clone()),
                    rules_accepted: *rules_accepted,
                    changes_checks: false,
                };
                let mut tries = 0;
                until(|| {
                    tries += 1;
                    let (repo, moves, merge) = (repo.clone(), moves.clone(), merge.clone());
                    servers[s].system(REALM, "test", now, move |tx| {
                        let repo = code::ops::find(tx, &repo)?;
                        // A worker looks whether it was already done before it tries again.
                        if tries > 1 && gate::current(tx, &repo, &moves.name)?.map(|r| r.target()) == moves.to {
                            return Ok(Value::Null);
                        }
                        gate::move_ref(tx, &repo, &moves, &Through::Merge(merge))?;
                        Ok(Value::Null)
                    })
                })
            }
        };
        match answer {
            Ok(_) => {
                assert!(allowed, "{}: {branch} moved from {from:?} to {to:?} by {how:?}", at());
                tally.moved += 1;
                if m.is_first(&how) {
                    m.default.clone_from(&branch);
                }
                match to {
                    Some(to) => {
                        m.branches.insert(branch.clone(), to);
                        if received.is_some() {
                            m.order.push(to);
                        }
                        // G1, said once more in its own words.
                        for (_, r) in
                            m.rules.iter().filter(|(_, r)| !r.report_only && (!r.main_only || branch == "main"))
                        {
                            if let Some(c) = r.check {
                                assert_eq!(m.passed.get(&(m.commits[&to].tree, c)), Some(&true), "{}", at());
                                tally.checked += 1;
                            }
                        }
                    }
                    None => drop(m.branches.remove(&branch)),
                }
                if let How::Merge { queue, waive, .. } = how {
                    tally.queued += usize::from(queue);
                    tally.waived += usize::from(waive);
                }
            }
            Err(Fault::Refused(r)) => {
                assert!(!allowed, "{}: {branch} from {from:?} to {to:?} by {how:?} was refused: {}", at(), r.message);
                tally.refused += 1;
                tally.unchecked += usize::from(only_check);
                tally.critical += usize::from(m.judge(&branch, to, &how, by, false).0);
                tally.unsigned += usize::from(r.message.contains("takes only signed commits"));
                if let (Some(c), true) = (to, received.is_some()) {
                    m.commits.remove(&c);
                }
            }
            Err(other) => panic!("{}: {other:?}", at()),
        }

        let seen = ask(&servers[rng.below(2)], &ada, "code.branches", json!({ "repo": repo }), String::new(), now);
        let seen: BTreeMap<String, Oid> = seen.unwrap().output["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| (b["name"].as_str().unwrap().into(), b["commit"].as_str().unwrap().parse().unwrap()))
            .collect();
        assert_eq!(seen, m.branches, "{}", at());
    }
    tally
}
