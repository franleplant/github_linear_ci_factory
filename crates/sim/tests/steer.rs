//! Steering the work of many agents at once (FAC-34).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::world;
use std::cell::Cell;
use std::sync::Arc;

const MINUTE: u64 = 60_000;

struct Org {
    engine: Engine,
    boss: Actor,
    now: Cell<u64>,
}
impl Org {
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
        Org { engine, boss, now: Cell::new(1_000 * MINUTE) }
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Refusal> {
        world::ask(&self.engine, "r", who, op, input, None, self.now.get()).map(|r| r.output).map_err(|f| match f {
            Fault::Refused(r) => r,
            other => panic!("{op}: {other:?}"),
        })
    }
    fn ok(&self, who: &Actor, op: &str, input: Value) -> Value {
        self.ask(who, op, input).unwrap_or_else(|r| panic!("{op}: {} {}", r.message, r.detail))
    }
    fn no(&self, who: &Actor, op: &str, input: Value) -> String {
        self.ask(who, op, input).expect_err(op).message
    }
    fn id(&self, who: &Actor, op: &str, input: Value) -> String {
        self.ok(who, op, input)["id"].as_str().unwrap().into()
    }
    fn add(&self, name: &str, kind: &str) -> Actor {
        let id = self.id(&self.boss, "access.add_member", json!({ "name": name, "kind": kind }));
        Actor { in_person: kind == "person", ..Actor::member(&id, "mcp") }
    }
    fn give(&self, to: &Actor, place: &str, level: &str) {
        let input = json!({ "place": place, "to": { "member": to.member }, "level": level });
        self.ok(&self.boss, "access.give", input);
    }
    fn team(&self, handle: &str, visibility: &str) {
        let input = json!({ "name": handle, "handle": handle, "visibility": visibility });
        self.ok(&self.boss, "access.create_team", input);
    }
    fn ticket(&self, team: &str, title: &str, more: Value) -> String {
        let mut input = json!({ "team": team, "title": title });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.id(&self.boss, "tickets.create", input)
    }
    fn hold(&self, ticket: &str) -> Value {
        self.ok(&self.boss, "tickets.get", json!({ "ticket": ticket }))["ticket"]["hold"].clone()
    }
    fn later(&self, by: u64) {
        self.now.set(self.now.get() + by);
        while self.engine.registry().timers.keys().any(|k| self.engine.ring("r", k, self.now.get()).unwrap()) {}
    }
    /// A goal with one project in the core team.
    fn goal(&self) -> (String, String) {
        let goal = self.id(&self.boss, "initiatives.create", json!({ "name": "Grow", "teams": ["core"] }));
        let input = json!({ "name": "Shop", "teams": ["core"], "initiative": goal });
        let project = self.id(&self.boss, "projects.create", input);
        (format!("initiative:{goal}"), project)
    }
}

#[test]
fn a_paused_goal_keeps_what_agents_hold_and_starts_nothing_until_it_is_resumed() {
    let o = Org::new();
    let (scout, ada) = (o.add("Scout", "agent"), o.add("Ada", "person"));
    o.give(&scout, "team:core", "write");
    o.give(&ada, "team:core", "write");
    let (goal, project) = o.goal();
    let mine = o.ticket("core", "Held", json!({ "project": project }));
    let next = o.ticket("core", "Next", json!({ "project": project }));
    let other = o.ticket("core", "Not for the goal", json!({}));
    let hers = o.ticket("core", "Hers", json!({ "project": project }));
    o.ok(&scout, "tickets.claim", json!({ "ticket": mine }));
    o.ok(&ada, "tickets.claim", json!({ "ticket": hers }));

    let seen = o.ok(&o.boss, "fleet.covers", json!({ "of": goal, "kind": "pause" }));
    let titles: Vec<&str> = seen["work"].as_array().unwrap().iter().map(|w| w["title"].as_str().unwrap()).collect();
    assert_eq!((titles, &seen["asks"]), (vec!["Held", "Next"], &json!([])), "work of people is not in it");

    let pause = json!({ "of": goal, "kind": "pause", "why": "The goal changes" });
    assert!(o.no(&scout, "fleet.steer", pause.clone()).contains("Only a person"));
    let s = o.ok(&o.boss, "fleet.steer", pause);
    assert_eq!((&s["holds"], s["not_caught_up"].as_array().unwrap().len()), (&json!(true), 1));
    let which = json!({ "steering": s["steering"]["id"] });

    // Nothing new starts, and what is held cannot go on. Work for something else can, and so can people.
    assert!(o.no(&scout, "tickets.claim", json!({ "ticket": next })).contains("paused"));
    assert!(o.no(&scout, "tickets.finish", json!({ "ticket": mine, "epoch": 1 })).contains("paused"));
    let ready = |who: &Actor| {
        let all = o.ok(who, "tickets.ready", json!({ "team": "core" }))["tickets"].clone();
        all.as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(
        (ready(&scout), ready(&o.boss)),
        (vec!["Not for the goal".into()], vec!["Next".into(), "Not for the goal".into()])
    );
    o.ok(&ada, "tickets.finish", json!({ "ticket": hers, "epoch": 1 }));

    // It says where it stands, and keeps the ticket for as long as the pause lasts.
    o.later(MINUTE);
    o.ok(&scout, "tickets.note", json!({ "ticket": mine, "epoch": 1, "progress": "Half of it" }));
    assert_eq!(o.ok(&o.boss, "fleet.steering", which.clone())["not_caught_up"], json!([]));
    o.later(600 * MINUTE);
    assert_eq!(o.hold(&mine)["holder"], json!(scout.member));

    let s = o.ok(&o.boss, "fleet.resume", which.clone());
    assert_eq!((&s["holds"], &o.hold(&mine)["paused"]), (&json!(false), &Value::Null));
    assert!(o.no(&o.boss, "fleet.resume", which).contains("nothing to resume"));
    o.ok(&scout, "tickets.finish", json!({ "ticket": mine, "epoch": 1 }));
    o.ok(&scout, "tickets.claim", json!({ "ticket": next }));
    assert_eq!(o.hold(&other), Value::Null);
}

#[test]
fn a_hold_runs_on_from_where_it_was_when_the_time_of_a_pause_comes() {
    let o = Org::new();
    let scout = o.add("Scout", "agent");
    o.give(&scout, "team:core", "write");
    let t = o.ticket("core", "Held", json!({}));
    o.ok(&scout, "tickets.claim", json!({ "ticket": t, "minutes": 30 }));
    o.later(20 * MINUTE);
    let until = o.now.get() + 60 * MINUTE;
    let input = json!({ "of": "team:core", "kind": "pause", "why": "Lunch", "until": until });
    let s = o.ok(&o.boss, "fleet.steer", input);
    o.later(59 * MINUTE);
    assert_eq!(o.hold(&t)["holder"], json!(scout.member));
    o.later(MINUTE);
    let now = o.ok(&o.boss, "fleet.steering", json!({ "steering": s["steering"]["id"] }));
    assert_eq!((&now["holds"], &now["steering"]["ended_by"]), (&json!(false), &Value::Null));
    assert_eq!(o.hold(&t)["until"], json!(o.now.get() + 10 * MINUTE));
    o.later(10 * MINUTE);
    assert_eq!(o.hold(&t), Value::Null, "nothing else keeps it");
}

/// Two pauses that overlap: what both cover goes on only when neither is left.
#[test]
fn resuming_touches_only_what_no_other_pause_covers() {
    let o = Org::new();
    let scout = o.add("Scout", "agent");
    o.give(&scout, "team:core", "write");
    let (goal, project) = o.goal();
    let both = o.ticket("core", "Both", json!({ "project": project }));
    let one = o.ticket("core", "One", json!({}));
    for t in [&both, &one] {
        o.ok(&scout, "tickets.claim", json!({ "ticket": t }));
    }
    let pause = |of: &str| {
        let s = o.ok(&o.boss, "fleet.steer", json!({ "of": of, "kind": "pause", "why": "Wait" }));
        json!({ "steering": s["steering"]["id"] })
    };
    let (team, goal) = (pause("team:core"), pause(&goal));
    o.ok(&o.boss, "fleet.resume", team);
    assert_eq!((&o.hold(&one)["paused"], &o.hold(&both)["paused"]["by"]), (&Value::Null, &goal["steering"]));
    assert!(o.no(&scout, "tickets.finish", json!({ "ticket": both, "epoch": 1 })).contains("paused"));
    o.ok(&o.boss, "fleet.resume", goal);
    o.ok(&scout, "tickets.finish", json!({ "ticket": both, "epoch": 1 }));
}

#[test]
fn where_someone_does_not_manage_the_place_it_waits_for_whoever_does() {
    let o = Org::new();
    let (scout, ada, bo) = (o.add("Scout", "agent"), o.add("Ada", "person"), o.add("Bo", "person"));
    o.team("web", "organization");
    o.team("secret", "private");
    for team in ["team:core", "team:web", "team:secret"] {
        o.give(&scout, team, "write");
    }
    o.give(&ada, "team:core", "manage");
    o.give(&bo, "team:web", "manage");
    let input = json!({ "name": "Shop", "teams": ["core", "web", "secret"] });
    let project = o.id(&o.boss, "projects.create", input);
    // Bo is not in the project, and is still asked for a team of it.
    o.give(&ada, &format!("project:{project}"), "read");
    let on = json!({ "project": project });
    let (core, web, secret) = (
        o.ticket("core", "In core", on.clone()),
        o.ticket("web", "In web", on.clone()),
        o.ticket("secret", "Buy them", on),
    );
    for t in [&core, &web, &secret] {
        o.ok(&scout, "tickets.claim", json!({ "ticket": t }));
    }
    let of = format!("project:{project}");
    let seen = o.ok(&ada, "fleet.covers", json!({ "of": of, "kind": "pause" }));
    assert_eq!((&seen["asks"], &seen["asks_unseen"], &seen["unseen"]), (&json!(["team:web"]), &json!(1), &json!(1)));
    assert!(!seen.to_string().contains("Buy them") && !seen.to_string().contains("secret"));

    let s = o.ok(&ada, "fleet.steer", json!({ "of": of, "kind": "pause", "why": "Wait for the design" }));
    assert!(!s.to_string().contains("secret"), "{s}");
    let paused = |t: &str| o.hold(t)["paused"] != Value::Null;
    assert_eq!((paused(&core), paused(&web), paused(&secret)), (true, false, false));

    let answer = |agree: bool| json!({ "steering": s["steering"]["id"], "place": "team:web", "agree": agree });
    let needs = o.ok(&bo, "home.show", json!({})).to_string();
    assert!(needs.contains("Wait for the design"), "it is on the first page of whoever is asked: {needs}");
    o.no(&ada, "fleet.answer_steer", answer(true));
    o.ok(&bo, "fleet.answer_steer", answer(true));
    assert_eq!((paused(&core), paused(&web), paused(&secret)), (true, true, false));
    // Whoever manages the place can take that back, for the place alone.
    o.ok(&bo, "fleet.answer_steer", answer(false));
    assert_eq!((paused(&core), paused(&web), paused(&secret)), (true, false, false));
    assert!(o.no(&bo, "fleet.resume", json!({ "steering": s["steering"]["id"] })).contains("Whoever paused this"));
}

#[test]
fn stopping_gives_tickets_back_and_a_new_priority_leaves_those_of_people_alone() {
    let o = Org::new();
    let (scout, ada) = (o.add("Scout", "agent"), o.add("Ada", "person"));
    o.give(&scout, "team:core", "write");
    o.give(&ada, "team:core", "write");
    let (held, hers) = (o.ticket("core", "Held", json!({})), o.ticket("core", "Hers", json!({})));
    o.ok(&scout, "tickets.claim", json!({ "ticket": held }));
    o.ok(&ada, "tickets.claim", json!({ "ticket": hers }));
    let input = json!({ "of": "team:core", "kind": "priority", "priority": 0, "why": "The shop is down" });
    o.ok(&ada, "fleet.steer", input);
    let priority = |t: &str| o.ok(&o.boss, "tickets.get", json!({ "ticket": t }))["ticket"]["priority"].clone();
    assert_eq!((priority(&held), priority(&hers)), (json!(0), json!(2)));

    o.ok(&o.boss, "fleet.steer", json!({ "of": "team:core", "kind": "stop", "why": "Wrong way" }));
    assert_eq!((o.hold(&held), &o.hold(&hers)["holder"]), (Value::Null, &json!(ada.member)));
    // Stopping ends what goes on, and does not keep new work from starting.
    o.ok(&scout, "tickets.claim", json!({ "ticket": held }));
    assert_eq!(o.ok(&o.boss, "fleet.steerings", json!({}))["open"], json!([]));
}

/// Where someone does not manage the place, what is theirs is still theirs to pause (FAC-7).
#[test]
fn whoever_answers_for_an_agent_steers_it_where_they_do_not_manage_the_place() {
    let o = Org::new();
    let (scout, rover, ada) = (o.add("Scout", "agent"), o.add("Rover", "agent"), o.add("Ada", "person"));
    for agent in [&scout, &rover, &ada] {
        o.give(agent, "team:core", "write");
    }
    let sponsor = json!({ "agent": scout.member, "sponsor": { "member": ada.member } });
    o.ok(&o.boss, "access.set_sponsor", sponsor);
    let (hers, other) = (o.ticket("core", "Hers", json!({})), o.ticket("core", "Other", json!({})));
    o.ok(&scout, "tickets.claim", json!({ "ticket": hers }));
    o.ok(&rover, "tickets.claim", json!({ "ticket": other }));
    let seen = o.ok(&ada, "fleet.covers", json!({ "of": "team:core", "kind": "pause" }));
    let yours: Vec<_> = seen["work"].as_array().unwrap().iter().map(|w| (&w["title"], &w["yours"])).collect();
    assert_eq!(yours, vec![(&json!("Hers"), &json!(true)), (&json!("Other"), &json!(false))]);

    let s = o.ok(&ada, "fleet.steer", json!({ "of": "team:core", "kind": "pause", "why": "Wait" }));
    let paused = |t: &str| o.hold(t)["paused"] != Value::Null;
    assert_eq!((paused(&hers), paused(&other)), (true, false));
    assert!(o.no(&scout, "tickets.finish", json!({ "ticket": hers, "epoch": 1 })).contains("paused"));
    // Agreeing adds the rest, and taking that back leaves what is Ada's to decide.
    let answer = |agree: bool| json!({ "steering": s["steering"]["id"], "place": "team:core", "agree": agree });
    o.ok(&o.boss, "fleet.answer_steer", answer(true));
    assert_eq!((paused(&hers), paused(&other)), (true, true));
    o.ok(&o.boss, "fleet.answer_steer", answer(false));
    assert_eq!((paused(&hers), paused(&other)), (true, false));
    o.ok(&ada, "fleet.resume", json!({ "steering": s["steering"]["id"] }));
    o.ok(&scout, "tickets.finish", json!({ "ticket": hers, "epoch": 1 }));
}

#[test]
fn a_team_is_paused_with_the_teams_inside_it() {
    let o = Org::new();
    let scout = o.add("Scout", "agent");
    o.team("web", "organization");
    o.team("docs", "organization");
    o.give(&scout, "team:web", "write");
    o.give(&scout, "team:docs", "write");
    o.ok(&o.boss, "access.place_team", json!({ "team": "web", "inside": "core" }));
    let (inner, other) = (o.ticket("web", "Inner", json!({})), o.ticket("docs", "Other", json!({})));
    o.ok(&o.boss, "fleet.steer", json!({ "of": "team:core", "kind": "pause", "why": "Wait" }));
    assert!(o.no(&scout, "tickets.claim", json!({ "ticket": inner })).contains("paused"));
    o.ok(&scout, "tickets.claim", json!({ "ticket": other }));
}

/// One agent is steered in every place by whoever answers for it (FAC-34, LIFE-8).
#[test]
fn one_agent_is_paused_with_all_it_does_until_the_time_that_was_set() {
    let o = Org::new();
    let (scout, rover, ada) = (o.add("Scout", "agent"), o.add("Rover", "agent"), o.add("Ada", "person"));
    o.team("web", "organization");
    for agent in [&scout, &rover, &ada] {
        o.give(agent, "team:core", "write");
        o.give(agent, "team:web", "write");
    }
    let sponsor = json!({ "agent": scout.member, "sponsor": { "member": ada.member } });
    o.ok(&o.boss, "access.set_sponsor", sponsor);
    let (core, web) = (o.ticket("core", "In core", json!({})), o.ticket("web", "In web", json!({})));
    let (his, next) = (o.ticket("core", "His", json!({})), o.ticket("core", "Next", json!({})));
    for (who, t) in [(&scout, &core), (&scout, &web), (&rover, &his)] {
        o.ok(who, "tickets.claim", json!({ "ticket": t, "minutes": 30 }));
    }
    let of = format!("agent:{}", scout.member);
    let seen = o.ok(&ada, "fleet.covers", json!({ "of": of, "kind": "pause" }));
    let mut titles: Vec<_> = seen["work"].as_array().unwrap().iter().map(|w| w["title"].as_str().unwrap()).collect();
    titles.sort_unstable();
    assert_eq!((titles, &seen["asks"], &seen["itself"]), (vec!["In core", "In web"], &json!([]), &json!(true)));

    let until = o.now.get() + 60 * MINUTE;
    let pause = json!({ "of": of, "kind": "pause", "why": "It repeats itself", "until": until });
    let s = o.ok(&ada, "fleet.steer", pause);
    let which = json!({ "steering": s["steering"]["id"] });
    assert_eq!((&s["holds"], &s["not_caught_up"]), (&json!(true), &json!([])), "it cannot answer, so nobody waits");
    let paused = |t: &str| o.hold(t)["paused"] != Value::Null;
    assert_eq!((paused(&core), paused(&web), paused(&his)), (true, true, false));
    o.no(&scout, "tickets.claim", json!({ "ticket": next }));
    o.no(&scout, "tickets.comment", json!({ "ticket": core, "text": "Hello" }));
    // Another cause outlives it, and it keeps what it holds.
    o.ok(&o.boss, "agents.pause", json!({ "agent": scout.member, "why": "I look into it" }));
    o.later(60 * MINUTE);
    assert_eq!(o.ok(&ada, "fleet.steering", which)["holds"], json!(false));
    assert_eq!(o.hold(&core)["until"], json!(o.now.get() + 30 * MINUTE));
    o.no(&scout, "tickets.finish", json!({ "ticket": core, "epoch": 1 }));
    o.ok(&o.boss, "agents.resume", json!({ "agent": scout.member }));
    o.ok(&scout, "tickets.finish", json!({ "ticket": core, "epoch": 1 }));

    // The hold of the other one ran out meanwhile, as it was not paused.
    o.ok(&rover, "tickets.claim", json!({ "ticket": his }));
    o.ok(&ada, "fleet.steer", json!({ "of": of, "kind": "stop", "why": "Not this" }));
    assert_eq!((o.hold(&web), &o.hold(&his)["holder"]), (Value::Null, &json!(rover.member)));
    o.ok(&scout, "tickets.claim", json!({ "ticket": next }));
}

/// Whoever only manages a place steers an agent there, and asks for the rest.
#[test]
fn an_agent_of_someone_else_is_paused_only_where_one_manages_the_place() {
    let o = Org::new();
    let (scout, rover, ada) = (o.add("Scout", "agent"), o.add("Rover", "agent"), o.add("Ada", "person"));
    o.team("web", "organization");
    for agent in [&scout, &rover] {
        o.give(agent, "team:core", "write");
        o.give(agent, "team:web", "write");
    }
    o.give(&ada, "team:core", "manage");
    let of = format!("agent:{}", scout.member);
    let pause = json!({ "of": of, "kind": "pause", "why": "Wait" });
    assert!(o.no(&ada, "fleet.steer", pause.clone()).contains("works on nothing now"));
    let (core, web) = (o.ticket("core", "In core", json!({})), o.ticket("web", "In web", json!({})));
    let (next, there) = (o.ticket("core", "Next", json!({})), o.ticket("web", "There", json!({})));
    for t in [&core, &web] {
        o.ok(&scout, "tickets.claim", json!({ "ticket": t }));
    }
    let s = o.ok(&ada, "fleet.steer", pause);
    let paused = |t: &str| o.hold(t)["paused"] != Value::Null;
    assert_eq!((paused(&core), paused(&web)), (true, false));
    assert!(o.no(&scout, "tickets.claim", json!({ "ticket": next })).contains("paused"));
    o.ok(&rover, "tickets.claim", json!({ "ticket": next }));
    o.ok(&scout, "tickets.claim", json!({ "ticket": there }));
    let agree = json!({ "steering": s["steering"]["id"], "place": "team:web", "agree": true });
    o.ok(&o.boss, "fleet.answer_steer", agree);
    assert_eq!((paused(&core), paused(&web), paused(&there)), (true, true, true));
    o.ok(&ada, "fleet.resume", json!({ "steering": s["steering"]["id"] }));
    assert_eq!((paused(&core), paused(&web), paused(&there)), (false, false, false));
}
