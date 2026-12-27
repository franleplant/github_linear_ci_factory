//! Spot checks (FAC-33): what is picked of the work that nobody looked at, who may look, and what is said of
//! the rest.
#![allow(clippy::unwrap_used, clippy::panic)]

use kernel::store::MemStore;
use kernel::{Actor, log::sha256_hex};
use rules::spot;
use serde_json::{Value, json};
use sim::lab::{Lab, REALM};
use sim::world;
use std::sync::Arc;
use workflows::vault::Vault;

fn lab() -> Lab {
    let mut l = Lab::new(Arc::new(MemStore::default()));
    // It picks with a key of the server.
    l.engine = sim::lab::engine(&l.store, &l.files).with(Vault::new(vec![[7; 32]]).unwrap());
    l
}
fn follow(l: &Lab) {
    while world::follow(&l.engine, REALM, l.now).unwrap() {}
}
fn person(a: &Actor) -> Actor {
    Actor { in_person: true, ..a.clone() }
}
fn share(l: &mut Lab, low: u8, medium: u8, high: u8) {
    let boss = person(&l.boss.clone());
    let shares = json!({ "low": low, "medium": medium, "high": high });
    let set = json!({ "place": "org", "shares": shares, "reason": "Nobody reads all of it." });
    l.ask(&boss, "spotchecks.set_policy", set).unwrap();
}
/// An agent changes some code and merges that itself.
fn merge(l: &mut Lab, who: &Actor, n: u64) {
    let boss = l.boss.clone();
    let at = match l.tip("main") {
        Some(at) => at,
        None => l.push(&boss, "main", &[], &[("a.rs", "0\n")]),
    };
    let head = l.push(who, &format!("pr-{n}"), &[at], &[("a.rs", &format!("{n}\n"))]);
    l.ask(who, "pulls.merge", json!({ "pull": n, "head": head })).unwrap();
    follow(l);
}
fn list(l: &mut Lab, who: &Actor, which: &str) -> Value {
    l.ask(who, "spotchecks.list", json!({ "which": which })).unwrap()
}

#[test]
fn whoever_took_no_part_is_asked_to_look_at_work_that_nobody_saw() {
    let mut l = lab();
    let (boss, bot) = (l.boss.clone(), l.member("Bot", "agent", "write"));
    for gone in [l.ada.clone(), l.ben.clone()] {
        l.ask(&person(&boss), "access.remove_member", json!({ "member": gone.member })).unwrap();
    }
    // Without a share nothing is picked, or even counted.
    merge(&mut l, &bot, 1);
    assert_eq!(list(&mut l, &boss, "open")["counts"]["unseen"], 0);
    let shares = json!({ "low": 50, "medium": 20, "high": 100 });
    let bad = json!({ "place": "org", "shares": shares, "reason": "Why not." });
    l.ask(&person(&boss), "spotchecks.set_policy", bad).unwrap_err();
    share(&mut l, 100, 100, 100);

    // The one who answers for the agent is the only one here, so they may, and it says so.
    merge(&mut l, &bot, 2);
    let all = list(&mut l, &boss, "open");
    let one = &all["items"][0];
    assert_eq!(
        (&one["subject"], &one["asked"], &one["may"], &one["took_part"]),
        (&json!("pull:2"), &json!(boss.member), &json!(true), &json!(true))
    );
    let look = |x: &Value, accept: bool, why: &str| json!({ "subject": x["subject"], "version": x["version"], "accept": accept, "why": why });
    let now = l.ask(&person(&boss), "spotchecks.look", look(one, true, "")).unwrap();
    assert_eq!(now["seen"]["took_part"], true);
    // The page of the work finds it, also once someone looked, however much was picked since.
    let of = |l: &mut Lab, subject: &str| {
        l.ask(&boss, "spotchecks.list", json!({ "subject": subject })).unwrap()["items"].clone()
    };
    assert_eq!(of(&mut l, "pull:2").as_array().map(Vec::len), Some(1));
    assert_eq!(of(&mut l, "pull:2")[0]["seen"]["accept"], true);
    assert_eq!((of(&mut l, "pull:1"), of(&mut l, "pull:")), (json!([]), json!([])));

    // With someone else, that one is asked, and the other may not.
    let cat = l.member("Cat", "person", "write");
    merge(&mut l, &bot, 3);
    let of = |l: &mut Lab, who: &Actor| list(l, who, "open")["items"][0].clone();
    let (mine, theirs) = (of(&mut l, &boss), of(&mut l, &cat));
    assert_eq!((&mine["asked"], &mine["may"], &theirs["may"]), (&json!(cat.member), &json!(false), &json!(true)));
    l.ask(&person(&boss), "spotchecks.look", look(&mine, true, "")).unwrap_err();
    l.ask(&bot, "spotchecks.look", look(&mine, true, "")).unwrap_err();
    let needs = l.ask(&cat, "home.show", json!({})).unwrap()["needs"].clone();
    let need = needs.as_array().unwrap().iter().find(|n| n["about"] == "pull:3").unwrap();
    let title = l.ask(&cat, "pulls.get", json!({ "pull": 3 })).unwrap()["pull"]["title"].clone();
    assert!(title.is_string() && need["title"] == title, "{need}");
    // Both answers are on its page, with what there is to judge by.
    assert_eq!(need["actions"], json!([]));
    // What merged and nobody asked for cannot be closed any more. It can be taken back.
    let needs = l.ask(&boss, "home.show", json!({})).unwrap()["needs"].clone();
    let merged = |n: &&Value| n["what"].as_str().unwrap().contains("it merged without a person.");
    let unasked = needs.as_array().unwrap().iter().find(merged).expect("on Now");
    let ops: Vec<_> = unasked["actions"].as_array().unwrap().iter().map(|a| a["op"].clone()).collect();
    assert_eq!(ops, ["wish.want", "pulls.revert"]);
    // Pressed once, it is no longer asked, although the change that takes it back waits for a review.
    let (about, press) = (unasked["about"].clone(), unasked["actions"][1]["input"].clone());
    let back = l.ask(&person(&boss), "pulls.revert", press).unwrap()["pull"]["id"].clone();
    let asked = |l: &mut Lab| {
        let needs = l.ask(&boss, "home.show", json!({})).unwrap()["needs"].clone();
        needs.as_array().unwrap().iter().any(|n| n["about"] == about && merged(&n))
    };
    assert!(!asked(&mut l));
    l.ask(&boss, "pulls.close", json!({ "pull": back })).unwrap();
    assert!(asked(&mut l), "nobody takes it back any more");
    l.ask(&person(&cat), "spotchecks.look", look(&theirs, false, " ")).unwrap_err();
    l.ask(&person(&cat), "spotchecks.look", look(&theirs, false, "It loses the zero.")).unwrap();
    l.ask(&person(&cat), "spotchecks.look", look(&theirs, true, "")).unwrap_err();

    // What a person merged was seen.
    let at = l.tip("main").unwrap();
    let head = l.push(&bot, "pr-5", &[at], &[("a.rs", "4\n")]);
    l.ask(&cat, "pulls.merge", json!({ "pull": 5, "head": head })).unwrap();
    follow(&l);
    let all = list(&mut l, &cat, "done");
    assert_eq!(
        all["counts"],
        json!({ "unseen": 2, "picked": 2, "looked": 2, "accepted": 1, "too_few": true, "cut": false })
    );
}

/// Everyone who has the public key can check that the server picked by its rule and nothing else.
#[test]
fn a_share_is_picked_and_the_choice_can_be_verified() {
    let mut l = lab();
    let (boss, bot) = (l.boss.clone(), l.member("Bot", "agent", "write"));
    share(&mut l, 0, 50, 100);
    let keys = l.engine.service::<Vault>().unwrap().public();
    let mut picked = 0;
    for n in 1..=30 {
        merge(&mut l, &bot, n);
        let c = l.ask(&boss, "spotchecks.get", json!({ "subject": format!("pull:{n}") })).unwrap();
        let text = c["text"].as_str().unwrap();
        assert!(text.contains(&format!("pull:{n}@{}", l.tip("main").unwrap())), "{text}");
        let hex = c["signature"].as_str().unwrap();
        let bytes = |hex: &str| -> Vec<u8> {
            (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect()
        };
        let key = keys.iter().find(|k| k.id == c["key"]).unwrap();
        assert!(key.verifies(text.as_bytes(), &bytes(hex)));
        let hash = bytes(&sha256_hex(&bytes(hex)));
        let draw = spot::draw([hash[0], hash[1], hash[2], hash[3]]);
        assert_eq!((c["draw"].as_u64(), c["picked"].as_bool()), (Some(draw.into()), Some(draw < 5_000)));
        picked += u32::from(c["picked"] == true);
    }
    assert!((5..=25).contains(&picked), "{picked} of 30");
}
