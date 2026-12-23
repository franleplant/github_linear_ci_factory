//! The real runner program, taking work from the real server over HTTP, and running it in real
//! container images. Slow at first, because it fetches them, so it is a check of its own:
//! `scripts/check.sh runner`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use agents::talk::{Minds, Turn};
use files::store::Files;
use githost::Host;
use kernel::log::sha256_hex;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use server::mail::Post;
use sim::script::Script;
use sim::world;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use workflows::vault::Vault;

/// Google's copy of Docker Hub, which does not count how often it is asked.
const ALPINE: &str = "mirror.gcr.io/library/alpine:3.20";
/// Small, and with Git.
const GIT: &str = "mirror.gcr.io/library/buildpack-deps:bookworm-scm";
const REDIS: &str = "mirror.gcr.io/library/redis:7-alpine";
const KEY: &str = "the-key-of-this-machine";
const TOKEN: &str = "npm_0123456789abcdef";

struct Site {
    engine: Arc<Engine>,
    folder: PathBuf,
    at: String,
    boss: Actor,
    model: Arc<Script>,
    machine: String,
    runner: Mutex<Child>,
    _runtime: tokio::runtime::Runtime,
}
impl Drop for Site {
    fn drop(&mut self) {
        self.end_runner();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
impl Site {
    /// `name` is that of the test, which has folders of its own.
    fn new(name: &str) -> Self {
        // Images are kept between runs of this test. Steps have to be able to pass through every
        // folder above their own, which is not so in everyone's temporary one.
        let kept = Path::new("/var/tmp").join(format!("runner-tests-{name}"));
        let folder = Path::new("/var/tmp").join(format!("runner-site-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let files = Files::directory(&folder.join("files")).unwrap();
        let model = Arc::new(Script::default());
        let engine = app::engine(Arc::new(MemStore::default()), files);
        let engine = Arc::new(engine.with(Vault::new(vec![[1; 32]]).unwrap()).with(Minds(model.clone())));
        let boss = Actor::member(&world::found(&engine, "acme").owner, "api");
        let host = Host::new(engine.clone(), &folder.join("copies")).unwrap();
        let app = server::http::router(engine.clone(), None).merge(server::git::routes(engine.clone(), Arc::new(host)));
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
        let at = listener.local_addr().unwrap().to_string();
        runtime.spawn(async { axum::serve(listener, app).await.unwrap() });
        server::upkeep::start(&engine, Post::new(None, None, None).unwrap().into());
        let machine = json!({ "place": "org", "name": "M", "hash": sha256_hex(KEY.as_bytes()) });
        let machine = world::ask(&engine, "acme", &boss, "machines.add", machine, None, server::now()).unwrap();
        let machine = machine.output["id"].as_str().unwrap().to_owned();
        let runner = Mutex::new(start(&at, &machine, &kept));
        let s = Site { engine, folder, at, boss, model, machine, runner, _runtime: runtime };
        s.must("access.add_token", json!({ "name": "boss", "hash": sha256_hex(b"boss") }));
        s.must("secrets.set", json!({ "place": "org", "name": "TOKEN", "value": TOKEN }));
        s
    }
    fn end_runner(&self) {
        let mut r = self.runner.lock().unwrap();
        r.kill().unwrap();
        r.wait().unwrap();
    }
    fn ask(&self, op: &str, input: Value) -> Result<Value, Fault> {
        world::ask(&self.engine, "acme", &self.boss, op, input, None, server::now()).map(|r| r.output)
    }
    fn must(&self, op: &str, input: Value) -> Value {
        self.ask(op, input).unwrap_or_else(|e| panic!("{op}: {e:?}"))
    }
    fn workflow(&self, text: &str) -> Value {
        let w = self.must("workflows.save", json!({ "place": "team:core", "text": text }))["id"].clone();
        self.must("workflows.turn_on", json!({ "workflow": w }));
        w
    }
    fn start(&self, workflow: &Value, contents: &Value) -> Value {
        self.must("workflows.start", json!({ "workflow": workflow, "contents": contents }))["id"].clone()
    }
    fn until(&self, run: &Value, ready: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + Duration::from_secs(100);
        loop {
            let r = self.must("runs.get", json!({ "run": run }));
            if ready(&r) {
                return r;
            }
            assert!(self.runner.lock().unwrap().try_wait().unwrap().is_none(), "the runner ended");
            assert!(Instant::now() < end, "still {r}\n{}", self.log(run, 0));
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    fn ended(&self, run: &Value) -> Value {
        self.until(run, |r| ["succeeded", "failed", "cancelled"].contains(&r["run"]["state"].as_str().unwrap()))
    }
    fn run(&self, text: &str) -> (Value, String) {
        let run = self.start(&self.workflow(text), &Value::Null);
        (self.ended(&run), self.log(&run, 0))
    }
    fn log(&self, run: &Value, at: u64) -> String {
        let log = self.ask("runs.log", json!({ "run": run, "at": at, "item": 0, "limit": 1000 }));
        let line = |l: &Value| l["text"].as_str().unwrap().to_owned() + "\n";
        log.map_or_else(|e| format!("{e:?}"), |l| l["lines"].as_array().unwrap().iter().map(line).collect())
    }
    /// Puts files in a repository, and gives the commit as a run is told about it.
    fn push(&self, repo: &str, files: &[(&str, &str)]) -> Value {
        self.push_seen_by("private", repo, files)
    }
    fn push_seen_by(&self, visibility: &str, repo: &str, files: &[(&str, &str)]) -> Value {
        let at = self.folder.join(repo);
        let git = |args: &[&str]| {
            let mut c = Command::new("git");
            c.env_clear().env("PATH", std::env::var_os("PATH").unwrap()).env("HOME", &self.folder);
            c.args(["-c", "user.name=Ada", "-c", "user.email=ada@example.com"]).args(args).current_dir(&at);
            let o = c.output().unwrap();
            assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
            String::from_utf8(o.stdout).unwrap().trim().to_owned()
        };
        if !at.exists() {
            self.must("code.create", json!({ "name": repo, "visibility": visibility }));
            std::fs::create_dir_all(&at).unwrap();
            git(&["init", "-q", "-b", "main"]);
            git(&["remote", "add", "origin", &format!("http://me:boss@{}/git/acme/{repo}", self.at)]);
        }
        for (path, text) in files {
            let p = at.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        git(&["add", "-A"]);
        git(&["commit", "-q", "-m", "Change"]);
        git(&["push", "-q", "origin", "main"]);
        let id = self.must("code.repository", json!({ "repo": repo }))["id"].clone();
        json!({ "repo": id, "commit": git(&["rev-parse", "HEAD"]) })
    }
}
fn start(at: &str, machine: &str, kept: &Path) -> Child {
    let mut c = Command::new(env!("CARGO_BIN_EXE_runner"));
    c.args(["start", "--server", &format!("http://{at}"), "--org", "acme", "--machine", machine, "--at-once", "2"]);
    c.arg("--dir").arg(kept).env("RUNNER_KEY", KEY).env("MACHINE_SECRET", "of-the-machine");
    c.stdout(Stdio::null()).spawn().unwrap()
}
fn step(r: &Value, n: usize) -> &Value {
    &r["steps"][n]
}

/// EV-6, EV-8, EV-11: what tools write in a step becomes evidence about the version it ran on.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn what_a_step_keeps_becomes_evidence() {
    let s = Site::new("evidence");
    const TLC: &str = include_str!("../../../web/e2e/shop/evidence/second/tlc.txt");
    const CFG: &str = include_str!("../../../web/e2e/shop/evidence/second/Till.cfg");
    let code = s.push("shop", &[("tlc.txt", TLC), ("Till.cfg", CFG)]);
    let repo = code["repo"].as_str().unwrap();
    let claim = |text: &str, check: &str| {
        let c = s.must("evidence.add_claim", json!({ "repo": repo, "text": text }))["id"].clone();
        s.must("evidence.link", json!({ "repo": repo, "claim": c, "check": check, "reading": "What it says." }));
    };
    claim("A till adds up", "JUnit/s::adds_up");
    claim("Never more than was paid", "TLC/Till.NeverMoreThanPaid");
    let w = s.workflow(&format!(
        r#"
name = "Check"
on = [{{ by_hand = true }}]
[[steps]]
id = "test"
image = "{ALPINE}"
retries = 1
env = {{ ATTEMPT = "{{{{ run.attempt }}}}" }}
keep = [{{ path = "junit.xml", format = "junit" }}, {{ path = "out/*", format = "tlc", about = "model" }}]
run = '''
mkdir -p out && cp tlc.txt Till.cfg out/
result=""
test "$ATTEMPT" != 1 || result="<failure message='not yet'/>"
echo "<testsuite name='s' tests='1'><testcase classname='s' name='adds_up'>$result</testcase></testsuite>" > junit.xml
test "$ATTEMPT" != 1
'''
"#
    ));
    let run = s.start(&w, &code);
    let r = s.ended(&run);
    assert_eq!(r["run"]["state"], "succeeded", "{r}\n{}", s.log(&run, 0));
    let batches = s.must("evidence.list", json!({ "repo": repo }))["batches"].clone();
    let batches = batches.as_array().unwrap();
    assert_eq!(batches.len(), 4, "two of each attempt: {batches:?}");
    for b in batches {
        assert_eq!((&b["source"]["run"]["run"], &b["commit"]), (&run, &code["commit"]), "{b}");
        assert_eq!(b["source"]["run"]["environment"], ALPINE);
    }
    let on = json!({ "repo": repo });
    let all = s.must("evidence.properties", on)["properties"].clone();
    let of = |text: &str| all.as_array().unwrap().iter().find(|p| p["claim"]["text"] == text).unwrap().clone();
    let tested = of("A till adds up");
    assert_eq!((&tested["standing"]["supported"], &tested["standing"]["strength"]), (&json!(true), &json!("tested")));
    // Checked, and still only asserted: it is about a model, and nothing ties that to the code.
    let model = of("Never more than was paid");
    assert_eq!(model["support"][0]["result"]["ended"], "passed", "{model}");
    assert_eq!(
        (&model["standing"]["supported"], &model["support"][0]["why_not"]),
        (&json!(false), &json!("model_only"))
    );

    // One action makes it again.
    let id = tested["support"][0]["result"]["id"].clone();
    let again = s.must("evidence.repeat", json!({ "evidence": id }))["run"].clone();
    assert_ne!(again, run);
    s.ended(&again);
    assert_eq!(s.must("evidence.list", json!({ "repo": repo }))["batches"].as_array().unwrap().len(), 8);
}

/// CI-1, CI-6, CI-10, WF-11: code in, output and files out, and a secret that is never shown.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn a_step_gets_the_code_and_later_steps_get_what_it_made() {
    let s = Site::new("files");
    let sources = [("src/a.txt", "from the repository\n"), ("build.sh", "echo built > out/app\n")];
    let code = s.push_seen_by("organization", "payments", &sources);
    let w = s.workflow(&format!(
        r#"
name = "Build"
on = [{{ by_hand = true }}]
may = {{ secrets = ["TOKEN"], write = ["team:core"] }}
[[steps]]
id = "build"
image = "{ALPINE}"
secrets = ["TOKEN"]
env = {{ GREETING = "hello" }}
keep = [{{ path = "out/**" }}, {{ path = "*.none" }}]
run = '''
cat src/a.txt
mkdir -p out/deep
sh build.sh
echo two > out/deep/two
echo "$GREETING as $(id -u) on $COMMIT"
echo "secret $TOKEN and $(echo -n "x$TOKEN" | base64)"
echo "also $TOKEN" >&2
echo "made=out/app" >> "$OUTPUT"
echo "leak=$TOKEN" >> "$OUTPUT"
ticket='{{"team":"core","title":"From a step"}}'
{{ printf 'POST %s/api/v1/%s/tickets.create HTTP/1.1\r\nAuthorization: Bearer %s\r\n' "$FORGE_URL" "$FORGE_ORG" "$FORGE_TOKEN"
  printf 'Content-Type: application/json\r\nContent-Length: %s\r\n\r\n%s' "${{#ticket}}" "$ticket"; sleep 1; }} |
  nc 127.0.0.1 3128 > answer; grep -o "read something in secrets" answer || true; grep "From a step" answer
'''
[[steps]]
id = "use"
image = "{ALPINE}"
needs = ["build"]
take = ["build"]
env = {{ MADE = "{{{{ steps.build.output.made }}}}" }}
run = '''
echo "$MADE holds $(cat "$MADE") and $(cat out/deep/two)"
test -z "$TOKEN"
exit 3
'''
"#
    ));
    let run = s.start(&w, &code);
    let r = s.ended(&run);
    let log = s.log(&run, 0);
    assert_eq!(step(&r, 0)["state"], "succeeded", "{r}\n{log}");
    for said in
        ["from the repository", "hello as 0 on ", "secret *** and ", "also ***", "[There is no file *.none to keep]"]
    {
        assert!(log.contains(said), "{said} is missing in {log}");
    }
    assert!(log.contains(code["commit"].as_str().unwrap()));
    for r in [&log, &r.to_string()] {
        assert!(!r.contains(TOKEN) && !r.contains("bnBtXzAxMjM0NTY3ODlhYmNkZW"), "{r}");
    }
    assert_eq!(step(&r, 0)["output"], json!({ "made": "out/app", "leak": "***" }));
    let files = s.must("runs.files", json!({ "run": run }));
    let names: Vec<_> = files["items"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["out/app", "out/deep/two"]);

    let log = s.log(&run, 1);
    assert!(log.contains("out/app holds built and two"), "{log}");
    assert_eq!(
        (&step(&r, 1)["state"], &step(&r, 1)["note"]),
        (&json!("failed"), &json!("The command ended with code 3."))
    );

    // FAC-27: if fewer people can read the code than the team, a ticket there would tell the others.
    let run = s.start(&w, &s.push("secrets", &sources));
    assert_eq!(step(&s.ended(&run), 0)["state"], "failed");
    let log = s.log(&run, 0);
    assert!(log.contains("read something in secrets"), "{log}");
}

/// WF-12, CI-3: a step reaches only what the workflow names, and sees nothing of its machine.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn a_step_is_shut_in() {
    let s = Site::new("shut");
    let (r, log) = s.run(&format!(
        r#"
name = "Curious"
on = [{{ by_hand = true }}]
may = {{ reach = ["pypi.org"] }}
[[steps]]
id = "a"
image = "{ALPINE}"
run = '''
ask() {{ printf 'CONNECT %s HTTP/1.1\r\n\r\n' "$1" | nc -w 20 127.0.0.1 3128 | head -n 1; }}
echo "named: $(ask pypi.org:443)"
echo "other: $(ask example.com:443)"
echo "again: $(ask example.com:443)"
echo "metadata: $(ask 169.254.169.254:80)"
nc -w 2 1.1.1.1 443 < /dev/null && echo "went around it" || echo "no way around it"
cut -d: -f1 /proc/net/dev | tail -n +3 | tr -d ' ' | tr '\n' ' '; echo "are the networks"
cat /proc/*/environ | tr '\0' '\n' | grep -c -e of-the-machine -e "{KEY}" || echo "no key of the machine"
ls / | tr '\n' ' '; echo
test -e /home/user && echo "sees home" || echo "sees no home"
ps | wc -l
(mount -t tmpfs none /mnt 2>/dev/null && echo mounted) || echo "cannot mount"
echo 1 > /proc/sys/kernel/panic 2>/dev/null && echo "changed the system" || echo "cannot change the system"
touch /usr/bin/planted && chown 1000:1000 /usr/bin/planted 2>/dev/null || true; echo "can change its own files"
'''
"#
    ));
    assert_eq!(step(&r, 0)["state"], "succeeded", "{r}\n{log}");
    for said in [
        "named: HTTP/1.1 200 OK",
        "other: HTTP/1.1 403 Forbidden",
        "metadata: HTTP/1.1 403 Forbidden",
        "no way around it",
        "lo are the networks",
        "no key of the machine",
        "sees no home",
        "cannot mount",
        "cannot change the system",
        "can change its own files",
    ] {
        assert!(log.contains(said), "{said} is missing in {log}");
    }
    assert_eq!(log.matches("Blocked a connection to example.com").count(), 1, "{log}");
    // The next step starts from the image as it was.
    let (_, log) = s.run(&format!(
        "name = 'Next'\non = [{{ by_hand = true }}]\n[[steps]]\nid = 'a'\nimage = '{ALPINE}'\nrun = 'ls /usr/bin/planted'\n"
    ));
    assert!(log.contains("No such file"), "{log}");
}

/// CI-3: a step that wants more memory than its size has is ended, and the reason is given.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn a_step_cannot_use_up_the_machine() {
    if runner::limits::Limits::find() == runner::limits::Limits::None {
        // Said by the runner itself when it starts, too.
        println!("NOT CHECKED: this user may not limit memory here");
        return;
    }
    let s = Site::new("limits");
    let (r, log) = s.run(&format!(
        "name = 'Hungry'\non = [{{ by_hand = true }}]\n[[steps]]\nid = 'a'\nimage = '{ALPINE}'\nrun = 'cat /dev/zero > /dev/shm/all'\n"
    ));
    assert_eq!(step(&r, 0)["note"], "It used up the 4 GB of memory of its machine size.", "{r}\n{log}");
}

/// CI-5: a service is ready when the step starts, and explains itself if it does not get ready.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn services_are_ready_before_the_step() {
    let s = Site::new("services");
    let (r, log) = s.run(&format!(
        r#"
name = "With a database"
on = [{{ by_hand = true }}]
[[steps]]
id = "a"
image = "{ALPINE}"
services = [{{ image = "{REDIS}", port = 6379 }}]
run = "printf 'SET a 5\\r\\nINCR a\\r\\nQUIT\\r\\n' | nc localhost 6379"
"#
    ));
    assert_eq!(step(&r, 0)["state"], "succeeded", "{r}\n{log}");
    assert!(log.contains(":6"), "{log}");
    let (r, log) = s.run(&format!(
        r#"
name = "With a broken one"
on = [{{ by_hand = true }}]
[[steps]]
id = "a"
image = "{ALPINE}"
services = [{{ image = "{REDIS}", port = 6379, run = "echo I cannot start; exit 1" }}]
run = "echo started anyway"
"#
    ));
    assert!(step(&r, 0)["note"].as_str().unwrap().contains("it ended by itself"), "{r}");
    assert!(log.contains("I cannot start") && !log.contains("started anyway"), "{log}");
}

/// CI-4: what a step fetched is there for the next run, until what it depends on changes.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn a_cache_is_used_until_what_it_depends_on_changes() {
    let s = Site::new("cache");
    let first = s.push("shop", &[("lock", "one"), ("a", "a")]);
    let w = s.workflow(&format!(
        r#"
name = "Cached"
on = [{{ by_hand = true }}]
[[steps]]
id = "a"
image = "{ALPINE}"
cache = [{{ name = "deps", paths = ["deps", "/etc/apk"], key = ["lock"] }}]
run = '''
mkdir -p deps
echo "had $(cat deps/* 2>/dev/null | tr '\n' ' ')and $(cat /etc/apk/mine 2>/dev/null)."
ls /etc/apk/repositories
cat lock > deps/$(cat lock)
echo global >> /etc/apk/mine
'''
"#
    ));
    let go = |code: &Value| {
        let run = s.start(&w, code);
        let (r, log) = (s.ended(&run), s.log(&run, 0));
        assert_eq!(step(&r, 0)["state"], "succeeded", "{r}\n{log}");
        log
    };
    let log = go(&first);
    assert!(log.contains("The cache deps is empty") && log.contains("had and ."), "{log}");
    let same = s.push("shop", &[("a", "b")]);
    let log = go(&same);
    assert!(log.contains("The cache deps is up to date") && log.contains("had oneand global."), "{log}");
    let other = s.push("shop", &[("lock", "two")]);
    let log = go(&other);
    assert!(log.contains("The cache deps is from an earlier version") && log.contains("had oneand global."), "{log}");
    let log = go(&other);
    assert!(log.contains("up to date") && log.contains("had onetwoand global"), "{log}");
}

/// LIFE-5, CI-15: what is stopped really ends, and a step survives the loss of its machine.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn a_stopped_step_ends_and_a_lost_one_is_taken_again() {
    let s = Site::new("stop");
    let mark = format!("77{:05}", std::process::id() % 100_000);
    let running = || {
        let all = Command::new("ps").args(["-eo", "args"]).output().unwrap();
        String::from_utf8_lossy(&all.stdout).lines().any(|l| l == format!("sleep {mark}"))
    };
    let until = |run: &Value, want: bool| {
        let end = Instant::now() + Duration::from_secs(100);
        while running() != want {
            let r = s.must("runs.get", json!({ "run": run }));
            assert!(!want || r["run"]["state"] != "failed", "{r}");
            assert!(Instant::now() < end, "sleep {mark} running: {}", !want);
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    let text = format!(
        "name = 'Slow'\non = [{{ by_hand = true }}]\n[[steps]]\nid = 'a'\nimage = '{ALPINE}'\nretries = 1\n\
         run = 'echo begun; sleep {mark} & sleep {mark}'\n"
    );
    let w = s.workflow(&text);
    let run = s.start(&w, &Value::Null);
    until(&run, true);
    s.must("runs.cancel", json!({ "run": run }));
    until(&run, false);
    assert_eq!(s.ended(&run)["run"]["state"], "cancelled");
    // What it wrote last is sent a moment after it had to stop.
    let end = Instant::now() + Duration::from_secs(20);
    while !s.log(&run, 0).contains("begun") {
        assert!(Instant::now() < end, "{}", s.log(&run, 0));
        std::thread::sleep(Duration::from_millis(100));
    }

    // The machine breaks down. Nothing of the step is left on it, and another takes it over.
    let run = s.start(&w, &Value::Null);
    until(&run, true);
    s.end_runner();
    until(&run, false);
    *s.runner.lock().unwrap() = start(&s.at, &s.machine, &s.folder.join("other"));
    let r = s.until(&run, |r| step(r, 0)["attempt"] == 2);
    assert_eq!(r["run"]["state"], "running", "{r}");
    until(&run, true);
}

/// CI-3, CI-7, CI-8: one step on several images, test files divided over machines, and results that
/// show which test cannot be relied on.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn tests_run_in_parts_and_an_unreliable_one_is_found() {
    let s = Site::new("tests");
    let files: Vec<_> = (0..7).map(|n| (format!("tests/{n}.sh"), "true\n")).collect();
    let files: Vec<_> = files.iter().map(|(p, t)| (p.as_str(), *t)).collect();
    let code = s.push("shop", &files);
    let w = s.workflow(&format!(
        r#"
name = "Test"
on = [{{ by_hand = true }}]
[[steps]]
id = "images"
matrix = {{ alpine = ["3.19", "3.20"], size = ["small", "large"] }}
without = [{{ alpine = "3.19", size = "large" }}]
image = "mirror.gcr.io/library/alpine:{{{{ each.alpine }}}}"
env = {{ SIZE = "{{{{ each.size }}}}" }}
run = 'echo "version $(cut -d. -f1,2 /etc/alpine-release) $SIZE"'
[[steps]]
id = "test"
image = "{ALPINE}"
split = {{ into = 2, files = "tests/*.sh" }}
retries = 1
env = {{ ATTEMPT = "{{{{ run.attempt }}}}" }}
keep = [{{ path = "results.xml", format = "junit" }}]
run = '''
{{ echo "<testsuite name='shop'>"
  while read -r f; do
    echo "ran $f" >&2
    test "$f" = tests/3.sh && test "$ATTEMPT" = 1 && bad="<failure message='too late'/>" || bad=
    echo "<testcase name='$f' file='$f' time='1'>$bad</testcase>"
  done < "$TESTS"; echo "</testsuite>"; }} > results.xml
! grep -q failure results.xml
'''
"#
    ));
    let run = s.start(&w, &code);
    let r = s.ended(&run);
    assert_eq!(r["run"]["state"], "succeeded", "{r}");
    let log = |step: &str, item: u64| {
        let all = r["steps"].as_array().unwrap();
        let at = all.iter().find(|s| s["id"] == step).unwrap()["at"].clone();
        let log = s.must("runs.log", json!({ "run": run, "at": at, "item": item, "limit": 1000 }));
        log["lines"].as_array().unwrap().iter().map(|l| l["text"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    for (n, said) in ["version 3.19 small", "version 3.20 small", "version 3.20 large"].iter().enumerate() {
        assert!(log("images", n as u64 + 1).iter().any(|l| l == said), "{:?}", log("images", n as u64 + 1));
    }
    let results = s.must("tests.results", json!({ "run": run }));
    assert_eq!((&results["passed"], &results["failed"]), (&json!(7), &json!(0)), "{results}");

    let known = s.must("tests.unreliable", json!({ "place": "team:core" }));
    let known = known["items"].as_array().unwrap();
    assert_eq!(known.len(), 1, "{known:?}");
    assert_eq!((&known[0]["test"], &known[0]["times"]), (&json!("shop > tests/3.sh"), &json!(1)));

    // Set aside, its failure no longer fails the step, and the step says so.
    let which = json!({ "workflow": w, "step": "test", "test": "shop > tests/3.sh" });
    let mut aside = which.clone();
    aside["reason"] = "It waits for a clock.".into();
    aside["until"] = (server::now() + 60_000).into();
    s.must("tests.set_aside", aside);
    let run = s.start(&w, &code);
    let r = s.ended(&run);
    assert_eq!(r["run"]["state"], "succeeded", "{r}");
    assert!(r.to_string().contains("without counting 1 failed tests"), "{r}");
    let results = s.must("tests.results", json!({ "run": run }));
    let first = &results["tests"][0];
    assert_eq!(
        (&first["outcome"], &first["change"], &first["unreliable"]),
        (&json!("failed"), &json!("broken"), &json!(true))
    );
    assert_eq!(first["message"], "too late");
    let history = s.must("tests.history", which);
    assert_eq!(history["results"].as_array().unwrap().len(), 3, "{history}");
}

/// FAC-3, FAC-5, FAC-13, FAC-15: an agent changes code on a machine of its own, as itself, and what it
/// started goes on running while it thinks.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn an_agent_works_on_code_and_pushes_it() {
    let s = Site::new("agent");
    let code = s.push("shop", &[("src/a.txt", "one\ntwo\n"), ("AGENTS.md", "Write in lower case.\n")]);
    let model = json!({ "name": "big", "context": 200_000, "output": 4000, "sees": true });
    s.must(
        "providers.connect",
        json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model] }),
    );
    let repo = code["repo"].as_str().unwrap();
    let agent = format!(
        "name = 'Coder'\ninstructions = 'Change code.'\nhands = ['read', 'change', 'run']\nmachine = {{ image = '{GIT}' }}\nmay = {{ write = ['repo:{repo}'] }}"
    );
    s.must("agents.save", json!({ "text": agent }));
    let run = |c: &str| ("run", json!({ "command": c }));
    let png = "printf '\\211PNG\\r\\n\\032\\nrest' > shot.png";
    s.model.says(vec![
        vec![("read", json!({ "path": "." })), ("search", json!({ "text": "tw" }))],
        vec![
            ("edit", json!({ "path": "src/a.txt", "old": "two", "new": "three" })),
            ("edit", json!({ "path": "src/a.txt", "old": "missing", "new": "x" })),
            ("write", json!({ "path": "out/new.txt", "text": "made\n" })),
            ("read", json!({ "path": "../../etc/passwd" })),
        ],
        vec![
            run("git add src && git commit -qm Change && git push -q origin HEAD:refs/heads/fix && git log -1 --format='by %an'"),
            run("(while true; do date +%s%N > /tmp/tick; sleep 0.1; done) > /dev/null 2>&1 &"),
            run("echo token $FORGE_TOKEN; exit 4"),
            ("run", json!({ "command": "sleep 60 & sleep 61", "seconds": 1 })),
        ],
        vec![
            run("a=$(cat /tmp/tick); sleep 0.5; test $a != $(cat /tmp/tick) && echo ticks; cat /proc/[0-9]*/cmdline | tr '\\0' ' ' | grep -c 'sleep 6[01]'"),
            run(png),
            ("read", json!({ "path": "/work/shot.png" })),
            run("curl -sS https://example.com"),
        ],
        vec![("finish", json!({ "outcome": "done", "summary": "Changed it.", "produced": ["branch:fix"] }))],
    ]);
    let w = s.workflow(&format!(
        r#"
name = "Change"
on = [{{ by_hand = true }}]
may = {{ write = ["repo:{repo}"] }}
[[steps]]
id = "change"
keep = [{{ path = "out/**" }}]
[steps.agent]
agent = "Coder"
task = "Change it."
"#
    ));
    let id = s.start(&w, &code);
    let r = s.ended(&id);
    let log = s.log(&id, 0);
    assert_eq!(step(&r, 0)["state"], "succeeded", "{r}\n{log}");
    let heard = s.model.heard.lock().unwrap();
    assert!(heard[0].system.contains("Write in lower case."), "{}", heard[0].system);
    let results: Vec<_> = heard[4]
        .turns
        .iter()
        .filter_map(|t| if let Turn::Results(all) = t { Some(all) } else { None })
        .flatten()
        .collect();
    let said: Vec<(&str, bool)> = results.iter().map(|d| (d.text.as_str(), d.failed)).collect();
    assert_eq!(said[0], (".git/\nAGENTS.md\nsrc/", false));
    assert_eq!(said[1], ("src/a.txt:2: two\n", false));
    assert_eq!(said[2], ("Changed src/a.txt in 1 place.", false));
    assert!(said[3].1 && said[3].0.contains("does not contain"), "{said:?}");
    assert!(said[5].1 && said[5].0.contains("leads out of the folder"), "{said:?}");
    assert_eq!(said[6], ("by Coder\n", false));
    assert_eq!(said[7], ("(It wrote nothing.)", false));
    assert_eq!(said[8], ("token ***\n\n(It ended with code 4.)", true));
    assert!(said[9].1 && said[9].0.contains("still ran after 1 seconds"), "{said:?}");
    assert!(said[10].0.starts_with("ticks") && said[10].0.contains("\n0\n"), "{said:?}");
    assert_eq!(results[12].picture.as_ref().unwrap().media, "image/png");
    assert!(said[13].1 && log.contains("Blocked a connection to example.com"), "{said:?}\n{log}");
    let branch = s.must("code.branches", json!({ "repo": "shop" })).to_string();
    assert!(branch.contains("fix"), "{branch}");
    let files = s.must("runs.files", json!({ "run": id })).to_string();
    assert!(files.contains("out/new.txt"), "{files}");
}
