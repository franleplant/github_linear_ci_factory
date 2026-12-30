//! Fewer questions (NAV-14, LIFE-6): a person settles a kind of question in advance, within limits, and
//! only that; and a question goes to whoever can answer it.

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

/// NAV-14: a question comes with where the agent looked, and with what a person answered before.
#[test]
fn a_question_comes_with_what_is_known_already() {
    let o = Org::new();
    let (ada, bot) = (o.me(&o.ada), o.in_run("a"));
    let core = o.tickets("core", 1);
    let ops = o.tickets("ops", 1);
    let ask = |on: &str, question: &str, looked: &[&str]| {
        let options = json!([{ "label": "Drop it" }, { "label": "Keep it" }]);
        let q = json!({ "conversation": format!("ticket:{on}"), "question": question, "options": options, "looked_up": looked });
        id(&o.ok(&bot, "decisions.ask", q))
    };
    let get = |d: &str| o.ok(&ada, "decisions.get", json!({ "decision": d }));
    let first = ask(&core[0], "May I drop the old table?", &["The ticket does not say.", " "]);
    assert_eq!(get(&first)["decision"]["looked_up"], json!(["The ticket does not say."]));
    assert_eq!(get(&first)["decided_before"], Value::Null, "nobody answered it yet");
    o.ok(&ada, "decisions.answer", json!({ "decision": first, "option": 1, "comment": "Reports use it." }));

    let again = get(&ask(&ops[0], "May I drop the old table now?", &[]));
    let before = &again["decided_before"];
    assert_eq!(before.as_array().map(Vec::len), Some(1), "{again}");
    assert_eq!((&before[0]["option"], &before[0]["comment"]), (&json!("Keep it"), &json!("Reports use it.")));
    assert_eq!(before[0]["about"], json!(format!("decision:{first}")));
    assert_eq!(get(&ask(&core[0], "Which color should the logo have?", &[]))["decided_before"], Value::Null);
    // What the agent could not have read is not held against it.
    let owner = o.me(&o.owner);
    o.ok(&owner, "access.create_team", json!({ "handle": "secret", "name": "Secret" }));
    o.ok(&owner, "access.change_team", json!({ "team": "secret", "visibility": "private" }));
    o.give(&o.ada, "secret", "manage");
    let hidden = o.tickets("secret", 1);
    let options = json!([{ "label": "Two" }, { "label": "Three" }]);
    let q = json!({ "conversation": format!("ticket:{}", hidden[0]), "question": "How many islands do we buy?", "options": options });
    let d = id(&o.ok(&owner, "decisions.ask", q.clone()));
    o.ok(&ada, "decisions.answer", json!({ "decision": d, "option": 1 }));
    let later = ask(&ops[0], "How many islands do we buy?", &[]);
    assert_eq!(get(&later)["decided_before"], Value::Null);
    let theirs = id(&o.ok(&owner, "decisions.ask", q));
    assert_eq!(get(&theirs)["decided_before"][0]["option"], "Three");
}

/// NAV-14, G8: a question comes with what is already written about it, where both sides can read that.
#[test]
fn a_question_comes_with_the_answer_that_is_written_down() {
    let o = Org::new();
    let (ada, owner, bot) = (o.me(&o.ada), o.me(&o.owner), o.in_run("a"));
    o.ok(&owner, "access.create_team", json!({ "handle": "secret", "name": "Secret" }));
    o.ok(&owner, "access.change_team", json!({ "team": "secret", "visibility": "private" }));
    o.give(&o.ada, "secret", "manage");
    let write = |team: &str, title: &str, text: &str| {
        let d = o.ok(&ada, "documents.create", json!({ "team": team, "title": title, "text": text }));
        format!("document:{}", id(&d))
    };
    let rules = write(
        "core",
        "Rules of the harbour",
        "Lights go on at six.\n\nNo ferry leaves until the fog lifts, whoever asks.",
    );
    let hidden = write("secret", "Exceptions", "The ferry may leave before the fog lifts if the mayor is aboard.");
    write("core", "Paint", "The ferry is painted in spring.");
    let old = write("core", "Old rules", "The ferry leaves in any fog.");
    o.ok(&ada, "documents.archive", json!({ "document": old.strip_prefix("document:").unwrap(), "archived": true }));
    let on = o.tickets("core", 1).remove(0);
    let ask = |who: &Actor, question: &str| {
        // What whoever asks says about it is no answer.
        let to = format!("ticket:{on}");
        o.ok(who, "chat.post", json!({ "conversation": to, "text": "The ferry wants to leave before the fog lifts" }));
        let options = json!([{ "label": "Yes" }, { "label": "No" }]);
        let q = json!({ "conversation": to, "question": question, "options": options });
        id(&o.ok(who, "decisions.ask", q))
    };
    let known = |who: &Actor, d: &str| {
        while find::follow::work(&o.engine, "r", o.now.get()).unwrap() {}
        o.tried(who, "search.known", json!({ "question": format!("decision:{d}") }))
    };
    let names = |v: Value| -> Vec<String> {
        v["passages"].as_array().unwrap().iter().map(|p| p["about"].as_str().unwrap().to_owned()).collect()
    };
    let d = ask(&bot, "May the ferry leave before the fog lifts?");
    let found = known(&ada, &d).unwrap();
    let said: String =
        found["passages"][0]["text"].as_array().unwrap().iter().map(|t| t["text"].as_str().unwrap()).collect();
    assert!(said.contains("No ferry leaves until the fog lifts"), "{found}");
    // Ada could read the exception, and the agent could not, so Ada is not told that it could have known.
    assert_eq!(names(found), [rules]);
    // What Ada asks can rest on both. Whoever cannot read one hears nothing of it.
    let hers = ask(&ada, "Can a ferry leave before fog lifts?");
    assert!(names(known(&ada, &hers).unwrap()).contains(&hidden));
    assert!(!names(known(&bot, &hers).unwrap()).contains(&hidden));
    assert!(names(known(&ada, &ask(&bot, "Which colour suits the lighthouse?")).unwrap()).is_empty());
    // Once it is answered, nobody has to look.
    o.ok(&ada, "decisions.answer", json!({ "decision": d, "option": 1 }));
    assert!(names(known(&ada, &d).unwrap()).is_empty());
    assert!(known(&ada, "none").unwrap_err().contains("There is no question here"));
}

/// NAV-14: whoever answers for an agent sees how much it asks and what came of it.
#[test]
fn the_questions_of_an_agent_are_counted() {
    let o = Org::new();
    let (ada, bot) = (o.me(&o.ada), o.in_run("a"));
    let core = o.tickets("core", 3);
    let of = |who: &Actor| o.ok(who, "decisions.questions", json!({ "by": format!("member:{}", o.bot) }));
    assert_eq!(of(&ada)["asked"], 0);
    let answer = |more: Value, wait: u64, option: usize| {
        let d = id(&o.ask(&bot, &core[..1], more));
        o.now.set(o.now.get() + wait);
        o.ok(&ada, "decisions.answer", json!({ "decision": d, "option": option }));
    };
    answer(json!({ "recommended": 1 }), 5 * 60_000, 1);
    answer(json!({ "recommended": 1 }), 60_000, 0);
    answer(json!({}), 9 * 60_000, 0);
    let last = id(&o.ask(&bot, &core[..1], json!({})));
    let q = of(&ada);
    assert_eq!((&q["asked"], &q["answered"], &q["open"]), (&json!(4), &json!(3), &json!(1)), "{q}");
    assert_eq!((&q["recommended"], &q["followed"]), (&json!(2), &json!(1)), "{q}");
    let minutes = |f: &str| q[f].as_u64().unwrap() / 60_000;
    assert_eq!((minutes("waited"), minutes("longest")), (5, 9), "{q}");
    o.ok(&bot, "decisions.withdraw", json!({ "decision": last }));
    assert_eq!((&of(&ada)["withdrawn"], &of(&ada)["open"]), (&json!(1), &json!(0)));
    let listed = o.ok(&ada, "decisions.list", json!({ "by": format!("member:{}", o.bot) }));
    assert_eq!(listed["items"].as_array().unwrap().len(), 4);
    // Somebody who may not read them does not learn how many there are.
    let new = json!({ "name": "Guest", "kind": "person", "role": "guest" });
    let guest = id(&o.ok(&o.me(&o.owner), "access.add_member", new));
    assert_eq!(of(&o.me(&guest))["asked"], 0);
    // And after 12 weeks they no longer count.
    o.now.set(o.now.get() + 85 * DAY);
    assert_eq!(of(&ada)["asked"], 0);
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
    let closed = || o.ok(&ada, "tickets.get", json!({ "ticket": core[0] }))["ticket"]["closed_at"].clone();
    assert_eq!(closed(), Value::Null, "only tried");
    let does = json!({ "ticket": core[0], "reason": "Twice." });
    o.ok(&bot, "tickets.cancel", does);
    assert!(closed().is_u64());
    o.ok(&ada, "tickets.reopen", json!({ "ticket": core[0] }));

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
    assert!(cancel(&bot, &core[4]).unwrap_err().contains("at most 2 things"));
    // Nothing could hold someone who has no run, such as an agent that works from outside.
    assert_eq!(state(&o.ask(&Actor::member(&o.bot, "mcp"), &core[4..5], json!({}))), "open");
}

/// NAV-14: the limits of several answers never mix, and neither does what a person agrees to.
#[test]
fn what_a_run_was_let_do_never_adds_up() {
    let o = Org::new();
    let (ada, bot) = (o.me(&o.ada), o.in_run("a"));
    let (core, ops, docs) = (o.tickets("core", 4), o.tickets("ops", 3), o.tickets("ops", 2));
    let cancel = |who: &Actor, t: &str| o.tried(who, "tickets.cancel", json!({ "ticket": t, "reason": "Twice." }));
    o.set(&ada, json!({ "most": 3 })).unwrap();
    o.set(&ada, json!({ "places": ["team:ops"], "most": 1 })).unwrap();
    assert_eq!(state(&o.ask(&bot, &core[..1], json!({}))), "answered");
    assert_eq!(state(&o.ask(&bot, &ops[..1], json!({}))), "answered");
    for t in [&core[0], &core[1], &ops[0]] {
        cancel(&bot, t).unwrap();
    }
    assert!(cancel(&bot, &ops[1]).unwrap_err().contains("goes beyond"), "that size is for another place");
    // Ada agrees to one more there, and to exactly that one.
    let d = o.ask(&bot, &docs[..1], json!({}));
    assert_eq!(state(&d), "open");
    o.ok(&ada, "decisions.answer", json!({ "decision": d["id"], "option": 1 }));
    assert!(cancel(&bot, &ops[1]).is_err());
    cancel(&bot, &docs[0]).unwrap();
    // It counts for nothing in what the standing answer still allows.
    cancel(&bot, &core[2]).unwrap();
    assert!(cancel(&bot, &core[3]).is_err());

    // The same for what is made: so many, there.
    let make = |team: &str| o.tried(&bot, "tickets.create", json!({ "team": team, "title": "New" }));
    let ask = |team: &str, n: usize| {
        let inputs = vec![json!({ "team": team, "title": "New" }); n];
        let does = json!({ "operation": "tickets.create", "inputs": inputs });
        let q = json!([{ "label": "No" }, { "label": "Yes", "does": does }]);
        o.ask(&bot, &core[3..], json!({ "options": q }))
    };
    o.set(&ada, json!({ "operation": "tickets.create", "most": 1 })).unwrap();
    assert_eq!(state(&ask("core", 1)), "answered");
    let two = ask("ops", 2);
    o.ok(&ada, "decisions.answer", json!({ "decision": two["id"], "option": 1 }));
    let made = id(&make("ops").unwrap());
    make("core").unwrap();
    make("ops").unwrap();
    assert!(make("ops").is_err() && make("core").is_err());
    o.ok(&bot, "tickets.update", json!({ "ticket": made, "title": "Newer" }));
}

/// NAV-14: one that ended, changed or is over covers nothing that was not done yet.
#[test]
fn an_answer_that_ended_lets_no_run_go_on() {
    let o = Org::new();
    let ada = o.me(&o.ada);
    let core = o.tickets("core", 8);
    let cancel = |who: &Actor, t: &str| o.tried(who, "tickets.cancel", json!({ "ticket": t, "reason": "Twice." }));
    let most = json!({ "most": 3 });
    let s = o.set(&ada, most.clone()).unwrap();
    let begin = |run: &str, n: usize| {
        let bot = o.in_run(run);
        assert_eq!(state(&o.ask(&bot, &core[n..n + 1], json!({}))), "answered");
        cancel(&bot, &core[n]).unwrap();
        bot
    };
    let ended = |bot: &Actor, n: usize| {
        let why = cancel(bot, &core[n]).unwrap_err();
        assert!(why.contains("has ended or was changed"), "{why}");
    };
    // Changed, also to a wider one. If it still covers the question, asking again is enough.
    let bot = begin("a", 0);
    let wider = o.set(&ada, json!({ "id": s["id"], "most": 4 })).unwrap();
    ended(&bot, 1);
    assert_eq!(state(&o.ask(&bot, &core[1..2], json!({}))), "answered");
    cancel(&bot, &core[1]).unwrap();
    // Ended by hand.
    o.ok(&ada, "decisions.end_standing", json!({ "id": wider["id"], "reason": "Enough." }));
    ended(&bot, 2);
    assert_eq!(state(&o.ask(&bot, &core[2..3], json!({}))), "open");
    // Its time is over.
    o.set(&ada, most.clone()).unwrap();
    let bot = begin("b", 3);
    o.now.set(o.now.get() + 31 * DAY);
    ended(&bot, 4);
    // Whoever set it could no longer say so.
    o.set(&ada, json!({ "most": 3, "until": o.now.get() + DAY })).unwrap();
    let bot = begin("c", 5);
    o.give(&o.ada, "core", "read");
    ended(&bot, 6);
}

/// LIFE-6: what a person asks again goes to a person, and so does everything that follows from it.
#[test]
fn what_a_person_asks_again_goes_to_a_person() {
    let o = Org::new();
    let (ada, bot) = (o.me(&o.ada), o.in_run("a"));
    let core = o.tickets("core", 2);
    o.set(&ada, json!({})).unwrap();
    let first = o.ask(&bot, &core[..1], json!({}));
    assert_eq!(state(&first), "answered");
    let late = o.tried(&ada, "decisions.answer", json!({ "decision": first["id"], "option": 0 })).unwrap_err();
    assert!(late.contains("standing answer already settled"), "{late}");
    let again = o.ask(&ada, &core[..1], json!({ "instead_of": first["id"] }));
    assert_eq!(state(&again), "open");
    let by_bot = o.ask(&o.in_run("b"), &core[..1], json!({ "instead_of": again["id"] }));
    assert_eq!(state(&by_bot), "open");
    // It is about the thing, so leaving out what it was asked instead of does not help.
    assert_eq!(state(&o.ask(&o.in_run("c"), &core[..1], json!({}))), "open");
    // An agent that asks again by itself changes nothing.
    let second = o.ask(&bot, &core[1..], json!({}));
    let by_bot = o.ask(&o.in_run("d"), &core[1..], json!({ "instead_of": second["id"] }));
    assert_eq!((state(&second), state(&by_bot)), ("answered", "answered"));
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
    assert_eq!(state(&o.ask(&o.in_run("b"), &core[..1], json!({}))), "open");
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

impl Org {
    /// Asks something plain, of those named or of the team.
    fn question(&self, ask: &[&str]) -> String {
        self.question_in("core", ask)
    }
    fn question_in(&self, team: &str, ask: &[&str]) -> String {
        let t = &self.tickets(team, 1)[0];
        let q = json!({ "conversation": format!("ticket:{t}"), "question": format!("Shall we do {t}?"), "options": [{ "label": "Yes" }, { "label": "No" }], "ask": ask });
        id(&self.ok(&self.in_run("q"), "decisions.ask", q))
    }
    /// The questions that Now has for someone.
    fn now_for(&self, who: &str) -> Vec<String> {
        let all = self.ok(&self.me(who), "home.show", json!({}));
        let needs = all["needs"].as_array().unwrap().iter().map(|n| n["about"].as_str().unwrap().to_owned());
        needs.filter_map(|a| a.strip_prefix("decision:").map(Into::into)).collect()
    }
    fn waits_for(&self, d: &str) -> Vec<String> {
        self.waits(&self.in_run("q"), d)
    }
    fn waits_for_as(&self, who: &str, d: &str) -> Vec<String> {
        self.waits(&self.me(who), d)
    }
    fn waits(&self, who: &Actor, d: &str) -> Vec<String> {
        let d = self.ok(who, "decisions.get", json!({ "decision": d }));
        d["waits_for"].as_array().unwrap().iter().map(|w| w["name"].as_str().unwrap().to_owned()).collect()
    }
    fn person(&self, name: &str, level: &str) -> String {
        let p = id(&self.ok(&self.me(&self.owner), "access.add_member", json!({ "name": name, "kind": "person" })));
        self.give(&p, "core", level);
        p
    }
}

/// NAV-14: one question goes from one person to another, who can then answer it, and to nobody else.
#[test]
fn a_question_is_handed_to_someone_who_may_answer_it() {
    let o = Org::new();
    let (ben, eve) = (o.person("Ben", "write"), o.person("Eve", "read"));
    let d = o.question(&[&o.ada]);
    assert_eq!((o.now_for(&o.ada), o.now_for(&ben)), (vec![d.clone()], vec![]));
    let hand = |from: &str, to: &str| {
        o.tried(&o.me(from), "decisions.hand_over", json!({ "decision": d, "to": to, "why": "Ben knows the oven." }))
    };
    assert!(hand(&o.ada, &eve).unwrap_err().contains("cannot write"), "she could not have answered it");
    assert!(hand(&o.ada, &o.bot).unwrap_err().contains("Only a person"));
    assert!(hand(&ben, &o.owner).unwrap_err().contains("Only someone who may answer"), "it is not his to give");
    hand(&o.ada, &ben).unwrap();
    assert_eq!((o.now_for(&o.ada), o.now_for(&ben), o.waits_for(&d)), (vec![], vec![d.clone()], vec!["Ben".into()]));
    let answer = json!({ "decision": d, "option": 0 });
    assert!(o.tried(&o.me(&o.ada), "decisions.answer", answer.clone()).is_err(), "it is no longer hers");
    o.ok(&o.me(&ben), "decisions.answer", answer);
}

/// NAV-14: all of someone's questions go to another person for a while, and come back after it.
#[test]
fn someone_answers_for_another_for_a_while() {
    let o = Org::new();
    let ben = o.person("Ben", "write");
    let before = o.question(&[&o.ada]);
    o.ok(&o.me(&o.ada), "decisions.stand_in", json!({ "to": ben, "until": o.now.get() + DAY }));
    let after = o.question(&[&o.ada]);
    // One where Ben cannot write stays with Ada.
    let elsewhere = o.question_in("ops", &[&o.ada]);
    assert_eq!(o.now_for(&ben), [before.clone(), after.clone()]);
    assert_eq!(o.now_for(&o.ada), [elsewhere]);
    assert_eq!(o.waits_for(&after), ["Ben"]);
    let e = o.tried(&o.me(&ben), "decisions.stand_in", json!({ "to": o.ada, "until": o.now.get() + DAY }));
    assert!(e.unwrap_err().contains("someone else answer"), "or nobody would be left");
    o.ok(&o.me(&ben), "decisions.answer", json!({ "decision": after, "option": 1 }));

    o.now.set(o.now.get() + 2 * DAY);
    assert_eq!((o.now_for(&ben), o.waits_for(&before)), (vec![], vec!["Ada".into()]));
    let late = o.tried(&o.me(&ben), "decisions.answer", json!({ "decision": before, "option": 1 }));
    assert!(late.is_err(), "his time is over");
}

/// NAV-14: a question that only someone was asked who then leaves goes to whoever answers for the agent that asked,
/// or else to someone who manages the place, and nobody waits for good.
#[test]
fn a_question_to_someone_who_leaves_goes_on() {
    let o = Org::new();
    let (ben, cy) = (o.person("Ben", "write"), o.person("Cy", "write"));
    let (both, taken, only) = (o.question(&[&ben, &cy]), o.question(&[&ben, &cy]), o.question(&[&ben]));
    o.ok(&o.me(&ben), "decisions.take", json!({ "decision": taken }));
    let sponsor = |m: &str| {
        o.ok(&o.me(&o.owner), "access.set_sponsor", json!({ "agent": o.bot, "sponsor": { "member": m } }));
    };
    sponsor(&ben);
    // Nobody answers for the agent then, so its question waits until somebody does.
    o.ok(&o.me(&o.owner), "access.remove_member", json!({ "member": ben, "why": "Moved on" }));
    assert_eq!(o.waits_for_as(&cy, &both), ["Cy"]);
    assert_eq!(o.waits_for_as(&cy, &taken), ["Cy"], "Ben had taken it, so it is hers again");
    assert_eq!(o.waits_for_as(&cy, &only), ["Ben"]);
    sponsor(&o.ada);
    assert_eq!((o.waits_for(&only), o.now_for(&o.ada)), (vec!["Ada".into()], vec![only.clone()]));
    o.ok(&o.me(&o.ada), "decisions.answer", json!({ "decision": only, "option": 0 }));

    // Whoever answers for the agent may not write there, so it is for someone who manages the place.
    let eve = o.person("Eve", "read");
    let last = o.question(&[&cy]);
    sponsor(&eve);
    o.ok(&o.me(&o.owner), "access.remove_member", json!({ "member": cy, "why": "Moved on" }));
    let now = o.waits_for_as(&o.ada, &last);
    assert_eq!(now.len(), 1, "{now:?}");
    assert!(!["Cy", "Eve", "Ben"].contains(&now[0].as_str()), "{now:?}");
}

/// NAV-14: a team's question is taken by one person, and moves on to each other one if nobody does.
#[test]
fn a_question_to_a_team_is_taken_by_one_person_or_moves_on() {
    let o = Org::new();
    let ben = o.person("Ben", "write");
    o.person("Eve", "read");
    let ring = |hours: u64| {
        o.now.set(o.now.get() + hours * 3_600_000);
        while o.engine.ring("r", "decisions.move_on", o.now.get()).unwrap() {}
    };
    let (taken, left) = (o.question(&[]), o.question(&[]));
    o.ok(&o.me(&ben), "decisions.take", json!({ "decision": taken }));
    let twice = o.tried(&o.me(&o.ada), "decisions.take", json!({ "decision": taken }));
    assert!(twice.unwrap_err().contains("Ben took this"));
    ring(3);
    assert_eq!((o.waits_for(&taken), o.waits_for(&left)), (vec!["Ben".into()], vec![]));
    // It goes round everyone who can answer, and never to Eve, who cannot, or to the agent.
    let mut had = Vec::new();
    for _ in 0..5 {
        ring(4);
        had.extend(o.waits_for(&left));
    }
    had.dedup();
    let mut names = had.clone();
    names.sort();
    names.dedup();
    assert_eq!((had.len(), names.len()), (3, 3), "{had:?}");
    assert!(names.contains(&"Ada".into()) && names.contains(&"Ben".into()), "{names:?}");
    assert_eq!(o.waits_for(&taken), ["Ben"]);
    // Anyone who may can still answer, and what was given back moves on again.
    o.ok(&o.me(&ben), "decisions.give_back", json!({ "decision": taken }));
    ring(4);
    assert_eq!(o.waits_for(&taken).len(), 1);
    o.ok(&o.me(&o.ada), "decisions.answer", json!({ "decision": taken, "option": 0 }));
    ring(4);
    assert_eq!(o.waits_for(&taken).len(), 0);
}
