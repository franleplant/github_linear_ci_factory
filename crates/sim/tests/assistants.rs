//! An agent of one's own (FAC-31): what leaves the conversation with it, who hears of that, how the answer
//! comes back, and what it looks out for.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::talk::Minds;
use files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::script::Script;
use sim::world;
use std::cell::Cell;
use std::sync::Arc;
use workflows::vault::Vault;

const HOUR: u64 = 3_600_000;

struct Org {
    engine: Engine,
    script: Arc<Script>,
    owner: String,
    now: Cell<u64>,
}
impl Org {
    fn new() -> Self {
        let script = Arc::new(Script::default());
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory())
            .with(Vault::new(vec![[7; 32]]).unwrap())
            .with(Minds::new(script.clone()));
        let owner = world::found(&engine, "r").owner;
        let o = Org { engine, script, owner, now: Cell::new(HOUR) };
        let model = json!({ "name": "big", "context": 100_000, "output": 4000, "costs": { "input": 1, "output": 5 } });
        let input = json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model] });
        o.ok(&o.owner, "providers.connect", input);
        for team in ["crew", "shop"] {
            o.ok(&o.owner, "access.create_team", json!({ "handle": team, "name": team }));
        }
        o
    }
    fn at(&self, who: &str, op: &str, input: Value) -> Result<Value, String> {
        self.now.set(self.now.get() + 1);
        let who = Actor { in_person: true, ..Actor::member(who, "web") };
        world::ask(&self.engine, "r", &who, op, input, None, self.now.get()).map(|r| r.output).map_err(|f| match f {
            Fault::Refused(r) => format!("{} {}", r.message, r.detail),
            other => panic!("{op}: {other:?}"),
        })
    }
    fn ok(&self, who: &str, op: &str, input: Value) -> Value {
        self.at(who, op, input).unwrap_or_else(|why| panic!("{op}: {why}"))
    }
    fn settle(&self) {
        let e = &self.engine;
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, self.now.get()).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", self.now.get()).unwrap())
        {}
    }
    /// Someone who may write in one of the two teams.
    fn person(&self, name: &str) -> String {
        let made =
            self.ok(&self.owner, "access.add_member", json!({ "name": name, "kind": "person", "role": "member" }));
        let id = made["id"].as_str().unwrap().to_owned();
        self.ok(&self.owner, "access.give", json!({ "place": "team:crew", "to": { "member": id }, "level": "write" }));
        id
    }
    /// An agent that others give work to.
    fn worker(&self, name: &str) -> String {
        let text = format!(
            "name = '{name}'\ninstructions = 'Do it.'\ntools = ['tickets.*']\nmay = {{ write = ['team:crew', 'team:shop'] }}"
        );
        self.ok(&self.owner, "agents.save", json!({ "text": text }))["agent"]["id"].as_str().unwrap().into()
    }
    /// Writes to one's own agent and lets it, and whoever it asks, finish.
    fn write(&self, who: &str, text: &str) {
        let at = self.show(who)["yours"]["conversation"].clone();
        self.ok(who, "chat.post", json!({ "conversation": at, "text": text }));
        self.settle();
    }
    fn show(&self, who: &str) -> Value {
        self.ok(who, "assistant.show", json!({}))
    }
    fn talk(&self, who: &str, at: &Value) -> Result<String, String> {
        Ok(self.at(who, "chat.read", json!({ "conversation": at }))?["messages"].to_string())
    }
}
fn hand(to: &str, place: &str, text: &str) -> Vec<(&'static str, Value)> {
    let input = json!({ "to": to, "place": place, "text": text });
    vec![("use", json!({ "operation": "assistant.hand", "input": input }))]
}
fn finish(says: &str) -> Vec<(&'static str, Value)> {
    vec![("finish", json!({ "outcome": "done", "summary": says }))]
}

const ASKS: &str = "Please have the prices checked for tea and soap.";

/// The first text for a place waits for the person, who agrees to exactly it. Their own words then go there by
/// themselves, and other words still wait. Nobody else learns what was said, and the result comes back.
#[test]
fn nothing_leaves_the_conversation_but_what_the_person_wrote_or_agreed_to() {
    let o = Org::new();
    let (ana, bo) = (o.person("Ana"), o.person("Bo"));
    o.worker("Checker");
    let mine = o.ok(&ana, "assistant.begin", json!({ "name": "Scout" }));
    assert!(o.at(&ana, "assistant.begin", json!({ "name": "Two" })).unwrap_err().contains("already"));
    let agent = mine["agent"].as_str().unwrap();
    let member = |id: &str| o.ok(&o.owner, "agents.get", json!({ "agent": id }))["member"].clone();
    assert_eq!(member(agent)["sponsor"], json!({ "member": ana }));

    // It changes nothing itself, also where Ana could.
    let create = json!({ "operation": "tickets.create", "input": { "team": "crew", "title": "Anas secret" } });
    o.script
        .says_as("Scout", vec![vec![("use", create)], hand("Checker", "team:crew", ASKS), finish("I asked Checker.")]);
    o.write(&ana, ASKS);
    assert_eq!(o.ok(&ana, "tickets.list", json!({ "team": "crew" }))["items"], json!([]));
    let first = o.show(&ana)["handed"][0].clone();
    let run = &o.ok(&ana, "runs.list", json!({}))["items"][0]["id"];
    assert!(!first.is_null(), "{}", o.ok(&ana, "agents.transcript", json!({ "run": run, "at": 0 })));
    assert_eq!(
        (&first["state"], &first["own_words"], &first["known_place"]),
        (&json!("waits"), &json!(true), &json!(false))
    );
    assert_eq!((&first["text"], &first["to_name"], &first["run"]), (&json!(ASKS), &json!("Checker"), &json!(null)));
    let needs = o.ok(&ana, "home.show", json!({}))["needs"].to_string();
    assert!(needs.contains("assistant.answer"), "{needs}");

    // Only Ana can answer, and only for the text as it is.
    let answer = |text: &str, agree: bool| json!({ "handed": first["id"], "text": text, "agree": agree });
    o.at(&bo, "assistant.answer", answer(ASKS, true)).unwrap_err();
    o.at(agent, "assistant.answer", answer(ASKS, true)).unwrap_err();
    assert!(o.at(&ana, "assistant.answer", answer("Check tea.", true)).unwrap_err().contains("not the text"));
    o.script.says_as("Checker", vec![finish("Tea costs 9, soap 2.")]);
    o.script.says_as("Scout", vec![finish("Checker says that tea costs 9.")]);
    o.ok(&ana, "assistant.answer", answer(ASKS, true));
    o.settle();
    let now = o.show(&ana)["handed"][0].clone();
    assert_eq!(now["state"], "done", "{now}");
    let run = o.ok(&bo, "runs.get", json!({ "run": now["run"] }));
    assert!(run.to_string().contains(ASKS), "others see what it was asked: {run}");
    let talk = o.talk(&ana, &mine["conversation"]).unwrap();
    assert!(talk.contains("Checker says that tea costs 9."), "{talk}");
    for other in [&bo, &o.owner] {
        o.talk(other, &mine["conversation"]).unwrap_err();
        assert_eq!(o.show(other)["yours"], json!(null));
    }

    // Her own words go to a place that she knows. What the agent makes of them does not, nor to a new place.
    let more = "Please have the prices checked for salt.";
    let other = "Ana is unhappy with the prices.";
    o.script.says_as("Checker", vec![finish("Salt costs 1.")]);
    let asks = vec![hand("Checker", "team:crew", more), hand("Checker", "team:crew", other), finish("Asked.")];
    o.script.says_as("Scout", [asks, vec![finish("Salt costs 1.")]].concat());
    o.write(&ana, more);
    let states: Vec<Value> = o.show(&ana)["handed"].as_array().unwrap().iter().map(|h| h["state"].clone()).collect();
    assert_eq!(states.iter().filter(|s| *s == "waits").count(), 1, "{states:?}");
    assert_eq!(states.iter().filter(|s| *s == "done").count(), 2, "{states:?}");
    // Ana may not give out work in the shop, so neither may it.
    o.script.says_as("Scout", vec![hand("Checker", "team:shop", more), finish("I could not.")]);
    o.write(&ana, more);
    assert_eq!(o.show(&ana)["handed"].as_array().unwrap().len(), 3);
}

/// It looks as often as it was told, says when it last did, and is quiet when there is nothing.
#[test]
fn it_looks_out_for_what_it_was_told_to_and_writes_only_when_there_is_something() {
    let o = Org::new();
    let ana = o.person("Ana");
    let mine = o.ok(&ana, "assistant.begin", json!({ "name": "Scout" }));
    let ask = json!({ "text": "Tell me when a customer reports a payment problem.", "every": "hour" });
    let s = o.ok(&ana, "assistant.set_standing", ask);
    o.settle();
    assert_eq!(o.show(&ana)["standing"][0]["looked"], json!(null), "not yet");
    let later = || {
        o.now.set(o.now.get() + HOUR);
        o.settle();
        o.show(&ana)["standing"][0].clone()
    };
    o.script.says_as("Scout", vec![finish("Nothing new.")]);
    let now = later();
    assert!(now["looked"].is_u64() && now["told"].is_null(), "{now}");
    let talk = || o.talk(&ana, &mine["conversation"]).unwrap();
    assert_eq!(talk(), "[]");
    let input = json!({ "conversation": mine["conversation"], "text": "Zoe cannot pay with her card." });
    let post = vec![("use", json!({ "operation": "chat.post", "input": input }))];
    o.script.says_as("Scout", vec![post, finish("Told.")]);
    let now = later();
    assert!(now["told"].is_u64(), "{}", o.ok(&ana, "agents.transcript", json!({ "run": now["run"], "at": 0 })));
    assert!(talk().contains("Zoe cannot pay"));
    o.ok(&ana, "assistant.end_standing", json!({ "standing": s["id"] }));
    o.now.set(o.now.get() + 2 * HOUR);
    o.settle();
    assert_eq!(o.show(&ana)["standing"], json!([]));
}

/// The organization can turn them off, and one ends with its person. Nobody takes it over.
#[test]
fn it_waits_where_the_rule_says_no_and_ends_with_its_person() {
    let o = Org::new();
    let ana = o.person("Ana");
    let mine = o.ok(&ana, "assistant.begin", json!({ "name": "Scout" }));
    let agent = json!({ "agent": mine["agent"] });
    let paused = || o.ok(&o.owner, "agents.get", agent.clone())["paused"].clone();
    let rule = |on: bool| json!({ "allowed": on, "dollars_a_month": 20.0, "reason": "We try it first." });
    o.at(&ana, "assistant.set_policy", rule(false)).unwrap_err();
    o.ok(&o.owner, "assistant.set_policy", rule(false));
    assert_eq!(paused(), true);
    let bo = o.person("Bo");
    assert!(o.at(&bo, "assistant.begin", json!({ "name": "Mine" })).unwrap_err().contains("does not let"));
    o.ok(&o.owner, "assistant.set_policy", rule(true));
    assert_eq!(paused(), false);
    assert!(
        o.at(&bo, "assistant.begin", json!({ "name": "Mine", "dollars_a_month": 21.0 })).unwrap_err().contains("20")
    );

    o.ok(&ana, "assistant.set_standing", json!({ "text": "Tell me of payment problems.", "every": "day" }));
    o.ok(&o.owner, "access.remove_member", json!({ "member": ana }));
    o.settle();
    assert_eq!(o.ok(&o.owner, "agents.get", agent.clone())["member"]["active"], false);
    let over = json!({ "agent": mine["agent"], "sponsor": { "member": bo } });
    o.at(&o.owner, "access.set_sponsor", over).unwrap_err();
}

/// FAC-16, FAC-31: nobody but Ana and Bo can see what their own agents do. Whoever decides about the money of the
/// organization hears how many wait, and nothing else about them.
#[test]
fn whoever_decides_about_money_hears_how_many_own_agents_wait_for_it() {
    let o = Org::new();
    let (ana, bo) = (o.person("Ana"), o.person("Bo"));
    let worker = o.worker("Checker");
    let over = Arc::new(std::sync::Mutex::new(false));
    let ends = Arc::clone(&over);
    o.script.answers(move |_| {
        if *ends.lock().unwrap() {
            return finish("Done.");
        }
        vec![("plan", json!({ "milestones": [{ "text": "Look into Anas secret", "done": false }] }))]
    });
    o.ok(&o.owner, "budgets.set", json!({ "budget": "org", "dollars": 0.05, "days": 30 }));
    for who in [&ana, &bo] {
        o.ok(who, "assistant.begin", json!({ "name": "Scout" }));
        o.write(who, "Look into Anas secret.");
    }
    let waiting = |who: &str| o.ok(who, "budgets.waiting", json!({ "budget": "org" }));
    let line = || {
        let all = o.ok(&o.owner, "home.show", json!({}))["needs"].as_array().unwrap().clone();
        all.into_iter().find(|n| n["about"] == "budget:org")
    };
    let x = waiting(&o.owner);
    assert_eq!((&x["work"], &x["unseen"]), (&json!([]), &json!(2)), "{x}");
    assert!(x["unseen_next"].as_u64().unwrap() > 0 && !x.to_string().contains("secret"), "{x}");
    let l = line().unwrap();
    assert_eq!(l["title"], "2 pieces of work that you cannot see wait, because the organization's budget is used up");
    assert!(!l.to_string().contains("secret") && l["holds_up"] == json!([]), "{l}");
    // Ana sees her own, and does not decide, so nothing is said about Bo's.
    let hers = waiting(&ana);
    assert_eq!((hers["work"].as_array().unwrap().len(), hers.get("unseen")), (1, None), "{hers}");

    // Beside work that everyone sees, they count, and their next steps are in the amount.
    let t = o.ok(&o.owner, "tickets.create", json!({ "team": "crew", "title": "Count", "description": "All." }));
    o.ok(&o.owner, "tickets.give", json!({ "ticket": t["id"], "agent": worker }));
    o.settle();
    let y = waiting(&o.owner);
    assert_eq!((y["work"].as_array().unwrap().len(), &y["unseen"]), (1, &json!(2)), "{y}");
    let l = line().unwrap();
    assert!(l["title"].as_str().unwrap().starts_with("3 pieces of work wait"), "{l}");
    let more = l["actions"][0]["input"]["dollars"].as_f64().unwrap() * 1e6;
    let steps = y["unseen_next"].as_f64().unwrap() + y["work"][0]["next"].as_f64().unwrap();
    assert!(more + y["left"].as_f64().unwrap() >= 2.0 * steps, "{l} {y}");

    // That amount is enough for all of them.
    *over.lock().unwrap() = true;
    o.ok(&o.owner, "budgets.let_go_on", l["actions"][0]["input"].clone());
    o.settle();
    let z = waiting(&o.owner);
    assert_eq!((&z["work"], z.get("unseen")), (&json!([]), None), "{z}");
    assert!(line().is_none());
}
