//! What a person or agent can do with a merge queue.

use crate::build::{self, keeps_out};
use crate::line::{self, Working, entry, look_soon, new_entry, note, removal};
use crate::model::*;
use crate::others::{Gives, others};
use code::Repo;
use code::gate;
use code::model::HEADS;
use kernel::access::Author;
use kernel::op::RefusalCode;
use kernel::tx::Page;
use kernel::*;
use objects::Oid;
use pulls::model::Bypass;
use pulls::ready::{self, Asking};
use pulls::{Pull, State as PullState};
use rules::queue::{self as rule, Repeat};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $flag:ident)*) => {
        pub struct $name;
        impl kernel::Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            $(const $flag: bool = true;)*
            type In = $in;
            type Out = $out;
        }
    };
}
pub fn register(r: Registry) -> Registry {
    r.query::<List>()
        .query::<Get>()
        .query::<One>()
        .query::<History>()
        .query::<Preview>()
        .query::<Measure>()
        .command::<Add>()
        .command::<Remove>()
        .command::<AllowTry>()
        .command::<LetCasesGo>()
        .command::<LetAgentsPause>()
        .command::<Prioritize>()
        .command::<Pause>()
        .command::<Resume>()
        .command::<Freeze>()
        .command::<Thaw>()
        .command::<Set>()
}

const MINUTE: u64 = 60_000;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

/// The queue of a branch.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Which {
    /// The repository, by name or identifier.
    pub repo: String,
    /// The default branch if left out.
    #[serde(default)]
    pub branch: Option<String>,
}
fn which(v: &View, repo: &str, branch: Option<String>) -> Result<(Repo, String), Fault> {
    let repo = code::ops::find(v, repo)?;
    let branch = branch.unwrap_or_else(|| repo.default_branch.clone());
    Ok((repo, branch))
}
fn reason(text: &str, what: &str) -> Result<String, Fault> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 1000 {
        return Err(Fault::invalid(format!("Give a reason for {what}, in at most 1,000 characters.")));
    }
    Ok(text.into())
}
fn needs_queue(v: &View, repo: &Repo, branch: &str) -> Result<bool, Fault> {
    Ok(build::rules(v, repo, branch)?.iter().any(|r| r.rule.queue))
}

/// A pull request, as short as a queue shows it.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueuePull")]
pub struct Brief {
    pub id: u64,
    pub title: String,
    pub author: Author,
    /// The version that was queued.
    pub head: Oid,
}
/// An entry, and where it stands.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueRow")]
pub struct Row {
    pub entry: Entry,
    pub pulls: Vec<Brief>,
    /// Its place in line, from 1. Absent once it is out.
    pub place: Option<u32>,
    /// Why it is where it is.
    pub why: String,
    /// When it should merge, in milliseconds since 1970, if everything passes and tests take as
    /// long as they usually do. Absent while nobody can tell.
    pub expected: Option<u64>,
}
fn briefs(v: &View, e: &Entry) -> Result<Vec<Brief>, Fault> {
    let mut out = Vec::new();
    for q in &e.pulls {
        if let Some(p) = v.get::<Pull>(&q.pull)? {
            out.push(Brief { id: p.id, title: p.title, author: p.author, head: q.head });
        }
    }
    Ok(out)
}
fn ended(v: &View, e: Entry) -> Result<Row, Fault> {
    let why = match (&e.removal, e.state) {
        (Some(r), _) => r.text.clone(),
        (_, State::Merged) => format!("It is on {}.", e.branch),
        _ => String::new(),
    };
    Ok(Row { pulls: briefs(v, &e)?, place: None, why, expected: None, entry: e })
}

/// Why each entry in line is where it is (MQ-9).
fn reasons(v: &View, w: &Working) -> Result<Vec<String>, Fault> {
    let l = &w.line;
    let retries = l.settings.retries;
    let mut out = Vec::new();
    let paused = l.is_paused(v.now());
    let mut ahead: Vec<u64> = Vec::new();
    let mut held = false;
    for g in &w.groups {
        let mut ids = Vec::new();
        for id in &g.entries {
            ids.extend(entry(v, id)?.ids());
        }
        let on = match &ahead[..] {
            [] => format!("what is on {}", l.branch),
            all => format!("what is on {} and {}", l.branch, line::named(all)),
        };
        let why = match g.verdict(retries) {
            Verdict::Testing if g.checks.iter().all(|c| c.verdict(retries) == Verdict::Passed) => format!(
                "Its checks passed on top of {on}. Evidence that {} asks for is still being made again on that version.",
                l.branch
            ),
            Verdict::Testing => {
                let left = g.checks.iter().filter(|c| c.verdict(retries) == Verdict::Testing).count();
                let again = g.checks.iter().any(|c| c.verdict(retries) == Verdict::Testing && !c.tries.is_empty());
                let done = g.checks.len() - left;
                let mut nobody = Vec::new();
                for c in &g.checks {
                    if unattended(v, g, c, retries)?.is_some() {
                        nobody.push(c.name.clone());
                    }
                }
                let again = if again { " A check that failed is being tried again." } else { "" };
                if nobody.is_empty() {
                    format!("Being tested on top of {on}. {done} of {} checks passed so far.{again}", g.checks.len())
                } else {
                    format!("Nothing runs {}, so it cannot pass.", line::listed(&nobody))
                }
            }
            Verdict::Passed if paused => "It passed. The queue is paused, so nothing merges.".into(),
            Verdict::Passed if l.is_frozen(v.now()) => "It passed. It merges when the freeze ends.".into(),
            Verdict::Passed if held => "It passed, and merges once everything ahead of it has.".into(),
            Verdict::Passed => "It passed, and is merging now.".into(),
            Verdict::Failed if g.entries.len() == 1 && g.rest_of.is_none() => {
                "It failed. What is ahead of it has to finish before that can count against it.".into()
            }
            Verdict::Failed => {
                "It was in a group that failed. Those ahead of it are tested by themselves first, to find out who is responsible.".into()
            }
            Verdict::Untested if paused => "The queue is paused, so nothing is tested.".into(),
            Verdict::Untested => format!("It is tested next, on top of {on}."),
        };
        out.extend(g.entries.iter().map(|_| why.clone()));
        ahead.extend(ids);
        held = true;
    }
    let failing = w.groups.iter().any(|g| g.verdict(retries) == Verdict::Failed);
    let busy = w.groups.iter().filter(|g| g.verdict(retries) == Verdict::Testing).count();
    let long = w.company_until(v)?.filter(|t| *t > v.now());
    let few = l.waiting.len() < l.settings.least as usize;
    for (i, id) in l.waiting.iter().enumerate() {
        let e = entry(v, id)?;
        if e.private {
            out.push(match i {
                0 if w.groups.is_empty() => {
                    "Something private is tested and merged by itself. What is behind it waits until that is done."
                        .into()
                }
                _ => "Something private. It is tested by itself once everything ahead of it is done.".into(),
            });
            continue;
        }
        let back = e.history.iter().rev().find_map(|n| match &n.what {
            Step::SentBack { why } => Some(why.clone()),
            _ => None,
        });
        let first = i < l.settings.most.max(1) as usize;
        let now = if paused {
            "The queue is paused, so nothing is tested.".into()
        } else if failing {
            "Something ahead of it failed. It is tested once that is sorted out.".to_owned()
        } else if busy >= l.settings.at_once.max(1) as usize {
            match first {
                true => "It is tested as soon as a test ahead of it ends.".into(),
                false => format!("{} for a test too.", count(i, "entry ahead of it waits", "entries ahead of it wait")),
            }
        } else if few && long.is_some() {
            format!(
                "It waits for others to be tested together with, at most {}.",
                count(l.settings.wait_minutes as usize, "minute", "minutes")
            )
        } else {
            "It is tested next.".into()
        };
        out.push(match back {
            Some(b) => format!("{b} {now}"),
            None => now,
        });
    }
    Ok(out)
}
fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}
/// Everyone in line.
fn rows(v: &View, w: &Working) -> Result<Vec<Row>, Fault> {
    let (why, expected) = (reasons(v, w)?, w.expected(v.now()));
    let mut out = Vec::new();
    for (((place, id), why), expected) in (1..).zip(w.order()).zip(why).zip(expected) {
        let e = entry(v, &id)?;
        out.push(Row { pulls: briefs(v, &e)?, place: Some(place), why, expected, entry: e });
    }
    Ok(out)
}

operation!(List: ListIn => ListOut, "queue.list", "Merge queues", "The branches that change only through a merge queue, with how many entries wait in each.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueListIn")]
pub struct ListIn {
    /// Only this repository, by name or identifier.
    #[serde(default)]
    pub repo: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueListOut")]
pub struct ListOut {
    pub queues: Vec<Short>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueShort")]
pub struct Short {
    pub repo: String,
    pub repo_name: String,
    pub branch: String,
    pub waiting: u32,
    pub testing: u32,
    pub paused: bool,
    pub frozen: bool,
    /// Checks that something in line waits for and that nothing runs. Until that is settled, it cannot merge.
    pub nobody_runs: BTreeSet<String>,
    /// Since when the first of those waits, in milliseconds since 1970.
    pub stuck_since: Option<u64>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<ListOut, Fault> {
        let mut found = BTreeMap::new();
        let mut add = |repo: &Repo, branch: &str, line: Option<&Line>| -> Result<(), Fault> {
            let (mut nobody_runs, mut stuck_since) = (BTreeSet::new(), None);
            let (waiting, testing) = match line {
                Some(l) => {
                    let w = Working::load(v, &l.repo, &l.branch)?;
                    for g in w.iter().flat_map(|w| &w.groups) {
                        for c in &g.checks {
                            if unattended(v, g, c, l.settings.retries)?.is_some() {
                                nobody_runs.insert(c.name.clone());
                                stuck_since = stuck_since.or(Some(g.at));
                            }
                        }
                    }
                    let inside = w.iter().flat_map(|w| &w.groups).map(|g| g.entries.len()).sum::<usize>();
                    (l.waiting.len(), inside)
                }
                None => (0, 0),
            };
            let s = Short {
                repo: repo.id.clone(),
                repo_name: repo.name.clone(),
                branch: branch.into(),
                waiting: waiting as u32,
                testing: testing as u32,
                paused: line.is_some_and(|l| l.is_paused(v.now())),
                frozen: line.is_some_and(|l| l.is_frozen(v.now())),
                nobody_runs,
                stuck_since,
            };
            found.insert((repo.name.clone(), repo.id.clone(), branch.to_owned()), s);
            Ok(())
        };
        let one = i.repo.map(|r| code::ops::find(v, &r)).transpose()?;
        if let Some(repo) = &one {
            for r in code::gate::names(v, repo, |r| r.branch().is_some())? {
                if let Some(branch) = r.name().strip_prefix(HEADS)
                    && needs_queue(v, repo, branch)?
                {
                    add(repo, branch, None)?;
                }
            }
        }
        let lines = match &one {
            Some(r) => v.list::<Line>(&(&r.id,), None, usize::MAX)?.items,
            None => v.list::<Line>(&(), None, usize::MAX)?.items,
        };
        for l in lines {
            let Some(repo) = v.get::<Repo>(&l.repo)? else { continue };
            if !l.groups.is_empty() || !l.waiting.is_empty() || needs_queue(v, &repo, &l.branch)? {
                add(&repo, &l.branch, Some(&l))?;
            }
        }
        Ok(ListOut { queues: found.into_values().collect() })
    }
}

/// One branch's queue, as it is now.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueNow")]
pub struct Queue {
    pub repo: String,
    pub repo_name: String,
    pub branch: String,
    /// The branch changes only through the queue.
    pub required: bool,
    /// The checks that have to pass.
    pub checks: Vec<String>,
    pub settings: Settings,
    pub paused: Option<Halt>,
    pub frozen: Option<Halt>,
    /// Until then no agent can pause it or freeze its merges, because one did so. Absent if they can.
    pub agents_from: Option<u64>,
    /// Everyone in line, the first to merge first.
    pub entries: Vec<Row>,
    /// What is being tested, in the same order.
    pub tests: Vec<Shown>,
    /// The latest that merged or left.
    pub recent: Vec<Row>,
    /// How long a test usually takes, in milliseconds.
    pub usual: Option<u64>,
    /// What you may do here: `read`, `write` or `manage`.
    pub access: access::names::LevelName,
    /// Pass as `expect` when changing it, to be refused if it changed in between.
    pub version: u64,
}
/// A test with what its checks come to.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueTestShown")]
pub struct Shown {
    pub test: Test,
    pub verdict: Verdict,
    pub checks: Vec<CheckShown>,
    /// Every run on this version.
    pub runs: Vec<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueCheckShown")]
pub struct CheckShown {
    pub name: String,
    pub verdict: Verdict,
    /// It failed and then passed on the same contents.
    pub unreliable: bool,
    /// How many times it failed on exactly these contents in earlier tests.
    pub failed_before: u32,
    /// Why nothing will say how it went, if no workflow gives this check here. The
    /// entry leaves when the time for its test is over.
    pub missing: Option<Gives>,
}
/// Why nobody is testing this, if that is so. What another service reports says so only once it does.
fn unattended(v: &View, t: &Test, c: &Check, retries: u32) -> Result<Option<Gives>, Fault> {
    let waits = t.begun && t.ended.is_none() && c.verdict(retries) == Verdict::Testing;
    if !waits || !c.tries.is_empty() || code::checks::unlabelled(&c.name).is_some() {
        return Ok(None);
    }
    let gives = v.as_system("only whether a workflow gives it, and not which", |v| {
        (others(v)?.gives)(v, &t.repo, &t.commit.to_string(), &c.name)
    })?;
    Ok(Some(gives).filter(|g| *g != Gives::Ready))
}
fn shown(v: &View, t: Test, retries: u32) -> Result<Shown, Fault> {
    let earlier = v.by::<Test>("tree", &(&t.repo, t.tree.to_string()), None, 100)?.items;
    let root = t.rest_of.clone().unwrap_or_else(|| t.id.clone());
    let failed = |c: &Check| {
        let other = earlier.iter().filter(|o| o.id != root && o.id != t.id && o.rest_of.is_none() && o.at <= t.at);
        let checks = other.flat_map(|o| &o.checks).filter(|o| o.name == c.name);
        let failures = checks.flat_map(|c| c.tries.iter().skip(c.carried as usize)).filter(|t| !t.passed).count();
        let known = c.tries.iter().take(c.carried as usize).filter(|t| !t.passed).count();
        failures.saturating_sub(known) as u32
    };
    let runs = v.as_system("runs are named here, and shown only to those who can see them", |v| {
        (others(v)?.runs)(v, &t.repo, &t.commit.to_string())
    })?;
    let mut checks = Vec::new();
    for c in &t.checks {
        checks.push(CheckShown {
            name: c.name.clone(),
            verdict: c.verdict(retries),
            unreliable: c.is_unreliable(),
            failed_before: failed(c),
            missing: unattended(v, &t, c, retries)?,
        });
    }
    let mut seen = Vec::new();
    for r in runs {
        if v.place_of(&format!("run:{r}"))?.is_some() {
            seen.push(r);
        }
    }
    Ok(Shown { verdict: t.verdict(retries), test: t, checks, runs: seen })
}
fn show(v: &View, repo: &Repo, branch: &str) -> Result<Queue, Fault> {
    let w = Working::open(v, repo, branch)?;
    let rules = build::rules(v, repo, branch)?;
    let required = rules.iter().any(|r| r.rule.queue);
    if !required && w.order().is_empty() && gate::current(v, repo, &format!("{HEADS}{branch}"))?.is_none() {
        return Err(Fault::not_found("branch with that name"));
    }
    let recent = v.by::<Entry>("ended", &(&repo.id, branch), None, 10)?.items;
    let mut took = w.line.took.clone();
    took.sort_unstable();
    let retries = w.line.settings.retries;
    Ok(Queue {
        repo: repo.id.clone(),
        repo_name: repo.name.clone(),
        branch: branch.into(),
        required,
        checks: build::required(&rules),
        entries: rows(v, &w)?,
        tests: w.groups.iter().map(|t| shown(v, t.clone(), retries)).collect::<Result<_, _>>()?,
        recent: recent.into_iter().map(|e| ended(v, e)).collect::<Result<_, _>>()?,
        usual: took.get(took.len() / 2).copied(),
        access: v.level(&repo.scope())?.into(),
        version: v.version(&w.line.subject())?,
        frozen: w.line.frozen.clone().filter(|_| w.line.is_frozen(v.now())),
        paused: w.line.paused.clone().filter(|_| w.line.is_paused(v.now())),
        agents_from: w.line.agents_from.filter(|from| *from > v.now()),
        settings: w.line.settings,
    })
}
operation!(Get: Which => Queue, "queue.get", "Merge queue", "The merge queue of a branch: who is in line and why, what is being tested on top of what, when each should merge, and what happened last.");
impl Query for Get {
    fn run(v: &View, i: Which) -> Result<Queue, Fault> {
        let (repo, branch) = which(v, &i.repo, i.branch)?;
        show(v, &repo, &branch)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueEntryIn")]
pub struct OneIn {
    /// The entry, by identifier.
    #[serde(default)]
    pub entry: Option<String>,
    /// Or the latest entry of this pull request.
    #[serde(default)]
    pub pull: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueEntryDetail")]
pub struct Detail {
    #[serde(flatten)]
    pub row: Row,
    /// Every test it was in, oldest first, and those that looked for the cause of its failure.
    pub tests: Vec<Shown>,
    /// How many times it had to leave before because a check failed or took too long, with the same
    /// contents of its own.
    pub failed_before: u32,
    /// After how many times it is refused until its contents change.
    pub limit: Option<u32>,
    /// Why it cannot be queued again with these contents, if it cannot. `queue.allow_try` lets it.
    pub too_often: Option<String>,
    /// Tests that failed before and kept it out because they were not tried again, by name, the
    /// first 20. They have to pass, or `queue.let_cases_go` accepts that they are gone.
    pub lost: Vec<String>,
}
fn detail(v: &View, e: Entry) -> Result<Detail, Fault> {
    let settings = line::settings(v, &e.repo, &e.branch)?;
    let mut ids: Vec<String> = Vec::new();
    for n in &e.history {
        if let Step::Testing { test } = &n.what
            && !ids.contains(test)
        {
            ids.push(test.clone());
        }
    }
    ids.extend(e.removal.iter().filter_map(|r| r.test.clone()).filter(|t| !ids.contains(t)).collect::<Vec<_>>());
    let mut tests = Vec::new();
    for id in ids {
        if let Some(t) = v.get::<Test>(&id)? {
            tests.push(t);
        }
    }
    // It was tested by itself on something else to find out what it does not go together with.
    if let Some(from) = e.ended {
        let later = v.by::<Test>("asks", &(&e.id,), None, usize::MAX)?.items;
        tests.extend(later.into_iter().filter(|t| t.at >= from));
    }
    let failed_before = match e.pulls.first() {
        Some(q) => line::failed_before(v, q, (&e.repo, &e.branch), e.automatic, e.at)? as u32,
        None => 0,
    };
    let mut too_often = None;
    for q in e.pulls.iter().filter(|_| e.state == State::Removed) {
        too_often = too_often.or(line::too_often(v, q, (&e.repo, &e.branch), e.automatic)?);
    }
    let limit = if e.automatic { settings.failures.or(Some(FAILURES)) } else { settings.failures };
    let row = match Working::load(v, &e.repo, &e.branch)?.filter(|_| !e.state.is_final()) {
        Some(w) => rows(v, &w)?.into_iter().find(|r| r.entry.id == e.id),
        None => None,
    };
    let row = row.map_or_else(|| ended(v, e), Ok)?;
    let tests = tests.into_iter().map(|t| shown(v, t, settings.retries)).collect::<Result<_, _>>()?;
    let mut names = BTreeSet::new();
    for q in &row.entry.pulls {
        names.extend(lost(v, &row.entry, q.pull)?.into_iter().map(|c| c.test));
    }
    let lost = names.into_iter().take(build::NAMED).collect();
    Ok(Detail { row, tests, failed_before, limit, too_often, lost })
}
operation!(One: OneIn => Detail, "queue.entry", "Queue entry", "One entry of a merge queue: where it stands and why, every test it was in, and everything that happened to it.");
impl Query for One {
    fn run(v: &View, i: OneIn) -> Result<Detail, Fault> {
        let e = match (i.entry, i.pull) {
            (Some(id), _) => entry(v, &id)?,
            (None, Some(p)) => {
                let all = v.by::<Entry>("pull", &(p,), None, 1)?.items;
                all.into_iter().next().ok_or_else(|| Fault::not_found("entry of this pull request in a merge queue"))?
            }
            _ => return Err(Fault::invalid("Give an entry, or a pull request.")),
        };
        detail(v, e)
    }
}

operation!(History: HistoryIn => Page<Row>, "queue.history", "Queue history", "What merged through a queue and what left it, newest first, with the reasons.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueHistoryIn")]
pub struct HistoryIn {
    pub repo: String,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for History {
    fn run(v: &View, i: HistoryIn) -> Result<Page<Row>, Fault> {
        let (repo, branch) = which(v, &i.repo, i.branch)?;
        let page = v.by::<Entry>("ended", &(&repo.id, &branch), i.after.as_deref(), 50)?;
        let items = page.items.into_iter().map(|e| ended(v, e)).collect::<Result<_, _>>()?;
        Ok(Page { items, next: page.next })
    }
}

/// Whoever may put an entry ahead of others: those who manage the repository, and those whom the
/// rules of the branch name (MQ-1, MQ-6, MQ-10).
fn may_reorder(v: &View, repo: &Repo, branch: &str) -> Result<(), Fault> {
    if v.level(&repo.scope())? >= Level::Manage {
        return Ok(());
    }
    code::fix::require_write(v, &repo.id)?;
    if named_in_rules(v, repo, branch)? {
        return Ok(());
    }
    v.require(&repo.scope(), Level::Manage)
}
fn named_in_rules(v: &View, repo: &Repo, branch: &str) -> Result<bool, Fault> {
    let rules = build::rules(v, repo, branch)?;
    for r in rules.iter().filter(|r| r.rule.queue) {
        if gate::includes(v, &r.rule.bypass, &v.actor().member)? {
            return Ok(true);
        }
    }
    Ok(false)
}

operation!(Add: AddIn => Detail, "queue.add", "Add to merge queue", "Puts a pull request in line to merge, once nothing else is missing. It is tested exactly as it will land, together with everything ahead of it.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueAddIn")]
pub struct AddIn {
    pub pull: u64,
    /// The last commit you looked at. Refused if there are newer ones.
    pub head: Oid,
    /// Also queue the pull requests that this one builds on. All of them land in one move, or none.
    #[serde(default)]
    pub stack: bool,
    /// Merge without the approvals or evidence that are missing, for this reason. Only people whom
    /// the branch's rules name can do this. It is tested all the same.
    #[serde(default)]
    pub bypass: Option<String>,
}
impl Command for Add {
    fn run(tx: &mut Tx, i: AddIn) -> Result<Detail, Fault> {
        let top = pulls::model::get(tx, i.pull)?;
        code::fix::require_write(tx, &top.repo)?;
        if top.head != i.head {
            return Err(Fault::conflict("There are newer commits. Look at them before you queue it."));
        }
        let mut chain = vec![top];
        while i.stack
            && let Some(p) = ready::below(tx, &chain[0])?
        {
            if chain.iter().any(|c| c.id == p.id) || chain.len() >= 50 {
                return Err(Fault::conflict(
                    "These pull requests go into each other's branches in a circle. Have one of them go into another branch.",
                ));
            }
            chain.insert(0, p);
        }
        for p in &chain {
            pulls::life::still_wanted(tx, p)?;
            match p.state {
                PullState::Queued => {
                    return Err(Fault::conflict(format!("Pull request {} is in the queue already.", p.id)));
                }
                PullState::Merged | PullState::Closed => {
                    return Err(Fault::conflict(format!("Pull request {} is finished.", p.id)));
                }
                _ => {}
            }
        }
        let repo = pulls::change::repo(tx, &chain[0].repo)?;
        let branch = chain[0].into.clone();
        if !needs_queue(tx, &repo, &branch)? {
            return Err(Fault::conflict(format!(
                "{branch} has no merge queue. Merge the pull request directly, or have someone who manages the repository turn the queue on in the branch's rules."
            )));
        }
        let bypass = match i.bypass {
            Some(r) => {
                let reason = reason(&r, "merging without what is missing")?;
                tx.allow(Action::AcceptRuleChange, &repo.scope())?;
                if !named_in_rules(tx, &repo, &branch)? {
                    return Err(Fault::conflict(
                        "The rules of this branch do not name you as someone who can merge without what is missing.",
                    ));
                }
                Some(Bypass { by: tx.actor().author(), reason })
            }
            None => None,
        };
        let mut below = pulls::change::tip(tx, &repo, &branch)?.unwrap_or(chain[0].head);
        let mut queued = Vec::new();
        for p in &chain {
            let own = build::own(tx, &repo, below, p.head)?;
            let q = Queued { pull: p.id, head: p.head, own };
            if let Some(why) = line::too_often(tx, &q, (&repo.id, &branch), false)? {
                return Err(Fault::conflict(why));
            }
            queued.push(q);
            below = p.head;
        }
        let mut e = new_entry(tx, &repo.id, &branch, queued, tx.actor().clone(), false);
        e.bypass = bypass;
        missing(tx, &e)?;
        tx.as_system("the pull requests go where their queue is", |tx| {
            for mut p in chain {
                pulls::life::enter_queue(tx, &mut p)?;
            }
            line::add(tx, &repo, e.clone())
        })?;
        detail(tx, e)
    }
}
/// Refuses an entry that something is missing for, and says what.
fn missing(tx: &mut Tx, e: &Entry) -> Result<(), Fault> {
    let waived_by = e.bypass.as_ref().map(|b| b.by.member.clone());
    let asking = Asking { waived_by, queue: true, ..Asking::default() };
    let mut all = Vec::new();
    for q in &e.pulls {
        let p = build::as_queued(tx, e, q)?;
        let s = tx.as_system("what is missing does not depend on who asks", |tx| ready::standing(tx, &p, &asking))?;
        // Within a stack only what lands counts, and that is tested as a whole.
        let alone = e.pulls.len() == 1;
        all.extend(s.items.into_iter().filter(|i| alone || keeps_out(i)));
    }
    if all.is_empty() {
        return Ok(());
    }
    let items = ready::visible(tx, all)?;
    let mut text: Vec<&str> = items.iter().map(|i| i.text.as_str()).collect();
    text.dedup();
    let refused = Fault::conflict(format!("This cannot be queued yet. {}", text.join(" ")))
        .with(serde_json::json!({ "needed": items }));
    let about = e.pulls.last().map(|q| pulls::model::subject(q.pull)).unwrap_or_default();
    Err(rulebook::because(tx, refused, &ready::rules_of(&items, &e.repo), &about, &Scope::repo(&e.repo))?)
}

/// An entry that is still in line.
fn in_line(v: &View, id: &str) -> Result<Entry, Fault> {
    let e = entry(v, id)?;
    match e.state {
        State::Merged => Err(Fault::conflict("This has merged already.")),
        State::Removed => Err(Fault::conflict("This is not in the queue any more.")),
        _ => Ok(e),
    }
}
operation!(AllowTry: AllowTryIn => Allowed, "queue.allow_try", "Allow one more try", "Lets a pull request into the merge queue once more although it failed too often with the same contents, for example because the machines that run checks had failed. If that try fails too, it is refused again.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueAllowTryIn")]
pub struct AllowTryIn {
    pub pull: u64,
    /// Kept on record.
    pub reason: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueAllowed")]
pub struct Allowed {
    pub pull: u64,
    /// The commit it can be queued at.
    pub head: Oid,
}
impl Command for AllowTry {
    fn run(tx: &mut Tx, i: AllowTryIn) -> Result<Allowed, Fault> {
        let p = pulls::model::get(tx, i.pull)?;
        tx.require(&Scope::repo(&p.repo), Level::Manage)?;
        let reason = reason(&i.reason, "allowing one more try")?;
        let repo = pulls::change::repo(tx, &p.repo)?;
        let below = pulls::change::tip(tx, &repo, &p.into)?.unwrap_or(p.head);
        let q = Queued { pull: p.id, head: p.head, own: build::own(tx, &repo, below, p.head)? };
        // A stack goes into another branch than most of its pull requests do, so see where these
        // contents failed.
        let mut branch = None;
        for e in tx.by::<Entry>("pull", &(p.id, true), None, usize::MAX)?.items {
            let to = (e.repo.as_str(), e.branch.as_str());
            if branch.is_none() && e.pulls.iter().any(|x| x.pull == p.id && x.own == q.own) {
                let refused = line::too_often(tx, &q, to, false)?.or(line::too_often(tx, &q, to, true)?);
                branch = refused.map(|_| e.branch.clone());
            }
        }
        let Some(branch) = branch else {
            return Err(Fault::conflict(
                "This can be queued as it is. One more try is for a pull request that failed too often with the same contents.",
            ));
        };
        let (repo, by) = (p.repo.clone(), tx.actor().author());
        tx.put(&Allowance { repo, branch: branch.clone(), pull: p.id, own: q.own, by, reason, at: tx.now() })?;
        let e = TryAllowed { repo: p.repo.clone(), branch, pull: p.id };
        tx.emit(&Scope::repo(&p.repo), &p.subject(), &e)?;
        Ok(Allowed { pull: p.id, head: p.head })
    }
}

operation!(LetCasesGo: LetCasesGoIn => CasesGone, "queue.let_cases_go", "Accept lost tests", "Accepts that tests which failed before for a pull request can no longer be tried, for example because they were removed on purpose. The pull request can then be queued without them. If one of them fails again later, it has to pass again.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueLetCasesGoIn")]
pub struct LetCasesGoIn {
    pub pull: u64,
    /// Kept on record.
    pub reason: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueCasesGone")]
pub struct CasesGone {
    pub pull: u64,
    /// The tests, by name.
    pub tests: Vec<String>,
}
/// What failed before for a pull request and kept its entry out of the branch because it was not
/// tried again, unless someone has accepted that since.
fn lost(v: &View, e: &Entry, pull: u64) -> Result<BTreeSet<Case>, Fault> {
    let mut all = BTreeSet::new();
    let why = e.removal.as_ref().filter(|r| r.cause == Cause::Untried);
    let Some(t) = why.and_then(|r| r.test.as_ref()).map(|t| v.get::<Test>(t)).transpose()?.flatten() else {
        return Ok(all);
    };
    // Whoever sees the entry sees the names of these tests on it. The runs may be hidden from them.
    v.as_system("what the queue asked its runs to try again", |v| {
        for c in &t.checks {
            for run in c.tries.iter().map(|t| &t.run).chain(&c.before) {
                let repeated = (others(v)?.repeated)(v, run, &c.name, pull)?;
                all.extend(repeated.into_iter().filter(|(_, r)| *r == Repeat::LeftOut).map(|(c, _)| c));
            }
        }
        Ok(all)
    })
}
impl Command for LetCasesGo {
    fn run(tx: &mut Tx, i: LetCasesGoIn) -> Result<CasesGone, Fault> {
        let p = pulls::model::get(tx, i.pull)?;
        tx.require(&Scope::repo(&p.repo), Level::Manage)?;
        let reason = reason(&i.reason, "accepting this")?;
        let last = tx.by::<Entry>("pull", &(p.id, true), None, usize::MAX)?.items.into_iter().max_by_key(|e| e.at);
        let cases = last.map(|e| lost(tx, &e, p.id)).transpose()?.unwrap_or_default();
        if cases.is_empty() {
            return Err(Fault::conflict(
                "No test has to be let go. This is for a pull request that left the queue because a test which failed before was not tried again.",
            ));
        }
        let (by, at) = (tx.actor().author(), tx.now());
        let tests: BTreeSet<String> = cases.iter().map(|c| c.test.clone()).collect();
        let e = CasesLetGo { repo: p.repo.clone(), pull: p.id, count: cases.len() as u64 };
        for case in cases {
            tx.put(&LetGo { repo: p.repo.clone(), pull: p.id, case, by: by.clone(), reason: reason.clone(), at })?;
        }
        tx.emit(&Scope::repo(&p.repo), &p.subject(), &e)?;
        Ok(CasesGone { pull: p.id, tests: tests.into_iter().collect() })
    }
}

operation!(Remove: RemoveIn => Detail, "queue.remove", "Remove from merge queue", "Takes an entry out of the queue. What is behind it is tested again without it. The pull request stays open.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueRemoveIn")]
pub struct RemoveIn {
    pub entry: String,
    /// Shown to its author.
    #[serde(default)]
    pub reason: Option<String>,
}
impl Command for Remove {
    fn run(tx: &mut Tx, i: RemoveIn) -> Result<Detail, Fault> {
        let e = in_line(tx, &i.entry)?;
        let me = tx.actor().author();
        let mut own = false;
        for q in &e.pulls {
            own |= pulls::model::get(tx, q.pull)?.is_author(&me.member);
        }
        if !own {
            tx.require(&Scope::repo(&e.repo), if e.private { Level::Manage } else { Level::Write })?;
        }
        let text = match i.reason {
            Some(r) => reason(&r, "taking it out")?,
            None => "Someone took it out of the queue.".into(),
        };
        let why = Removal { by: Some(me), ..removal(Cause::ByHand, text) };
        tx.as_system("everything behind it moves up", |tx| line::drop_entry(tx, &e, why))?;
        detail(tx, entry(tx, &e.id)?)
    }
}

/// What would happen if an entry had another priority.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueMoveOut")]
pub struct MoveOut {
    /// Its place now, from 1.
    pub place: u32,
    /// Its place afterwards.
    pub to: u32,
    /// How many entries have to be tested again.
    pub retested: u32,
}
fn outcome(v: &View, w: &Working, e: &Entry) -> Result<MoveOut, Fault> {
    let at = w.order().iter().position(|x| *x == e.id).ok_or_else(|| Fault::not_found("such entry in line"))?;
    let to = w.would_go(v, e, at)?;
    let retested = if to == at { 0 } else { w.retested(to) };
    Ok(MoveOut { place: at as u32 + 1, to: to as u32 + 1, retested: retested as u32 })
}
fn with(mut e: Entry, priority: Option<Priority>, urgent: Option<bool>) -> Entry {
    e.priority = priority.unwrap_or(e.priority);
    e.urgent = urgent.unwrap_or(e.urgent);
    e
}
operation!(Preview: PreviewIn => MoveOut, "queue.preview", "Try another priority", "Shows where an entry would go with another priority, or as an urgent fix, and how many entries would have to be tested again. Changes nothing.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueuePreviewIn")]
pub struct PreviewIn {
    pub entry: String,
    #[serde(default)]
    pub priority: Option<Priority>,
    /// Ahead of everything, whatever the limits.
    #[serde(default)]
    pub urgent: Option<bool>,
}
impl Query for Preview {
    fn run(v: &View, i: PreviewIn) -> Result<MoveOut, Fault> {
        let e = with(in_line(v, &i.entry)?, i.priority, i.urgent);
        let w = Working::load(v, &e.repo, &e.branch)?.ok_or_else(|| Fault::not_found("such queue"))?;
        outcome(v, &w, &e)
    }
}
operation!(Prioritize: PrioritizeIn => MoveOut, "queue.prioritize", "Change queue priority", "Gives an entry another priority, or puts an urgent fix ahead of everything, for a reason. An entry passes only those with a lower priority, and each of them only so many times.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueuePrioritizeIn")]
pub struct PrioritizeIn {
    pub entry: String,
    #[serde(default)]
    pub priority: Option<Priority>,
    /// Ahead of everything, whatever the limits.
    #[serde(default)]
    pub urgent: Option<bool>,
    pub reason: String,
}
impl Command for Prioritize {
    fn run(tx: &mut Tx, i: PrioritizeIn) -> Result<MoveOut, Fault> {
        let old = in_line(tx, &i.entry)?;
        let repo = pulls::change::repo(tx, &old.repo)?;
        may_reorder(tx, &repo, &old.branch)?;
        let reason = reason(&i.reason, "changing the order")?;
        let mut e = with(old.clone(), i.priority, i.urgent);
        if e == old {
            return Err(Fault::invalid("Choose another priority. It has this one already."));
        }
        let mut w = Working::open(tx, &repo, &e.branch)?;
        let out = outcome(tx, &w, &e)?;
        let by = tx.actor().author();
        let moved = Step::Moved { priority: e.priority, urgent: e.urgent, by, reason };
        note(&mut e, tx, moved);
        tx.as_system("whoever may change the order may move those behind", |tx| {
            tx.put(&e)?;
            w.insert(tx, &e, out.place as usize - 1)?;
            w.save(tx)?;
            look_soon(tx, &e.repo, &e.branch)
        })?;
        let ev = Moved {
            repo: e.repo.clone(),
            branch: e.branch.clone(),
            entry: e.id.clone(),
            pulls: e.ids(),
            priority: e.priority,
            urgent: e.urgent,
        };
        tx.emit(&repo.scope(), &e.subject(), &ev)?;
        Ok(out)
    }
}

/// Changes a queue, for someone who manages the repository.
fn manage(
    tx: &mut Tx,
    repo: &str,
    branch: Option<String>,
    change: impl FnOnce(&mut Tx, &mut Working) -> Result<(), Fault>,
) -> Result<Queue, Fault> {
    let (repo, branch) = which(tx, repo, branch)?;
    tx.require(&repo.scope(), Level::Manage)?;
    if gate::current(tx, &repo, &format!("{HEADS}{branch}"))?.is_none() {
        return Err(Fault::not_found("branch with that name"));
    }
    let mut w = Working::open(tx, &repo, &branch)?;
    change(tx, &mut w)?;
    w.save(tx)?;
    look_soon(tx, &repo.id, &branch)?;
    show(tx, &repo, &branch)
}
/// A pause or a freeze, set now. One by an agent ends by itself, and no agent sets another within
/// a day of it (MQ-10, FAC-28). `held` is what it replaces.
fn halt(tx: &Tx, line: &mut Line, held: Option<&Halt>, reason: String, until: Option<u64>) -> Result<Halt, Fault> {
    let now = tx.now();
    let agent = tx.get::<Member>(&tx.actor().member)?.is_some_and(|m| m.is_agent());
    if let Some(held) = held {
        // Else an agent could cut short what a person decided, or go on where another agent ended.
        if agent || held.by_agent {
            tx.allow(Action::ChangeRules, &line.scope())?;
        }
        agents_wait_from(line, held, now);
    }
    let hours = line.settings.agent_hours;
    let longest = if agent { u64::from(hours) * HOUR } else { 90 * DAY };
    if !rule::may_halt(agent, until, now, longest, line.agents_from) {
        let from = line.agents_from.filter(|from| agent && *from > now);
        return Err(match (from, until) {
            _ if agent && hours == 0 => Fault::refuse(
                RefusalCode::Forbidden,
                "The settings of this queue let no agent pause it or freeze its merges. Ask a person who manages the repository to do it.",
            ),
            (Some(from), _) => Fault::refuse(
                RefusalCode::Conflict,
                "An agent stopped this queue less than a day ago, so no agent can do it again yet. Ask a person who manages the repository to stop it, or to let agents do so with `queue.let_agents_pause`.",
            )
            .with(json!({ "agents_from": from })),
            (None, None) => Fault::invalid(format!(
                "What an agent stops has to go on by itself. Give the time it ends in `until`, at most {hours} hours from now. A person who manages the repository can pause without an end."
            )),
            (None, Some(_)) if agent => Fault::invalid(format!(
                "Choose an end that is between now and {hours} hours from now. Only a person can stop the queue for longer."
            )),
            (None, Some(_)) => Fault::invalid("Choose an end that is between now and 90 days from now."),
        });
    }
    if let Some(end) = until.filter(|_| agent) {
        line.agents_from = Some(rule::agents_again(end, DAY));
    }
    Ok(Halt { by: tx.actor().author(), reason, at: now, until, by_agent: agent })
}
/// When an agent's pause or freeze ends early, the day until the next one begins then. If a person
/// let agents set another, that stays.
fn agents_wait_from(line: &mut Line, ended: &Halt, now: u64) {
    if ended.by_agent {
        line.agents_from = line.agents_from.map(|from| from.min(rule::agents_again(now, DAY)));
    }
}
fn delay(tx: &mut Tx, w: &Working, count: fn(&mut Delays) -> &mut u32) -> Result<(), Fault> {
    for id in w.order() {
        let mut e = entry(tx, &id)?;
        *count(&mut e.delays) += 1;
        tx.put(&e)?;
    }
    Ok(())
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueuePauseIn")]
pub struct PauseIn {
    pub repo: String,
    #[serde(default)]
    pub branch: Option<String>,
    /// When the queue goes on by itself, in milliseconds since 1970, at most 90 days from now. An
    /// agent has to give this, at most as far away as the settings allow, which is a day unless a
    /// person changed it. Left out by a person, the pause lasts until someone ends it.
    #[serde(default)]
    pub until: Option<u64>,
    /// Everyone who has something in line sees this.
    pub reason: String,
}
operation!(Pause: PauseIn => Queue, "queue.pause", "Pause merge queue", "Stops testing and merging until a time you set, or until someone resumes the queue. Everyone keeps their place, and tests that run already go on. A pause by an agent ends after a day at most, unless the settings say otherwise. Only a person can make it longer, by pausing again while it lasts, or let an agent set another within a day of it.");
impl Command for Pause {
    fn run(tx: &mut Tx, i: PauseIn) -> Result<Queue, Fault> {
        manage(tx, &i.repo, i.branch, |tx, w| {
            let held = w.line.paused.clone().filter(|_| w.line.is_paused(tx.now()));
            if held.as_ref().is_some_and(|h| !h.by_agent) {
                return Err(Fault::conflict("This queue is paused already."));
            }
            let reason = reason(&i.reason, "pausing the queue")?;
            w.line.paused = Some(halt(tx, &mut w.line, held.as_ref(), reason, i.until)?);
            if held.is_none() {
                delay(tx, w, |d| &mut d.pauses)?;
            }
            let e = Paused { repo: w.line.repo.clone(), branch: w.line.branch.clone(), until: i.until };
            tx.emit(&w.line.scope(), &w.line.subject(), &e)
        })
    }
}
operation!(Resume: Which => Queue, "queue.resume", "Resume merge queue", "Lets a paused queue go on where it was.");
impl Command for Resume {
    fn run(tx: &mut Tx, i: Which) -> Result<Queue, Fault> {
        manage(tx, &i.repo, i.branch, |tx, w| {
            let Some(ended) = w.line.paused.take() else {
                return Err(Fault::conflict("This queue is not paused."));
            };
            agents_wait_from(&mut w.line, &ended, tx.now());
            let e = Resumed { repo: w.line.repo.clone(), branch: w.line.branch.clone() };
            tx.emit(&w.line.scope(), &w.line.subject(), &e)
        })
    }
}
operation!(Freeze: FreezeIn => Queue, "queue.freeze", "Freeze merging", "Merges nothing through the queue until a time you set. Testing goes on, so whatever passed merges when the freeze ends. Freezing again while it lasts changes its end, which only a person can do if an agent is involved. A freeze by an agent ends after a day at most, unless the settings say otherwise, and only a person can let an agent set another within a day of it.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueFreezeIn")]
pub struct FreezeIn {
    pub repo: String,
    #[serde(default)]
    pub branch: Option<String>,
    /// Milliseconds since 1970, at most 90 days from now. For an agent, at most as far away as the
    /// settings allow, which is a day unless a person changed it.
    pub until: u64,
    /// Everyone who has something in line sees this.
    pub reason: String,
}
impl Command for Freeze {
    fn run(tx: &mut Tx, i: FreezeIn) -> Result<Queue, Fault> {
        manage(tx, &i.repo, i.branch, |tx, w| {
            let reason = reason(&i.reason, "freezing merges")?;
            let held = w.line.frozen.clone().filter(|_| w.line.is_frozen(tx.now()));
            let halt = halt(tx, &mut w.line, held.as_ref(), reason, Some(i.until))?;
            if held.is_none() {
                delay(tx, w, |d| &mut d.freezes)?;
            }
            w.line.frozen = Some(halt);
            let e = Frozen { repo: w.line.repo.clone(), branch: w.line.branch.clone(), until: i.until };
            tx.emit(&w.line.scope(), &w.line.subject(), &e)
        })
    }
}
operation!(Thaw: Which => Queue, "queue.thaw", "End freeze", "Lets the queue merge again before the freeze would have ended.");
impl Command for Thaw {
    fn run(tx: &mut Tx, i: Which) -> Result<Queue, Fault> {
        manage(tx, &i.repo, i.branch, |tx, w| {
            let Some(ended) = w.line.frozen.take() else {
                return Err(Fault::conflict("Merging is not frozen here."));
            };
            agents_wait_from(&mut w.line, &ended, tx.now());
            let e = Thawed { repo: w.line.repo.clone(), branch: w.line.branch.clone() };
            tx.emit(&w.line.scope(), &w.line.subject(), &e)
        })
    }
}
operation!(LetAgentsPause: Which => Queue, "queue.let_agents_pause", "Let agents pause again", "Lets an agent pause the queue or freeze its merges once more, though one did so within the last day. Only a person who manages the repository can do this.");
impl Command for LetAgentsPause {
    fn run(tx: &mut Tx, i: Which) -> Result<Queue, Fault> {
        manage(tx, &i.repo, i.branch, |tx, w| {
            tx.allow(Action::ChangeRules, &w.line.scope())?;
            if w.line.agents_from.take().is_none_or(|from| from <= tx.now()) {
                return Err(Fault::conflict("Agents do not have to wait here, so there is nothing to let them do."));
            }
            let e = AgentsLet { repo: w.line.repo.clone(), branch: w.line.branch.clone() };
            tx.emit(&w.line.scope(), &w.line.subject(), &e)
        })
    }
}
operation!(Set: SetIn => Queue, "queue.set", "Change queue settings", "Sets how many entries are tested together, how long they wait for company, how often a failed check is tried again, and the other limits. Leave out what stays. Only a person can do this. Anyone else can propose it with `rules.propose`.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueSetIn")]
pub struct SetIn {
    pub repo: String,
    #[serde(default)]
    pub branch: Option<String>,
    /// The most entries tested and merged together, from 1 to 50.
    #[serde(default)]
    pub most: Option<u32>,
    /// Wait until there are this many to test together. At most `most`.
    #[serde(default)]
    pub least: Option<u32>,
    /// But no longer than this many minutes. At most a day.
    #[serde(default)]
    pub wait_minutes: Option<u32>,
    /// How many groups are tested at the same time, from 1 to 20.
    #[serde(default)]
    pub at_once: Option<u32>,
    /// How many times a failed check is tried again on the same contents, up to 10.
    #[serde(default)]
    pub retries: Option<u32>,
    /// How many times later entries may go ahead of one, up to 100.
    #[serde(default)]
    pub overtakes: Option<u32>,
    /// How many times a pull request can leave because a check failed or took too long, before its
    /// own contents have to change. 0 for no limit, except for those that merge with no person
    /// involved.
    #[serde(default)]
    pub failures: Option<u32>,
    /// A test that takes longer than this has failed. At most a day.
    #[serde(default)]
    pub test_minutes: Option<u32>,
    /// How many hours a pause or a freeze by an agent can last, up to 2160, which is 90 days. 0 so
    /// that agents cannot set one.
    #[serde(default)]
    pub agent_hours: Option<u32>,
    /// Why, for whoever it affects.
    pub reason: String,
}
impl SetIn {
    /// These settings with what was asked for, if that makes sense.
    fn on(&self, now: &Settings) -> Result<Settings, Fault> {
        let mut s = now.clone();
        for (to, new, least, most, what) in [
            (&mut s.most, self.most, 1, 50, "The largest group"),
            (&mut s.least, self.least, 1, 50, "The smallest group"),
            (&mut s.wait_minutes, self.wait_minutes, 0, 1440, "The longest wait in minutes"),
            (&mut s.at_once, self.at_once, 1, 20, "The number of tests at the same time"),
            (&mut s.retries, self.retries, 0, 10, "The number of further tries"),
            (&mut s.overtakes, self.overtakes, 0, 100, "The number of times one can be overtaken"),
            (&mut s.test_minutes, self.test_minutes, 1, 1440, "The longest test in minutes"),
            (&mut s.agent_hours, self.agent_hours, 0, 2160, "The longest pause by an agent in hours"),
        ] {
            let Some(n) = new else { continue };
            if n < least || n > most {
                return Err(Fault::invalid(format!("{what} can be {least} to {most}.")));
            }
            *to = n;
        }
        if let Some(n) = self.failures {
            s.failures = Some(n).filter(|n| *n > 0);
        }
        if s.least > s.most {
            return Err(Fault::invalid(
                "The smallest group cannot be larger than the largest. Lower one or raise the other.",
            ));
        }
        Ok(s)
    }
}
impl Command for Set {
    fn run(tx: &mut Tx, i: SetIn) -> Result<Queue, Fault> {
        manage(tx, &i.repo, i.branch.clone(), |tx, w| {
            // How often a failed check may be tried again decides what counts as passed (FAC-28).
            tx.allow(Action::ChangeRules, &w.line.scope())?;
            w.line.settings = i.on(&w.line.settings)?;
            let id = rule_id(&w.line.repo, &w.line.branch);
            let version = tx.get::<rulebook::Rule>(&id)?.map_or(0, |r| r.steps.len() as u64) + 1;
            let place = w.line.scope();
            rulebook::saved(tx, rulebook::Saving { id, place, version, reason: &i.reason, removed: false })?;
            let e = Changed { repo: w.line.repo.clone(), branch: w.line.branch.clone() };
            tx.emit(&w.line.scope(), &w.line.subject(), &e)
        })
    }
}
fn rule_id(repo: &str, branch: &str) -> String {
    format!("queue:{repo}/{branch}")
}
/// These settings, for proposing a change and for the page that lists all rules.
pub const RULES: rulebook::Kind =
    rulebook::Kind { name: "queue", ops: &[Set::NAME], about, set, now, copy: Some(copy), also: None };

fn read(input: &Value) -> Result<SetIn, Fault> {
    serde_json::from_value(input.clone())
        .map_err(|e| Fault::invalid(format!("These are not settings for a merge queue: {e}.")))
}
fn settings_of(v: &View, repo: &Repo, branch: &str) -> Result<Settings, Fault> {
    let line = v.get::<Line>(&(repo.id.clone(), branch.to_owned()))?;
    Ok(line.map(|l| l.settings).unwrap_or_default())
}
fn about(v: &View, _: &str, input: &Value) -> Result<rulebook::About, Fault> {
    let i = read(input)?;
    let (repo, branch) = which(v, &i.repo, i.branch.clone())?;
    let next = i.on(&settings_of(v, &repo, &branch)?)?;
    let rule = Some(rule_id(&repo.id, &branch));
    Ok(rulebook::About { place: repo.scope(), rule, reads: reads(&repo, &branch, &next) })
}
fn set(tx: &mut Tx, _: &str, input: Value) -> Result<String, Fault> {
    let i = read(&input)?;
    let (repo, branch) = which(tx, &i.repo, i.branch.clone())?;
    Set::run(tx, i)?;
    Ok(rule_id(&repo.id, &branch))
}
fn now(v: &View, r: &rulebook::Rule) -> Result<rulebook::Reads, Fault> {
    let named = r.id.strip_prefix("queue:").and_then(|id| id.split_once('/'));
    let (repo, branch) = named.ok_or_else(|| Fault::Broken("queue: a rule names no branch".into()))?;
    let repo = code::ops::find(v, repo)?;
    Ok(reads(&repo, branch, &settings_of(v, &repo, branch)?))
}
/// Only those of the default branch, as a new repository has no other.
fn copy(v: &View, r: &rulebook::Rule, to: &str) -> Result<Option<Value>, Fault> {
    let Some((repo, branch)) = r.id.strip_prefix("queue:").and_then(|id| id.split_once('/')) else { return Ok(None) };
    let repo = code::ops::find(v, repo)?;
    if branch != repo.default_branch {
        return Ok(None);
    }
    let s = settings_of(v, &repo, branch)?;
    let set = SetIn {
        repo: to.into(),
        branch: None,
        most: Some(s.most),
        least: Some(s.least),
        wait_minutes: Some(s.wait_minutes),
        at_once: Some(s.at_once),
        retries: Some(s.retries),
        overtakes: Some(s.overtakes),
        failures: Some(s.failures.unwrap_or(0)),
        test_minutes: Some(s.test_minutes),
        agent_hours: Some(s.agent_hours),
        reason: String::new(),
    };
    Ok(Some(json!(set)))
}
fn reads(repo: &Repo, branch: &str, s: &Settings) -> rulebook::Reads {
    let count = |n: u32, one: &str, many: &str| if n == 1 { one.to_owned() } else { format!("{n} {many}") };
    let mut says = vec![match s.retries {
        0 => "A failed check is not tried again.".to_owned(),
        n => format!("A failed check is tried again up to {}.", count(n, "once", "times")),
    }];
    says.push(match s.failures {
        Some(n) => format!(
            "After failing {} a pull request has to change before it can be queued again.",
            count(n, "once", "times")
        ),
        None => "A pull request can be queued again however often it failed.".into(),
    });
    says.push(match s.most {
        1 => "Each entry is tested and merged by itself.".into(),
        n => format!("Up to {n} entries are tested and merged together."),
    });
    if s.least > 1 {
        let wait = count(s.wait_minutes, "a minute", "minutes");
        says.push(format!("The queue waits up to {wait} until there are {} to test together.", s.least));
    }
    says.push(match s.at_once {
        1 => "One test runs at a time.".into(),
        n => format!("Up to {n} tests run at the same time."),
    });
    says.push(match s.overtakes {
        0 => "Only an urgent fix goes ahead of an entry.".into(),
        n => format!("Others can go ahead of an entry up to {}.", count(n, "once", "times")),
    });
    says.push(format!("A test that takes longer than {} has failed.", count(s.test_minutes, "a minute", "minutes")));
    says.push(match s.agent_hours {
        0 => "An agent cannot pause it or freeze its merges.".into(),
        n => format!("What an agent pauses or freezes goes on after {} at most.", count(n, "an hour", "hours")),
    });
    let title = format!("Merge queue of {}, {branch}", repo.name);
    rulebook::Reads { title, says, address: format!("/queue/{}/settings/{branch}", repo.id) }
}

operation!(Measure: MeasureIn => Measures, "queue.measures", "Queue measures", "How a merge queue did over a time: how long merging took, how much failed and why, how often entries were tested again, and what it cost.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueMeasuresIn")]
pub struct MeasureIn {
    pub repo: String,
    #[serde(default)]
    pub branch: Option<String>,
    /// How many days back, from 1 to 90. 14 if left out.
    #[serde(default)]
    pub days: Option<u32>,
}
#[derive(Default, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueMeasures")]
pub struct Measures {
    /// Milliseconds since 1970.
    pub since: u64,
    pub all: Totals,
    /// The same for each day, oldest first. Days begin at midnight UTC.
    pub days: Vec<Daily>,
    pub causes: Vec<CauseCount>,
    /// Checks that failed and then passed on the same contents, most often first.
    pub unreliable: Vec<CheckCount>,
}
#[derive(Default, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueTotals")]
pub struct Totals {
    pub merged: u32,
    pub removed: u32,
    /// From being queued to being merged, in milliseconds: half of them took no longer than this.
    pub usual_time: Option<u64>,
    /// And nine of ten no longer than this.
    pub long_time: Option<u64>,
    pub tests: u32,
    /// Tests that failed.
    pub failed: u32,
    /// How many times an entry had to be tested once more.
    pub retests: u32,
    /// In millionths of a dollar.
    pub cost: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueDay")]
pub struct Daily {
    /// Milliseconds since 1970.
    pub day: u64,
    #[serde(flatten)]
    pub totals: Totals,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueCauseCount")]
pub struct CauseCount {
    pub cause: Cause,
    pub times: u32,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueCheckCount")]
pub struct CheckCount {
    pub check: String,
    pub times: u32,
}
fn totals(entries: &[&Entry], tests: &[&Test]) -> Totals {
    let mut took: Vec<u64> = entries
        .iter()
        .filter(|e| e.state == State::Merged)
        .filter_map(|e| Some(e.ended?.saturating_sub(e.at)))
        .collect();
    took.sort_unstable();
    let share = |of: usize| took.get((took.len() * of).div_ceil(10).saturating_sub(1)).copied();
    let real = || tests.iter().filter(|t| !t.asks);
    Totals {
        merged: took.len() as u32,
        removed: entries.iter().filter(|e| e.state == State::Removed).count() as u32,
        usual_time: share(5),
        long_time: share(9),
        tests: real().count() as u32,
        failed: real().filter(|t| t.passed == Some(false)).count() as u32,
        retests: entries.iter().map(|e| e.tests.saturating_sub(1)).sum(),
        cost: tests.iter().map(|t| t.cost).sum(),
    }
}
/// Everything of one kind since a time, from an index with the newest first.
fn since<R: Record>(v: &View, index: &str, of: (&str, &str), at: impl Fn(&R) -> bool) -> Result<Vec<R>, Fault> {
    let (mut out, mut after) = (Vec::new(), None);
    loop {
        let page = v.by::<R>(index, &of, after.as_deref(), 200)?;
        for r in page.items {
            if !at(&r) {
                return Ok(out);
            }
            out.push(r);
        }
        after = page.next;
        if after.is_none() {
            return Ok(out);
        }
    }
}
impl Query for Measure {
    fn run(v: &View, i: MeasureIn) -> Result<Measures, Fault> {
        let (repo, branch) = which(v, &i.repo, i.branch)?;
        let days = u64::from(i.days.unwrap_or(14));
        if days == 0 || days > 90 {
            return Err(Fault::invalid("Choose 1 to 90 days."));
        }
        let first = (v.now() / DAY).saturating_sub(days - 1) * DAY;
        let of = (repo.id.as_str(), branch.as_str());
        let entries = since::<Entry>(v, "ended", of, |e| e.ended.is_some_and(|t| t >= first))?;
        let tests = since::<Test>(v, "at", of, |t| t.at >= first)?;
        let on = |from: u64, to: u64| {
            let e: Vec<&Entry> = entries.iter().filter(|e| e.ended.is_some_and(|t| from <= t && t < to)).collect();
            let t: Vec<&Test> = tests.iter().filter(|t| from <= t.at && t.at < to).collect();
            totals(&e, &t)
        };
        let (mut causes, mut checks) = (BTreeMap::new(), BTreeMap::new());
        for c in entries.iter().filter_map(|e| Some(e.removal.as_ref()?.cause)) {
            *causes.entry(c).or_insert(0) += 1;
        }
        for c in tests.iter().flat_map(|t| &t.checks).filter(|c| c.is_unreliable()) {
            *checks.entry(c.name.clone()).or_insert(0) += 1;
        }
        let mut causes: Vec<_> = causes.into_iter().map(|(cause, times)| CauseCount { cause, times }).collect();
        causes.sort_by_key(|c| std::cmp::Reverse(c.times));
        let mut unreliable: Vec<_> = checks.into_iter().map(|(check, times)| CheckCount { check, times }).collect();
        unreliable.sort_by_key(|c| std::cmp::Reverse(c.times));
        let each = (0..days).map(|d| first + d * DAY);
        Ok(Measures {
            since: first,
            all: on(first, u64::MAX),
            days: each.map(|day| Daily { day, totals: on(day, day + DAY) }).collect(),
            causes,
            unreliable,
        })
    }
}
