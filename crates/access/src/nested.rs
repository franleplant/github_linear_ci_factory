//! Teams inside teams (ACC-15). What a team was given reaches the teams inside it, which
//! `kernel::access` works out whenever it decides. This is how a team gets there.

use crate::model::*;
use crate::teams::{Managers, RAISING, forget_of, holds_own, reason, remember, team};
use kernel::access::{Within, names};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PlaceTeamIn {
    /// The handle of the team to place, such as `payments`.
    pub team: String,
    /// The handle of the team it goes inside of. Leave it out to take the team out of the one it is
    /// inside of now.
    #[serde(default)]
    pub inside: Option<String>,
    /// Why, if it leaves a team. Those who lose access are shown it. An agent has to say.
    #[serde(default)]
    pub why: Option<String>,
}
/// What someone can do at a place, before and after.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReachChange {
    pub member: String,
    pub before: names::LevelName,
    pub after: names::LevelName,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PlaceChange {
    pub place: Scope,
    /// Who can do more there.
    pub gain: Vec<ReachChange>,
    /// Who can do less there.
    pub lose: Vec<ReachChange>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TeamMoved {
    pub team: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside: Option<String>,
    /// Where people's and agents' access changes. The first 200 changes.
    pub changes: Vec<PlaceChange>,
    /// Whether there are more changes than those.
    pub more: bool,
    /// At how many more places access changes that you cannot see.
    pub unseen: usize,
}
operation!(PlaceTeam: PlaceTeamIn => TeamMoved, "access.place_team", "Put team inside another", "Puts a team inside another one, so that everyone in it also has what the other was given, or takes it out again. The answer says who gains and who loses access to what. Ask for a preview to see that first.", DESTRUCTIVE);
impl Command for PlaceTeam {
    fn run(tx: &mut Tx, i: PlaceTeamIn) -> Result<TeamMoved, Fault> {
        let place = team(tx, &i.team)?;
        let old = tx.as_system("whoever manages the team may take it out of wherever it is", |v| {
            Ok(v.get::<Within>(&i.team)?.map(|w| w.outer))
        })?;
        if let Some(outer) = &i.inside {
            let outer = team(tx, outer)?;
            tx.allow(Action::ChangeAccess, &outer.scope)?;
            if old != i.inside && holds_own(tx, me(tx)?.filter(Member::is_agent).as_ref(), &i.team)? {
                return Err(forbidden(RAISING));
            }
        }
        // A team leaves by the word of whoever manages it, or the team it is inside of.
        if old.is_some() || i.inside.is_none() {
            let by_itself = tx.allow(Action::ChangeAccess, &place.scope);
            if let (Err(_), Some(old)) = (&by_itself, &old) {
                tx.allow(Action::ChangeAccess, &Scope::team(old))?;
            } else {
                by_itself?;
            }
        }
        if old == i.inside {
            return Ok(TeamMoved { team: i.team, inside: i.inside, changes: vec![], more: false, unseen: 0 });
        }
        let why = reason(tx, i.why.as_deref(), old.is_some())?;
        if let Some(outer) = &i.inside
            && let Some(between) = rules::teams::circle(&i.team, &tx.teams_around(outer)?)
        {
            return Err(would_circle(tx, &i.team, between)?);
        }

        let people: Vec<String> = tx.everyone_in(&i.team)?.into_iter().collect();
        let managers = Managers::of(tx, &people, None)?;
        let who = affected(tx, &i.team, people)?;
        let mut places = BTreeSet::new();
        for outer in old.iter().chain(&i.inside) {
            places.extend(reached(tx, outer)?);
        }
        let before = levels(tx, &who, &places)?;
        tx.as_system("decided above", |tx| match &i.inside {
            Some(outer) => tx.put(&Within { team: i.team.clone(), outer: outer.clone() }),
            None => match tx.get::<Within>(&i.team)? {
                Some(w) => tx.remove(&w),
                None => Ok(()),
            },
        })?;
        managers.still(tx)?;
        let after = levels(tx, &who, &places)?;

        let subject = format!("team:{}", i.team);
        let as_team = Subject::Team(i.team.clone());
        if let Some(out_of) = old {
            let from = Scope::team(&out_of);
            let had = tx.level_of_team(&out_of, &from)?.max(Level::Read);
            remember(tx, (&from, &as_team), (had, Level::None), true, why)?;
            tx.emit(&from, &subject, &TeamTakenOut { team: i.team.clone(), out_of })?;
        }
        if let Some(inside) = i.inside.clone() {
            let to = Scope::team(&inside);
            forget_of(tx, &to, &as_team)?;
            tx.emit(&to, &subject, &TeamPlaced { team: i.team.clone(), inside })?;
        }
        let (changes, more, unseen) = compare(tx, &before, &after)?;
        Ok(TeamMoved { team: i.team, inside: i.inside, changes, more, unseen })
    }
}

/// Says no and shows the circle, from the team through those between, without the names of teams that whoever asks cannot see.
fn would_circle(v: &View, team: &String, between: &[String]) -> Result<Fault, Fault> {
    let circle: Vec<&String> = [team].into_iter().chain(between).collect();
    let mut named = Vec::new();
    for t in circle.iter().chain([&team]) {
        named.push(v.get::<kernel::Place>(&Scope::team(t).0)?.map(|p| p.name));
    }
    let of = |n: usize| named[n].as_deref().unwrap_or("a team you cannot see");
    let text = match circle.len() {
        1 => "A team cannot be inside itself.".to_owned(),
        n => {
            let rest: Vec<String> = (1..n).map(|k| format!("is inside {}", of(k + 1))).collect();
            format!("{} cannot go inside {}, because {} {}.", of(0), of(1), of(1), rest.join(", which "))
        }
    };
    let shown: Vec<_> = circle.iter().zip(&named).map(|(t, n)| n.as_ref().map(|_| t)).collect();
    Ok(Fault::conflict(text).with(serde_json::json!({ "circle": shown })))
}

/// Those in the team, and the agents that they or the team answer for, who never have more than them.
pub(crate) fn affected(v: &View, team: &str, people: Vec<String>) -> Result<BTreeSet<String>, Fault> {
    v.as_system("whose access changes, and what is shown of it is filtered", |v| {
        let mut all: BTreeSet<String> = people.iter().cloned().collect();
        let teams = v.teams_inside(team)?;
        let sponsors = people.iter().map(|p| ("member", p)).chain(teams.iter().map(|t| ("team", t)));
        for sponsor in sponsors {
            all.extend(v.by::<Member>("sponsor", &sponsor, None, usize::MAX)?.items.into_iter().map(|m| m.id));
        }
        Ok(all)
    })
}
/// Every place that a team was given something in, by itself or through those around it.
pub(crate) fn reached(v: &View, team: &str) -> Result<BTreeSet<Scope>, Fault> {
    v.as_system("where access changes, and what is shown of it is filtered", |v| {
        let mut all = BTreeSet::new();
        for t in v.teams_around(team)? {
            all.extend(v.by::<Grant>("subject", &("team", &t), None, usize::MAX)?.items.into_iter().map(|g| g.scope));
        }
        Ok(all)
    })
}
pub(crate) type Levels = BTreeMap<Scope, BTreeMap<String, Level>>;
pub(crate) fn levels(v: &View, who: &BTreeSet<String>, places: &BTreeSet<Scope>) -> Result<Levels, Fault> {
    let mut all = Levels::new();
    for p in places {
        let mut there = BTreeMap::new();
        for id in who {
            there.insert(id.clone(), v.level_for(&Actor::member(id, "system"), p)?);
        }
        all.insert(p.clone(), there);
    }
    Ok(all)
}
/// What changed where, whether that was too much to list, and at how many places that the actor
/// cannot see.
pub(crate) fn compare(v: &View, before: &Levels, after: &Levels) -> Result<(Vec<PlaceChange>, bool, usize), Fault> {
    const MOST: usize = 200;
    let (mut changes, mut more, mut unseen) = (Vec::new(), false, 0);
    let mut left = MOST;
    for (place, was) in before {
        let mut change = PlaceChange { place: place.clone(), gain: vec![], lose: vec![] };
        let changed = was.iter().map(|(id, b)| (id, *b, after[place][id])).filter(|(_, b, a)| a != b);
        let mut any = false;
        let is_seen = v.get::<kernel::Place>(&place.0)?.is_some();
        for (member, b, a) in changed {
            any = true;
            if !is_seen {
                break;
            }
            if left == 0 {
                more = true;
                break;
            }
            left -= 1;
            let one = ReachChange { member: member.clone(), before: b.into(), after: a.into() };
            if a > b { change.gain.push(one) } else { change.lose.push(one) }
        }
        unseen += usize::from(any && !is_seen);
        if !change.gain.is_empty() || !change.lose.is_empty() {
            changes.push(change);
        }
    }
    Ok((changes, more, unseen))
}
