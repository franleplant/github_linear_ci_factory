//! How freely an agent works follows from its record (FAC-35): what speaks for more, what takes it out of a
//! policy, and who puts it back.
#![allow(clippy::unwrap_used, clippy::panic)]

use kernel::store::MemStore;
use kernel::{Actor, Fault};
use serde_json::{Value, json};
use sim::lab::{Lab, REALM};
use sim::world;
use std::sync::Arc;

const DAY: u64 = 86_400_000;

fn follow(l: &Lab) {
    while world::follow(&l.engine, REALM, l.now).unwrap() {}
    assert_eq!(world::behind(&l.engine, REALM, l.now), Vec::<String>::new());
}
fn person(a: &Actor) -> Actor {
    Actor { in_person: true, ..a.clone() }
}
/// An agent proposes a change to the documentation, and the pull request is merged by whoever is given.
fn propose(l: &mut Lab, who: &Actor, n: u64) -> Value {
    let boss = l.boss.clone();
    let at = match l.tip("main") {
        Some(at) => at,
        None => l.push(&boss, "main", &[], &[("docs/a.md", "0\n")]),
    };
    json!({ "pull": n, "head": l.push(who, &format!("pr-{n}"), &[at], &[("docs/a.md", &format!("{n}\n"))]) })
}
fn merge(l: &mut Lab, who: &Actor, n: u64) {
    let i = propose(l, who, n);
    l.ask(who, "pulls.merge", i).unwrap();
    follow(l);
}
/// Takes a change back. That makes a pull request of the boss, which is merged as well.
fn revert(l: &mut Lab, n: u64) {
    let boss = l.boss.clone();
    let new = l.ask(&boss, "pulls.revert", json!({ "pull": n, "reason": "It is wrong." })).unwrap()["pull"].clone();
    l.ask(&boss, "pulls.merge", json!({ "pull": new["id"], "head": new["head"] })).unwrap();
    follow(l);
}
fn show(l: &mut Lab, agent: &str) -> Value {
    let boss = l.boss.clone();
    l.ask(&boss, "freedom.show", json!({ "agent": agent })).unwrap()
}
fn row(x: &Value) -> Value {
    x["rows"].as_array().unwrap().iter().find(|r| r["work"] == "change" && r["risk"] == "low").unwrap().clone()
}
fn state(l: &mut Lab, n: u64) -> Value {
    let boss = l.boss.clone();
    l.ask(&boss, "pulls.get", json!({ "pull": n })).unwrap()["pull"]["state"].clone()
}
/// What the page offers a person to agree to, with their reason.
fn accept(l: &mut Lab, propose: &Value) -> Result<Value, Fault> {
    let boss = person(&l.boss.clone());
    let mut input = propose["input"].clone();
    input["reason"] = json!("Its record is good.");
    l.ask(&boss, propose["op"].as_str().unwrap(), input)
}

#[test]
fn a_good_record_speaks_for_more_and_bad_results_take_it_away_until_a_person_gives_it_back() {
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let (boss, bot) = (l.boss.clone(), l.member("Bot", "agent", "write"));
    for n in 1..20 {
        merge(&mut l, &bot, n);
    }
    // One less than enough says nothing, however good it is.
    let few = row(&show(&mut l, &bot.member));
    assert_eq!((&few["says"], &few["propose"], &few["now"]["ended"]), (&json!("too_few"), &Value::Null, &json!(19)));
    merge(&mut l, &bot, 20);
    let good = row(&show(&mut l, &bot.member));
    assert_eq!((&good["says"], &good["alone"]), (&json!("more"), &json!(false)));

    // It is only offered. A person agrees, and the agent cannot.
    let input = good["propose"]["input"].clone();
    let mut asks = input.clone();
    asks["reason"] = json!("I am good.");
    l.ask(&bot, "pulls.set_unattended", asks).unwrap_err();
    let policy = accept(&mut l, &good["propose"]).unwrap()["policy"].clone();
    let now = row(&show(&mut l, &bot.member));
    assert_eq!((&now["alone"], &now["propose"]), (&json!(true), &Value::Null));
    propose(&mut l, &bot, 21);
    l.ring();
    assert_eq!(state(&mut l, 21), "merged");
    follow(&l);

    // One that is taken back changes nothing yet. The second within a week does.
    revert(&mut l, 21);
    assert_eq!(row(&show(&mut l, &bot.member))["alone"], true);
    propose(&mut l, &bot, 23);
    l.ring();
    follow(&l);
    l.now += DAY;
    revert(&mut l, 23);
    let out = row(&show(&mut l, &bot.member));
    let p = &out["policies"][0];
    assert_eq!(
        (&out["alone"], &p["stand"], &p["over"]),
        (&json!(false), &json!("fell"), &json!(["pull:23", "pull:21"]))
    );
    propose(&mut l, &bot, 25);
    l.ring();
    assert_eq!(state(&mut l, 25), "open");
    let why = l.ask(&boss, "pulls.why_unattended", json!({ "pull": 25 })).unwrap();
    assert_eq!(why["policies"][0]["why_not"][0]["what"], "record");
    // What the person agreed to is as it was.
    let kept = l.ask(&boss, "pulls.unattended", json!({ "repo": policy["repo"] })).unwrap();
    assert_eq!(kept["items"], json!([policy]));

    // Time gives nothing back, and neither does the agent.
    l.now += 60 * DAY;
    assert_eq!(row(&show(&mut l, &bot.member))["alone"], false);
    let give =
        json!({ "agent": bot.member, "policy": policy["id"], "place": out["place"], "why": "We talked about it." });
    l.ask(&bot, "freedom.give", give.clone()).unwrap_err();
    let needs = l.ask(&boss, "home.show", json!({})).unwrap()["needs"].clone();
    assert!(needs.as_array().unwrap().iter().any(|n| n["about"] == format!("agent:{}", bot.member)), "{needs}");
    l.ask(&person(&boss), "freedom.give", give.clone()).unwrap();
    assert_eq!(row(&show(&mut l, &bot.member))["alone"], true);
    l.ask(&person(&boss), "freedom.give", give.clone()).unwrap_err();
    // Whoever manages the place can take it away without waiting for bad results.
    l.ask(&boss, "freedom.take", give).unwrap();
    assert_eq!(row(&show(&mut l, &bot.member))["alone"], false);
}

fn step(l: &mut Lab, agent: &str, name: &str) -> Value {
    let boss = l.boss.clone();
    let x = l.ask(&boss, "approvals.of_agent", json!({ "agent": agent })).unwrap();
    let one = x["steps"].as_array().unwrap().iter().find(|s| s["name"] == name).unwrap().clone();
    // Both pages say the same.
    let all = l.ask(&boss, "approvals.of_agents", json!({})).unwrap();
    let of = all["agents"].as_array().unwrap().iter().find(|a| a["agent"] == agent).unwrap().clone();
    let same = of["steps"].as_array().unwrap().iter().find(|s| s["name"] == name).unwrap().clone();
    assert_eq!(one["record"], same["record"]);
    one
}

#[test]
fn a_fault_that_a_change_brought_counts_and_a_record_proposes_who_asks_before_merging() {
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let (boss, bot) = (l.boss.clone(), l.member("Bot", "agent", "write"));
    for n in 1..=6 {
        merge(&mut l, &bot, n);
    }
    revert(&mut l, 6);
    let merges = step(&mut l, &bot.member, "step:merge");
    assert_eq!((&merges["record"]["merged"], &merges["record"]["bad"]), (&json!(6), &json!(1)));
    assert_eq!(merges["record"]["propose"], Value::Null, "one bad change is no reason yet");

    // Someone says that another one brought a fault. Then two of six went badly.
    let bug = l
        .ask(
            &boss,
            "tickets.create",
            json!({ "team": "core", "title": "Wrong total", "type": "bug", "unrelated": true }),
        )
        .unwrap()["id"]
        .clone();
    let name = |l: &mut Lab, pull: u64, not: bool| {
        let boss = l.boss.clone();
        l.ask(&boss, "tickets.name_cause", json!({ "ticket": bug, "pull": pull, "not": not })).unwrap();
        follow(l);
        step(l, &bot.member, "step:merge")["record"].clone()
    };
    let r = name(&mut l, 3, false);
    assert_eq!((&r["bad"], &r["over"], &r["propose"]), (&json!(2), &json!(["pull:6", "pull:3"]), &json!("asks")));
    let whole = row(&show(&mut l, &bot.member));
    assert_eq!(
        (&whole["now"]["brought"], &whole["now"]["bad"], &whole["says"]),
        (&json!(1), &json!(2), &json!("less"))
    );
    // It was another one, and then none of them.
    assert_eq!(name(&mut l, 2, false)["over"], json!(["pull:6", "pull:2"]));
    assert_eq!(name(&mut l, 2, true)["bad"], 1);
    assert_eq!(name(&mut l, 2, false)["propose"], "asks");

    // A person has it ask. What went before does not come up again, and good work since speaks for less asking.
    let set = |l: &mut Lab, operations: Value| {
        l.now += 1_000;
        let boss = person(&l.boss.clone());
        let input = json!({ "agent": bot.member, "operations": operations, "reason": "Two of six went badly." });
        l.ask(&boss, "approvals.set_for_agent", input).unwrap();
        l.now += 1_000;
    };
    set(&mut l, json!(["step:merge"]));
    let asks = step(&mut l, &bot.member, "step:merge");
    assert_eq!((&asks["stand"], &asks["record"]), (&json!("asks"), &Value::Null));
    for n in 8..28 {
        assert_eq!(
            step(&mut l, &bot.member, "step:merge")["record"]["propose"],
            Value::Null,
            "too few to say anything"
        );
        let i = propose(&mut l, &bot, n);
        l.ask(&boss, "pulls.merge", i).unwrap();
        follow(&l);
    }
    let good = step(&mut l, &bot.member, "step:merge")["record"].clone();
    assert_eq!((&good["merged"], &good["bad"], &good["propose"]), (&json!(20), &json!(0), &json!("alone")));
    // Another step that is decided meanwhile changes nothing for this one.
    set(&mut l, json!(["step:merge", "step:publish"]));
    assert_eq!(step(&mut l, &bot.member, "step:merge")["record"], good);
    set(&mut l, json!(["step:publish"]));
    let free = step(&mut l, &bot.member, "step:merge");
    assert_eq!((&free["stand"], &free["record"]), (&json!("alone"), &Value::Null));
}

/// An agent that Plumbline runs, with the text that it goes by.
fn describe(l: &mut Lab, agent: Option<&str>, instructions: &str) -> String {
    let boss = person(&l.boss.clone());
    let text = format!(
        "name = \"Scribe\"\nabout = \"Writes\"\nmay = {{ write = [\"org\"] }}\ninstructions = \"{instructions}\"\n"
    );
    let input = json!({ "agent": agent, "text": text });
    l.ask(&boss, "agents.save", input).unwrap()["agent"]["id"].as_str().unwrap().to_owned()
}
#[test]
fn a_changed_agent_starts_a_new_record_and_a_person_agrees_again() {
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let id = describe(&mut l, None, "Write short.");
    let bot = Actor::member(&id, "agent");
    let boss = person(&l.boss.clone());
    let place = format!("repo:{}", l.repo);
    l.ask(&boss, "access.give", json!({ "place": place, "to": { "member": id }, "level": "write" })).unwrap();
    for n in 1..=20 {
        merge(&mut l, &bot, n);
    }
    let good = row(&show(&mut l, &id));
    let policy = accept(&mut l, &good["propose"]).unwrap()["policy"].clone();
    assert_eq!(row(&show(&mut l, &id))["alone"], true);

    l.now += 1;
    describe(&mut l, Some(&id), "Write long.");
    follow(&l);
    let all = show(&mut l, &id);
    let new = row(&all);
    assert_eq!(
        (&new["alone"], &new["policies"][0]["stand"], &new["says"]),
        (&json!(false), &json!("changed"), &json!("too_few"))
    );
    assert_eq!((&new["now"]["ended"], &new["earlier"]["ended"]), (&json!(0), &json!(20)));
    assert_eq!(all["eras"].as_array().unwrap().len(), 2);
    let boss = l.boss.clone();
    let needs = l.ask(&boss, "home.show", json!({})).unwrap()["needs"].clone();
    assert!(needs.as_array().unwrap().iter().any(|n| n["about"] == format!("agent:{id}")), "{needs}");
    let give = json!({ "agent": id, "policy": policy["id"], "place": new["place"], "why": "It still writes well." });
    l.ask(&person(&boss), "freedom.give", give.clone()).unwrap();
    assert_eq!(row(&show(&mut l, &id))["alone"], true);

    // Where the policy says so, it goes on until someone has looked, and they are asked all the same.
    let mut holds = policy.clone();
    for k in ["id", "repo", "version", "set_by", "set_at"] {
        holds.as_object_mut().unwrap().remove(k);
    }
    holds["record"]["changed"] = json!("holds");
    let set = json!({ "repo": policy["repo"], "id": policy["id"], "policy": holds, "reason": "We trust it." });
    l.ask(&person(&boss), "pulls.set_unattended", set).unwrap();
    l.now += 1;
    describe(&mut l, Some(&id), "Write in verse.");
    follow(&l);
    let meanwhile = row(&show(&mut l, &id));
    assert_eq!((&meanwhile["alone"], &meanwhile["policies"][0]["ask_again"]), (&json!(true), &json!(true)));
    // What it lost it does not get back by changing.
    l.ask(&boss, "freedom.take", give).unwrap();
    l.now += 1;
    describe(&mut l, Some(&id), "Write short.");
    assert_eq!(row(&show(&mut l, &id))["policies"][0]["stand"], "fell");
}
