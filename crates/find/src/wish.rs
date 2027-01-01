//! Whose wish a piece of work serves (NAV-15, G17): back from the work, through every agent and
//! workflow that passed it on, to a person's own words or to whoever answers for a workflow.
//!
//! Nothing here is stored but what a person says about work that nobody asked for. Areas say what
//! one thing came from ([`Wishes`]), and the way back is walked each time as whoever asks. Where they
//! may not read on, they are told that there is more, and who answers for what they can see.

use kernel::access::Subject;
use kernel::op::RefusalCode;
use kernel::*;
use rules::wish::{self as rule, Stands};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// How many things are looked at on the way back from one.
const MOST: usize = 60;
/// How much of someone's words is shown.
const WORDS: usize = 1_000;
/// How many pieces of work are listed at once.
const LISTED: usize = 100;

/// Where the way back ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "WishEnd")]
pub enum End {
    /// An agent did it by itself. As far as the record shows, nobody asked for it.
    Agent,
    /// Something on the way is gone.
    Gone,
    /// You cannot read what comes before.
    Hidden,
    /// A workflow that someone answers for.
    Workflow,
    /// A goal that someone answers for.
    Goal,
    /// A person asked for it.
    Person,
}
impl End {
    /// Whether someone wants the work.
    pub fn is_wish(self) -> bool {
        matches!(self, End::Workflow | End::Goal | End::Person)
    }
}

/// One thing on the way back, as an area knows it.
#[derive(Clone, Debug, Default)]
pub struct Link {
    pub title: String,
    /// What happened here, in one sentence.
    pub what: String,
    pub by: Option<Author>,
    pub at: u64,
    /// What was asked for here, in the words of whoever asked.
    pub words: Option<String>,
    /// What it came from, the most direct first. The way back goes through the first that leads to
    /// someone.
    pub from: Vec<String>,
    /// It is where the way back ends, if nothing in `from` leads further.
    pub end: Option<End>,
    /// Who answers for it, if whoever did it is not a person.
    pub accountable: Option<Subject>,
    /// Who answers for it now, if that changed since.
    pub accountable_now: Option<Subject>,
    /// The tickets and goals that it is directly for.
    pub serves: Vec<String>,
    /// When it ended, for a ticket or a goal.
    pub over: Option<u64>,
    /// The run that ended it, such as `run:9x2c`. That one knows, and only has to say how it went.
    pub over_by: Option<String>,
    /// When what it asks for was last changed by someone other than whoever works on it.
    pub changed: Option<u64>,
    /// Whoever works on it was told what changed, by Plumbline itself.
    pub told: Option<String>,
    /// For a ticket: when whoever works on it last did something there. A goal that changed before
    /// that is no news to them.
    pub heard: Option<u64>,
    /// For work that is not done: when it began.
    pub began: Option<u64>,
    /// It is done and in use, and no person has looked at it.
    pub unseen: bool,
    /// It may have been started because something ended.
    pub reacts: bool,
}
/// Work of an agent that is not done, or that was put to use lately without a person.
#[derive(Clone, Debug)]
pub struct Open {
    pub about: String,
    /// The agent, or whoever answers for the workflow.
    pub by: String,
}
/// A member and the teams they are in, for what they answer for.
pub type Whose<'a> = (&'a str, &'a [String]);
/// What the areas know. `crates/app` fills it in.
pub struct Wishes {
    /// One thing, read as whoever asks. Nothing if it is gone or they cannot see it.
    pub link: fn(&View, &str) -> Result<Option<Link>, Fault>,
    /// The open work of agents that whoever asks can see. With a member and their teams, only what they
    /// answer for.
    pub open: fn(&View, Option<Whose>) -> Result<Vec<Open>, Fault>,
}

/// A person said that work should go on, although nobody had asked for it or what it was for ended.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Wanted {
    pub about: String,
    pub place: Scope,
    pub by: Author,
    pub at: u64,
}
impl Record for Wanted {
    const TABLE: &'static str = "wanted";
    type Key = String;
    fn key(&self) -> String {
        self.about.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}
#[derive(Serialize, JsonSchema)]
pub struct WantedNow {
    pub about: String,
}
impl EventType for WantedNow {
    const KIND: &'static str = "wish.wanted";
    const ABOUT: &'static str = "A person said that they want a piece of work to go on.";
}

/// One step on the way from a wish to the work.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WishStep")]
pub struct Passed {
    /// The object, such as `ticket:k3f9`. Absent if you cannot read it or it is gone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    pub title: String,
    /// What happened here, in one sentence.
    pub what: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Author>,
    /// The beginning of what was asked for here, in the words of whoever asked. Comparing one step
    /// with the next shows how the request changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    /// Milliseconds since 1970. Absent if you cannot read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
}
/// A ticket or goal that work is for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WishServed")]
pub struct Served {
    /// Such as `ticket:k3f9`, `project:harbor` or `initiative:growth`.
    pub about: String,
    pub title: String,
    pub over: bool,
}
/// Why someone should look at work that goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "WishTrouble")]
pub enum Trouble {
    /// It leads back to nobody.
    Unasked,
    /// A ticket or goal that it is for was closed.
    Over,
    /// What was asked for changed after it began.
    Changed,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Wish {
    pub end: End,
    /// From the wish to what you asked about, which is last.
    pub steps: Vec<Passed>,
    /// Whom to ask about it: whoever asked, or who answered for the workflow or the agent when the
    /// work began. This stays the same for a run, whoever takes over later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accountable: Option<Subject>,
    /// Who answers for the workflow or the agent now, if that is someone else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accountable_now: Option<Subject>,
    /// The tickets and goals that it is for, the nearest first, as far as you can read them.
    pub serves: Vec<Served>,
    /// Why someone should look at it, if it is not done yet or merged without a person.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trouble: Option<Trouble>,
    /// What ended or changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub because: Option<String>,
    /// More leads here than was looked at.
    pub cut: bool,
}

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal) => {
        pub struct $name;
        impl Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            type In = $in;
            type Out = $out;
        }
    };
}

struct Walk<'a, 'v> {
    v: &'a View<'v>,
    seen: BTreeSet<String>,
    cut: bool,
}
/// The way from its end to a thing, with what each step says.
struct Way {
    end: End,
    steps: Vec<(Option<(String, Link)>, Passed)>,
}
fn cut(text: &str) -> String {
    let text = text.trim();
    let mut short: String = text.chars().take(WORDS).collect();
    if short.len() < text.len() {
        short.push('…');
    }
    short
}
impl Walk<'_, '_> {
    fn back(&mut self, about: &str) -> Result<Option<Way>, Fault> {
        if self.seen.len() >= MOST {
            self.cut = true;
            return Ok(None);
        }
        if !self.seen.insert(about.to_owned()) {
            return Ok(None);
        }
        let link = self.v.service::<Wishes>()?.link;
        let Some(l) = link(self.v, about)? else {
            let is_there = self.v.as_system("only whether there is more than they can read", |v| link(v, about))?;
            let (end, what) = match is_there {
                Some(_) => (End::Hidden, "You cannot read this part."),
                None => (End::Gone, "This is not there any more."),
            };
            let passed =
                Passed { about: None, title: String::new(), what: what.into(), by: None, words: None, at: None };
            return Ok(Some(Way { end, steps: vec![(None, passed)] }));
        };
        let mut best: Option<Way> = None;
        for from in &l.from {
            let Some(way) = self.back(from)? else { continue };
            if best.as_ref().is_none_or(|b| way.end > b.end && !b.end.is_wish()) {
                best = Some(way);
            }
            if best.as_ref().is_some_and(|b| b.end.is_wish()) {
                break;
            }
        }
        let wanted = self.v.get::<Wanted>(&about.to_owned())?;
        let mut way = match (best, l.end) {
            (Some(b), _) if b.end.is_wish() => b,
            (_, Some(end)) => Way { end, steps: Vec::new() },
            (_, None) if wanted.is_some() => Way { end: End::Person, steps: Vec::new() },
            (Some(b), None) => b,
            (None, None) => Way { end: End::Agent, steps: Vec::new() },
        };
        if let Some(w) = wanted.filter(|_| way.steps.is_empty() && !l.end.is_some_and(End::is_wish)) {
            let said = Passed {
                about: Some(about.to_owned()),
                title: l.title.clone(),
                what: "Said that they want this.".into(),
                by: Some(w.by),
                words: None,
                at: Some(w.at),
            };
            way.steps.push((None, said));
        }
        let passed = Passed {
            about: Some(about.to_owned()),
            title: l.title.clone(),
            what: l.what.clone(),
            by: l.by.clone(),
            words: l.words.as_deref().map(cut).filter(|w| !w.is_empty()),
            at: Some(l.at),
        };
        way.steps.push((Some((about.to_owned(), l)), passed));
        Ok(Some(way))
    }

    /// The tickets and goals behind these, each once, the nearest first.
    fn serves(&mut self, first: Vec<String>) -> Result<Vec<(String, Link)>, Fault> {
        let link = self.v.service::<Wishes>()?.link;
        let (mut all, mut next, mut at) = (Vec::new(), first, 0);
        while let Some(about) = next.get(at).cloned() {
            at += 1;
            if all.len() >= MOST {
                self.cut = true;
                break;
            }
            if next[..at - 1].contains(&about) {
                continue;
            }
            if let Some(l) = link(self.v, &about)? {
                next.extend(l.serves.iter().cloned());
                all.push((about, l));
            }
        }
        Ok(all)
    }
}
fn is_goal(about: &str) -> bool {
    ["ticket:", "project:", "initiative:"].iter().any(|k| about.starts_with(k))
}

/// Whose wish this is, for whoever asks. Nothing if they cannot see it, or if it is no kind of work.
pub fn of(v: &View, about: &str) -> Result<Option<Wish>, Fault> {
    if (v.service::<Wishes>()?.link)(v, about)?.is_none() {
        return Ok(None);
    }
    let mut walk = Walk { v, seen: BTreeSet::new(), cut: false };
    let Some(way) = walk.back(about)? else { return Ok(None) };
    let known = |i: &(Option<(String, Link)>, Passed)| i.0.clone();
    let links: Vec<(String, Link)> = way.steps.iter().rev().filter_map(known).collect();
    let itself = links[0].1.clone();
    let mut first: Vec<String> = Vec::new();
    for (name, l) in &links {
        first.extend(Some(name.clone()).filter(|n| is_goal(n) && n != about));
        first.extend(l.serves.iter().cloned());
    }
    let mut serves = walk.serves(first)?;
    serves.retain(|(name, _)| is_goal(name) && name != about);

    let mut accountable = None;
    if way.end == End::Person {
        // Whoever asked, which is where it begins.
        accountable = way.steps.first().and_then(|s| s.1.by.as_ref()).map(|b| Subject::Member(b.member.clone()));
    }
    // Otherwise whoever answers for the first step that they can read.
    let answers = links.iter().rev().find(|(_, l)| l.accountable.is_some()).filter(|_| accountable.is_none());
    let (accountable, accountable_now) = match answers {
        Some((_, l)) => (l.accountable.clone(), l.accountable_now.clone()),
        None => (accountable, None),
    };

    let (mut trouble, mut because) = (None, None);
    if let Some(began) = itself.began {
        let wanted = v.get::<Wanted>(&about.to_owned())?.map(|w| w.at);
        let heard = serves.iter().chain(&links).filter_map(|(_, l)| l.heard).max();
        // Its own words can change under whoever works on it.
        let own = is_goal(about).then(|| (about.to_owned(), Link { over: None, ..itself.clone() }));
        for (name, l) in own.iter().chain(&serves).chain(links.iter().skip(1)) {
            let changed = l.changed.filter(|at| !name.starts_with("project:") || heard.is_none_or(|h| h < *at));
            let over = l.over.filter(|_| l.over_by.as_deref() != Some(about));
            let found = match rule::stands(began, itself.reacts, over, changed, wanted) {
                Stands::AsAsked => continue,
                Stands::Changed => Trouble::Changed,
                Stands::Over => Trouble::Over,
            };
            if trouble.is_none() || (trouble, found) == (Some(Trouble::Changed), Trouble::Over) {
                (trouble, because) = (Some(found), Some(name.clone()));
            }
        }
    }
    if (itself.began.is_some() || itself.unseen) && way.end == End::Agent && !walk.cut {
        (trouble, because) = (Some(Trouble::Unasked), None);
    }
    let serves =
        serves.into_iter().map(|(about, l)| Served { about, title: l.title, over: l.over.is_some() }).collect();
    let steps = way.steps.into_iter().map(|(_, p)| p).collect();
    Ok(Some(Wish { end: way.end, steps, accountable, accountable_now, serves, trouble, because, cut: walk.cut }))
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WishOf")]
pub struct Which {
    /// The work, such as `run:9x2c`, `pull:12`, `ticket:k3f9` or `decision:7hd2`.
    pub of: String,
}
operation!(Show: Which => Wish, "wish.show", "Whose wish this is", "Whose request a piece of work serves: a person's own words or a workflow and who answers for it, then everyone who passed it on, and the ticket and goals that it is for. It says so if nobody asked, or if what it is for was closed or changed.");
impl Query for Show {
    fn run(v: &View, i: Which) -> Result<Wish, Fault> {
        of(v, &i.of)?.ok_or_else(|| Fault::not_found("such work"))
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WishAstrayIn")]
pub struct AstrayIn {
    /// Only the work of agents and workflows that you, or a team of yours, answer for.
    #[serde(default)]
    pub mine: bool,
}
/// Work of an agent that someone should look at.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WishAstray")]
pub struct Astray {
    /// The work, such as `pull:12`.
    pub about: String,
    pub title: String,
    /// The agent, or whoever answers for the workflow.
    pub by: String,
    pub trouble: Trouble,
    /// Why, in a sentence or two.
    pub what: String,
    /// What ended or changed, such as `ticket:k3f9`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub because: Option<String>,
    /// When the work began, in milliseconds since 1970.
    pub since: u64,
    /// What it is for changed, and its agent was told of that while it works. It may still need a look.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub told: bool,
    /// It is not open any more: it merged, and no person has looked at it.
    #[serde(default)]
    pub merged: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WishAstrayOut")]
pub struct AstrayOut {
    /// What began last comes first.
    pub items: Vec<Astray>,
    /// How many more there are.
    pub more: usize,
}
operation!(FindAstray: AstrayIn => AstrayOut, "wish.astray", "Work without a wish", "Work of agents that nobody asked for, or whose ticket or goal was closed or changed since it began, so that you can stop it, redirect it, or say that you want it. It lists what is open, and what nobody asked for and merged within the last week without a person.");
impl Query for FindAstray {
    fn run(v: &View, i: AstrayIn) -> Result<AstrayOut, Fault> {
        let me = v.actor().member.clone();
        let mut items = if i.mine { astray(v, Some((&me, &teams(v, &me)?)))? } else { astray(v, None)? };
        let more = items.len().saturating_sub(LISTED);
        items.truncate(LISTED);
        Ok(AstrayOut { items, more })
    }
}
fn teams(v: &View, me: &str) -> Result<Vec<String>, Fault> {
    Ok(v.teams_of(me)?.into_iter().collect())
}
/// The same for other areas, all of it.
pub fn astray(v: &View, of_whom: Option<Whose>) -> Result<Vec<Astray>, Fault> {
    let mut all = Vec::new();
    let link = v.service::<Wishes>()?.link;
    // What something else came of, such as a ticket with a pull request.
    let mut led = BTreeSet::new();
    for o in (v.service::<Wishes>()?.open)(v, of_whom)? {
        let Some(w) = of(v, &o.about)? else { continue };
        let (Some(trouble), Some(last)) = (w.trouble, w.steps.last()) else { continue };
        let merged = trouble == Trouble::Unasked && link(v, &o.about)?.is_some_and(|l| l.unseen);
        let told = match w.because.as_deref().filter(|_| trouble == Trouble::Changed) {
            Some(because) => link(v, because)?.is_some_and(|l| l.told.as_ref() == Some(&o.by)),
            None => false,
        };
        let what = match (trouble, w.because.as_deref().and_then(|b| b.split(':').next())) {
            (Trouble::Unasked, _) if merged => "Nobody asked for this work, and it merged without a person.",
            (Trouble::Unasked, _) => "Nobody asked for this work.",
            (Trouble::Changed, Some("project")) => {
                "The goal changed after this work began, and nothing shows yet that it has caught up."
            }
            (Trouble::Over, Some("ticket")) => "The ticket that this work is for was closed.",
            (Trouble::Over, _) => "The goal that this work is for is over.",
            (Trouble::Changed, _) if told => {
                "What was asked for changed after this work began, and its agent was told."
            }
            (Trouble::Changed, _) => "What was asked for changed after this work began.",
        };
        let before = w.steps.iter().filter_map(|s| s.about.clone()).filter(|a| *a != o.about);
        led.extend(before.map(|a| (a, w.because.clone())));
        all.push(Astray {
            title: last.title.clone(),
            about: o.about,
            by: o.by,
            trouble,
            what: what.into(),
            because: w.because,
            told,
            since: last.at.unwrap_or_default(),
            merged,
        });
    }
    // The same work is listed once, with the latest that came of it.
    all.retain(|a| !led.contains(&(a.about.clone(), a.because.clone())));
    all.sort_by(|a, b| b.since.cmp(&a.since).then_with(|| a.about.cmp(&b.about)));
    Ok(all)
}

operation!(Want: Which => Wish, "wish.want", "I want this", "Says that you want a piece of work to go on, although nobody had asked for it, or what it was for was closed or changed. From then on it counts as your wish. Only a person can say so.");
impl Command for Want {
    fn run(tx: &mut Tx, i: Which) -> Result<Wish, Fault> {
        let place = tx.place_of(&i.of)?;
        let (Some(place), true) = (place, of(tx, &i.of)?.is_some()) else {
            return Err(Fault::not_found("such work"));
        };
        tx.require(&place, Level::Write)?;
        let me = tx.actor().clone();
        if me.run.is_some() || tx.get::<Member>(&me.member)?.is_none_or(|m| m.is_agent()) {
            return Err(Fault::refuse(
                RefusalCode::NeedsPerson,
                "Only a person can say that they want this. Ask whoever answers for the work.",
            ));
        }
        tx.put(&Wanted { about: i.of.clone(), place: place.clone(), by: me.author(), at: tx.now() })?;
        tx.emit(&place, &i.of, &WantedNow { about: i.of.clone() })?;
        of(tx, &i.of)?.ok_or_else(|| Fault::not_found("such work"))
    }
}
