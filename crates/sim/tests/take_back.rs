//! Taking back what one agent did, in one step (FAC-36, QUAL-11).
#![allow(clippy::unwrap_used, clippy::panic)]

use kernel::store::MemStore;
use kernel::{Actor, Fault};
use serde_json::{Value, json};
use sim::lab::{Lab, REALM};
use sim::world;
use std::sync::Arc;

const HOUR: u64 = 3_600_000;

fn follow(l: &Lab) {
    while world::follow(&l.engine, REALM, l.now).unwrap() {}
}
fn change(l: &mut Lab, who: &Actor, n: u64, files: &[(&str, &str)], merge: bool) {
    let at = l.tip("main").unwrap();
    let head = l.push(who, &format!("pr-{n}"), &[at], files);
    if merge {
        l.ask(who, "pulls.merge", json!({ "pull": n, "head": head })).unwrap();
    }
    follow(l);
}
fn why(r: Result<Value, Fault>) -> String {
    match r.unwrap_err() {
        Fault::Refused(r) => r.message,
        other => panic!("{other:?}"),
    }
}

struct Story {
    l: Lab,
    boss: Actor,
    bot: Actor,
    since: u64,
}
impl Story {
    fn new() -> Self {
        let mut l = Lab::new(Arc::new(MemStore::default()));
        let boss = l.boss.clone();
        let bot = l.member("Bot", "agent", "write");
        l.ask(&boss, "access.create_team", json!({ "handle": "crew", "name": "Crew" })).unwrap();
        l.ask(&boss, "access.give", json!({ "place": "team:crew", "to": { "member": bot.member }, "level": "write" }))
            .unwrap();
        Story { l, boss, bot, since: 0 }
    }
    fn id(&mut self, who: &Actor, op: &str, input: Value) -> String {
        self.l.ask(who, op, input).unwrap()["id"].as_str().unwrap().to_owned()
    }
    fn made(&mut self, who: &Actor) -> Value {
        let i = json!({ "agent": self.bot.member, "since": self.since });
        self.l.ask(who, "fleet.made", i).unwrap()
    }
    fn take(&mut self, who: &Actor, things: &[String]) -> Result<Value, Fault> {
        let i = json!({ "agent": self.bot.member, "since": self.since, "things": things, "reason": "We do not sell in dollars." });
        self.l.ask(who, "fleet.take_back", i)
    }
}
fn find<'a>(made: &'a Value, about: &str) -> &'a Value {
    made["things"].as_array().unwrap().iter().find(|t| t["about"] == about).unwrap_or(&Value::Null)
}

#[test]
fn a_person_takes_back_in_one_step_what_an_agent_did_since_a_time() {
    let mut s = Story::new();
    let (boss, bot, ada) = (s.boss.clone(), s.bot.clone(), s.l.ada.clone());
    s.l.push(&boss, "main", &[], &[("a", "euro\n"), ("b", "one\n")]);
    change(&mut s.l, &bot, 1, &[("a", "euro\n"), ("b", "one\n"), ("old", "before\n")], true);
    let ticket = |t: &str| json!({ "team": "crew", "title": t, "description": "As we said.", "unrelated": true });
    let vegan = s.id(&boss, "tickets.create", ticket("A vegan cake"));
    let door = s.id(&boss, "tickets.create", ticket("Hours on the door"));
    let paper = |t: &str| json!({ "team": "crew", "title": t, "text": "It costs two euros.\n" });
    let prices = s.id(&boss, "documents.create", paper("Prices"));
    let shared = s.id(&boss, "documents.create", paper("Shared"));
    s.l.now += 48 * HOUR;
    s.since = s.l.now;

    // Two changes of the same line, one on which Ada built, and one that is open.
    change(&mut s.l, &bot, 2, &[("a", "dollar\n"), ("b", "one\n"), ("old", "before\n")], true);
    change(&mut s.l, &bot, 3, &[("a", "dollars\n"), ("b", "one\n"), ("old", "before\n")], true);
    change(&mut s.l, &bot, 4, &[("a", "dollars\n"), ("b", "two\n"), ("old", "before\n")], true);
    change(&mut s.l, &ada, 5, &[("a", "dollars\n"), ("b", "two and a half\n"), ("old", "before\n")], true);
    change(
        &mut s.l,
        &bot,
        6,
        &[("a", "dollars\n"), ("b", "two and a half\n"), ("old", "before\n"), ("c", "$\n")],
        false,
    );
    let bills = s.id(&bot, "tickets.create", ticket("Order dollar bills"));
    s.l.ask(&bot, "tickets.cancel", json!({ "ticket": vegan, "reason": "Not with dollars." })).unwrap();
    s.l.ask(&bot, "tickets.update", json!({ "ticket": door, "title": "Hours in American style" })).unwrap();
    let dollars = json!([{ "find": "two euros", "with": "2.20 dollars" }]);
    for d in [&prices, &shared] {
        s.l.ask(&bot, "documents.edit", json!({ "document": d, "replace": dollars })).unwrap();
    }
    s.l.ask(&boss, "documents.edit", json!({ "document": shared, "append": "Children pay half." })).unwrap();
    let notes = s.id(&bot, "documents.create", paper("Why dollars"));
    let fact = json!({ "place": "team:crew", "text": "Prices are in dollars." });
    let fact = s.id(&bot, "memory.save", fact);
    follow(&s.l);

    let x = s.made(&boss);
    let about = |kind: &str, id: &str| format!("{kind}:{id}");
    assert_eq!(x["things"].as_array().unwrap().len(), 11, "{x:#}");
    assert_eq!(find(&x, "pull:1"), &Value::Null, "that was before");
    assert_eq!((&find(&x, "pull:3")["with"], &find(&x, "pull:2")["with"]), (&Value::Null, &json!("pull:3")));
    let built = find(&x, "pull:4");
    assert!(built["cannot"].is_string() && built["built_on"] == json!(["pull:5"]), "{built}");
    assert!(find(&x, &about("document", &shared))["cannot"].as_str().unwrap().contains("Others wrote"));
    assert_eq!(find(&x, &about("ticket", &door))["how"], "go_back");
    // Ada may not write in the team, so she takes back nothing there.
    let hers = s.made(&ada);
    let may = |t: &&Value| t["cannot"].is_null() && !t["about"].as_str().unwrap().starts_with("pull:");
    assert_eq!(hers["things"].as_array().unwrap().iter().filter(may).count(), 0, "{hers:#}");

    // Nothing happens unless all of it can.
    let all: Vec<String> = ["pull:2", "pull:3", "pull:6"]
        .map(String::from)
        .into_iter()
        .chain([
            about("ticket", &bills),
            about("ticket", &vegan),
            about("ticket", &door),
            about("document", &prices),
            about("document", &notes),
            about("memory", &fact),
        ])
        .collect();
    assert!(why(s.take(&bot, &all)).contains("Only a person"));
    assert!(why(s.take(&boss, &["pull:2".into()])).contains("goes only together with pull:3"));
    let too_much = [&all[..], &["pull:4".into()]].concat();
    assert!(why(s.take(&boss, &too_much)).contains("Leave it out"));
    assert!(why(s.take(&boss, &["pull:1".into()])).contains("not there any more"));
    assert_eq!(s.made(&boss), x);

    let done = s.take(&boss, &all).unwrap();
    assert_eq!(done, json!({ "pulls": ["pull:7", "pull:8"], "done": 7 }));
    follow(&s.l);
    let l = &mut s.l;
    assert_eq!(l.ask(&boss, "pulls.get", json!({ "pull": 6 })).unwrap()["pull"]["state"], "closed");
    let category = |l: &mut Lab, t: &str| {
        l.ask(&boss, "tickets.get", json!({ "ticket": t })).unwrap()["ticket"]["category"].as_str().unwrap().to_owned()
    };
    assert_eq!(category(l, &bills), "cancelled");
    assert!(!["cancelled", "done"].contains(&category(l, &vegan).as_str()));
    let again = l.ask(&boss, "tickets.get", json!({ "ticket": door })).unwrap();
    let said = l.ask(&boss, "chat.read", json!({ "conversation": about("ticket", &door) })).unwrap();
    assert!(said.to_string().contains("We do not sell in dollars."), "{said:#}");
    assert_eq!((&again["ticket"]["title"], &again["reworded"]), (&json!("Hours on the door"), &Value::Null));
    let text = l.ask(&boss, "documents.get", json!({ "document": prices })).unwrap().to_string();
    assert!(text.contains("two euros") && !text.contains("2.20"), "{text}");

    // The two reverts go in one after the other, and then the line is as it was before the agent came.
    let x = s.made(&boss);
    assert_eq!(
        (&find(&x, "pull:2")["taken_by"], &find(&x, "pull:3")["taken_by"]),
        (&json!("pull:8"), &json!("pull:7"))
    );
    for n in [7, 8] {
        let head = s.l.ask(&boss, "pulls.get", json!({ "pull": n })).unwrap()["pull"]["head"].clone();
        s.l.ask(&boss, "pulls.merge", json!({ "pull": n, "head": head })).unwrap();
        follow(&s.l);
    }
    let repo = s.l.repo.clone();
    let a = s.l.ask(&boss, "code.file", json!({ "repo": repo, "at": "main", "path": "a" })).unwrap().to_string();
    assert!(a.contains("euro") && !a.contains("dollar"), "{a}");
    // What is left is what a person has to look at.
    let x = s.made(&boss);
    let left: Vec<_> = x["things"].as_array().unwrap().iter().map(|t| t["cannot"].is_string()).collect();
    assert_eq!(left, [true; 2], "{x:#}");
}

#[test]
fn what_others_wrote_stays_every_thing_says_why_and_a_finished_ticket_does_not_come_back() {
    let mut s = Story::new();
    let (boss, bot) = (s.boss.clone(), s.bot.clone());
    s.l.push(&boss, "main", &[], &[("a", "euro\n"), ("b", "one\n")]);
    let ticket = |t: &str| json!({ "team": "crew", "title": t, "unrelated": true });
    let (wrong, wanted) =
        (s.id(&bot, "tickets.create", ticket("Show dollars")), s.id(&boss, "tickets.create", ticket("Show the price")));
    let at = s.l.tip("main").unwrap();
    for (n, file, of) in [(1, ("a", "dollar\n"), vec![&wrong, &wanted]), (2, ("c", "$\n"), vec![])] {
        let b = ("b", "one\n");
        let files = if n == 1 { vec![file, b] } else { vec![("a", "euro\n"), b, file] };
        let head = s.l.push(&bot, &format!("pr-{n}"), &[at], &files);
        if !of.is_empty() {
            s.l.ask(&bot, "pulls.edit", json!({ "pull": n, "closes": of })).unwrap();
            s.l.ask(&bot, "pulls.merge", json!({ "pull": n, "head": head })).unwrap();
        }
        follow(&s.l);
    }
    let paper = |t: &str| json!({ "team": "crew", "title": t, "text": "Dollars.\n" });
    let (own, filled) = (s.id(&bot, "documents.create", paper("Own")), s.id(&bot, "documents.create", paper("Filled")));
    s.l.ask(&boss, "documents.edit", json!({ "document": filled, "append": "Opening hours." })).unwrap();
    follow(&s.l);

    let about = |kind: &str, id: &str| format!("{kind}:{id}");
    let x = s.made(&boss);
    assert!(find(&x, &about("document", &filled))["cannot"].as_str().unwrap().contains("Others wrote"), "{x:#}");
    assert!(find(&x, &about("document", &own))["cannot"].is_null());
    let done = find(&x, &about("ticket", &wrong));
    assert_eq!((&done["how"], &done["with"]), (&json!("cancel"), &json!("pull:1")));
    // What was wanted opens by itself once the change is gone.
    assert_eq!(find(&x, &about("ticket", &wanted)), &Value::Null);
    assert!(why(s.take(&boss, &[about("ticket", &wrong)])).contains("is done, by pull:1"));

    let all = ["pull:1".to_owned(), "pull:2".into(), about("ticket", &wrong), about("document", &own)];
    assert_eq!(s.take(&boss, &all).unwrap(), json!({ "pulls": ["pull:3"], "done": 3 }));
    follow(&s.l);
    let head = s.l.ask(&boss, "pulls.get", json!({ "pull": 3 })).unwrap()["pull"]["head"].clone();
    s.l.ask(&boss, "pulls.merge", json!({ "pull": 3, "head": head })).unwrap();
    follow(&s.l);
    let t = |s: &mut Story, id: &str| s.l.ask(&boss, "tickets.get", json!({ "ticket": id })).unwrap()["ticket"].clone();
    let gone = t(&mut s, &wrong);
    assert_eq!((&gone["category"], &gone["reason"]), (&json!("cancelled"), &json!("We do not sell in dollars.")));
    assert_eq!(t(&mut s, &wanted)["category"], "not_started");

    // Whoever opens the closed pull request or the document reads there why.
    for (op, which) in
        [("chat.read", json!({ "conversation": "pull:2" })), ("documents.get", json!({ "document": own }))]
    {
        let said = s.l.ask(&boss, op, which).unwrap().to_string();
        assert!(said.contains("We do not sell in dollars."), "{op}: {said}");
    }
}

#[test]
fn whoever_answers_for_an_agent_is_asked_once_about_all_that_is_taken_back_at_once() {
    let mut s = Story::new();
    let (boss, bot, ada) = (s.boss.clone(), s.bot.clone(), s.l.ada.clone());
    s.l.ask(&boss, "access.give", json!({ "place": "team:crew", "to": { "member": ada.member }, "level": "manage" }))
        .unwrap();
    s.l.push(&boss, "main", &[], &[("a", "1\n")]);
    let all = [("a", "1\n"), ("b", "2\n"), ("c", "3\n"), ("d", "4\n")];
    for n in 1..=3 {
        change(&mut s.l, &bot, n, &all[..=usize::try_from(n).unwrap()], true);
    }
    // The fourth is on the line that the third wrote, so the third goes only after it.
    change(&mut s.l, &bot, 4, &[all[0], all[1], all[2], ("d", "5\n")], true);
    s.take(&ada, &["pull:2".into(), "pull:3".into(), "pull:4".into()]).unwrap();
    // Another one for a reason of its own stays a question of its own.
    s.l.now += HOUR;
    s.take(&ada, &["pull:1".into()]).unwrap();
    follow(&s.l);

    let reviews = |s: &mut Story| {
        let all = s.l.ask(&boss, "home.show", json!({})).unwrap()["needs"].clone();
        all.as_array().unwrap().iter().filter(|n| n["kind"] == "review").cloned().collect::<Vec<_>>()
    };
    let asked = reviews(&mut s);
    assert_eq!(asked.len(), 4, "{asked:#?}");
    for n in 5..=8 {
        let p = s.l.ask(&boss, "pulls.get", json!({ "pull": n })).unwrap();
        assert_eq!(p["pull"]["versions"], 1, "nothing was pushed since it was opened");
    }
    let (together, alone): (Vec<_>, Vec<_>) = asked.iter().partition(|n| n["alike"].is_object());
    assert_eq!((together.len(), alone.len()), (3, 1), "{asked:#?}");
    for n in &together {
        assert_eq!(
            (&n["alike"]["key"], &n["said"]),
            (&together[0]["alike"]["key"], &json!("We do not sell in dollars."))
        );
        assert!(n["what"].as_str().unwrap().contains("take back 3 changes that your agent made"), "{n}");
        assert_eq!((&n["alike"]["maker"], &n["actions"][0]["op"]), (&json!(bot.member), &json!("pulls.approve")));
    }
    assert_eq!(alone[0]["actions"], json!([]), "what stands alone is looked at first");
    // Which of them goes only with another stands beside it.
    let after: Vec<_> = together.iter().map(|n| (&n["about"], &n["alike"]["after"])).collect();
    assert_eq!(after.iter().filter(|(_, a)| a.is_null()).count(), 2, "{after:?}");
    assert!(after.contains(&(&json!("pull:6"), &json!(["pull:5"]))), "{after:?}");

    let count = s.l.ask(&boss, "home.count", json!({})).unwrap();
    assert_eq!(count["needs"], 2, "three that are one decision, and one of its own");
    let away = s.l.ask(&boss, "home.away", json!({})).unwrap();
    assert_eq!(away["waits"]["lines"].as_array().unwrap().len(), 2, "{away:#}");

    // It was told once, and not three times.
    let told = s.l.ask(&boss, "inbox.list", json!({})).unwrap().to_string();
    assert_eq!(told.matches("take back 3 changes that your agent made").count(), 1, "{told}");
    assert_eq!(told.matches("take back what your agent made").count(), 1, "{told}");

    // Each can be answered by itself, and the others stay one question until only one is left.
    for left in [2, 0] {
        let first = reviews(&mut s).into_iter().find(|n| n["alike"].is_object()).unwrap()["actions"][0].clone();
        s.l.ask(&boss, first["op"].as_str().unwrap(), first["input"].clone()).unwrap();
        follow(&s.l);
        let now = reviews(&mut s);
        assert_eq!(now.iter().filter(|n| n["alike"].is_object()).count(), left, "{now:#?}");
    }
}
