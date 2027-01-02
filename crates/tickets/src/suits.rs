//! Whether an agent can do a ticket (TKT-9, FAC-21).
//!
//! A ticket says what someone needs to be able to do to take it, and which repositories it is about. What
//! an agent can do is on record too: what someone said about it, and the services that it can use. Where
//! Plumbline chooses who gets what, it compares the two. A person who gives out a ticket by hand sees what
//! the agent lacks, and decides.

use crate::given::ForAgent;
use crate::model::*;
use crate::operation;
use crate::ops::{Which, tidy};
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// The services an agent can use, by their short names. `crates/app` fills it in.
pub struct Uses(pub fn(&View, &str) -> Result<Vec<String>, Fault>);

/// How many things one agent can do at most.
const MOST: usize = 50;

/// What someone said that an agent can do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CanDo {
    pub member: String,
    /// Such as `rust` or `design`, the words that tickets have in `needs`.
    pub abilities: Vec<String>,
    pub by: Author,
    pub at: u64,
    pub origin: Origin,
}
impl Record for CanDo {
    const TABLE: &'static str = "ticket_can_do";
    type Key = String;
    fn key(&self) -> String {
        self.member.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
/// What came of the tickets that need something which an agent is said to be able to do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Tried {
    pub member: String,
    /// Such as `rust` or `design`.
    pub ability: String,
    /// How many of them were finished.
    pub done: u32,
    /// How many it gave up.
    pub gave_up: u32,
    /// How many it gave up since it did one, or since someone else said once more that it can do them.
    pub in_a_row: u32,
}
impl Record for Tried {
    const TABLE: &'static str = "ticket_tried";
    type Key = (String, String);
    fn key(&self) -> (String, String) {
        (self.member.clone(), self.ability.clone())
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}
/// After so many in a row it gets no more of them by itself, until someone says that it can do them after all.
const DOUBTED: u32 = 2;
fn tried(v: &View, member: &str) -> Result<Vec<Tried>, Fault> {
    let all = v.as_system("only what came of work of an agent that they can see", |v| {
        v.list::<Tried>(&(member,), None, MOST * 2)
    })?;
    Ok(all.items)
}
/// What became of a ticket that an agent had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Came {
    /// It says that it is done. Whether it is, is counted once it is finished.
    SaysDone,
    Finished,
    GaveUp,
}
/// Whoever had a ticket when it was finished did it, whether they said so, a person did, or its change merged.
pub(crate) fn finished(tx: &mut Tx, t: &Ticket) -> Result<(), Fault> {
    let Some(who) = t.hold.as_ref().map(|h| h.holder.clone()).or(t.assignee.clone()) else { return Ok(()) };
    if t.needs.is_empty() {
        return Ok(());
    }
    tx.as_system("what came of the work of an agent", |tx| {
        if tx.get::<Member>(&who)?.is_some_and(|m| m.is_agent()) { note(tx, &who, t, Came::Finished) } else { Ok(()) }
    })
}
pub(crate) fn note(tx: &mut Tx, member: &str, t: &Ticket, came: Came) -> Result<(), Fault> {
    let able = able(tx, member)?;
    for ability in t.needs.iter().filter(|n| able.can.contains(*n) || able.doubted.contains(*n)) {
        let old = tx.get::<Tried>(&(member.to_owned(), ability.clone()))?;
        let mut x = old.unwrap_or_else(|| Tried {
            member: member.to_owned(),
            ability: ability.clone(),
            done: 0,
            gave_up: 0,
            in_a_row: 0,
        });
        match came {
            Came::SaysDone => x.in_a_row = 0,
            Came::Finished => (x.done, x.in_a_row) = (x.done.saturating_add(1), 0),
            Came::GaveUp => (x.gave_up, x.in_a_row) = (x.gave_up.saturating_add(1), x.in_a_row.saturating_add(1)),
        }
        tx.put(&x)?;
    }
    Ok(())
}
/// An agent that was added like another one has the same skills, except those that the other one gave up lately.
pub fn begins_like(tx: &mut Tx, agent: &str, like: &str) -> Result<(), Fault> {
    let Some(old) = tx.get::<CanDo>(&like.to_owned())? else { return Ok(()) };
    let doubted = able(tx, like)?.doubted;
    let abilities = old.abilities.iter().filter(|a| !doubted.contains(*a)).cloned().collect();
    let new = CanDo { abilities, member: agent.to_owned(), by: tx.actor().author(), at: tx.now(), ..old };
    tx.as_system("whoever adds an agent like another one says that it can do the same", |tx| tx.put(&new))
}
crate::events! {
    AbilitiesChanged "agent.abilities_changed" "Someone changed what an agent is said to be able to do, which decides which tickets it gets." { member: String }
}

/// What a ticket asks for and an agent does not have.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Lacks {
    /// Of what the ticket needs someone to be able to do, such as `rust`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    /// Repositories of the ticket that it cannot change.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repositories: Vec<String>,
    /// Of `needs`, what it is said to be able to do, although it gave up the last two tickets that need it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gave_up: Vec<String>,
}
impl Lacks {
    pub fn nothing(&self) -> bool {
        self.needs.is_empty() && self.repositories.is_empty()
    }
}
/// What one agent can do, looked up once for many tickets.
pub(crate) struct Able {
    who: String,
    /// Nobody ever said anything about it. If its last skill was taken away, somebody did.
    pub unsaid: bool,
    pub can: BTreeSet<String>,
    /// It was said or uses the service, but it gave up the last ones.
    doubted: BTreeSet<String>,
    changes: RefCell<BTreeMap<String, bool>>,
}
pub(crate) fn able(v: &View, member: &str) -> Result<Able, Fault> {
    let uses = v.service::<Uses>()?.0;
    let gave_up: BTreeSet<String> =
        tried(v, member)?.into_iter().filter(|x| x.in_a_row >= DOUBTED).map(|x| x.ability).collect();
    let (said, uses) = v.as_system("only compared with what a ticket needs", |v| {
        Ok((v.get::<CanDo>(&member.to_owned())?, uses(v, member)?))
    })?;
    let unsaid = said.is_none() && uses.is_empty();
    let can: BTreeSet<String> = said.into_iter().flat_map(|c| c.abilities).chain(tidy(&uses)).collect();
    let (doubted, can) = can.into_iter().partition(|c| gave_up.contains(c));
    Ok(Able { doubted, who: member.to_owned(), unsaid, can, changes: RefCell::default() })
}
impl Able {
    pub fn lacks(&self, v: &View, t: &Ticket) -> Result<Lacks, Fault> {
        let mut out = Lacks::default();
        out.needs.extend(t.needs.iter().filter(|n| !self.can.contains(*n)).cloned());
        out.gave_up.extend(out.needs.iter().filter(|n| self.doubted.contains(*n)).cloned());
        for r in &t.repositories {
            if !self.may_change(v, r)? {
                out.repositories.push(r.clone());
            }
        }
        Ok(out)
    }
    fn may_change(&self, v: &View, repo: &str) -> Result<bool, Fault> {
        if let Some(known) = self.changes.borrow().get(repo) {
            return Ok(*known);
        }
        let scope = Scope(format!("repo:{repo}"));
        // One that is gone keeps nobody from the rest of the work.
        let there = v.as_system("only whether there is one", |v| v.get::<Place>(&scope.0))?.is_some();
        let may = !there || v.level_when_it_goes_on(&self.who, &scope)? >= Level::Write;
        self.changes.borrow_mut().insert(repo.to_owned(), may);
        Ok(may)
    }
    pub fn suits(&self, v: &View, t: &Ticket) -> Result<bool, Fault> {
        Ok(self.lacks(v, t)?.nothing())
    }
}

/// Which agent gets which of these tickets. An earlier ticket is never left out for a later one, and as many
/// go out as there are agents that can do them: if the only one that can do a ticket has another, it gives
/// that up to someone else who can do it. `left` says who stopped at each before: others come first.
pub(crate) fn pair(
    v: &View,
    agents: &[(String, &Able)],
    tickets: &[Ticket],
    left: &[Option<String>],
) -> Result<Vec<ForAgent>, Fault> {
    let mut suits: Vec<Vec<usize>> = Vec::with_capacity(tickets.len());
    let mut can = vec![0_usize; agents.len()];
    for t in tickets {
        let mut its = Vec::new();
        for (n, (_, able)) in agents.iter().enumerate() {
            if able.suits(v, t)? {
                its.push(n);
                can[n] += 1;
            }
        }
        suits.push(its);
    }
    // First whoever could do the fewest of the others.
    for (its, left) in suits.iter_mut().zip(left) {
        its.sort_by_key(|a| (left.as_ref() == Some(&agents[*a].0), can[*a], *a));
    }
    let mut has: Vec<Option<usize>> = vec![None; agents.len()];
    for t in 0..tickets.len() {
        make_room(t, &suits, &mut vec![false; agents.len()], &mut has);
    }
    let mut out: Vec<(usize, usize)> = has.iter().enumerate().filter_map(|(a, t)| t.map(|t| (t, a))).collect();
    out.sort_unstable();
    Ok(out.into_iter().map(|(t, a)| ForAgent { ticket: tickets[t].id.clone(), agent: agents[a].0.clone() }).collect())
}
fn make_room(t: usize, suits: &[Vec<usize>], seen: &mut [bool], has: &mut [Option<usize>]) -> bool {
    // Someone free, before anyone has to change.
    if let Some(a) = suits[t].iter().copied().find(|a| has[*a].is_none()) {
        has[a] = Some(t);
        return true;
    }
    for &a in &suits[t] {
        if seen[a] {
            continue;
        }
        seen[a] = true;
        if has[a].is_none_or(|other| make_room(other, suits, seen, has)) {
            has[a] = Some(t);
            return true;
        }
    }
    false
}
/// Those of these agents that lack nothing for a ticket.
pub(crate) fn who_suits(v: &View, agents: &[(String, &Able)], t: &Ticket) -> Result<Vec<String>, Fault> {
    let mut out = Vec::new();
    for (id, a) in agents {
        if a.suits(v, t)? {
            out.push(id.clone());
        }
    }
    Ok(out)
}
/// What keeps all of these agents from a ticket, if none can do it.
pub(crate) fn nobody(v: &View, agents: &[&Able], t: &Ticket) -> Result<Option<Lacks>, Fault> {
    let mut all: Option<Lacks> = None;
    let mut least: Option<Lacks> = None;
    for a in agents {
        let lacks = a.lacks(v, t)?;
        if lacks.nothing() {
            return Ok(None);
        }
        let size = |l: &Lacks| l.needs.len() + l.repositories.len();
        if least.as_ref().is_none_or(|l| size(&lacks) < size(l)) {
            least = Some(lacks.clone());
        }
        all = Some(match all {
            None => lacks,
            Some(mut l) => {
                l.needs.retain(|n| lacks.needs.contains(n));
                l.repositories.retain(|r| lacks.repositories.contains(r));
                // Named if any of them gave it up, because that is who is said to be able to do it.
                l.gave_up.extend(lacks.gave_up);
                l.gave_up.retain(|n| l.needs.contains(n));
                l.gave_up.sort();
                l.gave_up.dedup();
                l
            }
        });
    }
    // Each thing can be done by one of them, and no one can do all. Then it is what the nearest one lacks.
    Ok(all.filter(|l| !l.nothing()).or(least))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CanDoIn {
    /// The agent.
    pub member: String,
    /// What it can do, such as `rust` or `design`.
    #[serde(default)]
    pub add: Vec<String>,
    #[serde(default)]
    pub remove: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AbilitiesOf {
    pub member: String,
    /// What someone said that it can do.
    pub said: Vec<String>,
    /// Services that it can use, which count too.
    pub uses: Vec<String>,
    /// What came of the tickets that need these. After it gave up two in a row, no more go to it by themselves,
    /// until someone names it in `add` once more.
    #[serde(default)]
    pub tried: Vec<Tried>,
    /// You can change what is said.
    pub can_change: bool,
}
/// The agent itself, whoever answers for it, and whoever manages the organization.
fn may_say(v: &View, m: &Member) -> Result<bool, Fault> {
    let me = &v.actor().member;
    Ok(*me == m.id
        || v.level(&Scope::org())? >= Level::Manage
        || match &m.sponsor {
            Some(access::Subject::Member(s)) => s == me,
            Some(access::Subject::Team(t)) => v.is_in_team(me, t)?,
            None => false,
        })
}
fn show(v: &View, m: &Member) -> Result<AbilitiesOf, Fault> {
    let uses = v.service::<Uses>()?.0;
    let said = v.get::<CanDo>(&m.id)?.map(|c| c.abilities).unwrap_or_default();
    let uses = v.as_system("the names of services are on the page of the agent", |v| uses(v, &m.id))?;
    Ok(AbilitiesOf {
        member: m.id.clone(),
        said,
        uses: tidy(&uses),
        tried: tried(v, &m.id)?,
        can_change: may_say(v, m)?,
    })
}
fn agent(v: &View, id: &str) -> Result<Member, Fault> {
    let m = v.get::<Member>(&id.to_owned())?.filter(|m| m.active && m.is_agent());
    m.ok_or_else(|| Fault::not_found("such agent"))
}
operation!(SayCanDo: CanDoIn => AbilitiesOf, "tickets.can_do", "Say what an agent can do", "Adds to what an agent can do, or takes something away, in the words that tickets have in `needs`. Where Plumbline chooses which agent gets a ticket, only one that can do all that the ticket needs gets it. The agent itself, whoever answers for it, and whoever manages the organization can say so.");
impl Command for SayCanDo {
    fn run(tx: &mut Tx, i: CanDoIn) -> Result<AbilitiesOf, Fault> {
        let m = agent(tx, &i.member)?;
        if !may_say(tx, &m)? {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Only whoever answers for this agent can say what it can do. Ask them, or give it the ticket by hand.",
            ));
        }
        let (add, remove) = (tidy(&i.add), tidy(&i.remove));
        if add.is_empty() && remove.is_empty() {
            return Err(Fault::invalid("Name something in `add` or `remove`, such as `rust`."));
        }
        let again = add.clone();
        let old = tx.get::<CanDo>(&m.id)?;
        let mut all: BTreeSet<String> = old.iter().flat_map(|c| c.abilities.clone()).chain(add).collect();
        all.retain(|a| !remove.contains(a));
        if all.len() > MOST {
            return Err(Fault::invalid("Say at most 50 things that one agent can do."));
        }
        let texts: Vec<&str> = all.iter().map(String::as_str).collect();
        let origin = tx.origin(&Scope::org(), &texts, old.as_ref().map(|c| &c.origin))?;
        let new = CanDo {
            member: m.id.clone(),
            abilities: all.into_iter().collect(),
            by: tx.actor().author(),
            at: tx.now(),
            origin,
        };
        // Whoever says it again wants it to try again. The agent itself does not decide that.
        let again = tried(tx, &m.id)?.into_iter().filter(|x| x.in_a_row > 0 && again.contains(&x.ability));
        let mut again: Vec<Tried> = again.collect();
        if tx.actor().member == m.id {
            if let Some(x) = again.iter().find(|x| x.in_a_row >= DOUBTED) {
                return Err(Fault::refuse(
                    RefusalCode::Forbidden,
                    format!(
                        "You gave up the last tickets that need \"{}\", so somebody else has to say that you can do them. Ask whoever answers for you.",
                        x.ability
                    ),
                ));
            }
            again.clear();
        }
        tx.as_system("whoever answers for an agent says what it can do", |tx| {
            for x in again {
                tx.put(&Tried { in_a_row: 0, ..x })?;
            }
            tx.put(&new)
        })?;
        tx.emit(&Scope::org(), &format!("agent:{}", m.id), &AbilitiesChanged { member: m.id.clone() })?;
        show(tx, &m)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichAgent {
    pub member: String,
}
operation!(Abilities: WhichAgent => AbilitiesOf, "tickets.abilities", "What an agent can do", "What an agent is said to be able to do, and the services that it can use. Tickets that need anything else do not go to it by themselves.");
impl Query for Abilities {
    fn run(v: &View, i: WhichAgent) -> Result<AbilitiesOf, Fault> {
        show(v, &agent(v, &i.member)?)
    }
}

/// An agent of the team, and what it lacks for a ticket.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentForTicket")]
pub struct ForTicket {
    pub agent: String,
    #[serde(flatten)]
    pub lacks: Lacks,
    /// So many other tickets it works on or is to begin, as far as you can see them. Said by `tickets.before_giving`.
    #[serde(default, skip_serializing_if = "is_none")]
    pub has: u32,
}
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_none(n: &u32) -> bool {
    *n == 0
}
operation!(WhoCan: Which => Vec<ForTicket>, "tickets.who_can", "Who can do it", "The agents that take tickets of this team, those that can do this one first, and what the others lack for it: something that it needs, or a repository that they cannot change.");
impl Query for WhoCan {
    fn run(v: &View, i: Which) -> Result<Vec<ForTicket>, Fault> {
        let t = v.get::<Ticket>(&i.ticket)?.ok_or_else(|| Fault::not_found("such ticket"))?;
        let mut all = Vec::new();
        for m in crate::free::agents_of(v, &t.team)?.0 {
            all.push(ForTicket { lacks: able(v, &m)?.lacks(v, &t)?, has: 0, agent: m });
        }
        all.sort_by_key(|f| f.lacks.needs.len() + f.lacks.repositories.len());
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every way in which three agents can suit three tickets.
    #[test]
    fn as_many_tickets_go_out_as_can_and_the_first_before_the_rest() {
        for bits in 0..512_usize {
            let can = |t: usize, a: usize| bits >> (t * 3 + a) & 1 == 1;
            let suits: Vec<Vec<usize>> = (0..3).map(|t| (0..3).filter(|a| can(t, *a)).collect()).collect();
            let mut has = vec![None; 3];
            for t in 0..3 {
                make_room(t, &suits, &mut [false; 3], &mut has);
            }
            let out: Vec<bool> = (0..3).map(|t| has.contains(&Some(t))).collect();
            // The best of all ways to give each agent nothing or one ticket that it can do.
            let mut best = vec![false; 3];
            for way in 0..64_usize {
                let gets: Vec<usize> = (0..3).map(|a| way >> (a * 2) & 3).collect();
                let fine = (0..3).all(|a| gets[a] == 3 || can(gets[a], a))
                    && (0..3).all(|t| gets.iter().filter(|g| **g == t).count() <= 1);
                let these: Vec<bool> = (0..3).map(|t| gets.contains(&t)).collect();
                if fine && these > best {
                    best = these;
                }
            }
            assert_eq!(out, best, "{suits:?}");
            assert!((0..3).all(|a| has[a].is_none_or(|t| can(t, a))));
        }
    }
}
