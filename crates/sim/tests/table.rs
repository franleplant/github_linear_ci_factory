//! ACC-13 in real operations. Each row of the table in PRODUCT.md is tried with operations that do
//! what it says, in a public repository and a public team, by everyone the table tells apart, once
//! as a person who confirms and once as a program of theirs.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::flags::{Flag, FlagKind, Raised};
use files::store::Files;
use kernel::log::sha256_hex;
use kernel::op::RefusalCode;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault, Member, Request, Role, Scope};
use serde_json::{Value, json};
use sim::world::{self, Pushing};
use std::sync::Arc;
use workflows::vault::Vault;

const RULE: &str = "name = 'Rest'\non = [{ by_hand = true }]\n[[steps]]\nid = 'go'\nrun = 'true'\n";
const THINKS: &str = "name = 'Think'\non = [{ by_hand = true }]\n[[steps]]\nid = 'go'\n[steps.agent]\nagent = 'Helper'\ntask = 'Look.'\n";
const NAMES: &str = "name = 'Send'\non = [{ by_hand = true }]\nmay = { secrets = ['KEY'] }\n[[steps]]\nid = 'go'\nrun = 'true'\nsecrets = ['KEY']\n";

const WIDER: &str = ".forge/workflows/send.toml";

struct Org {
    engine: Engine,
    files: Files,
    boss: Actor,
}
impl Org {
    fn ask(&self, who: &Actor, op: &str, input: Value, preview: bool) -> Result<Value, Fault> {
        let r = Request { actor: who.clone(), op: op.into(), input, key: None, expect: None, preview };
        self.engine.run("r", r, 5).map(|r| r.output)
    }
    fn ok(&self, op: &str, input: Value) -> Value {
        self.ask(&self.boss, op, input, false).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    fn add(&self, name: &str, role: &str) -> Actor {
        let m = self.ok("access.add_member", json!({ "name": name, "kind": "person", "role": role }));
        Actor { in_person: true, ..Actor::member(m["id"].as_str().unwrap(), "web") }
    }
    fn work(&self) {
        for work in self.engine.registry().workers.values() {
            while work(&self.engine, "r", 5).unwrap() {}
        }
    }
}

/// Whether someone may do this, going by the answer. A refusal has to be about access.
fn may(op: &str, answer: &Result<Value, Fault>) -> Result<bool, String> {
    use RefusalCode::{Forbidden, NeedsPerson, NotFound, SignIn};
    match answer {
        // Whoever may comment may say that they approve. The row is about whether it counts.
        Ok(a) if op == "pulls.approve" => Ok(!a["needed"].to_string().contains("approv")),
        Ok(_) => Ok(true),
        Err(Fault::Refused(r)) if matches!(r.code, Forbidden | NeedsPerson | NotFound | SignIn) => Ok(false),
        Err(e) => Err(format!("{e:?}")),
    }
}

#[test]
fn every_row_of_the_table_holds_in_the_operations_that_do_it() {
    let files = Files::memory();
    let engine = app::engine(Arc::new(MemStore::default()), files.clone()).with(Vault::new(vec![[7; 32]]).unwrap());
    let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
    let o = Org { engine, files, boss };

    // Who the table tells apart.
    o.ok("access.change_team", json!({ "team": "core", "visibility": "public" }));
    let repo = o.ok("code.create", json!({ "name": "web", "visibility": "public" }))["id"].as_str().unwrap().to_owned();
    let place = format!("repo:{repo}");
    let outsider = o.add("Outsider", "member");
    let out = outsider.member.clone();
    let change = move |tx: &mut kernel::Tx| {
        let m = tx.get::<Member>(&out)?.unwrap();
        tx.put(&Member { role: Role::Outsider, ..m })?;
        Ok(Value::Null)
    };
    o.engine.system("r", "test", 1, change).unwrap();
    let levels = ["read", "write", "manage"].map(|level| {
        let who = o.add(level, "member");
        for p in [place.as_str(), "team:core"] {
            o.ok("access.give", json!({ "place": p, "to": { "member": who.member }, "level": level }));
        }
        who
    });
    let [reader, writer, manager] = levels;
    let columns = [Actor::nobody("web"), outsider.clone(), reader, writer, manager];

    // What the rows are about.
    let push = |who: &Actor, repo: &str, branch: &str, parents: &[objects::Oid], files: &[(&str, &str)]| {
        let p = Pushing { repo, branch, from: None, parents, files };
        world::push(&o.engine, &o.files, "r", who, &p, 1).unwrap()
    };
    let main = push(&o.boss, &repo, "main", &[], &[("a", "1")]);
    let head = push(&o.boss, &repo, "next", &[main], &[("a", "1"), ("b", "2")]);
    let ask = json!({ "repo": repo, "branch": "next", "title": "Next", "description": "D" });
    let pull = o.ok("pulls.create", ask)["pull"]["id"].clone();
    // Being named is not enough to merge past the rules, so they name everyone.
    let named: Vec<Value> = columns[2..].iter().map(|who| json!({ "member": who.member })).collect();
    let rule = json!({ "pattern": "main", "queue": true, "approvals": 1, "bypass": named });
    o.ok("code.set_rule", json!({ "repo": repo, "rule": rule, "reason": "We agreed." }));
    // A workflow in the repository that may do more than before.
    push(&o.boss, &repo, "wider", &[main], &[("a", "1"), (WIDER, NAMES)]);
    let wider = objects::Object::new(objects::Kind::Blob, NAMES.into()).id();
    let ready_head = push(&o.boss, &repo, "ready", &[main], &[("a", "1"), ("e", "5")]);
    let ask = json!({ "repo": repo, "branch": "ready", "title": "Ready", "description": "D" });
    let ready = o.ok("pulls.create", ask)["pull"]["id"].clone();
    o.ask(&columns[4], "pulls.approve", json!({ "pull": ready, "head": ready_head }), false).unwrap();
    let ticket = o.ok("tickets.create", json!({ "team": "core", "title": "One" }))["id"].clone();
    let about = format!("ticket:{}", ticket.as_str().unwrap());
    let options = json!([{ "label": "Yes" }, { "label": "No" }]);
    let decision = o.ok("decisions.ask", json!({ "conversation": about, "question": "Go?", "options": options }));
    // Someone from outside gives something, from a repository of their own.
    let own = o.ask(&outsider, "code.fork", json!({ "repo": repo }), false).unwrap()["id"].as_str().unwrap().to_owned();
    let gift = push(&outsider, &own, "gift", &[main], &[("a", "1"), ("c", "3")]);
    let from = |branch: &str| json!({ "repo": repo, "from_repo": own, "branch": branch, "title": "A gift", "description": "D" });
    let given = o.ask(&outsider, "pulls.create", from("gift"), false).unwrap()["pull"]["id"].clone();
    push(&outsider, &own, "more", &[main], &[("a", "1"), ("d", "4")]);

    let save = |text: &str| o.ok("workflows.save", json!({ "place": place, "text": text }))["id"].clone();
    let on = save(RULE);
    o.ok("workflows.turn_on", json!({ "workflow": on }));
    let off = save(&RULE.replace("Rest", "Off"));
    // One that has ended, for a terminal, and one that has not.
    let machine = json!({ "place": "org", "name": "M", "hash": sha256_hex(b"key") });
    let machine = o.ok("machines.add", machine)["id"].clone();
    let ended = o.ok("workflows.start", json!({ "workflow": on }))["id"].clone();
    for kind in o.engine.registry().timers.keys() {
        while o.engine.ring("r", kind, 5).unwrap() {}
    }
    let work = o.ok("machines.take", json!({ "machine": machine, "key": "key" }))["work"].clone();
    assert_eq!(work["attempt"]["run"], ended, "{work}");
    o.ok("machines.finish", json!({ "machine": machine, "key": "key", "attempt": work["attempt"], "ok": false }));
    let run = o.ok("workflows.start", json!({ "workflow": on }))["id"].clone();
    o.ok("secrets.set", json!({ "place": place, "name": "KEY", "value": "a long secret" }));
    let names = save(NAMES);
    o.ok("agents.save", json!({ "text": "name = 'Helper'\ninstructions = 'Help.'" }));
    let thinks = save(THINKS);
    o.ok("workflows.turn_on", json!({ "workflow": thinks }));
    let thinking = o.ok("workflows.start", json!({ "workflow": thinks }))["id"].clone();
    o.work();
    let (at, by) = (place.clone(), run.clone());
    let flag = o.engine.system("r", "test", 1, move |tx| {
        let id = tx.new_id();
        let f = json!({ "id": id, "kind": "insisted", "place": at, "at": 1, "runs": [by],
            "agents": [], "seen": [], "decisions": [], "accepted": [] });
        tx.put(&serde_json::from_value::<Flag>(f)?)?;
        tx.emit(&Scope(at.clone()), &format!("flag:{id}"), &Raised { flag: id.clone(), about: FlagKind::Insisted })?;
        Ok(json!(id))
    });
    let flag = flag.unwrap().output;

    let edit = json!([{ "do": "write", "path": "a", "text": "2" }]);
    let rows: Vec<(&str, Vec<(&str, Value)>)> = vec![
        (
            "View code",
            vec![
                ("code.files", json!({ "repo": repo })),
                ("pulls.get", json!({ "pull": pull })),
                ("evidence.list", json!({ "repo": repo })),
                ("checks.list", json!({ "repo": repo, "commit": head })),
                ("tickets.get", json!({ "ticket": ticket })),
            ],
        ),
        (
            "Comment, open a ticket",
            vec![
                ("pulls.comment", json!({ "pull": pull, "text": "Nice." })),
                ("tickets.create", json!({ "team": "core", "title": "Another", "unrelated": true })),
            ],
        ),
        ("View agent transcripts", vec![("agents.transcript", json!({ "run": thinking, "at": 0 }))]),
        (
            "Push to unprotected",
            vec![
                ("code.edit", json!({ "repo": repo, "branch": "next", "from": head, "message": "M", "changes": edit })),
                ("tickets.claim", json!({ "ticket": ticket })),
                ("tickets.update", json!({ "ticket": ticket, "title": "Two" })),
            ],
        ),
        (
            "Give an approval",
            vec![
                ("pulls.approve", json!({ "pull": pull, "head": head })),
                ("queue.add", json!({ "pull": ready, "head": ready_head })),
            ],
        ),
        ("Start an agent", vec![("workflows.start", json!({ "workflow": on }))]),
        ("Answer a decision", vec![("decisions.answer", json!({ "decision": decision["id"], "option": 0 }))]),
        ("Accept untrusted", vec![("pulls.accept_content", json!({ "pull": given, "head": gift }))]),
        (
            "Turn on or change a workflow",
            vec![
                ("workflows.save", json!({ "workflow": on, "text": RULE.replace("true'", "false'") })),
                ("workflows.save", json!({ "place": place, "text": RULE.replace("Rest", "New"), "on": true })),
                ("workflows.turn_on", json!({ "workflow": off })),
                ("workflows.pause", json!({ "workflow": on })),
            ],
        ),
        ("Store a secret", vec![("secrets.set", json!({ "place": place, "name": "OTHER", "value": "a long secret" }))]),
        ("Let a workflow use a secret", vec![("workflows.turn_on", json!({ "workflow": names }))]),
        (
            "Open a terminal",
            vec![("runs.open_terminal", json!({ "run": ended, "at": 0 })), ("runs.cancel", json!({ "run": run }))],
        ),
        (
            "Change access",
            vec![
                ("access.give", json!({ "place": place, "to": { "member": columns[2].member }, "level": "write" })),
                ("code.set_visibility", json!({ "repo": repo, "visibility": "private", "confirm": "web" })),
            ],
        ),
        (
            "Change policy, critical markings",
            vec![
                ("code.set_rule", json!({ "repo": repo, "rule": { "pattern": "x" }, "reason": "We agreed." })),
                ("queue.set", json!({ "repo": repo, "most": 3, "reason": "We agreed." })),
                ("evidence.set_policy", json!({ "repo": repo, "settings": {}, "reason": "We agreed." })),
                (
                    "pulls.set_unattended",
                    json!({ "repo": repo, "policy": { "pattern": "main", "mode": "report" }, "reason": "We agreed." }),
                ),
            ],
        ),
        ("Close a flag", vec![("flags.decide", json!({ "flag": flag, "harmless": true, "reason": "I read it." }))]),
        (
            "Accept a change to its own rules",
            vec![
                ("pulls.accept_rules", json!({ "pull": pull, "head": head })),
                ("code.accept", json!({ "repo": repo, "path": WIDER, "from": null, "to": wider })),
                ("workflows.accept", json!({ "workflow": on, "version": 1 })),
                ("queue.add", json!({ "pull": pull, "head": head, "bypass": "It cannot wait." })),
            ],
        ),
    ];

    let text = std::fs::read_to_string("../../PRODUCT.md").unwrap();
    let table: Vec<Vec<&str>> = text
        .lines()
        .skip_while(|l| !l.trim_start().starts_with("| Action | Anyone, not signed in |"))
        .skip(2)
        .take_while(|l| l.trim_start().starts_with('|'))
        .map(|l| l.trim().trim_matches('|').split('|').map(str::trim).collect())
        .collect();
    assert_eq!(table.len(), rows.len(), "a row was added or removed");
    let mut wrong = Vec::new();
    for (cells, (starts, ops)) in table.iter().zip(rows) {
        assert!(cells[0].starts_with(starts), "{} is not {starts}", cells[0]);
        for (op, input) in ops {
            for (cell, who) in cells[1..].iter().zip(&columns) {
                for in_person in [true, false] {
                    let actor = Actor { in_person: in_person && !who.member.is_empty(), ..who.clone() };
                    let expected = *cell == "Yes" || *cell == "Person" && in_person;
                    // Only tried, so that each finds everything as it was.
                    let query = o.engine.registry().ops[op].is_query();
                    let answer = o.ask(&actor, op, input.clone(), !query);
                    if may(op, &answer) != Ok(expected) {
                        let column = columns.iter().position(|c| c == who).unwrap();
                        wrong.push(format!(
                            "{op}, column {column}, person {in_person}: {expected}, {:.500}",
                            format!("{answer:?}")
                        ));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// ACC-13: a guest has read or write where invited, whichever way they would come to manage.
#[test]
fn a_guest_never_manages() {
    let files = Files::memory();
    let engine = app::engine(Arc::new(MemStore::default()), files.clone());
    let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "r").owner, "web") };
    let o = Org { engine, files, boss };
    o.ok("access.create_team", json!({ "name": "Ops", "handle": "ops", "visibility": "private" }));
    let (guest, member) = (o.add("Gus", "guest"), o.add("Mia", "member"));
    let give = |to: Value, level: &str| {
        o.ask(&o.boss, "access.give", json!({ "place": "team:core", "to": to, "level": level }), false)
    };
    let may = |who: &Actor, level: &str| {
        let at = o.engine.look("r", who.clone(), 5, |v| v.level(&Scope::team("core"))).unwrap().0;
        assert_eq!(json!(kernel::access::names::LevelName::from(at)), json!(level), "{who:?}");
    };
    let invite = |level: &str| {
        let i = json!({ "hash": "a".repeat(64), "role": "guest", "place": "team:core", "level": level });
        o.ask(&o.boss, "access.invite", i, true)
    };
    for refused in [give(json!({ "member": guest.member }), "manage"), invite("manage")] {
        assert!(format!("{refused:?}").contains("make them a member first"), "{refused:?}");
    }
    assert!(invite("write").is_ok());
    give(json!({ "member": guest.member }), "write").unwrap();
    may(&guest, "write");
    // Through a team that manages.
    give(json!({ "team": "ops" }), "manage").unwrap();
    for who in [&guest, &member] {
        o.ok("access.add_to_team", json!({ "team": "ops", "member": who.member }));
    }
    may(&guest, "write");
    may(&member, "manage");
    // By becoming one.
    o.ok("access.set_role", json!({ "member": member.member, "role": "guest" }));
    may(&member, "write");
}
