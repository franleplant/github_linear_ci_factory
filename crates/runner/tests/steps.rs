//! The real runner program, taking work from the real server over HTTP, and running it in real
//! container images. Slow at first, because it fetches them, so it is a check of its own:
//! `scripts/check.sh runner`.

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

mod common;

use agents::talk::Turn;
use common::*;
use kernel::Actor;
use kernel::log::sha256_hex;
use serde_json::{Value, json};
use sim::world;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

/// Google's copy of Docker Hub, which does not count how often it is asked.
const ALPINE: &str = "mirror.gcr.io/library/alpine:3.20";
/// Small, and with Git.
const GIT: &str = "mirror.gcr.io/library/buildpack-deps:bookworm-scm";
const REDIS: &str = "mirror.gcr.io/library/redis:7-alpine";
/// Has a web server.
const BUSYBOX: &str = "mirror.gcr.io/library/busybox:1.36";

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
echo "The key is $TOKEN" > out/report.txt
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
machines = "{KIND}"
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
    assert_eq!(names, ["out/app", "out/deep/two", "out/report.txt"]);
    // What a step keeps can be read by more people than may use its secrets.
    let hidden = json!({ "hash": sha256_hex(b"The key is ***\n") });
    assert_eq!(s.must("origin.find", hidden)["items"].as_array().unwrap().len(), 1);

    // CI-11: anyone who has the file can find out what made it, and check that with other tools.
    let hash = sha256_hex(b"built\n");
    let found = s.must("origin.find", json!({ "hash": hash }))["items"][0].clone();
    let made = &found["statement"]["predicate"]["buildDefinition"];
    let from = made["resolvedDependencies"].to_string();
    assert!(from.contains(code["commit"].as_str().unwrap()) && from.contains(ALPINE), "{found:#}");
    assert!(made["resolvedDependencies"][1]["digest"]["sha256"].as_str().unwrap().len() == 64, "{found:#}");
    assert!(made["externalParameters"]["command"].as_str().unwrap().contains("sh build.sh"));
    assert!(!found.to_string().contains(TOKEN));
    assert!(s.openssl_accepts(&found["envelope"], |payload| payload));
    assert!(!s.openssl_accepts(&found["envelope"], |payload| payload.replace("build.sh", "other.sh")));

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

/// CI-21: as programs for the large clouds read it, and shown nowhere.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn a_step_finds_the_proof_of_who_it_is_in_a_file() {
    let s = Site::new("proofs");
    let (r, log) = s.run(&format!(
        "name = 'W'\non = [{{ by_hand = true }}]\nmay = {{ prove = ['sts.amazonaws.com'] }}\n\
         [[steps]]\nid = 'a'\nimage = '{ALPINE}'\nprove = {{ AWS_WEB_IDENTITY_TOKEN_FILE = 'sts.amazonaws.com' }}\n\
         run = \'\'\'\nF=$AWS_WEB_IDENTITY_TOKEN_FILE\necho \"it is $(cat $F), in $F\"\nawk -F. '{{print \"parts\", NF}}' $F\n\
         ln -s /etc/passwd \"$F.other\" 2>/dev/null || echo cannot add\n\
         echo \"token=$(cat $F)\" >> $OUTPUT\necho \"end=$(cut -d. -f3 $F)\" >> $OUTPUT\n\
         echo \"length=$(cut -d. -f3 $F | tr -d '\\n' | wc -c)\" >> $OUTPUT\n\'\'\'\n"
    ));
    assert_eq!(r["run"]["state"], "succeeded", "{log}");
    assert!(log.contains("it is ***, in /.step/proofs/AWS_WEB_IDENTITY_TOKEN_FILE\nparts 3\ncannot add\n"), "{log}");
    assert_eq!(step(&r, 0)["output"], json!({ "token": "***", "end": "***", "length": "342" }));
}

/// G14, ACC-14: what a command loads from outside is told before it arrives.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn a_command_that_reaches_outside_leaves_later_steps_without_secrets() {
    let s = Site::new("reaches");
    let step = |id: &str, to: &str| {
        format!(
            "[[steps]]\nid = '{id}'\nimage = '{ALPINE}'\nretries = 0\nsecrets = ['TOKEN']\nrun = \"\"\"\n\
             test -n \"$TOKEN\" && echo has it\n\
             printf 'CONNECT {to}:443 HTTP/1.1\\\\r\\\\n\\\\r\\\\n' | nc -w 20 127.0.0.1 3128 | head -n 1\n\"\"\"\n"
        )
    };
    let top =
        "name = 'W'\non = [{ by_hand = true }]\nmay = { reach = ['pypi.org', 'github.com'], secrets = ['TOKEN'] }\n";
    let all = [step("a", "pypi.org"), step("b", "github.com"), step("c", "pypi.org")].concat();
    let run = s.start(&s.workflow(&format!("{top}{all}")), &Value::Null);
    let r = s.ended(&run);
    for at in [0, 1] {
        let log = s.log(&run, at);
        assert!(log.contains("has it") && log.contains("200 OK"), "{log}");
    }
    assert_eq!((&r["steps"][0]["reached"], &r["steps"][1]["reached"]), (&Value::Null, &json!(["github.com"])), "{r}");
    let last = r["steps"][2]["note"].as_str().unwrap();
    assert!(last.contains("not given TOKEN") && last.contains("github.com"), "{r}");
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

/// CI-4, EV-9, G6: a step that says what it depends on is given nothing else of the repository.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn a_step_is_given_only_what_it_says_it_depends_on() {
    let s = Site::new("only");
    let code =
        s.push("shop", &[("src/a b.txt", "one"), ("src/deep/c", "two"), ("Makefile", "all:"), ("README.md", "words")]);
    let w = s.workflow(&format!(
        r#"
name = "Only"
on = [{{ by_hand = true }}]
[[steps]]
id = "a"
image = "{ALPINE}"
reuse = ["src", "Make*"]
run = "find . -type f | sort | tr '\\n' '|'; echo; cat 'src/a b.txt'; ls -a | tr '\\n' ' '"
"#
    ));
    let run = s.start(&w, &code);
    let (r, log) = (s.ended(&run), s.log(&run, 0));
    assert_eq!(step(&r, 0)["state"], "succeeded", "{r}\n{log}");
    assert!(log.contains("./Makefile|./src/a b.txt|./src/deep/c|") && log.contains("one"), "{log}");
    assert!(!log.contains("README.md") && !log.contains(".git "), "{log}");
    assert!(log.contains("Checked out 3 files of"), "{log}");
}

/// CI-4, EV-9: a result that is used again is evidence about the new version too, also when it
/// depends on what another step made.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn evidence_of_a_result_used_again_counts_for_the_new_version() {
    let s = Site::new("again");
    let first = s.push("shop", &[("src/a", "one"), ("README.md", "words")]);
    let repo = first["repo"].as_str().unwrap();
    let claim = s.must("evidence.add_claim", json!({ "repo": repo, "text": "It adds up" }))["id"].clone();
    let link = json!({ "repo": repo, "claim": claim, "check": "JUnit/s::adds_up", "reading": "It adds." });
    s.must("evidence.link", link);
    let w = s.workflow(&format!(
        r#"
name = "Again"
on = [{{ by_hand = true }}]
[[steps]]
id = "make"
image = "{ALPINE}"
reuse = ["src/**"]
keep = [{{ path = "made" }}]
run = "cp src/a made"
[[steps]]
id = "test"
image = "{ALPINE}"
take = ["make"]
reuse = ["Makefile"]
keep = [{{ path = "r.xml", format = "junit" }}]
run = '''
cat made
echo '<testsuite name="s"><testcase classname="s" name="adds_up"/></testsuite>' > r.xml
'''
"#
    ));
    let stands = || {
        let all = s.must("evidence.properties", json!({ "repo": repo }))["properties"].clone();
        (all[0]["standing"]["supported"].clone(), all[0]["support"][0]["result"].clone())
    };
    let go = |code: &Value| {
        let run = s.start(&w, code);
        let r = s.ended(&run);
        assert_eq!(r["run"]["state"], "succeeded", "{r}\n{}{}", s.log(&run, 0), s.log(&run, 1));
        r
    };
    let made = go(&first)["run"]["id"].clone();
    assert_eq!(stands().0, true);

    let words = s.push("shop", &[("README.md", "other words")]);
    // What it takes from another step comes from files that it does not name.
    assert_eq!(stands().0, false);
    let r = go(&words);
    assert_eq!(step(&r, 1)["reused_from"], made, "{r}");
    let (supported, result) = stands();
    assert_eq!((&supported, &result["current"]), (&json!(true), &json!(true)), "{result}");

    let code = s.push("shop", &[("src/a", "two")]);
    assert_eq!(stands().0, false);
    assert_eq!(step(&go(&code), 1)["reused_from"], Value::Null);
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
    *s.runner.lock().unwrap() = start(&s.at, &s.machine, &s.folder.join("other"), &[]);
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

    // The team of the workflow has a ticket about it.
    let ticket = s.must("tickets.get", json!({ "ticket": known[0]["ticket"] })).to_string();
    assert!(ticket.contains("shop > tests/3.sh passes and fails on the same contents"), "{ticket}");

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

/// A request at an address of this server, and what it answered: status, headers, and text.
fn get(s: &Site, host: &str, path: &str, headers: &[(&str, &str)]) -> (u16, ureq::http::HeaderMap, String) {
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).build().into();
    let mut r = agent.get(format!("http://{}{path}", s.at)).header("host", host);
    for (k, v) in headers {
        r = r.header(*k, *v);
    }
    let mut a = r.call().unwrap();
    let text = a.body_mut().read_to_string().unwrap();
    (a.status().as_u16(), a.headers().clone(), text)
}
/// Splits `http://HOST/PATH`.
fn whole(address: &str) -> (&str, String) {
    let (host, path) = address.strip_prefix("http://").unwrap().split_once('/').unwrap();
    (host, format!("/{path}"))
}

/// CI-14: a change can be tried by whoever may see it, at an address of its own, until it is closed.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn a_preview_can_be_visited_until_it_is_closed() {
    let s = Site::new("preview");
    let w = s.workflow(&format!(
        r#"
name = "Try it"
on = [{{ by_hand = true }}]
[[steps]]
id = "show"
image = "{BUSYBOX}"
preview = {{ port = 8000, hours = 1 }}
run = '''
mkdir -p www/cgi-bin
echo "the change itself" > www/index.html
printf '#!/bin/sh\necho; echo "cookies: $HTTP_COOKIE. as $HTTP_X_FORWARDED_HOST. sent $(cat)"\n' > www/cgi-bin/echo
chmod +x www/cgi-bin/echo
head -c 3000000 /dev/zero > www/large
exec httpd -f -p 8000 -h www
'''
[[steps]]
id = "after"
image = "{ALPINE}"
run = "echo it is up"
"#
    ));
    let run = s.start(&w, &Value::Null);
    let r = s.ended(&run);
    assert_eq!(r["run"]["state"], "succeeded", "the run goes on once it can be visited: {r}");
    let id = step(&r, 0)["output"]["preview"].as_str().unwrap().to_owned();
    let d = s.must("previews.get", json!({ "preview": id }));
    assert_eq!((&d["state"], &d["minutes"]), (&json!("open"), &json!(60)), "{d}");

    let own = format!("{id}-acme.localhost:{}", s.at.rsplit(':').next().unwrap());
    let main = own.split_once('.').unwrap().1.to_owned();
    // Without a pass one is sent to where people sign in, and nobody without a session gets one.
    let (status, h, _) = get(&s, &own, "/large?x=1", &[]);
    let enter = h["location"].to_str().unwrap();
    assert_eq!((status, enter), (303, format!("http://{main}/enter/acme/{id}?to=%2Flarge%3Fx%3D1").as_str()));
    let (host, path) = whole(enter);
    let (_, h, _) = get(&s, host, &path, &[]);
    assert_eq!(h["location"], format!("/acme/workflows/preview/{id}"));
    let (_, h, _) = get(&s, host, &path, &[("authorization", "Bearer boss")]);
    let pass = h["location"].to_str().unwrap().to_owned();
    let (host, path) = whole(&pass);
    assert_eq!(host, own);
    let (_, h, _) = get(&s, host, &path, &[]);
    assert_eq!(h["location"], "/large?x=1");
    let cookie = h["set-cookie"].to_str().unwrap().split(';').next().unwrap().to_owned();
    let both = format!("theirs=1; {cookie}");
    let mine = [("cookie", both.as_str())];

    assert!(get(&s, &own, "/", &mine).2.contains("the change itself"));
    assert_eq!(get(&s, &own, "/large", &mine).2.len(), 3_000_000);
    let (_, _, said) = get(&s, &own, "/cgi-bin/echo", &mine);
    // What lets them in is not shown to the program.
    assert!(said.contains(&format!("cookies: theirs=1. as {own}.")), "{said}");
    // Many at once, more than there are lines waiting.
    std::thread::scope(|t| {
        let all: Vec<_> = (0..30).map(|_| t.spawn(|| get(&s, &own, "/large", &mine).2.len())).collect();
        assert!(all.into_iter().all(|a| a.join().unwrap() == 3_000_000));
    });
    // Nothing of Plumbline is at that address, and a pass for one is of no use for another.
    assert_eq!(get(&s, &own, "/api/v1/acme/tickets.list", &mine).0, 404);
    let other = own.replacen(&id, "other", 1);
    assert_eq!(get(&s, &other, "/", &mine).0, 303);

    s.must("previews.close", json!({ "preview": id }));
    let (status, _, said) = get(&s, &own, "/", &mine);
    assert_eq!(status, 404, "{said}");
    assert!(said.contains(&format!("http://{main}/acme/workflows/preview/{id}")), "{said}");
}

/// CI-17: a person gets a terminal in the environment of a step that failed, without its secrets.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn a_terminal_opens_where_a_step_failed() {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    // It also runs on its own, below.
    let s = Site::new(&std::env::var("TERMINAL_SITE").unwrap_or("terminal".into()));
    let code = s.push("shop", &[("price.txt", "12 euros\n")]);
    let w = s.workflow(&format!(
        r#"
name = "Broken"
on = [{{ by_hand = true }}]
may = {{ secrets = ["TOKEN"] }}
[[steps]]
id = "a"
image = "{ALPINE}"
secrets = ["TOKEN"]
env = {{ SHOP = "north" }}
run = "echo left behind > found; exit 3"
"#
    ));
    let run = s.start(&w, &code);
    assert_eq!(s.ended(&run)["run"]["state"], "failed");
    let d = s.must("runs.open_terminal", json!({ "run": run, "at": 0, "command_first": true }));
    let id = d["id"].as_str().unwrap().to_owned();
    let behind = d["run"].clone();
    let until = |state: &str| {
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            let d = s.must("previews.get", json!({ "preview": id }));
            if d["state"] == state {
                return d;
            }
            assert!(Instant::now() < end, "{d}\n{}", s.log(&behind, 0));
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    until("open");
    let origin = format!("http://localhost:{}", s.at.rsplit(':').next().unwrap());
    let connect = |origin: &str| {
        let mut r = format!("ws://{}/terminal/acme/{id}", s.at).into_client_request().unwrap();
        r.headers_mut().insert("authorization", "Bearer boss".parse().unwrap());
        r.headers_mut().insert("origin", origin.parse().unwrap());
        tokio_tungstenite::client_async(
            r,
            std::net::TcpStream::connect(&s.at)
                .map(|t| {
                    t.set_nonblocking(true).unwrap();
                    tokio::net::TcpStream::from_std(t).unwrap()
                })
                .unwrap(),
        )
    };
    s.runtime.block_on(async {
        assert!(connect("http://evil.example").await.is_err());
        let (mut t, _) = connect(&origin).await.unwrap();
        let mut seen = String::new();
        t.send(Message::Text(r#"{"columns":91,"rows":33}"#.into())).await.unwrap();
        for (typed, want) in [
            ("", "ended with code 3"),
            ("cat price.txt found; echo $SHOP-$((40+2))\r", "12 euros\r\nleft behind\r\nnorth-42"),
            ("echo \"[$TOKEN]\"; stty size\r", "[]\r\n33 91"),
            // Only a terminal of its own passes this on to the program that runs in it.
            // What it interrupts says itself that it runs: before that, only the shell would hear it.
            ("sh -c 'echo star\"\"ted; exec sleep 1000'; echo went $((1+1))\r", "started"),
            ("\u{3}", "^C"),
            ("test -t 0 && echo is $((3+3))\r", "is 6"),
        ] {
            t.send(Message::Binary(typed.as_bytes().to_vec().into())).await.unwrap();
            let from = seen.len();
            while !seen[from.saturating_sub(if typed.is_empty() { from } else { 0 })..].contains(want) {
                let m = tokio::time::timeout(Duration::from_secs(15), t.next()).await;
                match m.unwrap_or_else(|_| panic!("{want:?} is missing in {seen}")) {
                    Some(Ok(Message::Binary(b))) => seen += &String::from_utf8_lossy(&b),
                    Some(Ok(_)) => {}
                    other => panic!("{other:?} after {seen}"),
                }
            }
        }
        // A second one sees what happened so far.
        let (mut u, _) = connect(&origin).await.unwrap();
        let past = u.next().await.unwrap().unwrap().into_data();
        assert!(String::from_utf8_lossy(&past).contains("north-42"));
        t.send(Message::Binary(b"exit\r".to_vec().into())).await.unwrap();
    });
    assert_eq!(until("closed")["note"], "Its shell was left.");
    // What was done there stays on record.
    assert!(s.log(&behind, 0).contains("north-42"));
}

/// CI-20: a branch opens in a running environment, and what was not pushed is there the next time.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn a_workbench_goes_on_with_what_was_not_pushed() {
    let s = Site::new("workbench");
    let code = s.push("shop", &[("price.txt", "12 euros\n"), (".gitignore", "ignored\n")]);
    let place = format!("repo:{}", code["repo"].as_str().unwrap());
    let text = format!(
        "name = 'Places'\n[[steps]]\nid = 'w'\nimage = '{GIT}'\nsetup = 'echo set up > /tmp/is'\nworkbench = {{}}\n"
    );
    s.must("workflows.save", json!({ "place": place, "text": text, "on": true }));
    let open = || {
        let d = s.must("workbenches.open", json!({ "repo": code["repo"], "branch": "main" }));
        reaches(&s, &d, "open");
        d
    };
    let close = |d: &Value| {
        s.must("previews.close", json!({ "preview": d["id"] }));
        assert_eq!(reaches(&s, d, "closed")["note"], "Closed by Owner.");
    };

    let d = open();
    let said = types(
        &s,
        &d,
        &[
            ("cat /tmp/is; echo \"on $(git branch --show-current), [$CI]\"\r", "set up\r\non main, []"),
            ("git push -q origin main:other; echo pushed $?\r", "pushed 1"),
            ("echo stashed > price.txt; git stash -q; git switch -qc fix; echo 13 euros > price.txt\r", ""),
            ("git commit -qam Dearer; git tag mine; echo 14 euros > price.txt; echo new > new; echo x > ignored\r", ""),
            // What keeps the work must not do what the repository's own settings say.
            (
                "echo 'echo ran >> /work/ran' > /tmp/x; git config core.fsmonitor 'sh /tmp/x'; echo do$((1+1))ne\r",
                "do2ne",
            ),
            ("exit\r", "This is a new shell"),
        ],
    );
    assert!(said.contains("not files that Git ignores"), "{said}");
    close(&d);
    let log = s.log(&d["run"], 0);
    assert!(log.contains("is not in this log") && !log.contains("euros"), "{log}");

    // It can be taken out, and gone on with somewhere else.
    let asked = format!("http://{}/unpushed/acme/{}", s.at, d["id"].as_str().unwrap());
    let copy = s.folder.join("copy");
    std::fs::create_dir_all(&copy).unwrap();
    let sh = |script: &str| {
        let o = Command::new("sh").args(["-ec", script]).current_dir(&copy).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap()
    };
    let address = format!("http://x:boss@{}/git/acme/{}", s.at, code["repo"].as_str().unwrap());
    let there = sh(&format!(
        "curl -sf --noproxy '*' -H 'authorization: Bearer boss' -o main.bundle {asked}
        export GIT_CONFIG_NOSYSTEM=1 HOME=$PWD no_proxy='*'; git clone -q {address} shop; cd shop
        git fetch -q ../main.bundle refs/unpushed; git restore --source FETCH_HEAD --staged --worktree :/
        git status --short; cat price.txt; git fetch -q ../main.bundle 'refs/heads/*:refs/remotes/workbench/*'
        git log -1 --format='%s' workbench/fix"
    ));
    assert_eq!(there, "A  new\nM  price.txt\n14 euros\nDearer\n");

    // Somebody else goes on meanwhile.
    s.push("shop", &[("other.txt", "theirs\n")]);
    let d = open();
    let said = types(
        &s,
        &d,
        &[
            (
                "export GIT_PAGER=cat; echo $(git status --short --branch); git log --format='%an: %s' -2\r",
                "## fix M price.txt ?? new\r\nOwner: Dearer\r\nAda: Change",
            ),
            (
                "echo $(cat price.txt new) $(git tag) $(git stash list | wc -l) $(ls) $(git show origin/main:other.txt)\r",
                "14 euros new mine 1 new price.txt theirs",
            ),
            (
                "git stash drop -q; git checkout -qf main; git clean -fdq; git branch -qD fix; git tag -d mine; echo a$((3+4))\r",
                "a7",
            ),
        ],
    );
    assert!(!said.contains("Getting ready ended"), "{said}");
    close(&d);

    // Nothing is left to keep, so the branch is as the server has it. A branch from outside is not
    // offered here, and its own is pushed like anywhere else.
    let outside = Actor { run: Some("1".into()), untrusted: true, ..s.boss.clone() };
    let moves = json!([{ "name": "refs/heads/evil", "from": null, "to": code["commit"] }]);
    let input = json!({ "repo": code["repo"], "moves": moves });
    world::ask(&s.engine, "acme", &outside, "code.push", input, None, server::now()).unwrap();
    // From now on it has a secret, which whoever opens it can read.
    s.must("secrets.set", json!({ "place": place, "name": "SHOP_KEY", "value": "open sesame" }));
    let allow = json!({
        "repo": code["repo"], "member": d["opened_by"]["member"], "secret": "SHOP_KEY", "they_can_read_it": true
    });
    s.must("workbenches.allow_secret", allow);
    let d = open();
    types(
        &s,
        &d,
        &[
            ("cat other.txt; echo \"[$(git status --short)]\"\r", "theirs\r\n[]"),
            ("git fetch -q; echo \"<$(git branch -r)>\"\r", "<  origin/main>"),
            ("git push origin main:other\r", "can push only to its own branch, main"),
            ("echo mine > mine.txt; git add .; git commit -qm Mine; git push -q; echo pushed $?\r", "pushed 0"),
            ("echo $(git status --short --branch)\r", "## main...origin/main\r"),
            ("echo \"$SHOP_KEY\" | tr a-z A-Z\r", "OPEN SESAME"),
        ],
    );
    close(&d);
    let file = s.must("code.file", json!({ "repo": code["repo"], "path": "mine.txt" }));
    assert!(file.to_string().contains("mine"), "{file}");
    let log = s.log(&d["run"], 0);
    assert!(!log.to_lowercase().contains("open sesame"), "{log}");
}
/// CI-20: people connect their own editor, with the SSH client that they have. What it does here is what
/// editors do: commands, files, a terminal, and ports.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn an_editor_connects_to_a_workbench() {
    let s = Site::new("editor");
    let code = s.push("shop", &[("price.txt", "12 euros\n")]);
    let place = format!("repo:{}", code["repo"].as_str().unwrap());
    let text = format!(
        "name = 'Places'\n[[steps]]\nid = 'w'\nimage = '{GIT}'\nsetup = 'echo set up > /tmp/is'\n\
         env = {{ OURS = 'a b' }}\nworkbench = {{}}\n"
    );
    s.must("workflows.save", json!({ "place": place, "text": text, "on": true }));
    let d = s.must("workbenches.open", json!({ "repo": code["repo"], "branch": "main" }));
    reaches(&s, &d, "open");

    let programs = Path::new(env!("CARGO_BIN_EXE_runner")).parent().unwrap();
    assert!(programs.join("plumbline").exists(), "Build it first: cargo build -p cli");
    let path = format!("{}:{}", programs.display(), std::env::var("PATH").unwrap());
    let config = s.folder.join("ssh");
    let setup = Command::new(programs.join("plumbline")).args(["connect", "--setup"]).output().unwrap();
    std::fs::write(&config, setup.stdout).unwrap();
    let host = format!("{}.workbench", d["id"].as_str().unwrap());
    let with = |token: &str, program: &str| {
        let mut c = Command::new("timeout");
        c.args(["20", program, "-F"])
            .arg(&config)
            .env("PATH", &path)
            .env("NO_PROXY", "127.0.0.1")
            .current_dir(&s.folder);
        c.env("PLUMBLINE_URL", format!("http://{}", s.at)).env("PLUMBLINE_ORG", "acme").env("PLUMBLINE_TOKEN", token);
        c
    };
    // What it was given, its code, and what it said at each of its two outputs.
    let said = |c: &mut Command, input: &[(&str, u64)]| {
        use std::io::Write;
        use std::process::Stdio;
        let mut p = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let mut to = p.stdin.take().unwrap();
        for (text, seconds) in input {
            std::thread::sleep(Duration::from_secs(*seconds));
            to.write_all(text.as_bytes()).unwrap();
        }
        drop(to);
        let o = p.wait_with_output().unwrap();
        let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
        (o.status.code().unwrap(), text(o.stdout), text(o.stderr))
    };
    let run = |command: &str, input: &str| said(with("boss", "ssh").args([&host, command]), &[(input, 0)]);

    // Commands, as if they were started in the workbench's terminal.
    let r = run("cat; echo \"$OURS, $(cat /tmp/is), $(pwd), $0\"; echo wrong >&2; exit 3", "typed\n");
    assert_eq!(r, (3, "typed\na b, set up, /work, bash\n".into(), "wrong\n".into()));
    // With no more rights than those have, and in the same places.
    let rights = "grep -E '^(Uid|Gid|Groups|CapPrm|CapEff|NoNewPrivs|Seccomp):'";
    let places = "for n in mnt pid net ipc uts cgroup user; do readlink /proc/$P/ns/$n; done";
    let of = |p: &str| {
        run(&format!("P={p}; {rights} /proc/$P/status; {places}; tr '\\0' '\\n' < /proc/$P/environ | sort"), "").1
    };
    let (ours, first) = (of("$$"), of("2"));
    let lines = |t: &str| {
        t.lines().filter(|l| !l.starts_with("SHLVL=") && !l.starts_with("_=")).map(String::from).collect::<Vec<_>>()
    };
    assert!(ours.contains("CapEff") && ours.contains("mnt:[") && ours.contains("OURS=a b"), "{ours}");
    assert_eq!(lines(&ours), lines(&first));
    let (_, seen, _) = run("ps -e 2>/dev/null | wc -l; ls /proc | grep -c '^[0-9]'; ls /home /root/.ssh 2>&1", "");
    assert!(!seen.contains("runner"), "{seen}");
    // What stays in the background neither holds up its command nor ends with it.
    let began = Instant::now();
    assert_eq!(run("sleep 300 & echo $!", "").0, 0);
    assert!(began.elapsed() < Duration::from_secs(20));
    assert_eq!(run("grep -l sleep /proc/[0-9]*/comm | wc -l", "").1, "1\n");

    // A terminal, which knows its size, can be interrupted, and gives the code of its shell.
    let typed =
        [("echo \"[$TERM $-]\"; stty size\n", 0), ("sleep 300; echo went on\n", 1), ("\u{3}", 1), ("exit 5\n", 1)];
    let (code_of, shown, _) = said(with("boss", "ssh").args(["-tt", &host]), &typed);
    assert_eq!(code_of, 5, "{shown}");
    for want in ["himBH", "24 80", "^C"] {
        assert!(shown.contains(want), "{want}: {shown}");
    }

    // Files, by scp and by hand.
    let big: Vec<u8> = (0..3_000_000_u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 13).to_le_bytes()[0]).collect();
    std::fs::write(s.folder.join("big"), &big).unwrap();
    assert_eq!(said(with("boss", "scp").args(["-p", "big", &format!("{host}:up")]), &[]).0, 0);
    assert_eq!(run("sha256sum < up", "").1, format!("{}  -\n", sha256_hex(&big)));
    assert_eq!(said(with("boss", "scp").args([&format!("{host}:/work/up"), "down"]), &[]).0, 0);
    assert!(std::fs::read(s.folder.join("down")).unwrap() == big);
    let by_hand = "pwd\nmkdir new\nput big new/a\nrename new/a new/b\nln -s b new/c\nchmod 700 new/b\nls -l new\nls new/\n\
                   get new/c back\nrm new/b\nrm new/c\nrmdir new\nls /nothing\n";
    let (_, listed, wrong) = said(with("boss", "sftp").args(["-b", "-", &host]), &[(by_hand, 0)]);
    for want in ["/work", "-rwx------", "lrwxrwxrwx"] {
        assert!(listed.contains(want), "{want}: {listed}{wrong}");
    }
    assert!(wrong.contains("not found"), "{wrong}");
    assert!(std::fs::read(s.folder.join("back")).unwrap() == big);
    assert_eq!(run("ls", "").1, "price.txt\nup\n");

    // A port of a program in the workbench, and nothing that is not in it.
    let serve = "perl -MIO::Socket::INET -e '$l = IO::Socket::INET->new(Listen => 1, LocalAddr => \"127.0.0.1:7000\"); \
                 $c = $l->accept; print $c scalar(<$c>) . \"seen\\n\";'";
    let asks = "i=0; until [ $i = 50 ]; do grep -q ':1B58 ' /proc/net/tcp && break; sleep .1; i=$((i+1)); done";
    std::thread::scope(|t| {
        t.spawn(|| run(serve, ""));
        run(asks, "");
        let r = said(with("boss", "ssh").args(["-W", "localhost:7000", &host]), &[("hello\n", 0)]);
        assert_eq!((r.0, r.1.as_str()), (0, "hello\nseen\n"), "{}", r.2);
    });
    for elsewhere in ["example.com:80", &s.at] {
        let elsewhere = elsewhere.replace("127.0.0.1", "0.0.0.0");
        let r = said(with("boss", "ssh").args(["-W", &elsewhere, &host]), &[]);
        assert!(r.0 != 0 && r.2.contains("forwarding failed"), "{r:?}");
    }

    // Somebody else does not get in, and learns why.
    let (code_of, _, why) = said(with("nobody", "ssh").args([&host, "true"]), &[]);
    assert!(code_of == 255 && why.contains("access token is not valid"), "{why}");
    let other = s
        .must("access.add_member", json!({ "name": "Other", "kind": "agent", "sponsor": { "member": s.boss.member } }))
        ["id"]
        .clone();
    s.must("access.give", json!({ "place": place, "to": { "member": other }, "level": "manage" }));
    s.must("access.add_token", json!({ "name": "o", "hash": sha256_hex(b"other"), "member": other }));
    let (code_of, _, why) = said(with("other", "ssh").args([&host, "true"]), &[]);
    assert!(code_of == 255 && why.contains("Only whoever opened it"), "{why}");
    // Closing it ends every connection, and nothing that was done is in the log.
    std::thread::scope(|t| {
        let waits = t.spawn(|| run("sleep 100", ""));
        std::thread::sleep(Duration::from_secs(1));
        s.must("previews.close", json!({ "preview": d["id"] }));
        reaches(&s, &d, "closed");
        assert_ne!(waits.join().unwrap().0, 0);
    });
    let log = s.log(&d["run"], 0);
    assert!(!log.contains("price") && !log.contains("typed"), "{log}");
    let (code_of, _, why) = run("true", "");
    assert!(code_of == 255 && why.contains("This workbench is closed"), "{why}");
}
/// Waits until a preview, terminal or workbench is in this state.
fn reaches(s: &Site, d: &Value, state: &str) -> Value {
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let d = s.must("previews.get", json!({ "preview": d["id"] }));
        if d["state"] == state {
            return d;
        }
        assert!(Instant::now() < end && (state == "closed" || d["state"] != "closed"), "{d}\n{}", s.log(&d["run"], 0));
        std::thread::sleep(Duration::from_millis(100));
    }
}
/// Types each line in the terminal and waits for what it should show. Gives all that was shown.
fn types(s: &Site, d: &Value, lines: &[(&str, &str)]) -> String {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};
    let origin = format!("http://localhost:{}", s.at.rsplit(':').next().unwrap());
    let mut r = format!("ws://{}/terminal/acme/{}", s.at, d["id"].as_str().unwrap()).into_client_request().unwrap();
    r.headers_mut().insert("authorization", "Bearer boss".parse().unwrap());
    r.headers_mut().insert("origin", origin.parse().unwrap());
    s.runtime.block_on(async {
        let t = tokio::net::TcpStream::connect(&s.at).await.unwrap();
        let (mut t, _) = tokio_tungstenite::client_async(r, t).await.unwrap();
        t.send(Message::Text(r#"{"columns":250,"rows":50}"#.into())).await.unwrap();
        let mut seen = String::new();
        for (typed, want) in lines {
            let from = seen.len();
            t.send(Message::Binary(typed.as_bytes().to_vec().into())).await.unwrap();
            while !seen[from..].contains(want) {
                match tokio::time::timeout(Duration::from_secs(15), t.next()).await {
                    Ok(Some(Ok(Message::Binary(b)))) => seen += &String::from_utf8_lossy(&b),
                    Ok(Some(Ok(_))) => {}
                    other => panic!("{want:?} is missing, {other:?}, in {seen}"),
                }
            }
        }
        seen
    })
}

/// CI-17: a shell ignores Ctrl-C for what it starts in the background, and nohup hangups. That is
/// for the runner, and not for what people do in its terminals.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn a_runner_in_the_background_has_terminals_that_can_be_interrupted() {
    let mut c = Command::new("sh");
    c.args(["-c", "trap '' HUP INT QUIT; exec \"$@\"", "sh"]).arg(std::env::current_exe().unwrap());
    c.args(["--ignored", "--exact", "a_terminal_opens_where_a_step_failed"]).env("TERMINAL_SITE", "background");
    let o = c.output().unwrap();
    let said = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success() && said.contains("1 passed"), "{said}");
}

/// CI-16: the same steps on one's own machine, for the files as they are now.
#[test]
#[ignore = "fetches images"]
fn a_workflow_runs_here_for_the_files_as_they_are_now() {
    let folder = Path::new("/var/tmp").join(format!("runner-local-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let code = folder.join("code");
    std::fs::create_dir_all(code.join(".forge/workflows")).unwrap();
    let put = |name: &str, text: &str| std::fs::write(code.join(name), text).unwrap();
    let git = |args: &[&str]| {
        let mut c = Command::new("git");
        c.args(["-c", "user.name=Ada", "-c", "user.email=ada@example.com"]).args(args).current_dir(&code);
        assert!(c.status().unwrap().success(), "git {args:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    put(".gitignore", "ignored\n");
    put("old", "committed\n");
    put("gone", "x\n");
    git(&["add", "."]);
    git(&["commit", "-qm", "First"]);
    put("old", "changed\n");
    put("new", "new\n");
    put("ignored", "x\n");
    std::fs::remove_file(code.join("gone")).unwrap();
    let text = "name = 'Shop'\non = [{ event = 'branch.moved' }, { by_hand = true }]\nmay = { write = ['org'], secrets = ['TOKEN'] }\n\
         [environments.tools]\nsetup = 'echo \"echo greeted\" > /usr/bin/greet; chmod +x /usr/bin/greet; if [ -n \"$BREAK\" ]; then exit 4; fi'\n\
         [[inputs]]\nname = 'size'\nkind = 'number'\ndefault = 1\n\
         [[steps]]\nid = 'build'\nrun = '''\nls\ncat old new\necho \"size $SIZE token $TOKEN\"\nmkdir out\necho built > out/shop\necho '{\"n\": 7}' > $OUTPUT\n'''\n\
         env = { SIZE = '{{ inputs.size }}' }\nsecrets = ['TOKEN']\nkeep = [{ path = 'out/*' }]\n\
         [[steps]]\nid = 'test'\nenvironment = 'tools'\nrun = 'greet; test -f out/shop; echo \"part $PART of $N\"'\ntake = ['build']\nmatrix = { p = [1, 2] }\nmachines = 'big'\n\
         env = { PART = '{{ each.p }}', N = '{{ steps.build.output.n }}' }\n\
         [[steps]]\nid = 'tell'\nact = { op = 'access.create_team', input = { name = 'T{{ steps.build.output.n }}', handle = 't' } }\n";
    put(".forge/workflows/shop.toml", text);
    let run = |more: &[&str], token: Option<&str>| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_runner"));
        c.args(["try", ".forge/workflows/shop.toml", "--dir", "/var/tmp/runner-tests-local", "--image", ALPINE]);
        c.args(more).current_dir(&code).env_remove("TOKEN");
        c.envs(token.map(|t| ("TOKEN", t)));
        let o = c.output().unwrap();
        (o.status.success(), String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).into_owned())
    };
    let kept = folder.join("kept");
    let (ok, said) = run(&["--input", "size=3", "--keep", kept.to_str().unwrap()], Some(TOKEN));
    assert!(ok, "{said}");
    for expected in [
        "changed\nnew\nsize 3 token ***\n",
        "greeted",
        "part 1 of 7",
        "part 2 of 7",
        "tell: not done",
        "\"T7\"",
        "Succeeded.",
    ] {
        assert!(said.contains(expected), "{expected} is not in {said}");
    }
    assert!(!said.contains(TOKEN) && !said.contains("ignored") && !said.contains("gone"), "{said}");
    assert_eq!(std::fs::read_to_string(kept.join("build/out/shop")).unwrap(), "built\n");
    // The folder itself is as it was.
    assert!(!code.join("out").exists());

    let (ok, said) = run(&[], None);
    assert!(!ok && said.contains("needs the secret TOKEN"), "{said}");
    // One command alone, and one that fails.
    put("results.json", "{ \"build\": { \"n\": 9 } }");
    let (ok, said) = run(&["--only", "test", "--results", "results.json"], None);
    assert!(!ok && said.contains("ended with code 1") && said.contains("Failed."), "{said}");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// CI-1: what is proposed for a repository works, in the images it names and with what they fetch.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn what_is_proposed_for_a_repository_works() {
    type Files = &'static [(&'static str, &'static str)];
    let shops: [(&str, &str, Files); 3] = [
        (
            "node",
            "docker.io/library/node:24",
            &[
                (
                    "package.json",
                    r#"{"name":"shop","version":"1.0.0","scripts":{"build":"tsc --version","test":"node --test"},"devDependencies":{"typescript":"5.9.2"}}"#,
                ),
                ("shop.test.js", "require('node:test')('adds up', () => require('node:assert').equal(GOOD, 5));\n"),
            ],
        ),
        (
            "python",
            "docker.io/library/python:3.13",
            &[
                ("requirements.txt", "iniconfig==2.1.0\n"),
                ("tests/test_shop.py", "import iniconfig\ndef test_adds_up():\n    assert GOOD == 5\n"),
            ],
        ),
        (
            "go",
            "docker.io/library/golang:1.24",
            &[
                ("go.mod", "module shop\n\ngo 1.24\n"),
                (
                    "shop_test.go",
                    "package shop\n\nimport \"testing\"\n\nfunc TestAddsUp(t *testing.T) {\n\tif n := GOOD; n != 5 {\n\t\tt.Fatal(n)\n\t}\n}\n",
                ),
            ],
        ),
    ];
    let try_it = |(kind, image, files): &(&str, &str, Files)| {
        let folder = Path::new("/var/tmp").join(format!("runner-quick-{kind}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let texts = files.iter().map(|(n, t)| ((*n).to_owned(), (*t).to_owned())).collect();
        let proposed = workflows::quick::propose(&files.iter().map(|f| f.0.to_owned()).collect(), &texts);
        assert_eq!(proposed.parts[0].image, *image);
        // The same image from a copy that does not count how often it is asked.
        let text = proposed.text.unwrap().replace("docker.io/", "mirror.gcr.io/");
        std::fs::create_dir_all(&folder).unwrap();
        assert!(Command::new("git").args(["init", "-q"]).current_dir(&folder).status().unwrap().success());
        let run = |sum: &str| {
            for (name, text) in *files {
                std::fs::create_dir_all(folder.join(name).parent().unwrap()).unwrap();
                std::fs::write(folder.join(name), text.replace("GOOD", sum)).unwrap();
            }
            std::fs::write(folder.join("checks.toml"), &text).unwrap();
            let mut c = Command::new(env!("CARGO_BIN_EXE_runner"));
            c.args(["try", "checks.toml", "--dir", &format!("/var/tmp/runner-tests-quick-{kind}")])
                .current_dir(&folder);
            if let Ok(ca) = std::env::var("SSL_CERT_FILE") {
                c.args(["--ca", &ca]);
            }
            let o = c.output().unwrap();
            (o.status.success(), String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).into_owned())
        };
        let (ok, said) = run("2 + 3");
        assert!(ok && said.contains("Succeeded."), "{kind}: {said}");
        let (ok, said) = run("2 + 2");
        assert!(!ok && said.contains("Failed."), "{kind}: {said}");
        std::fs::remove_dir_all(&folder).unwrap();
    };
    std::thread::scope(|s| {
        for shop in &shops {
            s.spawn(|| try_it(shop));
        }
    });
}

/// What is built in to the catalog finds what it is for, and lets the rest through.
#[test]
#[ignore = "needs images: scripts/check.sh runner"]
fn built_in_components_do_what_they_say() {
    // The name, what it is given, what it may reach, and a file with a good and a bad content.
    let all = [
        [
            "node-test",
            "",
            "'registry.npmjs.org'",
            "a.test.js",
            "require('node:test')('a', () => {});",
            "require('node:test')('a', () => { throw 1 });",
        ],
        [
            "shell-check",
            "folder = '.'",
            "",
            "a.sh",
            "#!/bin/sh\necho \"$1\"\n",
            "#!/bin/sh\nif [ $1 = ]; then echo; fi\n",
        ],
        ["find-secrets", "", "", "a.txt", "nothing\n", concat!("aws = AKIA", "Z7QH3VLKD5XWN2TB\n")],
        [
            "web-check",
            "url = 'https://registry.npmjs.org/ms', holds = 'HOLDS'",
            "'registry.npmjs.org'",
            "a.txt",
            "x",
            "x",
        ],
        [
            "python-test",
            "",
            "'pypi.org', 'files.pythonhosted.org'",
            "test_a.py",
            "def test_a(): pass\n",
            "def test_a(): assert False\n",
        ],
    ];
    let try_it = |[id, with, reach, file, good, bad]: [&str; 6]| {
        let folder = Path::new("/var/tmp").join(format!("runner-component-{id}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        assert!(Command::new("git").args(["init", "-q"]).current_dir(&folder).status().unwrap().success());
        std::fs::write(
            folder.join("package.json"),
            r#"{"name":"a","version":"1.0.0","scripts":{"test":"node --test"}}"#,
        )
        .unwrap();
        let lock =
            r#"{"name":"a","version":"1.0.0","lockfileVersion":3,"packages":{"":{"name":"a","version":"1.0.0"}}}"#;
        std::fs::write(folder.join("package-lock.json"), lock).unwrap();
        for (content, holds, fine) in [(good, "conversion utility", true), (bad, "surely not there", false)] {
            std::fs::write(folder.join(file), content).unwrap();
            let with = with.replace("HOLDS", holds);
            let text = format!(
                "name = 'W'\nmay = {{ reach = [{reach}] }}\n[[steps]]\nid = 'a'\nuses = '{id}@1'\nwith = {{ {with} }}\nretries = 0\n"
            );
            std::fs::write(folder.join("w.toml"), text).unwrap();
            let mut c = Command::new(env!("CARGO_BIN_EXE_runner"));
            c.args(["try", "w.toml", "--mirror", "mirror.gcr.io"])
                .args(["--dir", &format!("/var/tmp/runner-tests-component-{id}")])
                .current_dir(&folder);
            if let Ok(ca) = std::env::var("SSL_CERT_FILE") {
                c.args(["--ca", &ca]);
            }
            let o = c.output().unwrap();
            let said = String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).into_owned();
            assert_eq!(o.status.success(), fine, "{id}: {said}");
            assert!(said.contains(if fine { "Succeeded." } else { "Failed." }), "{id}: {said}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    };
    std::thread::scope(|s| {
        for one in all {
            s.spawn(move || try_it(one));
        }
    });
}

/// FAC-3, FAC-5, FAC-13, FAC-15: an agent changes code on a machine of its own, as itself, and what it
/// started goes on running while it thinks.
/// FAC-3: a browser in a container of its own, in the agent's network.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn an_agent_uses_a_browser_and_sees_the_page() {
    const PAGE: &str = "<!doctype html><title>Till</title><h1>Till</h1>\n\
        <label>Name <input id=n></label><label>Tea <select id=t><option>Green<option>Black</select></label>\n\
        <button onclick=\"document.querySelector('p').textContent=n.value+' takes '+t.value+' tea'\">Order</button><p>Nothing yet</p>\n\
        <button onclick=\"nowhere.at.all()\">Broken</button>\n";
    let s = Site::new("browser");
    let code = s.push("shop", &[("www/index.html", PAGE)]);
    let repo = code["repo"].as_str().unwrap();
    let model = json!({ "name": "big", "context": 200_000, "output": 4000, "sees": true });
    s.must(
        "providers.connect",
        json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model] }),
    );
    s.must(
        "agents.save",
        json!({ "text": format!("name = 'Tester'\ninstructions = 'Try it.'\nhands = ['run', 'browse']\nmachine = {{ image = '{ALPINE}' }}\nmay = {{ write = ['repo:{repo}'] }}") }),
    );
    let run = |c: &str| ("run", json!({ "command": c }));
    s.model.says(vec![
        vec![
            run("(while true; do { printf 'HTTP/1.0 200 OK\\r\\nContent-Type: text/html\\r\\n\\r\\n'; cat www/index.html; } | nc -l -p 3000; done) >/dev/null 2>&1 &"),
            ("browse", json!({ "steps": [{ "do": "go", "on": "localhost:3000" }] })),
        ],
        vec![
            ("browse", json!({ "save": "out/after.jpg", "steps": [
                { "do": "type", "on": "Name", "text": "Ada" }, { "do": "type", "on": "Tea", "text": "Black" },
                { "do": "click", "on": "Order" }, { "do": "wait", "on": "Ada takes Black tea" },
                { "do": "size", "on": "390x844" }, { "do": "click", "on": "Broken" },
            ] })),
            ("browse", json!({ "steps": [{ "do": "click", "on": "Pay" }, { "do": "click", "on": "Order" }] })),
            ("browse", json!({ "steps": [{ "do": "go", "on": "https://example.com" }] })),
            run("test -s out/after.jpg && echo kept"),
        ],
        vec![("finish", json!({ "outcome": "done", "summary": "Tried it." }))],
    ]);
    let w = s.workflow(
        "name = \"Try\"\non = [{ by_hand = true }]\n[[steps]]\nid = \"try\"\n[steps.agent]\nagent = \"Tester\"\ntask = \"Try it.\"\n",
    );
    let id = s.start(&w, &code);
    let r = s.ended(&id);
    let log = s.last_words(&id, 0, "example.com");
    assert_eq!(step(&r, 0)["state"], "succeeded", "{r}\n{log}");
    let heard = s.model.heard.lock().unwrap();
    let results: Vec<_> = heard[2]
        .turns
        .iter()
        .filter_map(|t| if let Turn::Results(all) = t { Some(all) } else { None })
        .flatten()
        .collect();
    let first = &results[1];
    assert!(
        !first.failed && first.text.contains("[3] button \"Order\"") && first.text.contains("Nothing yet"),
        "{}",
        first.text
    );
    assert_eq!(first.picture.as_ref().unwrap().media, "image/jpeg");
    let after = &results[2].text;
    assert!(after.contains("Ada takes Black tea") && after.contains("nowhere is not defined"), "{after}");
    assert!(results[3].failed && results[3].text.contains("Nothing here is called \"Pay\""), "{}", results[3].text);
    assert!(results[4].failed && log.contains("Blocked a connection to example.com"), "{}\n{log}", results[4].text);
    assert_eq!(results[5].text, "kept\n");
    let work = s.must("agents.work", json!({ "run": id, "at": 0 }));
    assert!(work["work"]["screen"].is_u64(), "{work}");
}

/// FAC-7: a person at the machine of an agent sees its files and not its access, also while a command of
/// the agent still runs there.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn a_person_takes_over_the_machine_of_an_agent() {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let s = Site::new("taken");
    let code = s.push("shop", &[("price.txt", "12 euros\n")]);
    let repo = code["repo"].as_str().unwrap();
    let model = json!({ "name": "big", "context": 200_000, "output": 4000 });
    s.must(
        "providers.connect",
        json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model] }),
    );
    s.must(
        "agents.save",
        json!({ "text": format!("name = 'Coder'\ninstructions = 'Change code.'\nhands = ['read', 'change', 'run']\nmachine = {{ image = '{ALPINE}' }}\nmay = {{ write = ['repo:{repo}'] }}") }),
    );
    let run = |c: &str| ("run", json!({ "command": c }));
    s.model.says(vec![
        vec![run("echo made > found; while [ ! -e go ]; do sleep 0.1; done"), run("cat price.txt")],
        vec![("finish", json!({ "outcome": "done", "summary": "Looked." }))],
    ]);
    let w = s.workflow(
        "name = \"Look\"\non = [{ by_hand = true }]\n[[steps]]\nid = \"look\"\n[steps.agent]\nagent = \"Coder\"\ntask = \"Look.\"\n",
    );
    let id = s.start(&w, &code);
    let which = json!({ "run": id, "at": 0 });
    let end = Instant::now() + Duration::from_secs(120);
    let until = |what: &str, f: &dyn Fn() -> bool| {
        while !f() {
            assert!(Instant::now() < end, "{what}\n{}", s.log(&id, 0));
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    until("it runs its first command", &|| s.log(&id, 0).contains("echo made"));
    let door = s.must("agents.take_machine", which.clone())["id"].as_str().unwrap().to_owned();
    until("they are let in", &|| s.must("previews.get", json!({ "preview": door }))["state"] == "open");
    s.runtime.block_on(async {
        let mut r = format!("ws://{}/terminal/acme/{door}", s.at).into_client_request().unwrap();
        r.headers_mut().insert("authorization", "Bearer boss".parse().unwrap());
        let origin = format!("http://localhost:{}", s.at.rsplit(':').next().unwrap());
        r.headers_mut().insert("origin", origin.parse().unwrap());
        let to = std::net::TcpStream::connect(&s.at).unwrap();
        to.set_nonblocking(true).unwrap();
        let (mut t, _) =
            tokio_tungstenite::client_async(r, tokio::net::TcpStream::from_std(to).unwrap()).await.unwrap();
        let mut seen = String::new();
        for (typed, want) in [
            ("cat price.txt found; echo is $((40+2))\r", "12 euros\r\nmade\r\nis 42"),
            ("echo \"[$FORGE_TOKEN$GIT_CONFIG_VALUE_0]\"; ls /.step | wc -l\r", "[]\r\n"),
            ("env | grep -ci -e bearer -e basic\r", "\r\n0\r\n"),
            ("echo 9 euros > price.txt; touch go; echo set $((1+1))\r", "set 2"),
        ] {
            let from = seen.len();
            t.send(Message::Binary(typed.as_bytes().to_vec().into())).await.unwrap();
            while !seen[from..].contains(want) {
                let m = tokio::time::timeout(Duration::from_secs(15), t.next()).await;
                match m.unwrap_or_else(|_| panic!("{want:?} is missing in {seen}")) {
                    Some(Ok(Message::Binary(b))) => seen += &String::from_utf8_lossy(&b),
                    Some(Ok(_)) => {}
                    other => panic!("{other:?} after {seen}"),
                }
            }
        }
    });
    assert_eq!(s.model.heard.lock().unwrap().len(), 1, "it waits");
    s.must("agents.hand_back", which);
    let r = s.ended(&id);
    let log = s.last_words(&id, 0, "is 42");
    assert_eq!(step(&r, 0)["state"], "succeeded", "{r}\n{log}");
    // What was typed there is on record, and the agent finds what they changed.
    assert!(log.contains("is 42"), "{log}");
    let heard = format!("{:?}", s.model.heard.lock().unwrap()[1].turns);
    assert!(heard.contains("9 euros") && heard.contains("handed it back"), "{heard}");
}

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
            run("test -e /tmp/prepared && git add src && git commit -qm Change && git push -q origin HEAD:refs/heads/fix && git log -1 --format='by %an'"),
            run("(while true; do date +%s%N > /tmp/next; mv /tmp/next /tmp/tick; sleep 0.1; done) > /dev/null 2>&1 &"),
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
setup = "touch /tmp/prepared"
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
    // The run shows which guidance it followed (FAC-5).
    let work = s.must("agents.work", json!({ "run": id, "at": 0 }));
    assert_eq!(work["work"]["guidance"][0]["path"], "AGENTS.md", "{work}");
    let files = s.must("runs.files", json!({ "run": id })).to_string();
    assert!(files.contains("out/new.txt"), "{files}");
}

/// The same image as `GIT` by its exact contents, as an agent program has to be named.
const PINNED: &str =
    "mirror.gcr.io/library/buildpack-deps@sha256:f72a59dae9cb6862c944362ab93ec2d99cda8d2b8dbbabfb4b0b8a2ae832ebae";

/// Lets an agent work with a program, on a repository with one file, and gives the run and the repository.
fn with_program(s: &Site, kind: &str, command: &str, setup: &str, reach: &str) -> Value {
    s.ended(&begin_program(s, kind, command, setup, reach))
}
fn begin_program(s: &Site, kind: &str, command: &str, setup: &str, reach: &str) -> Value {
    let code = s.push_seen_by("organization", "shop", &[("a.txt", "one\n")]);
    let model = json!({ "name": "big", "context": 200_000, "output": 4000, "costs": { "input": 1, "output": 5 } });
    s.must(
        "providers.connect",
        json!({ "kind": kind, "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model] }),
    );
    let program = json!({ "name": "own", "image": PINNED, "command": command, "speaks": kind });
    s.must("agent_programs.set", program);
    let repo = code["repo"].as_str().unwrap();
    let agent = format!(
        "name = 'Coder'\ninstructions = 'Change code.'\nprogram = 'own'\ntools = ['tickets.create']\nhands = ['read', 'change', 'run']\nmay = {{ write = ['repo:{repo}', 'team:core'] }}"
    );
    s.must("agents.save", json!({ "text": agent }));
    let w = s.workflow(&format!(
        r#"
name = "Change"
on = [{{ by_hand = true }}]
may = {{ write = ["repo:{repo}", "team:core"], reach = [{reach}] }}
[[steps]]
id = "change"
setup = "{setup}"
[steps.agent]
agent = "Coder"
task = "Change it."
"#
    ));
    s.start(&w, &code)
}

/// LIFE-4, FAC-17: while a run is paused, its container holds still with everything in it, and the program goes on
/// after that as if nothing had been. An emergency stop ends it, and nothing in it does anything more.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn a_paused_program_holds_still_with_its_files_and_goes_on() {
    let s = Site::new("still");
    // It counts in its own memory and in a file, and something it left running counts too.
    let program = r#"
(while true; do echo x >> beside; sleep 0.2; done) &
n=0; while [ $n -lt 80 ]; do n=$((n+1)); echo x >> mine; echo "tick $n"; sleep 0.2; done
echo "total $n $(wc -l < mine)"
while true; do echo "after $(date +%s)"; sleep 0.2; done
"#;
    let id = begin_program(&s, "compatible", program, "true", "");
    let long = |n: u64| std::thread::sleep(Duration::from_millis(n * 1000));
    let ticks = || s.log(&id, 0).lines().filter(|l| l.starts_with("tick ") || l.starts_with("after ")).count();
    s.until(&id, |_| ticks() > 5);
    let p = s.must("runs.pause", json!({ "run": id }));
    assert!(p["pause"]["machine_until"].as_u64().unwrap() > server::now(), "{p}");
    s.last_words(&id, 0, "This machine holds still");
    long(3);
    let before = ticks();
    long(5);
    assert_eq!(ticks(), before, "it went on during the pause");
    assert!(before < 80);
    s.must("runs.resume", json!({ "run": id }));
    s.until(&id, |_| s.log(&id, 0).contains("total 80 80"));
    let log = s.log(&id, 0);
    assert_eq!(log.lines().filter(|l| *l == "tick 1").count(), 1, "it began again: {log}");
    assert!(log.contains("The machine goes on"), "{log}");

    // Held still already when everything has to stop.
    s.must("runs.pause", json!({ "run": id }));
    let still = |_: &Value| s.log(&id, 0).matches("This machine holds still").count() == 2;
    s.until(&id, still);
    let held = server::now() / 1000;
    long(3);
    s.must("agents.stop_all", json!({ "place": "org" }));
    long(12);
    // The time by its own clock, because the log comes a little later.
    let log = s.log(&id, 0);
    let last = log.lines().filter_map(|l| l.strip_prefix("after ")).filter_map(|l| l.trim().parse::<u64>().ok()).max();
    assert!(last.is_some_and(|l| l <= held), "it did something after it held still: {last:?} and {held}");
    let r = s.must("runs.get", json!({ "run": id }));
    assert!(r["run"]["state"] == "paused" && step(&r, 0)["state"] == "pending", "{r}");
    let left = std::fs::read_dir("/var/tmp/runner-tests-still/steps").map(|d| d.count()).unwrap_or(0);
    assert_eq!(left, 0, "its folder is still there");
}

/// FAC-39: a program that is not Plumbline's works in an agent's place. It is given no key and reaches its
/// model all the same, what it asks and does is in the record, and its budget is the agent's.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn an_agent_program_of_ones_own_works_through_recorded_connections_only() {
    // The smallest agent there is: it asks its model for a command, runs it, and tells what came of it.
    let program = r#"
ask() { curl -sS "$MODEL_URL/v1/chat/completions" -H 'content-type: application/json' -d "$1"; }
one=$(ask "{\"model\":\"another\",\"max_tokens\":100,\"messages\":[{\"role\":\"system\",\"content\":\"$(head -c 40 "$SYSTEM_FILE")\"},{\"role\":\"user\",\"content\":\"$(cat "$TASK_FILE")\"}]}")
echo "$one" | grep -o 'touch made'
touch made
ask '{"messages":[{"role":"user","content":"x"},{"role":"tool","tool_call_id":"1-0","content":"It is there."}]}' | grep -o 'All done'
ask '{"messages":[{"role":"user","content":[{"type":"image_url","image_url":{"url":"https://example.com/x.png"}}]}]}'
echo; curl -sS -o /dev/null -w '%{http_code}\n' https://example.com || true
env | grep -c a-secret-key || true
git add made && git commit -qm Made && git push -q origin HEAD:refs/heads/made
"#;
    let s = Site::new("program");
    s.model.says(vec![vec![("Bash", json!({ "command": "touch made" }))], vec![("say", json!("All done"))]]);
    let r = with_program(&s, "compatible", program, "true", "");
    let id = r["run"]["id"].clone();
    let log = s.last_words(&id, 0, "\n0\n");
    assert_eq!(step(&r, 0)["state"], "succeeded", "{r}\n{log}");
    let heard = s.model.heard.lock().unwrap();
    // The third asked for something to be fetched, so it went nowhere.
    assert_eq!(heard.len(), 2, "{log}");
    assert_eq!((heard[0].model.as_str(), heard[0].to.key.as_str()), ("big", "a-secret-key"));
    assert!(heard[0].system.starts_with("You are Coder, an agent"), "{}", heard[0].system);
    assert!(log.contains("may not fetch them") && log.contains("Blocked a connection to example.com"), "{log}");
    assert!(log.contains("\n0\n"), "the key was on the machine: {log}");
    let work = s.must("agents.work", json!({ "run": id, "at": 0 }));
    let text = format!("{work}{}", s.must("agents.transcript", json!({ "run": id, "at": 0 })));
    assert!(
        text.contains("touch made") && text.contains("It is there.") && text.contains("does not say what it planned"),
        "{text}"
    );
    assert!(work["work"]["cost"].as_u64().unwrap() > 0, "{text}");
    assert!(s.must("code.branches", json!({ "repo": "shop" })).to_string().contains("made"));
}

/// Claude Code, at one exact version, does the same: it changes a file with its own tools, and creates a
/// ticket through Plumbline's.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn claude_code_works_as_an_agent_program() {
    let s = Site::new("claude-code");
    s.model.answers(|ask| {
        // It puts all results in one message, however many answers they belong to.
        let results = ask.turns.iter().map(|t| if let Turn::Results(all) = t { all.len() } else { 0 });
        let done: usize = results.sum();
        if !ask.system.contains("You are Coder, an agent that works in Plumbline") {
            // It also asks for other things, such as a title.
            return vec![("say", json!("Change"))];
        }
        match done {
            0 => vec![("Bash", json!({ "command": "echo two >> a.txt && git commit -qam Two && git push -q origin HEAD:refs/heads/two", "description": "Change it" }))],
            1 => vec![("mcp__plumbline__tickets_create", json!({ "team": "core", "title": "Made by a program" }))],
            _ => vec![("say", json!("I added a line and made a ticket."))],
        }
    });
    let from = "https://registry.npmjs.org/@anthropic-ai/claude-code-linux-x64/-/claude-code-linux-x64-2.1.357.tgz";
    let command = "/opt/package/claude -p \"$(cat \"$TASK_FILE\")\" --append-system-prompt \"$(cat \"$SYSTEM_FILE\")\" --mcp-config \"$MCP_FILE\" --strict-mcp-config --dangerously-skip-permissions --model \"$MODEL\"";
    let setup = format!("curl -sSf {from} | tar xz -C /opt && ls /opt/package");
    let r = with_program(&s, "anthropic", command, &setup, "'registry.npmjs.org'");
    let id = r["run"]["id"].clone();
    let log = s.last_words(&id, 0, "made a ticket.");
    let work = s.must("agents.work", json!({ "run": id, "at": 0 })).to_string();
    assert_eq!(step(&r, 0)["state"], "succeeded", "{r}\n{log}\n{work}");
    assert!(log.contains("I added a line and made a ticket."), "{log}");
    assert!(s.must("code.branches", json!({ "repo": "shop" })).to_string().contains("two"), "{log}\n{work}");
    let tickets = s.must("tickets.list", json!({ "team": "core" }));
    assert_eq!(tickets["items"][0]["title"], "Made by a program", "{log}\n{work}");
}

/// CI-20: an agent opens a workbench, works in it with its tools, pushes from it, and finds what it did not
/// push when another run opens it again.
#[test]
#[ignore = "fetches container images: scripts/check.sh runner"]
fn an_agent_works_in_a_workbench() {
    let s = Site::new("lodging");
    let code = s.push("shop", &[("a.txt", "one\n")]);
    let model = json!({ "name": "big", "context": 200_000, "output": 4000, "sees": true });
    s.must(
        "providers.connect",
        json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model] }),
    );
    let repo = code["repo"].as_str().unwrap();
    let place = format!("repo:{repo}");
    let text = format!(
        "name = 'Places'\n[[steps]]\nid = 'w'\nimage = '{GIT}'\nsetup = 'echo set up > /tmp/is; false'\nworkbench = {{}}\n"
    );
    s.must("workflows.save", json!({ "place": place, "text": text, "on": true }));
    let agent = format!(
        "name = 'Coder'\ninstructions = 'Change code.'\nhands = ['read', 'change', 'run']\n\
         tools = ['workbenches.open', 'code.*']\nmay = {{ write = ['{place}'] }}"
    );
    s.must("agents.save", json!({ "text": agent }));
    let w = s.workflow(&format!(
        "name = 'Change'\non = [{{ by_hand = true }}]\nmay = {{ write = ['{place}'] }}\n\
         [[steps]]\nid = 'change'\n[steps.agent]\nagent = 'Coder'\ntask = 'Change it.'\n"
    ));
    let run = |c: &str| ("run", json!({ "command": c }));
    let open =
        || ("use", json!({ "operation": "workbenches.open", "input": { "repo": code["repo"], "branch": "main" } }));
    let finish = || vec![("finish", json!({ "outcome": "done", "summary": "Changed it.", "produced": [] }))];
    let works = |lines: Vec<Vec<(&'static str, Value)>>| {
        let from = s.model.heard.lock().unwrap().len();
        s.model.says(lines.into_iter().chain([finish()]).collect());
        let id = s.start(&w, &code);
        let r = s.ended(&id);
        assert_eq!(step(&r, 0)["state"], "succeeded", "{r}\n{}", s.log(&id, 0));
        let heard = s.model.heard.lock().unwrap();
        let last = heard[from..].last().unwrap();
        let results = last.turns.iter().filter_map(|t| if let Turn::Results(all) = t { Some(all) } else { None });
        results.flatten().map(|d| d.text.clone()).collect::<Vec<_>>()
    };
    let said = works(vec![
        vec![open(), run("cat /tmp/is; git branch --show-current; git log --format=%an -1")],
        vec![
            ("edit", json!({ "path": "a.txt", "old": "one", "new": "two" })),
            run("git commit -qam Two && git push -q; echo pushed $?; git push -q origin main:other; echo other $?"),
            run("git switch -qc later; echo three > a.txt; git commit -qam Three; echo four > b.txt"),
        ],
    ]);
    assert!(
        said[1].starts_with("(Getting the workbench ready failed:") && said[1].contains("set up\nmain\n"),
        "{said:?}"
    );
    assert_eq!(said[2], "Changed a.txt in 1 place.");
    assert!(said[3].contains("pushed 0") && said[3].contains("other 1"), "{said:?}");
    let file = s.must("code.file", json!({ "repo": repo, "path": "a.txt" }));
    assert!(file.to_string().contains("two"), "{file}");

    let d = s.must("workbenches.list", json!({ "place": place }))["items"][0].clone();
    let closed = reaches(&s, &d, "closed");
    assert_eq!(closed["note"], "The run it was a part of ended.");
    let said =
        works(vec![vec![open(), run("git branch --show-current; cat a.txt b.txt; git log --format='by %an' -1")]]);
    assert!(said[1].contains("later\nthree\nfour\nby Coder"), "{said:?}");
}
