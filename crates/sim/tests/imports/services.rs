//! Linear and Jira, as far as an import asks them: made up from what they document, in pages of
//! two, and out of order and out of breath now and then.

use super::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use workflows::outside::{Answer, Ask, Network, Outside, Unanswered};
use workflows::vault::Vault;

const KEY: &str = "a key that nobody may see";

/// Calls until the next one that goes wrong, and what is there.
pub struct Service {
    pub there: Mutex<Value>,
    calls: Mutex<u32>,
    /// Three in this many calls go wrong. None if it is 0.
    pub faults: AtomicU64,
    /// Every key that arrived, with where it was sent.
    pub keys: Mutex<BTreeSet<(String, String)>>,
    /// What time it is there.
    pub clock: AtomicU64,
}
/// In place of how often something goes wrong: nobody is there.
const AWAY: u64 = 1;
fn answer(status: u16, body: &Value) -> Answer {
    Answer {
        status,
        media: "application/json".into(),
        body: if body.is_null() { String::new() } else { body.to_string() },
        ..Answer::default()
    }
}
impl Service {
    pub fn new(there: Value, faults: bool) -> Arc<Self> {
        Arc::new(Service {
            there: Mutex::new(there),
            calls: Mutex::new(0),
            faults: if faults { 7 } else { 0 }.into(),
            keys: Mutex::default(),
            clock: AtomicU64::new(0),
        })
    }
    pub fn org(self: &Arc<Self>) -> Org {
        self.on(Arc::new(MemStore::default()))
    }
    pub fn on(self: &Arc<Self>, store: Arc<dyn Store>) -> Org {
        let engine = app::engine(store, Files::memory());
        Org::with(engine.with(Vault::new(vec![[7; 32]]).unwrap()).with(Outside(self.clone())))
    }
    fn linear(&self, body: &Value) -> Value {
        let query = text(&body["query"]);
        let v = &body["variables"];
        if let Some(done) = in_step::linear(self, &query, v) {
            return json!({ "data": done });
        }
        let parts = ["projects", "cycles", "issues", "comments", "issueRelations"];
        let part = parts.iter().find(|p| query.contains(&format!("{{ {p}(first"))).expect("a part");
        let from: usize = body["variables"]["after"].as_str().map_or(0, |s| s.parse().unwrap());
        let teams = &body["variables"]["teams"];
        let there = self.there.lock().unwrap();
        let of = |n: &&Value| {
            (teams.is_null() || n["team"].is_null() || list(teams).contains(&n["team"]))
                && (v["id"].is_null() || v["id"] == n["id"])
                && v["since"].as_str().is_none_or(|s| n["updatedAt"].as_str().unwrap_or_default() > s)
        };
        let all: Vec<Value> = list(&there[*part]).iter().filter(of).cloned().collect();
        let nodes: Vec<Value> = all.iter().skip(from).take(2).cloned().collect();
        let info = json!({ "hasNextPage": from + 2 < all.len(), "endCursor": (from + 2).to_string() });
        json!({ "data": { *part: { "nodes": nodes, "pageInfo": info } } })
    }
    fn jira(&self, path: &str, ask: &Ask) -> (u16, Value) {
        if let Some(a) = in_step::jira(self, path, ask) {
            return a;
        }
        let there = self.there.lock().unwrap();
        if path == "/rest/api/3/search/jql" {
            let body: Value = serde_json::from_str(ask.body.as_deref().unwrap()).unwrap();
            let jql = text(&body["jql"]);
            let from: usize = body["nextPageToken"].as_str().map_or(0, |s| s.parse().unwrap());
            let mut all = list(&there["issues"]).clone();
            match jql.strip_suffix(" ORDER BY created ASC, key ASC").expect("an order").split_once(" = ") {
                Some((_, id)) => all.retain(|i| i["id"] == id),
                // What did not change does no harm.
                None => assert!(jql.starts_with("project in (\"SHOP\")"), "{jql}"),
            }
            let next = (from + 2 < all.len()).then(|| (from + 2).to_string());
            let issues: Vec<_> = all.iter().skip(from).take(2).collect();
            return (200, json!({ "issues": issues, "nextPageToken": next }));
        }
        there.get(path).map_or((404, json!({})), |v| (200, v.clone()))
    }
}
impl Network for Service {
    fn call(&self, ask: &Ask) -> Result<Answer, Unanswered> {
        let mut calls = self.calls.lock().unwrap();
        *calls += 1;
        let faults = self.faults.load(Ordering::Relaxed);
        if faults == AWAY {
            return Err(Unanswered { may_have_arrived: false, why: "There is no host with that name.".into() });
        }
        if faults > 0 {
            match Rng(u64::from(*calls)).roll() % faults {
                1 => return Ok(answer(429, &json!({ "errors": [{ "extensions": { "code": "RATELIMITED" } }] }))),
                3 => return Err(Unanswered { may_have_arrived: true, why: "The line went dead.".into() }),
                4 => return Ok(answer(502, &json!("a gateway"))),
                _ => {}
            }
        }
        let rest = ask.url.strip_prefix("https://").unwrap();
        let (host, path) = rest.split_at(rest.find('/').unwrap());
        let key = ask.headers["Authorization"].clone();
        self.keys.lock().unwrap().insert((host.into(), key.clone()));
        if host == "api.linear.app" {
            if key != KEY {
                let e = json!({ "message": "no", "extensions": { "code": "AUTHENTICATION_ERROR" } });
                return Ok(answer(401, &json!({ "errors": [e] })));
            }
            let body = serde_json::from_str(ask.body.as_deref().unwrap()).unwrap();
            return Ok(answer(200, &self.linear(&body)));
        }
        let (status, body) = self.jira(path, ask);
        Ok(answer(status, &body))
    }
}

pub fn linear() -> Value {
    let ada = json!({ "id": "u-ada", "name": "Ada", "email": "ada@shop.example" });
    let none = Value::Null;
    let issue = |id: &str, name: &str, title: &str, state: (&str, &str), more: Value| {
        let mut i = json!({
            "id": id, "identifier": name, "previousIdentifiers": [], "url": format!("https://linear.app/shop/issue/{name}/x"),
            "title": title, "description": "", "priority": 0, "estimate": none, "dueDate": none,
            "createdAt": "2026-01-02T03:04:05.000Z", "state": { "type": state.0, "name": state.1 },
            "labels": { "nodes": [] }, "creator": ada, "attachments": { "nodes": [] }, "team": "ENG",
        });
        i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        i
    };
    let comment = |id: &str, at: &str, body: &str, parent: Value| json!({ "id": id, "createdAt": at, "body": body, "parentId": parent, "issue": { "id": "i-1" }, "user": ada });
    json!({
        "projects": [{
            "id": "p-1", "name": "Faster checkout", "url": "https://linear.app/shop/project/faster",
            "description": "Pay in one step.", "content": "Starts with ENG-1.", "createdAt": "2025-12-01T00:00:00.000Z",
            "startDate": "2026-01-01", "targetDate": "2026-03-31", "status": { "type": "started" },
            "creator": ada, "lead": ada,
            "projectMilestones": { "nodes": [{ "id": "m-1", "name": "Beta", "targetDate": "2026-02-01" }] },
        }],
        // The latest first, as they come.
        "cycles": [
            { "id": "c-8", "number": 8, "name": null, "startsAt": "2026-01-15T00:00:00.000Z",
              "endsAt": "2026-01-29T00:00:00.000Z", "createdAt": "2025-12-01T00:00:00.000Z" },
            { "id": "c-7", "number": 7, "name": "New year", "startsAt": "2026-01-01T00:00:00.000Z",
              "endsAt": "2026-01-15T00:00:00.000Z", "createdAt": "2025-12-02T00:00:00.000Z" },
        ],
        "issues": [
            issue("i-3", "ENG-3", "Old way to pay", ("duplicate", "Duplicate"),
                json!({ "canceledAt": "2026-01-09T00:00:00.000Z" })),
            issue("i-1", "ENG-1", "Pay in one step", ("completed", "Shipped"), json!({
                "description": "Replaces https://linear.app/shop/issue/OLD-9/way and see ENG-2, not ENG-22.",
                "priority": 1, "estimate": 3, "completedAt": "2026-01-10T00:00:00.000Z",
                "previousIdentifiers": ["OLD-9"], "labels": { "nodes": [{ "name": "Checkout" }] },
                "project": { "id": "p-1" }, "projectMilestone": { "id": "m-1" }, "cycle": { "id": "c-7" },
                "attachments": { "nodes": [{ "title": "Design", "url": "https://design.example/1" }] },
            })),
            issue("i-2", "ENG-2", "Show what it costs", ("unstarted", "Todo"), json!({
                "description": "![a](https://uploads.linear.app/1)", "priority": 4,
                "project": { "id": "p-1" }, "parent": { "id": "i-1" }, "cycle": { "id": "c-8" },
            })),
            issue("i-4", "ENG-4", "Choose a bank", ("backlog", "Later"), json!({})),
            issue("i-9", "OPS-1", "Of another team", ("unstarted", "Todo"), json!({ "team": "OPS" })),
            issue("i-8", "ENG-8", "Thrown away", ("unstarted", "Todo"), json!({ "trashed": true })),
        ],
        "comments": [
            comment("k-3", "2026-01-05T00:00:00.000Z", "A reply to a reply", json!("k-2")),
            comment("k-2", "2026-01-04T00:00:00.000Z", "A reply", json!("k-1")),
            comment("k-1", "2026-01-03T00:00:00.000Z", "Works, thanks to ENG-2", Value::Null),
            comment("k-4", "2026-01-06T00:00:00.000Z", "Last word", Value::Null),
        ],
        "issueRelations": [
            { "id": "r-1", "type": "blocks", "createdAt": "2026-01-02T03:04:05.000Z",
              "issue": { "id": "i-4", "team": { "key": "ENG" } }, "relatedIssue": { "id": "i-2" } },
            { "id": "r-2", "type": "duplicate", "createdAt": "2026-01-02T03:04:05.000Z",
              "issue": { "id": "i-3", "team": { "key": "ENG" } }, "relatedIssue": { "id": "i-1" } },
        ],
    })
}
pub fn started(o: &Org, input: Value) -> Value {
    let i = o.ok("imports.start", input);
    o.settle();
    o.ok("imports.get", json!({ "import": i["id"] }))
}
pub fn eng() -> Value {
    json!({ "from": "linear", "team": "core", "key": KEY, "within": ["ENG"] })
}
/// What is said about a ticket, in its order, with the threads under it.
pub fn said(o: &Org, conversation: &str) -> Vec<String> {
    let all = o.ok("chat.read", json!({ "conversation": conversation }));
    list(&all["messages"]).iter().map(|m| text(&m["text"])).collect()
}

#[test]
fn all_of_a_team_in_linear_arrives_though_the_service_fails_most_of_the_time() {
    let s = Service::new(linear(), true);
    let o = s.org();
    let i = started(&o, eng());
    assert_eq!(i["state"], "ready", "{i}");
    let i = o.write(&i["id"]);
    let t = o.tickets();
    assert_eq!(
        t.keys().collect::<Vec<_>>(),
        ["Choose a bank", "Old way to pay", "Pay in one step", "Show what it costs"]
    );
    let (pay, cost, old) = (&t["Pay in one step"], &t["Show what it costs"], &t["Old way to pay"]);
    let (pay_id, cost_id) = (text(&pay["id"]), text(&cost["id"]));
    let first = format!("Replaces ticket:{pay_id} and see ticket:{cost_id}, not ENG-22.");
    assert_eq!(text(&pay["description"]), format!("{first}\n\n## Links\n\n- [Design](https://design.example/1)"));
    assert_eq!((&pay["priority"], &pay["estimate"], &pay["category"]), (&json!(0), &json!(3), &json!("done")));
    assert_eq!((&pay["created_at"], &pay["labels"]), (&json!(JANUARY_2), &json!(["checkout"])));
    assert_eq!((&cost["priority"], &cost["parent"]), (&json!(3), &json!(pay_id)));
    assert_eq!((&cost["waiting"], &t["Choose a bank"]["category"]), (&json!(true), &json!("backlog")));
    assert_eq!((&old["category"], &old["duplicate_of"]), (&json!("duplicate"), &json!(pay_id)));

    let project = o.ok("projects.get", json!({ "project": pay["project"] }));
    let project = if project["project"].is_object() { &project["project"] } else { &project };
    assert_eq!((&project["name"], &project["state"]), (&json!("Faster checkout"), &json!("active")));
    assert_eq!(project["goal"], format!("Pay in one step.\n\nStarts with ticket:{pay_id}."));
    assert_eq!(project["milestones"][0]["name"], "Beta");
    assert_eq!((&pay["milestone"], &cost["project"]), (&project["milestones"][0]["id"], &pay["project"]));
    let cycle = o.ok("cycles.get", json!({ "cycle": pay["cycle"] }));
    assert_eq!(
        (&cycle["start"], &cycle["end"], &cycle["number"]),
        (&json!("2026-01-01"), &json!("2026-01-14"), &json!(7))
    );
    assert_eq!((&cycle["ended"]["finished"], &cost["cycle"]), (&json!(1), &json!("core-8")));

    assert_eq!(
        said(&o, &format!("ticket:{pay_id}")),
        [format!("Works, thanks to ticket:{cost_id}"), "Last word".into()]
    );
    let all = o.ok("chat.read", json!({ "conversation": format!("ticket:{pay_id}") }));
    let root = text(&all["messages"][0]["id"]);
    assert_eq!(said(&o, &format!("thread:{root}")), ["A reply", "A reply to a reply"]);

    let missed = o.missed(&i["id"]);
    assert!(missed.iter().any(|m| m["key"] == "ENG-2" && m["part"] == "files"), "{missed:?}");
    assert_eq!(missed.len(), 1, "{missed:?}");

    // Twice is once, and what changed there is changed here.
    let mut there = linear();
    there["issues"][2]["title"] = json!("Show what it costs in all");
    there["cycles"][0]["endsAt"] = json!("2026-02-05T00:00:00.000Z");
    *s.there.lock().unwrap() = there;
    o.ok("imports.repeat", json!({ "import": i["id"] }));
    o.settle();
    let i = o.write(&i["id"]);
    let t = o.tickets();
    assert_eq!((t.len(), &t["Show what it costs in all"]["id"]), (4, &json!(cost_id)));
    assert_eq!(o.ok("cycles.get", json!({ "cycle": "core-8" }))["end"], "2026-02-04");
    assert_eq!(said(&o, &format!("thread:{root}")).len(), 2);
    assert_eq!(list(&o.ok("imports.conflicts", json!({ "import": i["id"] }))["items"]).len(), 0);
}

#[test]
fn a_service_that_cannot_be_reached_is_named_at_once_and_asked_again() {
    let s = Service::new(linear(), false);
    s.faults.store(AWAY, Ordering::Relaxed);
    let o = s.org();
    let i = o.ok("imports.start", eng());
    let now = || o.ok("imports.get", json!({ "import": i["id"] }));
    assert!(o.work());
    assert_eq!(now()["state"], "reading");
    assert!(text(&now()["problem"]).starts_with("There is no host with that name."), "{}", now());
    // It is not asked without a pause, and somebody can give up.
    assert!(!o.work());

    // It is back a little later. Nothing is left of the trouble.
    o.now.set(o.now.get() + 10_000);
    s.faults.store(0, Ordering::Relaxed);
    o.settle();
    assert_eq!((&now()["state"], &now()["problem"]), (&json!("ready"), &Value::Null));

    // Another time it stays away.
    s.faults.store(AWAY, Ordering::Relaxed);
    let began = o.now.get();
    o.ok("imports.repeat", json!({ "import": i["id"] }));
    o.settle();
    let i = now();
    assert_eq!(i["state"], "failed", "{i}");
    assert!(text(&i["problem"]).contains("tried for an hour"), "{i}");
    assert!(o.now.get() - began > 3_600_000);
}

#[test]
fn a_key_goes_only_to_its_service_and_nobody_reads_it_back() {
    let s = Service::new(linear(), false);
    let o = s.org();
    let i = started(&o, eng());
    o.write(&i["id"]);
    let went: Vec<_> = s.keys.lock().unwrap().iter().cloned().collect();
    assert_eq!(went, [("api.linear.app".to_owned(), KEY.to_owned())]);
    for op in ["imports.get", "imports.items", "imports.people", "imports.missed"] {
        assert!(!o.ok(op, json!({ "import": i["id"] })).to_string().contains(KEY), "{op}");
    }
    assert!(!o.ok("imports.list", json!({})).to_string().contains(KEY));
    // Nor is it in the log, whoever reads that.
    let look = |v: &View| {
        v.as_system("a test looks at everything", |v| {
            Ok(v.list::<::import::model::Key>(&(), None, usize::MAX)?
                .items
                .into_iter()
                .map(|k| k.sealed)
                .collect::<Vec<_>>())
        })
    };
    let kept = o.engine.look("r", Actor::nobody("system"), o.now.get(), look).unwrap().0;
    assert!(kept.len() == 1 && !kept[0].contains(KEY));

    // The same teams again would come twice.
    assert!(o.no("imports.start", eng()).contains("Repeat"));
    let wrong = json!({ "from": "linear", "team": "core", "key": "wrong", "within": ["OPS"] });
    let i = started(&o, wrong);
    assert_eq!(i["state"], "failed");
    assert!(text(&i["problem"]).contains("does not accept this key"), "{i}");
}

pub fn jira() -> Value {
    let ada = json!({ "accountId": "1", "displayName": "Ada", "emailAddress": "Ada@shop.example" });
    let words = |t: &str| json!({ "type": "doc", "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": t }] }] });
    let issue = |id: &str, key: &str, title: &str, status: (&str, &str), more: Value| {
        let mut f = json!({
            "summary": title, "created": "2026-01-02T03:04:05.000+0000", "creator": ada, "project": { "id": "10" },
            "status": { "name": status.1, "statusCategory": { "key": status.0 } }, "issuetype": { "name": "Story" },
            "priority": { "name": "High" }, "labels": [], "components": [], "fixVersions": [], "issuelinks": [],
            "comment": { "comments": [], "total": 0 },
        });
        f.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        json!({ "id": id, "key": key, "fields": f })
    };
    let second = json!({ "id": "102", "key": "SHOP-2" });
    json!({
        "/rest/api/3/project/search?startAt=0&maxResults=20&expand=description,lead&keys=SHOP":
            { "values": [{ "id": "10", "key": "SHOP", "name": "The shop", "description": "Sell things.", "lead": ada }], "isLast": true },
        "/rest/api/3/project/SHOP/versions": [{ "id": "77", "name": "2.0", "releaseDate": "2026-02-01" }],
        "/rest/agile/1.0/board?type=scrum&startAt=0&maxResults=1":
            { "values": [{ "id": 5, "location": { "projectKey": "SHOP" } }], "isLast": true },
        "/rest/agile/1.0/board/5/sprint?startAt=0&maxResults=50": { "isLast": true, "values": [
            { "id": 2, "name": "Sprint 2", "startDate": "2026-01-15T09:00:00.000Z", "endDate": "2026-01-29T09:00:00.000Z" },
            { "id": 1, "name": "Sprint 1", "startDate": "2026-01-01T09:00:00.000Z", "endDate": "2026-01-15T09:00:00.000Z" },
            { "id": 3, "name": "Sprint 3" },
        ]},
        "/rest/api/3/field": [
            { "id": "customfield_1", "name": "Sprint", "schema": { "custom": "com.pyxis.greenhopper.jira:gh-sprint" } },
            { "id": "customfield_2", "name": "Story Points", "schema": { "custom": "x:float" } },
        ],
        "/rest/api/3/issue/101/comment?startAt=0&maxResults=50": { "comments": [
            { "id": "1", "author": ada, "created": "2026-01-03T00:00:00.000+0000", "body": words("First, for SHOP-2") },
            { "id": "2", "author": ada, "created": "2026-01-04T00:00:00.000+0000", "body": words("Second") },
        ]},
        "issues": [
            issue("101", "SHOP-1", "Pay in one step", ("done", "Done"), json!({
                "description": words("See https://shop.atlassian.net/browse/SHOP-2."), "customfield_2": 5.0,
                "customfield_1": [{ "id": 1 }], "fixVersions": [{ "id": "77" }], "resolution": { "name": "Done" },
                "resolutiondate": "2026-01-10T00:00:00.000+0000", "components": [{ "name": "Checkout" }],
                "issuelinks": [
                    { "id": "1", "type": { "name": "Blocks", "outward": "blocks" }, "outwardIssue": { "id": "103" } },
                    { "id": "2", "type": { "name": "Causes", "outward": "causes" }, "outwardIssue": second },
                ],
                "comment": { "comments": [], "total": 2 },
            })),
            issue("102", "SHOP-2", "Show what it costs", ("indeterminate", "In Review"), json!({
                "parent": { "id": "101" }, "customfield_1": [{ "id": 1 }, { "id": 2 }], "attachment": [{ "id": "1" }],
            })),
            issue("103", "SHOP-3", "Take cheques", ("done", "Closed"), json!({
                "resolution": { "name": "Won't Do" }, "resolutiondate": "2026-01-10T00:00:00.000+0000",
            })),
        ],
    })
}

#[test]
fn all_of_a_project_in_jira_arrives() {
    let s = Service::new(jira(), true);
    let o = s.org();
    let start = json!({
        "from": "jira", "team": "core", "address": "shop.atlassian.net/jira/software", "user": "ada@shop.example",
        "key": KEY, "within": ["SHOP"],
    });
    let i = started(&o, start);
    assert_eq!(i["state"], "ready", "{i}");
    let i = o.write(&i["id"]);
    let t = o.tickets();
    let (pay, cost, cheques) = (&t["Pay in one step"], &t["Show what it costs"], &t["Take cheques"]);
    let (pay_id, cost_id) = (text(&pay["id"]), text(&cost["id"]));
    assert_eq!(pay["description"], format!("See ticket:{cost_id}."));
    assert_eq!((&pay["estimate"], &pay["labels"], &pay["priority"]), (&json!(5), &json!(["checkout"]), &json!(1)));
    assert_eq!((&pay["cycle"], &cost["cycle"]), (&json!("core-1"), &json!("core-2")));
    assert_eq!((&cheques["category"], &cheques["reason"]), (&json!("cancelled"), &json!("Won't Do")));
    assert_eq!((&cost["parent"], &pay["milestone"].is_string()), (&json!(pay_id), &true));
    assert_eq!(said(&o, &format!("ticket:{pay_id}")), [format!("First, for ticket:{cost_id}"), "Second".into()]);
    let missed: BTreeSet<_> =
        o.missed(&i["id"]).iter().map(|m| (text(&m["key"]), text(&m["why"])[..20].to_owned())).collect();
    let of = |k: &str| missed.iter().filter(|m| m.0 == k).count();
    assert_eq!((of("Sprint 3"), of("SHOP-1"), of("SHOP-2"), missed.len()), (1, 1, 1, 3), "{missed:?}");
    let host = |(h, _): &(String, String)| h == "shop.atlassian.net";
    assert!(s.keys.lock().unwrap().iter().all(host));
}
