//! What pull requests ask of other areas. Areas do not depend on each other, so `crates/app`
//! fills these in. Each is read as the system, for deciding.

use crate::comments::Posted;
use crate::doubts::{Answer, AtEnd, Unaddressed};
use crate::model::Pull;
use code::model::Rule;
use kernel::*;
use objects::Oid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What the evidence on a pull request comes to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Evidence {
    /// What each branch rule still asks for, by the rule's identifier.
    pub unmet: BTreeMap<String, Vec<Unmet>>,
    /// The evidence that is on the pull request now.
    pub shown: Vec<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Unmet {
    /// A plain sentence.
    pub text: String,
    /// The operation that settles it, and what to give it.
    pub resolve: Option<(String, serde_json::Value)>,
    /// A person has to decide, such as whether a weakened check is all right. Otherwise the author
    /// has to supply something.
    pub needs_person: bool,
}

/// How the evidence of a pull request stands, in a few words (EV-2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "EvidenceInShort")]
pub struct InShort {
    /// Such as "4 of 5 claims supported, 1 failing".
    pub summary: String,
    /// There are claims, every one is supported and undisputed, and no check became weaker.
    pub good: bool,
}

/// Something else that has to be finished first.
#[derive(Clone, Debug, PartialEq)]
pub struct Wait {
    /// As events name it, such as `ticket:k3f9`.
    pub on: String,
    pub scope: Scope,
}

/// Which version of a pull request its evidence has to be about (MQ-2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum About {
    /// Its own version, or that merged with the branch as it is now.
    #[default]
    Merge,
    /// The same, and it also has to last through the merge queue.
    Queue,
    /// What the merge queue tested, apart from what carries over.
    Tested(Oid),
}

/// How comments become messages. Both act as whoever is acting, with what they may do.
#[derive(Clone, Copy)]
pub struct Chat {
    /// Posts to the discussion of a pull request. The last is the lines it is about, as an address.
    pub post: fn(&mut Tx, &str, &str, Option<String>) -> Result<Posted, Fault>,
    /// Changes what a message says.
    pub change: fn(&mut Tx, &str, &str) -> Result<(), Fault>,
}

/// Another change to know of before someone lets one go.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Beside {
    pub how: BesideHow,
    /// The number of the other one.
    pub pull: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BesideHow {
    /// It builds on the other one, and changes were asked for there.
    SentBack,
    /// Both change the same lines, and nobody has said which goes first.
    SameLines,
    /// Their tickets have nearly the same title, so they may do the same twice, each in its own way.
    SameWish,
    /// Their titles are only somewhat alike. Most such pairs are two of a kind.
    SomewhatAlike,
}

/// Why nobody may want a change any more.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LeftOver {
    /// In a sentence or two.
    pub what: String,
    /// It was given up, and nothing that is open needs it. Otherwise someone should look first.
    pub certain: bool,
    /// The branch that it can go into instead, if what it was built on was closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub into: Option<String>,
}
/// A change that waits for a person whom nobody asked.
pub struct Unasked {
    pub pull: Pull,
    /// Nothing is missing, so it merges once somebody merges it.
    pub merges: Option<Merges>,
}
/// How a change gets into its branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Merges {
    /// With `pulls.merge`.
    AtOnce,
    /// With `queue.add`.
    ThroughQueue,
}

type Enqueue = fn(&mut Tx, &Pull, &Actor) -> Result<(), Fault>;
#[derive(Clone, Copy)]
pub struct Others {
    /// The rules it gets ask for something on top for critical code only if this touches some.
    pub evidence: fn(&View, &Pull, &[Rule], About) -> Result<Evidence, Fault>,
    /// Told whenever something that a pull request's evidence depends on may have changed, so that how
    /// it stands can be worked out once and shown in lists.
    pub noted: fn(&mut Tx, &Pull) -> Result<(), Fault>,
    /// How its evidence stands, as far as whoever looks can see it. Nothing if it cannot be told.
    pub stands: fn(&View, &Pull) -> Result<Option<InShort>, Fault>,
    /// What it waits on through the tickets it closes (TKT-7).
    pub waits: fn(&View, &Pull) -> Result<Vec<Wait>, Fault>,
    /// Whether something about the work behind it was flagged, so that this version has to wait for a
    /// person (FAC-30). The flags, by their identifiers.
    pub flagged: fn(&View, &Pull) -> Result<Vec<String>, Fault>,
    /// The tests that failed on it, each with who stands behind it, as plain sentences for whoever is
    /// refused because of them (FAC-28).
    pub tests: fn(&View, &Pull) -> Result<Vec<String>, Fault>,
    /// Why this policy does not hold for whoever opened it, going by how their work turned out
    /// (FAC-35). A plain sentence, if it does not.
    pub outside: fn(&View, &crate::unattended::Policy, &Pull) -> Result<Option<String>, Fault>,
    /// Acceptance criteria of its tickets that no evidence addresses. Read as whoever looks.
    pub unaddressed: fn(&View, &Pull) -> Result<Vec<Unaddressed>, Fault>,
    /// What the agent that made it said when its work was over. Read as whoever looks.
    pub at_end: fn(&View, &Pull) -> Result<AtEnd, Fault>,
    /// Another change that it does not go together with, or that seems to do the same. Read as whoever looks.
    pub beside: fn(&View, &Pull) -> Result<Option<Beside>, Fault>,
    /// Whether there is one that whoever looks cannot see.
    pub beside_unseen: fn(&View, &Pull) -> Result<bool, Fault>,
    /// Why nobody may want it any more. Read as whoever looks.
    pub left_over: fn(&View, &Pull) -> Result<Option<LeftOver>, Fault>,
    /// Whether what an agent's change is for was cancelled, and no person said since that they want it. Then only a
    /// person has it merged. The same for everyone who asks.
    pub given_up: fn(&View, &Pull) -> Result<bool, Fault>,
    /// Which of its tickets an agent made ask for something else than a person had asked for, while no person agreed.
    /// The same for everyone who asks.
    pub reworded: fn(&View, &Pull) -> Result<Vec<String>, Fault>,
    /// Whether the agent that made it is not done yet, so that it may still say more.
    pub at_work: fn(&View, &Pull) -> Result<bool, Fault>,
    /// Changes that wait for a person whom nobody asked, made by agents that whoever looks answers for.
    pub unasked: fn(&View) -> Result<Vec<Unasked>, Fault>,
    /// Has the ticket say what a person said about an assumption. Acts as that person.
    pub answered: fn(&mut Tx, &Answer) -> Result<(), Fault>,
    /// The run that started a run, if one did.
    pub started_by: fn(&View, &str) -> Result<Option<String>, Fault>,
    /// Puts it in the merge queue, for whoever asked.
    pub enqueue: Option<Enqueue>,
    /// Whether someone else than this member wrote below a comment.
    pub replied: fn(&View, &str, &str) -> Result<bool, Fault>,
    /// Whether an agent in this run was told something that it has not read.
    pub has_unread: fn(&View, &str) -> Result<bool, Fault>,
    pub chat: Option<Chat>,
}
impl Default for Others {
    /// While nobody answers, no evidence is there.
    fn default() -> Self {
        Others {
            evidence: none_yet,
            stands: |_, _| Ok(None),
            noted: |_, _| Ok(()),
            tests: |_, _| Ok(vec![]),
            waits: |_, _| Ok(vec![]),
            flagged: |_, _| Ok(vec![]),
            outside: |_, _, _| Ok(None),
            unaddressed: |_, _| Ok(vec![]),
            at_end: |_, _| Ok(AtEnd::default()),
            beside: |_, _| Ok(None),
            beside_unseen: |_, _| Ok(false),
            left_over: |_, _| Ok(None),
            given_up: |_, _| Ok(false),
            reworded: |_, _| Ok(vec![]),
            at_work: |_, _| Ok(false),
            unasked: |_| Ok(vec![]),
            answered: |_, _| Ok(()),
            started_by: |_, _| Ok(None),
            enqueue: None,
            replied: |_, _, _| Ok(false),
            has_unread: |_, _| Ok(false),
            chat: None,
        }
    }
}
fn none_yet(_: &View, _: &Pull, rules: &[Rule], _: About) -> Result<Evidence, Fault> {
    let asks = rules.iter().filter(|r| r.rule.asks_evidence(true));
    let text = "This branch asks for evidence, and there is none yet.".to_owned();
    let unmet = asks.map(|r| (r.id.clone(), vec![Unmet { text: text.clone(), resolve: None, needs_person: false }]));
    Ok(Evidence { unmet: unmet.collect(), shown: vec![] })
}
pub(crate) fn others(v: &View) -> Result<Others, Fault> {
    v.service::<Others>().copied()
}
