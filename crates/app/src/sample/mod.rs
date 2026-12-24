//! The sample project (NAV-10): a small café that sells coffee and cake, with something real in each
//! area. It is made by the same operations that people and agents use, by whoever asked for it and
//! by an agent that is made for it, one step after the other. A server that stops in the middle
//! goes on where it was: each step has a key, so none happens twice.

use admin::start::{Changed, Has, Look, Sample, State};
use agents::providers::Provider;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use code::Repo;
use kernel::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const README: &str = include_str!("cafe/before/README.md");
const PAGE: &str = include_str!("cafe/before/index.html");
const PACKAGE: &str = include_str!("cafe/before/package.json");
const ORDER: [&str; 2] = [include_str!("cafe/before/src/order.js"), include_str!("cafe/after/src/order.js")];
const TESTS: [&str; 2] =
    [include_str!("cafe/before/test/order.test.js"), include_str!("cafe/after/test/order.test.js")];
/// What the tests of the change said, kept by `cafe/make.sh`.
const SAID: &str = include_str!("cafe/tests.xml");
const CHECK: &str = include_str!("cafe/check.toml");
const DOCUMENT: &str = include_str!("cafe/orders.md");
/// The branch with the agent's change.
const BRANCH: &str = "refuse-short-payment";

pub fn look() -> Look {
    Look(|v, sample| {
        let of_sample = sample.and_then(|s| s.made.get("repo"));
        let repos = v.list::<Repo>(&(), None, 20)?.items;
        Ok(Has {
            team: v.list::<Place>(&(), None, 200)?.items.iter().any(|p| p.scope.0.starts_with("team:")),
            repository: repos.iter().any(|r| Some(&r.id) != of_sample),
            provider: !v.list::<Provider>(&(), None, 1)?.items.is_empty(),
            agent: v.list::<Member>(&(), None, 200)?.items.iter().any(|m| m.active && m.is_agent()),
            merged: !v.by::<::pulls::model::Pull>("merged", &(), None, 1)?.items.is_empty(),
        })
    })
}

#[derive(Clone, Copy, PartialEq)]
enum By {
    /// Whoever asked for the sample.
    Them,
    /// The sample's agent.
    Agent,
}
/// One operation, and what of its answer the later ones need.
struct Step {
    by: By,
    op: &'static str,
    input: Value,
    keep: &'static [(&'static str, &'static str)],
}
fn step(by: By, op: &'static str, input: Value, keep: &'static [(&'static str, &'static str)]) -> Step {
    Step { by, op, input, keep }
}

/// What removing the sample leaves, for one that is made later.
const STAYS: [&str; 2] = ["team", "channel"];
/// How often the name for the repository was taken. That of a deleted one is kept for a while.
fn again(m: &BTreeMap<String, String>) -> usize {
    m.get(AGAIN).and_then(|n| n.parse().ok()).unwrap_or_default()
}
const AGAIN: &str = "again";
/// Only a person can decide this, so it is left out when a program asked for the sample.
const ACCEPT: &str = "evidence.set_policy";
/// What is made, in order. `m` has what the steps before it made.
fn making(n: usize, me: &str, m: &BTreeMap<String, String>) -> Option<Step> {
    use By::{Agent, Them};
    let id = |name: &str| m.get(name).cloned().unwrap_or_default();
    let (repo, project, channel) = (id("repo"), id("project"), id("channel"));
    let pull = id("pull").parse::<u64>().unwrap_or_default();
    let write = |path: &str, text: &str| json!({ "do": "write", "path": path, "text": text });
    let add = |path: &str, text: &str| json!({ "do": "add", "path": path, "text": text });
    let ticket = |title: &str, kind: &str, priority: u8, more: Value| {
        let mut t = json!({
            "team": "sample", "title": title, "type": kind, "priority": priority,
            "project": project, "repositories": [repo], "unrelated": true,
        });
        if let (Some(t), Value::Object(more)) = (t.as_object_mut(), more) {
            t.extend(more);
        }
        t
    };
    let give = |who: Value| json!({ "place": format!("repo:{repo}"), "to": who, "level": "write" });
    let post = |text: &str| json!({ "conversation": format!("channel:{channel}"), "text": text });
    // What the ticket says has to hold is what the change claims.
    let match_with = |criterion: &str, test: &str, reading: &str| {
        let input = json!({
            "repo": repo, "claim": format!("{}-{criterion}", id("ticket")), "check": format!("JUnit/{test}"),
            "reading": reading,
        });
        step(Agent, "evidence.link", input, &[])
    };
    Some(match n {
        // The team and the channel of a sample that was removed are still there.
        0 if !id("team").is_empty() => {
            step(Them, "access.change_team", json!({ "team": "sample", "name": "Sample café" }), &[])
        }
        0 => {
            let input = json!({ "name": "Sample café", "handle": "sample" });
            step(Them, "access.create_team", input, &[("team", "/scope")])
        }
        1 => {
            let about = "Adds up orders and works out the change. Part of the sample project.";
            let name = match again(m) {
                0 => "sample-cafe".to_owned(),
                n => format!("sample-cafe-{}", n + 1),
            };
            let input = json!({ "name": name, "description": about });
            step(Them, "code.create", input, &[("repo", "/id"), ("repo_name", "/name")])
        }
        2 => {
            let changes = [
                add("README.md", README),
                add("index.html", PAGE),
                add("package.json", PACKAGE),
                add("src/order.js", ORDER[0]),
                add("test/order.test.js", TESTS[0]),
            ];
            let input = json!({ "repo": repo, "message": "Add up orders and give change", "changes": changes });
            step(Them, "code.edit", input, &[("base", "/commit"), ("branch", "/branch")])
        }
        3 => {
            let about = "Works on the sample project. It needs no model, because all it does was written down before.";
            // What the one before it did stays under its name (LIFE-8).
            let name = match again(m) {
                0 => "Barista".to_owned(),
                n => format!("Barista {}", n + 1),
            };
            let input = json!({ "name": name, "kind": "agent", "about": about, "sponsor": { "member": me } });
            step(Them, "access.add_member", input, &[("agent", "/id")])
        }
        4 => step(Them, "access.give", give(json!({ "team": "sample" })), &[]),
        5 => step(Them, "access.give", give(json!({ "member": id("agent") })), &[]),
        6 => step(Them, "access.add_to_team", json!({ "team": "sample", "member": id("agent") }), &[]),
        7 => {
            let input = json!({
                "name": "Open the terrace", "teams": ["sample"], "state": "active",
                "goal": "Guests order and pay from their table outside.",
                "milestones": [{ "name": "Paying works" }, { "name": "Orders from the table" }],
            });
            step(Them, "projects.create", input, &[("project", "/id")])
        }
        8 => {
            let more = json!({
                "description": "Whoever pays 5.00 for something that costs 9.50 is told that their change is −4.50. The till has to refuse, and say how much is missing.",
                "criteria": ["Paying too little is refused, and the missing amount is named.", "Paying the exact price works as before."],
            });
            step(
                Them,
                "tickets.create",
                ticket("Refuse a payment that is too small", "bug", 1, more),
                &[("ticket", "/id"), ("refused", "/criteria/0/id"), ("exact", "/criteria/1/id")],
            )
        }
        9 => {
            let more = json!({ "description": "Milk, nuts and gluten, beside each thing on the menu." });
            step(
                Them,
                "tickets.create",
                ticket("Show allergens on the menu", "feature", 2, more),
                &[("allergens", "/id")],
            )
        }
        10 => {
            let more = json!({
                "description": "A code on each table opens the menu, and the order says which table it is for.",
                "blocked_by": [id("allergens")],
            });
            step(Them, "tickets.create", ticket("Order from the table", "feature", 2, more), &[("table", "/id")])
        }
        11 => {
            let more = json!({ "description": "How much was sold of each thing, for the end of the day." });
            step(Them, "tickets.create", ticket("Print what was sold today", "chore", 3, more), &[("total", "/id")])
        }
        12 if !channel.is_empty() => {
            step(Them, "chat.archive_channel", json!({ "channel": channel, "archived": false }), &[])
        }
        12 => {
            let input =
                json!({ "name": "sample-cafe", "purpose": "Everything about the sample café", "teams": ["sample"] });
            step(Them, "chat.create_channel", input, &[("channel", "/id")])
        }
        13 => {
            let text = format!(
                "A guest paid too little yesterday, and the till offered them change. See ticket:{}.",
                id("ticket")
            );
            step(Them, "chat.post", post(&text), &[])
        }
        14 => step(Agent, "tickets.claim", json!({ "ticket": id("ticket") }), &[]),
        15 => step(Agent, "chat.post", post("I take this one. The till will refuse and say how much is missing."), &[]),
        16 => {
            let changes = [write("src/order.js", ORDER[1]), write("test/order.test.js", TESTS[1])];
            let message = "Refuse a payment that is too small\n\nThe till worked out negative change. It says now how much is missing.";
            let input = json!({
                "repo": repo, "branch": id("branch"), "from": id("base"), "new_branch": BRANCH,
                "message": message, "changes": changes,
            });
            step(Agent, "code.edit", input, &[("head", "/commit")])
        }
        17 => {
            let input = json!({
                "repo": repo, "branch": BRANCH, "title": "Refuse a payment that is too small", "closes": [id("ticket")],
                "description": "`change` gave back a negative amount when too little was paid. It refuses now, and the page shows how much is missing. Paying the exact price works as before.",
                "unsure": { "assumed": ["Whoever pays too little should see how much is missing. The ticket only asks to refuse it."] },
            });
            step(Agent, "pulls.create", input, &[("pull", "/pull/id")])
        }
        18 => {
            let base64 = STANDARD.encode(SAID);
            step(Agent, "files.put", json!({ "name": "tests.xml", "base64": base64 }), &[("file", "/id")])
        }
        // The agent ran the tests itself, so the repository has to accept its word. The result stays
        // labelled as reported.
        19 => {
            let input = json!({
                "repo": repo, "settings": { "trusted": [{ "member": id("agent") }] },
                "reason": "The sample's agent ran its tests before the sample was made.",
            });
            step(Them, ACCEPT, input, &[])
        }
        20 => {
            let input = json!({
                "repo": repo, "commit": id("head"), "format": "junit", "files": [id("file")],
                "from": "The tests of the sample, run before it was made",
            });
            step(Agent, "evidence.submit", input, &[])
        }
        21 => match_with(
            &id("refused"),
            "paying too little is refused, for every amount up to the price",
            "For a price of 9.50 and every amount below it, the till refuses and names the difference.",
        ),
        22 => match_with(
            &id("exact"),
            "paying too little is refused, for every amount up to the price",
            "The same test pays exactly 9.50 for 9.50, which is accepted with nothing to give back.",
        ),
        23 => step(Agent, "pulls.ask_review", json!({ "pull": pull, "who": [{ "member": me }] }), &[]),
        24 => {
            let input = json!({ "title": "How orders work", "project": project, "text": DOCUMENT });
            step(Them, "documents.create", input, &[("document", "/id")])
        }
        25 => {
            let input = json!({ "place": "team:sample", "text": CHECK });
            step(Them, "workflows.save", input, &[("workflow", "/id")])
        }
        26 => {
            let input = json!({
                "conversation": format!("channel:{channel}"),
                "question": "Should the till round to the nearest five cents?",
                "options": [
                    { "label": "Yes, round", "consequence": "Nobody needs coins of one and two cents. A total can be two cents off." },
                    { "label": "No, stay exact", "consequence": "Totals stay as they are, and the till needs small coins." },
                ],
                "recommended": 0, "ask": [me], "about": [format!("ticket:{}", id("total"))],
            });
            step(Agent, "decisions.ask", input, &[("decision", "/id")])
        }
        _ => return None,
    })
}
/// How it is taken away again. What is gone already, because someone removed it by hand, is fine.
fn removing(n: usize, m: &BTreeMap<String, String>) -> Option<Step> {
    use By::{Agent, Them};
    let id = |name: &str| m.get(name).cloned().unwrap_or_default();
    let why = "The sample project was removed.";
    let cancel = |name: &str| json!({ "ticket": id(name), "reason": why });
    Some(match n {
        0 => step(Agent, "decisions.withdraw", json!({ "decision": id("decision") }), &[]),
        1 => step(Them, "workflows.remove", json!({ "workflow": id("workflow") }), &[]),
        2 => step(Them, "tickets.cancel", cancel("ticket"), &[]),
        3 => step(Them, "tickets.cancel", cancel("table"), &[]),
        4 => step(Them, "tickets.cancel", cancel("allergens"), &[]),
        5 => step(Them, "tickets.cancel", cancel("total"), &[]),
        6 => step(Them, "documents.archive", json!({ "document": id("document"), "archived": true }), &[]),
        7 => step(Them, "projects.edit", json!({ "project": id("project"), "state": "cancelled" }), &[]),
        8 => step(Them, "chat.archive_channel", json!({ "channel": id("channel"), "archived": true }), &[]),
        9 => step(Them, "code.delete", json!({ "repo": id("repo"), "confirm": id("repo_name") }), &[]),
        10 => step(Them, "access.remove_member", json!({ "member": id("agent"), "why": why }), &[]),
        _ => return None,
    })
}

/// Does the next step of the sample, if one is being made or removed.
pub fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let look = |v: &View| v.as_system("whether there is something to make", |v| v.get::<Sample>(&()));
    let Some(s) = engine.look(realm, Actor::nobody("system"), now, look)?.0.filter(Sample::moves) else {
        return Ok(false);
    };
    let is_new = s.state == State::Making;
    let step = if is_new { making(s.step, &s.by.member, &s.made) } else { removing(s.step, &s.made) };
    let Some(step) = step else {
        let state = if is_new { State::Ready } else { State::Removed };
        return keep(engine, realm, now, &s, state, BTreeMap::new());
    };
    let member = if step.by == By::Them { &s.by.member } else { s.made.get("agent").unwrap_or(&s.by.member) };
    let request = Request {
        actor: Actor { in_person: step.op == ACCEPT && s.in_person, ..Actor::member(member, "sample") },
        op: step.op.into(),
        input: step.input,
        // The same step of a sample that is made again later is another one.
        key: Some(format!("sample:{}:{is_new}:{}:{}", s.at, s.step, again(&s.made))),
        expect: None,
        preview: false,
    };
    let made = match engine.run(realm, request, now) {
        Ok(r) => step
            .keep
            .iter()
            .filter_map(|(name, at)| {
                let value = r.output.pointer(at)?;
                Some(((*name).to_owned(), value.as_str().map_or_else(|| value.to_string(), Into::into)))
            })
            .collect(),
        Err(Fault::Refused(_)) if !is_new || step.op == ACCEPT => BTreeMap::new(),
        // Then the same step is done again, with another name.
        Err(Fault::Refused(r))
            if step.op == "code.create" && r.code == op::RefusalCode::Conflict && again(&s.made) < 50 =>
        {
            let made = BTreeMap::from([(AGAIN.to_owned(), (again(&s.made) + 1).to_string())]);
            return keep(engine, realm, now, &s, s.state.clone(), made);
        }
        Err(Fault::Refused(r)) => {
            return keep(engine, realm, now, &s, State::Failed { why: r.message }, BTreeMap::new());
        }
        Err(e) => return Err(e),
    };
    keep(engine, realm, now, &s, s.state.clone(), made)
}
/// Notes how far it is, unless another server did.
fn keep(
    engine: &Engine,
    realm: &str,
    now: u64,
    was: &Sample,
    state: State,
    made: BTreeMap<String, String>,
) -> Result<bool, Fault> {
    let was = was.clone();
    engine.system(realm, "sample.step", now, move |tx| {
        if tx.get::<Sample>(&())?.as_ref() != Some(&was) {
            return Ok(Value::Null);
        }
        let on = state == was.state;
        let done = on && !made.contains_key(AGAIN);
        let mut next = Sample { step: was.step + usize::from(done), state, ..was };
        next.made.extend(made);
        if next.state == State::Removed {
            next.made.retain(|what, _| STAYS.contains(&what.as_str()));
        }
        tx.put(&next)?;
        if !on {
            tx.emit(&Scope::org(), "sample", &Changed { ready: next.state == State::Ready })?;
        }
        Ok(Value::Null)
    })?;
    Ok(true)
}
