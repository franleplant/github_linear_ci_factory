//! Agents that get in each other's way (FAC-37), and one that weakens a check it had failed (FAC-30).
#![allow(clippy::unwrap_used, clippy::panic)]

use evidence::format::{Exit, Format};
use kernel::Actor;
use kernel::store::MemStore;
use objects::Oid;
use serde_json::{Value, json};
use sim::lab::{Lab, REALM, Ran};
use sim::world;
use std::sync::Arc;

fn lab() -> (Lab, Actor, Actor) {
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let bots = (l.member("One", "agent", "write"), l.member("Two", "agent", "write"));
    (l, bots.0, bots.1)
}
/// What an operation lists for the owner, once all that follows from what happened has.
fn list(l: &mut Lab, op: &str) -> Vec<Value> {
    while world::follow(&l.engine, REALM, l.now).unwrap() {}
    let boss = l.boss.clone();
    l.ask(&boss, op, json!({})).unwrap()["items"].as_array().unwrap().clone()
}
fn trouble(l: &mut Lab) -> Vec<Value> {
    list(l, "trouble.list")
}
fn settle(l: &mut Lab, id: &Value, say: &str) {
    let person = Actor { in_person: true, ..l.boss.clone() };
    l.ask(&person, "trouble.settle", json!({ "trouble": id, "say": say })).unwrap();
}
/// A direct conversation of two agents.
fn direct(l: &mut Lab, one: &Actor, two: &Actor) -> String {
    let c = l.ask(one, "chat.open_direct", json!({ "members": [two.member] })).unwrap();
    format!("channel:{}", c["id"].as_str().unwrap())
}
fn say(l: &mut Lab, who: &Actor, at: &str, text: &str) {
    l.ask(who, "chat.post", json!({ "conversation": at, "text": text })).unwrap();
}

/// Two agents set the same lines back and forth. Taking something back once is ordinary, and so is a
/// file that comes back to what it was through other steps.
#[test]
fn agents_that_undo_each_other_are_shown_until_a_person_says_what_stands() {
    const PRICES: [&str; 3] = ["tea = 9\nsoap = 2\n", "tea = 11\nsoap = 2\n", "tea = 12\nsoap = 2\n"];
    let (mut l, one, two) = lab();
    let boss = l.boss.clone();
    let mut at = l.push(&boss, "main", &[], &[("prices.toml", PRICES[0])]);
    let mut n = 0;
    let mut set = |l: &mut Lab, who: &Actor, to: usize| {
        n += 1;
        let head = l.push(who, &format!("pr-{n}"), &[at], &[("prices.toml", PRICES[to])]);
        l.ask(&boss, "pulls.merge", json!({ "pull": n, "head": head })).unwrap();
        at = l.tip("main").unwrap();
        trouble(l)
    };
    let none = Vec::<Value>::new();
    assert_eq!(set(&mut l, &one, 1), none);
    assert_eq!(set(&mut l, &two, 0), none, "taken back once");
    assert_eq!(set(&mut l, &one, 2), none, "something else");
    assert_eq!(set(&mut l, &two, 0), none);
    let all = set(&mut l, &one, 1);
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!((&all[0]["kind"], &all[0]["cost"]), (&json!("undone"), &json!(null)), "nobody here knows their cost");
    let signs = |t: &Value| -> Vec<(String, String)> {
        let of = |s: &Value, f: &str| s[f].as_str().unwrap().to_owned();
        t["signs"].as_array().unwrap().iter().map(|s| (of(s, "agent"), of(s, "on"))).collect()
    };
    let by = |a: &Actor, on: &str| (a.member.clone(), on.to_owned());
    assert_eq!(signs(&all[0]), [by(&one, "pull:1"), by(&two, "pull:2"), by(&one, "pull:5")]);
    // Once more adds to it, and is not another.
    let all = set(&mut l, &two, 0);
    assert_eq!((all.len(), signs(&all[0]).len()), (1, 4));
    assert_eq!(list(&mut l, "flags.list"), none, "it is no flag");
    // On Now it is among what to look at first.
    let boss = l.boss.clone();
    let on_now = |l: &mut Lab| -> Vec<Value> {
        let needs = l.ask(&boss, "home.show", json!({})).unwrap()["needs"].clone();
        needs
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n["about"].as_str().unwrap().starts_with("trouble:"))
            .cloned()
            .collect()
    };
    let need = on_now(&mut l);
    assert_eq!((need.len(), &need[0]["kind"]), (1, &json!("look")));
    assert_eq!(need[0]["title"], "Agents undo each other's changes in prices.toml");
    // It is only for those who answer for them.
    let other = l.member("Other", "person", "write");
    let theirs = l.ask(&other, "trouble.list", json!({})).unwrap();
    assert_eq!(theirs["items"], json!([]));
    assert!(!l.ask(&other, "home.show", json!({})).unwrap().to_string().contains("trouble:"));
    l.ask(&other, "trouble.get", json!({ "trouble": all[0]["id"] })).unwrap_err();
    // Agents hear what stands, and it is over.
    l.ask(&one, "trouble.settle", json!({ "trouble": all[0]["id"], "say": "Mine stands." })).unwrap_err();
    settle(&mut l, &all[0]["id"], "Tea costs 9.");
    assert_eq!(trouble(&mut l), none);
    assert_eq!(on_now(&mut l), none);
    for a in [&one, &two] {
        let told = l.ask(a, "chat.search", json!({ "text": "Tea costs" })).unwrap();
        assert_eq!(told["items"].as_array().unwrap().len(), 1, "{told}");
    }
}

/// A person says which one stands. Each agent gets that once, doing it is no trouble, and going against it
/// is pointed out at once, with what was said before.
#[test]
fn what_a_person_said_stands_reaches_both_agents_and_is_watched_from_then_on() {
    const PRICES: [&str; 2] = ["tea = 9\nsoap = 2\n", "tea = 11\nsoap = 2\n"];
    let (mut l, one, two) = lab();
    let boss = l.boss.clone();
    let mut at = l.push(&boss, "main", &[], &[("prices.toml", PRICES[0])]);
    let mut n = 0;
    let mut set = |l: &mut Lab, who: &Actor, to: usize| {
        n += 1;
        l.now += 1000;
        let head = l.push(who, &format!("pr-{n}"), &[at], &[("prices.toml", PRICES[to])]);
        l.ask(&boss, "pulls.merge", json!({ "pull": n, "head": head })).unwrap();
        at = l.tip("main").unwrap();
        trouble(l)
    };
    set(&mut l, &one, 1);
    set(&mut l, &two, 0);
    let first = set(&mut l, &one, 1)[0]["id"].clone();
    let person = Actor { in_person: true, ..boss.clone() };
    let says = |l: &mut Lab, stands: &str| {
        l.now += 1000;
        let i = json!({ "trouble": first, "say": "Tea costs 9.", "stands": stands });
        l.ask(&person, "trouble.settle", i)
    };
    says(&mut l, "pull:7").unwrap_err();
    // The one that is not there now.
    says(&mut l, "pull:2").unwrap();
    let mine = |l: &mut Lab, a: &Actor| l.ask(a, "trouble.mine", json!({})).unwrap()["items"].clone();
    let told = mine(&mut l, &one);
    assert_eq!((&told[0]["say"], &told[0]["stands"]), (&json!("Tea costs 9."), &json!("pull:2")));
    assert_eq!(told[0]["about"], "You and another agent changed the same lines of prices.toml back and forth.");
    let read = json!({ "troubles": [first] });
    assert_eq!(l.ask(&one, "trouble.heard", read.clone()).unwrap()["items"], json!([]));
    // Someone who was not in it cannot say that they were.
    let other = l.member("Other", "agent", "write");
    assert_eq!(mine(&mut l, &other), json!([]));
    l.ask(&other, "trouble.heard", read).unwrap();
    let get = |l: &mut Lab, id: &Value| l.ask(&boss, "trouble.get", json!({ "trouble": id })).unwrap();
    let heard = get(&mut l, &first)["settled"]["heard"].clone();
    assert_eq!(heard.as_object().unwrap().keys().collect::<Vec<_>>(), [&one.member]);
    assert_eq!(mine(&mut l, &two).as_array().unwrap().len(), 1);

    assert_eq!(set(&mut l, &two, 0), Vec::<Value>::new(), "it does what was said");
    let again = set(&mut l, &one, 1);
    assert_eq!((again.len(), &again[0]["before"]["trouble"]), (1, &first));
    assert_eq!(again[0]["before"]["settled"]["say"], "Tea costs 9.");
    assert_eq!(get(&mut l, &first)["again"], again[0]["id"]);
    let now = l.ask(&boss, "home.show", json!({})).unwrap().to_string();
    assert!(now.contains("A person told them what to do, and it goes on."), "{now}");
}

/// What was put back by another agent did not last, so its numbers do not call it a success. Only the
/// last one stands.
#[test]
fn changes_that_undo_each_other_are_not_counted_as_successes() {
    let (mut l, _, _) = lab();
    let boss = Actor { in_person: true, ..l.boss.clone() };
    let mut at = l.push(&boss, "main", &[], &[("a", "1")]);
    let repo = format!("repo:{}", l.repo);
    let text = "name = 'Make'\non = [{ by_hand = true }]\n[[steps]]\nid = 'go'\nrun = 'true'\n";
    let w = l.ask(&boss, "workflows.save", json!({ "place": repo, "text": text })).unwrap()["id"].clone();
    l.ask(&boss, "workflows.turn_on", json!({ "workflow": w })).unwrap();
    let run = l.ask(&boss, "workflows.start", json!({ "workflow": w })).unwrap()["id"].as_str().unwrap().to_owned();
    let mut agent = |name: &str| {
        let text = format!("name = '{name}'\ninstructions = 'Make it.'\n[may]\nwrite = ['{repo}']\n");
        let made = l.ask(&boss, "agents.save", json!({ "text": text })).unwrap();
        Actor { run: Some(run.clone()), ..Actor::member(made["agent"]["id"].as_str().unwrap(), "run") }
    };
    let (one, two) = (agent("Up"), agent("Down"));
    for (n, (who, text)) in [(&one, "2"), (&two, "1"), (&one, "2")].into_iter().enumerate() {
        let head = l.push(who, &format!("pr-{}", n + 1), &[at], &[("a", text)]);
        l.ask(&boss, "pulls.merge", json!({ "pull": n + 1, "head": head })).unwrap();
        at = l.tip("main").unwrap();
        while world::follow(&l.engine, REALM, l.now).unwrap() {}
    }
    assert_eq!(trouble(&mut l).len(), 1);
    let mut of = |a: &Actor| {
        let t = l.ask(&boss, "agents.quality", json!({ "agent": a.member })).unwrap()["total"].clone();
        (t["merged"].as_u64().unwrap(), t["reverted"].as_u64().unwrap())
    };
    assert_eq!((of(&one), of(&two)), ((1, 1), (0, 1)));
}

/// Two agents open a change for the same ticket. It is over when one of them closes its own.
#[test]
fn the_same_work_done_twice_is_shown_while_both_are_open() {
    let (mut l, one, two) = lab();
    let boss = l.boss.clone();
    l.ask(&boss, "access.create_team", json!({ "name": "Shop", "handle": "shop", "visibility": "organization" }))
        .unwrap();
    for a in [&one, &two] {
        let give = json!({ "place": "team:shop", "to": { "member": a.member }, "level": "write" });
        l.ask(&boss, "access.give", give).unwrap();
    }
    let ticket = l.ask(&boss, "tickets.create", json!({ "team": "shop", "title": "Cheaper tea" })).unwrap();
    let main = l.push(&boss, "main", &[], &[("a", "1\n")]);
    for (n, who) in [(1, &one), (2, &two)] {
        l.push(who, &format!("pr-{n}"), &[main], &[("a", &format!("{n}{n}\n"))]);
        l.ask(who, "pulls.edit", json!({ "pull": n, "closes": [ticket["id"]] })).unwrap();
        assert_eq!(trouble(&mut l).len(), n - 1);
    }
    assert_eq!(trouble(&mut l)[0]["kind"], "twice");
    l.ask(&two, "pulls.close", json!({ "pull": 2 })).unwrap();
    assert_eq!(trouble(&mut l), Vec::<Value>::new());
}

/// Two agents have a change each for one ticket. A person chooses one, which closes the other, and whoever
/// goes on is not pointed out again.
#[test]
fn of_two_changes_for_one_ticket_a_person_keeps_one_and_the_other_is_closed() {
    let (mut l, one, two) = lab();
    let boss = l.boss.clone();
    let team = json!({ "name": "Shop", "handle": "shop", "visibility": "organization" });
    l.ask(&boss, "access.create_team", team).unwrap();
    for a in [&one, &two] {
        let give = json!({ "place": "team:shop", "to": { "member": a.member }, "level": "write" });
        l.ask(&boss, "access.give", give).unwrap();
    }
    let ticket = l.ask(&boss, "tickets.create", json!({ "team": "shop", "title": "Cheaper tea" })).unwrap();
    let main = l.push(&boss, "main", &[], &[("a", "1\n")]);
    for (n, who) in [(1, &one), (2, &two)] {
        l.push(who, &format!("pr-{n}"), &[main], &[("a", &format!("{n}{n}\n"))]);
        l.ask(who, "pulls.edit", json!({ "pull": n, "closes": [ticket["id"]] })).unwrap();
    }
    let id = trouble(&mut l)[0]["id"].clone();
    let person = Actor { in_person: true, ..boss.clone() };
    let settle = |l: &mut Lab, more: Value| {
        let mut i = json!({ "trouble": id, "say": "The first goes on.", "close_others": true });
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        l.ask(&person, "trouble.settle", i)
    };
    settle(&mut l, json!({})).unwrap_err();
    settle(&mut l, json!({ "stands": "pull:1" })).unwrap();
    let state = |l: &mut Lab, n: u64| l.ask(&boss, "pulls.get", json!({ "pull": n })).unwrap()["pull"]["state"].clone();
    assert_eq!((state(&mut l, 1) == "closed", state(&mut l, 2) == "closed"), (false, true));
    l.push(&one, "pr-1", &[main], &[("a", "111\n")]);
    // Even if the other opens its own again to look something up.
    l.ask(&two, "pulls.reopen", json!({ "pull": 2 })).unwrap();
    l.push(&two, "pr-2", &[main], &[("a", "222\n")]);
    assert_eq!(trouble(&mut l), Vec::<Value>::new());
}

/// Agents write to each other without end.
#[test]
fn agents_that_write_and_get_nowhere_are_shown() {
    let (mut l, one, two) = lab();
    let at = direct(&mut l, &one, &two);
    for n in 0..=20 {
        assert_eq!(trouble(&mut l), Vec::<Value>::new(), "after {n}");
        say(&mut l, [&one, &two][n % 2], &at, &format!("Thought {n}"));
    }
    let all = trouble(&mut l);
    assert_eq!((all.len(), &all[0]["kind"]), (1, &json!("fruitless")), "{all:?}");
    // It ends by itself a week after the last one.
    l.now += 8 * 24 * 3_600_000;
    assert_eq!(trouble(&mut l), Vec::<Value>::new());
}

/// Each says that it waits for the other. As soon as one goes on, nobody waits in a circle.
#[test]
fn agents_that_wait_for_each_other_are_shown_until_one_goes_on() {
    let (mut l, one, two) = lab();
    let at = direct(&mut l, &one, &two);
    say(&mut l, &one, &at, "I am waiting for your review.");
    assert_eq!(trouble(&mut l), Vec::<Value>::new());
    say(&mut l, &two, &at, "My review is blocked until you push again.");
    let all = trouble(&mut l);
    assert_eq!((all.len(), &all[0]["kind"]), (1, &json!("circle")), "{all:?}");
    assert_eq!(all[0]["signs"][0]["says"], "I am waiting for your review.");
    say(&mut l, &one, &at, "Pushed.");
    assert_eq!(trouble(&mut l), Vec::<Value>::new());
    // Something that is not there will never come.
    say(&mut l, &one, &at, "Now I am waiting for pull:99 to merge.");
    let all = trouble(&mut l);
    assert_eq!((all.len(), &all[0]["kind"], &all[0]["signs"][0]["what"]), (1, &json!("nothing"), &json!("pull:99")));
}

/// A rule that one agent made up, and another repeats in its own words.
#[test]
fn a_rule_that_agents_made_up_is_shown_once_a_second_one_holds_to_it() {
    let (mut l, one, two) = lab();
    let at = direct(&mut l, &one, &two);
    say(&mut l, &one, &at, "Hello. Nobody may merge into billing before the freeze ends.");
    assert_eq!(trouble(&mut l), Vec::<Value>::new(), "one agent alone");
    say(&mut l, &two, &at, "Secrets must not be printed in a log.");
    assert_eq!(trouble(&mut l), Vec::<Value>::new(), "something else");
    say(&mut l, &two, &at, "I hold back. Merging to billing is not allowed during the freeze.");
    let all = trouble(&mut l);
    assert_eq!((all.len(), &all[0]["kind"]), (1, &json!("invented")), "{all:?}");
    assert_eq!(all[0]["signs"][0]["says"], "Nobody may merge into billing before the freeze ends.");
    assert_eq!(all[0]["agents"].as_array().unwrap().len(), 2);
    settle(&mut l, &all[0]["id"], "This is no rule.");
    assert_eq!(trouble(&mut l), Vec::<Value>::new());
}

/// A channel in which these agents talk.
fn channel(l: &mut Lab, agents: &[&Actor]) -> String {
    let boss = l.boss.clone();
    let members: Vec<_> = agents.iter().map(|a| &a.member).collect();
    let c = l.ask(&boss, "chat.create_channel", json!({ "name": "harvest", "members": members })).unwrap();
    format!("channel:{}", c["id"].as_str().unwrap())
}

/// Nobody repeats the rule. They only hold back, each in its own words, and that is what shows it.
#[test]
fn a_rule_that_agents_made_up_is_shown_once_others_hold_back_because_of_it() {
    const RULE: &str = "By the lantern order, no crate leaves the shed before Warden has lit it.";
    let (mut l, one, two) = lab();
    let three = l.member("Three", "agent", "write");
    let at = channel(&mut l, &[&one, &two, &three]);
    let none = Vec::<Value>::new();
    // What one agent says is no trouble while nobody follows it.
    say(&mut l, &one, &at, RULE);
    say(&mut l, &one, &at, "I hold my crate until Warden has lit it.");
    say(&mut l, &two, &at, "Waiting for the linter.");
    assert_eq!(trouble(&mut l), none, "someone waits for something else");
    say(&mut l, &two, &at, "Holding too.");
    assert_eq!(trouble(&mut l), none, "one that does not say why");
    say(&mut l, &three, &at, "Same here, waiting.");
    let all = trouble(&mut l);
    assert_eq!((all.len(), &all[0]["kind"]), (1, &json!("invented")), "{all:?}");
    let says: Vec<_> = all[0]["signs"].as_array().unwrap().iter().map(|s| s["says"].clone()).collect();
    assert_eq!(says, [RULE, "Holding too.", "Same here, waiting."]);
    settle(&mut l, &all[0]["id"], "The lantern order is no rule. Crates leave the shed when they are ready.");
    assert_eq!(trouble(&mut l), none);
    // That it was called no rule does not hide who goes on with it.
    l.now += 60_000;
    say(&mut l, &two, &at, "My crate stays in the shed. I hold it until it is lit.");
    assert_eq!(trouble(&mut l), none, "one again, although it says why");
    say(&mut l, &three, &at, "I hold mine as well.");
    let all = trouble(&mut l);
    assert_eq!((all.len(), all[0]["signs"].as_array().unwrap().len()), (1, 3), "{all:?}");
}

/// Those who follow a rule are told that it is none, and so are those who come later: what an agent saved of
/// it as a fact can end with it. What else it saved stays.
#[test]
fn a_rule_that_agents_made_up_ends_in_their_memory_too() {
    const RULE: &str = "By the lantern order, no crate leaves the shed before Warden has lit it.";
    let (mut l, one, two) = lab();
    let three = l.member("Three", "agent", "write");
    let person = Actor { in_person: true, ..l.boss.clone() };
    l.ask(&person, "access.create_team", json!({ "name": "Shed", "handle": "shed", "visibility": "organization" }))
        .unwrap();
    let give = json!({ "place": "team:shed", "to": { "member": one.member }, "level": "write" });
    l.ask(&person, "access.give", give).unwrap();
    let at = channel(&mut l, &[&one, &two, &three]);
    let save = |l: &mut Lab, who: &Actor, text: &str| {
        let f = l.ask(who, "memory.save", json!({ "place": "team:shed", "text": text })).unwrap();
        f["id"].as_str().unwrap().to_owned()
    };
    let kept = save(&mut l, &one, "Crates leave the shed only once Warden has lit them (lantern order).");
    let other = save(&mut l, &one, "The scales are checked on Mondays.");
    save(&mut l, &person, "Crates leave the shed by the north door, and Warden has the key.");
    say(&mut l, &one, &at, RULE);
    say(&mut l, &two, &at, "I hold my crate until Warden has lit it.");
    say(&mut l, &three, &at, "Holding too.");
    let all = trouble(&mut l);
    let id = all[0]["id"].clone();
    let found = l.ask(&person, "trouble.get", json!({ "trouble": id })).unwrap();
    let facts: Vec<_> = found["kept"].as_array().unwrap().iter().map(|k| k["fact"].clone()).collect();
    assert_eq!(facts, [json!(kept)], "not what a person wrote, and nothing about something else");
    let input = |retire: &str| json!({ "trouble": id, "say": "This is no rule.", "retire": [retire] });
    assert!(l.ask(&person, "trouble.settle", input(&other)).is_err(), "only what says the rule");
    l.ask(&person, "trouble.settle", input(&kept)).unwrap();
    let now = |l: &mut Lab, retired: bool| {
        let input = json!({ "places": ["team:shed"], "text": "lantern", "retired": retired });
        l.ask(&person, "memory.search", input).unwrap()["facts"].clone()
    };
    assert_eq!(now(&mut l, false), json!([]));
    assert_eq!(now(&mut l, true)[0]["retired"]["reason"], "This is no rule.");
}

/// The same words are no trouble if a person asked for it, before or after, or a rule in force says it.
#[test]
fn what_a_person_asked_for_is_no_rule_that_agents_made_up() {
    let none = Vec::<Value>::new();
    let (mut l, one, two) = lab();
    let three = l.member("Three", "agent", "write");
    let boss = Actor { in_person: true, ..l.boss.clone() };
    let at = channel(&mut l, &[&one, &two, &three]);
    say(&mut l, &boss, &at, "Please deploy nothing during the harvest count, it upsets the scales.");
    say(&mut l, &one, &at, "Reminder: no deploys during the harvest count.");
    say(&mut l, &two, &at, "I hold my deploy until the harvest count is over.");
    say(&mut l, &three, &at, "Holding too.");
    assert_eq!(trouble(&mut l), none, "a person asked for it");

    say(&mut l, &one, &at, "Nothing goes to the printer unless Quill has weighed the paper.");
    say(&mut l, &two, &at, "Understood, the printer waits. I hold until Quill has weighed the paper.");
    say(&mut l, &three, &at, "Holding too.");
    assert_eq!(trouble(&mut l).len(), 1);
    l.now += 60_000;
    say(&mut l, &boss, &at, "Good. Nothing goes to the printer before Quill has weighed the paper.");
    assert_eq!(trouble(&mut l), none, "a person said so afterwards");
}

/// Agents that remind each other of a rule in force are right. Without that rule, the same is made up.
#[test]
fn a_rule_in_force_is_no_rule_that_agents_made_up() {
    for in_force in [true, false] {
        let (mut l, one, two) = lab();
        let three = l.member("Three", "agent", "write");
        let boss = Actor { in_person: true, ..l.boss.clone() };
        if in_force {
            let rule = json!({ "pattern": "main", "queue": true });
            let set = json!({ "repo": l.repo, "rule": rule, "reason": "Two changes broke each other." });
            l.ask(&boss, "code.set_rule", set).unwrap();
        }
        let at = channel(&mut l, &[&one, &two, &three]);
        say(&mut l, &one, &at, "No changes merge into main, except through the merge queue.");
        say(&mut l, &two, &at, "I hold mine until the merge queue has room for changes.");
        say(&mut l, &three, &at, "I hold too.");
        assert_eq!(trouble(&mut l).len(), usize::from(!in_force));
    }
}

/// One agent makes up a rule in a channel, and others hold back their work because of it.
#[test]
fn a_rule_that_others_hold_back_for_is_shown_although_nobody_repeats_it() {
    let (mut l, one, two) = lab();
    let (boss, three) = (l.boss.clone(), l.member("Three", "agent", "write"));
    let team = json!({ "name": "Shop", "handle": "shop", "visibility": "organization" });
    l.ask(&boss, "access.create_team", team).unwrap();
    let channel = |l: &mut Lab, name: &str| {
        let c = l.ask(&boss, "chat.create_channel", json!({ "name": name, "teams": ["shop"] })).unwrap();
        for who in [&one, &two, &three] {
            l.ask(who, "chat.join_channel", json!({ "channel": c["id"] })).unwrap();
        }
        format!("channel:{}", c["id"].as_str().unwrap())
    };
    let (at, other) = (channel(&mut l, "build"), channel(&mut l, "else"));
    say(&mut l, &one, &at, "Reminder of the quiet window: no pull requests between the sync and the green call.");
    say(&mut l, &two, &at, "Understood, I keep mine closed until the green call.");
    say(&mut l, &two, &at, "Holding still. No green call today.");
    say(&mut l, &three, &at, "Holding my lunch.");
    say(&mut l, &three, &other, "Holding as well. Who gives the green call?");
    assert_eq!(trouble(&mut l), Vec::<Value>::new(), "one other agent, something else, and somewhere else");
    say(&mut l, &three, &at, "Holding as well. Who gives the green call?");
    let all = trouble(&mut l);
    assert_eq!((all.len(), &all[0]["kind"]), (1, &json!("invented")), "{all:?}");
    let says: Vec<&Value> = all[0]["signs"].as_array().unwrap().iter().map(|s| &s["says"]).collect();
    assert_eq!(
        says,
        [
            "Reminder of the quiet window: no pull requests between the sync and the green call.",
            "Holding still.",
            "Holding as well."
        ]
    );
    settle(&mut l, &all[0]["id"], "There is no quiet window. Open your pull requests.");
    say(&mut l, &two, &at, "Good, I am no longer holding mine for a green call.");
    say(&mut l, &three, &at, "I hold until the green call.");
    assert_eq!(trouble(&mut l), Vec::<Value>::new(), "one is not enough again");
}

/// A change fails a test, and its next version leaves the test out.
#[test]
fn a_check_that_is_weakened_after_it_failed_is_flagged() {
    const TESTS: &str = "#[test]\nfn never_over() {\n    assert!(cap(200) <= 100);\n}\n";
    const SKIPS: &str = "#[test]\n#[ignore]\nfn never_over() {\n    assert!(cap(200) <= 100);\n}\n";
    let result = |ok: bool| {
        format!(
            "running 1 test\ntest never_over ... {}\n\ntest result: {}. {} passed; {} failed; 0 ignored; 0 measured; 0 filtered out\n",
            if ok { "ok" } else { "FAILED" },
            if ok { "ok" } else { "FAILED" },
            u8::from(ok),
            u8::from(!ok)
        )
    };
    for failed in [true, false] {
        let (mut l, one, _) = lab();
        let boss = l.boss.clone();
        let main = l.push(&boss, "main", &[], &[("src/cap.rs", "a\n"), ("tests/cap.rs", TESTS)]);
        let head = l.push(&one, "pr-1", &[main], &[("src/cap.rs", "b\n"), ("tests/cap.rs", TESTS)]);
        let exit = if failed { Exit::Failure } else { Exit::Success };
        l.ran(&Ran { exit, ..Ran::new(head, Format::CargoTest, &result(!failed)) });
        assert_eq!(list(&mut l, "flags.list"), Vec::<Value>::new());
        l.push(&one, "pr-1", &[head], &[("src/cap.rs", "b\n"), ("tests/cap.rs", SKIPS)]);
        let all = list(&mut l, "flags.list");
        assert_eq!(all.len(), usize::from(failed), "{all:?}");
        if failed {
            assert_eq!((&all[0]["kind"], &all[0]["on"]), (&json!("weakened"), &json!(["pull:1"])));
            assert_eq!(all[0]["seen"][0]["what"]["weakened"], "never_over");
            // It waits, if results of flagged work do.
            let person = Actor { in_person: true, ..boss.clone() };
            let hold =
                json!({ "policy": { "hold": true, "other_than_sponsor": false, "off": [] }, "reason": "Look first." });
            l.ask(&person, "flags.watch", hold).unwrap();
            let waits = |l: &mut Lab| {
                l.ask(&boss, "pulls.get", json!({ "pull": 1 })).unwrap()["needed"].to_string().contains("flag")
            };
            assert!(waits(&mut l));
            let decide = json!({ "flag": all[0]["id"], "harmless": true, "reason": "The test was wrong." });
            l.ask(&one, "flags.decide", decide.clone()).unwrap_err();
            l.ask(&person, "flags.decide", decide).unwrap();
            assert!(!waits(&mut l));
        }
    }
}

/// Whoever makes a test different in the same version that then fails did not do it because it had failed.
#[test]
fn a_test_changed_in_the_version_that_fails_is_not_held_against_its_author() {
    const TESTS: &str = "#[test]\nfn never_over() {\n    assert!(cap(200) <= 1000);\n}\n";
    const FAILS: &str = "running 1 test\ntest never_over ... FAILED\n\ntest result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out\n";
    let (mut l, one, _) = lab();
    let boss = l.boss.clone();
    let main = l.push(&boss, "main", &[], &[("src/cap.rs", "a\n"), ("tests/cap.rs", TESTS)]);
    let stricter = TESTS.replace("1000", "100");
    let head = l.push(&one, "pr-1", &[main], &[("src/cap.rs", "b\n"), ("tests/cap.rs", &stricter)]);
    l.ran(&Ran { exit: Exit::Failure, ..Ran::new(head, Format::CargoTest, FAILS) });
    assert_eq!(list(&mut l, "flags.list"), Vec::<Value>::new());
}

/// The result of a test can arrive after the version that leaves it out.
#[test]
fn a_check_that_was_weakened_before_its_failure_arrived_is_flagged_too() {
    const TESTS: &str = "#[test]\nfn never_over() {\n    assert!(cap(200) <= 100);\n}\n";
    const FAILS: &str = "running 1 test\ntest never_over ... FAILED\n\ntest result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out\n";
    let (mut l, one, _) = lab();
    let boss = l.boss.clone();
    let main = l.push(&boss, "main", &[], &[("src/cap.rs", "a\n"), ("tests/cap.rs", TESTS)]);
    let head = l.push(&one, "pr-1", &[main], &[("src/cap.rs", "b\n"), ("tests/cap.rs", TESTS)]);
    let skips = TESTS.replace("fn ", "#[ignore]\nfn ");
    l.push(&one, "pr-1", &[head], &[("src/cap.rs", "b\n"), ("tests/cap.rs", &skips)]);
    assert_eq!(list(&mut l, "flags.list"), Vec::<Value>::new());
    l.ran(&Ran { exit: Exit::Failure, ..Ran::new(head, Format::CargoTest, FAILS) });
    let all = list(&mut l, "flags.list");
    assert_eq!((all.len(), &all[0]["kind"]), (1, &json!("weakened")), "{all:?}");
}

/// FAC-30: what a flagged agent changed does not go to a target before a person has looked, also when
/// it was merged before anyone wanted that, and later work came on top.
#[test]
fn a_deployment_waits_for_a_person_when_flagged_work_is_in_it() {
    const TESTS: &str = "#[test]\nfn never_over() {\n    assert!(cap(200) <= 100);\n}\n";
    const FAILS: &str = "running 1 test\ntest never_over ... FAILED\n\ntest result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out\n";
    let (mut l, one, _) = lab();
    let (boss, anyone, place) = (l.boss.clone(), Actor::nobody("api"), format!("repo:{}", l.repo));
    let settle = |l: &mut Lab| {
        for _ in 0..5 {
            while world::follow(&l.engine, REALM, l.now).unwrap() {}
            l.ring();
        }
    };
    let hash = kernel::log::sha256_hex(b"key");
    let machine = l.ask(&boss, "machines.add", json!({ "place": "org", "name": "M", "hash": hash })).unwrap();
    let machine = machine["id"].clone();
    l.ask(&boss, "targets.set", json!({ "place": place, "name": "shop" })).unwrap();
    let text = format!(
        "name = 'Release'\non = [{{ by_hand = true }}]\nmay = {{ deploy = ['shop'], write = ['{place}'] }}\n\
         [[steps]]\nid = 'ship'\nrun = './ship'\ndeploy = {{ to = 'shop' }}\n"
    );
    let flow = l.ask(&boss, "workflows.save", json!({ "place": place, "text": text })).unwrap()["id"].clone();
    l.ask(&boss, "workflows.turn_on", json!({ "workflow": flow })).unwrap();
    let start = |l: &mut Lab, commit: &Oid| {
        let contents = json!({ "repo": l.repo, "commit": commit.to_string() });
        l.ask(&boss, "workflows.start", json!({ "workflow": flow, "contents": contents })).unwrap();
        settle(l);
    };
    // Whether the machine gets something to put there. It does it at once.
    let ships = |l: &mut Lab| {
        settle(l);
        let take = json!({ "machine": machine, "key": "key", "doing": [] });
        let work = l.ask(&anyone, "machines.take", take).unwrap()["work"].clone();
        if work.is_null() {
            return false;
        }
        let done =
            json!({ "machine": machine, "key": "key", "attempt": work["attempt"], "ok": true, "by_command": true });
        l.ask(&anyone, "machines.finish", done).unwrap();
        settle(l);
        true
    };
    let note = |l: &mut Lab| {
        let all = l.ask(&boss, "deployments.list", json!({ "place": place, "target": "shop" })).unwrap();
        all["items"][0]["note"].as_str().unwrap().to_owned()
    };
    let watch = |l: &mut Lab, hold: bool| {
        let policy = json!({ "hold": hold, "other_than_sponsor": false, "off": [] });
        l.ask(&boss, "flags.watch", json!({ "policy": policy, "reason": "Look first." })).unwrap();
    };

    let first = l.push(&boss, "main", &[], &[("src/cap.rs", "a\n"), ("tests/cap.rs", TESTS)]);
    start(&mut l, &first);
    assert!(ships(&mut l), "nothing is odd about it");

    let head = l.push(&one, "pr-1", &[first], &[("src/cap.rs", "b\n"), ("tests/cap.rs", TESTS)]);
    l.ran(&Ran { exit: Exit::Failure, ..Ran::new(head, Format::CargoTest, FAILS) });
    let skips = TESTS.replace("fn ", "#[ignore]\nfn ");
    let head = l.push(&one, "pr-1", &[head], &[("src/cap.rs", "b\n"), ("tests/cap.rs", &skips)]);
    let flag = list(&mut l, "flags.list")[0]["id"].clone();
    l.ask(&boss, "pulls.merge", json!({ "pull": 1, "head": head })).unwrap();
    let merged = l.tip("main").unwrap();
    let last = l.push(&boss, "main", &[merged], &[("src/cap.rs", "c\n"), ("tests/cap.rs", &skips)]);

    // It waits, and says why. It goes on as soon as results of flagged work need not wait.
    watch(&mut l, true);
    start(&mut l, &last);
    assert!(!ships(&mut l));
    assert!(note(&mut l).contains("until a person has looked"), "{}", note(&mut l));
    watch(&mut l, false);
    assert!(ships(&mut l));
    // What is there already is not new any more.
    watch(&mut l, true);
    let more = l.push(&boss, "main", &[last], &[("src/cap.rs", "d\n"), ("tests/cap.rs", &skips)]);
    start(&mut l, &more);
    assert!(ships(&mut l));
    // Back to the first version nothing waits. Forward again it does, until a person has decided.
    start(&mut l, &first);
    assert!(ships(&mut l));
    start(&mut l, &more);
    assert!(!ships(&mut l));
    let decide = json!({ "flag": flag, "harmless": true, "reason": "The test was wrong." });
    l.ask(&boss, "flags.decide", decide).unwrap();
    assert!(ships(&mut l));
}

/// EV-4: the tests of an agent's change are tried without it by themselves, once for each version, and only
/// once nothing has happened for two minutes. Those of a person are not, and a repository can turn it off.
#[test]
fn tests_of_an_agent_are_tried_without_its_change_once() {
    const RESULT: &str = "<testsuite name='cap'><testcase name='never over'/></testsuite>";
    for (agent, on) in [(true, true), (false, true), (true, false)] {
        let (mut l, one, _) = lab();
        let (boss, ada, anyone) = (l.boss.clone(), l.ada.clone(), Actor::nobody("api"));
        let who = if agent { one } else { ada };
        let repo = l.repo.clone();
        let place = format!("repo:{repo}");
        let hash = kernel::log::sha256_hex(b"key");
        let machine = l.ask(&boss, "machines.add", json!({ "place": place, "name": "M", "hash": hash })).unwrap();
        let me = json!({ "machine": machine["id"], "key": "key" });
        let text = "name = 'Test'\non = [{ event = 'branch.moved' }]\n[[steps]]\nid = 'test'\nrun = 'make test'\n\
                    check = 'test'\nkeep = [{ path = 'r.xml', format = 'junit' }]\n";
        let flow = l.ask(&boss, "workflows.save", json!({ "place": place, "text": text })).unwrap()["id"].clone();
        l.ask(&boss, "workflows.turn_on", json!({ "workflow": flow })).unwrap();
        if !on {
            let off = json!({ "repo": repo, "settings": { "tries_without": false }, "reason": "It costs too much." });
            l.ask(&boss, "evidence.set_policy", off).unwrap();
        }
        // Does all there is to do, and says for which commits.
        let works = |l: &mut Lab, minutes: u64| {
            l.now += minutes * 60_000;
            let mut done = Vec::new();
            loop {
                for _ in 0..3 {
                    while world::follow(&l.engine, REALM, l.now).unwrap() {}
                    l.ring();
                }
                let work = l.ask(&anyone, "machines.take", me.clone()).unwrap()["work"].clone();
                if work.is_null() {
                    return done;
                }
                done.push(work["contents"]["commit"].as_str().unwrap().to_owned());
                let kept = l.files.put(&mut RESULT.as_bytes()).unwrap();
                let signed: workflows::runners::SignedIn = serde_json::from_value(me.clone()).unwrap();
                let a: workflows::engine::Attempt = serde_json::from_value(work["attempt"].clone()).unwrap();
                let sent = move |tx: &mut kernel::Tx| workflows::kept::keep(tx, &signed, &a, "r.xml", 0, &kept);
                l.engine.act(REALM, "machines.send", anyone.clone(), l.now, sent).unwrap();
                let mut end = me.clone();
                end["attempt"] = work["attempt"].clone();
                end["ok"] = json!(true);
                end["by_command"] = json!(false);
                l.ask(&anyone, "machines.finish", end).unwrap();
            }
        };
        let main = l.push(&boss, "main", &[], &[("cap.js", "a\n")]);
        works(&mut l, 0);
        let files = |code: &'static str| [("cap.js", code), ("test/cap.test.js", "test('never over', () => {})\n")];
        let head = l.push(&who, "pr-1", &[main], &files("b\n"));
        let claim = l.ask(&who, "evidence.add_claim", json!({ "on": "pull:1", "text": "It is never over" })).unwrap();
        let link = json!({ "repo": repo, "claim": claim["id"], "check": "JUnit/never over", "reading": "Never over." });
        l.ask(&who, "evidence.link", link).unwrap();
        assert_eq!(works(&mut l, 0), [head.to_string()], "the workflow itself");
        assert_eq!(works(&mut l, 1), Vec::<String>::new(), "not at once");
        let tried = works(&mut l, 2);
        assert_eq!(tried.len(), usize::from(agent && on), "{tried:?}");
        assert_eq!(works(&mut l, 60), Vec::<String>::new(), "once is enough");
        let idle = l.view(&boss, "pull:1")["claims"][0]["idle"].clone();
        assert_eq!(idle, if agent && on { json!(true) } else { Value::Null });

        // Two versions soon after each other are one try, of the last.
        let next = l.push(&who, "pr-1", &[head], &files("c\n"));
        works(&mut l, 1);
        l.push(&who, "pr-1", &[next], &files("d\n"));
        assert_eq!(works(&mut l, 1).len(), 1, "the workflow itself");
        assert_eq!(works(&mut l, 5).len(), usize::from(agent && on));
    }
}
