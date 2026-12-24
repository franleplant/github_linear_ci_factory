//! A model provider that needs no key, no account and no network, for tests and demos.
//!
//! It is not a model. It has prepared answers for some tasks, each written down as a part in
//! `parts/`, and says so when a task has none. It speaks both protocols that Plumbline uses, so what
//! is tested with it is the same code that reaches a real provider.
//!
//! It remembers nothing. Where a conversation stands is worked out from the conversation itself,
//! which every request holds in full, so the same request always gets the same answer.

pub mod part;
pub mod play;
pub mod wire;

/// Every part that comes with it: the name of its file, and its text. The last ones are for whatever
/// no other part is for, so the order counts.
pub const PARTS: &[(&str, &str)] = &[
    ("mechanic", include_str!("../parts/mechanic.toml")),
    ("builder", include_str!("../parts/builder.toml")),
    ("reviewer", include_str!("../parts/reviewer.toml")),
    ("planner", include_str!("../parts/planner.toml")),
    ("draft-workflow", include_str!("../parts/draft-workflow.toml")),
    ("draft-agent", include_str!("../parts/draft-agent.toml")),
    ("search", include_str!("../parts/search.toml")),
    ("answer", include_str!("../parts/answer.toml")),
    ("answer-nothing", include_str!("../parts/answer-nothing.toml")),
    ("new-ticket", include_str!("../parts/new-ticket.toml")),
    ("no-suggestion", include_str!("../parts/no-suggestion.toml")),
    ("retell", include_str!("../parts/retell.toml")),
    ("try-it", include_str!("../parts/try-it.toml")),
    ("any-agent", include_str!("../parts/any-agent.toml")),
    ("anything", include_str!("../parts/anything.toml")),
];

/// The parts that come with it.
pub fn parts() -> Result<Vec<part::Part>, String> {
    PARTS.iter().map(|(name, text)| part::read(name, text)).collect()
}
