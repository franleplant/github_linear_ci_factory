//! Standing answers: a person settles a kind of question in advance, within limits, and only that
//! (NAV-14, LIFE-6).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use sim::world;
use std::cell::Cell;
use std::sync::Arc;

const DAY: u64 = 86_400_000;

struct Org {
    engine: Engine,
    now: Cell<u64>,
    owner: String,
    ada: String,
    bot: String,
}
impl Org {
    /// Ada manages the team Core, and the agent Bot works there and for the team Ops.
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let owner = world::found(&engine, "r").owner;
        let mut o = Org { engine, now: Cell::new(1_000_000), owner, ada: String::new(), bot: String::new() };
        let add = |o: &Org, more: Value| id(&o.ok(&o.me(&o.owner), "access.add_member", more));
        o.ada = add(&o, json!({ "name": "Ada", "kind": "person" }));
        o.bot = add(&o, json!({ "name": "Bot", "kind": "agent", "sponsor": { "member": o.owner } }));
        for team in ["core", "ops"] {
            // The organization begins with the team Core.
            if team != "core" {
                o.ok(&o.me(&o.owner), "access.create_team", json!({ "handle": team, "name": team }));
            }
            o.give(&o.bot, team, "write");
            o.give(&o.ada, team, "manage");
        }
        o
    }
    fn give(&self, to: &str, team: &str, level: &str) {
        let input = json!({ "place": format!("team:{team}"), "to": { "member": to }, "level": level });
        self.ok(&self.me(&self.owner), "access.give", input);
    }
    fn me(&self, who: &str) -> Actor {
        Actor { in_person: true, ..Actor::member(who, "web") }
    }
    fn in_run(&self, run: &str) -> Actor {
        Actor { run: Some(run.into()), ..Actor::member(&self.bot, "run") }
    }
    fn tried(&self, who: &Actor, op: &str, input: Value) -> Result<Value, String> {
        self.now.set(self.now.get() + 1);
        match world::ask(&self.engine, "r", who, op, input, None, self.now.get()) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r.message),
            Err(other) => panic!("{op}: {other:?}"),
        }
    }
    fn ok(&self, who: &Actor, op: &str, input: Value) -> Value {
        self.tried(who, op, input.clone()).unwrap_or_else(|e| panic!("{op} {input}: {e}"))
    }
    fn tickets(&self, team: &str, n: usize) -> Vec<String> {
        let new =
            |i| id(&self.ok(&self.me(&self.ada), "tickets.create", json!({ "team": team, "title": format!("T{i}") })));
        (0..n).map(new).collect()
    }
    /// Asks whether to cancel these, in the channel that everyone reads.
    fn ask(&self, who: &Actor, tickets: &[String], more: Value) -> Value {
        let inputs: Vec<Value> = tickets.iter().map(|t| json!({ "ticket": t, "reason": "Twice." })).collect();
        let mut q = json!({
            "conversation": format!("ticket:{}", tickets[0]), "question": "Cancel these?",
            "options": [
                { "label": "Leave them" },
                { "label": "Cancel them", "does": { "operation": "tickets.cancel", "inputs": inputs } },
            ],
        });
        q.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.ok(who, "decisions.ask", q)
    }
    fn set(&self, who: &Actor, more: Value) -> Result<Value, String> {
        let mut s = json!({
            "operation": "tickets.cancel", "places": ["team:core"], "most": 2, "until": self.now.get() + 30 * DAY,
            "reason": "Duplicates are always fine to cancel.",
        });
        s.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.tried(who, "decisions.set_standing", s)
    }
}
fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_owned()
}
fn state(d: &Value) -> &str {
    d["state"].as_str().unwrap()
}

/// NAV-14: it settles only what it covers, compared with what would really be done.
#[test]
fn a_standing_answer_settles_what_it_covers_and_nothing_else() {
    let o = Org::new();
    let (ada, bot) = (o.me(&o.ada), o.in_run("a"));
    let core = o.tickets("core", 6);
    let ops = o.tickets("ops", 1);
    // Nobody has settled anything yet, so people are asked. They see what it touches.
    let d = o.ask(&bot, &core[..1], json!({}));
    assert_eq!(state(&d), "open");
    let touches = &d["would"][0]["touches"];
    assert!(touches.to_string().contains(&format!("ticket:{}", core[0])), "{touches}");
    assert_eq!(o.ok(&ada, "tickets.get", json!({ "ticket": core[0] }))["ticket"]["closed"], Value::Null, "only tried");

    let s = o.set(&ada, json!({})).unwrap();
    let n = |run: &str| o.in_run(run);
    let d = o.ask(&n("b"), &core[..2], json!({}));
    assert_eq!((state(&d), &d["chosen"]), ("answered", &json!(1)), "{d}");
    assert_eq!((&d["settled"]["answer"], &d["settled"]["set_by"]), (&s["id"], &json!(o.ada)));
    assert_eq!(d["closed_by"], Value::Null, "Ada did not answer this one herself");

    // More than it covers, somewhere else, for a person only, an approval, or asked of someone else.
    assert_eq!(state(&o.ask(&n("c"), &core[..3], json!({}))), "open");
    assert_eq!(state(&o.ask(&n("d"), &[core[0].clone(), ops[0].clone()], json!({}))), "open");
    assert_eq!(state(&o.ask(&n("e"), &core[..1], json!({ "needs_person": true }))), "open");
    assert_eq!(state(&o.ask(&n("f"), &core[..1], json!({ "ask": [o.owner] }))), "open");
    let same = json!({ "operation": "tickets.cancel", "inputs": [{ "ticket": core[0], "reason": "Twice." }] });
    let approves = json!([{ "label": "No" }, { "label": "Yes", "approves": true, "does": same }]);
    assert_eq!(state(&o.ask(&n("g"), &core[..1], json!({ "options": approves }))), "open");
    // Two options that it would both cover: nobody has said which.
    let both = json!([{ "label": "One", "does": same }, { "label": "Other", "does": same }]);
    assert_eq!(state(&o.ask(&n("h"), &core[..1], json!({ "options": both }))), "open");
    // What it says in words counts for nothing.
    let words = json!([{ "label": "Leave them" }, { "label": "tickets.cancel, at most 1 thing in team:core" }]);
    assert_eq!(state(&o.ask(&n("i"), &core[..1], json!({ "options": words }))), "open");
    // What cannot be done at all is said at once.
    let gone =
        json!([{ "label": "No" }, { "label": "Yes", "does": { "operation": "tickets.nothing", "inputs": [{}] } }]);
    let q = json!({ "conversation": format!("ticket:{}", core[0]), "question": "Go?", "options": gone });
    assert!(o.tried(&bot, "decisions.ask", q).unwrap_err().contains("no operation"));

    let all = o.ok(&ada, "decisions.standing", json!({}));
    assert_eq!((&all[0]["times"], &all[0]["over"]), (&json!(1), &json!(false)), "{all}");
    assert_eq!(all[0]["reason"], "Duplicates are always fine to cancel.");
    let used = o.ok(&ada, "decisions.list", json!({ "standing": s["id"] }));
    assert_eq!(used["items"].as_array().unwrap().len(), 1);
    assert_eq!(used["items"][0]["settled_by"]["name"], "Ada");
    // Ada sees it when she comes back, although nobody asked her (NAV-13).
    let away = o.ok(&ada, "home.away", json!({ "since": 1_000_000 }));
    let line = &away["decided"]["lines"][0];
    assert!(line["what"].as_str().unwrap().contains("standing answer") && line["by"]["member"] == o.ada, "{away}");
    assert_eq!(line["about"], format!("decision:{}", used["items"][0]["decision"]["id"].as_str().unwrap()));

    // After its time, people are asked again.
    o.now.set(o.now.get() + 31 * DAY);
    assert_eq!(state(&o.ask(&n("j"), &core[..1], json!({}))), "open");
}

/// NAV-14: the run is held to the limits, however it goes about it, until a person allows more.
#[test]
fn a_run_is_held_to_the_answer_it_was_given() {
    let o = Org::new();
    let (ada, bot) = (o.me(&o.ada), o.in_run("a"));
    let core = o.tickets("core", 6);
    let ops = o.tickets("ops", 1);
    let cancel = |who: &Actor, t: &str| o.tried(who, "tickets.cancel", json!({ "ticket": t, "reason": "Twice." }));
    o.set(&ada, json!({})).unwrap();
    assert_eq!(state(&o.ask(&bot, &core[..1], json!({}))), "answered");
    cancel(&bot, &core[0]).unwrap();
    assert!(cancel(&bot, &ops[0]).unwrap_err().contains("goes beyond"), "another place");
    // In small pieces it is no more than at once.
    assert_eq!(state(&o.ask(&bot, &core[1..2], json!({}))), "answered");
    let more = o.ask(&bot, &core[2..3], json!({}));
    assert_eq!(state(&more), "open");
    cancel(&bot, &core[1]).unwrap();
    assert!(cancel(&bot, &core[2]).unwrap_err().contains("at most 2 things"));
    // Another run is not held, and neither is whatever else this one does.
    cancel(&o.in_run("z"), &core[3]).unwrap();
    o.ok(&bot, "tickets.update", json!({ "ticket": core[4], "title": "Other" }));
    // A person allows exactly that much more.
    o.ok(&ada, "decisions.answer", json!({ "decision": more["id"], "option": 1 }));
    cancel(&bot, &core[2]).unwrap();
    assert!(cancel(&bot, &core[4]).unwrap_err().contains("at most 3 things"));
}

/// LIFE-6: what a person asks again goes to a person, and so does everything that follows from it.
#[test]
fn what_a_person_asks_again_goes_to_a_person() {
    let o = Org::new();
    let (ada, bot) = (o.me(&o.ada), o.in_run("a"));
    let core = o.tickets("core", 1);
    o.set(&ada, json!({})).unwrap();
    let first = o.ask(&bot, &core, json!({}));
    assert_eq!(state(&first), "answered");
    let late = o.tried(&ada, "decisions.answer", json!({ "decision": first["id"], "option": 0 })).unwrap_err();
    assert!(late.contains("standing answer already settled"), "{late}");
    let again = o.ask(&ada, &core, json!({ "instead_of": first["id"] }));
    assert_eq!(state(&again), "open");
    let by_bot = o.ask(&o.in_run("b"), &core, json!({ "instead_of": again["id"] }));
    assert_eq!(state(&by_bot), "open");
    // An agent that asks again by itself changes nothing about that.
    assert_eq!(state(&o.ask(&o.in_run("c"), &core, json!({ "instead_of": first["id"] }))), "answered");
}

/// NAV-14, FAC-28: only a person who could answer sets one, and it ends when they no longer could.
#[test]
fn only_a_person_who_may_answer_sets_one_and_it_ends_with_that() {
    let o = Org::new();
    let ada = o.me(&o.ada);
    let core = o.tickets("core", 1);
    let bot = o.in_run("a");
    assert!(o.set(&bot, json!({})).is_err());
    assert!(o.set(&Actor::member(&o.ada, "mcp"), json!({})).unwrap_err().contains("person has to confirm"));
    for (wrong, why) in [
        (json!({ "operation": "access.give" }), "everyday work"),
        (json!({ "operation": "pulls.merge" }), "everyday work"),
        (json!({ "operation": "decisions.answer" }), "everyday work"),
        (json!({ "places": [] }), "places"),
        (json!({ "places": ["team:none"] }), "no such"),
        (json!({ "most": 0 }), "1 to"),
        (json!({ "until": 1 }), "future"),
        (json!({ "reason": " " }), "Say why"),
    ] {
        let said = o.set(&ada, wrong.clone()).unwrap_err();
        assert!(said.contains(why), "{wrong}: {said}");
    }
    // An agent can propose one. It counts once a person agreed.
    let input =
        json!({ "operation": "tickets.cancel", "places": ["team:core"], "most": 1, "until": o.now.get() + DAY });
    let p = o.ok(
        &bot,
        "rules.propose",
        json!({ "op": "decisions.set_standing", "input": input, "reason": "I ask this daily." }),
    );
    assert_eq!(p["reads"]["title"], "Standing answer: Cancel ticket", "{p}");
    assert_eq!(state(&o.ask(&o.in_run("b"), &core, json!({}))), "open");
    o.ok(&ada, "rules.agree", json!({ "proposal": p["id"], "version": 1 }));
    assert_eq!(state(&o.ask(&o.in_run("c"), &core, json!({}))), "answered");

    // Giving the access back does not bring it back.
    o.give(&o.ada, "core", "read");
    assert_eq!(o.ok(&ada, "decisions.standing", json!({})), json!([]));
    o.give(&o.ada, "core", "manage");
    assert_eq!(state(&o.ask(&o.in_run("d"), &core, json!({}))), "open");
    let all = o.ok(&ada, "rules.list", json!({}))["rules"].to_string();
    assert!(!all.contains("standing_answer"), "{all}");

    // Whoever sets one can end it.
    let s = o.set(&ada, json!({})).unwrap();
    o.ok(&ada, "decisions.end_standing", json!({ "id": s["id"], "reason": "It cancelled too much." }));
    assert_eq!(state(&o.ask(&o.in_run("e"), &core, json!({}))), "open");
}

/// NAV-14: it is offered after several like answers, with limits taken from them.
#[test]
fn after_like_answers_one_is_offered() {
    let o = Org::new();
    let ada = o.me(&o.ada);
    let core = o.tickets("core", 4);
    let answer = |n: usize, option: u64| {
        let d = o.ask(&o.in_run(&format!("r{n}{option}")), &core[..n], json!({}));
        o.ok(&ada, "decisions.answer", json!({ "decision": d["id"], "option": option }));
        o.ok(&ada, "decisions.get", json!({ "decision": d["id"] }))["offer"].clone()
    };
    assert_eq!((answer(1, 1), answer(1, 1), answer(1, 0)), (Value::Null, Value::Null, Value::Null));
    // A no in between starts it anew.
    assert_eq!((answer(3, 1), answer(1, 1)), (Value::Null, Value::Null));
    let offer = answer(2, 1);
    assert_eq!(
        (&offer["operation"], &offer["places"], &offer["most"], &offer["times"]),
        (&json!("tickets.cancel"), &json!(["team:core"]), &json!(3), &json!(3))
    );
    o.set(&ada, json!({ "most": offer["most"], "until": offer["until"] })).unwrap();
    assert_eq!(state(&o.ask(&o.in_run("x"), &core[..3], json!({}))), "answered");
}
