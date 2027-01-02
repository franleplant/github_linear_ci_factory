//! What still stands between a pull request and its target branch (PR-4), and the proof that
//! nothing does, which merging needs (G2).

use crate::change::{self, Landing};
use crate::count::{self, Discounted};
use crate::model::*;
use crate::others::{About, InShort, Unmet, others};
use code::Repo;
use code::checks::CheckResult;
use code::gate::{self, Merge, Need, Through};
use code::model::{Method, Rule};
use kernel::*;
use objects::merge::With;
use objects::{Source, diff};
use rules::pulls::{Holds, holds_up};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "NeededWhat")]
pub enum What {
    Draft,
    BranchGone,
    Conflicts,
    /// The target branch already has everything in it.
    NothingToMerge,
    /// The commits cannot be put on the branch the way it wants them.
    Commits,
    ChangesRequested,
    /// A person corrected something its author had assumed (PR-19).
    Corrected,
    /// Comments by people on lines have to be settled first.
    Threads,
    CheckFailed,
    /// The merge queue took it out, and nobody has done anything about it since.
    LeftQueue,
    CheckWaiting,
    Approvals,
    Evidence,
    Rules,
    Untrusted,
    /// It was to merge under a policy, which does not cover it any more.
    Policy,
    /// Agents did something unusual in the work behind it, and a person has to look (FAC-30).
    Flagged,
    Before,
    /// The branch takes changes only through the queue, and nothing runs one.
    Queue,
}
/// Whose move it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "NeededFrom")]
pub enum Waits {
    Author,
    Reviewers,
    /// A person with write access.
    Writer,
    /// A person who manages the repository.
    Manager,
    Checks,
    /// Another pull request or ticket.
    Others,
}
/// The operation that settles it, and what to give it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NeededAction")]
pub struct Resolve {
    pub op: String,
    pub input: Value,
}
/// One thing that is still needed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "Needed")]
pub struct Item {
    pub what: What,
    /// What is needed, in plain words.
    pub text: String,
    pub waits: Waits,
    /// Whom it waits on, where that is known.
    #[serde(default)]
    pub who: Vec<Subject>,
    /// Files, checks, or objects it is about.
    #[serde(default)]
    pub about: Vec<String>,
    /// The branch rule that asks for it, if one does.
    #[serde(default)]
    pub rule: Option<String>,
    /// That rule asks for it, or for this much, because the change touches critical code.
    #[serde(default)]
    pub critical: bool,
    #[serde(default)]
    pub resolve: Option<Resolve>,
}

/// An approval, and whether it counts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Counted {
    pub review: u64,
    pub by: Author,
    /// Why it does not count for at least one rule. Absent if it counts for all.
    pub not: Option<Discounted>,
    /// They asked for the work or sponsor it.
    pub asked_for_it: bool,
}

/// Everything decided about merging, for one moment.
pub struct Standing {
    /// Nothing here means that it can merge, or enter the queue if there is one.
    pub items: Vec<Item>,
    /// Checks that failed on exactly what would land, and that no rule asks for. They hold nothing
    /// back, and nobody should merge without knowing.
    pub failing: Vec<String>,
    pub needs_queue: bool,
    pub method: Method,
    pub rules: Vec<Rule>,
    pub trial: Option<Trial>,
    pub approvals: Vec<Counted>,
    pub evidence: Vec<String>,
    /// How each condition is met.
    pub met: Vec<Met>,
    pub(crate) landing: Option<Landing>,
    /// What to tell the gate when it lands.
    pub merge: Merge,
    pub repo: Repo,
}
impl Standing {
    /// Something here waits on the author (TKT-24).
    pub fn needs_work(&self) -> bool {
        self.items.iter().any(|i| i.waits == Waits::Author)
    }
    /// The first thing that is missing, for lists.
    pub fn in_short(&self) -> Option<WaitsFor> {
        let Some(first) = first(&self.items) else {
            let failed = failed(&self.failing)?;
            return Some(WaitsFor {
                text: format!("{failed} No rule asks for {}.", if self.failing.len() == 1 { "it" } else { "them" }),
                waits: Waits::Author,
                more: 0,
            });
        };
        Some(WaitsFor { text: first.text.clone(), waits: first.waits, more: self.items.len() as u32 - 1 })
    }
    /// Whether it can merge, in one line. That no rule holds it back says nothing about whether it
    /// works, so the line says how its evidence stands too (PR-4).
    pub fn verdict(&self, p: &Pull, stands: Option<&InShort>) -> String {
        if p.state.is_finished() {
            return format!("This is {}.", if p.state == State::Merged { "merged" } else { "closed" });
        }
        if let Some(first) = first(&self.items) {
            return match self.items.len() - 1 {
                0 => first.text.clone(),
                n => format!("{} And {}.", first.text, plenty(n, "more thing", "more things")),
            };
        }
        match stands {
            _ if p.state == State::Queued => "The merge queue is testing it.".into(),
            _ if !self.failing.is_empty() => {
                format!("No rule holds it back. {}", failed(&self.failing).unwrap_or_default())
            }
            Some(s) if s.good => format!("Nothing is missing. {}.", s.summary),
            Some(s) => format!("No rule holds it back, but its evidence is not complete. {}.", s.summary),
            None => "No rule holds it back.".into(),
        }
    }
}

/// "test failed.", or how many did.
fn failed(checks: &[String]) -> Option<String> {
    match checks {
        [] => None,
        [one] => Some(format!("{one} failed.")),
        many => Some(format!("{} checks failed.", many.len())),
    }
}

/// The rules that ask for these in a repository, as `rulebook` knows them.
pub fn rules_of(items: &[Item], repo: &str) -> Vec<String> {
    let rules = |i: &Item| {
        let rule = match i.what {
            What::Flagged => Some(rulebook::FLAGS.to_owned()),
            _ => i.rule.as_deref().map(code::ops::rules::rule_id),
        };
        rule.into_iter().chain(i.critical.then(|| code::ops::rules::marks_id(repo)))
    };
    items.iter().flat_map(rules).collect()
}

/// Who wants to merge, beyond what is on the pull request.
#[derive(Clone, Default)]
pub struct Asking {
    /// Waives approvals and evidence, where the rules name them.
    pub waived_by: Option<String>,
    /// It merges by itself, so a rule may accept content from outside (ACC-14).
    pub unattended: bool,
    /// The merge queue asks, or someone who puts it in the queue. The queue tests what lands and
    /// gives its own commit to the gate.
    pub queue: bool,
    /// The commit that the queue tested. What a run can repeat has to be shown about that one.
    pub tested: Option<objects::Oid>,
}

/// What says most about it. An approval or a check that has not ended is missing on nearly every pull
/// request, so anything else goes first.
fn first(items: &[Item]) -> Option<&Item> {
    let usual = |i: &&Item| matches!(i.what, What::Approvals | What::CheckWaiting | What::Before);
    items.iter().find(|i| !usual(i)).or(items.first())
}

fn item(what: What, waits: Waits, text: impl Into<String>) -> Item {
    Item { what, text: text.into(), waits, who: vec![], about: vec![], rule: None, critical: false, resolve: None }
}
impl Item {
    fn by(self, op: &str, input: Value) -> Self {
        Item { resolve: Some(Resolve { op: op.into(), input }), ..self }
    }
    fn about(self, about: Vec<String>) -> Self {
        Item { about, ..self }
    }
}
fn plenty(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

/// Works out what is needed. Call it as the system: whether something may merge does not depend
/// on who looks. Filter what is shown with [`visible`].
pub fn standing(v: &View, p: &Pull, asking: &Asking) -> Result<Standing, Fault> {
    let repo = change::repo(v, &p.repo)?;
    let rules = gate::rules_for(v, &repo, &p.into)?;
    let on: Vec<&Rule> = rules.iter().filter(|r| !r.rule.report_only).collect();
    let needs_queue = on.iter().any(|r| r.rule.queue);
    let this = json!({ "pull": p.id });
    let mut items = Vec::new();
    if p.state == State::Draft {
        items.push(
            item(What::Draft, Waits::Author, "This is a draft. Mark it ready when it is.")
                .by("pulls.ready", this.clone()),
        );
    }

    // The two sides together.
    let trial = change::trial(v, p)?;
    let reader = repo.reader(v)?;
    let method = change::method(&rules);
    let by = p.auto.as_ref().map_or(v.actor().member.clone(), |a| a.by.member.clone());
    let mut landing = None;
    match &trial {
        None => items.push(
            item(
                What::BranchGone,
                Waits::Author,
                format!("The branch {} no longer exists. Choose another one to merge into.", p.into),
            )
            .by("pulls.edit", this.clone()),
        ),
        Some(t) if t.tree.is_none() => {
            let n = plenty(t.conflicts.len(), "file changed", "files changed");
            let text = format!("{n} in {} too, in ways that do not go together.", p.into);
            items.push(item(What::Conflicts, Waits::Author, text).about(t.conflicts.clone()));
        }
        Some(t) => {
            let onto = reader.commit(t.onto).map_err(code::packs::fault)?.tree;
            if t.tree == Some(onto) {
                items.push(
                    item(
                        What::NothingToMerge,
                        Waits::Author,
                        format!("{} already has everything in this. Close it, or push something new.", p.into),
                    )
                    .by("pulls.close", this.clone()),
                );
            } else {
                landing = change::landing(v, &reader, p, t, method, &by)?;
                if landing.is_none() {
                    items.push(item(
                        What::Commits,
                        Waits::Author,
                        format!(
                            "{} takes commits one by one, and these do not fit that way. Rebase them onto it.",
                            p.into
                        ),
                    ));
                }
            }
        }
    }

    // Reviews.
    let all = count::reviews(v, p.id)?;
    let latest = count::latest(&all);
    let mut known = Vec::new();
    for r in &latest {
        let f = count::facts(v, p, &r.by, r.head)?;
        if r.verdict == Verdict::Approve {
            known.push((*r, f));
            continue;
        }
        let who = vec![Subject::Member(r.by.member.clone())];
        match holds_up(f.approval.write, true, false, r.answered || !f.approval.current) {
            Holds::No => {}
            Holds::Author => {
                let i = item(What::ChangesRequested, Waits::Author, "A reviewer asked for changes.");
                items.push(Item { who, about: vec![format!("review-{}", r.id)], ..i });
            }
            Holds::Reviewer => {
                let text = match f.approval.current {
                    true => "A reviewer asked for changes, and is asked to look again. Nothing is new since.",
                    false => "A reviewer asked for changes, and there is something new to look at.",
                };
                let i = item(What::ChangesRequested, Waits::Reviewers, text);
                items.push(Item { who, about: vec![format!("review-{}", r.id)], ..i });
            }
        }
    }
    // What a person said about its assumptions.
    let corrected = crate::doubts::corrected(v, p)?;
    if !corrected.is_empty() {
        // What the ticket asked for already is no correction.
        let unshown = corrected.iter().filter(|d| d.is_wanted()).count();
        let text = match corrected.len() {
            1 if unshown == 1 => {
                "Someone asks for evidence of what its ticket asks for. Push a version that shows it.".to_owned()
            }
            n if unshown == n => format!(
                "Someone asks for evidence of {n} things that its tickets ask for. Push a version that shows them."
            ),
            1 => "Something it assumed was corrected. Push a version that fits.".to_owned(),
            n => format!("{n} things it assumed were corrected. Push a version that fits."),
        };
        let who = vec![Subject::Member(p.author.member.clone())];
        let about = corrected.iter().map(|d| format!("assumption-{}", d.n)).collect();
        items.push(Item { who, ..item(What::Corrected, Waits::Author, text).about(about) });
    }
    // New commits alone do not show what was asked for.
    let back = crate::doubts::came_back(v, p)?;
    let unshown: usize = back.iter().map(|b| b.unshown).sum();
    if unshown > 0 {
        let text = match unshown {
            1 => "Someone asked for evidence of what its ticket asks for. There are new commits, and nothing shows it yet."
                .to_owned(),
            n => format!(
                "Someone asked for evidence of {n} things that its tickets ask for. There are new commits, and nothing shows them yet."
            ),
        };
        let who = back.iter().filter(|b| b.unshown > 0).map(|b| Subject::Member(b.by.member.clone())).collect();
        items.push(Item { who, ..item(What::Corrected, Waits::Reviewers, text) });
    }
    let paths = || -> Result<Vec<String>, Fault> {
        let Some((t, tree)) = trial.as_ref().and_then(|t| Some((t, t.tree?))) else { return Ok(vec![]) };
        let with = overlay(&reader, landing.as_ref());
        let onto = with.commit(t.onto).map_err(code::packs::fault)?.tree;
        let changes = diff::trees(&with, Some(onto), Some(tree)).map_err(code::packs::fault)?;
        Ok(changes.into_iter().map(|c| c.path).collect())
    };
    let mut merge = Merge { queue: asking.queue, waived_by: asking.waived_by.clone(), ..Merge::default() };
    let mut counted: Vec<Counted> = known
        .iter()
        .map(|(r, f)| Counted { review: r.id, by: r.by.clone(), not: None, asked_for_it: f.approval.asked })
        .collect();
    let mut met = Vec::new();
    // What a rule asks for on top when critical code changes is left out of it where none does.
    let critical = match trial.as_ref().and_then(|t| Some((t, t.tree?))) {
        Some((t, tree)) if rules.iter().any(|r| r.rule.critical.is_some()) => {
            !gate::critical_in(&overlay(&reader, landing.as_ref()), t.onto, tree)?.is_empty()
        }
        _ => false,
    };
    let mut rules = rules.clone();
    for r in rules.iter_mut().filter(|_| !critical) {
        r.rule.critical = None;
    }
    let waives = |r: &Rule| match &asking.waived_by {
        Some(who) => gate::includes(v, &r.rule.bypass, who),
        None => Ok(false),
    };
    let asked: Vec<Subject> = p.reviewers.iter().map(|a| a.who.clone()).collect();
    for r in &rules {
        let found = count::approvals(&known, &r.rule, &paths)?;
        let good: Vec<&Review> = found.iter().filter(|(_, c)| c.is_ok()).map(|(r, _)| *r).collect();
        let enough = good.len() >= r.rule.approvals_for(critical) as usize;
        if enough {
            merge.approved.insert(r.id.clone());
        }
        if r.rule.report_only || r.rule.approvals_for(critical) == 0 {
            continue;
        }
        for (review, c) in &found {
            if let Some(x) = counted.iter_mut().find(|x| x.review == review.id) {
                x.not = x.not.or(c.err());
            }
        }
        let given = good.iter().map(|r| Given {
            by: r.by.clone(),
            review: r.id,
            asked_for_it: counted.iter().any(|c| c.review == r.id && c.asked_for_it),
        });
        let what = Condition::Approvals { asked: r.rule.approvals_for(critical), given: given.collect() };
        met.push(Met { rule: Some(r.id.clone()), what, waived: !enough });
        if !enough && !waives(r)? {
            let missing = r.rule.approvals_for(critical) as usize - good.len();
            let i = item(
                What::Approvals,
                Waits::Reviewers,
                format!("Needs {}.", plenty(missing, "more approval", "more approvals")),
            );
            let i = Item {
                who: asked.clone(),
                rule: Some(r.id.clone()),
                critical: critical && r.rule.more_approvals(),
                ..i
            };
            // Whoever made the change cannot approve it. They can see to it that somebody looks.
            let made = p.worked_on_by(&v.actor().member);
            let op = if made && asked.is_empty() { "pulls.ask_review" } else { "pulls.approve" };
            items.push(i.by(op, this.clone()));
        }
    }

    // Comments.
    if let Some(r) = on.iter().find(|r| r.rule.review.threads) {
        let open: Vec<_> = crate::comments::all(v, p.id)?.into_iter().filter(|t| t.is_open_question()).collect();
        if !open.is_empty() {
            let i = item(
                What::Threads,
                Waits::Author,
                format!("{} not settled yet.", plenty(open.len(), "comment is", "comments are")),
            );
            let about = open.iter().map(|t| format!("message:{}", t.id)).collect();
            items.push(Item { about, rule: Some(r.id.clone()), ..i }.by("pulls.resolve_thread", this.clone()));
        }
    }

    // Evidence.
    let about = match asking.tested {
        Some(c) => About::Tested(c),
        None if needs_queue || asking.queue => About::Queue,
        None => About::Merge,
    };
    let evidence = (others(v)?.evidence)(v, p, &rules, about)?;
    for r in &rules {
        let unmet = evidence.unmet.get(&r.id).filter(|u| !u.is_empty());
        if unmet.is_none() {
            merge.evidenced.insert(r.id.clone());
        }
        if r.rule.report_only || (!r.rule.asks_evidence(critical) && unmet.is_none()) {
            continue;
        }
        let what = Condition::Evidence { shown: evidence.shown.clone() };
        met.push(Met { rule: Some(r.id.clone()), what, waived: unmet.is_some() });
        if waives(r)? {
            continue;
        }
        for Unmet { text, resolve, needs_person } in unmet.into_iter().flatten() {
            let i = item(What::Evidence, if *needs_person { Waits::Writer } else { Waits::Author }, text.clone());
            let resolve = resolve.clone().map(|(op, input)| Resolve { op, input });
            items.push(Item { rule: Some(r.id.clone()), critical: critical && r.rule.more_evidence(), resolve, ..i });
        }
    }

    // The policy it merges under, if no person asked for that.
    let under = p.auto.as_ref().and_then(|a| a.under.as_ref()).filter(|_| asking.unattended);
    let policy = under.map(|u| crate::unattended::still(v, p, u, about)).transpose()?;
    match &policy {
        Some(Ok(l)) => {
            let what = Condition::Unattended { policy: l.id.clone(), version: l.version, set_by: l.set_by.clone() };
            met.push(Met { rule: None, what, waived: false });
        }
        Some(Err(why)) => items.push(
            item(What::Policy, Waits::Writer, why.clone()).by("pulls.auto_merge", json!({ "pull": p.id, "on": true })),
        ),
        None => {}
    }

    // Nobody can waive this by merging: whoever may, decides about the flag, which is on record.
    for flag in (others(v)?.flagged)(v, p)? {
        let text = "Something that agents did in this work was flagged. A person has to look at it and decide.";
        items.push(item(What::Flagged, Waits::Manager, text).by("flags.get", json!({ "flag": flag })));
    }

    // Content from outside, and changes to the rules.
    let allowed = || match &policy {
        Some(l) => l.as_ref().is_ok_and(|l| l.limits.allow_untrusted),
        None => !on.is_empty() && on.iter().all(|r| r.rule.review.allow_untrusted),
    };
    if let Some(why) = p.content.untrusted {
        if v.is_trusted(&repo.scope(), &p.content)? {
            let a = v.get::<kernel::trust::Acceptance>(&(repo.scope().0, p.content.hash.clone()))?;
            met.extend(a.map(|a| Met { rule: None, what: Condition::ContentAccepted { by: a.by }, waived: false }));
        } else if !(asking.unattended && allowed()) {
            merge.untrusted = Some(why);
            let text = match why {
                kernel::trust::Untrusted::Run => {
                    "The commits come from a run that had read something from outside. A person with write access needs to read and accept them."
                }
                _ => {
                    "The commits come from someone without write access. A person who has it needs to read and accept them."
                }
            };
            items.push(
                item(What::Untrusted, Waits::Writer, text)
                    .by("pulls.accept_content", json!({ "pull": p.id, "head": p.head })),
            );
        }
    }
    if let Some(a) = p.rules_accepted.as_ref().filter(|a| a.head == p.head) {
        merge.rules_accepted = true;
        met.push(Met { rule: None, what: Condition::RulesAccepted { by: a.by.clone() }, waived: false });
    }

    // Everything the branch itself asks for, by the same rule that will move it.
    if let (Some(l), Some(t)) = (&landing, &trial) {
        let with = overlay(&reader, Some(l));
        let through = Through::Merge(Merge { queue: merge.queue || needs_queue, ..merge.clone() });
        let verdict = gate::judge_in(v, &with, &repo, &p.into, Some(l.commit), &through)?;
        for n in verdict.missing {
            let rule = verdict.asked_by.iter().find(|(_, asks)| asks.contains(&n)).map(|(r, _)| r.clone());
            let new = from_gate(v, p, &repo, t, n, needs_queue)?;
            items.extend(new.into_iter().map(|i| Item { rule: i.rule.or_else(|| rule.clone()), ..i }));
        }
        for r in on.iter().filter(|r| !r.rule.checks.is_empty()) {
            let mut passed = Vec::new();
            for c in &r.rule.checks {
                let accepted = merge.rules_accepted;
                let result = t.tree.map(|tree| code::checks::passing(v, &repo, tree, c, accepted)).transpose()?;
                passed.extend(result.flatten().map(|r| Passed { check: r.check, run: r.run }));
            }
            if let Some(tree) = t.tree {
                met.push(Met { rule: Some(r.id.clone()), what: Condition::Checks { tree, passed }, waived: false });
            }
        }
    }

    if let Some(l) = p.left_queue.as_ref().filter(|l| l.head == p.head && !asking.queue) {
        // Something else that its author has to do would take it out again.
        let ready = items.iter().all(|i| i.waits != Waits::Author);
        let left = item(What::LeftQueue, Waits::Author, format!("The merge queue took it out. {}", l.reason));
        let again = json!({ "pull": p.id, "head": p.head });
        items.push(if ready { left.by("queue.add", again) } else { left });
    }

    // Whatever has to finish first.
    for a in &p.after {
        if v.get::<Pull>(a)?.is_some_and(|a| a.state != State::Merged) {
            items.push(
                item(What::Before, Waits::Others, format!("Pull request {a} has to merge first."))
                    .about(vec![subject(*a)]),
            );
        }
    }
    let below = below(v, p)?;
    if let Some(b) = below.filter(|b| !p.after.contains(&b.id)) {
        let also = match crate::stack::sent_back_below(v, p)? {
            Some(s) if s.id == b.id => " Changes were asked for there.".to_owned(),
            Some(s) => format!(" That builds on pull request {}, where changes were asked for.", s.id),
            None => String::new(),
        };
        items.push(
            item(
                What::Before,
                Waits::Others,
                format!("This builds on pull request {}, which has to merge first.{also}", b.id),
            )
            .about(vec![b.subject()]),
        );
    }
    for w in (others(v)?.waits)(v, p)? {
        items.push(
            item(What::Before, Waits::Others, "Something the tickets it closes wait on has to finish first.")
                .about(vec![w.on]),
        );
    }
    if needs_queue && others(v)?.enqueue.is_none() && !asking.queue {
        items.push(item(
            What::Queue,
            Waits::Manager,
            format!("{} changes only through the merge queue, which is not available here.", p.into),
        ));
    }
    if asking.queue {
        met.push(Met { rule: None, what: Condition::Queue, waived: false });
    }
    items.sort_by_key(|i| i.what);
    let mut failing = Vec::new();
    if let Some(tree) = trial.as_ref().and_then(|t| t.tree) {
        let settled = v.list::<CheckResult>(&(&repo.id, tree.to_string()), None, usize::MAX)?.items;
        let asked =
            |c: &String| on.iter().any(|r| r.rule.checks.contains(c)) || items.iter().any(|i| i.about.contains(c));
        failing.extend(settled.into_iter().filter(|c| !c.passed && !asked(&c.check)).map(|c| c.check));
    }
    Ok(Standing {
        items,
        failing,
        needs_queue,
        method,
        trial,
        approvals: counted,
        evidence: evidence.shown,
        met,
        landing,
        merge,
        repo,
        rules,
    })
}

/// The open pull request that this one builds on, because it goes into its branch (PR-12).
pub fn below(v: &View, p: &Pull) -> Result<Option<Pull>, Fault> {
    let all = v.by::<Pull>("from", &(&p.repo, &p.into), None, usize::MAX)?.items;
    Ok(all.into_iter().find(|b| b.id != p.id && b.repo == p.repo))
}

fn overlay<'a>(s: &'a code::packs::Reader, l: Option<&Landing>) -> With<'a, code::packs::Reader> {
    let with = With::over(s);
    for o in l.into_iter().flat_map(|l| &l.made) {
        with.make(o.clone());
    }
    with
}
fn check(v: &View, repo: &Repo, tree: objects::Oid, name: &str) -> Result<Option<CheckResult>, Fault> {
    v.get::<CheckResult>(&(repo.id.clone(), tree.to_string(), name.to_owned()))
}

fn from_gate(v: &View, p: &Pull, repo: &Repo, t: &Trial, n: Need, needs_queue: bool) -> Result<Vec<Item>, Fault> {
    let this = json!({ "pull": p.id });
    Ok(match n {
        Need::Checks(names) => {
            let (mut failed, mut waiting) = (Vec::new(), Vec::new());
            for c in names {
                let known = t.tree.map(|tree| check(v, repo, tree, &c)).transpose()?.flatten();
                if known.is_some() { failed.push(c) } else { waiting.push(c) }
            }
            let mut out = Vec::new();
            if !failed.is_empty() {
                let text = format!("{} did not pass: {}.", plenty(failed.len(), "check", "checks"), failed.join(", "));
                out.push(item(What::CheckFailed, Waits::Author, text).about(failed));
            }
            // The queue runs them on what it is going to land, so there is nothing to wait for.
            if !waiting.is_empty() && !needs_queue {
                let text = format!(
                    "{} to pass on exactly what would be on {}: {}.",
                    plenty(waiting.len(), "check still has", "checks still have"),
                    p.into,
                    waiting.join(", ")
                );
                let i = item(What::CheckWaiting, Waits::Checks, text).about(waiting);
                out.push(if t.commit.is_some() { i } else { i.by("pulls.try_merge", this) });
            }
            out
        }
        Need::AcceptedRules(files) => {
            let text = "This changes how changes are judged. A person who manages the repository has to accept that.";
            let by = json!({ "pull": p.id, "head": p.head });
            vec![item(What::Rules, Waits::Manager, text).about(files).by("pulls.accept_rules", by)]
        }
        Need::NoMergeCommit(id) => {
            let text = format!("{} takes no merge commits, and this would bring {}.", p.into, id.short());
            vec![item(What::Commits, Waits::Author, text)]
        }
        // Said above, with more to go on. The others are about pushes.
        _ => vec![],
    })
}

/// Leaves out what the reader may not know about. That something is there stays, without what.
pub fn visible(v: &View, mut items: Vec<Item>) -> Result<Vec<Item>, Fault> {
    for i in items.iter_mut().filter(|i| i.what == What::Before) {
        let mut seen = Vec::new();
        for s in &i.about {
            if v.place_of(s)?.is_some() {
                seen.push(s.clone());
            }
        }
        i.about = seen;
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_out_of_the_ordinary_is_said_first() {
        let of = |what| item(what, Waits::Reviewers, "");
        let said = |all: &[What]| first(&all.iter().map(|w| of(*w)).collect::<Vec<_>>()).map(|i| i.what);
        assert_eq!(said(&[]), None);
        assert_eq!(said(&[What::Approvals, What::CheckWaiting]), Some(What::Approvals));
        assert_eq!(said(&[What::Approvals, What::Evidence, What::Flagged]), Some(What::Evidence));
        assert_eq!(said(&[What::Draft, What::Approvals]), Some(What::Draft));
    }
}
