//! What else gives access, for reviews of it (ACC-16): secrets, outside services, and programs that
//! people connected.

use ::access::reviews::{Kind, Reached, Source, Sources, Thing, reaches_of};
use kernel::*;

pub fn sources() -> Sources {
    Sources(vec![
        Source { prefix: "secret", list: secrets, end: end_secret },
        Source { prefix: "connection", list: services, end: end_service },
        Source { prefix: "program", list: programs, end: end_program },
    ])
}
fn rest(id: &str) -> String {
    id.split_once(':').map_or(id, |(_, rest)| rest).to_owned()
}

fn secrets(v: &View) -> Result<Vec<Thing>, Fault> {
    let all = v.list::<workflows::secrets::Secret>(&(), None, usize::MAX)?.items;
    let thing = |s: workflows::secrets::Secret| {
        // One of the organization can be used in all of it, unless it names places.
        let places = if s.only_for.is_empty() { vec![s.place.clone()] } else { s.only_for };
        Thing {
            id: format!("secret:{}", s.id),
            kind: Kind::Secrets,
            name: s.target.map_or_else(|| s.name.clone(), |t| format!("{} ({t})", s.name)),
            of: None,
            place: Some(s.place),
            from: Some(s.set_by.member),
            since: Some(s.set_at),
            last_used: s.used_at,
            reaches: places.into_iter().take(50).map(|place| Reached { place, level: Level::Write }).collect(),
        }
    };
    Ok(all.into_iter().map(thing).collect())
}
fn end_secret(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    workflows::secrets::remove_by_id(tx, &rest(id))
}

fn services(v: &View) -> Result<Vec<Thing>, Fault> {
    let mut all = Vec::new();
    for c in v.list::<agents::connections::Connection>(&(), None, usize::MAX)?.items {
        let place = agents::connections::place(&c.id);
        let given = v.list::<Grant>(&(&place.0,), None, usize::MAX)?.items;
        let from = Some(c.connected_by.member);
        all.push(Thing {
            id: place.0.clone(),
            kind: Kind::Connections,
            name: c.name,
            of: None,
            from,
            since: Some(c.at),
            last_used: c.used_at.max(c.heard_at),
            // Who can use it says how far it reaches.
            reaches: given
                .into_iter()
                .filter_map(|g| match g.subject {
                    Subject::Team(t) => Some(Reached { place: Scope::team(&t), level: g.level }),
                    Subject::Member(_) => None,
                })
                .take(50)
                .collect(),
            place: Some(place),
        });
    }
    Ok(all)
}
fn end_service(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    let which = agents::connections::Which { connection: rest(id) };
    <agents::connections::Disconnect as Command>::run(tx, which).map(|_| ())
}

fn programs(v: &View) -> Result<Vec<Thing>, Fault> {
    let mut all = Vec::new();
    for c in v.list::<connect::Connection>(&(), None, usize::MAX)?.items {
        let tokens = v.by::<kernel::access::Token>("client", &(&c.id,), None, 10)?.items;
        let reaches = reaches_of(v, &c.member, &c.caps)?;
        all.push(Thing {
            id: format!("program:{}", c.id),
            kind: Kind::Connections,
            name: c.name,
            from: Some(c.member.clone()),
            of: Some(c.member),
            place: None,
            since: Some(c.created),
            last_used: tokens.iter().filter_map(|t| t.last_used).max(),
            reaches,
        });
    }
    Ok(all)
}
fn end_program(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    <connect::Remove as Command>::run(tx, connect::RemoveIn { connection: rest(id) }).map(|_| ())
}
