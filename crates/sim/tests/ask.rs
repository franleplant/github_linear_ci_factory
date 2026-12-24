//! Questions in plain language, with a model that says what each test wants it to say (NAV-6, G8).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::talk::{Answer, Ask, Block, Failure, Kind, Minds, Models, Raw, Stop, Trouble, Turn, Use, Used};
use files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::world;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use workflows::vault::Vault;

#[derive(Default)]
struct Script {
    lines: Mutex<VecDeque<Result<(&'static str, Value), Trouble>>>,
    heard: Mutex<Vec<Ask>>,
}
impl Models for Script {
    fn answer(&self, ask: &Ask) -> Result<Answer, Failure> {
        self.heard.lock().unwrap().push(ask.clone());
        match self.lines.lock().unwrap().pop_front().expect("the script is over") {
            Err(trouble) => Err(Failure { trouble, why: "No".into(), may_cost: false }),
            Ok((name, input)) => {
                let blocks = vec![Block::Use(Use { id: "1".into(), name: name.into(), input })];
                let raw = Raw { kind: Kind::Compatible, content: json!(blocks) };
                let used = Used { input: 1000, output: 100, cache_read: 0, cache_write: 0 };
                Ok(Answer { blocks, raw, stop: Stop::Use, used })
            }
        }
    }
}

struct Org {
    engine: Engine,
    script: Arc<Script>,
    boss: Actor,
}
impl Org {
    fn new() -> Self {
        let script = Arc::new(Script::default());
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory())
            .with(Vault::new(vec![[7; 32]]).unwrap())
            .with(Minds::new(script.clone()));
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        Org { engine, script, boss }
    }
    fn at(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Refusal> {
        world::ask(&self.engine, "r", who, op, input, None, 10).map(|r| r.output).map_err(|f| match f {
            Fault::Refused(r) => r,
            other => panic!("{op}: {other:?}"),
        })
    }
    fn ok(&self, who: &Actor, op: &str, input: Value) -> Value {
        self.at(who, op, input).unwrap_or_else(|r| panic!("{op}: {} {}", r.message, r.detail))
    }
    fn with_a_model(self) -> Self {
        let model = json!({ "name": "big", "context": 100_000, "output": 4000, "costs": { "input": 1, "output": 5 } });
        let input = json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model], "uses": ["answers"] });
        self.ok(&self.boss, "providers.connect", input);
        self
    }
    fn ticket(&self, team: &str, title: &str, text: &str) -> String {
        let input = json!({ "team": team, "title": title, "description": text });
        format!("ticket:{}", self.ok(&self.boss, "tickets.create", input)["id"].as_str().unwrap())
    }
    /// Asks, lets the model say these things, and reads what came of it.
    fn ask(&self, who: &Actor, says: Vec<Result<(&'static str, Value), Trouble>>) -> Value {
        self.ask_about(who, None, says)
    }
    fn ask_about(&self, who: &Actor, about: Option<&str>, says: Vec<Result<(&'static str, Value), Trouble>>) -> Value {
        while find::follow::work(&self.engine, "r", 10).unwrap() {}
        *self.script.lines.lock().unwrap() = says.into();
        let input = json!({ "question": "Why did we change the retry limit?", "about": about });
        let id = self.ok(who, "search.ask", input)["id"].clone();
        while find::ask::work(&self.engine, "r", 10).unwrap() {}
        assert!(self.script.lines.lock().unwrap().is_empty(), "it was asked less often than it should");
        self.ok(who, "search.answer", json!({ "question": id }))
    }
    fn told(&self, n: usize) -> String {
        let heard = self.script.heard.lock().unwrap();
        let Turn::Told(text) = &heard[n].turns[0] else { panic!("not told") };
        text.clone()
    }
    fn spent(&self) -> (u64, u64) {
        let b = self.ok(&self.boss, "budgets.get", json!({ "budget": "org" }));
        (b["budget"]["spent"].as_u64().unwrap(), b["budget"]["aside"].as_u64().unwrap())
    }
}
fn search(words: &[&str]) -> Result<(&'static str, Value), Trouble> {
    Ok(("search", json!({ "searches": words })))
}
fn answer(all: &[(&str, &[u64])]) -> Result<(&'static str, Value), Trouble> {
    let all: Vec<Value> = all.iter().map(|(text, sources)| json!({ "text": text, "sources": sources })).collect();
    Ok(("answer", json!({ "statements": all })))
}

#[test]
fn an_answer_says_only_what_its_sources_back() {
    let o = Org::new().with_a_model();
    let limit = o.ticket("core", "Raise the retry limit", "Payments timed out on Mondays.");
    o.ok(&o.boss, "budgets.set", json!({ "budget": "org", "dollars": 5.0 }));
    let said = o.ask(
        &o.boss,
        vec![
            search(&["retry", "timeout"]),
            answer(&[
                ("Payments timed out on Mondays.", &[1]),
                ("Everybody does it.", &[]),
                ("It is in another place.", &[1, 7]),
            ]),
        ],
    );
    assert_eq!((&said["state"], &said["searches"]), (&json!("answered"), &json!(["retry", "timeout"])));
    assert_eq!(said["answer"], json!([{ "text": "Payments timed out on Mondays.", "sources": [0] }]));
    assert_eq!(said["sources"], json!([{ "about": limit, "title": "Raise the retry limit" }]));
    assert!(!o.told(0).contains("Mondays") && o.told(1).contains("Mondays"));
    // Two requests with 1,000 tokens in and 100 out, at 1 and 5 dollars for a million.
    assert_eq!(o.spent(), (3_000, 0));

    // Nothing that counts, nothing found, or nothing but searching: the sources do not say.
    let none = [
        vec![search(&["retry"]), answer(&[("I just know.", &[2])])],
        vec![search(&["zeppelin"]), answer(&[])],
        vec![search(&["a"]), search(&["b"]), search(&["c"]), search(&["d"])],
    ];
    for says in none {
        let said = o.ask(&o.boss, says);
        assert_eq!((&said["state"], &said["answer"]), (&json!("not_in_sources"), &json!([])));
    }
    // The last time, it cannot search any more.
    assert_eq!(o.script.heard.lock().unwrap().last().unwrap().tools.len(), 1);

    let said = o.ask(&o.boss, vec![Err(Trouble::Busy)]);
    assert!(said["state"]["failed"].as_str().unwrap().contains("Ask again"));
    assert_eq!(o.spent().1, 0);
}

#[test]
fn what_someone_looks_at_is_the_first_source_if_they_can_read_it() {
    let o = Org::new().with_a_model();
    let ada = o.ok(&o.boss, "access.add_member", json!({ "name": "Ada", "kind": "person" }))["id"].clone();
    let ada = Actor { in_person: true, ..Actor::member(ada.as_str().unwrap(), "web") };
    o.ok(&o.boss, "access.create_team", json!({ "name": "Den", "handle": "den", "visibility": "private" }));
    let open = o.ticket("core", "Raise the limit", "Payments timed out.");
    let hidden = o.ticket("den", "Secret", "Nobody knows.");

    // It can be answered from at once, without a search.
    let said = o.ask_about(&ada, Some(&open), vec![answer(&[("Payments timed out.", &[1])])]);
    assert_eq!((&said["about"], &said["sources"][0]["about"]), (&json!(open), &json!(open)));
    assert!(o.told(0).contains("looking at source 1"));

    // It stays the first when a search finds it as well, and is there once.
    let said = o.ask_about(&ada, Some(&open), vec![search(&["payments"]), answer(&[("So.", &[1]), ("No.", &[2])])]);
    assert_eq!(said["answer"], json!([{ "text": "So.", "sources": [0] }]));

    // Nothing says that there is something she cannot see (G8).
    let said = o.ask_about(&ada, Some(&hidden), vec![answer(&[("It is secret.", &[1])])]);
    assert_eq!((&said["state"], &said["about"]), (&json!("not_in_sources"), &Value::Null));
    let last = o.script.heard.lock().unwrap().len() - 1;
    assert!(!o.told(last).contains("Secret") && !o.told(last).contains("looking at"));
}

#[test]
fn an_answer_rests_only_on_what_its_reader_can_read() {
    let o = Org::new().with_a_model();
    let ada = o.ok(&o.boss, "access.add_member", json!({ "name": "Ada", "kind": "person" }))["id"].clone();
    let ada = Actor::member(ada.as_str().unwrap(), "web");
    o.ok(&o.boss, "access.create_team", json!({ "name": "Den", "handle": "den", "visibility": "private" }));
    o.ticket("den", "The retry limit is a secret", "Hush.");
    let says = || vec![search(&["retry"]), answer(&[("It is a secret.", &[1])])];
    let give = |level: &str| {
        o.ok(&o.boss, "access.give", json!({ "place": "team:den", "to": { "member": ada.member }, "level": level }));
    };
    // The model is not even shown it.
    assert_eq!(o.ask(&ada, says())["state"], "not_in_sources");
    assert!(o.told(1).contains("They found nothing.") && !o.told(1).contains("Hush"));
    // With access she is told, and without it again, the same answer says nothing.
    give("read");
    let said = o.ask(&ada, says());
    assert_eq!((&said["state"], &said["withheld"]), (&json!("answered"), &json!(false)));
    give("none");
    let id = json!({ "question": said["id"] });
    let said = o.ok(&ada, "search.answer", id.clone());
    assert_eq!((&said["answer"], &said["sources"], &said["withheld"]), (&json!([]), &json!([]), &json!(true)));
    // Nobody reads what someone else asked.
    assert!(o.at(&o.boss, "search.answer", id).is_err());
    assert_eq!(o.ok(&o.boss, "search.questions", json!({}))["items"], json!([]));
}

#[test]
fn without_a_model_or_money_nothing_is_asked() {
    let o = Org::new();
    let ask = |o: &Org| o.at(&o.boss, "search.ask", json!({ "question": "Why?" })).unwrap_err().message;
    assert!(ask(&o).contains("No model is connected"));
    let o = o.with_a_model();
    o.ok(&o.boss, "budgets.set", json!({ "budget": "org", "dollars": 0.00001 }));
    assert!(ask(&o).contains("used up"));
    assert_eq!(o.spent(), (0, 0));
}
