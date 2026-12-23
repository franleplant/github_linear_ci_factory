use super::*;
use crate::definition::{Act, After, AgentStep, Definition, Input, Step, Trigger, read};
use kernel::access::Scope;
use proptest::prelude::*;
use proptest::sample::{Index, select};

const TEXT: &str = r#"# Keeps main healthy.
name = "Test every push"   # shown in lists
on = [{ event = "branch.moved", when = "event.data.branch == 'main'" }]

[limits]
minutes = 20 # it takes 8

# The tests come first.
[[steps]]
id = "test"
run = """
cargo test
"""
retries = 0

# Only if they fail.
[[steps]]
id = "tell"
after = "failure"
act = { op = "tickets.create", input = { team = "core", title = "Tests fail" } }

# What it needs.
[may]
write = [
  "team:core", # for the ticket
]
"#;
fn changed(change: impl FnOnce(&mut Definition)) -> String {
    let mut d = read(TEXT).unwrap();
    change(&mut d);
    let text = rewrite(TEXT, &d).unwrap();
    assert_eq!(read(&text).unwrap(), d);
    text
}

#[test]
fn only_what_changed_is_written_again() {
    assert_eq!(changed(|_| {}), TEXT);
    assert_eq!(changed(|d| d.limits.minutes = Some(30)), TEXT.replace("minutes = 20", "minutes = 30"));
    assert_eq!(changed(|d| d.name = "Main".into()), TEXT.replace("Test every push", "Main"));
    assert_eq!(changed(|d| d.steps[0].retries = 2), TEXT.replace("retries = 0", "retries = 2"));
    assert_eq!(changed(|d| d.steps[1].after = After::Any), TEXT.replace("\"failure\"", "\"any\""));
    assert_eq!(
        changed(|d| d.steps[1].act.as_mut().unwrap().input["team"] = "web".into()),
        TEXT.replace("team = \"core\"", "team = \"web\"")
    );
    assert_eq!(
        changed(|d| d.may.write.push(Scope::repo("site"))),
        TEXT.replace("\"team:core\", # for the ticket\n", "\"team:core\", # for the ticket\n  \"repo:site\",\n")
    );
}

#[test]
fn steps_move_with_what_was_written_about_them() {
    let text = changed(|d| {
        d.steps.swap(0, 1);
        let agent = AgentStep { agent: "Fixer".into(), task: "Fix it.".into(), dollars: None };
        d.steps.insert(1, Step { id: "fix".into(), agent: Some(agent), ..Step::default() });
    });
    let at = |t: &str| text.find(t).unwrap_or_else(|| panic!("{t} is gone from\n{text}"));
    let order = [
        "# Only if they fail.",
        "\"tell\"",
        "\"fix\"",
        "[steps.agent]",
        "# The tests come first.",
        "\"test\"",
        "# What it needs.",
    ];
    assert!(order.is_sorted_by_key(|t| at(t)), "{text}");
    let text = changed(|d| d.steps.truncate(1));
    assert!(!text.contains("Only if they fail") && text.contains("# The tests come first."), "{text}");
}

fn word() -> impl Strategy<Value = String> {
    prop_oneof![Just("a".to_owned()), Just("test".to_owned()), "[ -~\n\"'\\\\#é]{0,12}"]
}
fn json() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        word().prop_map(Value::from),
        (-5i64..5).prop_map(Value::from),
        any::<bool>().prop_map(Value::from)
    ];
    leaf.prop_recursive(3, 12, 3, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..3).prop_map(Value::from),
            prop::collection::btree_map(word(), inner, 0..3).prop_map(|m| Value::Object(m.into_iter().collect())),
        ]
    })
}
fn step() -> impl Strategy<Value = Step> {
    let what = prop_oneof![
        word().prop_map(|w| Step { run: Some(w), ..Step::default() }),
        (word(), word(), prop::option::of(0u8..9)).prop_map(|(agent, task, d)| Step {
            agent: Some(AgentStep { agent, task, dollars: d.map(f64::from) }),
            ..Step::default()
        }),
        (word(), json()).prop_map(|(op, input)| Step { act: Some(Act { op, input }), ..Step::default() }),
    ];
    let around = (
        word(),
        word(),
        prop::option::of(prop::collection::vec(word(), 0..3)),
        0u64..3,
        prop::collection::btree_map(word(), word(), 0..3),
    );
    (what, around, prop::option::of(json())).prop_map(|(s, (id, name, needs, retries, env), each)| Step {
        id,
        name,
        needs,
        retries,
        env,
        each,
        ..s
    })
}
fn definition() -> impl Strategy<Value = Definition> {
    let trigger =
        (word(), prop::option::of(word())).prop_map(|(e, when)| Trigger { event: Some(e), when, ..Trigger::default() });
    let input =
        (word(), prop::option::of(json())).prop_map(|(name, default)| Input { name, default, ..Input::default() });
    let lists =
        (prop::collection::vec(trigger, 0..3), prop::collection::vec(input, 0..3), prop::collection::vec(step(), 0..5));
    (
        word(),
        word(),
        lists,
        prop::collection::vec(word(), 0..3),
        prop::option::of(1u64..90),
        prop::collection::btree_map(word(), json(), 0..3),
    )
        .prop_map(|(name, about, (on, inputs, steps), reach, minutes, outputs)| {
            let mut d = Definition { name, about, on, inputs, steps, outputs, ..Definition::default() };
            d.may.reach = reach;
            d.limits.minutes = minutes;
            d
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]
    /// Whatever is changed into whatever else, the text says exactly the new workflow, and it is
    /// found by changing the old text, not by falling back to writing it anew.
    #[test]
    fn the_new_text_says_exactly_the_new_workflow(was in definition(), now in definition(), keep in any::<bool>(), i in any::<Index>()) {
        let text = toml::to_string_pretty(&was).unwrap();
        // Often most of the workflow stays, as when a person edits it.
        let mut to = if keep { Definition { steps: now.steps.clone(), ..was.clone() } } else { now };
        if keep {
            to.steps.extend(was.steps.iter().cloned());
            if !to.steps.is_empty() {
                let n = i.index(to.steps.len());
                to.steps.rotate_left(n);
            }
        }
        let new = toml::to_string_pretty(&to).unwrap();
        let direct = super::changed::<Definition>(&text, &to, &new).unwrap();
        prop_assert_eq!(read(&direct).map_err(|p| TestCaseError::fail(format!("{}\n{direct}", p.message)))?, to);
    }
    /// No comment is lost while the thing it is about is still there.
    #[test]
    fn comments_stay(minutes in 1u64..90, name in word(), order in select(vec![[0, 1], [1, 0]]), run in word()) {
        let text = changed(|d| {
            d.limits.minutes = Some(minutes);
            d.name = name;
            d.steps[0].run = Some(run);
            d.steps = order.iter().map(|i| d.steps[*i].clone()).collect();
        });
        for c in TEXT.lines().filter_map(|l| l.split_once("# ").map(|(_, c)| c)) {
            prop_assert!(text.contains(c), "{} is gone from\n{}", c, text);
        }
    }
}
