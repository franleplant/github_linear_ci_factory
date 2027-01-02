//! What an operation answers says who did something, and through which program (ACC-5, ACC-11).

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The fields of an answer that name whoever did something.
fn says_who(name: &str) -> bool {
    name == "by" || name == "author" || name.ends_with("_by")
}
fn is_text(v: &Value) -> bool {
    v["type"] == "string" || v["type"].as_array().is_some_and(|a| a.contains(&"string".into()))
}
/// Walks a schema and adds each field that gives only a member's id, with the type it is in.
fn bare(all: &Value, v: &Value, within: &str, seen: &mut BTreeSet<String>, found: &mut BTreeSet<String>) {
    match v {
        Value::Object(o) => {
            if let Some(name) = o.get("$ref").and_then(Value::as_str).and_then(|r| r.strip_prefix("#/$defs/")) {
                if seen.insert(name.into()) {
                    bare(all, &all["$defs"][name], name, seen, found);
                }
                return;
            }
            let fields = o.get("properties").and_then(Value::as_object);
            for (name, field) in fields.into_iter().flatten() {
                // Beside the program it is whole.
                let whole =
                    ["by", "author"].contains(&name.as_str()) && fields.is_some_and(|f| f.contains_key("client"));
                if says_who(name) && is_text(field) && !whole {
                    found.insert(format!("{within}.{name}"));
                }
            }
            for (k, v) in o {
                if k != "$defs" {
                    bare(all, v, within, seen, found);
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|v| bare(all, v, within, seen, found)),
        _ => {}
    }
}

/// Fields that are called alike and do not say who did something, or for which no program can stand in.
const MEANS_SOMETHING_ELSE: &[(&str, &str)] = &[
    ("ActivityChange.asked_by", "The person an agent works for. Who did it, and through what, is beside it."),
    ("Actor.asked_by", "As above."),
    ("Actor.approved_by", "The person who approved it in Plumbline, in person."),
    ("Message.asked_by", "The person an agent works for."),
    ("MessageShown.asked_by", "As above."),
    ("Run.asked_by", "The person a run works for. `cause` has who started it, and through what."),
    ("PullRequest.asked_by", "The person the author works for."),
    ("Contributor.asked_by", "As above."),
    ("Alert.by", "Whose access the mention counts with. The message is beside it."),
    ("Message.deleted_by", "Screens say only whether that was the writer. The program is in the log."),
    ("MessageShown.deleted_by", "As above."),
    ("AccountInfo.made_by", "An organization that brings its own sign-in."),
    ("Member.created_by", "Decides what an agent may do to agents it made. The program is in the log."),
    ("LandedThing.by", "Whose work it is, and not who did something."),
    ("WishAstray.by", "As above."),
    ("Decision.replaced_by", "The decision that replaces it."),
    ("AnswerToYou.answered_by", "A name to read. The decision beside it says who, and through what."),
    ("Branch.decided_by", "A code host."),
    ("Brought.author", "What a commit says, which nobody checks."),
    ("Check.reported_by", "The outside service."),
    ("OutsideCheck.by", "The member whose reports count."),
    ("QueueStep.by", "The entry that overtook."),
    ("PausedHold.by", "The pause that stopped the clock."),
    ("FlagAccepted.by", "Only a person can, in person."),
    ("MergeCondition.by", "As above."),
    ("StandingAnswer.set_by", "As above."),
    ("StandingOut.set_by", "As above."),
    ("DecisionSettled.set_by", "As above."),
    ("RuleStep.agreed_by", "As above."),
    ("RuleBehind.agreed_by", "As above."),
    ("ApprovalAnswer.by", "As above."),
    ("ImportAccepted.by", "As above."),
    ("AgentTree.held_by", "The agent that is paused or gone, which did nothing here."),
    ("MadeByAgent.taken_by", "The open change that takes it back."),
    ("MadeByAgent.held_by", "Who works on the ticket now, which is nothing they did."),
    ("LastLook.by", "Only a person can, on screen."),
    ("WordUse.by", "Search keeps who wrote a text by member. The text it leads to says through what."),
    ("FoundItem.by", "What the other service calls them."),
];

#[test]
fn every_answer_that_says_who_did_something_can_say_through_which_program() {
    let mut found: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for op in app::registry().ops.values() {
        let schema = Value::from(op.output.clone());
        let mut here = BTreeSet::new();
        let within = schema["title"].as_str().unwrap_or("answer").to_owned();
        bare(&schema, &schema, &within, &mut BTreeSet::new(), &mut here);
        for f in here {
            found.entry(f).or_default().push(op.name);
        }
    }
    for &(field, _) in MEANS_SOMETHING_ELSE {
        assert!(found.remove(field).is_some(), "{field} is not a bare name any more, so take it off the list");
    }
    assert!(found.is_empty(), "These give only a member. Keep a `kernel::Author` instead: {found:#?}");
}
