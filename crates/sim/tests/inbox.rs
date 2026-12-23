//! What reaches people without their asking, across the areas it comes from (NAV-3, NAV-11, G8).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use ::files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use objects::Oid;
use serde_json::{Value, json};
use sim::world::{self, Pushing};
use std::cell::Cell;
use std::sync::Arc;

struct Org {
    engine: Engine,
    files: Files,
    boss: Actor,
    now: Cell<u64>,
}
fn person(id: &str) -> Actor {
    Actor { in_person: true, ..Actor::member(id, "web") }
}
impl Org {
    fn new() -> Self {
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone());
        let boss = person(&world::found(&engine, "r").owner);
        Org { engine, files, boss, now: Cell::new(10) }
    }
    fn at(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Refusal> {
        match world::ask(&self.engine, "r", who, op, input, None, self.now.get()) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r),
            Err(other) => panic!("{op}: {other:?}"),
        }
    }
    fn ok(&self, who: &Actor, op: &str, input: Value) -> Value {
        self.at(who, op, input).unwrap_or_else(|r| panic!("{op}: {}", r.message))
    }
    fn add(&self, name: &str, kind: &str) -> Actor {
        let id = self.ok(&self.boss, "access.add_member", json!({ "name": name, "kind": kind }))["id"].clone();
        Actor { in_person: kind == "person", ..Actor::member(id.as_str().unwrap(), "web") }
    }
    fn give(&self, place: &str, to: &Actor, level: &str) {
        let input = json!({ "place": place, "to": { "member": to.member }, "level": level });
        self.ok(&self.boss, "access.give", input);
    }
    fn ticket(&self, more: Value) -> String {
        let mut input = json!({ "team": "core", "title": "Fix it" });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        self.ok(&self.boss, "tickets.create", input)["id"].as_str().unwrap().into()
    }
    fn sort(&self) {
        while inbox::sort::work(&self.engine, "r", self.now.get()).unwrap() {}
    }
    fn part(&self, who: &Actor, part: &str) -> Vec<Value> {
        self.sort();
        self.ok(who, "inbox.list", json!({ "part": part }))["items"].as_array().unwrap().clone()
    }
    /// What is open for someone: the object, and what is said about it, newest first.
    fn inbox(&self, who: &Actor) -> Vec<(String, Vec<String>)> {
        let said = |i: &Value| {
            let all = i["notifications"].as_array().unwrap().iter();
            all.map(|n| n["what"].as_str().unwrap().to_owned()).collect()
        };
        self.part(who, "open").iter().map(|i| (i["about"].as_str().unwrap().to_owned(), said(i))).collect()
    }
    fn seen(&self, who: &Actor) -> Value {
        self.ok(who, "inbox.list", json!({}))["seen"].clone()
    }
    fn repo(&self) -> (String, Oid) {
        let id: String = self.ok(&self.boss, "code.create", json!({ "name": "app" }))["id"].as_str().unwrap().into();
        let first = self.push(&id, &self.boss, "main", None, &[("a", "1")]);
        (id, first)
    }
    fn push(&self, repo: &str, who: &Actor, branch: &str, onto: Option<Oid>, files: &[(&str, &str)]) -> Oid {
        let parents: Vec<Oid> = onto.into_iter().collect();
        let p = Pushing { repo, branch, from: None, parents: &parents, files };
        world::push(&self.engine, &self.files, "r", who, &p, self.now.get()).unwrap()
    }
}
fn is(about: &str, what: &[&str]) -> (String, Vec<String>) {
    (about.into(), what.iter().map(|w| (*w).to_owned()).collect())
}
const ASSIGNED: &str = "This ticket was assigned to you.";
const REVIEW: &str = "You were asked to review this pull request.";

#[test]
fn a_request_clears_itself_once_it_is_dealt_with_elsewhere() {
    let o = Org::new();
    let ada = o.add("Ada", "person");
    o.give("team:core", &ada, "write");
    let t = o.ticket(json!({ "assignee": ada.member }));
    let about = format!("ticket:{t}");
    assert_eq!(o.inbox(&ada), [is(&about, &[ASSIGNED])]);
    assert!(o.inbox(&o.boss).is_empty(), "nobody is told of what they did");
    let item = o.part(&ada, "open").remove(0);
    assert_eq!((&item["title"], &item["notifications"][0]["why"]), (&json!("Fix it"), &json!("asked")));
    assert_eq!(item["notifications"][0]["by"]["member"], o.boss.member.as_str());
    assert_eq!(o.ok(&ada, "inbox.count", json!({})), json!({ "open": 1, "waiting": 1 }));

    // She begins on it, on another page.
    o.ok(&ada, "tickets.claim", json!({ "ticket": t }));
    assert!(o.inbox(&ada).is_empty());
    let done = o.part(&ada, "done");
    assert_eq!((done.len(), &done[0]["by_hand"]), (1, &json!(false)));
    let refused = o.at(&ada, "inbox.bring_back", json!({ "about": [about] })).unwrap_err();
    assert!(refused.message.contains("dealt with"), "{}", refused.message);

    // The boss created it, and so follows it. Several things about it are one item.
    o.ok(&ada, "tickets.finish", json!({ "ticket": t, "epoch": 1 }));
    o.ok(&ada, "tickets.reopen", json!({ "ticket": t, "reason": "Not quite" }));
    let all = o.inbox(&o.boss);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].1[0], "This ticket was opened again.");
}

#[test]
fn a_review_is_asked_for_and_answered_by_one_or_by_a_team() {
    let o = Org::new();
    let (repo, main) = o.repo();
    let [ada, bo, cy, dee] = ["Ada", "Bo", "Cy", "Dee"].map(|n| o.add(n, "person"));
    for a in [&ada, &bo, &cy, &dee] {
        o.give(&format!("repo:{repo}"), a, "write");
    }
    o.ok(&o.boss, "access.create_team", json!({ "name": "Web", "handle": "web" }));
    for m in [&bo, &cy] {
        o.ok(&o.boss, "access.add_to_team", json!({ "team": "web", "member": m.member }));
    }
    let head = o.push(&repo, &ada, "fix", Some(main), &[("a", "2")]);
    let input = json!({ "repo": repo, "branch": "fix", "title": "A fix", "description": "Why." });
    let p = o.ok(&ada, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
    let about = format!("pull:{p}");
    let ask = |who: Value, back: bool| {
        o.ok(&ada, "pulls.ask_review", json!({ "pull": p, "who": [who], "take_back": back }));
    };
    ask(json!({ "team": "web" }), false);
    let team = "Your team was asked to review this pull request.";
    assert_eq!((o.inbox(&bo), o.inbox(&cy)), (vec![is(&about, &[team])], vec![is(&about, &[team])]));
    assert_eq!(o.part(&bo, "open")[0]["notifications"][0]["why"], json!({ "team": "web" }));

    // Bo asks for changes. Cy does not have to look any more, and only hears of it as news.
    o.ok(&bo, "pulls.request_changes", json!({ "pull": p, "head": head, "text": "No." }));
    let changes = "Changes were asked for in this pull request.";
    assert!(o.inbox(&bo).is_empty());
    assert_eq!(o.inbox(&cy), [is(&about, &[changes])]);
    assert_eq!(o.inbox(&ada), [is(&about, &[changes])]);
    assert_eq!(o.part(&ada, "open")[0]["notifications"][0]["kind"], "request");

    // A request that is taken back is gone, and so is everything once it is closed.
    ask(json!({ "member": dee.member }), false);
    assert_eq!(o.inbox(&dee), [is(&about, &[REVIEW])]);
    ask(json!({ "member": dee.member }), true);
    o.ok(&bo, "pulls.approve", json!({ "pull": p, "head": head }));
    assert!(o.inbox(&dee).iter().all(|i| !i.1.contains(&REVIEW.to_owned())));
    o.ok(&ada, "pulls.merge", json!({ "pull": p, "head": head }));
    assert_eq!(o.inbox(&bo), [is(&about, &["This pull request was merged."])]);
    assert!(o.inbox(&ada).is_empty(), "she merged it herself");
}

/// PR-8, PR-14: the author hears of what people write, and an agent of what it is asked to settle.
#[test]
fn comments_reach_the_author_and_requests_reach_the_agent() {
    let o = Org::new();
    let (repo, main) = o.repo();
    let (ada, bo, lin) = (o.add("Ada", "person"), o.add("Bo", "person"), o.add("Lin", "agent"));
    for a in [&ada, &bo, &lin] {
        o.give(&format!("repo:{repo}"), a, "write");
    }
    o.push(&repo, &ada, "fix", Some(main), &[("a", "2")]);
    let input = json!({ "repo": repo, "branch": "fix", "title": "A fix", "description": "Why." });
    let p = o.ok(&ada, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
    let about = format!("pull:{p}");
    o.ok(&lin, "pulls.comment", json!({ "pull": p, "text": "All good." }));
    assert!(o.inbox(&ada).is_empty(), "what a program writes interrupts nobody");
    let said = o.ok(&bo, "pulls.comment", json!({ "pull": p, "text": "Why twice?" }));
    assert_eq!(o.inbox(&ada), [is(&about, &["Someone commented on this pull request."])]);

    let hand = |note: &str| {
        let input = json!({ "pull": p, "to": lin.member, "about": { "comment": said["id"] }, "note": note });
        o.ok(&ada, "pulls.hand_over", input)["id"].clone()
    };
    let request = hand("Please look.");
    assert_eq!(o.inbox(&lin), [is(&about, &["You were asked to settle something about this pull request."])]);
    o.ok(&ada, "pulls.take_back", json!({ "pull": p, "request": request }));
    assert!(o.inbox(&lin).is_empty());
}

#[test]
fn what_someone_cannot_read_never_reaches_them() {
    let o = Org::new();
    let (ada, bo) = (o.add("Ada", "person"), o.add("Bo", "person"));
    o.ok(&o.boss, "access.create_team", json!({ "name": "H", "handle": "h", "visibility": "private" }));
    o.give("team:h", &ada, "write");
    let t = o.ok(&o.boss, "tickets.create", json!({ "team": "h", "title": "Secret", "assignee": ada.member }));
    let about = format!("ticket:{}", t["id"].as_str().unwrap());
    assert_eq!(o.inbox(&ada), [is(&about, &[ASSIGNED])]);

    // Someone who cannot see it cannot follow it, and is told the same as about nothing at all.
    let follow = |who: &Actor, s: &str| o.at(who, "inbox.follow", json!({ "subject": s, "choice": "follow" }));
    assert_eq!(follow(&bo, &about).unwrap_err().message, follow(&bo, "ticket:zzzzz").unwrap_err().message);

    // What they were told before is not shown once they lost access, and is again if they get it back.
    o.give("team:h", &ada, "none");
    assert!(o.inbox(&ada).is_empty());
    assert_eq!(o.ok(&ada, "inbox.count", json!({}))["open"], 0);
    let all = o.ok(&ada, "inbox.following", json!({}));
    assert!(!all.to_string().contains("Secret"), "{all}");
    o.ok(&o.boss, "tickets.cancel", json!({ "ticket": t["id"], "reason": "No" }));
    o.sort();
    o.give("team:h", &ada, "read");
    assert!(o.inbox(&ada).is_empty(), "nothing is told late, and what was asked is over");
    // Nor does anyone else see her inbox, whatever their role.
    let hers =
        o.engine.look("r", o.boss.clone(), 10, |v| v.get::<inbox::model::Item>(&(ada.member.clone(), about.clone())));
    assert_eq!(hers.unwrap().0, None);
}

#[test]
fn what_is_nearest_decides_what_someone_hears() {
    let o = Org::new();
    let (repo, main) = o.repo();
    let (ada, eve) = (o.add("Ada", "person"), o.add("Eve", "person"));
    let choose = |s: &str, c: &str| o.ok(&eve, "inbox.follow", json!({ "subject": s, "choice": c }));
    let (place, src) = (format!("repo:{repo}"), format!("repo:{repo}#src"));
    o.give(&place, &ada, "write");
    let open = |branch: &str, file: &str| {
        // Files in folders are pushed by the area of code. Here one name stands for its folder.
        let head = o.push(&repo, &ada, branch, Some(main), &[("a", "1"), (file, branch)]);
        let input = json!({ "repo": repo, "branch": branch, "title": branch, "description": "Why." });
        (o.ok(&ada, "pulls.create", input)["pull"]["id"].as_u64().unwrap(), head)
    };
    choose(&src, "follow");
    let (one, _) = open("one", "docs");
    assert!(o.inbox(&eve).is_empty(), "it touches nothing she follows");
    let (two, head) = open("two", "src");
    let opened = "This pull request was opened.";
    assert_eq!(o.inbox(&eve), [is(&format!("pull:{two}"), &[opened])]);
    assert_eq!(o.part(&eve, "open")[0]["notifications"][0]["why"], json!({ "follows": src }));

    // The path is nearer than its repository, and the pull request nearer than both.
    choose(&place, "follow");
    choose(&src, "mute");
    let (three, _) = open("three", "src");
    let (four, _) = open("four", "docs");
    let about: Vec<String> = o.inbox(&eve).into_iter().map(|i| i.0).collect();
    assert_eq!(about, [format!("pull:{four}"), format!("pull:{two}")]);
    let state = choose(&format!("pull:{three}"), "follow");
    assert_eq!((&state["following"], &state["title"]), (&json!("on"), &json!("three")));
    o.ok(&ada, "pulls.close", json!({ "pull": three }));
    o.ok(&ada, "pulls.close", json!({ "pull": one }));
    assert_eq!(o.inbox(&eve)[0], is(&format!("pull:{one}"), &["This pull request was closed."]));
    assert_eq!(o.inbox(&eve)[1], is(&format!("pull:{three}"), &["This pull request was closed."]));

    // Muted, she still hears what is meant for her, and nothing else.
    choose(&format!("pull:{two}"), "mute");
    let seen = o.seen(&eve);
    o.ok(&eve, "inbox.clear", json!({ "seen": seen }));
    o.ok(&ada, "pulls.remark", json!({ "pull": two, "head": head, "text": "Hm." }));
    assert!(o.inbox(&eve).is_empty());
    o.ok(&ada, "pulls.ask_review", json!({ "pull": two, "who": [{ "member": eve.member }] }));
    assert_eq!(o.inbox(&eve), [is(&format!("pull:{two}"), &[REVIEW])]);

    // Everything she chose is in one place, and can be taken back there.
    let all = o.ok(&eve, "inbox.following", json!({}));
    assert_eq!(all["items"].as_array().unwrap().len(), 4);
    let state = choose(&src, "automatic");
    assert_eq!((&state["following"], &state["through"]), (&json!("on"), &json!(place)));
}

#[test]
fn clearing_and_putting_off_never_hide_what_was_not_seen() {
    let o = Org::new();
    let ada = o.add("Ada", "person");
    o.give("team:core", &ada, "write");
    let t = o.ticket(json!({ "assignee": ada.member }));
    let about = format!("ticket:{t}");
    o.sort();
    let seen = o.seen(&ada);
    // This happens after she read her inbox and before she clears it.
    o.ok(&o.boss, "tickets.set_status", json!({ "ticket": t, "status": "backlog" }));
    o.ok(&o.boss, "tickets.cancel", json!({ "ticket": t, "reason": "No" }));
    o.sort();
    o.ok(&ada, "inbox.clear", json!({ "about": [about], "seen": seen }));
    assert_eq!(o.inbox(&ada), [is(&about, &["This ticket was cancelled."])]);

    let put_off = |until: u64| o.at(&ada, "inbox.put_off", json!({ "about": [about], "until": until }));
    assert!(put_off(10).is_err());
    put_off(1000).unwrap();
    assert!(o.inbox(&ada).is_empty());
    assert_eq!(o.part(&ada, "later").len(), 1);
    // News waits with it. It comes back at its time, whether or not the timer has rung.
    o.ok(&o.boss, "tickets.reopen", json!({ "ticket": t, "reason": "Yes" }));
    assert!(o.inbox(&ada).is_empty());
    o.now.set(1000);
    assert_eq!(o.inbox(&ada).len(), 1);
    while o.engine.ring("r", inbox::ops::BACK, 1000).unwrap() {}
    assert_eq!((o.inbox(&ada).len(), o.part(&ada, "later").len()), (1, 0));
    // Put off again, a new request brings it back at once.
    put_off(9000).unwrap();
    o.ok(&o.boss, "tickets.update", json!({ "ticket": t, "assignee": null }));
    o.ok(&o.boss, "tickets.update", json!({ "ticket": t, "assignee": ada.member }));
    assert_eq!(o.inbox(&ada)[0].1[0], ASSIGNED);

    // Clearing can be undone, and what is done goes away for good after 90 days.
    let before = o.inbox(&ada);
    let clear = || o.ok(&ada, "inbox.clear", json!({ "seen": o.seen(&ada) }));
    clear();
    assert!(o.inbox(&ada).is_empty());
    assert_eq!(o.part(&ada, "done")[0]["by_hand"], true);
    o.ok(&ada, "inbox.bring_back", json!({ "about": [about] }));
    assert_eq!(o.inbox(&ada), before);
    clear();
    o.now.set(1000 + 90 * 24 * 60 * 60 * 1000);
    while o.engine.ring("r", inbox::ops::FORGET, o.now.get()).unwrap() {}
    assert!(o.part(&ada, "done").is_empty());
}
