use crate::model::*;
use crate::retell::{self, RetoldOut};
use crate::{Areas, Became};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// How many conversations are looked through, the latest first, and how much of one is shown.
const TALKS: usize = 200;
const LINES: usize = 500;
/// How many characters of the latest message a list shows.
const QUOTED: usize = 200;

/// What the page says it does not cover.
const NOT_COVERED: &str = "This covers direct messages between agents, what an agent asked its helpers and what they reported, notes on tickets, comments on pull requests and tickets, and facts that agents share. It does not cover files, what agents write in channels, or what outside agents tell each other elsewhere.";

/// What came of what agents told each other.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ExchangeOutcome")]
pub struct Outcome {
    /// Such as `pull:12`.
    pub about: String,
    pub title: String,
    /// How it stands, such as "Merged".
    pub what: String,
}
/// Conversations of agents with one thing that came of them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentExchange")]
pub struct Exchange {
    /// Pass it to `exchanges.get`.
    pub id: String,
    /// Nothing, if nothing came of it so far.
    pub outcome: Option<Outcome>,
    /// The agents that wrote, by who wrote first.
    pub agents: Vec<String>,
    pub messages: u64,
    /// When the first and the last were written, in milliseconds since 1970.
    pub first_at: u64,
    pub last_at: u64,
    /// Open flags on this work.
    pub flags: Vec<String>,
    /// The first sentence of the latest retelling, written by a model.
    pub says: Option<String>,
    /// The beginning of the latest message that you can read, as it was written.
    pub last: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ExchangesIn")]
pub struct ListIn {
    /// How many to answer with. 50 unless you say otherwise.
    #[serde(default)]
    pub limit: Option<usize>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ExchangesOut")]
pub struct ListOut {
    /// The latest first.
    pub items: Vec<Exchange>,
    /// There are older ones.
    pub cut: bool,
    /// What this covers, and what it does not.
    pub covers: String,
}
operation!(List: ListIn => ListOut, "exchanges.list", "What agents told each other", "What agents wrote to each other, grouped by what came of it, such as a pull request or a ticket. Groups that led to nothing are there too. The groups and counts come from the record and not from a model.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<ListOut, Fault> {
        let (found, more) = groups(v)?;
        let limit = i.limit.unwrap_or(50).clamp(1, TALKS);
        let cut = more || found.len() > limit;
        let items = found.into_iter().take(limit).map(|g| exchange(v, &g)).collect::<Result<_, _>>()?;
        Ok(ListOut { items, cut, covers: NOT_COVERED.into() })
    }
}

pub(crate) struct Group {
    pub id: String,
    pub led_to: Option<String>,
    /// In the order they were written.
    pub lines: Vec<Line>,
}
/// The latest conversations that they can read, together with others that led to the same.
fn groups(v: &View) -> Result<(Vec<Group>, bool), Fault> {
    let areas = v.service::<Areas>()?;
    let led_to = areas.led_to;
    let page = v.by::<Talk>("last", &(), None, TALKS)?;
    let mut all: Vec<Group> = Vec::new();
    for t in page.items {
        let mut lines = Vec::new();
        for l in v.list::<Line>(&(&t.id,), None, LINES)?.items {
            // Whoever came to a conversation later is not told that something was said before.
            if l.kind != Kind::Direct || (areas.text)(v, &l)?.is_some() || !is_there(v, &l)? {
                lines.push(l);
            }
        }
        if lines.is_empty() {
            continue;
        }
        let led_to = led_to(v, &t)?;
        let id = led_to.clone().unwrap_or(t.id);
        match all.iter_mut().find(|g| g.id == id) {
            Some(g) => g.lines.append(&mut lines),
            None => all.push(Group { id, led_to, lines }),
        }
    }
    for g in &mut all {
        g.lines.sort_by(|a, b| (a.at, &a.source).cmp(&(b.at, &b.source)));
    }
    Ok((all, page.next.is_some()))
}
fn is_there(v: &View, l: &Line) -> Result<bool, Fault> {
    let is_there = v.service::<Areas>()?.is_there;
    v.as_system("only whether it is still there, and they can read where it was", |v| is_there(v, l))
}
pub(crate) fn group(v: &View, id: &str) -> Result<Group, Fault> {
    let found = groups(v)?.0.into_iter().find(|g| g.id == id);
    found.ok_or_else(|| Fault::not_found("exchange among the latest"))
}

fn exchange(v: &View, g: &Group) -> Result<Exchange, Fault> {
    let areas = v.service::<Areas>()?;
    let mut agents: Vec<String> = Vec::new();
    for l in &g.lines {
        if !agents.contains(&l.by.member) {
            agents.push(l.by.member.clone());
        }
    }
    let outcome = match &g.led_to {
        Some(about) => {
            (areas.became)(v, about)?.map(|Became { title, what }| Outcome { about: about.clone(), title, what })
        }
        None => None,
    };
    let mut last = None;
    for l in g.lines.iter().rev() {
        if let Some(text) = (areas.text)(v, l)? {
            last = Some(text.chars().take(QUOTED).collect());
            break;
        }
    }
    let runs: BTreeSet<String> = g.lines.iter().filter_map(|l| l.by.run.clone()).collect();
    Ok(Exchange {
        id: g.id.clone(),
        outcome,
        agents,
        messages: g.lines.len() as u64,
        first_at: g.lines.first().map_or(0, |l| l.at),
        last_at: g.lines.last().map_or(0, |l| l.at),
        flags: (areas.flags)(v, &runs)?,
        says: retell::latest(v, g)?.and_then(|(r, _)| r.says.into_iter().next()).map(|s| s.text),
        last,
    })
}

/// Something that an agent wrote to another one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ExchangeLine {
    pub id: String,
    pub kind: Kind,
    /// Where it was written, or what it is about, such as `pull:12`.
    pub talk: String,
    pub by: Author,
    pub at: u64,
    /// Absent if it is gone from where it was written, or came from something you cannot read.
    pub text: Option<String>,
    /// It is gone from where it was written.
    pub gone: bool,
    /// The retelling says nothing that rests on it.
    pub left_out: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ExchangeIn")]
pub struct GetIn {
    /// From `exchanges.list`.
    pub exchange: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ExchangeOut {
    #[serde(flatten)]
    pub exchange: Exchange,
    /// The original messages, in the order they were written.
    pub lines: Vec<ExchangeLine>,
    pub retelling: Option<RetoldOut>,
    /// Why nothing can be retold, and what to do about it.
    pub cannot: Option<String>,
    pub covers: String,
}
operation!(Get: GetIn => ExchangeOut, "exchanges.get", "One exchange between agents", "Every message of one group, in order, and the latest retelling of it in plain words, if there is one that you may read. It says which messages the retelling leaves out.");
impl Query for Get {
    fn run(v: &View, i: GetIn) -> Result<ExchangeOut, Fault> {
        out(v, &i.exchange)
    }
}
pub(crate) fn out(v: &View, id: &str) -> Result<ExchangeOut, Fault> {
    let g = group(v, id)?;
    let areas = v.service::<Areas>()?;
    let told = retell::latest(v, &g)?;
    let cited: BTreeSet<&String> = told.iter().flat_map(|(r, _)| &r.says).flat_map(|s| &s.from).collect();
    let mut lines = Vec::new();
    for l in &g.lines {
        let text = (areas.text)(v, l)?;
        let gone = text.is_none() && !is_there(v, l)?;
        lines.push(ExchangeLine {
            id: l.source.clone(),
            kind: l.kind,
            talk: l.talk.clone(),
            by: l.by.clone(),
            at: l.at,
            left_out: text.is_some() && !cited.is_empty() && !cited.contains(&l.source),
            text,
            gone,
        });
    }
    let ready = (v.service::<find::think::Ready>()?.0)(v)?;
    Ok(ExchangeOut {
        exchange: exchange(v, &g)?,
        retelling: told.map(|(r, state)| retell::shown(r, &state, &lines)),
        lines,
        cannot: (!ready).then(|| "No model is connected, so nothing can be retold. Someone who manages the organization can connect one under Agents, Models.".into()),
        covers: NOT_COVERED.into(),
    })
}
