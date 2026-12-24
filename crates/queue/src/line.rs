//! Moves a queue on. What to do next is decided by `rules::queue`. Everything here runs as the
//! system, in a commit of its own that a timer begins, except for what someone asks for directly.

use crate::build;
use crate::cause;
use crate::hidden;
use crate::model::*;
use crate::others::others;
use code::Repo;
use code::gate::{self, Merge, Move, Through};
use code::model::HEADS;
use kernel::*;
use objects::Source;
use pulls::Pull;
use pulls::change;
use pulls::model::{Condition, Landed, Met, Passed, RuleUsed};
use rules::queue::{self as rule, Group, Next, Now, Sizes};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Rings when a queue may have something to do.
pub const LOOK: &str = "queue.look";
pub(crate) const MINUTE: u64 = 60_000;
/// How many tests an expected time is worked out from.
const TOOK: usize = 20;

/// Looks at a queue right after this commit.
pub fn look_soon(tx: &mut Tx, repo: &str, branch: &str) -> Result<(), Fault> {
    look_at(tx, repo, branch, tx.now())
}
fn look_at(tx: &mut Tx, repo: &str, branch: &str, at: u64) -> Result<(), Fault> {
    tx.at(LOOK, &Scope::repo(repo), json!({ "repo": repo, "branch": branch }), at).map(drop)
}
pub(crate) fn on_look(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let text = |k: &str| payload[k].as_str().unwrap_or_default().to_owned();
    match Working::load(tx, &text("repo"), &text("branch"))? {
        Some(w) => w.go(tx),
        None => Ok(()),
    }
}

pub fn entry(v: &View, id: &str) -> Result<Entry, Fault> {
    v.get::<Entry>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such entry in a merge queue"))
}
/// The entry that a pull request is in now.
pub fn entry_of(v: &View, pull: u64) -> Result<Option<Entry>, Fault> {
    Ok(v.by::<Entry>("pull", &(pull, false), None, 1)?.items.into_iter().next())
}
pub(crate) fn step(e: &mut Entry, cause: rule::Cause) -> Result<(), Fault> {
    let to = rule::moved(e.state.into(), cause);
    e.state = to.ok_or_else(|| Fault::Broken(format!("queue: {cause:?} from {:?}", e.state)))?.into();
    Ok(())
}
pub(crate) fn note(e: &mut Entry, tx: &Tx, what: Step) {
    e.history.push(Note { at: tx.now(), what });
}

/// A queue with the groups being tested.
pub struct Working {
    pub line: Line,
    pub groups: Vec<Test>,
    pub repo: Repo,
}
impl Working {
    pub fn load(v: &View, repo: &str, branch: &str) -> Result<Option<Working>, Fault> {
        let Some(repo) = v.get::<Repo>(&repo.to_owned())? else { return Ok(None) };
        let Some(line) = v.get::<Line>(&(repo.id.clone(), branch.to_owned()))? else { return Ok(None) };
        let mut groups = Vec::new();
        for id in &line.groups {
            groups.push(v.get::<Test>(id)?.ok_or_else(|| Fault::Broken("queue: a test is missing".into()))?);
        }
        Ok(Some(Working { line, groups, repo }))
    }
    /// The queue of a branch, which comes to be when it is first needed.
    pub fn open(v: &View, repo: &Repo, branch: &str) -> Result<Working, Fault> {
        let known = Working::load(v, &repo.id, branch)?;
        if let Some(w) = known {
            return Ok(w);
        }
        let mut line = Line::new(&repo.id, branch);
        if let Some(of) = code::fix::original(v, &repo.id)? {
            line.settings =
                v.as_system("a fix waits and tries as often as all else", |v| settings(v, &of.id, branch))?;
        }
        Ok(Working { line, groups: vec![], repo: repo.clone() })
    }
    pub fn save(mut self, tx: &mut Tx) -> Result<(), Fault> {
        self.line.groups = self.groups.iter().map(|g| g.id.clone()).collect();
        for g in &self.groups {
            tx.put(g)?;
        }
        tx.put(&self.line)?;
        hidden::keep_place(tx, &self.line)
    }
    pub(crate) fn retries(&self) -> u32 {
        self.line.settings.retries
    }
    /// The groups as the rule sees them.
    pub fn row(&self) -> Vec<Group> {
        let one = |t: &Test| Group { size: t.entries.len(), verdict: t.verdict(self.retries()).into() };
        self.groups.iter().map(one).collect()
    }
    /// Every entry, in the order in which they land.
    pub fn order(&self) -> Vec<String> {
        self.groups.iter().flat_map(|g| &g.entries).chain(&self.line.waiting).cloned().collect()
    }
    pub fn now(&self, now: u64) -> Now {
        let open = !self.line.is_paused(now);
        Now { open, merging: !self.line.is_frozen(now), at_once: self.line.settings.at_once.max(1) as usize }
    }

    /// Does everything there is to do now.
    fn go(mut self, tx: &mut Tx) -> Result<(), Fault> {
        if self.line.frozen.is_some() && !self.line.is_frozen(tx.now()) {
            self.line.frozen = None;
        }
        if self.line.paused.is_some() && !self.line.is_paused(tx.now()) {
            self.line.paused = None;
        }
        loop {
            self.settle(tx)?;
            if !hidden::has_turn(tx, &self)? {
                self.dissolve(tx, 0, "Something went ahead of it.")?;
                break;
            }
            let (row, now) = (self.row(), self.now(tx.now()));
            match rule::next(&row, now) {
                // It waits for a run, and is looked at again when that ends.
                Next::Land => {
                    if !self.land(tx)? {
                        break;
                    }
                }
                Next::Remove(i) => self.fail(tx, i)?,
                Next::Split { group, keep } => self.split(tx, group, keep)?,
                Next::Test(i) => self.begin(tx, i)?,
                Next::Nothing => {
                    let due = self.company_until(tx)?;
                    let s = &self.line.settings;
                    let sizes = Sizes { least: s.least as usize, most: s.most as usize };
                    let long = due.is_some_and(|d| d <= tx.now());
                    match rule::gather(&row, self.before_private(tx)?, long, sizes, now) {
                        0 => {
                            // Nothing is built on what nobody may see, so it goes alone.
                            if let Some(first) = self.line.waiting.first().filter(|_| self.groups.is_empty()) {
                                hidden::take_turn(tx, first)?;
                            }
                            break;
                        }
                        n => self.form(tx, n)?,
                    }
                }
            }
        }
        cause::go(tx, &mut self)?;
        self.set_alarm(tx)?;
        self.save(tx)
    }

    /// How many entries wait ahead of the first private one.
    fn before_private(&self, v: &View) -> Result<usize, Fault> {
        for (i, id) in self.line.waiting.iter().enumerate() {
            if entry(v, id)?.private {
                return Ok(i);
            }
        }
        Ok(self.line.waiting.len())
    }
    /// Until when the first entry that waits for a place also waits for company.
    pub fn company_until(&self, v: &View) -> Result<Option<u64>, Fault> {
        let Some(first) = self.line.waiting.first() else { return Ok(None) };
        let e = entry(v, first)?;
        let wait = u64::from(self.line.settings.wait_minutes) * MINUTE;
        Ok(Some(if e.urgent || e.tests > 0 { e.at } else { e.at.saturating_add(wait) }))
    }
    /// Rings when the next time limit is over.
    fn set_alarm(&mut self, tx: &mut Tx) -> Result<(), Fault> {
        let now = tx.now();
        let company = self.company_until(tx)?;
        let tests = self.groups.iter().filter(|g| g.begun && g.ended.is_none()).map(|g| g.until);
        let halts = self.line.frozen.iter().chain(&self.line.paused).filter_map(|h| h.until);
        let searching = cause::until(tx, &self.line)?;
        let next = tests.chain(searching).chain(halts).chain(company).filter(|t| *t > now).min();
        let known = self.line.alarm.filter(|a| *a > now);
        if let Some(at) = next.filter(|at| known.is_none_or(|k| *at < k)) {
            look_at(tx, &self.line.repo, &self.line.branch, at)?;
            self.line.alarm = Some(at);
        }
        Ok(())
    }

    /// Takes in what changed since: the branch, its rules, results, and time.
    fn settle(&mut self, tx: &mut Tx) -> Result<(), Fault> {
        let Some(tip) = change::tip(tx, &self.repo, &self.line.branch)? else {
            for id in self.order() {
                let text = format!("The branch {} no longer exists.", self.line.branch);
                self.take_out(tx, &id, removal(Cause::BranchGone, text))?;
            }
            return Ok(());
        };
        if self.groups.first().is_some_and(|g| g.onto != tip) {
            self.dissolve(tx, 0, "The branch moved.")?;
        }
        let needs = build::required(&build::rules(tx, &self.repo, &self.line.branch)?);
        for i in 0..self.groups.len() {
            let g = &mut self.groups[i];
            if !g.begun || g.trouble.is_some() {
                continue;
            }
            g.checks.retain(|c| needs.contains(&c.name));
            let more = needs.len() != g.checks.len();
            // It failed a check that does not count any more, and the others were stopped.
            let fewer = g.passed == Some(false) && g.verdict(self.line.settings.retries) != Verdict::Failed;
            if more || fewer {
                self.dissolve(tx, i, "The branch needs other checks now.")?;
                break;
            }
        }
        for i in 0..self.groups.len() {
            let g = &mut self.groups[i];
            if g.begun && g.ended.is_none() {
                prove(tx, g, self.line.settings.retries)?;
                if g.verdict(self.line.settings.retries) == Verdict::Testing && g.until <= tx.now() {
                    g.trouble = Some(Trouble::TimedOut);
                }
                self.finish(tx, i)?;
            }
        }
        Ok(())
    }

    /// Makes a group of the first entries that wait, as many as go together.
    fn form(&mut self, tx: &mut Tx, n: usize) -> Result<(), Fault> {
        let Some(tip) = change::tip(tx, &self.repo, &self.line.branch)? else { return Ok(()) };
        let onto = self.groups.last().map_or(tip, |g| g.commit);
        let method = change::method(&gate::rules_for(tx, &self.repo, &self.line.branch)?);
        let (mut parts, mut entries, mut trouble) = (Vec::<Part>::new(), Vec::new(), None);
        let mut untrusted = self.groups.last().and_then(|g| g.untrusted);
        for id in self.line.waiting.iter().take(n) {
            let e = entry(tx, id)?;
            let on = parts.last().map_or(onto, |p| p.commit);
            match build::put_on(tx, &self.repo, method, &e, on)? {
                Ok(more) => parts.extend(more),
                // Alone it becomes a group that has failed. Behind others it waits for them.
                Err(why) if entries.is_empty() => trouble = Some(why),
                Err(_) => break,
            }
            for q in &e.pulls {
                let p = pulls::model::get(tx, q.pull)?;
                if !tx.is_trusted(&p.scope(), &p.content)? {
                    untrusted = untrusted.or(p.content.untrusted);
                }
            }
            entries.push(id.clone());
            if trouble.is_some() {
                break;
            }
        }
        self.line.waiting.drain(..entries.len());
        let commit = parts.last().map_or(onto, |p| p.commit);
        let t = self.test(tx, entries, onto, parts, commit, untrusted)?;
        self.groups.push(Test { trouble, ..t });
        Ok(())
    }
    pub(crate) fn test(
        &self,
        tx: &mut Tx,
        entries: Vec<String>,
        onto: objects::Oid,
        parts: Vec<Part>,
        commit: objects::Oid,
        untrusted: Option<trust::Untrusted>,
    ) -> Result<Test, Fault> {
        let mut ahead = Vec::new();
        for id in self.groups.iter().flat_map(|g| &g.entries).filter(|e| !entries.contains(e)) {
            ahead.extend(entry(tx, id)?.ids());
        }
        let mut pulls = ahead.clone();
        for id in &entries {
            pulls.extend(entry(tx, id)?.ids());
        }
        let redefined = build::redefined(tx, &self.repo, &self.line.branch, commit, &pulls)?;
        let t = Test {
            id: tx.new_id(),
            repo: self.repo.id.clone(),
            branch: self.line.branch.clone(),
            entries,
            ahead,
            onto,
            parts,
            commit,
            tree: self.repo.reader(tx)?.commit(commit).map_err(code::packs::fault)?.tree,
            checks: vec![],
            trouble: None,
            begun: false,
            at: tx.now(),
            until: 0,
            ended: None,
            passed: None,
            asks: false,
            rest_of: None,
            untrusted,
            proving: false,
            redefined,
            cost: 0,
        };
        gate::keep_made(tx, &self.repo, &t.kept_as(), Some(commit), untrusted)?;
        Ok(t)
    }

    /// Has the checks run on a group.
    fn begin(&mut self, tx: &mut Tx, i: usize) -> Result<(), Fault> {
        let needs = build::required(&build::rules(tx, &self.repo, &self.line.branch)?);
        let minutes = u64::from(self.line.settings.test_minutes.max(1));
        let g = &mut self.groups[i];
        g.checks = build::checks_for(tx, g, needs)?;
        g.begun = true;
        // Checks that passed before on these contents are not run again, but this may have to be.
        g.proving = g.verdict(self.line.settings.retries) == Verdict::Passed && !build::unproved(tx, g)?.is_empty();
        g.at = tx.now();
        g.until = tx.now().saturating_add(minutes * MINUTE);
        let mut pulls = Vec::new();
        for id in &g.entries {
            let mut e = entry(tx, id)?;
            step(&mut e, rule::Cause::Started)?;
            e.tests += 1;
            note(&mut e, tx, Step::Testing { test: g.id.clone() });
            pulls.extend(e.ids());
            tx.put(&e)?;
        }
        if g.verdict(self.line.settings.retries) == Verdict::Testing {
            announce(tx, g, pulls)?;
        }
        Ok(())
    }

    /// Notes the result of a group once there is one.
    fn finish(&mut self, tx: &mut Tx, i: usize) -> Result<(), Fault> {
        let retries = self.retries();
        let g = &mut self.groups[i];
        let Some(passed) = settle_test(tx, g, retries)? else { return Ok(()) };
        if passed {
            for id in &g.entries {
                let mut e = entry(tx, id)?;
                step(&mut e, rule::Cause::Passed)?;
                note(&mut e, tx, Step::Passed { test: g.id.clone() });
                tx.put(&e)?;
            }
            if g.checks.iter().any(|c| c.before.is_none()) {
                self.line.took.push(tx.now().saturating_sub(g.at));
                let over = self.line.took.len().saturating_sub(TOOK);
                self.line.took.drain(..over);
            }
        }
        let e = Tested {
            repo: g.repo.clone(),
            branch: g.branch.clone(),
            commit: g.commit,
            test: g.id.clone(),
            passed,
            onto: g.onto,
            entries: g.entries.clone(),
            checks: g.checks.iter().map(|c| c.name.clone()).collect(),
        };
        tx.emit(&g.scope(), &g.subject(), &e)
    }

    /// Someone in a group is responsible for its failure. The first ones are tested by themselves,
    /// and the rest wait to see how that goes.
    fn split(&mut self, tx: &mut Tx, i: usize, keep: usize) -> Result<(), Fault> {
        let old = self.groups.remove(i);
        let (first, rest) = old.entries.split_at(keep);
        let (first, rest) = (first.to_vec(), rest.to_vec());
        let (a, b): (Vec<Part>, Vec<Part>) = old.parts.iter().cloned().partition(|p| first.contains(&p.entry));
        let middle = a.last().map_or(old.onto, |p| p.commit);
        self.send_back(tx, &old, "Its group failed, and the queue finds out who is responsible.")?;
        let a = self.test(tx, first, old.onto, a, middle, old.untrusted)?;
        let b = self.test(tx, rest, middle, b, old.commit, old.untrusted)?;
        let root = old.rest_of.clone().unwrap_or_else(|| old.id.clone());
        let b = Test {
            checks: old.checks.clone(),
            trouble: old.trouble.clone(),
            begun: true,
            ended: old.ended,
            passed: old.passed,
            rest_of: Some(root),
            redefined: old.redefined.clone(),
            ..b
        };
        self.groups.insert(i, a);
        self.groups.insert(i + 1, b);
        gate::keep_made(tx, &self.repo, &old.kept_as(), None, None)?;
        tx.put(&old)
    }
    /// The entries of a group wait again.
    fn send_back(&self, tx: &mut Tx, t: &Test, why: &str) -> Result<(), Fault> {
        for id in &t.entries {
            let mut e = entry(tx, id)?;
            if e.state != State::Waiting {
                step(&mut e, rule::Cause::SentBack)?;
                note(&mut e, tx, Step::SentBack { why: why.into() });
                tx.put(&e)?;
            }
        }
        Ok(())
    }
    /// What these groups were tested on is not what they would land on any more. Their entries keep
    /// their place and are tested again.
    pub fn dissolve(&mut self, tx: &mut Tx, from: usize, why: &str) -> Result<(), Fault> {
        let mut back = Vec::new();
        for mut t in self.groups.drain(from.min(self.groups.len())..).collect::<Vec<_>>() {
            self.send_back(tx, &t, why)?;
            back.append(&mut t.entries.clone());
            gate::keep_made(tx, &self.repo, &t.kept_as(), None, None)?;
            if !t.is_kept() {
                tx.remove(&t)?;
                continue;
            }
            if t.ended.is_none() {
                (others(tx)?.stop)(tx, &t.repo, &t.commit.to_string())?;
                t.ended = Some(tx.now());
            }
            tx.put(&t)?;
        }
        self.line.waiting.splice(0..0, back);
        Ok(())
    }
    /// Which group an entry is in.
    pub fn group_of(&self, id: &str) -> Option<usize> {
        self.groups.iter().position(|g| g.entries.iter().any(|e| e == id))
    }

    /// Takes an entry out. Everything behind it is tested again without it (MQ-4).
    pub fn take_out(&mut self, tx: &mut Tx, id: &str, why: Removal) -> Result<(), Fault> {
        let told = entry(tx, id)?.history;
        if let Some(i) = self.group_of(id) {
            self.dissolve(tx, i, "Something ahead of it left the queue.")?;
        }
        self.line.waiting.retain(|w| w != id);
        let mut e = entry(tx, id)?;
        // That was said to those behind it, and not to itself.
        e.history = told;
        step(&mut e, rule::Cause::Removed)?;
        note(&mut e, tx, Step::Removed);
        e.ended = Some(tx.now());
        let (cause, text) = (why.cause, why.text.clone());
        for q in e.pulls.iter().filter(|_| cause.is_failure()) {
            if let Some(a) = allowance(tx, q, (&e.repo, &e.branch))? {
                tx.remove(&a)?;
            }
        }
        e.removal = Some(why.clone());
        tx.put(&e)?;
        if e.private {
            hidden::put_out(tx, &e, &why)?;
        }
        let ev = Removed { repo: e.repo.clone(), branch: e.branch.clone(), entry: e.id.clone(), pulls: e.ids(), cause };
        tx.emit(&Scope::repo(&e.repo), &e.subject(), &ev)?;
        for p in &e.pulls {
            // Unless it is in line again already.
            if entry_of(tx, p.pull)?.is_none() {
                pulls::life::left_queue(tx, p.pull, &text)?;
            }
        }
        Ok(())
    }

    /// A group of one entry failed on top of what is good without it.
    fn fail(&mut self, tx: &mut Tx, i: usize) -> Result<(), Fault> {
        let t = self.groups[i].clone();
        let Some(id) = t.entries.first() else { return Err(Fault::Broken("queue: an empty group".into())) };
        let e = entry(tx, id)?;
        let before = cause::before(tx, self, &e, i)?;
        let failed: Vec<String> =
            t.checks.iter().filter(|c| c.verdict(self.retries()) == Verdict::Failed).map(|c| c.name.clone()).collect();
        let waiting: Vec<String> =
            t.checks.iter().filter(|c| c.verdict(self.retries()) == Verdict::Testing).map(|c| c.name.clone()).collect();
        let branch = &t.branch;
        let (cause, text, about, with) = match &t.trouble {
            Some(Trouble::Conflict { files }) => {
                let with = build::at_odds(tx, &self.repo, &e, &before.pulls)?;
                let whom = if with.is_empty() { format!("what is on {branch}") } else { named(&with) };
                let text = format!("It does not go together with {whom}: both change {}.", listed(files));
                (Cause::Conflict, text, files.clone(), with)
            }
            Some(Trouble::NothingLeft) => {
                (Cause::NothingLeft, format!("{branch} already has everything in it."), vec![], vec![])
            }
            Some(Trouble::Commits) => {
                let text = format!("Its commits cannot be put on {branch} one by one. Rebase them onto it.");
                (Cause::Conflict, text, vec![], vec![])
            }
            Some(Trouble::TimedOut) => {
                let text = if t.checks.iter().all(|c| c.tries.is_empty()) && (others_runs(tx, &t)?).is_empty() {
                    format!(
                        "Nothing ran {}. A workflow has to give this check when queue.testing happens in this repository.",
                        listed(&waiting)
                    )
                } else {
                    format!("{} took longer than {} minutes.", listed(&waiting), self.line.settings.test_minutes)
                };
                (Cause::TimedOut, text, waiting, vec![])
            }
            Some(Trouble::Evidence { why }) => {
                let text = format!("Evidence that {branch} asks for is missing on what would have been on it. {why}");
                (Cause::Policy, text, vec![], vec![])
            }
            Some(Trouble::Refused { why }) => (Cause::Policy, why.clone(), vec![], vec![]),
            None if t.checks.iter().all(|c| c.verdict(self.retries()) != Verdict::Failed || c.left_out().is_some()) => {
                let cases = t.checks.iter().filter_map(Check::left_out).flatten().cloned().collect();
                let why = untried(&failed, cases);
                (why.cause, why.text, why.about, vec![])
            }
            None => {
                let mut text = format!("{} failed on what would have been on {branch}.", listed(&failed));
                let again: BTreeSet<String> =
                    t.checks.iter().filter_map(|c| c.tries.last()).flat_map(|t| t.failing.clone()).collect();
                if !again.is_empty() {
                    let again: Vec<_> = again.into_iter().collect();
                    text.push_str(&format!(" What failed before failed again next to it: {}.", listed(&again)));
                }
                (Cause::CheckFailed, text, failed, vec![])
            }
        };
        let asking = cause == Cause::CheckFailed && !before.ahead.is_empty();
        let checks = if asking { about.clone() } else { vec![] };
        self.take_out(tx, id, Removal { about, with, asking, test: Some(t.id.clone()), ..removal(cause, text) })?;
        if asking {
            tx.put(&before.search(&e, checks))?;
            self.line.searches.push(e.id);
        }
        Ok(())
    }
    /// The first group reaches the branch, in one move to the commit that was tested. Everything
    /// the policy asks is confirmed again in this same commit (G1, G2, MQ-7).
    /// Gives false if it has to wait.
    fn land(&mut self, tx: &mut Tx) -> Result<bool, Fault> {
        let t = self.groups[0].clone();
        if !hidden::can_land(tx, self, &t)? {
            return Ok(false);
        }
        let mut leave = Vec::new();
        let mut entries = Vec::new();
        for id in &t.entries {
            let e = entry(tx, id)?;
            match build::confirm(tx, &e, Some(t.commit))? {
                Ok(all) => entries.push((e, all)),
                Err(why) => leave.push((id.clone(), why)),
            }
        }
        if !leave.is_empty() {
            for (id, why) in leave {
                self.take_out(tx, &id, removal(Cause::Policy, why))?;
            }
            return Ok(true);
        }
        for c in &t.checks {
            let at = c.tries.iter().find(|t| t.passed).map_or(tx.now(), |t| t.at);
            // Something failed for one of them in the meantime, in some other run.
            match build::judge(tx, &t, &c.name, &c.passed_in().unwrap_or_default(), at)? {
                build::Pass::Counts => {}
                build::Pass::Awaited => return Ok(false),
                build::Pass::Again | build::Pass::Failed(_) => {
                    self.dissolve(tx, 0, "A test that failed before has to pass first.")?;
                    return Ok(true);
                }
                build::Pass::Untried(id, cases) => {
                    let why = untried(std::slice::from_ref(&c.name), cases);
                    self.take_out(tx, &id, Removal { test: Some(t.id.clone()), ..why })?;
                    return Ok(true);
                }
            }
        }
        let rules = gate::rules_for(tx, &self.repo, &t.branch)?;
        let merge = self.together(tx, &rules, &entries)?;
        // From the rules and not from the test, so that the log can show whether they agree.
        let needs = build::required(&build::rules(tx, &self.repo, &t.branch)?);
        for (e, all) in &entries {
            for (p, s) in all.iter().filter(|(_, s)| e.automatic && s.merge.untrusted.is_none()) {
                pulls::life::accept_by_policy(tx, p, &s.rules)?;
            }
        }
        for c in &t.checks {
            // What another service reported is kept as that, and never as a result of our own (CI-19).
            if code::checks::unlabelled(&c.name).is_some() {
                continue;
            }
            // A pass on exactly these contents stays one, whatever ran on them since (MQ-5).
            let known = (self.repo.id.clone(), t.tree.to_string(), c.name.clone());
            if tx.get::<code::checks::CheckResult>(&known)?.is_none_or(|r| !r.passed) {
                code::checks::report(tx, &self.repo, t.tree, &c.name, true, &c.passed_in().unwrap_or_default())?;
            }
        }
        let to = Move { name: format!("{HEADS}{}", t.branch), from: Some(t.onto), to: Some(t.commit) };
        match gate::move_ref(tx, &self.repo, &to, &Through::Merge(merge.clone())) {
            Ok(()) => hidden::land(tx, &self.repo, &t, &to, &merge)?,
            Err(Fault::Refused(r)) => {
                self.groups[0].trouble = Some(Trouble::Refused { why: r.message });
                return Ok(true);
            }
            Err(e) => return Err(e),
        }
        let passed = |names: &[String]| -> Vec<Passed> {
            let of = t.checks.iter().filter(|c| names.contains(&c.name));
            of.map(|c| Passed { check: c.name.clone(), run: c.passed_in().unwrap_or_default() }).collect()
        };
        let on = || rules.iter().filter(|r| !r.rule.report_only);
        for (mut e, all) in entries {
            for (p, s) in all {
                let Some(part) = t.parts.iter().find(|x| x.pull == p.id) else {
                    return Err(Fault::Broken("queue: a pull request that was not tested".into()));
                };
                let mut met: Vec<Met> =
                    s.met.into_iter().filter(|m| !matches!(m.what, Condition::Checks { .. })).collect();
                met.extend(on().filter(|r| !r.rule.checks.is_empty()).map(|r| Met {
                    rule: Some(r.id.clone()),
                    what: Condition::Checks { tree: t.tree, passed: passed(&r.rule.checks) },
                    waived: false,
                }));
                let landed = Landed {
                    commit: part.commit,
                    tested: Some(t.commit),
                    before: part.before,
                    method: s.method,
                    by: e.by.author(),
                    automatic: e.automatic,
                    at: tx.now(),
                    rules: on().map(|r| RuleUsed { id: r.id.clone(), version: r.version }).collect(),
                    met,
                    bypass: e.bypass.clone(),
                };
                let mut p: Pull = p;
                pulls::life::land(tx, &mut p, landed)?;
            }
            step(&mut e, rule::Cause::Merged)?;
            note(&mut e, tx, Step::Merged { commit: t.commit });
            (e.ended, e.commit) = (Some(tx.now()), Some(t.commit));
            tx.put(&e)?;
            let ev = Merged {
                repo: e.repo.clone(),
                branch: e.branch.clone(),
                entry: e.id.clone(),
                pulls: e.ids(),
                commit: t.commit,
                checks: needs.clone(),
            };
            tx.emit(&t.scope(), &e.subject(), &ev)?;
        }
        gate::keep_made(tx, &self.repo, &t.kept_as(), None, None)?;
        tx.put(&t)?;
        self.groups.remove(0);
        Ok(true)
    }
    /// What several pull requests have together: a rule has its approvals if each of them has.
    fn together(
        &self,
        tx: &Tx,
        rules: &[code::model::Rule],
        entries: &[(Entry, Vec<(Pull, pulls::ready::Standing)>)],
    ) -> Result<Merge, Fault> {
        let all = || entries.iter().flat_map(|(e, all)| all.iter().map(move |(_, s)| (e, s)));
        let (mut approved, mut evidenced) = (BTreeSet::new(), BTreeSet::new());
        for r in rules {
            // Each waiver is for one entry, so it is applied here and not to the whole group.
            let (mut a, mut e) = (true, true);
            for (entry, s) in all() {
                let waived = match &entry.bypass {
                    Some(b) => gate::includes(tx, &r.rule.bypass, &b.by.member)?,
                    None => false,
                };
                a &= waived || s.merge.approved.contains(&r.id);
                e &= waived || s.merge.evidenced.contains(&r.id);
            }
            if a {
                approved.insert(r.id.clone());
            }
            if e {
                evidenced.insert(r.id.clone());
            }
        }
        Ok(Merge {
            queue: true,
            approved,
            evidenced,
            waived_by: None,
            // Any that changes the rules and is not accepted has been taken out before this.
            rules_accepted: all().any(|(_, s)| s.merge.rules_accepted),
            untrusted: all().find_map(|(_, s)| s.merge.untrusted),
            changes_checks: all().any(|(_, s)| s.merge.changes_checks),
        })
    }

    /// How many entries would be tested again if something went in at a place in the order.
    pub fn retested(&self, at: usize) -> usize {
        let mut start = 0;
        for (i, g) in self.groups.iter().enumerate() {
            if at < start + g.entries.len() {
                return self.groups[i..].iter().filter(|g| g.begun).map(|g| g.entries.len()).sum();
            }
            start += g.entries.len();
        }
        0
    }
    /// Where an entry goes that stands behind the first `behind` in line (MQ-6).
    pub fn would_go(&self, v: &View, e: &Entry, behind: usize) -> Result<usize, Fault> {
        let mut line = Vec::new();
        for id in self.order().iter().take(behind) {
            line.push(entry(v, id)?.place());
        }
        Ok(rule::place(&line, e.place(), self.line.settings.overtakes))
    }
    /// Puts an entry where it goes. It stands behind the first `behind` in line, or is not in line
    /// yet. Gives how many entries have to be tested again.
    pub fn insert(&mut self, tx: &mut Tx, e: &Entry, behind: usize) -> Result<usize, Fault> {
        let order = self.order();
        let at = self.would_go(tx, e, behind)?;
        if order.get(at) == Some(&e.id) {
            return Ok(0);
        }
        for id in &order[at..behind.min(order.len())] {
            let mut o = entry(tx, id)?;
            if e.urgent {
                o.delays.urgent += 1;
            } else {
                o.overtaken += 1;
            }
            note(&mut o, tx, Step::Overtaken { by: e.id.clone() });
            tx.put(&o)?;
        }
        let again = self.retested(at);
        let mut start = 0;
        for i in 0..self.groups.len() {
            start += self.groups[i].entries.len();
            if at < start {
                self.dissolve(tx, i, "Something went ahead of it.")?;
                break;
            }
        }
        let ahead: usize = self.groups.iter().map(|g| g.entries.len()).sum();
        // It stood behind this place, so what is before it does not move.
        self.line.waiting.retain(|w| *w != e.id);
        self.line.waiting.insert(at - ahead, e.id.clone());
        Ok(again)
    }

    /// When each entry is expected to merge, in the order they stand, if tests take as long as
    /// they usually do and all pass.
    pub fn expected(&self, now: u64) -> Vec<Option<u64>> {
        let n = self.order().len();
        let mut took = self.line.took.clone();
        took.sort_unstable();
        let Some(usual) = took.get(took.len() / 2).copied() else { return vec![None; n] };
        let ends = |h: &Option<Halt>| match h {
            Some(h) if rule::holds(h.until, now) => h.until,
            _ => Some(now),
        };
        let (Some(thaw), Some(open)) = (ends(&self.line.frozen), ends(&self.line.paused)) else {
            return vec![None; n];
        };
        let thaw = thaw.max(open);
        let at_once = self.line.settings.at_once.max(1) as usize;
        let most = self.line.settings.most.max(1) as usize;
        let (mut out, mut last) = (Vec::with_capacity(n), thaw);
        // When each group that has not begun gets its place, as those before it end.
        let mut ends: Vec<u64> = Vec::new();
        let sizes = self.groups.iter().map(|g| (g.entries.len(), Some(g)));
        let left = self.line.waiting.len();
        let later = (0..left.div_ceil(most)).map(|i| (most.min(left - i * most), None));
        for (size, g) in sizes.chain(later) {
            let end = match g {
                Some(g) if g.ended.is_some() => now,
                Some(g) if g.begun => (g.at + usual).max(now),
                _ => {
                    let free = ends.len().checked_sub(at_once).map_or(now, |i| ends[i]);
                    free.max(now) + usual
                }
            };
            ends.push(end);
            ends.sort_unstable();
            last = last.max(end);
            out.extend(std::iter::repeat_n(Some(last), size));
        }
        out
    }
}
/// Tells everyone that checks have to run on a test.
pub(crate) fn announce(tx: &mut Tx, t: &Test, pulls: Vec<u64>) -> Result<(), Fault> {
    let e = Testing {
        repo: t.repo.clone(),
        branch: t.branch.clone(),
        commit: t.commit,
        tree: t.tree,
        onto: t.onto,
        test: t.id.clone(),
        pulls,
        entries: t.entries.clone(),
        asks: t.asks,
    };
    if t.untrusted.is_some() {
        // Whoever wrote it decides whether a run on it can be relied on, and not the queue.
        tx.from_outside(|tx| tx.emit(&t.scope(), &t.subject(), &e))
    } else {
        tx.emit(&t.scope(), &t.subject(), &e)
    }
}
/// Its checks passed, without these cases that failed before (MQ-5).
fn untried(checks: &[String], cases: Vec<String>) -> Removal {
    let text = format!(
        "{} passed without trying again what failed before: {}. Bring that test back, or have someone with manage access accept that it can no longer be tried.",
        listed(checks),
        listed(&cases)
    );
    Removal { about: cases, ..removal(Cause::Untried, text) }
}
/// Finds out whether a group whose checks passed still waits for evidence about what it tests, or
/// will not get it any more (MQ-2).
fn prove(tx: &mut Tx, g: &mut Test, retries: u32) -> Result<(), Fault> {
    let waited = std::mem::take(&mut g.proving);
    if g.verdict(retries) != Verdict::Passed {
        return Ok(());
    }
    let missing = build::unproved(tx, g)?;
    if missing.is_empty() {
        return Ok(());
    }
    let commit = g.commit.to_string();
    // Runs begin only once whoever asked for them is done, which is after this commit.
    let coming =
        (waited && g.at == tx.now()) || others_runs(tx, g)?.is_empty() || (others(tx)?.busy)(tx, &g.repo, &commit)?;
    if coming && tx.now() < g.until {
        g.proving = true;
    } else {
        g.trouble = Some(Trouble::Evidence { why: missing.join(" ") });
    }
    Ok(())
}
/// Ends a test that has a result, and gives whether it passed.
pub(crate) fn settle_test(tx: &mut Tx, t: &mut Test, retries: u32) -> Result<Option<bool>, Fault> {
    let passed = match t.verdict(retries) {
        Verdict::Passed => true,
        Verdict::Failed => false,
        _ => return Ok(None),
    };
    (t.ended, t.passed) = (Some(tx.now()), Some(passed));
    if !passed {
        (others(tx)?.stop)(tx, &t.repo, &t.commit.to_string())?;
    }
    Ok(Some(passed))
}
fn others_runs(tx: &Tx, t: &Test) -> Result<Vec<String>, Fault> {
    (others(tx)?.runs)(tx, &t.repo, &t.commit.to_string())
}
pub(crate) fn removal(cause: Cause, text: impl Into<String>) -> Removal {
    Removal { cause, text: text.into(), by: None, test: None, about: vec![], with: vec![], asking: false }
}
/// Names in a sentence.
pub(crate) fn listed(all: &[String]) -> String {
    match all {
        [] => "a check".into(),
        [one] => one.clone(),
        [some @ .., last] if all.len() < 5 => format!("{} and {last}", some.join(", ")),
        [a, b, c, rest @ ..] => format!("{a}, {b}, {c} and {} more", rest.len()),
        _ => all.join(", "),
    }
}
pub(crate) fn named(pulls: &[u64]) -> String {
    let all: Vec<String> = pulls.iter().map(u64::to_string).collect();
    format!("pull request{} {}", if pulls.len() == 1 { "" } else { "s" }, listed(&all))
}

/// Puts a pull request in the queue of its branch, for whoever asked it to merge once it is ready.
/// The pull request already says that it is queued.
pub fn enqueue(tx: &mut Tx, p: &Pull, by: &Actor) -> Result<(), Fault> {
    let repo = change::repo(tx, &p.repo)?;
    let onto = change::tip(tx, &repo, &p.into)?.unwrap_or(p.head);
    let own = build::own(tx, &repo, onto, p.head)?;
    let q = Queued { pull: p.id, head: p.head, own };
    if let Some(why) = too_often(tx, &q, (&p.repo, &p.into), true)? {
        // It cannot be refused here, because whatever made it ready has happened.
        return pulls::life::left_queue(tx, p.id, &why);
    }
    let e = new_entry(tx, &p.repo, &p.into, vec![q], by.clone(), true);
    add(tx, &repo, e).map(drop)
}
pub(crate) fn settings(v: &View, repo: &str, branch: &str) -> Result<Settings, Fault> {
    Ok(v.get::<Line>(&(repo.to_owned(), branch.to_owned()))?.map_or_else(Settings::default, |l| l.settings))
}
/// Why a pull request cannot be queued with these contents of its own, if it failed with them too
/// often and nobody allowed one more try (MQ-5). `alone`: no person puts it in the queue, and then
/// there always is a limit (FAC-25).
pub(crate) fn too_often(v: &View, q: &Queued, to: (&str, &str), alone: bool) -> Result<Option<String>, Fault> {
    let limit = settings(v, to.0, to.1)?.failures.or(alone.then_some(FAILURES));
    let times = failed_before(v, q, to, alone, u64::MAX)?;
    if limit.is_none_or(|l| times < l as usize) || allowance(v, q, to)?.is_some() {
        return Ok(None);
    }
    Ok(Some(format!(
        "It failed {times} times with exactly these changes. Change something in it before you queue it again, or have someone who manages the repository allow one more try."
    )))
}
pub(crate) fn allowance(v: &View, q: &Queued, to: (&str, &str)) -> Result<Option<Allowance>, Fault> {
    v.get(&(to.0.to_owned(), to.1.to_owned(), q.pull, q.own.clone()))
}
/// How many times entries had to leave before a time because this pull request failed with the same
/// contents of its own. With `alone`, those of any other pull request with these contents count too.
pub(crate) fn failed_before(v: &View, q: &Queued, to: (&str, &str), alone: bool, before: u64) -> Result<usize, Fault> {
    let all = v.by::<Entry>("failed", &(to.0, to.1, &q.own), None, usize::MAX)?.items;
    let counts = |e: &&Entry| e.at < before && (alone || e.has(q.pull));
    Ok(all.iter().filter(counts).count())
}
pub(crate) fn new_entry(
    tx: &mut Tx,
    repo: &str,
    branch: &str,
    pulls: Vec<Queued>,
    by: Actor,
    automatic: bool,
) -> Entry {
    Entry {
        id: tx.new_id(),
        repo: repo.into(),
        branch: branch.into(),
        pulls,
        state: State::Waiting,
        by,
        automatic,
        bypass: None,
        priority: Priority::Normal,
        urgent: false,
        overtaken: 0,
        delays: Delays::default(),
        tests: 0,
        at: tx.now(),
        ended: None,
        history: vec![Note { at: tx.now(), what: Step::Added }],
        removal: None,
        commit: None,
        private: false,
    }
}
/// Gives an entry its place in line. Gives how many others have to be tested again.
pub(crate) fn add(tx: &mut Tx, repo: &Repo, e: Entry) -> Result<usize, Fault> {
    let mut w = Working::open(tx, repo, &e.branch)?;
    tx.put(&e)?;
    let again = w.insert(tx, &e, usize::MAX)?;
    let mut in_line = 1;
    for id in w.order().iter().filter(|id| **id != e.id) {
        let o = entry(tx, id)?;
        // Nothing says that a private one is there. One with the same pull request leaves in this commit.
        let leaves = o.ids().iter().any(|p| e.ids().contains(p));
        in_line += u64::from(!o.private && !leaves);
    }
    w.save(tx)?;
    let ev = Added {
        repo: e.repo.clone(),
        branch: e.branch.clone(),
        entry: e.id.clone(),
        pulls: e.ids(),
        in_line,
        tip: change::tip(tx, repo, &e.branch)?,
    };
    tx.emit(&repo.scope(), &e.subject(), &ev)?;
    look_soon(tx, &repo.id, &e.branch)?;
    Ok(again)
}
/// Takes out an entry that is still in line, and has the queue go on without it.
pub(crate) fn drop_entry(tx: &mut Tx, e: &Entry, why: Removal) -> Result<(), Fault> {
    let Some(mut w) = Working::load(tx, &e.repo, &e.branch)? else { return Ok(()) };
    w.take_out(tx, &e.id, why)?;
    w.save(tx)?;
    look_soon(tx, &e.repo, &e.branch)
}

/// Takes an entry out as soon as it could not land any more, instead of when its turn comes. Other
/// areas call this when something they hold a pull request up for changes.
pub fn recheck(tx: &mut Tx, e: &Entry) -> Result<(), Fault> {
    match build::confirm(tx, e, None)? {
        Ok(_) => Ok(()),
        Err(why) => drop_entry(tx, e, removal(Cause::Policy, why)),
    }
}

/// The tests that wait for results about a commit.
fn live(v: &View, repo: &str, commit: &str) -> Result<Vec<Test>, Fault> {
    let mut all = v.by::<Test>("commit", &(repo, commit), None, usize::MAX)?.items;
    all.retain(|t| t.ended.is_none());
    Ok(all)
}
/// Whether the queue made this commit. It tells the branch rules itself what passed on one.
pub fn is_ours(v: &View, repo: &str, commit: &str) -> Result<bool, Fault> {
    Ok(!v.by::<Test>("commit", &(repo, commit), None, 1)?.items.is_empty())
}
/// A run gave a result of a check about a version. Each one is a try (MQ-5). What another service
/// says is evidence and not a check, so it does not count here.
pub fn result(tx: &mut Tx, repo: &str, commit: &str, check: &str, passed: bool, run: &str) -> Result<(), Fault> {
    for mut t in live(tx, repo, commit)? {
        let (scope, at) = (t.scope(), tx.now());
        let worth = if passed { build::judge(tx, &t, check, run, at)? } else { build::Pass::Counts };
        let Some(c) = t.checks.iter_mut().find(|c| c.name == check) else { continue };
        let before = c.is_unreliable();
        let counts = worth == build::Pass::Counts;
        match worth {
            build::Pass::Again => c.redo = Some(run.into()),
            build::Pass::Awaited => c.awaits = Some(run.into()),
            build::Pass::Counts => c.tries.push(Try { passed, ..failed_try(run, at) }),
            build::Pass::Failed(failing) => c.tries.push(Try { failing, ..failed_try(run, at) }),
            build::Pass::Untried(_, untried) => {
                c.tries.push(Try { untried, ..failed_try(run, at) });
                // Trying the same contents again would leave out the same.
                c.over = true;
            }
        }
        let unreliable = c.is_unreliable() && !before;
        let retries = settings(tx, &t.repo, &t.branch)?.retries;
        if passed && counts && c.verdict(retries) == Verdict::Passed {
            // Whatever becomes of the rest, this passed on exactly these contents.
            let repo = change::repo(tx, &t.repo)?;
            code::checks::report(tx, &repo, t.tree, check, true, run)?;
        }
        // Said in this same commit, so that nobody is told in between that it merges now.
        t.proving = !t.asks && t.verdict(retries) == Verdict::Passed && !build::unproved(tx, &t)?.is_empty();
        tx.put(&t)?;
        if unreliable {
            let e = Unreliable {
                repo: t.repo.clone(),
                branch: t.branch.clone(),
                commit: t.commit,
                check: check.into(),
                run: run.into(),
            };
            tx.emit(&scope, &t.subject(), &e)?;
        }
        look_soon(tx, &t.repo, &t.branch)?;
    }
    Ok(())
}
/// Another service said something about contents that a test may be waiting for.
fn reported(tx: &mut Tx, repo: &str, tree: &str, check: &str) -> Result<(), Fault> {
    let mut all = tx.by::<Test>("tree", &(repo, tree), None, usize::MAX)?.items;
    all.retain(|t| t.ended.is_none());
    for mut t in all {
        let now = build::reported(tx, &t, check.to_owned())?;
        let Some(c) = t.checks.iter_mut().find(|c| c.name == check) else { continue };
        *c = now;
        tx.put(&t)?;
        look_soon(tx, &t.repo, &t.branch)?;
    }
    Ok(())
}
fn failed_try(run: &str, at: u64) -> Try {
    Try { run: run.into(), passed: false, silent: false, untried: vec![], failing: vec![], at }
}
/// A run ended, so what failed in it can be tried again.
pub fn run_ended(tx: &mut Tx, run: &str) -> Result<(), Fault> {
    let Some(r) = (others(tx)?.ended)(tx, run)? else { return Ok(()) };
    let mut awaited = BTreeSet::new();
    for mut t in live(tx, &r.repo, &r.commit)? {
        for c in t.checks.iter_mut().filter(|c| c.awaits.as_deref() == Some(run)) {
            c.awaits = None;
            awaited.insert(c.name.clone());
        }
        tx.put(&t)?;
    }
    for check in awaited {
        result(tx, &r.repo, &r.commit, &check, true, run)?;
    }
    // Of several tests of one commit, only the latest says what it cost.
    let all = tx.by::<Test>("commit", &(&r.repo, &r.commit), None, usize::MAX)?.items;
    // One that is done may still wait for this run before it lands.
    for (repo, branch) in all.iter().map(|t| (&t.repo, &t.branch)).collect::<BTreeSet<_>>() {
        look_soon(tx, repo, branch)?;
    }
    if let Some(mut t) = all.into_iter().max_by_key(|t| t.at) {
        t.cost = (others(tx)?.cost)(tx, &r.repo, &r.commit)?;
        tx.put(&t)?;
    }
    for mut t in live(tx, &r.repo, &r.commit)? {
        let Some(line) = tx.get::<Line>(&(t.repo.clone(), t.branch.clone()))? else { continue };
        let (retries, at) = (line.settings.retries, tx.now());
        let open = |c: &&mut Check| c.verdict(retries) == Verdict::Testing;
        for c in t.checks.iter_mut().filter(|c| r.silent.contains(&c.name)).filter(open) {
            c.tries.push(Try { silent: true, ..failed_try(run, at) });
        }
        let again = |c: &Check| {
            let last = c.tries.last().is_some_and(|t| !t.passed && t.run == run);
            (last || c.redo.as_deref() == Some(run)) && c.verdict(retries) == Verdict::Testing
        };
        let names: Vec<String> = t.checks.iter().filter(|c| again(c)).map(|c| c.name.clone()).collect();
        if !names.is_empty() {
            match (others(tx)?.again)(tx, run)? {
                Ok(_) => {
                    for id in &t.entries {
                        let mut e = entry(tx, id)?;
                        for check in &names {
                            note(&mut e, tx, Step::Retried { test: t.id.clone(), check: check.clone() });
                        }
                        tx.put(&e)?;
                    }
                }
                Err(_) => t.checks.iter_mut().filter(|c| names.contains(&c.name)).for_each(|c| c.over = true),
            }
        }
        tx.put(&t)?;
        look_soon(tx, &t.repo, &t.branch)?;
    }
    Ok(())
}

/// What queues do when something happens elsewhere, in the same commit.
pub(crate) fn react(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let text = |k: &str| e.data[k].as_str().unwrap_or_default().to_owned();
    match e.kind.as_str() {
        // It left because of what someone did to it (MQ-14), and says why itself.
        "pull.moved" if e.data["from"] == "queued" && e.data["to"] != "merged" => {
            let Some(p) = tx.get::<Pull>(&e.data["pull"].as_u64().unwrap_or_default())? else { return Ok(()) };
            let why: String = match e.data["to"].as_str() {
                Some("closed") => "It was closed.".into(),
                _ => text("reason"),
            };
            let by = Some(tx.actor().author()).filter(|a| !a.member.is_empty());
            for old in tx.by::<Entry>("pull", &(p.id, false), None, usize::MAX)?.items {
                // It may be in line again already, with its new commits.
                let as_queued = old.pulls.iter().any(|q| q.pull == p.id && q.head == p.head);
                let there = old.pulls.first().is_some_and(|q| q.pull != p.id) || old.branch == p.into;
                if p.state != pulls::State::Queued || !as_queued || !there {
                    let why = Removal { by: by.clone(), ..removal(Cause::Changed, why.clone()) };
                    drop_entry(tx, &old, why)?;
                }
            }
            Ok(())
        }
        "pull.created" | "pull.updated" | "pull.edited" => {
            match tx.get::<Pull>(&e.data["pull"].as_u64().unwrap_or_default())? {
                Some(p) => crate::same::note(tx, &p),
                None => Ok(()),
            }
        }
        "branch.moved" | "branch.deleted" => {
            if tx
                .get::<Line>(&(text("repo"), text("branch")))?
                .is_some_and(|l| !l.groups.is_empty() || !l.waiting.is_empty())
            {
                look_soon(tx, &text("repo"), &text("branch"))?;
            }
            Ok(())
        }
        "branch_rule.changed" => {
            let lines = match text("repo").as_str() {
                code::model::EVERY => tx.list::<Line>(&(), None, usize::MAX)?,
                repo => tx.list::<Line>(&(repo,), None, usize::MAX)?,
            };
            for l in lines.items {
                look_soon(tx, &l.repo, &l.branch)?;
            }
            Ok(())
        }
        "pull.reviewed" | "pull.review_set_aside" => match entry_of(tx, e.data["pull"].as_u64().unwrap_or_default())? {
            Some(e) => recheck(tx, &e),
            None => Ok(()),
        },
        "check.finished" => {
            let Some(run) = e.data["run"].as_str() else { return Ok(()) };
            result(tx, &text("repo"), &text("commit"), &text("name"), e.data["passed"] == true, run)
        }
        "check.reported" if code::checks::unlabelled(&text("check")).is_some() => {
            reported(tx, &text("repo"), &text("tree"), &text("check"))
        }
        "run.finished" => run_ended(tx, &text("run")),
        _ => Ok(()),
    }
}
