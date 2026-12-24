//! Actions that wait for a person (FAC-9).
#![allow(clippy::unwrap_used, clippy::panic)]

use kernel::store::MemStore;
use kernel::{Actor, Fault, Refusal};
use serde_json::{Value, json};
use sim::lab::Lab;
use std::sync::Arc;

fn person(who: &Actor) -> Actor {
    Actor { in_person: true, ..who.clone() }
}
fn no(e: Result<Value, Fault>) -> Refusal {
    match e {
        Err(Fault::Refused(r)) => r,
        other => panic!("{other:?}"),
    }
}
struct Set {
    l: Lab,
    bot: Actor,
    ticket: String,
}
impl Set {
    fn new() -> Self {
        let mut l = Lab::new(Arc::new(MemStore::default()));
        let boss = l.boss.clone();
        let bot = l.member("Bot", "agent", "write");
        for (who, level) in [(&bot, "write"), (&l.ada.clone(), "write")] {
            let to = json!({ "place": "team:core", "to": { "member": who.member }, "level": level });
            l.ask(&boss, "access.give", to).unwrap();
        }
        let t = l.ask(&boss, "tickets.create", json!({ "team": "core", "title": "Old", "unrelated": true })).unwrap();
        Set { ticket: t["id"].as_str().unwrap().into(), bot: Actor { client: None, ..bot }, l }
    }
    fn needs(&mut self, place: &str, operations: &[&str]) {
        let i = json!({ "place": place, "operations": operations, "reason": "A title was lost once" });
        let boss = person(&self.l.boss);
        self.l.ask(&boss, "approvals.set_policy", i).unwrap();
    }
    fn rename(&mut self, who: &Actor, title: &str) -> Result<Value, Fault> {
        let i = json!({ "ticket": self.ticket, "title": title });
        self.l.ask(who, "tickets.update", i)
    }
    fn title(&mut self) -> String {
        let (boss, i) = (self.l.boss.clone(), json!({ "ticket": self.ticket }));
        self.l.ask(&boss, "tickets.get", i).unwrap()["ticket"]["title"].as_str().unwrap().into()
    }
    fn open(&mut self) -> Vec<Value> {
        let boss = self.l.boss.clone();
        self.l.ask(&boss, "approvals.list", json!({ "waiting": true })).unwrap()["items"].as_array().unwrap().clone()
    }
    fn answer(&mut self, who: &Actor, approval: &Value, option: u64) -> Result<Value, Fault> {
        let i = json!({ "decision": approval["decision"], "option": option, "comment": "Seen." });
        self.l.ask(who, "decisions.answer", i)
    }
}

#[test]
fn an_action_that_needs_approval_is_done_once_exactly_as_a_person_approved_it() {
    let mut s = Set::new();
    let (bot, boss, ada) = (s.bot.clone(), s.l.boss.clone(), s.l.ada.clone());
    s.rename(&bot, "Free").unwrap();
    s.needs("team:core", &["tickets.update"]);

    // Nothing happens but a question, which says what would happen and why it has to wait.
    let r = no(s.rename(&bot, "New"));
    assert!(
        r.message.contains("needs a person's approval") && r.message.contains("A title was lost once"),
        "{}",
        r.message
    );
    assert_eq!(s.title(), "Free");
    let all = s.open();
    let [a] = all.as_slice() else { panic!("{all:?}") };
    assert_eq!(
        (&a["input"]["title"], &a["by"]["member"], &a["title"]),
        (&json!("New"), &json!(bot.member), &json!("Edit ticket"))
    );
    let would = a["would"].as_array().unwrap();
    assert!(would.iter().any(|w| w["to"] == json!(format!("ticket:{}", s.ticket))), "{a}");
    assert_eq!(would.len(), a["happens"].as_array().unwrap().len());
    assert_eq!(a["behind"][0]["reason"], "A title was lost once");
    // The question names what it is about, and each thing once.
    let asked = s.l.ask(&person(&boss), "decisions.get", json!({ "decision": a["decision"] })).unwrap();
    assert_eq!(asked["decision"]["question"], "Edit ticket: “Free”?");
    assert_eq!(asked["decision"]["about"].as_array().unwrap().len(), 2, "{asked}");

    // Asking again asks nobody again.
    assert!(no(s.rename(&bot, "New")).message.contains("has not answered yet"));
    assert_eq!(s.open().len(), 1);
    // The agent, a member who does not manage the team, and a program of the owner cannot approve it.
    for who in [&person(&bot), &person(&ada), &Actor { in_person: false, ..boss.clone() }] {
        no(s.answer(who, a, 0));
    }
    no(s.rename(&bot, "New"));
    s.answer(&person(&boss), a, 0).unwrap();
    assert!(s.open().is_empty());

    // It covers this action of this agent, and nothing else.
    no(s.rename(&bot, "Newer"));
    let other = s.l.member("Other", "agent", "write");
    let to = json!({ "place": "team:core", "to": { "member": other.member }, "level": "write" });
    s.l.ask(&boss, "access.give", to).unwrap();
    no(s.rename(&other, "New"));
    s.rename(&bot, "New").unwrap();
    assert_eq!(s.title(), "New");
    // Once.
    s.rename(&boss, "Back").unwrap();
    assert!(no(s.rename(&bot, "New")).message.contains("needs a person's approval"));
}

#[test]
fn an_approval_lapses_when_what_it_is_about_changes_or_when_it_is_not_used() {
    let mut s = Set::new();
    let (bot, boss) = (s.bot.clone(), person(&s.l.boss));
    s.needs("org", &["tickets.*"]);
    no(s.rename(&bot, "New"));
    let a = s.open().remove(0);
    s.answer(&boss, &a, 0).unwrap();
    // Someone changes the ticket after the person looked at it.
    s.rename(&boss, "Changed").unwrap();
    no(s.rename(&bot, "New"));
    assert_eq!(s.title(), "Changed");
    let b = s.open().remove(0);
    assert_ne!(a["id"], b["id"]);
    // While people have not answered, too: the question about the ticket as it was goes away.
    s.rename(&boss, "Changed again").unwrap();
    no(s.rename(&bot, "New"));
    let open = s.open();
    assert_eq!(open.len(), 1);
    assert!(no(s.answer(&boss, &b, 0)).message.contains("no longer needed"));
    // An approval counts for a day.
    s.answer(&boss, &open[0], 0).unwrap();
    s.l.now += 24 * 3_600_000 + 1;
    no(s.rename(&bot, "New"));
    // No answer in a week is a no.
    s.l.now += 7 * 24 * 3_600_000 + 1;
    s.l.ring();
    assert!(s.open().is_empty());
    assert_eq!(s.title(), "Changed again");
}

#[test]
fn a_refusal_stands_and_only_the_question_that_was_asked_counts() {
    let mut s = Set::new();
    let (bot, boss) = (s.bot.clone(), person(&s.l.boss));
    s.needs("team:core", &["tickets.update"]);
    no(s.rename(&bot, "New"));
    let a = s.open().remove(0);
    // The agent asks something of its own in the same place, where yes means something else.
    let trick = json!({
        "conversation": format!("approval:{}", a["id"].as_str().unwrap()), "question": "Shall I leave it?", "needs_person": true,
        "options": [{ "label": "Leave it" }, { "label": "Do it" }], "ask": [boss.member],
    });
    let d = s.l.ask(&bot, "decisions.ask", trick).unwrap();
    s.l.ask(&boss, "decisions.answer", json!({ "decision": d["id"], "option": 0 })).unwrap();
    no(s.rename(&bot, "New"));
    s.answer(&boss, &a, 1).unwrap();
    let r = no(s.rename(&bot, "New"));
    assert!(r.message.contains("refused exactly this") && r.message.contains("Seen."), "{}", r.message);
    assert!(s.open().is_empty());
}

#[test]
fn a_person_on_screen_needs_no_approval_and_their_program_does() {
    let mut s = Set::new();
    let ada = s.l.ada.clone();
    s.needs("team:core", &["tickets.update"]);
    let on = |route: &str, client: Option<&str>| Actor {
        client: client.map(Into::into),
        ..Actor::member(&ada.member, route)
    };
    s.rename(&on("web", None), "By hand").unwrap();
    no(s.rename(&on("mcp", Some("Editor")), "By a program"));
    no(s.rename(&on("api", None), "By a script"));
    // A preview says so, and asks nobody.
    let before = s.open().len();
    let i = json!({ "ticket": s.ticket, "title": "Tried" });
    let preview = kernel::Request {
        actor: s.bot.clone(),
        op: "tickets.update".into(),
        input: i,
        key: None,
        expect: None,
        preview: true,
    };
    assert!(s.l.engine.run(sim::lab::REALM, preview, s.l.now).is_err());
    assert_eq!(s.open().len(), before);
}

#[test]
fn a_request_is_read_by_those_who_can_read_where_it_would_happen() {
    let mut s = Set::new();
    let (bot, boss, ben) = (s.bot.clone(), person(&s.l.boss), s.l.ben.clone());
    s.needs("org", &["tickets.update"]);
    s.l.ask(&boss, "access.change_team", json!({ "team": "core", "visibility": "private" })).unwrap();
    no(s.rename(&bot, "New"));
    let which = json!({ "approval": s.open()[0]["id"] });
    s.l.ask(&boss, "approvals.get", which.clone()).unwrap();
    no(s.l.ask(&ben, "approvals.get", which));
    assert_eq!(s.l.ask(&ben, "approvals.list", json!({})).unwrap()["items"], json!([]));
}
