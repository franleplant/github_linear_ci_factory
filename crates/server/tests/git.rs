//! The unmodified `git` program against the real server, over HTTP (CODE-1).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use files::store::Files;
use githost::Host;
use kernel::log::sha256_hex;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault, Scope};
use serde_json::{Value, json};
use sim::world;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Site {
    engine: Arc<Engine>,
    folder: PathBuf,
    at: String,
    boss: Actor,
    _runtime: tokio::runtime::Runtime,
}
impl Drop for Site {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
impl Site {
    fn new() -> Self {
        Self::with(|e| e)
    }
    fn with(more: impl FnOnce(Engine) -> Engine) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("git-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let files = Files::directory(&folder.join("files")).unwrap();
        let engine = Arc::new(more(app::engine(Arc::new(MemStore::default()), files)));
        let boss = Actor::member(&world::found(&engine, "acme").owner, "api");
        let host = Host::new(engine.clone(), &folder.join("copies")).unwrap();
        let app = server::http::router(engine.clone(), None).merge(server::git::routes(engine.clone(), host));
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        let at = listener.local_addr().unwrap().to_string();
        runtime.spawn(async { axum::serve(listener, app).await.unwrap() });
        let s = Site { engine, folder, at, boss, _runtime: runtime };
        s.ask("access.add_token", json!({ "name": "boss", "hash": sha256_hex(b"boss") })).unwrap();
        s
    }
    fn ask(&self, op: &str, input: Value) -> Result<Value, Fault> {
        world::ask(&self.engine, "acme", &self.boss, op, input, None, server::now()).map(|r| r.output)
    }
    fn ask_as(&self, member: &str, op: &str, input: Value) -> Result<Value, Fault> {
        let who = Actor { member: member.to_owned(), ..self.boss.clone() };
        world::ask(&self.engine, "acme", &who, op, input, None, server::now()).map(|r| r.output)
    }
    /// A member whose token is their name, with a level in a repository.
    fn member(&self, name: &str, repo: &str, level: &str) -> String {
        let m = self.ask("access.add_member", json!({ "name": name, "kind": "agent" })).unwrap();
        let hash = sha256_hex(name.as_bytes());
        self.ask("access.add_token", json!({ "name": name, "hash": hash, "member": m["id"] })).unwrap();
        self.ask("access.give", json!({ "place": repo, "to": { "member": m["id"] }, "level": level })).unwrap();
        m["id"].as_str().unwrap().to_owned()
    }
    fn create(&self, name: &str, visibility: &str) -> Value {
        self.ask("code.create", json!({ "name": name, "visibility": visibility })).unwrap()
    }
    fn url(&self, token: &str, repo: &str) -> String {
        let user = if token.is_empty() { String::new() } else { format!("me:{token}@") };
        format!("http://{user}{}/git/acme/{repo}", self.at)
    }
    fn local(&self, name: &str) -> Local {
        let at = self.folder.join(name);
        std::fs::create_dir_all(&at).unwrap();
        let l = Local { home: self.folder.clone(), at };
        l.git(&["init", "-q", "-b", "main"]);
        l
    }
    fn clone(&self, token: &str, repo: &str, into: &str, options: &[&str]) -> Result<Local, String> {
        let l = Local { home: self.folder.clone(), at: self.folder.clone() };
        let url = self.url(token, repo);
        l.try_git(&[&["clone", "-q"], options, &[&url, into]].concat())?;
        Ok(Local { home: self.folder.clone(), at: self.folder.join(into) })
    }
}

struct Local {
    home: PathBuf,
    at: PathBuf,
}
impl Local {
    /// What it printed, or what it complained about.
    fn try_git(&self, args: &[&str]) -> Result<String, String> {
        let mut c = Command::new("git");
        c.env_clear().env("PATH", std::env::var_os("PATH").unwrap()).env("HOME", &self.home);
        c.env("GIT_TERMINAL_PROMPT", "0").env("GIT_CONFIG_NOSYSTEM", "1").current_dir(&self.at);
        for (k, v) in [("AUTHOR", "Ada"), ("COMMITTER", "Ada")] {
            c.env(format!("GIT_{k}_NAME"), v).env(format!("GIT_{k}_EMAIL"), "ada@example.com");
        }
        let o = c.args(args).output().unwrap();
        let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_owned();
        if o.status.success() { Ok(text(&o.stdout)) } else { Err(text(&o.stderr)) }
    }
    fn git(&self, args: &[&str]) -> String {
        self.try_git(args).unwrap_or_else(|e| panic!("git {args:?}: {e}"))
    }
    fn commit(&self, path: &str, text: &str) -> String {
        let p = self.at.join(path);
        std::fs::create_dir_all(p.parent().unwrap_or(Path::new("."))).unwrap();
        std::fs::write(p, text).unwrap();
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", path]);
        self.git(&["rev-parse", "HEAD"])
    }
}

#[test]
fn git_clones_fetches_and_pushes_as_with_any_other_host() {
    let s = Site::new();
    let repo = s.create("payments", "private");
    assert_eq!((&repo["empty"], &repo["access"]), (&json!(true), &json!("manage")));
    let a = s.local("a");
    let mut last = String::new();
    for i in 0..30 {
        last = a.commit(&format!("dir{}/f{i}.txt", i % 3), &"some text\n".repeat(500 + i));
    }
    a.git(&["tag", "-a", "v1", "-m", "First"]);
    a.git(&["tag", "light"]);
    a.git(&["remote", "add", "origin", &s.url("boss", "payments.git")]);
    a.git(&["push", "-q", "origin", "main", "--tags"]);
    let branches = s.ask("code.branches", json!({ "repo": "payments" })).unwrap();
    assert_eq!((&branches["items"][0]["name"], &branches["items"][0]["commit"]), (&json!("main"), &json!(last)));
    assert_eq!(s.ask("code.tags", json!({ "repo": "payments" })).unwrap()["items"].as_array().unwrap().len(), 2);

    // Whole, shallow, and without contents until they are needed.
    let b = s.clone("boss", "payments", "b", &[]).unwrap();
    b.git(&["fsck", "--strict"]);
    assert_eq!((b.git(&["rev-parse", "HEAD"]), b.git(&["describe"])), (last.clone(), "v1".into()));
    let shallow = s.clone("boss", "Payments", "shallow", &["--depth", "2"]).unwrap();
    assert_eq!(shallow.git(&["rev-list", "--count", "HEAD"]), "2");
    let partial = s.clone("boss", "payments", "partial", &["--filter=blob:none", "--no-checkout"]).unwrap();
    assert!(partial.git(&["rev-list", "--objects", "--missing=print", "HEAD"]).contains('?'));
    partial.git(&["checkout", "-q", "main"]);
    assert_eq!(std::fs::read_to_string(partial.at.join("dir0/f0.txt")).unwrap(), "some text\n".repeat(500));
    for old in ["0", "1"] {
        s.clone("boss", "payments", &format!("v{old}"), &["-c", &format!("protocol.version={old}")]).unwrap();
    }

    // A push from a shallow clone, and someone else fetching it.
    let next = shallow.commit("new.txt", "new\n");
    shallow.git(&["push", "-q", "origin", "HEAD:main", "HEAD:refs/heads/topic/one"]);
    b.git(&["pull", "-q", "--ff-only"]);
    assert_eq!(b.git(&["rev-parse", "HEAD"]), next);
    b.git(&["push", "-q", "origin", "--delete", "topic/one"]);
    assert_eq!(s.ask("code.branches", json!({ "repo": "payments" })).unwrap()["items"].as_array().unwrap().len(), 1);
    // One commit by its identifier, as a workflow checks it out.
    let one = s.local("one");
    one.git(&["fetch", "-q", "--depth", "1", &s.url("boss", "payments"), &last]);
    assert_eq!(one.git(&["rev-parse", "FETCH_HEAD"]), last);
}

#[test]
fn git_shows_a_repository_only_to_those_who_can_read_it() {
    let s = Site::new();
    let hidden = s.create("hidden", "private");
    let open = s.create("open", "public");
    let a = s.local("a");
    a.commit("a", "a");
    a.git(&["push", "-q", &s.url("boss", "hidden"), "main"]);
    a.git(&["push", "-q", &s.url("boss", "open"), "main"]);
    let place = |r: &Value| format!("repo:{}", r["id"].as_str().unwrap());
    let reader = s.member("reader", &place(&hidden), "read");
    s.member("nobody", &place(&open), "none");

    // Someone who may not know that it exists is told the same as if it did not.
    let refused = |r: Result<Local, String>, name: &str| r.err().expect("refused").replace(name, "X");
    let strange = refused(s.clone("nobody", "hidden", "x", &[]), "hidden");
    assert_eq!(strange, refused(s.clone("nobody", "missing", "x", &[]), "missing"));
    assert_eq!(
        refused(s.clone("", "hidden", "x", &[]), "hidden"),
        refused(s.clone("", "missing", "x", &[]), "missing")
    );
    assert!(s.clone("wrong", "hidden", "x", &[]).is_err());

    s.clone("", "open", "anyone", &[]).unwrap();
    let r = s.clone("reader", "hidden", "reader", &[]).unwrap();
    r.commit("b", "b");
    let e = r.try_git(&["push", "origin", "main"]).unwrap_err();
    assert!(e.contains("403"), "{e}");
    // What someone loses, they lose at once.
    s.ask("access.give", json!({ "place": place(&hidden), "to": { "member": reader }, "level": "none" })).unwrap();
    assert!(r.try_git(&["fetch"]).unwrap_err().contains("not found"));
}

#[test]
fn a_push_is_judged_by_the_rules_for_the_branch() {
    let s = Site::new();
    let repo = s.create("app", "organization");
    let id = repo["id"].as_str().unwrap().to_owned();
    s.member("ada", &format!("repo:{id}"), "write");
    let a = s.local("a");
    let first = a.commit("a", "a");
    a.git(&["remote", "add", "origin", &s.url("ada", "app")]);
    a.git(&["push", "-q", "origin", "main"]);
    let rule = |r: Value| s.ask("code.set_rule", json!({ "repo": "app", "rule": r })).unwrap();
    rule(json!({ "pattern": "main", "checks": ["test"], "push": "writers" }));

    let second = a.commit("b", "b");
    let e = a.try_git(&["push", "origin", "main", "main:refs/heads/topic"]).unwrap_err();
    assert!(
        e.contains("! [remote rejected] main -> main (These checks have not passed on exactly this version: test)"),
        "{e}"
    );
    assert!(e.contains("remote: These checks have not passed"), "{e}");
    // The other branch went through by itself. With --atomic neither does.
    let at = |name: &str| {
        let all = s.ask("code.branches", json!({ "repo": "app" })).unwrap();
        all["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["name"] == name)
            .map(|b| b["commit"].as_str().unwrap().to_owned())
    };
    assert_eq!((at("main"), at("topic")), (Some(first), Some(second.clone())));
    assert!(a.try_git(&["push", "--atomic", "origin", "main", "main:refs/heads/other"]).is_err());
    assert_eq!(at("other"), None);

    // Once the check passed on exactly those contents, the same push goes through.
    let tree = a.git(&["rev-parse", "HEAD^{tree}"]);
    let id2 = id.clone();
    s.engine
        .system("acme", "test", server::now(), move |tx| {
            let repo = code::ops::find(tx, &id2)?;
            code::checks::report(tx, &repo, tree.parse().unwrap(), "test", true, "run")?;
            Ok(Value::Null)
        })
        .unwrap();
    a.git(&["push", "-q", "origin", "main"]);
    assert_eq!(at("main"), Some(second));

    // Nothing is taken off a protected branch, and an old view of it moves nothing.
    a.git(&["reset", "-q", "--hard", "HEAD~1"]);
    let e = a.try_git(&["push", "--force", "origin", "main"]).unwrap_err();
    assert!(e.contains("This would take commits off main"), "{e}");
    let e = a.try_git(&["push", "origin", "--delete", "main"]).unwrap_err();
    assert!(e.contains("main is the default branch"), "{e}");
}

/// CI-19, G1.
#[test]
fn a_reported_check_counts_only_from_the_service_that_the_rule_names() {
    let s = Site::new();
    let repo = s.create("app", "organization");
    let id = repo["id"].as_str().unwrap().to_owned();
    let place = format!("repo:{id}");
    let scanner = s.member("scanner", &place, "write");
    let ada = s.member("ada", &place, "write");
    let a = s.local("a");
    a.commit("a", "a");
    a.git(&["remote", "add", "origin", &s.url("ada", "app")]);
    a.git(&["push", "-q", "origin", "main"]);
    let rule = json!({ "pattern": "main", "reported": [{ "check": "licenses", "by": scanner }] });
    s.ask("code.set_rule", json!({ "repo": "app", "rule": rule })).unwrap();
    let unknown = json!({ "pattern": "main", "reported": [{ "check": "licenses", "by": "nobody" }] });
    assert!(s.ask("code.set_rule", json!({ "repo": "app", "rule": unknown })).is_err());

    let commit = a.commit("b", "b");
    let missing = "These checks have not passed on exactly this version: licenses (reported)";
    let refused = || {
        let e = a.try_git(&["push", "origin", "main", "main:refs/heads/topic"]).unwrap_err();
        assert!(e.contains(missing), "{e}");
    };
    refused();
    let report = |who: &str, commit: &str, name: &str, state: &str| {
        s.ask_as(who, "checks.report", json!({ "repo": id, "commit": commit, "name": name, "state": state }))
    };
    // Somebody else under the same name, the service under another, one that goes on, and one that failed.
    report(&ada, &commit, "licenses", "passed").unwrap();
    report(&scanner, &commit, "other", "passed").unwrap();
    report(&scanner, &commit, "licenses", "running").unwrap();
    refused();
    report(&scanner, &commit, "licenses", "failed").unwrap();
    refused();
    assert!(report(&scanner, &"1".repeat(40), "licenses", "passed").is_err());
    report(&scanner, &commit, "licenses", "passed").unwrap();
    a.git(&["push", "-q", "origin", "main"]);

    let all = s.ask("checks.list", json!({ "repo": id, "commit": commit })).unwrap();
    let all = all["checks"].as_array().unwrap();
    assert_eq!((all.len(), all.iter().all(|c| c["reported_by"].is_string())), (3, true));
    let own = all.iter().find(|c| c["reported_by"] == scanner.as_str() && c["name"] == "licenses").unwrap();
    assert_eq!((own["state"].as_str(), own["results"].as_array().unwrap().len()), (Some("passed"), 2));
    // For the next version it has to report again.
    a.commit("c", "c");
    refused();
}

#[test]
fn a_push_that_lies_about_its_contents_changes_nothing() {
    let s = Site::new();
    s.create("app", "organization");
    let a = s.local("a");
    a.commit("a", "a");
    a.git(&["remote", "add", "origin", &s.url("boss", "app")]);
    a.git(&["push", "-q", "origin", "main"]);
    // A commit whose folder is nowhere, and a folder with a name that reaches outside.
    let post = |id: &str, pack: &[u8]| {
        let line = format!("{} {id} refs/heads/bad\0report-status", "0".repeat(40));
        let mut body = format!("{:04x}{line}0000", line.len() + 4).into_bytes();
        body.extend(pack);
        let file = s.folder.join("body");
        std::fs::write(&file, body).unwrap();
        let url = format!("{}/git-receive-pack", s.url("boss", "app"));
        let o =
            Command::new("curl").args(["-s", "--data-binary", &format!("@{}", file.display()), &url]).output().unwrap();
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    use objects::{Commit, Entry, Kind, Mode, Object, Person, pack};
    let who = Person { name: "M".into(), email: "m@x".into(), at: 1, zone: 0 };
    let commit = |tree| {
        let (author, committer) = (who.clone(), who.clone());
        Object::from_commit(&Commit { tree, parents: vec![], author, committer, signature: None, message: "m".into() })
    };
    let blob = Object::new(Kind::Blob, b"x".to_vec());
    let c = commit(blob.id());
    let lies = [
        (vec![commit(Object::new(Kind::Tree, vec![1]).id())], "Part of the history is missing"),
        (vec![c.clone(), blob.clone()], "is not a commit"),
        (
            {
                let t = Object::from_tree(vec![Entry { mode: Mode::File, name: b"..".to_vec(), id: blob.id() }]);
                vec![commit(t.id()), t, blob.clone()]
            },
            "not in order",
        ),
    ];
    for (all, why) in &lies {
        let tip = all[0].id();
        let answer = post(&tip.to_string(), &pack::write(all).unwrap().pack);
        assert!(answer.contains("ng refs/heads/bad"), "{why}: {answer}");
    }
    let mut broken = pack::write(std::slice::from_ref(&blob)).unwrap().pack;
    let n = broken.len();
    broken[n - 25] ^= 1;
    assert!(post(&blob.id().to_string(), &broken).contains("ng refs/heads/bad"));
    assert!(
        post(&blob.id().to_string(), &pack::write(std::slice::from_ref(&blob)).unwrap().pack)
            .contains("is not a commit")
    );
    let branches = s.ask("code.branches", json!({ "repo": "app" })).unwrap();
    assert_eq!(branches["items"].as_array().unwrap().len(), 1);
    // None of it can be reached by its identifier either.
    let b = s.local("b");
    assert!(b.try_git(&["fetch", "-q", &s.url("boss", "app"), &c.id().to_string()]).is_err());
}

#[test]
fn a_server_that_lost_its_copies_goes_on_from_the_log() {
    let s = Site::new();
    s.create("app", "organization");
    let a = s.local("a");
    a.git(&["remote", "add", "origin", &s.url("boss", "app")]);
    for i in 0..3 {
        a.commit(&format!("{i}"), "x");
        a.git(&["push", "-q", "origin", "main"]);
        std::fs::remove_dir_all(s.folder.join("copies/copies")).unwrap();
    }
    let b = s.clone("boss", "app", "b", &[]).unwrap();
    assert_eq!(b.git(&["rev-parse", "HEAD"]), a.git(&["rev-parse", "HEAD"]));
    // The place where access is decided is the repository's own.
    let repo = s.ask("code.repository", json!({ "repo": "app" })).unwrap();
    let seen =
        s.engine.look("acme", s.boss.clone(), 1, |v| v.level(&Scope::repo(repo["id"].as_str().unwrap()))).unwrap();
    assert_eq!(seen.0, kernel::Level::Manage);
}

/// What the screen reads is what git says about the same repository (CODE-3, CODE-4).
#[test]
fn looking_at_code_shows_what_git_shows() {
    let s = Site::new();
    s.create("app", "private");
    let a = s.local("a");
    a.commit("README.md", "# App\n");
    a.commit("src/main.rs", "fn main() {\n    old();\n}\n");
    let first = a.commit("src/lib.rs", "pub fn one() {}\n");
    a.git(&["tag", "-a", "v1", "-m", "First"]);
    a.git(&["mv", "src/lib.rs", "src/moved.rs"]);
    a.commit("src/main.rs", "fn main() {\n    new();\n}\n");
    std::fs::write(a.at.join("logo.png"), b"\x89PNG\r\n\x1a\n\0\0").unwrap();
    let last = a.commit("docs/guide/a.md", "x\n");
    a.git(&["checkout", "-q", "-b", "topic/one", "v1"]);
    let topic = a.commit("topic.txt", "t\n");
    a.git(&["push", "-q", &s.url("boss", "app"), "main", "topic/one", "v1"]);
    let ask = |op: &str, mut i: Value| {
        i["repo"] = json!("app");
        s.ask(op, i)
    };
    let get = |op: &str, i: Value| ask(op, i).unwrap();

    let top = get("code.folder", json!({}));
    let names: Vec<&str> = top["items"].as_array().unwrap().iter().map(|i| i["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["docs", "src", "README.md", "logo.png"]);
    assert_eq!((&top["commit"], &top["readme"]), (&json!(last), &json!("README.md")));
    for i in top["items"].as_array().unwrap() {
        let path = i["name"].as_str().unwrap();
        assert_eq!(i["changed"], json!(a.git(&["log", "-1", "--format=%H", "main", "--", path])), "{path}");
    }
    // A branch with a slash, a tag, and the first digits of a commit.
    for (at, commit) in [("topic/one", &topic), ("v1", &first), (&last[..8], &last), ("refs/heads/main", &last)] {
        assert_eq!(get("code.folder", json!({ "at": at }))["commit"], json!(commit), "{at}");
    }
    assert!(ask("code.folder", json!({ "at": "nothing" })).is_err());
    assert!(ask("code.folder", json!({ "path": "nothing" })).is_err());

    let file = get("code.file", json!({ "path": "src/main.rs", "at": "v1" }));
    assert_eq!(file["text"], json!("fn main() {\n    old();\n}\n"));
    let image = get("code.file", json!({ "path": "logo.png" }));
    assert_eq!((&image["text"], &image["media"], &image["size"]), (&Value::Null, &json!("image/png"), &json!(10)));
    assert_eq!(get("code.files", json!({ "path": "docs" }))["paths"], json!(["docs/guide/a.md"]));

    let commits = |i: Value| -> Vec<String> {
        let all = get("code.commits", i);
        all["items"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap().to_owned()).collect()
    };
    let log = |args: &[&str]| -> Vec<String> {
        a.git(&[&["log", "--format=%H"], args].concat()).lines().map(str::to_owned).collect()
    };
    let sorted = |mut v: Vec<String>| {
        v.sort();
        v
    };
    assert_eq!(sorted(commits(json!({}))), sorted(log(&["main"])));
    assert_eq!(sorted(commits(json!({ "path": "src" }))), sorted(log(&["main", "--", "src"])));

    let c = get("code.commit", json!({ "commit": last }));
    assert_eq!(c["title"], "docs/guide/a.md");
    assert_eq!(c["changes"]["total"], 2);
    let both = get("code.compare", json!({ "from": "main", "to": "topic/one" }));
    assert_eq!((&both["ahead"], &both["behind"], &both["parted"]), (&json!(1), &json!(2), &json!(first)));
    assert_eq!(both["changes"]["files"][0]["path"], "topic.txt");
    let direct = get("code.compare", json!({ "from": "v1", "to": "main", "directly": true }));
    let moved = direct["changes"]["files"].as_array().unwrap().iter().find(|f| f["path"] == "src/moved.rs").unwrap();
    assert_eq!(moved["moved_from"], "src/lib.rs");
    let lines = get("code.diff", json!({ "from": "v1", "to": "main", "path": "src/main.rs" }));
    let part = lines["parts"][0].as_array().unwrap();
    let kinds: Vec<_> = part.iter().map(|l| (l["before"].as_u64(), l["after"].as_u64())).collect();
    assert_eq!(kinds, [(Some(1), Some(1)), (Some(2), None), (None, Some(2)), (Some(3), Some(3))]);

    let blame = get("code.blame", json!({ "path": "src/moved.rs" }));
    let piece = &blame["pieces"][0];
    assert_eq!((&piece["commit"], &piece["path"]), (&json!(first), &json!("src/lib.rs")));
    let found = get("code.find_version", json!({ "text": "one" }));
    assert_eq!((&found["branches"], &found["tags"]), (&json!(["topic/one"]), &json!([])));

    // The bytes themselves, and never to someone who cannot read the repository.
    let raw = |token: &str, path: &str| {
        let url = format!("http://{}/raw/acme/app/{path}", s.at);
        let who = format!("Authorization: Bearer {token}");
        let o = Command::new("curl").args(["-s", "-i", "-H", &who, &url]).output().unwrap();
        String::from_utf8_lossy(&o.stdout).to_lowercase()
    };
    let image = raw("boss", "logo.png?at=main");
    assert!(image.contains("content-type: image/png") && image.contains("content-disposition: inline"), "{image}");
    assert!(raw("boss", "README.md?at=v1").contains("content-disposition: attachment"));
    let other = s.create("other", "private");
    s.member("stranger", &format!("repo:{}", other["id"].as_str().unwrap()), "read");
    assert!(raw("stranger", "README.md?at=main").starts_with("http/1.1 404"));
}

/// WF-5, CODE-17, CODE-18: the repository's own workflows, over real pushes.
#[test]
fn workflows_in_a_repository_follow_its_branches_and_cannot_widen_themselves() {
    let s = Site::new();
    let ask = |op: &str, input: Value| s.ask(op, input).unwrap_or_else(|e| panic!("{op}: {e:?}"));
    let repo = s.create("shop", "private")["id"].clone();
    let place = format!("repo:{}", repo.as_str().unwrap());
    s.member("dev", &place, "write");
    let l = s.local("shop");
    l.git(&["remote", "add", "origin", &s.url("dev", "shop")]);
    let push = |branch: &str| {
        l.git(&["push", "-q", "origin", &format!("HEAD:{branch}")]);
        l.git(&["rev-parse", "HEAD"])
    };
    let file = ".forge/workflows/test.toml";
    let text = |command: &str, more: &str| {
        format!(
            "# Kept as it is.\nname = 'Test'\non = [{{ event = 'branch.moved' }}]\n{more}\n\
             [[steps]]\nid = 'test'\nrun = '{command}'\ncheck = 'tests'\n"
        )
    };
    let runs = || {
        let all = ask("runs.list", json!({ "place": place }))["items"].as_array().unwrap().clone();
        let line = |r: &Value| (r["contents"]["commit"].as_str().unwrap().to_owned(), r["version"].as_u64().unwrap());
        all.iter().map(line).collect::<Vec<_>>()
    };

    // It only reads its own repository, so it runs at once, also for the push that brought it.
    l.commit(file, &text("one", ""));
    let first = push("main");
    assert_eq!(runs(), [(first.clone(), 1)]);
    let kept = ask("workflows.in_code", json!({ "repo": repo }));
    let w = kept["files"][0]["workflow"].clone();
    let shown = ask("workflows.get", json!({ "workflow": w }));
    assert_eq!((&shown["workflow"]["status"], &shown["workflow"]["path"]), (&json!("on"), &json!(file)));
    assert!(shown["version"]["text"].as_str().unwrap().starts_with("# Kept as it is."));

    // Another command for the check, on a branch: both versions say what they find.
    l.commit(file, &text("two", ""));
    let changed = push("try");
    assert_eq!(runs()[..2], [(changed.clone(), 2), (changed.clone(), 1)]);

    // More access, on a branch and then on the default branch: the earlier version stays in force.
    l.commit(file, &text("three", "may = { reach = ['example.com'] }"));
    let wide = push("try");
    assert_eq!(runs()[..2], [(wide.clone(), 1), (changed, 2)]);
    let on = ask("workflows.in_code", json!({ "repo": repo, "branch": "try" }));
    assert_eq!(on["on_branch"][0]["widens"], json!(["It could reach example.com."]));
    let wide = push("main");
    assert_eq!(runs()[0], (wide.clone(), 1));
    let waits = ask("workflows.in_code", json!({ "repo": repo }))["files"][0]["waits"].clone();
    assert_eq!(waits["widens"], json!(["It could reach example.com."]));
    let accept = |version: &Value| s.ask("workflows.accept", json!({ "workflow": w, "version": version }));
    assert!(accept(&json!(2)).is_err());
    assert_eq!(accept(&waits["version"]).unwrap()["version"], waits["version"]);

    // Mistakes change nothing, and are explained.
    l.commit(file, "name = ");
    let bad = push("main");
    assert_eq!(runs()[0], (bad, waits["version"].as_u64().unwrap()));
    assert!(ask("workflows.in_code", json!({ "repo": repo }))["files"][0]["problem"].is_string());
    let edit = json!({ "workflow": w, "text": text("four", "") });
    assert!(format!("{:?}", s.ask("workflows.save", edit)).contains("kept in its repository"));

    // Removed from the code, it is removed.
    let before = runs().len();
    l.git(&["rm", "-q", file]);
    l.commit("other", "x");
    push("main");
    assert_eq!(runs().len(), before);
    assert_eq!(ask("workflows.list", json!({ "place": place }))["items"], json!([]));
}

/// CI-4, CI-7, CI-8, CI-9 and MQ-5: a result is used again only while nothing it depends on changed, a
/// recorded case is tried again whatever the command says, and a failure is explained by what changed.
#[test]
fn results_are_used_again_tried_again_and_explained() {
    let s = Site::new();
    let ask = |op: &str, input: Value| s.ask(op, input).unwrap_or_else(|e| panic!("{op}: {e:?}"));
    let repo = s.create("shop", "private")["id"].clone();
    let place = format!("repo:{}", repo.as_str().unwrap());
    let l = s.local("shop");
    l.git(&["remote", "add", "origin", &s.url("boss", "shop")]);
    let machine = ask("machines.add", json!({ "place": place, "name": "M", "hash": sha256_hex(b"key") }))["id"].clone();
    let id = machine.as_str().unwrap();
    let as_machine = |op: &str, mut input: Value| {
        input["machine"] = machine.clone();
        input["key"] = "key".into();
        ask(op, input)
    };
    l.commit(
        ".forge/workflows/test.toml",
        "name = 'Test'\non = [{ event = 'branch.moved' }]\n[[steps]]\nid = 'test'\nrun = 'make test'\nretries = 1\n\
         retry_seconds = 1\nreuse = ['src/**', 'Makefile']\nkeep = [{ path = 'r.xml', format = 'junit' }]\n",
    );
    l.commit("src/cart.ts", "one");
    let push = || {
        l.git(&["push", "-q", "origin", "HEAD:main"]);
        while s.engine.ring("acme", "workflows.queue", server::now()).unwrap() {}
        let run = ask("runs.list", json!({ "place": place }))["items"][0]["id"].clone();
        ask("runs.get", json!({ "run": run }))
    };
    let of = |run: &Value| ask("runs.get", json!({ "run": run["run"]["id"] }));
    // Does the waiting step: says something, leaves results, and ends.
    let work = |ok: bool, said: &str, cases: &str| {
        let took = as_machine("machines.take", json!({}))["work"].clone();
        let a = &took["attempt"];
        assert!(a.is_object(), "nothing to do");
        as_machine("machines.say", json!({ "attempt": a, "part": 0, "text": said }));
        let xml = format!("<testsuite name='cart'>{cases}</testsuite>");
        let at = format!(
            "http://{}/machines/acme/files?run={}&at={}&item={}&attempt={}&keep=0&name=r.xml",
            s.at,
            a["run"].as_str().unwrap(),
            a["at"],
            a["item"],
            a["attempt"]
        );
        let sent = Command::new("curl")
            .args([
                "-sf",
                "--noproxy",
                "*",
                "-H",
                &format!("Authorization: Machine {id}:key"),
                "--data-binary",
                &xml,
                &at,
            ])
            .output()
            .unwrap();
        assert!(sent.status.success(), "{sent:?}");
        let note = if ok { "" } else { "The command ended with code 1." };
        as_machine("machines.finish", json!({ "attempt": a, "ok": ok, "note": note, "by_command": !ok }));
        took
    };
    let pass = "<testcase name='adds'/><testcase name='sums'><properties><property name='seed' value='42'/></properties></testcase>";
    let fail = |seed: u64| {
        format!(
            "<testcase name='adds'/><testcase name='sums'><properties><property name='seed' value='{seed}'/></properties>\
             <failure message='expected 2'>at src/cart.ts:7:1</failure></testcase>"
        )
    };

    let first = push();
    work(true, "fine\n", pass);
    assert_eq!(of(&first)["run"]["state"], "succeeded");

    // Something it does not depend on changed.
    l.commit("README.md", "words");
    let again = push();
    let step = &again["steps"][0];
    assert_eq!((&again["run"]["state"], &step["reused_from"]), (&json!("succeeded"), &first["run"]["id"]), "{again}");
    assert_eq!(ask("runs.files", json!({ "run": again["run"]["id"] }))["items"][0]["name"], "r.xml");
    // Whoever repeats it wants it done.
    ask("runs.rerun", json!({ "run": again["run"]["id"] }));
    while s.engine.ring("acme", "workflows.queue", server::now()).unwrap() {}
    assert_eq!(work(true, "fine\n", pass)["cases"], Value::Null);

    // Something it depends on changed, and broke it.
    l.commit("src/cart.ts", "two");
    let broken = push();
    work(false, "src/cart.ts(7,1): error TS1: bad\n", &fail(7));
    let why = ask("runs.explain", json!({ "run": broken["run"]["id"] }));
    let _ = &why;
    std::thread::sleep(std::time::Duration::from_millis(1100));
    while s.engine.ring("acme", "workflows.alarm", server::now()).unwrap() {}
    // The case is given to the next attempt. It passes with another seed, and says that all is well.
    let took = work(true, "src/cart.ts(7,1): error TS1: bad\n", &format!("{}{}", pass, fail(7)));
    assert_eq!(took["cases"], json!([{ "step": "test", "test": "cart > sums", "seed": "7" }]));
    let r = of(&broken);
    assert_eq!(r["run"]["state"], "failed", "{r}");
    assert!(r["steps"][0]["note"].as_str().unwrap().contains("1 recorded cases failed again"), "{r}");
    let why = ask("runs.explain", json!({ "run": broken["run"]["id"] }));
    let cause = &why["causes"][0];
    assert_eq!((&why["suggestion"], &cause["kind"]), (&json!(true), &json!("change")), "{why}");
    assert_eq!(cause["files"][0], json!({ "path": "src/cart.ts", "line": 7, "changed": true }), "{why}");
    assert_eq!((&cause["tests"], &cause["lines"][0]["n"]), (&json!(["cart > sums"]), &json!(1)), "{why}");
}

/// CI-12, CI-13, LIFE-7 and WF-17: a deployment waits for approval, goes out in parts, is given the
/// secrets of its target and no other run is, and goes back by itself when it is not healthy.
#[test]
fn a_deployment_goes_out_in_parts_and_back_if_it_is_not_healthy() {
    let s = Site::with(|e| e.with(workflows::vault::Vault::new(vec![[1; 32]]).unwrap()));
    let ask = |op: &str, input: Value| s.ask(op, input).unwrap_or_else(|e| panic!("{op}: {e:?}"));
    let repo = s.create("shop", "private")["id"].clone();
    let place = format!("repo:{}", repo.as_str().unwrap());
    let eve = ask("access.add_member", json!({ "name": "Eve", "kind": "person" }))["id"].as_str().unwrap().to_owned();
    ask("access.give", json!({ "place": place, "to": { "member": eve }, "level": "manage" }));
    let eve = Actor::member(&eve, "api");
    let as_eve =
        |op: &str, input: Value| world::ask(&s.engine, "acme", &eve, op, input, None, server::now()).map(|r| r.output);
    let machine = ask("machines.add", json!({ "place": place, "name": "M", "hash": sha256_hex(b"key") }))["id"].clone();
    let as_machine = |op: &str, mut input: Value| {
        input["machine"] = machine.clone();
        input["key"] = "key".into();
        s.ask(op, input)
    };
    let policy = json!({ "branches": ["main"], "approvals": 1 });
    ask("targets.set", json!({ "place": place, "name": "production", "policy": policy }));
    ask(
        "secrets.set",
        json!({ "place": place, "target": "production", "name": "KEY", "value": "for production only" }),
    );

    let l = s.local("shop");
    l.git(&["remote", "add", "origin", &s.url("boss", "shop")]);
    let file = "name = 'Release'\non = [{ event = 'branch.moved' }]\n\
         may = { deploy = ['production'], secrets = ['KEY'], write = ['PLACE'] }\n\
         [[steps]]\nid = 'build'\nrun = 'make'\n\
         [[steps]]\nid = 'ship'\nrun = './ship'\nsecrets = ['KEY']\nenv = { MADE = '{{ steps.build.output.made }}' }\n\
         deploy = { to = 'production', parts = [10, 100], healthy = './check' }\n\
         [[steps]]\nid = 'after'\nrun = 'true'\n[[steps]]\nid = 'sly'\nneeds = []\nrun = 'env'\nsecrets = ['KEY']\nmay_fail = true\n";
    l.commit(".forge/workflows/release.toml", &file.replace("PLACE", &place));
    let ring = || {
        for _ in 0..20 {
            for t in ["workflows.queue", "workflows.deploy", "workflows.alarm"] {
                while s.engine.ring("acme", t, server::now()).unwrap() {}
            }
        }
    };
    let push = |branch: &str| {
        l.git(&["push", "-q", "origin", &format!("HEAD:{branch}")]);
        ring();
    };
    // Takes the next step, checks what it is, and ends it.
    let work = |expect: &str, ok: bool| {
        let w = as_machine("machines.take", json!({})).unwrap()["work"].clone();
        let env = &w["env"];
        let is = format!(
            "{} {} {}",
            w["command"].as_str().unwrap_or("nothing"),
            env["PERCENT"].as_str().unwrap_or("-"),
            env["MADE"].as_str().unwrap_or("-")
        );
        assert_eq!(is, expect, "{w}");
        if w.is_null() {
            return (w, None);
        }
        let secrets = as_machine("machines.secrets", json!({ "attempt": w["attempt"] })).ok();
        let output = if expect.starts_with("make") { json!({ "made": w["contents"]["commit"] }) } else { json!({}) };
        let note = if ok { "" } else { "The command ended with code 1." };
        as_machine("machines.finish", json!({ "attempt": w["attempt"], "ok": ok, "output": output, "note": note }))
            .unwrap();
        ring();
        (w, secrets)
    };
    let none = || assert_eq!(as_machine("machines.take", json!({})).unwrap()["work"], Value::Null);
    let now = || ask("targets.list", json!({ "place": place }))["targets"][0].clone();
    let head = || l.git(&["rev-parse", "HEAD"]);
    let approve = |commit: &str| json!({ "deployment": now()["busy"]["id"], "commit": commit, "approve": true });

    // Someone has to let the workflow do this at all.
    push("main");
    let kept = ask("workflows.in_code", json!({ "repo": repo }))["files"][0].clone();
    ask("workflows.accept", json!({ "workflow": kept["workflow"], "version": kept["waits"]["version"] }));
    l.commit("a", "1");
    push("main");
    let first = head();
    work("make - -", true);
    none();
    let sly = ask("runs.list", json!({ "place": place }))["items"][0]["id"].clone();
    let sly = ask("runs.get", json!({ "run": sly }));
    let sly = sly["steps"].as_array().unwrap().iter().find(|s| s["id"] == "sly").unwrap().clone();
    assert!(sly["note"].as_str().unwrap().contains("only given to deployments"), "{sly}");

    // Not by whoever asked for it, nor by an agent, nor for another version than the one they saw.
    assert_eq!(now()["busy"]["state"], "approval");
    assert!(format!("{:?}", s.ask("deployments.approve", approve(&first))).contains("someone else has to approve"));
    assert!(as_eve("deployments.approve", approve("another")).is_err());
    as_eve("deployments.approve", approve(&first)).unwrap();
    ring();
    let (_, secrets) = work(&format!("./ship 10 {first}"), true);
    assert_eq!(secrets.unwrap()["values"]["KEY"], "for production only");
    work(&format!("./check 10 {first}"), true);
    work(&format!("./ship 100 {first}"), true);
    assert_eq!(now()["live"], Value::Null);
    work(&format!("./check 100 {first}"), true);
    let t = now();
    assert_eq!((&t["live"]["contents"]["commit"], &t["busy"]), (&json!(first), &Value::Null), "{t}");
    work("true - -", true);

    // The next one is not healthy at 10%, so the first comes back, with the values it had.
    l.commit("a", "2");
    push("main");
    let second = head();
    work("make - -", true);
    let looked = as_eve("deployments.get", json!({ "deployment": now()["busy"]["id"] })).unwrap();
    assert_eq!((&looked["commits"], &looked["can_approve"]), (&json!([second]), &json!(true)), "{looked}");
    as_eve("deployments.approve", approve(&second)).unwrap();
    ring();
    let bad = now()["busy"]["id"].clone();
    work(&format!("./ship 10 {second}"), true);
    work(&format!("./check 10 {second}"), false);
    let (back, _) = work(&format!("./ship 100 {first}"), true);
    assert_eq!((&back["env"]["ROLLBACK"], &back["contents"]["commit"]), (&json!("1"), &json!(first)), "{back}");
    let t = now();
    assert_eq!((&t["live"]["contents"]["commit"], &t["busy"]), (&json!(first), &Value::Null), "{t}");
    let bad = ask("deployments.get", json!({ "deployment": bad }))["deployment"].clone();
    assert_eq!(bad["state"], "rolled_back", "{bad}");
    assert!(bad["note"].as_str().unwrap().contains("health check failed"), "{bad}");
    let run = ask("runs.get", json!({ "run": bad["run"] }));
    assert_eq!(run["run"]["state"], "failed", "{run}");

    // A live one goes back on request.
    l.commit("a", "3");
    push("main");
    let third = head();
    work("make - -", true);
    as_eve("deployments.approve", approve(&third)).unwrap();
    ring();
    let promoted = now()["busy"]["id"].clone();
    ask("deployments.promote", json!({ "deployment": promoted }));
    ask("deployments.pause", json!({ "deployment": promoted, "why": "" }));
    work(&format!("./ship 10 {third}"), true);
    none();
    ask("deployments.resume", json!({ "deployment": promoted }));
    ring();
    work(&format!("./check 10 {third}"), true);
    work(&format!("./ship 100 {third}"), true);
    work(&format!("./check 100 {third}"), true);
    assert_eq!(now()["live"]["contents"]["commit"], json!(third));
    work("true - -", true);
    ask("deployments.roll_back", json!({ "deployment": promoted, "why": "Prices are wrong" }));
    ring();
    work(&format!("./ship 100 {first}"), true);
    let t = now();
    assert_eq!((&t["live"]["contents"]["commit"], &t["live"]["state"]), (&json!(first), &json!("live")), "{t}");

    // It names the pull requests and tickets that it brings (CI-13), to those who can see them.
    let ticket =
        ask("tickets.create", json!({ "team": "core", "title": "Prices are too high" }))["id"].clone();
    l.commit("a", "3b");
    push("cheaper");
    work("make - -", true);
    let pull = ask(
        "pulls.create",
        json!({ "repo": repo, "branch": "cheaper", "title": "Lower the prices", "description": "As asked.", "closes": [ticket] }),
    )["pull"]["id"].clone();
    ask("pulls.merge", json!({ "pull": pull, "head": head() }));
    ring();
    work("make - -", true);
    let brings = |d: Value| d["brings"].clone();
    let it = json!({ "deployment": now()["busy"]["id"] });
    let expected =
        json!([{ "pull": format!("pull:{pull}"), "tickets": [format!("ticket:{}", ticket.as_str().unwrap())] }]);
    assert_eq!(brings(ask("deployments.get", it)), expected);

    // Another branch cannot deploy.
    l.commit("a", "4");
    push("try");
    work("make - -", true);
    let run = ask("runs.list", json!({ "place": place }))["items"][0]["id"].clone();
    let run = ask("runs.get", json!({ "run": run }));
    assert!(run.to_string().contains("only takes versions that are on main"), "{run}");
}

/// CI-14: each push to a branch brings a preview, which takes the place of the one before, and
/// deleting the branch closes it.
#[test]
fn a_preview_follows_its_branch_and_goes_with_it() {
    let s = Site::with(|e| e.with(workflows::vault::Vault::new(vec![[1; 32]]).unwrap()));
    let ask = |op: &str, input: Value| s.ask(op, input).unwrap_or_else(|e| panic!("{op}: {e:?}"));
    let place = format!("repo:{}", s.create("shop", "private")["id"].as_str().unwrap());
    let machine = ask("machines.add", json!({ "place": place, "name": "M", "hash": sha256_hex(b"key") }))["id"].clone();
    let l = s.local("shop");
    l.git(&["remote", "add", "origin", &s.url("boss", "shop")]);
    let file = "name = 'Try it'\non = [{ event = 'branch.moved', when = 'event.data.branch != \"main\"' }]\n\
                [[steps]]\nid = 'show'\nrun = 'make serve'\npreview = { port = 3000 }\n";
    l.commit(".forge/workflows/try.toml", file);
    l.git(&["push", "-q", "origin", "HEAD:main"]);
    let doing = std::cell::RefCell::new(Vec::new());
    let push = |branch: &str, n: &str| {
        l.commit("page", n);
        l.git(&["push", "-q", "origin", &format!("HEAD:{branch}")]);
        for _ in 0..5 {
            while s.engine.ring("acme", "workflows.queue", server::now()).unwrap() {}
        }
        let me = |mut input: Value| {
            (input["machine"], input["key"]) = (machine.clone(), "key".into());
            input
        };
        let work = ask("machines.take", me(json!({ "doing": *doing.borrow() })))["work"].clone();
        doing.borrow_mut().push(work["attempt"].clone());
        ask("machines.ready", me(json!({ "attempt": work["attempt"] })));
        work["door"]["id"].clone()
    };
    let door = |id: &Value| ask("previews.get", json!({ "preview": id }));
    let first = push("prices", "1");
    assert_eq!((&door(&first)["state"], &door(&first)["branch"]), (&json!("open"), &json!("prices")));
    let other = push("colors", "2");
    let second = push("prices", "3");
    assert_eq!(door(&first)["note"], "A newer version took its place.");
    assert_eq!(door(&second)["state"], "open");
    l.git(&["push", "-q", "origin", "--delete", "prices"]);
    assert_eq!(door(&other)["state"], "open", "that of another branch stays");
    let d = door(&second);
    assert_eq!((&d["state"], &d["note"]), (&json!("closed"), &json!("Its branch was deleted.")));
}

impl Site {
    /// Lets everything happen that is due, now and up to some minutes later.
    fn settle(&self) {
        while self.engine.registry().timers.keys().any(|k| self.engine.ring("acme", k, server::now()).unwrap())
            || self.engine.registry().workers.values().any(|w| w(&self.engine, "acme", server::now()).unwrap())
        {
        }
    }
}

/// CI-14: a preview of a pull request is there for as long as the pull request is open.
#[test]
fn a_preview_of_a_pull_request_goes_when_that_is_closed() {
    let s = Site::with(|e| e.with(workflows::vault::Vault::new(vec![[1; 32]]).unwrap()));
    let ask = |op: &str, input: Value| s.ask(op, input).unwrap_or_else(|e| panic!("{op}: {e:?}"));
    let place = format!("repo:{}", s.create("shop", "private")["id"].as_str().unwrap());
    let machine = ask("machines.add", json!({ "place": place, "name": "M", "hash": sha256_hex(b"key") }))["id"].clone();
    let l = s.local("shop");
    l.git(&["remote", "add", "origin", &s.url("boss", "shop")]);
    let file = "name = 'Try it'\non = [{ event = 'pull.tried', when = \"event.about.into == 'main' && !event.about.draft\" }]\n\
                [[steps]]\nid = 'show'\nrun = 'make serve'\npreview = { port = 3000 }\n";
    l.commit(".forge/workflows/try.toml", file);
    l.git(&["push", "-q", "origin", "HEAD:main"]);
    l.commit("page", "cheaper");
    l.git(&["push", "-q", "origin", "HEAD:prices"]);
    let pull = ask(
        "pulls.create",
        json!({ "repo": "shop", "branch": "prices", "title": "Lower the prices", "description": "Because of the season." }),
    );
    let pull = pull["pull"]["id"].clone();
    s.settle();
    let me = |mut input: Value| {
        (input["machine"], input["key"]) = (machine.clone(), "key".into());
        input
    };
    let work = ask("machines.take", me(json!({})))["work"].clone();
    ask("machines.ready", me(json!({ "attempt": work["attempt"] })));
    let door = || ask("previews.get", json!({ "preview": work["door"]["id"] }));
    assert_eq!((&door()["state"], &door()["about"]), (&json!("open"), &json!(format!("pull:{pull}"))));
    ask("pulls.close", json!({ "pull": pull }));
    assert_eq!((&door()["state"], &door()["note"]), (&json!("closed"), &json!("Its pull request was closed.")));
}

/// CI-19, G1: a merge queue waits for what other services report about the version it made.
#[test]
fn a_merge_queue_waits_for_what_another_service_reports() {
    let s = Site::new();
    let ask = |op: &str, input: Value| s.ask(op, input).unwrap_or_else(|e| panic!("{op}: {e:?}"));
    let id = s.create("app", "organization")["id"].as_str().unwrap().to_owned();
    let scanner = s.member("scanner", &format!("repo:{id}"), "write");
    let other = s.member("other", &format!("repo:{id}"), "write");
    let a = s.local("a");
    a.commit("a", "a");
    a.git(&["remote", "add", "origin", &s.url("boss", "app")]);
    a.git(&["push", "-q", "origin", "main"]);
    let rule = json!({ "pattern": "main", "queue": true, "reported": [{ "check": "licenses", "by": scanner }] });
    ask("code.set_rule", json!({ "repo": "app", "rule": rule }));
    let mut tested = Vec::new();
    for (branch, state) in [("good", "passed"), ("bad", "failed")] {
        a.git(&["checkout", "-q", "-b", branch, "main"]);
        let head = a.commit(branch, branch);
        a.git(&["push", "-q", "origin", branch]);
        let pull = ask(
            "pulls.create",
            json!({ "repo": "app", "branch": branch, "title": branch, "description": "Adds a file." }),
        )["pull"]["id"]
            .clone();
        s.settle();
        ask("queue.add", json!({ "pull": pull, "head": head }));
        s.settle();
        let log = s.engine.look("acme", s.boss.clone(), server::now(), |v| v.events(0, usize::MAX)).unwrap().0.0;
        let testing = log.iter().rev().find(|e| e.event.kind == "queue.testing").unwrap();
        let commit = testing.event.data["commit"].clone();
        let report = |who: &str, state: &str| {
            s.ask_as(who, "checks.report", json!({ "repo": id, "commit": commit, "name": "licenses", "state": state }))
                .unwrap();
            s.settle();
            ask("pulls.get", json!({ "pull": pull }))["pull"].clone()
        };
        assert_eq!(report(&other, "passed")["state"], "queued", "nobody can speak for the service");
        let p = report(&scanner, state);
        if state == "passed" {
            assert_eq!((&p["state"], &p["landed"]["commit"]), (&json!("merged"), &commit), "{p:#}");
        } else {
            let why = p["left_queue"]["reason"].as_str().unwrap();
            assert!(p["state"] == "open" && why.contains("licenses (reported) failed"), "{p:#}");
        }
        tested.push(commit);
    }
    assert_ne!(tested[0], tested[1]);
}
