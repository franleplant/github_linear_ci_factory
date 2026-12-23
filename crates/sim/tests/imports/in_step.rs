//! An import that is kept in step while people work on both sides (ADM-7).

use super::services::{Service, eng, jira as before_jira, linear as before, said, started};
use super::*;
use std::sync::atomic::Ordering;
use workflows::outside::Ask;

fn at(ms: u64) -> String {
    ::import::services::moment(ms).replace('Z', ".500Z")
}
fn find<'a>(there: &'a mut Value, part: &str, id: &Value) -> &'a mut Value {
    let all = there[part].as_array_mut().unwrap();
    all.iter_mut().find(|x| x["id"] == *id).unwrap_or_else(|| panic!("no {id}"))
}
const STATES: [(&str, &str); 6] = [
    ("triage", "Triage"),
    ("backlog", "Later"),
    ("unstarted", "Todo"),
    ("started", "Doing"),
    ("completed", "Shipped"),
    ("canceled", "Dropped"),
];
/// What Linear does when something is changed, as far as Plumbline asks for it.
pub fn linear(s: &Service, query: &str, v: &Value) -> Option<Value> {
    let ada = json!({ "id": "u-ada", "name": "Ada", "email": "ada@shop.example" });
    let mut there = s.there.lock().unwrap();
    let now = at(s.clock.load(Ordering::Relaxed));
    let done = json!({ "success": true });
    let set = |i: &mut Value, input: &Value| {
        for (k, new) in input.as_object().unwrap() {
            match k.as_str() {
                "stateId" => {
                    let (kind, name) = STATES[text(new)[1..].parse::<usize>().unwrap()];
                    i["state"] = json!({ "type": kind, "name": name });
                    i["completedAt"] = if kind == "completed" { json!(now) } else { Value::Null };
                    i["canceledAt"] = if kind == "canceled" { json!(now) } else { Value::Null };
                }
                "labelIds" => {
                    let of = |l: &Value| json!({ "name": text(l).trim_start_matches("l-") });
                    i["labels"] = json!({ "nodes": list(new).iter().map(of).collect::<Vec<_>>() });
                }
                "assigneeId" => i["assignee"] = if new.is_null() { Value::Null } else { ada.clone() },
                "teamId" => i["team"] = json!("ENG"),
                "issueId" => i["issue"] = json!({ "id": new }),
                "title" | "description" | "priority" | "estimate" | "dueDate" | "body" | "id" | "parentId" => {
                    i[k] = new.clone()
                }
                k => panic!("Linear knows no {k}"),
            }
        }
        i["updatedAt"] = json!(now);
    };
    let input = &v["input"];
    // An identifier that is taken is refused there.
    let free =
        |there: &Value, part: &str| assert!(list(&there[part]).iter().all(|x| x["id"] != input["id"]), "made twice");
    Some(match () {
        _ if query.contains("issueCreate(") => {
            free(&there, "issues");
            let n = 100 + list(&there["issues"]).len();
            let mut i = json!({
                "identifier": format!("ENG-{n}"), "previousIdentifiers": [], "url": format!("https://linear.app/shop/issue/ENG-{n}/x"),
                "description": "", "priority": 0, "createdAt": now, "state": { "type": "backlog", "name": "Later" },
                "labels": { "nodes": [] }, "creator": ada, "attachments": { "nodes": [] },
            });
            set(&mut i, input);
            there["issues"].as_array_mut().unwrap().push(i);
            json!({ "issueCreate": done })
        }
        _ if query.contains("issueUpdate(") => {
            set(find(&mut there, "issues", &v["id"]), input);
            json!({ "issueUpdate": done })
        }
        _ if query.contains("commentCreate(") => {
            free(&there, "comments");
            let mut c = json!({ "createdAt": now, "user": ada });
            set(&mut c, input);
            there["comments"].as_array_mut().unwrap().push(c);
            json!({ "commentCreate": done })
        }
        _ if query.contains("commentUpdate(") => {
            set(find(&mut there, "comments", &v["id"]), input);
            json!({ "commentUpdate": done })
        }
        _ if query.contains("issueLabels(") => {
            json!({ "issueLabels": { "nodes": [{ "id": format!("l-{}", text(&v["name"])) }] } })
        }
        // Whether something was made though the answer was lost.
        _ if query.contains("(filter: { id: { eq: $id } }") => {
            let part = if query.contains("{ issues(") { "issues" } else { "comments" };
            let all: Vec<&Value> = list(&there[part]).iter().filter(|x| x["id"] == v["id"]).collect();
            json!({ part: { "nodes": all } })
        }
        _ if query.contains("states {") => {
            let state = |(n, (kind, name)): (usize, &(&str, &str))| json!({ "id": format!("s{n}"), "type": kind, "name": name, "position": n });
            let states: Vec<_> = STATES.iter().enumerate().map(state).collect();
            let team = json!({ "id": "t-eng", "states": { "nodes": states }, "labels": { "nodes": [] } });
            if query.contains("issue(id") {
                json!({ "issue": { "team": team } })
            } else {
                json!({ "teams": { "nodes": [team] } })
            }
        }
        _ => return None,
    })
}

/// What Jira does, the same way. Its workflow leads from any status to the three it has.
pub fn jira(s: &Service, path: &str, ask: &Ask) -> Option<(u16, Value)> {
    const WAYS: [(&str, &str, &str); 3] =
        [("11", "new", "To Do"), ("21", "indeterminate", "In Progress"), ("31", "done", "Done")];
    let mut there = s.there.lock().unwrap();
    let body: Value = ask.body.as_deref().and_then(|b| serde_json::from_str(b).ok()).unwrap_or_default();
    let (method, path) = (ask.method.as_str(), path.split('?').next().unwrap());
    let rest = path.strip_prefix("/rest/api/3/issue")?;
    let parts: Vec<&str> = rest.split('/').skip(1).collect();
    let now = at(s.clock.load(Ordering::Relaxed));
    let n = list(&there["issues"]).len();
    Some(match (method, &parts[..]) {
        ("GET", ["createmeta", "SHOP", "issuetypes"]) => (
            200,
            json!({ "issueTypes": [{ "id": "1", "name": "Epic", "hierarchyLevel": 1 }, { "id": "2", "name": "Task", "hierarchyLevel": 0 }] }),
        ),
        ("POST", []) => {
            assert_eq!(
                (&body["fields"]["project"]["key"], &body["fields"]["issuetype"]["id"]),
                (&json!("SHOP"), &json!("2"))
            );
            let mut i = find(&mut there, "issues", &json!("103")).clone();
            let id = (200 + n).to_string();
            (i["id"], i["key"]) = (json!(id), json!(format!("SHOP-{}", 200 + n)));
            let f = json!({ "created": now, "resolution": null, "resolutiondate": null, "status": { "name": "To Do", "statusCategory": { "key": "new" } } });
            i["fields"].as_object_mut().unwrap().extend(f.as_object().unwrap().clone());
            i["fields"].as_object_mut().unwrap().extend(body["fields"].as_object().unwrap().clone());
            there["issues"].as_array_mut().unwrap().push(i);
            (201, json!({ "id": id }))
        }
        ("PUT", [id]) => {
            let i = find(&mut there, "issues", &json!(id));
            i["fields"].as_object_mut().unwrap().extend(body["fields"].as_object().unwrap().clone());
            (204, Value::Null)
        }
        ("GET", [id]) => (200, find(&mut there, "issues", &json!(id)).clone()),
        ("GET", [_, "transitions"]) => {
            let ways: Vec<_> = WAYS
                .iter()
                .map(|w| json!({ "id": w.0, "to": { "name": w.2, "statusCategory": { "key": w.1 } } }))
                .collect();
            (200, json!({ "transitions": ways }))
        }
        ("POST", [id, "transitions"]) => {
            let w = WAYS.iter().find(|w| body["transition"]["id"] == w.0).unwrap();
            find(&mut there, "issues", &json!(id))["fields"]["status"] =
                json!({ "name": w.2, "statusCategory": { "key": w.1 } });
            (204, Value::Null)
        }
        ("POST", [id, "comment"]) => {
            let c = &mut find(&mut there, "issues", &json!(id))["fields"]["comment"];
            let k = c["comments"].as_array().unwrap().len();
            let author = json!({ "accountId": "1", "displayName": "Ada" });
            let new = json!({ "id": format!("{id}{k}"), "author": author, "created": now, "body": body["body"] });
            c["comments"].as_array_mut().unwrap().push(new);
            c["total"] = json!(k + 1);
            (201, json!({ "id": format!("{id}{k}") }))
        }
        ("GET", [id, "comment", key]) => {
            let c = &find(&mut there, "issues", &json!(id))["fields"]["comment"];
            (200, list(&c["comments"]).iter().find(|c| c["id"] == *key).unwrap().clone())
        }
        _ => return None,
    })
}

struct Both {
    s: Arc<Service>,
    o: Org,
    import: Value,
}
impl Both {
    fn new(store: Arc<dyn Store>) -> Self {
        Both::with(store, before(), eng())
    }
    fn with(store: Arc<dyn Store>, there: Value, start: Value) -> Self {
        let s = Service::new(there, false);
        let o = s.on(store);
        let i = started(&o, start);
        let import = o.write(&i["id"])["id"].clone();
        let b = Both { s, o, import };
        b.tick(0);
        b.o.ok("imports.keep_in_step", json!({ "import": b.import, "on": true }));
        b
    }
    /// Some time goes by, and one thing is done.
    fn tick(&self, ms: u64) -> bool {
        self.o.now.set(self.o.now.get() + ms);
        self.s.clock.store(self.o.now.get(), Ordering::Relaxed);
        let now = self.o.now.get();
        let rung = |kind: &&'static str| match self.o.engine.ring("r", kind, now) {
            Ok(did) => did,
            Err(Fault::Store(_)) => true,
            Err(e) => panic!("{kind}: {e:?}"),
        };
        self.o.engine.registry().timers.keys().filter(|k| k.starts_with("imports.")).any(rung) || self.o.work()
    }
    /// Until both know everything.
    fn quiet(&self) {
        // From when on there was nothing left to tell.
        let mut rest = None;
        // A server that stopped holds up what it had begun for some minutes.
        for _ in 0..3000 {
            while self.tick(20) {}
            self.tick(20_000);
            if self.waiting() > 0 {
                rest = None;
                continue;
            }
            let since = *rest.get_or_insert(self.o.now.get());
            let i = &self.all::<::import::model::Import>()[0];
            let seen = i.step.as_ref().map_or(u64::MAX, |s| if s.problem.is_none() { s.seen } else { 0 });
            // A look that began afterwards has ended, or this is long after they are kept in step.
            if seen > since && self.o.now.get() > since + 200_000 {
                return;
            }
        }
        panic!("it never rests: {}", self.state());
    }
    fn all<R: Record>(&self) -> Vec<R> {
        let look =
            |v: &View| v.as_system("a test looks at everything", |v| Ok(v.list::<R>(&(), None, usize::MAX)?.items));
        loop {
            match self.o.engine.look("r", Actor::nobody("system"), self.o.now.get(), look) {
                Ok((all, _)) => return all,
                Err(Fault::Store(_)) => {}
                Err(e) => panic!("{e:?}"),
            }
        }
    }
    fn waiting(&self) -> usize {
        self.all::<::import::model::Due>().len()
    }
    fn there(&self, part: &str, id: &str) -> Value {
        find(&mut self.s.there.lock().unwrap(), part, &json!(id)).clone()
    }
    fn change(&self, part: &str, id: &str, what: Value) {
        let mut there = self.s.there.lock().unwrap();
        let x = find(&mut there, part, &json!(id));
        x.as_object_mut().unwrap().extend(what.as_object().unwrap().clone());
        x["updatedAt"] = json!(at(self.o.now.get()));
    }
    fn conflicts(&self) -> Vec<Value> {
        list(&self.o.ok("imports.conflicts", json!({ "import": self.import }))["items"]).clone()
    }
    fn state(&self) -> Value {
        self.o.ok("imports.get", json!({ "import": self.import }))
    }
}

#[test]
fn what_changes_on_one_side_changes_on_the_other() {
    let b = Both::new(Arc::new(MemStore::default()));
    b.quiet();
    let cost = text(&b.o.tickets()["Show what it costs"]["id"]);

    // From here to there: a field, a status, a comment, an answer, and a new ticket with a comment.
    b.o.ok("tickets.update", json!({ "ticket": cost, "title": "Show the price", "priority": 0 }));
    b.o.ok("tickets.set_status", json!({ "ticket": cost, "status": "in_progress" }));
    let c = b.o.ok(
        "chat.post",
        json!({ "conversation": format!("ticket:{cost}"), "text": format!("Is ticket:{cost} ours? Ask @ada") }),
    );
    let made = b.o.ok(
        "tickets.create",
        json!({ "team": "core", "title": "Print a receipt", "description": format!("After ticket:{cost}.") }),
    );
    let made = text(&made["id"]);
    b.o.ok("chat.post", json!({ "conversation": format!("ticket:{made}"), "text": "On paper." }));
    b.quiet();
    let there = b.there("issues", "i-2");
    assert_eq!(
        (&there["title"], &there["priority"], &there["state"]["name"]),
        (&json!("Show the price"), &json!(1), &json!("Doing"))
    );
    let all = b.s.there.lock().unwrap().clone();
    let new = list(&all["issues"]).iter().find(|i| i["title"] == "Print a receipt").expect("it is there");
    assert_eq!(new["description"], "After ENG-2.");
    let said_there: Vec<String> =
        list(&all["comments"]).iter().filter(|c| c["issue"]["id"] == new["id"]).map(|c| text(&c["body"])).collect();
    assert!(said_there.len() == 1 && said_there[0].ends_with("** in Plumbline:\n\nOn paper."), "{said_there:?}");
    let question = list(&all["comments"]).iter().find(|c| c["issue"]["id"] == "i-2").unwrap();
    assert!(text(&question["body"]).ends_with("Is ENG-2 ours? Ask @\u{200b}ada"), "{question}");

    // From there to here, with an answer to what was asked.
    let answer = json!({
        "id": "k-9", "createdAt": at(b.o.now.get()), "updatedAt": at(b.o.now.get()), "parentId": question["id"],
        "issue": { "id": "i-2" }, "body": "It is.", "user": { "id": "u-ada", "name": "Ada" },
    });
    b.s.there.lock().unwrap()["comments"].as_array_mut().unwrap().push(answer);
    b.change("issues", "i-2", json!({ "title": "Show the whole price", "estimate": 2 }));
    b.quiet();
    let t = b.o.tickets();
    assert_eq!((&t["Show the whole price"]["id"], &t["Show the whole price"]["estimate"]), (&json!(cost), &json!(2)));
    assert_eq!(said(&b.o, &format!("thread:{}", text(&c["message"]["id"]))), ["It is."]);
    assert_eq!(said(&b.o, &format!("ticket:{cost}")).len(), 1);
    assert!(b.conflicts().is_empty() && b.state()["step"]["problem"].is_null(), "{:?}", b.conflicts());

    // Nothing is said twice when nothing changes.
    let (seen, log) = (b.s.there.lock().unwrap().clone(), b.o.tickets());
    b.quiet();
    assert_eq!((&*b.s.there.lock().unwrap(), &b.o.tickets()), (&seen, &log));

    // On both sides at once: neither is touched until someone decides.
    for take in [false, true] {
        b.o.ok("tickets.update", json!({ "ticket": cost, "title": format!("Ours {take}") }));
        b.change("issues", "i-2", json!({ "title": format!("Theirs {take}") }));
        b.quiet();
        let c = b.conflicts();
        assert_eq!((c.len(), &c[0]["field"]), (1, &json!("title")), "{c:?}");
        assert_eq!(b.there("issues", "i-2")["title"], format!("Theirs {take}"));
        assert!(b.o.tickets().contains_key(&format!("Ours {take}")));
        b.o.ok("imports.settle_conflict", json!({ "import": b.import, "key": c[0]["key"], "field": "title", "take": if take { "theirs" } else { "ours" } }));
        b.quiet();
        let won = if take { "Theirs true" } else { "Ours false" };
        assert_eq!(b.there("issues", "i-2")["title"], won);
        assert!(b.o.tickets().contains_key(won) && b.conflicts().is_empty());
    }

    // It ends when an administrator says so.
    b.o.ok("imports.keep_in_step", json!({ "import": b.import, "on": false }));
    b.o.ok("tickets.update", json!({ "ticket": cost, "title": "Only here" }));
    b.change("issues", "i-1", json!({ "title": "Only there" }));
    b.quiet();
    assert_eq!(b.there("issues", "i-2")["title"], "Theirs true");
    assert!(b.o.tickets().contains_key("Pay in one step"));
}

#[test]
fn tickets_go_both_ways_with_jira() {
    let start = json!({
        "from": "jira", "team": "core", "address": "shop.atlassian.net", "user": "ada@shop.example", "key": "a key", "within": ["SHOP"],
    });
    let b = Both::with(Arc::new(MemStore::default()), before_jira(), start);
    let cost = text(&b.o.tickets()["Show what it costs"]["id"]);
    b.o.ok(
        "tickets.update",
        json!({ "ticket": cost, "title": "Show the price", "description": "As a **list**:\n\n- one\n- two" }),
    );
    b.o.ok("chat.post", json!({ "conversation": format!("ticket:{cost}"), "text": "See `prices`" }));
    b.o.ok("tickets.set_status", json!({ "ticket": cost, "status": "in_progress" }));
    b.o.ok(
        "tickets.create",
        json!({ "team": "core", "title": "Print a receipt", "description": format!("After ticket:{cost}.") }),
    );
    b.quiet();
    let there = b.there("issues", "102");
    let f = &there["fields"];
    assert_eq!(
        (&f["summary"], &f["status"]["name"]),
        (&json!("Show the price"), &json!("In Progress")),
        "{:?} {}",
        b.o.missed(&b.import),
        b.o.tickets()["Show the price"]
    );
    assert_eq!(
        (&f["description"]["type"], &f["description"]["content"][1]["type"]),
        (&json!("doc"), &json!("bulletList"))
    );
    assert!(f["comment"]["comments"][0]["body"].to_string().contains("in Plumbline:"), "{f}");
    let all = b.s.there.lock().unwrap()["issues"].clone();
    let new = list(&all).iter().find(|i| i["fields"]["summary"] == "Print a receipt").expect("it is there");
    assert!(new["fields"]["description"].to_string().contains("After SHOP-2."));

    let mut f = there["fields"].clone();
    f["summary"] = json!("Show the whole price");
    b.change("issues", "102", json!({ "fields": f }));
    b.quiet();
    let t = b.o.tickets();
    assert_eq!((t.len(), &t["Show the whole price"]["id"]), (4, &json!(cost)));
    assert_eq!(said(&b.o, &format!("ticket:{cost}")), ["See `prices`"]);
    assert!(b.conflicts().is_empty(), "{:?}", b.conflicts());
}

/// What each side says about every ticket, field by field.
fn differences(b: &Both) -> BTreeSet<(String, String)> {
    let arrived = b.all::<::import::model::Arrived>();
    let there = b.s.there.lock().unwrap().clone();
    let here: BTreeMap<String, Value> =
        b.o.tickets().into_values().map(|t| (format!("ticket:{}", text(&t["id"])), t)).collect();
    let mut out = BTreeSet::new();
    let mut seen = 0;
    for a in arrived.iter().filter(|a| a.what == ::import::item::What::Ticket) {
        let (ours, theirs) = (&here[&a.subject], list(&there["issues"]).iter().find(|i| i["id"] == *a.key).unwrap());
        seen += 1;
        if ours["title"] != theirs["title"] {
            out.insert((a.key.clone(), "title".into()));
        }
        let priority = ours["priority"].as_u64().unwrap() + 1;
        if theirs["priority"].as_u64().unwrap() != priority && theirs["priority"] != 0 {
            out.insert((a.key.clone(), "priority".into()));
        }
        // Every comment is on both sides once.
        let mut said_here = Vec::new();
        for m in list(&b.o.ok("chat.read", json!({ "conversation": a.subject }))["messages"]) {
            said_here.push(text(&m["text"]));
            if !m["thread"].is_null() {
                said_here.extend(said(&b.o, &format!("thread:{}", text(&m["id"]))));
            }
        }
        let of = |c: &&Value| c["issue"]["id"] == theirs["id"];
        let mut said_there: Vec<String> = list(&there["comments"])
            .iter()
            .filter(of)
            .map(|c| ::import::services::send::unsigned(&text(&c["body"])))
            .collect();
        said_here.sort();
        said_there.sort();
        if a.key.starts_with("i-") && a.key != "i-1" || !a.key.starts_with("i-") {
            assert_eq!(said_here, said_there, "{}", a.key);
        } else {
            assert_eq!(said_here.len(), said_there.len(), "{}", a.key);
        }
    }
    assert_eq!(seen, here.len(), "a ticket is only here");
    let mine = |i: &&Value| i["team"] == "ENG" && i["trashed"] != true;
    assert_eq!(seen, list(&there["issues"]).iter().filter(mine).count(), "a ticket is only there");
    out
}

#[test]
fn whatever_people_do_on_both_sides_both_say_the_same_or_it_is_shown() {
    for seed in 0..24 {
        let mut r = Rng(seed);
        let b =
            Both::new(if seed % 2 == 0 { Arc::new(MemStore::default()) } else { Arc::new(FaultyStore::new(seed, 5)) });
        b.s.faults.store(if seed % 4 > 1 { 20 } else { 0 }, Ordering::Relaxed);
        for n in 0..40 {
            let all: Vec<Value> = b.o.tickets().into_values().collect();
            let ticket = all[r.below(all.len())]["id"].clone();
            let issue = {
                let there = b.s.there.lock().unwrap();
                let mine: Vec<&Value> =
                    list(&there["issues"]).iter().filter(|i| i["team"] == "ENG" && i["trashed"] != true).collect();
                text(&mine[r.below(mine.len())]["id"])
            };
            let now = at(b.o.now.get());
            match r.below(9) {
                0 => drop(b.o.ok("tickets.update", json!({ "ticket": ticket, "title": format!("Ours {n}") }))),
                1 => drop(b.o.ok("tickets.update", json!({ "ticket": ticket, "priority": r.below(4) }))),
                2 => drop(b.o.ok(
                    "chat.post",
                    json!({ "conversation": format!("ticket:{}", text(&ticket)), "text": format!("Said here {n}") }),
                )),
                3 => {
                    let t = b.o.ok("tickets.create", json!({ "team": "core", "title": format!("Made here {n}") }));
                    b.o.ok(
                        "chat.post",
                        json!({ "conversation": format!("ticket:{}", text(&t["id"])), "text": format!("With it {n}") }),
                    );
                }
                4 | 5 => b.change("issues", &issue, json!({ "title": format!("Theirs {n}") })),
                6 => b.change("issues", &issue, json!({ "priority": 1 + r.below(4) })),
                7 => {
                    let c = json!({ "id": format!("n-{n}"), "createdAt": now, "updatedAt": now, "issue": { "id": issue }, "body": format!("Said there {n}") });
                    b.s.there.lock().unwrap()["comments"].as_array_mut().unwrap().push(c);
                }
                _ => {
                    let mut i = b.there("issues", "i-4");
                    i.as_object_mut().unwrap().extend(
                        json!({ "id": format!("m-{n}"), "identifier": format!("ENG-{}", 1000 + n), "title": format!("Made there {n}"), "createdAt": now, "updatedAt": now })
                            .as_object().unwrap().clone(),
                    );
                    b.s.there.lock().unwrap()["issues"].as_array_mut().unwrap().push(i);
                }
            }
            for _ in 0..r.below(40) {
                b.tick([20, 1000, 9000][r.below(3)]);
            }
        }
        b.quiet();
        let shown: BTreeSet<_> = b.conflicts().iter().map(|c| (text(&c["key"]), text(&c["field"]))).collect();
        assert_eq!(differences(&b), shown, "seed {seed}: {}", b.state());
        for c in b.conflicts() {
            let take = if r.one_in(2) { "ours" } else { "theirs" };
            b.o.ok(
                "imports.settle_conflict",
                json!({ "import": b.import, "key": c["key"], "field": c["field"], "take": take }),
            );
        }
        b.quiet();
        assert!(differences(&b).is_empty() && b.conflicts().is_empty(), "seed {seed}");
    }
}
