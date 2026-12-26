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

#[test]
fn what_was_said_and_decided_is_found_by_those_who_were_there() {
    let o = Org::new();
    let [ada, eve] = ["Ada", "Eve"].map(|n| o.add(n));
    let new = json!({ "name": "harbour", "purpose": "The harbour", "private": true });
    let channel = o.ok("chat.create_channel", new)["id"].as_str().unwrap().to_owned();
    o.ok("chat.add_members", json!({ "channel": channel, "members": [ada.member] }));
    let at = format!("channel:{channel}");
    let say = |text: &str| {
        let m = o.ok("chat.post", json!({ "conversation": at, "text": text }))["message"]["id"].clone();
        m.as_str().unwrap().to_owned()
    };
    let (first, second) = (say("The crane groans at night.\nAlways after rain."), say("Who hears the crane?"));
    let ask = json!({
        "conversation": at, "question": "Do we oil the crane?", "ask": [ada.member],
        "options": [{ "label": "Oil it", "consequence": "Quiet by noon" }, { "label": "Leave it" }],
    });
    let d = o.ok("decisions.ask", ask)["id"].as_str().unwrap().to_owned();

    let found = |who: &Actor, more: Value| {
        let mut input = json!({ "text": "crane" });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let mut all = o.found(who, input);
        all.sort();
        all
    };
    let (groans, hears, oil) = ("The crane groans at night.", "Who hears the crane?", "Do we oil the crane?");
    // The message that asks for the decision is not there as well.
    assert_eq!(found(&ada, json!({})), [oil, groans, hears]);
    assert_eq!(found(&eve, json!({})), [""; 0]);
    assert_eq!(found(&ada, json!({ "text": "always rain", "kinds": ["message"] })), [groans]);
    assert_eq!(found(&ada, json!({ "text": "quiet noon", "open": true })), [oil]);

    let answer = json!({ "decision": d, "option": 0, "comment": "Before the regatta" });
    o.at(&ada, "decisions.answer", answer).unwrap();
    assert_eq!(found(&ada, json!({ "text": "regatta", "open": false })), [oil]);
    // It says how it ended, and not only that it did.
    let stands = |text: &str| o.at(&ada, "search.find", json!({ "text": text })).unwrap()["items"][0]["stands"].clone();
    assert_eq!(stands("regatta"), "answered");
    o.ok("chat.edit", json!({ "message": second, "text": "Who hears it?" }));
    o.ok("chat.delete", json!({ "message": first }));
    assert_eq!(found(&ada, json!({})), [oil]);

    // Past the time that messages are kept, one is not found, although nothing has removed it yet.
    let hears = json!({ "text": "hears" });
    assert_eq!(found(&ada, hears.clone()), ["Who hears it?"]);
    o.ok("chat.edit_channel", json!({ "channel": channel, "keep_days": 1 }));
    o.read();
    let days = |n: u64| {
        let out = world::ask(&o.engine, "r", &ada, "search.find", hears.clone(), None, n * 24 * 60 * 60_000).unwrap();
        out.output["items"].as_array().unwrap().len()
    };
    assert_eq!((days(0), days(2)), (1, 0));
}

/// A word is traced to who wrote it first, wherever that was, and it is said whether any person ever wrote it
/// (FAC-29). What someone cannot read is not there for them.
#[test]
fn a_word_is_traced_to_who_wrote_it_first() {
    let o = Org::new();
    let ada = o.add("Ada");
    let bot = |name: &str| {
        let m = o.ok("access.add_member", json!({ "name": name, "kind": "agent" }))["id"].as_str().unwrap().to_owned();
        o.ok("access.give", json!({ "place": "team:tide", "to": { "member": m }, "level": "write" }));
        Actor::member(&m, "mcp")
    };
    o.ok("access.create_team", json!({ "name": "Tide", "handle": "tide", "visibility": "organization" }));
    let (one, two) = (bot("One"), bot("Two"));
    let at = |now: u64, who: &Actor, op: &str, input: Value| {
        world::ask(&o.engine, "r", who, op, input, None, now).unwrap_or_else(|e| panic!("{op}: {e:?}")).output
    };
    let new = json!({ "team": "tide", "title": "Count the crates", "criteria": [], "description": "Halogen lamps." });
    let ticket = at(10, &o.boss, "tickets.create", new)["id"].as_str().unwrap().to_owned();
    let private = json!({ "name": "deck", "purpose": "The deck", "private": true });
    let channel = at(11, &o.boss, "chat.create_channel", private)["id"].as_str().unwrap().to_owned();
    at(12, &o.boss, "chat.add_members", json!({ "channel": channel, "members": [one.member, two.member] }));
    at(
        20,
        &one,
        "chat.post",
        json!({ "conversation": format!("channel:{channel}"), "text": "A halo is a count nobody checked." }),
    );
    let hold = at(30, &two, "tickets.claim", json!({ "ticket": ticket, "minutes": 60 }))["hold"]["epoch"].clone();
    at(
        40,
        &two,
        "tickets.note",
        json!({ "ticket": ticket, "epoch": hold, "progress": "Two Halos drift.", "next": "Drain them." }),
    );
    at(50, &two, "tickets.note", json!({ "ticket": ticket, "epoch": hold, "progress": "One halo left.", "next": "" }));
    o.read();
    let origin = |who: &Actor, words: &str| at(60, who, "search.origin", json!({ "words": words }));
    let first = |x: &Value| {
        let s = |f: &str| x["first"][f].as_str().unwrap_or_default().to_owned();
        (s("by"), s("about"), x["first"]["at"].as_u64().unwrap_or_default())
    };

    // The owner was in the channel. Ada sees the ticket alone, and nothing says that there is more.
    let all = origin(&o.boss, "“halos”");
    assert_eq!((first(&all).0, first(&all).2), (one.member.clone(), 20));
    assert_eq!((&all["places"], &all["agents"], &all["people"]), (&json!(2), &json!(2), &json!(0)), "not the lamps");
    assert_eq!(all["first_person"], json!(null), "only agents wrote it");
    let hers = origin(&ada, "halo");
    assert_eq!(first(&hers), (two.member.clone(), format!("ticket:{ticket}"), 40), "the note, and not the ticket");
    assert_eq!(hers["more"], false);

    // Whoever explains it did not bring it up.
    at(65, &o.boss, "memory.save", json!({ "place": "team:tide", "word": "halo", "text": "A count nobody checked." }));
    o.read();
    let all = origin(&o.boss, "halo");
    assert_eq!((&all["places"], &all["first_person"]), (&json!(2), &json!(null)));

    // Once a person writes it, that is said too, and what was first stays first.
    at(70, &o.boss, "chat.post", json!({ "conversation": format!("ticket:{ticket}"), "text": "What is a halo?" }));
    o.read();
    let all = origin(&o.boss, "halo");
    assert_eq!((&all["first"]["by"], &all["first_person"]["by"]), (&json!(one.member), &json!(o.boss.member)));
    assert_eq!(first(&origin(&ada, "lantern")).0, "", "nobody wrote that");
    assert!(o.at(&ada, "search.origin", json!({ "words": "…" })).is_err());
}

/// What a word means is said once, by a person or an agent, where it is used, and found by the word.
#[test]
fn a_word_is_explained_once_for_everyone_who_meets_it() {
    let o = Org::new();
    let (ada, eve) = (o.add("Ada"), o.add("Eve"));
    o.ok("access.create_team", json!({ "name": "Tide", "handle": "tide", "visibility": "private" }));
    o.ok("access.give", json!({ "place": "team:tide", "to": { "member": ada.member }, "level": "read" }));
    let save = |text: &str| json!({ "place": "team:tide", "word": "Halo", "text": text });
    let f = o.ok("memory.save", save("A count that nobody checked."))["id"].as_str().unwrap().to_owned();
    let again = o.at(&o.boss, "memory.save", save("Something else.")).unwrap_err();
    assert!(again.message.contains("explained here already"), "{}", again.message);
    let words = |who: &Actor| o.at(who, "memory.words", json!({ "word": "halo" })).unwrap()["items"].clone();
    let x = words(&ada)[0].clone();
    assert_eq!(
        (&x["meaning"], &x["by_person"], &x["can_change"]),
        (&json!("A count that nobody checked."), &json!(true), &json!(false))
    );
    assert_eq!(words(&eve), json!([]), "they cannot read that team");
    assert_eq!(o.found(&ada, json!({ "text": "halo" })), ["“Halo” means: A count that nobody checked."]);
    // Whoever begins on work with the word is told, in a sentence that says what it is.
    let ticket = o.ok("tickets.create", json!({ "team": "tide", "title": "Drain each halo", "criteria": [] }));
    let context = o.ok("tickets.context", json!({ "ticket": ticket["id"] }));
    let told = |s: &Value| s["text"] == "“Halo” means: A count that nobody checked.";
    assert!(context["sections"].as_array().unwrap().iter().any(told), "{context}");
    o.ok("memory.correct", json!({ "fact": f, "text": "A count that one of two houses has not sent." }));
    assert_eq!(words(&ada)[0]["meaning"], "A count that one of two houses has not sent.");
    o.ok("memory.retire", json!({ "fact": f, "reason": "Nobody uses it any more." }));
    assert_eq!(words(&ada), json!([]));
    o.ok("memory.save", save("It can be explained anew."));
}

#[test]
fn claims_with_their_checks_and_releases_are_found() {
    let o = Org::new();
    let ada = o.add("Ada");
    let repo = o.ok("code.create", json!({ "name": "crane" }))["id"].as_str().unwrap().to_owned();
    let p = Pushing { repo: &repo, branch: "main", from: None, parents: &[], files: &[("a", "1")] };
    world::push(&o.engine, &o.files, "r", &o.boss, &p, 10).unwrap();
    let new = json!({ "repo": repo, "text": "It never drops its load." });
    let claim = o.ok("evidence.add_claim", new)["id"].as_str().unwrap().to_owned();
    let is = |who: &Actor, text: &str, titles: &[&str]| {
        assert_eq!(o.found(who, json!({ "text": text })), titles, "{text}");
    };
    is(&ada, "drops load", &["It never drops its load."]);
    let link = json!({ "repo": repo, "claim": claim, "check": "Kani/grip::holds", "reading": "The hook stays shut." });
    o.ok("evidence.link", link);
    is(&ada, "hook shut", &["It never drops its load."]);
    is(&ada, "grip", &["It never drops its load."]);

    // A draft is found only by those who can write there.
    let new =
        json!({ "repo": repo, "tag": "v1", "title": "First", "notes": "Lifts ten tons.", "at": "main", "draft": true });
    let release = o.ok("code.create_release", new)["id"].clone();
    is(&o.boss, "ten tons", &["First"]);
    is(&ada, "ten tons", &[]);
    let publish = json!({ "repo": repo, "release": release, "tag": "v1", "title": "First", "notes": "Lifts ten tons.", "publish": true });
    o.ok("code.edit_release", publish);
    is(&ada, "ten tons", &["First"]);
    o.ok("code.delete_release", json!({ "repo": repo, "release": release }));
    is(&ada, "ten tons", &[]);
}

#[test]
fn what_has_a_name_is_found_by_it_and_only_by_those_who_can_read_it() {
    let o = Org::new();
    let ada = o.add("Ada");
    let made = |op: &str, input: Value| o.ok(op, input)["id"].as_str().unwrap().to_owned();
    // All of it is in a private team or repository.
    o.ok("access.create_team", json!({ "name": "Hush", "handle": "hush", "visibility": "private" }));
    let project = made("projects.create", json!({ "name": "Tent", "goal": "Shade", "teams": ["hush"] }));
    let repo = made("code.create", json!({ "name": "marquee", "visibility": "private" }));
    let p = Pushing { repo: &repo, branch: "main", from: None, parents: &[], files: &[("a", "1")] };
    world::push(&o.engine, &o.files, "r", &o.boss, &p, 10).unwrap();
    o.ok("queue.set", json!({ "repo": repo, "most": 3, "reason": "Few changes." }));
    let direction = o.ok(
        "directions.propose",
        json!({ "project": project, "kind": "new_goal", "goal": "Waterproof", "why": "It rains." }),
    )["direction"]["id"]
        .clone();
    let first = json!([{ "create": { "title": "Order rope" } }]);
    let tickets = json!([{ "show": { "of": "tickets", "look": { "teams": ["hush"] } } }]);
    let all = [
        ("proposal", "pegs", made("proposals.ask", json!({ "team": "hush", "goal": "Hammer in the pegs" }))),
        (
            "template",
            "pitching",
            made("templates.save", json!({ "team": "hush", "name": "Pitching", "changes": first })),
        ),
        (
            "schedule",
            "canvas",
            made("recurring.save", json!({ "team": "hush", "title": "Air the canvas", "rhythm": { "days": 3 } })),
        ),
        (
            "view",
            "guylines",
            made("views.save", json!({ "name": "Guylines", "look": { "teams": ["hush"] }, "share_with": "hush" })),
        ),
        (
            "dashboard",
            "weather",
            made("dashboards.save", json!({ "name": "Weather", "share_with": "team:hush", "tiles": tickets })),
        ),
        (
            "outgoing_address",
            "campsite",
            made(
                "outgoing.create",
                json!({ "name": "Campsite", "url": "https://example.com/camp", "place": "team:hush" }),
            ),
        ),
        ("customer", "scouts", made("customers.save", json!({ "name": "Scouts" }))),
        (
            "vulnerability",
            "zipper",
            made(
                "security.report",
                json!({ "repo": repo, "title": "The zipper opens", "description": "From outside." }),
            ),
        ),
        ("direction", "waterproof", direction.as_str().unwrap().to_owned()),
        ("queue", "marquee main", format!("{repo}/main")),
    ];
    o.read();
    for (kind, text, id) in all {
        let hits =
            |who: &Actor| o.at(who, "search.find", json!({ "text": text, "kinds": [kind] })).unwrap()["items"].clone();
        let hers = hits(&o.boss);
        assert_eq!(hers.as_array().unwrap().len(), 1, "{kind}: {hers}");
        assert_eq!(hers[0]["subject"], format!("{kind}:{id}"));
        assert_eq!(hits(&ada), json!([]), "{kind}");
    }

    // A question about a public repository is for everyone.
    o.ok("code.create", json!({ "name": "kite", "visibility": "public" }));
    o.ok("questions.set_place", json!({ "repo": "kite", "open": true }));
    o.ok("questions.ask", json!({ "repo": "kite", "title": "How long is the string?", "text": "Mine is short." }));
    assert_eq!(o.found(&ada, json!({ "text": "string", "kinds": ["topic"] })), ["How long is the string?"]);
}
