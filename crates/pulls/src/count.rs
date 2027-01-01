//! Which reviews count (PR-5, PR-6). The rule is `rules::pulls::counts`. Here are the facts it
//! goes by.

use crate::change;
use crate::model::*;
use crate::others::others;
use code::gate;
use code::model::{AgentApprovals, BranchRule};
use kernel::*;
use objects::{Oid, names};
use rules::pulls::{self as rule, Approval, Policy};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Why an approval does not count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Discounted {
    /// They do not have write access.
    NoWrite,
    /// They made some of the commits.
    Contributed,
    /// It took part in producing the change, or a run that did started it.
    TookPart,
    /// An agent that worked on it, or another reviewer, added or changed this agent or the other way
    /// round, or one agent added or changed both.
    Related,
    /// The person who sponsors it made some of the commits, or gave an approval that counts.
    SponsorContributed,
    /// The branch does not count approvals by agents for these files.
    Agent,
    /// Its sponsor also stands behind an agent that made the change or gave another approval, or is a
    /// team with someone in it who made some of the commits.
    SameSponsor,
    /// They asked for the work or sponsor it, and the branch does not count that.
    Asked,
    /// It was for an earlier version.
    Outdated,
}
impl From<rule::Discounted> for Discounted {
    fn from(d: rule::Discounted) -> Self {
        match d {
            rule::Discounted::NoWrite => Discounted::NoWrite,
            rule::Discounted::Contributed => Discounted::Contributed,
            rule::Discounted::TookPart => Discounted::TookPart,
            rule::Discounted::Related => Discounted::Related,
            rule::Discounted::SponsorContributed => Discounted::SponsorContributed,
            rule::Discounted::Agent => Discounted::Agent,
            rule::Discounted::SameSponsor => Discounted::SameSponsor,
            rule::Discounted::Asked => Discounted::Asked,
            rule::Discounted::Outdated => Discounted::Outdated,
        }
    }
}

pub fn reviews(v: &View, pull: u64) -> Result<Vec<Review>, Fault> {
    Ok(v.list::<Review>(&(pull,), None, usize::MAX)?.items)
}
/// What each reviewer thinks now: their last review that was more than a comment.
pub fn latest(all: &[Review]) -> Vec<&Review> {
    let mut seen = BTreeSet::new();
    let decided = all.iter().rev().filter(|r| r.verdict != Verdict::Comment && seen.insert(&r.by.member));
    let mut out: Vec<_> = decided.filter(|r| r.set_aside.is_none()).collect();
    out.reverse();
    out
}
/// Somebody asked for changes, and its author has neither answered nor pushed since.
pub fn sent_back(v: &View, p: &Pull) -> Result<bool, Fault> {
    let all = reviews(v, p.id)?;
    Ok(latest(&all).iter().any(|r| r.verdict == Verdict::RequestChanges && !r.answered && r.head == p.head))
}

fn member(v: &View, id: &str) -> Result<Option<Member>, Fault> {
    v.get::<Member>(&id.to_owned())
}
fn is_or_has(v: &View, who: &Subject, member: &str) -> Result<bool, Fault> {
    Ok(match who {
        Subject::Member(m) => m == member,
        Subject::Team(t) => v.is_in_team(member, t)?,
    })
}
/// The runs behind a run, itself first.
fn runs_behind(v: &View, run: &Option<String>) -> Result<BTreeSet<String>, Fault> {
    let up = others(v)?.started_by;
    let mut all = BTreeSet::new();
    let mut at = run.clone();
    while let Some(r) = at.filter(|r| !all.contains(r)) {
        at = up(v, &r)?;
        all.insert(r);
    }
    Ok(all)
}

/// What is true about an approval now. Read as the system.
pub struct Facts {
    pub approval: Approval,
    /// Whoever answers for the reviewer: themselves, or an agent's sponsor.
    behind: Option<Subject>,
    is_agent: bool,
    /// The reviewer and the agents that made it what it is.
    makers: BTreeSet<String>,
    /// The person who sponsors the agent that reviewed.
    answers: Option<String>,
    reviewer: String,
}
pub fn facts(v: &View, p: &Pull, by: &Author, head: Oid) -> Result<Facts, Fault> {
    let me = member(v, &by.member)?;
    let sponsor = me.as_ref().filter(|m| m.is_agent()).and_then(|m| m.sponsor.clone());
    let is_agent = me.as_ref().is_some_and(Member::is_agent);
    let runs = runs_behind(v, &by.run)?;
    let makers = kernel::access::makers(v, &by.member)?;
    let answers = kernel::access::person_behind(v, &by.member)?;
    let mut sponsor_contributed = false;
    let (mut contributed, mut took_part, mut same_sponsor, mut related) = (false, false, false, false);
    let mut asked = p.asked_by.as_ref() == Some(&by.member);
    for c in &p.contributors {
        contributed |= c.member == by.member;
        took_part |= c.run.as_ref().is_some_and(|run| runs.contains(run));
        related |= !makers.is_disjoint(&kernel::access::makers(v, &c.member)?);
        sponsor_contributed |= answers.as_ref() == Some(&c.member);
        asked |= c.asked_by.as_ref() == Some(&by.member);
        let theirs = member(v, &c.member)?.and_then(|m| m.sponsor);
        if let Some(s) = &sponsor {
            same_sponsor |= is_or_has(v, s, &c.member)? || theirs.as_ref() == Some(s);
        } else if let Some(theirs) = theirs {
            asked |= is_or_has(v, &theirs, &by.member)?;
        }
    }
    let write = code::fix::may_write(v, &Actor::member(&by.member, "system"), &p.repo)?;
    let approval = Approval {
        write,
        agent: is_agent || by.client.is_some() || by.run.is_some(),
        contributed,
        took_part,
        related,
        sponsor_contributed,
        same_sponsor,
        asked,
        current: head == p.head,
    };
    let behind = sponsor.or_else(|| (!is_agent).then(|| Subject::Member(by.member.clone())));
    Ok(Facts { approval, behind, is_agent, makers, answers, reviewer: by.member.clone() })
}

/// Which of these reviews whoever asks may set aside.
pub fn may_set_aside(v: &View, p: &Pull, reviews: &[&Review]) -> Result<Vec<u64>, Fault> {
    let me = v.actor().author();
    if me.member.is_empty() {
        return Ok(vec![]);
    }
    let manages = v.level(&p.scope())? >= Level::Manage;
    v.as_system("whose approval would count does not depend on what they see", |v| {
        let mut approval = None;
        let mut out = Vec::new();
        for r in reviews {
            let own = r.by.member == me.member;
            let by_agent =
                r.verdict == Verdict::RequestChanges && member(v, &r.by.member)?.is_some_and(|m| m.is_agent());
            let mut counts = Err(rule::Discounted::NoWrite);
            if by_agent && !own && !manages {
                counts = match approval {
                    Some(c) => c,
                    None => *approval.insert(would_count(v, p, &me)?),
                };
            }
            if rule::may_set_aside(own, manages, by_agent, counts) {
                out.push(r.id);
            }
        }
        Ok(out)
    })
}
/// Whether an approval that they gave now would count for every rule of the target branch.
pub fn would_count(v: &View, p: &Pull, by: &Author) -> Result<Result<(), rule::Discounted>, Fault> {
    if p.is_author(&by.member) {
        return Ok(Err(rule::Discounted::Contributed));
    }
    let repo = change::repo(v, &p.repo)?;
    let approval = facts(v, p, by, p.head)?.approval;
    // Without rules, what holds everywhere.
    let mut policies = vec![Policy { agents: false, same_sponsor: false, not_by_askers: false, keep: false }];
    let rules = gate::rules_for(v, &repo, &p.into)?;
    let binding: Vec<_> = rules.iter().filter(|r| !r.rule.report_only).collect();
    if !binding.is_empty() {
        policies = binding.iter().map(|r| policy(&r.rule, &|| change::paths(v, p))).collect::<Result<_, _>>()?;
    }
    Ok(policies.into_iter().try_for_each(|x| rule::counts(x, approval)))
}

/// An approval, and whether it counts.
pub type Judged<'a> = (&'a Review, Result<(), Discounted>);
/// What one rule says about approvals of a change to these files.
fn policy(rule: &BranchRule, paths: &dyn Fn() -> Result<Vec<String>, Fault>) -> Result<Policy, Fault> {
    let r = &rule.review;
    let agents = match &r.agents {
        AgentApprovals::Never => false,
        AgentApprovals::Always => true,
        AgentApprovals::Within(patterns) => {
            paths()?.iter().all(|path| patterns.iter().any(|p| names::matches(p, path)))
        }
    };
    Ok(Policy { agents, same_sponsor: r.same_sponsor, not_by_askers: r.not_by_askers, keep: r.keep })
}
/// Each reviewer's approval, and whether it counts for one rule.
pub fn approvals<'a>(
    known: &'a [(&'a Review, Facts)],
    rule: &BranchRule,
    paths: &dyn Fn() -> Result<Vec<String>, Fault>,
) -> Result<Vec<Judged<'a>>, Fault> {
    let p = policy(rule, paths)?;
    let r = &rule.review;
    let mut out = Vec::new();
    // People first, so that a person's approval is the one that counts and not their agent's.
    let mut behind = Vec::new();
    let mut counted: BTreeSet<&String> = BTreeSet::new();
    for is_agent in [false, true] {
        for (review, f) in known.iter().filter(|(_, f)| f.is_agent == is_agent) {
            let mut c = rule::counts(p, f.approval).map_err(Discounted::from);
            if c.is_ok() && !r.same_sponsor && f.behind.is_some() && behind.contains(&&f.behind) {
                c = Err(Discounted::SameSponsor);
            }
            if c.is_ok() && f.makers.iter().any(|m| counted.contains(m)) {
                c = Err(Discounted::Related);
            }
            if c.is_ok() && f.answers.as_ref().is_some_and(|a| counted.contains(a)) {
                c = Err(Discounted::SponsorContributed);
            }
            if c.is_ok() {
                behind.push(&f.behind);
                counted.extend(&f.makers);
                counted.insert(&f.reviewer);
            }
            out.push((*review, c));
        }
    }
    Ok(out)
}
