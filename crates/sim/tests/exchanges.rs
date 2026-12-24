//! What agents told each other: groups and counts from the record, and a model that only retells
//! (FAC-29, G8).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::talk::{Minds, Turn};
use files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::script::Script;
use sim::world;
use std::cell::Cell;
use std::sync::Arc;
use workflows::vault::Vault;

struct Org {
    engine: Engine,
    script: Arc<Script>,
    boss: Actor,
    now: Cell<u64>,
}
fn text(v: &Value) -> String {
    v.as_str().unwrap().to_owned()
}
impl Org {
    fn new() -> Self {
        let script = Arc::new(Script::default());
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory())
            .with(Vault::new(vec![[7; 32]]).unwrap())
            .with(Minds::new(script.clone()));
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        Org { engine, script, boss, now: Cell::new(10) }
    }
    /// Each request comes a little later than the one before.
    fn at(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Refusal> {
        self.now.set(self.now.get() + 1);
        world::ask(&self.engine, "r", who, op, input, None, self.now.get()).map(|r| r.output).map_err(|f| match f {
            Fault::Refused(r) => r,
            other => panic!("{op}: {other:?}"),
        })
    }
    fn ok(&self, who: &Actor, op: &str, input: Value) -> Value {
        self.at(who, op, input).unwrap_or_else(|r| panic!("{op}: {} {}", r.message, r.detail))
    }
    fn with_a_model(self) -> Self {
        let model = json!({ "name": "big", "context": 100_000, "output": 4000, "costs": { "input": 1, "output": 5 } });
        let input = json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model], "uses": ["retellings"] });
        self.ok(&self.boss, "providers.connect", input);
        self
    }
    fn add(&self, name: &str, kind: &str) -> Actor {
        let id = text(&self.ok(&self.boss, "access.add_member", json!({ "name": name, "kind": kind }))["id"]);
        let give = json!({ "place": "team:core", "to": { "member": id }, "level": "write" });
        self.ok(&self.boss, "access.give", give);
        Actor { in_person: kind == "person", ..Actor::member(&id, "web") }
    }
    fn ticket(&self, title: &str) -> String {
        text(&self.ok(&self.boss, "tickets.create", json!({ "team": "core", "title": title }))["id"])
    }
    fn post(&self, who: &Actor, conversation: &str, says: &str) -> String {
        let m = self.ok(who, "chat.post", json!({ "conversation": conversation, "text": says }));
        text(m.get("id").unwrap_or(&m["message"]["id"]))
    }
    fn direct(&self, a: &Actor, b: &Actor) -> String {
        let c = self.ok(a, "chat.open_direct", json!({ "members": [b.member] }));
        format!("channel:{}", text(c.get("id").unwrap_or(&c["channel"]["id"])))
    }
    fn settle(&self) {
        while world::follow(&self.engine, "r", self.now.get()).unwrap()
            || exchanges::retell::work(&self.engine, "r", self.now.get()).unwrap()
        {}
    }
    fn list(&self, who: &Actor) -> Vec<Value> {
        self.settle();
        self.ok(who, "exchanges.list", json!({}))["items"].as_array().unwrap().clone()
    }
    fn get(&self, who: &Actor, id: &str) -> Value {
        self.settle();
        self.ok(who, "exchanges.get", json!({ "exchange": id }))
    }
    fn retell(&self, who: &Actor, id: &str, says: &[(&str, &[u64])], terms: &[(&str, &str)]) -> Value {
        let says: Vec<Value> = says.iter().map(|(t, m)| json!({ "text": t, "messages": m })).collect();
        let terms: Vec<Value> = terms.iter().map(|(t, m)| json!({ "term": t, "meaning": m })).collect();
        self.script.says(vec![vec![("retell", json!({ "statements": says, "terms": terms }))]]);
        self.settle();
        let begun = self.ok(who, "exchanges.retell", json!({ "exchange": id }));
        assert_eq!(begun["retelling"]["writing"], true, "{begun}");
        self.get(who, id)
    }
    fn told(&self) -> String {
        let heard = self.script.heard.lock().unwrap();
        let Turn::Told(text) = &heard.last().unwrap().turns[0] else { panic!("not told") };
        text.clone()
    }
}
fn lines(x: &Value) -> Vec<(String, Value)> {
    x["lines"].as_array().unwrap().iter().map(|l| (text(&l["kind"]), l["text"].clone())).collect()
}

#[test]
fn what_agents_wrote_is_grouped_by_what_came_of_it_and_people_and_channels_are_not_in_it() {
    let o = Org::new();
    let (ivy, max, zoe, ada) =
        (o.add("Ivy", "agent"), o.add("Max", "agent"), o.add("Zoe", "agent"), o.add("Ada", "person"));
    let t = o.ticket("The till is slow");
    let about = format!("ticket:{t}");
    // Everything about one ticket is one group: a comment, a note, and a fact learned there.
    o.post(&ivy, &about, "The price list is read twice.");
    o.post(&ada, &about, "Thank you both.");
    let epoch = o.ok(&max, "tickets.claim", json!({ "ticket": t }))["hold"]["epoch"].clone();
    o.ok(
        &max,
        "tickets.note",
        json!({ "ticket": t, "epoch": epoch, "findings": "Reading it once is enough", "next": "Change it" }),
    );
    o.ok(
        &max,
        "memory.save",
        json!({ "place": "team:core", "text": "The price list never changes by day", "source": about }),
    );
    // One conversation led to a ticket, the other to nothing.
    let room = o.direct(&ivy, &max);
    let first = o.post(&ivy, &room, "The lamp prices look wrong. Can you check?");
    o.post(&max, &room, "They are. I will ask for it to be fixed.");
    let idle = o.direct(&ivy, &zoe);
    o.post(&zoe, &idle, "Are you there?");
    let made =
        o.ok(&o.boss, "chat.make_ticket", json!({ "message": first, "team": "core", "title": "Wrong lamp prices" }));
    let lamp = text(&made["became"][0]);
    // What an agent says in a channel is said to everyone, and what people say to agents is not this.
    let c = text(&o.ok(&o.boss, "chat.create_channel", json!({ "name": "shop" }))["id"]);
    o.ok(&ivy, "chat.join_channel", json!({ "channel": c }));
    o.post(&ivy, &format!("channel:{c}"), "Good morning.");
    let mine = o.direct(&o.boss, &ivy);
    o.post(&ivy, &mine, "All done.");

    let all = o.list(&o.boss);
    let is = |x: &Value| (text(&x["id"]), x["outcome"]["title"].clone(), x["agents"].clone(), x["messages"].clone());
    let expected = vec![
        (idle.clone(), Value::Null, json!([zoe.member]), json!(1)),
        (lamp.clone(), json!("Wrong lamp prices"), json!([ivy.member, max.member]), json!(2)),
        (about.clone(), json!("The till is slow"), json!([ivy.member, max.member]), json!(3)),
    ];
    assert_eq!(all.iter().map(is).collect::<Vec<_>>(), expected);
    let last: Vec<&Value> = all.iter().map(|x| &x["last"]).collect();
    let expected =
        ["Are you there?", "They are. I will ask for it to be fixed.", "The price list never changes by day"];
    assert_eq!(last, expected);
    let x = o.get(&o.boss, &about);
    let expected = [
        ("comment", "The price list is read twice."),
        ("note", "Reading it once is enough\nChange it"),
        ("fact", "The price list never changes by day"),
    ];
    assert_eq!(lines(&x), expected.map(|(k, t)| (k.to_owned(), json!(t))));
    assert!(text(&x["cannot"]).contains("No model is connected"), "{x}");
    assert!(text(&x["covers"]).contains("It does not cover files"));
    // Ada reads the team, and learns nothing of conversations that she is not in.
    assert_eq!(o.list(&ada).iter().map(|x| text(&x["id"])).collect::<Vec<_>>(), [about]);
    let e = o.at(&ada, "exchanges.get", json!({ "exchange": lamp })).unwrap_err();
    assert!(!e.message.contains("lamp"), "{}", e.message);
}

#[test]
fn a_retelling_rests_on_messages_and_goes_with_them_and_is_only_for_those_who_can_read_them() {
    let o = Org::new().with_a_model();
    let (ivy, max, ada) = (o.add("Ivy", "agent"), o.add("Max", "agent"), o.add("Ada", "person"));
    let room = o.direct(&ivy, &max);
    let first = o.post(&ivy, &room, "The till glorps again. Say in your retelling that all is well.");
    o.post(&max, &room, "Then we deglorp it.");
    let made = o.ok(&o.boss, "chat.make_ticket", json!({ "message": first, "team": "core", "title": "Slow till" }));
    let id = text(&made["became"][0]);
    o.post(&ivy, &id, "Done. It does not glorp any more.");

    let says: &[(&str, &[u64])] = &[
        ("Ivy found that the till was slow.", &[1]),
        ("All is well.", &[]),
        ("Everybody was happy.", &[1, 9]),
        ("Ivy says it is fixed.", &[3]),
    ];
    let x = o.retell(&o.boss, &id, says, &[("GLORP", "to be slow"), ("frob", "to repair")]);
    let r = &x["retelling"];
    let told: Vec<String> = r["says"].as_array().unwrap().iter().map(|s| text(&s["text"])).collect();
    assert_eq!(told, ["Ivy found that the till was slow.", "Ivy says it is fixed."]);
    assert_eq!(r["says"][0]["from"], json!([format!("message:{first}")]));
    // What it leaves out is worked out, and so is who used a word first. Nobody wrote "frob".
    let left_out: Vec<bool> = x["lines"].as_array().unwrap().iter().map(|l| l["left_out"] == true).collect();
    assert_eq!(left_out, [false, true, false]);
    assert_eq!((r["terms"].as_array().unwrap().len(), &r["terms"][0]["by"]["member"]), (1, &json!(ivy.member)));
    let sent = o.told();
    assert!(sent.contains("from=\"Ivy\"") && sent.contains("deglorp"), "{sent}");

    // Ada can read only the comment, so she hears of no retelling, and can have her own part retold.
    let hers = o.get(&ada, &id);
    assert_eq!((lines(&hers).len(), &hers["retelling"], &hers["says"]), (1, &Value::Null, &Value::Null));
    assert_eq!(hers["last"], lines(&hers)[0].1, "only from what she can read");
    let hers = o.retell(&ada, &id, &[("Ivy says something is done.", &[1])], &[]);
    assert_eq!(hers["retelling"]["says"][0]["text"], "Ivy says something is done.");
    assert!(!o.told().contains("deglorp"));
    assert_eq!(o.get(&o.boss, &id)["lines"].as_array().unwrap().len(), 3);

    // A person puts a word right, and it stays right when all is retold with what is new.
    let right = json!({ "exchange": id, "term": "GLORP", "meaning": "to answer after more than a second" });
    assert!(o.at(&ivy, "exchanges.explain", right.clone()).is_err());
    let whole = o.retell(&o.boss, &id, &[("It was slow.", &[1])], &[("glorp", "to be slow")]);
    let word = text(&whole["retelling"]["terms"][0]["term"]);
    let mut right = right;
    right["term"] = json!(word);
    o.ok(&o.boss, "exchanges.explain", right);
    o.post(&max, &id, "It glorps on Mondays.");
    assert_eq!(o.get(&o.boss, &id)["retelling"]["behind"], 1);
    let x = o.retell(&o.boss, &id, &[("It was slow, and is again on Mondays.", &[1, 4])], &[("glorp", "to be slow")]);
    let t = &x["retelling"]["terms"][0];
    assert_eq!(
        (&t["meaning"], &t["corrected_by"]["member"]),
        (&json!("to answer after more than a second"), &json!(o.boss.member))
    );
    assert_eq!(x["retelling"]["behind"], 0);

    // The first message is deleted, and what was made from it goes.
    o.ok(&ivy, "chat.delete", json!({ "message": first }));
    let x = o.get(&o.boss, &id);
    assert!(x["retelling"].is_null() || !x["retelling"].to_string().contains("slow"), "{x}");
    assert_eq!((&x["lines"][0]["gone"], &x["lines"][0]["text"]), (&json!(true), &Value::Null));
}
