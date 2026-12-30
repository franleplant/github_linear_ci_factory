//! Where agents write to each other (FAC-29). An area where they do adds itself here. See
//! `exchanges::Areas`.

use crate::{find, trace};
use ::chat::model::{Channel, ChannelKind};
use ::chat::spot;
use ::exchanges::{Areas, Became, Kind, Line, Talk};
use ::find::trace::Stage;
use agents::flags::{self, FlagsIn};
use agents::quality::Change;
use agents::work::Session;
use kernel::tx::Happened;
use kernel::*;
use std::collections::BTreeSet;
use tickets::memory::Fact;
use tickets::model::{Note, Pull as Closing};
use workflows::model::Run;

/// How far a chain is followed from a conversation to what came of it, and how much of each.
const FAR: usize = 6;
const MOST: usize = 100;

pub fn areas() -> Areas {
    Areas { wants, said, text: line_text, is_there, gone, made, led_to, became, flags: open_flags }
}

fn id(e: &Event, field: &str) -> String {
    e.data[field].as_str().unwrap_or_default().to_owned()
}
pub(crate) fn is_agent(v: &View, member: &str) -> Result<bool, Fault> {
    Ok(v.get::<Member>(&member.to_owned())?.is_some_and(|m| m.is_agent()))
}

fn wants(v: &View, e: &Event) -> Result<bool, Fault> {
    Ok(match e.kind.as_str() {
        "message.posted" => is_agent(v, &id(e, "by"))?,
        "message.deleted" | "message.became" | "ticket.noted" | "memory.saved" => true,
        "run.changed" | "run.finished" => {
            v.get::<Run>(&id(e, "run"))?.is_some_and(|r| r.within.is_some() && r.behind.is_none())
        }
        _ => false,
    })
}
fn gone(h: &Happened) -> Option<String> {
    (h.event.kind == "message.deleted").then(|| format!("message:{}", id(&h.event, "message")))
}
fn made(h: &Happened) -> Option<(String, String)> {
    (h.event.kind == "message.became").then(|| (format!("message:{}", id(&h.event, "message")), id(&h.event, "object")))
}

pub(crate) fn said(v: &View, h: &Happened) -> Result<Vec<Line>, Fault> {
    let e = &h.event;
    match e.kind.as_str() {
        "message.posted" => Ok(message(v, &id(e, "message"))?.into_iter().collect()),
        "ticket.noted" => {
            let ticket = id(e, "ticket");
            let last = v.list::<Note>(&(&ticket,), None, 1)?.items.pop();
            let Some(n) = last.filter(|n| n.at == h.at) else { return Ok(vec![]) };
            if !is_agent(v, &n.author.member)? {
                return Ok(vec![]);
            }
            let source = format!("note:{ticket}/{}", n.seq);
            let place = n.scope();
            Ok(vec![Line { talk: format!("ticket:{ticket}"), at: n.at, source, kind: Kind::Note, by: n.author, place }])
        }
        "memory.saved" => {
            let Some(f) = v.get::<Fact>(&id(e, "fact"))? else { return Ok(vec![]) };
            if !is_agent(v, &f.by.member)? {
                return Ok(vec![]);
            }
            let source = format!("memory:{}", f.id);
            let learned = f.source.clone().filter(|s| ["ticket:", "pull:", "run:"].iter().any(|k| s.starts_with(k)));
            let talk = learned.unwrap_or_else(|| source.clone());
            Ok(vec![Line { talk, at: f.at, source, kind: Kind::Fact, by: f.by.clone(), place: f.scope() }])
        }
        "run.changed" | "run.finished" => helper(v, &id(e, "run")),
        _ => Ok(vec![]),
    }
}
fn message(v: &View, id: &str) -> Result<Option<Line>, Fault> {
    let Some(m) = spot::message_by_id(v, id)? else { return Ok(None) };
    if m.repeats.is_some() || !is_agent(v, &m.by)? {
        return Ok(None);
    }
    let mut talk = m.conversation.clone();
    if let Some(root) = talk.strip_prefix("thread:") {
        let Some(root) = spot::message_by_id(v, root)? else { return Ok(None) };
        talk = root.shows.clone().unwrap_or(root.conversation);
    }
    let kind = match talk.strip_prefix("channel:") {
        None => Kind::Comment,
        Some(c) => {
            let Some(c) = v.get::<Channel>(&c.to_owned())? else { return Ok(None) };
            let mut agents = 0;
            for m in &c.between {
                agents += usize::from(is_agent(v, m)?);
            }
            if c.kind != ChannelKind::Direct || agents < 2 {
                return Ok(None);
            }
            Kind::Direct
        }
    };
    Ok(Some(Line { talk, at: m.at, source: m.subject(), kind, by: m.author(), place: m.place }))
}
/// What an agent asked another one to do, and what that one reported.
fn helper(v: &View, id: &str) -> Result<Vec<Line>, Fault> {
    let Some(r) = v.get::<Run>(&id.to_owned())? else { return Ok(vec![]) };
    let (Some(within), Some(parent)) = (&r.within, &r.cause.run) else { return Ok(vec![]) };
    let asks = v.get::<Session>(&(parent.clone(), within.at, within.item))?;
    let does = v.list::<Session>(&(id,), None, 1)?.items.pop();
    let line = |kind, what: &str, by: String, run: &str, at| Line {
        talk: format!("run:{parent}"),
        at,
        source: format!("{what}:{id}"),
        kind,
        by: Author { member: by, client: None, run: Some(run.to_owned()) },
        place: r.place.clone(),
    };
    let mut all: Vec<Line> =
        asks.map(|s| line(Kind::Asked, "asked", s.agent, parent, r.created_at)).into_iter().collect();
    if let (Some(at), Some(s)) = (r.ended_at, does) {
        all.push(line(Kind::Reported, "reported", s.agent, id, at));
    }
    Ok(all)
}

pub(crate) fn line_text(v: &View, l: &Line) -> Result<Option<String>, Fault> {
    source_text(v, &l.source)
}
/// What was written there, such as `note:k3f9/12`, if whoever asks may read it.
pub(crate) fn source_text(v: &View, source: &str) -> Result<Option<String>, Fault> {
    let Some((kind, id)) = source.split_once(':') else { return Ok(None) };
    match kind {
        "message" => match spot::message_by_id(v, id)? {
            Some(m) if m.deleted_by.is_none() && spot::is_kept(v, &m)? => Ok(Some(m.text)),
            _ => Ok(None),
        },
        "note" => {
            let key = id.rsplit_once('/').and_then(|(t, n)| Some((t.to_owned(), u64::MAX - n.parse::<u64>().ok()?)));
            let Some(n) = key.map(|k| v.get::<Note>(&k)).transpose()?.flatten() else { return Ok(None) };
            let parts = [n.progress, n.findings, n.next];
            Ok(Some(parts.into_iter().filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join("\n")))
        }
        "memory" => {
            let Some(f) = v.get::<Fact>(&id.to_owned())? else { return Ok(None) };
            Ok(f.readable(v)?.then_some(f.text))
        }
        "asked" | "reported" => {
            let Some(r) = v.get::<Run>(&id.to_owned())? else { return Ok(None) };
            if !v.may_know_run(&r.id)? {
                return Ok(None);
            }
            if kind == "asked" {
                return Ok(r.inputs.get("task").and_then(|t| t.as_str()).map(Into::into));
            }
            if let Some(said) = r.output["report"]["summary"].as_str() {
                return Ok(Some(said.into()));
            }
            // A run that failed has no result, but its agent may have said why.
            let said = crate::last_words::report(v, &r.id, None)?.map(|o| o.summary);
            Ok(Some(said.filter(|s| !s.trim().is_empty()).unwrap_or(r.note)))
        }
        _ => Ok(None),
    }
}
fn is_there(v: &View, l: &Line) -> Result<bool, Fault> {
    let Some((kind, id)) = l.source.split_once(':') else { return Ok(false) };
    Ok(match kind {
        // Whether someone may know a run or a fact is another question.
        "asked" | "reported" => v.get::<Run>(&id.to_owned())?.is_some(),
        "memory" => v.get::<Fact>(&id.to_owned())?.is_some(),
        _ => line_text(v, l)?.is_some(),
    })
}

fn led_to(v: &View, talk: &Talk) -> Result<Option<String>, Fault> {
    let mut at = talk.id.clone();
    let mut seen = BTreeSet::new();
    while seen.len() < FAR && seen.insert(at.clone()) {
        let (kind, id) = at.split_once(':').unwrap_or_default();
        let next = match kind {
            "ticket" => {
                let pulls = v.by::<Closing>("closes", &(&id.to_owned(),), None, MOST)?.items;
                let last = pulls.into_iter().filter(|p| p.counts).max_by_key(|p| p.id.parse::<u64>().ok());
                return Ok(Some(last.map_or(at.clone(), |p| format!("pull:{}", p.id))));
            }
            "run" => {
                if let Some(c) = v.by::<Change>("run", &(&id.to_owned(),), None, 1)?.items.pop() {
                    c.subject
                } else {
                    let Some(r) = v.get::<Run>(&id.to_owned())? else { return Ok(None) };
                    let about = r.cause.event["subject"].as_str().unwrap_or_default().to_owned();
                    match r.cause.run {
                        Some(parent) => format!("run:{parent}"),
                        None if about.starts_with("ticket:") || about.starts_with("pull:") => about,
                        None => return Ok(None),
                    }
                }
            }
            "channel" => match &talk.led {
                Some(object) => object.clone(),
                None => return Ok(None),
            },
            _ => return Ok(Some(at)),
        };
        at = next;
    }
    Ok(Some(at).filter(|a| !a.starts_with("run:") && !a.starts_with("channel:")))
}

fn became(v: &View, about: &str) -> Result<Option<Became>, Fault> {
    let around = (trace::links().0)(v, about)?;
    let own = around.and_then(|a| a.items.into_iter().find(|i| i.about == about && i.stage != Stage::Request));
    if let Some(i) = own {
        return Ok(Some(Became { title: i.title, what: i.what }));
    }
    if let Some(f) = about.strip_prefix("memory:").map(|f| v.get::<Fact>(&f.to_owned())).transpose()?.flatten() {
        let title = if f.readable(v)? { ::chat::text::excerpt(&f.text, 120) } else { String::new() };
        return Ok(Some(Became {
            title,
            what: if f.retired.is_some() { "No longer holds" } else { "Kept as a fact" }.into(),
        }));
    }
    let thing = (find::sources().thing)(v, about)?;
    Ok(thing.map(|t| Became {
        what: match t.is_open() {
            Some(true) => "Open",
            Some(false) => "Closed",
            None => "",
        }
        .into(),
        title: t.title,
    }))
}

fn open_flags(v: &View, runs: &BTreeSet<String>) -> Result<Vec<String>, Fault> {
    let mut all = BTreeSet::new();
    for run in runs {
        let found = <flags::List as Query>::run(v, FlagsIn { run: Some(run.clone()), agent: None, decided: false })?;
        all.extend(found.items.into_iter().map(|f| format!("flag:{}", f.flag.id)));
    }
    Ok(all.into_iter().collect())
}
