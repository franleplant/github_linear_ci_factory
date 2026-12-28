use crate::model::*;
use kernel::*;
use rules::freedom as rule;
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Serialize, JsonSchema)]
pub struct FreedomLost {
    pub agent: String,
    pub policy: String,
}
impl EventType for FreedomLost {
    const KIND: &'static str = "agent.freedom_lost";
    const ABOUT: &'static str = "A policy that lets work go on without a person stopped holding for an agent.";
}
#[derive(Serialize, JsonSchema)]
pub struct FreedomGiven {
    pub agent: String,
    pub policy: String,
}
impl EventType for FreedomGiven {
    const KIND: &'static str = "agent.freedom_given";
    const ABOUT: &'static str = "A person let a policy hold for an agent again.";
}
#[derive(Serialize, JsonSchema)]
pub struct FreedomAsked {
    pub agent: String,
    pub policy: String,
}
impl EventType for FreedomAsked {
    const KIND: &'static str = "agent.freedom_asked";
    const ABOUT: &'static str = "An agent changed, so a person has to agree again that a policy holds for it.";
}

const DAY: u64 = 86_400_000;
/// More than this are never needed to reach what a policy names.
const MOST: usize = 1_000;

/// How an agent stands with a policy now.
pub struct Now {
    pub stand: rule::Stand,
    /// Why it does not hold, in a plain sentence.
    pub why: Option<String>,
    /// The work that led to it.
    pub over: Vec<String>,
}
pub(crate) fn standing(v: &View, agent: &str, policy: &str) -> Result<Option<Standing>, Fault> {
    v.get::<Standing>(&(agent.to_owned(), policy.to_owned()))
}
/// Whether a policy still holds for an agent. Call it as the system.
pub fn stand(v: &View, t: &Terms, agent: &str) -> Result<Now, Fault> {
    let s = standing(v, agent, &t.policy)?;
    let given = s.as_ref().and_then(|s| s.given.as_ref()).map(|g| g.at);
    let lost = s.and_then(|s| s.lost);
    let since = v.now().saturating_sub(u64::from(t.days) * DAY);
    let counts = |at: &Option<u64>| at.is_some_and(|at| at >= since && given.is_none_or(|g| at > g));
    let (mut reverted, mut disliked, mut over) = (0, 0, Vec::new());
    if t.most_reverted.is_some() || t.most_disliked.is_some() {
        for o in v.by::<Outcome>("bad", &(agent, &t.place.0), None, MOST)?.items {
            // Only what the policy lets through says something about it.
            if o.work != t.work || o.risk > t.risk {
                continue;
            }
            let (r, d) = (counts(&o.reverted_at), o.looked == Some(false) && counts(&o.looked_at));
            reverted += u32::from(r);
            disliked += u32::from(d);
            if (r && t.most_reverted.is_some()) || (d && t.most_disliked.is_some()) {
                over.push(o.subject);
            }
        }
    }
    let eras = (v.service::<Ways>()?.eras)(v, agent)?;
    // An agent that was never anything else, or was it already when a person agreed.
    let agreed = t.set_at.max(given.unwrap_or_default());
    let same = eras.len() < 2 || eras[0].at <= agreed;
    let stand = rule::stand(rule::Standing {
        lost: lost.is_some(),
        reverted,
        disliked,
        most_reverted: t.most_reverted,
        most_disliked: t.most_disliked,
        same,
        holds_meanwhile: t.holds_meanwhile,
    });
    let why = match (stand, &lost) {
        (rule::Stand::Inside, _) => None,
        (rule::Stand::Fell, Some(l)) => Some(l.why.clone()),
        (rule::Stand::Fell, None) => Some(said(t, reverted, disliked)),
        (rule::Stand::Changed, _) => Some(
            "Its model, instructions or tools changed since a person agreed to this. A person has to agree again."
                .into(),
        ),
    };
    Ok(Now { stand, why, over: lost.map_or(over, |l| l.over) })
}
fn said(t: &Terms, reverted: u32, disliked: u32) -> String {
    let mut parts = Vec::new();
    if t.most_reverted.is_some() && reverted > 0 {
        parts.push(format!("{reverted} of its changes were taken back"));
    }
    if t.most_disliked.is_some() && disliked > 0 {
        parts.push(format!("people would not have accepted {disliked} of its results"));
    }
    format!("Within {} days, {}. It works with a person until one gives this back.", t.days, parts.join(" and "))
}

/// A piece of work of an agent is over.
pub struct Ended {
    pub agent: String,
    pub subject: String,
    pub place: Scope,
    pub work: Work,
    pub risk: Risk,
}
/// Notes it. Something that ended again, such as a ticket that was opened once more, is the same work.
pub fn ended(tx: &mut Tx, e: Ended) -> Result<(), Fault> {
    if tx.get::<Outcome>(&(e.subject.clone(), e.agent.clone()))?.is_some() {
        return Ok(());
    }
    let version = (tx.service::<Ways>()?.eras)(tx, &e.agent)?.first().map(|e| e.last);
    let at = tx.now();
    let Ended { agent, subject, place, work, risk } = e;
    tx.put(&Outcome {
        agent,
        subject,
        place,
        work,
        risk,
        version,
        at,
        reverted_at: None,
        looked: None,
        looked_at: None,
        brought_at: None,
    })
}
/// It was taken back.
pub fn reverted(tx: &mut Tx, subject: &str) -> Result<(), Fault> {
    let now = tx.now();
    each(tx, subject, |o| {
        let first = o.reverted_at.is_none();
        o.reverted_at = o.reverted_at.or(Some(now));
        first
    })
}
/// A person looked at it afterwards.
pub fn looked(tx: &mut Tx, subject: &str, accept: bool) -> Result<(), Fault> {
    let now = tx.now();
    each(tx, subject, |o| {
        (o.looked, o.looked_at) = (Some(accept), Some(now));
        !accept
    })
}
/// Someone says that it brought a fault, or nobody says so any more.
pub fn brought(tx: &mut Tx, subject: &str, is: bool) -> Result<(), Fault> {
    let now = tx.now();
    each(tx, subject, |o| {
        o.brought_at = is.then(|| o.brought_at.unwrap_or(now));
        false
    })
}
/// The latest work of one kind that is over, newest first.
pub fn latest(v: &View, agent: &str, work: Work, most: usize) -> Result<Vec<Outcome>, Fault> {
    let all = v.by::<Outcome>("agent", &(agent,), None, most)?.items;
    Ok(all.into_iter().filter(|o| o.work == work).collect())
}
fn each(tx: &mut Tx, subject: &str, change: impl Fn(&mut Outcome) -> bool) -> Result<(), Fault> {
    for mut o in tx.list::<Outcome>(&(subject,), None, usize::MAX)?.items {
        let bad = change(&mut o);
        tx.put(&o)?;
        if bad {
            judge(tx, &o)?;
        }
    }
    Ok(())
}
/// Takes the agent out of each policy that said it would fall out by now.
fn judge(tx: &mut Tx, o: &Outcome) -> Result<(), Fault> {
    let ways = *tx.service::<Ways>()?;
    for t in (ways.policies)(tx, &o.place, &o.agent)? {
        let was = standing(tx, &o.agent, &t.policy)?;
        if was.as_ref().is_some_and(|s| s.lost.is_some()) {
            continue;
        }
        let now = stand(tx, &t, &o.agent)?;
        if now.stand != rule::Stand::Fell {
            continue;
        }
        let why = now.why.unwrap_or_default();
        lose(tx, &t, &o.agent, Lost { at: tx.now(), by: None, why, over: now.over })?;
    }
    Ok(())
}
pub(crate) fn lose(tx: &mut Tx, t: &Terms, agent: &str, lost: Lost) -> Result<(), Fault> {
    let (given, changed) = standing(tx, agent, &t.policy)?.map_or((None, None), |s| (s.given, s.changed));
    let (policy, place) = (t.policy.clone(), t.place.clone());
    let s = Standing { policy, agent: agent.into(), place, lost: Some(lost), given, changed };
    tx.put(&s)?;
    tx.emit(&t.place, &::access::model::subject(agent), &FreedomLost { agent: agent.into(), policy: t.policy.clone() })
}

/// Its description was changed. Whatever lets it work without a person is put to one again, wherever it
/// worked before. A policy that it lost stays lost.
pub fn changed(tx: &mut Tx, agent: &str) -> Result<(), Fault> {
    let ways = *tx.service::<Ways>()?;
    let eras = (ways.eras)(tx, agent)?;
    let Some(now) = eras.first().filter(|_| eras.len() > 1) else { return Ok(()) };
    let all = tx.by::<Outcome>("agent", &(agent,), None, MOST)?.items;
    let places: std::collections::BTreeSet<Scope> = all.into_iter().map(|o| o.place).collect();
    for place in places {
        for t in (ways.policies)(tx, &place, agent)?.into_iter().filter(|t| t.on) {
            let s = standing(tx, agent, &t.policy)?;
            let given = s.as_ref().and_then(|s| s.given.as_ref()).map_or(0, |g| g.at);
            let known = s.as_ref().is_some_and(|s| s.changed.is_some_and(|c| c >= now.at));
            if now.at <= t.set_at.max(given) || known {
                continue;
            }
            let (lost, given) = s.map_or((None, None), |s| (s.lost, s.given));
            let (policy, place) = (t.policy.clone(), t.place.clone());
            tx.put(&Standing { policy, agent: agent.into(), place, lost, given, changed: Some(now.at) })?;
            let e = FreedomAsked { agent: agent.into(), policy: t.policy.clone() };
            tx.emit(&t.place, &::access::model::subject(agent), &e)?;
        }
    }
    Ok(())
}
