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

#[test]
fn whoever_answers_for_an_agent_says_what_it_asks_first_and_answers_it() {
    let mut s = Set::new();
    let (bot, boss) = (s.bot.clone(), person(&s.l.boss));
    let (ada, ben) = (person(&s.l.ada), person(&s.l.ben));
    // Ada writes in the team and manages nothing. She answers for the agent.
    s.l.ask(&boss, "access.set_sponsor", json!({ "agent": bot.member, "sponsor": { "member": ada.member } })).unwrap();
    let new = |title: &str| json!({ "team": "core", "title": title, "unrelated": true });
    s.l.ask(&bot, "tickets.create", new("By itself")).unwrap();
    let set = |steps: &[&str]| json!({ "agent": bot.member, "operations": steps, "reason": "It added forty tickets in a day" });
    let stand = |s: &mut Set, who: &Actor, step: &str| {
        let all = s.l.ask(who, "approvals.of_agent", json!({ "agent": bot.member })).unwrap();
        let one = all["steps"].as_array().unwrap().iter().find(|x| x["name"] == step).unwrap().clone();
        (one["stand"].as_str().unwrap().to_owned(), one, all["can_change"].as_bool().unwrap())
    };
    assert_eq!((stand(&mut s, &ada, "step:ticket").0.as_str(), stand(&mut s, &ada, "step:ticket").2), ("alone", true));
    assert_eq!(
        (stand(&mut s, &ben, "step:delete").0.as_str(), stand(&mut s, &ben, "step:delete").2),
        ("cannot", false)
    );

    // Not the agent, not a program of hers, and not someone else.
    for who in [&person(&bot), &Actor { in_person: false, ..ada.clone() }, &ben] {
        no(s.l.ask(who, "approvals.set_for_agent", set(&["step:ticket"])));
    }
    no(s.l.ask(&ada, "approvals.set_for_agent", set(&["step:nonsense"])));
    s.l.ask(&ada, "approvals.set_for_agent", set(&["step:ticket"])).unwrap();
    let (now, one, _) = stand(&mut s, &ben, "step:ticket");
    assert_eq!((now.as_str(), &one["own"]), ("asks", &json!(true)));
    assert_eq!(one["behind"][0]["reason"], "It added forty tickets in a day");
    assert_eq!(
        (&one["behind"][0]["agreed_by"], &one["behind"][0]["can_change"][0]),
        (&json!(ada.member), &json!(ada.member))
    );

    // It holds for this agent, and not for others.
    let other = s.l.member("Other", "agent", "write");
    let to = json!({ "place": "team:core", "to": { "member": other.member }, "level": "write" });
    s.l.ask(&boss, "access.give", to).unwrap();
    s.l.ask(&other, "tickets.create", new("By another")).unwrap();
    let r = no(s.l.ask(&bot, "tickets.create", new("Asked for")));
    assert!(r.message.contains("needs a person's approval") && r.message.contains("forty tickets"), "{}", r.message);
    // What it does besides goes on.
    s.rename(&bot, "Still by itself").unwrap();

    // Ada is asked and can answer, without managing the team. Ben cannot.
    let a = s.open().remove(0);
    let asked = s.l.ask(&ada, "decisions.get", json!({ "decision": a["decision"] })).unwrap();
    assert_eq!(asked["can_answer"], true, "{asked}");
    no(s.answer(&ben, &a, 0));
    s.answer(&ada, &a, 0).unwrap();
    s.l.ask(&bot, "tickets.create", new("Asked for")).unwrap();
    no(s.l.ask(&bot, "tickets.create", new("Asked for again")));

    // A rule for the team besides needs someone who manages the team as well.
    s.needs("team:core", &["tickets.create"]);
    no(s.l.ask(&bot, "tickets.create", new("Both")));
    let both = s.open().into_iter().find(|a| a["input"]["title"] == "Both").unwrap();
    assert_eq!(both["rules"].as_array().unwrap().len(), 2, "{both}");
    no(s.answer(&ada, &both, 0));
    s.answer(&boss, &both, 0).unwrap();
    s.needs("team:core", &[]);

    // The agent can propose to be let go on by itself. She agrees, and can take that back.
    let input = json!({ "agent": bot.member, "operations": [] });
    let wish = json!({ "op": "approvals.set_for_agent", "input": input, "reason": "All forty were wanted" });
    let p = s.l.ask(&bot, "rules.propose", wish).unwrap();
    let agree = json!({ "proposal": p["id"], "version": 1 });
    no(s.l.ask(&person(&bot), "rules.agree", agree.clone()));
    no(s.l.ask(&ben, "rules.agree", agree.clone()));
    s.l.ask(&ada, "rules.agree", agree).unwrap();
    s.l.ask(&bot, "tickets.create", new("By itself again")).unwrap();
    assert_eq!(stand(&mut s, &ada, "step:ticket").0, "alone");

    // The rule ends with the agent.
    s.l.ask(&ada, "approvals.set_for_agent", set(&["step:ticket"])).unwrap();
    let listed = |s: &mut Set| {
        let all = s.l.ask(&boss, "rules.list", json!({})).unwrap();
        all["rules"].as_array().unwrap().iter().filter(|r| r["reads"]["title"] == "What Bot asks first").count()
    };
    assert_eq!(listed(&mut s), 1);
    s.l.ask(&boss, "access.remove_member", json!({ "member": bot.member })).unwrap();
    assert_eq!(listed(&mut s), 0);
}

#[test]
fn what_people_answered_speaks_for_letting_an_agent_decide_and_a_refusal_speaks_against_it() {
    let mut s = Set::new();
    let (bot, boss) = (s.bot.clone(), person(&s.l.boss));
    let input = json!({ "agent": bot.member, "operations": ["step:ticket"], "reason": "We get to know it." });
    s.l.ask(&boss, "approvals.set_for_agent", input).unwrap();
    let record = |s: &mut Set| {
        let all = s.l.ask(&boss, "approvals.of_agent", json!({ "agent": bot.member })).unwrap();
        all["steps"].as_array().unwrap().iter().find(|x| x["name"] == "step:ticket").unwrap()["record"].clone()
    };
    let ask = |s: &mut Set, n: u32, option: u64| {
        let new = json!({ "team": "core", "title": format!("Idea {n}"), "unrelated": true });
        no(s.l.ask(&bot, "tickets.create", new.clone()));
        let a = s.open().remove(0);
        s.answer(&boss, &a, option).unwrap();
        if option == 0 {
            s.l.ask(&bot, "tickets.create", new).unwrap();
        }
    };
    for n in 1..20 {
        ask(&mut s, n, 0);
    }
    let few = record(&mut s);
    assert_eq!((&few["approved"], &few["refused"], &few["propose"]), (&json!(19), &json!(0), &Value::Null));
    ask(&mut s, 20, 0);
    assert_eq!(record(&mut s)["propose"], "alone");
    for n in 21..23 {
        ask(&mut s, n, 1);
    }
    let mixed = record(&mut s);
    assert_eq!((&mixed["approved"], &mixed["refused"], &mixed["propose"]), (&json!(20), &json!(2), &Value::Null));
}

#[test]
fn an_agent_cannot_have_another_one_do_what_it_has_to_ask_for() {
    let mut s = Set::new();
    let (bot, boss) = (s.bot.clone(), person(&s.l.boss));
    let set = json!({ "agent": bot.member, "operations": ["step:ticket"], "reason": "Ask me" });
    s.l.ask(&boss, "approvals.set_for_agent", set).unwrap();
    let new = json!({ "team": "core", "title": "Through another", "unrelated": true });
    let helper = s.l.member("Helper", "agent", "write");
    let to = json!({ "place": "team:core", "to": { "member": helper.member }, "level": "write" });
    s.l.ask(&boss, "access.give", to).unwrap();
    let helps = Actor { helps: vec![bot.member.clone()], ..helper.clone() };
    assert!(no(s.l.ask(&helps, "tickets.create", new.clone())).message.contains("Ask me"));
    s.l.ask(&helper, "tickets.create", new).unwrap();
}

#[test]
fn whoever_answers_for_many_agents_sets_a_step_for_them_at_once_and_new_ones_begin_with_what_was_set() {
    let mut s = Set::new();
    let boss = person(&s.l.boss);
    let ada = person(&s.l.ada);
    let joins = |s: &mut Set, name: &str| {
        let a = s.l.member(name, "agent", "write");
        let to = json!({ "place": "team:core", "to": { "member": a.member }, "level": "write" });
        s.l.ask(&boss, "access.give", to).unwrap();
        a
    };
    let mut mine = Vec::new();
    for name in ["One", "Two", "Three"] {
        let a = joins(&mut s, name);
        let sponsor = json!({ "agent": a.member, "sponsor": { "member": ada.member } });
        s.l.ask(&boss, "access.set_sponsor", sponsor).unwrap();
        mine.push(a);
    }
    let [one, two, three] = [&mine[0], &mine[1], &mine[2]];
    let stand = |s: &mut Set, agent: &Actor, step: &str| {
        let all = s.l.ask(&ada, "approvals.of_agents", json!({})).unwrap();
        let of = all["agents"].as_array().unwrap().iter().find(|a| a["agent"] == *agent.member).unwrap().clone();
        let steps = of["steps"].as_array().unwrap();
        let stand = steps.iter().find(|x| x["name"] == step).map_or("cannot", |x| x["stand"].as_str().unwrap());
        (stand.to_owned(), of["can_change"].as_bool().unwrap())
    };
    assert_eq!(stand(&mut s, one, "step:ticket"), ("alone".into(), true));
    assert_eq!(stand(&mut s, one, "step:delete"), ("cannot".into(), true));
    let bot = s.bot.clone();
    assert!(!stand(&mut s, &bot, "step:ticket").1, "she does not answer for this one");

    // One of them asks before something else, which stays.
    let own = json!({ "agent": one.member, "operations": ["step:document"], "reason": "I read these" });
    s.l.ask(&ada, "approvals.set_for_agent", own).unwrap();
    let set = |ask: &[&Actor], alone: &[&Actor]| {
        let ids = |all: &[&Actor]| all.iter().map(|a| a.member.clone()).collect::<Vec<_>>();
        json!({ "step": "step:ticket", "ask": ids(ask), "alone": ids(alone), "reason": "Too many tickets" })
    };
    // All or nothing: not with one that she does not answer for, and not by an agent.
    no(s.l.ask(&ada, "approvals.set_for_agents", set(&[one, two, &bot], &[])));
    assert_eq!(stand(&mut s, one, "step:ticket").0, "alone");
    no(s.l.ask(&person(one), "approvals.set_for_agents", set(&[one], &[])));
    no(s.l.ask(&ada, "approvals.set_for_agents", set(&[one], &[one])));
    let done = s.l.ask(&ada, "approvals.set_for_agents", set(&[one, two], &[three])).unwrap();
    assert_eq!(done["changed"].as_array().unwrap().len(), 2, "three did it alone already: {done}");
    for (a, now) in [(one, "asks"), (two, "asks"), (three, "alone")] {
        assert_eq!(stand(&mut s, a, "step:ticket").0, now);
    }
    assert_eq!(stand(&mut s, one, "step:document").0, "asks");
    let new = |title: &str| json!({ "team": "core", "title": title, "unrelated": true });
    let refused = no(s.l.ask(two, "tickets.create", new("By two")));
    assert!(refused.message.contains("Too many tickets"), "{}", refused.message);
    s.l.ask(three, "tickets.create", new("By three")).unwrap();
    no(s.l.ask(&ada, "approvals.set_for_agents", set(&[one, two], &[three])));
    s.l.ask(&ada, "approvals.set_for_agents", set(&[], &[one, two])).unwrap();
    s.l.ask(two, "tickets.create", new("By two")).unwrap();
    assert_eq!(stand(&mut s, one, "step:document").0, "asks");

    // What new ones ask first is for whoever manages the organization.
    let begin = |ops: &[&str]| json!({ "operations": ops, "reason": "We get to know an agent first" });
    no(s.l.ask(&ada, "approvals.set_for_new", begin(&["step:ticket"])));
    no(s.l.ask(&boss, "approvals.set_for_new", begin(&[])));
    s.l.ask(&boss, "approvals.set_for_new", begin(&["step:ticket"])).unwrap();
    assert_eq!(stand(&mut s, two, "step:ticket").0, "alone", "those that are there do not change");
    let four = joins(&mut s, "Four");
    let refused = no(s.l.ask(&four, "tickets.create", new("By four")));
    assert!(refused.message.contains("get to know"), "{}", refused.message);
    let page = s.l.ask(&boss, "approvals.of_agent", json!({ "agent": four.member })).unwrap();
    let step = page["steps"].as_array().unwrap().iter().find(|x| x["name"] == "step:ticket").unwrap();
    assert_eq!((&step["own"], &step["behind"][0]["agreed_by"]), (&json!(true), &json!(boss.member)));
    // Whoever answers for it lets it go on, and then nothing holds the next one either.
    let mut free = set(&[], &[&four]);
    free["reason"] = json!("We know it now");
    s.l.ask(&boss, "approvals.set_for_agents", free).unwrap();
    s.l.ask(&four, "tickets.create", new("By four")).unwrap();
    s.l.ask(&boss, "approvals.set_for_new", begin(&[])).unwrap();
    let five = joins(&mut s, "Five");
    s.l.ask(&five, "tickets.create", new("By five")).unwrap();
}

#[test]
fn what_an_agent_could_do_counts_wherever_its_access_comes_from() {
    let mut s = Set::new();
    let boss = person(&s.l.boss);
    let agent = s.l.member("Six", "agent", "write");
    let of = |s: &mut Set| {
        let all = s.l.ask(&boss, "approvals.of_agents", json!({})).unwrap();
        all["agents"].as_array().unwrap().iter().find(|a| a["agent"] == *agent.member).unwrap()["steps"].clone()
    };
    let step = |all: &Value, name: &str| all.as_array().unwrap().iter().find(|x| x["name"] == name).cloned();
    assert_eq!(step(&of(&mut s), "step:ticket"), None, "it reads everywhere, and writes nowhere");

    // Through a team inside another one, which was let into a third.
    for team in ["outer", "inner"] {
        s.l.ask(&boss, "access.create_team", json!({ "name": team, "handle": team })).unwrap();
    }
    s.l.ask(&boss, "access.place_team", json!({ "team": "inner", "inside": "outer" })).unwrap();
    let to = json!({ "place": "team:core", "to": { "team": "outer" }, "level": "write" });
    s.l.ask(&boss, "access.give", to).unwrap();
    s.l.ask(&boss, "access.add_to_team", json!({ "team": "inner", "member": agent.member })).unwrap();
    s.needs("team:core", &["step:ticket"]);
    let ticket = step(&of(&mut s), "step:ticket").unwrap();
    assert_eq!((&ticket["stand"], &ticket["asks_in"]), (&json!("alone"), &json!(["team:core"])));
    assert_eq!(step(&of(&mut s), "step:access"), None);

    // Whoever manages the organization was given nothing at any place, and can do it in all of them.
    s.l.ask(&boss, "access.remove_from_team", json!({ "team": "inner", "member": agent.member })).unwrap();
    assert_eq!(step(&of(&mut s), "step:ticket"), None);
    s.l.ask(&boss, "access.set_role", json!({ "member": agent.member, "role": "admin" })).unwrap();
    let all = of(&mut s);
    assert_eq!(step(&all, "step:ticket").unwrap()["asks_in"], json!(["team:core"]));
    assert_eq!(step(&all, "step:access").unwrap()["stand"], "alone");
}
