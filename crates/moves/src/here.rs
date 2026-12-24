//! From someone's machine to here.

use crate::model::*;
use kernel::op::RefusalCode;
use kernel::*;
use rules::moves::{self as rule, Held, Moving, Not};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How much can wait for one person at a time.
const WAITING: usize = 20;
const MOST: usize = 50;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MoveOut {
    #[serde(flatten)]
    pub moved: Move,
    pub agent_name: String,
    /// Stands for exactly this content. Give it back when you accept.
    pub digest: String,
}
fn out(v: &View, moved: Move) -> Result<MoveOut, Fault> {
    let find = ways(v)?.agent;
    let agent_name =
        v.as_system("only what it is called", |v| find(v, &moved.agent))?.map_or_else(String::new, |a| a.1);
    Ok(MoveOut { digest: moved.work.digest()?, agent_name, moved })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MovesIn {}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MovesOut {
    /// Yours, the latest first.
    pub items: Vec<MoveOut>,
}
operation!(List: MovesIn => MovesOut, "moves.list", "Work sent here", "Work with an agent that your own clients sent here, and what came of it. Nobody else sees this list.");
impl Query for List {
    fn run(v: &View, _: MovesIn) -> Result<MovesOut, Fault> {
        let me = v.actor().member.clone();
        let all = v.by::<Move>("member", &(&me,), None, MOST)?.items;
        Ok(MovesOut { items: all.into_iter().map(|m| out(v, m)).collect::<Result<_, _>>()? })
    }
}
/// What waits for this person to accept.
pub fn waiting(v: &View, member: &str) -> Result<Vec<MoveOut>, Fault> {
    v.by::<Move>("waits", &(member,), None, WAITING)?.items.into_iter().map(|m| out(v, m)).collect()
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichMove {
    #[serde(rename = "move")]
    pub of: String,
}
operation!(Get: WhichMove => MoveOut, "moves.get", "Work that was sent", "Exactly what a client of yours sent here: the conversation, the plan, the branch and the ticket.");
impl Query for Get {
    fn run(v: &View, i: WhichMove) -> Result<MoveOut, Fault> {
        out(v, v.get::<Move>(&i.of)?.ok_or_else(|| Fault::not_found("such work"))?)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SendWorkIn {
    /// The agent here that is to go on with it, by name or identifier.
    pub agent: String,
    /// The team or repository that it is work for, such as `team:core`.
    pub place: Scope,
    pub work: MovedWork,
}
operation!(Send: SendWorkIn => MoveOut, "moves.send", "Send work here", "Sends work with an agent from your own machine, so that an agent here goes on with it: the conversation, the plan, the branch you pushed and the ticket. Recognizable credentials are taken out. Nothing starts before the person whose work it is has read it here and accepted it.");
impl Command for Send {
    fn run(tx: &mut Tx, i: SendWorkIn) -> Result<MoveOut, Fault> {
        let by = tx.actor().author();
        if by.member.is_empty() || by.run.is_some() {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Only someone's own client can send work. An agent that works here hands it on with agents.assign.",
            ));
        }
        tx.require(&i.place, Level::Write)?;
        // An agent sends it for the person who answers for it.
        let me = tx.get::<Member>(&by.member)?.ok_or_else(|| Fault::not_found("such member"))?;
        let member = match (me.is_agent(), me.sponsor) {
            (false, _) => by.member.clone(),
            (true, Some(Subject::Member(p))) => p,
            _ => {
                return Err(Fault::conflict(
                    "A team answers for this agent, so there is no one person who could accept its work. Send it with a person's own access.",
                ));
            }
        };
        let w = ways(tx)?;
        let Some((agent, _)) = (w.agent)(tx, i.agent.trim())? else {
            return Err(Fault::not_found("agent with this name that works here"));
        };
        let (mut work, left) = i.work.cleaned();
        if work.next.trim().is_empty() && work.conversation.is_empty() {
            return Err(Fault::invalid("Say what is to be done next, or send the conversation."));
        }
        if work.next.len() > LONGEST
            || work.plan.len() > 200
            || work.changes.len() > 20
            || work.plan.iter().any(|p| p.text.len() > 2000)
        {
            return Err(Fault::invalid("This is too much at once. Send at most 200 steps of a plan and 20 branches."));
        }
        for c in &mut work.changes {
            let Some((repo, at)) = (w.branch)(tx, &c.repo, &c.branch)? else {
                return Err(Fault::conflict(format!("There is no branch {} here yet. Push it first.", c.branch)));
            };
            if at != c.commit {
                return Err(Fault::conflict(format!(
                    "{} is at another commit here. Push your changes first, or bring in what is new.",
                    c.branch
                )));
            }
            c.repo = repo;
        }
        if let Some(t) = &work.ticket
            && (w.holding)(tx, t)?.is_none()
        {
            return Err(Fault::not_found("such ticket"));
        }
        if tx.as_system("only how many", |v| Ok(v.by::<Move>("waits", &(&member,), None, WAITING)?.items.len()))?
            >= WAITING
        {
            return Err(Fault::conflict(
                "Too much waits for this person already. They have to accept or decline some of it first.",
            ));
        }
        let m = Move {
            id: tx.new_id(),
            member,
            by,
            at: tx.now(),
            agent,
            place: i.place,
            work,
            left,
            state: MoveState::Waits,
            answered_at: None,
            run: None,
        };
        tx.as_system("it is theirs, and it binds nobody until they accept it", |tx| {
            tx.put(&m)?;
            said(tx, &m)
        })?;
        out(tx, m)
    }
}

pub(crate) fn refusal(n: Not) -> Fault {
    match n {
        Not::NeedsPerson => Fault::needs_person(),
        Not::Closed => Fault::conflict("This was answered already, or the work is over."),
        Not::Other => Fault::conflict("This is not what you were shown. Look at it again."),
        Not::MayNot => Fault::refuse(
            RefusalCode::Forbidden,
            "You cannot give out work there yourself, so it cannot go on there for you.",
        ),
        Not::Held => Fault::conflict(
            "Someone else holds this ticket now. Two would work on the same thing. Talk to them, or send the work without the ticket.",
        ),
    }
}
/// Whether the ticket is free to go to someone else with the work of these members.
pub(crate) fn held(v: &View, ticket: Option<&String>, from: &[&str]) -> Result<Held, Fault> {
    let Some(t) = ticket else { return Ok(Held::Free) };
    let h = (ways(v)?.holding)(v, t)?.ok_or_else(|| Fault::not_found("such ticket"))?;
    Ok(match h.holder {
        None if h.ready => Held::Free,
        Some(by) if from.contains(&by.as_str()) => Held::BySender,
        _ => Held::ByOther,
    })
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AcceptWorkIn {
    #[serde(rename = "move")]
    pub of: String,
    /// The `digest` of what you read.
    pub digest: String,
}
operation!(Accept: AcceptWorkIn => MoveOut, "moves.accept", "Let work go on here", "Has an agent here go on with work that your client sent, exactly as you read it. The hold on its ticket goes to that agent.", NEEDS_PERSON);
impl Command for Accept {
    fn run(tx: &mut Tx, i: AcceptWorkIn) -> Result<MoveOut, Fault> {
        let mut m = yours(tx, &i.of)?;
        let me = Actor::member(&m.member, "system");
        rule::moves(Moving {
            person: tx.actor().in_person && tx.actor().run.is_none(),
            open: m.state == MoveState::Waits,
            shown: m.work.digest()? == i.digest,
            could: tx.level_for(&me, &m.place)? >= Level::Write,
            held: held(tx, m.work.ticket.as_ref(), &[&m.member, &m.by.member])?,
        })
        .map_err(refusal)?;
        let w = ways(tx)?;
        let run = (w.start)(tx, &m)?.map_err(Fault::conflict)?;
        if let Some(t) = &m.work.ticket {
            (w.pass)(tx, t, &m.agent)?;
        }
        (m.state, m.answered_at, m.run) = (MoveState::Accepted, Some(tx.now()), Some(run));
        tx.put(&m)?;
        said(tx, &m)?;
        out(tx, m)
    }
}
fn yours(tx: &Tx, id: &str) -> Result<Move, Fault> {
    let m = tx.get::<Move>(&id.to_owned())?.filter(|m| m.member == tx.actor().member);
    m.ok_or_else(|| Fault::not_found("such work"))
}
operation!(Decline: WhichMove => MoveOut, "moves.decline", "Do not let it go on here", "Declines work that was sent here for you. Nothing begins, and the hold on its ticket stays where it is.");
impl Command for Decline {
    fn run(tx: &mut Tx, i: WhichMove) -> Result<MoveOut, Fault> {
        let mut m = yours(tx, &i.of)?;
        if m.state != MoveState::Waits {
            return Err(refusal(Not::Closed));
        }
        (m.state, m.answered_at) = (MoveState::Declined, Some(tx.now()));
        tx.put(&m)?;
        said(tx, &m)?;
        out(tx, m)
    }
}
