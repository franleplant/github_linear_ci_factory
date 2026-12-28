//! From a fault that customers report to the version and the change that brought it (CI-13, PLAN-17).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kernel::store::MemStore;
use kernel::{Actor, Fault};
use objects::Oid;
use serde_json::{Value, json};
use sim::lab::Lab;
use std::sync::Arc;

struct Shop {
    l: Lab,
    boss: Actor,
    /// The first version that went out, and the one after it.
    versions: [Oid; 2],
    fee: u64,
    dark: u64,
}
impl Shop {
    fn ok(&mut self, op: &str, input: Value) -> Value {
        let boss = self.boss.clone();
        self.l.ask(&boss, op, input).unwrap()
    }
    /// A pull request by the agent that adds a file to everything there is, merged.
    fn merge(l: &mut Lab, (by, boss): (&Actor, &Actor), title: &str, text: &str, files: &[(&str, &str)]) -> u64 {
        let onto = l.tip("main").unwrap();
        let branch = format!("work-{}", files.len());
        let head = l.push(by, &branch, &[onto], files);
        let new = json!({ "repo": l.repo, "branch": branch, "title": title, "description": text, "unsure": {} });
        let made = l.ask(by, "pulls.create", new).unwrap()["pull"]["id"].as_u64().unwrap();
        l.ask(boss, "pulls.merge", json!({ "pull": made, "head": head })).unwrap();
        made
    }
    fn new() -> Self {
        let mut l = Lab::new(Arc::new(MemStore::default()));
        let (boss, ada) = (l.boss.clone(), l.ada.clone());
        let first = l.push(&boss, "main", &[], &[("a", "1")]);
        let fee = "Adds the fee to the total when someone pays by card.";
        let fee = Self::merge(&mut l, (&ada, &boss), "Take a fee for cards", fee, &[("a", "1"), ("pay", "2")]);
        let looks = [("a", "1"), ("pay", "2"), ("look", "3")];
        let dark = Self::merge(&mut l, (&ada, &boss), "Offer a dark look", "As asked.", &looks);
        let versions = [first, l.tip("main").unwrap()];
        Shop { l, boss, versions, fee, dark }
    }
    /// Says that both versions ran in production, the second one now.
    fn deploy(&mut self) {
        let place = format!("repo:{}", self.l.repo);
        let by = json!({ "member": self.boss.member });
        let now = self.l.now;
        let made = |n: usize, state: &str, commit: &Oid, before: Value| {
            json!({
                "id": format!("d{n}"), "place": place, "target": "production", "state": state, "run": "r", "at": 0,
                "step": "s", "workflow": "w", "version": 1, "name": "Shop", "given": null, "urgent": false,
                "contents": { "repo": self.l.repo, "commit": commit }, "asked_by": by, "parts": [100], "done": 1,
                "next": "part", "created_at": now, "created_seq": n, "began_at": now, "live_at": now, "previous": before,
            })
        };
        let all =
            [made(1, "replaced", &self.versions[0], Value::Null), made(2, "live", &self.versions[1], json!("d1"))];
        let target = json!({ "place": place, "name": "production", "policy": {}, "live": "d2" });
        self.l
            .system(move |tx| {
                for d in &all {
                    tx.put(&serde_json::from_value::<workflows::deploy::Deployment>(d.clone())?)?;
                }
                tx.put(&serde_json::from_value::<workflows::deploy::Target>(target.clone())?)?;
                Ok(Value::Null)
            })
            .unwrap();
    }
    fn bug(&mut self, title: &str) -> String {
        let new = json!({ "team": "core", "title": title, "type": "bug", "unrelated": true });
        self.ok("tickets.create", new)["id"].as_str().unwrap().to_owned()
    }
    fn causes(&mut self, ticket: &str) -> Value {
        self.ok("tickets.causes", json!({ "ticket": ticket }))
    }
}
fn refused(r: Result<Value, Fault>) -> String {
    match r {
        Err(Fault::Refused(r)) => r.message,
        other => panic!("not refused: {other:?}"),
    }
}

/// CI-13, PLAN-17: what went out before the report is named with its likely change first and the words
/// they share, what went out later is not, and saying which one it was shows on both.
#[test]
fn a_fault_leads_to_the_version_and_the_change_that_brought_it() {
    let mut s = Shop::new();
    let (fee, dark) = (s.fee, s.dark);
    let early = s.bug("Card payments show the wrong total");
    s.l.now += 10;
    s.deploy();
    assert_eq!(s.causes(&early)["went_out"], json!([]), "it was there before that version");

    s.l.now += 10;
    let bug = s.bug("Card payments show the wrong total");
    let found = s.causes(&bug);
    let out = found["went_out"].as_array().unwrap();
    assert_eq!(out.len(), 1, "{found}");
    assert_eq!((&out[0]["deployment"], &out[0]["can_go_back"]), (&json!("d2"), &json!(true)));
    let pulls: Vec<&Value> = out[0]["changes"].as_array().unwrap().iter().collect();
    assert_eq!(pulls.len(), 2);
    assert_eq!(pulls[0]["pull"], format!("pull:{fee}"));
    assert_eq!(pulls[0]["words"], json!(["card", "total"]));
    assert_eq!((&pulls[0]["can_revert"], &pulls[1]["words"]), (&json!(true), &json!([])));
    assert_eq!(found.get("cause"), None);

    // Someone says that it was the other one, and then that it was not.
    s.ok("tickets.name_cause", json!({ "ticket": bug, "pull": dark }));
    let cause = s.causes(&bug)["cause"].clone();
    assert_eq!(cause["change"]["pull"], format!("pull:{dark}"));
    assert_eq!(cause["said_by"]["member"], s.boss.member);
    assert_eq!(s.ok("tickets.brought_by", json!({ "pull": dark }))["tickets"], json!([format!("ticket:{bug}")]));
    s.ok("tickets.name_cause", json!({ "ticket": bug, "pull": dark, "not": true }));
    assert_eq!(s.causes(&bug).get("cause"), None);

    // Taking a change back for this ticket says as much, without anyone saying it.
    let back = json!({ "pull": fee, "reason": "The total is wrong.", "closes": [bug] });
    let back = s.ok("pulls.revert", back)["pull"]["id"].as_u64().unwrap();
    let cause = s.causes(&bug)["cause"].clone();
    assert_eq!((&cause["change"]["pull"], cause.get("said_by")), (&json!(format!("pull:{fee}")), None));
    assert_eq!(
        (&cause["change"]["revert"], &cause["change"]["can_revert"]),
        (&json!(format!("pull:{back}")), &json!(false))
    );
    assert_eq!(s.ok("tickets.brought_by", json!({ "pull": fee }))["tickets"], json!([format!("ticket:{bug}")]));
}

/// Where nothing is deployed, the released versions say when people got it.
#[test]
fn a_released_version_counts_where_nothing_is_deployed() {
    let mut s = Shop::new();
    let repo = s.l.repo.clone();
    s.ok(
        "code.create_release",
        json!({ "repo": repo, "tag": "v1.0.0", "title": "One", "notes": "", "at": s.versions[0] }),
    );
    s.ok("code.create_release", json!({ "repo": repo, "tag": "v1.1.0", "title": "Two", "notes": "", "at": "main" }));
    let bug = s.bug("Card payments show the wrong total");
    let found = s.causes(&bug);
    assert_eq!(found["went_out"][0]["tag"], "v1.1.0", "{found}");
    assert_eq!(found["went_out"][0]["changes"][0]["pull"], format!("pull:{}", s.fee));
    assert_eq!(found["went_out"][0]["can_go_back"], false);
}

/// Who may say it, and that nobody learns of code that they cannot see.
#[test]
fn only_those_who_can_write_say_what_brought_it() {
    let mut s = Shop::new();
    s.deploy();
    let (fee, boss) = (s.fee, s.boss.clone());
    let bug = s.bug("Card payments show the wrong total");
    let reader = s.l.member("Rea", "person", "read");
    let said = refused(s.l.ask(&reader, "tickets.name_cause", json!({ "ticket": bug, "pull": fee })));
    assert!(!said.is_empty());
    assert_eq!(s.l.ask(&reader, "tickets.causes", json!({ "ticket": bug })).unwrap()["can_name"], false);
    let open = refused(s.l.ask(&boss, "tickets.name_cause", json!({ "ticket": bug, "pull": 999 })));
    assert_eq!(open, "There is no such merged pull request here, or you do not have access to it.");
    let none = refused(s.l.ask(&boss, "tickets.name_cause", json!({ "ticket": bug, "pull": fee, "not": true })));
    assert_eq!(none, "Nobody said that this pull request brought it.");

    // A person who cannot see the repository.
    let olga = s.ok("access.add_member", json!({ "name": "Olga", "kind": "person" }));
    let out = Actor::member(olga["id"].as_str().unwrap(), "api");
    let repo = s.l.repo.clone();
    s.ok("code.set_visibility", json!({ "repo": repo, "visibility": "private", "confirm": "shop" }));
    let sees = s.l.ask(&out, "tickets.causes", json!({ "ticket": bug })).unwrap();
    assert_eq!(sees["went_out"], json!([]));
}
