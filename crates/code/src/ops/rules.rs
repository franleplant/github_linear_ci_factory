use super::{find, to_change};
use crate::model::*;
use kernel::access::Member;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RulesIn {
    pub repo: String,
    /// Only the rules that cover this branch.
    #[serde(default)]
    pub branch: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RulesOut {
    pub rules: Vec<Rule>,
    /// What those that only report would have refused so far.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trials: Vec<Trial>,
}
operation!(Rules: RulesIn => RulesOut, "code.rules", "Branch rules", "What has to be true before branches change: who can push, checks, approvals, evidence, and the merge queue.");
impl Query for Rules {
    fn run(v: &View, i: RulesIn) -> Result<RulesOut, Fault> {
        if i.repo == EVERY {
            v.require(&Scope::org(), Level::Read)?;
            let mut rules = crate::gate::for_every(v)?;
            rules.retain(|r| i.branch.as_ref().is_none_or(|b| objects::names::matches(&r.rule.pattern, b)));
            return Ok(RulesOut { rules, trials: Vec::new() });
        }
        let repo = find(v, &i.repo)?;
        let rules = match &i.branch {
            Some(b) => crate::gate::rules_for(v, &repo, b)?,
            None => {
                let mut all = crate::gate::for_every(v)?;
                all.extend(v.list::<Rule>(&(&repo.id,), None, usize::MAX)?.items);
                all.retain(|r| !r.removed);
                all
            }
        };
        let mut trials = Vec::new();
        for r in rules.iter().filter(|r| r.rule.report_only) {
            let t = v.get::<Trial>(&(repo.id.clone(), r.id.clone()))?;
            trials.extend(t.filter(|t| t.version == r.version));
        }
        Ok(RulesOut { rules, trials })
    }
}

operation!(SetRule: SetRuleIn => Rule, "code.set_rule", "Set branch rule", "Adds a rule for branches, or changes one, with a reason. All rules that cover a branch apply together. Only a person can do this. Anyone else can propose it with `rules.propose`.", DESTRUCTIVE, NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetRuleIn {
    /// The repository, or `*` for every one there is and will be. For that you have to manage the
    /// organization. A repository can add rules of its own to it, and take nothing away.
    pub repo: String,
    /// The rule to change. A new one, if left out.
    #[serde(default)]
    pub id: Option<String>,
    pub rule: BranchRule,
    /// Why it is there, for whoever it stops.
    pub reason: String,
}
fn sensible(r: &BranchRule) -> Result<(), Fault> {
    let pattern = r.pattern.trim();
    if pattern.is_empty() || pattern != r.pattern || pattern.len() > 200 {
        return Err(Fault::invalid(
            "Say which branches the rule is for: a name such as main, or a pattern such as release/*.",
        ));
    }
    let bad = |c: &String| c.trim().is_empty() || c.len() > 200;
    if r.checks.iter().any(bad) || r.checks.len() > 100 {
        return Err(Fault::invalid("A rule has at most 100 checks, each with a name."));
    }
    if r.reported.iter().any(|c| bad(&c.check)) || r.reported.len() > 100 {
        return Err(Fault::invalid("A rule has at most 100 reported checks, each with a name."));
    }
    if r.approvals_for(true) > 20 {
        return Err(Fault::invalid("A rule can ask for at most 20 approvals."));
    }
    Ok(())
}
/// Where a rule holds: in one repository, or in all of them.
struct Where {
    id: String,
    name: String,
    scope: Scope,
}
impl Where {
    fn one(r: Repo) -> Where {
        Where { scope: r.scope(), id: r.id, name: r.name }
    }
    fn every() -> Where {
        Where { id: EVERY.into(), name: "every repository".into(), scope: Scope::org() }
    }
    fn find(v: &View, which: &str) -> Result<Where, Fault> {
        if which != EVERY {
            return find(v, which).map(Where::one);
        }
        v.require(&Scope::org(), Level::Read)?;
        Ok(Where::every())
    }
    fn to_change(tx: &Tx, which: &str) -> Result<Where, Fault> {
        if which != EVERY {
            return to_change(tx, which, Level::Manage).map(Where::one);
        }
        tx.require(&Scope::org(), Level::Manage)?;
        Ok(Where::every())
    }
}

/// Saves the next version of a rule and keeps it for good.
fn save(
    tx: &mut Tx,
    repo: &Where,
    old: Option<Rule>,
    rule: BranchRule,
    reason: &str,
    removed: bool,
) -> Result<Rule, Fault> {
    let r = Rule {
        id: match &old {
            Some(o) => o.id.clone(),
            None => tx.new_id(),
        },
        repo: repo.id.clone(),
        version: old.as_ref().map_or(1, |o| o.version + 1),
        rule,
        set_by: tx.actor().author(),
        set_at: tx.now(),
        removed,
    };
    let id = rule_id(&r.id);
    rulebook::saved(tx, rulebook::Saving { id, place: repo.scope.clone(), version: r.version, reason, removed })?;
    tx.put(&r)?;
    tx.put(&RuleVersion(r.clone()))?;
    let required = |b: &BranchRule| {
        let reported = b.reported.iter().map(|c| crate::checks::labelled(&c.check));
        if b.report_only { Vec::new() } else { b.checks.iter().cloned().chain(reported).collect() }
    };
    let kept = if removed { Vec::new() } else { required(&r.rule) };
    let was = old.map(|o| required(&o.rule)).unwrap_or_default();
    let e = RulesChanged {
        repo: repo.id.clone(),
        rule: r.id.clone(),
        version: r.version,
        checks_removed: was.into_iter().filter(|c| !kept.contains(c)).collect(),
    };
    tx.emit(&repo.scope, &format!("branch_rule:{}", r.id), &e)?;
    Ok(r)
}
impl Command for SetRule {
    fn run(tx: &mut Tx, i: SetRuleIn) -> Result<Rule, Fault> {
        let repo = Where::to_change(tx, &i.repo)?;
        sensible(&i.rule)?;
        for c in &i.rule.reported {
            if tx.get::<Member>(&c.by)?.is_none() {
                return Err(Fault::not_found("the member who is to report this check"));
            }
        }
        // A pattern may cover others as well, and then holds for those.
        if repo.id != EVERY
            && objects::names::is_ref_name(&i.rule.pattern)
            && let Some(host) = crate::mirror::decided_by(tx, &repo.id, &format!("{HEADS}{}", i.rule.pattern))?
        {
            return Err(Fault::conflict(format!(
                "{} is decided by {host}, so it cannot be protected here. Protect it there, or stop the mirror first.",
                i.rule.pattern
            )));
        }
        let old = i.id.map(|id| current(tx, &repo, id)).transpose()?;
        save(tx, &repo, old, i.rule, &i.reason, false)
    }
}
fn current(tx: &View, repo: &Where, id: String) -> Result<Rule, Fault> {
    let found = tx.get::<Rule>(&(repo.id.clone(), id))?.filter(|r| !r.removed);
    found.ok_or_else(|| Fault::not_found("such rule"))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichRule {
    pub repo: String,
    pub id: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Removed {}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RemoveRuleIn {
    pub repo: String,
    pub id: String,
    /// Why it is not needed any more.
    pub reason: String,
}
operation!(RemoveRule: RemoveRuleIn => Removed, "code.remove_rule", "Remove branch rule", "Ends a rule, with a reason. The branches it covered can then change without it. What it said stays on record. Only a person can do this. Anyone else can propose it with `rules.propose`.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for RemoveRule {
    fn run(tx: &mut Tx, i: RemoveRuleIn) -> Result<Removed, Fault> {
        let repo = Where::to_change(tx, &i.repo)?;
        let old = current(tx, &repo, i.id)?;
        let rule = old.rule.clone();
        save(tx, &repo, Some(old), rule, &i.reason, true)?;
        Ok(Removed {})
    }
}

operation!(History: WhichRule => RulesOut, "code.rule_history", "Rule history", "Every version of a branch rule, oldest first, with who set it and when.");
impl Query for History {
    fn run(v: &View, i: WhichRule) -> Result<RulesOut, Fault> {
        let repo = Where::find(v, &i.repo)?;
        let all = v.list::<RuleVersion>(&(&repo.id, &i.id), None, usize::MAX)?.items;
        if all.is_empty() {
            return Err(Fault::not_found("such rule"));
        }
        Ok(RulesOut { rules: all.into_iter().map(|r| r.0).collect(), trials: Vec::new() })
    }
}

pub fn rule_id(id: &str) -> String {
    format!("branch_rule:{id}")
}
/// The kind of rule that a repository's list of critical code is, and that rule of a repository.
pub const MARKED: &str = "critical_code";
pub fn marks_id(repo: &str) -> String {
    format!("{MARKED}:{repo}")
}
/// These rules, for proposing them and for the page that lists all rules.
pub const RULES: rulebook::Kind = rulebook::Kind {
    name: "branch_rule",
    ops: &[SetRule::NAME, RemoveRule::NAME],
    about,
    set,
    now,
    copy: Some(copy),
    also: None,
};

fn about(v: &View, op: &str, input: &Value) -> Result<rulebook::About, Fault> {
    if op == RemoveRule::NAME {
        let i: RemoveRuleIn = read(input)?;
        let repo = Where::find(v, &i.repo)?;
        let old = current(v, &repo, i.id)?;
        let reads = rulebook::Reads { says: vec!["This rule ends.".into()], ..reads(&repo, &old.rule) };
        return Ok(rulebook::About { place: repo.scope.clone(), rule: Some(rule_id(&old.id)), reads });
    }
    let i: SetRuleIn = read(input)?;
    sensible(&i.rule)?;
    let repo = Where::find(v, &i.repo)?;
    let old = i.id.map(|id| current(v, &repo, id)).transpose()?;
    Ok(rulebook::About { place: repo.scope.clone(), rule: old.map(|o| rule_id(&o.id)), reads: reads(&repo, &i.rule) })
}
fn read<T: serde::de::DeserializeOwned>(input: &Value) -> Result<T, Fault> {
    serde_json::from_value(input.clone()).map_err(|e| Fault::invalid(format!("This is not a branch rule: {e}.")))
}
fn set(tx: &mut Tx, op: &str, input: Value) -> Result<String, Fault> {
    if op == RemoveRule::NAME {
        let i: RemoveRuleIn = read(&input)?;
        let id = rule_id(&i.id);
        RemoveRule::run(tx, i)?;
        return Ok(id);
    }
    Ok(rule_id(&SetRule::run(tx, read(&input)?)?.id))
}
fn now(v: &View, r: &rulebook::Rule) -> Result<rulebook::Reads, Fault> {
    let Some((_, id)) = r.id.split_once(':') else { return Ok(rulebook::Reads::default()) };
    let repo = match r.place.0.strip_prefix("repo:") {
        Some(repo) => v.get::<Repo>(&repo.to_owned())?.map(Where::one),
        None => Some(Where::every()),
    };
    let Some(repo) = repo else { return Ok(rulebook::Reads::default()) };
    let rule = v.get::<Rule>(&(repo.id.clone(), id.to_owned()))?;
    Ok(rule.map(|r| reads(&repo, &r.rule)).unwrap_or_default())
}
fn copy(v: &View, r: &rulebook::Rule, to: &str) -> Result<Option<Value>, Fault> {
    let (Some(repo), Some((_, id))) = (r.place.0.strip_prefix("repo:"), r.id.split_once(':')) else { return Ok(None) };
    let rule = v.get::<Rule>(&(repo.to_owned(), id.to_owned()))?;
    Ok(rule.map(|r| json!(SetRuleIn { repo: to.into(), id: None, rule: r.rule, reason: String::new() })))
}
fn reads(repo: &Where, r: &BranchRule) -> rulebook::Reads {
    rulebook::Reads {
        title: match repo.id == EVERY {
            true => format!("Branch {} in every repository", r.pattern),
            false => format!("Branch {} of {}", r.pattern, repo.name),
        },
        says: says(r),
        address: if repo.id == EVERY { "/settings/policy".into() } else { format!("/code/{}/rules", repo.name) },
    }
}
/// What a rule asks for, one thing in each sentence, the most important first.
fn says(r: &BranchRule) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    let mut say = |is: bool, what: &str| {
        if is {
            all.push(what.to_owned());
        }
    };
    say(r.report_only, "It only reports what it would refuse.");
    say(r.push == MayPush::Nobody, "Changes come only through pull requests.");
    say(r.push == MayPush::Managers, "Only those who manage the repository can push.");
    say(matches!(r.push, MayPush::Only(_)), "Only those it names can push.");
    say(r.queue, "Changes merge only through the merge queue.");
    say(r.linear, "No merge commits.");
    say(r.signed, "Every commit has to be signed.");
    say(r.review.threads, "Threads that people began have to be resolved.");
    say(r.review.keep, "An approval goes on counting after new commits.");
    say(r.review.not_by_askers, "Approvals by those who asked for the work do not count.");
    say(r.review.same_sponsor, "Agents of the same person or team count as independent of each other.");
    say(r.review.agents == AgentApprovals::Always, "Approvals by agents count.");
    say(matches!(r.review.agents, AgentApprovals::Within(_)), "Approvals by agents count for some paths.");
    say(r.review.allow_untrusted, "What nobody with write access accepted can merge by itself.");
    say(!r.bypass.is_empty(), "Those it names can merge without approvals or evidence, giving a reason.");
    say(r.method == Some(Method::Merge), "Pull requests merge with a merge commit.");
    say(r.method == Some(Method::Squash), "Pull requests merge as one commit.");
    say(r.method == Some(Method::Rebase), "Pull requests are put on top of the branch.");
    say(!r.allow_rewrite, "A push cannot take commits off the branch.");
    say(r.allow_rewrite, "A push can take commits off the branch.");
    say(!r.allow_delete, "The branch cannot be deleted.");
    say(r.allow_delete, "The branch can be deleted.");
    let needed =
        |n: u32| if n == 1 { "One approval is needed.".to_owned() } else { format!("{n} approvals are needed.") };
    let mut first = Vec::new();
    if r.approvals > 0 {
        first.push(needed(r.approvals));
    }
    first.extend(r.checks.iter().map(|c| format!("The check {c} has to pass.")));
    if let Some(c) = r.critical.as_ref().filter(|c| c.approvals > r.approvals) {
        first.push(format!("For critical code: {}", needed(c.approvals)));
    }
    let evidence = r.evidence.len() + usize::from(r.critical.as_ref().is_some_and(|c| c.evidence.is_some()));
    if evidence > 0 {
        first.push("Evidence is needed.".into());
    }
    first.append(&mut all);
    first
}
