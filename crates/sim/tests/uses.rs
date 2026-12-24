//! What may send content to a model provider (QUAL-14). Each part of Plumbline that needs a model is
//! tried while it is off, while it is on, and while it is turned off with a request on its way.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::talk::Minds;
use files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::script::Script;
use sim::world::{self, Pushing};
use std::sync::Arc;
use workflows::vault::Vault;

/// Said by people in what each part would send, and nowhere else.
const PRIVATE: &str = "Marigold";
const ALL: [&str; 6] = ["agents", "drafts", "answers", "suggestions", "retellings", "descriptions"];

struct Org {
    engine: Engine,
    files: Files,
    script: Arc<Script>,
    boss: Actor,
}
impl Org {
    fn new() -> Self {
        let script = Arc::new(Script::default());
        // It ends whatever it is asked for, however that part wants to be told.
        script.answers(|ask| {
            let tool =
                ask.tools.iter().map(|t| t.name).find(|n| ["finish", "retell", "answer", "describe"].contains(n));
            vec![match tool {
                Some("finish") => {
                    ("finish", json!({ "outcome": "done", "summary": "Done.", "not_done": [], "tests": "not_run" }))
                }
                Some("retell") => {
                    ("retell", json!({ "statements": [{ "text": "They agree.", "messages": [1] }], "terms": [] }))
                }
                Some("describe") => ("describe", json!({ "text": "Knows what is there." })),
                Some("answer") => ("answer", json!({ "statements": [] })),
                _ => ("say", json!("I do not know.")),
            }]
        });
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone())
            .with(Vault::new(vec![[7; 32]]).unwrap())
            .with(Minds::new(script.clone()));
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        Org { engine, files, script, boss }
    }
    fn at(&self, op: &str, input: Value) -> Result<Value, String> {
        world::ask(&self.engine, "r", &self.boss, op, input, None, 10).map(|r| r.output).map_err(|f| match f {
            Fault::Refused(r) => r.message,
            other => panic!("{op}: {other:?}"),
        })
    }
    fn ok(&self, op: &str, input: Value) -> Value {
        self.at(op, input).unwrap_or_else(|m| panic!("{op}: {m}"))
    }
    fn settle(&self) {
        let e = &self.engine;
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, 10).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", 10).unwrap())
        {}
    }
    fn connect(&self, uses: Option<Value>) {
        let model = json!({ "name": "big", "context": 400_000, "output": 4000, "costs": { "input": 1, "output": 5 } });
        let mut input = json!({ "kind": "compatible", "address": "https://models.example.com/v1", "models": [model] });
        if let Some(uses) = uses {
            input["uses"] = uses;
        }
        self.ok("providers.connect", input);
    }
    fn on(&self) -> Vec<String> {
        let all = self.ok("providers.uses", json!({}))["items"].as_array().unwrap().clone();
        assert_eq!(all.iter().map(|u| u["what"].clone()).collect::<Vec<_>>(), ALL);
        assert!(all.iter().all(|u| u["sends"].as_str().unwrap().len() > 20 && !u["to"].as_array().unwrap().is_empty()));
        all.iter().filter(|u| u["on"] == true).map(|u| u["what"].as_str().unwrap().to_owned()).collect()
    }
    /// What there is to send: a ticket, code, an agent, and two agents that wrote to each other.
    fn furnish(&self) -> String {
        let t = self.ok("tickets.create", json!({ "team": "core", "title": format!("{PRIVATE} is late") }));
        let repo = self.ok("code.create", json!({ "name": "shop" }))["id"].as_str().unwrap().to_owned();
        let code = format!("pub struct {PRIVATE};\n");
        let files = [("stock/Cargo.toml", "[package]\nname = \"stock\"\n"), ("stock/src/lib.rs", code.as_str())];
        let push = Pushing { repo: &repo, branch: "main", from: None, parents: &[], files: &files };
        world::push(&self.engine, &self.files, "r", &self.boss, &push, 10).unwrap();
        self.ok("agents.save", json!({ "text": "name = 'Helper'\ninstructions = 'Help.'" }));
        for name in ["Ivy", "Max"] {
            let m = self.ok("access.add_member", json!({ "name": name, "kind": "agent" }))["id"].clone();
            self.ok("access.give", json!({ "place": "team:core", "to": { "member": m }, "level": "write" }));
            let who = Actor::member(m.as_str().unwrap(), "mcp");
            let said = json!({ "conversation": format!("ticket:{}", t["id"].as_str().unwrap()), "text": format!("{PRIVATE}: held.") });
            world::ask(&self.engine, "r", &who, "chat.post", said, None, 10).unwrap();
        }
        self.settle();
        self.ok("exchanges.list", json!({}))["items"][0]["id"].as_str().unwrap().to_owned()
    }
    /// Asks one part to do what needs a model, as a person would.
    fn want(&self, part: &str, exchange: &str) -> Result<Value, String> {
        match part {
            "agents" => {
                let agents = self.ok("agents.list", json!({}));
                let helper =
                    agents["items"].as_array().unwrap().iter().find(|a| a["member"]["name"] == "Helper").unwrap();
                self.at("agents.assign", json!({ "agent": helper["member"]["id"], "task": format!("Look for {PRIVATE}."), "place": "team:core" }))
            }
            "drafts" => {
                self.at("agents.draft", json!({ "what": "agent", "wish": format!("Something that greets {PRIVATE}") }))
            }
            "answers" => self.at("search.ask", json!({ "question": format!("Why is {PRIVATE} late?") })),
            "suggestions" => self.at("search.suggest", json!({ "words": format!("Close the ticket about {PRIVATE}") })),
            "descriptions" => self.at("code.write_descriptions", json!({ "repo": "shop" })),
            _ => self.at("exchanges.retell", json!({ "exchange": exchange })),
        }
    }
    fn heard(&self) -> Vec<String> {
        self.script.heard.lock().unwrap().drain(..).map(|a| format!("{}{:?}", a.system, a.turns)).collect()
    }
}

#[test]
fn nothing_goes_to_a_model_for_a_part_that_is_off() {
    for part in ALL {
        let o = Org::new();
        let exchange = o.furnish();
        // Everything else is on, so what is heard could only come from this part.
        o.connect(Some(ALL.into_iter().filter(|p| *p != part).collect()));
        let asked = o.want(part, &exchange);
        o.settle();
        assert_eq!(o.heard(), Vec::<String>::new(), "{part} is off");
        if let Err(why) = asked {
            assert!(why.contains("turn this on under Agents, Models"), "{part}: {why}");
        }

        // The same with it on, so that this would have been seen.
        o.ok("providers.set_use", json!({ "use": part, "on": true }));
        o.want(part, &exchange).unwrap_or_else(|why| panic!("{part}: {why}"));
        o.settle();
        assert!(o.heard().iter().any(|text| text.contains(PRIVATE)), "{part} is on");
    }
}

#[test]
fn turning_a_part_off_also_stops_a_request_that_is_on_its_way() {
    for part in ALL {
        let o = Org::new();
        let exchange = o.furnish();
        o.connect(Some(json!([part])));
        o.ok("budgets.set", json!({ "budget": "org", "dollars": 5.0 }));
        o.want(part, &exchange).unwrap_or_else(|why| panic!("{part}: {why}"));
        o.ok("providers.set_use", json!({ "use": part, "on": false }));
        o.settle();
        assert_eq!(o.heard(), Vec::<String>::new(), "{part}");
        let b = o.ok("budgets.get", json!({ "budget": "org" }));
        assert_eq!((&b["budget"]["spent"], &b["budget"]["aside"]), (&json!(0), &json!(0)), "{part} costs nothing");
        // Nobody is told that something is wrong with the provider.
        assert_eq!(o.ok("providers.list", json!({}))["items"][0]["trouble"], Value::Null, "{part}");
    }
}

#[test]
fn only_what_was_turned_on_is_on_and_only_administrators_choose() {
    let o = Org::new();
    o.connect(None);
    assert_eq!(o.on(), ["agents"], "nobody said anything about the others");
    o.connect(Some(json!(["answers", "drafts"])));
    assert_eq!(o.on(), ["drafts", "answers"]);
    o.connect(None);
    assert_eq!(o.on(), ["drafts", "answers"], "a second provider changes nothing by itself");

    let member = o.ok("access.add_member", json!({ "name": "Ana", "kind": "person" }))["id"].clone();
    let ana = Actor { in_person: true, ..Actor::member(member.as_str().unwrap(), "web") };
    let ask = |op: &str, input| world::ask(&o.engine, "r", &ana, op, input, None, 10);
    assert!(ask("providers.set_use", json!({ "use": "agents", "on": true })).is_err());
    assert_eq!(ask("providers.uses", json!({})).unwrap().output["items"][0]["on"], false, "but everyone can see it");
    assert_eq!(o.on(), ["drafts", "answers"]);
}
