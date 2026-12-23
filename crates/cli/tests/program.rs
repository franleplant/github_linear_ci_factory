//! The program against a real server.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

mod common;

use cli::command::{self, How};
use common::Server;
use kernel::Fault;
use serde_json::{Value, json};
use sim::inputs::{self, Seen, whatever_the_route};
use sim::rng::Rng;

/// Leaving a field out and giving null mean the same to every operation.
fn without_nulls(v: &Value) -> Value {
    let kept = v.as_object().into_iter().flatten().filter(|(_, v)| !v.is_null());
    Value::Object(kept.map(|(k, v)| (k.clone(), v.clone())).collect())
}

/// MCP-4: the command the product shows for a request asks for exactly that request, for every
/// operation.
#[test]
fn a_command_says_exactly_what_its_request_says() {
    let mut rng = Rng(3);
    let mut seen = Seen::default();
    for odd in ["--preview", "-", "--", "it's", "a b", "$HOME", "{\"a\":1}", "=", "--x=y"] {
        seen.add("id", odd);
    }
    let mut asked = 0;
    for op in app::registry().ops.values() {
        let schema = Value::from(op.input.clone());
        for _ in 0..300 {
            let input = without_nulls(&inputs::make(&mut rng, &seen, &schema, &schema, ""));
            let words = command::arguments(op.name, &schema, &input);
            let mut how = How::default();
            let read = command::read(&words[2..], &schema, &mut how, &mut || Err("nothing to read".into()));
            assert_eq!((read.unwrap().0, how), (command::plain(&input), How::default()), "{words:?}");
            asked += 1;
        }
    }
    println!("{asked} commands");
}

#[test]
fn the_program_gives_the_same_results_as_the_api() {
    let (by_hand, by_program) = (Server::start(), Server::start());
    let mut rng = Rng(11);
    let mut seen = Seen::default();
    let ops: Vec<_> = by_hand.engine.registry().ops.values().cloned().collect();
    let team = json!({ "name": "Core", "handle": "core" });
    seen.add("team", "core");
    let (mut yes, mut no) = (0, 0);
    // Grows with the product, so that new operations do not crowd out the rest.
    for step in 0..ops.len() * 3 {
        let op = &ops[rng.below(ops.len())];
        // Taking back the token in use would leave nothing but refusals.
        if op.name == "access.revoke_token" {
            continue;
        }
        let schema = Value::from(op.input.clone());
        let (name, input) = if step == 0 {
            ("access.create_team", team.clone())
        } else {
            (op.name, without_nulls(&inputs::make(&mut rng, &seen, &schema, &schema, "")))
        };
        let schema = Value::from(by_hand.engine.registry().ops[name].input.clone());
        let preview = rng.one_in(6) && !by_hand.engine.registry().ops[name].is_query();
        let mut args = vec!["--json".to_owned()];
        if preview {
            args.push("--preview".into());
        }
        args.extend(command::arguments(name, &schema, &input));
        // No system can hand this character to a program.
        if std::env::var("PROGRAM").is_ok() && args.iter().any(|a| a.contains('\0')) {
            continue;
        }
        let said = common::run(&args, "", &by_program.env());
        let expected = by_hand.ask(name, input.clone(), preview);
        match expected {
            Ok(r) => {
                assert_eq!(said.code, 0, "{args:?}: {}", said.err);
                let got: Value = serde_json::from_str(&said.out).unwrap();
                let got = if preview { &got["would_answer"] } else { &got };
                assert_eq!(whatever_the_route(got), whatever_the_route(&r.output), "{args:?}");
                seen.learn(&r.output);
                yes += 1;
            }
            Err(Fault::Refused(r)) => {
                let got: Value = serde_json::from_str(&said.err).unwrap_or_else(|_| panic!("{args:?}: {}", said.err));
                assert_eq!((said.code, &got["message"]), (1, &json!(r.message)), "{args:?}");
                no += 1;
            }
            Err(e) => panic!("{e:?}"),
        }
    }
    println!("{} operations, {yes} carried out, {no} refused", ops.len());
    assert!(yes > 100 && no > 100, "{yes} carried out, {no} refused");
    assert_eq!(by_hand.history(), by_program.history());
}

#[test]
fn people_can_read_the_answers() {
    let s = Server::start();
    assert_eq!(s.run(&["access", "create-team", "Core", "core"]).code, 0);
    let id = s.run(&["tickets", "create", "core", "Retry failed payments", "--priority", "1", "--only", "id"]).out;
    let id = id.trim();
    let list = s.run(&["tickets", "list", "--team", "core"]).out;
    assert_eq!(
        list,
        format!(
            "ID     TITLE                  STATUS       PRIORITY  TEAM  TYPE  CATEGORY\n{id}  Retry failed payments  not_started  1         core  task  not_started\n"
        )
    );
    assert_eq!(s.run(&["tickets", "list", "--team", "core", "--closed"]).out, "Nothing here.\n");

    let preview = s.run(&["tickets", "claim", id, "--preview"]).out;
    assert!(
        preview.starts_with(&format!(
            "Nothing was changed. This would happen:\n\n  ticket:{id} ticket.moved\n  ticket:{id} ticket.claimed\n"
        )),
        "{preview}"
    );
    assert_eq!(s.run(&["tickets", "get", id, "--only", "ticket.status"]).out, "not_started\n");
}

#[test]
fn mistakes_are_explained_and_told_apart() {
    let s = Server::start();
    let refused = s.run(&["tickets", "get", "zzzzz"]);
    assert_eq!((refused.code, refused.out.as_str()), (1, ""));
    assert!(refused.err.contains("no such ticket"));
    let missing = s.run(&["tickets", "create", "core"]);
    assert_eq!(missing.code, 1);
    assert!(missing.err.contains("plumbline tickets create --team text --title text [options]"), "{}", missing.err);
    let unknown = s.run(&["tickets", "create", "core", "T", "--titel", "x"]);
    assert_eq!(unknown.code, 2);
    assert!(unknown.err.contains("--title"), "{}", unknown.err);
    assert!(s.run(&["tikets"]).err.contains("access, "));
    assert!(s.run(&["tickets", "claim-now"]).err.contains("plumbline tickets claim-next"));
    let mut env = s.env();
    env.insert("PLUMBLINE_URL".into(), "http://127.0.0.1:1".into());
    assert_eq!(common::run(&["tickets".into()], "", &env).code, 3);
    assert_eq!(common::run(&["tickets".into()], "", &Default::default()).code, 2);
}

#[test]
fn every_command_has_help() {
    let s = Server::start();
    let mut texts = String::new();
    for op in s.engine.registry().ops.values() {
        let words = command::words(op.name);
        let (area, action) = words.split_once(' ').unwrap();
        let help = s.run(&[area, action, "--help"]);
        // A field of the same name would take its place.
        assert_eq!(help.code, 0, "{}: {}", op.name, help.err);
        let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(words(&help.out).starts_with(&words(op.about)), "{}", op.name);
        // What is meant for reading is broken between words. A line to copy stays whole.
        let long = help.out.lines().find(|l| l.chars().count() > 80 && !l.trim_start().starts_with(['-', 'p']));
        assert_eq!(long, None, "{}", op.name);
        texts.push_str(&help.out);
    }
    assert!(!texts.contains("JSON\n      JSON"), "a field without a type");
}

#[test]
fn signing_in_is_remembered_for_this_user_only() {
    let s = Server::start();
    let dir = std::env::temp_dir().join(format!("cli-test-{}", std::process::id()));
    let env = [("PLUMBLINE_CONFIG".to_owned(), dir.display().to_string())].into();
    let args = ["sign-in", &s.url, "acme", "--with-token"].map(str::to_owned);
    let wrong = common::run(&args, "not-the-secret\n", &env);
    assert_eq!(wrong.code, 1, "{}", wrong.err);
    let said = common::run(&args, &format!("{}\n", common::OWNER), &env);
    assert!(said.out.starts_with("Signed in to acme as Sam."), "{}{}", said.out, said.err);
    // Elsewhere, what is in someone's own folder is theirs by itself.
    #[cfg(unix)]
    if std::env::var("PROGRAM").is_err() {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join("connection.json")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let me = || common::run(&["access".into(), "me".into(), "--only".into(), "name".into()], "", &env);
    assert_eq!(me().out, "Sam\n");
    assert_eq!(common::run(&["sign-out".into()], "", &env).code, 0);
    assert_eq!(me().code, 2);
    std::fs::remove_dir_all(dir).unwrap();
}

/// A person with a browser: takes the link from what the program says, and answers in their name.
struct Browser<'a> {
    server: &'a Server,
    said: String,
    answer: fn(&'a Server, &std::collections::BTreeMap<String, String>) -> String,
    answering: Option<std::thread::JoinHandle<String>>,
}
impl std::io::Write for Browser<'_> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.said += std::str::from_utf8(b).unwrap();
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        let Some(link) = self.said.split_whitespace().find(|w| w.contains("/authorize?")) else { return Ok(()) };
        let plain = |v: &str| v.replace("%3A", ":").replace("%2F", "/");
        let with = link.split_once('?').unwrap().1.split('&').filter_map(|p| p.split_once('='));
        let with = with.map(|(k, v)| (k.to_owned(), plain(v))).collect();
        let to = (self.answer)(self.server, &with);
        self.answering = Some(std::thread::spawn(move || {
            // A browser asks for an icon too, and another program knocks with a guess.
            let base = to.split('?').next().unwrap();
            assert_eq!(ureq::get(format!("{base}favicon.ico")).call().unwrap_err().to_string(), "http status: 404");
            assert!(ureq::get(format!("{base}?code=guess&state=guess")).call().is_err());
            match ureq::get(&to).call() {
                Ok(mut r) => r.body_mut().read_to_string().unwrap(),
                Err(e) => e.to_string(),
            }
        }));
        Ok(())
    }
}

type Env = std::collections::BTreeMap<String, String>;
fn sign_in<'a>(
    s: &'a Server,
    env: &Env,
    answer: fn(&'a Server, &std::collections::BTreeMap<String, String>) -> String,
) -> (u8, String, String) {
    let mut browser = Browser { server: s, said: String::new(), answer, answering: None };
    let mut out = Vec::new();
    let args = ["sign-in", &s.url, "acme"].map(str::to_owned);
    let mut io = cli::Io { input: &mut "".as_bytes(), out: &mut out, err: &mut browser, env: &|k| env.get(k).cloned() };
    let code = cli::run(&args, &mut io);
    let page = browser.answering.take().map(|p| p.join().unwrap()).unwrap_or_default();
    (code, String::from_utf8(out).unwrap() + &browser.said, page)
}
fn allow(s: &Server, asked: &std::collections::BTreeMap<String, String>) -> String {
    let input = json!({
        "client_id": asked["client_id"], "redirect_uri": asked["redirect_uri"],
        "code_challenge": asked["code_challenge"], "code_challenge_method": asked["code_challenge_method"],
        "code_hash": kernel::log::sha256_hex(b"the code"), "caps": { "elsewhere": "read", "places": {} },
    });
    s.ask("programs.approve", input, false).unwrap();
    format!("{}?code=the%20code&state={}&iss={}/oauth/acme", asked["redirect_uri"], asked["state"], s.url)
}
fn own_folder(name: &str) -> (std::path::PathBuf, Env) {
    let dir = std::env::temp_dir().join(format!("cli-test-{name}-{}", std::process::id()));
    let env = [("PLUMBLINE_CONFIG", dir.display().to_string()), ("BROWSER", "no-such-browser".into())];
    (dir, env.map(|(k, v)| (k.to_owned(), v)).into())
}

/// MCP-6 for the command line itself: the person decides in the browser, no secret is typed, and
/// it stays signed in, also when many run at once.
#[test]
fn signing_in_with_the_browser_lasts_and_gives_only_what_was_allowed() {
    let s = Server::start();
    let (dir, env) = own_folder("browser");
    let run = |args: &str| common::run(&args.split(' ').map(str::to_owned).collect::<Vec<_>>(), "", &env);

    let (code, said, page) = sign_in(&s, &env, |_, a| {
        format!("{}?error=access_denied&state={}&iss={}", a["redirect_uri"], a["state"], "http://elsewhere")
    });
    assert_eq!((code, page.as_str()), (1, "http status: 400"), "{said}");
    let (code, said, page) = sign_in(&s, &env, |s, a| {
        format!("{}?error=access_denied&state={}&iss={}/oauth/acme", a["redirect_uri"], a["state"], s.url)
    });
    assert!(code == 1 && page.contains("Not signed in") && said.contains("not allowed"), "{said}");
    assert_eq!(run("access me").code, 2);

    let (code, said, page) = sign_in(&s, &env, allow);
    assert!(code == 0 && page.contains("Signed in") && said.contains("Signed in to acme as Sam."), "{said}");
    assert_eq!(run("access me --only name").out, "Sam\n");
    assert_eq!(run("access create-team Shop shop").code, 1, "it was allowed only to read");

    // Two hours later, by its own clock too, ten of them start at once.
    let file = dir.join("connection.json");
    s.clock.fetch_add(2 * 3_600_000, std::sync::atomic::Ordering::SeqCst);
    let mut kept: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let before = kept["lasting"]["refresh"].clone();
    kept["lasting"]["ends"] = 0.into();
    std::fs::write(&file, kept.to_string()).unwrap();
    std::thread::scope(|all| {
        let each: Vec<_> = (0..10).map(|_| all.spawn(|| run("access me --only name"))).collect();
        for one in each {
            let said = one.join().unwrap();
            assert_eq!(said.out, "Sam\n", "{}", said.err);
        }
    });
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_ne!(kept["lasting"]["refresh"], before);

    // Signing out ends it on the server as well.
    let left = || s.ask("programs.list", json!({}), false).unwrap().output["items"].as_array().unwrap().len();
    assert_eq!(left(), 1);
    assert_eq!(run("sign-out").out, "Signed out.\n");
    assert_eq!((left(), run("access me").code), (0, 2));
    std::fs::remove_dir_all(dir).unwrap();
}
