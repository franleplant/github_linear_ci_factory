use crate::model::*;
use kernel::tx::Page;
use kernel::*;
use rules::graph::{self, NewLink};
use rules::lease::{self, LeaseError};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal) => {
        pub struct $name;
        impl Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            type In = $in;
            type Out = $out;
        }
    };
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Which {
    pub ticket: String,
}

/// A ticket the actor can change.
fn mine(tx: &Tx, id: &str) -> Result<Ticket, Fault> {
    let t = tx.get::<Ticket>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such ticket"))?.at(tx.now());
    tx.require(&t.scope(), Level::Write)?;
    Ok(t)
}

fn lease_fault(e: LeaseError, t: &Ticket) -> Fault {
    let hold = json!({ "hold": t.hold });
    match (e, &t.hold) {
        (_, Some(h)) => {
            Fault::conflict(format!("{} holds this ticket now. Pick another, or wait until they release it.", h.holder))
        }
        _ => Fault::conflict("Your hold on this ticket has ended. Claim it again to go on."),
    }
    .with(hold)
}

/// A held ticket changes only through its holder, or someone who manages the team (TKT-23).
fn may_move(tx: &Tx, t: &Ticket, epoch: Option<u64>) -> Result<(), Fault> {
    let held = match (&t.hold, epoch) {
        (None, None) => return Ok(()),
        (_, Some(e)) => lease::check(&t.lease(), &tx.actor().member, e, tx.now()),
        (Some(_), None) => Err(LeaseError::Held),
    };
    match held {
        Err(e) if tx.level(&t.scope())? < Level::Manage => Err(lease_fault(e, t)),
        _ => Ok(()),
    }
}

/// What a ticket waits on, whether or not the reader can see it.
fn waiting(tx: &mut Tx, id: &String) -> Result<Vec<String>, Fault> {
    tx.as_system("work in places the actor cannot see still has to finish", |tx| {
        Ok(graph::waiting_on(id, &mut Stored(tx))?.into_iter().collect())
    })
}

/// Refuses if the ticket waits on anything unfinished (TKT-5).
fn still_waits(tx: &mut Tx, id: &String, what: &str) -> Result<(), Fault> {
    let on = waiting(tx, id)?;
    if on.is_empty() {
        return Ok(());
    }
    let mut seen = Vec::new();
    for id in &on {
        seen.extend(tx.get::<Ticket>(id)?.map(|t| t.id));
    }
    let hidden = on.len() - seen.len();
    Err(Fault::conflict(format!("This ticket {what} waits on other work."))
        .with(json!({ "waiting_on": seen, "hidden": hidden })))
}

operation!(Create: CreateIn => Ticket, "tickets.create", "New ticket", "Creates a ticket in a team, ready to start unless you put it in the backlog.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateIn {
    pub team: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// 0 is urgent, 4 is lowest. 2 if left out.
    #[serde(default)]
    pub priority: Option<u8>,
    #[serde(default)]
    pub backlog: bool,
}
impl Command for Create {
    fn run(tx: &mut Tx, i: CreateIn) -> Result<Ticket, Fault> {
        let title = i.title.trim();
        if title.is_empty() || title.chars().count() > 500 {
            return Err(Fault::invalid("A title has 1 to 500 characters."));
        }
        let priority = i.priority.unwrap_or(2);
        if priority > 4 {
            return Err(Fault::invalid("Priority goes from 0, urgent, to 4, lowest."));
        }
        tx.require(&Scope::team(&i.team), Level::Write)?;
        // Short to read out loud, longer only when a short one is taken (TKT-4).
        let long = tx.new_id();
        let mut n = 5;
        while n < long.len() && tx.is_taken::<Ticket>(&long[..n].to_owned())? {
            n += 1;
        }
        let t = Ticket {
            id: long[..n].to_owned(),
            team: i.team,
            title: title.into(),
            description: i.description,
            status: if i.backlog { Status::Backlog } else { Status::NotStarted },
            priority,
            created_by: tx.actor().member.clone(),
            created_at: tx.now(),
            created_seq: tx.seq(),
            parent: None,
            hold: None,
            claims: 0,
        };
        tx.put(&t)?;
        tx.emit(&t.scope(), &t.subject(), &Created { ticket: t.id.clone() })?;
        Ok(t)
    }
}

operation!(Get: Which => Detail, "tickets.get", "Ticket", "One ticket, what it waits on, and what waits on it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Detail {
    pub ticket: Ticket,
    pub blocked_by: Vec<Ticket>,
    pub blocks: Vec<Ticket>,
    pub children: Vec<Ticket>,
    /// Pass as `expect` when changing the ticket, to be refused if it changed in between.
    pub version: u64,
}
impl Query for Get {
    fn run(v: &View, i: Which) -> Result<Detail, Fault> {
        let now = v.now();
        let ticket = v.get::<Ticket>(&i.ticket)?.ok_or_else(|| Fault::not_found("such ticket"))?.at(now);
        let see = |ids: Vec<String>| -> Result<Vec<Ticket>, Fault> {
            let mut out = Vec::new();
            for id in ids {
                out.extend(v.get::<Ticket>(&id)?.map(|t| t.at(now)));
            }
            Ok(out)
        };
        let up = v.list::<Block>(&(&i.ticket,), None, 1000)?.items;
        let down = v.by::<Block>("blocker", &(&i.ticket,), None, 1000)?.items;
        let children = v.by::<Ticket>("parent", &(&i.ticket,), None, 1000)?.items;
        Ok(Detail {
            blocked_by: see(up.into_iter().map(|b| b.blocker).collect())?,
            blocks: see(down.into_iter().map(|b| b.blocked).collect())?,
            children: children.into_iter().map(|t| t.at(now)).collect(),
            version: v.version(&ticket.subject())?,
            ticket,
        })
    }
}

operation!(List: ListIn => Page<Ticket>, "tickets.list", "Tickets", "A team's tickets, most urgent first and then oldest first.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    pub team: String,
    /// Finished and cancelled tickets instead of open ones.
    #[serde(default)]
    pub finished: bool,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<Ticket>, Fault> {
        v.require(&Scope::team(&i.team), Level::Read)?;
        let mut page = v.by::<Ticket>("open", &(&i.team, i.finished), i.after.as_deref(), 100)?;
        page.items = page.items.into_iter().map(|t| t.at(v.now())).collect();
        Ok(page)
    }
}

operation!(Ready: ReadyIn => ReadyOut, "tickets.ready", "Ready work", "Tickets that can be started now: not started, not held, and waiting on nothing. Most urgent first, then oldest.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReadyIn {
    pub team: String,
    /// 20 if left out, 100 at most.
    #[serde(default)]
    pub limit: Option<usize>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReadyOut {
    pub tickets: Vec<Ticket>,
}
impl Query for Ready {
    fn run(v: &View, i: ReadyIn) -> Result<ReadyOut, Fault> {
        v.require(&Scope::team(&i.team), Level::Read)?;
        let tickets = v.as_system("work in places the reader cannot see still has to finish", |v| {
            ready(v, &i.team, i.limit.unwrap_or(20).min(100))
        })?;
        Ok(ReadyOut { tickets })
    }
}
fn ready(v: &View, team: &str, limit: usize) -> Result<Vec<Ticket>, Fault> {
    let order = |t: &Ticket| (t.priority, t.created_seq);
    let can_start = |t: &Ticket| Ok::<_, Fault>(graph::waiting_on(&t.id, &mut Stored(v))?.is_empty());
    let mut found = Vec::new();
    // Holds that ran out, earliest first.
    let mut after = None;
    // Usually the first one has not run out, so one is enough to see that none has.
    let mut size = 1;
    'expired: loop {
        let page = v.by::<Ticket>("held", &(team,), after.as_deref(), size)?;
        size = 100;
        for t in page.items {
            let t = t.at(v.now());
            if t.hold.is_some() {
                break 'expired;
            }
            if t.status == Status::NotStarted && can_start(&t)? {
                found.push(t);
            }
        }
        after = page.next;
        if after.is_none() {
            break;
        }
    }
    // Enough free tickets that nothing further down could belong in the answer.
    let mut free = 0;
    let mut after = None;
    while free < limit {
        let page = v.by::<Ticket>("free", &(team,), after.as_deref(), (limit - free).min(100))?;
        for t in page.items {
            if can_start(&t)? {
                free += 1;
                found.push(t);
            }
        }
        after = page.next;
        if after.is_none() {
            break;
        }
    }
    found.sort_by_key(order);
    found.truncate(limit);
    Ok(found)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    /// `ticket` waits until `other` is finished.
    BlockedBy,
    /// `other` becomes the parent of `ticket`.
    ChildOf,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LinkIn {
    pub ticket: String,
    pub kind: LinkKind,
    pub other: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Changed {}

operation!(Link: LinkIn => Changed, "tickets.link", "Link tickets", "Makes a ticket wait on another, or gives it a parent. Refused if work could then never be started.");
impl Command for Link {
    fn run(tx: &mut Tx, i: LinkIn) -> Result<Changed, Fault> {
        let mut t = mine(tx, &i.ticket)?;
        let other = tx.get::<Ticket>(&i.other)?.ok_or_else(|| Fault::not_found("such other ticket"))?;
        let link = match i.kind {
            LinkKind::BlockedBy => NewLink::Blocks { blocker: other.id.clone(), blocked: t.id.clone() },
            LinkKind::ChildOf if t.parent.as_ref() == Some(&other.id) => return Ok(Changed {}),
            LinkKind::ChildOf if t.parent.is_some() => {
                return Err(Fault::conflict("This ticket already has a parent. Remove that link first."));
            }
            LinkKind::ChildOf => {
                tx.require(&other.scope(), WRITE)?;
                NewLink::Parent { parent: other.id.clone(), child: t.id.clone() }
            }
        };
        let cycle = tx.as_system("a cycle through places the actor cannot see is still a cycle", |tx| {
            graph::cycle(&link, &mut Stored(tx))
        })?;
        if let Some(cycle) = cycle {
            let mut seen = Vec::new();
            for id in cycle {
                // Say that something is in the way without saying what, where it is private.
                seen.push(tx.get::<Ticket>(&id)?.map(|t| t.id));
            }
            return Err(Fault::conflict(
                "This would make tickets wait on each other in a circle, so none of them could start.",
            )
            .with(json!({ "cycle": seen })));
        }
        match i.kind {
            LinkKind::BlockedBy => {
                tx.put(&Block { blocker: other.id.clone(), blocked: t.id.clone(), team: t.team.clone() })?
            }
            LinkKind::ChildOf => {
                t.parent = Some(other.id.clone());
                tx.put(&t)?;
            }
        }
        tx.emit(&t.scope(), &t.subject(), &Linked { ticket: t.id.clone(), other: other.id })?;
        Ok(Changed {})
    }
}

operation!(Unlink: LinkIn => Changed, "tickets.unlink", "Remove link", "Removes a link between two tickets.");
impl Command for Unlink {
    fn run(tx: &mut Tx, i: LinkIn) -> Result<Changed, Fault> {
        let mut t = mine(tx, &i.ticket)?;
        match i.kind {
            LinkKind::BlockedBy => match tx.get::<Block>(&(t.id.clone(), i.other.clone()))? {
                Some(b) => tx.remove(&b)?,
                None => return Ok(Changed {}),
            },
            LinkKind::ChildOf if t.parent.as_ref() == Some(&i.other) => {
                t.parent = None;
                tx.put(&t)?;
            }
            LinkKind::ChildOf => return Ok(Changed {}),
        }
        tx.emit(&t.scope(), &t.subject(), &Unlinked { ticket: t.id.clone(), other: i.other })?;
        Ok(Changed {})
    }
}

const MINUTE: u64 = 60_000;
/// How long a hold lasts. People's do not run out unless they ask for that (TKT-12).
fn duration(tx: &Tx, minutes: Option<u64>) -> Result<u64, Fault> {
    let me: Option<Member> = tx.get(&tx.actor().member.clone())?;
    match minutes {
        Some(m @ 1..=1440) => Ok(m * MINUTE),
        Some(_) => Err(Fault::invalid("A hold lasts from 1 to 1440 minutes.")),
        None if me.is_some_and(|m| m.kind == MemberKind::Person) => Ok(u64::MAX),
        None => Ok(30 * MINUTE),
    }
}

fn take(tx: &mut Tx, mut t: Ticket, minutes: Option<u64>) -> Result<Ticket, Fault> {
    let length = duration(tx, minutes)?;
    let me = tx.actor().member.clone();
    let l = lease::claim(&t.lease(), t.claims, me.clone(), tx.now(), length).map_err(|e| lease_fault(e, &t))?;
    t.claims = l.epoch;
    t.hold = Some(l.into());
    t.status = Status::InProgress;
    tx.put(&t)?;
    tx.emit(&t.scope(), &t.subject(), &Claimed { ticket: t.id.clone(), holder: me, epoch: t.claims })?;
    Ok(t)
}

operation!(Claim: ClaimIn => Ticket, "tickets.claim", "Claim", "Takes a ticket that is ready, so that nobody else works on it. The answer has the epoch to quote when changing it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ClaimIn {
    pub ticket: String,
    /// How long to hold it without renewing. For agents, 30 if left out. For people, no limit.
    #[serde(default)]
    pub minutes: Option<u64>,
}
impl Command for Claim {
    fn run(tx: &mut Tx, i: ClaimIn) -> Result<Ticket, Fault> {
        let t = mine(tx, &i.ticket)?;
        if t.hold.is_some() {
            return Err(lease_fault(LeaseError::Held, &t));
        }
        if t.status != Status::NotStarted {
            return Err(Fault::conflict("Only a ticket that is not started can be claimed.")
                .with(json!({ "status": t.status })));
        }
        still_waits(tx, &t.id, "cannot be started while it")?;
        take(tx, t, i.minutes)
    }
}

operation!(ClaimNext: ClaimNextIn => ClaimNextOut, "tickets.claim_next", "Claim next", "Claims the first ready ticket of a team in one step. No ticket in the answer means nothing is ready.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ClaimNextIn {
    pub team: String,
    #[serde(default)]
    pub minutes: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ClaimNextOut {
    pub ticket: Option<Ticket>,
}
impl Command for ClaimNext {
    fn run(tx: &mut Tx, i: ClaimNextIn) -> Result<ClaimNextOut, Fault> {
        tx.require(&Scope::team(&i.team), WRITE)?;
        let first =
            tx.as_system("work in places the actor cannot see still has to finish", |tx| ready(tx, &i.team, 1))?;
        let ticket = first.into_iter().next().map(|t| take(tx, t, i.minutes)).transpose()?;
        Ok(ClaimNextOut { ticket })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HeldIn {
    pub ticket: String,
    /// From when you claimed it.
    pub epoch: u64,
}
operation!(Renew: RenewIn => Ticket, "tickets.renew", "Renew hold", "Keeps your hold on a ticket for longer.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RenewIn {
    pub ticket: String,
    pub epoch: u64,
    #[serde(default)]
    pub minutes: Option<u64>,
}
impl Command for Renew {
    fn run(tx: &mut Tx, i: RenewIn) -> Result<Ticket, Fault> {
        let mut t = mine(tx, &i.ticket)?;
        let length = duration(tx, i.minutes)?;
        let l =
            lease::renew(&t.lease(), &tx.actor().member, i.epoch, tx.now(), length).map_err(|e| lease_fault(e, &t))?;
        t.hold = Some(l.into());
        tx.put(&t)?;
        Ok(t)
    }
}

operation!(Release: HeldIn => Ticket, "tickets.release", "Release", "Gives a ticket you hold back, so that someone else can take it.");
impl Command for Release {
    fn run(tx: &mut Tx, i: HeldIn) -> Result<Ticket, Fault> {
        let mut t = mine(tx, &i.ticket)?;
        may_move(tx, &t, Some(i.epoch))?;
        if let Some(h) = t.hold.take() {
            t.status = Status::NotStarted;
            tx.put(&t)?;
            tx.emit(&t.scope(), &t.subject(), &Released { ticket: t.id.clone(), holder: h.holder })?;
        }
        Ok(t)
    }
}

fn close(tx: &mut Tx, mut t: Ticket, epoch: Option<u64>, status: Status) -> Result<Ticket, Fault> {
    if t.status.is_finished() {
        return Err(Fault::conflict("This ticket is already finished.").with(json!({ "status": t.status })));
    }
    may_move(tx, &t, epoch)?;
    t.status = status;
    t.hold = None;
    tx.put(&t)?;
    tx.emit(&t.scope(), &t.subject(), &Closed { ticket: t.id.clone(), status })?;
    Ok(t)
}

operation!(Finish: HeldIn => Ticket, "tickets.finish", "Finish", "Marks a ticket you hold as done.");
impl Command for Finish {
    fn run(tx: &mut Tx, i: HeldIn) -> Result<Ticket, Fault> {
        let t = mine(tx, &i.ticket)?;
        may_move(tx, &t, Some(i.epoch))?;
        still_waits(tx, &t.id, "cannot be done while it")?;
        close(tx, t, Some(i.epoch), Status::Done)
    }
}

operation!(Cancel: CancelIn => Ticket, "tickets.cancel", "Cancel ticket", "Closes a ticket without doing it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CancelIn {
    pub ticket: String,
    /// Needed when you hold it.
    #[serde(default)]
    pub epoch: Option<u64>,
}
impl Command for Cancel {
    fn run(tx: &mut Tx, i: CancelIn) -> Result<Ticket, Fault> {
        let t = mine(tx, &i.ticket)?;
        close(tx, t, i.epoch, Status::Cancelled)
    }
}

operation!(Reopen: Which => Ticket, "tickets.reopen", "Reopen", "Opens a finished or cancelled ticket again.");
impl Command for Reopen {
    fn run(tx: &mut Tx, i: Which) -> Result<Ticket, Fault> {
        let mut t = mine(tx, &i.ticket)?;
        if !t.status.is_finished() {
            return Err(Fault::conflict("This ticket is not finished."));
        }
        t.status = Status::NotStarted;
        tx.put(&t)?;
        tx.emit(&t.scope(), &t.subject(), &Reopened { ticket: t.id.clone() })?;
        Ok(t)
    }
}
