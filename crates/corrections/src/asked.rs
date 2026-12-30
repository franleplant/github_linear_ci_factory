//! What one person asked of several agents in their reviews, each time in new words. It is found by
//! the words, so that they can say it once for all of them, and learn when a correction says it already.

use crate::against::says_the_same;
use crate::model::*;
use crate::ops::{CorrectionState, others, state};
use crate::told::{heard, told_at};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use trouble::heard::topics;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AskedBeforeIn {
    /// The work that you asked to be changed, such as `pull:12`, or the ticket that you opened again.
    pub about: String,
}
/// Another change of an agent, or a ticket that it had finished, for which the same was asked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AskedElsewhere {
    pub about: String,
    pub agent: String,
    /// Milliseconds since 1970.
    pub at: u64,
}
/// A correction that says it already.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SaidAlready {
    pub correction: String,
    pub state: CorrectionState,
    /// When the agent was told, if it is for many and the agent was.
    pub told: Option<u64>,
    /// It is for many, and the agent has yet to hear it, with the next thing it does here.
    pub unheard: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AskedBefore {
    /// What you asked for here and elsewhere too, in the words you used here.
    pub text: Option<String>,
    /// Where else in the last 28 days, the latest first.
    pub before: Vec<AskedElsewhere>,
    pub said: Option<SaidAlready>,
}
operation!(AskedAlready: AskedBeforeIn => AskedBefore, "corrections.asked_before", "What you asked for before", "Whether you asked for much the same in your reviews of other changes by agents, or when you opened tickets of theirs again, and whether a correction says it already. To say it once for all of them, use corrections.propose. It goes by the words, so it can miss some and be wrong.");
impl Query for AskedAlready {
    fn run(v: &View, i: AskedBeforeIn) -> Result<AskedBefore, Fault> {
        let places = v.service::<Places>()?;
        let Some(work) = (places.work)(v, &i.about)? else { return Ok(AskedBefore::default()) };
        let all = (places.asked)(v, &v.actor().member)?;
        let (here, elsewhere): (Vec<_>, Vec<_>) = all.into_iter().partition(|a| a.about == i.about);
        // "Thanks." twice is no wish.
        let says = |a: &&Asked| topics(&a.text).len() >= 2;
        let known = others(v, &work.agent, None)?;
        let mut best = AskedBefore::default();
        for a in here.iter().filter(says) {
            let mut seen = BTreeSet::new();
            let before: Vec<_> = elsewhere
                .iter()
                .filter(|b| says_the_same(&a.text, &b.text) && seen.insert(b.about.clone()))
                .map(|b| AskedElsewhere { about: b.about.clone(), agent: b.agent.clone(), at: b.at })
                .collect();
            let mut said = None;
            for c in &known {
                let counts = v.level(&c.place)? >= Level::Read && says_the_same(&a.text, &c.text);
                let state = if counts { state(v, c)? } else { CorrectionState::Gone };
                if matches!(state, CorrectionState::Holds | CorrectionState::Waits | CorrectionState::Proposed) {
                    let told = told_at(v, c, &work.agent)?;
                    let unheard = c.is_for_many() && !heard(v, c, &work.agent)?;
                    said = Some(SaidAlready { correction: c.id.clone(), state, told, unheard });
                    // One that holds says more than one that nobody agreed to.
                    if state == CorrectionState::Holds {
                        break;
                    }
                }
            }
            let more = (said.is_some(), before.len()) > (best.said.is_some(), best.before.len());
            if more {
                best = AskedBefore { text: Some(a.text.clone()), before, said };
            }
        }
        Ok(best)
    }
}
