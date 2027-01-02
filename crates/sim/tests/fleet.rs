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
    fn no(&self, who: &Actor, op: &str, input: &Value) -> String {
        let done = world::ask(&self.engine, "r", who, op, input.clone(), None, self.now.get());
        format!("{:?}", done.expect_err(op))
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

/// An agent is judged by what it gave up as well, with its own reason.
#[test]
fn what_an_agent_left_unfinished_is_on_its_page_with_why() {
    let o = Org::new();
    let (scout, other) = (o.outside("Scout"), o.outside("Other"));
    let nobody = o.add("Nobody", "person");
    let input = json!({ "place": "team:core", "to": { "member": nobody.member }, "level": "read" });
    o.ok(&o.boss, "access.give", input);
    let hidden = json!({ "name": "Vault", "handle": "vault", "visibility": "private" });
    o.ok(&o.boss, "access.create_team", hidden);
    let input = json!({ "place": "team:vault", "to": { "member": scout.member }, "level": "write" });
    o.ok(&o.boss, "access.give", input);
    let lately = |who: &Actor, of: &Actor| {
        while world::follow(&o.engine, "r", o.now.get()).unwrap() {}
        let all = o.ok(who, "fleet.roster", json!({ "agent": of.member }))["agents"][0]["lately"].clone();
        let line = |d: &Value| (d["about"].clone(), d["became"].clone(), d["said"].clone());
        all.as_array().into_iter().flatten().map(line).collect::<Vec<_>>()
    };
    let take = |team: &str, title: &str| {
        let t = o.ok(&o.boss, "tickets.create", json!({ "team": team, "title": title }))["id"].clone();
        let held = o.ok(&scout, "tickets.claim", json!({ "ticket": t }));
        let about = json!(format!("ticket:{}", t.as_str().unwrap()));
        (json!({ "ticket": t, "epoch": held["hold"]["epoch"] }), about)
    };
    let note = |on: &Value, why: &str| {
        let mut input = on.clone();
        input["findings"] = json!(why);
        o.ok(&scout, "tickets.note", input);
    };
    let (held, about) = take("core", "Remember the regulars");
    note(&held, "The list is only on paper.");
    assert_eq!(lately(&o.boss, &scout), vec![], "it is still at it");
    o.ok(&scout, "tickets.release", held.clone());
    let why = (about.clone(), json!("left"), json!("The list is only on paper."));
    assert_eq!(lately(&o.boss, &scout), vec![why.clone()]);
    // Someone else going on with it changes nothing about that, and is not said of them.
    o.ok(&other, "tickets.claim", json!({ "ticket": held["ticket"] }));
    assert_eq!(lately(&o.boss, &scout), vec![why.clone()]);
    assert_eq!(lately(&o.boss, &other), vec![]);

    // What nobody may see is not told to them.
    o.later(MINUTE);
    let (held, secret) = take("vault", "Count the gold");
    o.ok(&scout, "tickets.release", held);
    let (told, seen) = (lately(&o.boss, &scout), lately(&nobody, &scout));
    assert_eq!(told[0], (secret.clone(), json!("left"), Value::Null), "without a reason where it gave none");
    assert_eq!(seen, vec![why.clone()]);

    // A ticket that a person takes away was not left by it, and one that it goes on with is not either.
    o.later(MINUTE);
    let (held, taken) = take("core", "Sweep the floor");
    o.ok(&o.boss, "tickets.release", json!({ "ticket": held["ticket"], "epoch": held["epoch"] }));
    assert!(!lately(&o.boss, &scout).iter().any(|(about, ..)| *about == taken));
    let (held, again) = take("core", "Wash the cups");
    o.ok(&scout, "tickets.release", held.clone());
    assert_eq!(lately(&o.boss, &scout)[0].0, again);
    o.ok(&scout, "tickets.claim", json!({ "ticket": held["ticket"] }));
    assert!(!lately(&o.boss, &scout).iter().any(|(about, ..)| *about == again));
    o.later(29 * DAY);
    assert!(!lately(&o.boss, &scout).contains(&why), "only the last 28 days are listed");
}

/// Holding a ticket is not the same as going on with it.
#[test]
fn an_agent_that_asked_or_fell_silent_does_not_count_as_at_work() {
    let o = Org::new();
    let scout = o.outside("Scout");
    let add = |title: &str| {
        let t = o.ok(&o.boss, "tickets.create", json!({ "team": "core", "title": title }));
        (t["id"].clone(), format!("ticket:{}", t["id"].as_str().unwrap()))
    };
    let (t, about) = add("Fix it");
    o.ok(&scout, "tickets.claim", json!({ "ticket": t, "minutes": 1440 }));
    let options = json!([{ "label": "Yes", "consequence": "" }, { "label": "No", "consequence": "" }]);
    let ask = json!({ "conversation": about, "question": "Go on?", "options": options, "ask": [o.boss.member], "about": [about] });
    let asked = o.ok(&scout, "decisions.ask", ask);
    o.later(11 * MINUTE);
    assert_eq!(o.one(&o.boss, "Scout")["state"], "waiting", "it holds a ticket that it asked about");
    o.ok(&o.boss, "decisions.answer", json!({ "decision": asked["id"], "option": 0 }));
    assert_eq!(o.one(&o.boss, "Scout")["state"], "working");

    let doing = || o.ok(&o.boss, "home.agents", json!({}))["agents"][0]["work"][0].clone();
    o.later(3 * 60 * MINUTE);
    assert_eq!(o.one(&o.boss, "Scout")["state"], "silent");
    assert!(doing()["quiet_since"].is_u64(), "both pages say so");
    // A message about something else is a sign of life too, for as long as it is recent.
    let (_, other) = add("Something else");
    o.ok(&scout, "chat.post", json!({ "conversation": other, "text": "I saw this elsewhere" }));
    let heard = o.now.get();
    o.later(11 * MINUTE);
    assert_eq!((&o.one(&o.boss, "Scout")["state"], &doing()["quiet_since"]), (&json!("working"), &Value::Null));
    o.later(3 * 60 * MINUTE);
    assert_eq!((&o.one(&o.boss, "Scout")["state"], &doing()["quiet_since"]), (&json!("silent"), &json!(heard)));
}

/// An agent that took a ticket by itself and ended without a word is silent, and not free for the next one.
#[test]
fn an_agent_that_dropped_its_ticket_without_a_word_is_not_without_work() {
    let o = Org::new();
    let (scout, other) = (o.outside("Scout"), o.outside("Other"));
    let add = |title: &str| o.ok(&o.boss, "tickets.create", json!({ "team": "core", "title": title }))["id"].clone();
    let (t, other_ticket) = (add("Fix it"), add("Paint it"));
    o.ok(&scout, "tickets.claim", json!({ "ticket": t, "minutes": 30 }));
    let took = o.now.get();
    let free = || o.ok(&o.boss, "tickets.free_agents", json!({}));
    let work = || o.ok(&o.boss, "home.agents", json!({ "agent": scout.member }))["agents"][0]["work"][0].clone();
    o.later(31 * MINUTE);
    // Others can take it at once, and it may still be at it.
    assert_eq!(
        (&work()["about"], &work()["quiet_since"]),
        (&json!(format!("ticket:{}", t.as_str().unwrap())), &Value::Null)
    );
    assert_eq!(free()["teams"][0]["agents"], json!([other.member]));
    assert_eq!((&free()["teams"][0]["ready_count"], &free()["teams"][0]["stopped_at"]), (&json!(2), &json!(1)));
    assert_eq!(free()["at_work"], Value::Null, "nobody is asked to let it go on");
    // The list of tickets tells it from one that nobody has begun.
    let stopped = || -> Vec<(Value, Value)> {
        let all = o.ok(&o.boss, "tickets.list", json!({ "team": "core" }))["items"].clone();
        all.as_array().unwrap().iter().map(|x| (x["id"].clone(), x["stopped"].clone())).collect()
    };
    assert!(stopped().contains(&(t.clone(), json!(scout.member))), "{:?}", stopped());
    assert!(stopped().contains(&(other_ticket.clone(), Value::Null)), "{:?}", stopped());
    // One agent is free, and gets the ticket that nobody may still be at.
    assert_eq!(free()["teams"][0]["gives"][0]["ticket"], other_ticket);
    o.ok(&o.boss, "tickets.update", json!({ "ticket": other_ticket, "assignee": o.boss.member }));
    let first = free()["teams"][0]["look_first"][0].clone();
    let was = json!([{ "ticket": t, "agent": scout.member, "heard": took }]);
    assert_eq!(free()["teams"][0]["stopped"], was, "it did not say that it stops");
    assert_eq!((&first["ticket"], &first["had"]["holder"]), (&t, &json!(scout.member)), "{first}");
    o.ok(&o.boss, "tickets.update", json!({ "ticket": other_ticket, "clear": ["assignee"] }));
    // The goal that it is for says so as well.
    let goal = o.ok(&o.boss, "projects.create", json!({ "name": "A dry house", "teams": ["core"] }))["id"].clone();
    o.ok(&o.boss, "tickets.update", json!({ "ticket": t, "project": goal }));
    o.ok(&o.boss, "tickets.update", json!({ "ticket": other_ticket, "project": goal }));
    let now = o.ok(&o.boss, "projects.get", json!({ "project": goal }))["now"].clone();
    assert_eq!((&now["ready"], &now["stopped"], &now["workers"]), (&json!(2), &json!(1), &json!([])), "{now}");
    assert_eq!(now["stopped_at"], json!([format!("ticket:{}", t.as_str().unwrap())]), "{now}");
    // Of its tickets, the one that nobody may still be at goes out first here too. The other goal has none.
    let of = |goal: &Value| o.ok(&o.boss, "tickets.free_agents", json!({ "project": goal }));
    let team = of(&goal)["teams"][0].clone();
    assert_eq!((&team["gives"][0]["ticket"], &team["ready_count"]), (&other_ticket, &json!(2)), "{team}");
    // A team without a free agent has none to give out, and its tickets are counted all the same.
    o.ok(&o.boss, "access.create_team", json!({ "name": "Roof", "handle": "roof", "visibility": "organization" }));
    o.ok(&o.boss, "projects.edit", json!({ "project": goal, "teams": ["core", "roof"] }));
    let tiles = json!({ "team": "roof", "title": "Lay the tiles", "project": goal });
    let tiles = o.ok(&o.boss, "tickets.create", tiles)["id"].clone();
    assert_eq!((of(&goal)["teams"].as_array().unwrap().len(), &of(&goal)["ready_count"]), (1, &json!(3)));
    o.ok(&o.boss, "tickets.cancel", json!({ "ticket": tiles, "reason": "No tiles" }));
    let empty = o.ok(&o.boss, "projects.create", json!({ "name": "A dry barn", "teams": ["core"] }))["id"].clone();
    assert_eq!(of(&empty), json!({ "agents": 0, "teams": [], "ready_count": 0, "not_begun": [], "no_team": [] }));
    assert!(o.no(&o.boss, "tickets.free_agents", &json!({ "project": "nothere" })).contains("such project"));
    // While a person has it paused, nobody is missed at it, and the list of agents says the same.
    let pause =
        json!({ "of": format!("project:{}", goal.as_str().unwrap()), "kind": "pause", "why": "The roof comes first" });
    let pause = o.ok(&o.boss, "fleet.steer", pause)["steering"]["id"].clone();
    let now = o.ok(&o.boss, "projects.get", json!({ "project": goal }))["now"].clone();
    assert_eq!((&now["ready"], &now["stopped"], &now["stopped_at"]), (&json!(0), &json!(0), &Value::Null), "{now}");
    o.ok(&o.boss, "fleet.resume", json!({ "steering": pause }));
    assert_eq!(o.ok(&o.boss, "projects.get", json!({ "project": goal }))["now"]["stopped"], json!(1));
    let before = || o.ok(&o.boss, "tickets.before_giving", json!({ "ticket": t }))["had"]["holder"].clone();
    assert_eq!(before(), json!(scout.member), "whoever gives it alone hears the same");
    o.later(2 * 60 * MINUTE);
    assert_eq!(before(), Value::Null);
    assert_eq!((&o.one(&o.boss, "Scout")["state"], &work()["quiet_since"]), (&json!("silent"), &json!(took)));
    let had = o.ok(&o.boss, "tickets.get", json!({ "ticket": t }))["ticket"]["had"].clone();
    assert_eq!((&had["holder"], &had["heard"]), (&json!(scout.member), &json!(took)));

    // What it says there is still about this ticket. Anything else shows that it goes on with something else.
    let on = |ticket: &Value| format!("ticket:{}", ticket.as_str().unwrap());
    o.ok(&scout, "chat.post", json!({ "conversation": on(&t), "text": "Halfway" }));
    let said = o.now.get();
    o.later(11 * MINUTE);
    assert_eq!(before(), json!(scout.member), "every page and answer counts that as a sign of life");
    let had = o.ok(&o.boss, "tickets.get", json!({ "ticket": t }))["ticket"]["had"].clone();
    assert_eq!((&o.one(&o.boss, "Scout")["state"], &had["heard"]), (&json!("working"), &json!(said)));
    o.later(2 * 60 * MINUTE);
    assert_eq!((&o.one(&o.boss, "Scout")["state"], &work()["quiet_since"]), (&json!("silent"), &json!(said)));
    o.ok(&scout, "chat.post", json!({ "conversation": on(&other_ticket), "text": "I am back" }));
    o.later(11 * MINUTE);
    assert_eq!(o.one(&o.boss, "Scout")["state"], "idle");
    assert_eq!(free()["agents"], 2);
    // Once someone else has it, it says nothing about the one before.
    o.ok(&other, "tickets.claim", json!({ "ticket": t, "minutes": 30 }));
    assert_eq!(o.ok(&o.boss, "tickets.get", json!({ "ticket": t }))["ticket"]["had"], Value::Null);
    o.later(8 * DAY);
    assert_eq!(o.one(&o.boss, "Other")["state"], "idle", "after a week nobody asks where it went");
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

/// LIFE-8: its access ends, what it had open goes to whoever is named, and its name stays its own.
#[test]
fn a_retired_agent_can_do_nothing_and_leaves_nothing_lying_around() {
    let o = Org::new();
    let (scout, other) = (o.outside("Scout"), o.outside("Other"));
    let add = |title: &str| {
        let t = o.ok(&o.boss, "tickets.create", json!({ "team": "core", "title": title }));
        t["id"].as_str().unwrap().to_owned()
    };
    let (held, assigned) = (add("Held"), add("Assigned"));
    o.ok(&scout, "tickets.claim", json!({ "ticket": held }));
    o.ok(&o.boss, "tickets.update", json!({ "ticket": assigned, "assignee": scout.member }));
    let options = json!([{ "label": "Yes", "consequence": "" }, { "label": "No", "consequence": "" }]);
    let on = format!("ticket:{held}");
    let input = json!({ "conversation": on, "question": "Go on?", "options": options, "ask": [o.boss.member] });
    let asked = o.ok(&scout, "decisions.ask", input)["id"].clone();

    let open = o.ok(&o.boss, "fleet.open_work", json!({ "agent": scout.member }));
    let how: Vec<&str> = open["work"].as_array().unwrap().iter().map(|w| w["how"].as_str().unwrap()).collect();
    assert_eq!(
        (how, &open["unseen"], &open["may_retire"]),
        (vec!["passed_on", "passed_on", "withdrawn"], &json!(0), &json!(true))
    );

    let input = json!({ "agent": scout.member, "why": "The bugs are gone", "to": other.member });
    // Neither someone who does not answer for it, nor an agent, nor a program with a person's token.
    let ada = o.add("Ada", "person");
    assert!(o.no(&ada, "fleet.retire", &input).contains("Only whoever answers"));
    for who in [&scout, &other, &Actor { in_person: false, ..o.boss.clone() }] {
        o.no(who, "fleet.retire", &input);
    }
    o.ok(&o.boss, "fleet.retire", input.clone());

    for t in [&held, &assigned] {
        let t = o.ok(&o.boss, "tickets.get", json!({ "ticket": t }))["ticket"].clone();
        assert_eq!((&t["assignee"], &t["hold"]), (&json!(other.member), &Value::Null));
        assert_eq!(t["category"], "not_started");
    }
    assert_eq!(o.ok(&o.boss, "decisions.get", json!({ "decision": asked }))["decision"]["state"], "withdrawn");
    assert!(!o.roster(&o.boss).iter().any(|a| a["member"]["id"] == json!(scout.member)));
    o.no(&scout, "tickets.claim", &json!({ "ticket": held }));
    assert!(o.no(&o.boss, "fleet.retire", &input).contains("already"));
    o.ok(&other, "tickets.claim", json!({ "ticket": held }));
    // What it did stays under its name, which nobody else gets.
    assert_eq!(o.ok(&o.boss, "agents.get", json!({ "agent": scout.member }))["member"]["name"], "Scout");
    let again = json!({ "name": "scout", "kind": "agent" });
    assert!(o.no(&o.boss, "access.add_member", &again).contains("Choose another"));
    let rename = json!({ "member": other.member, "name": "Scout" });
    assert!(o.no(&o.boss, "access.set_profile", &rename).contains("Choose another"));
}

/// Whoever leaves another way holds nothing either, and whoever takes over never gets what they
/// could not have themselves.
#[test]
fn work_goes_only_to_someone_who_may_do_it() {
    let o = Org::new();
    let (scout, ada) = (o.outside("Scout"), o.add("Ada", "person"));
    o.ok(&o.boss, "access.create_team", json!({ "name": "Secret", "handle": "secret", "visibility": "private" }));
    let input = json!({ "place": "team:secret", "to": { "member": scout.member }, "level": "write" });
    o.ok(&o.boss, "access.give", input);
    let t = o.ok(&o.boss, "tickets.create", json!({ "team": "secret", "title": "Buy them" }))["id"].clone();
    o.ok(&scout, "tickets.claim", json!({ "ticket": t }));
    // Ada learns that there is an agent, and nothing of what it has open.
    let open = o.ok(&ada, "fleet.open_work", json!({ "agent": scout.member }));
    assert_eq!(open, json!({ "work": [], "unseen": null, "may_retire": false }));
    o.ok(&o.boss, "fleet.retire", json!({ "agent": scout.member, "why": "Done", "to": ada.member }));
    let left = o.ok(&o.boss, "tickets.get", json!({ "ticket": t }))["ticket"].clone();
    assert_eq!((&left["assignee"], &left["hold"]), (&Value::Null, &Value::Null));

    let bo = o.add("Bo", "person");
    o.ok(&o.boss, "access.give", json!({ "place": "team:secret", "to": { "member": bo.member }, "level": "write" }));
    o.ok(&bo, "tickets.claim", json!({ "ticket": t }));
    o.ok(&o.boss, "access.remove_member", json!({ "member": bo.member }));
    assert_eq!(o.ok(&o.boss, "tickets.get", json!({ "ticket": t }))["ticket"]["hold"], Value::Null);
}

/// On a busy day the log moves on by thousands of entries, and what an agent did last stays known.
#[test]
fn what_an_agent_did_last_is_known_long_after_and_a_paused_one_is_not_at_work() {
    let o = Org::new();
    let scout = o.outside("Scout");
    let t = o.ok(&o.boss, "tickets.create", json!({ "team": "core", "title": "Fix it" }))["id"].clone();
    o.ok(&scout, "tickets.claim", json!({ "ticket": t, "minutes": 1440 }));
    let taken = o.one(&o.boss, "Scout")["last"].clone();
    let about = format!("ticket:{}", t.as_str().unwrap());
    for n in 0..1100 {
        o.ok(&o.boss, "chat.post", json!({ "conversation": about, "text": format!("Comment {n}") }));
    }
    o.later(11 * MINUTE);
    let seen = o.one(&o.boss, "Scout");
    assert_eq!((&seen["state"], &seen["last"]), (&json!("working"), &taken));

    let pause = json!({ "of": "team:core", "kind": "pause", "why": "Wait" });
    o.ok(&o.boss, "fleet.steer", pause);
    let seen = o.one(&o.boss, "Scout");
    assert_eq!(seen["state"], "waiting");
    assert!(seen["work"][0]["what"].as_str().unwrap().contains("paused"), "{seen}");
}

/// FAC-21: an agent that is in no team takes tickets where it was let in, wherever that comes from.
#[test]
fn an_agent_in_no_team_is_listed_where_its_access_comes_from() {
    let o = Org::new();
    let boss = &o.boss;
    for name in ["outer", "inner", "shop", "safe"] {
        o.ok(boss, "access.create_team", json!({ "handle": name, "name": name }));
    }
    let agent = o.add("Six", "agent");
    // The team that it is listed in, if there is one.
    let listed = || {
        let all = o.ok(boss, "tickets.free_agents", json!({ "agent": agent.member }));
        assert_eq!(all["agents"], json!(1));
        let teams: Vec<String> =
            all["teams"].as_array().unwrap().iter().map(|t| t["team"].as_str().unwrap().to_owned()).collect();
        assert_eq!(teams.is_empty(), all["no_team"] == json!([agent.member]), "{all}");
        teams
    };
    assert_eq!(listed(), Vec::<String>::new(), "it reads everywhere, and writes nowhere");
    let give = |place: &str, to: Value, level: &str| {
        o.ok(boss, "access.give", json!({ "place": place, "to": to, "level": level }));
    };
    give("team:shop", json!({ "member": agent.member }), "read");
    assert_eq!(listed(), Vec::<String>::new());
    give("team:shop", json!({ "member": agent.member }), "write");
    assert_eq!(listed(), ["shop"]);
    give("team:shop", json!({ "member": agent.member }), "none");
    assert_eq!(listed(), Vec::<String>::new());

    // Through a team inside another one, which was let into a third.
    o.ok(boss, "access.place_team", json!({ "team": "inner", "inside": "outer" }));
    give("team:safe", json!({ "team": "outer" }), "write");
    o.ok(boss, "access.add_to_team", json!({ "team": "inner", "member": agent.member }));
    assert_eq!(listed(), ["inner"], "its own team comes first");
    for t in ["inner", "outer"] {
        give(&format!("team:{t}"), json!({ "team": t }), "read");
    }
    assert_eq!(listed(), ["safe"]);

    // Whoever manages the organization was given nothing at any place, and can do it in all of them.
    o.ok(boss, "access.remove_from_team", json!({ "team": "inner", "member": agent.member }));
    assert_eq!(listed(), Vec::<String>::new());
    o.ok(boss, "access.set_role", json!({ "member": agent.member, "role": "admin" }));
    assert_eq!(listed().len(), 1);
}

/// FAC-21, TKT-9: whoever answers for many agents sees which have no work, why, and gives them some.
#[test]
fn agents_without_work_are_listed_with_the_reason_and_given_tickets_in_one_step() {
    let o = Org::new();
    let boss = &o.boss;
    for (handle, name) in [("shop", "Shop"), ("stock", "Stock"), ("signs", "Signs"), ("post", "Post"), ("safe", "Safe")]
    {
        o.ok(boss, "access.create_team", json!({ "handle": handle, "name": name }));
    }
    let new = |team: &str, title: &str, more: Value| {
        let mut input = json!({ "team": team, "title": title, "unrelated": true });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        o.ok(boss, "tickets.create", input)["id"].as_str().unwrap().to_owned()
    };
    let agent = |name: &str, team: &str| {
        let a = o.add(name, "agent");
        o.ok(
            boss,
            "access.give",
            json!({ "place": format!("team:{team}"), "to": { "member": a.member }, "level": "write" }),
        );
        o.ok(boss, "access.add_to_team", json!({ "team": team, "member": a.member }));
        a
    };
    let free = |who: &Actor| o.ok(who, "tickets.free_agents", json!({}));
    let team = |all: &Value, team: &str| {
        all["teams"].as_array().unwrap().iter().find(|t| t["team"] == json!(team)).cloned().unwrap_or_default()
    };

    let (ada, ben, cem) = (agent("Ada", "shop"), agent("Ben", "shop"), agent("Cem", "shop"));
    let (dot, eve, fay) = (agent("Dot", "stock"), agent("Eve", "signs"), agent("Fay", "post"));
    let (count, wrap) = (new("shop", "Count points", json!({ "priority": 1 })), new("shop", "Wrap gifts", json!({})));
    let list = new("safe", "One list", json!({}));
    new("stock", "Count shelves", json!({ "blocked_by": [list] }));
    new("signs", "Choose letters", json!({ "backlog": true }));
    // One is at work, so it is on no list.
    let held = new("shop", "Till", json!({}));
    o.ok(&cem, "tickets.claim", json!({ "ticket": held }));

    let all = free(boss);
    assert_eq!((&all["agents"], &all["no_team"], &all["not_begun"]), (&json!(5), &json!([]), &json!([])), "{all}");
    let shop = team(&all, "shop");
    assert_eq!((&shop["why"], &shop["agents"]), (&json!("ready"), &json!([ada.member, ben.member])));
    assert_eq!((&shop["ready"][0]["id"], &shop["ready"][1]["id"]), (&json!(count), &json!(wrap)));
    assert_eq!(shop["ready_count"], json!(2));
    let stock = team(&all, "stock");
    assert_eq!(
        (&stock["why"], &stock["waiting"], &stock["agents"]),
        (&json!("waits"), &json!(1), &json!([dot.member]))
    );
    let first = json!([{ "about": format!("ticket:{list}"), "title": "One list", "with": null, "team": "safe", "ready": true }]);
    assert_eq!(stock["first"], first);
    assert_eq!(
        (&team(&all, "signs")["why"], &team(&all, "signs")["agents"]),
        (&json!("not_planned"), &json!([eve.member]))
    );
    assert_eq!((&team(&all, "post")["why"], &team(&all, "post")["agents"]), (&json!("nothing"), &json!([fay.member])));
    assert_eq!(all["teams"][0]["team"], json!("shop"), "who could begin comes first");

    // The list goes before what is more urgent, because the stock waits for it.
    let gus = agent("Gus", "safe");
    new("safe", "Paint the door", json!({ "priority": 1 }));
    let safe = team(&free(boss), "safe");
    assert_eq!((&safe["ready"][0]["id"], safe["ready"].as_array().unwrap().len()), (&json!(list), 1));
    o.ok(boss, "fleet.retire", json!({ "agent": gus.member, "why": "Not needed" }));

    // Someone who may not see the safe is not told what is in it (ADM-13).
    let ann = o.add("Ann", "person");
    o.ok(boss, "access.change_team", json!({ "team": "safe", "visibility": "private" }));
    let seen = free(&ann);
    assert_eq!(team(&seen, "stock")["first"], json!([]));
    assert!(!seen.to_string().contains("One list") && !seen.to_string().contains(&list), "{seen}");

    // Her own team comes first for her, also when others have more to begin with.
    assert_eq!(seen["teams"][0]["team"], json!("shop"), "she can give out nothing yet: {seen}");
    o.ok(boss, "access.give", json!({ "place": "team:post", "to": { "member": ann.member }, "level": "write" }));
    let seen = free(&ann);
    assert_eq!(seen["teams"][0]["team"], json!("post"), "{seen}");
    assert_eq!(free(boss)["teams"][0]["team"], json!("shop"));

    // What someone took meanwhile is left as it is, and the rest is given.
    let give = |to: Value| o.ok(boss, "tickets.give_out", json!({ "to": to }));
    let to = json!([{ "ticket": wrap, "agent": ada.member }, { "ticket": held, "agent": ben.member }]);
    assert_eq!(give(to), json!({ "given": [{ "ticket": wrap, "agent": ada.member }], "left": [held] }));
    let not = json!({ "to": [{ "ticket": count, "agent": dot.member }] });
    assert!(o.no(boss, "tickets.give_out", &not).contains("Dot cannot change tickets in this team"));
    assert!(
        o.no(boss, "tickets.give_out", &json!({ "to": [{ "ticket": count, "agent": ann.member }] }))
            .contains("Only agents")
    );
    let all = free(boss);
    assert_eq!(
        (&all["not_begun"][0]["agent"], &all["not_begun"][0]["ticket"]["id"]),
        (&json!(ada.member), &json!(wrap))
    );
    assert_eq!(team(&all, "shop")["agents"], json!([ben.member]));

    // It asks for the next one, and gets what it was given, although the other is more pressing. Nobody
    // else could take that.
    let took = o.ok(&ada, "tickets.claim_next", json!({ "team": "shop" }));
    assert_eq!((&took["ticket"]["id"], &took["because"]), (&json!(wrap), &json!("It is assigned to you.")));
    let took = o.ok(&ben, "tickets.claim_next", json!({ "team": "shop" }));
    assert_eq!((&took["ticket"]["id"], took.get("because")), (&json!(count), None));
    assert_eq!(team(&free(boss), "shop"), Value::Null, "all of them work");
}

#[test]
fn an_agent_without_work_learns_why_its_team_has_none() {
    let o = Org::new();
    let boss = &o.boss;
    let ada = o.outside("Ada");
    let why = || {
        let all = o.ok(boss, "tickets.free_agents", json!({ "agent": ada.member }));
        assert_eq!(all["agents"], json!(1), "{all}");
        all["teams"][0].clone()
    };
    assert_eq!(why()["why"], json!("nothing"));
    let t = o.ok(boss, "tickets.create", json!({ "team": "core", "title": "Later" }))["id"].clone();
    let until = o.now.get() + DAY;
    o.ok(boss, "tickets.put_off", json!({ "ticket": t, "until": until }));
    assert_eq!((&why()["why"], &why()["until"]), (&json!("put_off"), &json!(until)));
    o.later(2 * DAY);
    assert_eq!(why()["why"], json!("ready"));
    // While work of agents is paused there, nothing is ready for them.
    let pause = json!({ "of": "team:core", "kind": "pause", "why": "The design changed" });
    o.ok(boss, "fleet.steer", pause);
    assert_eq!((&why()["why"], &why()["ready"]), (&json!("paused"), &json!([])));
}
