//! What the evidence of several changes comes to, for lists of them, where nobody has opened one yet.

use crate::position::{self, Position};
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
    #[serde(flatten)]
    pub stands: Position,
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
            // One that is gone or hidden does not keep the others from being shown.
            match position::of(v, &on) {
                Ok(Some(stands)) => items.push(Brief { on, stands }),
                Ok(None) | Err(Fault::Refused(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(Briefs { items })
    }
}
