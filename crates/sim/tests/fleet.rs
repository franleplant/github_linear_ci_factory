//! All agents at once, those that work elsewhere included (FAC-36, FAC-21).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::world;
use std::cell::Cell;
use std::sync::Arc;

const MINUTE: u64 = 60_000;
const DAY: u64 = 24 * 60 * MINUTE;

struct Org {
    engine: Engine,
    boss: Actor,
    now: Cell<u64>,
}
impl Org {
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        Org { engine, boss, now: Cell::new(100 * DAY) }
    }
    fn ok(&self, who: &Actor, op: &str, input: Value) -> Value {
        let done = world::ask(&self.engine, "r", who, op, input, None, self.now.get());
        done.unwrap_or_else(|e| panic!("{op}: {e:?}")).output
    }
    fn add(&self, name: &str, kind: &str) -> Actor {
        let id = self.ok(&self.boss, "access.add_member", json!({ "name": name, "kind": kind }))["id"].clone();
        Actor { in_person: kind == "person", ..Actor::member(id.as_str().unwrap(), "mcp") }
    }
    /// An agent that works elsewhere and may write in the team.
    fn outside(&self, name: &str) -> Actor {
        let a = self.add(name, "agent");
        let input = json!({ "place": "team:core", "to": { "member": a.member }, "level": "write" });
        self.ok(&self.boss, "access.give", input);
        a
    }
    fn agent(&self, name: &str, instructions: &str, team: &str) -> String {
        let text = format!(
            "name = '{name}'\nabout = 'Sorts'\ninstructions = '{instructions}'\ntools = ['tickets.*']\nmay = {{ write = ['{team}'] }}"
        );
        self.ok(&self.boss, "agents.save", json!({ "text": text }))["agent"]["id"].as_str().unwrap().into()
    }
    fn roster(&self, who: &Actor) -> Vec<Value> {
        self.ok(who, "fleet.roster", json!({}))["agents"].as_array().unwrap().clone()
    }
    fn one(&self, who: &Actor, name: &str) -> Value {
        self.roster(who).into_iter().find(|a| a["member"]["name"] == name).unwrap()
    }
    fn later(&self, by: u64) {
        self.now.set(self.now.get() + by);
    }
}

#[test]
fn an_agent_that_works_elsewhere_is_never_shown_as_doing_nothing_while_it_works() {
    let o = Org::new();
    let scout = o.outside("Scout");
    let seen = o.one(&o.boss, "Scout");
    assert_eq!((&seen["state"], &seen["outside"], &seen["cost"]), (&json!("unknown"), &json!(true), &Value::Null));
    assert_eq!((&seen["purpose"], &seen["last"]), (&Value::Null, &Value::Null), "what nobody recorded is not known");

    let t = o.ok(&o.boss, "tickets.create", json!({ "team": "core", "title": "Fix it" }))["id"].clone();
    o.ok(&scout, "tickets.claim", json!({ "ticket": t }));
    let about = format!("ticket:{}", t.as_str().unwrap());
    let seen = o.one(&o.boss, "Scout");
    assert_eq!((&seen["state"], &seen["work"][0]["about"]), (&json!("working"), &json!(about)));
    assert_eq!(seen["last"]["about"], about);

    // It finishes. For ten minutes it counts as at work, because its next step can come from anywhere.
    o.ok(&scout, "tickets.finish", json!({ "ticket": t, "epoch": 1 }));
    assert_eq!(o.one(&o.boss, "Scout")["state"], "working");
    o.later(11 * MINUTE);
    let seen = o.one(&o.boss, "Scout");
    assert_eq!((&seen["state"], &seen["work"]), (&json!("idle"), &json!([])));
    assert_eq!(seen["notes"], json!([]));
    o.later(15 * DAY);
    assert_eq!(o.one(&o.boss, "Scout")["notes"], json!(["idle"]));

    // Whoever answers for it can say what it is for.
    o.ok(&o.boss, "access.set_profile", json!({ "member": scout.member, "about": "Looks for bugs" }));
    assert_eq!(o.one(&o.boss, "Scout")["purpose"], "Looks for bugs");
}

#[test]
fn a_question_that_nobody_answers_is_shown_and_counts_against_whoever_should_keep_up() {
    let o = Org::new();
    let scout = o.outside("Scout");
    for n in 0..3 {
        let t = o.ok(&o.boss, "tickets.create", json!({ "team": "core", "title": format!("Part {n}") }));
        let on = format!("ticket:{}", t["id"].as_str().unwrap());
        let options = json!([{ "label": "Yes", "consequence": "" }, { "label": "No", "consequence": "" }]);
        let input = json!({ "conversation": on, "question": "Go on?", "options": options, "ask": [o.boss.member] });
        o.ok(&scout, "decisions.ask", input);
    }
    let seen = o.ok(&o.boss, "fleet.roster", json!({}));
    assert_eq!(seen["behind"], json!([]), "a day has not passed");
    assert_eq!(seen["agents"][0]["state"], "waiting", "asking was the last thing it did, and it cannot go on");
    o.later(DAY + MINUTE);
    let seen = o.ok(&o.boss, "fleet.roster", json!({}));
    assert_eq!(seen["agents"][0]["state"], "waiting");
    assert_eq!((seen["agents"][0]["work"].as_array().unwrap().len(), &seen["agents"][0]["more"]), (3, &json!(0)));
    let behind = &seen["behind"][0];
    assert_eq!((&behind["sponsor"], &behind["agents"]), (&json!({ "member": o.boss.member }), &json!(1)));
    assert_eq!(behind["waiting"].as_array().unwrap().len(), 3);
}

#[test]
fn nobody_learns_from_the_list_what_they_cannot_read() {
    let o = Org::new();
    let scout = o.outside("Scout");
    o.ok(&o.boss, "access.create_team", json!({ "name": "Secret", "handle": "secret", "visibility": "private" }));
    let input = json!({ "place": "team:secret", "to": { "member": scout.member }, "level": "write" });
    o.ok(&o.boss, "access.give", input);
    let t = o.ok(&o.boss, "tickets.create", json!({ "team": "secret", "title": "Buy them" }))["id"].clone();
    o.ok(&scout, "tickets.claim", json!({ "ticket": t }));
    assert_eq!(o.one(&o.boss, "Scout")["state"], "working");
    let ada = o.add("Ada", "person");
    let seen = o.one(&ada, "Scout");
    assert!(!seen.to_string().contains(t.as_str().unwrap()) && !seen.to_string().contains("Buy them"), "{seen}");
    assert_eq!(seen["state"], "unknown");
}

#[test]
fn agents_that_do_the_same_for_the_same_places_are_pointed_out() {
    let o = Org::new();
    o.ok(&o.boss, "access.create_team", json!({ "name": "Shop", "handle": "shop", "visibility": "organization" }));
    let told = "Read each new ticket and give it a label.";
    let a = o.agent("Sorter", told, "team:core");
    let b = o.agent("Labeler", "Read each new ticket, and give it a label!", "team:core");
    o.agent("Shop sorter", told, "team:shop");
    o.agent("Writer", "Write the notes for a release from what was merged since the last one.", "team:core");
    assert_eq!(o.one(&o.boss, "Sorter")["notes"], json!([{ "same": [b] }]));
    assert_eq!(o.one(&o.boss, "Labeler")["notes"], json!([{ "same": [a] }]));
    assert_eq!(o.one(&o.boss, "Shop sorter")["notes"], json!([]), "it does this for others");
    assert_eq!(o.one(&o.boss, "Writer")["notes"], json!([]));
    let only = o.ok(&o.boss, "fleet.roster", json!({ "state": "idle", "sponsor": o.boss.member }));
    assert_eq!(only["agents"].as_array().unwrap().len(), 4);
    assert_eq!(o.ok(&o.boss, "fleet.roster", json!({ "team": "shop" }))["agents"], json!([]));
}
