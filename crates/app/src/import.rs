//! What imported items become in each area.

use crate::objects::Product;
use ::import::item::{Course, Data, Item, Link, PullCourse, Stage, Verdict, What};
use ::import::services::send::{self, Change, Opening, Telling, TicketChange};
use ::import::write::Into;
use ::import::{Ready, Target, Targets};
use chat::arrive::Seen;
use chat::model::Message;
use code::arrive::{self as repositories, ArrivingRelease, Fetched, Source};
use code::model::Ref;
use kernel::*;
use pulls::arrive::{self as proposals, ArrivingReview, LinesThere, MergedThere};
use serde_json::{Map, Value, json};
use tickets::arrive::plans::{self, ArrivingCycle, ArrivingProject};
use tickets::arrive::{self, Arriving, Beginning};
use tickets::model::{Category, Relation, RelationKind, Ticket};
use tickets::ops::{LinkIn, LinkKind, link, unlink};
use tickets::projects::{self, Project, ProjectState};

pub fn targets() -> Targets {
    Targets(Box::new(Areas))
}
struct Areas;

fn stage(s: Stage) -> Category {
    match s {
        Stage::Triage => Category::Triage,
        Stage::Backlog => Category::Backlog,
        Stage::NotStarted => Category::NotStarted,
        Stage::InProgress => Category::InProgress,
        Stage::InReview => Category::InReview,
        Stage::Done => Category::Done,
        Stage::Cancelled => Category::Cancelled,
    }
}
fn course(c: Course) -> ProjectState {
    match c {
        Course::Planned => ProjectState::Planned,
        Course::Active => ProjectState::Active,
        Course::Paused => ProjectState::Paused,
        Course::Done => ProjectState::Done,
        Course::Cancelled => ProjectState::Cancelled,
    }
}
fn kind(l: Link) -> LinkKind {
    match l {
        Link::BlockedBy => LinkKind::BlockedBy,
        Link::ChildOf => LinkKind::ChildOf,
        Link::RelatedTo => LinkKind::RelatedTo,
        Link::FoundWhile => LinkKind::FoundWhile,
        Link::Replaces => LinkKind::Replaces,
        Link::DuplicateOf => LinkKind::DuplicateOf,
    }
}
/// Whoever wrote it. What has no author there is by whoever imports it.
fn writer(tx: &mut Tx, to: &Into, item: &Item) -> Result<String, Fault> {
    match &item.by {
        Some(p) => to.member(tx, p),
        None => Ok(to.import.by.member.clone()),
    }
}
fn id(subject: &str) -> &str {
    subject.split_once(':').map_or(subject, |(_, id)| id)
}
/// `review:12/345`, a review of pull request 12.
fn review(subject: &str) -> Result<(u64, u64), Fault> {
    let ids = id(subject).split_once('/').and_then(|(p, r)| Some((p.parse().ok()?, r.parse().ok()?)));
    ids.ok_or_else(|| Fault::Broken(format!("no review: {subject}")))
}
fn pull(subject: &str) -> Result<u64, Fault> {
    id(subject).parse().map_err(|_| Fault::Broken(format!("no pull request: {subject}")))
}
/// `release:repository/release`.
fn release(subject: &str) -> Result<(&str, &str), Fault> {
    id(subject).split_once('/').ok_or_else(|| Fault::Broken(format!("no release: {subject}")))
}
/// What it was made of has to be here.
fn needed(to: &Into, v: &View, key: &str, what: &str) -> Result<String, Fault> {
    let s =
        to.subject(v, key)?.ok_or_else(|| Fault::conflict(format!("The {what} it belongs to was not imported.")))?;
    Ok(id(&s).to_owned())
}
/// A change that a comment proposes, as GitHub and GitLab write it in the text.
fn suggested(text: &str) -> Option<String> {
    let (_, rest) = text.split_once("```suggestion")?;
    // GitLab says after it how many lines it is about.
    let (_, rest) = rest.split_once('\n')?;
    if rest.starts_with("```") {
        return Some(String::new());
    }
    rest.split_once("\n```").map(|(s, _)| s.replace('\r', ""))
}

/// `link:` with the kind and both tickets.
fn ends(subject: &str) -> Result<LinkIn, Fault> {
    let all: Vec<&str> = id(subject).split(' ').collect();
    let [ticket, k, other] = all[..] else { return Err(Fault::Broken(format!("no link: {subject}"))) };
    Ok(LinkIn { ticket: ticket.into(), kind: serde_json::from_value(json!(k))?, other: other.into(), epoch: None })
}
fn is_there(v: &View, l: &LinkIn) -> Result<bool, Fault> {
    let related = |kind: RelationKind| {
        let r = Relation { ticket: l.ticket.clone(), kind, other: l.other.clone(), team: String::new() };
        Ok(v.get::<Relation>(&r.key())?.is_some())
    };
    let ticket = || v.get::<Ticket>(&l.ticket);
    match l.kind {
        LinkKind::BlockedBy => Ok(v.get::<tickets::model::Block>(&(l.ticket.clone(), l.other.clone()))?.is_some()),
        LinkKind::ChildOf => Ok(ticket()?.is_some_and(|t| t.parent.as_ref() == Some(&l.other))),
        LinkKind::DuplicateOf => Ok(ticket()?.is_some_and(|t| t.duplicate_of.as_ref() == Some(&l.other))),
        LinkKind::RelatedTo => related(RelationKind::RelatedTo),
        LinkKind::FoundWhile => related(RelationKind::FoundWhile),
        LinkKind::Replaces => related(RelationKind::Replaces),
        LinkKind::PullRequest | LinkKind::Run | LinkKind::Decision => Ok(false),
    }
}

fn back(c: Category) -> Stage {
    match c {
        Category::Triage => Stage::Triage,
        Category::Backlog => Stage::Backlog,
        Category::NotStarted => Stage::NotStarted,
        Category::InProgress => Stage::InProgress,
        Category::InReview => Stage::InReview,
        Category::Done => Stage::Done,
        Category::Cancelled | Category::Duplicate => Stage::Cancelled,
    }
}
/// A ticket is there, or was made in this team since the two are kept in step.
fn belongs(v: &View, to: &Into, subject: &str) -> Result<bool, Fault> {
    if to.there(v, subject)?.is_some() {
        return Ok(true);
    }
    // With several teams or repositories there, nobody said which one is meant.
    let since = to.import.step.as_ref().filter(|_| to.import.within.len() == 1).map(|s| s.at);
    let t = v.get::<Ticket>(&id(subject).to_owned())?;
    Ok(t.zip(since).is_some_and(|(t, since)| t.team == to.import.team && t.created_at >= since))
}
/// A pull request that was opened here from a branch of a repository that is kept in step, with the
/// key of that repository.
fn begun(v: &View, to: &Into, id: u64) -> Result<Option<(pulls::Pull, String)>, Fault> {
    let since = to.import.step.as_ref().map(|s| s.at);
    let Some(p) = v.get::<pulls::Pull>(&id)?.filter(|p| since.is_some_and(|s| p.created_at >= s)) else {
        return Ok(None);
    };
    if p.from.repo != p.repo || !matches!(p.state, pulls::State::Open | pulls::State::Draft) {
        return Ok(None);
    }
    Ok(to.there(v, &format!("repo:{}", p.repo))?.map(|a| (p, a.key)))
}
fn opening(v: &View, to: &Into, id: u64) -> Result<Telling, Fault> {
    let Some((p, repo)) = begun(v, to, id)? else { return Ok(Telling::Nothing) };
    if !repositories::is_there(v, &p.repo, &p.from.branch, p.head)? {
        return Ok(Telling::Wait);
    }
    Ok(Telling::Tell(Change::Open(Opening {
        repo,
        title: p.title.clone(),
        description: to.told(v, &p.description)?,
        branch: p.from.branch.clone(),
        into: p.into.clone(),
        draft: p.state == pulls::State::Draft,
    })))
}
/// The message that the thread of this one is about.
fn root(v: &View, m: &Message) -> Result<Option<Message>, Fault> {
    let id = m.conversation.strip_prefix("thread:");
    Ok(id.map(|id| chat::spot::message_by_id(v, id)).transpose()?.flatten())
}
/// It was said here about something that is there, since the two are kept in step.
fn spoken(v: &View, to: &Into, m: &Message, kind: &str) -> Result<bool, Fault> {
    if kind == "message.imported" || to.import.step.as_ref().is_none_or(|s| m.at < s.at) || m.deleted_by.is_some() {
        return Ok(false);
    }
    let on = root(v, m)?.map_or_else(|| m.conversation.clone(), |r| r.conversation);
    match on.split(':').next() {
        Some("ticket") => belongs(v, to, &on),
        Some("pull") => Ok(to.there(v, &on)?.is_some() || begun(v, to, pull(&on)?)?.is_some()),
        _ => Ok(false),
    }
}

impl Target for Areas {
    fn team(&self, tx: &mut Tx, name: &str) -> Result<String, Fault> {
        let plain: String =
            name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' }).collect();
        let words: Vec<&str> = plain.split_whitespace().collect();
        let handle: String = words.join("-").chars().take(40).collect();
        let handle = Some(handle.trim_end_matches('-').to_owned()).filter(|h| !h.is_empty());
        let handle = handle.unwrap_or_else(|| "team".into());
        let new = ::access::teams::CreateTeamIn { name: name.into(), handle: handle.clone(), visibility: None };
        ::access::teams::CreateTeam::run(tx, new)?;
        Ok(handle)
    }
    fn map(&self, tx: &mut Tx, to: &Into, item: &Item) -> Result<Value, Fault> {
        // Tickets of a plan that did not come along are in none.
        let planned = |tx: &Tx, key: &Option<String>| {
            Ok::<_, Fault>(key.as_ref().map(|k| to.subject(tx, k)).transpose()?.flatten().map(|s| id(&s).to_owned()))
        };
        match &item.data {
            Data::Repository(r) => Ok(serde_json::to_value(repositories::Arriving {
                name: r.name.clone(),
                description: r.description.clone(),
            })?),
            Data::Pull(p) => {
                let tickets = p.closes.iter().map(|k| planned(tx, &Some(k.clone()))).collect::<Result<Vec<_>, _>>()?;
                let merged = match &p.merged {
                    Some(m) => Some(MergedThere {
                        commit: m.commit.clone(),
                        before: m.before.clone(),
                        at: m.at,
                        by: m.by.as_ref().map(|b| to.member(tx, b)).transpose()?.unwrap_or_default(),
                    }),
                    None => None,
                };
                let mut reviewers = Vec::new();
                for r in &p.reviewers {
                    reviewers.extend(to.matched(tx, r)?);
                }
                Ok(serde_json::to_value(proposals::Arriving {
                    by: writer(tx, to, item)?,
                    repo: needed(to, tx, &p.repo, "repository")?,
                    title: p.title.clone(),
                    description: to.text(tx, item, &p.description)?,
                    state: match p.course {
                        PullCourse::Draft => pulls::State::Draft,
                        PullCourse::Open => pulls::State::Open,
                        PullCourse::Merged => pulls::State::Merged,
                        PullCourse::Closed => pulls::State::Closed,
                    },
                    branch: p.branch.clone(),
                    into: p.into.clone(),
                    head: p.head.clone(),
                    closes: tickets.into_iter().flatten().collect(),
                    reviewers,
                    merged,
                    closed_at: p.closed_at,
                })?)
            }
            Data::Review(r) => Ok(serde_json::to_value(ArrivingReview {
                pull: pull(&needed(to, tx, &r.on, "pull request")?)?,
                by: writer(tx, to, item)?,
                verdict: match r.verdict {
                    Verdict::Approve => pulls::model::Verdict::Approve,
                    Verdict::RequestChanges => pulls::model::Verdict::RequestChanges,
                    Verdict::Comment => pulls::model::Verdict::Comment,
                },
                text: to.text(tx, item, &r.text)?,
                head: r.commit.clone(),
            })?),
            Data::Release(r) => {
                let mut files = Vec::new();
                for f in &r.files {
                    files.extend(to.file(tx, &f.url)?.map(|k| (f.name.clone(), k.hash)));
                }
                Ok(serde_json::to_value(ArrivingRelease {
                    by: writer(tx, to, item)?,
                    repo: needed(to, tx, &r.repo, "repository")?,
                    tag: r.tag.clone(),
                    title: r.title.clone(),
                    notes: to.text(tx, item, &r.notes)?,
                    early: r.early,
                    published_at: r.published_at,
                    files,
                })?)
            }
            Data::Project(p) => {
                let lead = p.lead.as_ref().map(|l| to.matched(tx, l)).transpose()?.flatten();
                let one = |m: &::import::item::Milestone| projects::Milestone {
                    id: plans::milestone(&m.key),
                    name: m.name.clone(),
                    date: m.date.clone(),
                };
                Ok(serde_json::to_value(ArrivingProject {
                    by: writer(tx, to, item)?,
                    name: p.name.clone(),
                    goal: to.text(tx, item, &p.goal)?,
                    state: course(p.course),
                    lead,
                    start: p.start.clone(),
                    target: p.target.clone(),
                    milestones: p.milestones.iter().map(one).collect(),
                })?)
            }
            Data::Channel(c) => Ok(serde_json::to_value(chat::arrive::ArrivingChannel {
                by: writer(tx, to, item)?,
                name: c.name.clone(),
                purpose: to.text(tx, item, &c.purpose)?,
                topic: to.text(tx, item, &c.topic)?,
                archived: c.archived,
            })?),
            Data::Cycle(c) => Ok(serde_json::to_value(ArrivingCycle {
                number: c.number,
                first_day: c.start.clone(),
                last_day: c.end.clone(),
            })?),
            Data::Ticket(t) => {
                let t = (**t).clone();
                let assignee = t.assignee.as_ref().map(|p| to.matched(tx, p)).transpose()?.flatten();
                let project = planned(tx, &t.project)?;
                let cycle = planned(tx, &t.cycle)?;
                let criteria = t.criteria.iter().map(|c| to.text(tx, item, c)).collect::<Result<_, _>>()?;
                Ok(serde_json::to_value(Arriving {
                    by: writer(tx, to, item)?,
                    description: to.text(tx, item, &t.description)?,
                    criteria,
                    title: t.title,
                    kind: t.kind,
                    category: stage(t.stage),
                    status: t.status,
                    priority: t.priority,
                    assignee,
                    labels: t.labels,
                    estimate: t.estimate,
                    start: t.start,
                    due: t.due,
                    put_off: t.put_off,
                    milestone: t.milestone.filter(|_| project.is_some()).map(|m| plans::milestone(&m)),
                    project,
                    cycle,
                    reason: t.reason,
                    closed_at: t.closed_at,
                })?)
            }
            Data::Comment(c) => {
                let on = to.subject(tx, &c.on)?;
                let on = on.ok_or_else(|| Fault::conflict("What it was written on was not imported."))?;
                let under = c.under.as_ref().map(|u| to.subject(tx, u)).transpose()?.flatten();
                let answered = under.map(|u| chat::spot::message_by_id(tx, id(&u))).transpose()?.flatten();
                // An answer to an answer is in the same thread.
                let conversation = answered.map_or(on, |m| match m.conversation.starts_with("thread:") {
                    true => m.conversation,
                    false => format!("thread:{}", m.id),
                });
                let (text, by) = (to.text(tx, item, &c.text)?, writer(tx, to, item)?);
                Ok(serde_json::to_value(chat::arrive::Arriving { conversation, text, by })?)
            }
            Data::Link { from, to: other, kind: k } => {
                let (Some(from), Some(other)) = (to.subject(tx, from)?, to.subject(tx, other)?) else {
                    return Err(Fault::conflict("One of the two tickets was not imported."));
                };
                let mut kind = kind(*k);
                // Being a duplicate closes a ticket here, and it is still open there.
                if kind == LinkKind::DuplicateOf
                    && tx.get::<Ticket>(&id(&from).to_owned())?.is_some_and(|t| !t.category.is_closed())
                {
                    kind = LinkKind::RelatedTo;
                }
                Ok(json!({ "ticket": id(&from), "kind": kind, "other": id(&other) }))
            }
        }
    }

    fn now(&self, v: &View, what: What, subject: &str) -> Result<Option<Value>, Fault> {
        Ok(match what {
            What::Repository => repositories::now(v, id(subject))?.map(serde_json::to_value).transpose()?,
            What::Pull => proposals::now(v, pull(subject)?)?.map(serde_json::to_value).transpose()?,
            What::Review => {
                let (p, r) = review(subject)?;
                proposals::review(v, p, r)?.map(serde_json::to_value).transpose()?
            }
            What::Release => {
                let (repo, r) = release(subject)?;
                repositories::release(v, repo, r)?.map(serde_json::to_value).transpose()?
            }
            What::Project => plans::project(v, id(subject))?.map(serde_json::to_value).transpose()?,
            What::Channel => chat::arrive::channel(v, id(subject))?.map(serde_json::to_value).transpose()?,
            What::Cycle => plans::cycle(v, id(subject))?.map(serde_json::to_value).transpose()?,
            What::Ticket => arrive::now(v, id(subject))?.map(serde_json::to_value).transpose()?,
            What::Comment => chat::arrive::now(v, id(subject))?.map(serde_json::to_value).transpose()?,
            What::Link => {
                let l = ends(subject)?;
                let v = is_there(v, &l)?;
                v.then(|| json!({ "ticket": l.ticket, "kind": l.kind, "other": l.other }))
            }
        })
    }

    fn save(
        &self,
        tx: &mut Tx,
        to: &Into,
        what: What,
        (at, data): (u64, Option<&Data>),
        old: Option<&str>,
        new: Value,
    ) -> Result<String, Fault> {
        let import = to.import.id.clone();
        match what {
            What::Repository => {
                let a: repositories::Arriving = serde_json::from_value(new)?;
                let private = matches!(data, Some(Data::Repository(r)) if r.private);
                Ok(format!("repo:{}", repositories::save(tx, old.map(id), &to.import.by.member, private, a)?))
            }
            What::Pull => {
                let a: proposals::Arriving = serde_json::from_value(new)?;
                let b = proposals::Beginning { import, by: to.author(tx, &a.by)?, at };
                let old = old.map(pull).transpose()?;
                Ok(pulls::model::subject(proposals::save(tx, old, &b, a)?))
            }
            What::Review => {
                let a: ArrivingReview = serde_json::from_value(new)?;
                let b = proposals::Beginning { import, by: to.author(tx, &a.by)?, at };
                let (p, old) = (a.pull, old.map(review).transpose()?.map(|r| r.1));
                Ok(format!("review:{p}/{}", proposals::save_review(tx, old, &b, a)?))
            }
            What::Release => {
                let a: ArrivingRelease = serde_json::from_value(new)?;
                let by = to.author(tx, &a.by)?;
                let repo = a.repo.clone();
                let old = old.map(release).transpose()?.map(|r| r.1);
                let all = to.files(tx, &a.files)?;
                let kept = |hash: &str| all.get(hash).cloned();
                Ok(format!("release:{repo}/{}", repositories::save_release(tx, old, by, at, a, &kept)?))
            }
            What::Project => {
                let a: ArrivingProject = serde_json::from_value(new)?;
                let by = to.author(tx, &a.by)?;
                let at = if at == 0 { tx.now() } else { at };
                let b = Beginning { import, team: to.import.team.clone(), by, at };
                Ok(format!("project:{}", plans::save_project(tx, old.map(id), &b, a)?))
            }
            What::Cycle => {
                let a: ArrivingCycle = serde_json::from_value(new)?;
                Ok(format!("cycle:{}", plans::save_cycle(tx, old.map(id), &to.import.team, &a)?))
            }
            What::Channel => {
                let a: chat::arrive::ArrivingChannel = serde_json::from_value(new)?;
                let (mut seen, mut members) = (Seen::ByEveryone, Vec::new());
                if let Some(Data::Channel(c)) = data {
                    for m in &c.members {
                        members.extend(to.matched(tx, m)?);
                    }
                    seen = match (c.direct, c.private) {
                        (true, _) => Seen::Direct,
                        (_, true) => Seen::ByThoseIn,
                        _ => Seen::ByEveryone,
                    };
                    if c.direct && members.len() < c.members.len() {
                        return Err(Fault::conflict("Not everyone in it is a member here."));
                    }
                }
                Ok(format!("channel:{}", chat::arrive::save_channel(tx, old.map(id), at, seen, &members, a)?))
            }
            What::Comment => {
                let a: chat::arrive::Arriving = serde_json::from_value(new)?;
                let by = to.author(tx, &a.by)?;
                let (on, text) = (a.conversation.clone(), a.text.clone());
                let new = old.is_none();
                let id = chat::arrive::save::<Product>(tx, old.map(id), &import, by.clone(), at, a)?;
                if let (true, Some(Data::Comment(c))) = (new, data) {
                    let mut files = Vec::new();
                    for f in &c.files {
                        files.extend(to.file(tx, &f.url)?.map(|k| (f.name.clone(), k)));
                    }
                    let mut reactions = Vec::new();
                    for (emoji, who) in &c.reactions {
                        reactions.push((emoji.clone(), to.member(tx, who)?));
                    }
                    chat::arrive::with(tx, &id, &files, &reactions)?;
                }
                if let (true, Some(Data::Comment(c))) = (on.starts_with("pull:"), data) {
                    let b = proposals::Beginning { import, by, at };
                    let there = |l: &::import::item::Lines| LinesThere {
                        path: l.path.clone(),
                        before: l.before,
                        from: l.from,
                        to: l.to,
                        commit: l.commit.clone(),
                    };
                    let lines = c.lines.as_ref().map(there);
                    proposals::thread(tx, pull(&on)?, &id, &b, lines.as_ref(), suggested(&text), c.settled)?;
                }
                Ok(format!("message:{id}"))
            }
            What::Link => {
                let l: LinkIn = serde_json::from_value(new)?;
                let subject = format!("link:{} {} {}", l.ticket, json!(l.kind).as_str().unwrap_or_default(), l.other);
                if let Some(old) = old.filter(|o| *o != subject) {
                    self.remove(tx, What::Link, old)?;
                }
                if is_there(tx, &l)? {
                    return Ok(subject);
                }
                match l.kind {
                    LinkKind::DuplicateOf => arrive::duplicate(tx, &l.ticket, &l.other)?,
                    _ => {
                        link(tx, l)?;
                    }
                }
                Ok(subject)
            }
            What::Ticket => {
                let a: Arriving = serde_json::from_value(new)?;
                let by = to.author(tx, &a.by)?;
                let b = Beginning { import, team: to.import.team.clone(), by, at };
                Ok(format!("ticket:{}", arrive::save(tx, old.map(id), &b, a)?))
            }
        }
    }

    fn remove(&self, tx: &mut Tx, what: What, subject: &str) -> Result<bool, Fault> {
        if what != What::Link {
            return Ok(false);
        }
        let l = ends(subject)?;
        if !is_there(tx, &l)? {
            return Ok(true);
        }
        if l.kind == LinkKind::DuplicateOf {
            return Ok(false);
        }
        unlink(tx, l)?;
        Ok(true)
    }

    fn content(&self, v: &View, what: What, subject: &str) -> Result<Option<(Scope, Origin)>, Fault> {
        let id = id(subject).to_owned();
        Ok(match what {
            What::Repository => None,
            What::Pull => v.get::<pulls::Pull>(&pull(subject)?)?.map(|p| (p.scope(), p.origin)),
            What::Review => v.get::<pulls::model::Review>(&review(subject)?)?.map(|r| (r.scope(), r.origin)),
            What::Release => {
                let (repo, r) = release(subject)?;
                v.get::<code::releases::Release>(&(repo.to_owned(), r.to_owned()))?.map(|r| (r.scope(), r.origin))
            }
            What::Project => v.get::<Project>(&id)?.map(|p| (p.scope(), p.origin)),
            What::Ticket => v.get::<Ticket>(&id)?.map(|t| (t.scope(), t.origin)),
            What::Comment => chat::spot::message_by_id(v, &id)?.map(|m| (m.place, m.origin)),
            What::Channel | What::Cycle | What::Link => None,
        })
    }

    fn code(&self, v: &View, subject: &str, until: u64) -> Result<Vec<(Scope, Origin)>, Fault> {
        let repo = code::ops::find(v, id(subject))?;
        let mut out = Vec::new();
        for r in v.list::<Ref>(&(&repo.id,), None, usize::MAX)?.items {
            // What came with the commits of a pull request that is open or was turned down is
            // accepted by whoever approves it.
            let number = r.name().strip_prefix("refs/pull/").and_then(|n| n.strip_suffix("/head"));
            let pull = number.and_then(|n| n.parse::<u64>().ok()).map(|n| v.get::<pulls::Pull>(&n)).transpose()?;
            let merged = pull.flatten().is_some_and(|p| p.state == pulls::State::Merged);
            let ours = r.branch().is_some() || r.tag().is_some() || merged;
            if ours && r.origin().untrusted == Some(kernel::trust::Untrusted::Outside) && r.moved_at() <= until {
                out.push((repo.scope(), r.origin().clone()));
            }
        }
        Ok(out)
    }

    fn ready(&self, tx: &mut Tx, to: &Into) -> Result<Ready, Fault> {
        for (repo, there) in to.repositories(tx)? {
            if there.empty {
                continue;
            }
            let secret = to.key(tx)?;
            let from = Source { url: there.from, user: "x-access-token".into(), secret, pulls: there.pulls };
            match repositories::fetch(tx, id(&repo), &to.import.by.member, to.import.began, from)? {
                Fetched::Yes => {}
                Fetched::No(why) => return Ok(Ready::No(why)),
            }
        }
        Ok(Ready::Yes)
    }

    fn begin(&self, tx: &mut Tx, to: &Into) -> Result<(), Fault> {
        for (repo, there) in to.repositories(tx)? {
            let secret = to.key(tx)?;
            let from = Source { url: there.from, user: "x-access-token".into(), secret, pulls: there.pulls };
            repositories::beside(tx, id(&repo), &to.import.by.member, from)?;
        }
        Ok(())
    }

    fn done(&self, tx: &mut Tx, to: &Into) -> Result<(), Fault> {
        for (repo, _) in to.repositories(tx)? {
            repositories::stop(tx, id(&repo))?;
        }
        Ok(())
    }

    fn concerns(&self, v: &View, to: &Into, e: &Event) -> Result<Vec<String>, Fault> {
        let mut subject = e.subject.clone();
        let mine = match subject.split(':').next().unwrap_or_default() {
            "ticket" => belongs(v, to, &subject)?,
            "message" => match chat::spot::message_by_id(v, id(&subject))? {
                Some(m) => to.there(v, &subject)?.is_some() || spoken(v, to, &m, &e.kind)?,
                None => false,
            },
            "pull" => {
                let there = to.there(v, &subject)?.is_some() || begun(v, to, pull(&subject)?)?.is_some();
                if let (true, "pull.reviewed", Some(r)) = (there, e.kind.as_str(), e.data["review"].as_u64()) {
                    subject = format!("review:{}/{r}", id(&subject));
                }
                there
            }
            _ => false,
        };
        Ok(mine.then_some(subject).into_iter().collect())
    }

    fn change(
        &self,
        v: &View,
        to: &Into,
        what: What,
        subject: &str,
        fields: &mut Map<String, Value>,
        new: bool,
    ) -> Result<Telling, Fault> {
        let signed = |by: &str, text: &str| {
            let name = v.get::<Member>(&by.to_owned())?.map_or_else(|| "Someone".into(), |m| m.name);
            Ok::<_, Fault>(send::signed(&name, &to.told(v, text)?))
        };
        let key = |s: &str| Ok::<_, Fault>(to.there(v, s)?.map(|a| a.key));
        match what {
            What::Ticket => {
                let Some(a) = arrive::now(v, id(subject))? else { return Ok(Telling::Nothing) };
                let assignee = a.assignee.as_ref().map(|m| to.person(v, m)).transpose()?.flatten().map(|k| k.key);
                fields.retain(|f, _| match f.as_str() {
                    // Someone who is not there cannot be chosen there.
                    "assignee" => assignee.is_some() || a.assignee.is_none(),
                    "due" => a.due.is_some() || !new,
                    f => matches!(
                        f,
                        "title" | "description" | "category" | "status" | "priority" | "labels" | "estimate"
                    ),
                });
                let has = |f: &str| fields.contains_key(f);
                Ok(Telling::Tell(Change::Ticket(Box::new(TicketChange {
                    title: has("title").then(|| a.title.clone()),
                    description: has("description").then(|| to.told(v, &a.description)).transpose()?,
                    stage: (has("category") || has("status")).then(|| (back(a.category), a.status.clone())),
                    priority: has("priority").then_some(a.priority),
                    assignee: has("assignee").then_some(assignee),
                    labels: has("labels").then(|| a.labels.clone()),
                    estimate: has("estimate").then_some(a.estimate),
                    due: has("due").then(|| a.due.clone()),
                }))))
            }
            What::Pull => {
                if new {
                    return opening(v, to, pull(subject)?);
                }
                let Some(a) = proposals::now(v, pull(subject)?)? else { return Ok(Telling::Nothing) };
                let open = match a.state {
                    pulls::State::Closed => Some(false),
                    pulls::State::Open => Some(true),
                    // It is merged where its branches are decided, and brought here from there.
                    _ => None,
                };
                fields.retain(|f, _| matches!(f.as_str(), "title" | "description") || (f == "state" && open.is_some()));
                Ok(Telling::Tell(Change::Pull {
                    title: fields.contains_key("title").then(|| a.title.clone()),
                    description: fields.contains_key("description").then(|| to.told(v, &a.description)).transpose()?,
                    open: open.filter(|_| fields.contains_key("state")),
                }))
            }
            What::Comment => {
                let Some(m) = chat::spot::message_by_id(v, id(subject))? else { return Ok(Telling::Nothing) };
                // Where it is said and by whom does not change.
                if !new {
                    fields.retain(|f, _| f == "text");
                }
                if fields.is_empty() {
                    return Ok(Telling::Nothing);
                }
                let root = root(v, &m)?;
                let on = root.as_ref().map_or(&m.conversation, |r| &r.conversation);
                let Some(on) = key(on)? else { return Ok(Telling::Nothing) };
                let under = root.map(|r| key(&format!("message:{}", r.id))).transpose()?.flatten();
                // What was written there by someone is only theirs, without a second name on it.
                let began_here = m.client.as_ref().is_none_or(|c| !c.starts_with("import-"));
                let text = if began_here { signed(&m.by, &m.text)? } else { to.told(v, &m.text)? };
                Ok(Telling::Tell(Change::Comment { on, under, text }))
            }
            What::Review => {
                let (p, r) = review(subject)?;
                let Some(r) = v.get::<pulls::model::Review>(&(p, r))?.filter(|_| new) else {
                    return Ok(Telling::Nothing);
                };
                let Some(on) = key(&pulls::model::subject(p))? else { return Ok(Telling::Nothing) };
                let verdict = match r.verdict {
                    pulls::model::Verdict::Approve => Verdict::Approve,
                    pulls::model::Verdict::RequestChanges => Verdict::RequestChanges,
                    pulls::model::Verdict::Comment => Verdict::Comment,
                };
                Ok(Telling::Tell(Change::Review {
                    on,
                    verdict,
                    text: signed(&r.by.member, &r.text)?,
                    commit: r.head.to_string(),
                }))
            }
            _ => Ok(Telling::Nothing),
        }
    }

    fn account(&self, v: &View, email: &str) -> Result<Option<String>, Fault> {
        Ok(v.get::<::access::account::model::Address>(&email.to_lowercase())?.map(|a| a.account))
    }
}
