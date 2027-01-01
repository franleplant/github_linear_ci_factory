//! Several agents took the same for granted, and it is wrong. A person says so once (FAC-32).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kernel::store::MemStore;
use kernel::{Actor, Fault};
use serde_json::{Value, json};
use sim::lab::Lab;
use std::collections::BTreeMap;
use std::sync::Arc;

const GUESS: &str = "Prices are whole pesos, so the cents can go.";
const RIGHT: &str = "Prices have cents. Never cut them.";

struct Shop {
    l: Lab,
    boss: Actor,
    files: Vec<(String, String)>,
    branches: usize,
}
impl Shop {
    fn new() -> Self {
        let mut l = Lab::new(Arc::new(MemStore::default()));
        let boss = l.boss.clone();
        l.push(&boss, "main", &[], &[("a", "1")]);
        Shop { l, boss, files: vec![("a".into(), "1".into())], branches: 0 }
    }
    fn ok(&mut self, op: &str, input: Value) -> Value {
        let boss = self.boss.clone();
        self.by(&boss, op, input)
    }
    fn by(&mut self, who: &Actor, op: &str, input: Value) -> Value {
        self.l.ask(who, op, input).unwrap_or_else(|f| panic!("{op}: {f:?}"))
    }
    fn ticket(&mut self, title: &str) -> String {
        let new = json!({ "team": "core", "title": title, "unrelated": true });
        self.ok("tickets.create", new)["id"].as_str().unwrap().to_owned()
    }
    /// A pull request that takes something for granted, with its ticket.
    fn pull(&mut self, who: &Actor, title: &str, guess: &str, merge: bool) -> (u64, String) {
        let ticket = self.ticket(title);
        self.by(who, "tickets.claim", json!({ "ticket": ticket }));
        let onto = self.l.tip("main").unwrap();
        self.files.push((format!("f{}", self.files.len()), title.into()));
        let all: Vec<(&str, &str)> = self.files.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
        self.branches += 1;
        let branch = format!("b{}", self.branches);
        let head = self.l.push(who, &branch, &[onto], &all);
        let new = json!({ "repo": self.l.repo, "branch": branch, "title": title, "description": "As asked.",
            "closes": [ticket], "unsure": { "assumed": [guess] } });
        let id = self.by(who, "pulls.create", new)["pull"]["id"].as_u64().unwrap();
        if merge {
            self.ok("pulls.merge", json!({ "pull": id, "head": head }));
        } else {
            self.files.pop();
        }
        (id, ticket)
    }
    fn rests(&mut self, who: &Actor, ask: Value) -> BTreeMap<String, Value> {
        let all = self.by(who, "corrections.same_belief", ask)["items"].clone();
        all.as_array().unwrap().iter().map(|x| (x["about"].as_str().unwrap().to_owned(), x.clone())).collect()
    }
}
fn refused(r: Result<Value, Fault>) -> String {
    match r.unwrap_err() {
        Fault::Refused(r) => r.message,
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_is_wrong_is_said_once_and_each_hears_it_where_it_stands() {
    let mut s = Shop::new();
    let [ada, ben] = ["Ada one", "Ben one"].map(|name| {
        let a = s.l.member(name, "agent", "write");
        s.ok("access.give", json!({ "place": "team:core", "to": { "member": a.member }, "level": "write" }));
        a
    });
    let (sum, sum_t) = s.pull(&ada, "Add up the order", GUESS, true);
    let (off, off_t) = s.pull(&ben, "Work out the discount", "Prices are whole pesos, so cents can go.", true);
    let (hours, _) = s.pull(&ben, "Show the hours", "The shop is closed on Mondays.", true);
    let (tip, tip_t) = s.pull(&ada, "Suggest a tip", GUESS, false);
    let bill = s.ticket("Print the bill");
    let held = s.by(&ben, "tickets.claim", json!({ "ticket": bill }));
    let epoch = held["ticket"]["hold"]["epoch"].as_u64().or(held["hold"]["epoch"].as_u64()).unwrap();
    s.by(&ben, "tickets.note", json!({ "ticket": bill, "epoch": epoch, "progress": "Half.", "assumed": [GUESS] }));

    let p = |n: u64| format!("pull:{n}");
    let t = |id: &str| format!("ticket:{id}");
    let ask = json!({ "about": p(sum), "guess": GUESS });
    let boss = s.boss.clone();
    let found = s.rests(&boss, ask.clone());
    let keys: Vec<&String> = found.keys().collect();
    assert_eq!(keys, [&p(sum), &p(off), &p(tip), &t(&bill)], "{found:?}");
    let stage = |k: &str| found[k]["stage"].as_str().unwrap().to_owned();
    assert_eq!([stage(&p(off)), stage(&p(tip)), stage(&t(&bill))], ["merged", "open", "at_work"]);
    assert!(found.values().all(|x| x.get("cannot").is_none() && x.get("came").is_none()), "{found:?}");
    let first = s.ok("corrections.same_belief", ask.clone());
    assert_eq!(first["items"][0]["about"], p(sum), "what was asked about comes first");
    assert!(first["choices"].as_array().unwrap().iter().any(|c| c["at"] == "everyone" && c["may"] == true));
    assert!(!first["choices"][0]["reaches"].as_array().unwrap().is_empty());

    // Only a person says it, only what was guessed there, and only for what rests on it.
    let right =
        |work: Value| json!({ "about": p(sum), "guess": GUESS, "text": RIGHT, "work": work, "keep": "everyone" });
    refused(s.l.ask(&ada, "corrections.set_right", right(json!([p(sum)]))));
    refused(s.l.ask(&boss, "corrections.same_belief", json!({ "about": p(sum), "guess": "Something else." })));
    let other = refused(s.l.ask(&boss, "corrections.set_right", right(json!([p(sum), p(hours)]))));
    assert!(other.contains("no longer rest on it"), "{other}");
    // Whoever can only read sees it and can put none of it right.
    let rea = Actor { in_person: true, ..s.l.member("Rea", "person", "read") };
    assert!(s.rests(&rea, ask.clone()).values().all(|x| x["cannot"] == true));
    let why = refused(s.l.ask(&rea, "corrections.set_right", right(json!([p(sum)]))));
    assert!(why.contains("cannot change these"), "{why}");

    s.l.now += 60_000;
    let c = s.ok("corrections.set_right", right(json!([p(sum), p(tip), t(&bill)])));
    assert_eq!((&c["state"], &c["guess"]), (&json!("holds"), &json!(GUESS)));
    // What merged is repaired by whoever made it, and says what was wrong.
    let again = s.ok("tickets.get", json!({ "ticket": sum_t }))["ticket"].clone();
    assert_eq!((again["category"] == "done", &again["assignee"]), (false, &json!(ada.member)));
    let doubt = s.ok("pulls.get", json!({ "pull": sum }))["unsure"][0]["settled"].clone();
    assert_eq!((&doubt["correction"], &doubt["ticket"]), (&json!(RIGHT), &json!(sum_t)));
    // What waits goes back, and its ticket asks for what is right, as does the one somebody is at.
    let doubt = s.ok("pulls.get", json!({ "pull": tip }))["unsure"][0]["settled"].clone();
    assert_eq!(doubt["correction"], RIGHT);
    for id in [&tip_t, &bill] {
        let asks = s.ok("tickets.get", json!({ "ticket": id }))["ticket"]["criteria"].clone();
        assert!(asks.as_array().unwrap().iter().any(|c| c["text"] == RIGHT), "{asks}");
    }
    // Whoever reads on is told that the guess is wrong, and does not read it as if it held.
    let reads = s.by(&ben, "tickets.context", json!({ "ticket": bill })).to_string();
    assert!(reads.contains(&format!("Took for granted, and a person said since that it is wrong: {GUESS}")), "{reads}");
    assert!(!reads.contains(&format!("Took for granted: {GUESS}")), "{reads}");
    // The one at work cannot finish before it read that.
    let done = json!({ "ticket": bill, "epoch": epoch });
    let told = refused(s.l.ask(&ben, "tickets.finish", done));
    assert!(told.contains("changed since"), "{told}");

    // The page of the correction says what came of each, and what nobody put right.
    let of = json!({ "correction": c["id"] });
    let came = |s: &mut Shop| -> BTreeMap<String, Value> {
        s.rests(&boss, of.clone()).into_iter().map(|(k, x)| (k, x["came"].clone())).collect()
    };
    let all = came(&mut s);
    let says = |all: &BTreeMap<String, Value>, k: String| all[&k].clone();
    assert_eq!(all.len(), 4, "{all:?}");
    assert_eq!([says(&all, p(sum)), says(&all, p(tip)), says(&all, t(&bill))], ["told", "told", "told"]);
    assert_eq!(says(&all, p(off)), Value::Null);
    assert_eq!(s.rests(&boss, of.clone())[&p(sum)]["ticket"], t(&sum_t));

    s.l.now += 60_000;
    s.by(&ben, "tickets.note", json!({ "ticket": bill, "epoch": epoch, "progress": "With cents." }));
    s.by(&ada, "tickets.claim", json!({ "ticket": sum_t }));
    let all = came(&mut s);
    assert_eq!([says(&all, p(sum)), says(&all, t(&bill))], ["at_it", "at_it"]);

    // The one that was left out is put right with the same correction, and only once.
    let more = json!({ "correction": c["id"], "text": RIGHT, "work": [p(off)] });
    let old = json!({ "correction": c["id"], "text": "What it said before.", "work": [p(off)] });
    let changed = refused(s.l.ask(&boss, "corrections.set_right", old));
    assert!(changed.contains("changed since you read it"), "{changed}");
    s.ok("corrections.set_right", more.clone());
    assert_ne!(s.ok("tickets.get", json!({ "ticket": off_t }))["ticket"]["category"], "done");
    refused(s.l.ask(&boss, "corrections.set_right", more));
    let all = came(&mut s);
    assert!(all.len() == 4 && all.values().all(|c| !c.is_null()), "{all:?}");

    // Said better later, each asks for the new words.
    s.ok("corrections.change", json!({ "correction": c["id"], "text": "Keep two digits of cents." }));
    for (id, n) in [(&tip_t, 1), (&bill, 1), (&sum_t, 1)] {
        let asks = s.ok("tickets.get", json!({ "ticket": id }))["ticket"]["criteria"].clone();
        let asks: Vec<&str> = asks.as_array().unwrap().iter().map(|c| c["text"].as_str().unwrap()).collect();
        assert_eq!((asks.len(), asks[0]), (n, "Keep two digits of cents."), "{id}");
    }
    let doubt = s.ok("pulls.get", json!({ "pull": tip }))["unsure"][0]["settled"].clone();
    assert_eq!(doubt["correction"], "Keep two digits of cents.");

    // Another that does the same later is found too, and after the correction was retired nobody is asked to be told.
    let (late, _) = s.pull(&ben, "Work out the tax", GUESS, false);
    assert_eq!(came(&mut s).get(&p(late)), Some(&Value::Null));
    s.ok("corrections.retire", json!({ "correction": c["id"], "why": "No cents after all." }));
    assert!(!came(&mut s).contains_key(&p(late)));
    refused(s.l.ask(
        &boss,
        "corrections.set_right",
        json!({ "correction": c["id"], "text": "Keep two digits of cents.", "work": [p(late)] }),
    ));
}

/// The opposite has nearly the same words. Whoever assumed that was right, and keeps what they did.
#[test]
fn whoever_assumed_the_opposite_is_left_alone() {
    let mut s = Shop::new();
    let ada = s.l.member("Ada one", "agent", "write");
    s.ok("access.give", json!({ "place": "team:core", "to": { "member": ada.member }, "level": "write" }));
    let guess = "Prices are whole pesos.";
    let (sum, _) = s.pull(&ada, "Add up the order", guess, true);
    let (not, _) = s.pull(&ada, "Work out the discount", "Prices are not whole pesos.", true);
    let (words, _) = s.pull(&ada, "Suggest a tip", "The prices are in whole pesos.", false);
    let boss = s.boss.clone();
    let found = s.rests(&boss, json!({ "about": format!("pull:{sum}"), "guess": guess }));
    let keys: Vec<&String> = found.keys().collect();
    assert_eq!(keys, [&format!("pull:{sum}"), &format!("pull:{words}")], "{not}: {found:?}");
    assert_eq!(found[&format!("pull:{words}")]["said"], "The prices are in whole pesos.");
    // Everyone who can read the pull request has read these words already.
    assert!(found.values().all(|x| x.get("shows").is_none()), "{found:?}");
}

/// What an agent remembers reaches every task it begins, so it is put right there too, only by those who may.
#[test]
fn an_agent_remembers_what_is_right_instead() {
    let mut s = Shop::new();
    let ada = s.l.member("Ada one", "agent", "write");
    s.ok("access.give", json!({ "place": "team:core", "to": { "member": ada.member }, "level": "write" }));
    let (sum, _) = s.pull(&ada, "Add up the order", GUESS, true);
    let text = "name = 'Helper'\ninstructions = 'Help.'\nmemory = true";
    let helper = s.ok("agents.save", json!({ "text": text }));
    let helper =
        helper["id"].as_str().or(helper["agent"]["id"].as_str()).unwrap_or_else(|| panic!("{helper}")).to_owned();
    let (agent, place) = (helper.clone(), format!("repo:{}", s.l.repo));
    s.l.system(move |tx| {
        for (n, text) in [GUESS, "The shop is closed on Mondays."].into_iter().enumerate() {
            let e = json!({ "id": format!("m{n}"), "agent": agent, "text": text, "untrusted": false, "run": "r",
                "sources": [{ "place": place }], "accepted": null, "corrected_by": null, "at": 1, "seq": n });
            tx.put(&serde_json::from_value::<agents::memory::Entry>(e)?)?;
        }
        Ok(Value::Null)
    })
    .unwrap();

    let (boss, about) = (s.boss.clone(), format!("agent:{helper}"));
    let ask = json!({ "about": format!("pull:{sum}"), "guess": GUESS });
    let found = s.rests(&boss, ask.clone())[&about].clone();
    assert_eq!((&found["stage"], &found["said"]), (&json!("remembered"), &json!(GUESS)));
    // Someone who can write in the repository, and so could teach it what came from there, cannot read a private one.
    let zoe = s.ok("access.add_member", json!({ "name": "Zoe", "kind": "person" }));
    let zoe = Actor::member(zoe["id"].as_str().unwrap(), "api");
    let repo = s.l.repo.clone();
    s.ok("code.set_visibility", json!({ "repo": repo, "visibility": "private", "confirm": "shop" }));
    refused(s.l.ask(&zoe, "corrections.same_belief", ask.clone()));

    // What cannot be changed is refused, and not written down as if it had been.
    let right = json!({ "about": format!("pull:{sum}"), "guess": GUESS, "text": RIGHT, "work": [about] });
    s.ok("code.set_visibility", json!({ "repo": repo, "visibility": "organization", "confirm": "shop" }));
    let rea = Actor { in_person: true, ..s.l.member("Rea", "person", "read") };
    assert_eq!(s.rests(&rea, ask.clone())[&about]["cannot"], true);
    let why = refused(s.l.ask(&rea, "corrections.set_right", right.clone()));
    assert!(why.contains("cannot change these") && why.contains(&about), "{why}");

    let c = s.ok("corrections.set_right", right);
    // Nobody said yet where to keep it for others.
    assert_eq!(c["state"], "proposed");
    let all = s.ok("agents.memory", json!({ "agent": helper }))["items"].clone();
    let mut all: Vec<&str> = all.as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap()).collect();
    all.sort_unstable();
    assert_eq!(all, [RIGHT, "The shop is closed on Mondays."]);
    let after = s.rests(&boss, json!({ "correction": c["id"] }));
    assert_eq!((&after[&about]["came"], &after[&format!("pull:{sum}")]["came"]), (&json!("done"), &Value::Null));
}
