//! What the product says about claims, from pushes, runs, reports and reviews to the page.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use evidence::format::{Exit, Format};
use kernel::store::MemStore;
use kernel::{Actor, Fault};
use objects::Oid;
use serde_json::{Value, json};
use sim::lab::{Lab, Ran, engine};
use sim::world;
use std::sync::Arc;

const PASS: &str = "Kani Rust Verifier 0.69.0 (cargo plugin)\nChecking harness proofs::a_cap_holds...\n\nSUMMARY:\n ** 0 of 4 failed\n\nVERIFICATION:- SUCCESSFUL\nVerification Time: 0.1s\n\nManual Harness Summary:\nComplete - 1 successfully verified harnesses, 0 failures, 1 total.\n";
const FAIL: &str = "Kani Rust Verifier 0.69.0 (cargo plugin)\nChecking harness proofs::a_cap_holds...\n\nSUMMARY:\n ** 1 of 4 failed\nFailed Checks: assertion failed: x <= 100\n\nVERIFICATION:- FAILED\nVerification Time: 0.1s\n\nManual Harness Summary:\nVerification failed for - proofs::a_cap_holds\nComplete - 0 successfully verified harnesses, 1 failures, 1 total.\n";
const CHECK: &str = "Kani/proofs::a_cap_holds";
const CODE: &str = "pub fn cap(x: u32) -> u32 { x.min(100) }\n";
const PROOF: &str = "#[cfg(kani)]\nmod proofs {\n    #[kani::proof]\n    fn a_cap_holds() {\n        assert!(crate::cap(kani::any()) <= 100);\n    }\n}\n";

fn lab() -> (Lab, Oid, Oid) {
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let (boss, ada) = (l.boss.clone(), l.ada.clone());
    let main = l.push(&boss, "main", &[], &[("README.md", "Shop\n")]);
    let head =
        l.push(&ada, "pr-1", &[main], &[("README.md", "Shop\n"), ("src/cap.rs", CODE), ("src/proofs.rs", PROOF)]);
    (l, main, head)
}
fn claim(l: &mut Lab, who: &Actor, text: &str) -> String {
    let c = l.ask(who, "evidence.add_claim", json!({ "on": "pull:1", "text": text })).unwrap();
    c["id"].as_str().unwrap().to_owned()
}
fn link(l: &mut Lab, who: &Actor, claim: &str, check: &str) {
    let repo = l.repo.clone();
    let input =
        json!({ "repo": repo, "claim": claim, "check": check, "reading": "For every number, the cap is at most 100." });
    l.ask(who, "evidence.link", input).unwrap();
}
fn accept(l: &mut Lab, who: &Actor, claim: &str, check: &str) -> Result<Value, Fault> {
    l.ask(who, "evidence.accept_match", json!({ "on": "pull:1", "claim": claim, "check": check }))
}
fn standing(l: &mut Lab, claim: &str) -> Value {
    let ben = l.ben.clone();
    let page = l.view(&ben, "pull:1");
    let all = page["claims"].as_array().unwrap();
    all.iter().find(|c| c["claim"]["id"] == claim).unwrap().clone()
}
fn says(l: &mut Lab, claim: &str) -> (bool, String, bool, bool) {
    let s = standing(l, claim)["standing"].clone();
    let is = |f: &str| s[f].as_bool().unwrap();
    (is("supported"), s["strength"].as_str().unwrap().into(), is("matched"), is("failing"))
}
fn refused(r: Result<Value, Fault>) -> String {
    match r {
        Err(Fault::Refused(r)) => r.message,
        other => panic!("not refused: {other:?}"),
    }
}

/// EV-3, EV-4, EV-9, EV-26: from a bare claim to a reviewed proof, and back when things change.
#[test]
fn a_claim_is_supported_step_by_step() {
    let (mut l, main, head) = lab();
    let (ada, ben) = (l.ada.clone(), l.ben.clone());
    let c = claim(&mut l, &ada, "A cap never lets more than 100 through");
    assert_eq!(says(&mut l, &c), (false, "asserted".into(), false, false));
    link(&mut l, &ada, &c, CHECK);
    l.ran(&Ran::new(head, Format::Kani, PASS));
    assert_eq!(says(&mut l, &c), (true, "checked_within_limits".into(), false, false));
    let page = l.view(&ben, "pull:1");
    assert_eq!(page["summary"], "The claim is supported on this version, with a match not yet reviewed.");
    // The exact statement stands beside the claim, though Kani only prints a name.
    let s = standing(&mut l, &c)["support"][0].clone();
    assert!(s["result"]["says"]["text"].as_str().unwrap().contains("assert!(crate::cap(kani::any()) <= 100);"), "{s}");
    assert_eq!(s["result"]["says"]["path"], "src/proofs.rs");

    // The author cannot accept it. Nor can whoever proposed it, even if they did not write the code.
    assert!(refused(accept(&mut l, &ada, &c, CHECK)).contains("took part"));
    link(&mut l, &ben, &c, CHECK);
    assert!(refused(accept(&mut l, &ben, &c, CHECK)).contains("proposed the link"));
    link(&mut l, &ada, &c, CHECK);
    accept(&mut l, &ben, &c, CHECK).unwrap();
    assert_eq!(says(&mut l, &c), (true, "checked_within_limits".into(), true, false));

    // It can be taken back, and accepted again. An agent's link stays the agent's.
    let back = json!({ "repo": l.repo.clone(), "claim": c, "check": CHECK });
    l.ask(&ben, "evidence.take_back_match", back.clone()).unwrap();
    assert_eq!(says(&mut l, &c), (true, "checked_within_limits".into(), false, false));
    assert!(refused(l.ask(&ben, "evidence.take_back_match", back)).contains("Nobody has accepted"));
    accept(&mut l, &ben, &c, CHECK).unwrap();

    // Another commit, and the evidence is out of date, though still there.
    let more = CODE.replace("100", "99");
    let next =
        l.push(&ada, "pr-1", &[head], &[("README.md", "Shop\n"), ("src/cap.rs", &more), ("src/proofs.rs", PROOF)]);
    assert_eq!(says(&mut l, &c), (false, "asserted".into(), false, false));
    let s = standing(&mut l, &c)["support"][0].clone();
    assert_eq!((&s["why_not"], &s["result"]["current"]), (&json!("out_of_date"), &json!(false)));
    // It runs again. The statement is the same, so the match still holds.
    l.ran(&Ran::new(next, Format::Kani, PASS));
    assert_eq!(says(&mut l, &c), (true, "checked_within_limits".into(), true, false));

    // A weaker statement under the same name is not what was accepted.
    let weak = PROOF.replace("<= 100", "<= 1000");
    let last =
        l.push(&ada, "pr-1", &[next], &[("README.md", "Shop\n"), ("src/cap.rs", &more), ("src/proofs.rs", &weak)]);
    l.ran(&Ran::new(last, Format::Kani, PASS));
    assert_eq!(says(&mut l, &c), (true, "checked_within_limits".into(), false, false));
    assert_eq!(standing(&mut l, &c)["support"][0]["state"], "reset");
    // Nor do other words for the claim.
    accept(&mut l, &ben, &c, CHECK).unwrap();
    assert!(says(&mut l, &c).2);
    let repo = l.repo.clone();
    l.ask(&ada, "evidence.edit_claim", json!({ "repo": repo, "claim": c, "text": "A cap is exact" })).unwrap();
    assert!(!says(&mut l, &c).2);
    assert_ne!(main, head);
}

/// EV-12, EV-18, CODE-10, CODE-17: what the branch marks as critical is shown wherever it went, and
/// the change cannot unmark it for itself. Owners are named as affected.
#[test]
fn marked_code_is_always_shown_and_owners_are_named() {
    const SHOP: &str = "fn total(a: i64) -> i64 {\n    a\n}\n\nfn charge(a: i64) {\n    take(a);\n}\n\nfn label() {\n    print();\n}\n\nfn other() {\n    rest();\n}\n";
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let (boss, ada) = (l.boss.clone(), l.ada.clone());
    let marks =
        "src/shop.rs:5-7 -- Takes the money\nsrc/shop.rs#label -- On every box\nsrc/audit.txt -- Kept for audits\n";
    let audit = "one\ntwo\nthree\nfour\n";
    let owners = "src/ @ben\n";
    let main = l.push(
        &boss,
        "main",
        &[],
        &[("src/shop.rs", SHOP), ("src/audit.txt", audit), (".forge/critical", marks), (".forge/owners", owners)],
    );
    // Lines come in above, the marked lines change, a marked function goes, a marked file moves.
    let after = SHOP.replace("take(a)", "take(a + 1)").replace("fn label() {\n    print();\n}\n\n", "");
    let after = format!("//! A shop.\n\n{after}");
    l.push(&ada, "pr-1", &[main], &[("src/shop.rs", &after), ("src/kept.txt", audit), (".forge/owners", owners)]);
    let page = l.view(&ada, "pull:1");
    let why = |c: &Value| -> Vec<String> {
        let all = c["reasons"].as_array().unwrap();
        all.iter().filter_map(|r| r["marked"].as_str().map(str::to_owned)).collect()
    };
    let shown = page["critical"]["shown"].as_array().unwrap();
    let marked: Vec<_> = shown.iter().filter(|c| !why(c).is_empty()).collect();
    let find = |reason: &str| {
        let all: Vec<_> = marked.iter().filter(|c| why(c).contains(&reason.to_owned())).collect();
        assert_eq!(all.len(), 1, "{reason}: {shown:#?}");
        (*all[0]).clone()
    };
    let charge = find("Takes the money");
    assert_eq!((&charge["name"], &charge["from"], &charge["to"]), (&json!("charge"), &json!(7), &json!(9)));
    let gone = find("On every box");
    assert!(gone["lines"].as_array().unwrap().iter().any(|l| l["text"] == "fn label() {" && l["after"].is_null()));
    let moved = find("Kept for audits");
    assert_eq!((&moved["path"], moved["lines"].as_array().unwrap().len()), (&json!("src/kept.txt"), 4));
    let affected = page["impact"]["affected"].as_array().unwrap();
    assert_eq!(affected.len(), 1, "{affected:?}");
    assert!(affected[0]["place"].as_str().unwrap().starts_with("member:"));
    assert_eq!(affected[0]["why"], "Owns src/audit.txt and 2 more paths that this changes");
}

/// EV-24: evidence and claims have a card wherever people talk, for those who may see them.
#[test]
fn shared_evidence_is_shown_only_to_those_who_may_see_it() {
    let (mut l, _, head) = lab();
    let (boss, ada) = (l.boss.clone(), l.ada.clone());
    let c = claim(&mut l, &ada, "A cap holds");
    link(&mut l, &ada, &c, CHECK);
    l.ran(&Ran::new(head, Format::Kani, FAIL));
    let id = standing(&mut l, &c)["support"][0]["result"]["id"].as_str().unwrap().to_owned();
    let shared =
        json!({ "objects": [format!("evidence:{id}"), format!("claim:{c}"), "evidence:none.0", "claim:none"] });
    let cards = l.ask(&ada, "chat.previews", shared.clone()).unwrap()["cards"].clone();
    let of = |n: usize| (cards[n]["title"].clone(), cards[n]["state"].clone(), cards[n]["tone"].clone());
    assert_eq!(of(0), (json!("proofs::a_cap_holds"), json!("Failed"), json!("failed")));
    assert_eq!(of(1), (json!("A cap holds"), json!("Not on the main branch yet"), json!("waiting")));
    assert!(cards[2].is_null() && cards[3].is_null(), "{cards}");
    let who = l.ask(&boss, "access.add_member", json!({ "name": "Cal", "kind": "agent" })).unwrap();
    let cal = Actor::member(who["id"].as_str().unwrap(), "api");
    let repo = l.repo.clone();
    l.ask(&boss, "code.set_visibility", json!({ "repo": repo, "visibility": "private", "confirm": "shop" })).unwrap();
    let cards = l.ask(&cal, "chat.previews", shared).unwrap()["cards"].clone();
    assert_eq!(cards, json!([null, null, null, null]));
}

/// EV-5, EV-8: what people send in is shown, and does nothing by itself.
#[test]
fn reports_do_not_count_until_someone_entitled_says_so() {
    let (mut l, _, head) = lab();
    let (boss, ada, ben, repo) = (l.boss.clone(), l.ada.clone(), l.ben.clone(), l.repo.clone());
    let c = claim(&mut l, &ada, "A cap holds");
    link(&mut l, &ada, &c, CHECK);
    let sent = l.report(&ada, head, "kani", PASS);
    assert_eq!(says(&mut l, &c), (false, "asserted".into(), false, false));
    let s = standing(&mut l, &c)["support"][0].clone();
    assert_eq!((&s["why_not"], &s["result"]["strength"]), (&json!("reported"), &json!("checked_within_limits")));

    let settings = |member: &str| json!({ "repo": repo, "settings": { "trusted": [{ "member": member, "tool": "Kani" }] }, "reason": "We agreed on it." });
    assert!(refused(l.ask(&ada, "evidence.set_policy", settings(&ada.member))).contains("manage"));
    // These settings are a rule, so a program does not change them for whoever manages the repository.
    let program = Actor { in_person: false, ..boss.clone() };
    assert!(refused(l.ask(&program, "evidence.set_policy", settings(&ada.member))).contains("person"));
    l.ask(&boss, "evidence.set_policy", settings(&ada.member)).unwrap();
    assert_eq!(says(&mut l, &c), (true, "checked_within_limits".into(), false, false));
    // It stays labelled as reported.
    assert!(standing(&mut l, &c)["support"][0]["result"]["source"]["reported"].is_object());

    // A failing report from someone else changes nothing until it is accepted.
    let bad = l.report(&ben, head, "kani", FAIL);
    assert!(says(&mut l, &c).0);
    let input = |b: &Value| json!({ "repo": repo, "claim": c, "evidence": b["id"] });
    l.ask(&ben, "evidence.accept_report", input(&bad)).unwrap();
    assert_eq!(says(&mut l, &c), (false, "asserted".into(), false, true));
    assert_ne!(sent["id"], bad["id"]);
    // Nobody can pass a report off as made by a run of ours.
    assert!(sent["source"]["reported"].is_object());
}

/// EV-9: evidence stays current while everything the check could read is the same.
#[test]
fn evidence_with_unchanged_inputs_stays_current() {
    let (mut l, _, head) = lab();
    let ada = l.ada.clone();
    let c = claim(&mut l, &ada, "A cap holds");
    link(&mut l, &ada, &c, CHECK);
    l.ran(&Ran { inputs: Some(vec!["src".into()]), ..Ran::new(head, Format::Kani, PASS) });
    let next = l.push(&ada, "pr-1", &[head], &[("README.md", "New\n"), ("src/cap.rs", CODE), ("src/proofs.rs", PROOF)]);
    assert!(says(&mut l, &c).0);
    let s = standing(&mut l, &c)["support"][0]["result"].clone();
    assert_eq!((&s["same_inputs"], &s["commit"]), (&json!(true), &json!(head)));
    // A new file among the inputs is a change too.
    let files = [("README.md", "New\n"), ("src/cap.rs", CODE), ("src/new.rs", ""), ("src/proofs.rs", PROOF)];
    l.push(&ada, "pr-1", &[next], &files);
    assert!(!says(&mut l, &c).0);
}

/// EV-11: a retry can settle a failure, a different answer without one cannot.
#[test]
fn repeats_that_disagree_support_nothing() {
    let (mut l, _, head) = lab();
    let (boss, ada, repo) = (l.boss.clone(), l.ada.clone(), l.repo.clone());
    let c = claim(&mut l, &ada, "A cap holds");
    link(&mut l, &ada, &c, CHECK);
    l.ran(&Ran::new(head, Format::Kani, FAIL));
    assert_eq!(says(&mut l, &c), (false, "asserted".into(), false, true));
    l.ran(&Ran { retry: true, ..Ran::new(head, Format::Kani, PASS) });
    assert!(says(&mut l, &c).0);
    let r = standing(&mut l, &c)["support"][0]["result"].clone();
    assert_eq!((&r["after_retry"], r["repeats"].as_array().unwrap().len()), (&json!(true), 2));
    l.ask(
        &boss,
        "evidence.set_policy",
        json!({ "repo": repo, "settings": { "retries_count": false }, "reason": "We agreed on it." }),
    )
    .unwrap();
    assert_eq!(says(&mut l, &c), (false, "asserted".into(), false, false));
    l.ask(&boss, "evidence.set_policy", json!({ "repo": repo, "settings": {}, "reason": "We agreed on it." })).unwrap();
    l.ran(&Ran::new(head, Format::Kani, FAIL));
    let s = standing(&mut l, &c);
    assert_eq!(
        (&s["standing"]["supported"], &s["support"][0]["result"]["inconsistent"]),
        (&json!(false), &json!(true))
    );
}

/// EV-6: a model proves nothing about the code until something ties the two together.
#[test]
fn a_model_needs_a_tie_to_the_code() {
    let (mut l, _, head) = lab();
    let (ada, repo) = (l.ada.clone(), l.repo.clone());
    let c = claim(&mut l, &ada, "Two workers never hold one ticket");
    let real = |f: &str| std::fs::read(format!("{}/../evidence/tests/real/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let output = String::from_utf8(real("tlc-pass.txt")).unwrap();
    let b =
        l.ran(&Ran { beside: vec![("tlc-pass.cfg", real("tlc-pass.cfg"))], ..Ran::new(head, Format::Tlc, &output) });
    let page = l.view(&ada, "pull:1");
    let check = page["other"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["id"].as_str().unwrap().starts_with(&b.id))
        .unwrap()["check"]
        .as_str()
        .unwrap()
        .to_owned();
    link(&mut l, &ada, &c, &check);
    assert_eq!(says(&mut l, &c), (false, "asserted".into(), false, false));
    assert_eq!(standing(&mut l, &c)["support"][0]["why_not"], "model_only");
    let input = json!({ "repo": repo, "claim": c, "check": check, "reading": "The model has one holder.", "model": true,
        "tied_by": ["JUnit/lease::follows_the_model"] });
    l.ask(&ada, "evidence.link", input).unwrap();
    assert!(!says(&mut l, &c).0);
    let xml = r#"<testsuite name="lease" tests="1"><testcase classname="lease" name="follows_the_model"/></testsuite>"#;
    l.ran(&Ran::new(head, Format::Junit, xml));
    let s = standing(&mut l, &c);
    assert_eq!((&s["standing"]["supported"], &s["support"][0]["tied"]), (&json!(true), &json!(true)), "{s}");
}

/// EV-3, EV-22: who can take a claim away, and who can only disagree.
#[test]
fn authors_cannot_remove_what_others_ask() {
    let (mut l, ..) = lab();
    let (boss, ada, ben, repo) = (l.boss.clone(), l.ada.clone(), l.ben.clone(), l.repo.clone());
    let c = claim(&mut l, &ben, "It also works for negative numbers");
    assert!(standing(&mut l, &c)["claim"]["from"]["reviewer"].is_object());
    let why = json!({ "repo": repo, "claim": c, "why": "There are no negative numbers here" });
    assert!(refused(l.ask(&ada, "evidence.withdraw_claim", why.clone())).contains("manage"));
    l.ask(&ada, "evidence.dispute_claim", why.clone()).unwrap();
    let s = standing(&mut l, &c);
    assert_eq!(s["state"]["disputed"]["by"]["member"], ada.member.as_str());
    assert!(l.view(&ben, "pull:1")["summary"].as_str().unwrap().contains("1 is disputed"));
    let ask = json!({ "repo": repo, "claim": c, "at_least": "tested", "why": "Try a few", "assignee": ada.member, "on": "pull:1" });
    l.ask(&ben, "evidence.ask", ask).unwrap();
    assert_eq!(standing(&mut l, &c)["state"]["wanted"]["at_least"], "tested");
    l.ask(&boss, "evidence.withdraw_claim", why).unwrap();
    assert!(l.view(&ben, "pull:1")["claims"].as_array().unwrap().is_empty());
}

/// G6, EV-9: evidence never counts as current because of a file that its command was given and that
/// was not compared.
#[test]
fn what_a_command_is_given_is_what_is_compared() {
    let parts = ["a", "b", "*", "**", "a*", "?", ".", ""];
    let names = ["a", "b", "ab", ".a"];
    let mut patterns: Vec<String> = parts.iter().map(|p| (*p).to_owned()).collect();
    let mut paths: Vec<String> = names.iter().map(|p| (*p).to_owned()).collect();
    for a in parts {
        for b in parts {
            patterns.extend([format!("{a}/{b}"), format!("{a}/{b}/a")]);
        }
    }
    for a in names {
        for b in names {
            paths.extend([format!("{a}/{b}"), format!("{a}/{b}/a")]);
        }
    }
    let mut both = 0;
    for p in &patterns {
        for path in &paths {
            let given = workflows::expr::fits(p, path);
            let compared = evidence::intake::is_input(std::slice::from_ref(p), path);
            assert!(!given || compared, "{p} gives {path}, which is not compared");
            both += u32::from(given);
        }
    }
    assert!(both > 100);
}

/// EV-3: a property of the repository is the same claim on every change, with one history, and the
/// author of a change cannot take it away. What the author claimed, the author can.
#[test]
fn a_claim_keeps_its_source_and_its_name_across_changes() {
    let (mut l, main, _) = lab();
    let (boss, ada, repo) = (l.boss.clone(), l.ada.clone(), l.repo.clone());
    let always = json!({ "repo": repo, "text": "A cap holds", "paths": ["src/**"] });
    let always = l.ask(&boss, "evidence.add_claim", always).unwrap()["id"].as_str().unwrap().to_owned();
    let own = claim(&mut l, &ada, "This cap is new");
    l.push(&ada, "pr-2", &[main], &[("README.md", "Shop\n"), ("src/other.rs", CODE)]);
    let ids = |l: &mut Lab, on: &str| -> Vec<(String, bool)> {
        let page = l.view(&ada, on);
        let all = page["claims"].as_array().unwrap().clone();
        let one = |c: &Value| (c["claim"]["id"].as_str().unwrap().to_owned(), c["state"]["disputed"].is_object());
        all.iter().map(one).collect()
    };
    let why = |c: &str| json!({ "repo": repo, "claim": c, "why": "It is not so" });
    assert!(refused(l.ask(&ada, "evidence.withdraw_claim", why(&always))).contains("manage"));
    l.ask(&ada, "evidence.dispute_claim", why(&always)).unwrap();
    // Disputed on both, and still asked for on both. The author's own is on one.
    let mut on_first = ids(&mut l, "pull:1");
    on_first.sort_by_key(|(id, _)| *id != always);
    assert_eq!(on_first, [(always.clone(), true), (own.clone(), false)]);
    assert_eq!(ids(&mut l, "pull:2"), [(always.clone(), true)]);
    l.ask(&ada, "evidence.withdraw_claim", why(&own)).unwrap();
    assert_eq!(ids(&mut l, "pull:1"), [(always.clone(), true)]);
    l.ask(&boss, "evidence.withdraw_claim", why(&always)).unwrap();
    assert!(ids(&mut l, "pull:1").is_empty() && ids(&mut l, "pull:2").is_empty());
    let h = l.ask(&ada, "evidence.claim_history", json!({ "repo": repo, "claim": always })).unwrap();
    let kinds: Vec<&str> =
        h["events"].as_array().unwrap().iter().map(|e| e["event"]["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["claim.withdrawn", "claim.disputed", "claim.standing_changed", "claim.added"]);
}

fn waits(l: &mut Lab, who: &Actor) -> Vec<Value> {
    while world::follow(&l.engine, sim::lab::REALM, l.now).unwrap() {}
    let all = l.ask(who, "inbox.list", json!({})).unwrap();
    let all = all["items"].as_array().unwrap().iter();
    all.filter(|i| i.to_string().contains("stronger evidence")).cloned().collect()
}

/// EV-22: whoever is asked is told, until the evidence is there or nobody asks for it any more.
#[test]
fn a_person_asked_for_evidence_is_told_until_it_is_there() {
    let (mut l, _, head) = lab();
    let (ada, ben, repo) = (l.ada.clone(), l.ben.clone(), l.repo.clone());
    let c = claim(&mut l, &ada, "A cap never lets more than 100 through");
    let ask = |level: &str| json!({ "repo": repo, "claim": c, "at_least": level, "why": "Prove it", "assignee": ada.member, "on": "pull:1" });
    let elsewhere = json!({ "repo": repo, "claim": c, "at_least": "tested", "why": "Prove it", "on": "pull:7" });
    refused(l.ask(&ben, "evidence.ask", elsewhere));
    l.ask(&ben, "evidence.ask", ask("checked_within_limits")).unwrap();
    let [item] = waits(&mut l, &ada).try_into().unwrap();
    assert_eq!(item["about"], "pull:1");
    assert!(waits(&mut l, &ben).is_empty());

    // Whoever asked can stop, and others cannot do it for them.
    let stop = json!({ "repo": repo, "claim": c });
    assert!(refused(l.ask(&ada, "evidence.stop_asking", stop.clone())).contains("manage"));
    l.ask(&ben, "evidence.stop_asking", stop.clone()).unwrap();
    assert!(waits(&mut l, &ada).is_empty());
    assert!(refused(l.ask(&ben, "evidence.stop_asking", stop)).contains("Nobody asks"));

    // Something weaker than what was asked for does not settle it.
    l.ask(&ben, "evidence.ask", ask("proved")).unwrap();
    link(&mut l, &ada, &c, CHECK);
    l.ran(&Ran::new(head, Format::Kani, PASS));
    assert_eq!(says(&mut l, &c).1, "checked_within_limits");
    assert_eq!(waits(&mut l, &ada).len(), 1);
    assert_eq!(standing(&mut l, &c)["state"]["wanted"]["at_least"], "proved");
    // Asked again for less, a check that failed does not settle it, and one that passes does.
    l.ask(&ben, "evidence.ask", ask("checked_within_limits")).unwrap();
    l.ran(&Ran { retry: true, ..Ran::new(head, Format::Kani, FAIL) });
    assert_eq!(waits(&mut l, &ada).len(), 1);
    let next =
        l.push(&ada, "pr-1", &[head], &[("README.md", "Shop 2\n"), ("src/cap.rs", CODE), ("src/proofs.rs", PROOF)]);
    assert_eq!(waits(&mut l, &ada).len(), 1);
    l.ran(&Ran::new(next, Format::Kani, PASS));
    assert!(waits(&mut l, &ada).is_empty());
    assert!(standing(&mut l, &c)["state"]["wanted"].is_null());
}

/// EV-22, FAC-6: an agent that is asked starts to work, for whoever asked, and the claim says so.
#[test]
fn an_agent_asked_for_evidence_starts_to_work() {
    let (mut l, ..) = lab();
    let (boss, ben, repo) = (l.boss.clone(), l.ben.clone(), l.repo.clone());
    l.engine = engine(&l.store, &l.files)
        .with(workflows::vault::Vault::new(vec![[7; 32]]).unwrap())
        .with(agents::talk::Minds::new(Arc::new(sim::script::Script::default())));
    let c = claim(&mut l, &ben, "A cap never lets more than 100 through");
    let text =
        format!("name = 'Prover'\ninstructions = 'Help.'\ntools = ['evidence.*']\nmay = {{ write = ['repo:{repo}'] }}");
    let agent = l.ask(&boss, "agents.save", json!({ "text": text })).unwrap()["agent"]["id"].clone();
    let ask = json!({ "repo": repo, "claim": c, "at_least": "tested", "why": "Try the edges", "assignee": agent, "on": "pull:1" });
    // Commenting is enough to ask a person, but work costs money.
    let eve = l.member("Eve", "person", "read");
    assert!(refused(l.ask(&eve, "evidence.ask", ask.clone())).contains("write access"));

    // It cannot work without a model, and the claim says so.
    l.ask(&ben, "evidence.ask", ask.clone()).unwrap();
    l.ring();
    let wanted = |l: &mut Lab| standing(l, &c)["state"]["wanted"].clone();
    let w = wanted(&mut l);
    assert!(w["run"].is_string() || w["not_started"].is_string(), "{w}");

    let model = json!({ "name": "big", "context": 100_000, "output": 4000, "costs": { "input": 1, "output": 5 } });
    let input = json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model] });
    l.ask(&boss, "providers.connect", input).unwrap();
    l.ask(&ben, "evidence.ask", ask).unwrap();
    l.ring();
    let w = wanted(&mut l);
    let run = l.ask(&ben, "runs.get", json!({ "run": w["run"] })).unwrap();
    let told = run.to_string();
    assert!(told.contains("Try the edges") && told.contains("branch, pr-1"), "{told}");
    assert!(told.contains("tested or stronger") && told.contains(ben.member.as_str()), "{told}");
    // An alarm that rings twice does not start it twice.
    l.ring();
    assert_eq!(wanted(&mut l)["run"], w["run"]);
}

/// ACC-5, ACC-11: what a program does for someone, or a run, says so.
#[test]
fn evidence_names_the_program_or_run_behind_it() {
    let (mut l, _, head) = lab();
    let (ada, ben) = (l.ada.clone(), l.ben.clone());
    let program = Actor { client: Some("an editor".into()), ..ada.clone() };
    let c = claim(&mut l, &program, "A cap holds");
    link(&mut l, &program, &c, CHECK);
    l.ran(&Ran::new(head, Format::Kani, PASS));
    accept(&mut l, &ben, &c, CHECK).unwrap();
    let s = standing(&mut l, &c);
    assert_eq!(s["support"][0]["result"]["by"]["run"], "run1");
    let by = json!({ "member": ada.member, "client": "an editor" });
    assert_eq!((&s["claim"]["by"], &s["support"][0]["link"]["by"]), (&by, &by), "{s}");
    assert_eq!(s["support"][0]["link"]["accepted"]["by"], json!({ "member": ben.member }));
}

/// EV-4: a review counts as a review, and not for whoever made the change.
#[test]
fn reviews_by_the_author_do_not_support() {
    let (mut l, ..) = lab();
    let (ada, ben) = (l.ada.clone(), l.ben.clone());
    let c = claim(&mut l, &ada, "The names are clear");
    let say = |holds: bool| json!({ "on": "pull:1", "claim": c, "holds": holds, "why": "Read all of it" });
    l.ask(&ada, "evidence.review_claim", say(true)).unwrap();
    assert!(!says(&mut l, &c).0);
    l.ask(&ben, "evidence.review_claim", say(true)).unwrap();
    assert_eq!(says(&mut l, &c), (true, "reviewed".into(), true, false));
    l.ask(&ben, "evidence.review_claim", say(false)).unwrap();
    assert!(says(&mut l, &c).3);
}

/// EV-10, EV-21, EV-26: what stands in the way of a merge.
#[test]
fn a_branch_can_demand_evidence() {
    let (mut l, _, head) = lab();
    let (boss, ada, ben, repo) = (l.boss.clone(), l.ada.clone(), l.ben.clone(), l.repo.clone());
    let rule = json!({ "repo": repo, "rule": { "pattern": "main",
        "evidence": [{ "paths": ["src/**"], "at_least": "checked_within_limits" }] }, "reason": "We agreed on it." });
    l.ask(&boss, "code.set_rule", rule).unwrap();
    let lacks = |l: &mut Lab, unattended: bool| -> Vec<(bool, String)> {
        let v = l.system(move |tx| {
            let c = evidence::claims::change(tx, "pull:1")?;
            let all = evidence::policy::lacks(tx, &c, unattended, vec![])?.missing;
            Ok(json!(all.into_iter().map(|m| (m.needs_person, m.text)).collect::<Vec<_>>()))
        });
        serde_json::from_value(v.unwrap()).unwrap()
    };
    // The author sees it from the start.
    assert_eq!(l.view(&ada, "pull:1")["asked"][0]["met"], false);
    assert!(lacks(&mut l, false)[0].1.contains("evidence.add_claim"));
    let needed = l.ask(&ada, "pulls.get", json!({ "pull": 1 })).unwrap()["needed"].clone();
    assert_eq!((&needed[0]["what"], &needed[0]["resolve"]["op"]), (&json!("evidence"), &json!("evidence.view")));
    l.ask(&ada, "pulls.merge", json!({ "pull": 1, "head": head })).unwrap_err();
    let c = claim(&mut l, &ada, "A cap holds");
    link(&mut l, &ada, &c, CHECK);
    let ran = l.ran(&Ran::new(head, Format::Kani, PASS));
    assert!(lacks(&mut l, false).is_empty());
    // Without anyone watching, an unreviewed match is not enough.
    assert!(lacks(&mut l, true)[0].1.contains("nobody except its authors"));
    accept(&mut l, &ben, &c, CHECK).unwrap();
    assert!(lacks(&mut l, true).is_empty());

    let landed = l.ask(&ada, "pulls.merge", json!({ "pull": 1, "head": head })).unwrap();
    assert_eq!(landed["pull"]["state"], "merged");
    let met = landed["pull"]["landed"]["met"].to_string();
    assert!(met.contains(&format!("{}.0", ran.id)), "it says for good what it relied on: {met}");

    // A proof that goes away has to be accepted by a person who did not take it out.
    let base = l.tip("main").unwrap();
    let gone = l.push(&ada, "pr-2", &[base], &[("README.md", "Shop\n"), ("src/cap.rs", CODE)]);
    l.ran(&Ran::new(gone, Format::Kani, PASS));
    let page = l.view(&ben, "pull:2");
    let w = page["warnings"][0].clone();
    assert_eq!((&w["kind"], &w["about"]), (&json!("test_removed"), &json!("a_cap_holds")), "{page}");
    let say = json!({ "on": "pull:2", "warning": w["id"], "why": "The proof covers it" });
    // A list says so before anyone opens it, and leaves out what is not there.
    let mut brief = || {
        let all =
            l.ask(&ben, "evidence.brief", json!({ "on": ["pull:1", "pull:2", "pull:99"] })).unwrap()["items"].clone();
        assert_eq!(all.as_array().unwrap().len(), 2, "{all}");
        [&all[0], &all[1]].map(|b| ["claims", "supported", "failing", "weakened"].map(|k| b[k].as_u64().unwrap()))
    };
    assert_eq!(brief(), [[1, 1, 0, 0], [0, 0, 0, 1]]);
    assert!(refused(l.ask(&ada, "evidence.accept_warning", say.clone())).contains("did not work on"));
    let robot = l.member("Robot", "agent", "write");
    assert!(l.ask(&robot, "evidence.accept_warning", say.clone()).is_err());
    l.ask(&ben, "evidence.accept_warning", say).unwrap();
    let after = l.ask(&ben, "evidence.brief", json!({ "on": ["pull:2"] })).unwrap()["items"][0].clone();
    assert_eq!((&after["weakened"], &after["on"]), (&json!(0), &json!("pull:2")));
    assert_eq!(l.view(&ben, "pull:2")["warnings"][0]["accepted"]["by"]["member"], ben.member.as_str());
}

/// FAC-25 and EV-26: a policy for merging without a person can ask for more evidence than the branch
/// does, and then nothing merges by itself before that is there and someone independent accepted it.
#[test]
fn a_policy_for_merging_without_a_person_waits_for_its_evidence() {
    let (mut l, _, head) = lab();
    let (boss, ada, ben, repo) = (l.boss.clone(), l.ada.clone(), l.ben.clone(), l.repo.clone());
    let policy = json!({ "pattern": "main", "mode": "on", "risk": "high", "evidence": [{ "at_least": "checked_within_limits" }] });
    l.ask(
        &boss,
        "pulls.set_unattended",
        json!({ "repo": repo, "policy": policy, "reason": "Small ones need nobody." }),
    )
    .unwrap();
    let now = |l: &mut Lab| {
        l.now += 1;
        while ["pulls.take_in", "pulls.look"].iter().any(|t| l.engine.ring(sim::lab::REALM, t, l.now).unwrap()) {}
        // Once it is merged, no policy has anything to say about it.
        let why = l.ask(&ada, "pulls.why_unattended", json!({ "pull": 1 })).unwrap()["policies"][0]["why_not"].clone();
        let what =
            why.as_array().into_iter().flatten().map(|w| w["what"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
        (l.ask(&ada, "pulls.get", json!({ "pull": 1 })).unwrap()["pull"]["state"].as_str().unwrap().to_owned(), what)
    };
    assert_eq!(now(&mut l), ("open".into(), vec!["evidence".into()]));
    let c = claim(&mut l, &ada, "A cap holds");
    link(&mut l, &ada, &c, CHECK);
    l.ran(&Ran::new(head, Format::Kani, PASS));
    // It passes, but nobody has said that it shows what the claim says.
    assert_eq!(now(&mut l), ("open".into(), vec!["evidence".into()]));
    accept(&mut l, &ben, &c, CHECK).unwrap();
    assert_eq!(now(&mut l), ("merged".into(), vec![]));
}

/// EV-21: a rule can be for some kinds of change, and it is the branch a change goes into that asks.
#[test]
fn a_branch_can_demand_evidence_of_some_changes_only() {
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let (boss, ada, repo) = (l.boss.clone(), l.ada.clone(), l.repo.clone());
    let before = [("README.md", "Shop\n"), (".forge/critical", "src/cap.rs -- Customers pay by it\n")];
    let main = l.push(&boss, "main", &[], &before);
    l.push(&boss, "release/1", &[main], &[before[0], before[1], ("VERSION", "1\n")]);
    let ask = |l: &mut Lab, branch: &str, kind: &str| {
        let rule = json!({ "pattern": branch, "evidence": [{ "kinds": [kind], "at_least": "tested" }] });
        l.ask(&boss, "code.set_rule", json!({ "repo": repo, "rule": rule, "reason": "We agreed on it." })).unwrap();
    };
    ask(&mut l, "main", "stored_data");
    ask(&mut l, "main", "critical_code");
    ask(&mut l, "release/*", "dependencies");
    let asked = |l: &mut Lab, on: &str| -> Vec<Value> {
        l.view(&ada, on)["asked"].as_array().unwrap().iter().map(|a| a["kinds"][0].clone()).collect()
    };
    l.push(&ada, "pr-1", &[main], &[before[0], before[1], ("src/cap.rs", CODE)]);
    assert_eq!(asked(&mut l, "pull:1"), ["critical_code"]);
    let table = ("migrations/1.sql", "DROP TABLE receipts;\n");
    l.push(&ada, "pr-2", &[main], &[before[0], before[1], table]);
    assert_eq!(asked(&mut l, "pull:2"), ["stored_data"]);
    let needed = l.ask(&ada, "pulls.get", json!({ "pull": 2 })).unwrap()["needed"].clone();
    assert_eq!(needed[0]["what"], "evidence", "{needed}");
    l.push(&ada, "pr-3", &[main], &[("README.md", "A shop\n"), before[1]]);
    assert!(asked(&mut l, "pull:3").is_empty());
    l.push(&ada, "add", &[main], &[before[0], before[1], table, ("package.json", PACKAGE)]);
    let into = json!({ "repo": repo, "branch": "add", "into": "release/1", "title": "Add", "description": "Why." });
    l.ask(&ada, "pulls.create", into).unwrap();
    assert_eq!(asked(&mut l, "pull:4"), ["dependencies"]);
}
const PACKAGE: &str = r#"{ "dependencies": { "left-pad": "1.0.0" } }"#;

/// EV-3, EV-22, EV-26: what a ticket asks for is a claim of the pull request that closes it, and the
/// ticket learns whether evidence supports it.
#[test]
fn a_ticket_hears_what_supports_its_criteria() {
    let (mut l, _, head) = lab();
    let (boss, ada, ben) = (l.boss.clone(), l.ada.clone(), l.ben.clone());
    let set = json!({ "team": "core", "title": "Cap it", "criteria": ["Never more than 100"] });
    let t = l.ask(&boss, "tickets.create", set).unwrap();
    let (id, criterion) = (t["id"].as_str().unwrap().to_owned(), t["criteria"][0]["id"].clone());
    l.ask(&ada, "pulls.edit", json!({ "pull": 1, "closes": [id] })).unwrap();
    let c = l.view(&ada, "pull:1")["claims"][0]["claim"].clone();
    assert_eq!((&c["text"], &c["from"]["ticket"]["criterion"]), (&json!("Never more than 100"), &criterion), "{c}");
    let c = c["id"].as_str().unwrap().to_owned();
    let withdraw = json!({ "repo": l.repo.clone(), "claim": c, "why": "Too hard" });
    assert!(l.ask(&ada, "evidence.withdraw_claim", withdraw).is_err());
    let state = |l: &mut Lab| {
        let t = l.ask(&boss, "tickets.get", json!({ "ticket": id })).unwrap()["ticket"]["criteria"][0].clone();
        (t["supported"] == true, t["accepted"] == true)
    };
    link(&mut l, &ada, &c, CHECK);
    assert_eq!(state(&mut l), (false, false));
    l.ran(&Ran::new(head, Format::Kani, PASS));
    assert_eq!(state(&mut l), (true, false));
    accept(&mut l, &ben, &c, CHECK).unwrap();
    assert_eq!(state(&mut l), (true, true));
    // The ticket shows the same as the pull request.
    let about = l.ask(&boss, "evidence.about", json!({ "of": format!("ticket:{id}") })).unwrap();
    assert_eq!(
        (&about["changes"][0]["on"], &about["changes"][0]["claims"][0]),
        (&json!("pull:1"), &l.view(&boss, "pull:1")["claims"][0])
    );
    // New commits, and it has to be shown again.
    l.push(&ada, "pr-1", &[head], &[("README.md", "Shop\n"), ("src/cap.rs", "// new\n"), ("src/proofs.rs", PROOF)]);
    assert_eq!(state(&mut l), (false, false));
}

/// TKT-3, PLAN-10, LIFE-3: a merge does not finish work that nobody has shown to work.
#[test]
fn a_ticket_is_done_only_once_its_evidence_is_accepted() {
    let (mut l, _, head) = lab();
    let (boss, ada, ben) = (l.boss.clone(), l.ada.clone(), l.ben.clone());
    let set = json!({ "team": "core", "title": "Cap it", "criteria": ["Never more than 100"], "proof": "accepted" });
    let t = l.ask(&boss, "tickets.create", set).unwrap();
    let id = t["id"].as_str().unwrap().to_owned();
    l.ask(&ada, "pulls.edit", json!({ "pull": 1, "closes": [id] })).unwrap();
    let c = l.view(&ada, "pull:1")["claims"][0]["claim"]["id"].as_str().unwrap().to_owned();
    link(&mut l, &ada, &c, CHECK);
    l.ask(&boss, "pulls.merge", json!({ "pull": 1, "head": head })).unwrap();
    let now = |l: &mut Lab| {
        let t = l.ask(&boss, "tickets.get", json!({ "ticket": id })).unwrap();
        (t["ticket"]["category"].as_str().unwrap().to_owned(), t["ticket"]["criteria"][0].clone())
    };
    // Everything merged, and it still is not done.
    assert_ne!(now(&mut l).0, "done");
    l.ran(&Ran::new(head, Format::Kani, PASS));
    let (at, criterion) = now(&mut l);
    assert_ne!(at, "done");
    assert_eq!((&criterion["supported"], &criterion["accepted"]), (&json!(true), &json!(false)));
    accept(&mut l, &ben, &c, CHECK).unwrap();
    assert_eq!(now(&mut l).0, "done");
    // Taken back, the work is wanted again, and what showed it no longer counts.
    let back =
        l.ask(&boss, "pulls.revert", json!({ "pull": 1, "reason": "It broke the till." })).unwrap()["pull"].clone();
    assert_eq!(now(&mut l).0, "done");
    l.ask(&boss, "pulls.merge", json!({ "pull": back["id"], "head": back["head"] })).unwrap();
    let (at, criterion) = now(&mut l);
    assert_eq!((at.as_str(), &criterion["supported"]), ("not_started", &json!(false)));
}

/// TKT-3, PLAN-10: one pull request that shows it is enough, and only while it is for the ticket.
#[test]
fn a_criterion_counts_while_one_of_its_pull_requests_shows_it() {
    let (mut l, main, head) = lab();
    let (boss, ada) = (l.boss.clone(), l.ada.clone());
    let set = json!({ "team": "core", "title": "Cap it", "criteria": ["Never more than 100"], "proof": "supported" });
    let id = l.ask(&boss, "tickets.create", set).unwrap()["id"].as_str().unwrap().to_owned();
    let other = l.push(&ada, "pr-2", &[main], &[("README.md", "A shop\n")]);
    let now = |l: &mut Lab| {
        let t = l.ask(&boss, "tickets.get", json!({ "ticket": id })).unwrap()["ticket"].clone();
        (t["category"] == "done", t["criteria"][0]["supported"] == true)
    };
    l.ask(&ada, "pulls.edit", json!({ "pull": 1, "closes": [id] })).unwrap();
    let c = l.view(&ada, "pull:1")["claims"][0]["claim"]["id"].as_str().unwrap().to_owned();
    link(&mut l, &ada, &c, CHECK);
    l.ran(&Ran::new(head, Format::Kani, PASS));
    assert_eq!(now(&mut l), (false, true));
    // The second one shows nothing, and takes nothing away.
    l.ask(&ada, "pulls.edit", json!({ "pull": 2, "closes": [id] })).unwrap();
    assert_eq!(now(&mut l), (false, true));
    // Taken off the first, nothing shows it any more. So it is when the first is closed.
    l.ask(&ada, "pulls.edit", json!({ "pull": 1, "closes": [] })).unwrap();
    assert_eq!(now(&mut l), (false, false));
    l.ask(&ada, "pulls.edit", json!({ "pull": 1, "closes": [id] })).unwrap();
    assert_eq!(now(&mut l), (false, true));
    l.ask(&ada, "pulls.close", json!({ "pull": 1 })).unwrap();
    assert_eq!(now(&mut l), (false, false));
    l.ask(&ada, "pulls.reopen", json!({ "pull": 1 })).unwrap();
    // Both have to merge, whichever of them shows it.
    l.ask(&boss, "pulls.merge", json!({ "pull": 1, "head": head })).unwrap();
    assert_eq!(now(&mut l), (false, true));
    l.ask(&boss, "pulls.merge", json!({ "pull": 2, "head": other })).unwrap();
    assert_eq!(now(&mut l), (true, true));
    // Opened again, it has to be shown again.
    l.ask(&boss, "tickets.reopen", json!({ "ticket": id })).unwrap();
    assert_eq!(now(&mut l), (false, false));
    l.ran(&Ran::new(head, Format::Kani, PASS));
    assert_eq!(now(&mut l), (false, false));
}

/// EV-9, MQ-1: checks run on what a merge would give, and what they say counts for the change.
#[test]
fn evidence_about_the_merged_files_counts_until_the_branch_moves() {
    let (mut l, main, _) = lab();
    let (boss, ada) = (l.boss.clone(), l.ada.clone());
    let c = claim(&mut l, &ada, "A cap holds");
    link(&mut l, &ada, &c, CHECK);
    let moved = l.push(&boss, "main", &[main], &[("README.md", "Shop\n"), ("more", "1")]);
    let tried = l.ask(&ada, "pulls.try_merge", json!({ "pull": 1 })).unwrap()["pull"]["trial"].clone();
    let tried: Oid = tried["commit"].as_str().unwrap().parse().unwrap();
    l.ran(&Ran::new(tried, Format::Kani, PASS));
    assert!(says(&mut l, &c).0);
    let r = standing(&mut l, &c)["support"][0]["result"].clone();
    assert_eq!((&r["current"], &r["together"]), (&json!(true), &json!(true)));
    l.push(&boss, "main", &[moved], &[("README.md", "Shop\n"), ("more", "2")]);
    assert!(!says(&mut l, &c).0);
}

/// EV-23: a repository's claims on its main branch over time.
#[test]
fn the_catalog_shows_what_weakened_or_stopped() {
    let (mut l, main, _) = lab();
    let (boss, repo) = (l.boss.clone(), l.repo.clone());
    let files = [("README.md", "Shop\n"), ("src/cap.rs", CODE), ("src/proofs.rs", PROOF)];
    let one = l.push(&boss, "main", &[main], &files);
    let c =
        l.ask(&boss, "evidence.add_claim", json!({ "repo": repo, "text": "A cap holds", "paths": ["src"] })).unwrap();
    let c = c["id"].as_str().unwrap().to_owned();
    link(&mut l, &boss, &c, CHECK);
    l.ran(&Ran::new(one, Format::Kani, PASS));
    let catalog = |l: &mut Lab| {
        let ben = l.ben.clone();
        l.catalog(&ben)["properties"][0].clone()
    };
    let now = catalog(&mut l);
    assert_eq!(
        (&now["standing"]["supported"], &now["weaker"], &now["stopped"]),
        (&json!(true), &json!(false), &json!(false))
    );
    let files = [("README.md", "Shop\n"), ("src/cap.rs", CODE)];
    let head = l.push(&boss, "pr-2", &[one], &files);
    l.ask(&boss, "pulls.merge", json!({ "pull": 2, "head": head })).unwrap();
    let now = catalog(&mut l);
    assert_eq!(
        (&now["standing"]["supported"], &now["weaker"], &now["stopped"]),
        (&json!(false), &json!(true), &json!(true))
    );
    let h = l.ask(&boss, "evidence.claim_history", json!({ "repo": repo, "claim": c })).unwrap();
    let kinds: Vec<&str> =
        h["events"].as_array().unwrap().iter().map(|e| e["event"]["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds[0], "claim.standing_changed", "{kinds:?}");
    assert_eq!(h["points"][0]["standing"]["supported"], false);
    assert_eq!((&h["points"][0]["pull"], &h["points"][1]["pull"]), (&json!("pull:2"), &json!(null)));
    // Only changes to what it is about have to answer to it.
    let ada = l.ada.clone();
    l.push(&ada, "pr-3", &[one], &[("README.md", "Words\n"), ("src/cap.rs", CODE), ("src/proofs.rs", PROOF)]);
    let texts = l.view(&ada, "pull:3")["claims"].as_array().unwrap().len();
    l.push(&ada, "pr-4", &[one], &[("README.md", "Shop\n"), ("src/cap.rs", "// new\n"), ("src/proofs.rs", PROOF)]);
    assert_eq!((texts, l.view(&ada, "pull:4")["claims"].as_array().unwrap().len()), (0, 1));
}

/// EV-23: the first page of evidence names what needs a look, and only to those who may read it.
#[test]
fn the_overview_names_what_needs_a_look() {
    let (mut l, main, _) = lab();
    let (boss, ada, repo) = (l.boss.clone(), l.ada.clone(), l.repo.clone());
    let files = [("README.md", "Shop\n"), ("src/cap.rs", CODE), ("src/proofs.rs", PROOF)];
    let one = l.push(&boss, "main", &[main], &files);
    let add = |l: &mut Lab, text: &str| {
        let input = json!({ "repo": repo, "text": text, "paths": ["src"] });
        l.ask(&boss, "evidence.add_claim", input).unwrap()["id"].as_str().unwrap().to_owned()
    };
    let (holds, bare) = (add(&mut l, "A cap holds"), add(&mut l, "A cap is quick"));
    link(&mut l, &ada, &holds, CHECK);
    l.ran(&Ran::new(one, Format::Kani, PASS));
    let first = |l: &mut Lab, who: &Actor| {
        l.catalog(&ada);
        l.ask(who, "evidence.overview", json!({})).unwrap()["items"][0].clone()
    };
    // Saying something that nothing supports yet is no reason to look.
    let now = first(&mut l, &ada);
    assert_eq!((&now["properties"], &now["supported"], &now["to_look_at"]), (&json!(2), &json!(1), &json!(0)), "{now}");
    assert_eq!(now["pulls"], json!([]));

    // A pull request that takes the proof away is named with what is wrong with it.
    let gone = [("README.md", "Shop\n"), ("src/cap.rs", CODE)];
    let head = l.push(&ada, "pr-2", &[one], &gone);
    let now = first(&mut l, &ada);
    assert_eq!((&now["pulls_to_look_at"], &now["pulls"][0]["on"]), (&json!(1), &json!("pull:2")), "{now}");
    assert_eq!(now["pulls"][0]["title"], "A change");
    assert!(now["pulls"][0]["position"]["weakened"].as_u64().unwrap() > 0, "{now}");

    // Once it is merged, the property is what needs a look, and not the pull request.
    l.ask(&boss, "pulls.merge", json!({ "pull": 2, "head": head })).unwrap();
    let now = first(&mut l, &ada);
    assert_eq!((&now["pulls_to_look_at"], &now["to_look_at"]), (&json!(0), &json!(1)), "{now}");
    assert_eq!((&now["merged"], &now["silent"]), (&json!(1), &json!(0)), "{now}");
    let named = &now["look_at"][0];
    assert_eq!((&named["claim"], &named["weaker"], &named["stopped"]), (&json!(holds), &json!(true), &json!(true)));

    // What nobody counts any more is not in the way, and a bare claim never was.
    let withdraw = json!({ "repo": repo, "claim": holds, "why": "We cap elsewhere." });
    l.ask(&boss, "evidence.withdraw_claim", withdraw).unwrap();
    let now = first(&mut l, &ada);
    assert_eq!((&now["properties"], &now["to_look_at"]), (&json!(1), &json!(0)), "{now} {bare}");

    // A change that merged and says nothing about what should hold is counted.
    let head = l.push(&ada, "pr-3", &[head], &[("README.md", "Words\n"), ("src/cap.rs", CODE)]);
    l.ask(&boss, "pulls.merge", json!({ "pull": 3, "head": head })).unwrap();
    let now = first(&mut l, &ada);
    assert_eq!((&now["merged"], &now["silent"]), (&json!(2), &json!(1)), "{now}");
}

/// EV-25: what justified a merge stays, and the rest goes when its time is over.
#[test]
fn evidence_behind_a_merge_is_kept() {
    let (mut l, _, head) = lab();
    let (boss, ada, repo) = (l.boss.clone(), l.ada.clone(), l.repo.clone());
    let c = claim(&mut l, &ada, "A cap holds");
    link(&mut l, &ada, &c, CHECK);
    let old = l
        .ran(&Ran { step: "early", ..Ran::new(head, Format::GoBench, "goos: linux\nBenchmarkX-2 10 5 ns/op\nPASS\n") });
    let used = l.ran(&Ran::new(head, Format::Kani, PASS));
    l.ask(&ada, "pulls.merge", json!({ "pull": 1, "head": head })).unwrap();
    l.ask(
        &boss,
        "evidence.set_policy",
        json!({ "repo": repo, "settings": { "keep_days": 30 }, "reason": "We agreed on it." }),
    )
    .unwrap();
    let day = 86_400_000;
    let ring = |l: &mut Lab, days: u64| {
        l.now += days * day;
        while l.engine.ring(sim::lab::REALM, evidence::intake::EXPIRE, l.now).unwrap() {}
    };
    ring(&mut l, 20);
    let has = |l: &mut Lab, b: &evidence::model::Batch| {
        l.ask(&ada, "evidence.get", json!({ "evidence": format!("{}.0", b.id) })).is_ok()
    };
    assert!(has(&mut l, &old) && has(&mut l, &used));
    ring(&mut l, 15);
    assert!(!has(&mut l, &old) && has(&mut l, &used));
}

/// EV-24: a deployment, a preview and a release show how the claims of what is in them stand, and
/// what the runs behind them said.
#[test]
fn what_was_made_from_changes_shows_their_evidence() {
    let (mut l, _, head) = lab();
    let (boss, ada, repo) = (l.boss.clone(), l.ada.clone(), l.repo.clone());
    let c = claim(&mut l, &ada, "A cap holds");
    link(&mut l, &ada, &c, CHECK);
    l.ran(&Ran::new(head, Format::Kani, PASS));
    let place = json!(format!("repo:{repo}"));
    let by = json!({ "member": ada.member });
    let door = json!({
        "id": "door1", "place": place, "kind": "preview", "state": "closed", "name": "Shop", "note": "", "from": "run1",
        "at": 0, "item": 0, "step": "s", "workflow": "w", "version": 1, "about": "pull:1", "run": "run2", "port": 80,
        "opened_by": ada.member, "created_at": 1, "created_seq": 1, "started_seq": 1, "minutes": 60,
    });
    l.system(move |tx| {
        tx.put(&serde_json::from_value::<workflows::doors::Door>(door.clone())?)?;
        Ok(Value::Null)
    })
    .unwrap();
    let about = |l: &mut Lab, who: &Actor, of: &str| l.ask(who, "evidence.about", json!({ "of": of }));
    let shows =
        |a: &Value| (a["changes"][0]["on"].clone(), a["changes"][0]["claims"][0]["standing"]["strength"].clone());
    let expected = (json!("pull:1"), json!("checked_within_limits"));
    let preview = about(&mut l, &ada, "preview:door1").unwrap();
    assert_eq!(shows(&preview), expected, "{preview}");
    assert_eq!(preview["reports"][0]["tool"], "Kani");

    let merged = l.ask(&ada, "pulls.merge", json!({ "pull": 1, "head": head })).unwrap();
    let commit = l.ask(&ada, "code.branches", json!({ "repo": repo })).unwrap();
    let commit = commit["items"].as_array().unwrap().iter().find(|b| b["name"] == "main").unwrap()["commit"].clone();
    let commit = commit.as_str().map_or(commit["id"].clone(), |c| json!(c));
    assert!(commit.is_string(), "{merged} {commit}");
    let deployment = json!({
        "id": "dep1", "place": place, "target": "shop", "state": "live", "run": "run1", "at": 0, "step": "s",
        "workflow": "w", "version": 1, "name": "Shop", "contents": { "repo": repo, "commit": commit }, "asked_by": by,
        "parts": [100], "done": 1, "next": "part", "urgent": false, "created_at": 1, "created_seq": 1, "given": null,
    });
    l.system(move |tx| {
        tx.put(&serde_json::from_value::<workflows::deploy::Deployment>(deployment.clone())?)?;
        Ok(Value::Null)
    })
    .unwrap();
    let deployed = about(&mut l, &ada, "deployment:dep1").unwrap();
    assert_eq!(shows(&deployed), expected, "{deployed}");
    assert_eq!((&deployed["reports"][0]["tool"], &deployed["changes_not_shown"]), (&json!("Kani"), &json!(0)));
    let new = json!({ "repo": repo, "tag": "v1", "at": "main", "title": "One", "notes": "First." });
    let r = l.ask(&boss, "code.create_release", new).unwrap();
    let released = about(&mut l, &ada, &format!("release:{repo}/{}", r["id"].as_str().unwrap())).unwrap();
    assert_eq!(shows(&released), expected, "{released}");

    // Someone who may not read the code learns nothing from it.
    let private = json!({ "repo": repo, "visibility": "private", "confirm": "shop" });
    l.ask(&boss, "code.set_visibility", private).unwrap();
    let who = l.ask(&boss, "access.add_member", json!({ "name": "Cal", "kind": "agent" })).unwrap();
    let cal = Actor::member(who["id"].as_str().unwrap(), "api");
    for of in ["preview:door1", "deployment:dep1"] {
        assert!(about(&mut l, &cal, of).is_err(), "{of}");
    }
    assert!(refused(about(&mut l, &ada, "message:x")).contains("with its kind"));
}

/// EV-2, EV-3: someone who may not see where the claims come from is told that there are some, and never
/// that there are none.
#[test]
fn claims_that_a_reader_may_not_see_are_counted_in_words() {
    let (mut l, _, _) = lab();
    let (boss, ada, ben) = (l.boss.clone(), l.ada.clone(), l.ben.clone());
    l.ask(&boss, "access.create_team", json!({ "handle": "vault", "name": "Vault" })).unwrap();
    l.ask(&boss, "access.change_team", json!({ "team": "vault", "visibility": "private" })).unwrap();
    let set = json!({ "team": "vault", "title": "Cap it", "criteria": ["Never more than 100"] });
    let id = l.ask(&boss, "tickets.create", set).unwrap()["id"].clone();
    l.ask(&boss, "pulls.edit", json!({ "pull": 1, "closes": [id] })).unwrap();
    let said = |l: &mut Lab, who: &Actor| {
        let page = l.view(who, "pull:1");
        assert!(who == &boss || !page.to_string().contains("Never more"), "{page}");
        (page["summary"].as_str().unwrap().to_owned(), page["claims_not_shown"].clone())
    };
    let (all, none) = said(&mut l, &boss);
    assert!(!all.contains("cannot see") && none == json!(0), "{all}");
    let (only, one) = said(&mut l, &ben);
    assert!(only.starts_with("1 claim comes from a ticket that you cannot see") && one == json!(1), "{only}");
    claim(&mut l, &ada, "It is quick");
    let (both, _) = said(&mut l, &ben);
    assert!(both.starts_with("The claim is not supported") && both.contains("1 claim comes from a ticket"), "{both}");
}

/// EV-12: what is complex depends on the other code in the repository, and is measured by itself.
#[test]
fn what_is_complex_depends_on_the_repository() {
    let picks = |usual: usize| {
        let mut l = Lab::new(Arc::new(MemStore::default()));
        let (boss, ada) = (l.boss.clone(), l.ada.clone());
        let body = |name: &str, n: usize| {
            format!("fn {name}(x: u8) -> u8 {{\n{}    x\n}}\n", "    if x > 1 { return 2; }\n".repeat(n))
        };
        let old: String = (0..20).map(|i| body(&format!("f{i}"), usual)).collect();
        let main = l.push(&boss, "main", &[], &[("src/old.rs", &old)]);
        l.push(&ada, "pr-1", &[main], &[("src/old.rs", &old), ("src/new.rs", &body("pick", 8))]);
        l.view(&ada, "pull:1")["critical"]["shown"].clone()
    };
    assert_eq!(picks(1)[0]["reasons"], json!([{ "complex": 8 }]));
    assert_eq!(picks(9), json!([]));
}

/// EV-18: what stands in the way of taking a change back, before it lands and after.
#[test]
fn what_stands_in_the_way_of_taking_it_back_follows_what_comes_later() {
    let (mut l, main, head) = lab();
    let (boss, ada) = (l.boss.clone(), l.ada.clone());
    let later = |l: &mut Lab| {
        let impact = l.view(&ada, "pull:1")["impact"].clone();
        // The one word that programs read before. It never calls anything safe.
        assert_eq!(impact["revert"], "care");
        let all = impact["obstacles"].clone();
        assert_eq!((&all[0]["found"], &all[1]["found"]), (&json!("not_found"), &json!("not_found")), "{all}");
        (all[2]["found"].clone(), all[2]["because"].clone(), all[2]["places"].clone(), all[2]["changes"].clone())
    };
    assert_eq!(later(&mut l), (json!("not_found"), json!("not_merged"), json!([]), json!([])));
    // Another pull request goes into its branch.
    l.push(&ada, "on-top", &[head], &[("README.md", "Shop\n"), ("src/cap.rs", CODE), ("x.md", "x\n")]);
    let repo = l.repo.clone();
    let into = json!({ "repo": repo, "branch": "on-top", "into": "pr-1", "title": "Top", "description": "Why." });
    let top = l.ask(&ada, "pulls.create", into).unwrap()["pull"]["id"].clone();
    assert_eq!(later(&mut l), (json!("found"), json!("stacked"), json!([]), json!([format!("pull:{top}")])));
    l.ask(&ada, "pulls.close", json!({ "pull": top })).unwrap();

    l.ask(&boss, "pulls.merge", json!({ "pull": 1, "head": head })).unwrap();
    assert_eq!(later(&mut l).1, "nothing_later");
    let tip = l.tip("main").unwrap();
    // One that is still open was begun with it, and another was not.
    let changed = format!("{CODE}// More.\n");
    let mut begun = vec![];
    for (branch, on) in [("with-it", tip), ("without-it", main)] {
        l.push(&ada, branch, &[on], &[("README.md", "Shop\n"), ("src/cap.rs", &changed), ("src/proofs.rs", PROOF)]);
        let new = json!({ "repo": repo, "branch": branch, "title": branch, "description": "Why." });
        begun.push(l.ask(&ada, "pulls.create", new).unwrap()["pull"]["id"].clone());
    }
    while l.engine.ring(sim::lab::REALM, "overlap.compare", l.now).unwrap() {}
    let found = l.view(&ada, "pull:1")["impact"]["obstacles"][2].clone();
    assert_eq!((&found["found"], &found["because"]), (&json!("found"), &json!("built_on")));
    assert_eq!((&found["changes"], &found["open"]), (&json!([]), &json!([format!("pull:{}", begun[0])])));
    for p in &begun {
        l.ask(&ada, "pulls.close", json!({ "pull": p })).unwrap();
    }
    while l.engine.ring(sim::lab::REALM, "overlap.compare", l.now).unwrap() {}
    let uses = "fn sell() -> u32 {\n    cap(7)\n}\n";
    let files = [("README.md", "Shop\n"), ("src/cap.rs", CODE), ("src/proofs.rs", PROOF), ("src/sell.rs", uses)];
    l.push(&boss, "main", &[tip], &files);
    let place = json!([{ "path": "src/sell.rs", "line": 2, "text": "cap(7)" }]);
    assert_eq!(later(&mut l), (json!("found"), json!("built_on"), place, json!([])));
    // Where a pull request brought it, it is named.
    let on = l.tip("main").unwrap();
    let more = [&files[..], &[("src/buy.rs", "fn buy() -> u32 {\n    cap(3)\n}\n")]].concat();
    let head = l.push(&ada, "buy", &[on], &more);
    let new = json!({ "repo": repo, "branch": "buy", "title": "Buy", "description": "Why." });
    let buy = l.ask(&ada, "pulls.create", new).unwrap()["pull"]["id"].clone();
    l.ask(&boss, "pulls.merge", json!({ "pull": buy, "head": head })).unwrap();
    assert_eq!(later(&mut l).3, json!([format!("pull:{buy}")]));
    assert_ne!(main, head);
}

/// PR-1, PR-4: a ticket that asks for more, or for something else, changes how its pull requests stand,
/// and one that waits in no list does not have to be opened for that.
#[test]
fn how_a_pull_request_stands_follows_its_tickets_and_the_branch_it_goes_into() {
    let (mut l, main, head) = lab();
    let (boss, ada, ben) = (l.boss.clone(), l.ada.clone(), l.ben.clone());
    let says = |l: &mut Lab| l.view(&ben, "pull:1")["position"].clone();
    assert_eq!((&says(&mut l)["summary"], &says(&mut l)["good"]), (&json!("No claims"), &json!(false)));
    let set = json!({ "team": "core", "title": "Cap it", "criteria": ["Never more than 100"] });
    let id = l.ask(&boss, "tickets.create", set).unwrap()["id"].clone();
    l.ask(&ada, "pulls.edit", json!({ "pull": 1, "closes": [id] })).unwrap();
    assert_eq!(says(&mut l)["summary"], "Its claim is only asserted");
    let more = json!({ "ticket": id, "criteria": ["Never more than 100", "Never below 0"] });
    l.ask(&boss, "tickets.update", more).unwrap();
    assert_eq!(says(&mut l)["summary"], "0 of 2 claims supported");
    let one = l.view(&ada, "pull:1")["claims"][0]["claim"]["id"].as_str().unwrap().to_owned();
    link(&mut l, &ada, &one, CHECK);
    l.ran(&Ran::new(head, Format::Kani, PASS));
    assert_eq!(says(&mut l)["summary"], "1 of 2 claims supported, 1 not reviewed");
    // Something else lands. The evidence is still about this pull request's own version.
    l.push(&boss, "main", &[main], &[("README.md", "Shop\n"), ("other.md", "New\n")]);
    assert_eq!(says(&mut l)["supported"], 1);
    // Its new version takes the proof away.
    l.push(&ada, "pr-1", &[head], &[("README.md", "Shop\n"), ("src/cap.rs", CODE)]);
    assert_eq!((&says(&mut l)["supported"], &says(&mut l)["good"]), (&json!(0), &json!(false)));
}

/// EV-18: what runs the code is named, to those who may see it, and only if what runs can change.
#[test]
fn services_that_run_the_code_are_named_as_affected() {
    let (mut l, main, _) = lab();
    let (boss, ada, repo) = (l.boss.clone(), l.ada.clone(), l.repo.clone());
    let other = l.ask(&boss, "code.create", json!({ "name": "other" })).unwrap()["id"].clone();
    let by = json!({ "member": ada.member });
    let place = format!("repo:{repo}");
    let made = |id: &str, repo: &Value, target: &str, place: &str| {
        let d = json!({
            "id": id, "place": place, "target": target, "state": "live", "run": "run1", "at": 0, "step": "s",
            "workflow": "w", "version": 1, "name": "Release", "contents": { "repo": repo, "commit": main }, "asked_by": by,
            "parts": [100], "done": 1, "next": "part", "urgent": false, "created_at": 1, "created_seq": 1, "given": null,
        });
        let t = json!({ "place": place, "name": target, "policy": {}, "live": id });
        (d, t)
    };
    let mine = json!(repo);
    l.ask(&boss, "access.create_team", json!({ "handle": "ops", "name": "Ops" })).unwrap();
    l.ask(&boss, "access.change_team", json!({ "team": "ops", "visibility": "private" })).unwrap();
    let all = [
        made("dep1", &mine, "production", &place),
        made("dep2", &other, "elsewhere", &place),
        made("dep3", &mine, "secret", "team:ops"),
    ];
    l.system(move |tx| {
        for (d, t) in &all {
            tx.put(&serde_json::from_value::<workflows::deploy::Deployment>(d.clone())?)?;
            tx.put(&serde_json::from_value::<workflows::deploy::Target>(t.clone())?)?;
        }
        // One that nothing went to yet.
        let empty = json!({ "place": place, "name": "staging", "policy": {} });
        tx.put(&serde_json::from_value::<workflows::deploy::Target>(empty)?)?;
        Ok(Value::Null)
    })
    .unwrap();
    let names = |l: &mut Lab, on: &str| -> Vec<String> {
        let page = l.view(&ada, on);
        let all = page["impact"]["affected"].as_array().unwrap().clone();
        let runs = all.iter().filter(|a| a["why"].as_str().unwrap().starts_with("Runs"));
        runs.map(|a| a["name"].as_str().unwrap().to_owned()).collect()
    };
    assert_eq!(names(&mut l, "pull:1"), ["production"]);
    l.push(&ada, "pr-2", &[main], &[("README.md", "Shop, in other words\n")]);
    assert!(names(&mut l, "pull:2").is_empty());
}

/// CI-6, EV-9: a run that a push starts is about the version that was pushed.
#[test]
fn a_run_started_by_a_push_knows_its_version() {
    let (mut l, main, _) = lab();
    let boss = l.boss.clone();
    let text =
        "name = \"Check\"\non = [{ event = \"branch.moved\" }]\n[[steps]]\nid = \"t\"\nimage = \"a\"\nrun = \"true\"\n";
    let place = format!("repo:{}", l.repo);
    let w = l.ask(&boss, "workflows.save", json!({ "place": place, "text": text })).unwrap();
    l.ask(&boss, "workflows.turn_on", json!({ "workflow": w["id"] })).unwrap();
    let next = l.push(&boss, "main", &[main], &[("README.md", "New\n")]);
    let runs = l.ask(&boss, "runs.list", json!({ "workflow": w["id"] })).unwrap();
    assert_eq!(runs["items"][0]["contents"]["commit"], next.to_string(), "{runs}");
}

/// EV-10, CI-8: a test whose failures do not count is shown on every change until its time is over.
#[test]
fn a_test_set_aside_is_a_warning_on_every_change() {
    let (mut l, ..) = lab();
    let (boss, repo, until) = (l.boss.clone(), l.repo.clone(), l.now + 1000);
    l.system(move |tx| {
        tx.put(&workflows::results::Unsteady {
            workflow: "w".into(),
            step: "s".into(),
            test: "pays_twice".into(),
            place: kernel::Scope::repo(&repo),
            first_at: 0,
            last_at: 0,
            times: 1,
            contents: workflows::model::Contents { repo: repo.clone(), commit: String::new() },
            failed_in: "a".into(),
            passed_in: "b".into(),
            owner: String::new(),
            ticket: None,
            aside: Some(workflows::results::Aside {
                reason: "It waits for a clock".into(),
                until,
                by: kernel::Author { member: "sam".into(), client: None, run: None },
                at: 0,
            }),
        })?;
        Ok(json!(null))
    })
    .unwrap();
    let w = l.view(&boss, "pull:1")["warnings"][0].clone();
    assert_eq!((&w["kind"], &w["about"]), (&json!("test_set_aside"), &json!("pays_twice")));
    assert_eq!(w["accepted"]["why"], "It waits for a clock");
    l.now += 2000;
    assert!(l.view(&boss, "pull:1")["warnings"].as_array().is_none_or(Vec::is_empty));
}

/// EV-26, PR-6: an agent cannot bring its own reviewer of evidence, whoever answers for that one.
#[test]
fn an_agent_does_not_accept_matches_of_one_it_added_or_changed() {
    let (mut l, _, head) = lab();
    let (boss, ada, ben) = (l.boss.clone(), l.ada.clone(), l.ben.clone());
    let add = |l: &mut Lab, by: &Actor, name: &str, sponsor: &Actor, role: &str| {
        let input = json!({ "name": name, "kind": "agent", "role": role, "sponsor": { "member": sponsor.member } });
        let id = l.ask(by, "access.add_member", input).unwrap()["id"].as_str().unwrap().to_owned();
        let place = format!("repo:{}", l.repo);
        let give = json!({ "place": place, "to": { "member": id }, "level": "write" });
        l.ask(&boss, "access.give", give).unwrap();
        Actor::member(&id, "web")
    };
    // Each has a sponsor of its own, so only who added whom can stand between them.
    let lead = add(&mut l, &boss, "Lead", &boss, "admin");
    let helper = add(&mut l, &lead, "Helper", &ben, "member");
    let free = add(&mut l, &boss, "Free", &ben, "member");
    let c = claim(&mut l, &ada, "A cap never lets more than 100 through");
    l.ran(&Ran::new(head, Format::Kani, PASS));
    link(&mut l, &lead, &c, CHECK);
    assert!(refused(accept(&mut l, &helper, &c, CHECK)).contains("took part"));
    accept(&mut l, &free, &c, CHECK).unwrap();
    assert!(says(&mut l, &c).2);

    // What was accepted lapses when an agent that made the reviewer joins in.
    link(&mut l, &ada, &c, CHECK);
    accept(&mut l, &helper, &c, CHECK).unwrap();
    assert!(says(&mut l, &c).2);
    l.push(
        &lead,
        "pr-1",
        &[head],
        &[("README.md", "Shop\n"), ("src/cap.rs", CODE), ("src/proofs.rs", PROOF), ("b", "1")],
    );
    let again = l.tip("pr-1").unwrap();
    l.ran(&Ran::new(again, Format::Kani, PASS));
    assert!(!says(&mut l, &c).2);

    // So does it when the person who sponsors the reviewer joins in, and not when anyone else does.
    link(&mut l, &ada, &c, CHECK);
    accept(&mut l, &free, &c, CHECK).unwrap();
    let mut last = again;
    for (who, n, holds) in [(&boss, "2", true), (&ben, "3", false)] {
        let files = [("README.md", "Shop\n"), ("src/cap.rs", CODE), ("src/proofs.rs", PROOF), ("b", n)];
        l.push(who, "pr-1", &[last], &files);
        last = l.tip("pr-1").unwrap();
        l.ran(&Ran::new(last, Format::Kani, PASS));
        assert_eq!(says(&mut l, &c).2, holds);
    }
}

/// FAC-12: each criterion of a ticket is owed until a check that ran on this version shows it, or
/// someone who worked on the change says why nothing does. A recording is owed only for looks.
#[test]
fn what_a_change_still_has_to_show_is_known() {
    const LOOK: (&str, &str) = ("src/shop.css", "a { color: red }\n");
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let (boss, ada, ben) = (l.boss.clone(), l.ada.clone(), l.ben.clone());
    let set = json!({ "team": "core", "title": "Cap it", "criteria": ["Never more than 100", "It is fast"] });
    let t = l.ask(&boss, "tickets.create", set).unwrap();
    let id = t["id"].as_str().unwrap().to_owned();
    let ids: Vec<String> = (0..2).map(|n| format!("{id}-{}", t["criteria"][n]["id"].as_str().unwrap())).collect();
    let main = l.push(&boss, "main", &[], &[("README.md", "Shop\n")]);
    let files = [("README.md", "Shop\n"), ("src/cap.rs", CODE), ("src/proofs.rs", PROOF)];
    let head = l.push(&ada, "pr-1", &[main], &files);
    let owed = |l: &mut Lab| {
        let all = l.system(|tx| {
            let o = evidence::owed::of(tx, "pull:1")?;
            let claims: Vec<String> = o.claims.into_iter().map(|c| c.1).collect();
            Ok(json!([claims, o.before_and_after]))
        });
        all.unwrap()
    };
    assert_eq!(owed(&mut l), json!([[], false]), "it is for no ticket yet");
    l.ask(&ada, "pulls.edit", json!({ "pull": 1, "closes": [id] })).unwrap();
    assert_eq!(owed(&mut l), json!([ids, false]));

    // A link to a check that never ran shows nothing, and neither does one that failed.
    link(&mut l, &ada, &ids[0], CHECK);
    assert_eq!(owed(&mut l), json!([ids, false]));
    l.ran(&Ran { exit: Exit::Failure, ..Ran::new(head, Format::Kani, FAIL) });
    assert_eq!(owed(&mut l), json!([ids, false]));

    // On the next version it passes. That one also changes how something looks.
    let files = [files[0], files[1], files[2], LOOK];
    let next = l.push(&ada, "pr-1", &[head], &files);
    l.ran(&Ran::new(next, Format::Kani, PASS));
    assert_eq!(owed(&mut l), json!([[ids[1]], true]));

    // Someone who only comments cannot answer for the change, and a reason is needed.
    let say = |claim: Value, why: &str| json!({ "on": "pull:1", "claim": claim, "why": why });
    let zoe = l.member("Zoe", "person", "read");
    assert!(l.ask(&zoe, "evidence.not_shown", say(json!(ids[1]), "No.")).is_err());
    assert!(refused(l.ask(&ada, "evidence.not_shown", say(json!(ids[1]), " "))).contains("Say why"));
    l.ask(&ada, "evidence.not_shown", say(json!(ids[1]), "There is no benchmark yet.")).unwrap();
    l.ask(&ada, "evidence.not_shown", say(Value::Null, "No browser here.")).unwrap();
    assert_eq!(owed(&mut l), json!([[], false]));

    // Everyone sees it, and it supports nothing.
    let s = standing(&mut l, &ids[1]);
    assert_eq!(
        (&s["not_shown"]["why"], &s["standing"]["supported"]),
        (&json!("There is no benchmark yet."), &json!(false))
    );
    assert_eq!(l.view(&ben, "pull:1")["no_scenes"]["why"], "No browser here.");
    // Taken back, it is owed again.
    l.ask(&ada, "evidence.not_shown", json!({ "on": "pull:1", "claim": ids[1], "undo": true })).unwrap();
    assert_eq!(owed(&mut l), json!([[ids[1]], false]));
    l.ask(&ada, "pulls.close", json!({ "pull": 1 })).unwrap();
    assert_eq!(owed(&mut l), json!([[], false]), "nobody waits for it");
}

/// EV-5: the recording that a claim rests on comes before others, whatever they are called.
#[test]
fn the_recording_of_a_claim_is_shown_first() {
    let (mut l, _, head) = lab();
    let ada = l.ada.clone();
    let film = |scene: &str, side: &str| {
        json!({ "name": format!("{scene}, {side}"), "kind": "output", "ended": "passed",
            "recording": { "scene": scene, "side": side, "text": "Paid 2" } })
    };
    let all: Vec<Value> = ["Browsing", "Paying"].iter().flat_map(|s| [film(s, "before"), film(s, "after")]).collect();
    let made = json!({ "evidence": 1, "tool": "film", "results": all }).to_string();
    l.ran(&Ran::new(head, Format::Evidence, &made));
    let scenes = |l: &mut Lab| {
        let page = l.view(&ada, "pull:1");
        page["scenes"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(scenes(&mut l), ["Browsing", "Paying"]);
    let c = claim(&mut l, &ada, "A customer can pay");
    link(&mut l, &ada, &c, "film/Paying, after");
    assert_eq!(scenes(&mut l), ["Paying", "Browsing"]);
}

/// FAC-28: a test may stop everybody without a person ever having agreed to it. Whoever it stops learns
/// which test it is, what added it, what it is for, and whether a person accepted that, and can ask there.
#[test]
fn whoever_a_test_stops_learns_who_stands_behind_it() {
    let (mut l, main, head) = lab();
    let (boss, ada, ben, repo) = (l.boss.clone(), l.ada.clone(), l.ben.clone(), l.repo.clone());
    let ben = Actor { in_person: true, ..ben };
    let failing = |l: &mut Lab, on: &str| l.ask(&boss, "evidence.failing_tests", json!({ "on": on })).unwrap();
    let c = claim(&mut l, &ada, "A cap never lets more than 100 through");
    link(&mut l, &ada, &c, CHECK);
    l.ran(&Ran::new(head, Format::Kani, PASS));
    assert_eq!(failing(&mut l, "pull:1")["tests"], json!([]), "one that passed stops nothing");
    l.ask(&ada, "pulls.merge", json!({ "pull": 1, "head": head })).unwrap();

    // Someone else breaks what it shows.
    let files = |cap: &'static str| [("README.md", "Shop\n"), ("src/cap.rs", cap), ("src/proofs.rs", PROOF)];
    let base = l.tip("main").unwrap();
    let broken = l.push(&ben, "pr-2", &[base], &files("pub fn cap(x: u32) -> u32 { x }\n"));
    l.ran(&Ran { exit: Exit::Failure, ..Ran::new(broken, Format::Kani, FAIL) });
    let t = failing(&mut l, "pull:2")["tests"][0].clone();
    assert_eq!((&t["check"], &t["path"]), (&json!(CHECK), &json!("src/proofs.rs")), "{t}");
    let w = &t["wrote"];
    assert_eq!((&w["change"], &w["here"], &w["by"]["member"]), (&json!("pull:1"), &json!(false), &json!(ada.member)));
    assert_eq!((&t["claims"][0]["claim"], &t["claims"][0]["accepted_by"]), (&json!(c), &Value::Null));
    assert_eq!(t["behind"], "No person accepted it.");

    // The refusal says so by itself.
    let rule = json!({ "repo": repo, "rule": { "pattern": "main", "checks": ["proofs"] }, "reason": "We agreed." });
    l.ask(&boss, "code.set_rule", rule).unwrap();
    let trial = l.ask(&ben, "pulls.get", json!({ "pull": 2 })).unwrap()["pull"]["trial"].clone();
    let tree: Oid = trial["tree"].as_str().unwrap().parse().unwrap();
    l.system(move |tx| {
        let r = code::ops::find(tx, &repo)?;
        code::checks::report(tx, &r, tree, "proofs", false, "run1").map(|()| Value::Null)
    })
    .unwrap();
    let no = refused(l.ask(&ben, "pulls.merge", json!({ "pull": 2, "head": broken })));
    let said =
        format!("The test {CHECK} failed. Ada added it with pull:1. It is for claim {c}. No person accepted it.");
    assert!(no.contains(&said), "{no}");

    // A question goes to where it came from.
    let ask = |check: &str, text: &str| json!({ "on": "pull:2", "check": check, "text": text });
    assert!(refused(l.ask(&ben, "evidence.question_test", ask(CHECK, " "))).contains("Say why"));
    assert!(refused(l.ask(&ben, "evidence.question_test", ask("Kani/other", "Why?"))).contains("does not stop"));
    l.ask(&ben, "evidence.question_test", ask(CHECK, "Do we still want the cap?")).unwrap();
    let there = |l: &mut Lab, p: u64| {
        l.ask(&boss, "pulls.threads", json!({ "pull": p })).unwrap()["threads"].as_array().unwrap().len()
    };
    assert_eq!((there(&mut l, 1), there(&mut l, 2)), (1, 0));

    // A person accepts it. An agent's word would not be enough.
    let robot = l.member("Robot", "agent", "write");
    let agree = json!({ "on": "pull:2", "claim": c, "check": CHECK });
    let _ = l.ask(&robot, "evidence.accept_match", agree.clone());
    assert_eq!(failing(&mut l, "pull:2")["tests"][0]["claims"][0]["accepted_by"], Value::Null);
    l.ask(&boss, "evidence.accept_match", agree).unwrap();
    let t = failing(&mut l, "pull:2")["tests"][0].clone();
    assert_eq!(t["claims"][0]["accepted_by"]["member"], json!(boss.member), "{t}");
    assert_eq!(t["behind"], "A person accepted that it shows what it is for.");

    // One that the change brings itself, and that is for nothing.
    let own =
        "#[cfg(kani)]\nmod more {\n    #[kani::proof]\n    fn always_fails() {\n        assert!(false);\n    }\n}\n";
    let own = l.push(&ada, "pr-3", &[main], &[("README.md", "Shop\n"), ("src/more.rs", own)]);
    l.ran(&Ran {
        exit: Exit::Failure,
        ..Ran::new(own, Format::Kani, &FAIL.replace("proofs::a_cap_holds", "more::always_fails"))
    });
    let t = failing(&mut l, "pull:3")["tests"][0].clone();
    assert_eq!((&t["wrote"]["here"], &t["claims"]), (&json!(true), &json!([])), "{t}");
    assert_eq!(t["behind"], "This change added it. It supports no claim, and no person accepted it.");
}

/// PR-1, PR-4: that no rule holds a change back is never said without how its evidence stands, and a
/// list says both that and what each waits for.
#[test]
fn a_change_without_support_is_never_simply_ready() {
    let (mut l, _, head) = lab();
    let (boss, ada, ben) = (l.boss.clone(), l.ada.clone(), l.ben.clone());
    let look = |l: &mut Lab| {
        let one = l.ask(&boss, "pulls.get", json!({ "pull": 1 })).unwrap();
        let all = l.ask(&boss, "pulls.list", json!({})).unwrap();
        let row = all["items"].as_array().unwrap().iter().find(|x| x["pull"]["id"] == 1).unwrap().clone();
        assert_eq!(one["stands"], row["stands"]);
        let waits = row["pull"]["waits_for"]["text"].clone();
        let first = one["needed"].as_array().unwrap().first().map_or(Value::Null, |n| n["text"].clone());
        assert_eq!(waits, first, "a list says what comes first on the page");
        (one["verdict"].as_str().unwrap().to_owned(), one["stands"]["good"].as_bool().unwrap(), waits)
    };
    let but =
        |why: &str| (format!("No rule holds it back, but its evidence is not complete. {why}."), false, Value::Null);
    assert_eq!(look(&mut l), but("No claims"));
    let c = claim(&mut l, &ada, "A cap never lets more than 100 through");
    assert_eq!(look(&mut l), but("Its claim is only asserted"));
    link(&mut l, &ada, &c, CHECK);
    l.ran(&Ran::new(head, Format::Kani, FAIL));
    assert_eq!(look(&mut l), but("Its claim is failing"));
    let fixed = l.push(
        &ada,
        "pr-1",
        &[head],
        &[("README.md", "Shop\n"), ("src/cap.rs", CODE), ("src/proofs.rs", PROOF), ("b", "1")],
    );
    l.ran(&Ran::new(fixed, Format::Kani, PASS));
    accept(&mut l, &ben, &c, CHECK).unwrap();
    assert_eq!(look(&mut l), ("Nothing is missing. Its claim is supported.".to_owned(), true, Value::Null));

    // A dispute takes that back.
    let repo = l.repo.clone();
    let mut why = json!({ "repo": repo, "claim": c, "why": "It is about another cap." });
    l.ask(&ada, "evidence.dispute_claim", why.clone()).unwrap();
    assert!(!look(&mut l).1);
    why["undo"] = json!(true);
    l.ask(&ada, "evidence.dispute_claim", why).unwrap();
    assert!(look(&mut l).1);

    // What a rule asks for is said first, and then in lists too.
    let rule = json!({ "pattern": "main", "approvals": 1 });
    l.ask(&boss, "code.set_rule", json!({ "repo": repo, "rule": rule, "reason": "Two look at it." })).unwrap();
    while l.engine.ring(sim::lab::REALM, "pulls.look", l.now + 1).unwrap() {}
    assert_eq!(look(&mut l), ("Needs 1 more approval.".to_owned(), true, json!("Needs 1 more approval.")));
}

/// EV-4, EV-26: a check with the same text that passed before the change too does not show that the change
/// did anything. It is said, asking for better evidence stays open, and accepting the match settles it.
#[test]
fn a_check_that_passes_without_the_change_does_not_show_what_it_did() {
    for same in [true, false] {
        let mut l = Lab::new(Arc::new(MemStore::default()));
        let (boss, ada, ben, repo) = (l.boss.clone(), l.ada.clone(), l.ben.clone(), l.repo.clone());
        let main = l.push(&boss, "main", &[], &[("src/cap.rs", CODE), ("src/proofs.rs", PROOF)]);
        // Without a result from before, nothing is known, and so nothing is held against it.
        l.ran(&Ran::new(main, Format::Kani, if same { PASS } else { FAIL }));
        let code = CODE.replace("100", "90 + 10");
        let head = l.push(&ada, "pr-1", &[main], &[("src/cap.rs", &code), ("src/proofs.rs", PROOF)]);
        let c = claim(&mut l, &ada, "A cap never lets more than 100 through");
        link(&mut l, &ada, &c, CHECK);
        let wants = json!({ "repo": repo, "claim": c, "at_least": "tested", "why": "Show it", "assignee": ada.member, "on": "pull:1" });
        l.ask(&ben, "evidence.ask", wants).unwrap();
        l.ran(&Ran::new(head, Format::Kani, PASS));
        let now = standing(&mut l, &c);
        assert_eq!(now["idle"], if same { json!(true) } else { Value::Null }, "{now}");
        assert_eq!(now["support"][0]["without"], if same { json!("passes") } else { Value::Null });
        assert_eq!(now["state"]["wanted"].is_null(), !same, "what was there already is not what was asked for");
        let page = l.view(&ben, "pull:1");
        assert_eq!(page["summary"].as_str().unwrap().contains("without the change"), same, "{}", page["summary"]);
        assert_eq!(page["position"]["good"], !same);
        // Someone who did not make the change can say that this is what the test is for.
        accept(&mut l, &ben, &c, CHECK).unwrap();
        assert!(standing(&mut l, &c)["idle"].is_null());
        assert_eq!(l.view(&ben, "pull:1")["position"]["good"], true);
        // Something that always holds in the repository has to pass before as well.
        let always =
            l.ask(&boss, "evidence.add_claim", json!({ "repo": repo, "text": "Caps hold", "paths": [] })).unwrap();
        link(&mut l, &ada, always["id"].as_str().unwrap(), CHECK);
        let always = standing(&mut l, always["id"].as_str().unwrap());
        assert!(always["idle"].is_null() && always["support"][0]["without"].is_null(), "{always}");
    }
}

/// EV-4: nothing ran in a workflow, so there is nothing to try again without the change, and it says what to do.
#[test]
fn only_what_ran_here_is_tried_without_the_change() {
    let (mut l, _, _) = lab();
    let ada = l.ada.clone();
    let tried = l.ask(&ada, "evidence.try_without", json!({ "on": "pull:1" }));
    assert!(refused(tried).contains("Add a test, or link one to a claim"));
}

/// EV-3: whoever claims the same twice still makes one claim, so that solid work does not look half shown.
#[test]
fn the_same_words_are_one_claim() {
    let (mut l, _, _) = lab();
    let (ada, ben) = (l.ada.clone(), l.ben.clone());
    let one = claim(&mut l, &ada, "A cap never lets more than 100 through");
    assert_eq!(claim(&mut l, &ben, "a cap  never lets more than 100 through."), one);
    assert_ne!(claim(&mut l, &ben, "A cap never lets more than 10 through"), one);
    assert_eq!(l.view(&ada, "pull:1")["claims"].as_array().unwrap().len(), 2);
    let gone = json!({ "repo": l.repo.clone(), "claim": one, "why": "It was wrong." });
    l.ask(&ada, "evidence.withdraw_claim", gone).unwrap();
    assert_ne!(claim(&mut l, &ada, "A cap never lets more than 100 through"), one, "a withdrawn claim stays withdrawn");
}

/// EV-1, EV-14: what was filmed or failed for another change does not stand on the page of this one.
#[test]
fn a_change_shows_only_what_was_made_for_it() {
    let (mut l, main, head) = lab();
    let (ada, ben) = (l.ada.clone(), l.ben.clone());
    let other = l.push(&ben, "pr-2", &[main], &[("README.md", "Shop\n"), ("src/pay.rs", "fn pay() {}\n")]);
    let made = json!({ "evidence": 1, "tool": "film", "results": [
        { "name": "Paying", "kind": "output", "ended": "passed", "recording": { "scene": "Paying", "side": "after", "text": "Paid 2" } },
        { "name": "paying twice", "kind": "test", "ended": "failed" }] });
    // Other claims of the repository rest on both, so every change looks for their results.
    let c = l.ask(&ben, "evidence.add_claim", json!({ "on": "pull:2", "text": "A customer can pay" })).unwrap();
    for check in ["film/Paying", "film/paying twice"] {
        link(&mut l, &ben, c["id"].as_str().unwrap(), check);
    }
    l.ran(&Ran::new(other, Format::Evidence, &made.to_string()));
    let page = l.view(&ada, "pull:1");
    assert_eq!((&page["scenes"], &page["other"]), (&json!([]), &json!([])));
    assert_eq!(l.view(&ada, "pull:2")["scenes"].as_array().unwrap().len(), 1);
    // A claim here that rests on it shows it, though it is about another version.
    let here = claim(&mut l, &ada, "Paying still works");
    link(&mut l, &ada, &here, "film/Paying");
    assert_eq!(l.view(&ada, "pull:1")["scenes"].as_array().unwrap().len(), 1);
    let _ = head;
}

/// Does the next step as a machine would: writes what it printed to the log, and ends it.
fn work(l: &mut Lab, printed: &str, ok: bool) -> Value {
    l.ring();
    let api = Actor::nobody("api");
    let machine = match l.ask(&l.boss.clone(), "machines.list", json!({})).unwrap()["items"][0]["machine"]["id"]
        .as_str()
    {
        Some(id) => id.to_owned(),
        None => {
            let hash = kernel::log::sha256_hex(b"key");
            let m =
                l.ask(&l.boss.clone(), "machines.add", json!({ "place": "org", "name": "M", "hash": hash })).unwrap();
            m["id"].as_str().unwrap().to_owned()
        }
    };
    let me = json!({ "machine": machine, "key": "key" });
    let with = |more: Value| {
        let mut all = me.clone();
        all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        all
    };
    let work = l.ask(&api, "machines.take", with(json!({ "doing": [] }))).unwrap()["work"].clone();
    let a = work["attempt"].clone();
    assert!(a.is_object(), "there is a step to do");
    for (n, part) in printed.split_inclusive('\n').enumerate() {
        l.ask(&api, "machines.say", with(json!({ "attempt": a, "part": n, "text": part }))).unwrap();
    }
    let done = with(json!({ "attempt": a, "ok": ok, "by_command": true, "note": "exit 1" }));
    assert_eq!(l.ask(&api, "machines.finish", done).unwrap()["counted"], true);
    l.ring();
    a
}
const TESTS: &str =
    "import { test } from \"node:test\";\ntest(\"ships free from 50\", () => ok(shipping(50) === 0));\n";
const FREE: &str = "\u{2714} adds up (0.9ms)\n\u{2714} ships free from 50 (0.5ms)\n\u{2139} tests 2\n\u{2139} pass 2\n";
const PAID: &str = "\u{2714} adds up (0.9ms)\n\u{2716} ships free from 50 (0.5ms)\n\u{2139} tests 2\n\u{2139} pass 1\n\n\u{2716} failing tests:\n\n\u{2716} ships free from 50 (0.5ms)\n  5 is not 0\n";
/// A repository whose checks keep no report, with a change that brings a test.
fn plain(keep: &str) -> (Lab, String, Oid) {
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let (boss, ada) = (l.boss.clone(), l.ada.clone());
    let text = format!(
        "name = \"Check\"\non = [{{ event = \"branch.moved\" }}]\n[[steps]]\nid = \"t\"\nrun = \"npm test\"\ncheck = \"tests\"\n{keep}"
    );
    let main = l.push(&boss, "main", &[], &[("cart.js", "export const shipping = () => 5;\n")]);
    let place = format!("repo:{}", l.repo);
    let w = l.ask(&boss, "workflows.save", json!({ "place": place, "text": text })).unwrap();
    let w = w["id"].as_str().unwrap().to_owned();
    l.ask(&boss, "workflows.turn_on", json!({ "workflow": w })).unwrap();
    let head = l.push(
        &ada,
        "pr-1",
        &[main],
        &[("cart.js", "export const shipping = (n) => (n >= 50 ? 0 : 5);\n"), ("test/cart.test.js", TESTS)],
    );
    l.ring();
    (l, w, head)
}

/// EV-13, EV-19, CI-7: tests are evidence although nobody asked for a report of them, the change shows
/// those that it brings, and one that is linked shows its claim.
#[test]
fn what_tests_print_is_evidence_without_a_report() {
    let (mut l, ..) = plain("");
    let (ada, ben) = (l.ada.clone(), l.ben.clone());
    let c = claim(&mut l, &ada, "An order of 50 ships free");
    let a = work(&mut l, FREE, true);
    let page = l.view(&ben, "pull:1");
    assert_eq!(page["other_count"], 2, "{page}");
    let tests = page["tests"].as_array().unwrap();
    assert_eq!(tests.len(), 1, "only what the change brings: {tests:?}");
    let t = &tests[0];
    assert_eq!((&t["name"], &t["ended"], &t["new"]), (&json!("ships free from 50"), &json!("passed"), &json!(true)));
    assert_eq!((&t["path"], &t["line"], &t["without"]), (&json!("test/cart.test.js"), &json!(2), &Value::Null));
    link(&mut l, &ada, &c, t["check"].as_str().unwrap());
    assert_eq!(says(&mut l, &c).0, true);
    let page = l.view(&ben, "pull:1");
    assert_eq!(page["tests"][0]["claims"], json!([c]));
    assert_eq!(page["claims"][0]["support"][0]["result"]["says"]["path"], "test/cart.test.js");
    // The run names each test as well.
    let r = l.ask(&ben, "tests.results", json!({ "run": a["run"] })).unwrap();
    assert_eq!((&r["passed"], &r["failed"]), (&json!(2), &json!(0)), "{r}");

    // Anyone who can write has it tried without the change, linked or not.
    let tried = l.ask(&ben, "evidence.try_without", json!({ "on": "pull:1" })).unwrap();
    assert_eq!((&tried["state"], &l.view(&ben, "pull:1")["trying"]), (&json!("going"), &json!(true)));
    work(&mut l, PAID, false);
    assert_eq!(l.view(&ben, "pull:1")["trying"], Value::Null);
    assert_eq!(l.view(&ben, "pull:1")["tests"][0]["without"], "fails");
}

/// CI-7, CI-8: a failed test is named with what it said, and one that passes the next time is unreliable.
#[test]
fn a_test_that_fails_is_named_without_a_report() {
    let (mut l, w, _) = plain("");
    let ben = l.ben.clone();
    let a = work(&mut l, PAID, false);
    let page = l.view(&ben, "pull:1");
    assert_eq!(page["tests"][0]["ended"], "failed");
    let r = l.ask(&ben, "tests.results", json!({ "run": a["run"] })).unwrap();
    assert!(r.to_string().contains("5 is not 0"), "{r}");
    l.ask(&l.boss.clone(), "runs.rerun", json!({ "run": a["run"] })).unwrap();
    work(&mut l, FREE, true);
    let place = format!("repo:{}", l.repo);
    let all = l.ask(&l.boss.clone(), "tests.unreliable", json!({ "place": place })).unwrap();
    assert_eq!(
        (&all["items"][0]["test"], &all["items"][0]["workflow"]),
        (&json!("ships free from 50"), &json!(w)),
        "{all}"
    );
}

/// EV-19: a report that the step keeps is what counts, and output that stops early or was cut says nothing.
#[test]
fn a_log_never_says_more_than_it_can() {
    let (mut l, ..) = plain("keep = [{ path = \"r.xml\", format = \"junit\" }]\n");
    let ben = l.ben.clone();
    // It was to keep a report, and did not get to it.
    work(&mut l, &FREE[..FREE.len() / 2], false);
    assert_eq!(l.view(&ben, "pull:1")["other_count"], 0);

    // The tests passed, and the command failed for another reason.
    let (mut l, ..) = plain("");
    work(&mut l, FREE, false);
    let page = l.view(&ben, "pull:1");
    assert_eq!(page["tests"][0]["ended"], "undecided", "{page}");
}
