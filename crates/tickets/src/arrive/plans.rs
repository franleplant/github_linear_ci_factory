//! Projects and cycles that come from another service. Tickets find their milestones and cycles by
//! what these were called there, so a plan arrives before the work in it.

use super::Beginning;
use crate::cycles::{self, Cycle, Ended};
use crate::dates;
use crate::model::*;
use crate::projects::{self, Milestone, Project, ProjectChanged, ProjectCreated, ProjectState};
use kernel::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArrivingProject {
    pub by: String,
    pub name: String,
    pub goal: String,
    pub state: ProjectState,
    pub lead: Option<String>,
    pub start: Option<String>,
    pub target: Option<String>,
    /// With identifiers from [`milestone`].
    pub milestones: Vec<Milestone>,
}
/// The identifier here for a milestone there. It follows from what it is called there, so tickets
/// can say it without looking it up.
pub fn milestone(key: &str) -> String {
    format!("m{}", &kernel::log::sha256_hex(key.as_bytes())[..11])
}

pub fn project(v: &View, id: &str) -> Result<Option<ArrivingProject>, Fault> {
    Ok(v.get::<Project>(&id.to_owned())?.map(|p| ArrivingProject {
        by: p.created_by.member,
        name: p.name,
        goal: p.goal,
        state: p.state,
        lead: p.lead,
        start: p.start,
        target: p.target,
        milestones: p.milestones,
    }))
}
/// Makes a project of what arrived, or brings the one that did before up to date.
pub fn save_project(tx: &mut Tx, id: Option<&str>, b: &Beginning, a: ArrivingProject) -> Result<String, Fault> {
    let old = id.map(|id| tx.get::<Project>(&id.to_owned())).transpose()?.flatten();
    let name = match a.name.trim() {
        "" => "Without a name".to_owned(),
        n => n.chars().take(200).collect(),
    };
    let mut p = match &old {
        Some(p) => p.clone(),
        None => {
            let id = tx.new_id()[..8].to_owned();
            let place = projects::place(&id);
            projects::make_place(tx, &place, &name, std::slice::from_ref(&b.team), None)?;
            Project {
                origin: tx.origin(&place, &[], None)?,
                id,
                name: String::new(),
                goal: String::new(),
                teams: vec![b.team.clone()],
                lead: None,
                state: ProjectState::Planned,
                start: None,
                target: None,
                milestones: vec![],
                initiative: None,
                after: vec![],
                health: None,
                created_by: b.by.clone(),
                created_at: b.at,
                changed_at: b.at,
                ended_at: None,
                state_by: None,
                state_at: None,
                wanted: 0,
            }
        }
    };
    if p.state != a.state {
        // It was said elsewhere, and who said it there does not come along.
        (p.state_by, p.state_at) = (None, None);
    }
    let day = |d: Option<String>| d.filter(|d| dates::parse(d).is_ok());
    if name != p.name && old.is_some() {
        projects::rename_place(tx, &p.scope(), &name)?;
    }
    (p.name, p.goal, p.state) = (name, a.goal, a.state);
    (p.start, p.target) = (day(a.start), day(a.target));
    if p.start.is_some() && p.target.is_some() && p.start > p.target {
        p.start = None;
    }
    let lead = a.lead.as_ref().map(|m| tx.get::<Member>(m)).transpose()?.flatten();
    p.lead = lead.filter(|m| m.active).map(|m| m.id);
    let gone: Vec<String> =
        p.milestones.iter().map(|m| m.id.clone()).filter(|m| !a.milestones.iter().any(|n| n.id == *m)).collect();
    p.milestones = a.milestones.into_iter().map(|m| Milestone { date: day(m.date), ..m }).collect();
    p.ended_at = if p.state.over() { p.ended_at.or(Some(tx.now())) } else { None };
    if old.as_ref() == Some(&p) {
        return Ok(p.id);
    }
    projects::leave_milestones(tx, &p.id, &gone)?;
    p.origin = tx.origin(&p.scope(), &[&p.name, &p.goal], old.as_ref().map(|o| &o.origin))?;
    let subject = format!("project:{}", p.id);
    if old.is_some() {
        p.changed_at = tx.now();
        if let Some(o) = old.as_ref().filter(|o| o.goal != p.goal) {
            crate::direction::goal_changed(tx, o, &p, None)?;
        }
        tx.emit(&p.scope(), &subject, &ProjectChanged { project: p.id.clone(), fields: vec![] })?;
    } else {
        tx.emit(&p.scope(), &subject, &ProjectCreated { project: p.id.clone() })?;
    }
    tx.put(&p)?;
    Ok(p.id)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArrivingCycle {
    /// Its number there, or 0 for the one after the last.
    pub number: u32,
    /// The first and the last day.
    pub first_day: String,
    pub last_day: String,
}
pub fn cycle(v: &View, id: &str) -> Result<Option<ArrivingCycle>, Fault> {
    let c = v.get::<Cycle>(&id.to_owned())?;
    Ok(c.map(|c| ArrivingCycle { number: c.number, first_day: c.start, last_day: c.end }))
}
/// Finds the team's cycle that begins on the same day, or makes one. Cycles of a team follow each
/// other, in days and in numbers, so one that does not fit among the others is refused.
pub fn save_cycle(tx: &mut Tx, id: Option<&str>, team: &str, a: &ArrivingCycle) -> Result<String, Fault> {
    let (first, last) = (dates::parse(&a.first_day)?, dates::parse(&a.last_day)?);
    if first > last {
        return Err(Fault::invalid("It ends before it begins. Correct one of the dates."));
    }
    let known = cycles::all(tx, team, usize::MAX)?;
    let same = known.iter().find(|c| Some(&*c.id) == id || c.start == a.first_day).cloned();
    if let (None, Some(c)) = (id, &same) {
        return Ok(c.id.clone());
    }
    let mine = same.as_ref().map_or("", |c| &c.id);
    let fits = |n: u32| {
        known.iter().filter(|c| c.id != mine).all(|c| match c.number.cmp(&n) {
            std::cmp::Ordering::Less => c.end < a.first_day,
            std::cmp::Ordering::Greater => c.start > a.last_day,
            std::cmp::Ordering::Equal => false,
        })
    };
    // Those of another service need not count in the order of their days.
    let next = known.first().map_or(1, |c| c.number + 1);
    let number = match &same {
        Some(c) => Some(c.number).filter(|n| fits(*n)),
        None => [a.number, next].into_iter().find(|n| *n > 0 && fits(*n)),
    };
    let Some(number) = number else {
        return Err(Fault::conflict(
            "Its days are also in another cycle of this team, or come before its first one, and cycles here follow each other.",
        ));
    };
    let today = dates::text(dates::of(tx.now()));
    let c = Cycle {
        id: format!("{team}-{number}"),
        team: team.into(),
        number,
        start: a.first_day.clone(),
        end: a.last_day.clone(),
        capacity: same.as_ref().and_then(|c| c.capacity),
        // What was finished in it is counted as its tickets arrive.
        ended: same
            .as_ref()
            .and_then(|c| c.ended.clone())
            .or_else(|| (a.last_day < today && same.is_none()).then_some(Ended { finished: 0, rolled_over: 0 })),
    };
    if same.as_ref() == Some(&c) {
        return Ok(c.id);
    }
    tx.put(&c)?;
    tx.emit(&c.scope(), &format!("cycle:{}", c.id), &cycles::CyclesPlanned { team: team.into() })?;
    cycles::next_bell(tx, team)?;
    Ok(c.id)
}
/// A ticket that arrives finished counts in a cycle that was over before it came.
pub(super) fn count(tx: &mut Tx, old: Option<&Ticket>, new: &Ticket) -> Result<(), Fault> {
    let of = |t: &Ticket| t.cycle.clone().filter(|_| t.category == Category::Done);
    let (was, is) = (old.and_then(of), of(new));
    if was == is {
        return Ok(());
    }
    for (id, up) in [(was, false), (is, true)] {
        let Some(mut c) = id.map(|id| tx.get::<Cycle>(&id)).transpose()?.flatten() else { continue };
        if let Some(e) = &mut c.ended {
            e.finished = if up { e.finished + 1 } else { e.finished.saturating_sub(1) };
            tx.put(&c)?;
        }
    }
    Ok(())
}
