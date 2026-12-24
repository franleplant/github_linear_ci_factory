//! The parts that come with the practice model fit the product as it is now, and the player goes
//! through a conversation the same way however often it is asked.
#![allow(clippy::unwrap_used)]

use practice::part::{Line, Part, read};
use practice::play::{Answer, Conversation, PATIENCE, answer};
use proptest::prelude::*;
use serde_json::{Value, json};
use std::path::Path;

fn part(text: &str) -> Vec<Part> {
    vec![read("part", text).unwrap()]
}
fn heard(all: &[&str]) -> Conversation {
    Conversation { tools: vec!["finish".into(), "use".into()], heard: all.iter().map(|t| (*t).into()).collect() }
}

/// Every operation that a part uses is there and takes what it is given, so that a change of the
/// product cannot leave the demo behind without anyone noticing.
#[test]
fn parts_use_operations_as_they_are() {
    let r = app::registry();
    let mut seen = 0;
    for p in practice::parts().unwrap() {
        let lines: Vec<&Line> = p.says.iter().chain(p.scenes.values().flatten()).collect();
        for (tool, input) in lines.iter().flat_map(|l| &l.uses) {
            if tool != "use" && tool != "suggest" {
                continue;
            }
            seen += 1;
            let name = input["operation"].as_str().unwrap();
            let op = r.ops.get(name).unwrap_or_else(|| panic!("{}: there is no {name}", p.name));
            let schema: Value = json!(op.input);
            let given = input["input"].as_object().unwrap();
            for field in given.keys() {
                assert!(schema.to_string().contains(&format!("\"{field}\":")), "{}: {name} takes no {field}", p.name);
            }
            for needed in schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                assert!(given.contains_key(needed), "{}: {name} needs {needed}", p.name);
            }
        }
    }
    assert!(seen > 20, "only {seen}");
}

/// The words by which a part is recognized are still in what the product tells its models.
#[test]
fn parts_are_recognized_by_words_of_the_product() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut told = String::new();
    for dir in ["agents/ready", "agents/src", "find/src", "exchanges/src"] {
        for f in std::fs::read_dir(crates.join(dir)).unwrap() {
            told += &std::fs::read_to_string(f.unwrap().path()).unwrap();
        }
    }
    // Long texts are broken into lines with a backslash at the end of each.
    let told: String = told.split("\\\n").enumerate().map(|(n, l)| if n == 0 { l } else { l.trim_start() }).collect();
    let mut seen = 0;
    for p in practice::parts().unwrap() {
        for w in &p.when {
            assert!(w.0.is_match(&told), "{}: nothing says {:?} any more", p.name, w.0.as_str());
            seen += 1;
        }
    }
    assert!(seen >= 10, "only {seen}");
}

const WAITS: &str = r#"
about = "x"
when = ["Do it"]
find.id = 'ticket (\w+)'
says = [
  { thought = "a", uses = [["use", { of = "<<id>>" }]], then = [{ heard = "other", scene = "other" }] },
  { until = "ready", find.n = 'n=(\d+)', uses = [["finish", { id = "<<id>>", n = "<<n|number>>" }]] },
]
scenes.other = [{ text = "Other." }]
"#;

#[test]
fn it_goes_on_waits_and_branches() {
    let p = part(WAITS);
    let first = answer(&p, &heard(&["Do it for ticket k3"]));
    assert_eq!(first.uses, [("use".into(), json!({ "of": "k3" }))]);
    // It asks for the same again until what it waits for is there.
    let waits = answer(&p, &heard(&["Do it for ticket k3", "no", "no"]));
    assert_eq!((waits.waited, &waits.uses), (2, &first.uses));
    let last = answer(&p, &heard(&["Do it for ticket k3", "no", "no", "ready n=12"]));
    assert_eq!(last.uses, [("finish".into(), json!({ "id": "k3", "n": 12 }))]);
    assert_eq!(answer(&p, &heard(&["Do it for ticket k3", "other"])).text, "Other.");
    // Said once more after the end, it repeats how it ended.
    let again = answer(&p, &heard(&["Do it for ticket k3", "ready n=12", "Someone wrote. ready"]));
    assert_eq!(again.uses, last.uses);
}

#[test]
fn it_says_so_when_it_cannot_go_on() {
    let p = part(WAITS);
    let failed = |a: Answer| {
        assert_eq!((a.uses[0].0.as_str(), &a.uses[0].1["outcome"]), ("finish", &json!("failed")), "{a:?}");
    };
    failed(answer(&p, &heard(&["Do it for ticket k3", "ready, without a number"])));
    let mut long = vec!["Do it for ticket k3"];
    long.extend(vec!["no"; PATIENCE as usize]);
    assert_eq!(answer(&p, &heard(&long)).waited, PATIENCE);
    long.push("no");
    failed(answer(&p, &heard(&long)));
    // Nothing is prepared for this at all.
    assert!(answer(&p, &heard(&["Something else"])).text.contains("no answer prepared"));
}

#[test]
fn a_command_keeps_what_only_looks_like_a_place() {
    let p = part("about = 'x'\nfind.id = 'ticket (\\w+)'\nsays = [{ text = \"cat >>a <<'E'\\n<<id>>\\nE\" }]");
    assert_eq!(answer(&p, &heard(&["ticket k3"])).text, "cat >>a <<'E'\nk3\nE");
}

#[test]
fn a_part_that_could_go_wrong_is_refused() {
    let wrong = |says: &str, why: &str| {
        let e = read("part", &format!("about = 'x'\n{says}")).unwrap_err();
        assert!(e.contains(why), "{e}");
    };
    wrong("says = [{ text = 'Hi <<who>>' }]", "not found before");
    wrong("says = [{ find.who = 'x', text = '<<who|louder>>' }]", "louder");
    wrong("says = []", "something to say");
    wrong("says = [{ thought = 'Hm.' }]", "says nothing");
    wrong("says = [{ text = 'a', then = [{ heard = 'x', scene = 'gone' }] }]", "no scene gone");
    wrong(
        "says = [{ text = 'a', then = [{ heard = 'x', scene = 'a' }] }]\nscenes.a = [{ text = 'b', then = [{ heard = 'x', scene = 'a' }] }]",
        "twice",
    );
}

proptest! {
    /// Whatever it hears, it gives an answer with every place filled in, and the same one each time.
    #[test]
    fn it_always_answers_and_always_the_same(
        which in 0usize..practice::PARTS.len(),
        heard in proptest::collection::vec("[ -~\n]{0,80}", 0..12),
        good in proptest::collection::vec(any::<bool>(), 12),
    ) {
        let parts = practice::parts().unwrap();
        let p = &parts[which];
        // Half of the time it hears something close to what it looks for.
        let useful = r#""text": "When I add the same tea twice" "became": ["k3"] "epoch": 4 pushed "id": 12 "head": "0123456789012345678901234567890123456789""#;
        let mut all = vec![p.when.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" ")
            + " mentioned in message m1 of the conversation c. Tickets go to the team tea, and the code is in the repository r1. ticket:k3 Review pull:7 proposal:p1 in the repository r1"];
        all.extend(heard.iter().zip(&good).map(|(h, g)| if *g { useful.to_owned() } else { h.clone() }));
        let c = Conversation { tools: vec!["use".into(), "run".into(), "edit".into(), "finish".into()], heard: all };
        let a = answer(&parts, &c);
        prop_assert!(!a.text.is_empty() || !a.uses.is_empty());
        let said = format!("{} {}", a.text, json!(a.uses));
        prop_assert_eq!(practice::play::put(&said, |_, _| "left".into()), said.clone(), "a place is left");
        prop_assert_eq!(answer(&parts, &c), a);
    }
}
