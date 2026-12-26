//! What customers ask for, who may know who they are, and what goes out to them (PLAN-17).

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
impl Drop for Org {
    fn drop(&mut self) {
        world::conforms_after_all(&self.engine, "r");
    }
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
    fn no(&self, op: &str, input: Value) -> String {
        self.at(&self.me(), op, input).expect_err(op).message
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
    fn finish(&self, id: &str) {
        self.ok("tickets.finish", json!({ "ticket": id, "anyway": "It is done" }));
    }
    fn project(&self, name: &str, set: Value) -> String {
        let mut input = json!({ "name": name, "teams": ["core"] });
        input.as_object_mut().unwrap().extend(set.as_object().unwrap().clone());
        text(&self.ok("projects.create", input)["id"])
    }
    fn flow(&self, change: impl FnOnce(&mut Value)) {
        let mut f = self.ok("teams.workflow", json!({ "team": "core" }));
        change(&mut f);
        self.ok("teams.set_workflow", f);
    }
    fn settle(&self) {
        let (e, now) = (&self.engine, self.now.get());
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, now).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", now).unwrap())
        {}
    }
    fn get(&self, id: &str) -> Value {
        self.ok("tickets.get", json!({ "ticket": id }))["ticket"].clone()
    }
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_else(|| panic!("a text, not {v}")).into()
}
fn list(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap_or_else(|| panic!("a list, not {v}"))
}

/// PLAN-17: a ticket shows how many customers want it, their names are for those who were let in, and
/// whoever is in touch with them gets a draft when it is done.
#[test]
fn what_customers_ask_for_is_counted_for_all_and_named_for_few() {
    let o = Org::new();
    let (boss, sue, bob) = (Actor { in_person: true, ..o.me() }, o.person("Sue"), o.person("Bob"));
    let (cheap, print) = (o.ticket("Cheaper", json!({})), o.ticket("Print", json!({ "priority": 0 })));
    let p = o.project("Paper", json!({ "state": "active" }));
    // Until there are customers, only an administrator can add one, and then lets others in.
    let save = |name: &str, set: Value| {
        let mut input = json!({ "name": name });
        input.as_object_mut().unwrap().extend(set.as_object().unwrap().clone());
        input
    };
    assert!(o.at(&sue, "customers.save", save("Acorn", json!({}))).is_err());
    assert!(o.at(&sue, "customers.list", json!({})).is_err());
    assert_eq!(o.ok("customers.list", json!({}))["items"], json!([]));
    let acorn = text(&o.ok("customers.save", save("Acorn", json!({ "email": "Ann@acorn.example" })))["id"]);
    let refused = o.no("customers.save", save("Birch", json!({ "contact": sue.member })));
    assert!(refused.contains("Let them in first"), "{refused}");
    o.ok("access.give", json!({ "place": "customers", "to": { "member": sue.member }, "level": "write" }));
    let birch = text(&o.at(&sue, "customers.save", save("Birch", json!({}))).unwrap()["id"]);
    let same = o.no("customers.save", save("Other", json!({ "email": "ann@acorn.example" })));
    assert!(same.contains("already"), "{same}");

    let ticket = |t: &str| format!("ticket:{t}");
    let ask = |who: &Actor, customer: &str, words: &str, about: Value| {
        let i = json!({ "customer": customer, "text": words, "matters": "blocking", "said_in": "elsewhere", "about": about });
        o.at(who, "customers.ask", i)
    };
    ask(&boss, &acorn, "Too dear", json!([ticket(&cheap)])).unwrap();
    ask(&sue, &birch, "It costs too much", json!([ticket(&cheap), format!("project:{p}")])).unwrap();
    // Twice by one customer is still one customer.
    let twice = ask(&sue, &birch, "Again", json!([ticket(&cheap)])).unwrap();
    assert!(ask(&bob, &birch, "Me too", json!([ticket(&cheap)])).is_err());

    // Bob sees how many, and not who.
    let wanting = |who: &Actor| o.at(who, "customers.wanting", json!({ "about": ticket(&cheap) })).unwrap();
    assert_eq!(wanting(&bob), json!({ "customers": 2, "requests": null, "can_ask": false }));
    assert_eq!(list(&wanting(&sue)["requests"]).len(), 3);
    assert!(
        o.at(&bob, "customers.list", json!({})).is_err()
            && o.at(&bob, "customers.get", json!({ "customer": birch })).is_err()
    );
    let first = |sort: &str| {
        let seen = o.at(&bob, "views.show", json!({ "look": { "teams": ["core"], "sort": sort } })).unwrap();
        list(&seen["groups"][0]["tickets"])[0].clone()
    };
    assert_eq!((&first("priority")["id"], &first("wanted")["id"]), (&json!(print), &json!(cheap)));
    assert_eq!(first("wanted")["wanted"], 2);
    let project = o.at(&bob, "projects.get", json!({ "project": p })).unwrap();
    assert_eq!(project["project"]["wanted"], 1);
    o.at(&sue, "customers.remove_request", json!({ "request": twice["id"] })).unwrap();
    assert_eq!(wanting(&bob)["customers"], 2);

    // What nobody planned yet becomes a ticket that the request is linked to.
    let post = ask(&sue, &birch, "Send it by post", json!([])).unwrap();
    let new = |who: &Actor| {
        let i = json!({ "request": post["id"], "team": "core", "title": "Post", "description": "By post." });
        o.at(who, "customers.create_ticket", i)
    };
    assert!(new(&bob).is_err());
    let made = new(&sue).unwrap();
    assert_eq!((&made["title"], &made["assignee"]), (&json!("Post"), &Value::Null));
    let post = o.at(&sue, "customers.wanting", json!({ "about": ticket(&text(&made["id"])) })).unwrap();
    assert_eq!((&post["customers"], &post["requests"][0]["request"]["text"]), (&json!(1), &json!("Send it by post")));
    o.at(&sue, "customers.remove_request", json!({ "request": post["requests"][0]["request"]["id"] })).unwrap();

    // Whoever sees customers sees whom to think of first: who has something open, and who is stuck.
    let row = |name: &str| {
        let all = o.ok("customers.list", json!({ "text": name }));
        let r = &list(&all["items"])[0];
        [r["requests"].clone(), r["open"].clone(), r["blocking"].clone()]
    };
    assert_eq!((row("Acorn"), row("Birch")), ([json!(1), json!(1), json!(1)], [json!(1), json!(1), json!(1)]));

    // It is done: Acorn's draft waits, and Birch waits for the project as well.
    o.finish(&cheap);
    let news = |id: &str| list(&o.ok("customers.get", json!({ "customer": id }))["news"]).clone();
    let draft = news(&acorn)[0].clone();
    assert_eq!((news(&acorn).len(), news(&birch).len(), &draft["state"]), (1, 0, &json!("draft")));
    assert!(text(&draft["text"]).contains("> Too dear"), "{draft}");
    assert_eq!((row("Acorn"), row("Birch")), ([json!(1), json!(0), json!(0)], [json!(1), json!(1), json!(1)]));
    let waits = o.ok("home.show", json!({}));
    // All of the message is there, not only how it begins.
    assert!(waits.to_string().contains("Acorn") && waits.to_string().contains("It is there now."), "{waits}");

    // Nothing goes out by itself, or through a program or an agent.
    let send = json!({ "news": draft["id"], "how": "email", "text": "It is cheaper now." });
    let program = o.at(&o.me(), "customers.tell", send.clone()).unwrap_err();
    assert_eq!(program.code, RefusalCode::NeedsPerson);
    let mail = || o.engine.take_effect("r", tickets::customers::MAIL, "test", 1000, o.now.get()).unwrap();
    assert!(mail().is_none());
    let sent = o.at(&boss, "customers.tell", send.clone()).unwrap();
    assert_eq!((&sent["state"], &sent["emailed"]), (&json!("sent"), &json!(true)));
    let e = mail().expect("it goes out once a person sent it");
    let look = |v: &View| tickets::customers::letter(v, &e.payload);
    let (letter, _) = o.engine.look("r", Actor::nobody("mail"), o.now.get(), look).unwrap();
    let letter = letter.unwrap();
    assert_eq!((letter.to.as_str(), letter.text.as_str()), ("ann@acorn.example", "It is cheaper now."));
    assert!(o.at(&boss, "customers.tell", send).is_err(), "twice");

    // The project ends too, and is taken up again before anyone wrote.
    o.ok("projects.edit", json!({ "project": p, "state": "done" }));
    assert_eq!(news(&birch)[0]["state"], "draft");
    o.ok("projects.edit", json!({ "project": p, "state": "active" }));
    assert_eq!(news(&birch)[0]["state"], "dropped");
    o.ok("projects.edit", json!({ "project": p, "state": "done" }));
    assert_eq!(news(&birch).len(), 2);

    // Someone asks for what is there already: the draft comes at once, and goes once more is wanted.
    let cedar = text(&o.at(&sue, "customers.save", save("Cedar", json!({}))).unwrap()["id"]);
    let late = ask(&sue, &cedar, "Make it cheaper", json!([ticket(&cheap)])).unwrap();
    assert_eq!((news(&cedar).len(), &news(&cedar)[0]["requests"]), (1, &json!([late["id"]])));
    let more = json!({ "request": late["id"], "customer": cedar, "text": "Make it cheaper", "matters": "blocking", "said_in": "elsewhere", "about": [ticket(&cheap), ticket(&print)] });
    o.at(&sue, "customers.ask", more).unwrap();
    assert_eq!(news(&cedar)[0]["state"], "dropped");
    o.at(&sue, "customers.remove_request", json!({ "request": late["id"] })).unwrap();

    // Without the customer, the ticket counts one less.
    o.ok("customers.remove", json!({ "customer": acorn }));
    assert_eq!((&wanting(&bob)["customers"], &o.get(&cheap)["wanted"]), (&json!(1), &json!(1)));
}

/// PLAN-17: what a customer writes to a team by email is a request of theirs, as something from outside.
#[test]
fn what_a_customer_writes_to_a_team_is_a_request_of_theirs() {
    let o = Org::new();
    o.flow(|f| f["intake"] = json!({ "introduction": "Hi", "form": true, "email": "help@shop.example" }));
    let ann = text(&o.ok("customers.save", json!({ "name": "Acorn", "email": "ann@acorn.example" }))["id"]);
    let mail = |from: &str| {
        let i = json!({ "team": "core", "to": "help@shop.example", "from": from, "subject": "Dark mode", "text": "Please." });
        o.ok("intake.receive_mail", i);
    };
    mail("ann@acorn.example");
    mail("someone@else.example");
    let all = o.ok("customers.get", json!({ "customer": ann }));
    let r = &list(&all["requests"])[0];
    assert_eq!((list(&all["requests"]).len(), &r["said_in"]), (1, &json!("email")));
    assert!(text(&r["text"]).contains("Dark mode") && !r["origin"]["untrusted"].is_null(), "{r}");
    let t = text(&r["about"][0]);
    assert_eq!(o.get(t.strip_prefix("ticket:").unwrap())["wanted"], 1);
}

/// PLAN-17: a workflow sends nothing to a customer until a person let it.
#[test]
fn a_workflow_writes_to_customers_only_once_a_person_let_it() {
    let o = Org::new();
    let boss = Actor { in_person: true, ..o.me() };
    let ann = text(&o.ok("customers.save", json!({ "name": "Acorn", "email": "ann@acorn.example" }))["id"]);
    let wish = o.ticket("Print", json!({}));
    let ask = json!({ "customer": ann, "text": "Print", "matters": "important", "said_in": "chat", "about": [format!("ticket:{wish}")] });
    o.ok("customers.ask", ask);
    o.finish(&wish);
    let news = || o.ok("customers.get", json!({ "customer": ann }))["news"][0].clone();
    let act = format!("{{ op = 'customers.tell', input = {{ news = '{}', how = 'email' }} }}", text(&news()["id"]));
    let steps = format!("may = {{ write = ['customers'] }}\n[[steps]]\nid = 'a'\nact = {act}\n");
    let words = format!("name = 'News'\non = [{{ by_hand = true }}]\n{steps}");
    let w = text(&o.ok("workflows.save", json!({ "place": "team:core", "text": words }))["id"]);
    o.ok("workflows.turn_on", json!({ "workflow": w }));
    let runs = || {
        let run = text(&o.ok("workflows.start", json!({ "workflow": w }))["id"]);
        o.settle();
        text(&o.ok("runs.get", json!({ "run": run }))["run"]["state"])
    };
    assert_ne!(runs(), "succeeded");
    assert_eq!(news()["state"], "draft");
    let let_it = json!({ "workflow": w, "allowed": true });
    assert_eq!(o.at(&o.me(), "customers.let_send", let_it.clone()).unwrap_err().code, RefusalCode::NeedsPerson);
    o.at(&boss, "customers.let_send", let_it).unwrap();
    assert_eq!(runs(), "succeeded");
    assert_eq!((&news()["state"], &news()["emailed"]), (&json!("sent"), &json!(true)));
}
