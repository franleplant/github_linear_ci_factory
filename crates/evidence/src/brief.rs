//! What the evidence of several changes comes to, for lists of them, where nobody has opened one yet.

use crate::claims::change;
use crate::page;
use crate::standing::{self, Pool};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The most changes that one call answers about.
const MOST: usize = 50;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct BriefIn {
    /// Up to 50 changes, each named as for `evidence.view`, such as `pull:12`.
    pub on: Vec<String>,
}
/// What the evidence of one change comes to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "EvidenceBrief")]
pub struct Brief {
    pub on: String,
    /// How many claims it makes, with those of tickets that you cannot see.
    pub claims: u32,
    pub supported: u32,
    pub failing: u32,
    pub disputed: u32,
    /// Claims of tickets that you cannot see, so how they stand is not counted here.
    pub not_shown: u32,
    /// Checks that it removes, skips or loosens, and that nobody has accepted.
    pub weakened: u32,
    /// The same sentence as at the top of its evidence.
    pub summary: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Briefs {
    /// Those that you can see, in the order in which you asked.
    pub items: Vec<Brief>,
}
operation!(InShort: BriefIn => Briefs, "evidence.brief", "Evidence in short", "What the evidence of several changes comes to: how many claims each makes, how many of them are supported or fail, and how many checks it weakens. For lists, before you open one.");
impl Query for InShort {
    fn run(v: &View, i: BriefIn) -> Result<Briefs, Fault> {
        if i.on.len() > MOST {
            return Err(Fault::invalid("Ask about up to 50 changes at a time."));
        }
        let mut items = Vec::new();
        for on in i.on {
            match brief(v, &on) {
                Ok(b) => items.push(b),
                // One that is gone or hidden does not keep the others from being shown.
                Err(Fault::Refused(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(Briefs { items })
    }
}
fn brief(v: &View, on: &str) -> Result<Brief, Fault> {
    let c = change(v, on)?;
    let pool = Pool::open(v, &c)?;
    let paths = standing::paths(&pool)?;
    let claims = standing::of(v, &pool, &paths)?;
    let not_shown = standing::hidden(v, &c, &paths)?;
    let count = |f: &dyn Fn(&standing::Judged) -> bool| claims.iter().filter(|c| f(c)).count() as u32;
    Ok(Brief {
        claims: claims.len() as u32 + not_shown,
        supported: count(&|c| c.standing.supported),
        failing: count(&|c| c.standing.failing),
        disputed: count(&|c| c.state.disputed.is_some()),
        not_shown,
        weakened: page::warnings(v, &pool)?.iter().filter(|w| w.accepted.is_none()).count() as u32,
        summary: standing::summary(&claims, not_shown),
        on: on.to_owned(),
    })
}
