//! The one way a branch or tag moves (G1, G2). A push, an edit on screen, a direct merge and the
//! merge queue all come through [`move_ref`], in the commit that also records why.

use crate::checks;
use crate::critical::{self, CriticalCode};
use crate::fix;
use crate::mirror::{self, Direction};
use crate::model::*;
use crate::packs::fault;
use crate::signing;
use kernel::trust::Untrusted;
use kernel::*;
use objects::{Kind as ObjectKind, Mode, Oid, Source, diff, names, walk};
use rules::branch::{self, Demands, Kind, Missing, Route};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeSet;

/// Something a change to a branch still needs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Need {
    /// These have to pass on exactly these contents.
    Checks(Vec<String>),
    Queue,
    /// This many.
    Approvals(u32),
    Evidence,
    /// To be allowed to push, or a pull request instead.
    PermissionToPush,
    /// To do without this merge commit.
    NoMergeCommit(Oid),
    /// To have this commit signed with a key that a member has added.
    Signature(Oid),
    /// To keep what is already on the branch.
    History,
    /// A rule that allows deleting it.
    PermissionToDelete,
    /// Someone who manages the repository has to accept the change to these files, because they
    /// decide how changes are judged.
    AcceptedRules(Vec<String>),
}

/// How a change gets to a branch, and what the caller has established about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Through {
    /// The actor pushes or edits. Their own access decides.
    Push,
    /// A pull request is merged. Whoever calls this has checked, in this same commit, that the
    /// actor may merge.
    Merge(Merge),
    /// Another Git host decides what this is, and this is what it said (CODE-15).
    Outside,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Merge {
    /// The queue does it.
    pub queue: bool,
    /// The rules, by identifier, that have as many approvals as they ask for. Each decides for
    /// itself which ones count ([`BranchRule::review`]).
    pub approved: BTreeSet<String>,
    /// The rules that have all the evidence [`BranchRule::evidence`] asks for.
    pub evidenced: BTreeSet<String>,
    /// The person who waives approvals and evidence. They have to be named by every rule that
    /// asks for something they waive. The caller records the reason.
    pub waived_by: Option<String>,
    /// A person who manages the repository accepted exactly this change to its rules.
    pub rules_accepted: bool,
    /// Why the pull request cannot be relied on, if it cannot (ACC-14). Someone who approves it
    /// accepts it, and then this is empty.
    pub untrusted: Option<Untrusted>,
    /// The change edits the definition of a check that the branch requires (CODE-17).
    pub changes_checks: bool,
}

/// Files that decide how changes are judged. They count as they are on the branch being changed,
/// and never as a proposed change has them.
pub const OWNERS: [&str; 4] = [".forge/owners", "CODEOWNERS", ".github/CODEOWNERS", "docs/CODEOWNERS"];
pub const CRITICAL: &str = ".forge/critical";
/// Definitions of workflows, and so of checks.
pub const WORKFLOWS: &str = ".forge/workflows";

/// The rules that cover a branch now, by identifier: the repository's own, and those of the whole
/// organization. All of them hold together, so a repository can only ask for more (ADM-2).
pub fn rules_for(v: &View, repo: &Repo, branch: &str) -> Result<Vec<Rule>, Fault> {
    if let Some(of) = fix::original(v, &repo.id)? {
        return rules_of_fix(v, repo, &of, branch);
    }
    // Its contents are decided elsewhere, so no rule here can hold (CODE-15).
    if mirror::decided_by(v, &repo.id, &format!("{HEADS}{branch}"))?.is_some() {
        return Ok(Vec::new());
    }
    let mut all = for_every(v)?;
    all.extend(v.list::<Rule>(&(&repo.id,), None, usize::MAX)?.items);
    all.retain(|r| !r.removed && names::matches(&r.rule.pattern, branch));
    Ok(all)
}
/// The rules that hold in every repository. Whoever can read a repository is held to them and may
/// know them, in the organization or not.
pub fn for_every(v: &View) -> Result<Vec<Rule>, Fault> {
    let all = v.as_system("rules hold for everyone, also those who cannot see the organization", |v| {
        v.list::<Rule>(&(EVERY,), None, usize::MAX)
    })?;
    Ok(all.items.into_iter().filter(|r| !r.removed).collect())
}
/// A private copy for a fix has the rules of the original for the branches that both have, and those
/// change only through the queue, in which the fix takes its turn among everything else (CODE-20).
fn rules_of_fix(v: &View, copy: &Repo, of: &Repo, branch: &str) -> Result<Vec<Rule>, Fault> {
    let why = "whoever works on a fix is told what it has to meet";
    let there = v.as_system(why, |v| current(v, of, &format!("{HEADS}{branch}")))?;
    if there.is_none() {
        return Ok(Vec::new());
    }
    let mut all = v.as_system(why, |v| rules_for(v, of, branch))?;
    // What a rule on trial would have refused is listed with that rule, where others read it.
    all.retain(|r| !r.rule.report_only);
    if !all.iter().any(|r| r.rule.queue) {
        all.push(Rule {
            id: "private-fix".into(),
            repo: copy.id.clone(),
            version: 1,
            rule: BranchRule { pattern: branch.into(), queue: true, ..BranchRule::default() },
            set_by: copy.created_by.clone(),
            set_at: copy.created_at,
            removed: false,
        });
    }
    Ok(all)
}
pub fn is_protected(rules: &[Rule]) -> bool {
    rules.iter().any(|r| !r.rule.report_only)
}

fn demands(r: &BranchRule, critical: bool) -> Demands {
    Demands {
        checks: !r.checks.is_empty() || !r.reported.is_empty(),
        queue: r.queue,
        approvals: r.approvals_for(critical) > 0,
        evidence: r.asks_evidence(critical),
        restricted: r.push != MayPush::Writers,
        linear: r.linear,
        signed: r.signed,
        keep_history: !r.allow_rewrite,
        keep: !r.allow_delete,
    }
}

/// Whether someone is among these, by themselves or through a team.
pub fn includes(v: &View, subjects: &[Subject], member: &str) -> Result<bool, Fault> {
    for s in subjects {
        let yes = match s {
            Subject::Member(m) => m == member,
            Subject::Team(t) => v.is_in_team(member, t)?,
        };
        if yes {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What is true about a move whatever the rules say.
struct Facts {
    kind: Kind,
    /// The first commit with two parents that the branch would gain.
    merge_commit: Option<Oid>,
    /// The first commit the branch would gain that nobody known has signed.
    unsigned: Option<Oid>,
    tree: Option<Oid>,
    changed_rules: Vec<String>,
    /// It touches code marked critical, and a rule asks for more because of that.
    critical: bool,
    /// There was nothing before, neither on this branch nor on the default one.
    first: bool,
}

/// The critical code that a change touches, as the version it is compared with marks it. A change
/// cannot take a marking away from itself (CODE-17).
pub fn critical_touched(s: &impl Source, before: Oid, after: Oid) -> Result<Vec<CriticalCode>, Fault> {
    critical_in(s, before, s.commit(after).map_err(fault)?.tree)
}
/// The same for files that are in no commit yet.
pub fn critical_in(s: &impl Source, before: Oid, after: Oid) -> Result<Vec<CriticalCode>, Fault> {
    let marked = critical::read(s, before)?;
    if marked.marks.is_empty() {
        return Ok(vec![]);
    }
    let tree = s.commit(before).map_err(fault)?.tree;
    let changes = diff::trees(s, Some(tree), Some(after)).map_err(fault)?;
    marked.touched(s, &changes)
}

fn rule_files(s: &impl Source, before: Option<Oid>, after: Oid, workflows: bool) -> objects::Result<Vec<String>> {
    let mut out = Vec::new();
    let paths = OWNERS.into_iter().chain([CRITICAL]).chain(workflows.then_some(WORKFLOWS));
    for p in paths {
        let at = |tree: Oid| -> objects::Result<Option<(Mode, Oid)>> {
            Ok(walk::at_path(s, tree, p)?.map(|e| (e.mode, e.id)))
        };
        let was = before.map(at).transpose()?.flatten();
        if was != at(after)? {
            out.push(p.to_owned());
        }
    }
    Ok(out)
}

fn facts(
    v: &View,
    s: &impl Source,
    (repo, main): (&Repo, Option<Oid>),
    (branch, rules): (&str, &[Rule]),
    from: Option<Oid>,
    to: Option<Oid>,
) -> Result<Facts, Fault> {
    let Some(to) = to else {
        return Ok(Facts {
            kind: Kind::Delete,
            merge_commit: None,
            unsigned: None,
            tree: None,
            changed_rules: vec![],
            critical: false,
            first: false,
        });
    };
    let kind = match from {
        None => Kind::Create,
        Some(f) if walk::is_ancestor(s, f, to).map_err(fault)? => Kind::Forward,
        Some(_) => Kind::Rewrite,
    };
    let tree = s.commit(to).map_err(fault)?.tree;
    let (linear, signed) = (rules.iter().any(|r| r.rule.linear), rules.iter().any(|r| r.rule.signed));
    let (mut merge_commit, mut unsigned) = (None, None);
    if linear || signed {
        // A new branch starts from the default one, as far as anyone can say.
        let old: Vec<Oid> = from.or(main).into_iter().collect();
        let new = walk::log(s, &[to], &old, 0, usize::MAX).map_err(fault)?;
        if linear {
            merge_commit = new.iter().find(|(_, c)| c.parents.len() > 1).map(|(id, _)| *id);
        }
        if signed {
            for (id, _) in &new {
                if !signing::signed(v, &s.need(*id).map_err(fault)?)?.counts() {
                    unsigned = Some(*id);
                    break;
                }
            }
        }
    }
    // A new branch is compared with the default one, whose rules somebody has accepted.
    let start = from.or(main);
    let counts = branch == repo.default_branch || is_protected(rules);
    let changed_rules = if counts {
        let before = start.map(|f| s.commit(f)).transpose().map_err(fault)?.map(|c| c.tree);
        rule_files(s, before, tree, rules.iter().any(|r| !r.rule.checks.is_empty())).map_err(fault)?
    } else {
        vec![]
    };
    let critical = match start.filter(|_| rules.iter().any(|r| r.rule.critical.is_some())) {
        Some(before) => !critical_touched(s, before, to)?.is_empty(),
        None => false,
    };
    Ok(Facts { kind, merge_commit, unsigned, tree: Some(tree), changed_rules, critical, first: start.is_none() })
}

/// What one rule, or none, finds missing.
fn against(v: &View, repo: &Repo, kept: Option<&Rule>, f: &Facts, through: &Through) -> Result<Vec<Need>, Fault> {
    let rule = kept.map(|k| &k.rule);
    let member = &v.actor().member;
    let manages = || Ok::<_, Fault>(v.level(&repo.scope())? >= Level::Manage);
    let merge = match through {
        Through::Push | Through::Outside => None,
        Through::Merge(m) => Some(m),
    };
    let redefined = f.changed_rules.iter().any(|p| p == WORKFLOWS) && merge.is_some_and(|m| m.rules_accepted);
    let open = match (rule, f.tree) {
        (Some(r), Some(tree)) => checks::not_passed(v, repo, tree, r, redefined)?,
        _ => vec![],
    };
    let waived = match (rule, merge.and_then(|m| m.waived_by.as_ref())) {
        (Some(r), Some(who)) => includes(v, &r.bypass, who)?,
        _ => false,
    };
    // Someone else's workflow definition does not count as a change to the rules in a push only
    // because it sits next to them, but where checks are required it may be one of them.
    let changes_rules = !f.changed_rules.is_empty() || merge.is_some_and(|m| m.changes_checks);
    let m = branch::Move {
        route: match merge {
            None => Route::Push,
            Some(m) if m.queue => Route::Queue,
            Some(_) => Route::Merge,
        },
        kind: f.kind,
        checks_passed: open.is_empty(),
        approved: kept.is_none_or(|r| merge.is_some_and(|m| m.approved.contains(&r.id))),
        evidenced: kept.is_none_or(|r| merge.is_some_and(|m| m.evidenced.contains(&r.id))),
        waived,
        may_push: match rule.map(|r| &r.push) {
            None | Some(MayPush::Writers) => true,
            Some(MayPush::Managers) => manages()?,
            Some(MayPush::Only(who)) => includes(v, who, member)?,
            Some(MayPush::Nobody) => false,
        },
        linear: f.merge_commit.is_none(),
        signed: f.unsigned.is_none(),
        changes_rules,
        rules_accepted: match merge {
            Some(m) => m.rules_accepted,
            None if !changes_rules => true,
            // The first commits of a repository bring its rules with them. After that a person
            // decides, and a push does not show that one is there (ACC-13).
            None if f.first => manages()?,
            None => match v.allow(Action::ChangeRules, &repo.scope()) {
                Ok(()) => true,
                Err(Fault::Refused(_)) => false,
                Err(broken) => return Err(broken),
            },
        },
    };
    let missing = branch::missing(rule.map(|r| demands(r, f.critical)).unwrap_or_default(), m);
    Ok(needs(missing, rule, f, open))
}

fn needs(m: Missing, rule: Option<&BranchRule>, f: &Facts, open: Vec<String>) -> Vec<Need> {
    let mut out = Vec::new();
    let mut add = |missing: bool, n: Need| {
        if missing {
            out.push(n);
        }
    };
    add(m.delete, Need::PermissionToDelete);
    add(m.history, Need::History);
    add(m.may_push, Need::PermissionToPush);
    add(m.queue, Need::Queue);
    add(m.checks, Need::Checks(open));
    add(m.approvals, Need::Approvals(rule.map_or(0, |r| r.approvals_for(f.critical))));
    add(m.evidence, Need::Evidence);
    add(m.rules, Need::AcceptedRules(f.changed_rules.clone()));
    if let Some(id) = f.merge_commit {
        add(m.linear, Need::NoMergeCommit(id));
    }
    if let Some(id) = f.unsigned {
        add(m.signed, Need::Signature(id));
    }
    out
}

/// What each rule that covers a branch finds missing from a change, without making it.
pub struct Verdict {
    /// Nothing may be left here for the branch to move.
    pub missing: Vec<Need>,
    /// What rules that only report would have asked for, with the rule.
    pub reported: Vec<(String, Vec<Need>)>,
    /// The rules that ask for some of it, each with what it asks for.
    pub asked_by: Vec<(String, Vec<Need>)>,
    pub rules: Vec<Rule>,
    kind: Kind,
    critical: bool,
}
impl Verdict {
    /// The rules behind what is missing, as `rulebook` knows them. Where a branch asks for more because
    /// of critical code, so is what marks that code.
    fn behind(&self, repo: &Repo) -> Vec<String> {
        let mut all: Vec<String> = self.asked_by.iter().map(|(r, _)| crate::ops::rules::rule_id(r)).collect();
        let marks = |(id, needs): &(String, Vec<Need>)| {
            let rule = self.rules.iter().find(|r| r.id == *id).map(|r| &r.rule);
            let more = |n: &Need| match n {
                Need::Approvals(_) => rule.is_some_and(BranchRule::more_approvals),
                Need::Evidence => rule.is_some_and(BranchRule::more_evidence),
                _ => false,
            };
            needs.iter().any(more)
        };
        if self.critical && self.asked_by.iter().any(marks) {
            all.push(crate::ops::rules::marks_id(&repo.id));
        }
        all
    }
}

/// Judges a move of a branch from where it is now. `to` is a commit in the repository, or nothing
/// to delete the branch.
pub fn judge(v: &View, repo: &Repo, branch: &str, to: Option<Oid>, through: &Through) -> Result<Verdict, Fault> {
    judge_in(v, &repo.reader(v)?, repo, branch, to, through)
}
/// As [`judge`], for a commit that is in `s` and need not be in the repository, such as the one a
/// merge would make.
pub fn judge_in(
    v: &View,
    s: &impl Source,
    repo: &Repo,
    branch: &str,
    to: Option<Oid>,
    through: &Through,
) -> Result<Verdict, Fault> {
    let from = current(v, repo, &format!("{HEADS}{branch}"))?.map(|r| r.target);
    let rules = rules_for(v, repo, branch)?;
    let main = current(v, repo, &format!("{HEADS}{}", repo.default_branch))?.map(|r| r.target);
    let f = facts(v, s, (repo, main), (branch, &rules), from, to)?;
    let mut missing = against(v, repo, None, &f, through)?;
    let (mut reported, mut asked_by) = (Vec::new(), Vec::new());
    let built_in = missing.clone();
    for r in &rules {
        let found = against(v, repo, Some(r), &f, through)?;
        if r.rule.report_only {
            // What it shares with no rule at all is refused anyway.
            let own: Vec<Need> = found.into_iter().filter(|n| !missing.contains(n)).collect();
            if !own.is_empty() {
                reported.push((r.id.clone(), own));
            }
        } else {
            let own: Vec<Need> = found.iter().filter(|n| !built_in.contains(n)).cloned().collect();
            if !own.is_empty() {
                asked_by.push((r.id.clone(), own));
            }
            for n in found {
                if !missing.contains(&n) {
                    missing.push(n);
                }
            }
        }
    }
    Ok(Verdict { missing, reported, asked_by, rules, kind: f.kind, critical: f.critical })
}

fn say(n: &Need, branch: &str) -> String {
    match n {
        Need::Checks(c) => format!(
            "These checks have not passed on exactly this version: {}. Open a pull request, or push it to another branch first so that they run.",
            c.join(", ")
        ),
        Need::Queue => {
            format!("{branch} changes only through the merge queue. Open a pull request and add it to the queue.")
        }
        Need::Approvals(n) => {
            format!("{branch} needs {n} approving review{}. Open a pull request.", if *n == 1 { "" } else { "s" })
        }
        Need::Evidence => {
            format!("{branch} needs evidence with each change. Open a pull request, which lists what is needed.")
        }
        Need::PermissionToPush => {
            format!("You cannot push to {branch} directly. Push to another branch and open a pull request.")
        }
        Need::NoMergeCommit(id) => {
            format!("{branch} takes no merge commits, and {} is one. Rebase your commits onto {branch}.", id.short())
        }
        Need::Signature(id) => format!(
            "{branch} takes only signed commits, and nobody known has signed {}. Sign it, and add your public key to Plumbline if it is not there yet.",
            id.short()
        ),
        Need::History => {
            format!("This would take commits off {branch}. Bring in its latest version first, then push again.")
        }
        Need::PermissionToDelete => format!("A rule keeps {branch} from being deleted."),
        Need::AcceptedRules(files) => format!(
            "This changes how changes to {branch} are judged ({}). A person who manages the repository has to accept that. Open a pull request for it, or make this change on screen.",
            if files.is_empty() { "a required check".into() } else { files.join(", ") }
        ),
    }
}
/// The same in short, for whoever looks at what a rule on trial would have refused.
fn lacks(n: &Need) -> String {
    match n {
        Need::Checks(c) => format!("These checks had not passed: {}.", c.join(", ")),
        Need::Queue => "It did not go through the merge queue.".into(),
        Need::Approvals(1) => "It needed 1 more approval.".into(),
        Need::Approvals(n) => format!("It needed {n} more approvals."),
        Need::Evidence => "It lacked evidence.".into(),
        Need::PermissionToPush => "Whoever pushed it may not push directly.".into(),
        Need::NoMergeCommit(id) => format!("{} is a merge commit.", id.short()),
        Need::Signature(id) => format!("Nobody known has signed {}.", id.short()),
        Need::History => "It took commits off the branch.".into(),
        Need::PermissionToDelete => "It deleted the branch.".into(),
        Need::AcceptedRules(_) => "It changed how changes are judged, and nobody had accepted that.".into(),
    }
}
/// Keeps what a rule on trial would have refused, for the page where it is set.
fn note(
    tx: &mut Tx,
    (repo, rules): (&Repo, &[Rule]),
    id: &str,
    (branch, commit): (&str, Option<Oid>),
    missing: &[Need],
) -> Result<(), Fault> {
    let Some(rule) = rules.iter().find(|r| r.id == id) else { return Ok(()) };
    let (at, by) = (tx.now(), tx.actor().author());
    let new = WouldRefuse { at, by, branch: branch.into(), commit, missing: missing.iter().map(lacks).collect() };
    tx.as_system("what a rule on trial finds is kept whoever makes the change", |tx| {
        let old = tx.get::<Trial>(&(repo.id.clone(), rule.id.clone()))?.filter(|t| t.version == rule.version);
        let mut t = old.unwrap_or_else(|| Trial {
            repo: repo.id.clone(),
            rule: rule.id.clone(),
            version: rule.version,
            refused: 0,
            latest: Vec::new(),
        });
        t.refused += 1;
        t.latest.insert(0, new);
        t.latest.truncate(Trial::LATEST);
        tx.put(&t)
    })
}
/// A refusal that says what to do about everything that is missing.
pub fn refusal(missing: &[Need], branch: &str) -> Fault {
    let text: Vec<String> = missing.iter().map(|n| say(n, branch)).collect();
    Fault::conflict(text.join(" ")).with(json!({ "missing": missing }))
}

pub fn current(v: &View, repo: &Repo, name: &str) -> Result<Option<Ref>, Fault> {
    v.get(&(repo.id.clone(), name.to_owned()))
}

/// The branches and tags for which `wanted` holds. A run that reads them has read nothing of the
/// others, such as the commits of a stranger's pull request, which are kept under names of
/// Plumbline's own (ACC-14).
pub fn names(v: &View, repo: &Repo, wanted: impl Fn(&Ref) -> bool) -> Result<Vec<Ref>, Fault> {
    let all = v.as_system("only what is wanted is read as whoever asks, below", |v| {
        let all = v.list::<Ref>(&(&repo.id,), None, usize::MAX)?.items;
        Ok(all.into_iter().filter(|r| (r.branch().is_some() || r.tag().is_some()) && wanted(r)).collect::<Vec<_>>())
    })?;
    all.iter().filter_map(|r| v.get::<Ref>(&(repo.id.clone(), r.name.clone())).transpose()).collect()
}
/// Whether nothing was ever pushed to it.
pub fn is_empty(v: &View, repo: &Repo) -> Result<bool, Fault> {
    v.as_system("only whether there is anything is learned from it", |v| {
        Ok(v.list::<Ref>(&(&repo.id,), None, 1)?.items.is_empty())
    })
}

/// One move, as asked for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Move {
    /// In full, such as `refs/heads/main` or `refs/tags/v1`.
    pub name: String,
    /// Where it is now, as far as you know. Absent if it does not exist. The move is refused if it
    /// has moved since.
    #[serde(default)]
    pub from: Option<Oid>,
    /// Where it should be. Absent to delete it.
    #[serde(default)]
    pub to: Option<Oid>,
}

/// What other areas know about whoever pushes and fetches. `crates/app` fills it in, because areas do
/// not depend on each other.
#[derive(Clone, Copy)]
pub struct Guard {
    /// Whether the actor may push to a branch or tag, by its whole name, such as one that someone else
    /// is working on.
    pub may_push: fn(&View, &Repo, &str) -> Result<(), Fault>,
    /// Whether the actor is not to be offered branches with something from outside that nobody
    /// accepted.
    pub stays_clean: fn(&View) -> Result<bool, Fault>,
}

/// Names that are copied with a repository.
pub(crate) const HEADS_AND_TAGS: [&str; 2] = [HEADS, TAGS];

/// Moves a branch or tag, or refuses with what is missing. Does nothing if it is there already.
pub fn move_ref(tx: &mut Tx, repo: &Repo, m: &Move, through: &Through) -> Result<(), Fault> {
    if repo.state != RepoState::Active {
        return Err(crate::ops::closed(tx, repo)?);
    }
    if *through == Through::Push {
        tx.require(&repo.scope(), Level::Write)?;
    }
    let (branch, tag) = (m.name.strip_prefix(HEADS), m.name.strip_prefix(TAGS));
    let short = branch.or(tag).ok_or_else(|| {
        Fault::invalid(format!("{} is neither a branch (refs/heads/…) nor a tag (refs/tags/…).", m.name))
    })?;
    if !names::is_ref_name(short) {
        return Err(Fault::invalid(format!("{short} cannot be the name of a branch or tag.")));
    }
    if !matches!(through, Through::Merge(Merge { queue: true, .. }))
        && let Some(of) = fix::original(tx, &repo.id)?
        && tx.as_system("whether both have this branch", |tx| current(tx, &of, &m.name))?.is_some()
    {
        return Err(Fault::conflict(format!(
            "{short} is the original's branch, which this private copy only follows. Push to a branch of your own, and open a pull request for it here."
        )));
    }
    let outside = mirror::decided_by(tx, &repo.id, &m.name)?;
    match (&outside, *through == Through::Outside) {
        (Some(host), false) => {
            return Err(Fault::conflict(format!(
                "{short} is decided by {host}, so it cannot be changed here. Change it there, or use another branch."
            )));
        }
        (None, true) if branch.map(|b| mine(tx, repo, b)).transpose()?.unwrap_or(false) => {
            return Err(Fault::conflict(format!(
                "{short} is protected here, so what someone changed there does not come. Propose it in a pull request here."
            )));
        }
        // It was here before the mirror, and is taken over only if nothing gets lost.
        (None, true) if !takes_over(tx, repo, m)? => {
            return Err(Fault::conflict(format!(
                "{short} here has commits that the other host does not. Delete it here or leave it out of the mirror."
            )));
        }
        _ => {}
    }
    let now = current(tx, repo, &m.name)?;
    let at = now.as_ref().map(|r| r.target);
    if at != m.from {
        let e = Fault::conflict(format!("{short} has moved since you last looked. Fetch it, then try again."));
        return Err(e.with(json!({ "now": at })));
    }
    if at == m.to {
        return Ok(());
    }
    if *through == Through::Push {
        (tx.service::<Guard>()?.may_push)(tx, repo, &m.name)?;
    }
    if let Some(to) = m.to {
        let kind = repo.reader(tx)?.kind(to)?;
        if kind.is_none() || (branch.is_some() && kind != Some(ObjectKind::Commit)) {
            return Err(Fault::invalid(format!(
                "{} is not a commit in this repository. Push it first, or name another one.",
                to.short()
            )));
        }
        if at.is_none() {
            tx.as_system("a run that pushes has not read some other branch by this", |v| in_the_way(v, repo, &m.name))?;
        }
    }
    // Whoever follows the branch has to know, also where nobody here decided it.
    let mut rewritten = match (branch, at, m.to) {
        (Some(_), Some(from), Some(to)) if *through == Through::Outside => {
            !walk::is_ancestor(&repo.reader(tx)?, from, to).map_err(fault)?
        }
        _ => false,
    };
    if let Some(b) = branch.filter(|_| *through != Through::Outside) {
        if m.to.is_none() && b == repo.default_branch {
            return Err(Fault::conflict(format!(
                "{b} is the default branch. Choose another default before deleting it."
            )));
        }
        let verdict = judge(tx, repo, b, m.to, through)?;
        if !verdict.missing.is_empty() {
            let e = refusal(&verdict.missing, b);
            let about = subject(repo, &m.name);
            return Err(rulebook::because(tx, e, &verdict.behind(repo), &about, &repo.scope())?);
        }
        for (rule, missing) in verdict.reported {
            note(tx, (repo, &verdict.rules), &rule, (b, m.to), &missing)?;
            let e = Judged { repo: repo.id.clone(), branch: b.into(), rule, missing };
            tx.emit(&repo.scope(), &subject(repo, &m.name), &e)?;
        }
        rewritten = verdict.kind == Kind::Rewrite;
    }
    let id = save(tx, repo, &m.name, m.to, through)?;
    tell(tx, repo, &m.name, (at, m.to), rewritten, id)
}
/// Puts the first commit on the default branch of a new repository, by the rules for a first push.
/// `untrusted` says why its files cannot be relied on, if they cannot (ACC-14).
pub(crate) fn begin(tx: &mut Tx, repo: &Repo, to: Oid, untrusted: Option<Untrusted>) -> Result<(), Fault> {
    let name = format!("{HEADS}{}", repo.default_branch);
    if current(tx, repo, &name)?.is_some() {
        return Err(Fault::Broken("only an empty repository begins with a template".into()));
    }
    let missing = judge(tx, repo, &repo.default_branch, Some(to), &Through::Push)?.missing;
    if !missing.is_empty() {
        return Err(refusal(&missing, &repo.default_branch));
    }
    let id = save(tx, repo, &name, Some(to), &Through::Merge(Merge { untrusted, ..Merge::default() }))?;
    tell(tx, repo, &name, (None, Some(to)), false, id)
}
/// Says where a branch or tag went.
fn tell(
    tx: &mut Tx,
    repo: &Repo,
    name: &str,
    (from, to): (Option<Oid>, Option<Oid>),
    rewritten: bool,
    id: String,
) -> Result<(), Fault> {
    let branch = name.starts_with(HEADS);
    let short = name.strip_prefix(HEADS).or(name.strip_prefix(TAGS)).unwrap_or(name).to_owned();
    let (scope, about, repo) = (repo.scope(), subject(repo, name), repo.id.clone());
    match (branch, from, to) {
        (true, from, Some(to)) => {
            tx.emit(&scope, &about, &BranchMoved { repo, branch: short, from, to, rewritten, id })
        }
        (true, Some(from), None) => tx.emit(&scope, &about, &BranchDeleted { repo, branch: short, from }),
        (false, from, Some(to)) => tx.emit(&scope, &about, &TagMoved { repo, tag: short, from, to }),
        (false, Some(from), None) => tx.emit(&scope, &about, &TagDeleted { repo, tag: short, from }),
        (_, None, None) => Ok(()),
    }
}
/// Has a branch or tag of a private copy be where it is in the original.
pub(crate) fn follow(tx: &mut Tx, copy: &Repo, name: &str, to: Option<Oid>, m: Merge) -> Result<(), Fault> {
    let from = current(tx, copy, name)?.map(|r| r.target);
    let id = save(tx, copy, name, to, &Through::Merge(m))?;
    tell(tx, copy, name, (from, to), false, id)
}
/// Says that a private copy has this branch, which it was made with.
pub(crate) fn began(tx: &mut Tx, copy: &Repo, r: &Ref) -> Result<(), Fault> {
    tell(tx, copy, &r.name, (None, Some(r.target)), false, r.id.clone().unwrap_or_default())
}

/// Whether a branch began here, is only also there, and is protected.
fn mine(v: &View, repo: &Repo, branch: &str) -> Result<bool, Fault> {
    let to = mirror::get(v, &repo.id, Direction::To)?.filter(|m| m.beside);
    let sent = to.is_some_and(|m| m.known.contains_key(&format!("{HEADS}{branch}")));
    Ok(sent && is_protected(&rules_for(v, repo, branch)?))
}
/// Whether the other host's version of a branch or tag has all that is in the one here.
fn takes_over(v: &View, repo: &Repo, m: &Move) -> Result<bool, Fault> {
    let Some((to, mirror)) = m.to.zip(mirror::get(v, &repo.id, Direction::From)?) else { return Ok(false) };
    Ok(match current(v, repo, &m.name)? {
        Some(r) if r.target != to && m.name.starts_with(HEADS) => {
            walk::is_ancestor(&repo.reader(v)?, r.target, to).map_err(fault)?
        }
        Some(r) => r.target == to,
        None => mirror.beside,
    })
}

/// What a branch or tag is called where things are followed and versions are kept.
pub fn subject(repo: &Repo, name: &str) -> String {
    format!("ref:{}/{name}", repo.id)
}

/// Keeps a commit under a name of Plumbline's own, such as `refs/pull/12/head`, so that it can be
/// fetched and is not cleared away. Not for branches or tags.
pub fn keep(tx: &mut Tx, repo: &Repo, name: &str, to: Option<Oid>) -> Result<(), Fault> {
    let own = ["refs/pull/", "refs/queue/", mirror::ARRIVED];
    if !own.iter().any(|o| name.starts_with(o)) {
        return Err(Fault::Broken(format!("{name} is not a name to keep commits under")));
    }
    save(tx, repo, name, to, &Through::Push)?;
    Ok(())
}
/// The same for something Plumbline made out of what others wrote. `untrusted` says why that cannot
/// be relied on, if it cannot (ACC-14).
pub fn keep_made(
    tx: &mut Tx,
    repo: &Repo,
    name: &str,
    to: Option<Oid>,
    untrusted: Option<Untrusted>,
) -> Result<(), Fault> {
    if !name.starts_with("refs/queue/") {
        return Err(Fault::Broken(format!("{name} is not a name to keep the queue's commits under")));
    }
    save(tx, repo, name, to, &Through::Merge(Merge { untrusted, ..Merge::default() }))?;
    Ok(())
}

/// Gives the id of the branch or tag.
fn save(tx: &mut Tx, repo: &Repo, name: &str, to: Option<Oid>, through: &Through) -> Result<String, Fault> {
    let old =
        tx.as_system("what it replaces decides whether the new can be relied on", |tx| current(tx, repo, name))?;
    let (moved_by, moved_at) = (tx.actor().author(), tx.now());
    let content = to.map(|t| t.to_string()).unwrap_or_default();
    let mut origin = tx.origin(&repo.scope(), &[&content], old.as_ref().map(|o| &o.origin))?;
    if let Through::Merge(m) = through {
        // Who presses the button says nothing about who wrote it.
        origin.untrusted = origin.untrusted.or(m.untrusted);
    }
    if name.strip_prefix(HEADS) == Some(&repo.default_branch) {
        crate::search::soon(tx, repo)?;
    }
    let id = old.as_ref().and_then(|o| o.id.clone()).unwrap_or_else(|| tx.new_id());
    let kept = Some(id.clone());
    tx.as_system("judged above, by the rules for the branch", |tx| match (to, old) {
        (Some(target), _) => {
            tx.put(&Ref { repo: repo.id.clone(), name: name.into(), target, moved_by, moved_at, origin, id: kept })
        }
        (None, Some(old)) => tx.remove(&old),
        (None, None) => Ok(()),
    })?;
    crate::packs::watch(tx, repo)?;
    mirror::moved(tx, &repo.id, name)?;
    Ok(id)
}

/// Git keeps names as files and folders, so `a` and `a/b` cannot both exist.
fn in_the_way(v: &View, repo: &Repo, name: &str) -> Result<(), Fault> {
    let clash = |other: &str| {
        let short = other.trim_start_matches(HEADS).trim_start_matches(TAGS);
        Err(Fault::conflict(format!(
            "{short} exists, and one name cannot be a folder inside another. Choose another name."
        )))
    };
    for (i, _) in name.match_indices('/') {
        if current(v, repo, &name[..i])?.is_some() {
            return clash(&name[..i]);
        }
    }
    // Names are in order, so if there is one inside this one it is among those that follow.
    let inside = format!("{name}/");
    let mut after = None;
    loop {
        let page = v.as_system("only a name that is in the way is told", |v| {
            v.list::<Ref>(&(&repo.id,), after.as_deref(), 500)
        })?;
        if let Some(r) = page.items.iter().find(|r| r.name.starts_with(&inside)) {
            return clash(&r.name);
        }
        match page.next {
            Some(n) => after = Some(n),
            None => return Ok(()),
        }
    }
}
