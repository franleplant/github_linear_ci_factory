//! What keeps a team's list in order: targets, suggestions, repeating tickets, reports, and
//! tickets from outside.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::world;
use std::cell::Cell;
use std::sync::Arc;

const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;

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
        // A Monday, 1970-01-05.
        Org { engine, owner, now: Cell::new(4 * DAY) }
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
    fn member(&self, name: &str, kind: &str) -> Actor {
        let id = text(&self.ok("access.add_member", json!({ "name": name, "kind": kind }))["id"]);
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
    fn flow(&self, change: impl FnOnce(&mut Value)) {
        let mut f = self.ok("teams.workflow", json!({ "team": "core" }));
        change(&mut f);
        self.ok("teams.set_workflow", f);
    }
    fn get(&self, id: &str) -> Value {
        self.ok("tickets.get", json!({ "ticket": id }))
    }
    /// Lets time pass, ringing whatever is due on the way, hour by hour.
    fn pass(&self, ms: u64) {
        let end = self.now.get() + ms;
        while self.now.get() < end {
            self.now.set((self.now.get() + HOUR).min(end));
            for kind in ["tickets.target", "tickets.recurring"] {
                while self.engine.ring("r", kind, self.now.get()).unwrap() {}
            }
        }
    }
    /// The kinds of events about targets so far.
    fn events(&self, wanted: &[&str]) -> Vec<String> {
        let log = self.engine.system("r", "test", self.now.get(), |tx| {
            let (all, _) = tx.events(0, usize::MAX)?;
            Ok(json!(all.into_iter().map(|e| e.event.kind).collect::<Vec<_>>()))
        });
        list(&log.unwrap().output).iter().map(text).filter(|k| wanted.contains(&k.as_str())).collect()
    }
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_else(|| panic!("a text, not {v}")).into()
}
fn list(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap_or_else(|| panic!("a list, not {v}"))
}
fn flagged(o: &Org) -> Vec<(String, String, bool)> {
    let all = o.ok("tickets.flagged", json!({ "team": "core" }));
    let one = |f: &Value| (text(&f["ticket"]["id"]), text(&f["promise"]), f["late"] == json!(true));
    list(&all).iter().map(one).collect()
}

#[test]
fn a_ticket_is_flagged_before_it_misses_a_target_and_once_when_it_does() {
    let o = Org::new();
    let bo = o.member("Bo", "person");
    o.ok("access.add_to_team", json!({ "team": "core", "member": bo.member }));
    o.flow(|f| {
        f["targets"] = json!([
            { "name": "Urgent bugs", "priority": 0, "kind": "bug", "answer_hours": 4, "resolve_hours": 40 },
            { "name": "The rest", "resolve_hours": 400 },
        ]);
    });
    let bug = o.ticket("It is down", json!({ "priority": 0, "type": "bug" }));
    let task = o.ticket("Tidy up", json!({}));
    o.pass(2 * HOUR);
    assert_eq!(flagged(&o), []);
    // Three of four hours are over.
    o.pass(HOUR);
    assert_eq!(flagged(&o), [(bug.clone(), "answer".into(), false)]);
    o.pass(3 * HOUR);
    assert_eq!(flagged(&o), [(bug.clone(), "answer".into(), true)]);
    let kinds = ["ticket.at_risk", "ticket.late"];
    assert_eq!(o.events(&kinds), kinds);
    // Correcting one's own ticket answers nothing. Someone of the team who does something, does.
    o.ok("tickets.update", json!({ "ticket": bug, "description": "All of it" }));
    assert_eq!(flagged(&o).len(), 1);
    o.at(&bo, "tickets.claim", json!({ "ticket": bug })).unwrap();
    assert_eq!(flagged(&o), []);
    // What was missed stays written down.
    let answer = o.get(&bug)["promises"][0].clone();
    assert_eq!((&answer["target"], &answer["missed"]), (&json!("Urgent bugs"), &json!(4 * DAY + 4 * HOUR)));
    assert_eq!(answer["kept"], json!(o.now.get()));

    // Finished in time, so nobody hears of it. Opened again, its time starts again.
    o.finish(&bug);
    o.pass(50 * HOUR);
    assert_eq!((flagged(&o), o.events(&kinds).len()), (vec![], 2));
    o.ok("tickets.reopen", json!({ "ticket": bug }));
    o.pass(30 * HOUR);
    assert_eq!(flagged(&o), [(bug.clone(), "resolve".into(), false)]);
    // Another target applies when it is no longer urgent, counted from the same start.
    o.ok("tickets.update", json!({ "ticket": bug, "priority": 3 }));
    assert_eq!(flagged(&o), []);
    // Changed targets apply to what is there already.
    o.flow(|f| f["targets"] = json!([{ "name": "All", "resolve_hours": 60 }]));
    o.pass(HOUR);
    assert_eq!(flagged(&o), [(task, "resolve".into(), true)]);
    o.flow(|f| f["targets"] = json!([]));
    assert_eq!(flagged(&o), []);
}

#[test]
fn a_pull_request_that_waits_on_others_for_too_long_is_flagged() {
    let o = Org::new();
    o.flow(|f| f["review_hours"] = json!(24));
    let t = o.ticket("Print", json!({}));
    let pull = |needs_work: bool| {
        let pull = tickets::model::Pull {
            id: "p1".into(),
            scope: Scope::team("core"),
            title: "Print".into(),
            branch: "print".into(),
            state: tickets::model::PullState::Open,
            needs_work,
            counts: true,
            closes: vec![t.clone()],
            after: vec![],
            waiting_since: None,
            given_back_at: None,
            merged: None,
        };
        let change = |tx: &mut Tx| tickets::outside::pull_changed(tx, pull, None).map(|()| Value::Null);
        o.engine.system("r", "test", o.now.get(), change).unwrap();
    };
    pull(false);
    // Being at risk is no news here, only too long is.
    o.pass(23 * HOUR);
    assert_eq!(flagged(&o), []);
    o.pass(2 * HOUR);
    assert_eq!(flagged(&o), [(t.clone(), "review".into(), true)]);
    assert_eq!(o.events(&["ticket.review_waits", "ticket.at_risk", "ticket.late"]), ["ticket.review_waits"]);
    // It waits on its author now, and later on others again, from the beginning.
    pull(true);
    assert_eq!(flagged(&o), []);
    pull(false);
    o.pass(20 * HOUR);
    assert_eq!(flagged(&o), []);
    o.flow(|f| f["review_hours"] = json!(10));
    o.pass(HOUR);
    assert_eq!(flagged(&o).len(), 1);
}

#[test]
fn suggestions_come_from_similar_tickets_and_name_them() {
    let o = Org::new();
    let [bo, cy] = ["Bo", "Cy"].map(|n| o.member(n, "person"));
    for m in [&bo, &cy] {
        o.ok("access.add_to_team", json!({ "team": "core", "member": m.member }));
    }
    let print = json!({ "labels": ["printing"], "priority": 1, "assignee": bo.member });
    let a = o.ticket("Printing invoices fails on large paper", print.clone());
    let b = o.ticket("Printing invoices cuts off the last line", print);
    o.finish(&b);
    o.ok("tickets.update", json!({ "ticket": b, "assignee": bo.member }));
    for n in 0..5 {
        o.ticket(&format!("Unrelated chore number {n}"), json!({ "assignee": cy.member }));
    }
    let new = o.ticket("Printing invoices fails on small paper", json!({}));
    let s = o.ok("tickets.suggest", json!({ "ticket": new }));
    assert_eq!(s["duplicates"][0]["ticket"]["id"], json!(a), "{s}");
    assert!(list(&s["duplicates"][0]["shared"]).contains(&json!("invoices")));
    assert_eq!(list(&s["duplicates"]).len(), 1, "{s}");
    assert_eq!((&s["owner"]["value"], &s["owner"]["speaks"]), (&json!(bo.member), &json!(2)));
    assert_eq!((&s["labels"][0]["value"], &s["priority"]["value"]), (&json!("printing"), &json!("1")));
    let because: Vec<String> = list(&s["labels"][0]["because"]).iter().map(text).collect();
    assert!(because.contains(&a) && because.contains(&b));
    // Before it is created, the same is said to whoever can see it, and a team of its own changes nothing.
    let like = |who: &Actor| {
        let l = o.at(who, "tickets.like", json!({ "title": "Invoices fail when printing" })).unwrap();
        list(&l["tickets"]).iter().map(|x| text(&x["ticket"]["id"])).collect::<Vec<_>>()
    };
    assert!(like(&bo).contains(&a) && !like(&bo).is_empty(), "{:?}", like(&bo));
    let guest = o.member("Guest", "person");
    o.ok("access.change_team", json!({ "team": "core", "visibility": "private" }));
    assert_eq!(like(&guest), Vec::<String>::new());
    let one = o.ok("tickets.like", json!({ "title": "Invoices" }));
    assert_eq!(one["tickets"], json!([]), "one word says little");
    // What it has already is not suggested, nor is someone who left.
    o.ok("tickets.update", json!({ "ticket": new, "labels": ["printing"] }));
    o.ok("access.remove_member", json!({ "member": bo.member }));
    let s = o.ok("tickets.suggest", json!({ "ticket": new }));
    assert_eq!((&s["owner"], &s["labels"]), (&Value::Null, &json!([])));
    // Nothing like it, nothing to say.
    let alone = o.ticket("Zebra", json!({}));
    let s = o.ok("tickets.suggest", json!({ "ticket": alone }));
    assert_eq!((&s["similar"], &s["priority"]), (&json!([]), &Value::Null));
}

/// What was read of a schedule, as it is sent to change it.
fn as_sent(read: &Value) -> Value {
    let mut of = json!({ "schedule": read["id"] });
    for field in ["team", "title", "set", "rhythm", "from", "wait", "paused"] {
        of[field] = read[field].clone();
    }
    of
}

#[test]
fn a_repeating_ticket_comes_on_its_days_and_does_not_pile_up() {
    let o = Org::new();
    let titled = |title: &str| {
        let all = o.ok("tickets.list", json!({ "team": "core", "closed": false }));
        list(&all["items"]).iter().filter(|t| t["title"] == title).map(|t| text(&t["id"])).collect::<Vec<_>>()
    };
    let set = json!({ "labels": ["ops"], "criteria": ["Restored one"] });
    let input = json!({ "team": "core", "title": "Check backups", "set": set, "rhythm": { "weeks": { "every": 1, "on": [2, 4] } } });
    let s = o.ok("recurring.save", input);
    assert_eq!(s["next"], json!("1970-01-07"));
    // Saving it again sets a second timer for the same day, which must not make a second ticket.
    let again = as_sent(&s);
    o.ok("recurring.save", again);
    o.pass(2 * DAY - HOUR);
    assert_eq!(titled("Check backups").len(), 0);
    o.pass(HOUR);
    let first = titled("Check backups");
    assert_eq!(first.len(), 1);
    let t = o.get(&first[0]);
    assert_eq!((&t["ticket"]["labels"], &t["ticket"]["created_by"]["member"]), (&json!(["ops"]), &json!(o.owner)));
    o.pass(3 * DAY);
    assert_eq!(titled("Check backups").len(), 2);

    // Waits while the last one is open. The time that is skipped does not come back.
    let mut s = as_sent(&o.ok("recurring.list", json!({ "team": "core" }))[0]);
    s["wait"] = json!(true);
    let s = o.ok("recurring.save", s);
    o.pass(7 * DAY);
    assert_eq!(titled("Check backups").len(), 2);
    for id in titled("Check backups") {
        o.finish(&id);
    }
    // The server was off for three weeks. One ticket comes, not six.
    o.now.set(o.now.get() + 21 * DAY);
    o.pass(HOUR);
    assert_eq!(titled("Check backups").len(), 1);

    // Paused, then removed: nothing comes.
    let which = json!({ "schedule": s["id"] });
    let mut paused = as_sent(&o.ok("recurring.list", json!({ "team": "core" }))[0]);
    paused["paused"] = json!(true);
    o.ok("recurring.save", paused);
    o.finish(&titled("Check backups")[0]);
    o.pass(8 * DAY);
    assert_eq!(titled("Check backups").len(), 0);
    o.ok("recurring.remove", which);
    assert_eq!(o.ok("recurring.list", json!({ "team": "core" })), json!([]));
    let wrong = json!({ "team": "core", "title": "x", "rhythm": { "weeks": { "every": 1, "on": [] } } });
    assert!(o.no("recurring.save", wrong).contains("at least one day"));
}

#[test]
fn a_repeating_ticket_stops_when_whoever_set_it_up_loses_access() {
    let o = Org::new();
    let bo = o.member("Bo", "person");
    o.ok("access.add_to_team", json!({ "team": "core", "member": bo.member }));
    let input = json!({ "team": "core", "title": "Mine", "rhythm": { "days": 1 }, "from": "1970-01-06" });
    o.at(&bo, "recurring.save", input).unwrap();
    o.pass(DAY);
    assert_eq!(o.events(&["ticket.repeated"]).len(), 1);
    o.ok("access.remove_member", json!({ "member": bo.member }));
    o.pass(2 * DAY);
    assert_eq!(o.events(&["ticket.repeated", "ticket.repeat_skipped"])[1..], ["ticket.repeat_skipped"; 2]);
}

#[test]
fn a_repeating_ticket_that_can_no_longer_be_created_says_why_and_comes_back_when_it_is_put_right() {
    let o = Org::new();
    let bo = o.member("Bo", "person");
    let input = |assignee: &str| json!({ "team": "core", "title": "Rota", "set": { "assignee": assignee }, "rhythm": { "days": 1 }, "from": "1970-01-06" });
    assert!(o.no("recurring.save", input("nobody")).contains("active member"));
    let s = o.ok("recurring.save", input(&bo.member));
    o.pass(DAY);
    o.ok("access.remove_member", json!({ "member": bo.member }));
    // Days go by without it, and the schedule goes on.
    o.pass(2 * DAY);
    let kinds = ["ticket.repeated", "ticket.repeat_skipped"];
    assert_eq!(o.events(&kinds), ["ticket.repeated", "ticket.repeat_skipped", "ticket.repeat_skipped"]);
    let now = || o.ok("recurring.list", json!({ "team": "core" }))[0].clone();
    assert!(text(&now()["problem"]).contains("active member"), "{}", now());
    // It can be paused as it is, and not continued.
    let change = |assignee: &str, paused: bool| {
        let mut i = input(assignee);
        (i["schedule"], i["paused"]) = (s["id"].clone(), json!(paused));
        i
    };
    o.ok("recurring.save", change(&bo.member, true));
    assert!(o.no("recurring.save", change(&bo.member, false)).contains("active member"));
    o.ok("recurring.save", change(&o.owner, false));
    assert_eq!(now()["problem"], Value::Null);
    o.pass(DAY);
    assert_eq!(o.events(&kinds).last().unwrap(), "ticket.repeated");
}

#[test]
fn every_number_of_a_report_is_the_tickets_it_names() {
    let o = Org::new();
    let robot = o.member("Robot", "agent");
    o.ok("access.add_to_team", json!({ "team": "core", "member": robot.member }));
    let project =
        text(&o.ok("projects.create", json!({ "name": "Shop", "teams": ["core"], "start": "1970-01-05" }))["id"]);
    let a = o.ticket("A", json!({ "estimate": 3 }));
    let b = o.ticket("B", json!({ "assignee": robot.member }));
    let c = o.ticket("C", json!({}));
    o.ok("tickets.set_status", json!({ "ticket": a, "status": "in_progress" }));
    o.pass(2 * DAY);
    o.finish(&a);
    o.finish(&b);
    o.pass(8 * DAY);
    o.ok("tickets.reopen", json!({ "ticket": a }));
    let r = o.ok("insights.team", json!({ "team": "core", "weeks": 2 }));
    let week = |n: usize, of: &str| (r["weeks"][n][of]["value"].clone(), r["weeks"][n][of]["tickets"].clone());
    // They are named in the order of their identifiers.
    let named = |all: &[&String]| json!(all.iter().collect::<std::collections::BTreeSet<_>>());
    assert_eq!(week(0, "created"), (json!(3), named(&[&a, &b, &c])));
    assert_eq!(week(0, "finished"), (json!(2), named(&[&a, &b])));
    assert_eq!(week(0, "work"), (json!(4), named(&[&a, &b])));
    assert_eq!((week(0, "by_people"), week(0, "by_agents")), ((json!(1), json!([a])), (json!(1), json!([b]))));
    assert_eq!(week(1, "reopened"), (json!(1), json!([a])));
    let stay = list(&r["stays"]).iter().find(|s| s["category"] == "in_progress").unwrap().clone();
    assert_eq!((&stay["usual"], &stay["tickets"]), (&json!(2 * 24 * 60), &json!([a])));
    // Three were made ten days ago; one is done.
    assert_eq!(r["ages"][1]["open"]["value"], json!(2));

    // The plan of a project, and what became of it. What comes and goes on its first day is the plan.
    let d = o.ticket("D", json!({ "estimate": 2, "project": project }));
    o.ok("tickets.update", json!({ "ticket": d, "clear": ["project"] }));
    o.pass(2 * DAY);
    for (t, p) in [(&a, json!(project)), (&c, json!(project))] {
        o.ok("tickets.update", json!({ "ticket": t, "project": p }));
    }
    o.ok("tickets.update", json!({ "ticket": c, "estimate": 5 }));
    o.ok("tickets.update", json!({ "ticket": a, "clear": ["project"] }));
    let r = o.ok("insights.team", json!({ "team": "core", "project": project }));
    let s = &r["scope"];
    assert_eq!((&s["added"]["value"], &s["removed"]["value"]), (&json!(4), &json!(3)), "{s}");
    assert_eq!((&s["grew"]["value"], &s["grew"]["tickets"], &s["now"]), (&json!(4), &json!([c]), &json!(5)));
    let some = o.ok("tickets.some", json!({ "tickets": [a, "nope", c] }));
    assert_eq!(list(&some).len(), 2);
}

#[test]
fn someone_outside_sends_a_ticket_and_follows_it_with_a_secret_link() {
    let o = Org::new();
    let nobody = Actor::nobody("web");
    let hash = kernel::log::sha256_hex(b"my secret");
    let send = json!({ "team": "core", "title": "Checkout hangs", "text": "Since today", "email": "Ann@Example.com", "code_hash": hash });
    // Closed, and the same as for a team that does not exist.
    let shut = o.at(&nobody, "intake.submit", send.clone()).unwrap_err().message;
    let mut other = send.clone();
    other["team"] = json!("nothing");
    assert_eq!(o.at(&nobody, "intake.submit", other).unwrap_err().message, shut);

    o.flow(|f| f["intake"] = json!({ "introduction": "Tell us", "form": true, "email": "help@acme.test" }));
    assert_eq!(o.at(&nobody, "intake.form", json!({ "team": "core" })).unwrap()["introduction"], json!("Tell us"));
    let got = o.at(&nobody, "intake.submit", send.clone()).unwrap();
    assert_eq!(got, json!({}), "it says nothing about the ticket");
    assert!(o.at(&nobody, "intake.submit", send).is_err(), "twice");

    let list_of = |category: &str| {
        let all = o.ok("tickets.list", json!({ "team": "core" }));
        list(&all["items"]).iter().filter(|t| t["category"] == category).map(|t| text(&t["id"])).collect::<Vec<_>>()
    };
    let id = list_of("triage")[0].clone();
    let page = o.get(&id);
    assert_eq!((&page["untrusted"], &page["from_outside"]["email"]), (&json!(true), &json!("ann@example.com")));

    let code = json!({ "code": "my secret" });
    let status = || o.at(&nobody, "intake.status", code.clone()).unwrap();
    assert_eq!(status()["progress"], json!("received"));
    assert!(o.at(&nobody, "intake.status", json!({ "code": "a guess" })).is_err());
    assert!(o.at(&nobody, "intake.status", json!({ "code": hash })).is_err(), "the stored hash opens nothing");
    o.ok("tickets.set_status", json!({ "ticket": id, "status": "in_progress" }));
    o.ok("intake.tell", json!({ "ticket": id, "text": "Which browser?" }));
    o.at(&nobody, "intake.add", json!({ "code": "my secret", "text": "Firefox" })).unwrap();
    let s = status();
    assert_eq!(s["progress"], json!("started"));
    let said: Vec<_> = list(&s["said"]).iter().map(|x| (x["from_team"].clone(), x["text"].clone())).collect();
    assert_eq!(said, [(json!(true), json!("Which browser?")), (json!(false), json!("Firefox"))]);
    // Nothing about who works on it or how.
    let mut shown: Vec<&String> = s.as_object().unwrap().keys().collect();
    shown.sort();
    assert_eq!(shown, ["progress", "said", "sent_at", "team", "title"]);
    // Still nobody: no other door opened.
    assert!(o.at(&nobody, "tickets.get", json!({ "ticket": id })).is_err());

    // By email: a new one, then an answer that finds its ticket, and one that only claims to.
    let mail = |from: &str, subject: &str| json!({ "team": "core", "to": "Help@acme.test", "from": from, "subject": subject, "text": "Hello" });
    assert!(o.at(&nobody, "intake.receive_mail", mail("ann@example.com", "Hi")).is_err());
    o.ok("intake.receive_mail", mail("ann@example.com", &format!("Re: Checkout hangs [{id}]")));
    assert_eq!((list(&status()["said"]).len(), list_of("triage").len()), (3, 0));
    o.ok("intake.receive_mail", mail("eve@example.com", &format!("Re: Checkout hangs [{id}]")));
    assert_eq!((list(&status()["said"]).len(), list_of("triage").len()), (3, 1));
}

#[test]
fn a_fact_is_shown_only_to_those_who_can_read_everything_it_came_from() {
    let o = Org::new();
    let [ana, bo] = ["Ana", "Bo"].map(|n| o.member(n, "person"));
    o.ok("access.create_team", json!({ "name": "Secret", "handle": "secret", "visibility": "private" }));
    for (team, m) in [("core", &ana), ("core", &bo), ("secret", &ana)] {
        o.ok("access.add_to_team", json!({ "team": team, "member": m.member }));
    }
    let agent = json!({ "name": "Robot", "kind": "agent", "sponsor": { "member": ana.member } });
    let agent = o.ok("access.add_member", agent);
    let agent = Actor::member(&text(&agent["id"]), "mcp");
    for team in ["core", "secret"] {
        o.ok("access.add_to_team", json!({ "team": team, "member": agent.member }));
    }
    let save = |who: &Actor, from: Value| {
        let input = json!({ "place": "team:core", "text": "The launch moved to May", "came_from": from });
        o.at(who, "memory.save", input)
    };
    // Nobody can say it came from somewhere they cannot see.
    assert!(save(&bo, json!(["team:secret"])).is_err());
    let fact = text(&save(&agent, json!(["team:secret"])).unwrap()["id"]);
    let found = |who: &Actor| {
        let s = o.at(who, "memory.search", json!({ "places": ["team:core"], "text": "launch" })).unwrap();
        (list(&s["facts"]).len(), s["held_back"].clone())
    };
    // Bo learns neither what it says nor that there is one.
    assert_eq!([&ana, &agent, &bo].map(&found), [(1, json!(0)), (1, json!(0)), (0, json!(0))]);
    assert!(o.at(&bo, "memory.correct", json!({ "fact": fact, "text": "No" })).is_err());
    let t = o.ticket("Plan the launch", json!({}));
    let start = |who: &Actor| o.at(who, "tickets.context", json!({ "ticket": t })).unwrap().to_string();
    assert!(start(&agent).contains("moved to May") && !start(&bo).contains("moved to May"));
    // The same words, from something Bo can read, are a fact of their own.
    save(&bo, json!([])).unwrap();
    assert_eq!(found(&bo).0, 1);

    // A new sponsor who cannot read where it came from: hidden from the sponsor and the agent.
    o.ok("access.set_sponsor", json!({ "agent": agent.member, "sponsor": { "member": bo.member } }));
    assert_eq!((found(&agent).0, found(&bo).0, found(&ana).0), (1, 1, 2));
    // Checked each time, not only when it was saved.
    o.ok("access.remove_from_team", json!({ "team": "secret", "member": ana.member }));
    assert_eq!(found(&ana).0, 1);
}
