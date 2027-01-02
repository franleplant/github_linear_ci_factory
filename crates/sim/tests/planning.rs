//! Plans: views, the graph of work, cycles, projects, larger goals, progress and forecasts.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::world;
use std::cell::Cell;
use std::sync::Arc;

const DAY: u64 = 86_400_000;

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
/// Whoever it is, there with their own sign-in.
fn here(who: &Actor) -> Actor {
    Actor { in_person: true, ..who.clone() }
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
    /// With their own sign-in, and not a program that acts for them.
    fn me(&self) -> Actor {
        here(&Actor::member(&self.owner, "web"))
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
    /// Rings the bells that are due, and tells whoever has to hear of what happened.
    fn advance(&self) {
        while self.engine.ring("r", "tickets.late", self.now.get()).unwrap() {}
        while world::follow(&self.engine, "r", self.now.get()).unwrap() {}
    }
    fn finish(&self, id: &str) {
        self.ok("tickets.finish", json!({ "ticket": id, "anyway": "It is done" }));
    }
    fn waits(&self, a: &str, b: &str) {
        self.ok("tickets.link", json!({ "ticket": a, "kind": "blocked_by", "other": b }));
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
fn ids(v: &Value) -> Vec<String> {
    list(v).iter().map(|t| text(&t["id"])).collect()
}

#[test]
fn a_view_filters_groups_and_sorts_and_is_there_again_later() {
    let o = Org::new();
    let a = o.ticket("Later", json!({ "priority": 3, "labels": ["ui"] }));
    let b = o.ticket("Now", json!({ "priority": 0, "labels": ["ui", "api"], "estimate": 5 }));
    let c = o.ticket("Closed", json!({}));
    o.finish(&c);

    let look = json!({ "teams": ["core"], "group": "label" });
    let shown = o.ok("views.show", json!({ "look": look }));
    let groups: Vec<_> = list(&shown["groups"]).iter().map(|g| (g["key"].clone(), ids(&g["tickets"]))).collect();
    assert_eq!(groups, [(json!("api"), vec![b.clone()]), (json!("ui"), vec![b.clone(), a.clone()])]);

    // A board has a column for every open status, also an empty one, and for what was done lately.
    let look = json!({ "teams": ["core"], "group": "status", "layout": "board", "closed_days": 7 });
    let id = text(&o.ok("views.save", json!({ "name": "Board", "share_with": "core", "look": look }))["id"]);
    let shown = o.ok("views.show", json!({ "view": id }));
    let keys: Vec<_> = list(&shown["groups"]).iter().map(|g| text(&g["key"])).collect();
    assert_eq!(keys, ["backlog", "not_started", "in_progress", "in_review", "done"]);
    assert_eq!(ids(&shown["groups"][4]["tickets"]), [c]);

    // A shared one is there for the team, a private one for nobody else.
    let mine = text(&o.ok("views.save", json!({ "name": "Mine", "look": {} }))["id"]);
    let bo = o.person("Bo");
    let seen = o.at(&bo, "views.list", json!({})).unwrap();
    assert_eq!(ids(&seen), std::slice::from_ref(&id));
    assert!(o.at(&bo, "views.get", json!({ "view": mine })).is_err());
    o.ok("views.pin", json!({ "view": mine, "pinned": true }));
    assert_eq!(ids(&o.ok("views.list", json!({}))), [mine.clone(), id.clone()]);
    o.ok("views.remove", json!({ "view": id }));
    assert_eq!(ids(&o.ok("views.list", json!({}))), [mine]);
}

#[test]
fn the_graph_shows_the_longest_chain_and_what_each_ticket_unblocks() {
    let o = Org::new();
    let [a, b, c, d, e] = ["A", "B", "C", "D", "E"].map(|t| o.ticket(t, json!({})));
    o.waits(&b, &a);
    o.waits(&c, &b);
    o.waits(&d, &a);
    o.waits(&d, &e);
    let g = o.ok("views.graph", json!({ "look": { "teams": ["core"] } }));
    assert_eq!((&g["chain"], &g["length"]), (&json!([a, b, c]), &json!(3)));
    let node = |id: &str| list(&g["nodes"]).iter().find(|n| n["ticket"]["id"] == id).unwrap().clone();
    // D waits on something else too, so finishing A alone does not make it ready.
    assert_eq!(node(&a)["unblocks"], json!([b]));
    assert_eq!(list(&node(&d)["waits_on"]).len(), 2);
    // What is not shown still counts: E holds D up, so finishing A does not free it.
    for t in [&a, &d] {
        o.ok("tickets.update", json!({ "ticket": t, "labels": ["shown"] }));
    }
    let part = o.ok("views.graph", json!({ "look": { "teams": ["core"], "filter": { "labels": ["shown"] } } }));
    let nodes = list(&part["nodes"]);
    assert_eq!(nodes.len(), 2);
    assert!(nodes.iter().all(|n| n["unblocks"] == json!([])), "{part}");
    assert!(nodes.iter().any(|n| n["elsewhere"] == json!(1)));
    // An estimate outweighs a longer row of small things.
    o.ok("tickets.update", json!({ "ticket": e, "estimate": 8 }));
    let g = o.ok("views.graph", json!({ "look": { "teams": ["core"] } }));
    assert_eq!((&g["chain"], &g["length"]), (&json!([e, d]), &json!(9)));
}

#[test]
fn unfinished_work_goes_on_to_the_next_cycle() {
    let o = Org::new();
    o.now.set(1000 * DAY); // 1972-09-27
    let ring = || (0..).take_while(|_| o.engine.ring("r", "tickets.cycle", o.now.get()).unwrap()).count();
    let plan = json!({ "first_day": "1972-09-25", "weeks": 1, "capacity": 5 });
    o.flow(|f| f["cycles"] = plan.clone());
    for capacity in [6, 7, 8] {
        o.flow(|f| f["cycles"]["capacity"] = json!(capacity));
    }
    let cycles = o.ok("cycles.list", json!({ "team": "core" }));
    let starts: Vec<_> = list(&cycles).iter().rev().map(|c| text(&c["start"])).collect();
    assert_eq!(starts, ["1972-09-25", "1972-10-02", "1972-10-09", "1972-10-16"]);
    assert_eq!(cycles[3]["is_current"], json!(true));

    let (a, b) =
        (o.ticket("Done in time", json!({ "cycle": "core-1" })), o.ticket("Not", json!({ "cycle": "core-1" })));
    o.finish(&a);
    let current = o.ok("views.show", json!({ "look": { "teams": ["core"], "filter": { "cycle": "current" } } }));
    assert_eq!(ids(&current["groups"][0]["tickets"]), std::slice::from_ref(&b));

    // On the last day nothing happens, and the day after it does, once.
    o.now.set(1004 * DAY + 5);
    ring();
    assert_eq!(o.get(&b)["cycle"], json!("core-1"));
    o.now.set(1005 * DAY);
    // Each change of the plan had set a bell of its own. Only one of them sets the next.
    assert_eq!(ring(), 4);
    assert_eq!((o.get(&a)["cycle"].clone(), o.get(&b)["cycle"].clone()), (json!("core-1"), json!("core-2")));
    assert_eq!(o.get(&b)["rolled_over"], json!(1));
    let first = o.ok("cycles.get", json!({ "cycle": "core-1" }));
    assert_eq!(first["ended"], json!({ "finished": 1, "rolled_over": 1 }));
    assert!(o.no("tickets.update", json!({ "ticket": b, "cycle": "core-1" })).contains("over"));

    // Nobody rang for three weeks. It ends up where today is, and there are still three to come.
    o.now.set(1026 * DAY);
    assert_eq!(ring(), 1);
    let cycles = o.ok("cycles.list", json!({ "team": "core" }));
    let now = list(&cycles).iter().find(|c| c["is_current"] == json!(true)).unwrap();
    assert_eq!(o.get(&b)["cycle"], now["id"]);
    assert_eq!(list(&cycles).iter().filter(|c| c["ended"].is_null()).count(), 4);
    let mut days: Vec<_> = list(&cycles).iter().map(|c| (text(&c["start"]), text(&c["end"]))).collect();
    days.sort();
    assert!(days.windows(2).all(|w| w[0].1 < w[1].0), "{days:?}");

    // Without cycles, what was planned ahead is free again.
    let later = text(&cycles[0]["id"]);
    o.ok("tickets.update", json!({ "ticket": b, "cycle": later }));
    o.flow(|f| f["cycles"] = Value::Null);
    assert_eq!(o.get(&b)["cycle"], Value::Null);
}

#[test]
fn a_project_spans_teams_and_shows_everyone_only_what_they_may_see() {
    let o = Org::new();
    o.ok("access.create_team", json!({ "handle": "vault", "name": "Vault", "visibility": "private" }));
    let p = o.project("Launch", json!({ "goal": "People can pay" }));
    let bo = o.person("Bo");
    assert_eq!(list(&o.at(&bo, "projects.list", json!({})).unwrap()["items"]).len(), 1);
    o.ticket("Seen", json!({ "project": p }));
    // A ticket of a team that does not work on it cannot be in it.
    let secret = |project: &str| json!({ "team": "vault", "title": "Secret", "project": project, "unrelated": true });
    assert!(o.no("tickets.create", secret(&p)).contains("does not work on Launch"));

    // With a private team, the project is private too, also after the team is gone again.
    o.ok("projects.edit", json!({ "project": p, "teams": ["core", "vault"] }));
    let hidden = text(&o.ok("tickets.create", secret(&p))["id"]);
    assert!(o.at(&bo, "projects.get", json!({ "project": p })).is_err());
    o.ok("access.give", json!({ "place": format!("project:{p}"), "to": { "member": bo.member }, "level": "write" }));
    let seen = o.at(&bo, "projects.get", json!({ "project": p })).unwrap();
    assert_eq!((&seen["progress"]["tickets"], &seen["progress"]["hidden"]), (&json!(1), &json!(1)));
    assert!(!seen.to_string().contains(&hidden) && !seen.to_string().contains("Secret"));
    // Writing is not enough to let another team in.
    assert!(o.at(&bo, "projects.edit", json!({ "project": p, "teams": ["core"] })).is_err());

    o.ok("projects.edit", json!({ "project": p, "teams": ["core"] }));
    assert_eq!(o.get(&hidden)["project"], Value::Null);
    let cy = o.person("Cy");
    assert!(o.at(&cy, "projects.get", json!({ "project": p })).is_err());
}

#[test]
fn progress_counts_what_can_be_shown_before_what_was_said() {
    let o = Org::new();
    let p = o.project("Launch", json!({ "milestones": [{ "name": "Beta", "date": "1970-02-01" }] }));
    let m = o.ok("projects.get", json!({ "project": p }))["project"]["milestones"][0]["id"].clone();
    let both = json!({ "criteria": ["Works", "Fast"], "project": p, "milestone": m, "estimate": 3 });
    let a = o.ticket("With criteria", both);
    let b = o.ticket("Without", json!({ "project": p }));
    let standing = || o.ok("projects.get", json!({ "project": p }));
    assert_eq!(standing()["progress"]["percent"], json!(0));
    o.finish(&b);
    // One of four parts of the work, from a status alone, because there is nothing better to go by.
    assert_eq!(standing()["progress"]["percent"], json!(25));

    let c = text(&o.get(&a)["criteria"][0]["id"]);
    let id = a.clone();
    o.engine
        .system("r", "evidence", o.now.get(), move |tx| {
            tickets::outside::support_changed(tx, &id, &c, true, true).map(|()| Value::Null)
        })
        .unwrap();
    // Half of the other three.
    assert_eq!(standing()["progress"]["percent"], json!(62));
    assert_eq!(standing()["milestones"][0]["progress"]["percent"], json!(50));
    // Saying that it is done changes nothing about what is supported, and it is pointed out.
    o.finish(&a);
    let now = standing();
    assert_eq!(now["progress"]["percent"], json!(62));
    assert_eq!(ids(&now["progress"]["done_without_support"]), std::slice::from_ref(&a));

    // Two pull requests close another one, and one of them merged. That is half of it, whatever its
    // status says. One that was closed unmerged does not count.
    let d = o.ticket("With changes", json!({ "project": p, "estimate": 4 }));
    for (n, state) in [("2", "open"), ("3", "closed"), ("1", "merged")] {
        let pull: tickets::model::Pull = serde_json::from_value(json!({
            "id": n, "scope": "repo:web", "title": "", "branch": n, "state": state,
            "needs_work": false, "counts": true, "closes": [d], "after": []
        }))
        .unwrap();
        o.engine
            .system("r", "pulls", o.now.get(), move |tx| {
                tickets::outside::pull_changed(tx, pull, None).map(|()| Value::Null)
            })
            .unwrap();
    }
    let now = standing();
    // (1 + 1.5 + 2) of 8.
    assert_eq!((&now["progress"]["percent"], &now["progress"]["changes"]), (&json!(56), &json!(2)));

    // A milestone that is gone leaves its tickets in the project.
    o.ok("projects.edit", json!({ "project": p, "milestones": [] }));
    assert_eq!((o.get(&a)["milestone"].clone(), o.get(&a)["project"].clone()), (Value::Null, json!(p)));
}

#[test]
fn a_forecast_rests_on_past_weeks_and_says_what_delays_it() {
    let o = Org::new();
    let base = o.project("Base", json!({}));
    let p = o.project("Launch", json!({ "after": [base], "target": "1970-05-01" }));
    assert!(o.no("projects.edit", json!({ "project": base, "after": [p] })).contains("already waits on"));
    // Nothing was finished yet, so nothing is claimed.
    let first = o.ticket("First", json!({ "project": p }));
    assert_eq!(o.ok("projects.get", json!({ "project": p }))["forecast"], Value::Null);

    // Two a week, for ten weeks, in each.
    for week in 0..10 {
        o.now.set((week * 7 + 3) * DAY);
        for project in [&p, &base] {
            for _ in 0..2 {
                let t = o.ticket("Part", json!({ "project": project }));
                o.finish(&t);
            }
        }
    }
    o.now.set(70 * DAY + 10); // 1970-03-12
    o.finish(&first);
    let rest: Vec<String> = (0..8).map(|n| o.ticket(&format!("Rest {n}"), json!({ "project": p }))).collect();
    o.waits(&rest[1], &rest[0]);
    let out = o.ok("projects.get", json!({ "project": p }));
    // Eight at two a week are four weeks, and Base has nothing left.
    assert_eq!(out["forecast"]["early"], json!("1970-04-09"), "{}", out["forecast"]);
    assert_eq!(out["likely_late"], json!(false));
    let delays = out["delays"].to_string();
    assert!(delays.contains("Rest 0") && delays.contains("wait on it"), "{delays}");

    // Work in the project it waits on moves it, and it now misses its target.
    for n in 0..10 {
        o.ticket(&format!("Base {n}"), json!({ "project": base }));
    }
    let out = o.ok("projects.get", json!({ "project": p }));
    assert_eq!(out["forecast"]["early"], json!("1970-05-14"));
    assert_eq!((out["likely_late"].clone(), &out["delays"][0]["title"]), (json!(true), &json!("Base")));
}

/// PLAN-6, PLAN-9: what was added, how long an answer took and who moved the date are said, and what is
/// left out is out of the forecast, off the hands of agents, and can be taken back.
#[test]
fn a_late_project_says_by_how_much_and_why_and_what_is_left_out_can_be_taken_back() {
    let o = Org::new();
    let helper = {
        let id = text(&o.ok("access.add_member", json!({ "name": "Helper", "kind": "agent" }))["id"]);
        let who = json!({ "member": id });
        o.ok("access.give", json!({ "place": "team:core", "to": who, "level": "write" }));
        Actor::member(&id, "mcp")
    };
    let ana = o.person("Ana");
    o.ok("access.give", json!({ "place": "team:core", "to": { "member": ana.member }, "level": "write" }));
    let goal =
        text(&o.ok("initiatives.create", json!({ "name": "Grow", "teams": ["core"], "target": "1970-02-20" }))["id"]);
    let set = json!({ "initiative": goal, "start": "1970-01-01", "target": "1970-02-10", "lead": ana.member });
    let p = o.project("Launch", set);
    // Whoever leads it can change it, without being in its team.
    o.at(&ana, "projects.edit", json!({ "project": p, "goal": "Sell it." })).unwrap();
    let get = || o.ok("projects.get", json!({ "project": p }));
    let first: Vec<String> = (0..4).map(|n| o.ticket(&format!("First {n}"), json!({ "project": p }))).collect();
    assert_eq!(get()["slip"], json!({ "late": null, "grown": null, "waited": null, "moved": [] }));

    // One a week, while an agent adds three more and a question waits.
    let question = json!({ "conversation": format!("ticket:{}", first[3]), "question": "Which bank?", "options": [{ "label": "A" }, { "label": "B" }], "about": [format!("ticket:{}", first[3])] });
    let asked = text(&o.at(&helper, "decisions.ask", question).unwrap()["id"]);
    let more: Vec<String> = (0..3)
        .map(|n| {
            o.now.set((7 * n + 5) * DAY);
            o.finish(&first[usize::try_from(n).unwrap()]);
            let new = json!({ "team": "core", "title": format!("More {n}"), "project": p, "unrelated": true });
            text(&o.at(&helper, "tickets.create", new).unwrap()["id"])
        })
        .collect();
    o.now.set(28 * DAY); // 1970-01-29
    let out = get();
    let grown = &out["slip"]["grown"];
    assert_eq!((&grown["before"], &grown["tickets"]), (&json!(4), &json!(more)));
    assert_eq!(grown["adders"], json!([{ "member": helper.member, "tickets": 3 }]));
    let waited = &out["slip"]["waited"];
    assert_eq!((&waited["on"], &waited["until"]), (&json!(format!("decision:{asked}")), &Value::Null));
    // Four are left at one a week: 28 days from now, and 12 were left.
    assert_eq!(out["slip"]["late"]["at_least"], json!(16), "{}", out["forecast"]);
    let lanes = o.ok("initiatives.roadmap", json!({}));
    assert_eq!(lanes[0]["late"]["at_least"], json!(6), "{}", lanes[0]);
    o.now.set(29 * DAY);
    o.ok("decisions.answer", json!({ "decision": asked, "option": 0 }));
    assert_eq!(get()["slip"]["waited"]["until"], json!(29 * DAY));

    // Trying it changes nothing. What others wait on cannot go alone.
    o.waits(&more[1], &more[0]);
    let without = |ids: &[&String]| o.ok("projects.without", json!({ "project": p, "tickets": ids }));
    let alone = without(&[&more[0]]);
    assert_eq!(alone["needed"], json!([{ "ticket": more[0], "waits": more[1] }]));
    assert!(o.no("projects.leave_out", json!({ "project": p, "tickets": [more[0]] })).contains("both or neither"));
    let tried = without(&[&more[0], &more[1], &more[2]]);
    assert_eq!((&tried["left"], &tried["needed"]), (&json!(1), &json!([])));
    assert_eq!(tried["late"]["at_least"], json!(0), "it can be in time again");
    assert_eq!(get()["progress"]["tickets"], json!(7));

    // What someone works on stays.
    o.at(&helper, "tickets.claim", json!({ "ticket": more[2] })).unwrap();
    assert!(o.no("projects.leave_out", json!({ "project": p, "tickets": more })).contains("Someone works on"));
    assert_eq!(get()["progress"]["tickets"], json!(7), "all or nothing");
    o.ok("projects.leave_out", json!({ "project": p, "tickets": [more[0], more[1]] }));
    let out = get();
    assert_eq!((&out["progress"]["tickets"], out["left_out"].as_array().unwrap().len()), (&json!(5), 2));
    assert_eq!(o.get(&more[0])["category"], json!("backlog"));
    o.ok("projects.take_back", json!({ "project": p, "tickets": [more[0]] }));
    assert_eq!((&o.get(&more[0])["category"], &o.get(&more[0])["project"]), (&json!("not_started"), &json!(p)));
    assert_eq!(get()["left_out"].as_array().unwrap().len(), 1);

    // Whoever leads it hears that an agent moved the date, and the page keeps what it was.
    o.ok(
        "access.give",
        json!({ "place": format!("project:{p}"), "to": { "member": helper.member }, "level": "write" }),
    );
    o.at(&helper, "projects.edit", json!({ "project": p, "target": "1970-06-01" })).unwrap();
    let moved = get()["slip"]["moved"][0].clone();
    assert_eq!((&moved["from"], &moved["to"]), (&json!("1970-02-10"), &json!("1970-06-01")));
    assert_eq!(moved["by"]["member"], json!(helper.member));
    while world::follow(&o.engine, "r", o.now.get()).unwrap() {}
    let inbox = o.at(&ana, "inbox.list", json!({})).unwrap().to_string();
    assert!(inbox.contains("moved the target date of this project of yours back"), "{inbox}");

    // One that comes after another waits for that one, and is not stuck.
    let next = o.project("Next", json!({ "after": [p] }));
    assert_eq!(o.ok("projects.get", json!({ "project": next }))["now"]["after"], json!([format!("project:{p}")]));
}

#[test]
fn the_roadmap_puts_projects_under_the_goals_they_serve() {
    let o = Org::new();
    let i = text(&o.ok("initiatives.create", json!({ "name": "Grow", "teams": ["core"] }))["id"]);
    let p = o.project("Launch", json!({ "initiative": i }));
    o.project("Other", json!({}));
    let t = o.ticket("A", json!({ "project": p }));
    o.ticket("B", json!({ "project": p }));
    o.finish(&t);
    let map = o.ok("initiatives.roadmap", json!({}));
    assert_eq!((list(&map).len(), &map[0]["percent"]), (2, &json!(50)));
    assert_eq!(map[0]["projects"][0]["project"]["id"], json!(p));
    assert_eq!(map[1]["initiative"], Value::Null);

    o.ok("projects.post_update", json!({ "project": p, "health": "at_risk", "text": "Waiting for the bank." }));
    let out = o.ok("projects.get", json!({ "project": p }));
    assert_eq!(
        (&out["project"]["health"], &out["updates"][0]["text"]),
        (&json!("at_risk"), &json!("Waiting for the bank."))
    );
    o.ok("projects.edit", json!({ "project": p, "state": "done" }));
    assert!(
        o.no("tickets.create", json!({ "team": "core", "title": "Late", "project": p, "unrelated": true }))
            .contains("over")
    );
}

/// PLAN-7: whether a goal moves is worked out from what happened to its tickets.
#[test]
fn a_goal_says_whether_it_moves_waits_for_a_person_or_is_stuck() {
    let o = Org::new();
    let goal = text(&o.ok("initiatives.create", json!({ "name": "Sell abroad", "teams": ["core"] }))["id"]);
    let p = o.project("Prices", json!({ "initiative": goal, "state": "active" }));
    let bo = o.person("Bo");
    o.ok("access.add_to_team", json!({ "team": "core", "member": bo.member }));
    // The project, its line in the list, and the larger goal always say the same.
    let now = || {
        let own = o.ok("projects.get", json!({ "project": p }))["now"].clone();
        assert_eq!(o.ok("projects.list", json!({}))["items"][0]["now"], own);
        let mut above = o.ok("initiatives.get", json!({ "initiative": goal }))["now"].clone();
        assert_eq!(o.ok("initiatives.roadmap", json!({}))[0]["now"], above);
        above["doubt"] = own["doubt"].clone();
        assert_eq!(above, own);
        own
    };
    let is = |stand: &str, doubt: Value| {
        let n = now();
        assert_eq!((&n["stand"], &n["doubt"]), (&json!(stand), &doubt), "{n}");
        n
    };
    is("empty", Value::Null);
    let a = o.ticket("Show prices", json!({ "project": p }));
    let b = o.ticket("Round prices", json!({ "project": p }));
    o.waits(&b, &a);
    let n = is("not_begun", Value::Null);
    assert_eq!((&n["ready"], &n["blocked"]), (&json!(1), &json!(1)));

    o.at(&bo, "tickets.claim", json!({ "ticket": a })).unwrap();
    assert_eq!(is("moves", Value::Null)["workers"], json!([bo.member]));
    // Someone who holds a ticket and asked about it cannot go on.
    let ask = json!({
        "conversation": format!("ticket:{a}"), "question": "Round up or down?", "about": [format!("ticket:{a}")],
        "options": [{ "label": "Up" }, { "label": "Down" }], "ask": [o.owner],
    });
    let d = text(&o.at(&bo, "decisions.ask", ask).unwrap()["id"]);
    let n = is("waits_for_person", Value::Null);
    assert_eq!((&n["waiting"], &n["waits_for"]), (&json!(1), &json!([format!("decision:{d}")])));
    assert_eq!((&n["workers"], &n["held_up"]), (&json!([bo.member]), &json!([bo.member])), "so nobody works on it");
    o.ok("decisions.answer", json!({ "decision": d, "option": 0 }));
    assert_eq!(is("moves", Value::Null)["held_up"], Value::Null);

    // Given back, it is not stuck at once. After a day it is, whatever was typed.
    o.at(&bo, "tickets.release", json!({ "ticket": a, "epoch": 1 })).unwrap();
    is("moves", Value::Null);
    o.ok("projects.post_update", json!({ "project": p, "health": "on_track", "text": "All well" }));
    o.now.set(o.now.get() + DAY);
    let n = is("stuck", json!("is_stuck"));
    assert_eq!((&n["workers"], &n["quiet_since"]), (&json!([]), &json!(10)));

    // Taken again, and nothing is heard of whoever has it. That it is taken does not make it move.
    let long = json!({ "ticket": a, "minutes": 24 * 60 });
    let epoch = o.at(&bo, "tickets.claim", long).unwrap()["hold"]["epoch"].clone();
    is("moves", Value::Null);
    let heard = o.now.get();
    o.now.set(heard + rules::plan::SILENT - 1);
    is("moves", Value::Null);
    o.now.set(heard + rules::plan::SILENT);
    let n = is("stuck", json!("is_stuck"));
    assert_eq!(
        (&n["workers"], &n["silent"], &n["quiet_since"]),
        (&json!([bo.member]), &json!([bo.member]), &json!(heard))
    );
    // Whoever waited hours for an answer was not silent. It counts from when they got it.
    let ask = json!({
        "conversation": format!("ticket:{a}"), "question": "Say it in words too?", "about": [format!("ticket:{a}")],
        "options": [{ "label": "Yes" }, { "label": "No" }], "ask": [o.owner],
    });
    let d = text(&o.at(&bo, "decisions.ask", ask).unwrap()["id"]);
    is("waits_for_person", Value::Null);
    let answered = o.now.get() + 3 * 3_600_000;
    o.now.set(answered);
    o.ok("decisions.answer", json!({ "decision": d, "option": 0 }));
    assert_eq!(is("moves", Value::Null)["silent"], json!([]));
    o.now.set(answered + rules::plan::SILENT);
    assert_eq!(is("stuck", json!("is_stuck"))["quiet_since"], json!(answered));
    o.at(&bo, "tickets.release", json!({ "ticket": a, "epoch": epoch })).unwrap();
    // Work of agents on it is paused, so nobody goes on, and that is no fault of the goal.
    let pause = json!({ "of": format!("project:{p}"), "kind": "pause", "why": "Prices change on Monday" });
    let pause = o.ok("fleet.steer", pause);
    let n = is("paused", Value::Null);
    assert_eq!(n["workers"], json!([]), "{pause}");

    // Paused, and someone goes on with it all the same.
    o.ok("projects.edit", json!({ "project": p, "state": "paused" }));
    o.at(&bo, "tickets.claim", json!({ "ticket": a })).unwrap();
    is("moves", json!("is_worked_on"));
    // Marked as done, with work left.
    o.at(&bo, "projects.edit", json!({ "project": p, "state": "done" })).unwrap();
    let got = o.ok("projects.get", json!({ "project": p }));
    assert_eq!(
        (&got["now"]["doubt"], &got["project"]["state_by"]["member"]),
        (&json!("work_is_left"), &json!(bo.member))
    );
    o.finish(&a);
    o.finish(&b);
    let got = o.ok("projects.get", json!({ "project": p }));
    assert_eq!((&got["now"]["stand"], &got["now"]["doubt"]), (&json!("finished"), &Value::Null));
}

/// A ticket as it was stored before there was an index by category.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
struct Older(tickets::model::Ticket);
impl Record for Older {
    const TABLE: &'static str = "ticket";
    type Key = String;
    fn key(&self) -> String {
        self.0.key()
    }
    fn scope(&self) -> Scope {
        self.0.scope()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        self.0.indexes().into_iter().filter(|(name, _)| *name != "tickets by category").collect()
    }
}

/// A view of some categories reads only those, once the tickets from before the index are in it. It
/// shows the same before, while, and after that happens.
#[test]
fn a_view_of_some_categories_shows_the_same_from_the_index_and_without_it() {
    let o = Org::new();
    for n in 0..130 {
        let id = o.ticket(&format!("Ticket {n}"), json!({ "priority": n % 5 }));
        match n % 6 {
            0 => o.finish(&id),
            1 => drop(o.ok("tickets.claim", json!({ "ticket": id }))),
            2 => drop(o.ok("tickets.set_status", json!({ "ticket": id, "status": "backlog" }))),
            3 => drop(o.ok("tickets.set_status", json!({ "ticket": id, "status": "triage" }))),
            _ => {}
        }
    }
    let some = [
        json!(["triage"]),
        json!(["backlog", "triage", "backlog"]),
        json!(["in_progress", "not_started", "in_review"]),
        json!(["done"]),
        json!(["not_started", "done"]),
        json!([]),
    ];
    let shown = || {
        let looks =
            some.iter().flat_map(|c| ["priority", "created"].map(|by| (c, by, 7)).into_iter().chain([(c, "due", 0)]));
        let look = |(c, by, days)| json!({ "look": { "teams": ["core"], "filter": { "categories": c }, "sort": by, "closed_days": days }, "limit": 500 });
        looks.map(|l| o.ok("views.show", look(l))).collect::<Vec<_>>()
    };
    let before = shown();
    let count = |v: &Value| v["groups"].as_array().unwrap().iter().map(|g| g["count"].as_u64().unwrap()).sum::<u64>();
    assert!(
        count(&before[0]) > 15 && count(&before[3]) > count(&before[0]),
        "{} {}",
        count(&before[0]),
        count(&before[3])
    );
    let older = |tx: &mut Tx| {
        for t in tx.list::<tickets::model::Ticket>(&(), None, 1000)?.items {
            tx.remove(&t)?;
            tx.put(&Older(t))?;
        }
        Ok(Value::Null)
    };
    o.engine.system("r", "older", 10, older).unwrap();
    assert!(shown() == before);
    let mut steps = 0;
    while o.engine.registry().workers["put_again"](&o.engine, "r", 10).unwrap() {
        assert!(shown() == before, "after {steps} steps");
        steps += 1;
    }
    assert!(steps > 1);
    // From here on the index says it. What moves is where it belongs.
    let id = ids(&before[0]["groups"][0]["tickets"])[0].clone();
    o.ok("tickets.set_status", json!({ "ticket": id, "status": "not_started" }));
    assert!(!ids(&shown()[0]["groups"][0]["tickets"]).contains(&id));
}

/// PLAN-16.
#[test]
fn a_goal_changes_only_as_a_person_was_shown_and_for_what_they_may_change() {
    let o = Org::new();
    o.ok("access.create_team", json!({ "handle": "sea", "name": "Sea" }));
    let p = o.project("Prices", json!({ "teams": ["core", "sea"], "goal": "Show prices abroad.", "state": "active" }));
    let (ana, bo) = (o.person("Ana"), o.person("Bo"));
    for (who, team, level) in [(&ana, "core", "write"), (&bo, "sea", "manage")] {
        o.ok("access.give", json!({ "place": format!("team:{team}"), "to": { "member": who.member }, "level": level }));
    }
    for who in [&ana, &bo] {
        o.ok(
            "access.give",
            json!({ "place": format!("project:{p}"), "to": { "member": who.member }, "level": "write" }),
        );
    }
    let person = |a: &Actor| Actor { in_person: true, ..a.clone() };
    let set = json!({ "project": p });
    let (old, kept, held) = (o.ticket("Yen", set.clone()), o.ticket("Euro", set.clone()), o.ticket("Dollar", set));
    let sea = text(
        &o.ok("tickets.create", json!({ "team": "sea", "title": "Ports", "project": p, "unrelated": true }))["id"],
    );
    o.at(&ana, "tickets.claim", json!({ "ticket": held })).unwrap();

    let want = json!({
        "project": p, "kind": "new_goal", "goal": "Show prices in Europe.", "why": "We only sell there.",
        "tickets": [
            { "ticket": old, "fate": "cancel" },
            { "ticket": kept, "fate": "rewrite", "title": "Euro and krona", "criteria": ["Both are shown"] },
            { "ticket": sea, "fate": "aside" },
        ],
        "new": [{ "title": "Pound" }],
    });
    let shown = o.at(&ana, "directions.propose", want.clone()).unwrap();
    let id = shown["direction"]["id"].clone();
    // The goal, the new ticket, and three of the four tickets. The fourth belongs to another team.
    assert_eq!((&shown["yours"], &shown["others"], &shown["hidden"]), (&json!(5), &json!(1), &json!(0)), "{shown}");
    // Nothing happened.
    let goal = || text(&o.ok("projects.get", json!({ "project": p }))["project"]["goal"]);
    assert_eq!((goal().as_str(), o.get(&old)["category"].as_str()), ("Show prices abroad.", Some("not_started")));

    // Only a person agrees, and only to what is there.
    let agree = |who: &Actor, seen: &Value| o.at(who, "directions.agree", json!({ "direction": id, "seen": seen }));
    assert_eq!(agree(&ana, &shown["seen"]).unwrap_err().code, op::RefusalCode::NeedsPerson);
    let ana = person(&ana);
    o.at(&bo, "tickets.claim", json!({ "ticket": sea })).unwrap();
    o.ok("tickets.update", json!({ "ticket": kept, "description": "With the sign." }));
    let late = o.ticket("Franc", json!({ "project": p }));
    let no = agree(&ana, &shown["seen"]).unwrap_err();
    let subject = |t: &str| format!("ticket:{t}");
    assert_eq!(
        no.detail["changed"],
        json!({ subject(&kept): ["words"], subject(&sea): ["status", "holder"], subject(&late): ["new"] })
    );
    assert_eq!(goal(), "Show prices abroad.");
    // Whoever proposes can also be an agent. Editing what is to happen counts as a difference too.
    let which = json!({ "direction": id });
    let shown = o.at(&ana, "directions.get", which.clone()).unwrap();
    o.at(&bo, "directions.alter", json!({ "direction": id, "why": "We sell only there." })).unwrap();
    assert_eq!(
        agree(&ana, &shown["seen"]).unwrap_err().detail["changed"],
        json!({ format!("direction:{}", text(&id)): ["plan"] })
    );

    let shown = o.at(&ana, "directions.get", which.clone()).unwrap();
    let after = agree(&ana, &shown["seen"]).unwrap();
    assert_eq!(
        (&after["direction"]["state"], &after["yours"], &after["others"]),
        (&json!("partly"), &json!(0), &json!(1))
    );
    assert_eq!(goal(), "Show prices in Europe.");
    assert_eq!(
        (&o.get(&old)["category"], &o.get(&old)["reason"]),
        (&json!("cancelled"), &json!("We sell only there."))
    );
    assert_eq!((&o.get(&kept)["title"], &o.get(&held)["category"]), (&json!("Euro and krona"), &json!("in_progress")));
    let made = text(&after["direction"]["made"][0]);
    assert_eq!((&o.get(&made)["title"], &o.get(&made)["project"]), (&json!("Pound"), &json!(p)));
    // What Bo holds in the other team is as it was, and waits for Bo. Ana cannot agree to it again.
    assert_eq!(o.get(&sea)["category"], "in_progress");
    assert!(agree(&ana, &after["seen"]).unwrap_err().message.contains("waits for someone"));
    let needs = o.at(&bo, "home.show", json!({})).unwrap()["needs"].to_string();
    assert!(needs.contains("Part of this change of direction waits for you."), "{needs}");
    let bo = person(&bo);
    let shown = o.at(&bo, "directions.get", which.clone()).unwrap();
    let after = agree(&bo, &shown["seen"]).unwrap();
    assert_eq!((&after["direction"]["state"], &o.get(&sea)["category"]), (&json!("agreed"), &json!("backlog")));
    assert!(agree(&bo, &after["seen"]).unwrap_err().message.contains("is over"));

    // Every version of the goal is kept, with who changed it and why.
    let told = o.ok("directions.list", json!({ "project": p }));
    let goals: Vec<_> =
        list(&told["goals"]).iter().map(|g| (g["goal"].clone(), g["by"]["member"].clone(), g["why"].clone())).collect();
    assert_eq!(
        goals,
        [
            (json!("Show prices in Europe."), json!(ana.member), json!("We sell only there.")),
            (json!("Show prices abroad."), json!(o.owner), Value::Null),
        ]
    );
    // Whoever begins on a ticket is told.
    let begin = o.ok("tickets.context", json!({ "ticket": sea })).to_string();
    assert!(begin.contains("The goal became: Show prices in Europe."), "{begin}");
}

/// PLAN-16: what cannot be seen is counted only where it is not private.
#[test]
fn a_change_of_direction_says_nothing_about_private_work() {
    let o = Org::new();
    o.ok("access.create_team", json!({ "handle": "quiet", "name": "Quiet" }));
    let p = o.project("Prices", json!({ "teams": ["core", "quiet"], "state": "active" }));
    let secret = text(
        &o.ok("tickets.create", json!({ "team": "quiet", "title": "Secret", "project": p, "unrelated": true }))["id"],
    );
    o.ok("access.change_team", json!({ "team": "quiet", "visibility": "private" }));
    let ana = Actor { in_person: true, ..o.person("Ana") };
    o.ok("access.give", json!({ "place": format!("project:{p}"), "to": { "member": ana.member }, "level": "manage" }));
    let shown = o.at(&ana, "directions.propose", json!({ "project": p, "kind": "stop", "why": "No money." })).unwrap();
    assert_eq!(
        (&shown["hidden"], &shown["others"], list(&shown["tickets"]).len()),
        (&json!(0), &json!(0), 0),
        "{shown}"
    );
    let id = shown["direction"]["id"].clone();
    let after = o.at(&ana, "directions.agree", json!({ "direction": id, "seen": shown["seen"] })).unwrap();
    assert_eq!(after["direction"]["state"], "agreed");
    // Whoever can see it is told that it is left.
    let boss = Actor { in_person: true, ..o.me() };
    let shown = o.at(&boss, "directions.get", json!({ "direction": id })).unwrap();
    assert_eq!((&shown["direction"]["state"], &shown["yours"]), (&json!("partly"), &json!(1)), "{shown}");
    o.at(&boss, "directions.agree", json!({ "direction": id, "seen": shown["seen"] })).unwrap();
    assert_eq!(o.get(&secret)["category"], "backlog");
    assert_eq!(o.ok("projects.get", json!({ "project": p }))["project"]["state"], "paused");

    // And it can be taken up again.
    let shown =
        o.at(&boss, "directions.propose", json!({ "project": p, "kind": "go_on", "why": "Money came." })).unwrap();
    assert_eq!(shown["tickets"][0]["fate"], "back", "{shown}");
    let id = shown["direction"]["id"].clone();
    o.at(&boss, "directions.agree", json!({ "direction": id, "seen": shown["seen"] })).unwrap();
    assert_eq!(o.get(&secret)["category"], "not_started");
    assert_eq!(o.ok("projects.get", json!({ "project": p }))["project"]["state"], "active");
}

#[test]
fn a_goal_that_was_put_first_gets_the_next_tickets_and_keeps_its_own_order() {
    let o = Org::new();
    let bot = text(&o.ok("access.add_member", json!({ "name": "Bot", "kind": "agent" }))["id"]);
    o.ok("access.add_to_team", json!({ "team": "core", "member": bot }));
    o.ok("access.give", json!({ "place": "team:core", "to": { "member": bot }, "level": "write" }));
    let bot = Actor::member(&bot, "mcp");
    let project = |name: &str| {
        text(&o.ok("projects.create", json!({ "name": name, "teams": ["core"], "state": "active" }))["id"])
    };
    let (tax, cards) = (project("Tax"), project("Cards"));
    let rates = o.ticket("Keep rates", json!({ "project": tax, "priority": 2 }));
    let letters = o.ticket("Write letters", json!({ "project": tax, "priority": 4 }));
    let print = o.ticket("Print the rate", json!({ "project": tax, "priority": 1 }));
    let points = o.ticket("Count points", json!({ "project": cards, "priority": 1 }));
    // What one of them waits on is nobody's goal, and at the bottom of a chain.
    let (paper, driver) =
        (o.ticket("Buy paper", json!({ "priority": 4 })), o.ticket("Driver", json!({ "priority": 3 })));
    o.waits(&print, &paper);
    o.waits(&paper, &driver);
    let ready = || {
        let all = o.ok("tickets.ready", json!({ "team": "core" }))["tickets"].clone();
        all.as_array().unwrap().iter().map(|t| text(&t["id"])).collect::<Vec<_>>()
    };
    assert_eq!(ready(), [&*points, &rates, &driver, &letters]);

    // Looking changes nothing, and says who waits longer.
    let which = json!({ "project": tax });
    let shown = o.ok("projects.first", which.clone());
    assert_eq!((&shown["later"][0]["name"], &shown["later"][0]["ready"]), (&json!("Cards"), &json!(1)));
    assert_eq!((&shown["needs"][0]["ticket"]["id"], &shown["needs"][0]["counts"]), (&json!(driver), &json!(true)));
    assert_eq!((shown["free"].as_array().unwrap().len(), &shown["may"]), (1, &json!(true)));
    assert_eq!(ready()[0], points);

    let put = json!({ "project": tax, "why": "It begins in two weeks.", "until": 1000 });
    assert!(o.at(&here(&bot), "projects.put_first", put.clone()).unwrap_err().message.contains("Only a person"));
    // Nor a program with the token of someone who could.
    let program = Actor { in_person: false, ..o.me() };
    assert_eq!(o.at(&program, "projects.put_first", put.clone()).unwrap_err().code, op::RefusalCode::NeedsPerson);
    o.ok("projects.put_first", put);
    // The driver is as pressing as the print that waits for it.
    assert_eq!(ready(), [&*driver, &rates, &letters, &points]);
    // One that is added later counts, and what is urgent elsewhere passes all of them.
    let office = o.ticket("Ask the office", json!({ "project": tax }));
    let fire = o.ticket("The till is down", json!({ "priority": 0 }));
    assert_eq!(ready(), [&*fire, &driver, &rates, &office, &letters, &points]);
    o.finish(&fire);
    let priority = o.ok("tickets.get", json!({ "ticket": letters }))["ticket"]["priority"].clone();
    assert_eq!(priority, 4);
    let standing = |p: &str| o.ok("projects.get", json!({ "project": p }));
    assert_eq!(standing(&tax)["first"]["why"], "It begins in two weeks.");
    assert_eq!(standing(&cards)["goes_after"], json!([format!("project:{tax}")]));

    // Whoever takes one is told why it came before others.
    let mut said = Vec::new();
    for _ in 0..4 {
        let took = o.at(&bot, "tickets.claim_next", json!({ "team": "core" })).unwrap();
        said.push((text(&took["ticket"]["id"]), took["because"].as_str().unwrap_or_default().to_owned()));
    }
    assert_eq!(said.iter().map(|s| &s.0).collect::<Vec<_>>(), [&driver, &rates, &office, &letters]);
    assert_eq!(said[1].1, "This belongs to \"Tax\", which goes first now: It begins in two weeks.");
    assert!(said[0].1.starts_with("This holds up \"Tax\""), "{}", said[0].1);

    // It ends by itself, when someone says so, and with work on the goal.
    let more = o.ticket("Add up", json!({ "project": tax }));
    assert_eq!(ready(), [&*more, &points]);
    o.now.set(1000);
    assert_eq!(ready(), [&*points, &more]);
    assert_eq!(standing(&tax).get("first"), None);
    assert!(o.no("projects.not_first", which.clone()).contains("not put first"));
    let again = json!({ "project": tax, "why": "Still." });
    o.ok("projects.put_first", again.clone());
    assert_eq!(ready(), [&*more, &points]);
    o.ok("projects.not_first", which.clone());
    assert_eq!(ready(), [&*points, &more]);
    o.ok("projects.put_first", again.clone());
    o.ok("projects.edit", json!({ "project": tax, "state": "paused" }));
    assert_eq!(ready(), [&*points, &more]);
    assert!(o.no("projects.put_first", again).contains("Take it up again"));
}

#[test]
fn putting_a_goal_first_counts_only_where_that_person_may_change_tickets() {
    let o = Org::new();
    o.ok("access.create_team", json!({ "handle": "print", "name": "Print" }));
    let p = o.ok("projects.create", json!({ "name": "Tax", "teams": ["core", "print"], "state": "active" }));
    let ann = o.person("Ann");
    for (place, level) in [("team:core", "write"), ("team:print", "read")] {
        o.ok("access.give", json!({ "place": place, "to": { "member": ann.member }, "level": level }));
    }
    o.ok(
        "access.give",
        json!({ "place": format!("project:{}", text(&p["id"])), "to": { "member": ann.member }, "level": "write" }),
    );
    let make = |team: &str, title: &str, set: Value| {
        let mut new = json!({ "team": team, "title": title, "unrelated": true });
        new.as_object_mut().unwrap().extend(set.as_object().unwrap().clone());
        text(&o.ok("tickets.create", new)["id"])
    };
    for team in ["core", "print"] {
        make(team, &format!("Other in {team}"), json!({ "priority": 1 }));
        make(team, &format!("Tax in {team}"), json!({ "priority": 3, "project": p["id"] }));
    }
    let next = |team: &str| o.ok("tickets.ready", json!({ "team": team }))["tickets"][0]["title"].clone();
    let shown = o.at(&here(&ann), "projects.put_first", json!({ "project": p["id"], "why": "Soon." })).unwrap();
    assert_eq!((&shown["teams"], &shown["not"]), (&json!(["core"]), &json!(["print"])));
    assert_eq!((next("core"), next("print")), (json!("Tax in core"), json!("Other in print")));
    // Someone who may adds the rest, and what was there stays.
    o.ok("projects.put_first", json!({ "project": p["id"], "why": "Everywhere." }));
    assert_eq!((next("core"), next("print")), (json!("Tax in core"), json!("Tax in print")));
}

#[test]
fn a_hidden_ticket_of_a_goal_that_goes_first_stays_hidden() {
    let o = Org::new();
    let ann = o.person("Ann");
    o.ok("access.give", json!({ "place": "team:core", "to": { "member": ann.member }, "level": "write" }));
    let p = o.ok("projects.create", json!({ "name": "Tax", "teams": ["core"], "state": "active" }))["id"].clone();
    o.ticket("Another", json!({ "priority": 1 }));
    // So far down that only its goal brings it into the answer.
    let secret = o.ticket("A secret name", json!({ "project": p, "priority": 4 }));
    o.ok("moderation.hide", json!({ "on": format!("ticket:{secret}"), "why": "private" }));
    o.ok("projects.put_first", json!({ "project": p, "why": "Soon." }));
    let first = |who: &Actor| {
        let all = o.at(who, "tickets.ready", json!({ "team": "core", "limit": 1 })).unwrap();
        (text(&all["tickets"][0]["id"]), text(&all["tickets"][0]["title"]))
    };
    assert_eq!(first(&o.me()), (secret.clone(), "A secret name".into()));
    assert_eq!(first(&ann), (secret, "Hidden ticket".into()));
}

/// PLAN-7, FAC-34: a goal whose tickets wait for their turn is not called stuck, and says what comes
/// before it. One of its tickets that could be begun is enough to call it stuck again.
#[test]
fn a_goal_that_waits_for_its_turn_is_not_stuck() {
    let o = Org::new();
    let goal = |name: &str| {
        let p = o.project(name, json!({ "state": "active" }));
        let t = o.ticket(&format!("{name} begun"), json!({ "project": p }));
        o.finish(&t);
        p
    };
    let (tax, cards, gift, stock) = (goal("Tax"), goal("Cards"), goal("Gift"), goal("Stock"));
    let (rates, points) =
        (o.ticket("Rates", json!({ "project": tax })), o.ticket("Points", json!({ "project": cards })));
    let ribbon = o.ticket("Ribbon", json!({ "project": gift }));
    let shelves = o.ticket("Shelves", json!({ "project": stock }));
    o.waits(&ribbon, &points);
    o.ok("tickets.put_off", json!({ "ticket": shelves, "until": 10 * DAY }));
    o.now.set(3 * DAY);
    let now = |p: &str| o.ok("projects.get", json!({ "project": p }))["now"].clone();
    let list = || o.ok("projects.list", json!({}))["items"].clone();
    let later = |p: &str| (now(p)["comes_later"].clone(), now(p)["behind"].clone(), now(p)["until"].clone());
    let nothing = || json!([]);
    // Nobody put anything first yet, so nobody decided that these wait.
    for p in [&tax, &cards] {
        assert_eq!((&now(p)["stand"], &now(p)["doubt"]), (&json!("stuck"), &json!("is_stuck")));
        assert_eq!(later(p), (json!(false), nothing(), Value::Null));
    }
    assert_eq!(later(&gift), (json!(true), json!([format!("ticket:{points}")]), Value::Null));
    assert_eq!(later(&stock), (json!(true), nothing(), json!(10 * DAY)));
    assert_eq!(now(&gift)["doubt"], Value::Null);

    o.ok("projects.put_first", json!({ "project": tax, "why": "It begins soon." }));
    assert_eq!(later(&tax).0, json!(false));
    assert_eq!(later(&cards), (json!(true), json!([format!("project:{tax}")]), Value::Null));
    assert!(list().as_array().unwrap().iter().any(|p| p["now"]["comes_later"] == json!(true)));
    // What is urgent does not wait, and neither does what the first goal needs.
    let fire = o.ticket("Fire", json!({ "project": cards, "priority": 0 }));
    assert_eq!(later(&cards).0, json!(false));
    o.finish(&fire);
    o.now.set(5 * DAY);
    assert_eq!(later(&cards).0, json!(true));
    o.waits(&rates, &points);
    assert_eq!(later(&cards).0, json!(false));
    assert_eq!(later(&tax), (json!(true), json!([format!("ticket:{points}")]), Value::Null));
    // Once nothing of the first one is left, nobody waits for it.
    let more = o.ticket("More points", json!({ "project": cards }));
    o.finish(&points);
    o.now.set(8 * DAY);
    assert_eq!(later(&cards).0, json!(true));
    o.finish(&rates);
    assert_eq!((later(&cards).0, &now(&cards)["stand"]), (json!(false), &json!("stuck")));
    o.ok("tickets.get", json!({ "ticket": more }));
    // The day came, and nobody began.
    o.now.set(12 * DAY);
    assert_eq!((later(&stock).0, &now(&stock)["stand"]), (json!(false), &json!("stuck")));
}

/// PLAN-9: the early date knows that more work on a goal now than before, and nothing is said to be
/// done before what was put off. Putting it first says how early it could be done.
#[test]
fn a_forecast_knows_how_many_work_on_it_now() {
    let o = Org::new();
    let p = o.project("Tax", json!({ "target": "1970-03-20" }));
    let other = o.project("Cards", json!({}));
    // One a week here, and three a week elsewhere.
    for week in 0..6 {
        o.now.set((week * 7 + 3) * DAY);
        for project in [&p, &other, &other, &other] {
            let t = o.ticket("Part", json!({ "project": project }));
            o.ok("tickets.claim", json!({ "ticket": t }));
            o.finish(&t);
        }
    }
    o.now.set(42 * DAY + 10); // 1970-02-12
    let rest: Vec<String> = (0..8).map(|n| o.ticket(&format!("Rest {n}"), json!({ "project": p }))).collect();
    let get = || o.ok("projects.get", json!({ "project": p }));
    let was = get();
    assert_eq!((&was["forecast"]["early"], &was["slip"]["late"]["at_least"]), (&json!("1970-04-09"), &json!(20)));
    // Eight at four a week.
    assert_eq!(o.ok("projects.first", json!({ "project": p }))["soonest"], json!("1970-02-26"));

    for (n, t) in rest.iter().take(4).enumerate() {
        let who = o.person(&format!("Helper {n}"));
        o.ok("access.give", json!({ "place": "team:core", "to": { "member": who.member }, "level": "write" }));
        o.at(&who, "tickets.claim", json!({ "ticket": t })).unwrap();
    }
    let now = get();
    let f = &now["forecast"];
    // Four times as many as before. If they leave, it takes as long as it did.
    assert_eq!((&f["early"], &f["late"]), (&json!("1970-02-26"), &json!("1970-04-09")), "{f}");
    assert_eq!(f["more_hands"], json!({ "now": 4, "before": 1 }));
    assert_eq!(now["slip"]["late"]["at_least"], json!(0));

    o.ok("tickets.put_off", json!({ "ticket": rest[7], "until": 80 * DAY }));
    let f = get()["forecast"].clone();
    assert_eq!((&f["early"], &f["not_before"]), (&json!("1970-03-22"), &json!("1970-03-22")));
}

/// PLAN-9: whoever leads a goal hears once that its target will not hold, with what they can do, and
/// again only if it gets much later. It leaves them once they say that the target stays, move it, or it
/// can be in time again.
#[test]
fn whoever_leads_a_goal_hears_once_that_its_target_will_not_hold() {
    let o = Org::new();
    let (rosa, omar) = (o.person("Rosa"), o.person("Omar"));
    for m in [&rosa, &omar] {
        o.ok("access.add_to_team", json!({ "team": "core", "member": m.member }));
    }
    o.now.set(DAY * 9 / 10);
    // The 41st day after the clock begins.
    let p = o.project("Tax", json!({ "state": "active", "target": "1970-02-11", "lead": rosa.member }));
    let done: Vec<String> = (0..8).map(|i| o.ticket(&format!("Part {i}"), json!({ "project": p }))).collect();
    let left: Vec<String> = (0..2).map(|i| o.ticket(&format!("Left {i}"), json!({ "project": p }))).collect();
    for (i, t) in done.iter().enumerate() {
        o.now.set(i as u64 * DAY * 7 / 2 + 2 * DAY);
        o.finish(t);
    }
    let on = |day: u64| {
        // Each day by itself, because a bell rings for one day.
        while o.now.get() / DAY < day {
            o.now.set((o.now.get() / DAY + 1) * DAY + 5);
            o.advance();
        }
    };
    let told = |who: &Actor| -> Vec<String> {
        o.advance();
        let all = o.at(who, "inbox.list", json!({})).unwrap();
        let of = |i: &Value| list(&i["notifications"]).iter().map(|n| text(&n["what"])).collect::<Vec<_>>();
        list(&all["items"]).iter().filter(|i| i["about"] == json!(format!("project:{p}"))).flat_map(of).collect()
    };
    let needs = |who: &Actor| -> Vec<Value> {
        let all = o.at(who, "home.show", json!({})).unwrap();
        let late = |n: &&Value| n["title"].as_str().is_some_and(|t| t.starts_with("Late: "));
        list(&all["needs"]).iter().filter(late).cloned().collect()
    };
    on(28);
    assert_eq!((told(&rosa), needs(&rosa)), (vec![], vec![]), "it can still be in time");
    // Someone adds as much again as was there.
    for i in 0..10 {
        o.ticket(&format!("More {i}"), json!({ "project": p }));
    }
    // Somebody is at it, so that it is not stuck.
    let busy = |days: u64| {
        for _ in 0..days {
            on(o.now.get() / DAY + 1);
            let _ = o.at(&omar, "tickets.release", json!({ "ticket": left[0] }));
            o.at(&omar, "tickets.claim", json!({ "ticket": left[0], "minutes": 1440 })).unwrap();
        }
    };
    busy(1);
    let what = "This goal cannot be done by its target any more, even if the coming weeks go well.";
    assert_eq!(told(&rosa), [what]);
    let need = &needs(&rosa)[0];
    let says = text(&need["what"]);
    assert!(says.contains("days late, even if the coming weeks go well."), "{says}");
    assert!(says.ends_with("It grew from 10 to 20 tickets after it began."), "{says}");
    assert_eq!((&need["due"], &need["actions"][0]["op"]), (&json!("1970-02-11"), &json!("projects.keep_target")));
    assert_eq!((told(&omar), needs(&omar)), (vec![], vec![]), "it is not theirs");
    let times = || {
        o.advance();
        let all = o.at(&rosa, "inbox.list", json!({})).unwrap();
        let of = |i: &Value| list(&i["notifications"])[0]["times"].as_u64();
        list(&all["items"]).iter().find(|i| i["about"] == json!(format!("project:{p}"))).and_then(of)
    };
    // The next days say nothing new.
    busy(3);
    assert_eq!((times(), needs(&rosa).len()), (Some(1), 1));

    // It stays as it is, and that settles it, but everyone still sees that it is late.
    let program = o.at(&omar, "projects.keep_target", json!({ "project": p })).unwrap_err();
    assert_eq!(program.code, op::RefusalCode::NeedsPerson, "a program with a token of theirs is not them");
    o.at(&here(&omar), "projects.keep_target", json!({ "project": p })).unwrap();
    assert_eq!((times(), needs(&rosa).len()), (None, 0));
    let shown = o.ok("projects.get", json!({ "project": p }));
    assert_eq!(shown["kept"]["by"]["member"], json!(omar.member));
    assert!(shown["slip"]["late"]["at_least"].as_u64().unwrap() > 0);
    busy(3);
    assert_eq!(times(), None);
    // Much later, it is said again.
    busy(70);
    assert_eq!((times(), needs(&rosa).len()), (Some(1), 1));

    // Another day begins anew: it can hold, so nothing needs them.
    o.at(&rosa, "projects.edit", json!({ "project": p, "target": "1970-12-31" })).unwrap();
    assert_eq!((times(), needs(&rosa).len()), (None, 0));
    busy(2);
    assert_eq!((times(), needs(&rosa).len()), (None, 0));
    assert!(o.no("projects.keep_target", json!({ "project": p })).contains("can still be done by its target"));
    // And one that cannot hold is said, until enough is left out.
    o.at(&rosa, "projects.edit", json!({ "project": p, "target": "1970-04-01" })).unwrap();
    busy(1);
    assert_eq!((times(), needs(&rosa).len()), (Some(1), 1));
    o.ok("projects.edit", json!({ "project": p, "state": "cancelled" }));
    assert_eq!((told(&rosa), needs(&rosa).len()), (vec!["This project ended.".to_owned()], 0));
}

/// PLAN-7: a goal says whether what it waits for waits for whoever reads it.
#[test]
fn a_goal_says_whether_it_waits_for_whoever_reads() {
    let o = Org::new();
    let (rosa, omar) = (o.person("Rosa"), o.person("Omar"));
    for m in [&rosa, &omar] {
        o.ok("access.add_to_team", json!({ "team": "core", "member": m.member }));
    }
    let p = o.project("Refunds", json!({ "state": "active", "lead": rosa.member }));
    let t = o.ticket("Limit", json!({ "project": p }));
    let ask = json!({ "conversation": format!("ticket:{t}"), "question": "How much?", "options": [{ "label": "20" }, { "label": "50" }], "ask": [rosa.member], "about": [format!("ticket:{t}")] });
    let d = text(&o.ok("decisions.ask", ask)["id"]);
    let now = |who: &Actor| o.at(who, "projects.get", json!({ "project": p })).unwrap()["now"].clone();
    let it = json!([format!("decision:{d}")]);
    assert_eq!((&now(&rosa)["waits_for"], &now(&rosa)["for_you"]), (&it, &it));
    assert_eq!((&now(&omar)["waits_for"], &now(&omar)["for_you"]), (&it, &Value::Null));
}
