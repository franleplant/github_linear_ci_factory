//! What runs read and where they write (FAC-13, FAC-27), with a small area of its own: runs read and
//! write notes at places, while who can read those places keeps changing and the store fails. A model
//! written separately says what each run read and who can read what, by asking about everyone.

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world::insist;
use kernel::access::{Place, TeamMember};
use kernel::reads::Publishing;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Serialize, Deserialize, JsonSchema)]
struct Note {
    at: Scope,
    origin: Origin,
}
impl Record for Note {
    const TABLE: &'static str = "note";
    type Key = String;
    fn key(&self) -> String {
        self.at.0.clone()
    }
    fn scope(&self) -> Scope {
        self.at.clone()
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
struct In {
    #[serde(default)]
    from: Option<Scope>,
    #[serde(default)]
    to: Option<Scope>,
    /// Save it the way that areas save what someone may do with less than write access.
    #[serde(default)]
    as_system: bool,
}
macro_rules! op {
    ($name:ident $op:literal) => {
        struct $name;
        impl Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $op;
            const ABOUT: &'static str = "For the simulation.";
            type In = In;
            type Out = Value;
        }
    };
}
op!(Write "notes.write");
op!(See "notes.see");
op!(Peek "notes.peek");
op!(Tell "notes.send");

fn see(v: &View, i: &In) -> Result<(), Fault> {
    if let Some(from) = &i.from {
        v.get::<Note>(&from.0)?;
    }
    Ok(())
}
impl Command for Write {
    fn run(tx: &mut Tx, i: In) -> Result<Value, Fault> {
        see(tx, &i)?;
        let Some(at) = i.to else { return Ok(Value::Null) };
        let note = Note { origin: tx.origin(&at, &["text"], None)?, at };
        if i.as_system {
            tx.as_system("for the simulation", |tx| tx.put(&note))?;
        } else {
            tx.put(&note)?;
        }
        Ok(Value::Null)
    }
}
impl Query for See {
    fn run(v: &View, i: In) -> Result<Value, Fault> {
        see(v, &i)?;
        Ok(Value::Null)
    }
}
/// Reads, and is then refused.
impl Command for Peek {
    fn run(tx: &mut Tx, i: In) -> Result<Value, Fault> {
        see(tx, &i)?;
        Err(Fault::conflict("It said this."))
    }
}
/// Tells an outside service.
impl Command for Tell {
    fn run(tx: &mut Tx, _: In) -> Result<Value, Fault> {
        tx.may_tell(None)?;
        Ok(Value::Null)
    }
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub written: usize,
    pub written_elsewhere: usize,
    pub refused: usize,
    pub allowed: usize,
    pub approved: usize,
    pub known: usize,
    pub unknown: usize,
}

const REALM: &str = "leaks";
const PLACES: usize = 5;
const PEOPLE: [(&str, Role); 5] = [
    ("owner", Role::Owner),
    ("admin", Role::Admin),
    ("member", Role::Member),
    ("other", Role::Member),
    ("guest", Role::Guest),
];

/// The model of who can read what.
#[derive(Clone, Default)]
struct World {
    seen_by: BTreeMap<usize, u64>,
    given: BTreeSet<(usize, String)>,
    team: BTreeSet<String>,
    published: BTreeSet<(usize, Option<usize>)>,
}
impl World {
    fn reads(&self, who: &str, role: Role, at: usize) -> bool {
        let given = self.given.contains(&(at, who.into()))
            || (self.team.contains(who) && self.given.contains(&(at, "team".into())));
        match self.seen_by[&at] {
            0 => true,
            _ if role == Role::Outsider => false,
            1 => given || role != Role::Guest,
            2 => given || matches!(role, Role::Owner | Role::Admin),
            _ => given,
        }
    }
    fn everyone_who_reads(&self, to: usize, from: usize) -> bool {
        let all = PEOPLE.into_iter().chain([("nobody", Role::Outsider)]);
        all.into_iter().all(|(who, role)| !self.reads(who, role, to) || self.reads(who, role, from))
    }
}
fn at(n: usize) -> Scope {
    Scope::repo(&format!("p{n}"))
}
fn insist_on(e: &Engine, change: impl Fn(&mut Tx) -> Result<(), Fault> + Clone + Send + 'static) {
    loop {
        let change = change.clone();
        match e.system(REALM, "change", 1, move |tx| change(tx).map(|()| Value::Null)) {
            Err(Fault::Store(_)) => {}
            answer => return drop(answer.unwrap()),
        }
    }
}

fn change(rng: &mut Rng, e: &Engine, w: &mut World) {
    let place = rng.below(PLACES);
    match rng.below(6) {
        0 => {
            let seen_by = rng.below(4);
            w.seen_by.insert(place, seen_by as u64);
            insist_on(e, move |tx| {
                let visibility =
                    [Visibility::Public, Visibility::Organization, Visibility::Private, Visibility::Sealed][seen_by];
                tx.put(&Place { scope: at(place), name: format!("Place {place}"), visibility })
            });
        }
        1..=3 => {
            let who = ["owner", "admin", "member", "other", "guest", "team"][rng.below(6)];
            let give = w.given.insert((place, who.into()));
            if !give {
                w.given.remove(&(place, who.into()));
            }
            insist_on(e, move |tx| {
                let subject = if who == "team" { Subject::Team("team".into()) } else { Subject::Member(who.into()) };
                let g = Grant { scope: at(place), subject, level: Level::Read };
                if give { tx.put(&g) } else { tx.remove(&g) }
            });
        }
        4 => {
            let who = PEOPLE[rng.below(5)].0;
            let join = w.team.insert(who.into());
            if !join {
                w.team.remove(who);
            }
            insist_on(e, move |tx| {
                let m = TeamMember { team: "team".into(), member: who.into() };
                if join { tx.put(&m) } else { tx.remove(&m) }
            });
        }
        _ => {
            let to = Some(rng.below(PLACES + 1)).filter(|n| *n < PLACES);
            let allow = w.published.insert((place, to));
            if !allow {
                w.published.remove(&(place, to));
            }
            insist_on(e, move |tx| {
                let to = to.map_or(Scope("outside".into()), at);
                let p = Publishing {
                    from: at(place),
                    workflow: "w".into(),
                    to,
                    by: kernel::Actor::member("owner", "web").author(),
                    at: 1,
                };
                if allow { tx.put(&p) } else { tx.remove(&p) }
            });
        }
    }
}

pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let every = [0, 4][rng.below(2)];
    let store = Arc::new(FaultyStore::new(seed ^ 0x1eaf, every));
    let registry = || Registry::default().command::<Write>().query::<See>().command::<Peek>().command::<Tell>();
    let servers = [Engine::new(registry(), store.clone()), Engine::new(registry(), store)];
    insist_on(&servers[0], |tx| {
        for (id, role) in PEOPLE {
            tx.put(&Member::new(id.into(), id.into(), MemberKind::Person, role))?;
        }
        // Does the work of the runs, and can read and write everywhere itself.
        tx.put(&Member::new("worker".into(), "worker".into(), MemberKind::Person, Role::Member))?;
        for n in 0..PLACES {
            tx.put(&Place { scope: at(n), name: format!("Place {n}"), visibility: Visibility::Sealed })?;
            tx.put(&Grant { scope: at(n), subject: Subject::Member("worker".into()), level: Level::Write })?;
            tx.put(&Note { at: at(n), origin: tx.origin(&at(n), &["text"], None)? })?;
        }
        // Runs 0 to 2 are of the workflow that places can allow to publish.
        (0..3).try_for_each(|n| tx.begin_run(&format!("run{n}"), "w"))
    });
    let mut w = World { seen_by: (0..PLACES).map(|n| (n, 3)).collect(), ..World::default() };
    // What each run read, apart from what anyone could read at that moment.
    let mut read: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    let mut tally = Tally::default();
    for _ in 0..12 {
        change(&mut rng, &servers[0], &mut w);
    }
    for step in 0..steps {
        let server = &servers[rng.below(2)];
        if rng.one_in(3) {
            change(&mut rng, server, &mut w);
            continue;
        }
        let run = rng.below(6);
        let from = rng.one_in(3).then_some(rng.below(PLACES));
        let to = rng.below(PLACES);
        let approver = PEOPLE[rng.below(5)];
        let approver = rng.one_in(5).then_some(approver);
        let actor = Actor {
            run: Some(format!("run{run}")),
            approved_by: approver.map(|a| a.0.into()),
            ..Actor::member("worker", "run")
        };
        let op = ["notes.write", "notes.write", "notes.write", "notes.see", "notes.peek", "notes.send"][rng.below(6)];
        let from = from.filter(|_| op != "notes.send");
        let input = json!({ "from": from.map(at), "to": at(to), "as_system": rng.one_in(2) });
        let answer = if every == 0 && rng.one_in(2) {
            let r = Request { actor, op: op.into(), input, key: None, expect: None, preview: false };
            server.run_within(REALM, r, 2, |_| Ok(()), |_, _| Ok(()))
        } else {
            insist(server, REALM, &actor, op, input, &format!("{step}"), 2)
        };
        let all = read.entry(run).or_default();
        // Reading comes first, and counts whatever the operation then does.
        all.extend(from.filter(|f| w.seen_by[f] != 0));
        let where_to = (op == "notes.write").then_some(to);
        let excepted = |f: usize| {
            (run < 3 && w.published.contains(&(f, where_to)))
                || approver.is_some_and(|(who, role)| w.reads(who, role, f))
        };
        let covered = |f: usize| where_to.is_some_and(|to| to == f || w.everyone_who_reads(to, f));
        let why = format!("seed {seed}, step {step}: {op} to {to} by run{run}, which read {all:?}: {answer:?}");
        match (op, answer) {
            ("notes.see", a) => drop(a.expect(&why)),
            ("notes.peek", a) => assert!(a.is_err(), "{why}"),
            (_, Ok(_)) => {
                assert!(all.iter().all(|f| covered(*f) || excepted(*f)), "{why}");
                tally.written += 1;
                tally.written_elsewhere += usize::from(all.iter().any(|f| Some(*f) != where_to && covered(*f)));
                let needed = |f: &&usize| !covered(**f);
                tally.allowed += usize::from(approver.is_none() && all.iter().any(|f| needed(&f)));
                tally.approved += usize::from(approver.is_some() && all.iter().any(|f| needed(&f)));
            }
            (_, Err(Fault::Refused(r))) => {
                assert_eq!(r.detail["leaks"], true, "{why}");
                // It may refuse more than it has to only where everyone in the organization can read
                // the result, because then it does not go through everyone.
                let strict = |f: usize| where_to.is_none_or(|to| w.seen_by[&to] > 1) && !covered(f);
                let broad = where_to.is_some_and(|to| w.seen_by[&to] <= 1);
                assert!(all.iter().any(|f| !excepted(*f) && (strict(*f) || broad)), "{why}");
                tally.refused += 1;
            }
            (_, Err(_)) => panic!("{why}"),
        }
        // Each person sees the record of exactly the runs that read nothing the person cannot read now.
        for (who, role) in PEOPLE {
            let name = format!("run{run}");
            let seen = loop {
                let name = name.clone();
                match server.look(REALM, Actor::member(who, "session"), 2, move |v| v.may_know_run(&name)) {
                    Ok((seen, _)) => break seen,
                    Err(Fault::Store(_)) => {}
                    Err(f) => panic!("{why}: {f:?}"),
                }
            };
            let all = &read[&run];
            assert_eq!(seen, all.iter().all(|f| w.reads(who, role, *f)), "{why}: whether {who} may see its record");
            *(if seen { &mut tally.known } else { &mut tally.unknown }) += usize::from(!all.is_empty());
        }
        let names: Vec<String> = (0..6).map(|n| format!("run{n}")).collect();
        let look = move |v: &View| names.iter().map(|r| v.read_by_run(r)).collect::<Result<Vec<_>, _>>();
        let kept = loop {
            if let Ok((kept, _)) = servers[0].look(REALM, Actor::nobody("system"), 2, look.clone()) {
                break kept;
            }
        };
        for (n, kept) in kept.into_iter().enumerate() {
            let model: BTreeSet<Scope> = read.get(&n).into_iter().flatten().map(|f| at(*f)).collect();
            assert_eq!(kept, model, "seed {seed}, step {step}: what run{n} read");
        }
    }
    tally
}
