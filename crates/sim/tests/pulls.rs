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
        let head = self.push(who, branch, None, &[self.main], &[("a", "1"), (branch, branch)]);
        let mut input =
            json!({ "repo": self.repo, "branch": branch, "title": "A change", "description": "Why.", "unsure": {} });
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
        while ["pulls.take_in", "pulls.look", "pulls.clear_branch"]
            .iter()
            .any(|t| self.engine.ring("r", t, 10).unwrap())
        {}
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

/// FAC-36: an agent that proposed what its ticket asks for waits, and the list does not call it at work.
/// PR-7: nothing is taken back behind the back of whoever made it. For an agent whoever answers for it is asked.
#[test]
fn whoever_made_a_change_is_asked_when_someone_takes_it_back() {
    let o = Org::new();
    let (ana, cy) = (o.add("Ana", "person", Some("write")), o.add("Cy", "person", Some("write")));
    let bot = o.add("Bot", "agent", Some("write"));
    let sponsor = json!({ "agent": bot.member, "sponsor": { "member": ana.member } });
    o.ok(&o.boss, "access.set_sponsor", sponsor);
    let reviewers = |pull: &Value| {
        o.settle();
        let all = o.get(pull["pull"]["id"].as_u64().unwrap())["pull"]["reviewers"].clone();
        all.as_array().unwrap().iter().map(|a| a["who"]["member"].clone()).collect::<Vec<_>>()
    };
    let back = |who: &Actor, of: u64| o.ok(who, "pulls.revert", json!({ "pull": of, "reason": "It is wrong." }));
    let merged = |who: &Actor, branch: &str| {
        let (p, head) = o.propose(who, branch, json!({}));
        o.merge(&o.boss, p, head).unwrap();
        p
    };
    let asked = |who: &Actor| {
        while world::follow(&o.engine, "r", 10).unwrap() {}
        o.ok(who, "inbox.list", json!({})).to_string()
    };

    let by_bot = merged(&bot, "one");
    let taken = back(&cy, by_bot);
    assert_eq!(reviewers(&taken), [json!(ana.member)]);
    assert!(asked(&ana).contains("take back what your agent made"), "{}", asked(&ana));
    let need = o.ok(&ana, "home.show", json!({}))["needs"][0].clone();
    assert!(need["what"].as_str().unwrap().contains("what your agent made"), "{need}");
    assert_eq!((&need["said"], &need["said_by"]["member"]), (&json!("It is wrong."), &json!(cy.member)));
    // She is asked once. Who takes her request away means it.
    let n = taken["pull"]["id"].clone();
    o.ok(&cy, "pulls.ask_review", json!({ "pull": n, "who": [{ "member": ana.member }], "take_back": true }));
    assert_eq!(reviewers(&taken), Vec::<Value>::new());

    let by_ana = merged(&ana, "two");
    assert_eq!(reviewers(&back(&cy, by_ana)), [json!(ana.member)]);
    assert!(asked(&ana).contains("take back what you made"), "{}", asked(&ana));
    // Whoever does it themselves knows.
    let own = merged(&bot, "three");
    assert_eq!(reviewers(&back(&ana, own)), Vec::<Value>::new());
}

/// MCP-5: what happened is read by piece of work, and nobody learns of a ticket that they cannot see.
#[test]
fn activity_says_which_ticket_a_pull_request_and_a_question_about_it_belong_to() {
    let o = Org::new();
    o.ok(&o.boss, "access.create_team", json!({ "name": "H", "handle": "h", "visibility": "private" }));
    let one = o.ok(&o.boss, "tickets.create", json!({ "team": "h", "title": "First" }))["id"].clone();
    let (one, other) = (one.as_str().unwrap(), o.ticket("Second"));
    let (a, _) = o.propose(&o.boss, "one", json!({ "closes": [one] }));
    let (both, _) = o.propose(&o.boss, "two", json!({ "closes": [one, other] }));
    let (none, _) = o.propose(&o.boss, "three", json!({}));
    let ask = |pull: u64| {
        let q = json!({ "conversation": format!("pull:{pull}"), "question": "Now?", "options": [{ "label": "Yes" }, { "label": "No" }] });
        format!("decision:{}", o.ok(&o.boss, "decisions.ask", q)["id"].as_str().unwrap())
    };
    let (about_a, about_none) = (ask(a), ask(none));
    let parts = |who: &Actor, input: Value| {
        let all = o.ok(who, "activity.list", input)["parts"].as_array().cloned().unwrap_or_default();
        all.iter().map(|p| (p["part"].as_str().unwrap().into(), p["of"].as_str().unwrap().into())).collect()
    };
    let (ticket, pull) = (format!("ticket:{one}"), format!("pull:{a}"));
    let expected: std::collections::BTreeMap<String, String> =
        [(pull.clone(), ticket.clone()), (about_a.clone(), ticket), (about_none, format!("pull:{none}"))].into();
    assert_eq!(parts(&o.boss, json!({ "limit": 200 })), expected, "{both} closes two, so it is part of neither");
    assert_eq!(parts(&o.boss, json!({ "limit": 200, "after": 0 })), expected);
    // Someone who sees the code and not the team reads of the pull request, and not that there is a ticket.
    let reader = o.add("Rae", "person", Some("read"));
    let seen: std::collections::BTreeMap<String, String> = parts(&reader, json!({ "limit": 200 }));
    assert_eq!(seen.get(&pull), None);
    assert_eq!(seen.get(&about_a), Some(&pull));
}

#[test]
fn an_agent_whose_pull_request_waits_is_not_listed_as_at_work() {
    let o = Org::new();
    let ada = o.add("Ada", "agent", Some("write"));
    o.ok(&o.boss, "access.give", json!({ "place": "team:core", "to": { "member": ada.member }, "level": "write" }));
    let ticket = o.ticket("First");
    o.ok(&ada, "tickets.claim", json!({ "ticket": ticket, "minutes": 60 }));
    let state = || {
        let all = o.at(10 + 11 * 60_000, &o.boss, "fleet.roster", json!({ "agent": ada.member })).unwrap();
        all["agents"][0]["state"].clone()
    };
    assert_eq!(state(), "working");
    let (pull, head) = o.propose(&ada, "one", json!({ "closes": [ticket] }));
    assert_eq!(state(), "waiting");
    // What was sent back is its turn again.
    o.ok(&o.boss, "pulls.request_changes", json!({ "pull": pull, "head": head, "text": "Say why." }));
    assert_eq!(state(), "working");
}

/// TKT-7, G5: a stack waits from the bottom up, so tickets must not make its lower parts wait for
/// the upper ones, in whatever order all of that comes about.
#[test]
fn a_stack_and_its_tickets_never_wait_for_each_other_in_a_circle() {
    for lower_first in [true, false] {
        let o = Org::new();
        let (low, high) = (o.ticket("Low"), o.ticket("High"));
        let block = json!({ "ticket": low, "other": high, "kind": "blocked_by" });
        let open = |branch: &str, into: &str, closes: &str| {
            let input = json!({ "repo": o.repo, "branch": branch, "into": into, "title": branch, "description": "D", "closes": [closes] });
            o.at(10, &o.boss, "pulls.create", input).map(|p| p["pull"]["id"].as_u64().unwrap())
        };
        let a = o.push(&o.boss, "one", None, &[o.main], &[("a", "1"), ("b", "1")]);
        o.push(&o.boss, "two", None, &[a], &[("a", "1"), ("b", "1"), ("c", "1")]);
        if lower_first {
            let one = open("one", "main", &low).unwrap();
            open("two", "one", &high).unwrap();
            // What the lower one closes would wait for what the upper one closes.
            let refused = o.no(&o.boss, "tickets.link", block);
            assert!(refused.message.contains("circle"), "{}", refused.message);
            assert_eq!(o.get(one)["pull"]["closes"], json!([low]));
        } else {
            open("two", "one", &high).unwrap();
            o.ok(&o.boss, "tickets.link", block);
            // Only with the lower one is there a stack, so that is where the circle would close.
            let refused = open("one", "main", &low).unwrap_err();
            assert!(refused.message.contains("circle"), "{}", refused.message);
            open("one", "main", &o.ticket("Another")).unwrap();
        }
    }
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
    o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule, "reason": "We agreed on it." }));
    o.settle();
    assert_eq!(o.get(q)["pull"]["state"], "merged");
}

/// ACC-14: what the product does by itself with commits from outside does not make them trusted.
#[test]
fn what_happens_to_commits_from_outside_is_from_outside_until_they_are_accepted() {
    let o = Org::new();
    let eve = o.add("Eve", "person", None);
    let own = o.ok(&eve, "code.create", json!({ "name": "fork" }))["id"].as_str().unwrap().to_owned();
    o.push_to(&own, &eve, "main", None, &[], &[("a", "1")]);
    let head = o.push_to(&own, &eve, "gift", None, &[o.main], &[("a", "1"), ("gift", "new")]);
    let input = json!({ "repo": o.repo, "from_repo": own, "branch": "gift", "title": "A gift", "description": "D" });
    let p = o.ok(&eve, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
    // Whether each time it was put together with its target branch counts as from outside.
    let tried = || -> Vec<bool> {
        let (all, _) = o.engine.look("r", o.boss.clone(), 10, |v| v.log(0, 1000)).unwrap();
        let events = all.into_iter().flat_map(|r| r.events);
        events.filter(|e| e.kind == "pull.tried" && e.subject == format!("pull:{p}")).map(|e| e.untrusted).collect()
    };
    let mut at = o.main;
    let mut main_moves = |text: &str| at = o.push(&o.boss, "main", Some(at), &[at], &[("a", "1"), ("b", text)]);
    // Because someone who may write here asks for it.
    main_moves("1");
    o.ok(&o.boss, "pulls.try_merge", json!({ "pull": p }));
    assert_eq!(tried(), [true, true]);
    // Because the product does it by itself.
    let auto = |on: bool| o.ok(&o.boss, "pulls.auto_merge", json!({ "pull": p, "on": on }));
    auto(true);
    main_moves("2");
    o.settle();
    auto(false);
    assert_eq!(tried(), [true, true, true]);
    o.ok(&o.boss, "pulls.accept_content", json!({ "pull": p, "head": head }));
    main_moves("3");
    o.ok(&o.boss, "pulls.try_merge", json!({ "pull": p }));
    assert_eq!(tried(), [true, true, true, false]);
}

/// ACC-14, G14, J9: a run about commits from outside gets no secrets. Once a person accepted exactly
/// those, all of it can run again as what it is now. What it keeps from before stays as it was.
#[test]
fn checks_run_again_as_trusted_once_the_commits_were_accepted() {
    let o = Org::new();
    let text = "name = 'Look'\non = [{ event = 'pull.tried' }]\n[[steps]]\nid = 'a'\n\
                act = { op = 'code.repositories', input = {} }\n";
    let place = format!("repo:{}", o.repo);
    let w = o.ok(&o.boss, "workflows.save", json!({ "place": place, "text": text }))["id"].clone();
    o.ok(&o.boss, "workflows.turn_on", json!({ "workflow": w }));
    let settle = || {
        o.settle();
        let e = &o.engine;
        while e.registry().timers.keys().any(|kind| e.ring("r", kind, 10).unwrap())
            || e.registry().workers.values().any(|work| work(e, "r", 10).unwrap())
        {}
    };
    let eve = o.add("Eve", "person", None);
    let own = o.ok(&eve, "code.create", json!({ "name": "fork" }))["id"].as_str().unwrap().to_owned();
    o.push_to(&own, &eve, "main", None, &[], &[("a", "1")]);
    let head = o.push_to(&own, &eve, "gift", None, &[o.main], &[("a", "1"), ("gift", "new")]);
    let input = json!({ "repo": o.repo, "from_repo": own, "branch": "gift", "title": "A gift", "description": "D" });
    let p = o.ok(&eve, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
    settle();
    let first = o.ok(&o.boss, "runs.list", json!({ "workflow": w }))["items"][0].clone();
    let again = |from_failed: bool| {
        settle();
        let r = o.ok(&o.boss, "runs.rerun", json!({ "run": first["id"], "from_failed": from_failed }));
        r["untrusted"].clone()
    };
    assert_eq!((&first["untrusted"], again(false)), (&json!(true), json!(true)));
    o.ok(&o.boss, "pulls.accept_content", json!({ "pull": p, "head": head }));
    assert_eq!((again(true), again(false)), (json!(true), json!(false)));
    // Other commits were not accepted, and the old run was not about those either.
    o.push_to(&own, &eve, "gift", Some(head), &[head], &[("a", "1"), ("gift", "worse")]);
    assert_eq!(again(false), true);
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
    assert_eq!(landed["met"], json!([{ "what": { "rules_accepted": { "by": o.boss.author() } } }]));
}

/// CODE-3. The list of repositories says how each is doing now.
#[test]
fn the_list_of_repositories_says_how_each_is_doing() {
    let o = Org::new();
    let ada = o.add("Ada", "person", Some("write"));
    let doing = |who: &Actor| {
        let all = o.ok(who, "code.repositories", json!({ "doing": true }));
        all["items"].as_array().unwrap().iter().find(|r| r["id"] == o.repo.as_str()).map(|r| r["doing"].clone())
    };
    let (_, head) = o.propose(&ada, "one", json!({}));
    let report = |at: Oid, check: &str, passed: bool| {
        let (repo, check) = (o.repo.clone(), check.to_owned());
        let say = move |tx: &mut kernel::Tx| {
            let repo = code::ops::find(tx, &repo)?;
            let tree = objects::Source::commit(&repo.reader(tx)?, at).unwrap().tree;
            code::checks::report(tx, &repo, tree, &check, passed, "run-1").map(|()| Value::Null)
        };
        o.engine.system("r", "test", 10, say).unwrap();
    };
    // What fails for a pull request does not fail on the main branch.
    report(head, "test", false);
    let now = doing(&ada).unwrap();
    assert_eq!((&now["commit"], &now["open_pulls"], &now["failing"]), (&json!(o.main), &json!(1), &json!([])));
    report(o.main, "test", false);
    report(o.main, "lint", true);
    assert_eq!(doing(&ada).unwrap()["failing"], json!(["test"]));
    // It passed when it ran once more.
    report(o.main, "test", true);
    assert_eq!(doing(&ada).unwrap()["failing"], json!([]));
    // Nobody pays for it who did not ask.
    assert!(o.ok(&ada, "code.repositories", json!({}))["items"][0].get("doing").is_none());
}

#[test]
fn a_merge_says_why_it_was_allowed() {
    let o = Org::new();
    let ada = o.add("Ada", "person", Some("write"));
    let rule = json!({ "pattern": "main", "approvals": 1, "checks": ["test"], "method": "squash",
        "bypass": [{ "member": o.boss.member }] });
    let rule = o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule, "reason": "We agreed on it." }));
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
    o.ok(
        &o.boss,
        "code.set_rule",
        json!({ "repo": o.repo, "id": rule["id"], "rule": other, "reason": "We agreed on it." }),
    );
    let landed = bypass(&o.boss).unwrap()["pull"]["landed"].clone();
    assert_eq!(landed["bypass"], json!({ "by": o.boss.author(), "reason": "It is on fire." }));
    assert_eq!((&landed["met"][0]["waived"], &landed["rules"][0]["version"]), (&json!(true), &json!(2)));
}

/// CODE-17: a change that defines a required check anew waits for the version in force to pass, until
/// a person who manages the repository accepts exactly that change.
#[test]
fn a_check_that_the_change_defines_anew_counts_once_a_person_accepted_that() {
    const FILE: &str = ".forge/workflows/test.toml";
    let mut o = Org::new();
    let (ada, boss) = (o.add("Ada", "person", Some("write")), o.boss.clone());
    let before = [("a", "1"), (FILE, "name = 'Test'\n")];
    o.main = o.push(&boss, "main", Some(o.main), &[o.main], &before);
    o.ok(
        &boss,
        "code.set_rule",
        json!({ "repo": o.repo, "rule": { "pattern": "main", "checks": ["test"] }, "reason": "We agreed on it." }),
    );
    let report = |p: u64, check: &str, passed: bool, run: &str| {
        let tree: Oid = o.get(p)["pull"]["trial"]["tree"].as_str().unwrap().parse().unwrap();
        let (repo, check, run) = (o.repo.clone(), check.to_owned(), run.to_owned());
        let say = move |tx: &mut kernel::Tx| {
            let repo = code::ops::find(tx, &repo)?;
            code::checks::report(tx, &repo, tree, &check, passed, &run).map(|()| Value::Null)
        };
        o.engine.system("r", "test", 10, say).unwrap();
    };
    let propose = |branch: &str, files: &[(&str, &str)]| {
        let head = o.push(&ada, branch, None, &[o.main], files);
        let i = json!({ "repo": o.repo, "branch": branch, "title": "Test anew", "description": "D" });
        (o.ok(&ada, "pulls.create", i)["pull"]["id"].as_u64().unwrap(), head)
    };

    // Weakening a check is flagged as well, and accepted by someone who did not make the change.
    let accept_warnings = |p: u64| {
        for n in o.get(p)["needed"].as_array().unwrap().iter().filter(|n| n["what"] == "evidence") {
            let mut i = n["resolve"]["input"].clone();
            i["why"] = json!("The new one tests more.");
            o.ok(&boss, "evidence.accept_warning", i);
        }
    };

    let (p, head) = propose("anew", &[("a", "1"), (FILE, "name = 'Tests'\n")]);
    report(p, "test", false, "old");
    report(p, "test (as changed)", true, "new");
    accept_warnings(p);
    assert_eq!(o.needs(p), ["check_failed", "rules"]);
    assert!(o.merge(&ada, p, head).is_err());
    o.no(&ada, "pulls.accept_rules", json!({ "pull": p, "head": head }));
    o.ok(&boss, "pulls.accept_rules", json!({ "pull": p, "head": head }));
    assert!(o.needs(p).is_empty());

    // Accepting one version says nothing about the next.
    let next = o.push(&ada, "anew", Some(head), &[head], &[("a", "1"), (FILE, "name = 'None'\n")]);
    report(p, "test (as changed)", true, "newer");
    accept_warnings(p);
    assert_eq!(o.needs(p), ["check_waiting", "rules"]);
    o.ok(&boss, "pulls.accept_rules", json!({ "pull": p, "head": next }));
    let landed = o.merge(&ada, p, next).unwrap()["pull"]["landed"].clone();
    let passed = json!([{ "check": "test (as changed)", "run": "newer" }]);
    assert!(landed["met"].as_array().unwrap().iter().any(|m| m["what"]["checks"]["passed"] == passed), "{landed}");

    // Accepting another file, which defines no check, makes no difference to checks.
    let main: Oid = landed["commit"].as_str().unwrap().parse().unwrap();
    let head =
        o.push(&ada, "owners", None, &[main], &[("a", "1"), (FILE, "name = 'None'\n"), (".forge/owners", "* @x")]);
    let i = json!({ "repo": o.repo, "branch": "owners", "title": "Owners", "description": "D" });
    let q = o.ok(&ada, "pulls.create", i)["pull"]["id"].as_u64().unwrap();
    report(q, "test (as changed)", true, "other");
    o.ok(&boss, "pulls.accept_rules", json!({ "pull": q, "head": head }));
    accept_warnings(q);
    assert_eq!(o.needs(q), ["check_waiting"]);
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
    o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule, "reason": "We agreed on it." }));
    let making = Actor { run: Some("r1".into()), ..maker };
    let (p, head) = o.propose(&making, "one", json!({}));
    // Nobody was asked yet, so whoever made it is led to asking, and everyone else to answering.
    let next = |who: &Actor| o.ok(who, "pulls.get", json!({ "pull": p }))["needed"][0]["resolve"]["op"].clone();
    assert_eq!([next(&making), next(&other)], ["pulls.ask_review", "pulls.approve"]);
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

/// PR-6: a run cannot have its change approved by a run that it started, however many are between
/// them. A reviewer that people set up for every pull request is not started by the run.
#[test]
fn a_run_does_not_choose_who_approves_its_change() {
    let o = Org::new();
    let [maker, other] = ["Maker", "Other"].map(|n| o.add(n, "agent", Some("write")));
    let rule = json!({ "pattern": "main", "approvals": 1, "review": { "agents": "always", "same_sponsor": true } });
    o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule, "reason": "Owners look." }));
    let place = format!("repo:{}", o.repo);
    let flow = |name: &str, on: &str| {
        let text = format!("name = '{name}'\non = [{on}]\n[[steps]]\nid = 'x'\nrun = 'make'\n");
        let w = o.ok(&o.boss, "workflows.save", json!({ "place": place, "text": text }))["id"].clone();
        o.ok(&o.boss, "workflows.turn_on", json!({ "workflow": w }));
        w
    };
    let (help, _) = (flow("Help", "{ by_hand = true }"), flow("Review", "{ event = 'pull.created' }"));
    let within = |who: &Actor, run: &Value| Actor { run: Some(run["id"].as_str().unwrap().into()), ..who.clone() };
    let start = |who: &Actor| o.ok(who, "workflows.start", json!({ "workflow": help }));
    let making = within(&maker, &start(&maker));
    let (p, head) = o.propose(&making, "one", json!({}));
    let not = |who: &Actor| {
        let input = json!({ "pull": p, "head": head });
        o.ok(who, "pulls.approve", input)["approvals"].as_array().unwrap().last().unwrap()["not"].clone()
    };
    let helper = within(&other, &start(&making));
    assert_eq!(not(&helper), "took_part");
    assert_eq!(not(&within(&other, &start(&helper))), "took_part");
    assert_eq!(o.needs(p), ["approvals"]);

    let (e, r) = (&o.engine, o.engine.registry());
    while r.timers.keys().any(|kind| e.ring("r", kind, 10).unwrap())
        || r.workers.values().any(|w| w(e, "r", 10).unwrap())
    {}
    let all = o.ok(&o.boss, "runs.list", json!({ "place": place }))["items"].clone();
    let review = all.as_array().unwrap().iter().find(|r| r["name"] == "Review").unwrap();
    let cause = o.ok(&o.boss, "runs.get", json!({ "run": review["id"] }))["run"]["cause"].clone();
    assert_eq!((&cause["by"], cause["run"].as_str()), (&json!("event"), making.run.as_deref()));
    assert_eq!(not(&within(&other, review)), Value::Null);
    assert!(o.needs(p).is_empty());
}

/// PR-19: what an agent was unsure of is said, a person settles its assumptions, the ticket then says
/// so, and a correction waits for new commits.
#[test]
fn what_the_author_assumed_is_confirmed_or_corrected_and_the_ticket_says_so() {
    let o = Org::new();
    let maker = o.add("Maker", "agent", Some("write"));
    let ticket = o.ticket("Sell cakes");
    o.ok(&o.boss, "tickets.update", json!({ "ticket": ticket, "criteria": ["Cakes have a price"] }));
    let asks = || o.ok(&o.boss, "tickets.get", json!({ "ticket": ticket }))["ticket"].clone();
    let texts = || -> Vec<String> {
        asks()["criteria"].as_array().unwrap().iter().map(|c| c["text"].as_str().unwrap().into()).collect()
    };

    // An agent has to say it, and may do so later while it is a draft.
    let head = o.push(&maker, "cakes", None, &[o.main], &[("a", "1"), ("cakes", "15")]);
    let mut new = json!({ "repo": o.repo, "branch": "cakes", "title": "Sell cakes", "closes": [ticket] });
    assert!(o.no(&maker, "pulls.create", new.clone()).message.contains("`unsure`"));
    new["draft"] = json!(true);
    let p = o.ok(&maker, "pulls.create", new)["pull"]["id"].as_u64().unwrap();
    assert!(o.no(&maker, "pulls.ready", json!({ "pull": p })).message.contains("`unsure`"));
    let say = json!({ "pull": p, "tried": ["A table for each cake"], "assumed": ["Prices are in pesos", "Cakes are whole"], "least_sure": ["Rounding"] });
    o.ok(&maker, "pulls.say_unsure", say);
    let d = o.ok(&maker, "pulls.ready", json!({ "pull": p }));
    assert_eq!(d["unsure"].as_array().unwrap().len(), 4);
    let number = |text: &str| {
        let all = o.get(p)["unsure"].as_array().unwrap().clone();
        all.into_iter().find(|d| d["text"] == text).unwrap()["n"].clone()
    };
    let (pesos, whole) = (number("Prices are in pesos"), number("Cakes are whole"));

    // Plumbline adds what no evidence addresses.
    let open = &d["unaddressed"][0];
    assert_eq!((&open["ticket"], &open["text"]), (&json!(ticket), &json!("Cakes have a price")));
    let criterion = json!({ "ticket": ticket, "criterion": open["criterion"] });

    // Only a person who can write to the ticket says what is wanted.
    let settle = "pulls.settle_assumption";
    assert_eq!(o.no(&maker, settle, json!({ "pull": p, "n": pesos })).code, kernel::op::RefusalCode::NeedsPerson);
    let guest = o.add("Guest", "person", Some("write"));
    o.ok(&o.boss, "access.change_team", json!({ "team": "core", "visibility": "private" }));
    o.no(&guest, settle, json!({ "pull": p, "n": pesos }));
    assert_eq!(o.get(p)["unsure"].as_array().unwrap().iter().filter(|d| !d["settled"].is_null()).count(), 0);
    // What it leaves open is not told to who cannot see the ticket.
    assert_eq!(o.ok(&guest, "pulls.get", json!({ "pull": p }))["unaddressed"], json!([]));

    o.at(20, &o.boss, settle, json!({ "pull": p, "n": pesos })).unwrap();
    assert!(asks()["description"].as_str().unwrap().ends_with("## Settled along the way\n\n- Prices are in pesos"));
    // Confirming it is no new request, so nobody is told that what was asked for changed.
    let astray = || o.ok(&o.boss, "wish.astray", json!({})).to_string().contains("\"changed\"");
    assert!(!astray());
    let d = o.ok(&o.boss, settle, json!({ "pull": p, "about": criterion }));
    assert_eq!(d["unaddressed"], json!([]));
    assert_eq!(o.needs(p), Vec::<String>::new());

    let slices = json!({ "pull": p, "n": whole, "correction": "Cakes are sold by the slice" });
    let d = o.at(30, &o.boss, settle, slices).unwrap();
    assert_eq!(texts(), ["Cakes have a price", "Cakes are sold by the slice"]);
    assert!(!astray(), "the pull request says itself that it was corrected, and whoever did that is not asked again");
    // Another one for the same ticket was not corrected, and no longer fits what the ticket asks for.
    o.push(&maker, "cakes-too", None, &[o.main], &[("a", "1"), ("cakes", "16")]);
    let too =
        json!({ "repo": o.repo, "branch": "cakes-too", "title": "Sell cakes too", "closes": [ticket], "unsure": {} });
    o.ok(&o.boss, "access.give", json!({ "place": "team:core", "to": { "member": maker.member }, "level": "write" }));
    let too = o.ok(&maker, "pulls.create", too)["pull"]["id"].clone();
    assert!(astray());
    o.ok(&maker, "pulls.close", json!({ "pull": too }));
    assert_eq!((o.needs(p), &d["needed"][0]["waits"]), (vec!["corrected".into()], &json!("author")));
    assert_eq!((&d["unaddressed"], &o.get(p)["pull"]["needs_work"]), (&json!([]), &json!(true)));
    assert!(o.merge(&o.boss, p, head).is_err());

    // Someone who was wrong about that takes it back, and the ticket no longer asks for it.
    o.ok(&o.boss, settle, json!({ "pull": p, "n": whole }));
    assert_eq!((texts(), o.needs(p)), (vec!["Cakes have a price".to_owned()], vec![]));
    let said = asks()["description"].as_str().unwrap().to_owned();
    assert!(
        said.ends_with(
            "- Prices are in pesos\n- Pull request 1 may leave this open: Cakes have a price\n- Cakes are whole"
        ),
        "{said}"
    );

    // Corrected again, new commits answer it.
    o.ok(&o.boss, settle, json!({ "pull": p, "n": whole, "correction": "Cakes are sold by the slice" }));
    assert!(!asks()["description"].as_str().unwrap().contains("whole"));
    let next = o.push(&maker, "cakes", Some(head), &[head], &[("a", "1"), ("cakes", "2 a slice")]);
    assert_eq!((o.needs(p), o.get(p)["pull"]["needs_work"].clone()), (vec![], json!(false)));
    o.merge(&o.boss, p, next).unwrap();
}

/// PR-6: an agent cannot bring its own reviewer, however generous the branch's rules are.
#[test]
fn an_agent_does_not_review_what_made_it_or_what_it_made() {
    let o = Org::new();
    let rule = json!({ "pattern": "main", "approvals": 2, "review": { "agents": "always", "same_sponsor": true } });
    o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule, "reason": "To try it" }));
    let place = format!("repo:{}", o.repo);
    let save = |who: &Actor, id: Option<&Actor>, name: &str| {
        let text = format!("name = '{name}'\ninstructions = 'Help, says {}.'\n", who.member);
        let mut i = json!({ "text": text });
        if let Some(a) = id {
            i["agent"] = json!(a.member);
        }
        let id_is_new = id.is_none();
        let id = o.ok(who, "agents.save", i)["agent"]["id"].as_str().unwrap().to_owned();
        if id_is_new {
            o.ok(&o.boss, "access.give", json!({ "place": place, "to": { "member": id }, "level": "write" }));
            // Only those who manage the organization can add agents.
            if name.starts_with("Lead") || name == "Free" {
                o.ok(&o.boss, "access.set_role", json!({ "member": id, "role": "admin" }));
            }
        }
        Actor::member(&id, "web")
    };
    let lead = save(&o.boss, None, "Lead");
    let below = save(&lead, None, "Lead below");
    let [maker, other] = ["Maker", "Other"].map(|n| save(&lead, None, n));
    let deep = save(&below, None, "Deep");
    let [free, changed, also_free] = ["Free", "Changed", "Also free"].map(|n| save(&o.boss, None, n));
    save(&lead, Some(&changed), "Changed");
    // What a person writes later does not take it back.
    save(&o.boss, Some(&changed), "Changed");

    let (p, head) = o.propose(&maker, "one", json!({}));
    let not = |who: &Actor| {
        o.ok(who, "pulls.approve", json!({ "pull": p, "head": head }));
        let all = o.get(p)["approvals"].as_array().unwrap().clone();
        all.iter().find(|a| a["by"]["member"] == json!(who.member)).unwrap()["not"].clone()
    };
    for who in [&lead, &other, &deep, &changed] {
        assert_eq!(not(who), "related");
    }
    assert_eq!(not(&free), Value::Null);
    assert_eq!(o.needs(p), ["approvals"]);
    // Reviewers have to be independent of each other too.
    save(&free, None, "Helper of Free");
    let q = save(&free, None, "Second of Free");
    assert_eq!(not(&q), "related");
    assert_eq!(not(&also_free), Value::Null);
    assert!(o.needs(p).is_empty());
}

/// PR-6: nobody approves their own change through an agent of theirs, however generous the branch's
/// rules are. Where a team sponsors the agent, the rules decide.
#[test]
fn an_agent_does_not_approve_for_the_person_who_sponsors_it() {
    let o = Org::new();
    let set = |same: bool, approvals: u8| {
        let review = json!({ "agents": "always", "same_sponsor": same });
        let rule = json!({ "pattern": "main", "approvals": approvals, "review": review });
        o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule, "reason": "To try it" }));
    };
    set(true, 2);
    let [ada, bo] = ["Ada", "Bo"].map(|n| o.add(n, "person", Some("write")));
    o.ok(&o.boss, "access.create_team", json!({ "name": "Money", "handle": "money" }));
    o.ok(&o.boss, "access.add_to_team", json!({ "team": "money", "member": ada.member }));
    let place = format!("repo:{}", o.repo);
    o.ok(&o.boss, "access.give", json!({ "place": place, "to": { "team": "money" }, "level": "write" }));
    let agent = |name: &str, sponsor: Value| {
        let a = o.add(name, "agent", Some("write"));
        o.ok(&o.boss, "access.set_sponsor", json!({ "agent": a.member, "sponsor": sponsor }));
        a
    };
    let of = |who: &Actor| json!({ "member": who.member });
    let (hers, second, his) = (agent("Hers", of(&ada)), agent("Second", of(&ada)), agent("His", of(&bo)));
    let teams = agent("Teams", json!({ "team": "money" }));

    let (p, head) = o.propose(&ada, "one", json!({}));
    let not = |p: u64, head: Oid, who: &Actor| {
        o.ok(who, "pulls.approve", json!({ "pull": p, "head": head }));
        let all = o.get(p)["approvals"].as_array().unwrap().clone();
        let of = |who: &Actor| all.iter().find(|a| a["by"]["member"] == json!(who.member)).unwrap()["not"].clone();
        of(who)
    };
    assert_eq!(not(p, head, &hers), "sponsor_contributed");
    assert_eq!(not(p, head, &teams), Value::Null);
    assert_eq!(not(p, head, &his), Value::Null);
    assert!(o.needs(p).is_empty());
    // Bo and Bo's agent are not two reviewers.
    assert_eq!(not(p, head, &bo), Value::Null);
    let all = o.get(p)["approvals"].clone();
    let his_now = all.as_array().unwrap().iter().find(|a| a["by"]["member"] == json!(his.member)).unwrap();
    assert_eq!(his_now["not"], "sponsor_contributed");

    // Two agents of the same person, and an agent of a team that she is in: the rules decide.
    let (q, tip) = o.propose(&second, "two", json!({}));
    assert_eq!(not(q, tip, &hers), Value::Null);
    set(false, 2);
    assert_eq!(not(q, tip, &hers), "same_sponsor");
    assert_eq!(not(p, head, &teams), "same_sponsor");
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
        assert!(says.contains("has ended") && says.contains("Take it again"), "{says}");
    }
    let other = try_push(over, &bob, "prices", Some(other), "g").unwrap();
    o.at(over, &bob, "tickets.claim", json!({ "ticket": ticket })).unwrap();
    let says = try_push(over, &ada, "prices", Some(other), "h").unwrap_err();
    assert!(says.contains("Bob holds"), "{says}");
    try_push(over, &bob, "prices", Some(other), "h").unwrap();
}

/// CODE-4: from a line to the reasons for it. CODE-12: the same for what a release has.
#[test]
fn a_line_leads_to_the_pull_request_and_tickets_behind_it() {
    let o = Org::new();
    let ada = o.add("Ada", "person", Some("write"));
    o.ok(&o.boss, "access.create_team", json!({ "name": "H", "handle": "h", "visibility": "private" }));
    let hidden = o.ok(&o.boss, "tickets.create", json!({ "team": "h", "title": "Secret" }))["id"].clone();
    let known = o.ticket("Known");
    let (p, head) = o.propose(&o.boss, "one", json!({ "closes": [hidden, known] }));
    let tip = o.merge(&o.boss, p, head).unwrap()["pull"]["landed"]["commit"].clone();
    let on = |who: &Actor, path: &str| o.ok(who, "code.blame", json!({ "repo": o.repo, "path": path }));

    let (all, some) = (
        json!([format!("ticket:{}", hidden.as_str().unwrap()), format!("ticket:{known}")]),
        json!([format!("ticket:{known}")]),
    );
    for (who, tickets) in [(&o.boss, &all), (&ada, &some)] {
        let b = on(who, "one");
        let line = b["pieces"][0]["commit"].as_str().unwrap().to_owned();
        let why = &b["brought"][&line];
        assert_eq!(
            (&why["subject"], &why["title"], &why["tickets"]),
            (&json!(format!("pull:{p}")), &json!("A change"), tickets)
        );
        // The merge itself came with it too.
        let c = o.ok(who, "code.commit", json!({ "repo": o.repo, "commit": tip }));
        assert_eq!(c["brought"], *why);
    }
    // What was pushed without one says nothing.
    assert_eq!(on(&ada, "a")["brought"], json!({}));

    let release = json!({ "repo": o.repo, "tag": "v1", "at": "main" });
    let made = o.ok(&ada, "code.create_release", release);
    assert_eq!((&made["pulls"][0]["subject"], &made["pulls"][0]["tickets"]), (&json!(format!("pull:{p}")), &some));
    // Editing it does not lose what the editor cannot see.
    o.ok(&ada, "code.edit_release", json!({ "repo": o.repo, "release": "v1", "tag": "v1", "title": "One" }));
    let seen = o.ok(&o.boss, "code.get_release", json!({ "repo": o.repo, "release": "v1" }));
    assert_eq!(seen["pulls"][0]["tickets"], all);
}

/// CODE-12, PLAN-17: what waits for a release, what its notes say to those who use it, which version is
/// the newest, and which one has a change.
#[test]
fn a_release_says_what_is_new_and_a_change_says_which_version_has_it() {
    let o = Org::new();
    let act = |op: &str, i: Value| o.ok(&o.boss, op, i);
    let land = |branch: &str, title: &str, more: Value| {
        let mut i = json!({ "title": title });
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let (p, head) = o.propose(&o.boss, branch, i);
        o.merge(&o.boss, p, head).unwrap();
        p
    };
    let later = std::cell::Cell::new(10);
    let publish = |tag: &str, at: &str, more: Value| {
        let mut i = json!({ "repo": o.repo, "tag": tag, "at": at });
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        // One after another, as they were published.
        later.set(later.get() + 1);
        o.at(later.get(), &o.boss, "code.create_release", i).unwrap()
    };
    let draft = |at: &str| act("code.draft_notes", json!({ "repo": o.repo, "tag": "", "at": at }));
    let with = |about: String| act("code.released_in", json!({ "about": about }))["places"].clone();
    let old = land("scan", "Sell by scanning", json!({}));
    // Without a release of anything, it is there once it is merged.
    assert_eq!((with(format!("pull:{old}")), &draft("main")["next"]), (json!([]), &Value::Null));
    let first = publish("v1.4.0", "main", json!({}));
    assert_eq!(with(format!("pull:{old}"))[0]["release"]["tag"], "v1.4.0");
    let edit = |from: &Value, onto: &str, message: &str| {
        let i = json!({ "repo": o.repo, "from": from, "new_branch": onto, "message": message, "changes": [{ "do": "add", "path": onto, "text": "x" }] });
        act("code.edit", i)
    };
    edit(&first["commit"], "old", "Cut no line off");

    let ann = act("customers.save", json!({ "name": "Acorn", "email": "ann@acorn.example" }))["id"].clone();
    let invoice = o.ticket("Pay by invoice");
    let ask = json!({ "customer": ann, "text": "We have no card.", "matters": "blocking", "said_in": "elsewhere", "about": [format!("ticket:{invoice}")] });
    act("customers.ask", ask);
    let news = || act("customers.get", json!({ "customer": ann }))["news"].as_array().unwrap().len();
    let paid = land("invoice", "feat(pay): pay by *invoice*", json!({ "closes": [invoice] }));
    land("basket", "refactor(core): split the basket", json!({}));
    let dim = land("dim", "Dim the screen", json!({}));
    let back = act("pulls.revert", json!({ "pull": dim, "reason": "Too dark." }))["pull"].clone();
    o.merge(&o.boss, back["id"].as_u64().unwrap(), back["head"].as_str().unwrap().parse().unwrap()).unwrap();
    land("beep", "Beep once", json!({}));

    let d = draft("main");
    let beep = d["pulls"][0]["subject"].as_str().unwrap();
    let notes = format!(
        "## What is new\n\n- Pay by invoice (pull:{paid})\n- Beep once ({beep})\n\nAlso one change behind the scenes.\n"
    );
    assert_eq!((&d["since"], &d["next"], &d["notes"]), (&json!("v1.4.0"), &json!("v1.5.0"), &json!(notes)));
    let kinds: Vec<&Value> = d["pulls"].as_array().unwrap().iter().map(|p| &p["shown_as"]).collect();
    assert_eq!(kinds, ["new", "taken_back", "taken_back", "inside", "new"]);
    // It is done, and nobody has it yet, so the customer is not told.
    assert_eq!((with(format!("ticket:{invoice}"))[0]["release"].clone(), news()), (Value::Null, 0));

    // An early version is not for everyone, and the next one says all that is new since the last that was.
    publish("v2.0.0-rc.1", "main", json!({ "early": true }));
    assert_eq!((with(format!("ticket:{invoice}"))[0]["release"]["early"].clone(), news()), (json!(true), 0));
    let new = publish("v2.0.0", "main", json!({ "notes": "Pay by invoice." }));
    assert_eq!((&new["since"], new["pulls"].as_array().unwrap().len()), (&first["id"], 5));
    assert_eq!((with(format!("ticket:{invoice}"))[0]["release"]["tag"].clone(), news()), (json!("v2.0.0"), 1));

    let nothing = draft("main");
    assert_eq!((&nothing["since"], &nothing["pulls"], &nothing["notes"]), (&json!("v2.0.0"), &json!([]), &json!("")));

    // A repair of the old version comes out later, and is not the newest one.
    assert_eq!(draft("old")["next"], "v1.4.1");
    publish("v1.4.1", "old", json!({ "draft": true }));
    let all = || act("code.releases", json!({ "repo": o.repo }));
    assert_eq!((&all()["items"][0]["others"], &all()["items"][0]["since"]), (&json!(1), &first["id"]));
    act("code.edit_release", json!({ "repo": o.repo, "release": "v1.4.1", "tag": "v1.4.1", "publish": true }));
    assert_eq!((&all()["latest"], &all()["items"].as_array().unwrap().len()), (&new["id"], &4));
}

/// CODE-10: a rule can ask for more where critical code changes, and only there.
#[test]
fn critical_code_needs_the_approvals_that_its_rule_asks_for() {
    let o = Org::new();
    let (ada, eve) = (o.add("Ada", "person", Some("write")), o.add("Eve", "person", Some("write")));
    let write = |from: Oid, onto: Option<&str>, path: &str, text: &str| {
        let changes = json!([{ "do": "add", "path": path, "text": text }]);
        let input = json!({ "repo": o.repo, "from": from, "new_branch": onto, "message": "Edit", "changes": changes });
        o.ok(&o.boss, "code.edit", input)["commit"].as_str().unwrap().parse::<Oid>().unwrap()
    };
    let main = write(o.main, None, ".forge/critical", "money/** -- moves money\n");
    let rule = json!({ "pattern": "main", "approvals": 1, "critical": { "approvals": 2 } });
    o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule, "reason": "We agreed on it." }));
    let propose = |branch: &str, path: &str| {
        let head = write(main, Some(branch), path, "new");
        let input = json!({ "repo": o.repo, "branch": branch, "title": "A change", "description": "Why." });
        (o.ok(&o.boss, "pulls.create", input)["pull"]["id"].as_u64().unwrap(), head)
    };
    let approve = |who: &Actor, p: u64, head: Oid| o.ok(who, "pulls.approve", json!({ "pull": p, "head": head }));

    let (plain, plain_head) = propose("plain", "docs");
    let (risky, risky_head) = propose("risky", "money/pay");
    while o.engine.registry().workers.values().any(|work| work(&o.engine, "r", 10).unwrap()) {}
    // Who is refused is told of the list of critical code too, where that is why more is asked for.
    let behind = |p: u64, head: Oid| {
        let r = o.merge(&o.boss, p, head).unwrap_err();
        let of = |b: &Value| (b["rule"].as_str().unwrap().split(':').next().unwrap().to_owned(), b["reason"].clone());
        r.detail["rules"].as_array().unwrap().iter().map(of).collect::<Vec<_>>()
    };
    let agreed = ("branch_rule".to_owned(), json!("We agreed on it."));
    assert_eq!(behind(plain, plain_head), std::slice::from_ref(&agreed));
    assert_eq!(behind(risky, risky_head), [agreed, ("critical_code".to_owned(), json!("Edit"))]);
    let push = json!({ "repo": o.repo, "from": main, "branch": "main", "message": "Edit", "changes": [{ "do": "add", "path": "money/pay", "text": "new" }] });
    let r = o.at(10, &o.boss, "code.edit", push).unwrap_err();
    assert!(r.message.contains("Critical code of") && r.message.contains("needs 2 approving reviews"), "{}", r.message);
    approve(&ada, plain, plain_head);
    approve(&ada, risky, risky_head);
    assert_eq!((o.needs(plain), o.needs(risky)), (vec![], vec!["approvals".to_owned()]));
    assert!(o.merge(&o.boss, risky, risky_head).is_err());
    approve(&eve, risky, risky_head);
    let landed = o.merge(&o.boss, risky, risky_head).unwrap()["pull"]["landed"].clone();
    assert_eq!(landed["met"][0]["what"]["approvals"]["asked"], json!(2));
    o.settle();
    o.merge(&o.boss, plain, plain_head).unwrap();
}

/// TKT-15 and FAC-5: agents get what a repository says, as it is on its default branch.
#[test]
fn guidance_follows_the_default_branch() {
    let o = Org::new();
    let told = |path: &str| o.at(10, &o.boss, "tickets.guidance", json!({ "repository": o.repo, "path": path }));
    let one = o.push(&o.boss, "main", Some(o.main), &[o.main], &[("CLAUDE.md", "Use tabs."), ("a", "1")]);
    assert_eq!(told("CLAUDE.md").unwrap()["text"], "Use tabs.");
    assert!(told("a").is_err());
    // Another branch says nothing until it is the default one.
    o.push(&o.boss, "next", None, &[one], &[("AGENTS.md", "Use spaces.")]);
    assert!(told("AGENTS.md").is_err());
    o.ok(&o.boss, "code.edit_repository", json!({ "repo": o.repo, "default_branch": "next" }));
    assert_eq!(told("AGENTS.md").unwrap()["text"], "Use spaces.");
    assert!(told("CLAUDE.md").is_err());
}

impl Org {
    /// What a branch has in it, by name.
    fn on(&self, branch: &str) -> Vec<(String, String)> {
        let (repo, name) = (self.repo.clone(), format!("refs/heads/{branch}"));
        let read = |v: &View| {
            let r = code::ops::find(v, &repo)?;
            let tip = code::gate::current(v, &r, &name)?.unwrap().target();
            let s = r.reader(v)?;
            let tree = objects::Source::commit(&s, tip).unwrap().tree;
            let entries = objects::Source::tree(&s, tree).unwrap();
            let text = |id| String::from_utf8(objects::Source::need(&s, id).unwrap().data).unwrap();
            Ok(entries.into_iter().map(|e| (String::from_utf8(e.name.to_vec()).unwrap(), text(e.id))).collect())
        };
        self.engine.look("r", self.boss.clone(), 10, read).unwrap().0
    }
    fn open(&self, who: &Actor, branch: &str, into: &str) -> u64 {
        let input = json!({ "repo": self.repo, "branch": branch, "into": into, "title": branch, "description": "D", "unsure": {} });
        self.ok(who, "pulls.create", input)["pull"]["id"].as_u64().unwrap()
    }
    fn head(&self, pull: u64) -> Oid {
        self.get(pull)["pull"]["head"].as_str().unwrap().parse().unwrap()
    }
    /// The files that a pull request itself changes.
    fn own(&self, pull: u64) -> Vec<String> {
        let t = &self.get(pull)["pull"]["trial"];
        let id = |k: &str| t[k].as_str().unwrap().parse::<Oid>().unwrap();
        let (base, head, repo) = (id("base"), id("head"), self.repo.clone());
        let read = |v: &View| {
            let s = code::ops::find(v, &repo)?.reader(v)?;
            let tree = |c| Some(objects::Source::commit(&s, c).unwrap().tree);
            Ok(objects::diff::trees(&s, tree(base), tree(head)).unwrap().into_iter().map(|c| c.path).collect())
        };
        self.engine.look("r", self.boss.clone(), 10, read).unwrap().0
    }
    fn stack(&self, of: u64) -> Vec<(u64, bool, Value)> {
        let s = self.ok(&self.boss, "pulls.stack", json!({ "pull": of }));
        let layers = s["layers"].as_array().unwrap().iter();
        layers.map(|l| (l["pull"].as_u64().unwrap(), l["behind"] == true, l["conflicts"].clone())).collect()
    }
}

/// CODE-3: agents leave a branch behind for each change. It is done once all of it has merged, and
/// nothing open builds on it.
#[test]
fn a_branch_is_done_once_all_of_it_merged_and_nothing_builds_on_it() {
    let o = Org::new();
    let boss = &o.boss;
    let of = |name: &str| -> Option<(u64, String, bool, bool)> {
        let all = o.ok(boss, "pulls.branches", json!({ "repo": o.repo }));
        let b = all["items"].as_array().unwrap().iter().find(|b| b["name"] == name)?.clone();
        let (pull, state) = (b["pull"].as_u64().unwrap(), b["state"].as_str().unwrap().to_owned());
        Some((pull, state, b["moved_on"] == true, b["done"] == true))
    };
    let known = |pull: u64, state: &str, moved_on: bool, done: bool| Some((pull, state.to_owned(), moved_on, done));
    let a = o.push(boss, "a", None, &[o.main], &[("a", "1"), ("new", "1")]);
    let b = o.push(boss, "b", None, &[a], &[("a", "1"), ("new", "1"), ("b", "1")]);
    assert_eq!((of("a"), of("main")), (None, None), "nobody proposed it");
    let (pa, pb) = (o.open(boss, "a", "main"), o.open(boss, "b", "a"));
    assert_eq!(of("a"), known(pa, "open", false, false));
    // Closed is not merged.
    o.ok(boss, "pulls.close", json!({ "pull": pa }));
    assert_eq!(of("a"), known(pa, "closed", false, false));
    o.ok(boss, "pulls.reopen", json!({ "pull": pa }));
    let to_main = json!({ "pull": pb, "into": "main" });
    o.merge(boss, pa, a).unwrap();
    o.settle();
    if o.get(pb)["pull"]["into"] == "a" {
        assert_eq!(of("a"), known(pa, "merged", false, false), "another one goes into it");
        o.ok(boss, "pulls.edit", to_main);
    }
    assert_eq!(of("a"), known(pa, "merged", false, true));
    // What came later has not merged.
    let more = o.push(boss, "a", Some(a), &[a], &[("a", "1"), ("new", "2")]);
    assert_eq!(of("a"), known(pa, "merged", true, false));
    let again = o.open(boss, "a", "main");
    assert_eq!(of("a"), known(again, "open", false, false));
    o.merge(boss, again, more).unwrap();
    assert_eq!(of("a"), known(again, "merged", false, true), "the last one counts");
    // Someone who may not read the repository learns nothing.
    o.ok(boss, "code.set_visibility", json!({ "repo": o.repo, "visibility": "private", "confirm": "app" }));
    let eve = o.add("Eve", "person", None);
    o.no(&eve, "pulls.branches", json!({ "repo": o.repo }));
    assert_eq!(of("b").map(|b| b.0), Some(pb), "{b}");
}

/// CODE-3: with many agents nobody deletes branches by hand. What is still needed stays.
#[test]
fn a_branch_goes_by_itself_once_it_merged_if_the_repository_says_so() {
    let o = Org::new();
    let boss = &o.boss;
    let there = || -> Vec<String> {
        let all = o.ok(boss, "code.branches", json!({ "repo": o.repo }));
        all["items"].as_array().unwrap().iter().map(|b| b["name"].as_str().unwrap().to_owned()).collect()
    };
    let propose = |branch: &str| {
        let main: Oid = {
            let all = o.ok(boss, "code.branches", json!({ "repo": o.repo, "starting": "main" }));
            all["items"][0]["commit"].as_str().unwrap().parse().unwrap()
        };
        let mut files = o.on("main");
        files.push((branch.to_owned(), "1".to_owned()));
        let files: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let head = o.push(boss, branch, None, &[main], &files);
        (o.open(boss, branch, "main"), head)
    };
    let land = |p: (u64, Oid)| {
        o.merge(boss, p.0, p.1).unwrap();
        o.settle();
    };
    land(propose("before"));
    assert_eq!(there(), ["before", "main"], "nobody asked for it");
    let ada = o.add("Ada", "person", Some("write"));
    o.no(&ada, "code.edit_repository", json!({ "repo": o.repo, "delete_merged": true }));
    o.ok(boss, "code.edit_repository", json!({ "repo": o.repo, "delete_merged": true }));

    // One is built on another. That one goes, and the upper one goes into main now.
    let low = propose("low");
    let mut files = o.on("low");
    files.push(("high".into(), "1".into()));
    let files: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    o.push(boss, "high", None, &[low.1], &files);
    let high = o.open(boss, "high", "low");
    land(low);
    assert_eq!(there(), ["before", "high", "main"]);
    assert_eq!((o.get(high)["pull"]["into"].clone(), o.state(high)), (json!("main"), "open".to_owned()));
    // It can come back, as the commit is still there.
    let back = json!({ "repo": o.repo, "moves": [{ "name": "refs/heads/low", "to": low.1.to_string() }] });
    o.ok(boss, "code.push", back);
    o.settle();
    assert_eq!(there(), ["before", "high", "low", "main"]);

    // A protected one stays, and so does one that was only closed.
    let rule = json!({ "pattern": "keep", "checks": ["test"] });
    let kept = propose("keep");
    o.ok(boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule, "reason": "We agreed on it." }));
    land(kept);
    let closed = propose("closed");
    o.ok(boss, "pulls.close", json!({ "pull": closed.0 }));
    o.settle();
    assert_eq!(there(), ["before", "closed", "high", "keep", "low", "main"]);
}

#[test]
fn those_above_follow_when_a_lower_one_changes_or_merges() {
    for method in ["merge", "squash", "rebase"] {
        let o = Org::new();
        let (ada, bo) = (o.add("Ada", "person", Some("write")), o.add("Bo", "person", Some("write")));
        let rule = json!({ "pattern": "main", "method": method });
        o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule, "reason": "We agreed on it." }));
        let a = o.push(&ada, "a", None, &[o.main], &[("a", "1"), ("low", "1")]);
        let b = o.push(&bo, "b", None, &[a], &[("a", "1"), ("low", "1"), ("mid", "1")]);
        o.push(&bo, "c", None, &[b], &[("a", "1"), ("low", "1"), ("mid", "1"), ("top", "1")]);
        let (pa, pb, pc) = (o.open(&ada, "a", "main"), o.open(&bo, "b", "a"), o.open(&bo, "c", "b"));
        let calm = json!([]);
        let expected = |n: &[u64]| n.iter().map(|p| (*p, false, calm.clone())).collect::<Vec<_>>();
        assert_eq!(o.stack(pb), expected(&[pa, pb, pc]));
        assert_eq!(o.needs(pb), ["before"]);

        // The lowest one is rewritten. Everything above has the new version, and only its own change.
        let a2 = o.push(&ada, "a", Some(a), &[o.main], &[("a", "1"), ("low", "2")]);
        o.settle();
        assert_eq!(o.stack(pc), expected(&[pa, pb, pc]));
        assert_eq!((o.own(pb), o.own(pc)), (vec!["mid".to_owned()], vec!["top".to_owned()]));
        assert_eq!(o.on("c")[1].1, "2");
        // Nobody becomes a contributor by what Plumbline does.
        let by = o.get(pc)["pull"]["contributors"].clone();
        assert_eq!(by, json!([{ "member": bo.member }]));

        // It merges, in whatever form. The next one goes to main now, still with only its own change.
        o.merge(&ada, pa, a2).unwrap();
        o.settle();
        let d = o.get(pb);
        assert_eq!((&d["pull"]["into"], &d["needed"]), (&json!("main"), &json!([])), "{method}");
        assert_eq!((o.own(pb), o.own(pc)), (vec!["mid".to_owned()], vec!["top".to_owned()]), "{method}");
        assert_eq!(o.stack(pc), expected(&[pb, pc]));

        // One in the middle is changed so that the top does not fit any more, which it says.
        let was = o.head(pb);
        let files = [("a", "1"), ("low", "2"), ("mid", "2"), ("top", "other")];
        o.push(&bo, "b", Some(was), &[was], &files);
        o.settle();
        assert_eq!(o.stack(pc)[1], (pc, true, json!(["top"])));
        assert_eq!(o.needs(pc), ["conflicts", "before"]);
        assert_eq!(o.on("c")[3].1, "1", "nothing is guessed");
    }
}

#[test]
fn a_conflict_names_the_change_it_came_from_and_can_be_settled_here() {
    let o = Org::new();
    let ada = o.add("Ada", "person", Some("write"));
    let text = |line: &str| format!("one\n{line}\nthree\n");
    let base = o.push(&o.boss, "main", Some(o.main), &[o.main], &[("a", &text("two")), ("b", "1")]);
    let mine = o.push(&ada, "mine", None, &[base], &[("a", &text("mine")), ("b", "1")]);
    let theirs = o.push(&o.boss, "theirs", None, &[base], &[("a", &text("theirs")), ("b", "2")]);
    let other = o.push(&o.boss, "other", None, &[base], &[("a", &text("two")), ("b", "1"), ("c", "1")]);
    let (p, q, r) = (o.open(&ada, "mine", "main"), o.open(&o.boss, "theirs", "main"), o.open(&o.boss, "other", "main"));
    o.merge(&o.boss, q, theirs).unwrap();
    o.merge(&o.boss, r, other).unwrap();
    assert_eq!(o.needs(p), ["conflicts"]);

    let c = o.ok(&ada, "pulls.conflicts", json!({ "pull": p }));
    let found = c["conflicts"].as_array().unwrap();
    assert_eq!((found.len(), &found[0]["path"], &found[0]["simple"]), (1, &json!("a"), &json!(true)));
    let causes: Vec<u64> = found[0]["causes"].as_array().unwrap().iter().map(|c| c["pull"].as_u64().unwrap()).collect();
    assert_eq!(causes, [q], "the other one touched nothing of this");
    let open = json!({ "open": { "before": "two\n", "here": "mine\n", "there": "theirs\n" } });
    assert_eq!(found[0]["parts"], json!([{ "same": "one\n" }, open, { "same": "three\n" }]));

    let settle = |head: Value, files: Value| {
        o.at(10, &ada, "pulls.settle_conflicts", json!({ "pull": p, "head": head, "onto": c["onto"], "files": files }))
    };
    let both = json!([{ "path": "a", "choice": { "text": text("both") } }]);
    assert!(settle(json!(base), both.clone()).unwrap_err().message.contains("moved"));
    assert!(settle(c["head"].clone(), json!([])).unwrap_err().message.contains("a should have"));
    let marked = json!([{ "path": "a", "choice": { "text": "<<<<<<< mine\n" } }]);
    assert!(settle(c["head"].clone(), marked).unwrap_err().message.contains("markers"));
    let head: Oid = settle(c["head"].clone(), both).unwrap()["head"].as_str().unwrap().parse().unwrap();
    assert_ne!(head, mine);
    assert!(o.needs(p).is_empty());
    o.merge(&ada, p, head).unwrap();
    let now: Vec<(String, String)> = o.on("main");
    assert_eq!(now, [("a".into(), text("both")), ("b".into(), "2".into()), ("c".into(), "1".into())]);
}

#[test]
fn reverting_takes_back_one_change_and_nothing_after_it() {
    for method in ["merge", "squash", "rebase"] {
        let o = Org::new();
        let rule = json!({ "pattern": "main", "method": method });
        o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule, "reason": "We agreed on it." }));
        let done = o.ticket("Done");
        let (p, head) = o.propose(&o.boss, "one", json!({ "closes": [done] }));
        o.no(&o.boss, "pulls.revert", json!({ "pull": p, "reason": "Too early." }));
        o.merge(&o.boss, p, head).unwrap();
        let (q, head) = o.propose(&o.boss, "two", json!({}));
        o.merge(&o.boss, q, head).unwrap();
        assert_eq!(o.status(&done), "done");
        let bug = o.ticket("The lights are out");

        let new =
            o.ok(&o.boss, "pulls.revert", json!({ "pull": p, "reason": "It broke the lights.", "closes": [bug] }));
        assert_eq!((&new["pull"]["reverts"], &new["pull"]["description"]), (&json!(p), &json!("It broke the lights.")));
        let id = new["pull"]["id"].as_u64().unwrap();
        // Until that merges, it is only on its way. One that was closed takes nothing back.
        let stands = |o: &Org| (o.get(p)["reverted_by"].clone(), o.get(p)["taken_back"].clone());
        assert_eq!(stands(&o), (json!([id]), json!(false)));
        o.ok(&o.boss, "pulls.close", json!({ "pull": id }));
        assert_eq!(stands(&o), (json!([]), json!(false)));
        o.ok(&o.boss, "pulls.reopen", json!({ "pull": id }));
        o.merge(&o.boss, id, o.head(id)).unwrap();
        let names: Vec<String> = o.on("main").into_iter().map(|f| f.0).collect();
        assert_eq!(names, ["a", "two"], "{method}");
        assert_eq!(stands(&o), (json!([id]), json!(true)));
        // What it finished is open again.
        assert_ne!(o.status(&done), "done");
        assert_eq!(o.status(&bug), "done");
        let again = o.no(&o.boss, "pulls.revert", json!({ "pull": p, "reason": "Again." })).message;
        assert!(again.contains("already"), "{again}");
    }
}

/// PR-16: whoever cannot take it back by itself is told which ones came after it on the same files.
#[test]
fn what_was_built_on_a_change_is_named_when_it_cannot_be_reverted() {
    let o = Org::new();
    let mut last = o.main;
    let mut all = vec![];
    for (branch, text) in [("one", "1\n"), ("two", "2\n"), ("three", "3\n")] {
        let head = o.push(&o.boss, branch, None, &[last], &[("a", text)]);
        let p = o.open(&o.boss, branch, "main");
        o.merge(&o.boss, p, head).unwrap();
        last = o.get(p)["pull"]["landed"]["commit"].as_str().unwrap().parse().unwrap();
        all.push(p);
    }
    let no = o.no(&o.boss, "pulls.revert", json!({ "pull": all[0], "reason": "It is wrong." })).message;
    assert!(no.contains(&format!("Revert #{}, #{} first", all[2], all[1])), "{no}");
    // The last one can go, and what takes it back is not in the way of the one before.
    let back = o.ok(&o.boss, "pulls.revert", json!({ "pull": all[2], "reason": "It is wrong." }));
    let id = back["pull"]["id"].as_u64().unwrap();
    o.merge(&o.boss, id, o.head(id)).unwrap();
    o.ok(&o.boss, "pulls.revert", json!({ "pull": all[1], "reason": "It is wrong." }));
}

/// Stands in for the chat area, which has its own tests.
#[test]
fn a_comment_stays_with_its_lines_and_its_suggestion_becomes_a_commit() {
    let o = Org::new();
    let (ada, bot) = (o.add("Ada", "person", Some("write")), o.add("Bot", "agent", Some("write")));
    let rule = json!({ "pattern": "main", "review": { "threads": true } });
    o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule, "reason": "We agreed on it." }));
    let head = o.push(&ada, "one", None, &[o.main], &[("a", "one\ntwo\nthree\nfour\n")]);
    let p = o.open(&ada, "one", "main");
    let on =
        |from: u32, to: u32, head: Oid| json!({ "path": "a", "side": "after", "from": from, "to": to, "head": head });
    let say = |who: &Actor, input: Value| {
        let mut all = json!({ "pull": p, "text": "Hm." });
        all.as_object_mut().unwrap().extend(input.as_object().unwrap().clone());
        o.at(10, who, "pulls.comment", all)
    };
    let id = |v: &Value| v["id"].as_str().unwrap().to_owned();
    assert!(say(&o.boss, json!({ "on": on(3, 5, head) })).unwrap_err().message.contains("4 lines"));
    let first = id(&say(&o.boss, json!({ "on": on(2, 2, head), "suggestion": "TWO\nand a half" })).unwrap());
    let second = id(&say(&o.boss, json!({ "on": on(4, 4, head), "suggestion": "" })).unwrap());
    let general = id(&say(&o.boss, json!({})).unwrap());
    let by_bot = id(&say(&bot, json!({ "on": on(1, 1, head) })).unwrap());
    // Only what people say about lines has to be settled.
    assert_eq!(o.needs(p), ["threads"]);
    assert_eq!(o.get(p)["needed"][0]["about"].as_array().unwrap().len(), 2);

    // A line is added above. The comments go along with theirs.
    let next = o.push(&ada, "one", Some(head), &[head], &[("a", "zero\none\ntwo\nthree\nfour\n")]);
    let now = |t: &str| {
        let all = o.ok(&ada, "pulls.threads", json!({ "pull": p }));
        let all = all["threads"].as_array().unwrap().clone();
        all.into_iter().find(|x| x["id"] == json!(t)).unwrap()["now"].clone()
    };
    assert_eq!((now(&first), now(&general)), (json!({ "from": 3, "to": 3 }), Value::Null));

    // Both suggestions, in one commit. Whoever wrote them is named in it, and they are settled.
    let input = json!({ "pull": p, "head": next, "threads": [first, second] });
    assert!(
        o.no(&ada, "pulls.apply_suggestions", json!({ "pull": p, "head": head, "threads": [first] }))
            .message
            .contains("newer")
    );
    let done: Oid = o.ok(&ada, "pulls.apply_suggestions", input)["head"].as_str().unwrap().parse().unwrap();
    assert_eq!(o.on("one")[0].1, "zero\none\nTWO\nand a half\nthree\n");
    assert_eq!((o.head(p), o.needs(p).len(), now(&first)), (done, 0, Value::Null));
    let again = o.no(&ada, "pulls.apply_suggestions", json!({ "pull": p, "head": done, "threads": [first] }));
    assert!(again.message.contains("already"));

    // Reopened, it holds up the merge again.
    o.ok(&ada, "pulls.reopen_thread", json!({ "pull": p, "thread": first }));
    assert_eq!(o.needs(p), ["threads"]);
    o.ok(&ada, "pulls.resolve_thread", json!({ "pull": p, "thread": first }));

    // What a program says is folded away until a person thinks it matters.
    let promote = json!({ "pull": p, "thread": by_bot, "on": true });
    o.no(&bot, "pulls.promote_comment", promote.clone());
    assert_eq!(o.ok(&ada, "pulls.promote_comment", promote)["promoted"]["member"], json!(ada.member));
}

#[test]
fn a_program_has_one_comment_for_each_thing_it_reports() {
    let o = Org::new();
    let (ada, bot) = (o.add("Ada", "person", Some("write")), o.add("Bot", "agent", Some("write")));
    let (p, _) = o.propose(&ada, "one", json!({}));
    let say =
        |who: &Actor, topic: &str| o.at(10, who, "pulls.comment", json!({ "pull": p, "text": "80 %", "topic": topic }));
    let first = say(&bot, "coverage").unwrap();
    let thread = json!({ "pull": p, "thread": first["id"] });
    o.ok(&ada, "pulls.resolve_thread", thread);
    let again = say(&bot, "coverage").unwrap();
    assert_eq!((&again["id"], &again["updates"], &again["resolved"]), (&first["id"], &json!(1), &Value::Null));
    assert_ne!(say(&bot, "size").unwrap()["id"], first["id"]);
    // Another program under the same name is another program.
    let other = Actor { client: Some("ci".into()), ..bot.clone() };
    assert_ne!(say(&other, "coverage").unwrap()["id"], first["id"]);
    assert!(say(&ada, "coverage").is_err());
    let all = o.ok(&ada, "pulls.threads", json!({ "pull": p }))["threads"].as_array().unwrap().len();
    assert_eq!(all, 3);
}

#[test]
fn an_agent_is_asked_and_answers_with_a_new_version() {
    let o = Org::new();
    let ada = o.add("Ada", "person", Some("write"));
    let (bot, reader) = (o.add("Bot", "agent", Some("write")), o.add("Reader", "agent", None));
    let (p, head) = o.propose(&ada, "one", json!({}));
    let ask = |to: &Actor| json!({ "pull": p, "to": to.member, "about": { "check": "test" }, "note": "It fails on Mondays." });
    assert!(o.no(&ada, "pulls.hand_over", ask(&reader)).message.contains("cannot push"));
    assert!(o.no(&ada, "pulls.hand_over", ask(&o.boss)).message.contains("person"));
    let h = o.ok(&ada, "pulls.hand_over", ask(&bot));
    assert!(o.no(&ada, "pulls.hand_over", ask(&bot)).message.contains("not answered"));
    let state = |id: &Value| {
        let all = o.ok(&ada, "pulls.requests", json!({ "pull": p }))["requests"].as_array().unwrap().clone();
        let h = all.into_iter().find(|h| h["id"] == *id).unwrap();
        (h["state"].clone(), h["version"].clone())
    };
    // Someone else's push is no answer.
    let next = o.push(&ada, "one", Some(head), &[head], &[("a", "1"), ("one", "2")]);
    assert_eq!(state(&h["id"]), (json!("asked"), Value::Null));
    o.push(&bot, "one", Some(next), &[next], &[("a", "1"), ("one", "3")]);
    assert_eq!(state(&h["id"]), (json!("answered"), json!(3)));
    let h = o.ok(&ada, "pulls.hand_over", ask(&bot));
    o.ok(&ada, "pulls.close", json!({ "pull": p }));
    assert_eq!(state(&h["id"]).0, "over");
}

#[test]
fn reviews_go_to_those_who_know_the_files_and_have_time() {
    let o = Org::new();
    let boss = &o.boss;
    let [ada, bo, cy, eve] = ["Ada", "Bo", "Cy", "Eve"].map(|n| o.add(n, "person", (n != "Eve").then_some("write")));
    // Ada changed the file before, and Bo approved that.
    let (p, head) = o.propose(&ada, "one", json!({}));
    o.ok(&bo, "pulls.approve", json!({ "pull": p, "head": head }));
    o.merge(&ada, p, head).unwrap();
    let tip: Oid = o.get(p)["pull"]["landed"]["commit"].as_str().unwrap().parse().unwrap();
    o.push(&cy, "two", None, &[tip], &[("a", "1"), ("one", "changed")]);
    let q = o.open(&cy, "two", "main");
    let suggested = || {
        let all = o.ok(&cy, "pulls.suggest_reviewers", json!({ "pull": q }))["reviewers"].as_array().unwrap().clone();
        all.iter().map(|r| (r["member"].as_str().unwrap().to_owned(), r["waiting"].clone())).collect::<Vec<_>>()
    };
    let names: Vec<String> = suggested().into_iter().map(|s| s.0).collect();
    assert!(names.contains(&ada.member) && names.contains(&bo.member) && !names.contains(&cy.member));
    // Whoever has reviews waiting comes later.
    let first = suggested()[0].0.clone();
    for n in ["x", "y"] {
        let (r, _) = o.propose(boss, n, json!({}));
        o.ok(boss, "pulls.ask_review", json!({ "pull": r, "who": [{ "member": first }] }));
    }
    assert_eq!(suggested().pop().unwrap(), (first.clone(), json!(2)));

    // A team hands it to one of its members: not the author, not who cannot write, not who is busy.
    o.ok(boss, "access.create_team", json!({ "name": "R", "handle": "r" }));
    for m in [&ada, &bo, &cy, &eve] {
        o.ok(boss, "access.add_to_team", json!({ "team": "r", "member": m.member }));
    }
    let ask = |pull: u64| {
        o.ok(&cy, "pulls.ask_review", json!({ "pull": pull, "who": [{ "team": "r" }] }))["pull"]["reviewers"].clone()
    };
    assert_eq!(ask(q)[0]["who"], json!({ "team": "r" }), "until it says that it shares them");
    o.ok(&cy, "pulls.ask_review", json!({ "pull": q, "who": [{ "team": "r" }], "take_back": true }));
    o.no(&cy, "pulls.set_team_reviews", json!({ "team": "r", "each": 1, "skip": [] }));
    o.ok(boss, "pulls.set_team_reviews", json!({ "team": "r", "each": 1, "skip": [] }));
    // Boss made the team and is in it too.
    let free = [if first == ada.member { &bo.member } else { &ada.member }, &boss.member];
    let asked = ask(q);
    assert_eq!((asked.as_array().unwrap().len(), &asked[0]["team"]), (1, &json!("r")));
    assert!(free.iter().any(|m| asked[0]["who"] == json!({ "member": m })), "{asked}");
}

/// CODE-9: owners do not have to be asked by hand.
#[test]
fn owners_are_asked_to_review_changes_to_their_files_and_each_only_once() {
    let mut o = Org::new();
    let [ada, bo, cy] = ["Ada", "Bo", "Cy"].map(|n| o.add(n, "person", Some("write")));
    let bot = o.add("Bot", "agent", Some("write"));
    let boss = &o.boss;
    for (team, member) in [("ops", &cy), ("solo", &ada)] {
        o.ok(boss, "access.create_team", json!({ "name": team, "handle": team }));
        o.ok(boss, "access.add_to_team", json!({ "team": team, "member": member.member }));
        // Whoever makes a team is in it.
        o.ok(boss, "access.remove_from_team", json!({ "team": team, "member": boss.member }));
    }
    let owners = "*.md @bo\n*.rs @ada @bot @solo\n*.sh @ops\nfree.md\n";
    o.main = o.push(boss, "main", Some(o.main), &[o.main], &[("a", "1"), (".forge/owners", owners)]);
    let boss = &o.boss;
    let push = |from: Option<Oid>, on: Oid, more: &[(&str, &str)]| {
        let files = [&[("a", "1"), (".forge/owners", owners)][..], more].concat();
        o.push(&ada, "work", from, &[on], &files)
    };
    let member = |who: &Actor| json!({ "member": who.member });
    let asked = |p: u64| {
        let all = o.get(p)["pull"]["reviewers"].as_array().unwrap().clone();
        let mut all: Vec<Value> = all.into_iter().map(|r| r["who"].clone()).collect();
        all.sort_by_key(Value::to_string);
        all
    };
    let sorted = |mut all: Vec<Value>| {
        all.sort_by_key(Value::to_string);
        all
    };

    // A draft asks nobody. Once it is ready, owners are asked, but not Ada or a team of only Ada,
    // who made it. The last line that covers a file decides, so nobody owns `free.md`.
    let first = push(None, o.main, &[("x.rs", "1"), ("free.md", "1")]);
    let input = json!({ "repo": o.repo, "branch": "work", "title": "Work", "description": "Why.", "draft": true });
    let p = o.ok(&ada, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
    assert_eq!(asked(p), [] as [Value; 0]);
    o.ok(&ada, "pulls.ready", json!({ "pull": p }));
    assert_eq!(asked(p), [member(&bot)]);

    // New commits reach files of others.
    let second = push(Some(first), first, &[("x.rs", "1"), ("free.md", "1"), ("run.sh", "1"), ("b.md", "1")]);
    assert_eq!(asked(p), sorted(vec![member(&bot), member(&bo), json!({ "team": "ops" })]));

    // Whoever looks at what it may affect sees them too.
    let v = o.ok(boss, "evidence.view", json!({ "on": format!("pull:{p}") }));
    let affected = v["impact"]["affected"].as_array().unwrap();
    let mut names: Vec<_> = affected.iter().map(|a| a["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    assert_eq!(names, ["Ada", "Bo", "Bot", "ops", "solo"], "{v}");

    // A request that was taken back stays so.
    o.ok(boss, "pulls.ask_review", json!({ "pull": p, "who": [member(&bo)], "take_back": true }));
    push(Some(second), second, &[("x.rs", "2"), ("free.md", "1"), ("run.sh", "1"), ("b.md", "2")]);
    assert_eq!(asked(p), sorted(vec![member(&bot), json!({ "team": "ops" })]));

    // The branch it goes into decides, not what the change says about owners.
    let head = o.push(&cy, "grab", None, &[o.main], &[("a", "1"), (".forge/owners", "* @ops\n"), ("c.md", "1")]);
    let q = o.open(&cy, "grab", "main");
    assert_eq!((o.head(q), asked(q)), (head, vec![member(&bo)]));
}

/// PR-10: what someone says about lines waits for their review, and all of it reaches the author at once.
#[test]
fn comments_kept_for_a_review_go_out_with_it_as_one_thing() {
    let o = Org::new();
    let [ada, ben] = ["Ada", "Ben"].map(|n| o.add(n, "person", Some("write")));
    let bot = o.add("Bot", "agent", Some("write"));
    let head = o.push(&ada, "one", None, &[o.main], &[("a", "one\ntwo\nthree\n")]);
    let p = o.open(&ada, "one", "main");
    let on = |n: u32| json!({ "path": "a", "side": "after", "from": n, "to": n, "head": head });
    let keep = |n: u32, more: Value| {
        let mut all = json!({ "pull": p, "on": on(n) });
        all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        o.at(10, &ben, "pulls.keep_comment", all)
    };
    let kept = |who: &Actor| o.ok(who, "pulls.kept_comments", json!({ "pull": p }))["comments"].clone();
    let threads = || o.ok(&ada, "pulls.threads", json!({ "pull": p }))["threads"].as_array().unwrap().len();
    let told = || {
        while world::follow(&o.engine, "r", 10).unwrap() {}
        let all = o.ok(&ada, "inbox.list", json!({}));
        let lines = all["items"].as_array().unwrap().iter().flat_map(|i| i["notifications"].as_array().unwrap());
        lines.map(|l| (l["what"].as_str().unwrap().to_owned(), l["times"].as_u64().unwrap())).collect::<Vec<_>>()
    };

    // What could not be sent is refused at once, and not when the review goes out.
    assert!(keep(9, json!({ "text": "Hm." })).unwrap_err().message.contains("3 lines"));
    assert!(keep(1, json!({})).unwrap_err().message.contains("needs a text"));
    let first = keep(1, json!({ "text": "Why?" })).unwrap()["comments"][0]["id"].clone();
    keep(2, json!({ "suggestion": "TWO" })).unwrap();
    keep(3, json!({ "text": "Never mind." })).unwrap();
    // One is changed and stays where it was. Another is dropped.
    let all = keep(1, json!({ "text": "Why one?", "instead_of": first })).unwrap()["comments"].clone();
    assert_eq!((all.as_array().unwrap().len(), &all[0]["text"]), (3, &json!("Why one?")));
    o.ok(&ben, "pulls.drop_comment", json!({ "pull": p, "comment": all[2]["id"] }));
    assert_eq!(kept(&ben).as_array().unwrap().len(), 2);
    // Nobody else sees them or hears of them.
    assert_eq!((kept(&ada), threads(), told()), (json!([]), 0, vec![]));

    // Without `with_kept` they stay, and there is still something to say.
    let verdict = |more: Value| {
        let mut all = json!({ "pull": p, "head": head });
        all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        o.at(10, &ben, "pulls.request_changes", all)
    };
    assert!(verdict(json!({})).unwrap_err().message.contains("what has to change"));
    let after = verdict(json!({ "with_kept": true })).unwrap();
    let review = after["reviews"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((&review["verdict"], &review["comments"]), (&json!("request_changes"), &json!(2)));
    assert_eq!((kept(&ben), threads()), (json!([]), 2));
    // One notice for all of it.
    assert_eq!(told(), [("Changes were asked for in this pull request.".to_owned(), 1)]);

    // Agents have nothing to keep. They say everything in one step.
    let input = json!({ "pull": p, "head": head, "comments": [{ "on": on(3), "text": "Off by one." }] });
    o.ok(&bot, "pulls.remark", input);
    assert_eq!(threads(), 3);
    // If one of them cannot be sent, none of it is, and what was kept is still there.
    keep(1, json!({ "text": "Again." })).unwrap();
    let wrong = json!({ "with_kept": true, "text": "No.", "comments": [{ "on": on(9), "text": "Hm." }] });
    assert!(verdict(wrong).unwrap_err().message.contains("3 lines"));
    assert_eq!((kept(&ben).as_array().unwrap().len(), threads()), (1, 3));
}

/// PR-1: a review that a team was asked for waits for everyone in it, until one of them gives it.
#[test]
fn what_waits_for_ones_own_review_counts_teams_and_comes_oldest_first() {
    let mut o = Org::new();
    let [ada, bo, cy] = ["Ada", "Bo", "Cy"].map(|n| o.add(n, "person", Some("write")));
    let boss = o.boss.clone();
    o.main = o.push(
        &boss,
        "main",
        Some(o.main),
        &[o.main],
        &[("a", "1"), (".gitattributes", "*.lock linguist-generated\n")],
    );
    o.ok(&boss, "access.create_team", json!({ "name": "ops", "handle": "ops" }));
    for m in [&ada, &bo, &cy] {
        o.ok(&boss, "access.add_to_team", json!({ "team": "ops", "member": m.member }));
    }
    let mut all = vec![];
    for (n, who) in
        [json!({ "member": bo.member }), json!({ "team": "ops" }), json!({ "team": "ops" })].iter().enumerate()
    {
        let branch = format!("b{n}");
        let files = [("a", "2\n3\n"), (".gitattributes", "*.lock linguist-generated\n"), ("x.lock", "1\n2\n3\n4\n")];
        let head = o.push(&ada, &branch, None, &[o.main], &files);
        let p = o.open(&ada, &branch, "main");
        all.push((p, head, who.clone()));
    }
    // The last one was asked for first.
    for (at, (p, _, who)) in (98..).zip(all.iter().rev()) {
        o.at(at, &ada, "pulls.ask_review", json!({ "pull": p, "who": [who] })).unwrap();
    }
    let waits = |who: &Actor| {
        let page = o.at(200, who, "pulls.list", json!({ "waiting": true })).unwrap();
        assert_eq!(page["next"], Value::Null);
        let items = page["items"].as_array().unwrap().clone();
        items
            .into_iter()
            .map(|x| (x["pull"]["id"].as_u64().unwrap(), x["asked_at"].as_u64().unwrap()))
            .collect::<Vec<_>>()
    };
    let (one, two, three) = (&all[0], &all[1], &all[2]);
    assert_eq!(waits(&bo), [(three.0, 98), (two.0, 99), (one.0, 100)]);
    assert_eq!(waits(&cy), [(three.0, 98), (two.0, 99)]);
    // Nobody reviews their own, whichever team they are in.
    assert_eq!(waits(&ada), []);
    // One of the team is enough.
    o.at(150, &cy, "pulls.approve", json!({ "pull": three.0, "head": three.1 })).unwrap();
    assert_eq!(waits(&bo), [(two.0, 99), (one.0, 100)]);
    // How much there is to read leaves out what programs write.
    let page = o.at(200, &bo, "pulls.list", json!({ "waiting": true })).unwrap();
    assert_eq!(page["items"][0]["size"], json!({ "files": 2, "added": 2, "removed": 1 }));
}

/// Lists say how careful a look each change needs, and why. A change cannot take that away itself.
#[test]
fn whoever_reviews_many_is_told_which_need_a_careful_look() {
    let o = Org::new();
    let ada = o.add("Ada", "person", Some("write"));
    let bo = o.add("Bo", "person", Some("read"));
    let marks = (".forge/critical", "money/** -- moves money\n");
    let main = o.push(&o.boss, "main", Some(o.main), &[o.main], &[marks, ("money/a", "1\n")]);
    let mut made = vec![];
    for (branch, files) in [
        ("guide", vec![marks, ("money/a", "1\n"), ("docs/guide.md", "Hello.\n")]),
        ("list", vec![marks, ("money/a", "1\n"), ("src/list.rs", "fn list() {}\n"), ("docs/list.md", "Lists.\n")]),
        ("pay", vec![marks, ("money/a", "2\n"), ("money/b", "2\n")]),
        ("unmark", vec![("money/a", "3\n")]),
    ] {
        o.push(&ada, branch, None, &[main], &files);
        let p = o.open(&ada, branch, "main");
        o.ok(&ada, "pulls.ask_review", json!({ "pull": p, "who": [{ "member": bo.member }] }));
        made.push(p);
    }
    let weights = || {
        let page = o.ok(&bo, "pulls.list", json!({ "waiting": true }));
        page["items"].as_array().unwrap().iter().map(|x| x["weight"].clone()).collect::<Vec<_>>()
    };
    let money = json!({ "path": "money/a", "reason": "moves money" });
    let now = weights();
    assert_eq!(now[0], json!({ "risk": "low", "because": [] }));
    assert_eq!(now[1], json!({ "risk": "medium", "because": [] }));
    assert_eq!(now[2], json!({ "risk": "high", "because": [money] }));
    assert_eq!(now[3], json!({ "risk": "high", "because": [money, { "path": ".forge/critical", "reason": null }] }));
    // What someone adds later is looked at again.
    o.push(&ada, "guide", Some(o.head(made[0])), &[o.head(made[0])], &[marks, ("money/a", "1\n"), ("money/c", "3\n")]);
    assert_eq!(weights()[0]["risk"], "high");
}

#[test]
fn files_count_as_viewed_until_they_change_and_only_for_whoever_viewed_them() {
    let o = Org::new();
    let ada = o.add("Ada", "person", None);
    let (p, _) = o.propose(&o.boss, "one", json!({}));
    let mark = |viewed: bool| json!({ "pull": p, "path": "one", "id": o.main, "viewed": viewed });
    assert_eq!(o.ok(&ada, "pulls.mark_viewed", mark(true))["files"], json!([{ "path": "one", "id": o.main }]));
    assert_eq!(o.ok(&o.boss, "pulls.viewed", json!({ "pull": p }))["files"], json!([]));
    assert_eq!(o.ok(&ada, "pulls.mark_viewed", mark(false))["files"], json!([]));
}

use proptest::prelude::*;
proptest! {
    #![proptest_config(ProptestConfig { cases: 500, failure_persistence: None, ..ProptestConfig::default() })]
    /// Every line is different, so where some went is never in doubt.
    #[test]
    fn lines_are_found_again_exactly_when_nobody_changed_them(
        ops in prop::collection::vec((any::<prop::sample::Index>(), 0..3u8), 0..8), a in 1u32..20, more in 0u32..4,
    ) {
        let mut lines: Vec<String> = (1..=24).map(|n| format!("line {n}")).collect();
        let before = lines.join("\n") + "\n";
        for (n, (at, op)) in ops.iter().enumerate() {
            let at = at.index(lines.len());
            match op {
                0 => lines.insert(at, format!("new {n}")),
                1 => drop(lines.remove(at)),
                _ => lines[at] = format!("other {n}"),
            }
        }
        let after = lines.join("\n") + "\n";
        let wanted: Vec<String> = (a..=a + more).map(|n| format!("line {n}")).collect();
        let there = lines.windows(wanted.len()).position(|w| w == wanted).map(|i| i as u32 + 1);
        let found = pulls::comments::carried(&before, &after, a, a + more);
        prop_assert_eq!(found, there.map(|i| (i, i + more)));

        // Replacing them where they are now replaces them and nothing else.
        if let Some((from, to)) = found {
            let new = pulls::comments::applied(&after, &[(from, to, "X".into())]);
            let mut expected = lines.clone();
            expected.splice(from as usize - 1..to as usize, ["X".to_owned()]);
            prop_assert_eq!(new, expected.join("\n") + "\n");
        }
    }
}

#[test]
fn what_changed_since_a_review_leaves_out_what_came_from_the_target() {
    let mut o = Org::new();
    let ada = o.add("Ada", "person", Some("write"));
    let long: String = (1..=9).map(|n| format!("line {n} is long enough to be known\n")).collect();
    let start = [("a", "1"), ("src/old.rs", long.as_str()), ("Cargo.lock", "1")];
    o.main = o.push(&o.boss, "main", Some(o.main), &[o.main], &start);

    // Ada moves lines to another file, and a program writes a lot.
    let lock = "x\n".repeat(50);
    let first = [("a", "1"), ("b", "1"), ("src/new.rs", &*long), ("Cargo.lock", &lock), (".forge/critical", "src")];
    let head = o.push(&ada, "own", None, &[o.main], &first);
    let made =
        o.ok(&ada, "pulls.create", json!({ "repo": o.repo, "branch": "own", "title": "Move", "description": "Why." }));
    let id = made["pull"]["id"].clone();
    let changes = |since: Option<u64>| {
        let c = o.ok(&ada, "pulls.changes", json!({ "pull": id, "since": since }));
        let paths: Vec<String> =
            c["files"].as_array().unwrap().iter().map(|f| f["path"].as_str().unwrap().into()).collect();
        (paths, c)
    };
    assert_eq!(
        changes(None).0,
        [".forge/critical", "b", "src/new.rs", "Cargo.lock"],
        "a file that only moved comes later"
    );

    // Someone else changes the target, and Ada takes that in and adds a line of her own.
    let there = [("a", "2"), ("other", "1"), ("src/old.rs", &long), ("Cargo.lock", "1")];
    let main = o.push(&o.boss, "main", Some(o.main), &[o.main], &there);
    let both = [
        ("a", "2"),
        ("other", "1"),
        ("b", "1\n2"),
        ("src/new.rs", &long),
        ("Cargo.lock", &lock),
        (".forge/critical", "src"),
    ];
    o.push(&ada, "own", Some(head), &[head, main], &both);
    let (paths, c) = changes(Some(1));
    assert_eq!((paths, &c["mixed"]), (vec!["b".to_owned()], &json!([])), "only her own line is new");
    let d = o.ok(&ada, "pulls.diff", json!({ "pull": id, "since": 1, "path": "b" }));
    assert_eq!(d["parts"][0].as_array().unwrap().last().unwrap()["text"], "2");
    assert_eq!(changes(None).0.len(), 4, "and the whole is what it was");
}

#[test]
fn moved_lines_are_told_from_new_ones() {
    let mut o = Org::new();
    let block = "fn known(a: u32) -> u32 {\n    let twice = a * 2;\n    twice + 1\n}\n";
    let (one, two) = (format!("// One\n{block}// End of one\n"), "// Two\n// A\n// B\n// C\n".to_owned());
    o.main = o.push(&o.boss, "main", Some(o.main), &[o.main], &[("one.rs", &one), ("two.rs", &two)]);
    let inner = format!("{two}mod inner {{\n{}}}\n", block.lines().fold(String::new(), |s, l| s + "    " + l + "\n"));
    o.push(&o.boss, "own", None, &[o.main], &[("one.rs", "// One\n// End of one\n"), ("two.rs", &inner)]);
    let made = o.ok(
        &o.boss,
        "pulls.create",
        json!({ "repo": o.repo, "branch": "own", "title": "Move", "description": "Why." }),
    );
    let c = o.ok(&o.boss, "pulls.changes", json!({ "pull": made["pull"]["id"] }));
    assert_eq!(
        c["moved"],
        json!([{ "from": "one.rs", "from_line": 2, "to": "two.rs", "to_line": 6, "lines": 4 }]),
        "also when they are indented differently"
    );
}

/// FAC-22: what became of the changes that a run made, the time people spent on them, and their cost.
#[test]
fn the_work_of_a_workflow_is_measured_by_what_became_of_it() {
    const MINUTE: u64 = 60_000;
    let mut o = Org::new();
    let hidden = json!({ "name": "hidden", "visibility": "private" });
    o.repo = o.ok(&o.boss, "code.create", hidden)["id"].as_str().unwrap().into();
    o.main = o.push(&o.boss, "main", None, &[], &[("a", "1")]);
    let o = o;
    let (ana, bo) = (o.add("Ana", "person", Some("write")), o.add("Bo", "person", None));
    let repo = format!("repo:{}", o.repo);
    let text = format!("name = 'Maker'\ninstructions = 'Make it.'\n[may]\nwrite = ['{repo}']\n");
    let agent = o.ok(&o.boss, "agents.save", json!({ "text": text }))["agent"]["id"].as_str().unwrap().to_owned();
    let text = "name = 'Make'\non = [{ by_hand = true }]\n[[steps]]\nid = 'go'\nrun = 'true'\n";
    let w = o.ok(&o.boss, "workflows.save", json!({ "place": repo, "text": text }))["id"].clone();
    o.ok(&o.boss, "workflows.turn_on", json!({ "workflow": w }));
    let run = o.ok(&o.boss, "workflows.start", json!({ "workflow": w }))["id"].as_str().unwrap().to_owned();
    let bot = Actor { run: Some(run), in_person: false, ..Actor::member(&agent, "run") };
    let made: Vec<(u64, Oid)> = ["b1", "b2", "b3", "b4"].iter().map(|b| o.propose(&bot, b, json!({}))).collect();
    // Not made by a run, so not its work.
    o.propose(&ana, "own", json!({}));

    let at = |minute: u64, who: &Actor, op: &str, input: Value| o.at(minute * MINUTE, who, op, input).unwrap();
    let of = |n: usize, text: &str| json!({ "pull": made[n].0, "head": made[n].1, "text": text });
    // Three things within 14 minutes, then one after a long break.
    at(1, &ana, "pulls.request_changes", of(0, "Not yet."));
    at(5, &ana, "pulls.request_changes", of(0, "Nor now."));
    at(15, &ana, "pulls.approve", of(0, "Good."));
    let landed = |n: usize| json!({ "pull": made[n].0, "head": made[n].1 });
    at(60, &ana, "pulls.merge", landed(0));
    at(60, &ana, "pulls.close", json!({ "pull": made[1].0 }));
    at(60, &o.boss, "pulls.merge", landed(2));
    let back = at(60, &ana, "pulls.revert", json!({ "pull": made[2].0, "reason": "It broke." }));
    let back = (back["pull"]["id"].clone(), back["pull"]["head"].clone());
    // Until that is merged the change is still in, and its page says that someone wants it out.
    let seen = at(60, &ana, "fleet.roster", json!({ "agent": agent }))["agents"][0]["lately"].clone();
    let out: Vec<_> = seen.as_array().unwrap().iter().filter(|d| !d["undone_in"].is_null()).collect();
    assert_eq!(out.len(), 1, "{seen}");
    assert_eq!((&out[0]["about"], &out[0]["became"]), (&json!(format!("pull:{}", made[2].0)), &json!("merged")));
    assert_eq!(out[0]["undone_in"], json!(format!("pull:{}", back.0)));
    at(61, &ana, "pulls.merge", json!({ "pull": back.0, "head": back.1 }));

    for of in [json!({ "workflow": w }), json!({ "agent": agent })] {
        let q = o.at(100 * MINUTE, &ana, "agents.quality", of.clone()).unwrap();
        let t = &q["total"];
        let counted = ["merged", "reverted", "abandoned", "open", "sent_back"].map(|k| t[k].as_u64().unwrap());
        assert_eq!(counted, [1, 1, 1, 1, 1], "{q}");
        // 5 minutes for the first, 14 up to the third, 5 for merging. Then 5 for closing, 5 for Boss
        // who merged, and 5 for Ana who took that back.
        assert_eq!(t["human"], (5 + 14 + 5 + 5 + 5 + 5) * MINUTE, "{q}");
        assert_eq!(q["changes"].as_array().unwrap().len(), 4);
        assert!(!q.to_string().contains(ana.member.as_str()), "says who spent the time: {q}");
        assert_eq!(q["weeks"].as_array().unwrap().last().unwrap()["quality"], *t);
        assert_eq!(q["versions"][0]["quality"], *t);
    }
    // The page of the agent lists the same, the latest first.
    let lately = |who: &Actor| {
        let seen = o.at(100 * MINUTE, who, "fleet.roster", json!({ "agent": agent })).unwrap()["agents"].clone();
        assert_eq!(seen.as_array().unwrap().len(), 1);
        seen[0]["lately"].clone()
    };
    let mut all: Vec<(Value, Value)> =
        lately(&ana).as_array().unwrap().iter().map(|d| (d["about"].clone(), d["became"].clone())).collect();
    assert_eq!(all.pop().unwrap(), (json!(format!("pull:{}", made[3].0)), json!("open")), "it was not touched since");
    all.sort_by_key(|(about, _)| about.to_string());
    let expected = ["merged", "dropped", "reverted"].iter().enumerate();
    let expected: Vec<_> = expected.map(|(n, b)| (json!(format!("pull:{}", made[n].0)), json!(b))).collect();
    assert_eq!(all, expected);
    assert_eq!(lately(&bo), Value::Null);
    // Whoever cannot read the repository learns nothing.
    let seen = o.at(100 * MINUTE, &bo, "agents.quality", json!({ "agent": agent })).unwrap();
    assert_eq!((&seen["total"]["merged"], &seen["changes"]), (&json!(0), &json!([])));
}

impl Org {
    fn policy(&self, limits: Value) -> Value {
        self.ok(
            &self.boss,
            "pulls.set_unattended",
            json!({ "repo": self.repo, "policy": limits, "reason": "We agreed on it." }),
        )
    }
    fn state(&self, pull: u64) -> String {
        self.settle();
        self.get(pull)["pull"]["state"].as_str().unwrap().into()
    }
    /// Why the only policy does not cover it.
    fn stops(&self, pull: u64) -> Vec<String> {
        let w = self.ok(&self.boss, "pulls.why_unattended", json!({ "pull": pull }));
        w["policies"][0]["why_not"].as_array().unwrap().iter().map(|w| w["what"].as_str().unwrap().into()).collect()
    }
    fn change(&self, who: &Actor, branch: &str, files: &[(&str, &str)]) -> u64 {
        let all: Vec<_> = [("a", "1")].into_iter().filter(|a| files.iter().all(|f| f.0 != a.0)).collect();
        self.push(who, branch, None, &[self.main], &[&all[..], files].concat());
        self.open(who, branch, "main")
    }
}

/// FAC-25: a policy merges what it covers, with nobody asking, and nothing else.
#[test]
fn a_policy_merges_only_what_it_covers_and_says_why() {
    let o = Org::new();
    let (bot, ana) = (o.add("Bot", "agent", Some("write")), o.add("Ana", "person", Some("write")));
    // To begin with, nothing merges by itself.
    let before = o.change(&bot, "before", &[("docs/x.md", "x")]);
    assert_eq!(o.state(before), "open");
    let limits = |mode: &str| {
        json!({ "pattern": "main", "mode": mode, "paths": ["docs/**", "src/**"], "except": ["docs/legal/**"],
                "files": 2, "lines": 3, "risk": "low", "authors": [{ "member": bot.member }] })
    };
    // Whoever does not manage the repository sets none, and a program turns none on.
    for who in [&ana, &Actor { in_person: false, ..o.boss.clone() }] {
        o.no(
            who,
            "pulls.set_unattended",
            json!({ "repo": o.repo, "policy": limits("on"), "reason": "We agreed on it." }),
        );
    }
    // One that reports merges nothing, and says that this is all that is in the way.
    let set = o.policy(limits("report"));
    assert_eq!((o.state(before), o.stops(before)), ("open".into(), vec!["report".into()]));
    assert!(set["tried"]["consequences"].to_string().contains("no approval"));
    let id = set["policy"]["id"].clone();
    let turn = |mode: &str| {
        let i = json!({ "repo": o.repo, "id": id, "policy": limits(mode), "reason": "We agreed on it." });
        o.ok(&o.boss, "pulls.set_unattended", i)
    };
    turn("on");
    assert_eq!(o.state(before), "merged");
    let landed = o.get(before)["pull"]["landed"].clone();
    let by = json!({ "unattended": { "policy": id, "version": 2, "set_by": { "member": o.boss.member } } });
    assert!(landed["met"].as_array().unwrap().iter().any(|m| m["what"] == by), "{landed}");
    assert_eq!(landed["automatic"], true);

    // Each limit by itself.
    let long = "1\n2\n3\n4\n";
    for (n, (who, files, stop)) in [
        (&ana, vec![("docs/1", "x")], "author"),
        (&bot, vec![("other.md", "x")], "path"),
        (&bot, vec![("docs/legal/2.md", "x")], "path"),
        (&bot, vec![("docs/3.md", "x"), ("docs/4.md", "x"), ("docs/5.md", "x")], "files"),
        (&bot, vec![("docs/6.md", long)], "lines"),
        (&bot, vec![("src/7.rs", "x")], "risk"),
    ]
    .into_iter()
    .enumerate()
    {
        let p = o.change(who, &format!("b{n}"), &files);
        assert_eq!((o.state(p), o.stops(p)), ("open".into(), vec![stop.to_owned()]), "{files:?}");
    }
    // What decides how changes are judged never merges like this, whatever the policy says.
    let all = json!({ "pattern": "main", "mode": "on", "risk": "high" });
    let i = json!({ "repo": o.repo, "id": id, "policy": all, "reason": "We agreed on it." });
    o.ok(&o.boss, "pulls.set_unattended", i.clone());
    let rules = o.change(&bot, "rules", &[(".forge/owners", "* @x")]);
    assert_eq!((o.state(rules), o.stops(rules)), ("open".into(), vec!["rules".into()]));

    // It takes away nothing that the branch asks for, and goes on when that is there.
    let rule = json!({ "repo": o.repo, "rule": { "pattern": "main", "approvals": 1 }, "reason": "We agreed on it." });
    o.ok(&o.boss, "code.set_rule", rule);
    let p = o.change(&bot, "seen", &[("src/8.rs", "x")]);
    assert_eq!((o.state(p), o.needs(p)), ("open".into(), vec!["approvals".into()]));
    // Someone wants a person to merge it, and that holds.
    o.ok(&ana, "pulls.auto_merge", json!({ "pull": p, "on": false }));
    o.ok(&ana, "pulls.approve", json!({ "pull": p, "head": o.head(p) }));
    assert_eq!(o.state(p), "open");

    // When whoever set it no longer manages the repository, it counts for nothing.
    let q = o.change(&bot, "late", &[("src/9.rs", "x")]);
    let boss = o.add("Deputy", "person", Some("manage"));
    o.ok(&boss, "pulls.set_unattended", i);
    assert!(o.stops(q).is_empty());
    let place = format!("repo:{}", o.repo);
    let less = json!({ "place": place, "to": { "member": boss.member }, "level": "write" });
    o.ok(&o.boss, "access.give", less);
    assert_eq!(o.stops(q), ["set_by"]);
    o.ok(&ana, "pulls.approve", json!({ "pull": q, "head": o.head(q) }));
    assert_eq!(o.state(q), "open");
    o.ok(&o.boss, "pulls.remove_unattended", json!({ "repo": o.repo, "id": id, "reason": "We agreed on it." }));
    assert_eq!(o.ok(&ana, "pulls.unattended", json!({ "repo": o.repo }))["items"], json!([]));
}

/// FAC-25, CODE-17: what touches critical code is a high risk, also when the change takes the mark away.
#[test]
fn critical_code_is_a_high_risk_for_a_policy() {
    let mut o = Org::new();
    let bot = o.add("Bot", "agent", Some("write"));
    let start =
        [("a", "1"), ("src/pay.rs", "1"), ("src/look.rs", "1"), (".forge/critical", "src/pay.rs -- moves money\n")];
    o.main = o.push(&o.boss, "main", Some(o.main), &[o.main], &start);
    let id = o.policy(json!({ "pattern": "main", "mode": "report", "risk": "medium" }))["policy"]["id"].clone();
    let but = |path: &str, text: &str| -> Vec<(String, String)> {
        let mut all: Vec<(String, String)> = start.map(|(p, t)| (p.to_owned(), t.to_owned())).into();
        all.iter_mut().filter(|(p, _)| p == path).for_each(|(_, t)| *t = text.to_owned());
        all
    };
    let open = |branch: &str, files: Vec<(String, String)>| {
        let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
        o.push(&bot, branch, None, &[o.main], &files);
        o.open(&bot, branch, "main")
    };
    let (look, pay) = (open("look", but("src/look.rs", "2")), open("pay", but("src/pay.rs", "2")));
    assert_eq!((o.stops(look), o.stops(pay)), (vec!["report".into()], vec!["report".into(), "risk".into()]));
    // One that takes the mark away as well is still held to it.
    let mut sly = but("src/pay.rs", "2");
    sly.retain(|(p, _)| p != ".forge/critical");
    let stops = o.stops(open("sly", sly));
    assert!(stops.contains(&"risk".into()) && stops.contains(&"rules".into()), "{stops:?}");
    let any = json!({ "pattern": "main", "mode": "report", "risk": "high" });
    let i = json!({ "repo": o.repo, "id": id, "policy": any, "reason": "We agreed on it." });
    o.ok(&o.boss, "pulls.set_unattended", i);
    assert_eq!(o.stops(pay), ["report"]);
}

/// FAC-25, ACC-14: what came from outside waits for a person unless the policy says otherwise.
#[test]
fn a_policy_lets_in_what_came_from_outside_only_if_it_says_so() {
    for allow in [false, true] {
        let o = Org::new();
        let out = o.add("Out", "person", Some("read"));
        let fork = o.ok(&o.boss, "code.create", json!({ "name": "theirs" }))["id"].as_str().unwrap().to_owned();
        let give = json!({ "place": format!("repo:{fork}"), "to": { "member": out.member }, "level": "write" });
        o.ok(&o.boss, "access.give", give);
        o.push_to(&fork, &o.boss, "main", None, &[], &[("a", "1")]);
        o.push_to(&fork, &out, "fix", None, &[o.main], &[("a", "1"), ("README.md", "x")]);
        o.policy(json!({ "pattern": "main", "mode": "on", "allow_untrusted": allow }));
        let input = json!({ "repo": o.repo, "from_repo": fork, "branch": "fix", "title": "Fix", "description": "D" });
        let p = o.ok(&out, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
        assert_eq!(o.state(p), if allow { "merged" } else { "open" });
        if !allow {
            assert_eq!(o.stops(p), ["untrusted"]);
        }
        // Tried on what merged, it counts as what it was then.
        if allow {
            let strict = json!({ "repo": o.repo, "policy": { "pattern": "main" } });
            let t = o.ok(&o.boss, "pulls.try_unattended", strict);
            assert_eq!((&t["would"], &t["past"][0]["why_not"][0]["what"]), (&json!(0), &json!("untrusted")));
        }
    }
}

/// FAC-25: a policy tried on what merged before counts what it would have let through, and what of
/// that was taken back.
#[test]
fn a_policy_can_be_tried_on_past_pull_requests() {
    let o = Org::new();
    let docs = o.change(&o.boss, "docs", &[("docs/1.md", "x")]);
    let code = o.change(&o.boss, "code", &[("src/1.rs", "x")]);
    for p in [docs, code] {
        o.merge(&o.boss, p, o.head(p)).unwrap();
    }
    let back =
        o.ok(&o.boss, "pulls.revert", json!({ "pull": docs, "reason": "Wrong." }))["pull"]["id"].as_u64().unwrap();
    o.merge(&o.boss, back, o.head(back)).unwrap();
    let seq = |o: &Org| o.engine.look("r", o.boss.clone(), 10, |_| Ok(())).unwrap().1;
    let was = seq(&o);
    let t = o.ok(&o.boss, "pulls.try_unattended", json!({ "repo": o.repo, "policy": { "pattern": "main" } }));
    let past: Vec<_> =
        t["past"].as_array().unwrap().iter().map(|p| (p["pull"].as_u64().unwrap(), p["would"] == true)).collect();
    assert_eq!(past, [(back, true), (code, false), (docs, true)]);
    assert_eq!((&t["would"], &t["reverted"]), (&json!(2), &json!(1)));
    assert_eq!(seq(&o), was, "trying changes nothing");
}

/// FAC-28: an agent's request for changes holds up a merge, and does not need a manager to go.
/// PR-8 and TKT-15: whoever asked for changes hears of the next version, once, and whoever comes back to
/// the ticket reads what was asked for with where the work stands.
#[test]
fn whoever_asked_for_changes_is_asked_again_once_there_is_something_new() {
    let o = Org::new();
    let [ada, bo] = ["Ada", "Bo"].map(|n| o.add(n, "person", Some("write")));
    let input = json!({ "team": "core", "title": "Pay once", "repositories": [o.repo] });
    let ticket = o.ok(&o.boss, "tickets.create", input)["id"].as_str().unwrap().to_owned();
    let (p, head) = o.propose(&ada, "one", json!({ "closes": [ticket] }));
    let context = || o.ok(&ada, "tickets.context", json!({ "ticket": ticket })).to_string();
    let needs = |who: &Actor| {
        let all = o.ok(who, "home.show", json!({}))["needs"].clone();
        let about = |n: &Value| n["about"] == format!("pull:{p}").as_str();
        all.as_array().unwrap().iter().find(|n| about(n)).map(|n| n["what"].as_str().unwrap().to_owned())
    };
    let asked_for = json!({ "pull": p, "head": head, "text": "It charges twice when the bank is slow." });
    assert!(!context().contains("asked for changes"));
    o.ok(&bo, "pulls.request_changes", asked_for);
    assert_eq!(needs(&bo), None, "it is not their turn");
    let now = context();
    assert!(now.contains("Bo asked for changes on pull request") && now.contains("charges twice"), "{now}");
    assert!(now.contains("Propose the change with a pull request"), "{now}");
    assert!(!now.contains("but not change it"), "{now}");
    let reader = o.add("Reader", "person", Some("read"));
    let theirs = o.ok(&reader, "tickets.context", json!({ "ticket": ticket })).to_string();
    assert!(theirs.contains("but not change it. This needs write access"), "{theirs}");

    let next = o.push(&ada, "one", Some(head), &[head], &[("a", "1"), ("one", "two")]);
    assert_eq!(needs(&bo).as_deref(), Some("It has changed since you asked for changes."));
    assert!(!context().contains("asked for changes"), "that was about the version before");
    // Once, however often it is pushed.
    let last = o.push(&ada, "one", Some(next), &[next], &[("a", "1"), ("one", "three")]);
    assert_eq!(o.get(p)["pull"]["reviewers"].as_array().unwrap().len(), 1);
    assert_eq!(needs(&ada), None, "it waits for him");
    o.ok(&bo, "pulls.approve", json!({ "pull": p, "head": last }));
    assert_eq!(needs(&bo), None);
    assert_eq!(needs(&ada).as_deref(), Some("It was approved, and nothing is missing any more. Merge it."));
    o.ok(&ada, "pulls.merge", json!({ "pull": p, "head": last }));
    assert_eq!(needs(&ada), None);
}

#[test]
fn what_an_agent_holds_up_is_let_go_by_whoever_could_approve_it() {
    let o = Org::new();
    let [ada, bo, eve] = ["Ada", "Bo", "Eve"].map(|n| o.add(n, "person", (n != "Eve").then_some("write")));
    let (bot, other) = (o.add("Bot", "agent", Some("write")), o.add("Other", "agent", Some("write")));
    let (p, head) = o.propose(&ada, "one", json!({}));
    let ask = |who: &Actor| {
        let all = o.ok(who, "pulls.request_changes", json!({ "pull": p, "head": head, "text": "No." }));
        all["reviews"].as_array().unwrap().last().unwrap()["id"].as_u64().unwrap()
    };
    let may = |who: &Actor| o.ok(who, "pulls.get", json!({ "pull": p }))["may_set_aside"].clone();
    let aside = |r: u64, reason: &str| json!({ "pull": p, "review": r, "reason": reason });
    let (by_bot, by_boss) = (ask(&bot), ask(&o.boss));
    assert_eq!(may(&bo), json!([by_bot]), "what a person asked for stays");
    assert_eq!((may(&bot), may(&o.boss)), (json!([by_bot]), json!([by_bot, by_boss])));
    // Not whoever made the change, cannot write, or is an agent where those do not count.
    for who in [&ada, &eve, &other] {
        assert_eq!(may(who), json!([]));
        o.no(who, "pulls.set_aside_review", aside(by_bot, "It is wrong."));
    }
    o.no(&bo, "pulls.set_aside_review", aside(by_boss, "It is wrong."));
    o.no(&bo, "pulls.set_aside_review", aside(by_bot, " "));
    o.ok(&bo, "pulls.set_aside_review", aside(by_bot, "It is wrong."));
    let left = o.get(p)["needed"].clone();
    assert_eq!(left.as_array().unwrap().len(), 1, "{left}");
    assert_eq!(left[0]["who"], json!([{ "member": o.boss.member }]));
    // Where agents' approvals count, an agent can too.
    let again = ask(&bot);
    let rule = json!({ "pattern": "main", "approvals": 1, "review": { "agents": "always", "same_sponsor": true } });
    o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule, "reason": "We agreed on it." }));
    assert_eq!(may(&other), json!([again]));
}

#[test]
fn critical_code_comes_first_and_its_owners_are_asked_first() {
    let mut o = Org::new();
    let boss = &o.boss;
    let [ada, bo, cy] = ["Ada", "Bo", "Cy"].map(|n| o.add(n, "person", Some("write")));
    o.ok(boss, "access.create_team", json!({ "name": "Money", "handle": "money" }));
    o.ok(boss, "access.add_to_team", json!({ "team": "money", "member": bo.member }));
    o.ok(boss, "access.add_to_team", json!({ "team": "money", "member": ada.member }));
    let pay = "fn pay() {\n    one();\n}\n\nfn log() {\n    two();\n}\n\nfn old() {}\n";
    let marks = "pay.rs#pay -- Moves money.\npay.rs#old -- Used by banks.\n";
    let owners = "pay.rs @money\n";
    let start = [("a", "1"), ("pay.rs", pay), (".forge/critical", marks), (".forge/owners", owners)];
    o.main = o.push(boss, "main", Some(o.main), &[o.main], &start);

    // Ada changes marked and unmarked code, and takes the marks and the owners away.
    let new = "use x;\n\nfn pay() {\n    more();\n}\n\nfn log() {\n    two();\n}\n";
    let more = "word\n".repeat(30);
    o.push(&ada, "own", None, &[o.main], &[("a", "1"), ("pay.rs", new), ("big.rs", &more)]);
    let p = o.open(&ada, "own", "main");
    let c = o.ok(&cy, "pulls.changes", json!({ "pull": p }));
    let files = c["files"].as_array().unwrap();
    assert_eq!(files[0]["path"], "pay.rs", "before larger files, and before the rules it changes");
    let pay = |symbol: &str, from: u32, to: u32, reason: &str, gone: bool| json!({ "path": "pay.rs", "reason": reason, "symbol": symbol, "lines": { "from": from, "to": to }, "gone": gone });
    let expected = json!([pay("pay", 3, 5, "Moves money.", false), pay("old", 9, 9, "Used by banks.", true)]);
    assert_eq!(files[0]["critical"], expected);
    assert!(files[1..].iter().all(|f| f["critical"] == json!([])));

    // Its owners are suggested although nobody has worked on it, but not its author.
    let s = o.ok(&cy, "pulls.suggest_reviewers", json!({ "pull": p }));
    let expected = json!({ "member": bo.member, "knows": 0, "files": 0, "owns": 1, "waiting": 0 });
    assert_eq!(s["reviewers"][0], expected);
    assert!(!s["reviewers"].as_array().unwrap().iter().any(|r| r["member"] == json!(ada.member)));

    // The same is said after it merged.
    let (head, before) = (o.head(p), files[0].clone());
    o.ok(boss, "pulls.accept_rules", json!({ "pull": p, "head": head }));
    o.merge(&ada, p, head).unwrap();
    assert_eq!(o.ok(&cy, "pulls.changes", json!({ "pull": p }))["files"][0], before);
}

/// CODE-11: a branch that takes only signed commits takes every way of merging, because what
/// Plumbline makes is signed.
#[test]
fn whatever_a_merge_makes_is_signed() {
    let mut o = Org::new();
    let signer = signatures::Signer::from_seed(&[1; 32]).unwrap();
    o.engine = o.engine.with(app::Signing::with(signer).unwrap());
    let commit = |branch: &str| o.ok(&o.boss, "code.commit", json!({ "repo": o.repo, "commit": branch }));
    let state = |branch: &str| commit(branch)["signed"]["state"].as_str().unwrap().to_owned();
    // On screen, so signed as well.
    let edit = |branch: &str, new: Option<&str>, file: &str| {
        let change = json!({ "do": "add", "path": file, "text": file });
        let from = commit(branch)["id"].clone();
        let input = json!({ "repo": o.repo, "branch": branch, "from": from, "new_branch": new, "message": file, "changes": [change] });
        o.ok(&o.boss, "code.edit", input);
    };
    let mut rule_id = Value::Null;
    for method in ["merge", "squash", "rebase"] {
        edit("main", Some(method), &format!("{method}-new"));
        edit("main", None, &format!("{method}-meanwhile"));
        let rule = json!({ "pattern": "main", "signed": true, "method": method });
        let set = o.ok(
            &o.boss,
            "code.set_rule",
            json!({ "repo": o.repo, "id": rule_id, "rule": rule, "reason": "We agreed on it." }),
        );
        rule_id = set["id"].clone();
        let p = o.open(&o.boss, method, "main");
        assert!(o.needs(p).is_empty(), "{method}: {:?}", o.needs(p));
        o.merge(&o.boss, p, o.head(p)).unwrap();
        assert_eq!(state("main"), "by_plumbline", "{method}");
        let back = o.ok(&o.boss, "pulls.revert", json!({ "pull": p, "reason": "Not now." }));
        assert_eq!(state(back["pull"]["from"]["branch"].as_str().unwrap()), "by_plumbline", "{method}");
    }
}

/// CHAT-5 and CHAT-6: a pull request in a channel is approved, and talked about, from there.
#[test]
fn a_pull_request_is_approved_and_talked_about_from_a_channel() {
    let o = Org::new();
    let (ada, ben) = (o.add("Ada", "person", Some("write")), o.add("Ben", "person", Some("write")));
    let cat = o.add("Cat", "person", Some("read"));
    let guest = o.ok(&o.boss, "access.add_member", json!({ "name": "Gus", "kind": "person", "role": "guest" }));
    let gus = person(guest["id"].as_str().unwrap());
    let (p, head) = o.propose(&ada, "one", json!({}));
    let (it, page) = (format!("pull:{p}"), json!({ "pull": p }));
    let card = |who: &Actor| o.ok(who, "chat.previews", json!({ "objects": [it] }))["cards"][0].clone();
    let offered = |who: &Actor| card(who)["actions"].clone();

    // Offered to those who may, except whoever made it.
    assert_eq!((offered(&ada), offered(&cat), card(&gus)), (json!([]), json!([]), Value::Null));
    let approve = offered(&ben)[0].clone();
    assert_eq!((&approve["op"], &approve["input"]["head"]), (&json!("pulls.approve"), &json!(head)));

    // A button that was drawn for an earlier version does not approve the newer one.
    let next = o.push(&ada, "one", Some(head), &[head], &[("a", "1"), ("one", "newer")]);
    let _ = o.at(10, &ben, "pulls.approve", approve["input"].clone());
    let given = |o: &Org| o.ok(&ben, "pulls.get", page.clone())["approvals"].clone();
    assert!(given(&o).as_array().unwrap().iter().all(|a| a["head"] != json!(next)), "{}", given(&o));
    let approve = offered(&ben)[0].clone();
    assert_eq!(approve["input"]["head"], json!(next));
    o.ok(&ben, "pulls.approve", approve["input"].clone());
    assert_eq!(given(&o).as_array().unwrap().last().unwrap()["by"]["member"], json!(ben.member));
    // Once is enough.
    assert_eq!(offered(&ben), json!([]));

    // What is said on its page and in the channel is one conversation, for those who may read it.
    let input = json!({ "name": "general", "members": [ben.member, gus.member] });
    let channel = o.ok(&ada, "chat.create_channel", input)["id"].clone();
    let shown = o.ok(&ada, "chat.show_discussion", json!({ "channel": channel, "object": it }))["id"].clone();
    let thread = format!("thread:{}", shown.as_str().unwrap());
    o.ok(&ada, "chat.post", json!({ "conversation": it, "text": "From its page" }));
    o.ok(&ben, "chat.post", json!({ "conversation": thread, "text": "From the channel" }));
    let read = o.ok(&ada, "chat.read", json!({ "conversation": it }));
    let texts: Vec<&Value> = read["messages"].as_array().unwrap().iter().map(|m| &m["text"]).collect();
    assert_eq!(texts, ["From its page", "From the channel"]);
    let seen = o.ok(&gus, "chat.read", json!({ "conversation": format!("channel:{}", channel.as_str().unwrap()) }));
    assert_eq!(seen["messages"][0]["private"], true);
    assert!(!seen.to_string().contains(&it), "{seen}");
    for at in [&it, &thread] {
        o.no(&gus, "chat.read", json!({ "conversation": at }));
    }
}

/// What came from outside is accepted by approving it, so that is only offered where it is shown.
#[test]
fn what_comes_from_outside_is_not_approved_from_a_channel() {
    let o = Org::new();
    let eve = o.add("Eve", "person", None);
    let own = o.ok(&eve, "code.create", json!({ "name": "fork" }))["id"].as_str().unwrap().to_owned();
    o.push_to(&own, &eve, "main", None, &[], &[("a", "1")]);
    o.push_to(&own, &eve, "gift", None, &[o.main], &[("a", "1"), ("gift", "new")]);
    let input = json!({ "repo": o.repo, "from_repo": own, "branch": "gift", "title": "A gift", "description": "D" });
    let p = o.ok(&eve, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
    let cards = o.ok(&o.boss, "chat.previews", json!({ "objects": [format!("pull:{p}")] }));
    assert_eq!((&cards["cards"][0]["title"], &cards["cards"][0]["actions"]), (&json!("A gift"), &json!([])));
}

/// Twenty lines, with some of them changed.
fn text(changes: &[(usize, &str)]) -> String {
    let line = |n: usize| changes.iter().find(|(at, _)| *at == n).map_or(format!("line {n}"), |(_, to)| (*to).into());
    (1..=20).map(|n| line(n) + "\n").collect()
}
/// TKT-25: work on the same code is noticed from the changes, told to both, and settled once.
#[test]
fn work_on_the_same_code_is_noticed_before_it_meets_and_settled_once() {
    let mut o = Org::new();
    let base = text(&[]);
    o.main = o.push(&o.boss, "main", Some(o.main), &[o.main], &[("a", &base), ("b", &base)]);
    let (ada, ben) = (o.add("Ada", "agent", Some("write")), o.add("Ben", "person", Some("write")));
    let (one, two) = (o.ticket("Round prices up"), o.ticket("Faster totals"));
    for (who, t) in [(&ada, &one), (&ben, &two)] {
        o.ok(&o.boss, "access.add_to_team", json!({ "team": "core", "member": who.member }));
        o.ok(who, "tickets.claim", json!({ "ticket": t }));
    }
    let ring = || while o.engine.ring("r", "overlap.compare", 10).unwrap() {};
    let of = |who: &Actor, about: &str| o.ok(who, "overlaps.list", json!({ "about": about }));
    let (first, second) = (format!("ticket:{one}"), format!("ticket:{two}"));
    let open = || of(&ada, &first)["items"].as_array().unwrap().iter().filter(|i| i["open"] == true).count();
    let told = |who: &Actor| {
        while world::follow(&o.engine, "r", 10).unwrap() {}
        let all = o.ok(who, "inbox.list", json!({}));
        let lines = all["items"].as_array().unwrap().iter().flat_map(|i| i["notifications"].as_array().unwrap());
        let ours = lines.filter(|l| l["what"] == "Other work in progress changes the same code as this.");
        ours.map(|l| l["times"].as_u64().unwrap()).sum::<u64>()
    };

    let a = o.push(&ada, &format!("{one}-up"), None, &[o.main], &[("a", &text(&[(3, "up")])), ("b", &base)]);
    // Elsewhere in the same file, which goes together by itself.
    let b = o.push(&ben, &format!("{two}-fast"), None, &[o.main], &[("a", &text(&[(15, "fast")])), ("b", &base)]);
    ring();
    assert_eq!(of(&ada, &first), json!({ "items": [], "hidden": 0 }));

    let both = text(&[(3, "fast"), (15, "fast")]);
    let b = o.push(&ben, &format!("{two}-fast"), Some(b), &[b], &[("a", &both), ("b", &base)]);
    ring();
    let seen = of(&ada, &first)["items"][0].clone();
    assert_eq!(seen["code"], json!([{ "repo": o.repo, "path": "a", "from": 3, "to": 3 }]));
    assert_eq!((&seen["other"]["subject"], &seen["other"]["holder"]), (&json!(second), &json!(ben.member)));
    assert_eq!((&seen["open"], &seen["alike"], &seen["other"]["files"]), (&json!(true), &Value::Null, &json!(1)));
    assert_eq!((told(&ada), told(&ben)), (1, 1));
    let context = o.ok(&ada, "tickets.context", json!({ "ticket": one })).to_string();
    assert!(context.contains("Faster totals") && context.contains("a (line 3)"), "{context}");

    // Nobody without a say in either settles it. Once someone did, it is not raised again.
    let eve = o.add("Eve", "person", None);
    let settle = |how: Value| json!({ "overlap": seen["id"], "how": how });
    o.no(&eve, "overlaps.settle", settle(json!("go_on")));
    o.ok(&ben, "overlaps.settle", settle(json!("go_on")));
    let b = o.push(&ben, &format!("{two}-fast"), Some(b), &[b], &[("a", &text(&[(3, "faster")])), ("b", &base)]);
    ring();
    assert_eq!((open(), told(&ada)), (0, 1));

    // More of it is, and once one is merged there is nothing left.
    let more = text(&[(9, "up")]);
    o.push(&ada, &format!("{one}-up"), Some(a), &[a], &[("a", &text(&[(3, "up")])), ("b", &more)]);
    ring();
    assert_eq!(open(), 0);
    let last = [("a", text(&[(3, "faster")])), ("b", text(&[(10, "fast")]))];
    o.push(&ben, &format!("{two}-fast"), Some(b), &[b], &[(last[0].0, &last[0].1), (last[1].0, &last[1].1)]);
    ring();
    assert_eq!((open(), told(&ada)), (1, 2));

    // A pull request goes on for its branch, and shows what is about its ticket.
    let new =
        json!({ "repo": o.repo, "branch": format!("{two}-fast"), "title": "F", "description": "D", "closes": [two] });
    let pull = o.ok(&ben, "pulls.create", new)["pull"]["id"].clone();
    ring();
    let there = of(&ben, &format!("pull:{pull}"))["items"][0].clone();
    assert_eq!((&there["this"], &there["other"]["subject"]), (&json!(second), &json!(first)));
    assert_eq!(of(&ada, &first)["items"][0]["other"]["pulls"], json!([format!("pull:{pull}")]));

    // One of them waits: whoever has it gives it back.
    let later = json!({ "overlap": seen["id"], "how": "put_off", "ticket": one, "until": 1_000_000_000 });
    let after = o.ok(&o.boss, "overlaps.settle", later);
    assert_eq!((&after["open"], &after["settled"]["how"]), (&json!(false), &json!("put_off")));
    assert_eq!(o.status(&one), "not_started");
    o.ok(&ben, "pulls.close", json!({ "pull": pull }));
    ring();
    assert_eq!(of(&ada, &first), json!({ "items": [], "hidden": 0 }));
}

/// TKT-25: before the first of two changes to the same lines merges, someone can say which that is. The
/// other waits for it until they say something else, and both are told.
#[test]
fn of_two_changes_to_the_same_lines_one_can_be_told_to_wait() {
    let mut o = Org::new();
    o.main = o.push(&o.boss, "main", Some(o.main), &[o.main], &[("a", &text(&[]))]);
    let (ada, ben) = (o.add("Ada", "agent", Some("write")), o.add("Ben", "agent", Some("write")));
    let tickets = [o.ticket("Round prices up"), o.ticket("Faster totals")];
    let mut pulls = Vec::new();
    for (who, t, to) in [(&ada, &tickets[0], "up"), (&ben, &tickets[1], "fast")] {
        o.ok(&o.boss, "access.add_to_team", json!({ "team": "core", "member": who.member }));
        o.ok(who, "tickets.claim", json!({ "ticket": t }));
        let branch = format!("{t}-{to}");
        o.push(who, &branch, None, &[o.main], &[("a", &text(&[(3, to)]))]);
        let new =
            json!({ "repo": o.repo, "branch": branch, "title": to, "description": "D", "closes": [t], "unsure": {} });
        pulls.push(o.ok(who, "pulls.create", new)["pull"]["id"].as_u64().unwrap());
    }
    let settle = || {
        while o.engine.ring("r", "overlap.compare", 10).unwrap() {}
        while world::follow(&o.engine, "r", 10).unwrap() {}
    };
    settle();
    let need = |who: &Actor| {
        let all = o.ok(who, "home.show", json!({}))["needs"].as_array().unwrap().clone();
        all.into_iter()
            .find(|n| n["title"].as_str().unwrap_or_default().starts_with("Two changes touch the same lines"))
    };
    let waits = |p: u64| o.get(p)["pull"]["after"].clone();
    let told = |who: &Actor, what: &str| o.ok(who, "inbox.list", json!({})).to_string().contains(what);
    // Whoever answers for them sees it, and so do both of them. Someone else does not.
    let seen = need(&o.boss).expect("whoever manages all of it");
    assert_eq!(
        (&seen["about"], &seen["others"]),
        (&json!(format!("pull:{}", pulls[0])), &json!([format!("pull:{}", pulls[1])]))
    );
    assert!(need(&ada).is_some() && need(&ben).is_some());
    let eve = o.add("Eve", "person", Some("write"));
    assert!(need(&eve).is_none());

    // Whoever is asked to look at one reads in the list that it meets the other, until somebody says what goes first.
    o.ok(&ben, "pulls.ask_review", json!({ "pull": pulls[1], "who": [{ "member": eve.member }] }));
    let beside = |who: &Actor| {
        let all = o.ok(who, "pulls.list", json!({ "waiting": true }))["items"].as_array().unwrap().clone();
        all.into_iter().find(|x| x["pull"]["id"] == json!(pulls[1])).unwrap()["beside"].clone()
    };
    assert_eq!(beside(&eve), json!({ "how": "same_lines", "pull": pulls[0] }));

    // An agent lets its own work wait, and not that of another.
    let actions = seen["actions"].as_array().unwrap();
    let input = |n: usize| actions[n]["input"].clone();
    let labels: Vec<&str> = actions.iter().map(|a| a["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["First: up", "First: fast", "Let both go on"]);
    o.no(&o.boss, "overlaps.settle", json!({ "overlap": input(0)["overlap"], "how": "one_first" }));
    o.ok(&o.boss, "overlaps.settle", input(0));
    settle();
    assert_eq!((waits(pulls[1]), waits(pulls[0])), (json!([pulls[0]]), json!([])));
    assert!(need(&o.boss).is_none() && need(&ben).is_none());
    assert_eq!(beside(&eve), Value::Null);
    assert!(told(&ben, "it goes in first. This cannot merge before that") && told(&ada, "this goes in first"));
    let context = o.ok(&ben, "tickets.context", json!({ "ticket": tickets[1] })).to_string();
    assert!(context.contains("This waits for it."), "{context}");

    // Something else holds from when it is said, also the other way round.
    o.ok(&o.boss, "overlaps.settle", input(1));
    assert_eq!((waits(pulls[1]), waits(pulls[0])), (json!([]), json!([pulls[1]])));
    o.ok(&o.boss, "overlaps.settle", input(2));
    assert_eq!((waits(pulls[1]), waits(pulls[0])), (json!([]), json!([])));

    // Of three, all are put in order at once.
    let cat = o.add("Cat", "agent", Some("write"));
    let third = o.push(&cat, "third", None, &[o.main], &[("a", &text(&[(3, "third")]))]);
    let new = json!({ "repo": o.repo, "branch": "third", "title": "third", "description": "D", "unsure": {} });
    pulls.push(o.ok(&cat, "pulls.create", new)["pull"]["id"].as_u64().unwrap());
    settle();
    let _ = third;
    let all = o.ok(&o.boss, "home.show", json!({}))["needs"].as_array().unwrap().clone();
    let of = all.iter().find(|n| n["title"] == "3 changes touch the same lines, such as in a").unwrap();
    assert_eq!(of["actions"][0]["label"], "In the order they were proposed");
    o.ok(&o.boss, "overlaps.settle", of["actions"][0]["input"].clone());
    let mut after: Vec<u64> = serde_json::from_value(waits(pulls[2])).unwrap();
    after.sort_unstable();
    assert_eq!(after, pulls[..2]);

    // What someone else had wait the other way is no circle, but a refusal.
    o.ok(&ada, "pulls.edit", json!({ "pull": pulls[0], "after": [pulls[1]] }));
    o.no(&o.boss, "overlaps.settle", input(0));
}

/// PR-12: whoever builds on a change that was sent back hears of it, however high the stack is, and whoever is asked
/// to look at theirs reads it in the list.
#[test]
fn whoever_builds_on_what_was_sent_back_is_told() {
    let o = Org::new();
    let all = ["Ada", "Ben", "Cat"].map(|n| o.add(n, "agent", Some("write")));
    let eve = o.add("Eve", "person", Some("write"));
    let (mut into, mut from, mut pulls) = ("main".to_owned(), o.main, vec![]);
    for (n, who) in all.iter().enumerate() {
        let branch = format!("part{n}");
        let files: Vec<(String, String)> = (0..=n).map(|i| (format!("f{i}"), "x".into())).collect();
        let files: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        from = o.push(who, &branch, None, &[from], &files);
        let new = json!({ "repo": o.repo, "branch": branch, "into": into, "title": branch, "description": "D", "unsure": {} });
        let p = o.ok(who, "pulls.create", new)["pull"]["id"].as_u64().unwrap();
        o.ok(who, "pulls.ask_review", json!({ "pull": p, "who": [{ "member": eve.member }] }));
        (into, pulls) = (branch, [pulls, vec![(p, from)]].concat());
    }
    let beside = || {
        let all = o.ok(&eve, "pulls.list", json!({ "waiting": true }))["items"].as_array().unwrap().clone();
        all.iter().map(|x| (x["pull"]["id"].as_u64().unwrap(), x["beside"].clone())).collect::<Vec<_>>()
    };
    assert_eq!(beside(), [0, 1, 2].map(|n| (pulls[n].0, Value::Null)));
    let (low, head) = pulls[0];
    o.ok(&eve, "pulls.request_changes", json!({ "pull": low, "head": head, "text": "Not like this." }));
    while world::follow(&o.engine, "r", 10).unwrap() {}
    let told = |who: &Actor| {
        o.ok(who, "inbox.list", json!({})).to_string().contains("asked for in the pull request that this builds on")
    };
    assert_eq!(all.each_ref().map(told), [false, true, true]);
    assert_eq!(
        beside(),
        [1, 2].map(|n| (pulls[n].0, json!({ "how": "sent_back", "pull": low }))),
        "both build on it, one of them two steps up"
    );
    let high = o.get(pulls[2].0)["verdict"].as_str().unwrap().to_owned();
    assert!(high.ends_with(&format!("That builds on pull request {low}, where changes were asked for.")), "{high}");
    let verdict = || o.get(pulls[1].0)["verdict"].as_str().unwrap().to_owned();
    assert!(verdict().ends_with("Changes were asked for there."), "{}", verdict());
    // Once its author pushed again it is somebody else's turn.
    o.push(&all[0], "part0", Some(head), &[head], &[("f0", "y")]);
    assert!(!verdict().contains("Changes were asked for there."), "{}", verdict());
}

/// TKT-25: whoever is asked to look at a change reads that it overlaps with work that they cannot see, and not with
/// which, until somebody says how both go on. Of private work they read nothing.
#[test]
fn a_reviewer_reads_that_a_change_overlaps_with_work_they_cannot_see() {
    for private in [false, true] {
        let mut o = Org::new();
        o.main = o.push(&o.boss, "main", Some(o.main), &[o.main], &[("a", &text(&[]))]);
        let hidden = if private { "private" } else { "organization" };
        o.ok(&o.boss, "access.create_team", json!({ "name": "Shop", "handle": "shop", "visibility": hidden }));
        let gil = json!({ "name": "Gil", "kind": "person", "role": "guest" });
        let gil = person(o.ok(&o.boss, "access.add_member", gil)["id"].as_str().unwrap());
        for place in [format!("repo:{}", o.repo), "team:core".into()] {
            let to = json!({ "member": gil.member });
            o.ok(&o.boss, "access.give", json!({ "place": place, "to": to, "level": "write" }));
        }
        let mut pulls = vec![];
        for (team, title) in [("core", "Round prices up"), ("shop", "Faster totals")] {
            let new = json!({ "team": team, "title": title, "unrelated": true });
            let t = o.ok(&o.boss, "tickets.create", new)["id"].as_str().unwrap().to_owned();
            o.ok(&o.boss, "tickets.claim", json!({ "ticket": t }));
            let who = o.add(title, "agent", Some("write"));
            o.ok(&o.boss, "access.add_to_team", json!({ "team": team, "member": who.member }));
            o.push(&who, team, None, &[o.main], &[("a", &text(&[(3, team)]))]);
            let new = json!({ "repo": o.repo, "branch": team, "title": title, "description": "D", "unsure": {} });
            let p = o.ok(&who, "pulls.create", new)["pull"]["id"].as_u64().unwrap();
            o.ok(&o.boss, "pulls.edit", json!({ "pull": p, "closes": [t] }));
            pulls.push(p);
        }
        o.ok(&o.boss, "pulls.ask_review", json!({ "pull": pulls[0], "who": [{ "member": gil.member }] }));
        while world::follow(&o.engine, "r", 10).unwrap() {}
        while o.engine.ring("r", "overlap.compare", 10).unwrap() {}
        let read = || {
            let all = o.ok(&gil, "pulls.list", json!({ "waiting": true }))["items"].as_array().unwrap().clone();
            let x = all.into_iter().find(|x| x["pull"]["id"] == json!(pulls[0])).unwrap();
            (x["beside"].clone(), x["beside_unseen"] == json!(true))
        };
        assert_eq!(read(), (Value::Null, !private));
        let about = json!({ "about": format!("pull:{}", pulls[0]) });
        let id = o.ok(&o.boss, "overlaps.list", about)["items"][0]["id"].clone();
        o.ok(&o.boss, "overlaps.settle", json!({ "overlap": id, "how": "go_on" }));
        assert_eq!(read(), (Value::Null, false));
    }
}

/// TKT-25: whoever goes on with what another has just finished hears of it.
#[test]
fn whoever_goes_on_with_what_is_done_already_is_told() {
    let o = Org::new();
    let (ada, ben) = (o.add("Ada", "agent", Some("write")), o.add("Ben", "agent", Some("write")));
    let make = || {
        let new = json!({ "team": "core", "title": "Export invoices as a table", "unrelated": true });
        o.ok(&o.boss, "tickets.create", new)["id"].as_str().unwrap().to_owned()
    };
    let (a, b) = (make(), make());
    for (who, t) in [(&ada, &a), (&ben, &b)] {
        o.ok(&o.boss, "access.add_to_team", json!({ "team": "core", "member": who.member }));
        o.ok(who, "tickets.claim", json!({ "ticket": t }));
    }
    let of = |t: &str| o.ok(&ben, "overlaps.list", json!({ "about": format!("ticket:{t}") }))["items"].clone();
    assert_eq!((&of(&b)[0]["other"]["done"], &of(&b)[0]["open"]), (&json!(false), &json!(true)));
    // While both go on, whoever answers for them can keep one.
    let needs = o.ok(&o.boss, "home.show", json!({}))["needs"].as_array().unwrap().clone();
    let twice = needs.iter().find(|n| n["title"] == "Two tickets that are worked on seem to ask for the same").unwrap();
    assert_eq!((twice["actions"].as_array().unwrap().len(), &twice["actions"][0]["op"]), (3, &json!("tickets.link")));
    o.ok(&o.boss, "tickets.finish", json!({ "ticket": a, "anyway": "It is there." }));
    while world::follow(&o.engine, "r", 10).unwrap() {}
    assert_eq!((&of(&b)[0]["other"]["done"], of(&a)), (&json!(true), json!([])));
    assert!(o.ok(&ben, "inbox.list", json!({})).to_string().contains("has just been finished"));
    let need = || {
        let all = o.ok(&ben, "home.show", json!({}))["needs"].as_array().unwrap().clone();
        all.into_iter().find(|n| n["others"] == json!([format!("ticket:{a}")]))
    };
    let actions = need().unwrap()["actions"].clone();
    // Whoever begins later reads that something like it was done.
    let new = json!({ "team": "core", "title": "Export the invoices as tables", "unrelated": true });
    let c = o.ok(&o.boss, "tickets.create", new)["id"].clone();
    let context = o.ok(&ada, "tickets.context", json!({ "ticket": c })).to_string();
    assert!(context.contains("Something like this was done before"), "{context}");

    // It says so once. What is not the same goes on, and what is the same is closed.
    o.ok(&ben, "tickets.link", actions[0]["input"].clone());
    assert_eq!((o.status(&b), need().is_none()), (json!("duplicate"), true));
}

/// TKT-25: two tickets that seem to ask for the same thing are a suggestion, and private work is not
/// hinted at.
#[test]
fn tickets_that_ask_for_the_same_are_a_suggestion_and_private_work_is_not_hinted_at() {
    let o = Org::new();
    let ada = o.add("Ada", "person", None);
    o.ok(&o.boss, "access.create_team", json!({ "name": "Vault", "handle": "vault", "visibility": "private" }));
    let make = |team: &str| {
        let new = json!({ "team": team, "title": "Export invoices as a table", "unrelated": true });
        o.ok(&o.boss, "tickets.create", new)["id"].as_str().unwrap().to_owned()
    };
    // Of all that were like them before, none is work in progress, and they hide none that is.
    for _ in 0..45 {
        o.ok(&o.boss, "tickets.cancel", json!({ "ticket": make("core"), "reason": "Done elsewhere." }));
    }
    let (a, b, c) = (make("core"), make("core"), make("vault"));
    let of = |who: &Actor, t: &str| o.ok(who, "overlaps.list", json!({ "about": format!("ticket:{t}") }));
    o.ok(&o.boss, "tickets.claim", json!({ "ticket": a }));
    // One that nobody works on is not work in progress.
    assert_eq!(of(&o.boss, &a)["items"], json!([]));
    o.ok(&o.boss, "tickets.claim", json!({ "ticket": b }));
    let seen = of(&ada, &a)["items"][0].clone();
    assert!(seen["alike"].as_u64().unwrap() >= 60 && seen["code"] == json!([]), "{seen}");

    o.ok(&o.boss, "tickets.claim", json!({ "ticket": c }));
    assert_eq!(of(&o.boss, &a)["items"].as_array().unwrap().len(), 2);
    let hers = of(&ada, &a);
    assert_eq!((hers["items"].as_array().unwrap().len(), &hers["hidden"]), (1, &json!(0)), "{hers}");
    // To a guest who sees one team, there is other work in another, and nothing about it.
    let new = json!({ "name": "Gil", "kind": "person", "role": "guest" });
    let gil = person(o.ok(&o.boss, "access.add_member", new)["id"].as_str().unwrap());
    o.ok(&o.boss, "access.create_team", json!({ "name": "Shop", "handle": "shop" }));
    let d = make("shop");
    o.ok(&o.boss, "tickets.claim", json!({ "ticket": d }));
    o.ok(&o.boss, "access.give", json!({ "place": "team:shop", "to": { "member": gil.member }, "level": "read" }));
    assert_eq!(of(&gil, &d), json!({ "items": [], "hidden": 2 }));

    // Linked tickets know of each other, and nothing more is said.
    o.ok(&o.boss, "overlaps.settle", json!({ "overlap": seen["id"], "how": "link" }));
    let after = of(&ada, &a)["items"].clone();
    let one = after.as_array().unwrap().iter().find(|i| i["id"] == seen["id"]).unwrap();
    assert_eq!((&one["open"], &one["settled"]["how"]), (&json!(false), &json!("link")));
}

#[test]
fn a_description_that_says_which_ticket_it_closes_links_it() {
    let o = Org::new();
    let (first, second) = (o.ticket("One"), o.ticket("Two"));
    let (p, head) = o.propose(&o.boss, "one", json!({ "description": format!("Closes #{first} and #zzzz.") }));
    let closes = || o.get(p)["pull"]["closes"].clone();
    assert_eq!((closes(), o.status(&first)), (json!([first]), json!("in_review")));

    // Taking the link away holds, also when the text is edited around it. A new one is added.
    o.ok(&o.boss, "pulls.edit", json!({ "pull": p, "closes": [] }));
    o.ok(&o.boss, "pulls.edit", json!({ "pull": p, "description": format!("Closes #{first}, shorter.") }));
    assert_eq!(closes(), json!([]));
    let both = format!("Closes #{first}, shorter. Fixes #{second}.");
    o.ok(&o.boss, "pulls.edit", json!({ "pull": p, "description": both }));
    assert_eq!(closes(), json!([second]));

    o.merge(&o.boss, p, head).unwrap();
    o.settle();
    assert_eq!((o.status(&first) == json!("done"), o.status(&second)), (false, json!("done")));

    // Whoever cannot see a ticket learns nothing by naming it, and what an outsider names moves nothing.
    let outsider = o.add("Olga", "person", Some("read"));
    let third = o.ticket("Three");
    let fork = o.push(&o.boss, "theirs", None, &[o.main], &[("a", "1"), ("b", "2")]);
    let input =
        json!({ "repo": o.repo, "branch": "theirs", "title": "Mine", "description": format!("Closes #{third}") });
    let q = o.ok(&outsider, "pulls.create", input);
    assert_eq!((&q["pull"]["head"], &q["pull"]["links_count"]), (&json!(fork), &json!(false)));
    assert_ne!(o.status(&third), json!("in_review"));
}

#[test]
fn work_that_nobody_asked_for_is_pointed_out_after_it_merged_unless_a_person_looked() {
    let o = Org::new();
    let agent = o.add("Out", "agent", Some("write"));
    let astray = || -> Vec<Value> {
        let all = o.ok(&o.boss, "wish.astray", json!({}))["items"].clone();
        all.as_array().unwrap().iter().map(|a| a["about"].clone()).collect()
    };
    let asked = o.ticket("Asked");
    let (alone, head) = o.propose(&agent, "alone", json!({}));
    let (wanted, wanted_head) = o.propose(&agent, "wanted", json!({ "closes": [asked] }));
    let (seen, seen_head) = o.propose(&agent, "seen", json!({}));
    o.merge(&agent, alone, head).unwrap();
    o.merge(&agent, wanted, wanted_head).unwrap();
    o.merge(&o.boss, seen, seen_head).unwrap();
    assert_eq!(astray(), [json!(format!("pull:{alone}"))]);

    // It is on Now for whoever answers for the agent, until they want it or it is taken back. If the
    // agent did it more than once, that is one line.
    let (again, again_head) = o.propose(&agent, "again", json!({}));
    o.merge(&agent, again, again_head).unwrap();
    let needs = o.ok(&o.boss, "home.show", json!({}))["needs"].clone();
    let of = |p: u64| needs.as_array().unwrap().iter().find(|n| n["about"] == format!("pull:{p}"));
    let need = of(alone).unwrap();
    assert!(of(again).is_none() && need["what"].as_str().unwrap().contains("goes for 1 more"), "{needs}");
    o.ok(&o.boss, need["actions"][0]["op"].as_str().unwrap(), need["actions"][0]["input"].clone());
    o.ok(&o.boss, "wish.want", json!({ "of": format!("pull:{again}") }));
    assert_eq!(astray(), Vec::<Value>::new());

    // After a week it is history.
    let (old, head) = o.propose(&agent, "old", json!({}));
    o.merge(&agent, old, head).unwrap();
    let at = |now: u64| o.at(now, &o.boss, "wish.astray", json!({})).unwrap()["items"].as_array().unwrap().len();
    assert_eq!((at(10 + 6 * 86_400_000), at(11 + 7 * 86_400_000)), (1, 0));
}

/// PR-4: nothing holds back a pull request whose check failed if no rule asks for that check. It says so
/// wherever someone decides about merging, until the check passes or a rule asks for it.
#[test]
fn a_failed_check_that_no_rule_asks_for_is_said_all_the_same() {
    let o = Org::new();
    let (p, _) = o.propose(&o.boss, "x", json!({}));
    let report = |passed: bool| {
        let tree: Oid = o.get(p)["pull"]["trial"]["tree"].as_str().unwrap().parse().unwrap();
        let repo = o.repo.clone();
        let say = move |tx: &mut kernel::Tx| {
            let repo = code::ops::find(tx, &repo)?;
            code::checks::report(tx, &repo, tree, "tests", passed, "r1").map(|()| Value::Null)
        };
        o.engine.system("r", "test", 10, say).unwrap();
    };
    assert_eq!(o.get(p)["failing"], json!([]));
    // Whoever was asked for a review reads it in the list, before they let several go together.
    let bo = o.add("Bo", "person", Some("read"));
    o.ok(&o.boss, "pulls.ask_review", json!({ "pull": p, "who": [{ "member": bo.member }] }));
    let doubtful = || o.ok(&bo, "pulls.list", json!({ "waiting": true }))["items"][0]["doubtful"].clone();
    assert_eq!(doubtful(), Value::Null);
    report(false);
    assert_eq!(doubtful(), json!("failed"));
    let d = o.get(p);
    assert_eq!((&d["failing"], &d["needed"]), (&json!(["tests"]), &json!([])));
    assert_eq!(d["verdict"], "No rule holds it back. tests failed.");
    report(true);
    assert_eq!(o.get(p)["failing"], json!([]));
    report(false);
    // Once a rule asks for it, it is what is missing, and not said twice.
    let rule = json!({ "pattern": "main", "checks": ["tests"] });
    o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "id": null, "rule": rule, "reason": "R" }));
    assert_eq!((&o.get(p)["failing"], o.needs(p)), (&json!([]), vec!["check_failed".to_owned()]));
    assert_eq!(doubtful(), json!("failed"));
}

/// PLAN-16: an agent that works elsewhere holds a ticket whose goal is stopped. It is told once, people see
/// that it knows it, and the change it made neither merges by itself nor asks for anyone's review.
#[test]
fn what_is_stopped_with_its_goal_does_not_merge_by_itself_and_its_agent_gets_to_know_it() {
    let o = Org::new();
    let team = "team:shop";
    o.ok(&o.boss, "access.create_team", json!({ "handle": "shop", "name": "Shop" }));
    let rule = json!({ "pattern": "main", "push": "nobody", "approvals": 1 });
    o.ok(&o.boss, "code.set_rule", json!({ "repo": o.repo, "rule": rule, "reason": "Two look." }));
    let (bot, other) = (o.add("Bot", "agent", Some("write")), o.add("Other", "agent", Some("write")));
    for a in [&bot, &other] {
        o.ok(&o.boss, "access.give", json!({ "place": team, "to": { "member": a.member }, "level": "write" }));
    }
    let project = o.ok(&o.boss, "projects.create", json!({ "name": "Cards", "teams": ["shop"], "state": "active" }));
    let ticket = |title: &str| {
        let new = json!({ "team": "shop", "title": title, "project": project["id"], "unrelated": true });
        o.ok(&o.boss, "tickets.create", new)["id"].clone()
    };
    let (points, stamps) = (ticket("Count points"), ticket("Print stamps"));
    o.ok(&bot, "tickets.claim", json!({ "ticket": points }));
    o.ok(&other, "tickets.claim", json!({ "ticket": stamps }));
    let head = o.push(&bot, "points", None, &[o.main], &[("a", "1"), ("points", "1")]);
    let new = json!({ "repo": o.repo, "branch": "points", "title": "Points", "description": "D", "unsure": {}, "closes": [points] });
    let p = o.ok(&bot, "pulls.create", new)["pull"]["id"].clone();
    o.ok(&bot, "pulls.auto_merge", json!({ "pull": p, "on": true }));
    o.ok(&bot, "pulls.ask_review", json!({ "pull": p, "who": [{ "member": o.boss.member }] }));
    o.settle();
    let needs = || o.ok(&o.boss, "home.show", json!({}))["needs"].to_string();
    let stand = || o.ok(&o.boss, "projects.get", json!({ "project": project["id"] }))["now"]["stand"].clone();
    assert!(needs().contains("You were asked to review"), "{}", needs());
    assert_eq!(o.ok(&bot, "directions.mine", json!({}))["items"], json!([]));

    let stop = json!({ "project": project["id"], "kind": "stop", "why": "The tax comes first." });
    let shown = o.ok(&o.boss, "directions.propose", stop);
    let which = json!({ "direction": shown["direction"]["id"] });
    let input = json!({ "direction": which["direction"], "seen": shown["seen"] });
    o.ok(&o.boss, "directions.agree", input);
    o.settle();
    assert!(!needs().contains("You were asked to review"), "{}", needs());
    assert_eq!(stand(), "paused");

    // Both have yet to hear it. One does, and only it.
    let part = |t: &Value| {
        let all = o.ok(&o.boss, "directions.get", which.clone());
        all["tickets"].as_array().unwrap().iter().find(|a| a["ticket"]["id"] == *t).unwrap().clone()
    };
    assert_eq!(
        (&part(&points)["done"]["told"], &part(&points)["done"]["heard_at"]),
        (&json!(bot.member), &Value::Null)
    );
    let mine = o.ok(&bot, "directions.mine", json!({}))["items"].clone();
    let say = mine[0]["say"].as_str().unwrap();
    assert!(say.contains("Why: The tax comes first.") && say.contains("Do not push more"), "{say}");
    assert_eq!((mine.as_array().unwrap().len(), &mine[0]["ticket"]), (1, &points));
    let left = o.ok(&bot, "directions.heard", json!({ "directions": [which["direction"]] }));
    assert_eq!(left["items"], json!([]));
    assert!(part(&points)["done"]["heard_at"].is_u64() && part(&stamps)["done"]["heard_at"].is_null());
    assert_eq!(o.ok(&o.boss, "directions.mine", json!({}))["items"], json!([]));

    // Nothing is missing now, and still it waits for someone to want it.
    o.ok(&o.boss, "pulls.approve", json!({ "pull": p, "head": head }));
    o.settle();
    assert_eq!(o.ok(&o.boss, "pulls.get", json!({ "pull": p }))["pull"]["state"], "open");

    // It takes other work, and goes on with the same all the same. Both can be seen.
    let tax = json!({ "team": "shop", "title": "Tax", "unrelated": true });
    let tax = o.ok(&o.boss, "tickets.create", tax)["id"].clone();
    o.ok(&bot, "tickets.claim", json!({ "ticket": tax }));
    assert_eq!(part(&points)["now_on"]["id"], tax);
    o.push(&other, "stamps", None, &[o.main], &[("a", "1"), ("stamps", "1")]);
    let new = json!({ "repo": o.repo, "branch": "stamps", "title": "Stamps", "description": "D", "unsure": {}, "closes": [stamps] });
    o.ok(&other, "pulls.create", new);
    assert_eq!((&part(&stamps)["now_on"]["id"], &part(&stamps)["ticket"]["category"]), (&stamps, &json!("in_review")));
    assert_ne!(stand(), "paused");
}

/// EV-3, PR-19: whoever finds that nothing shows what was asked for sends it back in one step, and new commits that
/// still show nothing leave it open again.
#[test]
fn what_nothing_shows_goes_back_in_one_step() {
    let o = Org::new();
    let maker = o.add("Maker", "agent", Some("write"));
    let ticket = o.ticket("Sell cakes");
    o.ok(
        &o.boss,
        "tickets.update",
        json!({ "ticket": ticket, "criteria": ["Cakes have a price", "Cakes are cut", "Cakes are fresh"] }),
    );
    let head = o.push(&maker, "cakes", None, &[o.main], &[("a", "1"), ("cakes", "15")]);
    let new = json!({ "repo": o.repo, "branch": "cakes", "title": "Sell cakes", "closes": [ticket], "unsure": {} });
    let p = o.ok(&maker, "pulls.create", new)["pull"]["id"].as_u64().unwrap();
    let open = |n: usize| -> Vec<Value> {
        let all = o.get(p)["unaddressed"].as_array().unwrap().clone();
        assert_eq!(all.len(), n);
        all.iter().map(|u| json!({ "ticket": u["ticket"], "criterion": u["criterion"] })).collect()
    };
    let all = open(3);
    let ask = |which: &[Value]| json!({ "pull": p, "criteria": which });
    assert_eq!(o.no(&maker, "pulls.have_shown", ask(&all)).code, kernel::op::RefusalCode::NeedsPerson);
    o.no(&o.boss, "pulls.have_shown", ask(&[]));

    // One may stay open, and the others go back.
    o.ok(&o.boss, "pulls.settle_assumption", json!({ "pull": p, "about": all[2] }));
    o.no(&o.boss, "pulls.have_shown", ask(&all));
    open(2);
    let d = o.ok(&o.boss, "pulls.have_shown", ask(&all[..2]));
    assert_eq!((&d["unaddressed"], o.needs(p)), (&json!([]), vec!["corrected".into()]));
    assert!(d["needed"][0]["text"].as_str().unwrap().contains("evidence of 2 things"), "{}", d["needed"]);
    assert_eq!(o.get(p)["pull"]["needs_work"], true);
    let texts = o.ok(&o.boss, "tickets.get", json!({ "ticket": ticket }))["ticket"]["criteria"].clone();
    assert_eq!(texts.as_array().unwrap().len(), 3);

    // New commits, and still nothing shows it.
    // It was to merge by itself, and does not.
    o.ok(&maker, "pulls.auto_merge", json!({ "pull": p, "on": true }));
    let asked = || o.get(p)["pull"]["reviewers"].as_array().unwrap().len();
    assert_eq!(asked(), 0);
    let head = o.push(&maker, "cakes", Some(head), &[head], &[("a", "1"), ("cakes", "16")]);
    assert_eq!((o.needs(p), open(2)), (vec!["corrected".into()], all[..2].to_vec()));
    let d = o.get(p);
    assert_eq!((&d["pull"]["state"], &d["needed"][0]["waits"]), (&json!("open"), &json!("reviewers")), "{d}");
    // Whoever asked is asked to look again, and told that nothing shows it.
    assert_eq!((asked(), &d["pull"]["reviewers"][0]["who"]), (1, &json!({ "member": o.boss.member })));
    let listed = o.ok(&o.boss, "pulls.list", json!({ "waiting": true }))["items"][0].clone();
    assert_eq!((&listed["pull"]["id"], &listed["doubtful"]), (&json!(p), &json!("unshown")));

    // Asked once more, they looked, and the next commits ask them again.
    o.ok(&o.boss, "pulls.have_shown", ask(&all[..2]));
    assert_eq!(asked(), 0);
    o.push(&maker, "cakes", Some(head), &[head], &[("a", "1"), ("cakes", "17")]);
    assert_eq!((o.needs(p), asked()), (vec!["corrected".into()], 1));
    // One may stay open after all. Nothing else is missing then, so it merges.
    o.ok(&o.boss, "pulls.settle_assumption", json!({ "pull": p, "about": all[0] }));
    assert_eq!(o.needs(p), vec!["corrected".to_owned()]);
    o.ok(&o.boss, "pulls.settle_assumption", json!({ "pull": p, "about": all[1] }));
    assert_eq!(o.get(p)["pull"]["state"], "merged");
}

/// PR-15, PR-19: what was corrected does not merge by itself once there is any new commit, and whoever asked for
/// evidence can let it go by approving what is there now.
#[test]
fn what_was_sent_back_does_not_merge_before_someone_looked() {
    let o = Org::new();
    let maker = o.add("Maker", "agent", Some("write"));
    let make = |name: &str| {
        let ticket = o.ticket(name);
        o.ok(&o.boss, "tickets.update", json!({ "ticket": ticket, "criteria": [format!("{name} have a price")] }));
        let head = o.push(&maker, name, None, &[o.main], &[("a", "1"), (name, "15")]);
        let new = json!({ "repo": o.repo, "branch": name, "title": name, "closes": [ticket], "unsure": { "assumed": ["Whole ones"] } });
        let p = o.ok(&maker, "pulls.create", new)["pull"]["id"].as_u64().unwrap();
        (p, head)
    };
    let (pies, head) = make("pies");
    o.ok(&o.boss, "pulls.settle_assumption", json!({ "pull": pies, "n": 1, "correction": "By the slice" }));
    let auto = |p: u64| o.get(p)["pull"]["auto"].is_null();
    // It was turned on before that, or is turned on by a policy: either way it is off now.
    o.ok(&maker, "pulls.auto_merge", json!({ "pull": pies, "on": true }));
    assert!(!auto(pies));
    o.ok(&o.boss, "pulls.settle_assumption", json!({ "pull": pies, "n": 1, "correction": "By the piece" }));
    assert!(auto(pies));
    o.push(&maker, "pies", Some(head), &[head], &[("a", "1"), ("pies", "16")]);
    let d = o.get(pies);
    assert_eq!(
        (&d["pull"]["state"], &d["pull"]["reviewers"][0]["who"]),
        (&json!("open"), &json!({ "member": o.boss.member }))
    );

    let (buns, head) = make("buns");
    let all = o.get(buns)["unaddressed"].clone();
    let criteria = json!([{ "ticket": all[0]["ticket"], "criterion": all[0]["criterion"] }]);
    o.ok(&o.boss, "pulls.have_shown", json!({ "pull": buns, "criteria": criteria }));
    let head = o.push(&maker, "buns", Some(head), &[head], &[("a", "1"), ("buns", "16")]);
    assert_eq!(o.needs(buns), ["corrected"]);
    // Nobody else can say that it is good enough without evidence, nor can a program that acts for them.
    let bo = o.add("Bo", "person", Some("write"));
    let program = Actor { client: Some("script".into()), ..o.boss.clone() };
    for who in [&bo, &program] {
        o.ok(who, "pulls.approve", json!({ "pull": buns, "head": head }));
        assert_eq!(o.needs(buns), ["corrected"]);
    }
    o.ok(&o.boss, "pulls.approve", json!({ "pull": buns, "head": head }));
    assert_eq!(o.needs(buns), Vec::<String>::new());
}
