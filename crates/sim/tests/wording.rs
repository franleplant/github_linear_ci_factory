//! An agent changes what a person asked for in a ticket, and the person hears of it before it is built (TKT-1, NAV-15).
#![allow(clippy::unwrap_used, clippy::panic)]

use kernel::store::MemStore;
use kernel::{Actor, Fault};
use serde_json::{Value, json};
use sim::lab::{Lab, REALM};
use sim::world;
use std::sync::Arc;

const TEXT: &str = "Customers bring cakes back.\n\nAnyone can give back up to 50 euros. More than that, ask Ana.\n\nThe customer gets it on the same day, in cash or on the card.\n";

fn follow(l: &Lab) {
    while world::follow(&l.engine, REALM, l.now).unwrap() {}
}
fn why(r: Result<Value, Fault>) -> String {
    match r.unwrap_err() {
        Fault::Refused(r) => r.message,
        other => panic!("{other:?}"),
    }
}
struct Story {
    l: Lab,
    boss: Actor,
    ana: Actor,
    bot: Actor,
}
impl Story {
    fn new() -> Self {
        let mut l = Lab::new(Arc::new(MemStore::default()));
        let boss = l.boss.clone();
        let (ana, bot) = (l.member("Ana", "person", "write"), l.member("Bot", "agent", "write"));
        l.ask(&boss, "access.create_team", json!({ "handle": "crew", "name": "Crew" })).unwrap();
        for m in [&ana, &bot] {
            let give = json!({ "place": "team:crew", "to": { "member": m.member }, "level": "write" });
            l.ask(&boss, "access.give", give).unwrap();
        }
        Story { l, boss, ana, bot }
    }
    fn ok(&mut self, who: &Actor, op: &str, input: Value) -> Value {
        let out = self.l.ask(who, op, input).unwrap_or_else(|e| panic!("{op}: {e:?}"));
        follow(&self.l);
        out
    }
    fn refunds(&mut self) -> String {
        let new = json!({ "team": "crew", "title": "Refunds", "description": TEXT, "unrelated": true,
            "criteria": ["Up to 50 euros without asking", "On the same day"] });
        let ana = self.ana.clone();
        self.ok(&ana, "tickets.create", new)["id"].as_str().unwrap().to_owned()
    }
    fn reworded(&mut self, t: &str) -> Value {
        let boss = self.boss.clone();
        self.ok(&boss, "tickets.get", json!({ "ticket": t }))["reworded"].clone()
    }
    fn asked(&mut self, who: &Actor) -> Vec<Value> {
        let home = self.ok(who, "home.show", json!({}));
        let all = home["needs"].as_array().unwrap_or_else(|| panic!("{home:#}"));
        all.iter().filter(|n| n["what"] == "An agent changed what you asked for here.").cloned().collect()
    }
}
fn less(t: &str) -> Value {
    let text = TEXT
        .replace("up to 50 euros. More than that, ask Ana.", "any amount.")
        .replace("on the same day", "within a week");
    json!({ "ticket": t, "description": text, "criteria": ["Any amount without asking", "On the same day"] })
}

#[test]
fn whoever_asked_hears_what_an_agent_made_of_it_and_has_it_back_or_agrees() {
    let mut s = Story::new();
    let (boss, ana, bot) = (s.boss.clone(), s.ana.clone(), s.bot.clone());
    let t = s.refunds();
    // What is only added takes nothing away, so nobody is asked.
    s.ok(&bot, "tickets.update", json!({ "ticket": t, "description": format!("{TEXT}\nSee the till.\n") }));
    assert_eq!(s.reworded(&t)["less"], false);
    assert!(s.asked(&ana).is_empty());

    s.l.now += 3_600_000;
    s.ok(&bot, "tickets.update", less(&t));
    let r = s.reworded(&t);
    assert_eq!((&r["less"], &r["whose"]), (&json!(true), &json!([ana.member])));
    let criterion = |fate: &str, text: &str| json!({ "fate": fate, "text": text });
    let (limit, any, same) = ("Up to 50 euros without asking", "Any amount without asking", "On the same day");
    assert_eq!(r["criteria"], json!([criterion("removed", limit), criterion("same", same), criterion("added", any)]));
    let gone: Vec<&str> = r["description"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["fate"] == "removed")
        .map(|x| x["text"].as_str().unwrap())
        .collect();
    assert_eq!(gone, ["up to 50 euros. More than that, ask Ana.\n", "on the same day, "]);
    let asked = s.asked(&ana);
    assert_eq!(asked.len(), 1);
    let said = asked[0]["said"].as_str().unwrap();
    assert!(said.contains("Before: up to 50 euros. More than that, ask Ana.\nNow: any amount."), "{said}");
    assert!(s.asked(&boss).is_empty(), "these are not the words of the boss");

    // A person who changes something else has not agreed to this, and neither has an agent or a program.
    s.ok(&boss, "tickets.update", json!({ "ticket": t, "title": "Refunds for cakes", "priority": 1 }));
    assert_eq!(s.reworded(&t)["whose"], json!([ana.member]));
    // A program that she lets act for her cannot agree either.
    for who in [&bot, &Actor { client: Some("program".into()), ..ana.clone() }] {
        let said = why(s.l.ask(who, "tickets.agree", json!({ "ticket": t })));
        assert!(said.contains("A person has to confirm this"), "{said}");
    }
    // Whoever begins on it reads what the person had written.
    let begin = s.ok(&bot, "tickets.context", json!({ "ticket": t })).to_string();
    assert!(begin.contains("no person agreed yet") && begin.contains("More than that, ask Ana"), "{begin}");

    // She has hers back. What the boss changed stays.
    let back = s.asked(&ana)[0]["actions"][1].clone();
    assert_eq!((&back["op"], &back["label"]), (&json!("tickets.update"), &json!("Put mine back")));
    s.ok(&ana, "tickets.update", back["input"].clone());
    let now = s.ok(&boss, "tickets.get", json!({ "ticket": t }));
    assert_eq!((&now["ticket"]["description"], &now["ticket"]["title"]), (&json!(TEXT), &json!("Refunds for cakes")));
    assert_eq!(now["reworded"], Value::Null);
    assert!(s.asked(&ana).is_empty());

    // It is changed again, and this time she agrees. What comes later is asked again.
    s.ok(&bot, "tickets.update", less(&t));
    assert_eq!(s.asked(&ana).len(), 1);
    s.ok(&Actor { in_person: true, ..ana.clone() }, "tickets.agree", json!({ "ticket": t }));
    assert_eq!(s.reworded(&t), Value::Null);
    assert!(s.asked(&ana).is_empty());
    s.ok(&bot, "tickets.update", json!({ "ticket": t, "criteria": ["On the same day"] }));
    assert_eq!(s.reworded(&t)["criteria"], json!([criterion("removed", any), criterion("same", same)]));
    assert_eq!(s.asked(&ana).len(), 1);

    // Every change can be read, the last one first.
    let all = s.ok(&boss, "tickets.wordings", json!({ "ticket": t }))["changes"].clone();
    let by: Vec<&Value> = all.as_array().unwrap().iter().map(|c| &c["by"]["member"]).collect();
    let (a, b, c) = (json!(ana.member), json!(bot.member), json!(boss.member));
    assert_eq!(by, [&b, &b, &a, &c, &b, &b]);

    // What an agent asked for itself is nobody's wish that could be lost.
    let own = json!({ "team": "crew", "title": "Tidy up", "description": "All of it.", "unrelated": true });
    let own = s.ok(&bot, "tickets.create", own)["id"].as_str().unwrap().to_owned();
    s.ok(&bot, "tickets.update", json!({ "ticket": own, "description": "Some of it." }));
    assert_eq!(s.reworded(&own), Value::Null);
}

#[test]
fn a_change_for_what_an_agent_made_of_a_wish_waits_for_a_person() {
    let mut s = Story::new();
    let (boss, ana, bot) = (s.boss.clone(), s.ana.clone(), s.bot.clone());
    s.l.push(&boss, "main", &[], &[("a", "one\n")]);
    let t = s.refunds();
    s.ok(&bot, "tickets.update", less(&t));
    let at = s.l.tip("main").unwrap();
    let head = s.l.push(&bot, "pr-1", &[at], &[("a", "two\n")]);
    follow(&s.l);
    s.ok(&bot, "pulls.edit", json!({ "pull": 1, "closes": [t] }));
    let merge = json!({ "pull": 1, "head": head });
    assert!(why(s.l.ask(&bot, "pulls.merge", merge.clone())).contains("An agent changed what a person had asked for"));
    assert_eq!(s.ok(&boss, "pulls.get", json!({ "pull": 1 }))["reworded"], json!({ "tickets": [t] }));
    // Whoever cannot see the ticket is told that there is one.
    let ada = s.l.ada.clone();
    let hers = s.ok(&ada, "pulls.get", json!({ "pull": 1 }))["reworded"].clone();
    assert!(hers == json!({ "tickets": [t] }) || hers == json!({ "tickets": [], "unseen": true }), "{hers}");

    s.ok(&Actor { in_person: true, ..ana.clone() }, "tickets.agree", json!({ "ticket": t }));
    assert_eq!(s.ok(&boss, "pulls.get", json!({ "pull": 1 }))["reworded"], Value::Null);
    s.ok(&bot, "pulls.merge", merge);
}
