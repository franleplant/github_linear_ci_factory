//! What reached the inbox of an agent that works elsewhere, and that it was not told yet. Nothing rings
//! where it runs, and it may not think of asking, so it hears of it with the next answer it gets (FAC-8).

use crate::model::{Item, Kind, Line, Why, operation};
use crate::ops::{Nothing, me, seen};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How far an agent was told what is in its inbox.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Told {
    pub member: String,
    pub seq: u64,
}
impl Record for Told {
    const TABLE: &'static str = "inbox_heard";
    type Key = String;
    fn key(&self) -> String {
        self.member.clone()
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
}

/// So much is told at once. The rest is in the inbox.
const MOST: usize = 5;
/// So far down is looked for what is new.
const LOOKS: usize = 100;

/// One thing that you were not told yet. What people wrote is not in it, only where to read it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct NotTold {
    /// The object, such as `ticket:CORE-7` or `conversation:…`.
    pub about: String,
    /// What happened, in one sentence.
    pub what: String,
    /// Whoever did it. Absent if Plumbline did it by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Author>,
    /// What they are called.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// It was a person who answers for you.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub answers_for_you: bool,
    /// Milliseconds since 1970.
    pub at: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AllNotTold {
    /// Newest first.
    pub items: Vec<NotTold>,
    /// How much more is new, and only in `inbox.list`.
    pub more: usize,
    /// Give this to `inbox.heard` once you read them.
    pub seen: u64,
}
fn is_meant_for_them(l: &Line) -> bool {
    !matches!(l.why, Why::Follows(_)) && l.kind != Kind::News
}
operation!(Untold: Nothing => AllNotTold, "inbox.untold", "What you were not told yet", "What came into your inbox and is meant for you, and that you have not said you heard: a message from a person, a ticket that you were given or that has to wait again. For agents, and empty for people. With MCP it comes with the next answer by itself.");
impl Query for Untold {
    fn run(v: &View, _: Nothing) -> Result<AllNotTold, Fault> {
        let me = me(v)?;
        let mut all = AllNotTold { items: vec![], more: 0, seen: 0 };
        let Some(agent) = v.get::<Member>(&me)?.filter(Member::is_agent) else { return Ok(all) };
        let told = v.get::<Told>(&me)?.map_or(0, |t| t.seq);
        all.seen = told;
        let mut new = Vec::new();
        for item in v.by::<Item>("open", &(&me,), None, LOOKS)?.items {
            for l in item.lines.into_iter().filter(|l| l.open && l.seq > told && is_meant_for_them(l)) {
                all.seen = all.seen.max(l.seq);
                if v.level(&l.place)? >= Level::Read {
                    new.push((item.about.clone(), l));
                }
            }
        }
        new.sort_by_key(|(_, l)| std::cmp::Reverse(l.seq));
        all.more = new.len().saturating_sub(MOST);
        let person = kernel::access::person_behind(v, &agent.id)?;
        for (about, l) in new.into_iter().take(MOST) {
            let who = l.by.as_ref().map(|a| v.get::<Member>(&a.member)).transpose()?.flatten();
            all.items.push(NotTold {
                about,
                what: l.what,
                answers_for_you: who.as_ref().is_some_and(|m| person.as_ref() == Some(&m.id)),
                by: l.by,
                name: who.map(|m| m.name),
                at: l.at,
            });
        }
        Ok(all)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HeardIn {
    /// `seen` of `inbox.untold` as you read it.
    pub seen: u64,
}
operation!(Heard: HeardIn => AllNotTold, "inbox.heard", "Say what you were told", "Says that you read what `inbox.untold` had, so that it is not told again. It stays in your inbox. Answers with what came since. With MCP this happens by itself.");
impl Command for Heard {
    fn run(tx: &mut Tx, i: HeardIn) -> Result<AllNotTold, Fault> {
        let me = me(tx)?;
        let known = seen(tx)?;
        if tx.get::<Told>(&me)?.is_none_or(|t| t.seq < i.seen) {
            // Never past what is in the inbox, or something would never be told.
            let told = Told { member: me, seq: i.seen.min(known) };
            tx.as_system("what it was told is its own, also if it may write nowhere", |tx| tx.put(&told))?;
        }
        Untold::run(tx, Nothing {})
    }
}
