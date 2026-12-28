//! Documents: writing at once, comments that stay on their words, history, and passages that become
//! tickets (PLAN-11).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use files::store::Files;
use kernel::op::RefusalCode;
use kernel::store::MemStore;
use kernel::*;
use proptest::prelude::*;
use serde_json::{Value, json};
use sim::world;
use std::cell::Cell;
use std::sync::Arc;

struct Org {
    engine: Engine,
    owner: String,
    now: Cell<u64>,
}
impl Org {
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let owner = world::found(&engine, "r").owner;
        Org { engine, owner, now: Cell::new(10) }
    }
    fn at(&self, who: &Actor, op: &str, input: Value) -> Result<Value, Refusal> {
        world::ask(&self.engine, "r", who, op, input, None, self.now.get()).map(|r| r.output).map_err(|f| match f {
            Fault::Refused(r) => r,
            other => panic!("{op}: {other:?}"),
        })
    }
    fn ok(&self, op: &str, input: Value) -> Value {
        self.at(&Actor::member(&self.owner, "web"), op, input).unwrap_or_else(|r| panic!("{op}: {}", r.message))
    }
    fn no(&self, op: &str, input: Value) -> Refusal {
        self.at(&Actor::member(&self.owner, "web"), op, input).expect_err(op)
    }
    fn person(&self, name: &str) -> Actor {
        Actor::member(&text(&self.ok("access.add_member", json!({ "name": name, "kind": "person" }))["id"]), "web")
    }
    fn doc(&self, body: &str) -> String {
        text(&self.ok("documents.create", json!({ "title": "Plan", "team": "core", "text": body }))["id"])
    }
    fn get(&self, id: &str) -> Value {
        self.ok("documents.get", json!({ "document": id }))
    }
    fn text(&self, id: &str) -> String {
        text(&self.get(id)["document"]["text"])
    }
    /// The words each comment is on now.
    fn marked(&self, id: &str) -> Vec<String> {
        let d = self.get(id)["document"].clone();
        let chars: Vec<char> = text(&d["text"]).chars().collect();
        let place = |m: &Value, k: &str| usize::try_from(m[k].as_u64().unwrap()).unwrap();
        let marks = d["marks"].as_array().unwrap().iter();
        marks.map(|m| chars[place(m, "from")..place(m, "to")].iter().collect()).collect()
    }
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or_else(|| panic!("a text, not {v}")).into()
}

#[test]
fn an_edit_made_to_an_older_text_is_sent_again_after_taking_in_the_others() {
    let o = Org::new();
    let id = o.doc("one two");
    let put = |version: u64, at: usize, insert: &str| json!({ "document": id, "version": version, "puts": [{ "at": at, "insert": insert }] });
    assert_eq!(o.ok("documents.type", put(0, 0, "zero "))["version"], 1);
    let late = o.no("documents.type", put(0, 7, " three"));
    assert_eq!((late.code, late.detail["version"].clone()), (RefusalCode::Stale, json!(1)));
    let since = o.ok("documents.since", json!({ "document": id, "version": 0 }));
    assert_eq!(since["edits"][0]["puts"], json!([{ "at": 0, "remove": 0, "insert": "zero " }]));
    o.ok("documents.type", put(1, 12, " three"));
    assert_eq!(o.text(&id), "zero one two three");
    // Nothing outside the text, and nothing in an order that could be read two ways.
    assert_eq!(o.no("documents.type", put(2, 99, "x")).code, RefusalCode::Invalid);
    let twice =
        json!({ "document": id, "version": 2, "puts": [{ "at": 1, "insert": "a" }, { "at": 1, "insert": "b" }] });
    assert_eq!(o.no("documents.type", twice).code, RefusalCode::Invalid);
}

#[test]
fn a_comment_stays_on_its_words_and_can_be_settled() {
    let o = Org::new();
    let id = o.doc("The queue é is fast. The rest is not.");
    let c = o.ok("documents.comment", json!({ "document": id, "quote": "is fast", "text": "How fast?" }));
    o.now.set(20);
    // Counted in an older version, and still on the words that were chosen.
    o.ok(
        "documents.edit",
        json!({ "document": id, "replace": [{ "find": "The queue", "with": "Our whole merge queue" }] }),
    );
    o.ok("documents.comment", json!({ "document": id, "version": 0, "from": 21, "to": 29, "text": "What rest?" }));
    assert_eq!(o.marked(&id), ["is fast", "The rest"]);
    o.ok(
        "documents.edit",
        json!({ "document": id, "replace": [{ "find": "is fast.", "with": "is very fast." }], "append": "End" }),
    );
    assert_eq!(o.text(&id), "Our whole merge queue é is very fast. The rest is not.\n\nEnd\n");
    assert_eq!(o.marked(&id)[1], "The rest");

    // Taking the words out leaves the comment, with what it was about.
    o.ok(
        "documents.edit",
        json!({ "document": id, "replace": [{ "find": "Our whole merge queue é is very fast. ", "with": "" }] }),
    );
    assert_eq!(o.marked(&id), ["", "The rest"]);
    let comments = o.get(&id)["comments"].clone();
    assert_eq!(comments[0]["quote"], "is fast");

    // Whoever reads can comment and reply, and settle what is theirs, but not write.
    let bo = o.person("Bo");
    let reply = o.at(&bo, "documents.reply", json!({ "comment": c["id"], "text": "Ten a minute" })).unwrap();
    assert_eq!(reply["replies"][0]["text"], "Ten a minute");
    let not = |op: &str, input: Value| o.at(&bo, op, input).unwrap_err().code;
    assert_eq!(not("documents.resolve", json!({ "comment": c["id"], "resolved": true })), RefusalCode::Forbidden);
    assert_eq!(not("documents.edit", json!({ "document": id, "title": "Mine" })), RefusalCode::Forbidden);
    assert_eq!(o.at(&bo, "documents.get", json!({ "document": id })).unwrap()["can_write"], false);
    let his = o.at(&bo, "documents.comment", json!({ "document": id, "text": "Good" })).unwrap();
    o.at(&bo, "documents.resolve", json!({ "comment": his["id"], "resolved": true })).unwrap();
    o.ok("documents.resolve", json!({ "comment": c["id"], "resolved": true }));
    let listed = o.ok("documents.list", json!({ "team": "core" }));
    assert_eq!(listed["items"][0]["open_comments"], 1);
    // A reply opens it again.
    o.ok("documents.reply", json!({ "comment": c["id"], "text": "Are you sure?" }));
    assert_eq!(o.ok("documents.list", json!({}))["items"][0]["open_comments"], 2);
}

#[test]
fn a_passage_becomes_a_ticket_and_the_document_links_to_it() {
    let o = Org::new();
    let project = o.ok("projects.create", json!({ "name": "Speed", "teams": ["core"] }))["id"].clone();
    let made = o.ok(
        "documents.create",
        json!({ "title": "Spec", "project": project, "text": "# Todo\n\n- [ ] Measure it\n  twice\n- Ship\n" }),
    );
    let id = text(&made["id"]);
    let t = o.ok("documents.make_ticket", json!({ "document": id, "quote": "- [ ] Measure it\n  twice\n" }));
    let ticket = text(&t["id"]);
    assert_eq!((&t["title"], &t["project"], &t["team"]), (&json!("Measure it"), &project, &json!("core")));
    assert_eq!(t["description"], format!("- [ ] Measure it\n  twice\n\nFrom document:{id}"));
    assert_eq!(o.text(&id), format!("# Todo\n\n- [ ] Measure it\n  twice #{ticket}\n- Ship\n"));
    // From the ticket back to where it is described.
    let about = o.ok("documents.list", json!({ "about": format!("ticket:{ticket}") }));
    assert_eq!(about["items"][0]["id"], json!(id));
    o.ok("documents.archive", json!({ "document": id, "archived": true }));
    assert_eq!(o.ok("documents.list", json!({ "project": project }))["items"], json!([]));
    assert_eq!(o.no("documents.edit", json!({ "document": id, "append": "x" })).code, RefusalCode::Conflict);
}

#[test]
fn history_says_who_wrote_what_and_goes_back_exactly() {
    let o = Org::new();
    let id = o.doc("Start.");
    let bo = o.person("Bo");
    o.ok("access.add_to_team", json!({ "team": "core", "member": bo.member }));
    // More edits than are between two kept texts.
    for n in 0..130 {
        o.now.set(1000 + n);
        o.ok("documents.edit", json!({ "document": id, "append": format!("Line {n}") }));
    }
    let before = o.text(&id);
    o.now.set(2000);
    o.at(&bo, "documents.edit", json!({ "document": id, "replace": [{ "find": "Line 7\n", "with": "Seven\n" }] }))
        .unwrap();
    o.now.set(2000 + 11 * 60_000);
    o.at(&bo, "documents.edit", json!({ "document": id, "append": "Bye" })).unwrap();
    let h = o.ok("documents.history", json!({ "document": id }));
    let spans: Vec<_> =
        h["sittings"].as_array().unwrap().iter().map(|s| (s["from"].clone(), s["to"].clone())).collect();
    assert_eq!(spans, [(json!(131), json!(132)), (json!(130), json!(131)), (json!(0), json!(130))]);
    let runs = o.ok("documents.compare", json!({ "document": id, "from": 130, "to": 131 }));
    assert_eq!(
        (&runs[1], &runs[2]),
        (&json!({ "fate": "removed", "text": "Line 7\n" }), &json!({ "fate": "added", "text": "Seven\n" }))
    );

    let c = o.ok("documents.comment", json!({ "document": id, "quote": "Line 9\n", "text": "Why?" }));
    o.ok("documents.restore", json!({ "document": id, "version": 130 }));
    assert_eq!(o.text(&id), before);
    // Going back is an edit too, and leaves comments on their words.
    assert_eq!(o.get(&id)["document"]["version"], 133);
    assert_eq!(o.marked(&id), ["Line 9\n"], "{c}");
    o.ok("documents.restore", json!({ "document": id, "version": 0 }));
    assert_eq!(o.text(&id), "Start.");
}

#[test]
fn a_document_of_a_closed_team_stays_there() {
    let o = Org::new();
    o.ok("access.create_team", json!({ "handle": "quiet", "name": "Quiet", "visibility": "private" }));
    let id = text(
        &o.ok("documents.create", json!({ "title": "Secret", "team": "quiet", "text": "about ticket:abcde" }))["id"],
    );
    o.ok("documents.comment", json!({ "document": id, "text": "Hm" }));
    o.ok("documents.edit", json!({ "document": id, "append": "More" }));
    let bo = o.person("Bo");
    for (op, input) in [
        ("documents.get", json!({ "document": id })),
        ("documents.since", json!({ "document": id, "version": 0 })),
        ("documents.history", json!({ "document": id })),
        ("documents.compare", json!({ "document": id, "from": 0 })),
        ("documents.comment", json!({ "document": id, "text": "Hi" })),
    ] {
        assert_eq!(o.at(&bo, op, input).unwrap_err().code, RefusalCode::NotFound, "{op}");
    }
    for input in [json!({}), json!({ "about": "ticket:abcde" })] {
        assert_eq!(o.at(&bo, "documents.list", input).unwrap()["items"], json!([]));
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 40, ..ProptestConfig::default() })]
    /// Several writers who each have a copy, send in any order, and take in what they missed. In the
    /// end all copies are the same as the server's, and so is every version that can be looked up.
    #[test]
    fn every_copy_ends_up_the_same(steps in prop::collection::vec((0usize..3, 0usize..40, 0usize..4, "[aé😀 ]{0,3}"), 1..60)) {
        let o = Org::new();
        let id = o.doc("Some text to start with");
        let start: Vec<char> = "Some text to start with".chars().collect();
        let mut copies = vec![(0u64, start); 3];
        let mut versions = vec!["Some text to start with".to_owned()];
        let take_in = |copy: &mut (u64, Vec<char>)| {
            let since = o.ok("documents.since", json!({ "document": id, "version": copy.0 }));
            for e in since["edits"].as_array().unwrap() {
                for p in e["puts"].as_array().unwrap().iter().rev() {
                    let n = |k: &str| usize::try_from(p[k].as_u64().unwrap()).unwrap();
                    copy.1.splice(n("at")..n("at") + n("remove"), text(&p["insert"]).chars());
                }
                copy.0 += 1;
            }
        };
        for (who, at, remove, insert) in steps {
            let copy = &mut copies[who];
            loop {
                let at = at.min(copy.1.len());
                let remove = remove.min(copy.1.len() - at);
                let input = json!({ "document": id, "version": copy.0, "puts": [{ "at": at, "remove": remove, "insert": insert }] });
                match o.at(&Actor::member(&o.owner, "web"), "documents.type", input) {
                    Ok(done) if done["version"] == copy.0 => break,
                    Ok(_) => {
                        copy.1.splice(at..at + remove, insert.chars());
                        copy.0 += 1;
                        versions.push(copy.1.iter().collect());
                        break;
                    }
                    Err(r) => {
                        assert_eq!(r.code, RefusalCode::Stale);
                        take_in(copy);
                    }
                }
            }
        }
        for copy in &mut copies {
            take_in(copy);
            prop_assert_eq!(copy.1.iter().collect::<String>(), o.text(&id));
        }
        for (n, was) in versions.iter().enumerate() {
            let runs = o.ok("documents.compare", json!({ "document": id, "from": n }));
            let old: String = runs.as_array().unwrap().iter().filter(|r| r["fate"] != "added").map(|r| text(&r["text"])).collect();
            prop_assert_eq!(&old, was);
        }
    }
}

/// Agents change what people wrote, and the text looks the same afterwards. Whoever had read it is
/// shown that it changed and from which version on, and only they know what they have read.
#[test]
fn a_reader_is_shown_what_others_changed_since_and_a_person_stands_for_a_version() {
    let o = Org::new();
    let id = o.doc("A refund takes a week.");
    let agent =
        Actor::member(&text(&o.ok("access.add_member", json!({ "name": "Helper", "kind": "agent" }))["id"]), "mcp");
    o.ok("access.give", json!({ "place": "team:core", "to": { "member": agent.member }, "level": "write" }));
    let brief = |who: &Actor| o.at(who, "documents.list", json!({ "team": "core" })).unwrap()["items"][0].clone();
    let me = Actor::member(&o.owner, "web");

    // Whoever began it knows what it says, and what they write themselves is no news.
    o.ok("documents.edit", json!({ "document": id, "append": "Ask Tom." }));
    assert_eq!(o.get(&id).get("news"), None);
    assert_eq!(
        o.no("documents.check", json!({ "document": id, "version": 0, "right": true })).code,
        RefusalCode::Stale
    );
    let checked = o.ok("documents.check", json!({ "document": id, "version": 1, "right": true }));
    assert_eq!(checked["checked"]["by"]["member"], json!(o.owner));
    assert_eq!(
        (brief(&me)["still_checked"].clone(), brief(&me)["changed_since_read"].clone()),
        (json!(true), json!(false))
    );

    o.now.set(50);
    let change = json!({ "document": id, "replace": [{ "find": "a week", "with": "a day" }] });
    o.at(&agent, "documents.edit", change).unwrap();
    let news = o.get(&id)["news"].clone();
    assert_eq!((news["from"].clone(), news["at"].clone()), (json!(1), json!(50)));
    assert_eq!(news["by"][0]["member"], json!(agent.member));
    assert_eq!(
        (brief(&me)["still_checked"].clone(), brief(&me)["changed_since_read"].clone()),
        (json!(false), json!(true))
    );
    // Someone who never read it has nothing to compare with, and an agent stands for nothing.
    let bo = o.person("Bo");
    assert_eq!(o.at(&bo, "documents.get", json!({ "document": id })).unwrap().get("news"), None);
    assert_eq!((brief(&bo)["read"].clone(), brief(&bo)["by_person"].clone()), (json!(false), json!(true)));
    let stand = json!({ "document": id, "version": 2, "right": true });
    assert_eq!(o.at(&agent, "documents.check", stand.clone()).unwrap_err().code, RefusalCode::Forbidden);

    // What a program says for a person is kept with its name, and does not count.
    let through = Actor { client: Some("notes".into()), ..me.clone() };
    let said = o.at(&through, "documents.check", stand).unwrap();
    assert_eq!(
        (said["checked"]["by"]["client"].clone(), brief(&me)["still_checked"].clone()),
        (json!("notes"), json!(false))
    );

    // It never goes back, and never beyond what there is.
    for version in [99, 0] {
        o.ok("documents.mark_read", json!({ "document": id, "version": version }));
        assert_eq!(o.get(&id).get("news"), None);
    }
    o.at(&agent, "documents.edit", json!({ "document": id, "append": "Or ask Rosa." })).unwrap();
    assert_eq!(o.get(&id)["news"]["from"], 2);
}
