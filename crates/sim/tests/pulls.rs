//! What pull requests do together with tickets, content from outside, and the rules of a branch.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use ::files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use objects::Oid;
use serde_json::{Value, json};
use sim::world::{self, Pushing};
use std::sync::Arc;

struct Org {
    engine: Engine,
    files: Files,
    boss: Actor,
    repo: String,
    main: Oid,
}
fn person(id: &str) -> Actor {
    Actor { in_person: true, ..Actor::member(id, "web") }
}
impl Org {
    /// A repository with one file on `main`.
    fn new() -> Self {
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone());
        let boss = person(&world::found(&engine, "r").owner);
        let mut o = Org { engine, files, boss, repo: String::new(), main: "0".repeat(40).parse().unwrap() };
        o.repo = o.ok(&o.boss, "code.create", json!({ "name": "app" }))["id"].as_str().unwrap().into();
        o.main = o.push(&o.boss, "main", None, &[], &[("a", "1")]);
        o
    }
    fn at(&self, now: u64, who: &Actor, op: &str, input: Value) -> Result<Value, Refusal> {
        match world::ask(&self.engine, "r", who, op, input, None, now) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r),
            Err(other) => panic!("{op}: {other:?}"),
        }
    }
    fn ok(&self, who: &Actor, op: &str, input: Value) -> Value {
        self.at(10, who, op, input).unwrap_or_else(|r| panic!("{op}: {}", r.message))
    }
    fn no(&self, who: &Actor, op: &str, input: Value) -> Refusal {
        self.at(10, who, op, input).expect_err(op)
    }
    /// A person, or an agent that Boss answers for.
    fn add(&self, name: &str, kind: &str, level: Option<&str>) -> Actor {
        let id = self.ok(&self.boss, "access.add_member", json!({ "name": name, "kind": kind }))["id"].clone();
        if let Some(level) = level {
            let place = format!("repo:{}", self.repo);
            self.ok(&self.boss, "access.give", json!({ "place": place, "to": { "member": id }, "level": level }));
        }
        Actor { in_person: kind == "person", ..Actor::member(id.as_str().unwrap(), "web") }
    }
    fn push_to(
        &self,
        repo: &str,
        who: &Actor,
        branch: &str,
        from: Option<Oid>,
        parents: &[Oid],
        files: &[(&str, &str)],
    ) -> Oid {
        let p = Pushing { repo, branch, from, parents, files };
        world::push(&self.engine, &self.files, "r", who, &p, 10).unwrap()
    }
    fn push(&self, who: &Actor, branch: &str, from: Option<Oid>, parents: &[Oid], files: &[(&str, &str)]) -> Oid {
        self.push_to(&self.repo, who, branch, from, parents, files)
    }
    /// Someone proposes a branch of their own with one new file.
    fn propose(&self, who: &Actor, branch: &str, more: Value) -> (u64, Oid) {
        let head = self.push(who, branch, None, &[self.main], &[("a", "1"), (branch, "new")]);
        let mut input = json!({ "repo": self.repo, "branch": branch, "title": "A change", "description": "Why." });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        (self.ok(who, "pulls.create", input)["pull"]["id"].as_u64().unwrap(), head)
    }
    fn get(&self, pull: u64) -> Value {
        self.ok(&self.boss, "pulls.get", json!({ "pull": pull }))
    }
    fn needs(&self, pull: u64) -> Vec<String> {
        self.get(pull)["needed"].as_array().unwrap().iter().map(|n| n["what"].as_str().unwrap().into()).collect()
    }
    fn ticket(&self, title: &str) -> String {
        self.ok(&self.boss, "tickets.create", json!({ "team": "core", "title": title }))["id"].as_str().unwrap().into()
    }
    fn status(&self, ticket: &str) -> Value {
        self.ok(&self.boss, "tickets.get", json!({ "ticket": ticket }))["ticket"]["category"].clone()
    }
    fn settle(&self) {
        while self.engine.ring("r", "pulls.look", 10).unwrap() {}
    }
    fn merge(&self, who: &Actor, pull: u64, head: Oid) -> Result<Value, Refusal> {
        self.at(10, who, "pulls.merge", json!({ "pull": pull, "head": head }))
    }
}

#[test]
fn a_ticket_follows_its_pull_request_and_a_pull_request_waits_for_its_ticket() {
    let o = Org::new();
    let (first, second) = (o.ticket("First"), o.ticket("Second"));
    o.ok(&o.boss, "tickets.link", json!({ "ticket": second, "other": first, "kind": "blocked_by" }));

    let (a, a_head) = o.propose(&o.boss, "one", json!({ "closes": [first] }));
    let (b, b_head) = o.propose(&o.boss, "two", json!({ "closes": [second] }));
    assert_eq!(o.status(&first), "in_review");
    // What the second one closes is blocked, so it waits, and says on what.
    assert_eq!(o.needs(b), ["before"]);
    assert_eq!(o.get(b)["needed"][0]["about"], json!([format!("ticket:{first}")]));
    assert!(o.merge(&o.boss, b, b_head).is_err());
    o.ok(&o.boss, "pulls.auto_merge", json!({ "pull": b, "on": true }));

    // Waiting for each other in a circle is refused, though no link among tickets alone is one.
    let refused = o.no(&o.boss, "pulls.edit", json!({ "pull": a, "after": [b] }));
    assert!(refused.message.contains("circle"), "{}", refused.message);
    assert_eq!(o.get(a)["pull"]["after"], json!([]));

    // The first merges. That finishes its ticket, which lets the second merge by itself.
    o.merge(&o.boss, a, a_head).unwrap();
    o.settle();
    assert_eq!(o.get(b)["pull"]["state"], "merged");
    assert_eq!((o.status(&first), o.status(&second)), (json!("done"), json!("done")));
    let why = &o.get(b)["pull"]["landed"];
    assert_eq!((&why["automatic"], &why["by"]["member"]), (&json!(true), &json!(o.boss.member)));
}

#[test]
fn links_to_hidden_tickets_are_neither_made_nor_shown() {
    let o = Org::new();
    let ada = o.add("Ada", "person", Some("write"));
    let boss = &o.boss;
    o.ok(boss, "access.create_team", json!({ "name": "H", "handle": "h", "visibility": "private" }));
    let hidden = o.ok(boss, "tickets.create", json!({ "team": "h", "title": "Secret" }))["id"].clone();
    let blocker = o.ok(boss, "tickets.create", json!({ "team": "h", "title": "Secret too" }))["id"].clone();
    o.ok(boss, "tickets.link", json!({ "ticket": hidden, "other": blocker, "kind": "blocked_by" }));

    let (p, _) = o.propose(boss, "one", json!({ "closes": [hidden] }));
    let seen = o.ok(&ada, "pulls.get", json!({ "pull": p }));
    assert_eq!((&seen["pull"]["closes"], &seen["hidden_links"]), (&json!([]), &json!(1)));
    assert_eq!(seen["needed"][0]["what"], "before");
    let text = seen.to_string();
    assert!(!text.contains(hidden.as_str().unwrap()) && !text.contains(blocker.as_str().unwrap()), "{text}");

    // Someone who cannot see it can neither link it nor find out that it is there.
    let link = |t: &Value| o.no(&ada, "pulls.edit", json!({ "pull": p, "closes": [t] }));
    assert_eq!(link(&hidden), link(&json!("zzzzz")));
    // Nor do they take it off by editing what they do see.
    let mine = o.ticket("Mine");
    o.ok(&ada, "pulls.edit", json!({ "pull": p, "closes": [mine] }));
    assert_eq!(o.get(p)["pull"]["closes"], json!([hidden, mine]));
}

#[test]
fn what_comes_from_outside_merges_only_after_a_person_read_exactly_that() {
    let o = Org::new();
    let (eve, bot) = (o.add("Eve", "person", None), o.add("Bot", "agent", Some("write")));
    // Eve cannot write here, so she proposes from a repository of her own.
    let own = o.ok(&eve, "code.create", json!({ "name": "fork" }))["id"].as_str().unwrap().to_owned();
    assert_eq!(o.push_to(&own, &eve, "main", None, &[], &[("a", "1")]), o.main);
    let propose = |branch: &str| {
        let head = o.push_to(&own, &eve, branch, None, &[o.main], &[("a", "1"), (branch, "new")]);
        let input =
            json!({ "repo": o.repo, "from_repo": own, "branch": branch, "title": "A gift", "description": "D" });
        (o.ok(&eve, "pulls.create", input)["pull"]["id"].as_u64().unwrap(), head)
    };
    let (p, head) = propose("gift");
    assert_eq!(o.needs(p), ["untrusted"]);
    // An agent's approval, and one a program gives in someone's name, are no person's reading.
    for who in [&bot, &Actor { in_person: false, ..o.boss.clone() }] {
        o.ok(who, "pulls.approve", json!({ "pull": p, "head": head }));
        assert_eq!(o.needs(p), ["untrusted"]);
        o.no(who, "pulls.accept_content", json!({ "pull": p, "head": head }));
    }
    o.no(&eve, "pulls.accept_content", json!({ "pull": p, "head": head }));
    o.ok(&o.boss, "pulls.approve", json!({ "pull": p, "head": head }));
    assert!(o.needs(p).is_empty());

    // She pushes something else in the meantime. Nobody has read that.
    let next = o.push_to(&own, &eve, "gift", Some(head), &[head], &[("a", "evil"), ("gift", "new")]);
    assert_eq!(o.needs(p), ["untrusted"]);
    assert!(o.merge(&o.boss, p, next).is_err());
    o.no(&o.boss, "pulls.accept_content", json!({ "pull": p, "head": head }));
    o.ok(&o.boss, "pulls.accept_content", json!({ "pull": p, "head": next }));
    let landed = o.merge(&o.boss, p, next).unwrap()["pull"]["landed"].clone();
    assert_eq!(landed["met"], json!([{ "what": { "content_accepted": { "by": o.boss.member } } }]));

    // Merging by itself waits for a person too, unless the branch's rule says otherwise.
    let (q, _) = propose("another");
    o.ok(&bot, "pulls.auto_merge", json!({ "pull": q, "on": true }));
    o.settle();
    assert_eq!(o.get(q)["pull"]["state"], "open");
    let rule = json!({ "pattern": "main", "review": { "allow_untrusted": true } });
    o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule }));
    o.settle();
    assert_eq!(o.get(q)["pull"]["state"], "merged");
}

#[test]
fn a_change_to_the_rules_waits_for_someone_who_manages_them() {
    let o = Org::new();
    let ada = o.add("Ada", "person", Some("write"));
    let head = o.push(&ada, "own", None, &[o.main], &[("CODEOWNERS", "* @ada"), ("a", "1")]);
    let input = json!({ "repo": o.repo, "branch": "own", "title": "Own it all", "description": "Because." });
    let p = o.ok(&ada, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
    assert_eq!(o.needs(p), ["rules"]);
    assert!(o.merge(&ada, p, head).is_err());
    let exact = json!({ "pull": p, "head": head });
    o.no(&ada, "pulls.accept_rules", exact.clone());
    // A program acting for the owner is not the owner.
    o.no(&Actor { in_person: false, ..o.boss.clone() }, "pulls.accept_rules", exact.clone());
    o.ok(&o.boss, "pulls.accept_rules", exact.clone());
    assert!(o.needs(p).is_empty());

    // What was accepted is this version and no other.
    let next = o.push(&ada, "own", Some(head), &[head], &[("CODEOWNERS", "* @ada @eve"), ("a", "1")]);
    assert_eq!(o.needs(p), ["rules"]);
    o.no(&o.boss, "pulls.accept_rules", exact);
    o.ok(&o.boss, "pulls.accept_rules", json!({ "pull": p, "head": next }));
    let landed = o.merge(&ada, p, next).unwrap()["pull"]["landed"].clone();
    assert_eq!(landed["met"], json!([{ "what": { "rules_accepted": { "by": o.boss.member } } }]));
}

#[test]
fn a_merge_says_why_it_was_allowed() {
    let o = Org::new();
    let ada = o.add("Ada", "person", Some("write"));
    let rule = json!({ "pattern": "main", "approvals": 1, "checks": ["test"], "method": "squash",
        "bypass": [{ "member": o.boss.member }] });
    let rule = o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule }));
    let (p, head) = o.propose(&ada, "one", json!({}));
    assert_eq!(o.needs(p), ["check_waiting", "approvals"]);
    // The review keeps what it was about, and what the reviewer saw stays the version they judged.
    o.ok(&o.boss, "pulls.approve", json!({ "pull": p, "head": head }));
    let tree: Oid = o.get(p)["pull"]["trial"]["tree"].as_str().unwrap().parse().unwrap();
    let repo = o.repo.clone();
    o.engine
        .system("r", "test", 10, move |tx| {
            let repo = code::ops::find(tx, &repo)?;
            code::checks::report(tx, &repo, tree, "test", true, "run-1").map(|()| Value::Null)
        })
        .unwrap();
    // Someone else's commits are not merged by surprise.
    assert!(o.merge(&ada, p, o.main).unwrap_err().message.contains("newer commits"));
    let landed = o.merge(&ada, p, head).unwrap()["pull"]["landed"].clone();
    assert_eq!(landed["rules"], json!([{ "id": rule["id"], "version": 1 }]));
    assert_eq!((&landed["before"], &landed["method"]), (&json!(o.main), &json!("squash")));
    let met = landed["met"].as_array().unwrap();
    assert_eq!(met[0]["what"]["approvals"]["given"][0]["by"]["member"], json!(o.boss.member));
    let checks = json!({ "checks": { "tree": tree, "passed": [{ "check": "test", "run": "run-1" }] } });
    assert_eq!((&met[1]["rule"], &met[1]["what"]), (&rule["id"], &checks));

    // Merged past the rules by someone they name: that is what it says, with the reason.
    let (q, head) = o.propose(&ada, "two", json!({}));
    let bypass = |who| o.at(10, who, "pulls.merge", json!({ "pull": q, "head": head, "bypass": "It is on fire." }));
    assert!(bypass(&ada).is_err());
    let refused = bypass(&o.boss).unwrap_err();
    assert!(refused.message.contains("check"), "a waiver is not for checks: {}", refused.message);
    let other = json!({ "pattern": "main", "approvals": 1, "bypass": [{ "member": o.boss.member }] });
    o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "id": rule["id"], "rule": other }));
    let landed = bypass(&o.boss).unwrap()["pull"]["landed"].clone();
    assert_eq!(landed["bypass"], json!({ "by": o.boss.member, "reason": "It is on fire." }));
    assert_eq!((&landed["met"][0]["waived"], &landed["rules"][0]["version"]), (&json!(true), &json!(2)));
}

#[test]
fn a_description_written_for_an_earlier_version_is_marked() {
    let o = Org::new();
    let (p, head) = o.propose(&o.boss, "one", json!({}));
    assert_eq!(o.get(p)["description_is_old"], false);
    o.push(&o.boss, "one", Some(head), &[head], &[("a", "1"), ("one", "newer")]);
    assert_eq!(o.get(p)["description_is_old"], true);
    o.ok(&o.boss, "pulls.edit", json!({ "pull": p, "title": "Another title" }));
    assert_eq!(o.get(p)["description_is_old"], true);
    o.ok(&o.boss, "pulls.edit", json!({ "pull": p, "description": "Why, still." }));
    assert_eq!(o.get(p)["description_is_old"], false);
    // It has to say something, or link what it is for.
    o.no(&o.boss, "pulls.edit", json!({ "pull": p, "description": " " }));
}

#[test]
fn someone_who_took_part_does_not_approve_it() {
    let o = Org::new();
    let ada = o.add("Ada", "person", Some("write"));
    let (maker, other) = (o.add("Maker", "agent", Some("write")), o.add("Other", "agent", Some("write")));
    let rule = json!({ "pattern": "main", "approvals": 1, "review": { "agents": "always", "same_sponsor": true } });
    o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule }));
    let making = Actor { run: Some("r1".into()), ..maker };
    let (p, head) = o.propose(&making, "one", json!({}));
    let not = |who: &Actor| {
        let input = json!({ "pull": p, "head": head });
        o.ok(who, "pulls.approve", input)["approvals"].as_array().unwrap().last().unwrap()["not"].clone()
    };
    // The same run under another name. Then the same agent, outside of that run.
    assert_eq!(not(&Actor { run: Some("r1".into()), ..other.clone() }), "took_part");
    assert_eq!(o.needs(p), ["approvals"]);
    assert_eq!(not(&other), Value::Null);
    assert!(o.needs(p).is_empty());

    // Ada pushes to it, and from then on hers does not count either.
    let next = o.push(&ada, "one", Some(head), &[head], &[("a", "1"), ("one", "newer")]);
    o.ok(&ada, "pulls.approve", json!({ "pull": p, "head": next }));
    let d = o.get(p);
    let hers = d["approvals"].as_array().unwrap().iter().find(|a| a["by"]["member"] == json!(ada.member)).unwrap();
    assert_eq!(hers["not"], "contributed");
}

/// TKT-23: the branch of a held ticket is its holder's, whether the branch has a pull request or
/// only the ticket's name.
#[test]
fn only_whoever_holds_a_ticket_pushes_to_its_branch() {
    let o = Org::new();
    let (ada, bob, eve) = (
        o.add("Ada", "agent", Some("write")),
        o.add("Bob", "agent", Some("write")),
        o.add("Eve", "person", Some("write")),
    );
    o.ok(&o.boss, "access.create_team", json!({ "name": "H", "handle": "h", "visibility": "private" }));
    for who in [&ada, &bob] {
        o.ok(&o.boss, "access.add_to_team", json!({ "team": "h", "member": who.member }));
    }
    let ticket = o.ok(&o.boss, "tickets.create", json!({ "team": "h", "title": "Round prices" }))["id"].clone();
    let ticket = ticket.as_str().unwrap();
    let named = format!("{ticket}-round-prices");
    let hold = o.ok(&ada, "tickets.claim", json!({ "ticket": ticket }));
    // Files tell the versions apart.
    let try_push = |now: u64, who: &Actor, branch: &str, from: Option<Oid>, file: &str| {
        let parents = [from.unwrap_or(o.main)];
        let p = Pushing { repo: &o.repo, branch, from, parents: &parents, files: &[("a", "1"), (file, "x")] };
        world::push(&o.engine, &o.files, "r", who, &p, now).map_err(|f| match f {
            Fault::Refused(r) => r.message,
            other => panic!("{other:?}"),
        })
    };

    // Before there is a pull request the branch is known by its name.
    let says = try_push(10, &bob, &named, None, "b").unwrap_err();
    assert!(says.contains("Ada holds") && says.contains("new branch"), "{says}");
    let head = try_push(10, &ada, &named, None, "b").unwrap();
    // Whoever cannot see the ticket does not find out from a name that there is one.
    try_push(10, &eve, &named, Some(head), "c").unwrap();

    // Another branch belongs to the ticket once its pull request does.
    let other = try_push(10, &bob, "prices", None, "d").unwrap();
    let input = json!({ "repo": o.repo, "branch": "prices", "title": "P", "description": "D", "closes": [ticket], "draft": true });
    o.ok(&ada, "pulls.create", input);
    try_push(10, &bob, "prices", Some(other), "e").unwrap_err();
    // They already know that it closes something, and are not told what, or who has it.
    let says = try_push(10, &eve, "prices", Some(other), "e").unwrap_err();
    assert!(!says.contains("Ada") && !says.contains(ticket) && says.contains("Someone else"), "{says}");
    let other = try_push(10, &ada, "prices", Some(other), "e").unwrap();
    // Those who manage the team can always, and refused work goes to a branch of its own.
    let other = try_push(10, &o.boss, "prices", Some(other), "f").unwrap();
    try_push(10, &bob, "prices-too", None, "e").unwrap();

    // Once the hold has run out, whoever had it has to claim it again, also after the ticket was
    // put back. Someone else may go on.
    let over = hold["hold"]["until"].as_u64().unwrap();
    for settled in [false, true] {
        if settled {
            while o.engine.ring("r", "tickets.hold", over).unwrap() {}
        }
        let says = try_push(over, &ada, "prices", Some(other), "g").unwrap_err();
        assert!(says.contains("has ended") && says.contains("Claim it again"), "{says}");
    }
    let other = try_push(over, &bob, "prices", Some(other), "g").unwrap();
    o.at(over, &bob, "tickets.claim", json!({ "ticket": ticket })).unwrap();
    let says = try_push(over, &ada, "prices", Some(other), "h").unwrap_err();
    assert!(says.contains("Bob holds"), "{says}");
    try_push(over, &bob, "prices", Some(other), "h").unwrap();
}
