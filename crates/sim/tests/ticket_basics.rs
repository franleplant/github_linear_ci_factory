//! What a ticket is and how work goes from hand to hand, one test for each requirement that
//! nothing else states on its own (TKT-1 to TKT-14, TKT-19, PLAN-1).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::world;
use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::Arc;
use tickets::model::{Outside, OutsideKind, Pull, PullState};

const MINUTE: u64 = 60_000;

/// Something the product does by itself.
type Change = Box<dyn FnOnce(&mut Tx) -> Result<(), Fault> + Send>;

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
    /// Someone who can write to the team `core`.
    fn joins(&self, name: &str, kind: &str) -> Actor {
        let id = text(&self.ok("access.add_member", json!({ "name": name, "kind": kind }))["id"]);
        self.ok("access.add_to_team", json!({ "team": "core", "member": id }));
        Actor::member(&id, "web")
    }
    fn ticket(&self, title: &str, set: Value) -> String {
        let mut input = json!({ "team": "core", "title": title, "unrelated": true });
        input.as_object_mut().unwrap().extend(set.as_object().unwrap().clone());
        text(&self.ok("tickets.create", input)["id"])
    }
    fn detail(&self, id: &str) -> Value {
        self.ok("tickets.get", json!({ "ticket": id }))
    }
    fn is_ready(&self, id: &str) -> bool {
        self.detail(id)["ready"] == json!(true)
    }
    fn link(&self, ticket: &str, kind: &str, other: &str) {
        self.ok("tickets.link", json!({ "ticket": ticket, "kind": kind, "other": other }));
    }
    fn flow(&self, change: impl FnOnce(&mut Value)) {
        let mut f = self.ok("teams.workflow", json!({ "team": "core" }));
        change(&mut f);
        self.ok("teams.set_workflow", f);
    }
    fn finish(&self, id: &str) {
        self.ok("tickets.finish", json!({ "ticket": id, "anyway": "It is done" }));
    }
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_else(|| panic!("a text, not {v}")).into()
}
fn found(v: &Value, key: &str) -> Vec<String> {
    v.as_array().unwrap_or_else(|| panic!("a list, not {v}")).iter().map(|x| text(&x[key])).collect()
}

#[test]
fn a_ticket_has_everything_it_should_and_the_teams_own_fields() {
    let o = Org::new();
    let sam = o.owner.clone();
    o.flow(|f| {
        f["fields"] = json!([
            { "id": "customer", "name": "Customer", "type": "text" },
            { "id": "cost", "name": "Cost", "type": "number" },
            { "id": "seen", "name": "Seen on", "type": "date" },
            { "id": "paid", "name": "Paid", "type": "flag" },
            { "id": "size", "name": "Size", "type": "choice", "options": ["small", "large"] },
            { "id": "contact", "name": "Contact", "type": "member" },
        ]);
    });
    let own =
        json!({ "customer": "Ada", "cost": 12.5, "seen": "2027-01-02", "paid": true, "size": "large", "contact": sam });
    let set = json!({
        "description": "Why", "type": "bug", "priority": 1, "assignee": sam, "labels": ["api"], "estimate": 3,
        "start": "2027-01-01", "due": "2027-02-01", "criteria": ["It works", "It is fast"], "fields": own,
    });
    let id = o.ticket("Fix it", set.clone());
    let t = o.detail(&id)["ticket"].clone();
    for k in ["description", "type", "priority", "assignee", "labels", "estimate", "start", "due", "fields"] {
        assert_eq!(t[k], set[k], "{k}");
    }
    assert_eq!((&t["title"], &t["status"]), (&json!("Fix it"), &json!("not_started")));
    assert_eq!(found(&t["criteria"], "text"), ["It works", "It is fast"]);

    // Each field holds only what its type allows.
    for (field, wrong) in [
        ("customer", json!(1)),
        ("cost", json!("much")),
        ("seen", json!("2027-02-30")),
        ("paid", json!("yes")),
        ("size", json!("huge")),
        ("contact", json!("nobody")),
        ("other", json!("x")),
    ] {
        o.no("tickets.update", json!({ "ticket": id, "fields": { field: wrong } }));
    }
    assert_eq!(o.detail(&id)["ticket"]["fields"], own);
    // Everything that happened to it, latest first.
    o.ok("tickets.update", json!({ "ticket": id, "priority": 0 }));
    let history = o.ok("tickets.history", json!({ "ticket": id }));
    let kinds: Vec<_> = history.as_array().unwrap().iter().map(|h| text(&h["event"]["kind"])).collect();
    assert_eq!(kinds, ["ticket.changed", "ticket.assigned", "ticket.labelled", "ticket.created"]);
}

#[test]
fn a_team_starts_with_five_types_and_adds_its_own() {
    let o = Org::new();
    let types = |o: &Org| found(&o.ok("teams.workflow", json!({ "team": "core" }))["types"], "id");
    assert_eq!(types(&o), ["task", "bug", "feature", "epic", "chore"]);
    for t in types(&o) {
        o.ticket("One", json!({ "type": t }));
    }
    let risk = json!({ "team": "core", "title": "Leak", "type": "risk" });
    o.no("tickets.create", risk.clone());
    o.flow(|f| f["types"].as_array_mut().unwrap().push(json!({ "id": "risk", "name": "Risk" })));
    assert_eq!(o.ok("tickets.create", risk)["type"], "risk");
}

#[test]
fn an_identifier_is_short_unique_and_stays_when_a_ticket_moves() {
    let o = Org::new();
    let ids: Vec<String> = (0..500).map(|n| o.ticket(&format!("Ticket {n}"), json!({}))).collect();
    assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), 500);
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
    assert!(ids.iter().all(|i| (5..=6).contains(&i.len()) && i.chars().all(plain)), "{ids:?}");
    // `#46661` is read as a pull request and `#facade` as a color, so none is only digits or only letters.
    assert!(ids.iter().all(|i| tickets::ops::is_short_id(i)), "{ids:?}");
    // A ticket that moves is found under the name it always had.
    o.ok("access.create_team", json!({ "handle": "ops", "name": "Ops" }));
    o.ok("tickets.move", json!({ "ticket": ids[0], "team": "ops" }));
    assert_eq!(o.detail(&ids[0])["ticket"]["team"], "ops");
}

#[test]
fn only_blocking_and_parts_hold_a_ticket_up() {
    let o = Org::new();
    for (kind, holds) in
        [("blocked_by", true), ("child_of", false), ("found_while", false), ("related_to", false), ("replaces", false)]
    {
        let (a, b) = (o.ticket("A", json!({})), o.ticket("B", json!({})));
        o.link(&a, kind, &b);
        assert_eq!((o.is_ready(&a), o.is_ready(&b)), (!holds, kind != "child_of"), "{kind}");
        if holds {
            o.finish(&b);
            assert!(o.is_ready(&a));
            continue;
        }
        if kind == "child_of" {
            // The whole waits for its part.
            assert_eq!(found(&o.detail(&b)["children"], "id"), std::slice::from_ref(&a));
            o.finish(&a);
            assert!(o.is_ready(&b));
            continue;
        }
        // It can be seen from both ends.
        for (one, other, outgoing) in [(&a, &b, true), (&b, &a, false)] {
            let r = o.detail(one)["relations"][0].clone();
            assert_eq!(
                (&r["kind"], &r["outgoing"], &r["ticket"]["id"]),
                (&json!(kind), &json!(outgoing), &json!(other))
            );
        }
    }
    // A duplicate is closed, and finished once the one it repeats is.
    let (one, again, after) = (o.ticket("One", json!({})), o.ticket("Again", json!({})), o.ticket("After", json!({})));
    o.link(&after, "blocked_by", &again);
    o.link(&again, "duplicate_of", &one);
    assert_eq!(o.detail(&again)["ticket"]["category"], "duplicate");
    assert!(!o.is_ready(&after));
    o.finish(&one);
    assert!(o.is_ready(&after));
}

#[test]
fn a_ticket_waits_on_dates_changes_runs_decisions_and_other_teams() {
    let o = Org::new();
    let place = Scope::team("core");
    let pull = |state: PullState| Pull {
        id: "12".into(),
        scope: place.clone(),
        title: "Change it".into(),
        branch: "change".into(),
        state,
        counts: true,
        closes: vec![],
        after: vec![],
        needs_work: false,
        waiting_since: None,
        given_back_at: None,
        merged: None,
    };
    let outside = |kind: OutsideKind, finished: bool| Outside {
        kind,
        id: "7".into(),
        scope: place.clone(),
        name: "Which one?".into(),
        finished,
        outcome: None,
        about: vec![],
        origin: None,
        finished_at: None,
        began_at: None,
        replaced_by: None,
    };
    let system = |f: Change| {
        o.engine.system("r", "the other areas", o.now.get(), move |tx| f(tx).map(|()| Value::Null)).unwrap();
    };
    let report = |p: Pull| system(Box::new(move |tx| tickets::outside::pull_changed(tx, p, None)));
    let tell = |x: Outside| system(Box::new(move |tx| tickets::outside::changed(tx, x)));
    report(pull(PullState::Open));
    tell(outside(OutsideKind::Run, false));
    tell(outside(OutsideKind::Decision, false));

    let waits = |kind: &str, other: &str| {
        let t = o.ticket(kind, json!({}));
        o.link(&t, kind, other);
        assert!(!o.is_ready(&t), "{kind}");
        assert_eq!(o.ok("tickets.why", json!({ "ticket": t }))["waits_on"].as_array().unwrap().len(), 1, "{kind}");
        t
    };
    let (on_pull, on_run, on_decision) = (waits("pull_request", "12"), waits("run", "7"), waits("decision", "7"));
    report(pull(PullState::Merged));
    assert_eq!((o.is_ready(&on_pull), o.is_ready(&on_run), o.is_ready(&on_decision)), (true, false, false));
    tell(outside(OutsideKind::Run, true));
    assert_eq!((o.is_ready(&on_run), o.is_ready(&on_decision)), (true, false));
    tell(outside(OutsideKind::Decision, true));
    assert!(o.is_ready(&on_decision));

    o.ok("access.create_team", json!({ "handle": "ops", "name": "Ops" }));
    let theirs = text(&o.ok("tickets.create", json!({ "team": "ops", "title": "Theirs", "unrelated": true }))["id"]);
    let ours = waits("blocked_by", &theirs);
    o.finish(&theirs);
    assert!(o.is_ready(&ours));

    // A date comes by itself.
    let later = o.ticket("Later", json!({}));
    o.ok("tickets.put_off", json!({ "ticket": later, "until": 5000 }));
    assert!(!o.is_ready(&later));
    o.now.set(5001);
    assert!(o.is_ready(&later));
}

#[test]
fn why_a_ticket_is_not_ready_is_said_directly_and_at_the_root() {
    let o = Org::new();
    let all: Vec<String> = ["Top", "Middle", "Bottom", "Aside"].iter().map(|t| o.ticket(t, json!({}))).collect();
    o.link(&all[0], "blocked_by", &all[1]);
    o.link(&all[1], "blocked_by", &all[2]);
    o.link(&all[1], "blocked_by", &all[3]);
    let why = o.ok("tickets.why", json!({ "ticket": all[0] }));
    assert_eq!(why["ready"], false);
    let titles = |v: &Value| v.as_array().unwrap().iter().map(|x| text(&x["title"])).collect::<BTreeSet<_>>();
    assert_eq!(titles(&why["waits_on"]), BTreeSet::from(["Middle".into()]));
    assert_eq!(titles(&why["roots"]), BTreeSet::from(["Bottom".into(), "Aside".into()]));
    let free = o.ok("tickets.why", json!({ "ticket": all[2] }));
    assert_eq!((&free["ready"], &free["waits_on"]), (&json!(true), &json!([])));
}

#[test]
fn a_lease_is_kept_by_working_and_ends_by_itself_with_its_notes_left() {
    let o = Org::new();
    let (bot, other, ana) = (o.joins("Bot", "agent"), o.joins("Other", "agent"), o.joins("Ana", "person"));
    let id = o.ticket("Work", json!({}));
    let epoch = o.at(&bot, "tickets.claim", json!({ "ticket": id })).unwrap()["hold"]["epoch"].clone();
    // Whoever comes second is told who has it.
    let refused = o.at(&other, "tickets.claim", json!({ "ticket": id })).unwrap_err();
    assert!(refused.message.contains("Bot"), "{}", refused.message);
    // Every note is a sign of life, so 25 minutes twice are not too long.
    for (at, next) in [(25, "Look at B"), (50, "Look at C")] {
        o.now.set(at * MINUTE);
        o.at(&bot, "tickets.note", json!({ "ticket": id, "epoch": epoch, "findings": "A is fine", "next": next }))
            .unwrap();
    }
    o.now.set(79 * MINUTE);
    assert!(!o.is_ready(&id));
    o.now.set(81 * MINUTE);
    assert!(o.is_ready(&id));
    // The next one starts from the latest note, and the one before is shut out.
    let next = o.at(&other, "tickets.claim_next", json!({ "team": "core" })).unwrap();
    assert_eq!(next["ticket"]["id"], json!(id));
    let d = o.detail(&id);
    assert_eq!((&d["note"]["next"], &d["note"]["findings"]), (&json!("Look at C"), &json!("A is fine")));
    let late = json!({ "ticket": id, "epoch": epoch, "progress": "Still here" });
    assert!(o.at(&bot, "tickets.note", late).unwrap_err().message.contains("Other"));

    // Someone who manages the team takes it over, and has to say why.
    let over = json!({ "ticket": id, "to": ana.member, "reason": "" });
    o.no("tickets.take_over", over);
    let over = json!({ "ticket": id, "to": ana.member, "reason": "It is urgent" });
    assert!(o.at(&bot, "tickets.take_over", over.clone()).is_err());
    assert_eq!(o.ok("tickets.take_over", over)["hold"]["holder"], json!(ana.member));
    // A person's hold does not run out, unless the team wants that.
    o.now.set(100 * 24 * 60 * MINUTE);
    assert!(!o.is_ready(&id));
    o.flow(|f| f["person_minutes"] = json!(60));
    let second = o.ticket("Second", json!({}));
    o.at(&ana, "tickets.claim", json!({ "ticket": second })).unwrap();
    o.now.set(o.now.get() + 61 * MINUTE);
    assert!(o.is_ready(&second));
}

#[test]
fn a_ticket_made_while_working_is_linked_to_that_work() {
    let o = Org::new();
    let bot = o.joins("Bot", "agent");
    let work = o.ticket("Work", json!({}));
    o.at(&bot, "tickets.claim", json!({ "ticket": work })).unwrap();
    let new = |set: Value| {
        let mut input = json!({ "team": "core", "title": "Found" });
        input.as_object_mut().unwrap().extend(set.as_object().unwrap().clone());
        text(&o.at(&bot, "tickets.create", input).unwrap()["id"])
    };
    let r = o.detail(&new(json!({})))["relations"].clone();
    assert_eq!((&r[0]["kind"], &r[0]["ticket"]["id"]), (&json!("found_while"), &json!(work)));
    // It holds nothing up, a part of the work is not something found, and one can say it is not.
    assert_eq!(o.detail(&work)["ticket"]["waiting"], false);
    assert_eq!(o.detail(&new(json!({ "parent": work })))["relations"], json!([]));
    assert_eq!(o.detail(&new(json!({ "unrelated": true })))["relations"], json!([]));
}

#[test]
fn a_temporary_ticket_is_out_of_sight_and_leaves_a_line() {
    let o = Org::new();
    let bot = o.joins("Bot", "agent");
    let whole = o.ticket("Whole", json!({}));
    let ask = |op: &str, input: Value| o.at(&bot, op, input).unwrap();
    let step =
        ask("tickets.create", json!({ "team": "core", "title": "Try it", "parent": whole, "temporary_hours": 2 }));
    let step = text(&step["id"]);
    let shown = o.ok("tickets.list", json!({ "team": "core" }));
    assert_eq!(found(&shown["items"], "id"), std::slice::from_ref(&whole));
    let epoch = ask("tickets.claim", json!({ "ticket": step }))["hold"]["epoch"].clone();
    ask("tickets.note", json!({ "ticket": step, "epoch": epoch, "findings": "It works on Tuesdays" }));
    ask("tickets.finish", json!({ "ticket": step, "epoch": epoch }));
    o.now.set(2 * 60 * MINUTE + 11);
    while o.engine.ring("r", "tickets.temporary", o.now.get()).unwrap() {}
    assert!(o.at(&o.me(), "tickets.get", json!({ "ticket": step })).is_err());
    let left = o.detail(&whole)["steps"][0].clone();
    assert_eq!((&left["title"], &left["outcome"]), (&json!("Try it"), &json!("It works on Tuesdays")));
    o.no("tickets.create", json!({ "team": "core", "title": "Alone", "temporary_hours": 2 }));
}

#[test]
fn a_team_has_its_own_statuses_within_the_fixed_ones() {
    let o = Org::new();
    let design = json!({ "id": "design", "name": "In design", "category": "in_progress" });
    o.flow(|f| f["statuses"].as_array_mut().unwrap().insert(4, design));
    let id = o.ticket("Draw it", json!({}));
    let t = o.ok("tickets.set_status", json!({ "ticket": id, "status": "design" }));
    assert_eq!((&t["status"], &t["category"]), (&json!("design"), &json!("in_progress")));
    // Every fixed category keeps at least one, so everything that happens by itself has a place.
    let mut f = o.ok("teams.workflow", json!({ "team": "core" }));
    f["statuses"].as_array_mut().unwrap().retain(|s| s["category"] != "in_review");
    o.no("teams.set_workflow", f);
    // Whoever sends back what they read replaces nothing that someone changed since.
    let read = o.ok("teams.workflow", json!({ "team": "core" }));
    o.ok("teams.set_workflow", read.clone());
    assert!(o.no("teams.set_workflow", read).contains("since you read it"));
    // What is in the backlog is accepted and never ready.
    let wish = o.ticket("Wish", json!({ "backlog": true }));
    assert!(!o.is_ready(&wish));
    let next = o.ok("tickets.ready", json!({ "team": "core" }));
    assert_eq!(found(&next["tickets"], "id"), Vec::<String>::new());
    o.ok("tickets.set_status", json!({ "ticket": wish, "status": "not_started" }));
    assert!(o.is_ready(&wish));
}

/// TKT-9: each request is compared with an answer worked out the simple way, by looking at every
/// ticket.
#[test]
fn ready_work_is_exactly_what_fits_in_the_order_it_says() {
    let o = Org::new();
    let (ada, bob) = (o.joins("Ada", "agent"), o.joins("Bob", "agent"));
    // A spread of everything a request can ask about.
    let mut made = Vec::new();
    for n in 0..60_usize {
        o.now.set(10 + n as u64);
        let assignee = [Value::Null, Value::Null, json!(ada.member), json!(bob.member)][n % 4].clone();
        let labels: Vec<&str> =
            ["ui", "slow"].into_iter().enumerate().filter(|(i, _)| n >> i & 1 == 1).map(|l| l.1).collect();
        let needs: Vec<&str> =
            ["rust", "sql"].into_iter().enumerate().filter(|(i, _)| (n / 3) >> i & 1 == 1).map(|l| l.1).collect();
        let place = ["shop", "site"][n / 5 % 2];
        let set = json!({
            "priority": n * 7 % 5, "assignee": assignee, "labels": labels, "needs": needs,
            "repositories": [place],
        });
        made.push((o.ticket(&format!("Work {n}"), set.clone()), set));
    }
    // Some of it cannot be started, each for another reason.
    let far = o.now.get() + 1_000_000;
    o.ok("tickets.claim", json!({ "ticket": made[4].0 }));
    o.ok("tickets.put_off", json!({ "ticket": made[5].0, "until": far }));
    o.link(&made[8].0, "blocked_by", &made[9].0);
    let out = [4, 5, 8];

    let mut compared = 0;
    for who in [&ada, &bob] {
        for (repository, label, abilities, limit) in (0..54_usize).map(|n| {
            let repository = [None, Some("shop"), Some("site")][n % 3];
            let label = [None, Some("ui"), Some("slow")][n / 3 % 3];
            let abilities = [None, Some(json!([])), Some(json!(["rust"]))][n / 9 % 3].clone();
            (repository, label, abilities, [3, 100][n / 27])
        }) {
            let fits = |t: &Value| {
                let has = |field: &str, x: &Value| t[field].as_array().unwrap().contains(x);
                let can = |a: &Value| t["needs"].as_array().unwrap().iter().all(|n| a.as_array().unwrap().contains(n));
                repository.is_none_or(|r| has("repositories", &json!(r)))
                    && label.is_none_or(|l| has("labels", &json!(l)))
                    && abilities.as_ref().is_none_or(can)
                    && (t["assignee"].is_null() || t["assignee"] == json!(who.member))
            };
            let mut right: Vec<_> = made.iter().enumerate().filter(|(n, (_, t))| !out.contains(n) && fits(t)).collect();
            right.sort_by_key(|(n, (_, t))| (t["priority"].as_u64(), *n));
            let right: Vec<String> = right.into_iter().take(limit).map(|(_, (id, _))| id.clone()).collect();

            let labels: Vec<&str> = label.into_iter().collect();
            let input = json!({
                "team": "core", "repository": repository, "labels": labels, "abilities": abilities, "limit": limit,
            });
            let answer = o.at(who, "tickets.ready", input.clone()).unwrap();
            assert_eq!(found(&answer["tickets"], "id"), right, "{input}");
            assert!(answer["order"].as_str().unwrap().starts_with("Most urgent first, then oldest."));
            compared += right.len();
        }
    }
    assert!(compared > 300, "the requests have to find something: {compared}");
}

#[test]
fn an_agent_with_one_team_gives_its_tickets_to_those_who_work_there_and_to_nobody_else() {
    let o = Org::new();
    let (planner, builder) = (o.joins("Planner", "agent"), o.joins("Builder", "agent"));
    // Someone of the same organization who cannot read this team.
    let guest = text(&o.ok("access.add_member", json!({ "name": "Guest", "kind": "person" }))["id"]);
    o.ok("access.set_role", json!({ "member": guest, "role": "guest" }));
    let only = Caps { places: [(Scope::team("core"), Level::Write)].into(), ..Caps::only(Level::None) };
    let planner = Actor { caps: vec![only], ..planner };
    let t = o.ticket("Mend the scale", json!({}));
    o.at(&planner, "tickets.update", json!({ "ticket": t, "assignee": builder.member })).unwrap();
    assert_eq!(o.detail(&t)["ticket"]["assignee"], json!(builder.member));
    // The same words as for someone who does not exist, so it tells nothing about them.
    let said = |id: &str| o.at(&planner, "tickets.update", json!({ "ticket": t, "assignee": id })).unwrap_err().message;
    assert_eq!(said(&guest), said("nobody"));
}
