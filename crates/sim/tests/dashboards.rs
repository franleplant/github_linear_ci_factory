//! Dashboards: chosen numbers from every area on one page, worked out for each reader (PLAN-18).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::op::RefusalCode;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::world;
use std::cell::Cell;
use std::sync::Arc;

struct Org {
    engine: Engine,
    owner: String,
    now: Cell<u64>,
}
impl Org {
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let owner = world::found(&engine, "r").owner;
        Org { engine, owner, now: Cell::new(10) }
    }
    fn at(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Refusal> {
        world::ask(&self.engine, "r", who, op, input, None, self.now.get()).map(|r| r.output).map_err(|f| match f {
            Fault::Refused(r) => r,
            other => panic!("{op}: {other:?}"),
        })
    }
    fn me(&self) -> Actor {
        Actor::member(&self.owner, "web")
    }
    fn ok(&self, op: &str, input: Value) -> Value {
        self.at(&self.me(), op, input).unwrap_or_else(|r| panic!("{op}: {}", r.message))
    }
    fn person(&self, name: &str) -> Actor {
        let id = text(&self.ok("access.add_member", json!({ "name": name, "kind": "person" }))["id"]);
        Actor::member(&id, "web")
    }
    fn ticket(&self, title: &str, set: Value) -> String {
        let mut input = json!({ "team": "core", "title": title, "unrelated": true });
        input.as_object_mut().unwrap().extend(set.as_object().unwrap().clone());
        text(&self.ok("tickets.create", input)["id"])
    }
    fn project(&self, name: &str, set: Value) -> String {
        let mut input = json!({ "name": name, "teams": ["core"] });
        input.as_object_mut().unwrap().extend(set.as_object().unwrap().clone());
        text(&self.ok("projects.create", input)["id"])
    }
    fn settle(&self) {
        let (e, now) = (&self.engine, self.now.get());
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, now).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", now).unwrap())
        {}
    }
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_else(|| panic!("a text, not {v}")).into()
}
fn list(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap_or_else(|| panic!("a list, not {v}"))
}

/// PLAN-18: a page that is shared shows each reader what they may read and no more, and says so.
#[test]
fn a_shared_dashboard_shows_nobody_more_than_they_may_read() {
    let o = Org::new();
    let (bob, eve) = (o.person("Bob"), o.person("Eve"));
    o.ok("access.create_team", json!({ "name": "Vault", "handle": "vault", "visibility": "private" }));
    let late = o.ticket("Late", json!({ "priority": 0 }));
    let secret = json!({ "team": "vault", "title": "Secret", "unrelated": true });
    o.ok("tickets.create", secret);
    let project = o.project("Paper", json!({ "state": "active" }));
    let tile = |show: Value| json!({ "show": show });
    let tiles = json!([
        tile(json!({ "of": "tickets" })),
        tile(json!({ "of": "tickets", "look": { "teams": ["vault"] } })),
        tile(json!({ "of": "tickets", "look": { "teams": ["core", "vault"] } })),
        tile(json!({ "of": "project", "project": project })),
        tile(json!({ "of": "finished", "team": "core", "weeks": 4 })),
        tile(json!({ "of": "runs", "place": "team:vault", "days": 7 })),
    ]);
    let made = o.ok("dashboards.save", json!({ "name": "All of it", "share_with": "org", "tiles": tiles }));
    let id = text(&made["id"]);
    let get = |who: &Actor| o.at(who, "dashboards.get", json!({ "dashboard": id })).unwrap();
    let count = |d: &Value, i: usize| d["tiles"][i]["numbers"]["number"].clone();
    let mine = get(&o.me());
    assert_eq!((count(&mine, 0), count(&mine, 1), count(&mine, 2)), (json!(2), json!(1), json!(2)));
    assert_eq!(mine["tiles"][0]["numbers"]["leaves_out"], false);

    let theirs = get(&bob);
    assert_eq!((count(&theirs, 0), count(&theirs, 2)), (json!(1), json!(1)));
    assert_eq!(theirs["tiles"][0]["numbers"]["rows"][0]["subject"], format!("ticket:{late}"));
    for i in [0, 2] {
        assert_eq!(theirs["tiles"][i]["numbers"]["leaves_out"], true, "{i}");
    }
    for i in [1, 5] {
        assert_eq!((&theirs["tiles"][i]["show"], &theirs["tiles"][i]["numbers"]), (&json!(null), &json!(null)));
    }
    assert!(!theirs.to_string().contains("vault"), "{theirs}");
    assert_eq!((&theirs["can_change"], &mine["can_change"]), (&json!(false), &json!(true)));

    // Whoever can read a place can share one there. Only they, or who manages the place, change it.
    let change = |who: &Actor, id: &str, tiles: Value| {
        o.at(
            who,
            "dashboards.save",
            json!({ "dashboard": id, "name": "Ours", "share_with": "team:core", "tiles": tiles }),
        )
    };
    let first =
        o.at(&bob, "dashboards.save", json!({ "name": "Ours", "share_with": "team:core", "tiles": [] })).unwrap();
    let ours = text(&first["id"]);
    assert_eq!(change(&eve, &ours, json!([])).unwrap_err().code, RefusalCode::Forbidden);
    let gone = o.at(&eve, "dashboards.remove", json!({ "dashboard": ours })).unwrap_err();
    assert_eq!(gone.code, RefusalCode::Forbidden);
    assert!(change(&bob, &ours, json!([tile(json!({ "of": "finished", "team": "vault", "weeks": 4 }))])).is_err());
    // The boss adds a tile that Bob cannot see. Bob changes the page, and it stays what it was.
    let both =
        json!([tile(json!({ "of": "queue" })), tile(json!({ "of": "tickets", "look": { "teams": ["vault"] } }))]);
    let shown = change(&o.me(), &ours, both).unwrap();
    let hidden = shown["tiles"][1]["id"].clone();
    let back = json!([{ "id": hidden, "title": "Hidden", "show": null }]);
    let after = change(&bob, &ours, back).unwrap();
    assert_eq!((&after["tiles"][0]["show"], &after["by"]["member"]), (&json!(null), &json!(bob.member)));
    let again = o.ok("dashboards.get", json!({ "dashboard": ours }));
    assert_eq!((&again["tiles"][0]["title"], count(&again, 0)), (&json!("Hidden"), json!(1)));

    // One that is not shared is nobody else's to see.
    let own = text(&o.at(&bob, "dashboards.save", json!({ "name": "Mine", "tiles": [] })).unwrap()["id"]);
    assert!(o.at(&eve, "dashboards.get", json!({ "dashboard": own })).is_err());
    let listed = o.at(&eve, "dashboards.list", json!({})).unwrap();
    assert!(!listed.to_string().contains(&own));
    o.at(&bob, "dashboards.remove", json!({ "dashboard": ours })).unwrap();
}

/// PLAN-18: what a tile says about runs and their cost is what the page about usage says.
#[test]
fn a_tile_says_the_same_as_the_page_behind_it() {
    let o = Org::new();
    let words = "name = 'Look'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nact = { op = 'tickets.list', input = { team = 'core' } }\n";
    let bad = "name = 'Fall'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nact = { op = 'tickets.list', input = { team = 'gone' } }\n";
    for (text_of, times) in [(words, 2), (bad, 1)] {
        let w = text(&o.ok("workflows.save", json!({ "place": "team:core", "text": text_of }))["id"]);
        o.ok("workflows.turn_on", json!({ "workflow": w }));
        for _ in 0..times {
            o.ok("workflows.start", json!({ "workflow": w }));
            o.settle();
        }
    }
    let used = o.ok("usage.get", json!({ "place": "team:core", "days": 7 }));
    let tiles = json!([
        { "show": { "of": "runs", "place": "team:core", "days": 7 } },
        { "show": { "of": "cost", "days": 7 } },
        { "show": { "of": "evidence" } },
        { "show": { "of": "queue" } },
    ]);
    let d = o.ok("dashboards.save", json!({ "name": "Runs", "tiles": tiles }));
    let n = |i: usize| d["tiles"][i]["numbers"].clone();
    assert_eq!((&n(0)["number"], &n(0)["bad"]), (&used["all"]["runs"], &used["all"]["failed"]));
    assert_eq!((&n(0)["number"], &n(0)["bad"]), (&json!(3), &json!(1)));
    assert_eq!(list(&n(0)["points"]).len(), list(&used["by_day"]).len());
    assert_eq!(list(&n(0)["rows"])[0]["name"], "Look");
    assert_eq!(n(1)["number"], used["all"]["cost"]);
    assert_eq!((&n(2)["number"], &n(3)["number"]), (&json!(0), &json!(0)));
}
