//! Everything an agent needs to begin on a ticket, within a size it chooses (TKT-15).

use crate::links::Stored;
use crate::memory;
use crate::model::*;
use crate::operation;
use crate::projects::Project;
use kernel::*;
use rules::graph;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// What a repository tells whoever works in it, such as its `CLAUDE.md`. Reported by the code
/// area through [`crate::outside::guidance_changed`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Guidance {
    /// The repository.
    pub place: Scope,
    pub path: String,
    pub text: String,
    pub origin: Origin,
}
impl Record for Guidance {
    const TABLE: &'static str = "guidance";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.place.0.clone(), self.path.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Section {
    pub title: String,
    pub text: String,
    /// Where it comes from, such as `ticket:k3f9`.
    pub from: String,
}
/// Something that did not fit, or that a trusted run should not see by accident.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct LeftOut {
    pub what: String,
    /// How long it is, in characters.
    pub size: usize,
    /// The operation that gets it, and what to send.
    pub operation: String,
    pub input: Value,
}
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Context {
    /// The most important first.
    pub sections: Vec<Section>,
    pub left_out: Vec<LeftOut>,
    /// How many characters of text the sections have.
    pub size: usize,
    pub limit: usize,
}

operation!(Start: StartIn => Context, "tickets.context", "Starting context", "What you need to begin on a ticket: what it asks for, what people wrote on it lately, where the work stands, what it waits on and is part of, decisions, guidance of its repositories, and what is remembered about them. You set how long it may be, and are told what was left out and how to get it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct StartIn {
    pub ticket: String,
    /// The most characters of text to return, from 1,000 to 400,000. 24,000 if left out. A model
    /// token is about four characters.
    #[serde(default)]
    pub limit: Option<usize>,
}

/// The text of what a person said, and what it is kept in.
type Told = (String, String);
/// What other areas know that whoever begins has to know. Filled in by `crates/app`.
#[derive(Clone, Copy)]
pub struct Beyond {
    /// A repository, if the reader can see it.
    pub repository: fn(&View, &str) -> Result<Option<Place>, Fault>,
    /// What reviewers asked for on an open pull request, and nothing answers yet.
    pub asked: fn(&View, &Pull) -> Result<Vec<Asked>, Fault>,
    /// What people said that every agent of the reader's teams does, and where that is kept.
    pub told: fn(&View) -> Result<Vec<Told>, Fault>,
    /// The latest that people wrote on this ticket, oldest first.
    pub written: fn(&View, &str) -> Result<Vec<Written>, Fault>,
}
pub struct Written {
    pub by: String,
    pub text: String,
    pub message: String,
    /// It came from outside and nobody accepted it.
    pub untrusted: bool,
}
pub struct Place {
    pub name: String,
    /// Why the reader cannot change it, and who can help. Better known now than once the work is done.
    pub closed: Option<String>,
}
pub struct Asked {
    pub by: String,
    pub text: String,
    /// It came from outside and nobody accepted it.
    pub untrusted: bool,
}

/// So many that work on the same are told in full. The rest is a number, and a way to all of them.
const OTHERS: usize = 3;

struct Bag {
    out: Context,
}
impl Bag {
    fn size(s: &Section) -> usize {
        s.title.chars().count() + s.text.chars().count()
    }
    /// Adds it whole, or says that it was left out.
    fn add(&mut self, title: String, text: String, from: String, operation: &str, input: Value) {
        let s = Section { title, text, from };
        let size = Self::size(&s);
        if self.out.size + size <= self.out.limit {
            self.out.size += size;
            self.out.sections.push(s);
        } else {
            self.leave(s.title, size, operation, input);
        }
    }
    fn leave(&mut self, what: String, size: usize, operation: &str, input: Value) {
        self.out.left_out.push(LeftOut { what, size, operation: operation.into(), input });
    }
}

fn first_lines(text: &str, most: usize) -> String {
    let line = text.trim().split("\n\n").next().unwrap_or_default();
    let mut short: String = line.chars().take(most).collect();
    if short.len() < text.trim().len() {
        short.push_str(" (shortened)");
    }
    short
}
fn state(t: &Ticket) -> String {
    serde_json::to_value(t.category).ok().and_then(|v| Some(v.as_str()?.replace('_', " "))).unwrap_or_default()
}
/// How it gets done here, for whoever has never done one.
fn way(t: &Ticket, repositories: &[Place]) -> String {
    let own = format!("Name its branch {}-… and only whoever holds the ticket can push to it.", t.id);
    match repositories {
        [] if t.repositories.is_empty() => {
            format!("{own} If it takes no change to code, say that it is done with tickets.finish.")
        }
        [] => own,
        some => {
            let names: Vec<&str> = some.iter().map(|r| r.name.as_str()).collect();
            let mut text = format!(
                "The code is in {}. {own} Propose the change with a pull request that closes {}. Once that merges, the ticket is done.",
                names.join(" and "),
                t.id
            );
            for (name, why) in some.iter().filter_map(|r| Some((&r.name, r.closed.as_ref()?))) {
                text += &format!(" Before you begin: you can read {name} but not change it. {why}");
            }
            text
        }
    }
}
/// Why it came back, if somebody said so.
fn open_again(t: &Ticket) -> Option<&str> {
    t.reopened_why.as_deref().filter(|_| !t.category.is_closed())
}
/// A ticket in a few lines, for one that is not the subject.
fn summary(v: &View, t: &Ticket) -> Result<String, Fault> {
    let said = match &t.summary {
        Some(s) => s.clone(),
        None => first_lines(&t.description, 400),
    };
    let mut text = format!("{} ({}, {})", t.title, t.id, state(t));
    if let Some(why) = open_again(t) {
        text += &format!("\nSomeone looked at what was done before, and sent it back: {}", first_lines(why, 400));
    }
    if t.category == Category::Cancelled {
        // Those that came after it can begin then, and would look for what it was to bring.
        let why = t.reason.as_deref().map_or_else(String::new, |r| format!(" {}", first_lines(r, 400)));
        text += &format!(
            "\nIt was cancelled, so what it asks for will not be there. Do not wait for it, and do not do it instead.{why}"
        );
    }
    if !said.is_empty() {
        text += &format!("\n{said}");
    }
    if let Some(n) = v.list::<Note>(&(&t.id,), None, 1)?.items.pop() {
        for (name, part) in [("Learned", &n.findings), ("Next", &n.next)] {
            if !part.is_empty() {
                text += &format!("\n{name}: {}", first_lines(part, 300));
            }
        }
    }
    Ok(text)
}

impl Query for Start {
    fn run(v: &View, i: StartIn) -> Result<Context, Fault> {
        let limit = i.limit.unwrap_or(24_000).clamp(1000, 400_000);
        let t = v.get::<Ticket>(&i.ticket)?.ok_or_else(|| Fault::not_found("such ticket"))?.at(v.now());
        let mut bag = Bag { out: Context { sections: vec![], left_out: vec![], size: 0, limit } };
        let me = || json!({ "ticket": t.id });
        let here = |id: &str| format!("ticket:{id}");

        // What it asks for comes first, cut short rather than left out.
        let head = format!("{} ({}, {}, priority {} of 4)", t.title, t.id, state(&t), t.priority);
        let room = limit.saturating_sub(head.chars().count() + 200);
        let long = t.description.chars().count();
        let mut description: String = t.description.chars().take(room).collect();
        if long > room {
            description.push_str("\n(cut short)");
            bag.leave("The rest of the description".into(), long - room, "tickets.get", me());
        }
        if !description.is_empty() {
            description.push_str("\n\n");
        }
        if let Some(r) = crate::wording::reworded(v, &t)?.filter(|r| r.difference.less) {
            description += &format!(
                "An agent or a program changed what a person had asked for here, and no person agreed yet. Where this and the words of \
                 the person lead to different work, ask before you begin.\n{}\n\n",
                r.difference.in_short()
            );
        }
        if let Some(why) = open_again(&t) {
            description += &format!("Someone looked at what was done before, and sent it back: {why}\n\n");
        }
        // Somebody took it from whoever had it.
        if let Some(why) = t.reason.as_deref().filter(|_| !t.category.is_closed()) {
            description += &format!(
                "Someone else worked on this before, until it was given to another: {why}\nRead their notes first.\n\n"
            );
        }
        let beyond = *v.service::<Beyond>()?;
        let mut called = Vec::new();
        for r in &t.repositories {
            called.extend((beyond.repository)(v, r)?);
        }
        description += &way(&t, &called);
        // One that Plumbline runs is told with its task.
        let works_elsewhere =
            v.actor().run.is_none() && v.get::<Member>(&v.actor().member)?.is_some_and(|m| m.is_agent());
        if works_elsewhere && !t.category.is_closed() {
            description += &format!(
                "\n\nIf this can mean two things that lead to different work, or contradicts itself, ask before you begin: \
                 one question with decisions.ask in the conversation {}, with what you would do for each answer. Whoever \
                 wrote it is asked, and you keep the ticket until they answered. If it is only a detail that is easy to \
                 change later, take what most people would want, and name it in `assumed` of a note before you finish.",
                here(&t.id)
            );
        }
        bag.out.size = head.chars().count() + description.chars().count();
        bag.out.sections.push(Section { title: head, text: description, from: here(&t.id) });
        if !t.criteria.is_empty() {
            let one = |c: &Criterion| format!("- {}{}", c.text, if c.supported { " (supported)" } else { "" });
            let mut text = t.criteria.iter().map(one).collect::<Vec<_>>().join("\n");
            if t.proof != Proof::None {
                text += "\nIt can be done only once evidence supports each of these.";
            }
            bag.add("Acceptance criteria".into(), text, here(&t.id), "tickets.get", me());
        }

        // It counts like their own instructions, so it comes before what helps to understand.
        for (from, text) in (beyond.told)(v)? {
            let title = "A person said that every agent of your team does this".into();
            bag.add(title, text, from, "corrections.mine", json!({}));
        }

        // What people wrote on it since may change what it asks for.
        let guarded = v.actor().run.is_some() && !v.in_untrusted_run();
        for w in (beyond.written)(v, &t.id)? {
            let title = format!("{} wrote on this ticket", w.by);
            let input = json!({ "conversation": here(&t.id) });
            if guarded && w.untrusted {
                let what = format!("{title}, which came from outside and nobody accepted");
                bag.leave(what, w.text.chars().count(), "chat.read", input);
            } else {
                bag.add(title, w.text, format!("message:{}", w.message), "chat.read", input);
            }
        }

        if let Some(p) = t.project.as_ref().map(|p| v.get::<Project>(p)).transpose()?.flatten() {
            let goal = first_lines(&p.goal, 600);
            let text = if goal.is_empty() { p.name } else { format!("{}\n{goal}", p.name) };
            let input = json!({ "project": p.id });
            bag.add("The goal it serves".into(), text, format!("project:{}", p.id), "projects.get", input);
        }

        // What was agreed about it counts for more than what anyone noted before (PLAN-16).
        if let Some((text, from)) = crate::direction::lately(v, &t)? {
            let input = json!({ "direction": from.trim_start_matches("direction:") });
            bag.add("The direction changed".into(), text, from, "directions.get", input);
        }

        // Others who work on the same come before what was done here (TKT-25).
        let others = crate::overlap::overlaps(v, &t.subject())?;
        let mut first: Vec<_> = others.items.iter().collect();
        // Where both change the same code, work is lost. A likeness of titles is only a guess.
        first.sort_by_key(|o| (!o.open, o.code.is_empty()));
        for o in first.into_iter().take(OTHERS) {
            let input = json!({ "about": t.subject() });
            let text = crate::overlap::in_words(o);
            bag.add("Others work on the same".into(), text, o.other.subject.clone(), "overlaps.list", input);
        }
        if others.items.len() > OTHERS {
            let title = format!("{} more that seem to be the same", others.items.len() - OTHERS);
            let text = "Look at them before you begin something large.".to_owned();
            bag.add(title, text, t.subject(), "overlaps.list", json!({ "about": t.subject() }));
        }
        // Someone who begins may be about to do again what is there. One with just the same title is
        // more likely to be the last of a kind that comes back.
        let like = v.as_system("to choose the one to tell of, which is then read as the reader", |v| {
            let all = crate::triage::alike(v, &t.team, &t.title, &t.id, 5)?.into_iter();
            all.filter(|a| a.percent >= 60).map(|a| v.get::<Ticket>(&a.ticket.id)).collect::<Result<Vec<_>, _>>()
        })?;
        let fits = |x: &Ticket| {
            let known = others.items.iter().any(|o| o.other.subject == x.subject());
            x.category == Category::Done && !known && x.title != t.title
        };
        if let Some(x) = like.into_iter().flatten().find(fits) {
            let input = json!({ "ticket": x.id });
            if guarded && !v.is_trusted(&x.scope(), &x.origin)? {
                let what = "Something like this that was done before, which came from outside and nobody accepted";
                bag.leave(what.into(), x.title.chars().count(), "tickets.get", input);
            } else if let Some(x) = v.get::<Ticket>(&x.id)? {
                let text = format!("{}\nThat is a guess from the titles. Look at it before you begin.", x.title);
                let title = "Something like this was done before".into();
                bag.add(title, text, x.subject(), "tickets.get", input);
            }
        }
        if others.hidden > 0 {
            let text = "Other work in progress overlaps with this, in a place that you cannot see.".to_owned();
            bag.add(
                "Others work on the same".into(),
                text,
                here(&t.id),
                "overlaps.list",
                json!({ "about": t.subject() }),
            );
        }

        // Whoever comes back to it has to know first what somebody waits for.
        let pulls = v.by::<Pull>("closes", &(&t.id,), None, 20)?.items;
        for p in pulls.iter().filter(|p| p.in_review()) {
            let input = json!({ "pull": p.id.parse::<u64>().unwrap_or_default() });
            for a in (beyond.asked)(v, p)? {
                let title = format!("{} asked for changes on pull request {}", a.by, p.id);
                if guarded && a.untrusted {
                    let what = format!("{title}, which came from outside and nobody accepted");
                    bag.leave(what, a.text.chars().count(), "pulls.get", input.clone());
                } else {
                    bag.add(title, a.text, format!("pull:{}", p.id), "pulls.get", input.clone());
                }
            }
        }

        let notes = v.list::<Note>(&(&t.id,), None, 3)?;
        for (n, note) in notes.items.iter().enumerate() {
            let (assumed, wrong) = (note.assumed.join(" "), note.wrong.join(" "));
            let parts = [
                ("Done", &note.progress),
                ("Learned", &note.findings),
                ("Took for granted", &assumed),
                ("Took for granted, and a person said since that it is wrong", &wrong),
                ("Next", &note.next),
            ];
            let said = parts.iter().filter(|(_, p)| !p.is_empty()).map(|(name, p)| format!("{name}: {p}"));
            let title = if n == 0 { "Where the work stands" } else { "An earlier note" };
            let text = said.collect::<Vec<_>>().join("\n");
            bag.add(title.into(), text, here(&t.id), "tickets.notes", me());
        }
        if notes.next.is_some() {
            bag.leave("Notes before those".into(), 0, "tickets.notes", me());
        }
        for p in pulls {
            let word = serde_json::to_value(p.state)?.as_str().unwrap_or_default().to_owned();
            let title = if p.in_review() || p.state == PullState::Draft {
                "A pull request to continue"
            } else {
                "An earlier pull request"
            };
            let text = format!("{} ({}, {word}, branch {})", p.title, p.id, p.branch);
            bag.add(title.into(), text, format!("pull:{}", p.id), "tickets.get", me());
        }

        let lineage = v.as_system("which parents there are, before looking at those the reader can see", |v| {
            graph::lineage(&t.id, &mut Stored(v))
        })?;
        for id in lineage.iter().filter(|id| **id != t.id) {
            if let Some(p) = v.get::<Ticket>(id)? {
                bag.add("It is a part of".into(), summary(v, &p)?, here(id), "tickets.get", json!({ "ticket": id }));
            }
        }
        let mut decisions = BTreeSet::new();
        for id in &lineage {
            for b in v.list::<Block>(&(id,), None, 50)?.items {
                if let Some(b) = v.get::<Ticket>(&b.blocker)? {
                    let input = json!({ "ticket": b.id });
                    bag.add("It comes after".into(), summary(v, &b)?, here(&b.id), "tickets.get", input);
                }
            }
            for a in v.list::<Await>(&(id, OutsideKind::Decision.name()), None, 50)?.items {
                decisions.insert(a.id);
            }
            let kind = OutsideKind::Decision.name();
            for d in v.by::<Outside>("about", &(format!("ticket:{id}"), kind), None, 50)?.items {
                decisions.insert(d.id);
            }
        }
        for id in standing(v, decisions)? {
            if let Some(d) = v.get::<Outside>(&(OutsideKind::Decision.name().into(), id.clone()))? {
                let answer = match &d.outcome {
                    Some(o) => format!("Decided: {o}"),
                    None => "Not decided yet.".into(),
                };
                let input = json!({ "ticket": t.id });
                bag.add(format!("Decision: {}", d.name), answer, format!("decision:{id}"), "tickets.get", input);
            }
        }

        for repo in t.repositories.iter().map(|r| Scope::repo(r)) {
            if v.level(&repo)? < Level::Read {
                continue;
            }
            for g in guidance(v, &repo)? {
                let input = json!({ "repository": repo.0.trim_start_matches("repo:"), "path": g.path });
                if guarded && !v.is_trusted(&repo, &g.origin)? {
                    let what = format!("{}, which came from outside and nobody accepted", g.path);
                    bag.leave(what, g.text.chars().count(), "tickets.guidance", input);
                } else if let Some(g) = v.get::<Guidance>(&g.key())? {
                    bag.add(format!("Guidance: {}", g.path), g.text, repo.0.clone(), "tickets.guidance", input);
                }
            }
        }

        let mut places = vec![t.scope()];
        for repo in t.repositories.iter().map(|r| Scope::repo(r)) {
            if v.level(&repo)? >= Level::Read {
                places.push(repo);
            }
        }
        let about = format!("{} {} {}", t.title, t.description, t.labels.join(" "));
        let found = memory::search(v, &places, &about, false, false, 30)?;
        for f in found.facts {
            let from = f.fact.source.clone().unwrap_or_else(|| format!("memory:{}", f.fact.id));
            let days = v.now().saturating_sub(f.fact.confirmed_at) / 86_400_000;
            let age = match days {
                0 => "today".to_owned(),
                1 => "yesterday".to_owned(),
                n => format!("{n} days ago"),
            };
            let input = json!({ "places": places, "text": t.title });
            bag.add(format!("Remembered, confirmed {age}"), f.fact.says(), from, "memory.search", input);
        }
        if found.held_back > 0 {
            bag.leave(
                format!("{} remembered facts that came from outside and nobody accepted", found.held_back),
                0,
                "memory.search",
                json!({ "places": places, "text": t.title, "untrusted": true }),
            );
        }
        Ok(bag.out)
    }
}
/// The guidance there is, looked at without counting it as read.
fn guidance(v: &View, repo: &Scope) -> Result<Vec<Guidance>, Fault> {
    v.as_system("only to know what there is, before deciding whether to read it", |v| {
        Ok(v.list::<Guidance>(&(&repo.0,), None, 50)?.items)
    })
}
operation!(Read: ReadIn => Guidance, "tickets.guidance", "Repository guidance", "What a repository tells whoever works in it, in full.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReadIn {
    pub repository: String,
    pub path: String,
}
impl Query for Read {
    fn run(v: &View, i: ReadIn) -> Result<Guidance, Fault> {
        v.get::<Guidance>(&(Scope::repo(&i.repository).0, i.path))?.ok_or_else(|| Fault::not_found("such guidance"))
    }
}
/// Of each decision the one that holds now. An answer that was changed since would only contradict it.
fn standing(v: &View, all: BTreeSet<String>) -> Result<BTreeSet<String>, Fault> {
    let mut hold = BTreeSet::new();
    for mut id in all {
        while let Some(new) =
            v.get::<Outside>(&(OutsideKind::Decision.name().into(), id.clone()))?.and_then(|o| o.replaced_by)
        {
            id = new;
        }
        hold.insert(id);
    }
    Ok(hold)
}
