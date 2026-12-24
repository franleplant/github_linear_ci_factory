//! The real runner program, taking work from the real server over HTTP, and running it directly on this
//! machine, without a container.

// It looks in /proc for what still runs, so it is for Linux only. Nothing here tries the runner on macOS.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

mod common;

use common::{KIND, Site, TOKEN, step};
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, Instant};

fn note(r: &Value, n: usize) -> &str {
    step(r, n)["note"].as_str().unwrap()
}
/// How many `sleep` programs run for so many seconds. The time names the test.
fn sleeping(seconds: &str) -> usize {
    running(&format!("sleep\0{seconds}\0"))
}
fn running(words: &str) -> usize {
    let all = std::fs::read_dir("/proc").unwrap().flatten();
    let is = |p: &Path| std::fs::read(p.join("cmdline")).is_ok_and(|c| String::from_utf8_lossy(&c).contains(words));
    all.filter(|e| is(&e.path())).count()
}
fn until(what: &str, is: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(30);
    while !is() {
        assert!(Instant::now() < end, "{what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}
/// The machine counts for steps only once it said what it is.
fn waits_for(s: &Site, system: &str) {
    until("it does not say what it is", || {
        s.must("machines.list", json!({}))["items"][0]["machine"]["is"]["system"] == system
    });
}

/// CI-22
#[test]
fn a_step_runs_directly_and_leaves_what_it_made() {
    let s = Site::with("directly", &["--directly", "yes"]);
    waits_for(&s, "linux");
    let code = s.push("shop", &[("src/a.txt", "from the repository\n"), ("lock", "1")]);
    let text = format!(
        r#"
name = "Build"
on = [{{ by_hand = true }}]
may = {{ secrets = ["TOKEN"], directly = ["{KIND}"] }}
[[steps]]
id = "build"
machines = "{KIND}"
secrets = ["TOKEN"]
env = {{ GREETING = "hello" }}
keep = [{{ path = "out/**" }}]
cache = [{{ name = "deps", paths = ["deps"], key = ["lock"] }}, {{ name = "home", paths = ["/root/.deps"] }}]
setup = "echo ready > prepared"
run = '''
cat src/a.txt prepared
ls deps 2> /dev/null || echo "no deps yet"
mkdir -p out deps; echo saved > deps/one; echo "key $TOKEN" > out/app
echo "$GREETING $COMMIT secret $TOKEN"
echo "runner key: ${{RUNNER_KEY:-none}}"
sleep 4711 & setsid sleep 4712 &
echo "made=out/app" >> "$OUTPUT"
'''
[[steps]]
id = "use"
machines = "{KIND}"
take = ["build"]
env = {{ MADE = "{{{{ steps.build.output.made }}}}" }}
run = "cat out/app; echo $MADE; false | true; echo never"
"#
    );
    let w = s.workflow(&text);
    let run = s.start(&w, &code);
    let r = s.ended(&run);
    let (first, second) = (s.log(&run, 0), s.log(&run, 1));
    assert_eq!(step(&r, 0)["state"], "succeeded", "{first}{r}");
    let commit = code["commit"].as_str().unwrap();
    for said in [
        "nothing shuts it in",
        "from the repository\nready\n",
        "no deps yet",
        &format!("hello {commit} secret ***"),
        "runner key: none",
        "is not used for /root/.deps",
    ] {
        assert!(first.contains(said), "{said:?} is not in {first}");
    }
    assert!(!first.contains(TOKEN));
    // It stops in the middle of a pipe, and the secret in the file is hidden too.
    assert_eq!((&step(&r, 1)["state"], note(&r, 1)), (&json!("failed"), "The command ended with code 1."), "{second}");
    assert!(second.contains("key ***\nout/app\n") && !second.contains("never"), "{second}");
    assert_eq!(step(&r, 0)["reached"], json!(["the network of its machine"]));
    // What it left running ends with it. What got away from it does not, and holds nobody up.
    assert_eq!(sleeping("4711"), 0);
    let _ = std::process::Command::new("pkill").args(["-f", "^sleep 4712$"]).status();
    // Nothing of its folder stays.
    let steps = Path::new("/var/tmp/runner-tests-directly/steps");
    until("a step's folder is still there", || std::fs::read_dir(steps).unwrap().count() == 0);

    let run = s.start(&w, &code);
    s.ended(&run);
    let again = s.log(&run, 0);
    assert!(again.contains("The cache deps is up to date") && again.contains("\none\n"), "{again}");
}

/// CI-22, LIFE-5
#[test]
fn a_step_that_is_stopped_ends_with_all_it_started() {
    let s = Site::with("directly-stopped", &["--directly", "yes"]);
    waits_for(&s, "linux");
    let w = s.workflow(&format!(
        "name = 'Slow'\non = [{{ by_hand = true }}]\nmay = {{ directly = ['{KIND}'] }}\n[[steps]]\nid = 'a'\n\
         machines = '{KIND}'\nrun = 'sleep 4713 & sleep 4713'\n"
    ));
    let run = s.start(&w, &Value::Null);
    until("it does not start", || sleeping("4713") == 2);
    s.must("runs.cancel", json!({ "run": run }));
    until("it does not end", || sleeping("4713") == 0);
    // Without a container, it does not take what names nothing.
    let any = "name = 'A'\non = [{ by_hand = true }]\n[[steps]]\nid = 'a'\nrun = 'x'\n";
    let r = s.ended(&s.start(&s.workflow(any), &Value::Null));
    assert!(note(&r, 0).starts_with("No machine here runs"), "{r}");
}

/// CI-22: the program for Windows, with Wine in place of Windows. That has neither Git nor PowerShell.
#[test]
#[ignore = "needs the program for Windows: scripts/check.sh systems"]
fn a_step_runs_directly_on_windows() {
    let s = Site::with("windows", &["--shell", "cmd", "--memory", "16"]);
    waits_for(&s, "windows");
    let text = r#"
name = "Build"
on = [{ by_hand = true }]
may = { secrets = ["TOKEN"], directly = ["windows-x86_64"] }
[[steps]]
id = "build"
machines = "windows-x86_64"
secrets = ["TOKEN"]
keep = [{ path = "out/**" }]
run = '''
ver
mkdir out\deep
echo built> out\deep\app.txt
echo secret %TOKEN% key [%RUNNER_KEY%]
echo made=yes>> "%OUTPUT%"
'''
[[steps]]
id = "use"
machines = "windows-x86_64"
take = ["build"]
env = { MADE = "{{ steps.build.output.made }}" }
run = '''
type out\deep\app.txt
echo it was %MADE%
exit 3
'''
"#;
    let (r, log) = s.run(text);
    assert_eq!(step(&r, 0)["state"], "succeeded", "{log}{r}");
    assert!(log.contains("Windows") && log.contains("secret *** key []"), "{log}");
    let second = s.log(&r["run"]["id"], 1);
    assert!(second.contains("built") && second.contains("it was yes"), "{second}");
    assert_eq!(note(&r, 1), "The command ended with code 3.");

    // What a stopped step started ends with it.
    let slow = "name = 'Slow'\non = [{ by_hand = true }]\nmay = { directly = ['windows-x86_64'] }\n[[steps]]\nid = 'a'\n\
                machines = 'windows-x86_64'\nrun = 'start /b ping -n 4714 127.0.0.1 & ping -n 4714 127.0.0.1'\n";
    let run = s.start(&s.workflow(slow), &Value::Null);
    let pings = || running("-n\x004714\x00127.0.0.1\0");
    until("it does not start", || pings() == 2);
    s.must("runs.cancel", json!({ "run": run }));
    until("it does not end", || pings() == 0);
}
