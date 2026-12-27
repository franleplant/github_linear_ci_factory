//! An agent that changed code shows that each acceptance criterion holds, or says that it could not
//! (FAC-12). It is told what is missing when it says that it is done. What it leaves out all the
//! same is written into how its work ended, by Plumbline and not by the agent.

use crate::quality::{Became, Change};
use crate::work::{self, Session};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What nothing shows on a change, though nobody said why.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Unproven {
    /// Such as `pull:12`.
    pub on: String,
    /// The claim of an acceptance criterion. Absent for the recording from before and after.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub claim: Option<String>,
}
/// Filled in by `crates/app`: what is owed on a change that someone made. Only claims that they can
/// see are named to them.
pub struct Owes(pub fn(&View, &str, &Actor) -> Result<Vec<Unproven>, Fault>);

/// How often an agent is told before its work ends without it.
const TIMES: u64 = 2;

/// What is owed on the open changes that this agent made in this run.
pub(crate) fn owed(v: &View, s: &Session) -> Result<Vec<Unproven>, Fault> {
    let (Some(owes), Some(me)) = (v.service::<Owes>().ok(), work::actor(v, s)?) else { return Ok(vec![]) };
    v.as_system("an agent is told what is missing on its own changes, and only what it can see", |v| {
        let mut out = Vec::new();
        for c in v.by::<Change>("run", &(&s.run,), None, usize::MAX)?.items {
            if c.agent.as_ref() == Some(&s.agent) && c.became == Became::Open {
                out.extend((owes.0)(v, &c.subject, &me)?);
            }
        }
        Ok(out)
    })
}
/// What to tell an agent that says it is done, if it is not to end yet.
pub(crate) fn first(s: &mut Session, owed: &[Unproven]) -> Option<String> {
    if owed.is_empty() || s.owing >= TIMES {
        return None;
    }
    s.owing += 1;
    let mut out = String::from("Not yet. You changed code, and nothing shows this:\n");
    for u in owed {
        out += &match &u.claim {
            Some(c) => format!("- Claim {c} on {}, an acceptance criterion.\n", u.on),
            None => format!("- How it looks before and after your change, on {}.\n", u.on),
        };
    }
    out += "For a claim, run a check that shows it and link it with evidence.link. evidence.view lists the tests that \
            your change brings under tests, with what to name each. For how it looks, record the same \
            steps before and after, and send both with evidence.submit. If you cannot, or a check has yet to run, say \
            so and why with evidence.not_shown. Then call finish again.";
    Some(out)
}
