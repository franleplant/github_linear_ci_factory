//! The one way a branch or tag moves (G1, G2). A push, an edit on screen, a direct merge and the
//! merge queue all come through [`move_ref`], in the commit that also records why.

use crate::checks;
use crate::model::*;
use crate::packs::fault;
use kernel::access::TeamMember;
use kernel::trust::Untrusted;
use kernel::*;
use objects::{Kind as ObjectKind, Mode, Oid, Source, names, walk};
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

/// The rules that cover a branch now, by identifier.
pub fn rules_for(v: &View, repo: &Repo, branch: &str) -> Result<Vec<Rule>, Fault> {
    let mut all = v.list::<Rule>(&(&repo.id,), None, usize::MAX)?.items;
    all.retain(|r| !r.removed && names::matches(&r.rule.pattern, branch));
    Ok(all)
}
pub fn is_protected(rules: &[Rule]) -> bool {
    rules.iter().any(|r| !r.rule.report_only)
}

fn demands(r: &BranchRule) -> Demands {
    Demands {
        checks: !r.checks.is_empty(),
        queue: r.queue,
        approvals: r.approvals > 0,
        evidence: !r.evidence.is_empty(),
        restricted: r.push != MayPush::Writers,
        linear: r.linear,
        signed: false,
        keep_history: !r.allow_rewrite,
        keep: !r.allow_delete,
    }
}

/// Whether someone is among these, by themselves or through a team.
pub fn includes(v: &View, subjects: &[Subject], member: &str) -> Result<bool, Fault> {
    for s in subjects {
        let yes = match s {
            Subject::Member(m) => m == member,
            Subject::Team(t) => v.as_system("whether a rule names someone, wherever their team is", |v| {
                Ok(v.get::<TeamMember>(&(t.clone(), member.to_owned()))?.is_some())
            })?,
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
    tree: Option<Oid>,
    changed_rules: Vec<String>,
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
    s: &impl Source,
    (repo, main): (&Repo, Option<Oid>),
    (branch, rules): (&str, &[Rule]),
    from: Option<Oid>,
    to: Option<Oid>,
) -> objects::Result<Facts> {
    let Some(to) = to else {
        return Ok(Facts { kind: Kind::Delete, merge_commit: None, tree: None, changed_rules: vec![] });
    };
    let kind = match from {
        None => Kind::Create,
        Some(f) if walk::is_ancestor(s, f, to)? => Kind::Forward,
        Some(_) => Kind::Rewrite,
    };
    let tree = s.commit(to)?.tree;
    let merge_commit = if rules.iter().any(|r| r.rule.linear) {
        // A new branch starts from the default one, as far as anyone can say.
        let old: Vec<Oid> = from.or(main).into_iter().collect();
        let new = walk::log(s, &[to], &old, 0, usize::MAX)?;
        new.into_iter().find(|(_, c)| c.parents.len() > 1).map(|(id, _)| id)
    } else {
        None
    };
    let counts = branch == repo.default_branch || is_protected(rules);
    let changed_rules = if counts {
        let before = from.map(|f| s.commit(f)).transpose()?.map(|c| c.tree);
        rule_files(s, before, tree, rules.iter().any(|r| !r.rule.checks.is_empty()))?
    } else {
        vec![]
    };
    Ok(Facts { kind, merge_commit, tree: Some(tree), changed_rules })
}

/// What one rule, or none, finds missing.
fn against(v: &View, repo: &Repo, kept: Option<&Rule>, f: &Facts, through: &Through) -> Result<Vec<Need>, Fault> {
    let rule = kept.map(|k| &k.rule);
    let member = &v.actor().member;
    let manages = || Ok::<_, Fault>(v.level(&repo.scope())? >= Level::Manage);
    let open = match (rule, f.tree) {
        (Some(r), Some(tree)) => checks::not_passed(v, repo, tree, &r.checks)?,
        _ => vec![],
    };
    let merge = match through {
        Through::Push => None,
        Through::Merge(m) => Some(m),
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
        signed: false,
        changes_rules,
        rules_accepted: match merge {
            Some(m) => m.rules_accepted,
            None => !changes_rules || manages()?,
        },
    };
    let missing = branch::missing(rule.map(demands).unwrap_or_default(), m);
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
    add(m.approvals, Need::Approvals(rule.map_or(0, |r| r.approvals)));
    add(m.evidence, Need::Evidence);
    add(m.rules, Need::AcceptedRules(f.changed_rules.clone()));
    if let Some(id) = f.merge_commit {
        add(m.linear, Need::NoMergeCommit(id));
    }
    out
}

/// What each rule that covers a branch finds missing from a change, without making it.
pub struct Verdict {
    /// Nothing may be left here for the branch to move.
    pub missing: Vec<Need>,
    /// What rules that only report would have asked for, with the rule.
    pub reported: Vec<(String, Vec<Need>)>,
    pub rules: Vec<Rule>,
    kind: Kind,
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
    let f = facts(s, (repo, main), (branch, &rules), from, to).map_err(fault)?;
    let mut missing = against(v, repo, None, &f, through)?;
    let mut reported = Vec::new();
    for r in &rules {
        let found = against(v, repo, Some(r), &f, through)?;
        if r.rule.report_only {
            // What it shares with no rule at all is refused anyway.
            let own: Vec<Need> = found.into_iter().filter(|n| !missing.contains(n)).collect();
            if !own.is_empty() {
                reported.push((r.id.clone(), own));
            }
        } else {
            for n in found {
                if !missing.contains(&n) {
                    missing.push(n);
                }
            }
        }
    }
    Ok(Verdict { missing, reported, rules, kind: f.kind })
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
        Need::History => {
            format!("This would take commits off {branch}. Bring in its latest version first, then push again.")
        }
        Need::PermissionToDelete => format!("A rule keeps {branch} from being deleted."),
        Need::AcceptedRules(files) => format!(
            "This changes how changes to {branch} are judged ({}). Someone who manages the repository has to push it or accept it in a pull request.",
            if files.is_empty() { "a required check".into() } else { files.join(", ") }
        ),
    }
}
/// A refusal that says what to do about everything that is missing.
pub fn refusal(missing: &[Need], branch: &str) -> Fault {
    let text: Vec<String> = missing.iter().map(|n| say(n, branch)).collect();
    Fault::conflict(text.join(" ")).with(json!({ "missing": missing }))
}

pub fn current(v: &View, repo: &Repo, name: &str) -> Result<Option<Ref>, Fault> {
    v.get(&(repo.id.clone(), name.to_owned()))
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

/// Asks other areas whether the actor may push to a branch, such as one that someone else is working
/// on. `crates/app` fills it in, because areas do not depend on each other.
#[derive(Clone, Copy)]
pub struct Guard(pub fn(&View, &Repo, &str) -> Result<(), Fault>);

/// Moves a branch or tag, or refuses with what is missing. Does nothing if it is there already.
pub fn move_ref(tx: &mut Tx, repo: &Repo, m: &Move, through: &Through) -> Result<(), Fault> {
    if repo.state != RepoState::Active {
        return Err(Fault::conflict("This repository is archived. Someone who manages it can open it again."));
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
    let now = current(tx, repo, &m.name)?;
    let at = now.as_ref().map(|r| r.target);
    if at != m.from {
        let e = Fault::conflict(format!("{short} has moved since you last looked. Fetch it, then try again."));
        return Err(e.with(json!({ "now": at })));
    }
    if at == m.to {
        return Ok(());
    }
    if let Some(to) = m.to {
        let kind = repo.reader(tx)?.kind(to)?;
        if kind.is_none() || (branch.is_some() && kind != Some(ObjectKind::Commit)) {
            return Err(Fault::invalid(format!("{} is not a commit in this repository.", to.short())));
        }
        if at.is_none() {
            in_the_way(tx, repo, &m.name)?;
        }
    }
    let mut rewritten = false;
    if let Some(b) = branch {
        if m.to.is_none() && b == repo.default_branch {
            return Err(Fault::conflict(format!(
                "{b} is the default branch. Choose another default before deleting it."
            )));
        }
        if *through == Through::Push {
            (tx.service::<Guard>()?.0)(tx, repo, b)?;
        }
        let verdict = judge(tx, repo, b, m.to, through)?;
        if !verdict.missing.is_empty() {
            return Err(refusal(&verdict.missing, b));
        }
        for (rule, missing) in verdict.reported {
            let e = Judged { repo: repo.id.clone(), branch: b.into(), rule, missing };
            tx.emit(&repo.scope(), &subject(repo, &m.name), &e)?;
        }
        rewritten = verdict.kind == Kind::Rewrite;
    }
    save(tx, repo, &m.name, m.to, through)?;
    let (repo_id, from, name) = (repo.id.clone(), at, short.to_owned());
    let (scope, about) = (repo.scope(), subject(repo, &m.name));
    match (branch.is_some(), from, m.to) {
        (true, from, Some(to)) => {
            tx.emit(&scope, &about, &BranchMoved { repo: repo_id, branch: name, from, to, rewritten })
        }
        (true, Some(from), None) => tx.emit(&scope, &about, &BranchDeleted { repo: repo_id, branch: name, from }),
        (false, from, Some(to)) => tx.emit(&scope, &about, &TagMoved { repo: repo_id, tag: name, from, to }),
        (false, Some(from), None) => tx.emit(&scope, &about, &TagDeleted { repo: repo_id, tag: name, from }),
        (_, None, None) => Ok(()),
    }
}

/// What a branch or tag is called where things are followed and versions are kept.
pub fn subject(repo: &Repo, name: &str) -> String {
    format!("ref:{}/{name}", repo.id)
}

/// Keeps a commit under a name of Plumbline's own, such as `refs/pull/12/head`, so that it can be
/// fetched and is not cleared away. Not for branches or tags.
pub fn keep(tx: &mut Tx, repo: &Repo, name: &str, to: Option<Oid>) -> Result<(), Fault> {
    if !name.starts_with("refs/pull/") && !name.starts_with("refs/queue/") {
        return Err(Fault::Broken(format!("{name} is not a name to keep commits under")));
    }
    save(tx, repo, name, to, &Through::Push)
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
    save(tx, repo, name, to, &Through::Merge(Merge { untrusted, ..Merge::default() }))
}

fn save(tx: &mut Tx, repo: &Repo, name: &str, to: Option<Oid>, through: &Through) -> Result<(), Fault> {
    let old =
        tx.as_system("what it replaces decides whether the new can be relied on", |tx| current(tx, repo, name))?;
    let (moved_by, moved_at) = (tx.actor().member.clone(), tx.now());
    let content = to.map(|t| t.to_string()).unwrap_or_default();
    let mut origin = tx.origin(&repo.scope(), &[&content], old.as_ref().map(|o| &o.origin))?;
    if let Through::Merge(m) = through {
        // Who presses the button says nothing about who wrote it.
        origin.untrusted = origin.untrusted.or(m.untrusted);
    }
    tx.as_system("judged above, by the rules for the branch", |tx| match (to, old) {
        (Some(target), _) => {
            tx.put(&Ref { repo: repo.id.clone(), name: name.into(), target, moved_by, moved_at, origin })
        }
        (None, Some(old)) => tx.remove(&old),
        (None, None) => Ok(()),
    })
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
        let page = v.list::<Ref>(&(&repo.id,), after.as_deref(), 500)?;
        if let Some(r) = page.items.iter().find(|r| r.name.starts_with(&inside)) {
            return clash(&r.name);
        }
        match page.next {
            Some(n) => after = Some(n),
            None => return Ok(()),
        }
    }
}
