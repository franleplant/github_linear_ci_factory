//! Tickets and talk about them: decisions they wait on, answers, and what else can be talked about.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::op::Refusal;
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
    fn member(&self, name: &str, kind: &str) -> Actor {
        let id = text(&self.ok("access.add_member", json!({ "name": name, "kind": kind }))["id"]);
        Actor::member(&id, "web")
    }
    fn ticket(&self, title: &str, set: Value) -> String {
        let mut input = json!({ "team": "core", "title": title, "unrelated": true });
        input.as_object_mut().unwrap().extend(set.as_object().unwrap().clone());
        text(&self.ok("tickets.create", input)["id"])
    }
    fn is_ready(&self, id: &str) -> bool {
        self.ok("tickets.get", json!({ "ticket": id }))["ready"] == true
    }
    fn wait(&self, ticket: &str, decision: &Value) {
        self.ok("tickets.link", json!({ "ticket": ticket, "kind": "decision", "other": decision["id"] }));
        assert!(!self.is_ready(ticket));
    }
    fn decide(&self, about: &str, more: Value) -> Value {
        let options = json!([{ "label": "Euros" }, { "label": "Dollars" }]);
        let mut i = json!({ "conversation": about, "question": "Which currency?", "options": options });
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.ok("decisions.ask", i)
    }
    fn answer(&self, decision: &Value, comment: &str) {
        self.ok("decisions.answer", json!({ "decision": decision["id"], "option": 1, "comment": comment }));
    }
    fn pass(&self, ms: u64) {
        self.now.set(self.now.get() + ms);
        while self.engine.ring("r", "decisions.deadline", self.now.get()).unwrap() {}
    }
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_else(|| panic!("a text, not {v}")).into()
}

#[test]
fn a_ticket_waits_until_a_decision_is_made_and_starts_with_the_answer() {
    let o = Org::new();
    let t = o.ticket("Show prices", json!({}));
    let other = o.ticket("Print invoices", json!({}));
    let d = o.decide(&format!("ticket:{t}"), json!({}));
    let context = |id: &str| o.ok("tickets.context", json!({ "ticket": id })).to_string();
    assert!(context(&t).contains("Not decided yet"), "{}", context(&t));
    // Talk about a ticket holds nothing up until someone says that it waits.
    assert!(o.is_ready(&t));
    o.wait(&t, &d);
    o.wait(&other, &d);
    let why = o.ok("tickets.why", json!({ "ticket": other }));
    assert_eq!(why["waits_on"][0]["title"], "Which currency?", "{why}");
    o.answer(&d, "Most customers pay in them");
    assert!(o.is_ready(&t) && o.is_ready(&other));
    for id in [&t, &other] {
        let start = context(id);
        assert!(start.contains("Which currency?") && start.contains("Dollars. Most customers pay in them"), "{start}");
    }
}

#[test]
fn a_decision_nobody_made_holds_its_tickets_until_one_replaces_it() {
    let o = Org::new();
    let talk = format!("channel:{}", text(&o.ok("chat.create_channel", json!({ "name": "prices" }))["id"]));
    // Withdrawn, and run out with nothing to fall back on.
    let withdrawn = o.decide(&talk, json!({}));
    let late = o.decide(&talk, json!({ "deadline": o.now.get() + HOUR, "on_silence": "stop" }));
    for (old, end) in [(&withdrawn, true), (&late, false)] {
        let t = o.ticket("Show prices", json!({}));
        o.wait(&t, old);
        if end {
            o.ok("decisions.withdraw", json!({ "decision": old["id"] }));
        } else {
            o.pass(2 * HOUR);
        }
        assert!(!o.is_ready(&t));
        let new = o.decide(&talk, json!({ "instead_of": old["id"] }));
        assert!(!o.is_ready(&t));
        o.answer(&new, "");
        assert!(o.is_ready(&t));
    }
    // One that announced what silence means is made by the deadline.
    let t = o.ticket("Show prices", json!({}));
    let quiet = o.decide(&talk, json!({ "deadline": o.now.get() + HOUR, "on_silence": { "take": 0 } }));
    o.wait(&t, &quiet);
    o.pass(2 * HOUR);
    assert!(o.is_ready(&t));
}

#[test]
fn whoever_cannot_see_a_decision_learns_only_that_there_is_one() {
    let o = Org::new();
    let bo = o.member("Bo", "person");
    o.ok("access.add_to_team", json!({ "team": "core", "member": bo.member }));
    let secret = o.ok("chat.create_channel", json!({ "name": "board", "private": true }));
    let t = o.ticket("Show prices", json!({}));
    let d = o.decide(&format!("channel:{}", text(&secret["id"])), json!({ "about": [format!("ticket:{t}")] }));
    o.wait(&t, &d);
    for op in ["tickets.why", "tickets.get", "tickets.context", "tickets.history"] {
        let seen = o.at(&bo, op, json!({ "ticket": t })).unwrap().to_string();
        assert!(!seen.contains("currency"), "{op}: {seen}");
    }
    let link = json!({ "ticket": o.ticket("Mine", json!({})), "kind": "decision", "other": d["id"] });
    assert!(o.at(&bo, "tickets.link", link).is_err());
    // The answer still frees it, for those who cannot see the answer too.
    o.answer(&d, "");
    assert_eq!(o.at(&bo, "tickets.get", json!({ "ticket": t })).unwrap()["ready"], true);
}

/// FAC-8. A question says which ticket and goal it is for and what waits for it, wherever it is asked,
/// and tells nobody of a ticket or goal that they cannot see.
#[test]
fn a_question_names_its_ticket_its_goal_and_what_waits_for_it() {
    let o = Org::new();
    let (bo, eve) = (o.member("Bo", "person"), o.member("Eve", "person"));
    o.ok("access.create_team", json!({ "name": "Tills", "handle": "tills", "visibility": "private" }));
    o.ok("access.add_to_team", json!({ "team": "tills", "member": bo.member }));
    let goal = "Customers abroad pay in their own money";
    let project = o.ok("projects.create", json!({ "name": "Currencies", "goal": goal, "teams": ["tills"] }));
    let t = text(
        &o.ok(
            "tickets.create",
            json!({ "team": "tills", "title": "Show prices", "unrelated": true, "project": project["id"] }),
        )["id"],
    );
    let ticket = format!("ticket:{t}");
    // Asked elsewhere, where people who know neither the ticket nor the project read it.
    let talk = format!("channel:{}", text(&o.ok("chat.create_channel", json!({ "name": "prices" }))["id"]));
    let d = o.decide(&talk, json!({ "about": [ticket], "ask": [bo.member] }));
    o.wait(&t, &d);
    let it = json!({ "decision": d["id"] });
    let full = json!({ "ticket": ticket, "within": format!("project:{}", text(&project["id"])), "goal": goal, "waits": [ticket] });
    assert_eq!(o.at(&bo, "decisions.get", it.clone()).unwrap()["for"], full);
    let home = o.at(&bo, "home.show", json!({})).unwrap();
    let need = home["needs"].as_array().unwrap().iter().find(|n| n["kind"] == "decision").unwrap();
    assert_eq!(need["for"], full);
    assert_eq!(o.at(&eve, "decisions.get", it.clone()).unwrap()["for"], json!({}), "she cannot see any of it");
    // Once it is answered, nothing waits.
    o.at(&bo, "decisions.answer", json!({ "decision": d["id"], "option": 0 })).unwrap();
    assert_eq!(o.at(&bo, "decisions.get", it).unwrap()["for"]["waits"], json!(null));
}

#[test]
fn a_comment_from_the_team_answers_a_ticket() {
    let o = Org::new();
    let (bo, eve) = (o.member("Bo", "person"), o.member("Eve", "person"));
    o.ok("access.add_to_team", json!({ "team": "core", "member": bo.member }));
    o.ok("access.give", json!({ "place": "team:core", "to": { "member": eve.member }, "level": "read" }));
    let mut f = o.ok("teams.workflow", json!({ "team": "core" }));
    f["targets"] = json!([{ "name": "All", "answer_hours": 4 }]);
    o.ok("teams.set_workflow", f);
    let t = o.ticket("It is down", json!({}));
    let kept = || o.ok("tickets.get", json!({ "ticket": t }))["promises"][0]["kept"].is_u64();
    let say = |who: &Actor| {
        o.at(who, "chat.post", json!({ "conversation": format!("ticket:{t}"), "text": "I look at it" })).unwrap();
    };
    // Neither whoever sent it nor someone who only reads answers for the team.
    say(&o.me());
    assert!(!kept());
    say(&eve);
    assert!(!kept());
    say(&bo);
    assert!(kept());
}

#[test]
fn plans_and_documents_can_be_shown_in_messages_and_plans_talked_about() {
    let o = Org::new();
    let project = o.ok("projects.create", json!({ "name": "Prices", "teams": ["core"] }));
    let doc = o.ok("documents.create", json!({ "team": "core", "title": "How prices work" }));
    let id = |v: &Value| text(v.get("id").unwrap_or(&v["document"]["id"]));
    let (project, doc) = (format!("project:{}", id(&project)), format!("document:{}", id(&doc)));
    let talk = format!("channel:{}", text(&o.ok("chat.create_channel", json!({ "name": "prices" }))["id"]));
    let written = format!("See {project} and https://plumb.example/docs/d/{}", &doc["document:".len()..]);
    o.ok("chat.post", json!({ "conversation": talk, "text": written }));
    let read = o.ok("chat.read", json!({ "conversation": talk }));
    assert_eq!(read["messages"][0]["objects"], json!([project, doc]));
    let cards = o.ok("chat.previews", json!({ "objects": [project, doc] }))["cards"].clone();
    let shown = |n: usize| (text(&cards[n]["kind"]), text(&cards[n]["title"]), text(&cards[n]["state"]));
    assert_eq!(shown(0), ("Project".into(), "Prices".into(), "Planned".into()));
    assert_eq!(shown(1), ("Document".into(), "How prices work".into(), String::new()));
    o.ok("chat.post", json!({ "conversation": project, "text": "When is it done?" }));
    let guest = json!({ "name": "Gus", "kind": "person", "role": "guest" });
    let stranger = Actor::member(&text(&o.ok("access.add_member", guest)["id"]), "web");
    let seen = o.at(&stranger, "chat.read", json!({ "conversation": project }));
    let open = o.at(&stranger, "projects.get", json!({ "project": &project["project:".len()..] }));
    assert!(seen.is_err() && open.is_err(), "whoever cannot see the project sees no talk about it");
    let cards = o.at(&stranger, "chat.previews", json!({ "objects": [project, doc] })).unwrap()["cards"].clone();
    assert_eq!(cards, json!([null, null]));
}

impl Org {
    fn targets(&self, change: impl FnOnce(&mut Value)) {
        let mut f = self.ok("teams.workflow", json!({ "team": "core" }));
        change(&mut f);
        self.ok("teams.set_workflow", f);
    }
    /// Lets hours go by, one at a time.
    fn hours(&self, n: u64) {
        for _ in 0..n {
            self.now.set(self.now.get() + HOUR);
            while self.engine.ring("r", "tickets.target", self.now.get()).unwrap() {}
        }
    }
    /// What is open in someone's inbox, about one object.
    fn told(&self, who: &Actor, about: &str) -> Vec<String> {
        while world::follow(&self.engine, "r", self.now.get()).unwrap() {}
        let all = self.at(who, "inbox.list", json!({ "part": "open" })).unwrap();
        let items = all["items"].as_array().unwrap().iter().filter(|i| i["about"] == about);
        items.flat_map(|i| i["notifications"].as_array().unwrap()).map(|n| text(&n["what"])).collect()
    }
}

#[test]
fn whoever_can_do_something_about_a_missed_target_is_told_until_it_is_met() {
    let o = Org::new();
    let (ada, bo) = (o.member("Ada", "person"), o.member("Bo", "person"));
    for m in [&ada, &bo] {
        o.ok("access.add_to_team", json!({ "team": "core", "member": m.member }));
    }
    o.targets(|f| f["targets"] = json!([{ "name": "All", "answer_hours": 4, "resolve_hours": 40 }]));
    let sent = o.at(&bo, "tickets.create", json!({ "team": "core", "title": "It is down" })).unwrap();
    let t = text(&sent["id"]);
    let about = format!("ticket:{t}");
    let is = |who: &Actor, what: &[&str]| assert_eq!(o.told(who, &about), what, "{}", who.member);
    let (risk, late) =
        ("This ticket is close to missing a target of its team.", "This ticket missed a target of its team.");
    // Nobody has it, so those who manage the team are told, once, and with what is true now.
    o.hours(3);
    is(&o.me(), &[risk]);
    o.hours(1);
    is(&o.me(), &[late]);
    is(&ada, &[]);
    // It is answered, and there is nothing left to do about that.
    o.at(&ada, "tickets.claim", json!({ "ticket": t })).unwrap();
    is(&o.me(), &[]);
    // Whoever has it hears of the next one.
    o.hours(29);
    is(&ada, &[risk]);
    is(&o.me(), &[]);
    // The team wants less, and takes that back too.
    o.targets(|f| f["targets"] = json!([]));
    is(&ada, &[]);
}

/// PLAN-13: a repeating ticket that stops coming does not stop in silence.
#[test]
fn whoever_set_up_a_repeating_ticket_hears_that_it_no_longer_comes() {
    let o = Org::new();
    let (ada, bo, cy) = (o.member("Ada", "person"), o.member("Bo", "person"), o.member("Cy", "person"));
    for m in [&ada, &bo, &cy] {
        o.ok("access.add_to_team", json!({ "team": "core", "member": m.member }));
    }
    let set = |assignee: &str| json!({ "team": "core", "title": "Rota", "set": { "assignee": assignee }, "rhythm": { "days": 1 }, "wait": true });
    let s = o.at(&ada, "recurring.save", set(&bo.member)).unwrap();
    let about = format!("schedule:{}", text(&s["id"]));
    let days = |n: u64| {
        for _ in 0..n {
            o.now.set(o.now.get() + DAY);
            while o.engine.ring("r", "tickets.recurring", o.now.get()).unwrap() {}
        }
    };
    let what = "This repeating ticket was not created. Something it says has to be changed first.";
    let is = |who: &Actor, what: &[&str]| assert_eq!(o.told(who, &about), what, "{}", who.member);
    // One that is skipped because the last is still open is as it should be.
    days(3);
    is(&ada, &[]);
    let first = o.ok("recurring.get", json!({ "schedule": s["id"] }))["made"].clone();
    assert_eq!(first.as_array().unwrap().len(), 1);
    o.ok("tickets.cancel", json!({ "ticket": first[0], "reason": "Not this week." }));
    o.ok("access.remove_member", json!({ "member": bo.member }));
    // However many days go by, that is one notice, for who can do something about it.
    days(3);
    is(&ada, &[what]);
    is(&o.me(), &[what]);
    is(&cy, &[]);
    let mut change = set(&ada.member);
    change["schedule"] = s["id"].clone();
    o.at(&ada, "recurring.save", change).unwrap();
    is(&ada, &[]);
    is(&o.me(), &[]);
}

#[test]
fn those_a_review_waits_on_for_too_long_are_told() {
    let files = Files::memory();
    let engine = app::engine(Arc::new(MemStore::default()), files.clone());
    let owner = world::found(&engine, "r").owner;
    let o = Org { engine, owner, now: Cell::new(4 * DAY) };
    let (ada, bo) = (o.member("Ada", "person"), o.member("Bo", "person"));
    let repo = text(&o.ok("code.create", json!({ "name": "app" }))["id"]);
    for (place, who) in [("team:core", &ada), (&format!("repo:{repo}"), &ada), (&format!("repo:{repo}"), &bo)] {
        o.ok("access.give", json!({ "place": place, "to": { "member": who.member }, "level": "write" }));
    }
    let push = |who: &Actor, branch: &str, parents: &[objects::Oid], text: &str| {
        let p = world::Pushing { repo: &repo, branch, from: None, parents, files: &[("a", text)] };
        world::push(&o.engine, &files, "r", who, &p, o.now.get()).unwrap()
    };
    let main = push(&o.me(), "main", &[], "1");
    o.targets(|f| f["review_hours"] = json!(24));
    let t = o.ticket("Print", json!({}));
    push(&ada, "fix", &[main], "2");
    let input = json!({ "repo": repo, "branch": "fix", "title": "A fix", "description": "Why.", "closes": [t] });
    let p = o.at(&ada, "pulls.create", input).unwrap()["pull"]["id"].clone();
    o.at(&ada, "pulls.ask_review", json!({ "pull": p, "who": [{ "member": bo.member }] })).unwrap();
    let (pull, ticket) = (format!("pull:{p}"), format!("ticket:{t}"));
    let asked = "You were asked to review this pull request.";
    let long = "This pull request has waited for your review for longer than the team of its ticket wants.";
    o.hours(23);
    assert_eq!(o.told(&bo, &pull), [asked]);
    o.hours(1);
    assert_eq!(o.told(&bo, &pull), [long, asked]);
    // Bo cannot see the ticket, and only learns that there is one.
    assert!(o.told(&bo, &ticket).is_empty());
    assert_eq!(
        o.told(&o.me(), &ticket)[0],
        "The pull request of this ticket has waited on others for longer than the team wants."
    );
    assert!(!o.told(&ada, &pull).contains(&long.to_owned()), "it is not her turn");
    // Asking for changes makes it her turn.
    let head = o.at(&bo, "pulls.get", json!({ "pull": p })).unwrap()["pull"]["head"].clone();
    o.at(&bo, "pulls.request_changes", json!({ "pull": p, "head": head, "text": "No." })).unwrap();
    assert!(o.told(&bo, &pull).is_empty());
    assert!(!o.told(&o.me(), &ticket).iter().any(|w| w.contains("waited")));
}
