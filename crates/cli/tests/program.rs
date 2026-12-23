//! The program against a real server.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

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
            assert_eq!((read.unwrap().0, how), (input, How::default()), "{words:?}");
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
    for step in 0..600 {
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
    println!("{yes} carried out, {no} refused");
    assert!(yes > 100 && no > 100, "{yes} carried out, {no} refused");
    assert_eq!(by_hand.history(), by_program.history());
}

#[test]
fn people_can_read_the_answers() {
    let s = Server::start();
    assert_eq!(s.run(&["access", "create-team", "Core", "core"]).code, 0);
    let id = s.run(&["tickets", "create", "core", "Retry failed payments", "--priority", "1", "--only", "id"]).out;
    let id = id.trim();
    let list = s.run(&["tickets", "list", "core"]).out;
    assert_eq!(
        list,
        format!(
            "ID     TITLE                  STATUS       PRIORITY  CLAIMS  CREATED AT            CREATED BY\n{id}  Retry failed payments  not_started  1         0       2027-01-15 08:00 UTC  {}\n",
            created_by(&s, id)
        )
    );
    assert_eq!(s.run(&["tickets", "list", "core", "--finished"]).out, "Nothing here.\n");

    let preview = s.run(&["tickets", "claim", id, "--preview"]).out;
    assert!(
        preview.starts_with(&format!("Nothing was changed. This would happen:\n\n  ticket:{id} ticket.claimed\n")),
        "{preview}"
    );
    assert_eq!(s.run(&["tickets", "get", id, "--only", "ticket.status"]).out, "not_started\n");
}
fn created_by(s: &Server, id: &str) -> String {
    s.run(&["tickets", "get", id, "--only", "ticket.created_by"]).out.trim().to_owned()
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
        assert!(help.out.starts_with(op.about), "{}", op.name);
        texts.push_str(&help.out);
    }
    assert!(!texts.contains("JSON\n      JSON"), "a field without a type");
}

#[test]
fn signing_in_is_remembered_for_this_user_only() {
    let s = Server::start();
    let dir = std::env::temp_dir().join(format!("cli-test-{}", std::process::id()));
    let env = [("PLUMBLINE_CONFIG".to_owned(), dir.display().to_string())].into();
    let args = ["sign-in", &s.url, "acme"].map(str::to_owned);
    let wrong = common::run(&args, "not-the-secret\n", &env);
    assert_eq!(wrong.code, 1, "{}", wrong.err);
    let said = common::run(&args, &format!("{}\n", common::OWNER), &env);
    assert!(said.out.starts_with("Signed in to acme as Sam."), "{}{}", said.out, said.err);
    #[cfg(unix)]
    {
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
