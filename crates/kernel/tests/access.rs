//! What each level allows, as the product looks it up, against the table in PRODUCT.md.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kernel::access::{Place, Reason, TeamMember};
use kernel::op::RefusalCode;
use kernel::store::MemStore;
use kernel::*;
use serde_json::Value;
use std::sync::Arc;

fn place(name: &str) -> Scope {
    Scope::repo(name)
}

fn engine() -> Engine {
    let e = Engine::new(Registry::default(), Arc::new(MemStore::default()));
    e.system("r", "setup", 1, |tx| {
        for (name, visibility) in
            [("open", Visibility::Public), ("closed", Visibility::Private), ("sealed", Visibility::Sealed)]
        {
            tx.put(&Place { scope: place(name), name: name.into(), visibility })?;
        }
        let person = |id: &str, role| Member::new(id.into(), id.to_uppercase(), MemberKind::Person, role);
        for m in [
            person("owner", Role::Owner),
            person("outsider", Role::Outsider),
            person("reader", Role::Guest),
            person("writer", Role::Member),
            person("manager", Role::Member),
            person("member", Role::Member),
            person("guest", Role::Guest),
        ] {
            tx.put(&m)?;
        }
        for (id, level) in [("reader", Level::Read), ("writer", Level::Write), ("manager", Level::Manage)] {
            for p in ["open", "closed"] {
                tx.put(&Grant { scope: place(p), subject: Subject::Member(id.into()), level })?;
            }
        }
        for (id, sponsor) in [("ada", Subject::Member("reader".into())), ("bo", Subject::Team("ops".into()))] {
            let mut agent = Member::new(id.into(), id.into(), MemberKind::Agent, Role::Member);
            agent.sponsor = Some(sponsor);
            tx.put(&agent)?;
            tx.put(&Grant { scope: place("closed"), subject: Subject::Member(id.into()), level: Level::Manage })?;
        }
        tx.put(&Grant { scope: place("closed"), subject: Subject::Team("ops".into()), level: Level::Write })?;
        Ok(Value::Null)
    })
    .unwrap();
    e
}
fn allow(e: &Engine, actor: &Actor, action: Action, at: &str) -> Result<(), Refusal> {
    match e.look("r", actor.clone(), 1, |v| v.allow(action, &place(at))) {
        Ok(_) => Ok(()),
        Err(Fault::Refused(r)) => Err(r),
        Err(e) => panic!("{e:?}"),
    }
}

/// ACC-13: every cell of the table, read from PRODUCT.md, for a person who confirms and for a
/// program with the same level.
#[test]
fn every_cell_of_the_table_in_the_requirements() {
    let rows = [
        ("View code", Action::View),
        ("Comment, open a ticket", Action::Comment),
        ("View agent transcripts", Action::ViewTranscript),
        ("Push to unprotected", Action::Edit),
        ("Give an approval", Action::Approve),
        ("Start an agent", Action::StartWorkflow),
        ("Answer a decision", Action::AnswerDecision),
        ("Accept untrusted", Action::AcceptUntrusted),
        ("Turn on or change a workflow", Action::ChangeWorkflow),
        ("Store a secret", Action::ManageSecrets),
        ("Let a workflow use a secret", Action::AllowSecret),
        ("Open a terminal", Action::ControlRuns),
        ("Change access", Action::ChangeAccess),
        ("Change policy, critical markings", Action::ChangeRules),
        ("Close a flag", Action::CloseFlag),
        ("Accept a change to its own rules", Action::AcceptRuleChange),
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
    let e = engine();
    for (cells, (starts, action)) in table.iter().zip(rows) {
        assert!(cells[0].starts_with(starts), "{} is not {starts}", cells[0]);
        for (cell, who) in cells[1..].iter().zip(["", "outsider", "reader", "writer", "manager"]) {
            for in_person in [false, true] {
                let actor = Actor { in_person, ..Actor::member(who, "web") };
                let expected = match *cell {
                    "Yes" => true,
                    "Person" => in_person,
                    "" => false,
                    other => panic!("what does {other} mean?"),
                };
                assert_eq!(allow(&e, &actor, action, "open").is_ok(), expected, "{starts}, {who}, {in_person}");
                if ["", "outsider"].contains(&who) {
                    let r = allow(&e, &actor, action, "closed").unwrap_err();
                    let nowhere = allow(&e, &actor, action, "nowhere").unwrap_err();
                    assert_eq!((&r.code, &r.message), (&RefusalCode::NotFound, &nowhere.message));
                }
            }
        }
    }
}

/// ACC-7: a refusal says what is missing and who can give it, to those who may know.
#[test]
fn a_refusal_says_what_is_missing_and_who_can_give_it() {
    let e = engine();
    let say = |actor: Actor, action, at| allow(&e, &actor, action, at).unwrap_err().message;
    assert_eq!(
        say(Actor::member("writer", "web"), Action::ManageSecrets, "closed"),
        "This needs manage access to closed. MANAGER or OWNER can give it to you."
    );
    // A guest cannot see the members, so is not told their names.
    assert_eq!(
        say(Actor::member("reader", "web"), Action::Edit, "closed"),
        "This needs write access to closed. Someone who manages it can give it to you."
    );
    let limited = Actor { caps: vec![Caps::only(Level::Read)], ..Actor::member("manager", "api") };
    assert_eq!(
        say(limited, Action::Edit, "closed"),
        "This needs write access to closed. You have it, but this access token or run is limited to less."
    );
    assert_eq!(
        say(Actor::member("ada", "run"), Action::Edit, "closed"),
        "This needs write access to closed. This agent has it, but its sponsor does not."
    );
    assert_eq!(
        say(Actor::member("guest", "web"), Action::ViewTranscript, "open"),
        "This needs an invitation to open. Someone who manages it can give it to you."
    );
}

/// ACC-5: an agent stops when nobody is accountable for it, and goes on when somebody is.
#[test]
fn an_agent_has_no_more_than_a_sponsor_who_is_still_here() {
    let e = engine();
    let level = |who: &str| {
        let decide = |v: &View| v.explain(&Actor::member(who, "run"), &place("closed"));
        e.look("r", Actor::member(who, "run"), 1, decide).unwrap().0
    };
    assert_eq!(level("ada").standing.level, Level::Read);
    assert_eq!(level("ada").steps[1].reason, Reason::Sponsor);
    // A team sponsors only while there is a person in it.
    assert_eq!(level("bo").standing.level, Level::None);
    assert_eq!(level("bo").steps[1].reason, Reason::Paused);
    let join = |tx: &mut Tx| {
        tx.put(&TeamMember { team: "ops".into(), member: "writer".into() })?;
        Ok(Value::Null)
    };
    e.system("r", "join", 1, join).unwrap();
    assert_eq!(level("bo").standing.level, Level::Write);
    let leave = |tx: &mut Tx| {
        for id in ["writer", "reader"] {
            let mut m = tx.get::<Member>(&id.to_owned())?.unwrap();
            m.active = false;
            tx.put(&m)?;
        }
        Ok(Value::Null)
    };
    e.system("r", "leave", 1, leave).unwrap();
    for agent in ["ada", "bo"] {
        assert_eq!(level(agent).standing.level, Level::None);
        assert!(allow(&e, &Actor::member(agent, "run"), Action::View, "open").is_err());
    }
}

/// ACC-6: a token limited to some operations does no others.
#[test]
fn a_limit_on_operations_names_them_or_their_area() {
    let caps = |all: &[&str]| Caps {
        operations: Some(all.iter().map(|s| (*s).to_owned()).collect()),
        ..Caps::only(Level::Manage)
    };
    assert!(caps(&["tickets.*"]).allows("tickets.claim"));
    assert!(!caps(&["tickets.*"]).allows("ticketsandmore.claim"));
    assert!(caps(&["tickets.get"]).allows("tickets.get") && !caps(&["tickets.get"]).allows("tickets.claim"));
    assert!(!caps(&[]).allows("tickets.get") && Caps::only(Level::Read).allows("tickets.get"));
}
