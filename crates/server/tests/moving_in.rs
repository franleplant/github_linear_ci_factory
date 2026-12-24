//! Repositories that move here from GitHub and GitLab with all that belongs to them (ADM-4, ADM-6):
//! the commits come from real Git over HTTP, and the services around it are made up from what they
//! document.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use axum::body::{Body, Bytes};
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use files::store::Files;
use githost::Host;
use kernel::store::MemStore;
use kernel::{Actor, Engine, View};
use serde_json::{Value, json};
use sim::world;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use workflows::outside::{Answer, Ask, Fetched, Network, Outside, Unanswered};
use workflows::vault::Vault;

#[path = "moving_in/beside.rs"]
mod beside;

const KEY: &str = "key-for-there";

fn git_in(folder: &Path, args: &[&str]) -> String {
    let who = ["-c", "user.name=Ada", "-c", "user.email=ada@shop.example", "-c", "init.defaultBranch=main"];
    let out = Command::new("git").args(who).args(args).current_dir(folder).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// Serves a folder of repositories to whoever has the key, as Git's own server does.
async fn serve(State(root): State<Arc<PathBuf>>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let header = |name: &str| parts.headers.get(name).and_then(|v| v.to_str().ok()).unwrap_or_default().to_owned();
    let want = identity::base64(format!("x-access-token:{KEY}").as_bytes());
    if header("authorization") != format!("Basic {want}") {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let body: Bytes = axum::body::to_bytes(body, 1 << 24).await.unwrap();
    let mut git = Command::new("git");
    git.arg("http-backend").env("GIT_PROJECT_ROOT", root.as_ref()).env("GIT_HTTP_EXPORT_ALL", "1");
    git.env("REQUEST_METHOD", parts.method.as_str()).env("PATH_INFO", parts.uri.path());
    git.env("QUERY_STRING", parts.uri.query().unwrap_or_default()).env("CONTENT_TYPE", header("content-type"));
    git.env("HTTP_CONTENT_ENCODING", header("content-encoding")).env("GIT_PROTOCOL", header("git-protocol"));
    git.env("CONTENT_LENGTH", body.len().to_string());
    let mut git = git.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut input = git.stdin.take().unwrap();
    std::thread::spawn(move || input.write_all(&body));
    let out = git.wait_with_output().unwrap().stdout;
    let at = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let mut answer = Response::builder();
    for line in String::from_utf8_lossy(&out[..at]).lines() {
        let (name, value) = line.split_once(": ").unwrap();
        answer = match name {
            "Status" => answer.status(value[..3].parse::<u16>().unwrap()),
            _ => answer.header(name, value),
        };
    }
    answer.body(Body::from(out[at + 4..].to_vec())).unwrap()
}

type Says = Box<dyn Fn(&Ask) -> (u16, Value) + Send>;
/// What the service says, and every key it was given, with where.
struct There {
    says: Mutex<Says>,
    keys: Mutex<BTreeSet<(String, String)>>,
}
impl There {
    fn heard(&self, ask: &Ask) {
        let host = ask.url.split('/').nth(2).unwrap().to_owned();
        let key = ask.headers.get("Authorization").cloned().unwrap_or_default();
        self.keys.lock().unwrap().insert((host, key));
    }
}
impl Network for There {
    fn call(&self, ask: &Ask) -> Result<Answer, Unanswered> {
        self.heard(ask);
        let (status, body) = self.says.lock().unwrap()(ask);
        Ok(Answer { status, media: "application/json".into(), body: body.to_string(), ..Answer::default() })
    }
    /// Files are somewhere else, as they are for GitHub.
    fn fetch(&self, ask: &Ask) -> Result<Fetched, Unanswered> {
        self.heard(ask);
        let there = ask.url.starts_with("https://files.example/");
        let location = (!there).then(|| "https://files.example/1".to_owned());
        let body = Box::new(std::io::Cursor::new(b"what people install".to_vec()));
        Ok(Fetched { status: if there { 200 } else { 302 }, location, body })
    }
}

struct Site {
    folder: PathBuf,
    /// Where Git finds the repositories there.
    at: String,
    engine: Arc<Engine>,
    boss: Actor,
    mirrors: server::mirror::Mirrors,
    there: Arc<There>,
    _runtime: tokio::runtime::Runtime,
}
impl Drop for Site {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
impl Site {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("moving-in-{}-{n}", std::process::id()));
        std::fs::create_dir_all(folder.join("there")).unwrap();
        let vault = || Vault::new(vec![[7; 32]]).unwrap();
        let mirroring = code::mirror::Mirroring { seals: Arc::new(server::mirror::Sealed(vault())), local: true };
        let says: Says = Box::new(|_| (404, json!({})));
        let there = Arc::new(There { says: Mutex::new(says), keys: Mutex::default() });
        let engine = app::engine(Arc::new(MemStore::default()), Files::directory(&folder.join("files")).unwrap());
        let engine = engine.with(vault()).with(mirroring).with(Outside(there.clone()));
        let engine = Arc::new(engine);
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, "acme").owner, "web") };
        let host = Arc::new(Host::new(engine.clone(), &folder.join("copies")).unwrap());
        let mirrors = server::mirror::Mirrors::new(engine.clone(), host, network::ToGit::new(BTreeSet::new(), true));
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        let at = format!("http://localhost:{}", listener.local_addr().unwrap().port());
        let app = axum::Router::new().fallback(serve).with_state(Arc::new(folder.join("there")));
        runtime.spawn(async { axum::serve(listener, app).await.unwrap() });
        Site { folder, at, engine, boss, mirrors: mirrors.unwrap(), there, _runtime: runtime }
    }
    fn says(&self, f: impl Fn(&Ask) -> (u16, Value) + Send + 'static) {
        *self.there.says.lock().unwrap() = Box::new(f);
    }
    fn ask(&self, op: &str, input: Value) -> Value {
        match world::ask(&self.engine, "acme", &self.boss, op, input, None, server::now()) {
            Ok(r) => r.output,
            Err(e) => panic!("{op}: {e:?}"),
        }
    }
    fn items(&self, op: &str, input: Value) -> Vec<Value> {
        self.ask(op, input)["items"].as_array().unwrap().clone()
    }
    fn all<R: kernel::Record>(&self) -> Vec<R> {
        let look = |v: &View| v.as_system("a test", |v| Ok(v.list::<R>(&(), None, usize::MAX)?.items));
        self.engine.look("acme", Actor::nobody("system"), server::now(), look).unwrap().0
    }
    fn import(&self, id: &Value) -> Value {
        self.ask("imports.get", json!({ "import": id }))
    }
    /// Works until the import is in this state.
    fn until(&self, id: &Value, state: &str) -> Value {
        let began = Instant::now();
        loop {
            let workers = ["imports: reading", "imports: files", "imports: writing"];
            let mut did = self.mirrors.work("acme").unwrap();
            for w in workers {
                did |= self.engine.registry().workers[w](&self.engine, "acme", server::now()).unwrap();
            }
            let i = self.import(id);
            if i["state"] == state {
                return i;
            }
            assert!(i["state"] != "failed" && began.elapsed() < Duration::from_secs(60), "{i}");
            if !did {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
    fn begin(&self, id: &Value) -> Value {
        self.ask("imports.begin", json!({ "import": id }));
        self.until(id, "done")
    }
}

/// A repository there, with a pull request that merged and two that did not.
struct Commits {
    first: String,
    merged: String,
    merge: String,
    open: String,
    closed: String,
}
fn commits(s: &Site, pulls: &str) -> Commits {
    let work = s.folder.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let g = |args: &[&str]| git_in(&work, args);
    let commit = |file: &str, text: &str| {
        std::fs::write(work.join(file), text).unwrap();
        g(&["add", "."]);
        g(&["commit", "-qm", &format!("Change {file}")]);
        g(&["rev-parse", "HEAD"])
    };
    g(&["init", "-q"]);
    let first = commit("till.txt", "one\ntwo\nthree\n");
    g(&["tag", "v1"]);
    g(&["checkout", "-qb", "sums"]);
    commit("sum.txt", "1 + 1\n");
    let merged = commit("till.txt", "one\n2\nthree\n");
    g(&["checkout", "-q", "main"]);
    g(&["merge", "-q", "--no-ff", "-m", "Merge sums", "sums"]);
    let merge = g(&["rev-parse", "HEAD"]);
    g(&["checkout", "-qb", "patch"]);
    let open = commit("from-a-fork.txt", "hello\n");
    g(&["checkout", "-qb", "gone", "main"]);
    let closed = commit("no.txt", "never mind\n");
    g(&["clone", "-q", "--bare", ".", "../there/shop.git"]);
    let there = s.folder.join("there/shop.git");
    git_in(&there, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    // Of those three, the service keeps the commits and no branch.
    for (n, c, branch) in [(2, &merged, "sums"), (3, &open, "patch"), (4, &closed, "gone")] {
        git_in(&there, &["update-ref", &pulls.replace('*', &n.to_string()), c]);
        git_in(&there, &["branch", "-qD", branch]);
    }
    Commits { first, merged, merge, open, closed }
}

const NEVER: &str = "2026-02-03T04:05:06Z";

/// GitHub, one thing on each page.
fn github(at: &str, c: &Commits, ask: &Ask) -> (u16, Value) {
    let ada = json!({ "__typename": "User", "login": "ada", "name": "Ada L" });
    let bob = json!({ "__typename": "User", "login": "bob", "name": null });
    let none = json!({ "nodes": [], "pageInfo": { "hasNextPage": false, "endCursor": null } });
    let all = |nodes: Value| json!({ "nodes": nodes, "pageInfo": { "hasNextPage": false, "endCursor": "x" } });
    let path = ask.url.strip_prefix("https://api.github.com").unwrap();
    match path {
        "/users/ada" => return (200, json!({ "login": "ada", "name": "Ada L", "email": "Ada@shop.example" })),
        "/users/bob" => return (200, json!({ "login": "bob", "name": null, "email": null })),
        "/repos/acme/shop/releases?per_page=5&page=1" => {
            let file = json!({ "url": "https://api.github.com/repos/acme/shop/releases/assets/7", "name": "shop.tar", "size": 19 });
            return (
                200,
                json!([
                    { "id": 1, "tag_name": "v1", "name": "First", "body": "See #1.", "html_url": "https://github.com/acme/shop/releases/v1", "draft": false, "prerelease": false, "created_at": NEVER, "published_at": NEVER, "author": { "login": "ada" }, "assets": [file] },
                    { "id": 2, "tag_name": "v9", "name": "", "body": "", "html_url": "x", "draft": false, "prerelease": false, "created_at": NEVER, "published_at": NEVER, "author": { "login": "ada" }, "assets": [] },
                ]),
            );
        }
        "/graphql" => {}
        other => panic!("nobody asks for {other}"),
    }
    let body: Value = serde_json::from_str(ask.body.as_deref().unwrap()).unwrap();
    assert_eq!((&body["variables"]["owner"], &body["variables"]["name"]), (&json!("acme"), &json!("shop")));
    let q = body["query"].as_str().unwrap();
    let from: usize = body["variables"]["after"].as_str().map_or(0, |a| a.parse().unwrap_or(9));
    let one = |all: Vec<Value>| {
        let info = json!({ "hasNextPage": from + 1 < all.len(), "endCursor": (from + 1).to_string() });
        json!({ "nodes": all.get(from).into_iter().collect::<Vec<_>>(), "pageInfo": info })
    };
    let said = |id: &str, text: &str| json!({ "id": id, "body": text, "url": "u", "createdAt": NEVER, "author": bob });
    let of = |n: u32| json!({ "number": n, "repository": { "nameWithOwner": "acme/shop" } });
    let r = if q.contains("hasWikiEnabled") {
        json!({ "name": "shop", "description": "Sells bread", "url": format!("{at}/shop"), "createdAt": NEVER, "isPrivate": true, "isArchived": false, "isEmpty": false, "hasWikiEnabled": false, "discussions": { "totalCount": 2 } })
    } else if q.contains("milestones(first") {
        json!({ "milestones": all(json!([{ "number": 1, "title": "Opening day", "description": "Sell something.", "url": "u", "createdAt": NEVER, "dueOn": "2026-05-01T07:00:00Z", "state": "OPEN", "author": ada }])) })
    } else if q.contains("pullRequests(first") {
        let pull = |n: u32, title: &str, state: &str, head: &str, branch: &str, more: Value| {
            let mut p = json!({
                "number": n, "title": title, "body": "", "url": format!("https://github.com/acme/shop/pull/{n}"), "createdAt": NEVER,
                "closedAt": null, "mergedAt": null, "state": state, "isDraft": false, "isCrossRepository": false, "author": ada, "mergedBy": null,
                "mergeCommit": null, "baseRefName": "main", "headRefName": branch, "headRefOid": head, "headRepositoryOwner": { "login": "acme" },
                "reviewRequests": { "nodes": [] }, "closingIssuesReferences": { "nodes": [] }, "comments": none, "reviews": none, "reviewThreads": none,
            });
            p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            p
        };
        let answer = |id: &str, text: &str| json!({ "id": id, "body": text, "url": "u", "createdAt": NEVER, "originalCommit": { "oid": c.merged }, "author": bob });
        let lines = json!({
            "isResolved": true, "path": "till.txt", "diffSide": "RIGHT", "line": null, "startLine": null, "originalLine": 2, "originalStartLine": null,
            "comments": { "nodes": [answer("t1", "Words, please\n```suggestion\ntwo\n```"), answer("t2", "Or not")], "pageInfo": { "hasNextPage": false } },
        });
        json!({ "pullRequests": one(vec![
            pull(2, "Count the till", "MERGED", &c.merged, "sums", json!({
                "body": "Closes #1", "mergedAt": NEVER, "closedAt": NEVER, "mergedBy": bob, "mergeCommit": { "oid": c.merge },
                "closingIssuesReferences": { "nodes": [of(1)] }, "comments": all(json!([said("c2", "Nice")])),
                "reviews": all(json!([
                    { "id": "r1", "body": "Good", "url": "u", "state": "APPROVED", "createdAt": NEVER, "submittedAt": NEVER, "commit": { "oid": c.merged }, "author": bob },
                    { "id": "r2", "body": "", "url": "u", "state": "COMMENTED", "createdAt": NEVER, "submittedAt": NEVER, "commit": { "oid": c.merged }, "author": bob },
                ])),
                "reviewThreads": all(json!([lines])),
            })),
            pull(3, "Say hello", "OPEN", &c.open, "patch", json!({ "isCrossRepository": true, "headRepositoryOwner": { "login": "eve" } })),
            pull(4, "Never mind", "CLOSED", &c.closed, "gone", json!({ "closedAt": NEVER })),
        ]) })
    } else {
        let issue = |n: u32, title: &str, more: Value| {
            let mut i = json!({
                "number": n, "title": title, "body": "", "url": format!("https://github.com/acme/shop/issues/{n}"), "createdAt": NEVER, "closedAt": null,
                "state": "OPEN", "stateReason": null, "author": ada, "assignees": { "nodes": [] }, "labels": { "nodes": [] }, "milestone": null,
                "issueType": null, "parent": null, "duplicateOf": null, "blockedBy": { "nodes": [] }, "comments": none,
            });
            i.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            i
        };
        json!({ "issues": one(vec![
            issue(1, "The till is wrong", json!({
                "body": "Fixed by #2.", "state": "CLOSED", "stateReason": "COMPLETED", "closedAt": NEVER, "milestone": { "number": 1 },
                "assignees": { "nodes": [bob, ada] }, "labels": { "nodes": [{ "name": "money" }] }, "comments": all(json!([said("c1", "Same here")])),
            })),
            issue(5, "Sell cake", json!({ "blockedBy": { "nodes": [of(1)] }, "state": "OPEN" })),
        ]) })
    };
    (200, json!({ "data": { "repository": r } }))
}

/// ADM-4 and ADM-6: a repository of GitHub, with all that people did around it.
#[test]
fn a_repository_moves_here_from_github_with_all_that_belongs_to_it() {
    let s = Site::new();
    let c = Arc::new(commits(&s, "refs/pull/*/head"));
    let (at, all) = (s.at.clone(), c.clone());
    s.says(move |ask| github(&at, &all, ask));
    let start = json!({ "from": "github", "team": "core", "key": KEY, "within": ["acme/shop"] });
    let i = s.ask("imports.start", start);
    let id = &i["id"];
    let i = s.until(id, "ready");
    let found = |what: &str| i["counts"][what]["found"].as_u64().unwrap_or(0);
    let whats = ["repository", "project", "ticket", "pull", "review", "comment", "link", "release"];
    assert_eq!(whats.map(found), [1, 1, 2, 3, 1, 4, 1, 2], "{i}");
    assert!(s.all::<code::Repo>().is_empty(), "looking changes nothing");

    let i = s.begin(id);
    let missed = s.items("imports.missed", json!({ "import": id }));
    let why =
        |key: &str| missed.iter().filter(|m| m["key"] == key).map(|m| m["why"].as_str().unwrap()).collect::<String>();
    assert!(why("v9").contains("no tag v9"), "{missed:?}");
    assert!(why("acme/shop#3").contains("someone's own copy"), "{missed:?}");
    assert_eq!(i["counts"]["release"]["left_out"], 1, "{i}");

    let repo = s.all::<code::Repo>().remove(0);
    assert_eq!((repo.name.as_str(), repo.description.as_str()), ("shop", "Sells bread"));
    assert_eq!(s.ask("code.repository", json!({ "repo": "shop" }))["visibility"], "private");
    let log = s.items("code.commits", json!({ "repo": "shop", "at": "main" }));
    assert_eq!(log[0]["id"], json!(c.merge), "{log:?}");
    // From now on the branches are this repository's own.
    assert!(s.all::<code::mirror::Mirror>().is_empty());

    let tickets = s.all::<tickets::model::Ticket>();
    let till = tickets.iter().find(|t| t.title == "The till is wrong").unwrap();
    assert_eq!(till.labels, ["money"]);
    assert!(till.category.is_closed() && till.project.is_some());
    let pulls = s.all::<pulls::Pull>();
    let by = |title: &str| pulls.iter().find(|p| p.title == title).unwrap();
    let (sums, hello, never) = (by("Count the till"), by("Say hello"), by("Never mind"));
    assert_eq!(till.description, format!("Fixed by pull:{}.", sums.id));
    assert_eq!(sums.closes, std::slice::from_ref(&till.id));
    assert_eq!(
        (sums.state, hello.state, never.state),
        (pulls::State::Merged, pulls::State::Open, pulls::State::Closed)
    );
    let landed = sums.landed.clone().unwrap();
    assert_eq!((landed.commit.to_string(), landed.before.to_string()), (c.merge.clone(), c.first.clone()));
    assert_eq!(hello.from.branch, "eve:patch");

    // What it changed is what it changed there, though it merged long ago.
    // What merged there is judged by what it changed, and not by everything that was there then.
    let seen = s.ask("evidence.view", json!({ "on": sums.subject() }));
    assert!(seen["change"]["base"].is_string(), "{seen}");
    // How the evidence of each stands is kept from the start, so that no list has to work it out.
    let stand = s.all::<evidence::position::Stood>();
    assert!(pulls.iter().all(|p| stand.iter().any(|x| x.on == p.subject() && x.head == p.head)), "{stand:?}");
    let files = |p: &pulls::Pull| {
        let f = s.ask("pulls.changes", json!({ "pull": p.id }));
        let all = f["files"].as_array().unwrap().iter().map(|f| f["path"].as_str().unwrap().to_owned());
        all.collect::<BTreeSet<_>>()
    };
    let these = |all: &[&str]| all.iter().map(|f| (*f).to_owned()).collect::<BTreeSet<_>>();
    assert_eq!(files(sums), these(&["sum.txt", "till.txt"]));
    assert_eq!((files(hello), files(never)), (these(&["from-a-fork.txt"]), these(&["no.txt"])));

    // An approval from there is shown, and does not count.
    let reviews = s.all::<pulls::model::Review>();
    assert_eq!((reviews.len(), reviews[0].text.as_str()), (1, "Good"));
    assert!(reviews[0].set_aside.is_some() && !reviews[0].in_person);
    let threads = s.all::<pulls::comments::Thread>();
    let on = threads.iter().find_map(|t| Some((t, t.on.clone()?))).unwrap();
    assert_eq!((on.1.path.as_str(), on.1.from, on.1.to), ("till.txt", 2, 2));
    assert!(on.0.resolved.is_some());
    assert_eq!(on.0.suggestion.as_deref(), Some("two"));

    let release = s.all::<code::releases::Release>().remove(0);
    assert_eq!((release.tag.as_str(), release.files[0].name.as_str(), release.files[0].size), ("v1", "shop.tar", 19));
    let file = s.ask("files.get", json!({ "file": release.files[0].id }));
    assert_eq!(file["base64"], json!(identity::base64(b"what people install")));

    // Accepted as a whole, its code may be relied on too. What a stranger still proposes may not.
    let relied = |name: &str| {
        let look = |v: &View| {
            v.as_system("a test", |v| {
                let r = code::gate::current(v, &code::ops::find(v, &sums.repo)?, name)?.expect("it is there");
                v.is_trusted(&kernel::Scope::repo(&sums.repo), r.origin())
            })
        };
        s.engine.look("acme", Actor::nobody("system"), server::now(), look).unwrap().0
    };
    let open = pulls.iter().find(|p| p.state == pulls::State::Open).unwrap();
    let (main, merged, open) =
        ("refs/heads/main", format!("refs/pull/{}/head", sums.id), format!("refs/pull/{}/head", open.id));
    assert!(!relied(main) && !relied(&merged) && !relied(&open));
    s.ask("imports.accept", json!({ "import": id }));
    while s.engine.registry().workers["imports: accepting"](&s.engine, "acme", server::now()).unwrap() {}
    let accepted = s.import(id)["accepted"].clone();
    assert!(
        accepted["code"] == true && accepted["going"] == false && accepted["count"].as_u64() > Some(0),
        "{accepted}"
    );
    assert!(relied(main) && relied(&merged) && !relied(&open));

    // The key went to GitHub and to nobody else.
    let keys = s.there.keys.lock().unwrap().clone();
    let bearer = format!("Bearer {KEY}");
    let want = [("api.github.com".to_owned(), bearer), ("files.example".to_owned(), String::new())];
    assert_eq!(keys, BTreeSet::from(want));

    // Again, with one thing new. Everything is there once, and what someone did here stays.
    s.ask("tickets.update", json!({ "ticket": till.id, "title": "The till was wrong" }));
    s.ask("imports.repeat", json!({ "import": id }));
    s.until(id, "ready");
    let i = s.begin(id);
    let made: u64 = i["counts"].as_object().unwrap().values().map(|c| c["made"].as_u64().unwrap()).sum();
    let changed: u64 = i["counts"].as_object().unwrap().values().map(|c| c["changed"].as_u64().unwrap()).sum();
    assert_eq!((made, changed), (0, 0), "{i}");
    assert_eq!((s.all::<code::Repo>().len(), s.all::<pulls::Pull>().len()), (1, 3));
    assert!(s.all::<tickets::model::Ticket>().iter().any(|t| t.title == "The till was wrong"));
}

/// GitLab, where issues and merge requests count separately.
fn gitlab(at: &str, c: &Commits, ask: &Ask) -> (u16, Value) {
    let ada = json!({ "id": 7, "username": "ada", "name": "Ada L" });
    let path = ask.url.strip_prefix("https://gitlab.com/api/v4").unwrap();
    if path == "/users/7" {
        return (200, json!({ "id": 7, "public_email": "ada@shop.example" }));
    }
    let rest = path.strip_prefix("/projects/bakery%2Fweb%2Fshop").unwrap_or_else(|| panic!("nobody asks for {path}"));
    let what = rest.split('?').next().unwrap();
    let note = |id: u32, text: &str, more: Value| {
        let mut n = json!({ "id": id, "body": text, "author": ada, "created_at": NEVER, "system": false });
        n.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        n
    };
    let merge = |n: u32, title: &str, state: &str, head: &str, branch: &str, more: Value| {
        let mut m = json!({
            "iid": n, "title": title, "description": "", "state": state, "draft": false, "created_at": NEVER, "merged_at": null, "closed_at": null,
            "source_branch": branch, "target_branch": "main", "sha": head, "merge_commit_sha": null, "squash_commit_sha": null, "author": ada,
            "merge_user": null, "merged_by": null, "source_project_id": 1, "target_project_id": 1, "reviewers": [ada], "web_url": format!("https://gitlab.com/bakery/web/shop/-/merge_requests/{n}"),
        });
        m.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        m
    };
    let place = json!({ "new_line": 2, "old_line": null, "new_path": "till.txt", "old_path": "till.txt", "head_sha": c.merged });
    (
        200,
        match what {
            "" => {
                json!({ "path": "shop", "description": null, "visibility": "public", "archived": false, "empty_repo": false, "http_url_to_repo": format!("{at}/shop.git"), "created_at": NEVER, "web_url": "https://gitlab.com/bakery/web/shop" })
            }
            "/milestones" => {
                json!([{ "id": 70, "title": "Opening day", "description": "", "state": "active", "start_date": null, "due_date": "2026-05-01", "created_at": NEVER }])
            }
            "/issues" => json!([
                { "iid": 1, "title": "The till is wrong", "description": "Fixed by !2, not #2.", "state": "closed", "closed_at": NEVER, "created_at": NEVER, "author": ada, "assignees": [ada], "labels": ["money"], "weight": 3, "milestone": { "id": 70 }, "user_notes_count": 1, "issue_type": "incident", "web_url": "u" },
                { "iid": 2, "title": "Sell cake", "description": "", "state": "opened", "created_at": NEVER, "author": ada, "assignees": [], "labels": [], "user_notes_count": 0, "issue_type": "issue", "web_url": "u" },
                { "iid": 3, "title": "Fire someone", "description": "", "state": "opened", "created_at": NEVER, "author": ada, "confidential": true, "web_url": "u" },
            ]),
            // A smaller GitLab does not have these.
            "/issues/1/links" => return (403, json!({ "message": "403 Forbidden" })),
            "/issues/2/links" => {
                json!([{ "issue_link_id": 5, "link_type": "is_blocked_by", "references": { "full": "bakery/web/shop#1" } }])
            }
            "/issues/1/discussions" => json!([
                { "notes": [note(1, "Same here", json!({}))] },
                { "notes": [note(2, "changed the label", json!({ "system": true }))] },
                { "notes": [note(3, "Do not tell the customer", json!({ "internal": true }))] },
            ]),
            "/merge_requests" => json!([
                merge(
                    2,
                    "Count the till",
                    "merged",
                    &c.merged,
                    "sums",
                    json!({ "merged_at": NEVER, "merge_commit_sha": c.merge, "merge_user": ada })
                ),
                merge(3, "Say hello", "opened", &c.open, "patch", json!({ "source_project_id": 9 })),
                merge(4, "Never mind", "closed", &c.closed, "gone", json!({ "closed_at": NEVER })),
            ]),
            "/merge_requests/2/closes_issues" => json!([{ "references": { "full": "bakery/web/shop#1" } }]),
            "/merge_requests/2/approvals" => json!({ "approved_by": [{ "user": ada }] }),
            "/merge_requests/2/discussions" => json!([{ "notes": [
            note(4, "Words, please", json!({ "position": place, "resolved": true, "resolvable": true })),
            note(5, "Or not", json!({ "position": place, "resolvable": true })),
        ] }]),
            "/releases" => {
                json!([{ "tag_name": "v1", "name": "First", "description": "", "created_at": NEVER, "released_at": NEVER, "upcoming_release": false, "author": ada, "assets": { "links": [{ "name": "shop.tar", "url": "https://files.example/1", "direct_asset_url": "https://files.example/1" }] }, "_links": { "self": "u" } }])
            }
            w if w.starts_with("/merge_requests/") => json!([]),
            w => panic!("nobody asks for {w}"),
        },
    )
}

/// The same from GitLab, where what only some people see stays.
#[test]
fn a_repository_moves_here_from_gitlab_without_what_was_only_for_some() {
    let s = Site::new();
    let c = Arc::new(commits(&s, "refs/merge-requests/*/head"));
    let (at, all) = (s.at.clone(), c.clone());
    s.says(move |ask| gitlab(&at, &all, ask));
    let i =
        s.ask("imports.start", json!({ "from": "gitlab", "team": "core", "key": KEY, "within": ["bakery/web/shop"] }));
    s.until(&i["id"], "ready");
    s.begin(&i["id"]);
    let missed = s.items("imports.missed", json!({ "import": i["id"] }));
    let closed_off = missed.iter().filter(|m| m["why"].as_str().unwrap().starts_with("Only some people see it"));
    assert_eq!(closed_off.count(), 2, "{missed:?}");

    let tickets = s.all::<tickets::model::Ticket>();
    assert_eq!(tickets.len(), 2);
    let of = |title: &str| tickets.iter().find(|t| t.title == title).unwrap();
    let (till, cake) = (of("The till is wrong"), of("Sell cake"));
    let pulls = s.all::<pulls::Pull>();
    let sums = pulls.iter().find(|p| p.title == "Count the till").unwrap();
    assert_eq!(till.description, format!("Fixed by pull:{}, not ticket:{}.", sums.id, cake.id));
    assert_eq!((till.kind.as_str(), till.estimate, sums.closes.len()), ("incident", Some(3), 1));
    let blocks = s.all::<tickets::model::Block>();
    assert_eq!(blocks.len(), 1);
    assert_eq!((pulls.len(), sums.state), (3, pulls::State::Merged));
    assert_eq!(sums.landed.clone().unwrap().before.to_string(), c.first);
    assert!(s.all::<pulls::model::Review>().iter().all(|r| r.set_aside.is_some()));
    let threads = s.all::<pulls::comments::Thread>();
    let on: Vec<_> = threads.iter().filter_map(|t| t.on.clone()).collect();
    assert_eq!((on.len(), on[0].from, on[0].path.as_str()), (1, 2, "till.txt"));
    let messages: Vec<String> = s.all::<chat::model::Message>().into_iter().map(|m| m.text).collect();
    assert_eq!(messages.len(), 3, "{messages:?}");
    assert_eq!(s.all::<code::releases::Release>()[0].files.len(), 1);
    assert_eq!(s.ask("code.repository", json!({ "repo": "shop" }))["visibility"], "organization");
}
