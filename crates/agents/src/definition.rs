//! What an agent is (FAC-1). Written as text in TOML, and this is the same thing as data, which
//! the form and other agents work with.
//!
//! ```toml
//! name = "Triage"
//! about = "Sorts new tickets"
//! model = "claude-opus-5-6"
//! tools = ["tickets.*"]
//! may = { write = ["team:core"] }
//! instructions = """
//! Read the ticket, look for others about the same thing, and say what you found.
//! """
//! ```

use crate::talk::Effort;
use kernel::{Caps, Scope};
use rules::access::Level;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use workflows::definition::{EVERYWHERE, Size, elsewhere};

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "AgentDefinition")]
pub struct Definition {
    pub name: String,
    /// What it is for, in a sentence.
    #[serde(default, skip_serializing_if = "is_default")]
    pub about: String,
    /// The model it thinks with, such as `claude-opus-5-6`. The organization's first one if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The model to use when the first one does not answer, or refuses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<String>,
    /// How much it thinks before it acts.
    #[serde(default, skip_serializing_if = "is_default")]
    pub effort: Effort,
    /// What it can use: operations such as `tickets.comment`, or `tickets.*` for a whole area. Tools of
    /// a connected service are written `@sentry.get_issue` or `@sentry.*`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub tools: Vec<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub may: May,
    /// Keeps what it learns for later tasks. Its sponsor, and whoever can read what that came from,
    /// can see, correct and remove it.
    #[serde(default, skip_serializing_if = "is_default")]
    pub memory: bool,
    /// The agents it can ask for help, by name. They work for it, and can do no more than it can.
    #[serde(default, skip_serializing_if = "is_default")]
    pub helpers: Vec<String>,
    /// What it can do on a machine of its own. It gets one only while it uses it.
    #[serde(default, skip_serializing_if = "is_default")]
    pub hands: Vec<Hand>,
    /// What that machine is like.
    #[serde(default, skip_serializing_if = "is_default")]
    pub machine: Machine,
    /// An agent program of the organization that does the work on the machine, in place of the
    /// built-in one. Its image is used then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub limits: Limits,
    /// How it should work. It reads this before every task.
    #[serde(default)]
    pub instructions: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "AgentHand")]
pub enum Hand {
    /// Read and search files.
    Read,
    /// Make and change files, and push them where it may write.
    Change,
    /// Run commands, and with them anything that the machine can do.
    Run,
    /// Use a browser, and see the pages it opens.
    Browse,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "AgentMachine")]
pub struct Machine {
    /// The container image with the programs it needs. The runner's own if left out. A workflow's
    /// step can name another.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub size: Size,
}

/// Where it can work. In a workflow it can do what both this and the workflow allow.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "AgentPermissions")]
pub struct May {
    /// Places it can read, such as `repo:site`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub read: Vec<Scope>,
    /// Places it can change.
    #[serde(default, skip_serializing_if = "is_default")]
    pub write: Vec<Scope>,
    /// Places it can manage, which few agents need.
    #[serde(default, skip_serializing_if = "is_default")]
    pub manage: Vec<Scope>,
    /// What it can still change after it has read something from outside that nobody accepted, when
    /// it was given a task directly: operations such as `tickets.comment`. In a workflow, that says.
    #[serde(default, skip_serializing_if = "is_default")]
    pub when_untrusted: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "AgentLimits")]
pub struct Limits {
    /// The most one task may cost. What the workflow's step says counts too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dollars: Option<f64>,
    /// The most all its tasks may cost in 30 days.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dollars_a_month: Option<f64>,
    /// How often it may ask its model in one task. 200 if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requests: Option<u64>,
}
/// In millionths. What is written is checked by [`problems`].
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn millionths(dollars: f64) -> u64 {
    (dollars.clamp(0.0, 1e9) * 1e6).round() as u64
}
impl Limits {
    pub fn requests(&self) -> u64 {
        self.requests.unwrap_or(200)
    }
}

impl Definition {
    /// The places it is given, with the highest level for each.
    pub fn places(&self) -> BTreeMap<Scope, Level> {
        let mut places = BTreeMap::new();
        for (list, level) in
            [(&self.may.read, Level::Read), (&self.may.write, Level::Write), (&self.may.manage, Level::Manage)]
        {
            for p in list.iter().filter(|p| p.0 != EVERYWHERE) {
                let has = places.entry(p.clone()).or_insert(Level::None);
                *has = (*has).max(level);
            }
        }
        // To use a tool of a connection, one has to be let in there.
        for t in self.tools.iter().filter_map(|t| t.strip_prefix('@')) {
            let name = t.split_once('.').map_or(t, |(name, _)| name);
            places.entry(Scope(format!("connection:{name}"))).or_insert(Level::Read);
        }
        places
    }
    /// Everything it is limited to, wherever it works.
    pub fn caps(&self) -> Caps {
        let mut operations: BTreeSet<String> = self.tools.iter().cloned().collect();
        // What Git does when it pushes. Where to is limited by its places.
        if self.hands.contains(&Hand::Change) {
            operations.extend(["code.receive", "code.push"].map(String::from));
        }
        Caps { elsewhere: elsewhere(&self.may.read), places: self.places().into(), operations: Some(operations) }
    }
}

/// Something wrong with a definition, and where.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentProblem")]
pub struct Problem {
    /// The line in the text, if it could not be read at all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    pub field: String,
    pub message: String,
}
pub fn read(text: &str) -> Result<Definition, Problem> {
    toml::from_str(text).map_err(|e: toml::de::Error| {
        let line = e.span().map(|s| text[..s.start.min(text.len())].matches('\n').count() + 1);
        Problem { line, field: String::new(), message: workflows::definition::sentence(e.message()) }
    })
}
pub fn write(d: &Definition) -> Result<String, String> {
    toml::to_string_pretty(d).map_err(|e| format!("This cannot be written as text: {e}."))
}

/// The most text its instructions may have.
const INSTRUCTIONS: usize = 100_000;

pub fn problems(d: &Definition, is_op: &dyn Fn(&str) -> bool, is_model: &dyn Fn(&str) -> bool) -> Vec<Problem> {
    let mut found = Vec::new();
    let mut say = |field: &str, message: String| found.push(Problem { line: None, field: field.into(), message });
    if d.name.trim().is_empty() || d.name.chars().count() > 60 {
        say("name", "A name has 1 to 60 characters.".into());
    }
    if d.about.chars().count() > 2000 {
        say("about", "This has up to 2,000 characters.".into());
    }
    if d.instructions.trim().is_empty() {
        say("instructions", "Say how it should work.".into());
    } else if d.instructions.len() > INSTRUCTIONS {
        say("instructions", "This has up to 100,000 characters.".into());
    }
    for (field, m) in [("model", &d.model), ("fallback", &d.fallback)] {
        if let Some(m) = m.as_ref().filter(|m| !is_model(m)) {
            say(field, format!("No connected provider has a model called {m}."));
        }
    }
    for (field, all) in [("tools", &d.tools), ("may.when_untrusted", &d.may.when_untrusted)] {
        for t in all.iter().filter(|t| !is_op(t)) {
            say(field, format!("There is no operation or area called {t}."));
        }
    }
    if d.helpers.iter().any(|h| h.trim().eq_ignore_ascii_case(d.name.trim())) {
        say("helpers", "An agent cannot help itself.".into());
    }
    if d.hands.is_empty() && d.machine != Machine::default() {
        say("machine", "It has no machine unless you say in hands what it can do there.".into());
    }
    for (field, n) in [("limits.dollars", d.limits.dollars), ("limits.dollars_a_month", d.limits.dollars_a_month)] {
        if n.is_some_and(|n| !(0.0..=1e6).contains(&n)) {
            say(field, "This goes from 0 to 1,000,000.".into());
        }
    }
    if d.limits.requests.is_some_and(|n| !(1..=2000).contains(&n)) {
        say("limits.requests", "This goes from 1 to 2,000.".into());
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    prop_compose! {
        fn any()(
            name in "\\PC{1,20}", about in "\\PC{0,20}", instructions in "(\\PC|\n){1,80}",
            model in proptest::option::of("[a-z0-9-]{1,10}"), tools in proptest::collection::vec("[a-z]{1,5}\\.\\*", 0..3),
            write in proptest::collection::vec("team:[a-z]{1,5}", 0..3), dollars in proptest::option::of(0u32..100),
        ) -> Definition {
            Definition {
                name, about, instructions, model, tools,
                may: May { write: write.into_iter().map(Scope).collect(), ..May::default() },
                limits: Limits { dollars: dollars.map(f64::from), ..Limits::default() },
                ..Definition::default()
            }
        }
    }
    proptest! {
        /// FAC-1: the form and the text show the same agent.
        #[test]
        fn text_and_data_say_the_same(d in any()) {
            prop_assert_eq!(read(&write(&d).unwrap()).unwrap(), d);
        }
    }

    #[test]
    fn mistakes_are_named() {
        let all = |t: &str| problems(&read(t).unwrap(), &|o| o == "tickets.*", &|_| false);
        assert!(all("name = 'A'\ninstructions = 'x'\ntools = ['tickets.*']").is_empty());
        let bad = all("name = ''\nmodel = 'gone'\ntools = ['x.y']\nlimits = { requests = 0 }");
        let fields: Vec<_> = bad.iter().map(|p| p.field.as_str()).collect();
        assert_eq!(fields, ["name", "instructions", "model", "tools", "limits.requests"]);
        assert_eq!(read("name = 'A'\nnope = 1").unwrap_err().line, Some(2));
    }
}
