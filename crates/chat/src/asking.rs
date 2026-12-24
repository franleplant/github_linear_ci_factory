//! How much an agent or a workflow asks of people, for whoever answers for it (NAV-14).

use crate::model::*;
use crate::spot;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

const WEEKS: u64 = 12;
const WEEK: u64 = 7 * 24 * 60 * 60_000;
/// More than this are not counted, and it says so.
const MOST: usize = 1000;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AskerIn {
    /// Who asked, such as `member:k3f9` or `workflow:k3f9`.
    pub by: String,
}
/// What became of the questions of the last 12 weeks.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Questions {
    pub asked: u64,
    /// A person or an agent chose an option.
    pub answered: u64,
    /// Settled by a standing answer, so nobody was asked.
    pub settled: u64,
    /// Nobody answered in time.
    pub expired: u64,
    /// Taken back, or whoever asked had ended.
    pub withdrawn: u64,
    pub open: u64,
    /// How long half of the answered ones waited at most, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waited: Option<u64>,
    /// How long the longest of the answered ones waited, in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub longest: Option<u64>,
    /// Answered ones that recommended an option.
    pub recommended: u64,
    /// Those of them where that option was chosen.
    pub followed: u64,
    /// There were more, and only the newest are counted.
    pub more: bool,
}

pub struct Count;
impl Operation for Count {
    const NAME: &'static str = "decisions.questions";
    const TITLE: &'static str = "How much it asks";
    const ABOUT: &'static str = "How many questions an agent or a workflow asked in the last 12 weeks, how long they waited, and how often the answer was the one it had recommended. Only questions that you can read are counted. To see them, use decisions.list.";
    type In = AskerIn;
    type Out = Questions;
}
impl Query for Count {
    fn run(v: &View, i: AskerIn) -> Result<Questions, Fault> {
        let since = v.now().saturating_sub(WEEKS * WEEK);
        let page = v.by::<Decision>("asker", &(&i.by,), None, MOST)?;
        let mut q = Questions { more: page.next.is_some(), ..Questions::default() };
        let mut waited = Vec::new();
        for d in page.items {
            // The newest come first.
            if d.asked_at < since {
                q.more = false;
                break;
            }
            if !spot::reads(v, &d)? {
                continue;
            }
            let d = d.at(v.now());
            q.asked += 1;
            match d.state {
                Outcome::Open => q.open += 1,
                Outcome::Expired => q.expired += 1,
                Outcome::Withdrawn => q.withdrawn += 1,
                Outcome::Answered if d.settled.is_some() => q.settled += 1,
                Outcome::Answered => {
                    q.answered += 1;
                    q.recommended += u64::from(d.recommended.is_some());
                    q.followed += u64::from(d.recommended.is_some() && d.recommended == d.chosen);
                    waited.push(d.closed_at.unwrap_or(d.asked_at).saturating_sub(d.asked_at));
                }
            }
        }
        waited.sort_unstable();
        q.waited = waited.get(waited.len().saturating_sub(1) / 2).copied();
        q.longest = waited.last().copied();
        Ok(q)
    }
}
