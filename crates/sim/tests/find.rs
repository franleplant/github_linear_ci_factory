//! One search over everything, across the areas it comes from (NAV-5, G8).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use find::index::InMemory;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::world::{self, Pushing};
use std::sync::Arc;

#[test]
fn the_reference_keeps_the_search_contract() {
    assert!(sim::index_contract::check(&InMemory::default(), "r") > 200);
}

struct Org {
    engine: Engine,
    files: Files,
    boss: Actor,
}
fn person(id: &str) -> Actor {
    Actor { in_person: true, ..Actor::member(id, "web") }
}
impl Org {
    fn new() -> Self {
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone());
        let boss = person(&world::found(&engine, "r").owner);
        Org { engine, files, boss }
    }
    fn at(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Refusal> {
        match world::ask(&self.engine, "r", who, op, input, None, 10) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r),
            Err(other) => panic!("{op}: {other:?}"),
        }
    }
    fn ok(&self, op: &str, input: Value) -> Value {
        self.at(&self.boss, op, input).unwrap_or_else(|r| panic!("{op}: {}", r.message))
    }
    fn add(&self, name: &str) -> Actor {
        person(self.ok("access.add_member", json!({ "name": name, "kind": "person" }))["id"].as_str().unwrap())
    }
    fn read(&self) {
        while find::follow::work(&self.engine, "r", 10).unwrap() {}
    }
    fn found(&self, who: &Actor, input: Value) -> Vec<String> {
        self.read();
        let out = self.at(who, "search.find", input).unwrap();
        out["items"].as_array().unwrap().iter().map(|i| i["title"].as_str().unwrap().to_owned()).collect()
    }
}

#[test]
fn everything_is_found_by_its_words_with_filters() {
    let o = Org::new();
    let ada = o.add("Ada Lamp");
    let t = o.ok(
        "tickets.create",
        json!({ "team": "core", "title": "The lamp flickers", "description": "Over the till, since Monday." }),
    );
    let id = t["id"].as_str().unwrap();
    o.ok(
        "tickets.create",
        json!({ "team": "core", "title": "Buy bulbs", "description": "For every lamp.", "assignee": ada.member }),
    );
    o.ok("projects.create", json!({ "name": "New lamps", "goal": "Light", "teams": ["core"] }));
    let repo = o.ok("code.create", json!({ "name": "lamp-control" }))["id"].as_str().unwrap().to_owned();
    let push = |branch: &str, onto: &[objects::Oid], files: &[(&str, &str)]| {
        let p = Pushing { repo: &repo, branch, from: None, parents: onto, files };
        world::push(&o.engine, &o.files, "r", &o.boss, &p, 10).unwrap()
    };
    let first = push("main", &[], &[("a", "1")]);
    push("dim", &[first], &[("a", "2")]);
    let new =
        json!({ "repo": repo, "branch": "dim", "title": "Dim it at night", "description": "So that the lamp lasts." });
    o.ok("pulls.create", new);

    // First what is called so, then what speaks of it.
    let all = o.found(&o.boss, json!({ "text": "lamp" }));
    let (named, spoken) = all.split_at(4);
    let mut named = named.to_vec();
    named.sort();
    assert_eq!(named, ["Ada Lamp", "New lamps", "The lamp flickers", "lamp-control"]);
    let mut spoken = spoken.to_vec();
    spoken.sort();
    assert_eq!(spoken, ["Buy bulbs", "Dim it at night"]);
    assert_eq!(all[3], "New lamps", "a whole word fits better than the beginning of one");

    let is = |input: Value, titles: &[&str]| assert_eq!(o.found(&o.boss, input.clone()), titles, "{input}");
    is(json!({ "text": "lamp till" }), &["The lamp flickers"]);
    is(json!({ "text": "\"lamp lasts\"" }), &["Dim it at night"]);
    is(json!({ "text": "\"lasts lamp\"" }), &[]);
    is(json!({ "text": "lamp", "kinds": ["project"] }), &["New lamps"]);
    is(json!({ "text": "lamp", "place": format!("repo:{repo}"), "kinds": ["pull"] }), &["Dim it at night"]);
    is(json!({ "text": "", "who": ada.member }), &["Buy bulbs"]);
    is(json!({ "text": "" }), &[]);
    let shown = o.ok("search.find", json!({ "text": "till" }))["items"][0].clone();
    assert_eq!(shown["subject"], format!("ticket:{id}"));
    assert_eq!(
        shown["extract"],
        json!([{ "text": "Over the " }, { "text": "till", "found": true }, { "text": ", since Monday." }])
    );
    let refused = o.at(&o.boss, "search.find", json!({ "text": "x", "kinds": ["tiket"] })).unwrap_err();
    assert!(refused.message.contains("There are: ticket, pull"), "{}", refused.message);

    // What changed is found as it is now.
    o.ok("tickets.update", json!({ "ticket": id, "title": "The bulb flickers" }));
    is(json!({ "text": "\"the lamp flickers\"" }), &[]);
    is(json!({ "text": "flickers bulb" }), &["The bulb flickers"]);
    o.ok("tickets.cancel", json!({ "ticket": id, "reason": "Sold it" }));
    is(json!({ "text": "flickers", "open": true }), &[]);
    is(json!({ "text": "sold", "open": false }), &["The bulb flickers"]);
}

#[test]
fn nobody_finds_what_they_cannot_read() {
    let o = Org::new();
    let ada = o.add("Ada");
    o.ok("access.create_team", json!({ "name": "Hush", "handle": "hush", "visibility": "private" }));
    for i in 0..30 {
        o.ok("tickets.create", json!({ "team": "hush", "title": format!("Secret lamp {i}") }));
    }
    o.ok("tickets.create", json!({ "team": "core", "title": "Open", "description": "a lamp" }));
    // However much there is that she cannot read, she gets all of what she can on the first page.
    let hers = json!({ "text": "lamp", "limit": 5 });
    assert_eq!(o.found(&ada, hers.clone()), ["Open"]);
    let out = o.at(&ada, "search.find", hers.clone()).unwrap();
    assert!(!out.to_string().contains("Secret") && out["next"].is_null(), "{out}");
    let (mut seen, mut after) = (0, Value::Null);
    loop {
        let page = o.ok("search.find", json!({ "text": "lamp", "limit": 7, "after": after }));
        seen += page["items"].as_array().unwrap().len();
        after = page["next"].clone();
        if after.is_null() {
            break;
        }
    }
    assert_eq!(seen, 31);

    // The index still names it after access was taken away, and that shows nothing.
    let give = |level: &str| {
        o.ok("access.give", json!({ "place": "team:hush", "to": { "member": ada.member }, "level": level }))
    };
    give("read");
    assert_eq!(o.found(&ada, json!({ "text": "secret 7" })), ["Secret lamp 7"]);
    give("none");
    assert_eq!(o.found(&ada, json!({ "text": "secret" })), [""; 0]);
}

#[test]
fn what_is_connected_to_what_someone_looks_at_comes_first_and_everything_once() {
    let o = Org::new();
    let ada = o.add("Ada");
    o.ok("access.create_team", json!({ "name": "Hush", "handle": "hush", "visibility": "private" }));
    let ticket = |team: &str, title: &str, text: &str| {
        let input = json!({ "team": team, "title": title, "description": text });
        o.ok("tickets.create", input)["id"].as_str().unwrap().to_owned()
    };
    let parent = ticket("core", "Light the hall", "Every lamp in it.");
    let hidden = ticket("hush", "Secret lamp", "");
    let looked_at = ticket("core", "Hang a lamp", "");
    let unfit = ticket("core", "Paint", "");
    for (child, over) in [(&looked_at, &parent), (&unfit, &looked_at)] {
        o.ok("tickets.link", json!({ "ticket": child, "kind": "child_of", "other": over }));
    }
    let all: Vec<String> = (0..9).map(|n| ticket("core", &format!("Lamp {n}"), "")).collect();
    let about = format!("ticket:{looked_at}");

    // It only speaks of lamps, and the others are called so, but it belongs to what she looks at.
    o.read();
    let (mut seen, mut near, mut after) = (Vec::new(), Vec::new(), Value::Null);
    loop {
        let input = json!({ "text": "lamp", "about": about, "limit": 4, "after": after });
        let page = o.at(&ada, "search.find", input).unwrap();
        for i in page["items"].as_array().unwrap() {
            seen.push(i["subject"].as_str().unwrap().to_owned());
            if i["near"] == true {
                near.push(seen.last().unwrap().clone());
            }
        }
        after = page["next"].clone();
        if after.is_null() {
            break;
        }
    }
    assert_eq!(near, [format!("ticket:{parent}")]);
    assert_eq!(seen[0], near[0]);
    let mut expected: Vec<String> = all.iter().chain([&parent, &looked_at]).map(|t| format!("ticket:{t}")).collect();
    expected.sort();
    seen.sort();
    assert_eq!(seen, expected, "everything that fits, once");

    // Looking at what one cannot see is like looking at nothing (G8).
    let find = |about: Value| o.at(&ada, "search.find", json!({ "text": "lamp", "about": about })).unwrap();
    assert_eq!(find(json!(format!("ticket:{hidden}"))), find(Value::Null));
}
