//! Finding, holding, and finishing work.

use crate::first;
use crate::given::{is_handed_in, looked_at};
use crate::life::{self, lease_fault, load, may_move, mine, missing, not_paused, paused, sign_of_life, take};
use crate::links::{self, Shown};
use crate::model::*;
use crate::operation;
use crate::ops::Which;
use crate::overlap;
use crate::suits::{self, Able};
use crate::triage;
use kernel::*;
use rules::lease::{self, LeaseError};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// Which ready work to look for.
#[derive(Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Wanted {
    /// Only work in this repository.
    pub repository: Option<String>,
    /// All of these labels.
    pub labels: Vec<String>,
    /// What you can do, such as `rust`. Work that needs anything else is left out. If this is left
    /// out, what is on record about you counts (`tickets.can_do`), and if nothing is, no work is left out.
    pub abilities: Option<Vec<String>>,
}
impl Wanted {
    /// An agent that does not say what it can do gets what is on record about it.
    fn of(mut self, v: &View, member: &str) -> Result<(Self, Option<Able>), Fault> {
        let is_agent = v.as_system("only what kind of member it is", |v| v.get::<Member>(&member.to_owned()))?;
        let able = is_agent.filter(Member::is_agent).map(|_| suits::able(v, member)).transpose()?;
        if let Some(a) = able.as_ref().filter(|a| self.abilities.is_none() && !a.unsaid) {
            self.abilities = Some(a.can.iter().cloned().collect());
        }
        Ok((self, able))
    }
    fn fits(&self, t: &Ticket, me: &str) -> bool {
        self.repository.as_ref().is_none_or(|r| t.repositories.contains(r))
            && self.labels.iter().all(|l| t.labels.contains(l))
            && self.abilities.as_ref().is_none_or(|a| t.needs.iter().all(|n| a.contains(n)))
            // Assigned to someone and not started, it is ready only for them (TKT-9).
            && t.assignee.as_ref().is_none_or(|a| a == me)
    }
}

const ORDER: &str = "Most urgent first, then oldest. A goal that someone put first, and what it waits on, goes before what is not urgent. Tickets that are blocked, held, put off, or assigned to someone else are left out.";

operation!(Ready: ReadyIn => ReadyOut, "tickets.ready", "Ready work", "Tickets that you can start now: not started, not held, not put off, and waiting on nothing. Most urgent first, then oldest. A goal that someone put first goes before what is not urgent.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReadyIn {
    /// Its handle, such as `core`. `access.teams` lists those you can see.
    pub team: String,
    #[serde(flatten)]
    pub wanted: Wanted,
    /// Show what is ready for this member. You, if left out.
    #[serde(default)]
    pub member: Option<String>,
    /// 20 if left out, 100 at most.
    #[serde(default)]
    pub limit: Option<usize>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReadyOut {
    pub tickets: Vec<Brief>,
    /// How they are ordered, and what is left out.
    pub order: String,
}
impl Query for Ready {
    fn run(v: &View, i: ReadyIn) -> Result<ReadyOut, Fault> {
        v.require(&Scope::team(&i.team), Level::Read)?;
        let me = i.member.unwrap_or_else(|| v.actor().member.clone());
        let limit = i.limit.unwrap_or(20).clamp(1, 100);
        let (wanted, able) = i.wanted.of(v, &me)?;
        let (found, _) = ready(v, &i.team, limit, &|t| wanted.fits(t, &me) && may_change(v, able.as_ref(), t))?;
        Ok(ReadyOut { tickets: found.iter().map(|t| t.brief(v.now())).collect(), order: ORDER.into() })
    }
}
/// The first ones, and what goes before others because of its goal.
pub(crate) type InLine = (Vec<Ticket>, BTreeMap<String, first::Ahead>);
pub(crate) fn ready(v: &View, team: &str, limit: usize, fits: &dyn Fn(&Ticket) -> bool) -> Result<InLine, Fault> {
    let now = v.now();
    let mut found = Vec::new();
    // What is paused for agents is not ready for one. What cannot be told is left out.
    let fits = |t: &Ticket| fits(t) && paused(v, t).is_ok_and(|why| why.is_none());
    // Holds that ran out and dates that have come, earliest first, until one that has not.
    for index in ["held", "later"] {
        let mut after = None;
        // Usually the first is not over yet, so one is enough to see that none are.
        let mut size = 1;
        'times: loop {
            let page = v.by::<Ticket>(index, &(team,), after.as_deref(), size)?;
            size = 100;
            for t in page.items {
                let over = if index == "held" { t.has_expired(now) } else { t.later <= now };
                if !over {
                    break 'times;
                }
                let t = t.at(now);
                if t.is_ready(now) && fits(&t) {
                    found.push(t);
                }
            }
            after = page.next;
            if after.is_none() {
                break;
            }
        }
    }
    // Enough free tickets that nothing further down could belong in the answer.
    let mut free = 0;
    let mut after = None;
    while free < limit {
        let page = v.by::<Ticket>("free", &(team,), after.as_deref(), (limit - free).min(100))?;
        for t in page.items.into_iter().filter(|t| fits(t)) {
            free += 1;
            found.push(t);
        }
        after = page.next;
        if after.is_none() {
            break;
        }
    }
    // A goal that someone put first can have tickets further down than the answer reaches.
    let ahead = first::ahead(v, team)?;
    let there: BTreeSet<String> = found.iter().map(|t| t.id.clone()).collect();
    for a in ahead.values().filter(|a| !there.contains(&a.ticket.id)) {
        let t = a.ticket.clone().at(now);
        if t.is_ready(now) && fits(&t) {
            found.push(t);
        }
    }
    let turn = |t: &Ticket| {
        let first = ahead.get(&t.id).map(|a| a.priority);
        rules::tickets::turn(first.unwrap_or(t.priority), first.is_some())
    };
    found.sort_by_key(|t| (turn(t), t.created()));
    found.truncate(limit);
    // What goes first was looked up as the system, so it is read again as whoever asks may see it.
    let mut seen = Vec::with_capacity(found.len());
    for t in found {
        if there.contains(&t.id) {
            seen.push(t);
        } else if let Some(t) = v.get::<Ticket>(&t.id)? {
            seen.push(t.at(now));
        }
    }
    Ok((seen, ahead))
}

operation!(Why: Which => WhyOut, "tickets.why", "Why not ready", "What keeps a ticket from being started: what it waits on directly, and what is at the bottom of that.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhyOut {
    /// It can be started now.
    pub ready: bool,
    /// Each reason, in words.
    pub reasons: Vec<String>,
    /// What it waits on directly.
    pub waits_on: Vec<Shown>,
    /// The work at the bottom of it all, which waits on nothing itself. Start here.
    pub roots: Vec<Shown>,
    /// How many of either are in places you cannot see.
    pub hidden: usize,
}
impl Query for Why {
    fn run(v: &View, i: Which) -> Result<WhyOut, Fault> {
        let now = v.now();
        let t = v.get::<Ticket>(&i.ticket)?.ok_or_else(|| Fault::not_found("such ticket"))?.at(now);
        let (direct, bottom) = v.as_system("private work counts too, and is only counted in the answer", |v| {
            Ok((links::waits(v, &t.id)?, links::roots(v, &t.id)?))
        })?;
        let (waits_on, hidden) = links::show(v, &t.id, direct)?;
        let (roots, hidden_roots) = links::show(v, &t.id, bottom)?;
        let mut reasons = Vec::new();
        let status = match t.category {
            Category::Triage => Some("Nobody has accepted it from triage yet."),
            Category::Backlog => Some("It is in the backlog. Plan it to make it ready."),
            Category::NotStarted => None,
            Category::InReview if is_handed_in(v, &t)? => {
                Some("Its agent says that it is done, and it waits for a person to look.")
            }
            Category::InProgress | Category::InReview => Some("Someone is already working on it."),
            _ => Some("It is closed."),
        };
        reasons.extend(status.map(String::from));
        if t.later > now {
            let whose = if t.put_off == Some(t.later) { "It is" } else { "A parent is" };
            let day = crate::dates::text(crate::dates::of(t.later));
            reasons.push(format!("{whose} put off until {day} (UTC)."));
        }
        let total = waits_on.len() + hidden;
        if total > 0 {
            // Two whole sentences, because other languages change more than the last word.
            reasons.push(if total == 1 {
                "It waits on 1 unfinished thing.".into()
            } else {
                format!("It waits on {total} unfinished things.")
            });
        }
        if t.category == Category::NotStarted && t.assignee.as_ref().is_some_and(|a| *a != v.actor().member) {
            reasons.push("It is assigned to someone else, so it is ready only for them.".into());
        }
        let paused = paused(v, &t)?;
        let ready = t.is_ready(now) && paused.is_none();
        reasons.extend(paused);
        Ok(WhyOut { ready, reasons, waits_on, roots, hidden: hidden.max(hidden_roots) })
    }
}

operation!(Claim: ClaimIn => Ticket, "tickets.claim", "Take ticket", "Takes a ticket that is ready and assigns it to you, so that nobody else works on it. Keep `hold.epoch` of the answer: writing a note, releasing and finishing ask for it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ClaimIn {
    pub ticket: String,
    /// How long to hold it without a sign of life. Left out, it is what the team set: at first 30
    /// for agents, and no limit for people.
    #[serde(default)]
    pub minutes: Option<u64>,
}
impl Command for Claim {
    fn run(tx: &mut Tx, i: ClaimIn) -> Result<Ticket, Fault> {
        let mut t = mine(tx, &i.ticket)?;
        if is_its(tx, &t) {
            // It has had it since it began, and only asks for what it needs to know.
            if let (Some(m), Some(h)) = (i.minutes, t.hold.as_mut()) {
                crate::flow::check_minutes(m)?;
                h.length = Some(m * 60_000);
            }
            sign_of_life(tx, &mut t);
            tx.put(&t)?;
            return Ok(t);
        }
        let t = looked_at(tx, t)?;
        if t.hold.is_some() {
            return Err(lease_fault(tx, LeaseError::Held, &t));
        }
        if t.category != Category::NotStarted {
            return Err(Fault::conflict("Only a ticket that is not started can be claimed.")
                .with(json!({ "category": t.category })));
        }
        let manages = tx.level(&t.scope())? >= Level::Manage;
        if let Some(a) = t.assignee.as_ref().filter(|a| **a != tx.actor().member && !manages) {
            return Err(Fault::conflict("This ticket is assigned to someone else. Pick another, or ask them.")
                .with(json!({ "assignee": a })));
        }
        if t.later > tx.now() {
            return Err(Fault::conflict("This ticket is put off. Take the date away, or wait until then.")
                .with(json!({ "until": t.later })));
        }
        still_waits(tx, &t, "cannot be started while it")?;
        not_paused(tx, &t)?;
        take(tx, t, i.minutes)
    }
}
/// Whether the actor holds it already, in this same run.
fn is_its(tx: &Tx, t: &Ticket) -> bool {
    let a = tx.actor();
    let same = |h: &Hold| h.holder == a.member && h.run.is_some() && h.run == a.run;
    t.category == Category::InProgress && t.hold.as_ref().is_some_and(same)
}
pub(crate) fn is_agent(tx: &Tx) -> Result<bool, Fault> {
    let me = &tx.actor().member;
    let member = View::as_system(tx, "only what kind of member it is", |v| v.get::<Member>(me))?;
    Ok(tx.actor().run.is_some() || member.is_none_or(|m| m.is_agent()))
}
/// Refuses if the ticket waits on anything unfinished (TKT-5), and says what.
fn still_waits(tx: &Tx, t: &Ticket, what: &str) -> Result<(), Fault> {
    if !t.waiting {
        return Ok(());
    }
    let on =
        View::as_system(tx, "work in places the actor cannot see still has to finish", |v| links::waits(v, &t.id))?;
    let (seen, hidden) = links::show(tx, &t.id, on)?;
    Err(Fault::conflict(format!("This ticket {what} waits on other work."))
        .with(json!({ "waiting_on": seen, "hidden": hidden })))
}

operation!(ClaimNext: ClaimNextIn => ClaimNextOut, "tickets.claim_next", "Take next ticket", "Takes the first ready ticket of a team in one step. One that is assigned to you comes before the rest. An agent gets none with nearly the same title as one that someone has. No ticket in the answer means nothing is ready for you, and `because` says why.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ClaimNextIn {
    /// Its handle, such as `core`. `access.teams` lists those you can see.
    pub team: String,
    #[serde(flatten)]
    pub wanted: Wanted,
    /// How long to hold it without a sign of life.
    #[serde(default)]
    pub minutes: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ClaimNextOut {
    pub ticket: Option<Ticket>,
    /// Why this one came before others: it was assigned to you, or its goal was put first and you can see
    /// that goal. Without a ticket, why none of those that are ready is for you.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub because: Option<String>,
}
impl Command for ClaimNext {
    fn run(tx: &mut Tx, i: ClaimNextIn) -> Result<ClaimNextOut, Fault> {
        tx.require(&Scope::team(&i.team), Level::Write)?;
        let me = tx.actor().member.clone();
        // What it was given and began with comes first, until it is finished or given back.
        if let Some(run) = tx.actor().run.clone() {
            for (t, _) in life::held_in(tx, &run, &me, "")? {
                let is_given = crate::given::of(tx, &t.id)?.is_some_and(|g| g.run.as_ref() == Some(&run));
                if is_given && t.team == i.team && t.category == Category::InProgress {
                    let because = Some("You hold it already, because it was given to you.".into());
                    return Ok(ClaimNextOut { ticket: Some(t), because });
                }
            }
        }
        // Nobody else can take what was given to them, so it would lie there while they do something else.
        if let Some(t) = first_of_mine(tx, &i, &me)? {
            let t = load(tx, &t.id)?;
            let because = Some("It is assigned to you.".into());
            return Ok(ClaimNextOut { ticket: Some(take(tx, t, i.minutes)?), because });
        }
        let (all, able) = i.wanted.clone().of(tx, &me)?;
        // Nobody looks at what an agent takes by itself, and the same job would be done twice.
        let (agent, known) = (is_agent(tx)?, triage::Known::default());
        let is_twin =
            |t: &Ticket| agent && overlap::same_as(tx, t, &known, overlap::is_taken).is_ok_and(|o| o.is_some());
        let fits = |t: &Ticket| all.fits(t, &me) && may_change(tx, able.as_ref(), t) && !is_twin(t);
        let (mut found, ahead) = ready(tx, &i.team, 1, &fits)?;
        let Some(first) = found.pop() else {
            return Ok(ClaimNextOut { ticket: None, because: not_for_you(tx, &i, &all, able.as_ref(), &me)? });
        };
        let because = ahead.get(&first.id).map(|a| first::because(tx, a)).transpose()?.flatten();
        let t = load(tx, &first.id)?;
        Ok(ClaimNextOut { ticket: Some(take(tx, t, i.minutes)?), because })
    }
}

/// Whether an agent can change what the ticket is about.
fn may_change(v: &View, able: Option<&Able>, t: &Ticket) -> bool {
    able.is_none_or(|a| a.lacks(v, t).is_ok_and(|l| l.repositories.is_empty()))
}
/// Why there is nothing for it although something is ready.
fn not_for_you(
    v: &View,
    i: &ClaimNextIn,
    all: &Wanted,
    able: Option<&Able>,
    me: &str,
) -> Result<Option<String>, Fault> {
    let any = Wanted { abilities: None, ..i.wanted.clone() };
    let (rest, _) = ready(v, &i.team, 100, &|t| any.fits(t, me))?;
    if rest.is_empty() {
        return Ok(None);
    }
    let can = all.abilities.clone();
    let needs: BTreeSet<&String> =
        rest.iter().flat_map(|t| &t.needs).filter(|n| can.as_ref().is_some_and(|c| !c.contains(n))).collect();
    let code = rest.iter().any(|t| !may_change(v, able, t));
    let known = triage::Known::default();
    let twins = rest.iter().filter(|t| all.fits(t, me) && may_change(v, able, t));
    let twins = twins.map(|t| Ok((t, overlap::same_as(v, t, &known, overlap::is_taken)?)));
    let twins: Vec<_> = twins.collect::<Result<_, Fault>>()?;
    let twins = twins.iter().filter_map(|(t, o)| Some(format!("{} like {}", t.subject(), o.as_ref()?.subject())));
    let twins: Vec<String> = twins.take(3).collect();
    let mut why = format!("Tickets that are ready, but not for you: {}.", rest.len());
    if !needs.is_empty() {
        let needs: Vec<&str> = needs.into_iter().map(String::as_str).collect();
        why.push_str(&format!(" They need: {}.", needs.join(", ")));
    }
    if code {
        why.push_str(" Some are about a repository that you cannot change.");
    }
    if !twins.is_empty() {
        why.push_str(&format!(
            " Some seem to ask for the same as one that someone has: {}. If both are needed, take it with tickets.claim.",
            twins.join(", ")
        ));
    }
    Ok(Some(why))
}

/// The first in line of the ready tickets that are assigned to them.
fn first_of_mine(v: &View, i: &ClaimNextIn, me: &str) -> Result<Option<Ticket>, Fault> {
    let now = v.now();
    let mut mine = Vec::new();
    for t in v.by::<Ticket>("assignee", &(me, false), None, usize::MAX)?.items {
        let t = t.at(now);
        let is_mine = t.team == i.team && t.assignee.as_deref() == Some(me);
        if is_mine && t.is_ready(now) && i.wanted.fits(&t, me) && paused(v, &t)?.is_none() {
            mine.push(t);
        }
    }
    let ahead = if mine.len() > 1 { first::ahead(v, &i.team)? } else { BTreeMap::new() };
    Ok(mine.into_iter().min_by_key(|t| {
        let first = ahead.get(&t.id).map(|a| a.priority);
        (rules::tickets::turn(first.unwrap_or(t.priority), first.is_some()), t.created())
    }))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HeldIn {
    pub ticket: String,
    /// `hold.epoch` of the ticket, from when you took it. With it, nothing is done once your hold has ended.
    pub epoch: u64,
}
operation!(Renew: RenewIn => Ticket, "tickets.renew", "Renew hold", "Keeps your hold on a ticket for longer. Editing the ticket and writing notes do so too.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RenewIn {
    pub ticket: String,
    /// `hold.epoch` of the ticket, from when you took it. With it, nothing is done once your hold has ended.
    pub epoch: u64,
    #[serde(default)]
    pub minutes: Option<u64>,
}
impl Command for Renew {
    fn run(tx: &mut Tx, i: RenewIn) -> Result<Ticket, Fault> {
        let mut t = mine(tx, &i.ticket)?;
        not_paused(tx, &t)?;
        let length = match (i.minutes, &t.hold) {
            (None, Some(h)) => h.length,
            (minutes, _) => life::duration(tx, &t, &tx.actor().member.clone(), minutes)?,
        };
        let me = &tx.actor().member;
        let l = lease::renew(&t.lease(), me, i.epoch, tx.now(), length.unwrap_or(u64::MAX))
            .map_err(|e| lease_fault(tx, e, &t))?;
        let stopped = t.hold.as_ref().is_some_and(|h| h.until.is_none());
        let mut h = t.hold.as_ref().map_or_else(|| Hold::new(l.clone(), length), |h| h.moved(l.clone(), length));
        if stopped {
            // Its clock stands still, or it never runs out. The length counts from when it starts.
            h.until = None;
            // Its run goes on waiting, and starts the clock again when it goes on.
            h.paused = t.hold.as_ref().and_then(|h| h.paused.clone()).map(|p| PausedHold { left: length, ..p });
        }
        t.hold = Some(h);
        tx.put(&t)?;
        Ok(t)
    }
}

operation!(Release: HeldIn => Ticket, "tickets.release", "Release", "Gives a ticket you hold back, so that someone else can take it. Leave a note first about where it stands.");
impl Command for Release {
    fn run(tx: &mut Tx, i: HeldIn) -> Result<Ticket, Fault> {
        let mut t = mine(tx, &i.ticket)?;
        may_move(tx, &t, Some(i.epoch))?;
        life::give_back(tx, &mut t)?;
        Ok(t)
    }
}

operation!(TakeOver: TakeOverIn => Ticket, "tickets.take_over", "Take over", "Ends someone's hold on a ticket and gives it to you or to someone you name. Needs manage access and a reason.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TakeOverIn {
    pub ticket: String,
    pub reason: String,
    /// Who gets it. You, if left out.
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub minutes: Option<u64>,
}
impl Command for TakeOver {
    fn run(tx: &mut Tx, i: TakeOverIn) -> Result<Ticket, Fault> {
        let mut t = mine(tx, &i.ticket)?;
        tx.require(&t.scope(), Level::Manage)?;
        if t.hold.is_none() {
            return Err(Fault::conflict("Nobody holds this ticket, so it can simply be claimed."));
        }
        because(tx, &mut t, &reason(&i.reason)?)?;
        let to = i.to.unwrap_or_else(|| tx.actor().member.clone());
        let who = Actor::member(&to, "api");
        if tx.level_for(&who, &t.scope())? < Level::Write {
            return Err(Fault::conflict(
                "They cannot change tickets in this team, so they cannot hold one. Give them write access to the team, or choose someone else.",
            ));
        }
        life::take_over(tx, t, to, i.minutes)
    }
}
/// Keeps why something happened to a ticket. Whoever goes on with it reads that, so it counts as its text.
pub(crate) fn because(tx: &Tx, t: &mut Ticket, why: &str) -> Result<(), Fault> {
    let all: Vec<&str> = t.content().into_iter().chain([why]).collect();
    t.origin = tx.origin(&t.scope(), &all, Some(&t.origin))?;
    t.reason = Some(why.to_owned());
    Ok(())
}
pub fn reason(r: &str) -> Result<String, Fault> {
    let r = r.trim();
    if r.is_empty() || r.len() > 2000 {
        return Err(Fault::invalid("Give a reason, in at most 2,000 bytes. Others will see it on the ticket."));
    }
    Ok(r.into())
}

operation!(HandBack: HeldIn => Ticket, "tickets.hand_back", "Hand back for review", "Says that the open pull request for a ticket you hold is ready to be looked at again.");
impl Command for HandBack {
    fn run(tx: &mut Tx, i: HeldIn) -> Result<Ticket, Fault> {
        let t = mine(tx, &i.ticket)?;
        may_move(tx, &t, Some(i.epoch))?;
        not_paused(tx, &t)?;
        life::hand_back(tx, t)
    }
}

operation!(AddNote: AddNoteIn => Note, "tickets.note", "Write note", "Records where the work on a ticket stands, for whoever continues it: progress, findings, and what to do next. Only the holder can, and it keeps the hold.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AddNoteIn {
    pub ticket: String,
    /// `hold.epoch` of the ticket, from when you took it. With it, nothing is done once your hold has ended.
    pub epoch: u64,
    /// What has been done.
    #[serde(default)]
    pub progress: String,
    /// What was learned, including what did not work.
    #[serde(default)]
    pub findings: String,
    /// What to do next.
    #[serde(default)]
    pub next: String,
    /// What you took for granted because nobody had said, one sentence each, such as which of two meanings you chose.
    /// People see it next to the result. Up to 20.
    #[serde(default)]
    pub assumed: Vec<String>,
}
impl Command for AddNote {
    fn run(tx: &mut Tx, i: AddNoteIn) -> Result<Note, Fault> {
        let mut t = mine(tx, &i.ticket)?;
        may_move(tx, &t, Some(i.epoch))?;
        let mut assumed = i.assumed;
        assumed.iter_mut().for_each(|a| *a = a.trim().to_owned());
        assumed.retain(|a| !a.is_empty());
        let size = i.progress.len() + i.findings.len() + i.next.len() + assumed.iter().map(String::len).sum::<usize>();
        if size == 0 || size > 50_000 || assumed.len() > 20 {
            return Err(Fault::invalid(
                "A note says something, in at most 50,000 bytes, with at most 20 things that you assumed.",
            ));
        }
        let mut said = vec![i.progress.as_str(), &i.findings, &i.next];
        said.extend(assumed.iter().map(String::as_str));
        let origin = tx.origin(&t.scope(), &said, None)?;
        let note = Note {
            ticket: t.id.clone(),
            team: t.team.clone(),
            seq: tx.seq(),
            at: tx.now(),
            author: tx.actor().author(),
            progress: i.progress,
            findings: i.findings,
            next: i.next,
            assumed,
            wrong: vec![],
            origin,
        };
        tx.put(&note)?;
        t.updated_at = tx.now();
        if let Some(h) = &mut t.hold {
            h.changed = false;
        }
        life::sign_of_life(tx, &mut t);
        tx.put(&t)?;
        tx.emit(&t.scope(), &t.subject(), &said::Noted { ticket: t.id.clone() })?;
        Ok(note)
    }
}
/// A person said that something is wrong which agents took for granted here. Whoever reads the notes from now on does
/// not take it for granted again. The caller made sure that the actor may say what the ticket asks for.
pub fn was_wrong(tx: &mut Tx, ticket: &str, is: impl Fn(&str) -> bool) -> Result<(), Fault> {
    for mut n in tx.list::<Note>(&(ticket,), None, 100)?.items {
        let (wrong, rest): (Vec<String>, Vec<String>) = n.assumed.into_iter().partition(|a| is(a));
        if !wrong.is_empty() {
            n.assumed = rest;
            n.wrong.extend(wrong);
            tx.put(&n)?;
        }
    }
    Ok(())
}
operation!(Notes: NotesIn => kernel::tx::Page<Note>, "tickets.notes", "Notes", "The notes on a ticket, latest first. The first says where the work stands now.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct NotesIn {
    pub ticket: String,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for Notes {
    fn run(v: &View, i: NotesIn) -> Result<kernel::tx::Page<Note>, Fault> {
        let t = v.get::<Ticket>(&i.ticket)?.ok_or_else(|| Fault::not_found("such ticket"))?;
        v.list::<Note>(&(&t.id,), i.after.as_deref(), 20)
    }
}

operation!(Finish: FinishIn => Ticket, "tickets.finish", "Finish", "Marks a ticket you hold as done, or one that an agent says it is done with. Refused while something is missing, unless you manage the team and say why it is done anyway.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FinishIn {
    pub ticket: String,
    /// `hold.epoch` of the ticket, from when you took it. Not needed with `anyway`.
    #[serde(default)]
    pub epoch: Option<u64>,
    /// Why it is done although something is missing. Stays visible. Needs manage access.
    #[serde(default)]
    pub anyway: Option<String>,
}
impl Command for Finish {
    fn run(tx: &mut Tx, i: FinishIn) -> Result<Ticket, Fault> {
        let mut t = mine(tx, &i.ticket)?;
        if let Some(why) = &i.anyway {
            tx.require(&t.scope(), Level::Manage)?;
            if t.category.is_closed() {
                return Err(closed(&t));
            }
            let why = reason(why)?;
            t.completed_anyway = missing(tx, &t)?.is_some();
            return life::close(tx, t, Category::Done, Cause::ByHand, Some(why), None);
        }
        if t.category.is_closed() {
            return Err(closed(&t));
        }
        // The agent that holds it is done, and waits for a person to say so (TKT-24).
        let looked = i.epoch.is_none() && !is_agent(tx)? && is_handed_in(tx, &t)?;
        if t.hold.is_none() && i.epoch.is_none() {
            return Err(Fault::conflict("Take this ticket with tickets.claim before you finish it."));
        }
        if !looked {
            may_move(tx, &t, i.epoch)?;
        }
        not_paused(tx, &t)?;
        if t.hold.as_ref().is_some_and(|h| h.changed && h.holder == tx.actor().member) {
            return Err(Fault::conflict(
                "What this ticket asks for was changed since you last wrote a note on it. Read it again with tickets.context and do what it says now. Then write a note about what you changed because of that, and finish.",
            ));
        }
        still_waits(tx, &t, "cannot be done while it")?;
        if let Some(what) = missing(tx, &t)? {
            return Err(Fault::conflict(format!("This ticket still needs {what}.")).with(
                json!({ "criteria": t.criteria.iter().filter(|c| !c.supported || !c.accepted).collect::<Vec<_>>() }),
            ));
        }
        // In review, everything has merged by now, and only the team's settings kept it open.
        let cause = if t.category == Category::InReview { Cause::Completed } else { Cause::Finished };
        life::close(tx, t, Category::Done, cause, None, i.epoch)
    }
}
fn closed(t: &Ticket) -> Fault {
    Fault::conflict("This ticket is already closed. Reopen it if there is more to do.")
        .with(json!({ "category": t.category }))
}

operation!(Cancel: CancelIn => Ticket, "tickets.cancel", "Cancel ticket", "Closes a ticket without doing it. Whoever waits on it is told. An agent that works on it stops, and what it wrote down and pushed stays.");
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct CancelIn {
    pub ticket: String,
    pub reason: String,
    /// `hold.epoch` of the ticket. Needed when you hold it.
    #[serde(default)]
    pub epoch: Option<u64>,
}
impl Command for Cancel {
    fn run(tx: &mut Tx, i: CancelIn) -> Result<Ticket, Fault> {
        cancel(tx, i)
    }
}
pub fn cancel(tx: &mut Tx, i: CancelIn) -> Result<Ticket, Fault> {
    let mut t = mine(tx, &i.ticket)?;
    if t.category.is_closed() {
        return Err(closed(&t));
    }
    may_move(tx, &t, i.epoch)?;
    let why = reason(&i.reason)?;
    because(tx, &mut t, &why)?;
    life::close(tx, t, Category::Cancelled, Cause::Cancelled, Some(why), i.epoch)
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct ReopenIn {
    pub ticket: String,
    /// What is wrong or missing. Whoever goes on with it reads this first, and so do those who wait on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Give it back to the agent that had it, which begins once more as soon as nothing holds the ticket up.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub same_agent: bool,
}
operation!(Reopen: ReopenIn => Ticket, "tickets.reopen", "Reopen", "Opens a closed ticket again. What waited on it waits again, agents at work on that are told, and what was finished after it and built on it is marked, for a person to look at. Say why.");
impl Command for Reopen {
    fn run(tx: &mut Tx, i: ReopenIn) -> Result<Ticket, Fault> {
        reopen(tx, i)
    }
}
pub fn reopen(tx: &mut Tx, i: ReopenIn) -> Result<Ticket, Fault> {
    let t = mine(tx, &i.ticket)?;
    let why = i.why.filter(|w| !w.trim().is_empty()).map(|w| reason(&w)).transpose()?;
    if !t.category.is_closed() {
        return Err(Fault::conflict("This ticket is not closed."));
    }
    let had = t.assignee.clone().filter(|_| i.same_agent);
    let had = had.map(|a| tx.as_system("only what kind of member it is", |tx| tx.get::<Member>(&a))).transpose()?;
    if let Some(why) = &why {
        crate::sent_back::note(tx, &t, why)?;
    }
    let t = life::reopen(tx, t, why)?;
    let Some(agent) = had.flatten() else {
        return Ok(t);
    };
    if !agent.is_agent() {
        return Ok(t);
    }
    crate::ops::check_member(tx, &agent.id, &t.team)?;
    crate::given::give(tx, t.clone(), &agent.id)?;
    load(tx, &t.id)
}

operation!(SetStatus: SetStatusIn => Ticket, "tickets.set_status", "Change status", "Moves a ticket to one of the team's statuses. With write access you can plan it, put it in the backlog, or move it within its category. Any other move needs manage access, and stands until the next event.");
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SetStatusIn {
    pub ticket: String,
    pub status: String,
    /// `hold.epoch` of the ticket. Needed when you hold it.
    #[serde(default)]
    pub epoch: Option<u64>,
    /// Needed to set it to done while something is missing.
    #[serde(default)]
    pub reason: Option<String>,
}
impl Command for SetStatus {
    fn run(tx: &mut Tx, i: SetStatusIn) -> Result<Ticket, Fault> {
        set_status(tx, i)
    }
}
pub fn set_status(tx: &mut Tx, i: SetStatusIn) -> Result<Ticket, Fault> {
    let mut t = mine(tx, &i.ticket)?;
    let to = crate::flow::Flow::of(tx, &t.team)?.status(&i.status)?.category;
    may_move(tx, &t, i.epoch)?;
    let planned = rules::tickets::may_move(t.category.rule(), to.rule(), Cause::Planned.rule());
    if planned || to == t.category {
        let cause = if planned { Cause::Planned } else { Cause::ByHand };
        // A person who takes a ticket out of triage has read it.
        if t.category == Category::Triage && accepts(tx)? {
            tx.accept(&t.scope(), &t.origin, kernel::trust::How::Directly)?;
        }
        life::enter(tx, &mut t, to, cause, Some(i.status))?;
        if t.is_ready(tx.now()) {
            tx.emit(&t.scope(), &t.subject(), &said::Ready { ticket: t.id.clone() })?;
        }
        return Ok(t);
    }
    if tx.level(&t.scope())? < Level::Manage {
        return Err(Fault::conflict(
            "This status is reached by claiming, reviewing, finishing, cancelling or reopening the ticket. Do that instead, or ask someone who manages the team.",
        ));
    }
    let why = i.reason.as_deref().map(reason).transpose()?;
    if to == Category::Done
        && why.is_none()
        && let Some(what) = missing(tx, &t)?
    {
        return Err(Fault::conflict(format!(
            "This ticket still needs {what}. Give a reason to set it to done anyway."
        )));
    }
    if to == Category::Duplicate {
        return Err(Fault::conflict("Link this ticket to the one it duplicates instead."));
    }
    life::by_hand(tx, t, &i.status, why)
}
/// Whether this actor could accept untrusted content, which takes a person who signed in. With a
/// token the ticket moves all the same, and its text stays marked as from outside.
fn accepts(tx: &Tx) -> Result<bool, Fault> {
    Ok(tx.actor().in_person
        && tx.actor().run.is_none()
        && tx.get::<Member>(&tx.actor().member.clone())?.is_some_and(|m| m.is_active_person()))
}
