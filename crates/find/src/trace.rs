//! How one thing came to be, and what came of it (NAV-8): from who asked for it to where it runs.
//!
//! Areas say what comes directly before and after one of their things. From where someone looks, the
//! trace goes back along what came before, and on along what came after, and never turns around. So
//! it holds everything that belongs to it, and not all that is connected to something in it.

use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// The parts of a trace, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "TraceStage")]
pub enum Stage {
    /// Who asked for it, and where.
    Request,
    Ticket,
    /// Automated work and checks.
    Run,
    PullRequest,
    Evidence,
    Merge,
    Release,
    Deployment,
}
/// How something in a trace stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TraceState {
    /// Nobody began on it.
    Waiting,
    Going,
    Good,
    Bad,
    /// It was called off, or never needed.
    Off,
}
/// Something in a trace.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TraceItem")]
pub struct Traced {
    pub stage: Stage,
    /// The object, such as `pull:12`.
    pub about: String,
    pub title: String,
    /// How it stands, in a few words.
    pub what: String,
    pub state: TraceState,
    /// Whoever did it. Absent if Plumbline did it by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Author>,
    /// Milliseconds since 1970.
    pub at: u64,
}

/// One thing, and what is directly around it.
#[derive(Default)]
pub struct Around {
    /// What it adds to a trace. One thing can be in several parts, as a merged pull request is.
    pub items: Vec<Traced>,
    pub before: Vec<String>,
    pub after: Vec<String>,
    /// It says something about these, and is no step of its own. Whoever looks at a check of a pull
    /// request wants the trace of the pull request.
    pub belongs_to: Vec<String>,
}
/// Reads one thing as whoever asks. Nothing if they cannot see it. `crates/app` fills it in.
pub struct Links(pub fn(&View, &str) -> Result<Option<Around>, Fault>);

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TraceIn")]
pub struct Which {
    /// Any object, such as `ticket:k3f9`, `pull:12` or `run:9x2c`.
    pub of: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Trace {
    /// In the order in which work goes: request, ticket, runs, pull request, evidence, merge,
    /// release, deployment. The oldest of each comes first.
    pub items: Vec<Traced>,
    /// There is more than fits. What is nearest to where you look is here.
    pub cut: bool,
}

/// How many things one trace goes through at most.
const MOST: usize = 200;

pub struct Show;
impl Operation for Show {
    const NAME: &'static str = "trace.show";
    const TITLE: &'static str = "Trace";
    const ABOUT: &'static str = "How one thing came to be and what came of it: who asked, the tickets, the runs, the pull requests, the evidence, the merge, and where it was released and deployed.";
    type In = Which;
    type Out = Trace;
}
impl Query for Show {
    fn run(v: &View, i: Which) -> Result<Trace, Fault> {
        let links = v.service::<Links>()?.0;
        let first = links(v, &i.of)?.ok_or_else(|| Fault::not_found("something to trace"))?;
        let from = if first.belongs_to.is_empty() { vec![i.of.clone()] } else { first.belongs_to.clone() };
        let mut known = BTreeMap::from([(i.of, first)]);
        let (mut items, mut cut) = (Vec::new(), false);
        let mut added = BTreeSet::new();
        // Whatever was found going back does not lead on again to all that came of it.
        for back in [true, false] {
            let mut next: VecDeque<String> = from.iter().cloned().collect();
            let mut seen: BTreeSet<String> = from.iter().cloned().collect();
            while let Some(at) = next.pop_front() {
                if !known.contains_key(&at) {
                    if known.len() == MOST {
                        cut = true;
                        break;
                    }
                    // They cannot see it, so it is not there for them, and neither is what is behind it.
                    known.insert(at.clone(), links(v, &at)?.unwrap_or_default());
                }
                let Some(a) = known.get(&at) else { continue };
                if added.insert(at) {
                    items.extend(a.items.iter().cloned());
                }
                let more = if back { &a.before } else { &a.after };
                next.extend(more.iter().filter(|m| seen.insert((*m).clone())).cloned());
            }
        }
        items.sort_by(|a, b| (a.stage, a.at, &a.about).cmp(&(b.stage, b.at, &b.about)));
        // Two things can lead to the same one.
        let mut shown = BTreeSet::new();
        items.retain(|i| shown.insert((i.stage, i.about.clone())));
        Ok(Trace { items, cut })
    }
}
