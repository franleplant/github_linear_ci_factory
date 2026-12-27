//! Whose wish each piece of work serves, from end to end, with a model that says what each test
//! wants it to say (G17, NAV-15).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::talk::Minds;
use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault, View};
use serde_json::{Value, json};
use sim::script::Script;
use sim::world;
use std::cell::Cell;
use std::sync::Arc;
use workflows::vault::Vault;

struct Org {
    engine: Engine,
    script: Arc<Script>,
    now: Cell<u64>,
    owner: String,
}
impl Org {
    fn new() -> Self {
        let script = Arc::new(Script::default());
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let engine = engine.with(Vault::new(vec![[7; 32]]).unwrap()).with(Minds::new(script.clone()));
        let owner = world::found(&engine, "r").owner;
        let o = Org { engine, script, now: Cell::new(1_000_000), owner };
        let model = json!({ "name": "big", "context": 100_000, "output": 4000, "costs": { "input": 1, "output": 5 } });
        let input = json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model] });
        o.boss("providers.connect", input);
        let tools = "tools = ['tickets.*']\nmay = { write = ['team:core'] }";
        o.boss("agents.save", json!({ "text": format!("name = 'Maker'\ninstructions = 'Make.'\n{tools}") }));
        o.boss(
            "agents.save",
            json!({ "text": format!("name = 'Lead'\ninstructions = 'Lead.'\nhelpers = ['Maker']\n{tools}") }),
        );
        o
    }
    fn try_as(&self, who: &str, op: &str, input: Value) -> Result<Value, String> {
        self.now.set(self.now.get() + 1);
        match world::ask(&self.engine, "r", &Actor::member(who, "web"), op, input, None, self.now.get()) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r.message),
            Err(other) => panic!("{op}: {other:?}"),
        }
    }
    fn ask(&self, who: &str, op: &str, input: Value) -> Value {
        self.try_as(who, op, input.clone()).unwrap_or_else(|e| panic!("{op} {input}: {e}"))
    }
    fn boss(&self, op: &str, input: Value) -> Value {
        self.ask(&self.owner, op, input)
    }
    fn member(&self, name: &str, kind: &str) -> String {
        let id = id(&self.boss("access.add_member", json!({ "name": name, "kind": kind })));
        self.boss("access.add_to_team", json!({ "team": "core", "member": id }));
        id
    }
    fn ticket(&self, who: &str, title: &str, more: Value) -> String {
        let mut input = json!({ "team": "core", "title": title });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        format!("ticket:{}", id(&self.ask(who, "tickets.create", input)))
    }
    fn claim(&self, who: &str, ticket: &str) {
        self.ask(who, "tickets.claim", json!({ "ticket": ticket.strip_prefix("ticket:").unwrap() }));
    }
    fn settle(&self) {
        let (e, now) = (&self.engine, self.now.get());
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, now).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", now).unwrap())
        {}
    }
    fn wish(&self, who: &str, of: &str) -> Value {
        self.ask(who, "wish.show", json!({ "of": of }))
    }
    /// What is astray, and why.
    fn astray(&self, who: &str) -> Vec<(String, String)> {
        let all = self.ask(who, "wish.astray", json!({}));
        let one = |a: &Value| (text(&a["about"]), text(&a["trouble"]));
        all["items"].as_array().unwrap().iter().map(one).collect()
    }
}
fn id(v: &Value) -> String {
    text(&v["id"])
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}
fn steps(w: &Value, part: &str) -> Vec<String> {
    w["steps"].as_array().unwrap().iter().map(|s| text(&s[part])).collect()
}
fn done() -> Vec<(&'static str, Value)> {
    vec![("finish", json!({ "outcome": "done", "summary": "Done.", "produced": [] }))]
}

#[test]
fn work_leads_back_through_every_agent_to_the_words_of_a_person() {
    let o = Org::new();
    let ana = o.member("Ana", "person");
    let goal =
        id(&o.boss("projects.create", json!({ "name": "Harbor", "goal": "Ships find the way.", "teams": ["core"] })));
    let t = o.ticket(&ana, "Light the lamp", json!({ "project": goal }));
    let make = json!({ "operation": "tickets.create", "input": { "team": "core", "title": "Buy oil" } });
    o.script.says(vec![
        vec![("helper", json!({ "agent": "Maker", "task": "Find out what the lamp burns, and note it down." }))],
        vec![("use", make)],
        done(),
        done(),
    ]);
    o.ask(&ana, "agents.assign", json!({ "agent": "Lead", "task": "Get the lamp lit by Friday.", "about": t }));
    o.settle();
    let all = o.boss("tickets.list", json!({ "team": "core" }));
    let oil = all["items"].as_array().unwrap().iter().find(|t| t["title"] == "Buy oil").expect("made by the helper");
    let w = o.wish(&ana, &format!("ticket:{}", id(oil)));
    assert_eq!((&w["end"], &w["accountable"]), (&json!("person"), &json!({ "member": ana })), "{w}");
    // Each step has what was asked for there, so that a change on the way shows.
    let words = steps(&w, "words");
    assert!(words[0].starts_with("Get the lamp lit by Friday."), "{words:?}");
    assert!(words[1].starts_with("Find out what the lamp burns"), "{words:?}");
    assert_eq!(steps(&w, "title"), ["Lead: Get the lamp lit by Friday.", "Maker", "Buy oil"]);
    // And the ticket and the goal it is all for.
    let serves: Vec<String> = w["serves"].as_array().unwrap().iter().map(|s| text(&s["about"])).collect();
    assert_eq!(serves, [t, format!("project:{goal}")]);
}

/// A bug told in a message becomes a ticket in the run, and the agent holds it. That is one piece of
/// work, also when the run then asks something.
#[test]
fn a_ticket_that_a_run_made_and_its_agent_holds_is_one_line_with_the_run() {
    let o = Org::new();
    let ana = o.member("Ana", "person");
    let make = json!({ "operation": "tickets.create", "input": { "team": "core", "title": "Buy oil" } });
    let options = json!([{ "label": "Lamp oil", "consequence": "It burns longer." }, { "label": "Olive oil", "consequence": "It smells better." }]);
    let ask = json!({ "question": "Which oil?", "options": options, "recommended": 0 });
    o.script.says(vec![vec![("use", make)], vec![("ask", ask)], done()]);
    o.ask(&ana, "agents.assign", json!({ "agent": "Maker", "task": "Get oil.", "place": "team:core" }));
    o.settle();
    let oil = o.boss("tickets.list", json!({ "team": "core" }))["items"][0].clone();
    let made = o.boss("tickets.get", json!({ "ticket": oil["id"] }));
    let maker = text(&made["ticket"]["created_by"]["member"]);
    o.boss("access.add_to_team", json!({ "team": "core", "member": maker }));
    o.claim(&maker, &format!("ticket:{}", id(&oil)));
    let all = o.boss("home.agents", json!({}));
    let work = all["agents"][0]["work"].as_array().unwrap();
    assert_eq!(work.len(), 1, "{all}");
    assert_eq!((text(&work[0]["about"]), &work[0]["stuck"]), (format!("ticket:{}", id(&oil)), &json!(true)));
    assert!(work[0]["asked"].is_string(), "{all}");
}

#[test]
fn a_run_of_a_workflow_leads_to_whoever_answers_for_it() {
    let o = Org::new();
    let text = "name = 'Tidy'\n[[on]]\nschedule = '0 9 * * *'\n[[on]]\nby_hand = true\n[[steps]]\nid = 'look'\n[steps.agent]\nagent = 'Maker'\ntask = 'Tidy up.'\n";
    let w = o.boss("workflows.save", json!({ "place": "team:core", "text": text }));
    o.boss("workflows.turn_on", json!({ "workflow": w["id"] }));
    let out = o.member("Out", "agent");
    let run = o.ask(&out, "workflows.start", json!({ "workflow": w["id"] }));
    let w = o.wish(&o.owner, &format!("run:{}", id(&run)));
    assert_eq!((&w["end"], &w["accountable"]), (&json!("workflow"), &json!({ "member": o.owner })), "{w}");
}

/// Only this, so that the runs stay where they are.
fn kernel_puts_again(o: &Org) -> bool {
    (o.engine.registry().workers["put_again"])(&o.engine, "r", 10).unwrap()
}
#[test]
fn what_an_agent_from_outside_gives_out_ends_at_it_and_is_marked() {
    let o = Org::new();
    let out = o.member("Out", "agent");
    let give = |about: &str| {
        let input = json!({ "agent": "Maker", "task": "Go.", "about": about, "place": "team:core" });
        format!("run:{}", id(&o.ask(&out, "agents.assign", input)))
    };
    let own = o.ticket(&out, "Paint it red", json!({}));
    for about in ["", &own] {
        let run = give(about);
        let w = o.wish(&o.owner, &run);
        assert_eq!((&w["end"], &w["accountable"]), (&json!("agent"), &json!({ "member": o.owner })), "{w}");
        assert_eq!((&w["trouble"], &w["steps"][0]["by"]["member"]), (&json!("unasked"), &json!(out)), "{w}");
        assert!(o.astray(&o.owner).contains(&(run, "unasked".into())));
    }
    // Whoever answers for the agent is told of the runs, also while a new index is not complete yet.
    let ana = o.member("Ana", "person");
    let runs = |who: &str| {
        let all = o.ask(who, "wish.astray", json!({ "mine": true }));
        let about = all["items"].as_array().unwrap().iter().map(|a| text(&a["about"]));
        about.filter(|a| a.starts_with("run:")).collect::<Vec<_>>()
    };
    let is_ready = |v: &View| v.is_put_again(workflows::model::BY_OWNER);
    let is_ready = || o.engine.look("r", Actor::nobody("test"), 10, is_ready).unwrap().0;
    assert_eq!((is_ready(), runs(&o.owner).len(), runs(&ana).len()), (false, 2, 0));
    let going = runs(&o.owner);
    while kernel_puts_again(&o) {}
    assert!(is_ready());
    assert_eq!((runs(&o.owner), runs(&ana).len()), (going, 0));
    // For something that a person asked for, it is their wish.
    let w = o.wish(&o.owner, &give(&o.ticket(&o.owner, "Paint it", json!({}))));
    assert_eq!((&w["end"], &w["trouble"]), (&json!("person"), &Value::Null), "{w}");
}

#[test]
fn a_run_leads_to_whoever_answered_when_it_started_also_after_someone_took_over() {
    let o = Org::new();
    let ana = o.member("Ana", "person");
    o.boss("access.give", json!({ "place": "team:core", "to": { "member": ana }, "level": "manage" }));
    let text = "name = 'Tidy'\n[[on]]\nby_hand = true\n[[steps]]\nid = 'look'\n[steps.agent]\nagent = 'Maker'\ntask = 'Tidy up.'\n";
    let w = o.boss("workflows.save", json!({ "place": "team:core", "text": text }));
    o.boss("workflows.turn_on", json!({ "workflow": w["id"] }));
    let out = o.member("Out", "agent");
    let run = format!("run:{}", id(&o.ask(&out, "workflows.start", json!({ "workflow": w["id"] }))));
    let said = |now: Value| {
        let w = o.wish(&ana, &run);
        assert_eq!((&w["end"], &w["accountable"]), (&json!("workflow"), &json!({ "member": o.owner })), "{w}");
        assert_eq!(w["accountable_now"], now, "{w}");
    };
    said(Value::Null);
    o.ask(&ana, "workflows.take_over", json!({ "workflow": w["id"] }));
    said(json!({ "member": ana }));
}

#[test]
fn work_that_nobody_asked_for_is_marked_until_a_person_wants_it() {
    let o = Org::new();
    let (out, ana) = (o.member("Out", "agent"), o.member("Ana", "person"));
    let asked = o.ticket(&ana, "Paint it", json!({}));
    let own = o.ticket(&out, "Rewrite everything", json!({}));
    o.claim(&out, &asked);
    o.claim(&out, &own);
    assert_eq!(o.astray(&ana), [(own.clone(), "unasked".into())]);
    assert_eq!(o.wish(&ana, &own)["end"], "agent");

    // Its sponsor is asked on Now. Ana does not answer for it.
    let needs = |who: &str| o.ask(who, "home.show", json!({}))["needs"].as_array().unwrap().clone();
    let first = needs(&o.owner).into_iter().find(|n| n["about"] == json!(own)).expect("on Now");
    assert_eq!(first["what"], "Nobody asked for this work.");
    assert!(needs(&ana).iter().all(|n| n["about"] != json!(own)));

    // An agent cannot wish for its own work, and a person can.
    assert!(o.try_as(&out, "wish.want", json!({ "of": own })).unwrap_err().starts_with("Only a person"));
    let press = &first["actions"][0];
    let w = o.boss(press["op"].as_str().unwrap(), press["input"].clone());
    assert_eq!((&w["end"], &w["steps"][0]["by"]["member"]), (&json!("person"), &json!(o.owner)), "{w}");
    assert!(o.astray(&ana).is_empty());
    assert!(needs(&o.owner).iter().all(|n| n["about"] != json!(own)));
}

#[test]
fn work_whose_wish_changed_or_ended_is_listed() {
    let o = Org::new();
    let (out, ana) = (o.member("Out", "agent"), o.member("Ana", "person"));
    let goal = id(&o.boss("projects.create", json!({ "name": "Harbor", "goal": "Ships.", "teams": ["core"] })));
    let t = o.ticket(&ana, "Paint it red", json!({ "project": goal }));
    let edit = |who: &str, title: &str| {
        o.ask(who, "tickets.update", json!({ "ticket": t.strip_prefix("ticket:"), "title": title }))
    };
    // What it said before anyone began does not count, and neither does what the holder wrote.
    edit(&ana, "Paint it blue");
    o.claim(&out, &t);
    edit(&out, "Paint it blue, twice");
    assert!(o.astray(&ana).is_empty(), "{:?}", o.astray(&ana));
    edit(&ana, "Paint it green");
    assert_eq!(o.astray(&ana), [(t.clone(), "changed".into())]);
    o.ask(&ana, "wish.want", json!({ "of": t }));
    assert!(o.astray(&ana).is_empty());
    // The goal ends, and the work does not.
    o.boss("projects.edit", json!({ "project": goal, "state": "cancelled" }));
    assert_eq!(o.astray(&ana), [(t.clone(), "over".into())]);
    let w = o.wish(&ana, &t);
    assert_eq!(w["because"], json!(format!("project:{goal}")));
    assert_eq!(w["serves"][0]["over"], true);
}

#[test]
fn work_whose_goal_changed_is_listed_until_it_has_caught_up() {
    let o = Org::new();
    let (out, ana) = (o.member("Out", "agent"), o.member("Ana", "person"));
    let goal = id(&o.boss("projects.create", json!({ "name": "Harbor", "goal": "Ships.", "teams": ["core"] })));
    let t = o.ticket(&ana, "Paint it red", json!({ "project": goal }));
    o.boss("projects.edit", json!({ "project": goal, "goal": "Big ships." }));
    o.claim(&out, &t);
    assert!(o.astray(&ana).is_empty(), "it changed before the work began: {:?}", o.astray(&ana));
    o.boss("projects.edit", json!({ "project": goal, "goal": "Small ships." }));
    assert_eq!(o.astray(&ana), [(t.clone(), "changed".into())]);
    assert_eq!(o.wish(&ana, &t)["because"], json!(format!("project:{goal}")));
    // What someone else says there does not show that the agent knows.
    let say = |who: &str| o.ask(who, "chat.post", json!({ "conversation": t, "text": "For small ships, then." }));
    say(&ana);
    assert_eq!(o.astray(&ana).len(), 1);
    say(&out);
    assert!(o.astray(&ana).is_empty(), "{:?}", o.astray(&ana));
    // Once a pull request came of it, the work is listed once and not twice.
    let repo = id(&o.boss("code.create", json!({ "name": "harbor" })));
    let edit = |who: &str, text: &str, more: Value| {
        let mut input =
            json!({ "repo": repo, "message": text, "changes": [{ "do": "add", "path": text, "text": text }] });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        o.ask(who, "code.edit", input)["commit"].clone()
    };
    let main = edit(&o.owner, "one", json!({}));
    o.boss("access.give", json!({ "to": { "member": out }, "place": format!("repo:{repo}"), "level": "write" }));
    edit(&out, "two", json!({ "from": main, "new_branch": "red" }));
    let closes = [t.strip_prefix("ticket:")];
    let pull =
        json!({ "repo": repo, "branch": "red", "title": "Red", "description": "Red.", "closes": closes, "unsure": {} });
    let pull = format!("pull:{}", o.ask(&out, "pulls.create", pull)["pull"]["id"]);
    assert_eq!(o.wish(&ana, &pull)["steps"][0]["about"], json!(t), "{}", o.wish(&ana, &pull));
    o.boss("projects.edit", json!({ "project": goal, "goal": "No ships." }));
    assert_eq!(o.astray(&ana), [(pull, "changed".into())]);
}

#[test]
fn a_part_that_someone_cannot_read_is_said_and_not_shown() {
    let o = Org::new();
    let (out, ana) = (o.member("Out", "agent"), o.member("Ana", "person"));
    o.boss("access.create_team", json!({ "handle": "secret", "name": "Secret" }));
    o.boss("access.change_team", json!({ "team": "secret", "visibility": "private" }));
    o.boss("access.add_to_team", json!({ "team": "secret", "member": out }));
    let input = json!({ "team": "secret", "title": "Buy the island", "description": "Quietly." });
    let hidden = id(&o.boss("tickets.create", input));
    let part = o.ticket(&out, "Measure the pier", json!({ "parent": hidden }));
    o.claim(&out, &part);
    let w = o.wish(&ana, &part);
    assert_eq!((&w["end"], &w["accountable"]), (&json!("hidden"), &json!({ "member": o.owner })), "{w}");
    assert_eq!(w["steps"][0], json!({ "title": "", "what": "You cannot read this part." }));
    assert!(!w.to_string().contains("island") && !w.to_string().contains("Quietly"));
    // It is not said to be nobody's wish either.
    assert!(o.astray(&ana).is_empty());
    assert_eq!(o.wish(&o.owner, &part)["end"], "person");
}

/// A workflow asks the same about two tickets. Each is a question of its own, with what the agent found
/// for it, because a yes to one is no yes to the other.
#[test]
fn what_a_workflow_asks_about_two_things_is_answered_one_by_one_with_what_was_found() {
    let o = Org::new();
    let text = "name = 'Refunds'\non = [{ event = 'ticket.labelled', when = \"'refund' in event.about.new_labels\" }]\nmay = { write = ['team:core'] }\n\
        [[steps]]\nid = 'look'\nname = 'Find what was paid'\nagent = { agent = 'Maker', task = 'Look at {{ event.subject }}.' }\n\
        [[steps]]\nid = 'sure'\nname = 'Someone agrees'\nask = { question = 'Pay this back?', options = ['Pay', 'Keep'] }\n\
        [[steps]]\nid = 'pay'\nname = 'Pay'\nact = { op = 'tickets.create', input = { team = 'core', title = 'Pay for {{ event.subject }}' } }\n";
    let checked = |text: &str| {
        let c = o.boss("workflows.check", json!({ "place": "team:core", "text": text }));
        assert_eq!(c["problems"], json!([]), "{c}");
        c["notes"].as_array().unwrap().iter().map(self::text).collect::<Vec<_>>()
    };
    let when = |w: &str| text.replace("name = 'Pay'\n", &format!("name = 'Pay'\nwhen = \"{w}\"\n"));
    assert_eq!(
        checked(text),
        ["Pay goes on whatever the answer to Someone agrees is. Say under which answer it runs."]
    );
    assert!(
        checked(&when("steps.sure.output.answer == 'Yes'"))[0]
            .contains("waits for the answer Yes, which nobody can give")
    );
    assert!(checked(&when("steps.sure.output == 'Pay'"))[0].starts_with("Pay never runs"));
    let right = when("steps.sure.output.answer == 'Pay'");
    assert!(checked(&right).is_empty());

    let w = o.boss("workflows.save", json!({ "place": "team:core", "text": right }));
    o.boss("workflows.turn_on", json!({ "workflow": w["id"] }));
    let found = ["Paid 30 euros on May 2.", "Paid 900 euros, and got it back already."];
    let says = |s: &str| vec![("finish", json!({ "outcome": "done", "summary": s, "produced": [] }))];
    let tickets = [0, 1].map(|n| {
        o.script.says(vec![says(found[n])]);
        let t = o.ticket(&o.owner, ["A cup broke", "A lamp broke"][n], json!({ "labels": ["refund"] }));
        o.settle();
        t
    });
    let needs = || {
        let all = o.boss("home.show", json!({}))["needs"].as_array().unwrap().clone();
        all.into_iter().filter(|n| n["title"] == "Pay this back?").collect::<Vec<_>>()
    };
    let asked = needs();
    let about: Vec<_> = asked.iter().map(|n| (self::text(&n["for"]["ticket"]), self::text(&n["said"]))).collect();
    let mut want: Vec<_> = tickets.iter().cloned().zip(found.map(str::to_owned)).collect();
    let mut have = about.clone();
    want.sort();
    have.sort();
    assert_eq!(have, want);
    assert!(asked.iter().all(|n| n.get("same").is_none() && n["said_by"]["member"].is_string()), "{asked:?}");
    // They can be looked through together, and a run waits for each.
    assert_eq!(asked[0]["alike"], asked[1]["alike"]);
    assert_eq!(asked[0]["alike"]["workflow"], format!("workflow:{}", self::text(&w["id"])));
    assert!(asked.iter().all(|n| n["work"] == 1), "{asked:?}");
    let ids: Vec<String> = asked.iter().map(|n| self::text(&n["about"]).replace("decision:", "")).collect();
    let both = o.try_as(&o.owner, "decisions.answer_together", json!({ "decisions": ids, "option": 0 }));
    assert!(both.unwrap_err().contains("Answer each by itself"));
    // A no goes no further, and a yes goes on for its own ticket only.
    let of = |ticket: &str| ids[about.iter().position(|(t, _)| t == ticket).unwrap()].clone();
    o.boss("decisions.answer", json!({ "decision": of(&tickets[1]), "option": 1 }));
    o.boss("decisions.answer", json!({ "decision": of(&tickets[0]), "option": 0 }));
    o.settle();
    let all = o.boss("tickets.list", json!({ "team": "core" }));
    let paid: Vec<_> = all["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| self::text(&t["title"]))
        .filter(|t| t.starts_with("Pay for"))
        .collect();
    assert_eq!(paid, [format!("Pay for {}", tickets[0])]);
}
