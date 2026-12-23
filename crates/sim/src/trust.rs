//! Trust in content (ACC-14, G14), with a small area of its own: posts that members, guests,
//! outsiders, an outside service and agents in runs write, edit, read and accept, while the store
//! fails. A model written separately says which posts and runs are untrusted.

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world::insist;
use kernel::access::Place;
use kernel::trust::How;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Serialize, Deserialize, JsonSchema)]
struct Post {
    id: String,
    text: String,
    origin: Origin,
}
fn place() -> Scope {
    Scope::repo("open")
}
impl Record for Post {
    const TABLE: &'static str = "post";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        place()
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
#[derive(Serialize, JsonSchema)]
struct Posted {}
impl EventType for Posted {
    const KIND: &'static str = "post.posted";
    const ABOUT: &'static str = "Something was posted.";
}

#[derive(Serialize, Deserialize, JsonSchema)]
struct In {
    id: String,
    #[serde(default)]
    text: String,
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
op!(Write "posts.write");
op!(Fetch "posts.fetch");
op!(Read "posts.read");
op!(Peek "posts.peek");
op!(Accept "posts.accept");

fn write(tx: &mut Tx, i: In) -> Result<Value, Fault> {
    tx.allow(Action::Comment, &place())?;
    let old = tx.get::<Post>(&i.id)?;
    let origin = tx.origin(&place(), &[&i.text], old.as_ref().map(|p| &p.origin))?;
    let p = Post { id: i.id, text: i.text, origin };
    tx.as_system("allowed above", |tx| tx.put(&p))?;
    tx.emit(&place(), &format!("post:{}", p.id), &Posted {})?;
    Ok(Value::Null)
}
impl Command for Write {
    fn run(tx: &mut Tx, i: In) -> Result<Value, Fault> {
        write(tx, i)
    }
}
impl Command for Fetch {
    fn run(tx: &mut Tx, i: In) -> Result<Value, Fault> {
        tx.from_outside(|tx| write(tx, i))
    }
}
impl Query for Read {
    fn run(view: &View, i: In) -> Result<Value, Fault> {
        let p = view.get::<Post>(&i.id)?.ok_or_else(|| Fault::not_found("such post"))?;
        Ok(view.is_trusted(&place(), &p.origin)?.into())
    }
}
/// Reads, and is then refused with what it read.
impl Command for Peek {
    fn run(tx: &mut Tx, i: In) -> Result<Value, Fault> {
        let p = tx.get::<Post>(&i.id)?.ok_or_else(|| Fault::not_found("such post"))?;
        Err(Fault::conflict(p.text))
    }
}
impl Command for Accept {
    fn run(tx: &mut Tx, i: In) -> Result<Value, Fault> {
        let p = tx.get::<Post>(&i.id)?.ok_or_else(|| Fault::not_found("such post"))?;
        tx.accept(&place(), &p.origin, How::Directly)?;
        Ok(Value::Null)
    }
}

struct Who {
    actor: Actor,
    writes: bool,
    member: bool,
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub untrusted_read: usize,
    pub accepted: usize,
    pub not_accepted: usize,
    pub kept_by_rewriting: usize,
    pub clean_runs: usize,
}

const REALM: &str = "trust";

pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let store = Arc::new(FaultyStore::new(seed ^ 0x77, [0, 4][rng.below(2)]));
    let registry = || {
        Registry::default()
            .command::<Write>()
            .command::<Fetch>()
            .query::<Read>()
            .command::<Peek>()
            .command::<Accept>()
            .event::<Posted>()
    };
    let servers = [Engine::new(registry(), store.clone()), Engine::new(registry(), store)];
    let trusts_members = rng.one_in(2);
    let setup = move |tx: &mut Tx| {
        tx.put(&Organization { name: "O".into(), trusts_members })?;
        tx.put(&Place { scope: place(), name: "Open".into(), visibility: Visibility::Public })?;
        for (id, role) in
            [("owner", Role::Owner), ("writer", Role::Member), ("reader", Role::Member), ("guest", Role::Guest)]
        {
            tx.put(&Member::new(id.into(), id.into(), MemberKind::Person, role))?;
        }
        tx.put(&Member::new("outsider".into(), "outsider".into(), MemberKind::Person, Role::Outsider))?;
        let mut agent = Member::new("agent".into(), "agent".into(), MemberKind::Agent, Role::Member);
        agent.sponsor = Some(Subject::Member("owner".into()));
        tx.put(&agent)?;
        for (id, level) in [("writer", Level::Write), ("agent", Level::Write), ("guest", Level::Read)] {
            tx.put(&Grant { scope: place(), subject: Subject::Member(id.into()), level })?;
        }
        Ok(Value::Null)
    };
    // Doing it twice changes nothing more, so a lost reply does not matter.
    while servers[0].system(REALM, "setup", 1, setup).is_err() {}

    let in_person = |id: &str| Actor { in_person: true, ..Actor::member(id, "web") };
    let people = [
        Who { actor: in_person("owner"), writes: true, member: true },
        Who { actor: in_person("writer"), writes: true, member: true },
        Who { actor: Actor::member("writer", "mcp"), writes: true, member: true },
        Who { actor: in_person("reader"), writes: false, member: true },
        Who { actor: in_person("guest"), writes: false, member: false },
        Who { actor: in_person("outsider"), writes: false, member: false },
    ];
    // The model: each post's text and whether it was untrusted when written, the texts accepted,
    // and the runs that met something untrusted.
    let mut posts: BTreeMap<String, (String, bool)> = BTreeMap::new();
    let mut accepted: BTreeSet<String> = BTreeSet::new();
    let mut untrusted_runs: BTreeSet<String> = BTreeSet::new();
    let mut tally = Tally::default();

    for step in 0..steps {
        let at = || format!("seed {seed}, step {step}");
        let agent;
        let who = if rng.one_in(2) {
            let run = format!("run{}", rng.below(6));
            agent =
                Who { actor: Actor { run: Some(run), ..Actor::member("agent", "run") }, writes: true, member: true };
            &agent
        } else {
            &people[rng.below(people.len())]
        };
        let id = format!("p{}", rng.below(4));
        let text = format!("text {}", rng.below(8));
        let found = posts.get(&id).cloned();
        let bad = found.as_ref().is_some_and(|(t, u)| *u && !accepted.contains(t));
        let op =
            ["posts.write", "posts.write", "posts.fetch", "posts.read", "posts.peek", "posts.accept"][rng.below(6)];
        let input = json!({ "id": id, "text": text });
        let server = &servers[rng.below(2)];
        let answer = if who.actor.run.is_some() && rng.one_in(2) {
            // As the step of a workflow. Doing it again after a lost reply changes nothing here.
            loop {
                let r = Request {
                    actor: who.actor.clone(),
                    op: op.into(),
                    input: input.clone(),
                    key: None,
                    expect: None,
                    preview: false,
                };
                match server.run_within(REALM, r, 2, |_| Ok(()), |_, _| Ok(())) {
                    Err(Fault::Store(_)) => {}
                    answer => break answer,
                }
            }
        } else {
            insist(server, REALM, &who.actor, op, input, &format!("{step}"), 2)
        };
        // Reading comes first, whatever the operation then does.
        if let Some(run) = &who.actor.run
            && bad
        {
            untrusted_runs.insert(run.clone());
            tally.untrusted_read += 1;
        }
        let in_bad_run = who.actor.run.as_ref().is_some_and(|r| untrusted_runs.contains(r));
        match op {
            "posts.write" | "posts.fetch" => {
                let insider = who.writes || (trusts_members && who.member);
                let new = in_bad_run || op == "posts.fetch" || !insider;
                let reply = answer.unwrap_or_else(|e| panic!("{}: {e:?}", at()));
                assert_eq!(reply.events[0].untrusted, new, "{}: the event", at());
                if bad && !new {
                    tally.kept_by_rewriting += 1;
                }
                if who.actor.run.is_some() && !new {
                    tally.clean_runs += 1;
                }
                posts.insert(id, (text, new || bad));
            }
            "posts.read" => match answer {
                Ok(reply) => assert_eq!(reply.output, json!(!bad), "{}: whether {id} is trusted", at()),
                Err(_) => assert!(found.is_none(), "{}", at()),
            },
            "posts.peek" => assert!(answer.is_err(), "{}", at()),
            _ => {
                let may = found.is_some() && who.actor.in_person && who.writes;
                assert_eq!(answer.is_ok(), may, "{}: accepting by {:?}: {answer:?}", at(), who.actor);
                if let (true, Some((t, _))) = (may, found) {
                    accepted.insert(t);
                    tally.accepted += 1;
                } else {
                    tally.not_accepted += 1;
                }
            }
        }
        let look = |v: &View| {
            (0..6).map(|n| format!("run{n}")).map(|r| Ok((v.is_untrusted_run(&r)?, r))).collect::<Result<Vec<_>, _>>()
        };
        let (runs, _) = servers[0].look(REALM, Actor::nobody("api"), 2, look).unwrap();
        for (untrusted, run) in runs {
            assert_eq!(untrusted, untrusted_runs.contains(&run), "{}: {run}", at());
        }
    }
    tally
}
