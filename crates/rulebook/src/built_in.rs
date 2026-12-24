//! The rules that come with Plumbline (FAC-28). Nobody set them, and nobody can change them here.
//! Refusals for them say the same in their own words, where they are enforced.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BuiltInRule {
    pub says: String,
    pub reason: String,
}
const ALL: &[(&str, &str)] = &[
    (
        "An agent can do no more than the person who answers for it.",
        "Otherwise anyone could get around their own limits by making an agent.",
    ),
    (
        "Only a person agrees to a rule, closes a flag, or gives an agent more freedom.",
        "Agents that could do that would decide themselves how closely they are watched.",
    ),
    (
        "Nobody's approval of their own change counts, and neither does that of an agent they answer for.",
        "A review is worth something only if someone else did it.",
    ),
    ("When nobody answers a question, that is never an approval.", "Silence can mean that nobody has seen it."),
    (
        "A run that read something private cannot write where others can read it, unless a person approves exactly that text.",
        "An agent does not reliably know what of it is private.",
    ),
    (
        "After an agent read something from outside, it does only what its workflow allows for that case.",
        "What it read may have been written to steer it.",
    ),
    (
        "A pause that an agent puts on a merge queue ends by itself.",
        "People should not have to find out that a program has stopped them for good.",
    ),
];
pub(crate) fn all() -> Vec<BuiltInRule> {
    ALL.iter().map(|(says, reason)| BuiltInRule { says: (*says).into(), reason: (*reason).into() }).collect()
}
