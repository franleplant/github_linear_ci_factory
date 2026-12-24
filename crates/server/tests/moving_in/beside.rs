//! ADM-7: a repository of GitHub that is kept in step with the one here while people work in both.

use super::*;

/// What GitHub has, and what it does when it is told to change it.
#[derive(Default)]
struct Hub {
    issues: Vec<Value>,
    pulls: Vec<Value>,
    comments: usize,
}
fn at() -> String {
    import::services::moment(server::now())
}
fn page(nodes: Vec<Value>) -> Value {
    json!({ "nodes": nodes, "pageInfo": { "hasNextPage": false, "endCursor": null } })
}
fn owner() -> Value {
    json!({ "__typename": "User", "login": "ada", "name": "Ada L" })
}
impl Hub {
    fn issue(&mut self, title: &str, body: &str) -> u64 {
        let n = self.next();
        self.issues.push(json!({
            "id": format!("I_{n}"), "number": n, "title": title, "body": body, "url": format!("https://github.com/acme/shop/issues/{n}"),
            "createdAt": at(), "updatedAt": at(), "closedAt": null, "state": "OPEN", "stateReason": null, "author": owner(),
            "assignees": { "nodes": [] }, "labels": { "nodes": [] }, "milestone": null, "issueType": null, "parent": null,
            "duplicateOf": null, "blockedBy": { "nodes": [] }, "comments": page(vec![]),
        }));
        n
    }
    fn next(&self) -> u64 {
        1 + (self.issues.len() + self.pulls.len()) as u64
    }
    fn pull(&mut self, title: &str, body: &str, branch: &str, head: &str) -> u64 {
        let n = self.next();
        self.pulls.push(json!({
            "id": format!("PR_{n}"), "number": n, "title": title, "body": body, "url": format!("https://github.com/acme/shop/pull/{n}"),
            "createdAt": at(), "updatedAt": at(), "closedAt": null, "mergedAt": null, "state": "OPEN", "isDraft": false,
            "isCrossRepository": false, "author": owner(), "mergedBy": null, "mergeCommit": null, "baseRefName": "main",
            "headRefName": branch, "headRefOid": head, "headRepositoryOwner": { "login": "acme" }, "reviewRequests": { "nodes": [] },
            "closingIssuesReferences": { "nodes": [] }, "comments": page(vec![]), "reviews": page(vec![]), "reviewThreads": page(vec![]),
        }));
        n
    }
    fn any(&mut self, find: impl Fn(&Value) -> bool) -> Option<&mut Value> {
        self.issues.iter_mut().chain(&mut self.pulls).find(|x| find(x))
    }
    fn numbered(&mut self, n: u64) -> &mut Value {
        self.any(|x| x["number"] == n).unwrap()
    }
    fn change(&mut self, n: u64, what: Value) {
        let x = self.numbered(n);
        x.as_object_mut().unwrap().extend(what.as_object().unwrap().clone());
        x["updatedAt"] = json!(at());
    }
    fn say(&mut self, on: &str, body: &str) -> String {
        self.comments += 1;
        let id = format!("IC_{}", self.comments);
        let c = json!({ "__typename": "IssueComment", "id": id, "body": body, "url": "u", "createdAt": at(), "author": owner() });
        let x = self.any(|x| x["id"] == on).unwrap();
        x["comments"]["nodes"].as_array_mut().unwrap().push(c);
        x["updatedAt"] = json!(at());
        id
    }
    fn rest(&mut self, there: &Path, method: &str, path: &str, body: &Value) -> Value {
        match (method, path) {
            (_, "/users/ada") => json!({ "login": "ada", "name": "Ada L", "email": "ada@shop.example" }),
            (_, p) if p.starts_with("/repos/acme/shop/releases") => json!([]),
            ("POST", "/repos/acme/shop/issues") => {
                let n = self.issue(body["title"].as_str().unwrap(), body["body"].as_str().unwrap());
                json!({ "number": n })
            }
            ("POST", "/repos/acme/shop/pulls") => {
                let branch = body["head"].as_str().unwrap();
                let head = git_in(there, &["rev-parse", branch]);
                let n = self.pull(body["title"].as_str().unwrap(), body["body"].as_str().unwrap(), branch, &head);
                json!({ "number": n })
            }
            ("PATCH", p) => {
                let n: u64 = p.rsplit('/').next().unwrap().parse().unwrap();
                let mut what = body.clone();
                if let Some(s) = body["state"].as_str() {
                    what["state"] = json!(s.to_uppercase());
                    what["closedAt"] = if s == "closed" { json!(at()) } else { Value::Null };
                }
                self.change(n, what);
                json!({ "number": n })
            }
            other => panic!("nobody asks for {other:?}"),
        }
    }
    fn graph(&mut self, at: &str, q: &str, v: &Value) -> Value {
        let number = |q: &str, kind: &str| -> Option<u64> {
            q.split_once(&format!("it: {kind}(number: "))?.1.split(')').next()?.parse().ok()
        };
        let one = |all: &Vec<Value>, n: u64| all.iter().find(|x| x["number"] == n).cloned();
        let repository = |x: Value| json!({ "repository": x });
        if q.contains("addComment(") {
            let id = self.say(v["on"].as_str().unwrap(), v["body"].as_str().unwrap());
            return json!({ "addComment": { "commentEdge": { "node": { "id": id } } } });
        }
        if q.contains("issueOrPullRequest(") {
            return repository(json!({ "issueOrPullRequest": self.numbered(v["n"].as_u64().unwrap()) }));
        }
        if q.contains("node(id: $id)") {
            let all = self.issues.iter().chain(&self.pulls).flat_map(|x| x["comments"]["nodes"].as_array().unwrap());
            return json!({ "node": all.clone().find(|c| c["id"] == v["id"]) });
        }
        if let Some(n) = number(q, "issue") {
            return repository(json!({ "it": one(&self.issues, n) }));
        }
        if let Some(n) = number(q, "pullRequest") {
            return repository(json!({ "it": one(&self.pulls, n) }));
        }
        if q.contains("hasWikiEnabled") {
            return repository(
                json!({ "name": "shop", "description": "Sells bread", "url": format!("{at}/shop"), "createdAt": NEVER, "isPrivate": true, "isArchived": false, "isEmpty": false, "hasWikiEnabled": false, "discussions": { "totalCount": 0 } }),
            );
        }
        repository(match () {
            () if q.contains("milestones(first") => json!({ "milestones": page(vec![]) }),
            () if q.contains("pullRequests(first") => json!({ "pullRequests": page(self.pulls.clone()) }),
            () => json!({ "issues": page(self.issues.clone()) }),
        })
    }
}

impl Site {
    /// Works until this is so.
    fn until_so(&self, what: &str, so: impl Fn() -> bool) {
        let began = Instant::now();
        while !so() {
            assert!(
                began.elapsed() < Duration::from_secs(100),
                "not {what}: {} {}",
                self.ask("imports.list", json!({})),
                json!(self.all::<import::model::Line>())
            );
            let r = self.engine.registry();
            let mut did = self.mirrors.work("acme").unwrap();
            for w in r.workers.keys().filter(|w| w.starts_with("imports: ")) {
                did |= r.workers[w](&self.engine, "acme", server::now()).unwrap();
            }
            for t in r.timers.keys().filter(|t| t.starts_with("imports.")) {
                did |= self.engine.ring("acme", t, server::now()).unwrap();
            }
            if !did {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
    fn no(&self, op: &str, input: Value) -> String {
        match world::ask(&self.engine, "acme", &self.boss, op, input, None, server::now()) {
            Err(kernel::Fault::Refused(r)) => r.message,
            other => panic!("{op}: {other:?}"),
        }
    }
    /// Commits a file to a new branch, as the editor does.
    fn propose(&self, branch: &str, file: &str) -> String {
        let main = self.ask("code.commits", json!({ "repo": "shop", "at": "main" }))["items"][0]["id"].clone();
        let change = json!([{ "do": "add", "path": file, "text": "new\n" }]);
        let e = json!({ "repo": "shop", "from": main, "new_branch": branch, "message": format!("Add {file}"), "changes": change });
        self.ask("code.edit", e)["commit"].as_str().unwrap().to_owned()
    }
}

#[test]
fn a_repository_is_worked_on_here_and_on_github_at_once() {
    let s = Site::new();
    let c = commits(&s, "refs/pull/*/head");
    let there = s.folder.join("there/shop.git");
    git_in(&there, &["config", "http.receivepack", "true"]);
    let hub = Arc::new(Mutex::new(Hub::default()));
    let cake = hub.lock().unwrap().issue("Sell cake", "");
    let (h, web, folder) = (hub.clone(), s.at.clone(), there.clone());
    s.says(move |ask| {
        let body: Value = ask.body.as_deref().map_or(Value::Null, |b| serde_json::from_str(b).unwrap());
        let mut h = h.lock().unwrap();
        let path = ask.url.strip_prefix("https://api.github.com").unwrap();
        if path == "/graphql" {
            let data = h.graph(&web, body["query"].as_str().unwrap(), &body["variables"]);
            return (200, json!({ "data": data }));
        }
        (200, h.rest(&folder, &ask.method, path, &body))
    });
    let i = s.ask("imports.start", json!({ "from": "github", "team": "core", "key": KEY, "within": ["acme/shop"] }));
    let id = i["id"].clone();
    s.until(&id, "ready");
    s.begin(&id);
    s.ask("imports.keep_in_step", json!({ "import": id, "on": true }));
    let mirrors = || s.ask("code.mirrors", json!({ "repo": "shop" }));
    s.until_so("both ways", || {
        let m = mirrors();
        m.as_array().unwrap().len() == 2 && m.as_array().unwrap().iter().all(|m| m["state"] == "in_step")
    });

    // What began there is decided there.
    let main = json!({ "repo": "shop", "branch": "main", "from": c.merge, "message": "x", "changes": [{ "do": "add", "path": "x", "text": "x" }] });
    let why = s.no("code.edit", main);
    assert!(why.contains("is decided by localhost"), "{why}");

    // A branch and a pull request that begin here are there as well, with what is said.
    let head = s.propose("scales", "scales.txt");
    let p = s.ask("pulls.create", json!({ "repo": "shop", "branch": "scales", "title": "Weigh the bread", "description": format!("For {}.", "bakers") }));
    let subject = format!("pull:{}", p["pull"]["id"]);
    s.ask("chat.post", json!({ "conversation": subject, "text": "Which scales?" }));
    let on_hub = |title: &str| hub.lock().unwrap().any(|x| x["title"] == title).cloned();
    s.until_so("said there", || on_hub("Weigh the bread").is_some_and(|p| !p["comments"]["nodes"][0].is_null()));
    let pr = on_hub("Weigh the bread").unwrap();
    assert_eq!((&pr["headRefOid"], &pr["baseRefName"]), (&json!(head), &json!("main")));
    assert!(pr["body"].as_str().unwrap().starts_with("For bakers."), "{pr}");
    assert!(pr["comments"]["nodes"][0]["body"].as_str().unwrap().contains("Which scales?"));
    assert_eq!(git_in(&there, &["rev-parse", "scales"]), head);

    // Someone answers there, adds a commit to that branch, and changes an issue.
    {
        let mut h = hub.lock().unwrap();
        h.say(pr["id"].as_str().unwrap(), "The old ones");
        h.change(cake, json!({ "title": "Sell more cake" }));
    }
    let work = s.folder.join("work");
    git_in(&work, &["fetch", "-q", "../there/shop.git", "scales"]);
    git_in(&work, &["checkout", "-q", "--detach", "FETCH_HEAD"]);
    std::fs::write(work.join("scales.txt"), "old\n").unwrap();
    git_in(&work, &["commit", "-qam", "The old ones"]);
    git_in(&work, &["push", "-q", "../there/shop.git", "HEAD:scales"]);
    let next = git_in(&work, &["rev-parse", "HEAD"]);
    hub.lock().unwrap().change(pr["number"].as_u64().unwrap(), json!({ "headRefOid": next }));
    let pulls = || s.all::<pulls::Pull>().into_iter().find(|p| p.title == "Weigh the bread").unwrap();
    let said = || s.ask("chat.read", json!({ "conversation": subject }))["messages"].as_array().unwrap().len();
    // Something that changes here is told soon, and what is new there comes along.
    let nudge = |n: u32| {
        let cake = s.all::<tickets::model::Ticket>().into_iter().find(|t| t.title.contains("cake")).unwrap();
        s.ask("tickets.update", json!({ "ticket": cake.id, "estimate": n }));
    };
    nudge(1);
    s.until_so("here", || {
        let cake = s.all::<tickets::model::Ticket>().iter().any(|t| t.title == "Sell more cake");
        said() == 2 && cake && pulls().head.to_string() == next
    });

    // It is merged there, and so it is merged here.
    git_in(&work, &["checkout", "-qB", "main", &c.merge]);
    git_in(&work, &["merge", "-q", "--no-ff", "-m", "Merge scales", &next]);
    git_in(&work, &["push", "-q", "../there/shop.git", "main"]);
    let merge = git_in(&work, &["rev-parse", "HEAD"]);
    let done = json!({ "state": "MERGED", "mergedAt": at(), "closedAt": at(), "mergedBy": owner(), "mergeCommit": { "oid": merge } });
    hub.lock().unwrap().change(pr["number"].as_u64().unwrap(), done);
    nudge(2);
    s.until_so("merged", || pulls().state == pulls::State::Merged);
    assert_eq!(pulls().landed.unwrap().commit.to_string(), merge);
    let log = s.items("code.commits", json!({ "repo": "shop", "at": "main" }));
    assert_eq!(log[0]["id"], json!(merge));

    // The same name on both sides with different commits: neither is touched, and it is shown.
    s.propose("prices", "a.txt");
    git_in(&work, &["checkout", "-qB", "prices", &c.merge]);
    git_in(&work, &["commit", "-qm", "Other prices", "--allow-empty"]);
    let theirs = git_in(&work, &["rev-parse", "HEAD"]);
    git_in(&work, &["push", "-q", "../there/shop.git", "prices"]);
    s.until_so("shown", || mirrors().to_string().contains("it was changed there, and is left as it is"));
    assert_eq!(git_in(&there, &["rev-parse", "prices"]), theirs);

    // Once each, and no more after it ends.
    assert_eq!((s.all::<pulls::Pull>().len(), hub.lock().unwrap().pulls.len()), (1, 1));
    s.ask("imports.keep_in_step", json!({ "import": id, "on": false }));
    assert_eq!(mirrors(), json!([]));
    let main = json!({ "repo": "shop", "branch": "main", "from": merge, "message": "x", "changes": [{ "do": "add", "path": "x", "text": "x" }] });
    s.ask("code.edit", main);
}
