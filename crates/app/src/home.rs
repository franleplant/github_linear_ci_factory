//! What needs someone in each area. An area where something can wait for a person adds it here. See
//! `inbox::home`.

use crate::at_limit::with_why;
use crate::by_agents::{self, still_to_review};
use crate::holds;
use crate::objects;
use ::chat::Serves;
use ::chat::alike::together;
use ::chat::decisions::may_answer;
use ::chat::model::{Decision, Message, Outcome, Why};
use ::chat::text::excerpt;
use ::fleet::steer::SteerKind;
use ::inbox::home::{
    Action, AgentNow, AgentWork, AllFinished, AskedAlike, Desk, Finished, GivenBefore, HandedIn, Need, NeedFor,
    NeedKind, SameQuestion, StoppedFor, TAKEN_BACK,
};
use ::pulls::model::Verdict;
use ::pulls::others::{Merges, Unasked};
use ::pulls::ready::{Asking, Waits, standing};
use ::pulls::{Pull, State};
use ::tickets::free::AgentsNow;
use kernel::access::Here;
use kernel::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use tickets::bulk::Change;
use tickets::dates;
use tickets::direction::{DirectionKind, DirectionOut, DirectionState};
use tickets::given::Given;
use tickets::look_again::Went;
use tickets::model::{Block, Category, HAD, Had, Note, Ticket};
use tickets::outcome::RestsOn;
use tickets::overlap;
use tickets::projects::{self, Project, ProjectState};
use tickets::proposals::{Proposal as Goal, ProposalState};
use workflows::deploy;
use workflows::model::Run;

/// How many of each kind are looked at.
const MOST: usize = 200;
/// How many open questions are looked through for those that agents asked.
const QUESTIONS: usize = 2000;
/// How many of the latest pull requests of an agent are looked at for a sign of life.
const LATEST: usize = 5;
/// How many merged pull requests are looked through for those that concern someone.
const MERGED: usize = 1000;

pub fn desk() -> Desk {
    Desk {
        agents: ::access::members::agents,
        needs,
        kinds: &[
            "ticket",
            "pull",
            "decision",
            "deployment",
            "flag",
            "rule",
            "rule_proposal",
            "proposal",
            "direction",
            "steering",
            "customer",
            "trouble",
            "queue",
            "provider",
            "connection",
            "access_ask",
            "task_cost",
            "circles",
            "budget",
            "member",
        ],
        doing,
        finished,
    }
}
pub(crate) fn action(op: &str, input: Value) -> Action {
    Action { label: None, op: op.into(), input, then: None, recommended: false, before: None, stopped: vec![] }
}

fn needs(v: &View, teams: &[String]) -> Result<Vec<Need>, Fault> {
    let me = v.actor().member.clone();
    // What nobody may want any more is not offered to be reviewed or merged by whoever decides what becomes of it.
    let left = crate::left_over::needs(v, &me, teams)?;
    let mut all = reviews(v, &me)?;
    all.retain(|n| !left.iter().any(|l| l.about == n.about));
    all.extend(left);
    all.extend(decisions(v, &me)?);
    all.extend(conversations(v)?);
    let known: BTreeSet<String> = all.iter().map(|n| n.about.clone()).collect();
    let back = crate::sent_back::needs(v, &me)?;
    let is_new = |n: &Need| !known.contains(&n.about) && !back.iter().any(|b| b.about == n.about);
    all.extend(nobody_asked(v, &me, teams)?.into_iter().filter(is_new));
    all.extend(back);
    all.extend(flags(v)?);
    all.extend(in_the_way(v)?);
    all.extend(stuck_queues(v)?);
    all.extend(checks(v, &me)?);
    all.extend(passed_on(v, &me)?);
    all.extend(moved(v, &me)?);
    all.extend(freedom(v)?);
    all.extend(rules(v, &me)?);
    all.extend(steering(v)?);
    all.extend(deployments(v, &me)?);
    all.extend(directions(v, &me)?);
    all.extend(customers(v, &me)?);
    all.extend(broken_down(v, &me)?);
    all.extend(failures(v, &me)?);
    all.extend(failing_main(v)?);
    all.extend(failing_own(v, &me)?);
    all.extend(no_machine(v)?);
    all.extend(meeting(v, &me)?);
    all.extend(twice(v, &me)?);
    all.extend(done_already(v, &me)?);
    all.extend(unfinished(v, &me)?);
    let (reached, asked) = reached(v, &me)?;
    all.extend(reached);
    all.extend(with_rest(v, &me, &asked)?);
    all.extend(built_on(v, &me)?);
    all.extend(reworded(v, &me)?);
    for p in v.by::<Pull>("author", &(&me, false), None, MOST)?.items {
        if p.needs_work && matches!(p.state, State::Open | State::Draft) {
            all.push(own(v, &me, p)?);
        } else if let Some(what) = approved(v, &p)? {
            all.push(Need { what: what.into(), ..own(v, &me, p)? });
        } else if let Some(what) = unshown(v, &me, &p)? {
            let look = action("evidence.view", json!({ "on": p.subject() }));
            all.push(Need { what, actions: vec![look], ..own(v, &me, p)? });
        }
    }
    for t in v.by::<Ticket>("assignee", &(&me, false), None, MOST)?.items {
        all.extend(ticket(v, &me, t)?);
    }
    all.extend(late_reviews(v, &me, teams)?);
    all.extend(crate::outage::needs(v, &me)?);
    all.extend(crate::services::needs(v)?);
    all.extend(crate::running_out::needs(v)?);
    all.extend(crate::keys_end::needs(v)?);
    all.extend(crate::left_behind::needs(v)?);
    all.extend(crate::lacks::needs(v)?);
    all.extend(crate::at_limit::needs(v)?);
    all.extend(crate::short::needs(v)?);
    all.extend(crate::circles::needs(v)?);
    all.extend(stuck_goals(v, &me, &all)?);
    all.extend(late_goals(v, &me, &all)?);
    all.extend(crate::costs::needs(v)?);
    // Whatever needs them anyway is there once, and marked.
    let known = all.iter().flat_map(|n| n.others.iter().chain([&n.about])).cloned().collect();
    all.extend(astray(v, &me, teams, &known)?);
    // Nobody knows a thing by its number.
    for n in all.iter_mut().filter(|n| n.title.is_none()) {
        n.title = crate::inbox::title(v, &n.about)?;
    }
    Ok(all)
}

/// Goals they asked to be broken into tickets, and what was proposed waits for their word (TKT-20).
fn broken_down(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    /// So many titles say what it is about.
    const FIRST: usize = 5;
    let mut all = Vec::new();
    for p in v.by::<Goal>("asker", &(me, false), None, MOST)?.items {
        let others = p.written_by.as_ref().filter(|b| b.member != me).map(|b| b.member.clone());
        let (ProposalState::Written, Some(writer)) = (p.state, others) else { continue };
        let titles = p.changes.iter().filter_map(|c| match c {
            Change::Create(new) => Some(format!("- {}", new.title)),
            _ => None,
        });
        let mut said: Vec<String> = titles.collect();
        if said.len() > FIRST {
            said.truncate(FIRST);
            said.push("- …".into());
        }
        all.push(Need {
            serves: None,
            about: p.subject(),
            title: Some(excerpt(&p.goal, BEGINNING)),
            place: p.scope(),
            kind: NeedKind::Request,
            what: "The tickets for this goal are proposed. They are created once you say so.".into(),
            part_of: p.ticket.iter().map(|t| format!("ticket:{t}")).collect(),
            said: Some(said.join("\n")),
            said_by: None,
            work: 0,
            holds_up: vec![writer],
            urgent: false,
            due: None,
            since: p.written_at.unwrap_or(p.asked_at),
            // Nobody should create what they have not read, and all of it is on its page.
            actions: vec![],
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    Ok(all)
}

/// Tickets they gave to an agent that stopped before they were finished, or that could not begin, and with
/// which nobody goes on.
fn left(v: &View, me: &str) -> Result<Vec<(Given, Ticket)>, Fault> {
    let mut all = Vec::new();
    for g in v.by::<Given>("stopped", &(me,), None, MOST)?.items {
        let t = v.get::<Ticket>(&g.ticket)?.map(|t| t.at(v.now()));
        all.extend(t.filter(|t| g.still_waits(t)).map(|t| (g, t)));
    }
    Ok(all)
}
/// What became of the work of an agent, if it does nothing more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Way {
    Stopped,
    /// Nothing was heard from it for hours, so there is no reason that could be put right.
    Silent,
    NotStarted,
    /// It says that it is done, and nobody has looked.
    Done,
}
/// What one agent left, with why.
struct Left {
    agent: Member,
    how: Way,
    /// The most urgent first.
    its: Vec<(Given, Ticket)>,
    why: Vec<String>,
    /// That of each ticket, in the same order.
    each: Vec<Option<String>>,
}
impl Left {
    /// It works elsewhere, and that nothing was heard from it is all that is known.
    fn is_silent(&self) -> bool {
        self.how == Way::Silent
    }
    fn tickets(&self) -> String {
        /// So many are named.
        const FIRST: usize = 8;
        let named: Vec<String> = self.its.iter().take(FIRST).map(|(_, t)| format!("#{}", t.id)).collect();
        named.join(" ") + if self.its.len() > FIRST { " …" } else { "" }
    }
    fn since(&self) -> u64 {
        self.its.iter().map(|(g, _)| g.ended.unwrap_or(g.at)).max().unwrap_or_default()
    }
}
const SILENT: &str =
    "Nothing was heard from it for hours. It works elsewhere, so Plumbline cannot see whether it still runs.";
fn last_note(v: &View, t: &Ticket) -> Result<Option<Note>, Fault> {
    Ok(v.list::<Note>(&(&t.id,), None, 1)?.items.pop())
}
/// A ticket that an agent says is done. A person looks at each, and through many of them together.
fn handed_in(v: &View, agent: &Member, g: &Given, t: &Ticket) -> Result<Need, Fault> {
    let by = Author { member: g.agent.clone(), client: None, run: g.run.clone() };
    let last = crate::last_words::of(v, t, &by)?;
    let mut left = last.not_done;
    left.extend(crate::last_words::left(v, t, &by)?);
    let finish = Action { label: Some("Finish".into()), ..action("tickets.finish", json!({ "ticket": t.id })) };
    let back = action("tickets.give", json!({ "ticket": t.id, "agent": g.agent }));
    let back = Action { label: Some("Send back".into()), ..back };
    let what = format!("{} says that this is done. Look at it, and finish it if it is.", agent.name);
    let one =
        Left { agent: agent.clone(), how: Way::Done, its: vec![(g.clone(), t.clone())], why: vec![], each: vec![] };
    let need = lost(v, t.title.clone(), what, last.said, &[one], vec![finish, back])?;
    let alike = AskedAlike { key: "done".into(), workflow: None, tickets: false, maker: None, after: vec![] };
    let handed_in = HandedIn {
        made: last.made,
        evidence: last.evidence,
        left,
        assumed: last.assumed,
        changed: last.changed,
        asked: t.reopened_why.clone(),
        first: !tickets::free::finished_one(v, &agent.id)?,
    };
    Ok(Need { said_by: Some(by), alike: Some(alike), handed_in: Some(handed_in), ..need })
}
/// What of a note says why its author went no further.
pub fn why_in(n: Note) -> Option<String> {
    [n.findings, n.next, n.progress].into_iter().find(|s| !s.trim().is_empty())
}
/// Its beginning on one line, because it stands in a list.
pub fn in_a_line(said: &str) -> String {
    excerpt(&said.split_whitespace().collect::<Vec<_>>().join(" "), BEGINNING)
}
/// The same for whoever gives the ticket to another agent. One that took it by itself and fell silent may have left
/// a note.
pub fn why_stopped(v: &View, t: &Ticket, agent: &str) -> Result<Option<String>, Fault> {
    let given = tickets::given::of(v, &t.id)?.filter(|g| g.agent == agent && g.still_waits(t));
    // That nothing was heard from it is said apart, with when that was.
    if let Some(g) = given.filter(|g| g.silent.is_none()) {
        return why_left(v, &g, t);
    }
    let note = last_note(v, t)?.filter(|n| n.author.member == agent && n.author.run.is_none());
    let said = note.and_then(why_in);
    Ok(said.map(|w| in_a_line(&w)))
}
/// Why an agent stopped on a ticket, in its own words or those of its run.
fn why_left(v: &View, g: &Given, t: &Ticket) -> Result<Option<String>, Fault> {
    if g.elsewhere
        && g.ended.is_some()
        && (g.silent.is_some() || last_note(v, t)?.is_none_or(|n| n.at < g.at || n.author.member != g.agent))
    {
        return Ok(Some(match g.silent {
            Some(_) => SILENT.into(),
            None => "It did not say why.".into(),
        }));
    }
    let mut why = g.not_started.clone();
    if let Some(run) = g.run.as_ref().filter(|_| why.is_none())
        && v.may_know_run(run)?
    {
        let steps = v.list::<workflows::model::StepRun>(&(run,), None, MOST)?.items;
        let step = steps.into_iter().rfind(|s| s.kind == workflows::definition::Kind::Agent);
        why = step.map(|s| match s.output["summary"].as_str() {
            Some(said) if !said.trim().is_empty() => said.to_owned(),
            _ => s.note,
        });
    }
    // An agent that works elsewhere has no last words, only its note.
    // What someone wrote before it got the ticket is not its reason.
    let own = last_note(v, t)?.filter(|n| n.at >= g.at && n.author.member == g.agent);
    let noted = own.and_then(why_in);
    let said = why.filter(|w| !w.trim().is_empty()).or(noted).filter(|w| !w.trim().is_empty());
    Ok(said.map(|w| in_a_line(&w)))
}
/// One thing often stops many tickets and many agents, so what one agent left is one line, and so is what
/// many left, with the reason of each (ACC-4).
fn unfinished(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    /// So many agents are one line, whatever stopped them. Fewer are if the same did.
    const MANY: usize = 3;
    let mut by_agent = BTreeMap::<(Way, String), Vec<(Given, Ticket)>>::new();
    for (g, t) in left(v, me)? {
        let how = match () {
            () if g.done => Way::Done,
            () if g.not_started.is_some() => Way::NotStarted,
            () if g.silent.is_some() => Way::Silent,
            () => Way::Stopped,
        };
        by_agent.entry((how, g.agent.clone())).or_default().push((g, t));
    }
    let (mut all, mut needs) = (Vec::new(), Vec::new());
    for ((how, agent), mut its) in by_agent {
        let Some(agent) = v.get::<Member>(&agent)? else { continue };
        its.sort_by_key(|(_, t)| (t.priority, t.created()));
        if how == Way::Done {
            for (g, t) in &its {
                needs.push(handed_in(v, &agent, g, t)?);
            }
            continue;
        }
        let each = its.iter().map(|(g, t)| why_left(v, g, t)).collect::<Result<Vec<_>, _>>()?;
        let mut why: Vec<String> = Vec::new();
        for w in each.iter().flatten() {
            if !why.contains(w) {
                why.push(w.clone());
            }
        }
        why.truncate(2);
        all.push(Left { agent, how, its, why, each });
    }
    for how in [Way::Stopped, Way::Silent, Way::NotStarted] {
        let some: Vec<Left> = all.extract_if(.., |l| l.how == how).collect();
        let same = some.len() > 1 && some.iter().all(|l| !l.why.is_empty() && l.why == some[0].why);
        if same || some.len() >= MANY {
            needs.push(of_many(v, some)?);
        } else {
            for l in some {
                needs.push(of_one(v, l)?);
            }
        }
    }
    Ok(needs)
}
/// Each reason once, with whoever stopped for it, of those tickets that are given again.
fn stopped_for(all: &[Left], again: &[&String]) -> Vec<StoppedFor> {
    let mut out: Vec<StoppedFor> = Vec::new();
    for l in all.iter().filter(|l| l.how == Way::Stopped) {
        for ((_, t), why) in l.its.iter().zip(&l.each).filter(|((_, t), _)| again.contains(&&t.id)) {
            match out.iter_mut().find(|o| why.is_some() && o.why == *why) {
                Some(o) => {
                    if !o.agents.contains(&l.agent.id) {
                        o.agents.push(l.agent.id.clone());
                    }
                    o.tickets.push(t.id.clone());
                }
                None => {
                    let (agents, tickets) = (vec![l.agent.id.clone()], vec![t.id.clone()]);
                    out.push(StoppedFor { why: why.clone(), agents, tickets });
                }
            }
        }
    }
    out
}
fn of_one(v: &View, l: Left) -> Result<Need, Fault> {
    let (name, n) = (&l.agent.name, l.its.len());
    let (g, t) = &l.its[0];
    let more: Vec<&String> = l.its[1..].iter().map(|(_, t)| &t.id).collect();
    let label = match more.len() {
        // It hears of it once it is back.
        _ if l.is_silent() => "Wait longer",
        0 => "Give it again",
        _ => "Give all of them again",
    };
    // Its tickets may have stopped it for different reasons, and then each needs an answer of its own.
    let again = if l.how == Way::Stopped && !more.is_empty() {
        give_out_again(std::slice::from_ref(&l)).0
    } else {
        let stopped = stopped_for(std::slice::from_ref(&l), &[&t.id]);
        Action { stopped, ..action("tickets.give", json!({ "ticket": t.id, "agent": g.agent, "more": more })) }
    };
    let (title, what) = match (n, l.how == Way::NotStarted) {
        (1, true) => (t.title.clone(), format!("{name} could not start on this.")),
        (1, false) => (t.title.clone(), format!("{name} stopped before this was finished.")),
        (_, true) => (format!("{name} could not start on {n} tickets"), "You gave it these.".into()),
        (_, false) if l.is_silent() => (format!("{name} fell silent with {n} tickets"), "You gave it these.".into()),
        (_, false) => (
            format!("{name} stopped before {n} tickets were finished"),
            "You gave it these, and nobody goes on with them now.".into(),
        ),
    };
    let mut said = l.why.clone();
    said.extend((n > 1).then(|| l.tickets()));
    lost(v, title, what, said.join("\n\n"), &[l], vec![Action { label: Some(label.into()), ..again }])
}
/// Gives all of it to those who had it, and says to how many tickets that comes.
fn give_out_again(all: &[Left]) -> (Action, usize) {
    /// As many as can be given out in one step.
    const STEP: usize = 100;
    let to: Vec<_> = all.iter().filter(|l| l.agent.active).flat_map(|l| &l.its).take(STEP).collect();
    let stopped = stopped_for(all, &to.iter().map(|(_, t)| &t.id).collect::<Vec<_>>());
    let n = to.len();
    let to: Vec<_> = to.into_iter().map(|(g, t)| json!({ "ticket": t.id, "agent": g.agent })).collect();
    (Action { stopped, ..action("tickets.give_out", json!({ "to": to })) }, n)
}
fn of_many(v: &View, all: Vec<Left>) -> Result<Need, Fault> {
    let each = |l: &Left| {
        let why = if l.why.is_empty() { "It did not say why.".into() } else { l.why.join(" / ") };
        let n = l.its.len();
        format!("- **{}**, {n} {}: {why}", l.agent.name, if n == 1 { "ticket" } else { "tickets" })
    };
    let silent = all.iter().all(Left::is_silent);
    let mut said: Vec<String> = all.iter().map(each).collect();
    if silent {
        said = all.iter().map(|l| format!("- **{}**: {}", l.agent.name, l.tickets())).collect();
    }
    let (agents, n) = (all.len(), all.iter().map(|l| l.its.len()).sum::<usize>());
    let title = match all[0].how == Way::NotStarted {
        _ if silent => format!("{agents} agents fell silent with {n} tickets"),
        true => format!("{agents} agents could not start on {n} tickets"),
        false => format!("{agents} agents stopped before {n} tickets were finished"),
    };
    let (again, given) = give_out_again(&all);
    let label = if silent && given == n {
        "Wait longer for all".into()
    } else if given < n {
        format!("Give {given} of them again")
    } else {
        "Give all of them again".into()
    };
    let again = Action { label: Some(label), ..again };
    let what = match silent {
        true => "They work elsewhere, so Plumbline cannot see whether they still run.",
        false => "Put right what stopped them first, or it stops them again.",
    };
    lost(v, title, what.into(), said.join("\n"), &all, vec![again])
}
fn lost(
    v: &View,
    title: String,
    what: String,
    said: String,
    all: &[Left],
    actions: Vec<Action>,
) -> Result<Need, Fault> {
    let first = &all[0].its[0].1;
    let ids: Vec<String> = all.iter().flat_map(|l| &l.its).map(|(_, t)| t.id.clone()).collect();
    Ok(Need {
        about: first.subject(),
        title: Some(title),
        place: first.scope(),
        kind: NeedKind::Look,
        what,
        said: Some(said).filter(|s| !s.trim().is_empty()),
        said_by: None,
        part_of: part_of(v, &ids)?.into_iter().filter(|g| !g.starts_with("ticket:")).collect(),
        work: 0,
        serves: None,
        holds_up: vec![],
        urgent: false,
        due: None,
        since: all.iter().map(Left::since).max().unwrap_or_default(),
        actions,
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
        handed_in: None,
    })
}

/// What is left of a ticket that an agent finished, in the words of that agent.
fn rest(v: &View, t: &Ticket, by: &Author) -> Result<String, Fault> {
    let last = crate::last_words::of(v, t, by)?;
    let note = v.list::<Note>(&(&t.id,), None, 1)?.items.pop().filter(|n| n.author.member == by.member);
    let next = note.map(|n| n.next).unwrap_or_default();
    let left = t.word.as_ref().is_some_and(|w| w.left);
    let said = if !left {
        last.assumed.join(" / ")
    } else if !next.trim().is_empty() {
        next
    } else if !last.not_done.is_empty() {
        last.not_done.join(" / ")
    } else {
        last.said
    };
    Ok(excerpt(&said.split_whitespace().collect::<Vec<_>>().join(" "), BEGINNING))
}
/// Tickets that agents finished although something is left or guessed, as they say themselves. Nobody works on those
/// any more, so a person says whether that is enough (FAC-11). Many are one line.
fn with_rest(v: &View, me: &str, asked: &BTreeSet<String>) -> Result<Vec<Need>, Fault> {
    /// From so many on.
    const MANY: usize = 3;
    /// As many as can be confirmed in one step.
    const STEP: usize = 100;
    let mut all = Vec::new();
    let mut left = tickets::word::left_for(v, me, STEP)?;
    // Whether their goal is reached is one question, with all of this in view.
    left.retain(|t| t.project.as_ref().is_none_or(|p| !asked.contains(p)));
    for t in left {
        let Some(by) = t.word.as_ref().map(|w| w.by.clone()) else { continue };
        let name = v.get::<Member>(&by.member)?.map(|m| m.name).unwrap_or_default();
        let said = rest(v, &t, &by)?;
        all.push((t, name, said));
    }
    let need = |t: &Ticket, title: String, what: String, said: String, actions: Vec<Action>| Need {
        about: t.subject(),
        title: Some(title),
        place: t.scope(),
        kind: NeedKind::Look,
        what,
        said: Some(said).filter(|s| !s.is_empty()),
        said_by: None,
        part_of: vec![],
        work: 0,
        serves: None,
        holds_up: vec![],
        urgent: false,
        due: None,
        since: t.closed_at.unwrap_or(t.updated_at),
        actions,
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
        handed_in: None,
    };
    let labelled = |label: &str, a: Action| Action { label: Some(label.into()), ..a };
    if all.len() >= MANY {
        let line = |(t, name, said): &(Ticket, String, String)| {
            let said = if said.is_empty() { "It did not say what." } else { said };
            format!("- **{name}**, #{}: {said}", t.id)
        };
        let said: Vec<String> = all.iter().map(line).collect();
        let more: Vec<&String> = all[1..].iter().map(|(t, ..)| &t.id).collect();
        let first = &all[0].0;
        let enough =
            labelled("All of this is enough", action("tickets.confirm", json!({ "ticket": first.id, "more": more })));
        let guessed = all.iter().any(|(t, ..)| t.word.as_ref().is_some_and(|w| !w.left));
        let (what, title) = match guessed {
            true => (
                "Agents finished these, but something is left, or they took something for granted. Open a ticket again if that is not enough.",
                format!("{} finished tickets with something left or guessed", all.len()),
            ),
            false => (
                "Agents finished these, and nobody goes on with what is left. Open a ticket again if you want the rest.",
                format!("{} finished tickets with something left", all.len()),
            ),
        };
        let mut n = need(first, title, what.into(), said.join("\n"), vec![enough]);
        let ids: Vec<String> = all.iter().map(|(t, ..)| t.id.clone()).collect();
        n.part_of = part_of(v, &ids)?.into_iter().filter(|g| !g.starts_with("ticket:")).collect();
        return Ok(vec![n]);
    }
    let mut needs = Vec::new();
    for (t, name, said) in all {
        let left = t.word.as_ref().is_some_and(|w| w.left);
        let fine = if left { "That is enough" } else { "That is right" };
        let enough = labelled(fine, action("tickets.confirm", json!({ "ticket": t.id })));
        let again = labelled("Open it again", action("tickets.reopen", json!({ "ticket": t.id })));
        let what = match left {
            true => format!("{name} finished this, and says that something is left."),
            false => format!("{name} finished this, and took something for granted that nobody had said."),
        };
        let mut n = need(&t, t.title.clone(), what, said, vec![enough, again]);
        n.part_of =
            part_of(v, std::slice::from_ref(&t.id))?.into_iter().filter(|g| !g.starts_with("ticket:")).collect();
        needs.push(n);
    }
    Ok(needs)
}

/// Tickets in which an agent or a program changed what this person had asked for. Whoever builds it goes by what it says now.
fn reworded(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let mut needs = Vec::new();
    for (t, r) in tickets::wording::asked_back(v, me, MOST)? {
        let (mut agree, mut back) =
            (action("tickets.agree", json!({ "ticket": t.id, "version": r.version })), r.difference.back());
        agree.label = Some("Keep the change".into());
        back["ticket"] = json!(t.id);
        let back = Action { label: Some("Put mine back".into()), ..action("tickets.update", back) };
        let may = v.level(&t.scope())? >= Level::Write;
        needs.push(Need {
            about: t.subject(),
            title: Some(t.title.clone()),
            place: t.scope(),
            kind: NeedKind::Look,
            what: "An agent or a program changed what you asked for here.".into(),
            said: Some(r.difference.in_short()).filter(|s| !s.is_empty()),
            said_by: r.by.first().cloned(),
            part_of: part_of(v, std::slice::from_ref(&t.id))?
                .into_iter()
                .filter(|g| !g.starts_with("ticket:"))
                .collect(),
            holds_up: vec![],
            work: 0,
            serves: None,
            urgent: false,
            due: None,
            since: r.at,
            actions: if may { vec![agree, back] } else { vec![] },
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    Ok(needs)
}
/// Finished work that was built on something which is open again, one line for each of those. Nobody can tell
/// from here whether it still holds, so a person says that, or has it done once more (PLAN-8, PLAN-10).
fn built_on(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    /// As many as can be settled in one step.
    const STEP: usize = 100;
    let mut by: Vec<(Vec<Ticket>, usize, u64, Vec<Ticket>)> = Vec::new();
    for t in tickets::shaken::shaken_for(v, me, STEP)? {
        let Some(at) = t.shaken.as_ref().map(|s| s.at) else { continue };
        let (on, hidden) = tickets::shaken::grounds(v, &t)?;
        let is_same = |(o, h, ..): &&mut (Vec<Ticket>, usize, u64, Vec<Ticket>)| {
            *h == hidden && o.iter().map(|b| &b.id).eq(on.iter().map(|b| &b.id))
        };
        match by.iter_mut().find(is_same) {
            Some((.., all)) => all.push(t),
            None => by.push((on, hidden, at, vec![t])),
        }
    }
    let labelled = |label: &str, a: Action| Action { label: Some(label.into()), ..a };
    let mut needs = Vec::new();
    for (on, hidden, since, all) in by {
        let first = &all[0];
        let named: Vec<String> = all.iter().map(|t| format!("- {} (#{})", t.title, t.id)).collect();
        let one = all.len() == 1;
        let names: Vec<String> = on.iter().map(|b| format!("“{}”", b.title)).collect();
        let open = on.iter().any(|b| !b.category.is_closed());
        let what = match names.split_last() {
            None => "Something that this was built on was opened again.".to_owned(),
            Some((last, rest)) => {
                let and = if hidden > 0 { ", and something else that you cannot see" } else { "" };
                let (names, were) = match rest {
                    [] => (format!("{last}{and}"), if hidden > 0 { "were" } else { "was" }),
                    rest => (format!("{} and {last}{and}", rest.join(", ")), "were"),
                };
                match open || hidden > 0 {
                    true => format!("{names} {were} opened again. This was built on it, and finished before that."),
                    false => format!("{names} {were} opened again, and finished anew. This was built on it before."),
                }
            }
        };
        let what = if one { what } else { what.replace("This was", "These were") };
        let what = if on.len() + hidden > 1 { what.replace("built on it", "built on them") } else { what };
        // With more than one, each reason says what it is about.
        let whys = on.iter().filter_map(|b| b.reopened_why.as_ref().map(|why| (b, why)));
        let whys = whys.map(|(b, why)| if on.len() == 1 { why.clone() } else { format!("{}: {why}", b.title) });
        let said = whys.chain((!one).then(|| named.join("\n"))).collect::<Vec<_>>().join("\n\n");
        let more: Vec<&String> = all[1..].iter().map(|t| &t.id).collect();
        let mut keep = json!({ "ticket": first.id });
        if !one {
            keep["more"] = json!(more);
        }
        // What that is stays unsaid, because others who read this ticket may not see it.
        let why = "Something that it was built on was opened again.";
        let again = |t: &Ticket| json!({ "ticket": t.id, "why": why, "same_agent": true });
        let mut by_agent = false;
        for who in all.iter().filter_map(|t| t.assignee.as_ref()) {
            by_agent |= v.get::<Member>(who)?.is_some_and(|m| m.is_agent());
        }
        let redo = if one {
            action("tickets.reopen", again(first))
        } else {
            let all: Vec<Value> = all.iter().map(|t| json!({ "reopen": again(t) })).collect();
            action("tickets.apply", json!({ "changes": all }))
        };
        let actions = vec![
            labelled("It still holds", action("tickets.confirm", keep)),
            labelled(if by_agent { "Have it done again" } else { "Open it again" }, redo),
        ];
        let ids: Vec<String> = all.iter().map(|t| t.id.clone()).collect();
        let title = if one { first.title.clone() } else { format!("{} finished tickets built on it", all.len()) };
        needs.push(Need {
            about: first.subject(),
            title: Some(title),
            place: first.scope(),
            kind: NeedKind::Look,
            what,
            said: Some(said).filter(|s| !s.is_empty()),
            said_by: None,
            part_of: part_of(v, &ids)?.into_iter().filter(|g| !g.starts_with("ticket:")).collect(),
            work: 0,
            serves: None,
            holds_up: vec![],
            urgent: false,
            due: None,
            since,
            actions,
            own_words: false,
            same: vec![],
            others: all[1..].iter().map(Ticket::subject).collect(),
            alike: None,
            handed_in: None,
        });
    }
    Ok(needs)
}

/// Longer letters are read, and sent, on the customer's page.
const WHOLE_LETTER: usize = 1000;
/// Messages to customers they are in touch with, that what was asked for is there (PLAN-17).
fn customers(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let mut all: Vec<Need> = Vec::new();
    for (c, n) in tickets::customers::drafts_for(v, me)? {
        // One is enough: the others are on the customer's page.
        if all.iter().any(|a| a.about == c.subject()) {
            continue;
        }
        let mut actions = Vec::new();
        if c.email.is_some() && n.text.len() <= WHOLE_LETTER {
            let send = action("customers.tell", json!({ "news": n.id, "how": "email" }));
            actions.push(Action { label: Some("Send as it is".into()), ..send });
        }
        let told = action("customers.tell", json!({ "news": n.id, "how": "yourself" }));
        actions.push(Action { label: Some("I told them".into()), ..told });
        all.push(Need {
            about: c.subject(),
            title: Some(c.name),
            place: tickets::customers::place(),
            serves: None,
            kind: NeedKind::Request,
            what: "What this customer asked for is done, and a message to them waits.".into(),
            // The whole letter: nobody should send what they have not read.
            said: Some(letter(&n.text)),
            said_by: None,
            work: 0,
            holds_up: vec![],
            urgent: false,
            due: None,
            since: n.at,
            actions,
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
            part_of: vec![],
        });
    }
    Ok(all)
}

/// How much of a question or a message is shown.
const BEGINNING: usize = 200;

/// Decisions that name them, with the options to choose from. The same question from several is there
/// once, and one answer settles it for all of them (NAV-14).
fn decisions(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let mut open = Vec::new();
    for d in ::chat::holding::waiting(v, me, MOST)? {
        let d = d.at(v.now());
        if d.state == Outcome::Open && may_answer(v, &d)? {
            open.push(d);
        }
    }
    together(open).into_iter().map(|same| question(v, me, &same)).collect()
}
fn question(v: &View, me: &str, same: &[Decision]) -> Result<Need, Fault> {
    let first = &same[0];
    let one = same.len() == 1;
    let mut options: Vec<usize> = (0..first.options.len()).collect();
    // What all of them would take comes first.
    let recommended = first.recommended.filter(|r| same.iter().all(|d| d.recommended == Some(*r)));
    options.sort_by_key(|i| Some(*i) != recommended);
    // The same in another team is another question, but the answer is likely the same.
    // What they said themselves counts first. What someone else said keeps the answers from going apart.
    let mut earlier = ::chat::asking::before(v, first)?;
    earlier.sort_by_key(|b| b.by.id != me);
    let mut given = BTreeMap::new();
    for b in earlier {
        let place = v.get::<Place>(&b.place.0)?.map(|p| p.name);
        let by = (b.by.id != me).then_some(Author { member: b.by.id, client: b.client, run: None });
        given.entry(b.option).or_insert(GivenBefore { about: b.about, by, place, at: b.at });
    }
    let ids: Vec<&String> = same.iter().map(|d| &d.id).collect();
    let actions = options.iter().map(|&i| {
        let o = &first.options[i];
        let (op, input) = match one {
            true => ("decisions.answer", json!({ "decision": first.id, "option": i })),
            false => ("decisions.answer_together", json!({ "decisions": ids, "option": i })),
        };
        let alike = same.iter().all(|d| d.options[i].consequence == o.consequence);
        Action {
            label: Some(o.label.clone()),
            op: op.into(),
            input,
            then: Some(o.consequence.clone()).filter(|c| alike && !c.trim().is_empty()),
            recommended: recommended == Some(i),
            before: given.get(&o.label).filter(|_| !o.approves).cloned(),
            stopped: vec![],
        }
    });
    let what = match (one, first.ask.len()) {
        (false, _) => {
            "Several ask the same, with the same options, in the same place and about the same kind of thing. One answer settles it for all of them."
        }
        (true, _) if first.taken.is_some() => "You took this, so it waits only for you.",
        (true, _) if first.handed.last().is_some_and(|h| h.to == me && h.from.is_none()) => {
            "Nobody took this in time, so it is your turn to decide it."
        }
        (true, _) if first.handed.last().is_some_and(|h| h.to == me && h.gone) => {
            "Whoever was asked this is no longer here, so it is yours to decide."
        }
        (true, _) if first.handed.last().is_some_and(|h| h.to == me) => "This was handed to you to decide.",
        (true, n) if n > 0 && !first.ask.iter().any(|m| m == me) => "You answer this for someone who is away or busy.",
        (true, 1) => "Only you were asked to decide this.",
        _ => "You and others were asked to decide this. The first answer counts.",
    };
    let about: BTreeSet<&String> = same.iter().flat_map(|d| &d.about).collect();
    let tickets: Vec<String> = about.into_iter().filter_map(|a| a.strip_prefix("ticket:").map(Into::into)).collect();
    let day = same.iter().filter_map(|d| d.deadline).min().map(dates::of);
    let holds_up: BTreeSet<String> = same.iter().map(|d| d.asked_by.member.clone()).filter(|m| m != me).collect();
    let each = same.iter().filter(|_| !one).map(|d| SameQuestion {
        about: d.subject(),
        by: d.asked_by.clone(),
        affects: d.about.clone(),
        then: options.iter().map(|&i| d.options[i].consequence.clone()).collect(),
        since: d.asked_at,
    });
    // What an agent found for it is read before it is agreed to.
    let said = match first.found.as_slice() {
        [] => None,
        [one] => Some(one.text.clone()),
        all => Some(all.iter().map(|f| format!("**{}**\n\n{}", f.step, f.text)).collect::<Vec<_>>().join("\n\n")),
    };
    let said_by = match first.found.as_slice() {
        [one] => one.by.clone(),
        _ => None,
    };
    Ok(Need {
        about: first.subject(),
        title: Some(excerpt(&first.question, BEGINNING)),
        place: first.scope(),
        kind: NeedKind::Decision,
        what: what.into(),
        // Of several, each says it by itself.
        part_of: if one { part_of(v, &tickets)? } else { vec![] },
        said,
        said_by,
        work: waiting(v, tickets, same)?,
        serves: Some(serves(v, same)?),
        holds_up: holds_up.into_iter().collect(),
        urgent: day.is_some_and(|day| day <= dates::of(v.now())),
        due: day.map(dates::text),
        since: first.asked_at,
        actions: actions.collect(),
        own_words: ::chat::decisions::takes_own_words(first),
        same: each.collect(),
        others: vec![],
        alike: if one { alike(v, first)? } else { None },
        handed_in: None,
    })
}
/// What goes with other questions of its kind. One that approves something, that a person has to confirm or
/// that carries something out is looked at by itself.
fn alike(v: &View, d: &Decision) -> Result<Option<AskedAlike>, Fault> {
    if d.needs_person || d.options.iter().any(|o| o.approves || o.does.is_some()) {
        return Ok(None);
    }
    if d.step.is_none() && is_about_its_ticket(v, d)? {
        return Ok(Some(AskedAlike {
            key: "tickets".into(),
            workflow: None,
            tickets: true,
            maker: None,
            after: vec![],
        }));
    }
    // Of a step that asks about each of several things, the number of the thing is no difference.
    let step = d.step.as_deref().map(|s| s.split('/').next().unwrap_or_default());
    let asker = match (&d.workflow, step) {
        (Some(w), Some(s)) => json!([w, s]),
        _ => json!(d.asked_by.member),
    };
    let options: Vec<_> = d.options.iter().map(|o| (&o.label, &o.consequence)).collect();
    let all = serde_json::to_vec(&json!([asker, d.place, options, d.recommended]))?;
    Ok(Some(AskedAlike {
        key: kernel::log::sha256_hex(&all)[..12].to_owned(),
        workflow: d.workflow.as_ref().filter(|_| step.is_some()).map(|w| format!("workflow:{w}")),
        tickets: false,
        maker: None,
        after: vec![],
    }))
}
/// An agent asks about the ticket that it was given, so what each asks is another thing.
fn is_about_its_ticket(v: &View, d: &Decision) -> Result<bool, Fault> {
    let Some(run) = &d.run else { return Ok(false) };
    v.as_system("only whether it works on the ticket it asks about", |v| {
        for ticket in d.about.iter().filter_map(|a| a.strip_prefix("ticket:")) {
            if tickets::given::of(v, ticket)?.is_some_and(|g| g.run.as_ref() == Some(run)) {
                return Ok(true);
            }
        }
        Ok(false)
    })
}
/// How much stands still until it is answered: open tickets, and runs that are about no ticket.
fn waiting(v: &View, tickets: Vec<String>, same: &[Decision]) -> Result<u64, Fault> {
    let runs: BTreeSet<&String> = same.iter().filter(|d| d.step.is_some()).filter_map(|d| d.run.as_ref()).collect();
    let known = open(v, tickets)?.len();
    Ok(known.max(runs.len()) as u64)
}

/// What questions that are one are for: what they have in common, and all that waits for the answer.
fn serves(v: &View, same: &[Decision]) -> Result<NeedFor, Fault> {
    let all = same.iter().map(|d| objects::serves(v, d)).collect::<Result<Vec<_>, _>>()?;
    let common =
        |of: fn(&Serves) -> &Option<String>| of(&all[0]).clone().filter(|_| all.iter().all(|s| of(s) == of(&all[0])));
    let waits: BTreeSet<String> = all.iter().flat_map(|s| s.waits.iter().cloned()).collect();
    // A run that is about itself says no more than the question.
    let case = same[0].case.clone().filter(|c| {
        !["ticket:", "run:"].iter().any(|own| c.starts_with(own)) && same.iter().all(|d| d.case.as_ref() == Some(c))
    });
    Ok(NeedFor {
        ticket: common(|s| &s.ticket),
        within: common(|s| &s.within),
        goal: common(|s| &s.goal),
        case,
        waits: waits.into_iter().collect(),
    })
}

/// Work that nobody looked at, picked for them (FAC-33). It holds nothing up, so all of it is one line,
/// the oldest first.
fn checks(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let mut all = ::spotchecks::asked(v, me, MOST)?;
    all.sort_by(|a, b| (a.at, &a.subject).cmp(&(b.at, &b.subject)));
    let Some(c) = all.first() else { return Ok(vec![]) };
    let (title, what) = match all.len() {
        1 => (
            None,
            "No person looked at this before it was done. It was picked for a spot check: would you have accepted it?",
        ),
        n => (
            Some(format!("{n} finished pieces of work to spot-check")),
            "No person looked at these before they were done. Open each, and say whether you would have accepted it.",
        ),
    };
    Ok(vec![Need {
        about: c.subject.clone(),
        title,
        place: c.place.clone(),
        kind: NeedKind::Request,
        what: what.into(),
        said: None,
        said_by: None,
        work: 0,
        part_of: vec![],
        serves: None,
        holds_up: vec![],
        urgent: false,
        due: None,
        since: c.at,
        // Nobody should accept what they have not looked at. Both answers are on its page.
        actions: vec![],
        own_words: false,
        same: vec![],
        others: all[1..].iter().map(|c| c.subject.clone()).collect(),
        alike: None,
        handed_in: None,
    }])
}
/// Work that a client of theirs sent here (FAC-38). They read it before it goes on.
fn moved(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let need = |o: ::moves::MoveOut| Need {
        about: o.moved.subject(),
        title: Some(format!("Let {} go on with your work?", o.agent_name)),
        place: o.moved.scope(),
        kind: NeedKind::Request,
        what: "Your client sent this from your own machine. Read it first. Nothing starts before you accept it.".into(),
        said: Some(excerpt(&o.moved.work.next, BEGINNING)).filter(|s| !s.is_empty()),
        said_by: None,
        work: 0,
        part_of: vec![],
        serves: None,
        holds_up: vec![],
        urgent: false,
        due: None,
        since: o.moved.at,
        actions: vec![],
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
        handed_in: None,
    };
    Ok(::moves::waiting(v, me)?.into_iter().map(need).collect())
}
/// Texts of their own agent that they have to agree to (FAC-31).
fn passed_on(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let need = |o: ::assistants::HandedOut| {
        let h = o.handed;
        let answer = |label: &str, agree: bool| Action {
            label: Some(label.into()),
            op: "assistant.answer".into(),
            input: json!({ "handed": h.id, "text": h.text, "agree": agree }),
            then: None,
            recommended: false,
            before: None,
            stopped: vec![],
        };
        Need {
            about: format!("agent:{}", h.agent),
            title: Some(format!("Pass this on to {}?", o.to_name)),
            place: h.scope(),
            kind: NeedKind::Request,
            what: "Your agent wants to send exactly this. Others can read it there.".into(),
            said: Some(h.text.clone()),
            said_by: None,
            work: 0,
            part_of: vec![],
            serves: None,
            holds_up: vec![],
            urgent: false,
            due: None,
            since: h.at,
            // A long one is read in full on the page of the agent first.
            actions: if h.text.len() > 500 {
                vec![]
            } else {
                vec![answer("Send it", true), answer("Do not send it", false)]
            },
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        }
    };
    Ok(::assistants::waiting(v, me)?.into_iter().map(need).collect())
}
/// Agents that a policy stopped holding for, or that changed since a person agreed to it (FAC-35).
fn freedom(v: &View) -> Result<Vec<Need>, Fault> {
    let need = |s: ::freedom::Standing| Need {
        about: format!("agent:{}", s.agent),
        title: None,
        place: s.place.clone(),
        kind: NeedKind::Request,
        what: match &s.lost {
            Some(l) => format!("It may not work alone any more. {}", l.why),
            None => "It changed since a person let it work alone. Is that still all right?".into(),
        },
        said: None,
        said_by: None,
        work: 0,
        part_of: vec![],
        serves: None,
        holds_up: vec![],
        urgent: false,
        due: None,
        since: s.lost.as_ref().map(|l| l.at).or(s.changed).unwrap_or_default(),
        // They look at its record first, on its page.
        actions: vec![],
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
        handed_in: None,
    };
    Ok(::freedom::waiting(v, MOST)?.into_iter().map(need).collect())
}
/// Flags on work of agents that they may decide about. They have to look at what happened first.
fn flags(v: &View) -> Result<Vec<Need>, Fault> {
    let open =
        <agents::flags::List as Query>::run(v, agents::flags::FlagsIn { run: None, agent: None, decided: false })?
            .items;
    let need = |f: agents::flags::FlagOut, why: Option<String>| Need {
        about: format!("flag:{}", f.flag.id),
        title: Some(f.title),
        place: f.flag.place,
        kind: NeedKind::Look,
        what: with_why(
            [&why].into_iter(),
            if f.holds {
                "What came of this work waits until a person has looked."
            } else {
                "A person should look at what happened."
            },
        ),
        part_of: vec![],
        said: None,
        said_by: None,
        work: 0,
        serves: None,
        holds_up: if f.holds { f.flag.agents.into_iter().collect() } else { vec![] },
        urgent: false,
        due: None,
        since: f.flag.at,
        actions: vec![],
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
        handed_in: None,
    };
    /// From so many agents on that did the same, they are one line.
    const MANY: usize = 3;
    let mut by_kind = BTreeMap::<_, Vec<_>>::new();
    for f in open.into_iter().filter(|f| f.can_decide) {
        by_kind.entry(f.flag.kind).or_default().push(f);
    }
    let mut needs = Vec::new();
    for (kind, all) in by_kind {
        let agents: BTreeSet<&String> = all.iter().flat_map(|f| &f.flag.agents).collect();
        let (n, title) = (agents.len(), kind.of_several(agents.len()));
        let mut each = Vec::new();
        for f in all {
            let why = ::access::instead::because(v, &f.flag.agents)?;
            each.push(need(f, why));
        }
        let mut each = each.into_iter();
        if n < MANY || each.len() < MANY {
            needs.extend(each);
        } else if let Some(mut first) = each.next() {
            first.title = Some(title);
            for n in each {
                first.holds_up.extend(n.holds_up);
                first.since = first.since.min(n.since);
                first.others.push(n.about);
            }
            needs.push(first);
        }
    }
    Ok(needs)
}

pub(crate) fn trouble_in_words(t: &::trouble::TroubleOut) -> String {
    use ::trouble::TroubleKind::*;
    let says = t.signs.iter().find_map(|s| s.says.as_deref());
    let file = t.signs.iter().find_map(|s| s.sign.what.as_deref());
    match t.kind {
        Undone => file
            .map_or("Agents undo each other's changes".into(), |f| format!("Agents undo each other's changes in {f}")),
        Fruitless => "Agents write a lot, and nothing comes of it".into(),
        Circle => "Agents wait for each other".into(),
        Nothing => "An agent waits for something that will not come".into(),
        Twice => "Agents do the same work twice".into(),
        PassedOn => "Agents take the same ticket and leave it".into(),
        Spending => "An agent fails at the same thing again and again".into(),
        Invented => says.map_or("Agents follow a rule that nobody set".into(), |s| {
            format!("Agents follow a rule that nobody set: “{}”", excerpt(s, BEGINNING))
        }),
    }
}
/// Agents they answer for that get in each other's way (FAC-37). Each merge or message looks fine by
/// itself, so nobody comes across it.
fn in_the_way(v: &View) -> Result<Vec<Need>, Fault> {
    let open = <::trouble::List as Query>::run(v, ::trouble::TroublesIn { ended: false })?.items;
    let need = |t: ::trouble::TroubleOut| {
        let name = match (&t.kind, t.about.strip_prefix("ticket:")) {
            (::trouble::TroubleKind::PassedOn, Some(id)) => match v.get::<Ticket>(&id.to_owned())? {
                Some(ticket) => format!("{} agents took “{}” and left it", t.agents.len(), ticket.title),
                None => trouble_in_words(&t),
            },
            _ => trouble_in_words(&t),
        };
        let why = ::access::instead::because(v, &t.agents)?;
        Ok(Need {
            about: format!("trouble:{}", t.id),
            title: Some(name),
            place: t.place,
            kind: NeedKind::Look,
            what: with_why(
                [&why].into_iter(),
                match t.before {
                    Some(_) => "A person told them what to do, and it goes on.",
                    None if t.kind == ::trouble::TroubleKind::PassedOn => {
                        "The next one will leave it too, unless a person says what is missing."
                    }
                    None => "It goes on until a person tells them what to do.",
                },
            ),
            part_of: Some(t.about).filter(|a| a.starts_with("ticket:")).into_iter().collect(),
            said: None,
            said_by: None,
            work: 0,
            serves: None,
            holds_up: vec![],
            urgent: false,
            due: None,
            since: t.at,
            actions: vec![],
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        })
    };
    open.into_iter().map(need).collect()
}

/// The changes in which agents undo each other's work now, as far as whoever asks is told of it.
pub(crate) fn undone(v: &View) -> Result<BTreeSet<String>, Fault> {
    let open = <::trouble::List as Query>::run(v, ::trouble::TroublesIn { ended: false })?.items;
    let open = open.into_iter().filter(|t| t.kind == ::trouble::TroubleKind::Undone);
    Ok(open.flat_map(|t| t.signs).map(|s| s.sign.on).collect())
}

/// Goals they lead of which every ticket is closed. Whether a goal is reached only a person can say, and what
/// speaks against it is counted here and named on its page. Also gives the projects.
fn reached(v: &View, me: &str) -> Result<(Vec<Need>, BTreeSet<String>), Fault> {
    let mut all = Vec::new();
    let mut projects = BTreeSet::new();
    for u in tickets::outcome::unsettled(v, me, MOST)? {
        let (p, o) = (u.project, u.outcome);
        let on = |r: &[RestsOn]| o.finished.iter().filter(|f| r.contains(&f.rests_on)).count();
        let mut against = Vec::new();
        for (n, what) in [
            (o.cancelled.len(), "cancelled"),
            (on(&[RestsOn::Left]), "with something left"),
            (on(&[RestsOn::Shaken]), "built on something that was opened again"),
            (on(&[RestsOn::Unproven]), "without the evidence they need"),
            (on(&[RestsOn::Guess]), "built on a guess"),
            (on(&[RestsOn::Word]), "done only by an agent's word"),
            (u.open, "still open"),
            (o.hidden as usize, "that you cannot see"),
        ] {
            if n > 0 {
                against.push(format!("{n} {what}"));
            }
        }
        let given_up = p.state == ProjectState::Cancelled;
        let who = p.state_by.as_ref().filter(|_| p.state.over()).map(|a| v.get::<Member>(&a.member)).transpose()?;
        let wanted = u.look.as_ref().map(|l| v.get::<Member>(&l.look.by.member)).transpose()?.flatten();
        let found = u.look.as_ref().and_then(|l| l.found.clone());
        let mut what = match who.flatten() {
            _ if wanted.is_some() => {
                let who = u.look.as_ref().and_then(|l| l.look.agent.as_ref());
                let who = who.map(|a| v.get::<Member>(a)).transpose()?.flatten().map(|m| m.name);
                let who = who.unwrap_or_else(|| "The agent".into());
                let went = match u.look.as_ref().and_then(|l| l.went) {
                    Some(Went::Looking) => format!(" {who} is still looking it up."),
                    Some(Went::NotStarted) => format!(" {who} could not look it up."),
                    Some(Went::Nothing) => format!(" {who} ended without saying what it found."),
                    Some(Went::Hidden) => format!(" {who} looked it up, and read something that you cannot see."),
                    Some(Went::Found) | None => String::new(),
                };
                format!("{} said to look at it again now.{went}", wanted.map(|m| m.name).unwrap_or_default())
            }
            Some(m) if o.outdated => format!("{} said that it is reached, and tickets were closed since.", m.name),
            Some(m) if given_up => format!("{} gave it up, and no person has said so.", m.name),
            Some(m) => format!("{} marked it as done, and no person has said so.", m.name),
            None => "Every ticket of it is closed.".into(),
        };
        if !against.is_empty() {
            what.push_str(&format!(" Among them: {}.", against.join(", ")));
        }
        let to = |state: &str| action("projects.edit", json!({ "project": p.id, "state": state }));
        let yes = match given_up {
            true => Action {
                label: Some("Give it up".into()),
                then: Some("The goal is over, and it stays cancelled.".into()),
                ..to("cancelled")
            },
            false => Action {
                label: Some("It is reached".into()),
                then: Some("The goal is done, and nobody is asked about what is left of its tickets any more.".into()),
                ..to("done")
            },
        };
        let on = Action { label: Some("It goes on".into()), ..to("active") };
        let said = match (&found, &u.look) {
            (Some(text), _) => excerpt(text, BEGINNING),
            (None, Some(l)) if !l.look.what.is_empty() => excerpt(&l.look.what, BEGINNING),
            _ => excerpt(p.goal.trim(), BEGINNING),
        };
        let title = if given_up { "Give it up?" } else { "Is it reached?" };
        projects.insert(p.id.clone());
        all.push(Need {
            about: p.subject(),
            title: Some(format!("{title} {}", p.name)),
            place: p.scope(),
            kind: NeedKind::Look,
            what,
            said: Some(said).filter(|s| !s.is_empty()),
            said_by: u
                .look
                .map(|l| l.look)
                .filter(|_| found.is_some())
                .and_then(|l| Some(Author { member: l.agent?, client: None, run: l.run })),
            part_of: vec![],
            work: 0,
            serves: None,
            holds_up: vec![],
            urgent: false,
            due: None,
            since: u.since,
            actions: std::iter::once(yes).chain(p.state.over().then_some(on)).collect(),
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    Ok((all, projects))
}

/// Goals they lead on which nothing happens, though nobody said that they rest. What they are asked
/// anyway is left out, because the goal goes on once they did that.
fn stuck_goals(v: &View, me: &str, known: &[Need]) -> Result<Vec<Need>, Fault> {
    let mut all = Vec::new();
    // They have a line of their own, which says why nothing is heard of them.
    let no_model = crate::outage::quiet(v)?;
    let mut stopped = BTreeMap::<String, u32>::new();
    for (_, t) in left(v, me)? {
        *stopped.entry(t.project.unwrap_or_default()).or_default() += u32::from(t.is_ready(v.now()));
    }
    for p in v.by::<Project>("over", &(false,), None, MOST)?.items {
        if p.lead.as_deref() != Some(me) || p.state == ProjectState::Paused {
            continue;
        }
        let now = projects::movement(v, &p)?;
        if !now.silent.is_empty() && now.silent.iter().all(|a| no_model.contains(a)) {
            continue;
        }
        // Agents stopped on all that is ready, and that is a line already.
        if now.silent.is_empty() && now.ready > 0 && stopped.get(&p.id).is_some_and(|n| *n >= now.ready) {
            continue;
        }
        // One whose turn has not come waits for another, whose lead is told, or for a day.
        if !now.is_stuck() || !now.after.is_empty() {
            continue;
        }
        let is_known = |s: &String| known.iter().any(|n| n.about == *s || n.others.contains(s));
        if now.silent.is_empty() && !now.on_agents.is_empty() && now.on_agents.iter().all(is_known) {
            continue;
        }
        let said = last_words(v, &p.id, &now.silent)?;
        let late = tickets::late::needs(v, &p, me)?.map(|n| format!(" {}", by_how_much(&n))).unwrap_or_default();
        let what = if said.is_some() {
            "Those who hold its tickets wrote this hours ago, and nothing was heard from them since."
        } else if !now.silent.is_empty() {
            "Nothing was heard for hours from those who hold its tickets, and nobody else works on it."
        } else if !now.on_agents.is_empty() {
            "Its changes wait for the review of agents that do not come, and nobody works on the rest."
        } else if now.ready > 0 {
            "Nobody works on it, though tickets are ready to be taken."
        } else {
            "Nobody works on it, and no ticket is ready to be taken."
        };
        // Those who are silent keep others from taking their tickets.
        let input = json!({ "of": p.subject(), "kind": "stop", "why": "Nothing was heard for hours." });
        let free = Action {
            label: Some("Free its tickets".into()),
            then: Some(match said {
                Some(_) => "Agents give back the tickets they hold, and others can take them. What stopped the first ones may stop the next too, so read what they wrote and put that right before.".into(),
                None => "Agents give back the tickets they hold, and others can take them.".into(),
            }),
            ..action("fleet.steer", input)
        };
        all.push(Need {
            about: p.subject(),
            title: Some(format!("Stuck: {}", p.name)),
            place: p.scope(),
            kind: NeedKind::Look,
            what: format!("{what}{late}"),
            said,
            said_by: None,
            part_of: vec![],
            work: 0,
            serves: None,
            holds_up: vec![],
            urgent: false,
            due: None,
            since: now.quiet_since.unwrap_or(p.changed_at),
            actions: (!now.silent.is_empty()).then_some(free).into_iter().collect(),
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    Ok(all)
}

/// Goals that cannot be done by their target any more, for whoever was told, until they do something about
/// it or say that the target stays (PLAN-9). One that is stuck is there already, and says it too.
fn late_goals(v: &View, me: &str, known: &[Need]) -> Result<Vec<Need>, Fault> {
    let mut all = Vec::new();
    for p in v.by::<Project>("over", &(false,), None, MOST)?.items {
        if known.iter().any(|n| n.about == p.subject()) {
            continue;
        }
        let Some(n) = tickets::late::needs(v, &p, me)? else { continue };
        let keep = Action {
            then: Some("It will be late, and everyone sees that. You hear of it again only if it gets much later or its target changes.".into()),
            ..action("projects.keep_target", json!({ "project": p.id }))
        };
        all.push(Need {
            about: p.subject(),
            title: Some(format!("Late: {}", p.name)),
            place: p.scope(),
            kind: NeedKind::Look,
            what: format!("{} {}", by_how_much(&n), why_late(v, &p)?).trim().into(),
            said: None,
            said_by: None,
            part_of: vec![],
            work: 0,
            serves: None,
            holds_up: vec![],
            urgent: false,
            due: Some(n.target),
            since: n.since,
            actions: vec![keep],
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    Ok(all)
}
fn by_how_much(n: &tickets::late::NeedsThem) -> String {
    match n.late.at_least {
        1 => "It will be at least 1 day late, even if the coming weeks go well.".into(),
        d => format!("It will be at least {d} days late, even if the coming weeks go well."),
    }
}
/// The one thing that explains most, as far as they can see it.
fn why_late(v: &View, p: &Project) -> Result<String, Fault> {
    let slip = tickets::projects::slip_of(v, p)?;
    let now = projects::movement(v, p)?;
    if !now.for_you.is_empty() {
        return Ok("It waits for you.".into());
    }
    if let Some(w) = slip.waited.filter(|w| w.until.is_none()) {
        let days = v.now().saturating_sub(w.since) / tickets::dates::DAY;
        return Ok(format!("It has waited {days} days for an answer."));
    }
    Ok(match slip.grown.filter(|g| g.tickets.len() > 1) {
        Some(g) => {
            format!("It grew from {} to {} tickets after it began.", g.before, g.before as usize + g.tickets.len())
        }
        None => String::new(),
    })
}
/// Whether an open question or a change waits for whoever reads this.
pub(crate) fn waits_for_me(v: &View, subject: &str) -> Result<bool, Fault> {
    let me = &v.actor().member;
    Ok(match subject.split_once(':') {
        Some(("decision", id)) => match v.get::<Decision>(&id.to_owned())? {
            Some(d) => ::chat::holding::waits_for(v, &d)?.contains(me) && may_answer(v, &d)?,
            None => false,
        },
        Some(("pull", id)) => match id.parse().ok().map(|id| v.get::<Pull>(&id)).transpose()?.flatten() {
            Some(p) => still_to_review(v, &p)?.iter().any(|(who, _)| who == me),
            None => false,
        },
        Some(("ticket", id)) => {
            let given = v.as_system("only whether it was them who gave it", |v| ::tickets::given::of(v, id))?;
            given.is_some_and(|g| g.done && g.tells.as_ref() == Some(me))
        }
        _ => false,
    })
}

/// What those who hold tickets of a project and went silent found last, each thing once. It is often why
/// nothing moves, and then another who takes the ticket gets no further.
fn last_words(v: &View, project: &str, silent: &[String]) -> Result<Option<String>, Fault> {
    /// So many different ones are shown.
    const DIFFERENT: usize = 3;
    let mut found = BTreeMap::<String, usize>::new();
    for t in v.by::<Ticket>("project", &(project,), None, MOST)?.items {
        let t = t.at(v.now());
        let holder = t.hold.as_ref().map(|h| h.holder.clone()).filter(|h| silent.contains(h));
        let note = v.list::<Note>(&(&t.id,), None, 1)?.items.pop();
        if let Some(n) = note.filter(|n| Some(&n.author.member) == holder.as_ref()) {
            // Without a finding, how far it had come.
            let text = [&n.findings, &n.progress].into_iter().find(|s| !s.trim().is_empty());
            if let Some(text) = text {
                *found.entry(excerpt(text, BEGINNING)).or_default() += 1;
            }
        }
    }
    let mut found: Vec<_> = found.into_iter().collect();
    // What most of them say comes first.
    found.sort_by_key(|(text, n)| (std::cmp::Reverse(*n), text.clone()));
    let one = found.len() == 1;
    let lines = found.iter().take(DIFFERENT).map(|(text, _)| if one { text.clone() } else { format!("- {text}") });
    Ok(Some(lines.collect::<Vec<_>>().join("\n")).filter(|s| !s.is_empty()))
}

/// Merge queues of repositories they manage in which nothing can merge, because a check that the branch
/// asks for is run by nothing. Whoever queued a change can rarely settle that.
fn stuck_queues(v: &View) -> Result<Vec<Need>, Fault> {
    let mut all = Vec::new();
    for q in <::queue::ops::List as Query>::run(v, ::queue::ops::ListIn { repo: None })?.queues {
        let place = Scope::repo(&q.repo);
        let Some(since) = q.stuck_since else { continue };
        if v.level(&place)? < Level::Manage {
            continue;
        }
        let checks: Vec<String> = q.nobody_runs.into_iter().collect();
        all.push(Need {
            about: format!("queue:{}/{}", q.repo, q.branch),
            title: Some(format!("Nothing can merge into {} / {}", q.repo_name, q.branch)),
            place,
            kind: NeedKind::Look,
            what: format!("The branch asks for {}, and nothing runs that. What waits for it leaves the queue when its time is over.", checks.join(", ")),
            part_of: vec![],
            said: None,
            said_by: None,
            work: 0,
            serves: None,
            holds_up: vec![],
            urgent: false,
            due: None,
            since,
            actions: vec![],
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    Ok(all)
}

/// What someone wants to do with all agent work in places that they manage.
fn steering(v: &View) -> Result<Vec<Need>, Fault> {
    let open = <::fleet::steer::List as Query>::run(v, ::fleet::steer::SteeringsIn::default())?.open;
    let mut all = Vec::new();
    for x in open {
        let s = x.steering;
        for place in x.can_answer {
            let answer = |agree: bool, label: &str| {
                let input = json!({ "steering": s.id, "place": place, "agree": agree });
                Action { label: Some(label.into()), ..action("fleet.answer_steer", input) }
            };
            all.push(Need {
                about: s.subject(),
                title: Some(excerpt(&s.why, BEGINNING)),
                kind: NeedKind::Request,
                what: match s.kind {
                    SteerKind::Pause => {
                        "Someone wants to pause all agent work for something, and part of it is in a place you manage."
                    }
                    SteerKind::Stop => {
                        "Someone wants to stop all agent work for something, and part of it is in a place you manage."
                    }
                    SteerKind::Priority => {
                        "Someone wants to change the priority of agent work, and part of it is in a place you manage."
                    }
                }
                .into(),
                said: None,
                said_by: None,
                serves: None,
                work: 0,
                part_of: Some(s.of.clone())
                    .filter(|of| !of.starts_with("repo:") && !of.starts_with("agent:"))
                    .into_iter()
                    .collect(),
                own_words: false,
                same: vec![],
                others: vec![],
                alike: None,
                handed_in: None,
                holds_up: vec![s.by.member.clone()],
                urgent: s.kind != SteerKind::Priority,
                due: None,
                since: s.at,
                actions: vec![answer(true, "Agree"), answer(false, "Not here")],
                place: place.clone(),
            });
        }
    }
    Ok(all)
}

/// Proposed rules that they can agree to, and rules that nobody stands behind any more.
fn rules(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let all = <rulebook::List as Query>::run(v, rulebook::RulesIn { place: None })?;
    let mut needs = Vec::new();
    for p in all.proposed.into_iter().filter(|p| p.can_agree) {
        let input = json!({ "proposal": p.proposal.id, "version": p.proposal.version });
        let agree = Action { label: Some("Agree".into()), ..action("rules.agree", input) };
        needs.push(Need {
            about: p.proposal.subject(),
            title: Some(p.reads.title),
            place: p.proposal.place,
            kind: NeedKind::Request,
            what: "This rule was proposed. It counts only if you or someone else who can set it agrees.".into(),
            // What it asks for, so that nobody agrees to a rule that they have not read.
            part_of: vec![],
            said: Some(format!("{}\n\n{}", p.reads.says.join(" "), excerpt(&p.proposal.reason, BEGINNING))),
            said_by: None,
            work: 0,
            serves: None,
            holds_up: Some(p.proposal.by.member).into_iter().filter(|m| m != me).collect(),
            urgent: false,
            due: None,
            since: p.proposal.at,
            actions: vec![agree],
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    for r in all.rules.into_iter().filter(|r| r.to_confirm && r.can_change) {
        needs.push(Need {
            about: r.rule.subject(),
            title: Some(r.reads.title),
            what: if r.rule.last().is_some_and(|s| s.reason.is_none()) {
                "Nobody said why this rule is there. Keep it, with a reason, or end it."
            } else {
                "Nobody stands behind this rule any more. Keep it, with a reason, or end it."
            }
            .into(),
            part_of: vec![],
            said: None,
            said_by: None,
            kind: NeedKind::Request,
            work: 0,
            serves: None,
            holds_up: vec![],
            urgent: false,
            due: None,
            since: r.rule.last().map_or(0, |s| s.at),
            place: r.rule.place,
            actions: vec![],
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    Ok(needs)
}

/// Changes of direction that they can agree to, at least in part. They have to look at what each one
/// means first, so there is no button for it here.
fn directions(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let need = |o: DirectionOut| {
        let what = match (o.direction.state, o.direction.kind) {
            (DirectionState::Partly, _) => "Part of this change of direction waits for you.",
            (_, DirectionKind::NewGoal) => "Someone wants to change this goal. Nothing happens until you agree.",
            (_, DirectionKind::Stop) => "Someone wants to stop work on this goal. Nothing happens until you agree.",
            (_, DirectionKind::GoOn) => "Someone wants to take this goal up again. Nothing happens until you agree.",
        };
        Need {
            about: o.direction.subject(),
            title: Some(o.project),
            part_of: vec![format!("project:{}", o.direction.project)],
            place: o.direction.scope(),
            kind: NeedKind::Decision,
            what: if o.direction.by.member == me && o.direction.state == DirectionState::Open {
                "You began to change the direction of this goal. Nothing happens until you agree to it."
            } else {
                what
            }
            .into(),
            said: Some(excerpt(&o.direction.why, BEGINNING)),
            said_by: None,
            work: o.tickets.iter().filter(|t| t.done.is_none() && !t.ticket.category.is_closed()).count() as u64,
            holds_up: Some(o.direction.by.member).into_iter().filter(|m| m != me).collect(),
            urgent: false,
            due: None,
            serves: None,
            since: o.direction.at,
            actions: vec![],
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        }
    };
    Ok(tickets::direction::for_reader(v)?.into_iter().map(need).collect())
}

/// What someone wrote, whole unless it is very long.
fn letter(text: &str) -> String {
    if text.len() <= WHOLE_LETTER { text.to_owned() } else { excerpt(text, WHOLE_LETTER) }
}
/// How many messages of a direct conversation are shown at once.
const PARTS: usize = 5;

/// Conversations where something was said to them that they have not read. What is unread but was
/// not meant for them in particular can wait until they open Talk.
fn conversations(v: &View) -> Result<Vec<Need>, Fault> {
    let mut all = Vec::new();
    for c in ::chat::reading::to_you::<crate::objects::Product>(v)? {
        let Some((first, said)) = c.alerts.first() else { continue };
        // What was sent to them is read as a letter in several parts. Elsewhere each is a matter of its own.
        let parts = if c.direct { &c.alerts[..c.alerts.len().min(PARTS)] } else { &c.alerts[..1] };
        let last = parts.last().map_or(first, |(a, _)| a);
        let words: Vec<String> = parts.iter().map(|(_, m)| letter(&m.text)).filter(|s| !s.is_empty()).collect();
        // Only what is shown here counts as read, and not what else is new in the channel.
        let read = match c.direct {
            true => json!({ "conversation": c.conversation, "upto": last.n }),
            false => json!({ "conversation": c.conversation, "message": first.message }),
        };
        let mut actions = vec![action("chat.mark_read", read)];
        if c.can_write && first.why != Why::NotSent {
            // In a channel the answer goes under what was said.
            let to = match c.conversation.starts_with("channel:") && !c.direct {
                true => format!("thread:{}", first.message),
                false => c.conversation.clone(),
            };
            let label = Some("Answer".to_owned());
            actions.push(Action { label, ..action("chat.post", json!({ "conversation": to, "text": "" })) });
        }
        let what = match first.why {
            Why::Mention => "You were mentioned here.",
            Why::Direct => "Someone wrote to you.",
            Why::NotSent => "A message you scheduled could not be sent.",
            Why::Group => "A team or group you are in was mentioned here.",
            Why::Answer => "An agent answered you.",
            _ => "Everyone here was mentioned.",
        };
        // A person who says something to them by name waits for an answer. An agent or a program that
        // cannot go on without one asks for a decision.
        let waits = c.alerts.iter().filter(|(a, m)| matches!(a.why, Why::Mention | Why::Direct) && !m.automatic);
        let holds_up: BTreeSet<String> = waits.map(|(a, _)| a.by.clone()).collect();
        all.push(Need {
            // A thread opens at what was said.
            about: match c.conversation.starts_with("thread:") {
                true => format!("message:{}", first.message),
                false => c.conversation.clone(),
            },
            title: Some(c.name),
            place: c.place,
            kind: NeedKind::Conversation,
            what: what.into(),
            part_of: vec![],
            said: Some(words.join("\n\n")).filter(|s| !s.is_empty()),
            said_by: Some(Author { member: said.by.clone(), client: said.client.clone(), run: said.run.clone() }),
            holds_up: holds_up.into_iter().collect(),
            work: 0,
            serves: None,
            urgent: c.alerts.iter().any(|(_, m)| m.urgent),
            due: None,
            since: first.at,
            actions,
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    Ok(all)
}

/// Deployments that they can approve, with the pull requests they bring.
fn deployments(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let mut all = Vec::new();
    for d in deploy::to_approve(v)? {
        // What needs a close look is first, so that it is not what is cut off.
        let brings = deploy::detail(v, d.clone())?.brings;
        let titles: Vec<&str> = brings.iter().map(|b| b.title.as_str()).collect();
        let say = |yes: bool| json!({ "deployment": d.id, "commit": d.contents.commit, "approve": yes });
        let option = |label: &str, yes| Action { label: Some(label.into()), ..action("deployments.approve", say(yes)) };
        all.push(Need {
            about: deploy::subject(&d.id),
            title: Some(format!("{} to {}", d.name, d.target)),
            place: d.place.clone(),
            kind: NeedKind::Decision,
            what: format!("This deployment waits for someone to approve it.{}", contents(&brings)),
            part_of: vec![],
            said: Some(excerpt(&titles.join(", "), BEGINNING)).filter(|s| !s.is_empty()),
            said_by: None,
            work: 0,
            serves: None,
            holds_up: Some(d.asked_by.member.clone()).into_iter().filter(|m| !m.is_empty() && m != me).collect(),
            urgent: d.urgent,
            due: None,
            since: d.began_at.unwrap_or(d.created_at),
            actions: vec![option("Approve", true), option("Refuse", false)],
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    Ok(all)
}

/// How much a deployment brings, and what of it deserves a look first.
fn contents(brings: &[workflows::in_code::Brought]) -> String {
    let count = |n: usize| if n == 1 { "1 of them".to_owned() } else { format!("{n} of them") };
    let mut said = match brings.len() {
        0 => return String::new(),
        1 => " It brings 1 change.".to_owned(),
        n => format!(" It brings {n} changes."),
    };
    let risky = brings.iter().filter(|b| b.is_risky).count();
    let wanted = brings.iter().filter(|b| b.wanted > 0).count();
    if brings.len() == 1 {
        said += if risky > 0 { " It touches critical code." } else { "" };
        said += if wanted > 0 { " Customers wait for it." } else { "" };
        return said;
    }
    if risky > 0 {
        said += &format!(" Look closely at {}, because of critical code.", count(risky));
    }
    if wanted > 0 {
        said += &format!(" Customers wait for {}.", count(wanted));
    }
    said
}
/// Deployments to production that failed, for whoever manages the place and so can settle it.
fn failures(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let need = |f: deploy::Trouble| {
        let d = f.deployment;
        let paused = d.state == workflows::model::DeploymentState::Paused;
        let mut actions = Vec::new();
        if f.can_go_back {
            let input = json!({ "deployment": d.id, "why": "" });
            actions.push(Action {
                label: Some("Go back to the version before".into()),
                ..action("deployments.roll_back", input)
            });
        }
        if paused {
            let input = json!({ "deployment": d.id });
            actions.push(Action { label: Some("Try it again".into()), ..action("deployments.resume", input) });
        }
        Need {
            about: deploy::subject(&d.id),
            title: Some(format!("{} to {}", d.name, d.target)),
            place: d.place,
            kind: NeedKind::Failure,
            part_of: vec![],
            what: if paused {
                "This deployment failed on the way, and stays as it is until someone decides."
            } else {
                "This deployment failed, and it is not certain what runs there now."
            }
            .into(),
            said: Some(excerpt(&d.note, BEGINNING)).filter(|s| !s.is_empty()),
            said_by: None,
            work: 0,
            serves: None,
            holds_up: Some(d.asked_by.member).into_iter().filter(|m| !m.is_empty() && m != me).collect(),
            urgent: false,
            due: None,
            since: f.since,
            actions,
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        }
    };
    Ok(deploy::in_trouble(v)?.into_iter().map(need).collect())
}

/// Main branches whose checks fail, for whoever manages the repository. One for each, about the change
/// after which it began.
pub(crate) fn failing_main(v: &View) -> Result<Vec<Need>, Fault> {
    let mut found: BTreeMap<String, Vec<workflows::trouble::Trouble>> = BTreeMap::new();
    for t in v.list::<workflows::trouble::Trouble>(&(), None, MOST)?.items {
        let Some((repo, _)) = t.on.split_once('/') else { continue };
        if v.level(&Scope::repo(repo))? >= Level::Manage {
            found.entry(t.on.clone()).or_default().push(t);
        }
    }
    let mut all = Vec::new();
    for (on, mut steps) in found {
        let Some((id, branch)) = on.split_once('/') else { continue };
        let Some(repo) = v.get::<code::model::Repo>(&id.to_owned())?.filter(|r| r.default_branch == branch) else {
            continue;
        };
        steps.sort_by_key(|t| t.first_at);
        let Some(first) = steps.first() else { continue };
        let run = v.get::<workflows::model::Run>(&first.first_run)?;
        let commit = run.as_ref().and_then(|r| r.cause.event["data"]["to"].as_str());
        let by = commit.map(|c| v.by::<Pull>("landed", &(id, c), None, 1)).transpose()?;
        let by = by.and_then(|p| p.items.into_iter().next());
        let mut names: Vec<&str> = steps.iter().map(|t| t.step.as_str()).filter(|s| !s.is_empty()).collect();
        names.sort_unstable();
        names.dedup();
        let which = if names.is_empty() { String::new() } else { format!(" ({})", names.join(", ")) };
        let began = if by.is_some() { "It began when this was merged." } else { "It began with this run." };
        all.push(Need {
            about: by.as_ref().map_or_else(|| format!("run:{}", first.first_run), Pull::subject),
            title: Some(format!("The checks of {branch} in {} fail{which}", repo.name)),
            place: Scope::repo(id),
            kind: NeedKind::Failure,
            what: began.into(),
            part_of: vec![],
            said: None,
            said_by: None,
            work: 0,
            serves: None,
            holds_up: vec![],
            urgent: false,
            due: None,
            since: first.first_at,
            // Whether to take it back is not for a list: its page shows what failed, and Revert.
            actions: vec![],
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    Ok(all)
}

/// Work that waits because no machine is there to do it. For those who can attach one for everybody.
fn no_machine(v: &View) -> Result<Option<Need>, Fault> {
    if v.level(&Scope::org())? < Level::Manage || crate::sample::started(v)? {
        return Ok(None);
    }
    // The one that waits longest.
    let first = v.by::<workflows::model::StepRun>("offered", &("",), None, 1)?.items.pop();
    let Some(step) = first else { return Ok(None) };
    let said = "Commands and agents run on machines that you attach. Once one is there, this goes on by itself.";
    Ok(Some(Need {
        about: format!("run:{}", step.run),
        title: Some("Work waits for a machine, and none is attached".into()),
        place: step.place,
        kind: NeedKind::Failure,
        what: said.into(),
        part_of: vec![],
        said: None,
        said_by: None,
        work: 0,
        serves: None,
        holds_up: vec![],
        urgent: false,
        due: None,
        since: step.offered_at.unwrap_or(step.started_at.unwrap_or_default()),
        actions: vec![],
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
        handed_in: None,
    }))
}

/// Workflows they answer for that fail, unless they changed them since. What fails on a branch is said
/// with that branch.
fn failing_own(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let mut found: BTreeMap<String, workflows::trouble::Trouble> = BTreeMap::new();
    for t in v.list::<workflows::trouble::Trouble>(&(), None, MOST)?.items {
        if t.on.is_empty() && found.get(&t.workflow).is_none_or(|o| t.first_at < o.first_at) {
            found.insert(t.workflow.clone(), t);
        }
    }
    let mut all = Vec::new();
    for t in found.into_values() {
        let Some(w) = v.get::<workflows::model::Workflow>(&t.workflow)? else { continue };
        let Some(run) = v.get::<workflows::model::Run>(&t.last_run)? else { continue };
        if w.owner != me || w.status != workflows::model::Status::On || run.version != w.version {
            continue;
        }
        let steps = v.list::<workflows::model::StepRun>(&(&run.id,), None, MOST)?.items;
        let step = steps.into_iter().find(|s| s.id == t.step);
        // One that went back by itself did what it is for. What it brought is not out, and that is the news.
        let back = step.as_ref().and_then(|s| s.deployment.clone());
        let back = back.map(|d| v.get::<deploy::Deployment>(&d)).transpose()?.flatten();
        let back = back.filter(|d| d.state == workflows::model::DeploymentState::RolledBack);
        let failed = step.map(|s| s.note).unwrap_or_default();
        let (about, title, what) = match back {
            Some(d) => (
                deploy::subject(&d.id),
                format!("{} to {} went back", d.name, d.target),
                "It was not healthy, so the version before runs again. What it brought is merged, and is not out."
                    .to_owned(),
            ),
            None => (
                format!("run:{}", run.id),
                format!("The workflow “{}” fails", w.name),
                "You answer for it. This is its last run.".to_owned(),
            ),
        };
        all.push(Need {
            about,
            title: Some(title),
            place: t.place,
            kind: NeedKind::Failure,
            what,
            part_of: vec![],
            said: Some(excerpt(&failed, BEGINNING)).filter(|s| !s.is_empty()),
            said_by: None,
            work: 0,
            serves: None,
            holds_up: vec![],
            urgent: false,
            due: None,
            since: t.first_at,
            actions: vec![],
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    Ok(all)
}

/// Proposed changes to the same lines, theirs or of agents they answer for, before the first of them
/// merges. All that touch each other are one line.
fn meeting(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let everyone = v.level(&Scope::org())? >= Level::Manage;
    let mut groups: Vec<Vec<overlap::Meeting>> = Vec::new();
    for m in overlap::meeting(v, MOST)? {
        let mut mine = everyone;
        for s in &m.sides {
            mine = mine || ::access::tokens::answers_for(v, s.holder.as_deref().unwrap_or_default())?;
        }
        if !mine {
            continue;
        }
        let touch = |g: &Vec<overlap::Meeting>| {
            g.iter().any(|o| o.sides.iter().any(|s| m.sides.iter().any(|t| t.pull == s.pull)))
        };
        let (with, mut rest): (Vec<_>, Vec<_>) = groups.into_iter().partition(touch);
        rest.push(with.into_iter().flatten().chain([m]).collect());
        groups = rest;
    }
    let mut all = Vec::new();
    for g in groups {
        let pulls: BTreeMap<u64, &overlap::Meets> = g.iter().flat_map(|m| &m.sides).map(|s| (s.pull, s)).collect();
        let (Some(m), Some(first)) = (g.first(), pulls.values().next()) else { continue };
        let n = pulls.len();
        let title = if n == 2 {
            format!("Two changes touch the same lines of {}", m.path)
        } else {
            format!("{n} changes touch the same lines, such as in {}", m.path)
        };
        let mut actions = Vec::new();
        if n == 2 {
            let [a, b] = &m.sides;
            for (goes, waits) in [(a, b), (b, a)] {
                let input = json!({ "overlap": m.id, "how": "one_first", "waits": waits.side });
                if waits.holder.as_deref() == Some(me)
                    || v.level(&v.place_of(&waits.side)?.unwrap_or(Scope::org()))? >= Level::Write
                {
                    let label = Some(format!("First: {}", excerpt(&goes.title, 60)));
                    actions.push(Action { label, ..action("overlaps.settle", input) });
                }
            }
            let input = json!({ "overlap": m.id, "how": "go_on" });
            actions.push(Action { label: Some("Let both go on".into()), ..action("overlaps.settle", input) });
        } else {
            // Any other order is said on the page of each.
            let rest = &g[1..];
            let waits = |m: &overlap::Meeting| m.sides[1].side.clone();
            let also: Vec<Value> = rest.iter().map(|m| json!({ "overlap": m.id, "waits": waits(m) })).collect();
            let input = json!({ "overlap": m.id, "how": "one_first", "waits": waits(m), "also": also });
            actions.push(Action {
                label: Some("In the order they were proposed".into()),
                ..action("overlaps.settle", input)
            });
            let also: Vec<Value> = rest.iter().map(|m| json!({ "overlap": m.id })).collect();
            let input = json!({ "overlap": m.id, "how": "go_on", "also": also });
            actions.push(Action { label: Some("Let all go on".into()), ..action("overlaps.settle", input) });
        }
        all.push(Need {
            about: format!("pull:{}", first.pull),
            title: Some(title),
            place: first.place.clone(),
            kind: NeedKind::Look,
            what: if n == 2 {
                "Whichever merges second will not fit any more. Say which goes first, and whoever works on the other is told to wait for it."
            } else {
                "Once one of them merges, the others will not fit any more. Say in which order they go, here or on the page of each. Whoever works on one that waits is told."
            }
            .into(),
            part_of: vec![],
            said: None,
            said_by: None,
            work: 0,
            serves: None,
            holds_up: vec![],
            urgent: false,
            due: None,
            since: g.iter().map(|m| m.at).max().unwrap_or(m.at),
            actions,
            own_words: false,
            same: vec![],
            others: pulls.keys().skip(1).map(|p| format!("pull:{p}")).collect(),
            alike: None,
            handed_in: None,
        });
    }
    Ok(all)
}
/// Tickets with nearly the same title that are both worked on, by them or by agents they answer for.
fn twice(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let everyone = v.level(&Scope::org())? >= Level::Manage;
    let mut all = Vec::new();
    for (o, holder) in overlap::twice(v, MOST)? {
        let mut mine = everyone;
        for h in [&holder, &o.other.holder] {
            mine = mine || ::access::tokens::answers_for(v, h.as_deref().unwrap_or_default())?;
        }
        let id = |s: &str| s.trim_start_matches("ticket:").to_owned();
        let (this, other) = (v.get::<Ticket>(&id(&o.this))?, v.get::<Ticket>(&id(&o.other.subject))?);
        let Some((this, other)) = this.zip(other).filter(|_| mine) else { continue };
        let mut actions = Vec::new();
        for (stays, goes) in [(&this, &other), (&other, &this)] {
            if v.level(&goes.scope())? >= Level::Write {
                let epoch = goes.hold.as_ref().filter(|h| h.holder == me).map(|h| h.epoch);
                let input = json!({ "ticket": goes.id, "kind": "duplicate_of", "other": stays.id, "epoch": epoch });
                let label = Some(format!("Only: {}", excerpt(&stays.title, 60)));
                actions.push(Action { label, ..action("tickets.link", input) });
            }
        }
        let both = json!({ "overlap": o.id, "how": "go_on" });
        actions.push(Action { label: Some("Let both go on".into()), ..action("overlaps.settle", both) });
        all.push(Need {
            about: o.this,
            title: Some("Two tickets that are worked on seem to ask for the same".into()),
            place: this.scope(),
            kind: NeedKind::Look,
            what: "This is a guess from their titles. If it is the same, keep one, and the other is closed as its duplicate.".into(),
            part_of: vec![],
            said: None,
            said_by: None,
            work: 0,
            serves: None,
            holds_up: vec![],
            urgent: false,
            due: None,
            since: o.since,
            actions,
            own_words: false,
            same: vec![],
            others: vec![o.other.subject],
            alike: None,
            handed_in: None,
        });
    }
    Ok(all)
}
/// Tickets they work on that seem to ask for what someone else has finished meanwhile.
fn done_already(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let mut all = Vec::new();
    for t in v.by::<Ticket>("assignee", &(me, false), None, MOST)?.items {
        if !t.category.is_held() {
            continue;
        }
        let Some(o) = overlap::done_twin(v, &t.id)? else { continue };
        let duplicate = json!({ "ticket": t.id, "kind": "duplicate_of", "other": o.other.subject.trim_start_matches("ticket:"), "epoch": t.hold.as_ref().map(|h| h.epoch) });
        let go_on = json!({ "overlap": o.id, "how": "go_on" });
        all.push(Need {
            about: format!("ticket:{}", t.id),
            place: t.scope(),
            title: Some(t.title),
            kind: NeedKind::Look,
            what: "Something that seems to be the same has been finished meanwhile. Look at it before you go on."
                .into(),
            part_of: vec![],
            said: None,
            said_by: None,
            work: 0,
            serves: None,
            holds_up: vec![],
            urgent: false,
            due: None,
            since: t.updated_at,
            actions: vec![
                Action { label: Some("It is the same, so close this".into()), ..action("tickets.link", duplicate) },
                Action { label: Some("It is not the same".into()), ..action("overlaps.settle", go_on) },
            ],
            own_words: false,
            same: vec![],
            others: vec![o.other.subject],
            alike: None,
            handed_in: None,
        });
    }
    Ok(all)
}

/// Work of agents they answer for that nobody asked for, or that is for something that is over or was
/// changed. It goes on until someone says what is to become of it.
fn astray(v: &View, me: &str, teams: &[String], known: &BTreeSet<String>) -> Result<Vec<Need>, Fault> {
    let mut all = Vec::new();
    let mut astray = ::find::wish::astray(v, Some((me, teams)))?;
    // Changes that undo each other are there as one line already, which leads to each of them.
    let undone = undone(v)?;
    // An agent that was told while it works goes by what is asked for now. Nobody has to do anything about that.
    astray.retain(|w| !w.told && !known.contains(&w.about) && !undone.contains(&w.about));
    // Someone is taking it back already. It is here again if they give that up.
    let mut going_back = BTreeSet::new();
    for w in astray.iter().filter(|w| w.merged) {
        let Some(id) = w.about.strip_prefix("pull:").and_then(|id| id.parse::<u64>().ok()) else { continue };
        if v.by::<Pull>("reverts", &(id,), None, MOST)?.items.iter().any(|r| !r.state.is_finished()) {
            going_back.insert(w.about.clone());
        }
    }
    astray.retain(|w| !going_back.contains(&w.about));
    // An agent that does this does it again. What it merged is one line, with the newest of it.
    let mut merged = BTreeMap::<String, usize>::new();
    for w in astray.iter().filter(|w| w.merged) {
        *merged.entry(w.by.clone()).or_default() += 1;
    }
    for w in astray {
        let more = if w.merged { merged.remove(&w.by) } else { Some(1) };
        let Some(more) = more.map(|n| n - 1) else { continue };
        let what = match more {
            0 => w.what,
            n => format!("{} The same goes for {n} more of this agent's changes.", w.what),
        };
        let id = w.about.split_once(':').map_or("", |(_, id)| id);
        // Only a person who may change things there can say so.
        let Some(place) = v.place_of(&w.about)? else { continue };
        let mut actions = Vec::new();
        if v.level(&place)? >= Level::Write {
            actions.push(action("wish.want", json!({ "of": w.about })));
            let stop = match w.about.split(':').next() {
                Some("run") => Some(action("runs.cancel", json!({ "run": id }))),
                Some("pull") => id.parse::<u64>().ok().map(|id| match w.merged {
                    false => action("pulls.close", json!({ "pull": id })),
                    true => Action {
                        label: Some("Take it back".into()),
                        then: Some(
                            "This opens a pull request that takes back what it did, and nothing that came after it."
                                .into(),
                        ),
                        ..action("pulls.revert", json!({ "pull": id, "reason": "Nobody asked for this work." }))
                    },
                }),
                // Cancelling a ticket needs a reason, which its page asks for.
                _ => None,
            };
            actions.extend(stop);
        }
        all.push(Need {
            about: w.about,
            title: Some(w.title),
            place,
            kind: NeedKind::Request,
            what,
            said: None,
            said_by: None,
            part_of: vec![],
            work: 0,
            serves: None,
            holds_up: vec![],
            urgent: false,
            due: None,
            since: w.since,
            actions,
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    Ok(all)
}

/// Open tickets among these.
fn open(v: &View, ids: impl IntoIterator<Item = String>) -> Result<Vec<Ticket>, Fault> {
    let mut all = Vec::new();
    for id in ids {
        all.extend(v.get::<Ticket>(&id)?.filter(|t| !t.category.is_closed()));
    }
    Ok(all)
}

/// All that it is for was stopped with its goal, so nobody has to look at it now.
pub(crate) fn is_stopped(v: &View, p: &Pull) -> Result<bool, Fault> {
    for t in &p.closes {
        if !tickets::direction::is_stopped(v, t)? {
            return Ok(false);
        }
    }
    Ok(!p.closes.is_empty())
}
/// Reviews that were asked of them, or of a team they are in, and that they have not given since.
fn reviews(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let mut all = Vec::new();
    for w in ::pulls::ops::waiting_for(v, me)? {
        let p = w.pull;
        if is_stopped(v, &p)? {
            continue;
        }
        let shown = crate::sent_back::shown(v, &p, me)?;
        let mut teams = v.teams_of(me)?.into_iter().map(Subject::Team);
        let asked = if w.by_name {
            Some(Subject::Member(me.into()))
        } else {
            teams.find(|t| p.reviewers.iter().any(|a| a.who == *t))
        };
        let back = asked.as_ref().map(|a| crate::inbox::taken_back(v, &p, a)).transpose()?.flatten();
        let with = match &asked {
            Some(a) if back.is_some() && shown.is_none() => crate::inbox::taken_back_with(v, &p, a)?,
            _ => vec![],
        };
        let what = match ::pulls::returned::before(v, &p, me)? {
            // That something is still missing says more than that it has changed.
            Some(b) if shown.as_ref().is_none_or(|s| !s.1) => crate::sent_back::came(&b),
            _ => match shown {
                Some((said, _)) => said,
                None if back.is_some() => back.unwrap_or_default().into(),
                None if w.by_name => "You were asked to review this pull request.".into(),
                None => "Your team was asked to review this pull request.".into(),
            },
        };
        let original = p.reverts.map(|r| v.get::<Pull>(&r)).transpose()?.flatten().map(|o| o.author.member);
        let work = open(v, p.closes.clone())?.len() as u64;
        let handed_in = at_end(v, &p)?.0;
        all.push(Need {
            serves: None,
            about: p.subject(),
            place: p.scope(),
            kind: NeedKind::Review,
            what,
            part_of: part_of(v, &p.closes)?,
            // Why it has to go is what there is to decide about.
            said: back.map(|_| in_a_line(&p.description)).filter(|s| !s.is_empty()),
            said_by: back.map(|_| p.author.clone()),
            holds_up: vec![p.author.member],
            work,
            urgent: false,
            due: None,
            since: w.since,
            // Nobody should approve what they have not looked at. What only takes back is known without that, and is
            // one decision for all that goes for the same reason.
            actions: if with.len() > 1 {
                vec![action("pulls.approve", json!({ "pull": p.id, "head": p.head }))]
            } else {
                vec![]
            },
            own_words: false,
            same: vec![],
            others: vec![],
            alike: with.first().filter(|_| with.len() > 1).map(|first| AskedAlike {
                key: format!("{TAKEN_BACK}{}", first.id),
                workflow: None,
                tickets: false,
                maker: original,
                after: p
                    .after
                    .iter()
                    .filter(|a| with.iter().any(|q| q.id == **a))
                    .map(|a| format!("pull:{a}"))
                    .collect(),
            }),
            handed_in,
            title: Some(p.title),
        });
    }
    // Those that were answered are left out. One alone is a question like any other.
    let of = |n: &Need| n.alike.as_ref().filter(|a| a.key.starts_with(TAKEN_BACK)).map(|a| a.key.clone());
    let waits: BTreeSet<String> = all.iter().map(|n| n.about.clone()).collect();
    let mut left = BTreeMap::<String, usize>::new();
    for key in all.iter().filter_map(of) {
        *left.entry(key).or_default() += 1;
    }
    for n in &mut all {
        let Some(count) = of(n).and_then(|key| left.get(&key).copied()) else { continue };
        if count > 1 {
            let mine = n.alike.as_ref().is_some_and(|a| a.maker.as_deref() == Some(me));
            n.what = crate::inbox::several_taken_back(count, if mine { "you" } else { "your agent" });
            n.alike.iter_mut().for_each(|a| a.after.retain(|x| waits.contains(x)));
        } else {
            n.alike = None;
            n.actions = vec![];
        }
    }
    Ok(all)
}

/// What the agent that made a change said at the end, if anything is left or guessed, and whether there is more that
/// they cannot see.
fn at_end(v: &View, p: &Pull) -> Result<(Option<HandedIn>, bool), Fault> {
    let end = ::pulls::doubts::at_end(v, p, &::pulls::doubts::all(v, p.id)?)?;
    let (left, assumed) = (end.left, end.assumed);
    let (made, changed, evidence) = (vec![], vec![], false);
    let all = HandedIn { made, evidence, left, assumed, changed, asked: None, first: false };
    Ok((Some(all).filter(|a| !a.left.is_empty() || !a.assumed.is_empty()), end.hidden))
}
/// Why a change waits for a person whom nobody asked.
enum Alone {
    /// A person has to look at it first.
    Look,
    /// A check failed that no rule asks for.
    Failed(Merges),
    /// Nothing is missing. How its evidence stands.
    Merge(Merges, String),
}
/// What agents made that these people answer for and that waits for a person whom nobody asked, such as a change that
/// makes a check weaker. Whoever answers for the agent is the one to look, or to find someone.
fn alone(v: &View, me: &str, teams: &[String]) -> Result<Vec<(Pull, Alone)>, Fault> {
    let mut all = Vec::new();
    for (kind, id) in [("member", me)].into_iter().chain(teams.iter().map(|t| ("team", t.as_str()))) {
        for agent in v.by::<Member>("sponsor", &(kind, id), None, usize::MAX)?.items {
            for p in v.by::<Pull>("author", &(&agent.id, false), None, MOST)?.items {
                if p.state != State::Open || p.needs_work || v.level(&p.scope())? < Level::Write || is_stopped(v, &p)? {
                    continue;
                }
                if crate::left_over::of(v, &p)?.is_some() {
                    continue;
                }
                let now = standing(v, &p, &Asking::default())?;
                let how = if now.needs_queue { Merges::ThroughQueue } else { Merges::AtOnce };
                let for_a_person = now.items.iter().any(|i| matches!(i.waits, Waits::Writer | Waits::Reviewers));
                let why = if for_a_person && !is_asked(v, &p)? {
                    Alone::Look
                } else if now.items.is_empty() && !now.failing.is_empty() && left_alone(v, &p)? {
                    Alone::Failed(how)
                } else if now.items.is_empty() && p.auto.is_none() && left_alone(v, &p)? {
                    let stands = crate::pulls::stands(v, &p)?;
                    Alone::Merge(how, now.verdict(&p, stands.as_ref()))
                } else {
                    continue;
                };
                all.push((p, why));
            }
        }
    }
    Ok(all)
}
/// The same for the list of what waits for someone.
pub fn unasked(v: &View) -> Result<Vec<Unasked>, Fault> {
    let me = &v.actor().member;
    let teams = v.teams_of(me)?;
    let late = agents_late(v, me, &teams)?.into_iter().map(|(_, pull)| Unasked { pull, merges: None });
    let all = alone(v, me, &teams)?.into_iter().map(|(pull, why)| match why {
        Alone::Look => Unasked { pull, merges: None },
        Alone::Failed(how) | Alone::Merge(how, _) => Unasked { pull, merges: Some(how) },
    });
    Ok(all.chain(late).collect())
}
fn nobody_asked(v: &View, me: &str, teams: &[String]) -> Result<Vec<Need>, Fault> {
    let mut all = Vec::new();
    for (p, why) in alone(v, me, teams)? {
        let (said, hidden) = at_end(v, &p)?;
        let what = match why {
            Alone::Look => "A person has to look at this before it can merge, and nobody was asked.".into(),
            Alone::Failed(_) => {
                "A check failed, and no rule asks for it. A person decides whether it merges all the same.".into()
            }
            Alone::Merge(_, stands) => {
                let short = match &said {
                    Some(h) if !h.left.is_empty() => {
                        "No rule holds it back, but its agent says that something is left."
                    }
                    Some(_) => "No rule holds it back, but it rests on a guess.",
                    None if hidden => {
                        "No rule holds it back, but its agent left or guessed something that you cannot see."
                    }
                    None => &stands,
                };
                format!("{short} It merges once a person merges it.")
            }
        };
        all.push(Need {
            about: p.subject(),
            place: p.scope(),
            kind: NeedKind::Review,
            what,
            part_of: part_of(v, &p.closes)?,
            said: None,
            said_by: None,
            work: open(v, p.closes)?.len() as u64,
            holds_up: vec![p.author.member],
            serves: None,
            urgent: false,
            due: None,
            since: p.updated_at,
            // Nobody should accept what they have not looked at.
            actions: vec![],
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: said,
            title: Some(p.title),
        });
    }
    Ok(all)
}

/// Changes of their agents that only other agents were asked to review, who have not come, and since when. The oldest
/// first.
fn agents_late(v: &View, me: &str, teams: &[String]) -> Result<Vec<(u64, Pull)>, Fault> {
    let mut late = Vec::new();
    for (kind, id) in [("member", me)].into_iter().chain(teams.iter().map(|t| ("team", t.as_str()))) {
        for agent in v.by::<Member>("sponsor", &(kind, id), None, usize::MAX)?.items {
            for p in v.by::<Pull>("author", &(&agent.id, false), None, MOST)?.items {
                if is_stopped(v, &p)? || crate::left_over::of(v, &p)?.is_some() {
                    continue;
                }
                let waits = by_agents::waits(v, &p)?.filter(|w| w.is_late(v.now()));
                if let Some(w) = waits.filter(|_| v.level(&p.scope()).is_ok_and(|l| l >= Level::Write)) {
                    late.push((w.since, p));
                }
            }
        }
    }
    late.sort_by_key(|(since, p)| (*since, p.id));
    Ok(late)
}
/// The same agents often leave many of them, so all of them are one line.
fn late_reviews(v: &View, me: &str, teams: &[String]) -> Result<Vec<Need>, Fault> {
    let late = agents_late(v, me, teams)?;
    let Some((since, first)) = late.first() else { return Ok(vec![]) };
    let (title, kind, what) = match late.len() {
        1 => (
            first.title.clone(),
            NeedKind::Review,
            "An agent was asked hours ago to review this, and has not. Review it yourself, or ask someone else.",
        ),
        n => (
            format!("{n} changes wait for agents that have not reviewed them"),
            NeedKind::Request,
            "The agents were asked hours ago. Review these yourself, or ask someone else.",
        ),
    };
    let tickets: Vec<String> = late.iter().flat_map(|(_, p)| p.closes.clone()).collect();
    let part_of = if late.len() == 1 { part_of(v, &tickets)? } else { vec![] };
    let authors: BTreeSet<&String> = late.iter().map(|(_, p)| &p.author.member).collect();
    Ok(vec![Need {
        about: first.subject(),
        title: Some(title),
        place: first.scope(),
        kind,
        what: what.into(),
        said: None,
        said_by: None,
        part_of,
        work: open(v, tickets)?.len() as u64,
        serves: None,
        holds_up: authors.into_iter().cloned().collect(),
        urgent: false,
        due: None,
        since: *since,
        // Nobody should accept what they have not looked at.
        actions: vec![],
        own_words: false,
        same: vec![],
        others: late[1..].iter().map(|(_, p)| p.subject()).collect(),
        alike: None,
        handed_in: None,
    }])
}

/// Whether someone was asked whose word would do: a person, a team, or an agent whose approval counts.
fn is_asked(v: &View, p: &Pull) -> Result<bool, Fault> {
    for a in &p.reviewers {
        match &a.who {
            Subject::Member(m) if v.get::<Member>(m)?.is_some_and(|m| m.is_agent()) => {}
            _ => return Ok(true),
        }
    }
    Ok(!p.owners_asked.is_empty() || by_agents::waits(v, p)?.is_some())
}

/// If the agent that opened it does not go on with it by itself: its run is over, or nothing was heard
/// for an hour of one that works elsewhere.
fn left_alone(v: &View, p: &Pull) -> Result<bool, Fault> {
    const LEFT: u64 = 3_600_000;
    let run = match &p.author.run {
        Some(r) => v.get::<Run>(r)?,
        None => None,
    };
    Ok(run.map_or(v.now().saturating_sub(p.updated_at) >= LEFT, |r| r.state.is_final()))
}

/// Somebody approved it as it is now, and it does not merge by itself. One that never needed anybody
/// is not news to whoever just opened it.
fn approved(v: &View, p: &Pull) -> Result<Option<&'static str>, Fault> {
    if p.state != State::Open || p.auto.is_some() || v.level(&p.scope())? < Level::Write {
        return Ok(None);
    }
    let all = ::pulls::count::reviews(v, p.id)?;
    if !all.iter().any(|r| r.verdict == Verdict::Approve && r.head == p.head) {
        return Ok(None);
    }
    let now = standing(v, p, &Asking::default())?;
    Ok(match (now.items.is_empty(), now.failing.is_empty()) {
        (false, _) => None,
        (true, true) => Some("It was approved, and nothing is missing any more. Merge it."),
        (true, false) => {
            Some("It was approved, but a check failed that no rule asks for. Repair it, or merge it all the same.")
        }
    })
}

/// An agent proposed a change, and its evidence would not convince whoever reviews it. It learns that
/// before they do. People see it on the page of the pull request.
fn unshown(v: &View, me: &str, p: &Pull) -> Result<Option<String>, Fault> {
    if p.state != State::Open || !v.get::<Member>(&me.to_owned())?.is_some_and(|m| m.is_agent()) {
        return Ok(None);
    }
    let Some(s) = ::evidence::position::of(v, &p.subject())? else { return Ok(None) };
    let of = |n: u32| if s.claims == 1 { "Its claim".to_owned() } else { format!("{n} of its {} claims", s.claims) };
    let has = |n: u32| if n == 1 { "has" } else { "have" };
    Ok(if s.claims + s.claims_not_shown == 0 {
        Some("This change does not say what should hold afterwards. Add a claim with evidence.add_claim, and link the check that shows it, before someone reviews it.".into())
    } else if s.asserted > 0 {
        let (n, has) = (of(s.asserted), has(s.asserted));
        Some(format!(
            "{n} {has} nothing that shows it on this version. Link a check that does with evidence.link (evidence.view lists the tests of your change), or say why there is none with evidence.not_shown, before someone reviews it."
        ))
    } else if s.idle > 0 {
        Some(format!(
            "{} by tests that pass without the change too, so they show nothing about it. Link a test that fails without it.",
            match s.claims {
                1 => "Its claim is supported only".to_owned(),
                _ => format!("{} supported only", of(s.idle) + if s.idle == 1 { " is" } else { " are" }),
            }
        ))
    } else {
        None
    })
}

fn own(v: &View, me: &str, p: Pull) -> Result<Need, Fault> {
    let next = p.waits_for.as_ref().filter(|w| w.waits == Waits::Author);
    // What it is, and not only that there is something.
    let what = match (&p.left_queue, next) {
        (Some(l), _) => format!("The merge queue took it out. {}", l.reason),
        (None, Some(w)) => w.text.clone(),
        (None, None) => "This pull request cannot merge until you do something.".into(),
    };
    // With the commits that left. New ones have to be looked at first.
    // Something else that it needs would take it out again.
    let only = next.is_some_and(|w| w.more == 0);
    let again = p.left_queue.as_ref().filter(|l| l.head == p.head && only);
    let again = again.map(|l| action("queue.add", json!({ "pull": p.id, "head": l.head })));
    Ok(Need {
        about: p.subject(),
        place: p.scope(),
        kind: NeedKind::Change,
        what,
        part_of: part_of(v, &p.closes)?,
        said: None,
        said_by: None,
        work: open(v, p.closes)?.len() as u64,
        serves: None,
        holds_up: p.asked_by.into_iter().filter(|m| m != me).collect(),
        urgent: false,
        due: None,
        since: p.updated_at,
        actions: again.into_iter().collect(),
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
        handed_in: None,
        title: Some(p.title),
    })
}

/// Nothing if they can do nothing about it now.
fn ticket(v: &View, me: &str, t: Ticket) -> Result<Option<Need>, Fault> {
    let is_mine = t.hold.as_ref().is_some_and(|h| h.holder == me && h.until.is_none_or(|u| u > v.now()));
    let epoch = t.hold.as_ref().map(|h| h.epoch);
    let (what, next) = match t.category {
        Category::InProgress if is_mine => {
            ("You are working on this ticket.", action("tickets.finish", json!({ "ticket": t.id, "epoch": epoch })))
        }
        Category::NotStarted if t.is_ready(v.now()) => (
            "This ticket is assigned to you, and nothing holds it up.",
            action("tickets.claim", json!({ "ticket": t.id })),
        ),
        _ => return Ok(None),
    };
    // What is pushed and proposed to nobody waits for its author, who may think that it does not.
    let pushed = if is_mine { tickets::overlap::pushed(v, &t.subject())? } else { vec![] };
    let (what, next) = match pushed.into_iter().find(|b| b.by.member == me) {
        Some(b) => (
            "You pushed a branch for this ticket, and nobody has been asked to look at it yet.",
            Action {
                label: Some("Open pull request".into()),
                ..action(
                    "pulls.create",
                    json!({ "repo": b.repo, "branch": b.branch, "title": t.title, "closes": [t.id] }),
                )
            },
        ),
        None => (what, next),
    };
    let after = v.by::<Block>("blocker", &(&t.id,), None, MOST)?.items;
    let after = open(v, after.into_iter().map(|b| b.blocked))?;
    let waiting: BTreeSet<String> = after.iter().filter_map(|t| t.assignee.clone()).filter(|m| m != me).collect();
    let is_due = match &t.due {
        Some(day) => dates::parse(day)? <= dates::of(v.now()),
        None => false,
    };
    let goal = goal(&part_of(v, std::slice::from_ref(&t.id))?);
    Ok(Some(Need {
        about: format!("ticket:{}", t.id),
        place: t.scope(),
        kind: NeedKind::Ticket,
        what: what.into(),
        part_of: goal.into_iter().collect(),
        said: None,
        said_by: None,
        holds_up: waiting.into_iter().collect(),
        work: after.len() as u64,
        serves: None,
        urgent: t.priority == 0 || is_due,
        since: t.updated_at,
        due: t.due,
        actions: vec![next],
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
        handed_in: None,
        title: Some(t.title),
    }))
}

/// What each of these agents is doing. The questions are read once for all of them.
fn doing(v: &View, agents: Vec<String>) -> Result<Vec<AgentNow>, Fault> {
    if agents.is_empty() {
        return Ok(vec![]);
    }
    let mut asked: BTreeMap<String, Vec<Decision>> = BTreeMap::new();
    for d in v.by::<Decision>("state", &(false,), None, QUESTIONS)?.items {
        let d = d.at(v.now());
        if d.state == Outcome::Open {
            asked.entry(d.asked_by.member.clone()).or_default().push(d);
        }
    }
    let now = |agent: String| Ok(AgentNow { work: one(v, &agent, asked.remove(&agent).unwrap_or_default())?, agent });
    agents.into_iter().map(now).collect()
}
/// The agents that have nothing left to do, those at work, and those that are paused, by name.
pub(crate) fn idle(v: &View) -> Result<AgentsNow, Fault> {
    let mut all = AgentsNow { idle: vec![], busy: vec![], silent: vec![], paused: vec![] };
    for a in doing(v, ::access::members::agents(v)?)? {
        let m = v.as_system("these are the agents that whoever asks may know of", |v| v.get::<Member>(&a.agent))?;
        let Some(m) = m else { continue };
        if v.is_paused(&m)? {
            all.paused.push(m);
        } else {
            let goes: Vec<&AgentWork> = a.work.iter().filter(|w| !w.rests).collect();
            let part = match () {
                () if goes.is_empty() => &mut all.idle,
                () if goes.iter().all(|w| w.what == RAN_OUT) => &mut all.silent,
                () => &mut all.busy,
            };
            part.push(m);
        }
    }
    for part in [&mut all.idle, &mut all.busy, &mut all.silent, &mut all.paused] {
        part.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
    }
    Ok(all)
}
/// The services that an agent run by Plumbline can use, by their short names.
pub(crate) fn uses(v: &View, agent: &str) -> Result<Vec<String>, Fault> {
    let a = v.get::<agents::ops::Agent>(&agent.to_owned())?;
    let tools = a.map(|a| a.definition.tools).unwrap_or_default();
    Ok(tools.iter().filter_map(|t| t.strip_prefix('@')?.split('.').next()).map(str::to_owned).collect())
}
/// Whether an agent that goes on by itself can take another ticket: nothing is under way, and not much of it
/// waits for an answer. A question that nobody answers at night does not end its work.
pub(crate) fn takes_more(v: &View, agent: &str) -> Result<bool, Fault> {
    /// Answers that come late would otherwise all begin at the same time.
    const ASKED: usize = 3;
    let now = doing(v, vec![agent.to_owned()])?;
    let work: Vec<&AgentWork> = now.iter().flat_map(|a| &a.work).filter(|w| !w.rests).collect();
    let is_question = |w: &&AgentWork| w.asked.as_ref().is_some_and(|a| a.starts_with("decision:"));
    Ok(work.iter().all(is_question) && work.len() < ASKED)
}
/// Its open pull requests and the tickets it holds, and which of those tickets the pull requests are for.
pub(crate) const HANDED_IN: &str = "It says that this is done, and a person has to look.";
pub(crate) const RAN_OUT: &str = "It had this ticket, and nothing was heard from it since. Others can take it.";
pub(crate) const PAUSED: &str = "Its work on this is paused, and it keeps the ticket.";
pub(crate) fn held(v: &View, agent: &str) -> Result<(Vec<AgentWork>, BTreeSet<String>), Fault> {
    let mut all = Vec::new();
    let mut covered = BTreeSet::new();
    for p in v.by::<Pull>("author", &(agent, false), None, MOST)?.items {
        let waits_for: Vec<String> = still_to_review(v, &p)?.into_iter().map(|(who, _)| who).collect();
        let (what, stuck) = match p.state {
            State::Draft => ("Its pull request is a draft.", false),
            State::Queued => ("Its pull request is in the merge queue.", false),
            _ if p.needs_work => ("Its pull request needs changes before it can merge.", true),
            _ if !waits_for.is_empty() => ("Its pull request waits for a review.", false),
            _ => ("Its pull request is open.", false),
        };
        let part_of = part_of(v, &p.closes)?;
        covered.extend(p.closes.iter().map(|t| format!("ticket:{t}")));
        all.push(AgentWork {
            waits_for: if stuck || p.state != State::Open { vec![] } else { waits_for },
            goal: goal(&part_of),
            rests: !stuck && p.state != State::Draft,
            ..work(p.subject(), Some(p.title), what, stuck, p.updated_at)
        });
    }
    let holds = v.by::<Ticket>("holder", &(agent,), None, MOST)?.items;
    let (ran_out, holds): (Vec<Ticket>, Vec<Ticket>) = holds.into_iter().partition(|t| t.has_expired(v.now()));
    let mut had = had(v, agent, ran_out, &holds)?;
    // Its pull request says where that one stands.
    had.retain(|w| !covered.contains(&w.about));
    all.extend(had);
    for t in holds {
        let what = match t.hold.as_ref().is_some_and(|h| h.paused.is_some()) {
            true => PAUSED,
            false => "It is working on this ticket.",
        };
        let goal = goal(&part_of(v, std::slice::from_ref(&t.id))?);
        let note = v.list::<Note>(&(&t.id,), None, 1)?.items.pop();
        let noted = note.map(|n| n.findings).filter(|x| !x.trim().is_empty());
        let quiet_since = tickets::standing::quiet_since(v, &t)?;
        let what =
            if quiet_since.is_some() { "It holds this ticket, and nothing was heard from it since." } else { what };
        let handed_in = ::tickets::given::is_handed_in(v, &t)?;
        let given = v.as_system("only whoever is asked to look", |v| ::tickets::given::of(v, &t.id))?;
        let waits_for = given.filter(|_| handed_in).and_then(|g| g.tells).into_iter().collect();
        let what = if handed_in { HANDED_IN } else { what };
        let ticket = work(format!("ticket:{}", t.id), Some(t.title), what, false, t.updated_at);
        let noted = noted.map(|x| excerpt(&x, BEGINNING));
        all.push(AgentWork { goal, quiet_since, waits_for, noted, rests: handed_in, ..ticket });
    }
    Ok((all, covered))
}
/// The tickets that an agent had until the hold ran out, if it gave no sign of life since. One that works
/// elsewhere may have ended there without a word, and would look as if it were free for the next ticket.
fn had(v: &View, agent: &str, ran_out: Vec<Ticket>, holds: &[Ticket]) -> Result<Vec<AgentWork>, Fault> {
    /// After that it is old, and nobody asks where it went.
    const ASKED: u64 = 7 * 24 * 60 * 60 * 1000;
    let now = v.now();
    let mut all = v.by::<Ticket>(HAD, &(agent,), None, MOST)?.items;
    // It counts at once, before anything has written it down.
    all.extend(ran_out.into_iter().map(|t| t.at(now)));
    let all: Vec<(Ticket, Had)> = all
        .into_iter()
        .filter_map(|t| t.stopped().cloned().map(|h| (t, h)))
        .filter(|(_, h)| now < h.ended.saturating_add(ASKED))
        .collect();
    // What Plumbline runs is watched by itself.
    if all.is_empty() || v.is_taken::<agents::ops::Agent>(&agent.to_owned())? {
        return Ok(vec![]);
    }
    let here =
        v.as_system("when an agent connected is for all who can see it", |v| v.get::<Here>(&agent.to_owned()))?;
    let held = holds.iter().filter_map(|t| t.hold.as_ref()).map(|h| match (h.until, h.length) {
        (Some(until), Some(length)) => until.saturating_sub(length),
        _ => now,
    });
    let closed = v.by::<Ticket>("assignee", &(agent, true), None, 1)?.items.into_iter().filter_map(|t| t.closed_at);
    let heard = here.map(|h| h.at).into_iter().chain(heard_from(v, agent)?).chain(held).chain(closed);
    let heard = heard.chain(all.iter().map(|(_, h)| h.heard)).max().unwrap_or_default();
    // What it said there later was still about this, and not a sign that it does something else.
    const MEANWHILE: u64 = 10 * 60 * 1000;
    let mut out = Vec::new();
    for (t, h) in all {
        let said = said_on(v, agent, &t.id)?.map_or(0, |at| at.saturating_add(MEANWHILE));
        if heard > h.ended.max(said) {
            continue;
        }
        let note = v.list::<Note>(&(&t.id,), None, 1)?.items.pop().filter(|n| n.author.member == agent);
        let noted = note.map(|n| n.findings).filter(|x| !x.trim().is_empty()).map(|x| excerpt(&x, BEGINNING));
        let goal = goal(&part_of(v, std::slice::from_ref(&t.id))?);
        let quiet_since = Some(heard).filter(|at| at.saturating_add(rules::plan::SILENT) <= now);
        let ticket = work(t.subject(), Some(t.title), RAN_OUT, false, heard);
        out.push(AgentWork { goal, quiet_since, noted, ..ticket });
    }
    Ok(out)
}
/// When it wrote in the discussion of a ticket, if it wrote nowhere else since.
pub(crate) fn said_on(v: &View, agent: &str, ticket: &str) -> Result<Option<u64>, Fault> {
    let last = v.by::<Message>("by", &(agent,), None, 1)?.items.pop();
    Ok(last.filter(|m| m.conversation.strip_prefix("ticket:") == Some(ticket)).map(|m| m.at))
}
/// When something this agent did last shows, whatever it was for: a pull request that it opened or
/// that merged, or a message.
pub(crate) fn heard_from(v: &View, agent: &str) -> Result<Option<u64>, Fault> {
    let mut at = Vec::new();
    for ended in [false, true] {
        let latest = v.by::<Pull>("author", &(agent, ended), None, LATEST)?.items;
        at.extend(latest.into_iter().flat_map(|p| [Some(p.created_at), p.landed.map(|l| l.at)]).flatten());
    }
    at.extend(v.by::<Message>("by", &(agent,), None, 1)?.items.into_iter().map(|m| m.at));
    Ok(at.into_iter().max())
}
fn one(v: &View, agent: &str, asked: Vec<Decision>) -> Result<Vec<AgentWork>, Fault> {
    let (mut all, covered) = held(v, agent)?;
    // What it does for a ticket is shown once, at the step it has come to.
    all.retain(|w| !covered.contains(&w.about));
    // Which line each run is on, for the questions it asked.
    let mut line_of = BTreeMap::new();
    for r in agents::flow::at_work(v, agent)? {
        let subject = format!("run:{}", r.run);
        // What a run made and its agent holds is the same work as the run, such as a ticket for a bug that
        // someone reported in a message.
        let made = made_in(v, &all, &r.run)?;
        let known = all.iter_mut().find(|w| r.about.as_ref() == Some(&w.about) || made.as_ref() == Some(&w.about));
        match known {
            Some(w) => {
                line_of.insert(r.run.clone(), w.about.clone());
                w.at = r.at.clone();
                w.plan = plan(&r);
                w.rests = false;
                // A run is watched by itself.
                if w.quiet_since.take().is_some() {
                    w.what = "It is working on this ticket.".into();
                }
                if r.no_model {
                    (w.what, w.stuck) = (NO_MODEL.into(), true);
                }
                if r.blocked {
                    (w.what, w.stuck) = (ONCE.into(), true);
                }
                holds::say(v, agent, &r, w)?;
            }
            None => {
                let what = match () {
                    () if r.no_model => NO_MODEL,
                    () if r.blocked => ONCE,
                    () => "It is working on this.",
                };
                // Which of many, such as the change that a reviewer looks at.
                let of = match &r.about {
                    Some(about) if about.starts_with("ticket:") || about.starts_with("pull:") => {
                        crate::inbox::title(v, about)?
                    }
                    _ => None,
                };
                let of = of.filter(|of| !r.name.contains(of.as_str()));
                let name = of.map_or(r.name.clone(), |of| format!("{}: {of}", r.name));
                let mut w = AgentWork {
                    at: r.at.clone(),
                    plan: plan(&r),
                    ..work(subject.clone(), Some(name), what, r.blocked || r.no_model, r.since)
                };
                holds::say(v, agent, &r, &mut w)?;
                all.push(w);
                line_of.insert(r.run, subject);
            }
        }
    }
    for d in asked {
        const WAITS: &str = "It asked a question and waits for the answer.";
        let run = d.run.as_ref().and_then(|r| line_of.get(r));
        let mut waits_for = d.ask.clone();
        waits_for.extend(d.told.iter().filter(|m| !d.ask.contains(m)).cloned());
        let known = all.iter_mut().find(|w| d.about.contains(&w.about) || run == Some(&w.about));
        match known {
            Some(w) => {
                (w.what, w.stuck, w.waits_for, w.asked) = (WAITS.into(), true, waits_for, Some(d.subject()));
                w.quiet_since = None;
                w.rests = false;
                w.for_you = w.waits_for.contains(&v.actor().member);
                w.noted = Some(excerpt(&d.question, BEGINNING));
                w.needs.clone_from(&w.noted);
            }
            None => {
                let part_of = part_of(v, &tickets_of(&d.about))?;
                let title = Some(excerpt(&d.question, BEGINNING));
                let w = work(d.subject(), title.clone(), WAITS, true, d.asked_at);
                let for_you = waits_for.contains(&v.actor().member);
                all.push(AgentWork {
                    needs: title,
                    for_you,
                    waits_for,
                    asked: Some(d.subject()),
                    goal: goal(&part_of),
                    ..w
                });
            }
        }
    }
    all.sort_by_key(|w| (!w.stuck, w.since));
    Ok(all)
}
const ONCE: &str = "It goes on once a person did something.";
const NO_MODEL: &str = "It waits for a model that does not answer.";
fn plan(r: &agents::flow::AtWork) -> Option<inbox::home::WorkPlan> {
    r.plan.map(|p| inbox::home::WorkPlan { done: p.done, parts: p.parts })
}
/// The first of these that this run made.
fn made_in(v: &View, all: &[AgentWork], run: &str) -> Result<Option<String>, Fault> {
    for w in all {
        let by = match w.about.split_once(':') {
            Some(("ticket", id)) => v.get::<Ticket>(&id.to_owned())?.and_then(|t| t.created_by.run),
            Some(("pull", id)) => match id.parse::<u64>() {
                Ok(id) => v.get::<Pull>(&id)?.and_then(|p| p.author.run),
                Err(_) => None,
            },
            _ => None,
        };
        if by.as_deref() == Some(run) {
            return Ok(Some(w.about.clone()));
        }
    }
    Ok(None)
}
fn work(about: String, title: Option<String>, what: &str, stuck: bool, since: u64) -> AgentWork {
    AgentWork {
        about,
        title,
        what: what.into(),
        stuck,
        waits_for: vec![],
        needs: None,
        for_you: false,
        asked: None,
        at: None,
        plan: None,
        noted: None,
        quiet_since: None,
        goal: None,
        rests: false,
        since,
    }
}
fn tickets_of(about: &[String]) -> Vec<String> {
    about.iter().filter_map(|a| a.strip_prefix("ticket:").map(Into::into)).collect()
}
/// These tickets, and then the goals that they serve, as far as whoever asks can see them.
fn part_of(v: &View, tickets: &[String]) -> Result<Vec<String>, Fault> {
    let (mut all, mut goals) = (Vec::new(), Vec::new());
    for id in tickets {
        let Some(t) = v.get::<Ticket>(id)? else { continue };
        all.push(format!("ticket:{id}"));
        if let Some(p) = t.project
            && v.get::<Project>(&p)?.is_some()
            && !goals.contains(&format!("project:{p}"))
        {
            goals.push(format!("project:{p}"));
        }
    }
    all.extend(goals);
    Ok(all)
}
fn goal(part_of: &[String]) -> Option<String> {
    part_of.iter().find(|s| s.starts_with("project:")).cloned()
}

/// Pull requests that merged.
fn finished(v: &View, after: u64) -> Result<AllFinished, Fault> {
    let (mut all, mut next) = (Vec::new(), None);
    while all.len() < MERGED {
        let page = v.by::<Pull>("merged", &(), next.as_deref(), MOST)?;
        for p in page.items {
            let Some(at) = p.landed.as_ref().map(|l| l.at).filter(|at| *at > after) else {
                return Ok(AllFinished { items: all, more: false });
            };
            all.push(Finished { about: p.subject(), place: p.scope(), by: p.author.member, at, title: p.title });
        }
        next = page.next;
        if next.is_none() {
            return Ok(AllFinished { items: all, more: false });
        }
    }
    Ok(AllFinished { items: all, more: true })
}
