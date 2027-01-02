//! What reaches people without their asking, across the areas it comes from (NAV-3, NAV-11, G8).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use ::files::store::Files;
use base64::Engine as _;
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
        while world::follow(&self.engine, "r", self.now.get()).unwrap() {}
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
    let one = json!({ "open": 1, "waiting": 1, "rows": 1, "waiting_rows": 1 });
    assert_eq!(o.ok(&ada, "inbox.count", json!({})), one);

    // She begins on it, on another page.
    o.ok(&ada, "tickets.claim", json!({ "ticket": t }));
    assert!(o.inbox(&ada).is_empty());
    let done = o.part(&ada, "done");
    assert_eq!((done.len(), &done[0]["by_hand"]), (1, &json!(false)));
    let refused = o.at(&ada, "inbox.bring_back", json!({ "about": [about] })).unwrap_err();
    assert!(refused.message.contains("dealt with"), "{}", refused.message);

    // The boss created it, and so follows it. Several things about it are one item.
    o.ok(&ada, "tickets.finish", json!({ "ticket": t, "epoch": 1 }));
    o.ok(&ada, "tickets.reopen", json!({ "ticket": t }));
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
fn what_someone_chose_last_is_first_among_all_they_follow() {
    let o = Org::new();
    let ada = o.add("Ada", "person");
    o.ok(&o.boss, "access.create_team", json!({ "name": "Many", "handle": "many" }));
    let choose = |s: &str, c: &str| {
        o.now.set(o.now.get() + 1);
        o.ok(&ada, "inbox.follow", json!({ "subject": s, "choice": c }))
    };
    // More than one page, so that what is far down is not seen at first.
    let all: Vec<String> = (0..60)
        .map(|n| {
            let t = o.ok(&o.boss, "tickets.create", json!({ "team": "many", "title": format!("Number {n}") }));
            let about = format!("ticket:{}", t["id"].as_str().unwrap());
            choose(&about, "follow");
            about
        })
        .collect();
    let subjects = |page: &serde_json::Value| -> Vec<String> {
        let items = page["items"].as_array().unwrap();
        items.iter().map(|i| i["subject"].as_str().unwrap().to_owned()).collect()
    };
    let first = o.ok(&ada, "inbox.following", json!({}));
    let rest = o.ok(&ada, "inbox.following", json!({ "after": first["next"] }));
    let mut seen = subjects(&first);
    assert_eq!(seen.len(), 50);
    seen.extend(subjects(&rest));
    assert_eq!(seen, all.iter().rev().cloned().collect::<Vec<_>>(), "each once, the latest first");

    // What is chosen anew comes first again, and is still there once.
    choose(&all[0], "mute");
    let first = o.ok(&ada, "inbox.following", json!({ "limit": 200 }));
    assert_eq!(first["items"].as_array().unwrap().len(), 60);
    assert_eq!((&first["items"][0]["subject"], &first["items"][0]["following"]), (&json!(all[0]), &json!("muted")));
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
        let input = json!({ "repo": repo, "branch": branch, "title": branch, "description": "Why.", "unsure": {} });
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
    o.ok(&o.boss, "tickets.reopen", json!({ "ticket": t }));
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

/// What someone has to do, in order: the object, what kind it is, and who waits.
/// Many agents that someone answers for from now on are one thing to know, and not one each.
#[test]
fn what_happened_alike_to_many_counts_once() {
    let o = Org::new();
    let ada = o.add("Ada", "person");
    o.give("team:core", &ada, "write");
    let rows = |n: usize| {
        for i in 0..n {
            let bot = o.add(&format!("Bot {i}"), "agent");
            let to = json!({ "agent": bot.member, "sponsor": { "member": ada.member } });
            o.ok(&o.boss, "access.set_sponsor", to);
        }
        o.sort();
        let of: Vec<Value> = o.part(&ada, "open").iter().map(|i| i["alike_to"].clone()).collect();
        let count = o.ok(&ada, "inbox.count", json!({}));
        (of.iter().filter(|a| a.is_null()).count(), count["open"].clone(), count["rows"].clone())
    };
    assert_eq!(rows(2), (2, json!(2), json!(2)), "two are not many");
    assert_eq!(rows(3), (1, json!(5), json!(1)));
    // What waits is never put with news.
    let t = o.ticket(json!({}));
    o.ok(&o.boss, "tickets.update", json!({ "ticket": t, "assignee": ada.member }));
    assert_eq!(rows(0), (2, json!(6), json!(2)));
}

fn needs(o: &Org, who: &Actor) -> Vec<(String, String, Vec<String>)> {
    o.sort();
    let home = o.ok(who, "home.show", json!({}));
    let text = |v: &Value| v.as_str().unwrap().to_owned();
    let all = home["needs"].as_array().unwrap().iter();
    all.map(|n| (text(&n["about"]), text(&n["kind"]), n["holds_up"].as_array().unwrap().iter().map(text).collect()))
        .collect()
}

#[test]
fn home_puts_whoever_is_held_up_first_and_forgets_what_is_done() {
    let o = Org::new();
    let (repo, main) = o.repo();
    let [ada, bo] = ["Ada", "Bo"].map(|n| o.add(n, "person"));
    let bot = o.add("Scout", "agent");
    for a in [&ada, &bo, &bot] {
        o.give(&format!("repo:{repo}"), a, "write");
        o.give("team:core", a, "write");
    }
    o.ok(&o.boss, "access.create_team", json!({ "name": "Web", "handle": "web" }));
    for m in [&ada, &o.boss] {
        o.ok(&o.boss, "access.add_to_team", json!({ "team": "web", "member": m.member }));
    }
    // An urgent ticket that holds nobody up, one that other work waits for, one that Bo waits for,
    // and one that has to wait itself.
    let mine = |more: Value| {
        let mut input = json!({ "assignee": ada.member });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        o.ticket(input)
    };
    let urgent = mine(json!({ "priority": 0 }));
    let (first, second) = (mine(json!({})), mine(json!({})));
    let then = o.ticket(json!({}));
    let after = o.ticket(json!({ "assignee": bo.member }));
    let blocked = mine(json!({}));
    for (t, on) in [(&then, &first), (&after, &second), (&blocked, &after)] {
        o.ok(&o.boss, "tickets.link", json!({ "ticket": t, "kind": "blocked_by", "other": on }));
    }
    // An agent asks her team for a review.
    let head = o.push(&repo, &bot, "fix", Some(main), &[("a", "2")]);
    let input = json!({ "repo": repo, "branch": "fix", "title": "A fix", "description": "Why.", "unsure": {} });
    let p = o.ok(&bot, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
    o.ok(&bot, "pulls.ask_review", json!({ "pull": p, "who": [{ "team": "web" }] }));

    let ticket = |id: &str, waits: &[&Actor]| {
        (format!("ticket:{id}"), "ticket".to_owned(), waits.iter().map(|a| a.member.clone()).collect::<Vec<_>>())
    };
    let review = (format!("pull:{p}"), "review".to_owned(), vec![bot.member.clone()]);
    let all = [ticket(&second, &[&bo]), review.clone(), ticket(&first, &[]), ticket(&urgent, &[])];
    assert_eq!(needs(&o, &ada), all);
    assert_eq!(needs(&o, &o.boss), [review]);
    assert!(needs(&o, &bo).is_empty(), "his ticket waits for hers");

    // What someone else did is not hers to do any more. What she did lets Bo go on.
    o.ok(&o.boss, "pulls.request_changes", json!({ "pull": p, "head": head, "text": "No." }));
    let epoch = o.ok(&ada, "tickets.claim", json!({ "ticket": second }))["hold"]["epoch"].clone();
    assert_eq!(needs(&o, &ada)[0], ticket(&second, &[&bo]));
    o.ok(&ada, "tickets.finish", json!({ "ticket": second, "epoch": epoch }));
    assert_eq!(needs(&o, &ada), [ticket(&first, &[]), ticket(&urgent, &[])]);
    assert_eq!(needs(&o, &bo), [ticket(&after, &[&ada])]);

    // Whoever answers for the agent sees that it is stuck.
    let agents = o.ok(&o.boss, "home.show", json!({}))["agents"].clone();
    assert_eq!(agents[0]["agent"], bot.member.as_str());
    assert_eq!(
        (&agents[0]["work"][0]["about"], &agents[0]["work"][0]["stuck"]),
        (&json!(format!("pull:{p}")), &json!(true))
    );

    // Without access there is nothing of it to see, or to count (G8).
    o.ok(&o.boss, "access.create_team", json!({ "name": "Den", "handle": "den", "visibility": "private" }));
    o.give("team:den", &ada, "write");
    let secret = mine(json!({ "team": "den" }));
    let before = needs(&o, &ada);
    assert!(before.contains(&ticket(&secret, &[])));
    o.give("team:den", &ada, "none");
    assert_eq!(needs(&o, &ada).len(), before.len() - 1);
    assert!(!needs(&o, &ada).contains(&ticket(&secret, &[])));
}

#[test]
fn whoever_answers_for_many_agents_sees_those_at_work_and_how_many_more_there_are() {
    let o = Org::new();
    let agents: Vec<Actor> = (0..60).map(|i| o.add(&format!("Agent {i}"), "agent")).collect();
    // Whichever way the ids are sorted, one of them comes late.
    let first = agents.iter().min_by_key(|a| a.member.clone()).unwrap();
    let last = agents.iter().max_by_key(|a| a.member.clone()).unwrap();
    for (i, a) in [first, last].into_iter().enumerate() {
        o.give("team:core", a, "write");
        let input = json!({ "team": "core", "title": format!("Task {i}") });
        let ticket = o.ok(&o.boss, "tickets.create", input)["id"].clone();
        o.ok(a, "tickets.claim", json!({ "ticket": ticket }));
    }
    let home = o.ok(&o.boss, "home.show", json!({}));
    let shown = home["agents"].as_array().unwrap();
    assert_eq!((shown.len(), &home["more_agents"]), (50, &json!(10)));
    let busy: Vec<_> = shown.iter().filter(|a| a["work"] != json!([])).map(|a| a["agent"].as_str().unwrap()).collect();
    assert_eq!(busy, [first.member.as_str(), last.member.as_str()]);
    assert_eq!((&shown[0]["agent"], &shown[1]["agent"]), (&json!(first.member), &json!(last.member)));
}

/// NAV-2, FAC-6: what an agent does that works in a program elsewhere, step by step, for whoever may see it.
#[test]
fn everyone_sees_what_an_agent_is_doing_and_whom_it_waits_for() {
    let o = Org::new();
    let (repo, main) = o.repo();
    let [ada, eve] = ["Ada", "Eve"].map(|n| o.add(n, "person"));
    let [bot, idle] = ["Scout", "Idler"].map(|n| o.add(n, "agent"));
    o.ok(&o.boss, "access.create_team", json!({ "name": "Den", "handle": "den", "visibility": "private" }));
    for a in [&ada, &bot] {
        o.give(&format!("repo:{repo}"), a, "write");
        o.give("team:den", a, "write");
    }
    let goal = json!({ "name": "Refunds", "teams": ["den"], "goal": "Nobody waits for a refund." });
    let goal = format!("project:{}", o.ok(&o.boss, "projects.create", goal)["id"].as_str().unwrap());
    let t = o.ticket(json!({ "team": "den", "project": goal.strip_prefix("project:").unwrap() }));
    let of = |who: &Actor| {
        o.sort();
        let all = o.ok(who, "home.agents", json!({}));
        assert_eq!(o.ok(who, "home.agents", json!({ "agent": idle.member }))["agents"], json!([]));
        all
    };
    let work = |who: &Actor| of(who)["agents"][0]["work"][0].clone();
    assert_eq!((&of(&ada)["agents"], &of(&ada)["others"]), (&json!([]), &json!(2)));

    // It takes a ticket. Ada does not answer for it, and sees it all the same.
    o.ok(&bot, "tickets.claim", json!({ "ticket": t, "minutes": 600 }));
    assert_eq!(work(&ada)["goal"], Value::Null, "she cannot see the goal yet");
    o.give(&goal, &ada, "read");
    let w = work(&ada);
    assert_eq!(of(&ada)["agents"][0]["agent"], bot.member.as_str());
    assert_eq!((&w["about"], &w["stuck"], &w["goal"]), (&json!(format!("ticket:{t}")), &json!(false), &json!(goal)));

    // Hours without a sign of life are said, with what it found, and one more note ends that.
    let note =
        json!({ "ticket": t, "epoch": 1, "progress": "Half", "findings": "The bank refuses us.", "next": "Wait" });
    o.ok(&bot, "tickets.note", note.clone());
    let heard = o.now.get();
    o.now.set(heard + 2 * 3_600_000 - 1);
    assert_eq!((&work(&ada)["quiet_since"], &work(&ada)["noted"]), (&Value::Null, &json!("The bank refuses us.")));
    o.now.set(heard + 2 * 3_600_000);
    assert_eq!((&work(&ada)["quiet_since"], &work(&ada)["stuck"]), (&json!(heard), &json!(false)));
    o.ok(&bot, "tickets.note", note);
    assert_eq!(work(&ada)["quiet_since"], Value::Null);

    // A guest of the team sees who works there, and a guest from elsewhere hears of nobody.
    let [gus, fay] = ["Gus", "Fay"].map(|n| o.add(n, "person"));
    for g in [&gus, &fay] {
        o.ok(&o.boss, "access.set_role", json!({ "member": g.member, "role": "guest" }));
    }
    o.give("team:den", &gus, "read");
    assert_eq!((&work(&gus)["about"], &work(&gus)["goal"]), (&json!(format!("ticket:{t}")), &Value::Null));
    assert_eq!((&of(&fay)["agents"], &of(&fay)["others"]), (&json!([]), &json!(0)));
    let settings = o.ok(&gus, "settings.list", json!({}))["groups"].clone();
    assert!(settings.as_array().unwrap().iter().all(|g| g["of"] == "person"), "{settings}");

    // Whoever may see none of it is told of nobody at work (G8).
    let hidden = of(&eve);
    assert_eq!((&hidden["agents"], &hidden["others"]), (&json!([]), &json!(2)), "{hidden}");

    // It asks something about it: still one piece of work, which waits for her.
    let ask = json!({
        "conversation": format!("ticket:{t}"), "question": "In full?", "options": [{ "label": "Yes" }, { "label": "No" }],
        "ask": [ada.member], "about": [format!("ticket:{t}")],
    });
    let d = o.ok(&bot, "decisions.ask", ask)["id"].as_str().unwrap().to_owned();
    let w = work(&ada);
    assert_eq!(of(&ada)["agents"][0]["work"].as_array().unwrap().len(), 1);
    assert_eq!((&w["about"], &w["stuck"]), (&json!(format!("ticket:{t}")), &json!(true)));
    assert_eq!((&w["waits_for"], &w["asked"]), (&json!([ada.member]), &json!(format!("decision:{d}"))));
    assert_eq!(w["noted"], "In full?");
    // What waits for her says what it is for.
    let need = o.ok(&ada, "home.show", json!({}))["needs"][0].clone();
    assert_eq!((&need["kind"], &need["part_of"]), (&json!("decision"), &json!([format!("ticket:{t}"), goal])));
    o.ok(&ada, "decisions.answer", json!({ "decision": d, "option": 0 }));
    assert_eq!((&work(&ada)["stuck"], &work(&ada)["asked"]), (&json!(false), &Value::Null));

    // Its pull request takes the place of the ticket, and waits for whoever has not reviewed it yet.
    o.push(&repo, &bot, "fix", Some(main), &[("a", "2")]);
    let input =
        json!({ "unsure": {}, "repo": repo, "branch": "fix", "title": "A fix", "description": "Why.", "closes": [t] });
    let p = o.ok(&bot, "pulls.create", input)["pull"].clone();
    o.ok(&bot, "pulls.ask_review", json!({ "pull": p["id"], "who": [{ "member": ada.member }] }));
    let all = of(&ada)["agents"][0]["work"].clone();
    assert_eq!(all.as_array().unwrap().len(), 1, "{all}");
    assert_eq!((&all[0]["about"], &all[0]["waits_for"]), (&json!(format!("pull:{}", p["id"])), &json!([ada.member])));
    assert_eq!(all[0]["goal"], json!(goal));
    o.ok(&ada, "pulls.approve", json!({ "pull": p["id"], "head": p["head"] }));
    assert_eq!(work(&ada)["waits_for"], Value::Null);
    // Anyone may see the repository, but not the goal behind the change.
    assert_eq!(work(&eve)["goal"], Value::Null);
}

#[test]
fn what_landed_since_the_last_visit_is_shown_until_the_next() {
    let o = Org::new();
    // Only those who were given access can see it.
    let input = json!({ "name": "closed", "visibility": "private" });
    let repo: String = o.ok(&o.boss, "code.create", input)["id"].as_str().unwrap().into();
    let main = o.push(&repo, &o.boss, "main", None, &[("a", "1")]);
    let [ada, eve] = ["Ada", "Eve"].map(|n| o.add(n, "person"));
    let [hers, other] = ["Scout", "Other"].map(|n| o.add(n, "agent"));
    for a in [&ada, &eve, &hers, &other] {
        o.give(&format!("repo:{repo}"), a, "write");
    }
    o.ok(&o.boss, "access.create_team", json!({ "name": "Web", "handle": "web" }));
    o.ok(&o.boss, "access.add_to_team", json!({ "team": "web", "member": ada.member }));
    o.ok(&o.boss, "access.give", json!({ "place": format!("repo:{repo}"), "to": { "team": "web" }, "level": "write" }));
    o.ok(&o.boss, "access.set_sponsor", json!({ "agent": hers.member, "sponsor": { "team": "web" } }));
    let land = |who: &Actor, name: &str, follower: Option<&Actor>| -> String {
        o.now.set(o.now.get() + 1);
        let head = o.push(&repo, who, name, Some(main), &[("a", "1"), (name, "2")]);
        let input = json!({ "repo": repo, "branch": name, "title": name, "description": "Why.", "unsure": {} });
        let p = o.ok(who, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
        if let Some(f) = follower {
            o.ok(f, "inbox.follow", json!({ "subject": format!("pull:{p}"), "choice": "follow" }));
        }
        o.ok(&o.boss, "pulls.merge", json!({ "pull": p, "head": head }));
        format!("pull:{p}")
    };
    let landed = |who: &Actor| -> Vec<(String, String)> {
        let home = o.ok(who, "home.show", json!({}));
        let all = home["landed"].as_array().unwrap().iter();
        all.map(|l| (l["about"].as_str().unwrap().into(), l["why"].as_str().unwrap().into())).collect()
    };
    let is = |p: &str, why: &str| (p.to_owned(), why.to_owned());

    o.ok(&ada, "home.look", json!({}));
    let own = land(&ada, "own", None);
    let its = land(&hers, "its", None);
    let followed = land(&other, "followed", Some(&ada));
    land(&other, "nothing-to-her", None);
    let all = [is(&followed, "followed"), is(&its, "your_agent"), is(&own, "yours")];
    assert_eq!(landed(&ada), all);
    assert!(landed(&eve).is_empty());

    // It stays for as long as she keeps looking, and is gone when she comes back later.
    o.now.set(o.now.get() + 20 * 60_000);
    o.ok(&ada, "home.look", json!({}));
    assert_eq!(landed(&ada), all);
    // Until then it is her first visit, so nothing is said to have happened since the last one.
    let first = |who: &Actor| o.ok(who, "home.show", json!({}))["first_visit"].clone();
    assert_eq!((first(&ada), first(&eve)), (json!(true), json!(true)));
    let late = land(&ada, "late", None);
    o.now.set(o.now.get() + 40 * 60_000);
    o.ok(&ada, "home.look", json!({}));
    assert_eq!(landed(&ada), [is(&late, "yours")]);
    assert_eq!(first(&ada), json!(false));

    // Nor is it shown to someone who lost access (G8).
    o.ok(&o.boss, "access.give", json!({ "place": format!("repo:{repo}"), "to": { "team": "web" }, "level": "none" }));
    o.give(&format!("repo:{repo}"), &ada, "none");
    assert!(landed(&ada).is_empty());
}

#[test]
fn everything_home_offers_to_do_can_be_done_as_it_says() {
    let o = Org::new();
    let t = o.ticket(json!({ "assignee": o.boss.member }));
    let about = format!("ticket:{t}");
    // Whatever is offered first, one after the other, until nothing is left.
    let mut done = Vec::new();
    while let Some(n) = o.ok(&o.boss, "home.show", json!({}))["needs"].get(0).cloned() {
        assert_eq!(n["about"], about.as_str());
        assert_eq!(o.ok(&o.boss, "home.count", json!({})), json!({ "needs": 1 }));
        let a = &n["actions"][0];
        o.ok(&o.boss, a["op"].as_str().unwrap(), a["input"].clone());
        done.push(a["op"].as_str().unwrap().to_owned());
    }
    assert_eq!(done, ["tickets.claim", "tickets.finish"]);
    assert_eq!(o.ok(&o.boss, "home.count", json!({})), json!({ "needs": 0 }));
}

#[test]
fn a_decision_is_answered_and_a_message_read_from_home() {
    let o = Org::new();
    let [ada, bo] = ["Ada", "Bo"].map(|n| o.add(n, "person"));
    let bot = o.add("Scout", "agent");
    o.ok(&o.boss, "access.create_team", json!({ "name": "Den", "handle": "den", "visibility": "private" }));
    for a in [&ada, &bo, &bot] {
        o.give("team:core", a, "write");
        o.give("team:den", a, "write");
    }
    let shown = |who: &Actor| o.ok(who, "home.show", json!({}))["needs"].as_array().unwrap().clone();
    let t = o.ticket(json!({ "team": "den" }));
    let ask = |ask: &[&Actor], more: Value| {
        let mut input = json!({
            "conversation": format!("ticket:{t}"),
            "question": "Refund them?",
            "options": [{ "label": "Wait" }, { "label": "Refund", "consequence": "Two refunds" }],
            "recommended": 1,
            "ask": ask.iter().map(|a| a.member.clone()).collect::<Vec<_>>(),
        });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        o.ok(&bot, "decisions.ask", input)["id"].as_str().unwrap().to_owned()
    };

    // It names both, the agent waits, and what is recommended comes first.
    let d = ask(&[&ada, &bo], json!({}));
    let n = shown(&ada).remove(0);
    assert_eq!((&n["about"], &n["kind"]), (&json!(format!("decision:{d}")), &json!("decision")));
    assert_eq!((&n["title"], &n["holds_up"]), (&json!("Refund them?"), &json!([bot.member])));
    assert_eq!(n["work"], 1);
    let first = json!({
        "label": "Refund", "op": "decisions.answer", "input": { "decision": d, "option": 1 },
        "then": "Two refunds", "recommended": true,
    });
    assert_eq!((&n["actions"][0], &n["actions"][1]["label"]), (&first, &json!("Wait")));
    assert_eq!(shown(&ada).len(), 1, "the message with the question is not shown as well");
    o.ok(&ada, "decisions.answer", first["input"].clone());
    assert!(shown(&ada).is_empty() && shown(&bo).is_empty(), "the first answer counts for both");

    // One that nobody was named for, was withdrawn or is too late needs nobody.
    ask(&[], json!({}));
    assert!(shown(&ada).is_empty());
    let gone = ask(&[&ada], json!({}));
    assert_eq!(shown(&ada).len(), 1);
    o.ok(&bot, "decisions.withdraw", json!({ "decision": gone }));
    assert!(shown(&ada).is_empty());
    ask(&[&ada], json!({ "deadline": o.now.get() + 1000 }));
    let n = shown(&ada).remove(0);
    assert_eq!((&n["urgent"], &n["due"]), (&json!(true), &json!("1970-01-01")));
    o.now.set(o.now.get() + 1000);
    assert!(shown(&ada).is_empty());

    // Bo writes to her in three places. What is not meant for her in particular is left out.
    let input = json!({ "name": "payments", "purpose": "Charging" });
    let channel = o.ok(&o.boss, "chat.create_channel", input)["id"].as_str().unwrap().to_owned();
    o.ok(&o.boss, "chat.add_members", json!({ "channel": channel, "members": [ada.member, bo.member] }));
    let say = |who: &Actor, at: &str, text: String| {
        o.now.set(o.now.get() + 1);
        o.ok(who, "chat.post", json!({ "conversation": at, "text": text }))["message"].clone()
    };
    let at = format!("channel:{channel}");
    let root = say(&bo, &at, "The bank is slow today.".into());
    assert!(shown(&ada).is_empty());
    say(&bo, &at, format!("@member:{} can you look?", ada.member));
    let reply =
        say(&bo, &format!("thread:{}", root["id"].as_str().unwrap()), format!("@member:{} here too", ada.member));
    say(&bo, &format!("ticket:{t}"), format!("@member:{} and this", ada.member));
    let all = shown(&ada);
    let abouts: Vec<&str> = all.iter().map(|n| n["about"].as_str().unwrap()).collect();
    let thread = format!("message:{}", reply["id"].as_str().unwrap());
    assert_eq!(abouts, [at.as_str(), thread.as_str(), &format!("ticket:{t}")]);
    let n = &all[0];
    assert_eq!((&n["kind"], &n["title"]), (&json!("conversation"), &json!("payments")));
    assert_eq!((&n["what"], &n["holds_up"]), (&json!("You were mentioned here."), &json!([bo.member])));
    assert!(n["said"].as_str().unwrap().ends_with("can you look?"));
    assert_eq!(n["said_by"]["member"], json!(bo.member));
    // It can be answered right there, under what was said, and is settled by that.
    say(&bo, &at, format!("@member:{} and the second thing", ada.member));
    let answer = shown(&ada)[0]["actions"][1].clone();
    assert_eq!(answer["op"], "chat.post");
    say(&ada, answer["input"]["conversation"].as_str().unwrap(), "I will.".into());
    let left = shown(&ada);
    let left = left.iter().find(|n| n["about"] == at).unwrap();
    assert!(left["said"].as_str().unwrap().ends_with("the second thing"));

    // Without access to the ticket there is nothing of it to see, or to count (G8).
    o.give("team:den", &ada, "none");
    assert_eq!(o.ok(&ada, "home.count", json!({})), json!({ "needs": 2 }));
    for left in [1, 0] {
        let a = shown(&ada).remove(0)["actions"][0].clone();
        o.ok(&ada, a["op"].as_str().unwrap(), a["input"].clone());
        assert_eq!(shown(&ada).len(), left);
    }
}

#[test]
fn what_was_said_and_asked_is_in_the_inbox_until_it_is_read_or_decided() {
    let o = Org::new();
    let ada = o.add("Ada", "person");
    let new = json!({ "name": "payments", "purpose": "Charging", "members": [ada.member] });
    let channel = format!("channel:{}", o.ok(&o.boss, "chat.create_channel", new)["id"].as_str().unwrap());
    let say = |at: &str, text: String| {
        o.now.set(o.now.get() + 1);
        let m = o.ok(&o.boss, "chat.post", json!({ "conversation": at, "text": text }))["message"]["id"].clone();
        m.as_str().unwrap().to_owned()
    };
    let to_ada = |text: &str| format!("@member:{} {text}", ada.member);
    const HERE: &str = "You were mentioned here.";

    // What everyone can read is no news. What is said to her is one item, however often.
    let root = say(&channel, "The bank is slow.".into());
    assert!(o.inbox(&ada).is_empty());
    let first = say(&channel, to_ada("one"));
    let second = say(&channel, to_ada("two"));
    assert_eq!(o.inbox(&ada), [is(&channel, &[HERE])]);
    let item = o.part(&ada, "open").remove(0);
    assert_eq!((&item["title"], &item["notifications"][0]["times"]), (&json!("payments"), &json!(2)));
    // It leaves with the last of them, whether that was read or deleted.
    o.ok(&o.boss, "chat.delete", json!({ "message": second }));
    assert_eq!(o.inbox(&ada).len(), 1);
    o.ok(&o.boss, "chat.delete", json!({ "message": first }));
    assert!(o.inbox(&ada).is_empty());
    let thread = format!("thread:{root}");
    say(&thread, to_ada("three"));
    assert_eq!(o.inbox(&ada), [is(&format!("message:{root}"), &[HERE])]);
    o.ok(&ada, "chat.mark_read", json!({ "conversation": thread }));
    assert!(o.inbox(&ada).is_empty());

    // Whoever is asked hears of it once, and whoever asked hears the answer.
    let ask = json!({
        "conversation": channel, "question": "Refund them?", "ask": [ada.member],
        "options": [{ "label": "Yes" }, { "label": "No" }],
    });
    let d = o.ok(&o.boss, "decisions.ask", ask.clone())["id"].as_str().unwrap().to_owned();
    let about = format!("decision:{d}");
    assert_eq!(o.inbox(&ada), [is(&about, &["You were asked to decide this."])]);
    assert_eq!(o.part(&ada, "open")[0]["title"], "Refund them?");
    o.ok(&ada, "decisions.answer", json!({ "decision": d, "option": 0 }));
    assert!(o.inbox(&ada).is_empty());
    assert_eq!(o.inbox(&o.boss), [is(&about, &["Your question was answered."])]);
    let gone = o.ok(&o.boss, "decisions.ask", ask)["id"].clone();
    assert_eq!(o.inbox(&ada).len(), 1);
    o.ok(&o.boss, "decisions.withdraw", json!({ "decision": gone }));
    assert!(o.inbox(&ada).is_empty());
}

/// Each part of a trace: which it is, the object, and how it stands.
fn trace(o: &Org, who: &Actor, of: &str) -> Vec<(String, String, String)> {
    let all = o.ok(who, "trace.show", json!({ "of": of }))["items"].clone();
    let text = |v: &Value| v.as_str().unwrap().to_owned();
    all.as_array().unwrap().iter().map(|i| (text(&i["stage"]), text(&i["about"]), text(&i["what"]))).collect()
}

#[test]
fn a_trace_leads_from_who_asked_to_the_merge_and_back_and_to_nothing_else() {
    let o = Org::new();
    let (repo, main) = o.repo();
    let ada = o.add("Ada", "person");
    o.give(&format!("repo:{repo}"), &ada, "write");
    o.ok(&o.boss, "access.create_team", json!({ "name": "Den", "handle": "den", "visibility": "private" }));
    let epic = o.ticket(json!({ "team": "den", "title": "Epic" }));
    let part = |title: &str| {
        let t = o.ticket(json!({ "team": "den", "title": title }));
        o.ok(&o.boss, "tickets.link", json!({ "ticket": t, "kind": "child_of", "other": epic }));
        t
    };
    let (one, two) = (part("One"), part("Two"));
    let open = |branch: &str, closes: &str, file: &str| {
        let head = o.push(&repo, &o.boss, branch, Some(main), &[("a", "1"), (file, "2")]);
        let input =
            json!({ "repo": repo, "branch": branch, "title": branch, "description": "Why.", "closes": [closes] });
        let p = o.ok(&o.boss, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
        (p, head)
    };
    let ((first, head), (second, _)) = (open("fix", &one, "b"), open("more", &two, "c"));
    o.ok(&o.boss, "pulls.merge", json!({ "pull": first, "head": head }));

    let is = |stage: &str, about: String, what: &str| (stage.to_owned(), about, what.to_owned());
    let (p, q) = (format!("pull:{first}"), format!("pull:{second}"));
    let ticket = |id: &str| format!("ticket:{id}");
    let whole = [
        is("request", ticket(&epic), "Asked for"),
        is("ticket", ticket(&epic), "Not started"),
        is("ticket", ticket(&one), "Done"),
        is("pull_request", p.clone(), "Merged"),
        is("merge", p.clone(), "Merged"),
    ];
    // From either end of it, and without the other half of the epic.
    let same = |of: &str| {
        let mut all = trace(&o, &o.boss, of);
        all.sort_by_key(|(stage, about, _)| (stage != "request", stage != "ticket", *about != ticket(&epic)));
        all
    };
    assert_eq!(same(&p), whole);
    assert_eq!(same(&ticket(&one)), whole);
    // From the epic, everything that came of it.
    let all = trace(&o, &o.boss, &ticket(&epic));
    assert!([&p, &q].iter().all(|p| all.iter().any(|(_, about, _)| about == *p)), "{all:?}");

    // Whoever cannot read the tickets sees the pull request alone, and cannot tell that there are any (G8).
    assert_eq!(trace(&o, &ada, &p), whole[3..]);
    let (hidden, nothing) =
        [ticket(&one), ticket("nope")].map(|of| o.at(&ada, "trace.show", json!({ "of": of })).unwrap_err()).into();
    assert_eq!(hidden.message, nothing.message);
}

/// Someone who writes for an hour is news once. Whoever wrote a comment is told of answers to it,
/// and of nothing they did themselves.
#[test]
fn a_document_tells_of_comments_and_of_changes_without_telling_every_keystroke() {
    let o = Org::new();
    let [ana, bo, cy] = ["Ana", "Bo", "Cy"].map(|n| o.add(n, "person"));
    for who in [&ana, &bo, &cy] {
        o.give("team:core", who, "write");
    }
    let made = o.ok(&ana, "documents.create", json!({ "team": "core", "title": "How we ship", "text": "Often." }));
    let id = made["id"].as_str().unwrap();
    let about = format!("document:{id}");
    o.ok(&cy, "inbox.follow", json!({ "subject": about, "choice": "follow" }));

    let write = |who: &Actor, n: u64| {
        o.ok(who, "documents.edit", json!({ "document": id, "append": n.to_string() }));
        o.now.set(o.now.get() + 10_000);
    };
    (0..5).for_each(|n| write(&bo, n));
    let news = |n: u64| {
        let all = o.part(&cy, "open");
        let line =
            all[0]["notifications"].as_array().unwrap().iter().find(|l| l["what"] == "Someone wrote in this document.");
        assert_eq!(line.map_or(0, |l| l["times"].as_u64().unwrap()), n);
    };
    news(1);
    o.now.set(o.now.get() + 3_600_000);
    write(&bo, 5);
    news(2);

    let c = o.ok(&bo, "documents.comment", json!({ "document": id, "text": "How often?" }));
    let told = |who: &Actor| o.inbox(who).into_iter().find(|(a, _)| *a == about).map_or(vec![], |(_, said)| said);
    assert_eq!(told(&ana), ["Someone commented on your document.", "Someone wrote in this document."]);
    assert!(told(&bo).is_empty());
    assert_eq!(told(&cy)[0], "Someone commented on this document.");
    o.ok(&ana, "documents.reply", json!({ "comment": c["id"], "text": "Daily." }));
    assert_eq!(told(&bo), ["Someone answered a comment you took part in."]);
    assert_eq!(told(&ana), ["Someone commented on your document.", "Someone wrote in this document."]);
}

/// What a person wrote looks the same after an agent changed it, so whoever wrote it or stands for
/// it is told, once for an hour of work.
#[test]
fn a_person_hears_when_an_agent_changes_what_they_wrote_or_said_is_right() {
    let o = Org::new();
    let [ana, bo, helper] = [("Ana", "person"), ("Bo", "person"), ("Helper", "agent")].map(|(n, k)| o.add(n, k));
    for who in [&ana, &bo, &helper] {
        o.give("team:core", who, "write");
    }
    let made = o.ok(&ana, "documents.create", json!({ "team": "core", "title": "Refunds", "text": "A week." }));
    let id = made["id"].as_str().unwrap();
    let about = format!("document:{id}");
    let told = |who: &Actor| o.inbox(who).into_iter().find(|(a, _)| *a == about).map_or(vec![], |(_, said)| said);
    let write = |who: &Actor, text: &str| {
        o.ok(who, "documents.edit", json!({ "document": id, "append": text }));
        o.now.set(o.now.get() + 10_000);
    };
    // A person who writes in it is ordinary news. What agents do is otherwise only in the daily mail.
    write(&bo, "Ask Tom.");
    assert_eq!(told(&ana), ["Someone wrote in this document."]);
    o.ok(&bo, "documents.check", json!({ "document": id, "version": 1, "right": true }));
    write(&helper, "Or a day.");
    write(&helper, "Or two.");
    assert_eq!(told(&ana), ["An agent changed this document of yours.", "Someone wrote in this document."]);
    assert_eq!(told(&bo), ["An agent changed this document after you said that it is right."]);
    assert!(told(&helper).is_empty());
}

/// What an agent is asked to settle about a pull request waits in its inbox until it pushed, or
/// until it does not have to any more. Whoever asked hears that it pushed.
#[test]
fn what_an_agent_is_asked_to_settle_waits_in_its_inbox_until_it_pushed() {
    let o = Org::new();
    let (repo, main) = o.repo();
    let (ada, bot) = (o.add("Ada", "person"), o.add("Bot", "agent"));
    for a in [&ada, &bot] {
        o.give(&format!("repo:{repo}"), a, "write");
    }
    let head = o.push(&repo, &ada, "fix", Some(main), &[("a", "2")]);
    let input = json!({ "repo": repo, "branch": "fix", "title": "A fix", "description": "Why." });
    let p = o.ok(&ada, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
    let about = format!("pull:{p}");
    let ask = |what: Value| {
        o.ok(&ada, "pulls.hand_over", json!({ "pull": p, "to": bot.member, "about": what }))["id"].clone()
    };
    let asked = "You were asked to settle something about this pull request.";
    let waits = |who: &Actor| {
        let open = o.part(who, "open");
        let lines = open.iter().find(|i| i["about"] == about.as_str()).map(|i| i["notifications"].clone());
        let is_asked = |l: &&Value| l["what"] == asked && l["waits"] == true;
        lines.map_or(0, |l| l.as_array().unwrap().iter().filter(is_asked).count())
    };

    let first = ask(json!("conflicts"));
    assert_eq!(waits(&bot), 1);
    o.ok(&ada, "pulls.take_back", json!({ "pull": p, "request": first }));
    assert_eq!(waits(&bot), 0, "it does not have to any more");

    ask(json!("everything"));
    assert_eq!(waits(&bot), 1);
    let onto = Pushing { repo: &repo, branch: "fix", from: Some(head), parents: &[head], files: &[("a", "3")] };
    world::push(&o.engine, &o.files, "r", &bot, &onto, o.now.get()).unwrap();
    assert_eq!(waits(&bot), 0, "it pushed");
    let said = o.inbox(&ada).into_iter().find(|(a, _)| *a == about).map_or(vec![], |(_, said)| said);
    assert!(said.iter().any(|s| s == "The agent you asked pushed new commits."), "{said:?}");
}

#[test]
fn a_trace_begins_where_it_was_asked_for_and_goes_on_to_evidence_and_release() {
    let o = Org::new();
    let (repo, main) = o.repo();
    let [ada, eve] = ["Ada", "Eve"].map(|n| o.add(n, "person"));
    for a in [&ada, &eve] {
        o.give(&format!("repo:{repo}"), a, "read");
        o.give("team:core", a, "read");
    }
    let new = json!({ "name": "harbour", "private": true, "members": [ada.member] });
    let channel = o.ok(&o.boss, "chat.create_channel", new)["id"].as_str().unwrap().to_owned();
    let post = json!({ "conversation": format!("channel:{channel}"), "text": "The gate is too slow." });
    let said = o.ok(&o.boss, "chat.post", post)["message"]["id"].clone();
    let made = o.ok(&o.boss, "chat.make_ticket", json!({ "message": said, "team": "core", "title": "Speed up" }));
    let t = made["became"][0].as_str().unwrap().to_owned();
    let head = o.push(&repo, &o.boss, "fast", Some(main), &[("a", "2")]);
    let closes = [t.strip_prefix("ticket:").unwrap()];
    let new = json!({ "repo": repo, "branch": "fast", "title": "Faster", "description": "Why.", "closes": closes });
    let p = o.ok(&o.boss, "pulls.create", new)["pull"]["id"].as_u64().unwrap();
    // A tool says that one of two things fails, and then that both hold.
    let send = |output: &str| {
        o.now.set(o.now.get() + 1);
        let base64 = base64::engine::general_purpose::STANDARD.encode(output);
        let f = o.ok(&o.boss, "files.put", json!({ "name": "output", "base64": base64 }))["id"].clone();
        let input = json!({ "repo": repo, "commit": head.to_string(), "format": "junit", "files": [f] });
        o.ok(&o.boss, "evidence.submit", input)["id"].as_str().unwrap().to_owned()
    };
    let suite = |second: &str| {
        format!(
            r#"<testsuite name="gate"><testcase name="opens"/><testcase name="shuts">{second}</testcase></testsuite>"#
        )
    };
    let stages = |who: &Actor, of: &str| -> Vec<(String, String, String)> {
        trace(&o, who, of).into_iter().filter(|(s, ..)| s != "ticket" && s != "pull_request").collect()
    };
    let is = |stage: &str, about: String, what: &str| (stage.to_owned(), about, what.to_owned());
    let asked = is("request", format!("message:{}", said.as_str().unwrap()), "Asked for in Talk");
    let bad = send(&suite(r#"<failure message="stuck"/>"#));
    assert_eq!(stages(&ada, &t), [asked.clone(), is("evidence", format!("evidence:{bad}.1"), "Failed")]);
    let good = send(&suite(""));
    o.ok(&o.boss, "pulls.merge", json!({ "pull": p, "head": head }));
    let draft = json!({ "repo": repo, "tag": "v1", "title": "First", "at": "main", "draft": true });
    let r = o.ok(&o.boss, "code.create_release", draft)["id"].as_str().unwrap().to_owned();
    let release = format!("release:{repo}/{r}");

    let mut whole =
        vec![asked, is("evidence", format!("evidence:{good}.0"), "Passed"), is("merge", format!("pull:{p}"), "Merged")];
    // What a release brings is decided when it is published. Until then, only those who can write
    // know of it (G8).
    assert_eq!(stages(&o.boss, &t), whole);
    assert_eq!(stages(&o.boss, &release), [is("release", release.clone(), "Draft")]);
    assert!(o.at(&ada, "trace.show", json!({ "of": release })).is_err());
    let publish = json!({ "repo": repo, "release": r, "tag": "v1", "title": "First", "publish": true });
    o.ok(&o.boss, "code.edit_release", publish);
    whole.push(is("release", release.clone(), "Released"));
    // The same from either end. For someone who is not in the channel, it begins with the ticket.
    assert_eq!(stages(&ada, &t), whole);
    assert_eq!(stages(&ada, &release), whole);
    whole[0] = is("request", t.clone(), "Asked for");
    assert_eq!(stages(&eve, &t), whole);
}

/// Before the inbox followed the log like every area, it kept its own position. An organization
/// from then is told of nothing again, and of everything new.
#[test]
fn an_inbox_from_before_it_was_a_follower_hears_nothing_twice() {
    let o = Org::new();
    let ada = o.add("Ada", "person");
    o.give("team:core", &ada, "write");
    let assign = |title: &str| {
        let new = json!({ "team": "core", "title": title, "assignee": ada.member });
        world::ask(&o.engine, "r", &o.boss, "tickets.create", new, None, o.now.get()).unwrap().seq
    };
    let seq = assign("Told of long ago");
    let sorted = move |tx: &mut Tx| tx.put(&inbox::model::Sorted { seq }).map(|()| Value::Null);
    o.engine.system("r", "test.upgrade", o.now.get(), sorted).unwrap();
    assign("New");
    let titles: Vec<_> = o.part(&ada, "open").iter().map(|i| i["title"].clone()).collect();
    assert_eq!(titles, [json!("New")]);
}

/// Whoever can approve a deployment is asked in the inbox and on Now, until someone answers, and
/// what brought a pull request to where it runs is the end of its trace.
#[test]
fn a_deployment_asks_whoever_can_approve_it_and_is_where_a_trace_ends() {
    let o = Org::new();
    let (repo, main) = o.repo();
    o.ok(&o.boss, "code.set_visibility", json!({ "repo": repo, "visibility": "private", "confirm": "app" }));
    let place = format!("repo:{repo}");
    let [eve, bo, cy] = ["Eve", "Bo", "Cy"].map(|n| o.add(n, "person"));
    for (a, level) in [(&eve, "manage"), (&bo, "write")] {
        o.give(&place, a, level);
    }
    o.ok(&o.boss, "targets.set", json!({ "place": place, "name": "production", "policy": { "approvals": 1 } }));
    let hash = kernel::log::sha256_hex(b"key");
    let machine = o.ok(&o.boss, "machines.add", json!({ "place": "org", "name": "M", "hash": hash }))["id"].clone();
    let text = format!(
        "name = 'Release'\non = [{{ by_hand = true }}]\nmay = {{ deploy = ['production'], write = ['{place}'] }}\n\
         [[steps]]\nid = 'ship'\nrun = './ship'\ndeploy = {{ to = 'production' }}\n"
    );
    let w = o.ok(&o.boss, "workflows.save", json!({ "place": place, "text": text }))["id"].clone();
    o.ok(&o.boss, "workflows.turn_on", json!({ "workflow": w }));
    let settle = || {
        for _ in 0..20 {
            for kind in o.engine.registry().timers.keys().filter(|k| k.starts_with("workflows.")) {
                while o.engine.ring("r", kind, o.now.get()).unwrap() {}
            }
        }
    };
    let deploy = |commit: Oid| {
        o.now.set(o.now.get() + 1000);
        let contents = json!({ "repo": repo, "commit": commit.to_string() });
        o.ok(&o.boss, "workflows.start", json!({ "workflow": w, "contents": contents }));
        settle();
        let all = o.ok(&o.boss, "deployments.list", json!({ "place": place, "target": "production" }));
        format!("deployment:{}", all["items"][0]["id"].as_str().unwrap())
    };
    let answer = |who: &Actor, d: &str, commit: Oid, yes: bool| {
        let id = d.strip_prefix("deployment:").unwrap();
        let input = json!({ "deployment": id, "commit": commit.to_string(), "approve": yes });
        o.ok(who, "deployments.approve", input);
        settle();
    };
    let needs = |who: &Actor| -> Vec<Value> {
        o.ok(who, "home.show", json!({}))["needs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n["kind"] == "decision")
            .cloned()
            .collect()
    };

    let head = o.push(&repo, &o.boss, "fast", Some(main), &[("a", "2")]);
    let new = json!({ "repo": repo, "branch": "fast", "title": "Faster", "description": "Why." });
    let p = o.ok(&o.boss, "pulls.create", new)["pull"]["id"].as_u64().unwrap();
    o.ok(&o.boss, "pulls.merge", json!({ "pull": p, "head": head }));
    let pull = format!("pull:{p}");
    let repo_now = o.ok(&o.boss, "code.branches", json!({ "repo": repo }));
    let landed = repo_now["items"].as_array().unwrap().iter().find(|b| b["name"] == "main").unwrap()["commit"].clone();
    let landed: Oid = serde_json::from_value(landed).unwrap();

    let ends = |who: &Actor, of: &str| -> Vec<(String, String)> {
        let all = trace(&o, who, of).into_iter().filter(|(s, ..)| s == "deployment" || s == "pull_request");
        all.map(|(_, about, what)| (about, what)).collect()
    };
    let is = |about: &str, what: &str| (about.to_owned(), what.to_owned());
    // The version from before does not have it.
    let old = deploy(main);
    assert_eq!(ends(&o.boss, &pull), [is(&pull, "Merged")]);

    // Eve can approve it. Bo cannot, the boss asked for it, and Cy does not know of it.
    let asked = "This deployment waits for someone to approve it.";
    assert_eq!(o.inbox(&eve), [(old.clone(), vec![asked.to_owned()])]);
    let first = needs(&eve).remove(0);
    assert_eq!((&first["about"], &first["holds_up"]), (&json!(old), &json!([o.boss.member])));
    assert!([&o.boss, &bo, &cy].iter().all(|who| o.inbox(who).is_empty() && needs(who).is_empty()));
    // It is still there when it is a while since she confirmed that it is her. She does so to answer.
    let later = Actor { in_person: false, ..eve.clone() };
    assert_eq!(needs(&later), needs(&eve));
    let id = old.strip_prefix("deployment:").unwrap();
    assert_eq!(o.ok(&later, "deployments.get", json!({ "deployment": id }))["can_approve"], true);
    let early = o.at(&later, first["actions"][0]["op"].as_str().unwrap(), first["actions"][0]["input"].clone());
    assert!(format!("{early:?}").contains("NeedsPerson"));
    // An agent is never offered it.
    let agent = o.add("Ada", "agent");
    o.give(&place, &agent, "manage");
    assert_eq!(o.ok(&agent, "deployments.get", json!({ "deployment": id }))["can_approve"], false);
    assert!(needs(&agent).is_empty());
    // Refusing it is one press, and then whoever started it hears of it.
    let refuse = &first["actions"][1];
    assert_eq!(refuse["label"], "Refuse");
    o.ok(&eve, refuse["op"].as_str().unwrap(), refuse["input"].clone());
    settle();
    assert!(o.inbox(&eve).is_empty() && needs(&eve).is_empty());
    let said = o.inbox(&o.boss).into_iter().find(|(a, _)| *a == old).unwrap().1;
    assert_eq!(said, ["The deployment you started was refused."]);

    let d = deploy(landed);
    assert_eq!(needs(&eve)[0]["said"], "Faster");
    assert_eq!(ends(&bo, &pull), [is(&pull, "Merged"), is(&d, "Waiting for approval")]);
    answer(&eve, &d, landed, true);
    let work = o.ok(&Actor::nobody("api"), "machines.take", json!({ "machine": machine, "key": "key", "doing": [] }));
    let done =
        json!({ "machine": machine, "key": "key", "attempt": work["work"]["attempt"], "ok": true, "by_command": true });
    o.ok(&Actor::nobody("api"), "machines.finish", done);
    settle();
    let whole = [is(&pull, "Merged"), is(&d, "Live")];
    assert_eq!(ends(&bo, &pull), whole);
    // The same from where it runs. A later one that has it as well changes nothing.
    assert_eq!(ends(&bo, &d), whole);
    deploy(landed);
    assert_eq!(ends(&bo, &pull), whole);
    assert!(o.at(&cy, "trace.show", json!({ "of": d })).is_err());
    let found = |who: &Actor| {
        while find::follow::work(&o.engine, "r", o.now.get()).unwrap() {}
        o.ok(who, "search.find", json!({ "text": "production", "kinds": ["deployment"] }))["items"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!((found(&bo), found(&cy)), (3, 0));
}

#[test]
fn a_proposed_rule_waits_for_whoever_manages_the_place_and_its_proposer_hears_what_came_of_it() {
    let o = Org::new();
    let (repo, _) = o.repo();
    let (bot, ada) = (o.add("Bot", "agent"), o.add("Ada", "person"));
    for m in [&bot, &ada] {
        o.give(&format!("repo:{repo}"), m, "write");
    }
    let input = json!({ "repo": repo, "rule": { "pattern": "main", "approvals": 1 } });
    let p = json!({ "op": "code.set_rule", "input": input, "reason": "Two mistakes got in" });
    let p = o.ok(&bot, "rules.propose", p);
    let about = format!("rule_proposal:{}", p["id"].as_str().unwrap());
    let about = is(&about, &["This rule was proposed. It counts only if a person agrees."]);
    assert_eq!((o.inbox(&o.boss), o.inbox(&ada)), (vec![about.clone()], vec![]));

    // On Now it says what it asks for and why, and agreeing there puts it in force.
    let shown = |who: &Actor| {
        let home = o.ok(who, "home.show", json!({}))["needs"].as_array().unwrap().clone();
        home.into_iter().filter(|n| n["about"].as_str().unwrap().starts_with("rule")).collect::<Vec<_>>()
    };
    assert!(shown(&ada).is_empty());
    let need = shown(&o.boss)[0].clone();
    assert_eq!((&need["about"], &need["holds_up"]), (&json!(about.0), &json!([bot.member])));
    let said = need["said"].as_str().unwrap();
    assert!(said.contains("One approval is needed.") && said.contains("Two mistakes got in"), "{said}");
    let agree = &need["actions"][0];
    o.ok(&o.boss, agree["op"].as_str().unwrap(), agree["input"].clone());
    assert_eq!((shown(&o.boss), o.inbox(&o.boss)), (vec![], vec![]));
    let heard = is(&about.0, &["A person agreed to the rule that you proposed. It counts now."]);
    assert_eq!(o.inbox(&bot), vec![heard]);

    // Whoever it stops asks about it, and hears the answer.
    let rule = o.ok(&o.boss, "rules.list", json!({}))["rules"][0]["id"].as_str().unwrap().to_owned();
    let rule = if rule.contains(':') { rule } else { format!("branch_rule:{rule}") };
    let r = o.ok(&ada, "rules.question", json!({ "rule": rule, "text": "For documentation too?" }));
    assert_eq!(o.inbox(&o.boss)[0].1, ["Someone asked about this rule."]);
    let answer = json!({ "rule": rule, "question": r["questions"][0]["id"], "text": "Yes." });
    o.ok(&o.boss, "rules.answer", answer);
    assert_eq!(
        (o.inbox(&o.boss), &o.inbox(&ada)[0].1[0]),
        (vec![], &"Your question about this rule was answered.".to_owned())
    );
}

/// What failed in production is above everything else for whoever manages the place, however long the
/// rest has waited, until someone settled it.
#[test]
fn a_failure_in_production_comes_first_until_someone_settles_it() {
    let o = Org::new();
    let (repo, main) = o.repo();
    let place = format!("repo:{repo}");
    let [eve, bo] = ["Eve", "Bo"].map(|n| o.add(n, "person"));
    for (a, level) in [(&eve, "manage"), (&bo, "write")] {
        o.give(&place, a, level);
    }
    o.give("team:core", &eve, "read");
    o.give("team:core", &bo, "write");
    let ticket = o.ticket(json!({}));
    let ask = json!({ "conversation": format!("ticket:{ticket}"), "question": "Which one?", "ask": [eve.member], "options": [
        { "label": "This", "consequence": "" }, { "label": "That", "consequence": "" } ] });
    o.ok(&bo, "decisions.ask", ask);
    let hash = kernel::log::sha256_hex(b"key");
    let machine = o.ok(&o.boss, "machines.add", json!({ "place": "org", "name": "M", "hash": hash }))["id"].clone();
    let settle = || {
        for _ in 0..20 {
            for kind in o.engine.registry().timers.keys().filter(|k| k.starts_with("workflows.")) {
                while o.engine.ring("r", kind, o.now.get()).unwrap() {}
            }
        }
    };
    let flow = |to: &str, then: &str| {
        o.ok(&o.boss, "targets.set", json!({ "place": place, "name": to }));
        let text = format!(
            "name = 'Release {to} {then}'\non = [{{ by_hand = true }}]\nmay = {{ deploy = ['{to}'], write = ['{place}'] }}\n\
             [[steps]]\nid = 'ship'\nrun = './ship'\ndeploy = {{ to = '{to}', if_unhealthy = '{then}' }}\n"
        );
        let w = o.ok(&o.boss, "workflows.save", json!({ "place": place, "text": text }))["id"].clone();
        o.ok(&o.boss, "workflows.turn_on", json!({ "workflow": w }));
        w
    };
    let start = |w: &Value| {
        o.now.set(o.now.get() + 1000);
        let contents = json!({ "repo": repo, "commit": main.to_string() });
        o.ok(&o.boss, "workflows.start", json!({ "workflow": w, "contents": contents }));
        settle();
    };
    // The machine does the next part, and says how it went.
    let part = |ok: bool| {
        let work =
            o.ok(&Actor::nobody("api"), "machines.take", json!({ "machine": machine, "key": "key", "doing": [] }));
        let attempt = &work["work"]["attempt"];
        let done = json!({ "machine": machine, "key": "key", "attempt": attempt, "ok": ok, "by_command": true });
        o.ok(&Actor::nobody("api"), "machines.finish", done);
        settle();
    };
    let needs = |who: &Actor| o.ok(who, "home.show", json!({}))["needs"].as_array().unwrap().clone();
    let kinds = |who: &Actor| needs(who).iter().map(|n| n["kind"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    let does = |label: &str| {
        let need = needs(&eve).remove(0);
        let action = need["actions"].as_array().unwrap().iter().find(|a| a["label"] == label).unwrap().clone();
        o.ok(&eve, action["op"].as_str().unwrap(), action["input"].clone());
        settle();
    };
    let (back, pause) = (flow("production", "roll_back"), flow("production", "pause"));

    // The first one fails, and there is nothing to go back to.
    start(&back);
    assert_eq!(kinds(&eve), ["decision"]);
    part(false);
    assert_eq!(kinds(&eve), ["failure", "decision"]);
    let need = needs(&eve).remove(0);
    assert_eq!(need["what"], "This deployment failed, and it is not certain what runs there now.");
    assert!(
        need["said"].as_str().unwrap().contains("could not be rolled out") && need["actions"] == json!([]),
        "{need}"
    );
    assert!(kinds(&bo).is_empty(), "he can do nothing about it");

    // The next one is on its way, fails and stays. Tried again, it is live.
    start(&pause);
    assert_eq!(kinds(&eve), ["decision"]);
    part(false);
    assert_eq!(kinds(&eve), ["failure", "decision"]);
    assert_eq!(needs(&eve)[0]["actions"].as_array().unwrap().len(), 1);
    does("Try it again");
    assert_eq!(kinds(&eve), ["decision"]);
    part(true);
    assert_eq!(kinds(&eve), ["decision"]);

    // Now there is a version to go back to.
    start(&pause);
    part(false);
    does("Go back to the version before");
    part(true);
    assert_eq!(kinds(&eve), ["decision"]);

    // Elsewhere it is not the first thing anyone has to know, unless the target says so.
    start(&flow("staging", "pause"));
    part(false);
    assert_eq!(kinds(&eve), ["decision"]);
    o.ok(&o.boss, "targets.set", json!({ "place": place, "name": "staging", "policy": { "production": true } }));
    assert_eq!(kinds(&eve), ["failure", "decision"]);
}

/// A change of an agent waits for a person, and nobody was asked. Whoever answers for the agent sees it.
#[test]
fn a_change_that_waits_for_a_person_whom_nobody_asked_is_not_lost() {
    let o = Org::new();
    let (repo, main) = o.repo();
    let (ada, bot) = (o.add("Ada", "person"), o.add("Bot", "agent"));
    for a in [&ada, &bot] {
        o.give(&format!("repo:{repo}"), a, "write");
    }
    let pull = |branch: &str| {
        o.push(&repo, &bot, branch, Some(main), &[(branch, "2")]);
        let input = json!({ "repo": repo, "branch": branch, "title": branch, "description": "Why.", "unsure": {} });
        o.ok(&bot, "pulls.create", input)["pull"]["id"].as_u64().unwrap()
    };
    let what = |who: &Actor, p: u64| {
        let all = o.ok(who, "home.show", json!({}))["needs"].as_array().unwrap().clone();
        let one = all.into_iter().find(|n| n["about"] == json!(format!("pull:{p}")));
        one.map(|n| n["what"].as_str().unwrap().to_owned()).unwrap_or_default()
    };
    // The list of what waits has the same, and how it is let go.
    let waits = |who: &Actor| {
        let all = o.ok(who, "pulls.list", json!({ "waiting": true }))["items"].as_array().unwrap().clone();
        all.iter().map(|x| (x["pull"]["id"].as_u64().unwrap(), x["merges"].clone())).collect::<Vec<_>>()
    };
    let free = pull("free");
    assert_eq!(waits(&o.boss), []);
    assert!(!what(&o.boss, free).contains("Nothing is missing"), "its agent goes on with it");
    // An hour later nobody has merged it, and nothing says that anybody will.
    o.now.set(o.now.get() + 3_600_000);
    let free_now = what(&o.boss, free);
    assert!(
        free_now.starts_with("No rule holds it back") && free_now.ends_with("It merges once a person merges it."),
        "{free_now}"
    );
    assert_eq!(what(&ada, free), "", "she does not answer for the agent");
    assert_eq!((waits(&o.boss), waits(&ada)), (vec![(free, json!("at_once"))], vec![]));
    let two = json!({ "repo": repo, "rule": { "pattern": "main", "approvals": 1 }, "reason": "Two look." });
    let two = o.ok(&o.boss, "code.set_rule", two)["id"].clone();
    let held = pull("held");
    assert!(what(&o.boss, held).contains("nobody was asked"));
    assert_eq!(what(&ada, held), "", "it is not hers to find someone");
    // Now the rule asks for somebody's approval, so neither can just be merged.
    assert_eq!(waits(&o.boss), [(free, Value::Null), (held, Value::Null)]);
    o.ok(&bot, "pulls.ask_review", json!({ "pull": held, "who": [{ "member": ada.member }] }));
    assert_eq!(what(&ada, held), "You were asked to review this pull request.");
    assert!(!what(&o.boss, held).contains("nobody was asked"));
    assert_eq!((waits(&o.boss), waits(&ada)), (vec![(free, Value::Null)], vec![(held, Value::Null)]));

    // The approval of an agent does not count here, so asking one asks nobody.
    let look = o.add("Look", "agent");
    o.give(&format!("repo:{repo}"), &look, "write");
    let alike = pull("alike");
    o.ok(&bot, "pulls.ask_review", json!({ "pull": alike, "who": [{ "member": look.member }] }));
    assert!(what(&o.boss, alike).contains("nobody was asked"));
    // Where it counts, the agent is waited for, and not for ever.
    let rule = json!({ "pattern": "main", "approvals": 1, "review": { "agents": "always", "same_sponsor": true } });
    o.ok(&o.boss, "code.set_rule", json!({ "repo": repo, "id": two, "rule": rule, "reason": "Agents review here." }));
    assert!(!what(&o.boss, alike).contains("asked to") && !what(&o.boss, alike).contains("nobody was asked"));
    o.now.set(o.now.get() + rules::plan::SILENT);
    assert!(what(&o.boss, alike).starts_with("An agent was asked hours ago"));
    assert!(waits(&o.boss).contains(&(alike, Value::Null)));
    // However many they leave, that is one line.
    o.ok(&bot, "pulls.ask_review", json!({ "pull": held, "take_back": true, "who": [{ "member": ada.member }] }));
    o.ok(&bot, "pulls.ask_review", json!({ "pull": held, "who": [{ "member": look.member }] }));
    o.now.set(o.now.get() + rules::plan::SILENT);
    let needs = o.ok(&o.boss, "home.show", json!({}))["needs"].as_array().unwrap().clone();
    let late: Vec<_> = needs.iter().filter(|n| n["title"].as_str().unwrap().contains("not reviewed them")).collect();
    assert_eq!((late.len(), &late[0]["about"]), (1, &json!(format!("pull:{alike}"))));
    assert_eq!(late[0]["others"], json!([format!("pull:{held}")]));
    // Another agent approves one. What is left of that is not for the one who did not come.
    let other = o.add("Other", "agent");
    o.give(&format!("repo:{repo}"), &other, "write");
    let head = o.ok(&other, "pulls.get", json!({ "pull": alike }))["pull"]["head"].clone();
    o.ok(&other, "pulls.approve", json!({ "pull": alike, "head": head }));
    assert!(what(&o.boss, held).starts_with("An agent was asked hours ago"));
    assert!(!what(&o.boss, alike).contains("asked hours ago"));
}

/// PLAN-7: a goal whose changes wait for agents does not wait for a person. If the agents do not come, it
/// is stuck, and whoever leads it is told.
#[test]
fn a_goal_that_waits_for_agents_moves_until_they_do_not_come() {
    let o = Org::new();
    let (repo, main) = o.repo();
    let (ada, bot, look) = (o.add("Ada", "person"), o.add("Bot", "agent"), o.add("Look", "agent"));
    for a in [&ada, &bot, &look] {
        o.give(&format!("repo:{repo}"), a, "write");
        o.give("team:core", a, "write");
    }
    let rule = json!({ "pattern": "main", "approvals": 1, "review": { "agents": "always", "same_sponsor": true } });
    o.ok(&o.boss, "code.set_rule", json!({ "repo": repo, "rule": rule, "reason": "Agents review here." }));
    let input = json!({ "name": "Pay fast", "teams": ["core"], "lead": ada.member, "state": "active" });
    let goal = o.ok(&o.boss, "projects.create", input)["id"].as_str().unwrap().to_owned();
    let ticket = o.ticket(json!({ "project": goal }));
    o.push(&repo, &bot, "fast", Some(main), &[("fast", "2")]);
    let input = json!({
        "repo": repo, "branch": "fast", "title": "Fast", "description": "Why.", "unsure": {}, "closes": [ticket],
    });
    let pull = o.ok(&bot, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
    let now = || o.ok(&ada, "projects.get", json!({ "project": goal }))["now"].clone();
    let told = |who: &Actor| {
        let needs = o.ok(who, "home.show", json!({}))["needs"].as_array().unwrap().clone();
        needs.into_iter().find(|n| n["about"] == json!(format!("project:{goal}"))).map(|n| n["what"].clone())
    };
    let away = || o.ok(&ada, "home.away", json!({}))["goals"][0].clone();
    assert_eq!(now()["stand"], "waits_for_person", "nobody was asked, so a person has to see to it");

    o.ok(&bot, "pulls.ask_review", json!({ "pull": pull, "who": [{ "member": look.member }] }));
    let n = now();
    assert_eq!(
        (&n["stand"], &n["waiting"], &n["on_agents"]),
        (&json!("moves"), &json!(0), &json!([format!("pull:{pull}")]))
    );
    assert_eq!((told(&ada), &away()["stuck"]), (None, &json!(false)));

    o.now.set(o.now.get() + rules::plan::SILENT);
    assert_eq!(now()["stand"], "stuck");
    assert!(told(&ada).unwrap().as_str().unwrap().contains("agents that do not come"));
    assert_eq!(told(&o.boss), None, "it is not theirs, and the change itself is on their list");
    assert_eq!(away()["stuck"], json!(true));

    // Whoever leads it says that it rests, and is left alone.
    o.ok(&o.boss, "projects.edit", json!({ "project": goal, "state": "paused" }));
    assert_eq!((told(&ada), &away()["stuck"]), (None, &json!(false)));
    o.ok(&o.boss, "projects.edit", json!({ "project": goal, "state": "active" }));
    // A person who is asked is waited for.
    o.ok(&bot, "pulls.ask_review", json!({ "pull": pull, "who": [{ "member": ada.member }] }));
    assert_eq!((&now()["stand"], told(&ada)), (&json!("waits_for_person"), None));
    // She takes hours, and then its agent has something to do. It is not silent for having waited for her.
    let epoch = o.ok(&bot, "tickets.get", json!({ "ticket": ticket }))["ticket"]["hold"]["epoch"].clone();
    o.ok(&bot, "tickets.release", json!({ "ticket": ticket, "epoch": epoch }));
    o.ok(&bot, "tickets.claim", json!({ "ticket": ticket, "minutes": 24 * 60 }));
    o.now.set(o.now.get() + 2 * rules::plan::SILENT);
    let head = o.ok(&ada, "pulls.get", json!({ "pull": pull }))["pull"]["head"].clone();
    o.ok(&ada, "pulls.request_changes", json!({ "pull": pull, "head": head, "text": "No." }));
    let reviewed = o.now.get();
    assert_eq!((&now()["stand"], told(&ada)), (&json!("moves"), None));
    o.now.set(reviewed + rules::plan::SILENT);
    assert_eq!((&now()["stand"], &now()["quiet_since"]), (&json!("stuck"), &json!(reviewed)));
}

/// PLAN-7: nothing is heard of the agent that holds the tickets of a goal. Whoever leads the goal is told,
/// and one step gives its tickets to whoever wants them.
#[test]
fn a_goal_whose_agents_fell_silent_is_freed_in_one_step() {
    let o = Org::new();
    let bot = o.add("Bot", "agent");
    o.give("team:core", &bot, "write");
    let input = json!({ "name": "Pay fast", "teams": ["core"], "lead": o.boss.member, "state": "active" });
    let goal = o.ok(&o.boss, "projects.create", input)["id"].as_str().unwrap().to_owned();
    let ticket = o.ticket(json!({ "project": goal }));
    o.ok(&bot, "tickets.claim", json!({ "ticket": ticket, "minutes": 24 * 60 }));
    let told = || {
        let needs = o.ok(&o.boss, "home.show", json!({}))["needs"].as_array().unwrap().clone();
        needs.into_iter().find(|n| n["about"] == json!(format!("project:{goal}")))
    };
    assert_eq!(told(), None);
    o.now.set(o.now.get() + rules::plan::SILENT);
    let need = told().unwrap();
    assert_eq!((&need["title"], &need["kind"]), (&json!("Stuck: Pay fast"), &json!("look")));
    assert!(need["said"].is_null() && need["what"].as_str().unwrap().starts_with("Nothing was heard"));
    // What it says anywhere counts, here as in the list of agents.
    let other = o.ticket(json!({}));
    let post = json!({ "conversation": format!("ticket:{other}"), "text": "I saw this elsewhere" });
    o.ok(&bot, "chat.post", post);
    assert_eq!(told(), None, "it wrote just now, about something else");
    o.now.set(o.now.get() + rules::plan::SILENT);
    assert!(told().is_some());
    // What it wrote before it fell silent is often why, and is said at once.
    let why = "The account with the bank ended on Friday.";
    let epoch = o.ok(&bot, "tickets.get", json!({ "ticket": ticket }))["ticket"]["hold"]["epoch"].clone();
    let note = json!({ "ticket": ticket, "epoch": epoch, "progress": "None", "findings": why, "next": "Ask someone" });
    o.ok(&bot, "tickets.note", note);
    assert_eq!(told(), None, "it was heard of just now");
    o.now.set(o.now.get() + rules::plan::SILENT);
    let need = told().unwrap();
    assert_eq!(need["said"], json!(why));
    let free = &need["actions"][0];
    o.ok(&o.boss, free["op"].as_str().unwrap(), free["input"].clone());
    assert_eq!(told(), None);
    let t = o.ok(&o.boss, "tickets.get", json!({ "ticket": ticket }))["ticket"].clone();
    assert_eq!((&t["hold"], &t["assignee"]), (&Value::Null, &Value::Null), "another can take it");
}

/// Several agents ask the same. It is one question on Now, one answer settles it, and nothing that only
/// looks alike is put with it.
#[test]
fn the_same_question_from_several_is_one_and_one_answer_settles_it() {
    let o = Org::new();
    let [ada, bo] = ["Ada", "Bo"].map(|n| o.add(n, "person"));
    let bots = ["One", "Two", "Three"].map(|n| o.add(n, "agent"));
    for a in bots.iter().chain([&ada, &bo]) {
        o.give("team:core", a, "write");
    }
    let ask = |who: &Actor, question: &str, options: Value, more: Value| {
        o.now.set(o.now.get() + 1);
        let ticket = o.ticket(json!({}));
        let mut input = json!({
            "conversation": format!("ticket:{ticket}"), "question": question, "options": options, "ask": [ada.member],
        });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        o.ok(who, "decisions.ask", input)["id"].as_str().unwrap().to_owned()
    };
    let options = |then: &str| json!([{ "label": "Yes", "consequence": then }, { "label": "No" }]);
    let same: Vec<String> = bots
        .iter()
        .enumerate()
        .map(|(i, b)| ask(b, ["Delete it?", "Delete  it?", "delete it?"][i], options(&format!("Part {i}")), json!({})))
        .collect();
    // The same words, but a yes would let each do something else.
    let twice = o.ticket(json!({}));
    let does = |op: &str, input: Value| json!([{ "label": "Yes", "does": { "operation": op, "inputs": [input] } }, { "label": "No" }]);
    let cancel = does("tickets.cancel", json!({ "ticket": twice, "reason": "Twice." }));
    let rename = does("tickets.update", json!({ "ticket": twice, "title": "Another" }));
    let approves = json!([{ "label": "Yes", "approves": true }, { "label": "No" }]);
    let apart = [
        ask(&bots[0], "Delete them?", options(""), json!({})),
        ask(&bots[0], "Delete it?", json!([{ "label": "No" }, { "label": "Yes" }]), json!({})),
        ask(&bots[0], "Delete it?", approves.clone(), json!({})),
        ask(&bots[1], "Delete it?", approves, json!({})),
        ask(&bots[0], "Delete it?", options(""), json!({ "needs_person": true })),
        ask(&bots[0], "Delete it?", options(""), json!({ "about": ["decision:x"] })),
        ask(&bots[0], "Delete it?", cancel, json!({})),
        ask(&bots[1], "Delete it?", rename, json!({})),
    ];
    let shown = || o.ok(&ada, "home.show", json!({}))["needs"].as_array().unwrap().clone();
    let needs = shown();
    assert_eq!(needs.len(), 1 + apart.len());
    let one = &needs[0];
    let who: Vec<_> =
        one["same"].as_array().unwrap().iter().map(|s| (s["by"]["member"].clone(), s["then"][0].clone())).collect();
    let all: Vec<_> = bots.iter().enumerate().map(|(i, b)| (json!(b.member), json!(format!("Part {i}")))).collect();
    assert_eq!(who, all);
    assert_eq!(one["holds_up"].as_array().unwrap().len(), 3);
    assert!(needs[1..].iter().all(|n| n.get("same").is_none()));
    // The inbox says which of them ask the same.
    let inbox = o.part(&ada, "open");
    let first = inbox.iter().find(|i| i["about"] == json!(format!("decision:{}", same[2]))).unwrap();
    assert!(first.get("same_as").is_none(), "the newest is on top");
    let others: Vec<_> = inbox.iter().filter(|i| i["same_as"] == first["about"]).map(|i| i["about"].clone()).collect();
    assert_eq!(others, [&same[1], &same[0]].map(|d| json!(format!("decision:{d}"))));
    assert_eq!(inbox.iter().filter(|i| i.get("same_as").is_some()).count(), 2);
    // The number beside it counts them once.
    let count = o.ok(&ada, "inbox.count", json!({}));
    let (each, once) = (json!(inbox.len()), json!(inbox.len() - 2));
    assert_eq!((&count["open"], &count["rows"], &count["waiting_rows"]), (&each, &once, &once));

    // Only those who were asked can answer, and only what is the same.
    let answer = |who: &Actor, ids: &[&String]| {
        o.at(who, "decisions.answer_together", json!({ "decisions": ids, "option": 0, "comment": "Fine." }))
    };
    assert!(answer(&bo, &[&same[0], &same[1]]).is_err());
    for other in &apart {
        assert!(answer(&ada, &[&same[0], other]).is_err());
    }
    assert!(answer(&ada, &[&apart[2], &apart[3]]).is_err(), "approvals are given one by one");
    assert_eq!(shown().len(), needs.len(), "nothing was answered by those");

    // One is left out, and one was withdrawn meanwhile.
    o.ok(&bots[1], "decisions.withdraw", json!({ "decision": same[1] }));
    let done = answer(&ada, &[&same[0], &same[1]]).unwrap();
    let ids = |of: &str| done[of].as_array().unwrap().iter().map(|d| d["id"].clone()).collect::<Vec<_>>();
    assert_eq!((ids("answered"), ids("over")), (vec![json!(same[0])], vec![json!(same[1])]));
    let state = |d: &String| o.ok(&bots[0], "decisions.get", json!({ "decision": d }))["decision"].clone();
    assert_eq!((&state(&same[0])["chosen"], &state(&same[0])["comment"]), (&json!(0), &json!("Fine.")));
    assert_eq!(state(&same[2])["state"], "open");
    let left = shown().remove(0);
    assert_eq!((&left["about"], left.get("same")), (&json!(format!("decision:{}", same[2])), None));
    // It says that she answered the same before, and an approval is not suggested that way.
    let before = |about: &str| {
        let all = shown();
        let need = all.iter().find(|n| n["about"] == json!(format!("decision:{about}"))).unwrap();
        need["actions"].as_array().unwrap().iter().map(|a| a.get("before").cloned()).collect::<Vec<_>>()
    };
    let given = before(&same[2]);
    let yes = given[0].as_ref().unwrap();
    assert_eq!((&yes["about"], &yes["place"]), (&json!(format!("decision:{}", same[0])), &json!("Core")));
    assert_eq!((&given[1], before(&apart[2])), (&None, vec![None, None]));
    assert!(yes.get("by").is_none(), "it was herself");

    // Someone else who is asked the same sees what she said, and who said it.
    let (first, options) = (state(&same[0]), json!([{ "label": "Yes" }, { "label": "No" }]));
    let to_bo = json!({
        "conversation": first["conversation"], "question": first["question"], "ask": [bo.member], "options": options,
    });
    let asked = o.ok(&bots[0], "decisions.ask", to_bo)["id"].as_str().unwrap().to_owned();
    let needs = o.ok(&bo, "home.show", json!({}))["needs"].clone();
    let one =
        needs.as_array().unwrap().iter().find(|n| n["about"] == json!(format!("decision:{asked}"))).unwrap().clone();
    let said: Vec<_> =
        one["actions"].as_array().unwrap().iter().map(|a| a.get("before").map(|b| b["by"].clone())).collect();
    assert_eq!(said, [Some(json!({ "member": ada.member })), None], "{one}");
    // What a program answered for him is not shown as if he had written it.
    let program = Actor { client: Some("Release helper".into()), in_person: false, ..bo.clone() };
    o.ok(&program, "decisions.answer", json!({ "decision": asked, "option": 1 }));
    let by = before(&same[2])[1].as_ref().unwrap()["by"].clone();
    assert_eq!(by, json!({ "member": bo.member, "client": "Release helper" }));
}

/// Whoever was away sees on one screen what was decided, merged and moved without them, and only what
/// they may read.
#[test]
fn whoever_was_away_sees_what_happened_without_them() {
    let o = Org::new();
    let (repo, main) = o.repo();
    let [ada, eve] = ["Ada", "Eve"].map(|n| o.add(n, "person"));
    let bot = o.add("Scout", "agent");
    for a in [&ada, &bot] {
        o.give(&format!("repo:{repo}"), a, "write");
        o.give("team:core", a, "write");
    }
    let project =
        o.ok(&o.boss, "projects.create", json!({ "name": "Speed", "teams": ["core"], "lead": o.boss.member }));
    let in_it = |title: &str| o.ticket(json!({ "title": title, "project": project["id"] }));
    let old = in_it("Old");
    let finish = |who: &Actor, t: &str| {
        let epoch = o.ok(who, "tickets.claim", json!({ "ticket": t }))["hold"]["epoch"].clone();
        o.ok(who, "tickets.finish", json!({ "ticket": t, "epoch": epoch }));
    };
    let ask = |question: &str, more: Value| {
        let mut input = json!({
            "conversation": format!("ticket:{old}"), "question": question,
            "options": [{ "label": "Yes" }, { "label": "No" }], "ask": [o.boss.member, ada.member],
        });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        o.ok(&bot, "decisions.ask", input)["id"].as_str().unwrap().to_owned()
    };
    let answer = |who: &Actor, d: &str| o.ok(who, "decisions.answer", json!({ "decision": d, "option": 1 }));
    let merge = |by: &Actor, writes: &Actor, branch: &str| {
        let head = o.push(&repo, writes, branch, Some(main), &[(branch, "2")]);
        let input = json!({ "unsure": {}, "repo": repo, "branch": branch, "title": branch, "description": "Why." });
        let p = o.ok(writes, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
        if by.member == ada.member {
            o.ok(by, "pulls.approve", json!({ "pull": p, "head": head, "text": "Good." }));
        }
        o.ok(&bot, "pulls.merge", json!({ "pull": p, "head": head }));
        format!("pull:{p}")
    };

    // Before.
    let before = ask("Long ago?", json!({}));
    answer(&ada, &before);
    let left = in_it("Left");
    o.now.set(1000);
    let since = 500;
    // Meanwhile. What they decided themselves is not news to them.
    let theirs = ask("Mine?", json!({}));
    answer(&o.boss, &theirs);
    let taken = ask("Which one?", json!({}));
    let late = ask("In time?", json!({ "deadline": 2000, "on_silence": { "take": 0 } }));
    o.now.set(1500);
    answer(&ada, &taken);
    finish(&ada, &old);
    in_it("New");
    let alone = merge(&bot, &bot, "alone");
    merge(&ada, &bot, "approved");
    o.now.set(3000);
    let waits = ask("Now?", json!({}));

    let away = |who: &Actor| o.ok(who, "home.away", json!({ "since": since }));
    let lines = |all: &Value, part: &str| -> Vec<(String, Value, Value)> {
        let lines = all[part]["lines"].as_array().unwrap().iter();
        lines
            .map(|l| (l["about"].as_str().unwrap().to_owned(), l["answer"].clone(), l["by"]["member"].clone()))
            .collect()
    };
    let all = away(&o.boss);
    let d = |id: &str| format!("decision:{id}");
    assert_eq!(lines(&all, "waits"), [(d(&waits), Value::Null, Value::Null)]);
    let decided = [(d(&late), json!("Yes"), Value::Null), (d(&taken), json!("No"), json!(ada.member))];
    assert_eq!(lines(&all, "decided"), decided);
    assert_eq!(lines(&all, "alone"), [(alone.clone(), Value::Null, json!(bot.member))]);
    let about = format!("project:{}", project["id"].as_str().unwrap());
    let finished = json!([{ "about": format!("ticket:{old}"), "title": "Old", "at": 1500 }]);
    let goal = json!({
        "about": about, "title": "Speed", "done": 1, "added": 1, "open": 2, "stuck": false, "finished": finished,
    });
    assert_eq!((&all["goals"], &all["done"], &all["stuck"]), (&json!([goal]), &json!(1), &json!(0)));
    assert!(o.ok(&o.boss, "tickets.get", json!({ "ticket": left })).is_object());

    // What others decide among themselves about the work of a goal concerns whoever leads it, and not
    // everyone who can read it.
    let [lead, other] = ["Lee", "Kim"].map(|n| o.add(n, "person"));
    for a in [&lead, &other] {
        o.give("team:core", a, "write");
    }
    let input = json!({ "name": "Calm", "teams": ["core"], "lead": lead.member });
    let calm = o.ok(&o.boss, "projects.create", input)["id"].clone();
    let quiet = o.ticket(json!({ "title": "Quiet", "project": calm }));
    let about = json!({ "conversation": format!("ticket:{quiet}"), "ask": [ada.member] });
    let between = ask("Between us?", about);
    answer(&ada, &between);
    assert_eq!(lines(&away(&lead), "decided"), [(d(&between), json!("No"), json!(ada.member))]);
    assert!(lines(&away(&other), "decided").is_empty());

    // However much happened, it is cut to what fits, and says so.
    for i in 0..6 {
        answer(&ada, &ask(&format!("More {i}?"), json!({})));
    }
    let all = away(&o.boss);
    assert_eq!((all["decided"]["lines"].as_array().unwrap().len(), &all["decided"]["more"]), (4, &json!(5)));
    let whole = o.ok(&o.boss, "home.away", json!({ "since": since, "whole": "decided" }));
    assert_eq!((whole["decided"]["lines"].as_array().unwrap().len(), &whole["decided"]["more"]), (9, &json!(0)));

    // What nobody asked for comes before a newer change that somebody asked for.
    let input = json!({ "repo": repo, "branch": "asked", "title": "asked", "description": "Why.", "unsure": {}, "closes": [left] });
    let head = o.push(&repo, &bot, "asked", Some(main), &[("asked", "2")]);
    let p = o.ok(&bot, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
    // With a claim, how large it is decides whether it deserves a look, so the change itself is read.
    o.ok(&bot, "evidence.add_claim", json!({ "on": format!("pull:{p}"), "text": "It answers faster." }));
    o.ok(&bot, "pulls.merge", json!({ "pull": p, "head": head }));
    let all = away(&o.boss);
    let said = |n: usize| all["alone"]["lines"][n]["what"].as_str().unwrap().to_owned();
    assert_eq!(
        [&all["alone"]["lines"][0]["about"], &all["alone"]["lines"][1]["about"]],
        [&json!(alone), &json!(format!("pull:{p}"))]
    );
    assert!(said(0).starts_with("Nobody asked for this") && said(1) == "It merged.", "{all}");

    // Those that claim something are measured, and a large one is said to be large.
    let long = "line\n".repeat(1200);
    let claims = |branch: &str, text: &str| {
        let head = o.push(&repo, &bot, branch, Some(main), &[(branch, text)]);
        let input = json!({ "repo": repo, "branch": branch, "title": branch, "description": "Why.", "unsure": {}, "closes": [left] });
        let p = o.ok(&bot, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
        let about = format!("pull:{p}");
        o.ok(&bot, "evidence.add_claim", json!({ "on": about, "text": "The lamp is lit at six." }));
        o.ok(&bot, "pulls.merge", json!({ "pull": p, "head": head }));
        about
    };
    let (small, large) = (claims("small", "2"), claims("large", &long));
    let whole = o.ok(&o.boss, "home.away", json!({ "since": since, "whole": "alone" }));
    let says = |about: &str| {
        let all = whole["alone"]["lines"].as_array().unwrap();
        all.iter().find(|l| l["about"] == about).unwrap()["what"].as_str().unwrap().to_owned()
    };
    assert_eq!(says(&small), "It merged.");
    assert_eq!(says(&large), "It is a large change.");

    // Nobody hears of what they cannot read, and what an agent did concerns whoever answers for it.
    let none = away(&eve);
    assert!(["waits", "decided", "alone", "flags"].iter().all(|p| lines(&none, p).is_empty()), "{none}");
    assert_eq!((&none["goals"], &none["more_goals"]), (&json!([]), &json!(0)));
    assert!(lines(&away(&ada), "alone").is_empty());
    assert!(o.at(&o.boss, "home.away", json!({ "since": 9_999_999 })).is_err());
}

/// NAV-13: a change that turned out badly comes first and says what shows it, one that nothing stands out
/// about is told apart from both, and an answer that someone changed is there once, as it holds now.
#[test]
fn whoever_was_away_sees_how_what_happened_turned_out() {
    let o = Org::new();
    let (repo, main) = o.repo();
    let [ada, eve] = ["Ada", "Eve"].map(|n| o.add(n, "person"));
    let bot = o.add("Scout", "agent");
    for a in [&ada, &bot] {
        o.give(&format!("repo:{repo}"), a, "write");
        o.give("team:core", a, "write");
    }
    let since = o.now.get();
    o.now.set(since + 1000);
    let merge = |branch: &str| {
        let asked = o.ticket(json!({ "title": format!("Asked for {branch}") }));
        let head = o.push(&repo, &bot, branch, Some(main), &[(branch, "2")]);
        let input = json!({ "repo": repo, "branch": branch, "title": branch, "description": "Why.", "unsure": {}, "closes": [asked] });
        let p = o.ok(&bot, "pulls.create", input)["pull"]["id"].as_u64().unwrap();
        o.ok(&bot, "evidence.add_claim", json!({ "on": format!("pull:{p}"), "text": "It answers faster." }));
        o.ok(&bot, "pulls.merge", json!({ "pull": p, "head": head }));
        p
    };
    let [faulty, back, fine] = ["faulty", "back", "fine"].map(merge);
    let alone = || o.ok(&o.boss, "home.away", json!({ "since": since }))["alone"].clone();
    assert_eq!((&alone()["ordinary"], &alone()["wrong"]), (&json!(3), &json!(0)));

    let bug = o.ticket(json!({ "title": "It is slow", "type": "bug" }));
    o.ok(&ada, "tickets.name_cause", json!({ "ticket": bug, "pull": faulty }));
    let revert = o.ok(&ada, "pulls.revert", json!({ "pull": back, "reason": "It is not wanted." }));
    let revert = revert.get("pull").unwrap_or(&revert).clone();
    // Until that is merged, what should be gone is still there.
    let wanted =
        alone()["lines"].as_array().unwrap().iter().find(|l| l["about"] == json!(format!("pull:{back}"))).cloned();
    let wanted = wanted.unwrap();
    assert_eq!((&wanted["wrong"], &wanted["see"]), (&json!(true), &json!(format!("pull:{}", revert["id"]))));
    o.ok(&ada, "pulls.merge", json!({ "pull": revert["id"], "head": revert["head"] }));
    let all = alone();
    let line = |n: usize| {
        let l = &all["lines"][n];
        (l["about"].clone(), l["wrong"] == true, l["ordinary"] == true, l["see"].clone())
    };
    assert_eq!(line(0), (json!(format!("pull:{faulty}")), true, false, json!(format!("ticket:{bug}"))));
    let by = json!(format!("pull:{}", revert["id"]));
    assert_eq!(line(1), (json!(format!("pull:{back}")), false, false, by));
    assert_eq!(line(2), (json!(format!("pull:{fine}")), false, true, Value::Null));
    assert_eq!((&all["ordinary"], &all["wrong"]), (&json!(1), &json!(1)));
    // Once the fault is repaired it is nothing that still stands.
    let epoch = o.ok(&ada, "tickets.claim", json!({ "ticket": bug }))["hold"]["epoch"].clone();
    o.ok(&ada, "tickets.finish", json!({ "ticket": bug, "epoch": epoch }));
    assert_eq!((&alone()["wrong"], &alone()["ordinary"]), (&json!(0), &json!(1)));

    // Ada answers, Eve cannot, and then Ada thinks better of it.
    let input = json!({
        "conversation": format!("ticket:{bug}"), "question": "Which one?",
        "options": [{ "label": "Yes" }, { "label": "No" }], "ask": [o.boss.member, ada.member],
    });
    let d = o.ok(&bot, "decisions.ask", input)["id"].clone();
    o.ok(&ada, "decisions.answer", json!({ "decision": d, "option": 1 }));
    let decided = |who: &Actor| o.ok(who, "home.away", json!({ "since": since }))["decided"]["lines"].clone();
    let first = decided(&o.boss)[0].clone();
    assert_eq!((&first["answer"], &first["can_change"]), (&json!("No"), &json!(true)));
    let new = o.ok(&ada, "decisions.change", json!({ "decision": d, "option": 0 }))["id"].clone();
    let lines = decided(&o.boss);
    assert_eq!(lines.as_array().unwrap().len(), 1, "{lines}");
    let about = json!(format!("decision:{}", new.as_str().unwrap()));
    assert_eq!((&lines[0]["about"], &lines[0]["answer"]), (&about, &json!("Yes")));
    assert_eq!((decided(&ada), decided(&eve)), (json!([]), json!([])));
}

/// NAV-13: a short look does not lose what happened over a long absence. Reading it does.
#[test]
fn what_happened_while_someone_was_away_stays_until_they_read_it() {
    const HOUR: u64 = 60 * 60_000;
    let o = Org::new();
    let ada = o.add("Ada", "person");
    let show = || o.ok(&ada, "home.show", json!({}))["away_since"].clone();
    let begins = || o.ok(&ada, "home.away", json!({}))["since"].clone();
    let look = |after: u64| {
        o.now.set(o.now.get() + after);
        o.ok(&ada, "home.look", json!({}));
        o.now.get()
    };
    look(48 * HOUR);
    look(HOUR);
    let left = look(HOUR);
    assert_eq!(show(), Value::Null, "an hour is not long");
    look(48 * HOUR);
    assert_eq!((show(), begins()), (json!(left), json!(left)));
    // A glance, and back an hour later, and after another night.
    look(HOUR);
    look(12 * HOUR);
    assert_eq!((show(), begins()), (json!(left), json!(left)));
    o.ok(&ada, "home.caught_up", json!({}));
    assert_eq!((show(), begins()), (Value::Null, json!(left)), "it can still be read again in this visit");
    let before = look(HOUR / 4);
    assert_eq!((show(), begins()), (Value::Null, json!(left)));
    look(12 * HOUR);
    assert_eq!((show(), begins()), (json!(before), json!(before)));
    // Whoever never reads it is not shown months at once.
    look(15 * 24 * HOUR);
    let last = look(HOUR);
    look(13 * 24 * HOUR);
    assert_eq!((show(), begins()), (json!(last), json!(last)));
}

/// NAV-13: what an agent deployed while nobody looked, and what the work of that time cost.
#[test]
fn whoever_was_away_sees_what_was_deployed_without_a_person_and_what_was_spent() {
    const MINUTE: u64 = 60_000;
    let o = Org::new();
    let (repo, main) = o.repo();
    let place = format!("repo:{repo}");
    let (eve, bot) = (o.add("Eve", "person"), o.add("Scout", "agent"));
    o.give(&place, &eve, "write");
    o.give(&place, &bot, "write");
    o.ok(&o.boss, "targets.set", json!({ "place": place, "name": "production" }));
    let hash = kernel::log::sha256_hex(b"key");
    let machine = o.ok(&o.boss, "machines.add", json!({ "place": "org", "name": "M", "hash": hash }))["id"].clone();
    let text = format!(
        "name = 'Release'\non = [{{ by_hand = true }}]\nmay = {{ deploy = ['production'], write = ['{place}'] }}\n\
         [[steps]]\nid = 'ship'\nrun = './ship'\ndeploy = {{ to = 'production' }}\n"
    );
    let w = o.ok(&o.boss, "workflows.save", json!({ "place": place, "text": text }))["id"].clone();
    o.ok(&o.boss, "workflows.turn_on", json!({ "workflow": w }));
    let settle = || {
        for _ in 0..20 {
            for kind in o.engine.registry().timers.keys().filter(|k| k.starts_with("workflows.")) {
                while o.engine.ring("r", kind, o.now.get()).unwrap() {}
            }
        }
    };
    let deploy = |who: &Actor| {
        o.now.set(o.now.get() + 1000);
        let contents = json!({ "repo": repo, "commit": main.to_string() });
        o.ok(who, "workflows.start", json!({ "workflow": w, "contents": contents }));
        settle();
        let is = |more: Value| {
            let mut input = json!({ "machine": machine, "key": "key" });
            input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            input
        };
        let nobody = Actor::nobody("api");
        let attempt = o.ok(&nobody, "machines.take", is(json!({ "doing": [] })))["work"]["attempt"].clone();
        for _ in 0..4 {
            o.now.set(o.now.get() + MINUTE / 2);
            o.ok(&nobody, "machines.renew", is(json!({ "attempt": attempt })));
        }
        o.ok(&nobody, "machines.finish", is(json!({ "attempt": attempt, "ok": true, "by_command": true })));
        settle();
        let all = o.ok(&o.boss, "deployments.list", json!({ "place": place, "target": "production" }));
        assert_eq!(all["items"][0]["state"], "live", "{all}");
        format!("deployment:{}", all["items"][0]["id"].as_str().unwrap())
    };
    let since = o.now.get();
    // One that a person started is not news of this kind.
    deploy(&o.boss);
    let alone = deploy(&bot);
    let away = |who: &Actor| o.ok(who, "home.away", json!({ "since": since }));
    let all = away(&o.boss);
    let lines = all["alone"]["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 1, "{all}");
    assert_eq!((&lines[0]["about"], &lines[0]["by"]["member"]), (&json!(alone), &json!(bot.member)));
    assert_eq!(lines[0]["what"], "It was deployed.");
    // Each deployment is a run, and its one part is another. Together they worked for four minutes on a
    // small machine.
    assert_eq!((&all["spent"]["runs"], &all["spent"]["cost"]), (&json!(4), &json!(2 * 2 * 6_000)));
    // It concerns whoever answers for the place, and not everyone who can write there.
    assert_eq!(away(&eve)["alone"]["lines"], json!([]));
}

/// NAV-16, G8: what was saved, and the reminders that were asked for.
#[test]
fn what_was_saved_comes_back_at_its_time_or_when_something_happens_to_it() {
    const HOUR: u64 = 3_600_000;
    let o = Org::new();
    let ana = o.add("Ana", "person");
    o.give("team:core", &ana, "write");
    let subject = |id: &str| format!("ticket:{id}");
    let (door, lamp) = (o.ticket(json!({ "title": "Door" })), o.ticket(json!({ "title": "Lamp" })));
    let post = |to: &str| {
        let m = o.ok(&o.boss, "chat.post", json!({ "conversation": to, "text": "The key is under the mat" }));
        m["message"]["id"].as_str().unwrap().to_owned()
    };
    let new = json!({ "name": "oven", "members": [ana.member] });
    let said = post(&format!("channel:{}", o.ok(&o.boss, "chat.create_channel", new)["id"].as_str().unwrap()));
    o.inbox(&ana);
    let save = |about: &str, more: Value| {
        let mut input = json!({ "about": about, "note": "For Ana only" });
        input.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        o.at(&ana, "inbox.save", input)
    };
    save(&subject(&door), json!({ "remind_at": o.now.get() + HOUR })).unwrap();
    save(&subject(&lamp), json!({ "remind_when": "over" })).unwrap();
    save(&format!("message:{said}"), json!({ "remind_when": "changes" })).unwrap();
    assert!(save("ticket:none", json!({})).unwrap_err().message.contains("no such object"));
    assert!(save(&subject(&door), json!({ "remind_at": 1 })).unwrap_err().message.contains("still to come"));
    // Nobody else sees any of it, and nothing of a note is in the log.
    assert_eq!(o.ok(&o.boss, "inbox.saved", json!({}))["items"], json!([]));

    // Something happens to the lamp, and it is not over.
    o.ok(&o.boss, "tickets.update", json!({ "ticket": lamp, "title": "Lamp over the till" }));
    let ring = || while o.engine.ring("r", "inbox.remind", o.now.get()).unwrap() {};
    ring();
    let saved = |who: &Actor| o.ok(who, "inbox.saved", json!({}))["items"].as_array().unwrap().clone();
    let open = || o.inbox(&ana).into_iter().map(|(about, _)| about).collect::<Vec<_>>();
    assert_eq!(open(), Vec::<String>::new());
    assert_eq!(saved(&ana).len(), 3);

    // Her own answer is not news to her. Someone else's is, once.
    let thread = format!("thread:{said}");
    o.ok(&ana, "chat.post", json!({ "conversation": thread, "text": "Thanks" }));
    assert_eq!(open(), Vec::<String>::new());
    post(&thread);
    assert!(
        o.inbox(&ana).iter().any(|(a, w)| *a == format!("message:{said}") && w[0].contains("asked to be reminded"))
    );
    let times = || o.part(&ana, "open").iter().filter(|i| i["about"] == format!("message:{said}")).count();
    let before = o.part(&ana, "open")[0]["notifications"].clone();
    post(&thread);
    assert_eq!((times(), &o.part(&ana, "open")[0]["notifications"]), (1, &before), "only once");

    o.ok(&o.boss, "tickets.cancel", json!({ "ticket": lamp, "reason": "It was the bulb." }));
    assert!(open().contains(&subject(&lamp)));
    o.now.set(o.now.get() + HOUR);
    ring();
    let why = o.part(&ana, "open").iter().find(|i| i["about"] == subject(&door)).unwrap()["notifications"][0].clone();
    assert_eq!((&why["why"], &why["what"]), (&json!("reminded"), &json!("You asked to be reminded of this now.")));

    // The same for things of other kinds, such as a pull request that merges.
    let (repo, main) = o.repo();
    o.give(&format!("repo:{repo}"), &ana, "read");
    let head = o.push(&repo, &o.boss, "bell", Some(main), &[("bell", "2")]);
    let new = json!({ "unsure": {}, "repo": repo, "branch": "bell", "title": "Bell", "description": "Why." });
    let p = o.ok(&o.boss, "pulls.create", new)["pull"]["id"].as_u64().unwrap();
    let goal = o.ok(&o.boss, "projects.create", json!({ "name": "Speed", "teams": ["core"], "lead": o.boss.member }));
    let goal = goal["id"].as_str().unwrap();
    let asked = json!({
        "conversation": subject(&door), "question": "Which colour?", "ask": [o.boss.member],
        "options": [{ "label": "Red" }, { "label": "Blue" }],
    });
    let asked = o.ok(&o.boss, "decisions.ask", asked)["id"].as_str().unwrap().to_owned();
    let others = [format!("pull:{p}"), format!("project:{goal}"), format!("decision:{asked}")];
    for about in &others {
        save(about, json!({ "remind_when": if about.starts_with("project") { "changes" } else { "over" } })).unwrap();
    }
    let reminded = |about: &str| {
        let open = o.part(&ana, "open");
        let of = open.iter().filter(|i| i["about"] == about).flat_map(|i| i["notifications"].as_array().unwrap());
        of.filter(|n| n["why"] == "reminded").count()
    };
    assert!(others.iter().all(|a| reminded(a) == 0));
    o.ok(&o.boss, "pulls.merge", json!({ "pull": p, "head": head }));
    o.ok(&o.boss, "projects.edit", json!({ "project": goal, "name": "More speed" }));
    o.ok(&o.boss, "decisions.answer", json!({ "decision": asked, "option": 0 }));
    for about in &others {
        assert_eq!(reminded(about), 1, "{about}");
        o.ok(&ana, "inbox.unsave", json!({ "about": about }));
    }

    // What she can no longer read stays without its name, and reminds her of nothing.
    let secret =
        o.ok(&o.boss, "access.create_team", json!({ "name": "Safe", "handle": "safe", "visibility": "private" }));
    assert!(secret.is_object());
    o.give("team:safe", &ana, "read");
    let safe = o.ticket(json!({ "team": "safe", "title": "Change the lock" }));
    save(&subject(&safe), json!({ "remind_when": "changes" })).unwrap();
    o.give("team:safe", &ana, "none");
    o.ok(&o.boss, "tickets.update", json!({ "ticket": safe, "title": "Change every lock" }));
    assert!(!open().contains(&subject(&safe)));
    let all = saved(&ana);
    let one = all.iter().find(|s| s["about"] == subject(&safe)).unwrap();
    assert!(one["title"].is_null() && one["note"] == "For Ana only", "{one}");
    o.ok(&ana, "inbox.unsave", json!({ "about": subject(&safe) }));
    assert_eq!(saved(&ana).len(), 3);
}
