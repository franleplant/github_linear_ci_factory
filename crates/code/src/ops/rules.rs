use super::{find, to_change};
use crate::model::*;
use kernel::access::Member;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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
}
operation!(Rules: RulesIn => RulesOut, "code.rules", "Branch rules", "What has to be true before branches change: who can push, checks, approvals, evidence, and the merge queue.");
impl Query for Rules {
    fn run(v: &View, i: RulesIn) -> Result<RulesOut, Fault> {
        let repo = find(v, &i.repo)?;
        let rules = match &i.branch {
            Some(b) => crate::gate::rules_for(v, &repo, b)?,
            None => {
                let mut all = v.list::<Rule>(&(&repo.id,), None, usize::MAX)?.items;
                all.retain(|r| !r.removed);
                all
            }
        };
        Ok(RulesOut { rules })
    }
}

operation!(SetRule: SetRuleIn => Rule, "code.set_rule", "Set branch rule", "Adds a rule for branches, or changes one. All rules that cover a branch apply together. Every change is recorded.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetRuleIn {
    pub repo: String,
    /// The rule to change. A new one, if left out.
    #[serde(default)]
    pub id: Option<String>,
    pub rule: BranchRule,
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
/// Saves the next version of a rule and keeps it for good.
fn save(tx: &mut Tx, repo: &Repo, old: Option<Rule>, rule: BranchRule, removed: bool) -> Result<Rule, Fault> {
    let r = Rule {
        id: match &old {
            Some(o) => o.id.clone(),
            None => tx.new_id(),
        },
        repo: repo.id.clone(),
        version: old.as_ref().map_or(1, |o| o.version + 1),
        rule,
        set_by: tx.actor().member.clone(),
        set_at: tx.now(),
        removed,
    };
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
    tx.emit(&repo.scope(), &format!("branch_rule:{}", r.id), &e)?;
    Ok(r)
}
impl Command for SetRule {
    fn run(tx: &mut Tx, i: SetRuleIn) -> Result<Rule, Fault> {
        let repo = to_change(tx, &i.repo, Level::Manage)?;
        sensible(&i.rule)?;
        for c in &i.rule.reported {
            if tx.get::<Member>(&c.by)?.is_none() {
                return Err(Fault::not_found("the member who is to report this check"));
            }
        }
        // A pattern may cover others as well, and then holds for those.
        if objects::names::is_ref_name(&i.rule.pattern)
            && let Some(host) = crate::mirror::decided_by(tx, &repo.id, &format!("{HEADS}{}", i.rule.pattern))?
        {
            return Err(Fault::conflict(format!(
                "{} is decided by {host}, so it cannot be protected here. Protect it there, or stop the mirror first.",
                i.rule.pattern
            )));
        }
        let old = i.id.map(|id| current(tx, &repo, id)).transpose()?;
        save(tx, &repo, old, i.rule, false)
    }
}
fn current(tx: &Tx, repo: &Repo, id: String) -> Result<Rule, Fault> {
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
operation!(RemoveRule: WhichRule => Removed, "code.remove_rule", "Remove branch rule", "Ends a rule. The branches it covered can then change without it. What it said stays on record.", DESTRUCTIVE);
impl Command for RemoveRule {
    fn run(tx: &mut Tx, i: WhichRule) -> Result<Removed, Fault> {
        let repo = to_change(tx, &i.repo, Level::Manage)?;
        let old = current(tx, &repo, i.id)?;
        let rule = old.rule.clone();
        save(tx, &repo, Some(old), rule, true)?;
        Ok(Removed {})
    }
}

operation!(History: WhichRule => RulesOut, "code.rule_history", "Rule history", "Every version of a branch rule, oldest first, with who set it and when.");
impl Query for History {
    fn run(v: &View, i: WhichRule) -> Result<RulesOut, Fault> {
        let repo = find(v, &i.repo)?;
        let all = v.list::<RuleVersion>(&(&repo.id, &i.id), None, usize::MAX)?.items;
        if all.is_empty() {
            return Err(Fault::not_found("such rule"));
        }
        Ok(RulesOut { rules: all.into_iter().map(|r| r.0).collect() })
    }
}
