//! Rules have a person and a reason behind them (FAC-28).
#![allow(clippy::unwrap_used, clippy::panic)]

use kernel::store::MemStore;
use kernel::{Actor, Fault};
use serde_json::{Value, json};
use sim::lab::Lab;
use std::sync::Arc;

fn why(e: Result<Value, Fault>) -> String {
    match e {
        Err(Fault::Refused(r)) => r.message,
        other => panic!("{other:?}"),
    }
}
fn person(who: &Actor) -> Actor {
    Actor { in_person: true, ..who.clone() }
}

#[test]
fn a_proposed_rule_binds_nobody_until_a_person_agrees_to_exactly_that_text() {
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let (boss, repo) = (l.boss.clone(), l.repo.clone());
    let bot = l.member("Bot", "agent", "write");
    let text = |n: u32| json!({ "repo": repo, "rule": { "pattern": "main", "approvals": n, "checks": ["test"] } });

    let propose = |n| json!({ "op": "code.set_rule", "input": text(n), "reason": "Two mistakes got in" });
    let p = l.ask(&bot, "rules.propose", propose(1)).unwrap();
    let says = &p["reads"]["says"];
    assert_eq!((&says[0], &says[1]), (&json!("One approval is needed."), &json!("The check test has to pass.")));
    let rules = |l: &mut Lab| l.ask(&boss, "code.rules", json!({ "repo": repo })).unwrap()["rules"].clone();
    assert_eq!(rules(&mut l), json!([]));

    // Neither the agent, nor someone who only writes, nor a program for someone who manages.
    let agree = |v: u64| json!({ "proposal": p["id"], "version": v });
    assert!(why(l.ask(&bot, "rules.agree", agree(1))).contains("person"));
    let ben = person(&l.ben);
    assert!(why(l.ask(&ben, "rules.agree", agree(1))).contains("manage"));
    let program = Actor { in_person: false, ..boss.clone() };
    assert!(why(l.ask(&program, "rules.agree", agree(1))).contains("person"));

    // The text changes while someone reads the first one.
    let input = json!({ "proposal": p["id"], "input": text(2), "reason": "Two mistakes got in last week" });
    l.ask(&bot, "rules.amend", input).unwrap();
    assert!(why(l.ask(&boss, "rules.agree", agree(1))).contains("Read it again"));
    let r = l.ask(&boss, "rules.agree", agree(2)).unwrap();
    assert_eq!(rules(&mut l)[0]["approvals"], 2);
    let last = &r["steps"][0];
    assert_eq!((&last["proposed_by"]["member"], &last["agreed_by"]), (&json!(bot.member), &json!(boss.member)));
    assert_eq!(last["reason"], "Two mistakes got in last week");
    assert!(why(l.ask(&boss, "rules.agree", agree(2))).contains("already"));

    // A change that was written for a rule that is another one by now.
    let id = rules(&mut l)[0]["id"].clone();
    let mut looser = text(0);
    looser["id"] = id.clone();
    let p = json!({ "op": "code.set_rule", "input": looser, "reason": "Too slow" });
    let p = l.ask(&bot, "rules.propose", p).unwrap();
    assert_eq!(p["now"]["says"][0], "2 approvals are needed.");
    let mut other = text(3);
    other["id"] = id;
    other["reason"] = json!("Safer");
    l.ask(&boss, "code.set_rule", other).unwrap();
    let agree = json!({ "proposal": p["id"], "version": 1 });
    assert!(why(l.ask(&boss, "rules.agree", agree)).contains("another one by now"));
    let shown = l.ask(&boss, "rules.get", json!({ "rule": p["id"] })).unwrap();
    assert_eq!((&shown["proposal"]["state"], &shown["proposal"]["can_agree"]), (&json!("dropped"), &json!(false)));
    assert_eq!(shown["proposal"]["closed"]["reason"], "The rule that this would change was changed.");
    // One that is declined, and one that is taken back.
    let again = json!({ "op": "code.set_rule", "input": p["input"], "reason": "Too slow" });
    let p = l.ask(&bot, "rules.propose", again.clone()).unwrap();
    let no = json!({ "proposal": p["id"], "reason": "We need them" });
    assert!(why(l.ask(&ben, "rules.decline", no.clone())).contains("manage"));
    assert_eq!(l.ask(&boss, "rules.decline", no).unwrap()["state"], "declined");
    let p = l.ask(&bot, "rules.propose", again).unwrap();
    let back = json!({ "proposal": p["id"], "reason": "I was wrong" });
    assert_eq!(l.ask(&bot, "rules.decline", back).unwrap()["state"], "dropped");
    assert_eq!(rules(&mut l)[0]["approvals"], 3);
    // One to end it.
    let end = json!({ "op": "code.remove_rule", "input": { "repo": l.repo, "id": p["input"]["id"] }, "reason": "Not needed" });
    let p = l.ask(&bot, "rules.propose", end).unwrap();
    l.ask(&boss, "rules.agree", json!({ "proposal": p["id"], "version": 1 })).unwrap();
    let shown = l.ask(&boss, "rules.get", json!({ "rule": p["id"] })).unwrap();
    assert_eq!(shown["proposal"]["state"], "carried_out");
    assert_eq!(rules(&mut l), json!([]));
}

#[test]
fn every_kind_of_rule_needs_a_reason_and_a_person_and_can_be_proposed() {
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let (boss, repo) = (l.boss.clone(), l.repo.clone());
    let bot = l.member("Bot", "agent", "manage");
    // A queue is for a branch that is there.
    l.push(&boss, "main", &[], &[("README.md", "Shop\n")]);
    for (op, input) in [
        ("code.set_rule", json!({ "repo": repo, "rule": { "pattern": "main" } })),
        ("pulls.set_unattended", json!({ "repo": repo, "policy": { "pattern": "main", "mode": "on" } })),
        ("evidence.set_policy", json!({ "repo": repo, "settings": { "keep_days": 30 } })),
        ("queue.set", json!({ "repo": repo, "retries": 2 })),
        ("flags.watch", json!({ "policy": { "hold": true, "other_than_sponsor": false, "off": [] } })),
    ] {
        let with = |reason: &str| {
            let mut i = input.clone();
            i["reason"] = json!(reason);
            i
        };
        assert!(why(l.ask(&boss, op, with(" "))).contains("Say why"), "{op}");
        assert!(why(l.ask(&bot, op, with("I want it"))).contains("person"), "{op}");
        let p = json!({ "op": op, "input": input, "reason": "It helps" });
        let p = l.ask(&bot, "rules.propose", p).unwrap();
        assert!(!p["reads"]["title"].as_str().unwrap().is_empty() && p["reads"]["says"][0].is_string(), "{op}: {p}");
        let r = l.ask(&boss, "rules.agree", json!({ "proposal": p["id"], "version": 1 })).unwrap();
        assert_eq!((&r["reads"]["says"], &r["steps"][0]["reason"]), (&p["reads"]["says"], &json!("It helps")), "{op}");
    }
    assert_eq!(l.ask(&boss, "rules.list", json!({})).unwrap()["rules"].as_array().unwrap().len(), 5);
    let p = json!({ "op": "tickets.create", "input": {}, "reason": "It helps" });
    assert!(why(l.ask(&bot, "rules.propose", p)).contains("operation"));
}

#[test]
fn a_rule_can_be_questioned_and_stays_when_its_person_leaves() {
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let (boss, repo) = (l.boss.clone(), l.repo.clone());
    let cleo = person(&l.member("Cleo", "person", "manage"));
    let rule = json!({ "repo": repo, "rule": { "pattern": "main", "approvals": 1 }, "reason": "Two mistakes got in" });
    let id = l.ask(&cleo, "code.set_rule", rule).unwrap()["id"].clone();
    let id = json!(format!("branch_rule:{}", id.as_str().unwrap()));

    // Whoever it stops asks, and only those who can change it answer.
    let ada = l.ada.clone();
    let r = l.ask(&ada, "rules.question", json!({ "rule": id, "text": "For documentation too?" })).unwrap();
    let answer = json!({ "rule": id, "question": r["questions"][0]["id"], "text": "Yes." });
    assert!(why(l.ask(&ada, "rules.answer", answer.clone())).contains("manage"));
    let r = l.ask(&cleo, "rules.answer", answer).unwrap();
    assert_eq!(r["questions"][0]["answer"]["by"]["member"], json!(cleo.member));
    assert_eq!(r["to_confirm"], false);

    l.ask(&boss, "access.remove_member", json!({ "member": cleo.member })).unwrap();
    let r = l.ask(&boss, "rules.list", json!({})).unwrap()["rules"][0].clone();
    assert_eq!((&r["to_confirm"], &r["reads"]["says"][0]), (&json!(true), &json!("One approval is needed.")));
    assert!(why(l.ask(&ada, "rules.confirm", json!({ "rule": id }))).contains("person"));
    let r = l.ask(&boss, "rules.confirm", json!({ "rule": id })).unwrap();
    let last = r["steps"][1].clone();
    assert_eq!((&r["to_confirm"], &last["agreed_by"]), (&json!(false), &json!(boss.member)));
    assert_eq!((&last["reason"], &last["proposed_by"]["member"]), (&json!("Two mistakes got in"), &json!(cleo.member)));
}

#[test]
fn a_refusal_names_the_rule_its_reason_and_who_can_change_it_and_the_rule_says_what_it_stopped() {
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let (boss, repo) = (l.boss.clone(), l.repo.clone());
    let main = l.push(&boss, "main", &[], &[("a", "1")]);
    let ada = person(&l.ada);
    let before = l.push(&ada, "early", &[main], &[("a", "2")]);
    let set = |reason: &str, id: &Value, approvals: u32| {
        let rule = json!({ "pattern": "main", "approvals": approvals, "linear": true });
        json!({ "repo": repo, "id": id, "rule": rule, "reason": reason })
    };
    let id = l.ask(&boss, "code.set_rule", set("Two mistakes got in", &Value::Null, 1)).unwrap()["id"].clone();
    let rule = format!("branch_rule:{}", id.as_str().unwrap());
    let stopped = |l: &mut Lab, who: &Actor| {
        let r = l.ask(who, "rules.get", json!({ "rule": rule })).unwrap()["rule"]["stopped"].clone();
        let one = |s: &Value| (s["about"].clone(), s["by"]["member"].clone(), s["times"].clone());
        r.as_array().unwrap().iter().map(one).collect::<Vec<_>>()
    };

    // A push, a merge, and asking to merge through a queue that there is not.
    let moves = json!([{ "name": "refs/heads/main", "from": main, "to": before }]);
    let push = json!({ "repo": repo, "moves": moves, "all_or_nothing": true });
    let refused = |e: Result<Value, Fault>| match e {
        Err(Fault::Refused(r)) => r,
        other => panic!("{other:?}"),
    };
    let e = refused(l.ask(&ada, "code.push", push.clone()));
    let says = format!(
        "The reason given for this rule (Branch main of shop) is: Two mistakes got in. Owner can change it. Ask about it under Agents, Rules, or with rules.question and {rule}."
    );
    assert!(e.message.ends_with(&says), "{}", e.message);
    assert_eq!(
        (&e.detail["rules"][0]["agreed_by"], &e.detail["rules"][0]["can_change"]),
        (&json!(boss.member), &json!([boss.member]))
    );
    let head = l.push(&ada, "pr-1", &[main], &[("a", "3")]);
    let merge = json!({ "pull": 1, "head": head });
    let e = refused(l.ask(&ada, "pulls.merge", merge.clone()));
    assert!(e.message.contains("Needs 1 more approval") && e.message.ends_with(&says), "{}", e.message);
    assert!(e.detail["needed"].is_array());
    refused(l.ask(&ada, "pulls.merge", merge));
    // The page of the pull request says it before anyone tries.
    let p = l.ask(&ada, "pulls.get", json!({ "pull": 1 })).unwrap();
    assert_eq!((&p["behind"][0]["rule"], &p["behind"][0]["reason"]), (&json!(rule), &json!("Two mistakes got in")));

    // What it stopped is on the rule, for those who can see where that was. It counts what was tried,
    // and not what was only looked at.
    let on_main = json!(format!("ref:{repo}/refs/heads/main"));
    let expected = vec![(json!("pull:1"), json!(ada.member), json!(2)), (on_main.clone(), json!(ada.member), json!(1))];
    let ben = l.ben.clone();
    assert_eq!(stopped(&mut l, &ben), expected);
    let preview = kernel::Request {
        actor: ada.clone(),
        op: "code.push".into(),
        input: push,
        key: None,
        expect: None,
        preview: true,
    };
    assert!(l.engine.run(sim::lab::REALM, preview, l.now).is_err());
    assert_eq!(stopped(&mut l, &ben), expected);

    // Two branches in one push: one goes through, and the other is stopped and counted.
    let both = json!([
        { "name": "refs/heads/main", "from": main, "to": before },
        { "name": "refs/heads/late", "from": null, "to": before },
    ]);
    let half = l.ask(&ada, "code.push", json!({ "repo": repo, "moves": both, "all_or_nothing": false })).unwrap();
    assert!(half["moves"][0]["refused"].is_object() && half["moves"][1]["refused"].is_null(), "{half}");
    assert_eq!(stopped(&mut l, &ben)[0], (on_main, json!(ada.member), json!(2)));

    // Something that no rule asks for names none.
    let e = refused(l.ask(&ada, "code.push", json!({ "repo": repo, "moves": [{ "name": "refs/heads/early", "from": main, "to": main }], "all_or_nothing": true })));
    assert!(e.detail["rules"].is_null(), "{e:?}");
}

#[test]
fn what_a_rule_for_everyone_stopped_is_shown_only_to_those_who_can_read_where_that_was() {
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let (boss, ada, ben) = (l.boss.clone(), l.ada.clone(), l.ben.clone());
    let policy = json!({ "policy": { "hold": true, "other_than_sponsor": false, "off": [] }, "reason": "To be sure" });
    l.ask(&boss, "flags.watch", policy).unwrap();
    let vault = l.ask(&boss, "code.create", json!({ "name": "vault", "visibility": "private" })).unwrap()["id"].clone();
    let (vault, by) = (kernel::Scope(format!("repo:{}", vault.as_str().unwrap())), ada.author());
    l.system(move |tx| {
        let rules = [rulebook::FLAGS.to_owned()];
        let e = rulebook::because(tx, Fault::conflict("This waits."), &rules, "pull:7", &vault)?;
        let Fault::Refused(r) = e else { panic!("{e:?}") };
        assert!(r.message.contains("To be sure"), "{}", r.message);
        rulebook::keep(tx, &by, &r)?;
        Ok(Value::Null)
    })
    .unwrap();
    let mut stopped = |who: &Actor| {
        let r = l.ask(who, "rules.get", json!({ "rule": rulebook::FLAGS })).unwrap();
        r["rule"]["stopped"].as_array().unwrap().len()
    };
    assert_eq!((stopped(&boss), stopped(&ben)), (1, 0));
}

/// Also for what the branch itself asks for, and not only the pull request.
#[test]
fn a_pull_request_says_which_rule_asks_for_a_check() {
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let (boss, repo) = (l.boss.clone(), l.repo.clone());
    let main = l.push(&boss, "main", &[], &[("a", "1")]);
    let i = json!({ "repo": repo, "rule": { "pattern": "main", "checks": ["test"] }, "reason": "The till broke" });
    let id = l.ask(&boss, "code.set_rule", i).unwrap()["id"].clone();
    let ada = person(&l.ada);
    l.push(&ada, "pr-1", &[main], &[("a", "2")]);
    let p = l.ask(&ada, "pulls.get", json!({ "pull": 1 })).unwrap();
    let needed = p["needed"].as_array().unwrap();
    let check = needed.iter().find(|n| n["what"] == "check_waiting").unwrap_or_else(|| panic!("{needed:?}"));
    assert_eq!(check["rule"], id);
    assert_eq!(p["behind"][0]["reason"], "The till broke");
}

/// Who owns code, and which code is critical, stands in files. Those are rules like any other.
#[test]
fn rules_that_stand_in_files_have_a_person_and_a_reason_too() {
    let mut l = Lab::new(Arc::new(MemStore::default()));
    let boss = l.boss.clone();
    let place = format!("repo:{}", l.repo);
    let rules = |l: &mut Lab| {
        while sim::world::follow(&l.engine, sim::lab::REALM, l.now).unwrap() {}
        assert_eq!(sim::world::behind(&l.engine, sim::lab::REALM, l.now), Vec::<String>::new());
        l.ask(&boss, "rules.list", json!({ "place": place })).unwrap()["rules"].clone()
    };
    // Pushed without a word: someone has to say what it is for.
    l.message = "";
    let first = l.push(&boss, "main", &[], &[("CODEOWNERS", "*.rs @Ada\n"), ("a.rs", "1\n")]);
    let all = rules(&mut l);
    assert_eq!(all.as_array().unwrap().len(), 1, "{all}");
    let id = json!(format!("code_owners:{}", l.repo));
    assert_eq!((&all[0]["id"], &all[0]["to_confirm"]), (&id, &json!(true)));
    assert_eq!(all[0]["steps"][0]["agreed_by"], json!(boss.member));
    l.ask(&boss, "rules.confirm", json!({ "rule": id, "reason": "Ada wrote it" })).unwrap();
    assert_eq!(rules(&mut l)[0]["to_confirm"], false);
    // What a commit says is a reason. Here it is not the last commit that was pushed.
    l.message = "Ada knows all of it";
    let first = l.push(&boss, "aside", &[first], &[("CODEOWNERS", "* @Ada\n"), ("a.rs", "1\n")]);
    l.message = "Count to two";
    let first = l.push(&boss, "main", &[first], &[("CODEOWNERS", "* @Ada\n"), ("a.rs", "2\n")]);
    let owned = rules(&mut l)[0].clone();
    let last = owned["steps"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((&last["reason"], &owned["to_confirm"]), (&json!("Ada knows all of it"), &json!(false)));

    let all = l.ask(&boss, "rules.list", json!({ "place": place })).unwrap();
    let said = |r: &Value| [&r["says"], &r["reason"]].iter().all(|x| x.as_str().is_some_and(|x| !x.is_empty()));
    assert!(all["built_in"].as_array().is_some_and(|b| !b.is_empty() && b.iter().all(said)), "{all}");

    // An agent proposes critical code in a pull request, and a person accepts what that changes.
    let bot = l.member("Bot", "agent", "write");
    let files = [("CODEOWNERS", "* @Ada\n"), ("a.rs", "2\n"), (".forge/critical", "a.rs -- moves money\n")];
    let head = l.push(&bot, "pr-1", &[first], &files);
    assert_eq!(rules(&mut l).as_array().unwrap().len(), 1, "only proposed");
    let which = json!({ "pull": 1, "head": head });
    l.ask(&boss, "pulls.accept_rules", which.clone()).unwrap();
    l.ask(&boss, "pulls.merge", which).unwrap();
    let all = rules(&mut l);
    let r = all.as_array().unwrap().iter().find(|r| r["id"] != id).unwrap();
    assert_eq!(r["reads"]["says"], json!(["a.rs is critical: moves money."]));
    let last = &r["steps"][0];
    assert_eq!((&last["reason"], &r["to_confirm"]), (&json!("Why."), &json!(false)));
    assert_eq!((&last["proposed_by"]["member"], &last["agreed_by"]), (&json!(bot.member), &json!(boss.member)));
    // It is changed in the file, and not here.
    let end = json!({ "op": "code_owners", "input": {}, "reason": "Not needed" });
    l.ask(&bot, "rules.propose", end).unwrap_err();
}
