//! A test that passes and fails on the same contents gets a ticket by itself (CI-8), in a team whose
//! members may know about it.

use kernel::access::{Grant, Place, Subject, TeamMember};
use kernel::{Event, EventType, Fault, Level, Scope, Tx, View, Visibility};
use tickets::ops::{CreateIn, Fields};
use workflows::model::{TestUnreliable, Workflow};
use workflows::results::Unsteady;

/// How many tests a ticket names.
const NAMED: usize = 20;

pub fn on_unreliable(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.kind != TestUnreliable::KIND {
        return Ok(());
    }
    let text = |name: &str| e.data[name].as_str().unwrap_or_default().to_owned();
    let (workflow, step) = (text("workflow"), text("step"));
    tx.as_system("an unreliable test gets a ticket, whoever's run showed it", |tx| {
        let Some(w) = tx.get::<Workflow>(&workflow)? else { return Ok(()) };
        // One ticket for all that one run brought to light: they often have one cause.
        let mut new = tx.list::<Unsteady>(&(&workflow, &step), None, usize::MAX)?.items;
        new.retain(|u| u.ticket.is_none());
        let Some(first) = new.first() else { return Ok(()) };
        let Some(team) = team(tx, &w)? else { return Ok(()) };
        let title = match new.len() {
            1 => format!("{} passes and fails on the same contents", short(&first.test)),
            n => format!("{n} tests of {} pass and fail on the same contents", short(&w.name)),
        };
        let mut about = format!(
            "On commit {} this passed in run:{} and failed in run:{}, with nothing changed between.\n",
            first.contents.commit, first.passed_in, first.failed_in
        );
        for u in new.iter().take(NAMED) {
            about.push_str(&format!("\n- `{}`", short(&u.test).replace('`', "'")));
        }
        if new.len() > NAMED {
            about.push_str(&format!("\n- and {} more", new.len() - NAMED));
        }
        let on_team = tx.get::<TeamMember>(&(team.clone(), w.owner.clone()))?.is_some();
        let set = Fields {
            description: Some(about),
            kind: Some("bug".into()),
            assignee: on_team.then(|| w.owner.clone()),
            ..Fields::default()
        };
        let i = CreateIn {
            team,
            title,
            set,
            backlog: false,
            blocked_by: vec![],
            parent: None,
            found_while: None,
            unrelated: true,
            temporary_hours: None,
        };
        let ticket = tickets::ops::create(tx, i, true)?.id;
        for u in new {
            tx.put(&Unsteady { ticket: Some(ticket.clone()), ..u })?;
        }
        Ok(())
    })
}
fn short(name: &str) -> String {
    let line = name.lines().next().unwrap_or_default();
    if line.chars().count() > 120 { line.chars().take(119).chain(['…']).collect() } else { line.to_owned() }
}

/// The team that is told: the workflow's own, or else one that can see where the test is, first of all one
/// that whoever answers for the workflow is in. None if no team fits, and then the list of unreliable
/// tests is where it is found.
fn team(v: &View, w: &Workflow) -> Result<Option<String>, Fault> {
    if let Some(("team", id)) = w.place.0.split_once(':') {
        return Ok(Some(id.to_owned()));
    }
    let own: Vec<String> =
        v.by::<TeamMember>("member", &(&w.owner,), None, 100)?.items.into_iter().map(|m| m.team).collect();
    let given = v.list::<Grant>(&(&w.place.0,), None, usize::MAX)?.items;
    let given: Vec<String> = given
        .into_iter()
        .filter(|g| g.level >= Level::Read)
        .filter_map(|g| if let Subject::Team(t) = g.subject { Some(t) } else { None })
        .collect();
    if let Some(t) = given.iter().find(|t| own.contains(t)).or(given.first()) {
        return Ok(Some(t.clone()));
    }
    let everyone = w.place == Scope::org()
        || v.get::<Place>(&w.place.0)?
            .is_some_and(|p| matches!(p.visibility, Visibility::Organization | Visibility::Public));
    Ok(if everyone { own.into_iter().next() } else { None })
}
