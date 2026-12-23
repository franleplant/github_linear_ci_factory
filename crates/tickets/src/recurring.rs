//! Tickets that are created again and again on a schedule (PLAN-13).

use crate::dates;
use crate::flow::WhichTeam;
use crate::model::*;
use crate::operation;
use crate::ops::{self, Changed, CreateIn, Fields};
use kernel::record::index;
use kernel::*;
use rules::repeat::{self, Every};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Rhythm {
    /// Every so many days.
    Days(u32),
    /// Every so many weeks, on these days. 0 is Monday, 6 is Sunday.
    Weeks { every: u32, on: Vec<u8> },
    /// Every so many months, on this day, or on the last one if the month is shorter.
    Months { every: u32, day: u8 },
}
impl Rhythm {
    fn rule(&self) -> Result<Every, Fault> {
        let wrong = Fault::invalid;
        Ok(match self {
            Rhythm::Days(n @ 1..=366) => Every::Days(*n),
            Rhythm::Weeks { every: every @ 1..=52, on } if !on.is_empty() && on.iter().all(|d| *d < 7) => {
                Every::Weeks { every: *every, on: on.iter().fold(0, |all, d| all | 1 << d) }
            }
            Rhythm::Months { every: every @ 1..=24, day: day @ 1..=31 } => {
                Every::Months { every: *every, day: u32::from(*day) }
            }
            Rhythm::Days(_) => return Err(wrong("Repeat after 1 to 366 days.")),
            Rhythm::Weeks { .. } => {
                return Err(wrong(
                    "Repeat after 1 to 52 weeks, on at least one day from 0 for Monday to 6 for Sunday.",
                ));
            }
            Rhythm::Months { .. } => return Err(wrong("Repeat after 1 to 24 months, on a day from 1 to 31.")),
        })
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Recurring {
    pub id: String,
    pub team: String,
    pub title: String,
    pub set: Value,
    pub rhythm: Rhythm,
    /// The first day, from which the rhythm is counted.
    pub from: String,
    /// The next day on which a ticket is created. Days begin at midnight UTC.
    pub next: String,
    /// Skip a time while the ticket before is still open.
    pub wait: bool,
    pub paused: bool,
    pub owner: String,
    /// The tickets it made, latest first, 20 at most.
    pub made: Vec<String>,
    /// Why no ticket came the last time, if something has to be changed first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    pub origin: Origin,
}
impl Record for Recurring {
    const TABLE: &'static str = "ticket_recurring";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("team", (&self.team, &self.next))]
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
crate::events! {
    Scheduled "ticket.schedule_saved" "Someone set up a ticket that repeats, or changed it." { schedule: String }
    Unscheduled "ticket.schedule_removed" "A ticket that repeated no longer does." { schedule: String }
    Repeated "ticket.repeated" "A ticket was created on its schedule." { schedule: String, ticket: String }
    Skipped "ticket.repeat_skipped" "A ticket was not created on its schedule, and why." { schedule: String, reason: Skip }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Skip {
    /// The one before is still open.
    StillOpen,
    /// Whoever set it up can no longer write to the team.
    NoAccess,
    /// Something it says is no longer possible, such as an assignee who has left. The schedule says what.
    Refused,
}
fn subject(id: &str) -> String {
    format!("schedule:{id}")
}
fn load(tx: &Tx, id: &str) -> Result<Recurring, Fault> {
    let r = tx.get::<Recurring>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such schedule"))?;
    tx.require(&r.scope(), Level::Write)?;
    Ok(r)
}
fn ticket(r: &Recurring) -> Result<CreateIn, Fault> {
    Ok(CreateIn {
        team: r.team.clone(),
        title: r.title.clone(),
        set: serde_json::from_value(r.set.clone())?,
        backlog: false,
        blocked_by: vec![],
        parent: None,
        found_while: None,
        unrelated: true,
        temporary_hours: None,
    })
}
/// The first day of the rhythm that is not before `day`.
fn on_or_after(r: &Recurring, day: i64) -> Result<i64, Fault> {
    Ok(repeat::next(&r.rhythm.rule()?, dates::parse(&r.from)?, day))
}
fn wake(tx: &mut Tx, r: &Recurring) -> Result<(), Fault> {
    if r.paused {
        return Ok(());
    }
    let at = dates::start(dates::parse(&r.next)?);
    tx.at("tickets.recurring", &r.scope(), json!({ "schedule": r.id, "day": r.next }), at).map(|_| ())
}

operation!(Save: SaveIn => Recurring, "recurring.save", "Repeat a ticket", "Creates a ticket like this one again and again, on the days you say. Give the identifier of a schedule to change it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SaveIn {
    /// Changes this one. Leave it out for a new one.
    #[serde(default)]
    pub schedule: Option<String>,
    pub team: String,
    pub title: String,
    /// What else each ticket says.
    #[serde(default)]
    pub set: Fields,
    pub rhythm: Rhythm,
    /// The first day, `YYYY-MM-DD`. Today, if left out.
    #[serde(default)]
    pub from: Option<String>,
    /// Skip a time while the ticket before is still open.
    #[serde(default)]
    pub wait: bool,
    #[serde(default)]
    pub paused: bool,
}
impl Command for Save {
    fn run(tx: &mut Tx, i: SaveIn) -> Result<Recurring, Fault> {
        let place = Scope::team(&i.team);
        tx.require(&place, Level::Write)?;
        let today = dates::of(tx.now());
        let old = i.schedule.as_ref().map(|id| load(tx, id)).transpose()?;
        if old.as_ref().is_some_and(|o| o.team != i.team) {
            return Err(Fault::invalid("A schedule stays with its team. Set up a new one in the other team."));
        }
        let from = i.from.unwrap_or_else(|| dates::text(today));
        dates::parse(&from)?;
        let set = serde_json::to_value(&i.set)?;
        let written = serde_json::to_string(&set)?;
        let mut r = Recurring {
            id: old.as_ref().map_or_else(|| tx.new_id()[..8].to_owned(), |o| o.id.clone()),
            team: i.team,
            title: ops::check_title(&i.title)?,
            set,
            rhythm: i.rhythm,
            next: from.clone(),
            from,
            wait: i.wait,
            paused: i.paused,
            // Whoever changes it answers for it from now on.
            owner: tx.actor().member.clone(),
            made: old.as_ref().map(|o| o.made.clone()).unwrap_or_default(),
            problem: None,
            origin: tx.origin(&place, &[&i.title, &written], old.as_ref().map(|o| &o.origin))?,
        };
        // One that no longer works can still be paused.
        if !r.paused {
            ops::check_new(tx, ticket(&r)?)?;
        }
        // A day whose ticket is there already is not used again.
        let done = old.as_ref().is_some_and(|o| !o.made.is_empty() && dates::parse(&o.next).is_ok_and(|n| n > today));
        r.next = dates::text(on_or_after(&r, if done { today + 1 } else { today })?);
        tx.put(&r)?;
        wake(tx, &r)?;
        tx.emit(&r.scope(), &subject(&r.id), &Scheduled { schedule: r.id.clone() })?;
        Ok(r)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichSchedule {
    pub schedule: String,
}
operation!(Get: WhichSchedule => Recurring, "recurring.get", "Repeating ticket", "One ticket that a team creates on a schedule: what it says, its days, the tickets it made, and why none came the last time if something has to be changed.");
impl Query for Get {
    fn run(v: &View, i: WhichSchedule) -> Result<Recurring, Fault> {
        v.get::<Recurring>(&i.schedule)?.ok_or_else(|| Fault::not_found("such schedule"))
    }
}
operation!(List: WhichTeam => Vec<Recurring>, "recurring.list", "Repeating tickets", "The tickets a team creates on a schedule, by when the next one comes.");
impl Query for List {
    fn run(v: &View, i: WhichTeam) -> Result<Vec<Recurring>, Fault> {
        v.require(&Scope::team(&i.team), Level::Read)?;
        Ok(v.by::<Recurring>("team", &(&i.team,), None, 200)?.items)
    }
}
pub struct Remove;
impl Operation for Remove {
    const NAME: &'static str = "recurring.remove";
    const TITLE: &'static str = "Stop repeating";
    const ABOUT: &'static str = "Removes a schedule. The tickets it created stay.";
    const DESTRUCTIVE: bool = true;
    type In = WhichSchedule;
    type Out = Changed;
}
impl Command for Remove {
    fn run(tx: &mut Tx, i: WhichSchedule) -> Result<Changed, Fault> {
        let r = load(tx, &i.schedule)?;
        tx.remove(&r)?;
        tx.emit(&r.scope(), &subject(&r.id), &Unscheduled { schedule: r.id.clone() })?;
        Ok(Changed {})
    }
}

/// Rings on a day of a schedule. If nobody rang for a while, one ticket is made and not many.
pub fn ring(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["schedule"].as_str().unwrap_or_default().to_owned();
    // A changed schedule has set a timer of its own.
    let Some(mut r) = tx.get::<Recurring>(&id)?.filter(|r| !r.paused && payload["day"] == json!(r.next)) else {
        return Ok(());
    };
    r.next = dates::text(on_or_after(&r, dates::of(tx.now()) + 1)?);
    let before = r.made.first().map(|t| tx.get::<Ticket>(t)).transpose()?.flatten();
    let owner = Actor::member(&r.owner, "system");
    let skip = if r.wait && before.is_some_and(|t| !t.category.is_closed()) {
        Some(Skip::StillOpen)
    } else if tx.level_for(&owner, &r.scope())? < Level::Write {
        Some(Skip::NoAccess)
    } else {
        None
    };
    r.problem = match skip {
        Some(Skip::NoAccess) => {
            Some("Whoever set it up can no longer write to the team. Someone who can has to save it again.".into())
        }
        Some(_) => None,
        None => match ops::check_new(tx, ticket(&r)?) {
            Ok(()) => None,
            Err(Fault::Refused(why)) => Some(why.message),
            Err(other) => return Err(other),
        },
    };
    let skip = skip.or(r.problem.as_ref().map(|_| Skip::Refused));
    if let Some(reason) = skip {
        tx.emit(&r.scope(), &subject(&r.id), &Skipped { schedule: r.id.clone(), reason })?;
    } else {
        let i = ticket(&r)?;
        let trusted = tx.is_trusted(&r.scope(), &r.origin)?;
        let make = |tx: &mut Tx| ops::create(tx, i, true);
        let mut t = if trusted { make(tx)? } else { tx.from_outside(make)? };
        t.created_by = Author { member: r.owner.clone(), client: None, run: None };
        tx.put(&t)?;
        r.made.insert(0, t.id.clone());
        r.made.truncate(20);
        tx.emit(&r.scope(), &subject(&r.id), &Repeated { schedule: r.id.clone(), ticket: t.id })?;
    }
    tx.put(&r)?;
    wake(tx, &r)
}
