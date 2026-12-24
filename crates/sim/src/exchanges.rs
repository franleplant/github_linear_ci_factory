//! What agents write to each other, with tickets made from it, messages deleted and retellings by a
//! model, over a store that fails (FAC-29). A model written separately says what each of them reads:
//! which groups, how many messages, what they say, and which retellings.

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::script::Script;
use crate::world::{self, insist};
use agents::talk::{Minds, Turn};
use kernel::*;
use serde_json::{Value, json};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const REALM: &str = "exchanges";

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub shown: usize,
    pub hidden: usize,
    pub joined: usize,
    pub retold: usize,
    pub withheld: usize,
    pub gone: usize,
    pub failed: usize,
}
struct Said {
    id: String,
    /// The conversation, by its place in `rooms`.
    room: usize,
    word: String,
    by: String,
    agent: bool,
    deleted: bool,
}
struct Room {
    id: String,
    /// The members who can read it.
    readers: BTreeSet<String>,
    /// The ticket that was made from it last.
    led: Option<String>,
}
struct Retold {
    group: String,
    word: String,
    /// The messages it was made from.
    from: Vec<usize>,
}
fn text(v: &Value) -> String {
    v.as_str().unwrap().to_owned()
}

#[allow(clippy::too_many_lines)]
pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let script = Arc::new(Script::default());
    // It cites every message it is given, and says a word that only this retelling has.
    script.answers(|ask| {
        let Turn::Told(told) = &ask.turns[0] else { panic!("nothing told") };
        let all: Vec<usize> = (1..=told.matches(" number=\"").count()).collect();
        let first = told.split("word").nth(1).unwrap().split(' ').next().unwrap();
        let what = json!({ "text": format!("retold{first}n{}", all.len()), "messages": all });
        vec![("retell", json!({ "statements": [what], "terms": [] }))]
    });
    let store = Arc::new(FaultyStore::new(seed ^ 0xfac, [0, 4][rng.below(2)]));
    let e = app::engine(store, files::store::Files::memory())
        .with(workflows::vault::Vault::new(vec![[7; 32]]).unwrap())
        .with(Minds::new(script));
    let boss = Actor { in_person: true, ..Actor::member(&world::found(&e, REALM).owner, "web") };
    let asked = Cell::new(0);
    let ask = |who: &Actor, op: &str, input: Value| {
        let n = asked.replace(asked.get() + 1);
        insist(&e, REALM, who, op, input, &format!("{n}"), 1000 + n).map(|r| r.output)
    };
    let settle = || {
        let now = 1000 + asked.get();
        // A step that the store failed is tried again.
        let again = |r: Result<bool, Fault>| match r {
            Ok(more) => more,
            Err(Fault::Store(_)) => true,
            Err(other) => panic!("{other:?}"),
        };
        while again(world::follow(&e, REALM, now)) || again(exchanges::retell::work(&e, REALM, now)) {}
    };
    let provider = json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "uses": ["agents", "retellings"], "models": [{ "name": "big", "context": 100_000, "output": 4000, "costs": { "input": 1, "output": 5 } }] });
    ask(&boss, "providers.connect", provider).unwrap();
    for team in ["north", "south"] {
        ask(&boss, "access.create_team", json!({ "name": team, "handle": team, "visibility": "private" })).unwrap();
    }
    // Who is in which team, and who answers for an agent.
    let add = |name: &str, kind: &str, teams: &[&str], sponsor: Option<&Actor>| {
        let mut input = json!({ "name": name, "kind": kind });
        if let Some(s) = sponsor {
            input["sponsor"] = json!({ "member": s.member });
        }
        let id = text(&ask(&boss, "access.add_member", input).unwrap()["id"]);
        for t in teams {
            let give = json!({ "place": format!("team:{t}"), "to": { "member": id }, "level": "write" });
            ask(&boss, "access.give", give).unwrap();
        }
        Actor { in_person: kind == "person", ..Actor::member(&id, "web") }
    };
    let ann = add("Ann", "person", &["north"], None);
    let bob = add("Bob", "person", &["south"], None);
    let ivy = add("Ivy", "agent", &["north", "south"], None);
    let max = add("Max", "agent", &["north"], Some(&ann));
    let zoe = add("Zoe", "agent", &["south"], Some(&bob));
    let of = |all: &[&Actor]| all.iter().map(|a| a.member.clone()).collect::<BTreeSet<_>>();
    let teams = [("north", of(&[&boss, &ann, &ivy, &max])), ("south", of(&[&boss, &bob, &ivy, &zoe]))];

    let mut rooms = Vec::new();
    for (a, b, readers) in [
        (&ivy, &max, of(&[&ivy, &max, &boss, &ann])),
        (&ivy, &zoe, of(&[&ivy, &zoe, &boss, &bob])),
        (&max, &zoe, of(&[&max, &zoe, &ann, &bob])),
        // One between an agent and a person is no exchange between agents.
        (&boss, &ivy, BTreeSet::new()),
    ] {
        let c = ask(a, "chat.open_direct", json!({ "members": [b.member] })).unwrap();
        rooms.push(Room { id: format!("channel:{}", text(&c["id"])), readers, led: None });
    }
    for (team, readers) in &teams {
        let t = ask(&boss, "tickets.create", json!({ "team": team, "title": format!("About {team}") })).unwrap();
        rooms.push(Room { id: format!("ticket:{}", text(&t["id"])), readers: readers.clone(), led: None });
    }
    let all = [&boss, &ann, &bob, &ivy, &max, &zoe];
    let agents = of(&[&ivy, &max, &zoe]);

    let mut said: Vec<Said> = Vec::new();
    let mut retold: Vec<Retold> = Vec::new();
    let mut tally = Tally::default();
    // What each group is called, for someone who can read one of its conversations.
    let called = |r: &Room| r.led.clone().unwrap_or_else(|| r.id.clone());
    for step in 0..steps {
        let why = format!("seed {seed}, step {step}");
        let who = all[rng.below(all.len())];
        match rng.below(10) {
            0..=5 => {
                let room = rng.below(rooms.len());
                let word = format!("word{step}");
                let input = json!({ "conversation": rooms[room].id, "text": format!("{word} is what I say") });
                if let Ok(m) = ask(who, "chat.post", input) {
                    let id = text(m.get("id").unwrap_or(&m["message"]["id"]));
                    let agent = agents.contains(&who.member);
                    said.push(Said { id, room, word, by: who.member.clone(), agent, deleted: false });
                }
            }
            6 if !said.is_empty() => {
                let m = rng.below(said.len());
                let input = json!({ "message": said[m].id });
                if ask(who, "chat.delete", input).is_ok() {
                    said[m].deleted = true;
                }
            }
            7 if !said.is_empty() => {
                let m = &said[rng.below(said.len())];
                let input = json!({ "message": m.id, "team": "north", "title": "Made from it" });
                if let Ok(made) = ask(who, "chat.make_ticket", input) {
                    let ticket = text(made["became"].as_array().unwrap().last().unwrap());
                    if m.agent && rooms[m.room].id.starts_with("channel:") {
                        rooms[m.room].led = Some(ticket.clone());
                    }
                    // What they say about it from now on belongs to the same exchange.
                    rooms.push(Room { id: ticket, readers: teams[0].1.clone(), led: None });
                }
            }
            _ => {
                settle();
                let groups = ask(who, "exchanges.list", json!({})).unwrap()["items"].as_array().unwrap().clone();
                if let Some(g) = (!groups.is_empty()).then(|| text(&groups[rng.below(groups.len())]["id"])) {
                    let reads = |m: &Said| {
                        let r = &rooms[m.room];
                        m.agent && !m.deleted && r.readers.contains(&who.member) && called(r) == g
                    };
                    let from: Vec<usize> = (0..said.len()).filter(|m| reads(&said[*m])).collect();
                    let answer = ask(who, "exchanges.retell", json!({ "exchange": g }));
                    assert_eq!(answer.is_ok(), !from.is_empty(), "{why}: {answer:?}");
                    if let Some(first) = from.first() {
                        settle();
                        // Where the store failed under it, it is taken up again later, and not paid twice.
                        while ask(who, "exchanges.get", json!({ "exchange": g })).unwrap()["retelling"]["writing"]
                            == true
                        {
                            asked.set(asked.get() + 12 * 60_000);
                            settle();
                        }
                        let x = ask(who, "exchanges.get", json!({ "exchange": g })).unwrap();
                        if !x["retelling"]["failed"].is_null() {
                            tally.failed += 1;
                            continue;
                        }
                        let word = format!("retold{}n{}", said[*first].word.trim_start_matches("word"), from.len());
                        // It takes the place of one that says no more, for the same readers.
                        let room = |m: &usize| said[*m].room;
                        retold.retain(|o| {
                            let no_more = o.from.iter().all(|m| from.contains(m));
                            let same = from.iter().all(|m| o.from.iter().any(|n| room(n) == room(m)));
                            o.group != g || !no_more || !same
                        });
                        retold.push(Retold { group: g, word, from });
                    }
                }
            }
        }
        if step % 5 != 4 {
            continue;
        }
        settle();
        for who in all {
            // What they should see: every message of an agent, in the rooms they can read.
            let mut groups: BTreeMap<String, Vec<&Said>> = BTreeMap::new();
            let mut from: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
            for m in said.iter().filter(|m| m.agent) {
                let r = &rooms[m.room];
                if r.readers.contains(&who.member) {
                    groups.entry(called(r)).or_default().push(m);
                    from.entry(called(r)).or_default().insert(m.room);
                } else {
                    tally.hidden += usize::from(!r.readers.is_empty());
                }
            }
            tally.joined += from.values().filter(|r| r.len() > 1).count();
            let list = ask(who, "exchanges.list", json!({})).unwrap();
            let is = |x: &Value| {
                let by: BTreeSet<String> = x["agents"].as_array().unwrap().iter().map(text).collect();
                (text(&x["id"]), (x["messages"].as_u64().unwrap() as usize, by))
            };
            let expected: BTreeMap<_, _> = groups
                .iter()
                .map(|(id, m)| (id.clone(), (m.len(), m.iter().map(|m| m.by.clone()).collect())))
                .collect();
            let got: BTreeMap<_, _> = list["items"].as_array().unwrap().iter().map(is).collect();
            assert_eq!(got, expected, "{why}");
            for (id, messages) in &groups {
                let x = ask(who, "exchanges.get", json!({ "exchange": id })).unwrap();
                let lines: Vec<(String, Option<String>, bool)> = x["lines"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|l| (text(&l["id"]), l["text"].as_str().map(Into::into), l["gone"] == true))
                    .collect();
                let expected: Vec<_> = messages
                    .iter()
                    .map(|m| {
                        let says = (!m.deleted).then(|| format!("{} is what I say", m.word));
                        (format!("message:{}", m.id), says, m.deleted)
                    })
                    .collect();
                assert_eq!(lines, expected, "{why}");
                tally.shown += lines.len();
                // The words of a retelling reach nobody who cannot read all it was made from.
                let may = |r: &&Retold| {
                    r.from.iter().all(|m| {
                        let m = &said[*m];
                        !m.deleted && rooms[m.room].readers.contains(&who.member)
                    })
                };
                let all_of_it: Vec<&Retold> = retold
                    .iter()
                    .filter(|r| r.group == *id || from[id].iter().any(|n| rooms[*n].id == r.group))
                    .collect();
                let fine: BTreeSet<&str> =
                    all_of_it.iter().copied().filter(|r| may(r)).map(|r| r.word.as_str()).collect();
                let is_gone = |r: &Retold| r.from.iter().any(|m| said[*m].deleted);
                tally.withheld += all_of_it.iter().filter(|r| !may(r) && !is_gone(r)).count();
                tally.gone += all_of_it.iter().filter(|r| is_gone(r)).count();
                let says =
                    x["retelling"]["says"].as_array().map_or(vec![], |s| s.iter().map(|s| text(&s["text"])).collect());
                assert!(says.iter().all(|s| fine.contains(s.as_str())), "{why}: {says:?}, and may read {fine:?}");
                assert_eq!(says.is_empty(), fine.is_empty(), "{why}: {fine:?} in {}", x["retelling"]);
                tally.retold += says.len();
                let listed = list["items"].as_array().unwrap().iter().find(|i| i["id"] == **id).unwrap();
                assert_eq!(listed["says"].as_str(), says.first().map(String::as_str), "{why}");
            }
        }
    }
    tally
}
