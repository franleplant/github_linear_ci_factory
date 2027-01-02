//! What the author was unsure of (PR-19): what was tried and given up, what was assumed because
//! nobody had said, and what they are least sure of. A person confirms or corrects assumptions,
//! which the ticket then says too, and a correction sends the pull request back to its author.

use crate::life;
use crate::model::*;
use crate::ops::{Detail, mine, show};
use crate::others::others;
use kernel::*;
use objects::Oid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub fn register(r: Registry) -> Registry {
    r.command::<SayUnsure>().command::<Settle>().command::<HaveShown>()
}

/// What an author was unsure of. Leave a list empty if there is nothing to say.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Unsure {
    /// What was tried and given up, and why.
    #[serde(default)]
    pub tried: Vec<String>,
    /// What was assumed about what people want, where nobody had said.
    #[serde(default)]
    pub assumed: Vec<String>,
    /// What is most likely to be wrong, or was hardest to check.
    #[serde(default)]
    pub least_sure: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DoubtKind {
    Assumed,
    LeastSure,
    Tried,
}
/// What the agent that made this said when its work was over, where it did not say it here. It may have said it
/// where not everyone can read it, so it is looked up for whoever asks.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AtEnd {
    /// What is left all the same.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<String>,
    /// What it took for granted where nobody had said. Settle each with `pulls.settle_assumption`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumed: Vec<String>,
    /// What it had left or taken for granted before, and says does not hold any more. Nobody checked that.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settled: Vec<String>,
    /// Its run had read something from outside.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub untrusted: bool,
    /// It left or guessed more, and you cannot see what, because its run read something that you cannot.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}
impl AtEnd {
    pub fn is_empty(&self) -> bool {
        self.left.is_empty() && self.assumed.is_empty() && !self.hidden
    }
}
/// An acceptance criterion of a ticket.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CriterionOf")]
pub struct Criterion {
    pub ticket: String,
    pub criterion: String,
}
/// One thing the author was unsure of.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AuthorDoubt")]
pub struct Doubt {
    pub pull: u64,
    pub repo: String,
    /// Counts from 1 on each pull request.
    pub n: u64,
    pub kind: DoubtKind,
    pub text: String,
    pub origin: Origin,
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
    /// Its author did not say this. No evidence addresses this criterion, and someone said whether that is all
    /// right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<Criterion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled: Option<SettledDoubt>,
}
/// What a person said about an assumption.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SettledDoubt {
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
    /// The last commit then. New ones answer a correction.
    pub head: Oid,
    /// What holds instead. Absent if the assumption is right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correction: Option<String>,
    /// The ticket that says so now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
    pub origin: Origin,
}
impl Record for Doubt {
    const TABLE: &'static str = "pull_doubt";
    type Key = (u64, u64);
    fn key(&self) -> Self::Key {
        (self.pull, self.n)
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn origins(&self) -> Vec<&Origin> {
        std::iter::once(&self.origin).chain(self.settled.iter().map(|s| &s.origin)).collect()
    }
}

/// A criterion that no evidence addresses, so the pull request leaves open whether it holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Unaddressed {
    #[serde(flatten)]
    pub about: Criterion,
    pub text: String,
    /// The claim that it is, for linking a check to it with `evidence.link`. It is there already, so
    /// nobody has to add it.
    #[serde(default)]
    pub claim: String,
}
/// What a ticket is told about an assumption.
pub struct Answer<'a> {
    pub ticket: &'a str,
    pub pull: u64,
    pub assumption: &'a str,
    /// The assumption is that this criterion may stay open.
    pub criterion: Option<&'a str>,
    pub correction: Option<&'a str>,
    /// Someone said this before and takes it back: the correction, if it was one.
    pub instead_of: Option<Option<&'a str>>,
}

pub fn all(v: &View, pull: u64) -> Result<Vec<Doubt>, Fault> {
    Ok(v.list::<Doubt>(&(pull,), None, usize::MAX)?.items)
}
/// What Plumbline finds that the author left out, as far as the reader can see it.
pub(crate) fn unaddressed(v: &View, p: &Pull, known: &[Doubt]) -> Result<Vec<Unaddressed>, Fault> {
    if p.state.is_finished() {
        return Ok(vec![]);
    }
    let mut found = (others(v)?.unaddressed)(v, p)?;
    // What a person corrected is no assumption: it is said, and stands among the claims.
    // New commits that still show nothing of what was asked for leave it open again.
    let asked_before = |d: &Doubt| d.settled.as_ref().is_some_and(|s| s.correction.is_some() && s.head != p.head);
    let said = |d: &Doubt, u: &Unaddressed| match &d.about {
        Some(about) => *about == u.about && !asked_before(d),
        None => d.settled.as_ref().is_some_and(|s| s.correction.as_ref() == Some(&u.text)),
    };
    found.retain(|u| !known.iter().any(|d| said(d, u)));
    Ok(found)
}
/// What its agent said at the end that is not among these already.
pub fn at_end(v: &View, p: &Pull, known: &[Doubt]) -> Result<AtEnd, Fault> {
    let mut said = (others(v)?.at_end)(v, p)?;
    said.assumed.retain(|a| !known.iter().any(|d| d.text == *a));
    Ok(said)
}
/// Corrections that nothing has been done about yet.
pub fn corrected(v: &View, p: &Pull) -> Result<Vec<Doubt>, Fault> {
    let waits = |d: &Doubt| d.settled.as_ref().is_some_and(|s| s.correction.is_some() && s.head == p.head);
    Ok(all(v, p.id)?.into_iter().filter(waits).collect())
}

/// What a member asked its author for, or said instead of what it assumed, while nothing they said since is about it.
pub struct SentBack {
    pub by: Author,
    /// So many of these are criteria that they want evidence for.
    pub wanted: usize,
    /// Of those, so many still have none although there are new commits.
    pub unshown: usize,
}
impl Doubt {
    /// Nothing the author assumed was wrong: a person wants to see that a criterion holds.
    pub fn is_wanted(&self) -> bool {
        self.about.is_some() && self.settled.as_ref().is_some_and(|s| s.correction.as_ref() == Some(&self.text))
    }
}
/// What was sent back and has new commits since, for each person who did that. Whoever approved it after that, and not
/// through a program, has seen that it is good enough.
pub fn came_back(v: &View, p: &Pull) -> Result<Vec<SentBack>, Fault> {
    let known = all(v, p.id)?;
    let mut old = known.iter().filter_map(|d| Some((d, d.settled.as_ref()?)));
    if p.state.is_finished() || !old.any(|(_, s)| s.correction.is_some() && s.head != p.head) {
        return Ok(vec![]);
    }
    let reviews = crate::count::reviews(v, p.id)?;
    let open = unaddressed(v, p, &known)?;
    let mut found: Vec<SentBack> = Vec::new();
    for d in &known {
        let Some(s) = d.settled.as_ref().filter(|s| s.correction.is_some() && s.head != p.head) else { continue };
        let theirs = |r: &Review| r.by.member == s.by.member && r.by.client.is_none() && r.by.run.is_none();
        let good = |r: &Review| r.at >= s.at && r.verdict == Verdict::Approve && r.head != s.head;
        if reviews.iter().any(|r| theirs(r) && good(r) && r.set_aside.is_none()) {
            continue;
        }
        let at = match found.iter().position(|f| f.by.member == s.by.member) {
            Some(at) => at,
            None => {
                found.push(SentBack { by: s.by.clone(), wanted: 0, unshown: 0 });
                found.len() - 1
            }
        };
        if d.is_wanted() {
            found[at].wanted += 1;
            found[at].unshown += usize::from(open.iter().any(|u| d.about.as_ref() == Some(&u.about)));
        }
    }
    Ok(found)
}

fn line(text: &str) -> Result<String, Fault> {
    let text = text.trim();
    if text.is_empty() || text.len() > 2_000 {
        return Err(Fault::invalid("Say each thing in 1 to 2,000 bytes."));
    }
    Ok(text.to_owned())
}
/// An agent says what it was unsure of before anyone is asked to look (PR-19).
pub(crate) fn has_to_say(v: &View, p: &Pull) -> Result<(), Fault> {
    let agent = v.as_system("whether the author is an agent", |v| v.get::<Member>(&p.author.member))?;
    if p.said_unsure || p.reverts.is_some() || !agent.is_some_and(|m| m.is_agent()) {
        return Ok(());
    }
    Err(Fault::invalid(
        "Say in `unsure` what you tried and gave up, what you assumed because nobody had said, and what you are least sure of. Leave a list empty if there is nothing to say. For a draft, use pulls.say_unsure.",
    ))
}
/// Adds to what the author was unsure of. The caller made sure that the actor may.
pub(crate) fn add(tx: &mut Tx, p: &Pull, u: Unsure) -> Result<(), Fault> {
    const MOST: usize = 50;
    let had = all(tx, p.id)?;
    let mut n = had.last().map_or(0, |d| d.n);
    let kinds = [(DoubtKind::Tried, u.tried), (DoubtKind::Assumed, u.assumed), (DoubtKind::LeastSure, u.least_sure)];
    let (by, at) = (tx.actor().author(), tx.now());
    let mut added = 0;
    for (kind, text) in kinds.into_iter().flat_map(|(k, all)| all.into_iter().map(move |t| (k, t))) {
        let text = line(&text)?;
        if had.iter().any(|d| d.kind == kind && d.text == text) {
            continue;
        }
        (n, added) = (n + 1, added + 1);
        if had.len() + added > MOST {
            return Err(Fault::invalid("Name at most 50 things in all: those that someone has to know about."));
        }
        let origin = tx.origin(&p.scope(), &[&text], None)?;
        let (pull, repo) = (p.id, p.repo.clone());
        let d = Doubt { pull, repo, n, kind, text, origin, by: by.clone(), at, about: None, settled: None };
        tx.as_system("an author without write access can say what they were unsure of", |tx| tx.put(&d))?;
    }
    Ok(())
}

operation!(SayUnsure: SayUnsureIn => Detail, "pulls.say_unsure", "Say what you were unsure of", "Adds what you tried and gave up, what you assumed because nobody had said, and what you are least sure of. People see your assumptions first, and confirm or correct them.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SayUnsureIn {
    pub pull: u64,
    #[serde(flatten)]
    pub unsure: Unsure,
    /// Numbers of those you take back. Only your own, and only while nobody has answered them.
    #[serde(default)]
    pub remove: Vec<u64>,
}
impl Command for SayUnsure {
    fn run(tx: &mut Tx, i: SayUnsureIn) -> Result<Detail, Fault> {
        let mut p = mine(tx, i.pull)?;
        if p.state.is_finished() {
            return Err(Fault::conflict("This is finished. Say it in the conversation instead."));
        }
        for n in &i.remove {
            let d = tx.get::<Doubt>(&(p.id, *n))?.ok_or_else(|| Fault::not_found("such entry on this pull request"))?;
            if d.by.member != tx.actor().member || d.settled.is_some() {
                return Err(Fault::conflict(
                    "You can take back only what you said yourself, while nobody has answered it.",
                ));
            }
            tx.as_system("it is their own", |tx| tx.remove(&d))?;
        }
        add(tx, &p, i.unsure)?;
        p.said_unsure |= p.is_author(&tx.actor().member);
        life::save(tx, &mut p)?;
        tx.emit(&p.scope(), &p.subject(), &UnsureSaid { pull: p.id, repo: p.repo.clone() })?;
        show(tx, p)
    }
}

operation!(Settle: SettleIn => Detail, "pulls.settle_assumption", "Settle assumption", "Says whether something the author assumed is right. The ticket then says so too, and a correction becomes one of its acceptance criteria and sends the pull request back to its author. Takes a person who can write to the ticket.", NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SettleIn {
    pub pull: u64,
    /// The number of the assumption.
    #[serde(default)]
    pub n: Option<u64>,
    /// Instead of a number: a criterion that no evidence addresses. Confirming says that it may stay
    /// open.
    #[serde(default)]
    pub about: Option<Criterion>,
    /// Instead of a number: what its agent took for granted, word for word as in `at_end`. Everyone who can read
    /// the pull request sees it from then on.
    #[serde(default)]
    pub said: Option<String>,
    /// What holds instead. Leave it out if the assumption is right.
    #[serde(default)]
    pub correction: Option<String>,
    /// The ticket that is to say so. Needed only if the pull request finishes several.
    #[serde(default)]
    pub ticket: Option<String>,
}
impl Command for Settle {
    fn run(tx: &mut Tx, i: SettleIn) -> Result<Detail, Fault> {
        let p = settle(tx, i)?;
        show(tx, p)
    }
}

operation!(HaveShown: HaveShownIn => Detail, "pulls.have_shown", "Ask for what is not shown", "Sends a pull request back to its author, because nothing shows that it does what these criteria of its tickets ask for. An agent of Plumbline goes on with it by itself. It cannot merge until something shows them, or you say that they may stay open or approve it with its new commits. Takes a person who can write to the tickets.", NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HaveShownIn {
    pub pull: u64,
    /// Those that no evidence addresses, from `unaddressed` of pulls.get.
    pub criteria: Vec<Criterion>,
}
impl Command for HaveShown {
    fn run(tx: &mut Tx, i: HaveShownIn) -> Result<Detail, Fault> {
        const MOST: usize = 50;
        if i.criteria.is_empty() || i.criteria.len() > MOST {
            return Err(Fault::invalid("Name 1 to 50 criteria that have to be shown."));
        }
        let p = get(tx, i.pull)?;
        let open = unaddressed(tx, &p, &all(tx, p.id)?)?;
        for about in i.criteria {
            let Some(u) = open.iter().find(|u| u.about == about) else {
                return Err(Fault::conflict(
                    "Something shows one of these by now, or it was settled. Look at what is still open.",
                ));
            };
            let i = SettleIn {
                pull: p.id,
                n: None,
                about: Some(about),
                said: None,
                correction: Some(u.text.clone()),
                ticket: None,
            };
            settle(tx, i)?;
        }
        show_now(tx, p.id)
    }
}
fn show_now(tx: &mut Tx, id: u64) -> Result<Detail, Fault> {
    let p = get(tx, id)?;
    show(tx, p)
}
fn settle(tx: &mut Tx, i: SettleIn) -> Result<Pull, Fault> {
    let mut p = get(tx, i.pull)?;
    if p.state.is_finished() {
        return Err(Fault::conflict("This is finished. Open a ticket for what should be different."));
    }
    let correction = i.correction.as_deref().map(line).transpose()?;
    let known = all(tx, p.id)?;
    let mut d = match (i.n, i.about, i.said) {
        (Some(n), None, None) => known.into_iter().find(|d| d.n == n && d.kind == DoubtKind::Assumed),
        (None, Some(about), None) => match known.iter().find(|d| d.about.as_ref() == Some(&about)) {
            Some(d) => Some(d.clone()),
            None => {
                let found = unaddressed(tx, &p, &known)?.into_iter().find(|u| u.about == about);
                let n = known.last().map_or(0, |d| d.n) + 1;
                found.map(|u| fresh(tx, &p, n, u)).transpose()?
            }
        },
        (None, None, Some(said)) => {
            let end = at_end(tx, &p, &known)?;
            let n = known.last().map_or(0, |d| d.n) + 1;
            let found = end.assumed.into_iter().find(|a| *a == said);
            found.map(|text| from_end(tx, &p, n, text, end.untrusted)).transpose()?
        }
        _ => {
            return Err(Fault::invalid(
                "Give one of these: the number of an assumption, a criterion, or what its agent said at the end.",
            ));
        }
    }
    .ok_or_else(|| Fault::not_found("such assumption on this pull request"))?;
    let ticket = match (&d.about, &d.settled) {
        (Some(c), _) => Some(c.ticket.clone()),
        (None, Some(before)) => before.ticket.clone(),
        (None, None) => which(tx, &p, i.ticket)?,
    };
    match &ticket {
        Some(ticket) => {
            let answer = Answer {
                ticket,
                pull: p.id,
                assumption: &d.text,
                criterion: d.about.as_ref().map(|c| c.criterion.as_str()),
                correction: correction.as_deref(),
                instead_of: d.settled.as_ref().map(|s| s.correction.as_deref()),
            };
            (others(tx)?.answered)(tx, &answer)?;
        }
        // Nobody but those who can change the code says what it is for.
        None => tx.require(&p.scope(), Level::Write)?,
    }
    let origin = tx.origin(&p.scope(), &[correction.as_deref().unwrap_or_default()], None)?;
    let e = AssumptionSettled { pull: p.id, repo: p.repo.clone(), assumption: d.n, corrected: correction.is_some() };
    let (by, at) = (tx.actor().author(), tx.now());
    d.settled = Some(SettledDoubt { by, at, head: p.head, correction, ticket, origin });
    tx.as_system("whoever says what the ticket asks for says whether this does it", |tx| {
        tx.put(&d)?;
        if !e.corrected {
            return if corrected(tx, &p)?.is_empty() { crate::hand::nothing_corrected(tx, p.id) } else { Ok(()) };
        }
        // They looked at it, and are asked again once there is something new.
        let me = Subject::Member(tx.actor().member.clone());
        if p.reviewers.iter().any(|a| a.who == me) {
            p.reviewers.retain(|a| a.who != me);
            life::save(tx, &mut p)?;
        }
        // Evidence can show that a criterion holds, and the merge waits for that. Nothing but a look shows that what
        // was wrong is right now, so this does not merge by itself any more.
        if d.is_wanted() {
            life::unqueue(tx, &mut p, "Someone asks for evidence of what its ticket asks for.")
        } else {
            life::hold_back(tx, p.id, "Something it assumed was corrected.")
        }
    })?;
    let p = get(tx, p.id)?;
    tx.emit(&p.scope(), &p.subject(), &e)?;
    Ok(p)
}
fn fresh(tx: &Tx, p: &Pull, n: u64, u: Unaddressed) -> Result<Doubt, Fault> {
    Ok(Doubt {
        pull: p.id,
        repo: p.repo.clone(),
        n,
        kind: DoubtKind::Assumed,
        origin: tx.origin(&p.scope(), &[&u.text], None)?,
        text: u.text,
        by: tx.actor().author(),
        at: tx.now(),
        about: Some(u.about),
        settled: None,
    })
}
/// Something that a merged change took for granted turned out wrong, which whoever reads it later has to know. The
/// caller made sure that the actor may have it repaired.
pub fn proved_wrong(
    tx: &mut Tx,
    p: &Pull,
    wrong: impl Fn(&str) -> bool,
    right: &str,
    ticket: Option<&str>,
) -> Result<(), Fault> {
    let waits = |d: &Doubt| d.kind == DoubtKind::Assumed && d.settled.is_none() && wrong(&d.text);
    let mut known = all(tx, p.id)?;
    let end = at_end(tx, p, &known)?;
    let mut n = known.last().map_or(0, |d| d.n);
    for text in end.assumed.into_iter().filter(|a| wrong(a)) {
        n += 1;
        known.push(from_end(tx, p, n, text, end.untrusted)?);
    }
    for mut d in known.into_iter().filter(waits) {
        let origin = tx.origin(&p.scope(), &[right], None)?;
        let (by, at, correction) = (tx.actor().author(), tx.now(), Some(line(right)?));
        d.settled = Some(SettledDoubt { by, at, head: p.head, correction, ticket: ticket.map(str::to_owned), origin });
        let e = AssumptionSettled { pull: p.id, repo: p.repo.clone(), assumption: d.n, corrected: true };
        tx.as_system("whoever may have it repaired says why", |tx| tx.put(&d))?;
        tx.emit(&p.scope(), &p.subject(), &e)?;
    }
    Ok(())
}
/// What its agent said at the end is its own word, whoever answers it.
fn from_end(tx: &mut Tx, p: &Pull, n: u64, text: String, untrusted: bool) -> Result<Doubt, Fault> {
    let origin = |tx: &mut Tx| tx.origin(&p.scope(), &[&text], None);
    let origin = if untrusted { tx.from_outside(origin)? } else { origin(tx)? };
    let (pull, repo, by, at) = (p.id, p.repo.clone(), p.author.clone(), tx.now());
    Ok(Doubt { pull, repo, n, kind: DoubtKind::Assumed, text, origin, by, at, about: None, settled: None })
}
/// The ticket to tell, among those that the actor can see.
fn which(tx: &Tx, p: &Pull, named: Option<String>) -> Result<Option<String>, Fault> {
    if let Some(t) = named {
        let t = t.trim_start_matches("ticket:").to_owned();
        return match p.closes.contains(&t) && tx.place_of(&format!("ticket:{t}"))?.is_some() {
            true => Ok(Some(t)),
            false => Err(Fault::not_found("such ticket that this pull request finishes")),
        };
    }
    match p.closes.as_slice() {
        [] => Ok(None),
        [one] if tx.place_of(&format!("ticket:{one}"))?.is_some() => Ok(Some(one.clone())),
        [_] => Err(Fault::conflict(
            "This is for a ticket that you cannot see. Someone who can write to that ticket has to settle this.",
        )),
        _ => Err(Fault::invalid("This finishes several tickets. Name in `ticket` the one this is about.")),
    }
}
