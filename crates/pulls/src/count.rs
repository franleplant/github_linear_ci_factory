//! Which reviews count (PR-5, PR-6). The rule is `rules::pulls::counts`. Here are the facts it
//! goes by.

use crate::model::*;
use crate::others::others;
use code::model::{AgentApprovals, BranchRule};
use kernel::access::TeamMember;
use kernel::*;
use objects::names;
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
    /// The branch does not count approvals by agents for these files.
    Agent,
    /// Its sponsor also stands behind the change or behind another approval.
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

fn member(v: &View, id: &str) -> Result<Option<Member>, Fault> {
    v.get::<Member>(&id.to_owned())
}
fn is_or_has(v: &View, who: &Subject, member: &str) -> Result<bool, Fault> {
    Ok(match who {
        Subject::Member(m) => m == member,
        Subject::Team(t) => v.get::<TeamMember>(&(t.clone(), member.to_owned()))?.is_some(),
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
}
pub fn facts(v: &View, p: &Pull, r: &Review) -> Result<Facts, Fault> {
    let me = member(v, &r.by.member)?;
    let sponsor = me.as_ref().filter(|m| m.is_agent()).and_then(|m| m.sponsor.clone());
    let is_agent = me.as_ref().is_some_and(Member::is_agent);
    let runs = runs_behind(v, &r.by.run)?;
    let (mut contributed, mut took_part, mut same_sponsor) = (false, false, false);
    let mut asked = p.asked_by.as_ref() == Some(&r.by.member);
    for c in &p.contributors {
        contributed |= c.member == r.by.member;
        took_part |= c.run.as_ref().is_some_and(|run| runs.contains(run));
        asked |= c.asked_by.as_ref() == Some(&r.by.member);
        let theirs = member(v, &c.member)?.and_then(|m| m.sponsor);
        if let Some(s) = &sponsor {
            same_sponsor |= is_or_has(v, s, &c.member)? || theirs.as_ref() == Some(s);
        } else if let Some(theirs) = theirs {
            asked |= is_or_has(v, &theirs, &r.by.member)?;
        }
    }
    let write = v.level_for(&Actor::member(&r.by.member, "system"), &Scope::repo(&p.repo))? >= Level::Write;
    let approval = Approval {
        write,
        agent: is_agent || r.by.client.is_some() || r.by.run.is_some(),
        contributed,
        took_part,
        same_sponsor,
        asked,
        current: r.head == p.head,
    };
    let behind = sponsor.or_else(|| (!is_agent).then(|| Subject::Member(r.by.member.clone())));
    Ok(Facts { approval, behind, is_agent })
}

/// An approval, and whether it counts.
pub type Judged<'a> = (&'a Review, Result<(), Discounted>);
/// Each reviewer's approval, and whether it counts for one rule.
pub fn approvals<'a>(
    known: &'a [(&'a Review, Facts)],
    rule: &BranchRule,
    paths: &dyn Fn() -> Result<Vec<String>, Fault>,
) -> Result<Vec<Judged<'a>>, Fault> {
    let agents = match &rule.review.agents {
        AgentApprovals::Never => false,
        AgentApprovals::Always => true,
        AgentApprovals::Within(patterns) => {
            paths()?.iter().all(|path| patterns.iter().any(|p| names::matches(p, path)))
        }
    };
    let r = &rule.review;
    let p = Policy { agents, same_sponsor: r.same_sponsor, not_by_askers: r.not_by_askers, keep: r.keep };
    let mut out = Vec::new();
    // People first, so that a person's approval is the one that counts and not their agent's.
    let mut behind = Vec::new();
    for is_agent in [false, true] {
        for (review, f) in known.iter().filter(|(_, f)| f.is_agent == is_agent) {
            let mut c = rule::counts(p, f.approval).map_err(Discounted::from);
            if c.is_ok() && !r.same_sponsor && f.behind.is_some() && behind.contains(&&f.behind) {
                c = Err(Discounted::SameSponsor);
            }
            if c.is_ok() {
                behind.push(&f.behind);
            }
            out.push((*review, c));
        }
    }
    Ok(out)
}
