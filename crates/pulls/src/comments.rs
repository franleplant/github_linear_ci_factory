//! Comments on a pull request (PR-8 to PR-11). The words are messages of the chat area, so replies,
//! mentions and reactions work as everywhere. This keeps what only a pull request knows about one:
//! which lines it is about, what it suggests, whether it is settled, and whether it is one of the
//! many that programs write.

use crate::change;
use crate::model::*;
use crate::ops::Which;
use crate::others::others;
use crate::stack::Done;
use code::gate::{self, Move, Through};
use code::model::HEADS;
use code::packs::{Reader, fault};
use kernel::record::index;
use kernel::*;
use objects::merge::{self, With};
use objects::{Oid, Source, diff, walk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub fn register(r: Registry) -> Registry {
    r.command::<Say>()
        .query::<Threads>()
        .command::<Resolve>()
        .command::<Unresolve>()
        .command::<Promote>()
        .command::<Apply>()
        .put_again::<Thread>("comments on lines by time", None)
        .put_again::<Review>("reviews that ask for changes", None)
        .put_again::<Review>("reviews whose author waits", None)
        .put_again::<crate::hand::Handoff>("what agents were asked, by who asked", None)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ChangeSide")]
pub enum Side {
    /// As the file was.
    Before,
    /// As the pull request has it.
    After,
}
/// Lines of a file, in one version of the pull request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ChangedLinesAt")]
pub struct Lines {
    pub path: String,
    pub side: Side,
    /// Counts from 1.
    pub from: u32,
    pub to: u32,
    /// The last commit of the pull request when they were looked at.
    pub head: Oid,
}
impl Lines {
    /// Refuses lines that were never there. Says where the file was before the change.
    fn check(&self, v: &View, p: &Pull) -> Result<Option<Oid>, Fault> {
        let base = v_base(v, p, self)?;
        if self.from == 0 || self.to < self.from {
            return Err(Fault::invalid("Lines count from 1, and the last one is not before the first."));
        }
        let there = text_at(v, p, self, base)?.map(|t| t.lines().count()).unwrap_or_default();
        if self.to as usize > there {
            return Err(Fault::invalid(format!(
                "{} has {there} lines in that version. Name lines among those.",
                self.path
            )));
        }
        Ok(base)
    }
}
/// What a review says about some of the lines.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ReviewLineComment")]
pub struct LineComment {
    /// The lines it is about.
    pub on: Lines,
    /// Markdown. It can be left out beside a suggestion.
    #[serde(default)]
    pub text: String,
    /// What those lines should be instead. It can be applied with one action.
    #[serde(default)]
    pub suggestion: Option<String>,
}
impl LineComment {
    pub(crate) fn check(&self, v: &View, p: &Pull) -> Result<(), Fault> {
        if self.text.trim().is_empty() && self.suggestion.is_none() {
            return Err(Fault::invalid("Each comment needs a text or a suggestion. Fill it in, or leave it out."));
        }
        if self.suggestion.is_some() && self.on.side == Side::Before {
            return Err(Fault::invalid("Say which lines of the new version the suggestion replaces."));
        }
        self.on.check(v, p).map(|_| ())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ThreadResolved")]
pub struct Resolved {
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
}
/// What a pull request knows about one comment and the replies to it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PullThread")]
pub struct Thread {
    pub pull: u64,
    pub repo: String,
    /// The identifier of the message that began it.
    pub id: String,
    pub by: Author,
    /// Written by a person on screen, and not by an agent or a program.
    pub by_person: bool,
    /// Milliseconds since 1970.
    pub at: u64,
    pub on: Option<Lines>,
    /// Where the file was at that time, for lines as they were before the change.
    #[serde(default)]
    pub base: Option<Oid>,
    /// What those lines should be instead.
    pub suggestion: Option<String>,
    pub origin: Origin,
    /// The commit that took the suggestion.
    pub applied: Option<Oid>,
    /// What a program reports about here. It has one comment for each, and changes it.
    pub topic: Option<String>,
    /// How often it was changed since.
    pub updates: u32,
    /// The person who thought it worth everyone's attention.
    pub promoted: Option<Author>,
    pub resolved: Option<Resolved>,
}
impl Record for Thread {
    const TABLE: &'static str = "pull_thread";
    type Key = (u64, String);
    fn key(&self) -> Self::Key {
        (self.pull, self.id.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("id", (&self.id,))];
        all.extend(self.topic.iter().map(|t| index("topic", (self.pull, &self.by.member, t))));
        if self.by_person && self.on.is_some() {
            all.push(index("asked", (u64::MAX - self.at,)));
        }
        all
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
impl Thread {
    /// Someone has to settle it where a branch asks for that (PR-11).
    pub fn is_open_question(&self) -> bool {
        self.by_person && self.on.is_some() && self.resolved.is_none()
    }
}
pub fn all(v: &View, pull: u64) -> Result<Vec<Thread>, Fault> {
    let mut all = v.list::<Thread>(&(pull,), None, usize::MAX)?.items;
    all.sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
    Ok(all)
}
fn thread(v: &View, pull: u64, id: &str) -> Result<Thread, Fault> {
    v.get::<Thread>(&(pull, id.trim_start_matches("message:").to_owned()))?
        .ok_or_else(|| Fault::not_found("such comment on this pull request"))
}
fn put(tx: &mut Tx, t: &Thread) -> Result<(), Fault> {
    tx.as_system("whoever may comment may do this, which was checked", |tx| tx.put(t))
}

/// A message, as the chat area made it.
pub struct Posted {
    pub id: String,
    pub by_person: bool,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SayIn {
    pub pull: u64,
    /// Markdown.
    #[serde(default)]
    pub text: String,
    /// The lines it is about. The whole pull request, if left out.
    #[serde(default)]
    pub on: Option<Lines>,
    /// What those lines should be instead. It can be applied with one action.
    #[serde(default)]
    pub suggestion: Option<String>,
    /// For programs and agents: what you report on, such as `coverage`. Reporting on it again
    /// changes your earlier comment and does not add another.
    #[serde(default)]
    pub topic: Option<String>,
}
operation!(Say: SayIn => Thread, "pulls.comment", "Comment", "Comments on a pull request, or on some of its lines, perhaps with what they should be instead. To reply, use chat.post with thread: and the comment's identifier.");
impl Command for Say {
    fn run(tx: &mut Tx, i: SayIn) -> Result<Thread, Fault> {
        i.say(tx, false)
    }
}
impl SayIn {
    /// `with_review`: it is part of a review, which is told of once and not for each comment.
    pub(crate) fn say(self, tx: &mut Tx, with_review: bool) -> Result<Thread, Fault> {
        let i = self;
        let p = get(tx, i.pull)?;
        tx.allow(Action::Comment, &p.scope())?;
        let Some(chat) = others(tx)?.chat else {
            return Err(Fault::conflict("Comments need the chat area, which is not available here."));
        };
        if i.suggestion.is_some() && i.on.as_ref().is_none_or(|o| o.side == Side::Before) {
            return Err(Fault::invalid("Say which lines of the new version the suggestion replaces."));
        }
        let base = match &i.on {
            Some(on) => on.check(tx, &p)?,
            None => None,
        };
        let text = if i.text.trim().is_empty() && i.suggestion.is_some() { "Suggested change".into() } else { i.text };
        let me = tx.actor().member.clone();
        let topic = i.topic.filter(|t| !t.trim().is_empty());
        if let Some(topic) = &topic {
            let known = tx.by::<Thread>("topic", &(p.id, &me, topic), None, 10)?.items;
            if let Some(mut t) = known.into_iter().find(|t| t.by.client == tx.actor().client) {
                (chat.change)(tx, &t.id, &text)?;
                t.origin = tx.origin(&p.scope(), &[&text, i.suggestion.as_deref().unwrap_or("")], Some(&t.origin))?;
                (t.on, t.base, t.suggestion, t.resolved, t.applied) = (i.on, base, i.suggestion, None, None);
                t.updates += 1;
                put(tx, &t)?;
                let e = CommentChanged { pull: p.id, repo: p.repo.clone(), thread: t.id.clone() };
                tx.emit(&p.scope(), &p.subject(), &e)?;
                return Ok(t);
            }
        }
        let posted = (chat.post)(tx, &p.subject(), &text, i.on.as_ref().map(|o| part(p.id, o)))?;
        if topic.is_some() && posted.by_person {
            return Err(Fault::invalid("Only programs and agents report on a topic. Leave it out."));
        }
        let t = Thread {
            pull: p.id,
            repo: p.repo.clone(),
            id: posted.id,
            by: tx.actor().author(),
            by_person: posted.by_person,
            at: tx.now(),
            on: i.on,
            base,
            origin: tx.origin(&p.scope(), &[&text, i.suggestion.as_deref().unwrap_or("")], None)?,
            suggestion: i.suggestion,
            applied: None,
            topic,
            updates: 0,
            promoted: None,
            resolved: None,
        };
        put(tx, &t)?;
        let e =
            Commented { pull: p.id, repo: p.repo.clone(), thread: t.id.clone(), by_person: t.by_person, with_review };
        tx.emit(&p.scope(), &p.subject(), &e)?;
        Ok(t)
    }
}
/// The address of lines, as the code tab understands it.
fn part(pull: u64, l: &Lines) -> String {
    let side = if l.side == Side::Before { "L" } else { "R" };
    format!("pull:{pull}#{}:{side}{}-{side}{}", l.path, l.from, l.to)
}
fn v_base(v: &View, p: &Pull, on: &Lines) -> Result<Option<Oid>, Fault> {
    let versions = v.list::<Version>(&(p.id,), None, usize::MAX)?.items;
    match versions.into_iter().rev().find(|x| x.head == on.head) {
        Some(x) => Ok(x.base),
        None => Err(Fault::invalid("This commit was never the latest one of this pull request. Read it again.")),
    }
}
/// The file that the lines are in, as it was.
fn text_at(v: &View, p: &Pull, on: &Lines, base: Option<Oid>) -> Result<Option<String>, Fault> {
    let s = change::repo(v, &p.repo)?.reader(v)?;
    let at = if on.side == Side::Before { base } else { Some(on.head) };
    match at {
        Some(at) => file(&s, at, &on.path),
        None => Ok(None),
    }
}
fn file(s: &Reader, commit: Oid, path: &str) -> Result<Option<String>, Fault> {
    let tree = s.commit(commit).map_err(fault)?.tree;
    let Some(e) = walk::at_path(s, tree, path).map_err(fault)? else { return Ok(None) };
    if s.kind(e.id)? != Some(objects::Kind::Blob) {
        return Ok(None);
    }
    Ok(String::from_utf8(s.need(e.id).map_err(fault)?.data).ok())
}

/// Where lines are in a later version of the file. `None` once someone changed them.
pub fn carried(before: &str, after: &str, from: u32, to: u32) -> Option<(u32, u32)> {
    let mut moved: i64 = 0;
    let (first, last) = (from - 1, to);
    for h in diff::lines(before.as_bytes(), after.as_bytes()) {
        let (start, end) = (h.before.start, h.before.end);
        let inside = if start == end { start > first && start < last } else { start < last && end > first };
        if inside {
            return None;
        }
        if end <= first {
            moved += i64::from(h.after.end - h.after.start) - i64::from(end - start);
        }
    }
    let shift = |n: u32| u32::try_from(i64::from(n) + moved).ok();
    Some((shift(from)?, shift(to)?))
}

/// The lines a comment is about, as they are now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Now {
    pub from: u32,
    pub to: u32,
}
pub(crate) fn now(v: &View, p: &Pull, t: &Thread) -> Result<Option<Now>, Fault> {
    let Some(on) = &t.on else { return Ok(None) };
    let base = p.trial.as_ref().and_then(|t| t.base);
    let later = Lines { head: p.head, ..on.clone() };
    if on.head == p.head && (on.side == Side::After || t.base == base) {
        return Ok(Some(Now { from: on.from, to: on.to }));
    }
    let (Some(a), Some(b)) = (text_at(v, p, on, t.base)?, text_at(v, p, &later, base)?) else { return Ok(None) };
    Ok(carried(&a, &b, on.from, on.to).map(|(from, to)| Now { from, to }))
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PullThreadView")]
pub struct ThreadView {
    #[serde(flatten)]
    pub thread: Thread,
    /// Where the lines are in the latest version. Absent if they changed since, or if it is not
    /// about lines.
    pub now: Option<Now>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ThreadsOut {
    /// Oldest first.
    pub threads: Vec<ThreadView>,
}
operation!(Threads: Which => ThreadsOut, "pulls.threads", "Comments", "What is known about each comment on a pull request: its lines, its suggestion, and whether it is settled. The words are in chat.read, with pull: and the number.");
impl Query for Threads {
    fn run(v: &View, i: Which) -> Result<ThreadsOut, Fault> {
        let p = get(v, i.pull)?;
        let mut threads = Vec::new();
        for thread in all(v, p.id)? {
            threads.push(ThreadView { now: now(v, &p, &thread)?, thread });
        }
        Ok(ThreadsOut { threads })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichThread {
    pub pull: u64,
    /// The identifier of the message that began it.
    pub thread: String,
}
/// The author, whoever began it, and everyone who can write here may settle it.
fn settle(tx: &mut Tx, i: &WhichThread, resolved: bool) -> Result<Thread, Fault> {
    let p = get(tx, i.pull)?;
    let mut t = thread(tx, p.id, &i.thread)?;
    let me = tx.actor().member.clone();
    if me.is_empty() || (!p.is_author(&me) && t.by.member != me) {
        tx.require(&p.scope(), Level::Write)?;
    }
    if t.resolved.is_some() == resolved {
        return Ok(t);
    }
    t.resolved = resolved.then(|| Resolved { by: tx.actor().author(), at: tx.now() });
    put(tx, &t)?;
    let e = ThreadSettled { pull: p.id, repo: p.repo.clone(), thread: t.id.clone(), resolved };
    tx.emit(&p.scope(), &p.subject(), &e)?;
    Ok(t)
}
operation!(Resolve: WhichThread => Thread, "pulls.resolve_thread", "Resolve", "Says that a comment and its replies are settled.");
impl Command for Resolve {
    fn run(tx: &mut Tx, i: WhichThread) -> Result<Thread, Fault> {
        settle(tx, &i, true)
    }
}
operation!(Unresolve: WhichThread => Thread, "pulls.reopen_thread", "Reopen", "Says that a comment is not settled after all.");
impl Command for Unresolve {
    fn run(tx: &mut Tx, i: WhichThread) -> Result<Thread, Fault> {
        settle(tx, &i, false)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PromoteIn {
    pub pull: u64,
    pub thread: String,
    /// `false` to fold it away again.
    pub on: bool,
}
operation!(Promote: PromoteIn => Thread, "pulls.promote_comment", "Show to everyone", "Puts a comment by a program or agent among those of people, with your name on it.", NEEDS_PERSON);
impl Command for Promote {
    fn run(tx: &mut Tx, i: PromoteIn) -> Result<Thread, Fault> {
        let p = get(tx, i.pull)?;
        tx.allow(Action::Comment, &p.scope())?;
        let mut t = thread(tx, p.id, &i.thread)?;
        if t.by_person {
            return Err(Fault::invalid("A person wrote this, so everyone sees it already."));
        }
        t.promoted = i.on.then(|| tx.actor().author());
        put(tx, &t)?;
        let e = CommentPromoted { pull: p.id, repo: p.repo.clone(), thread: t.id.clone(), promoted: i.on };
        tx.emit(&p.scope(), &p.subject(), &e)?;
        Ok(t)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ApplyIn {
    pub pull: u64,
    /// The last commit you looked at.
    pub head: Oid,
    /// The comments whose suggestions to take, all in one commit.
    pub threads: Vec<String>,
}
operation!(Apply: ApplyIn => Done, "pulls.apply_suggestions", "Apply suggestion", "Changes the lines as suggested, in one commit on the pull request's branch, and settles those comments.");
impl Command for Apply {
    fn run(tx: &mut Tx, i: ApplyIn) -> Result<Done, Fault> {
        let p = get(tx, i.pull)?;
        let from = change::repo(tx, &p.from.repo)?;
        tx.require(&from.scope(), Level::Write)?;
        if p.state.is_finished() {
            return Err(Fault::conflict("This pull request is finished, so its branch is left alone."));
        }
        if p.head != i.head {
            return Err(Fault::conflict("There are newer commits. Look at them, then apply it."));
        }
        let mut files: BTreeMap<String, Vec<(u32, u32, String)>> = BTreeMap::new();
        let mut taken = Vec::new();
        let mut names = BTreeSet::new();
        for id in i.threads.iter().collect::<BTreeSet<_>>() {
            let t = thread(tx, p.id, id)?;
            let (Some(s), Some(on)) = (&t.suggestion, &t.on) else {
                return Err(Fault::invalid("One of these comments suggests nothing. Leave it out."));
            };
            if t.applied.is_some() {
                return Err(Fault::conflict("One of these suggestions was applied already. Leave it out."));
            }
            if !tx.actor().in_person && !tx.is_trusted(&p.scope(), &t.origin)? {
                return Err(Fault::conflict(
                    "This suggestion comes from someone without write access. A person has to read and apply it.",
                ));
            }
            let Some(at) = now(tx, &p, &t)? else {
                return Err(Fault::conflict(format!(
                    "The lines in {} changed since, so the suggestion does not fit any more. Make the change by hand, or ask for a new suggestion.",
                    on.path
                )));
            };
            files.entry(on.path.clone()).or_default().push((at.from, at.to, s.clone()));
            names.insert(t.by.member.clone());
            taken.push(t);
        }
        if taken.is_empty() {
            return Err(Fault::invalid("Say which suggestions to apply."));
        }
        let s = change::repo(tx, &p.repo)?.reader(tx)?;
        let tree = s.commit(p.head).map_err(fault)?.tree;
        let mut edits = Vec::new();
        for (path, mut all) in files {
            all.sort();
            if all.windows(2).any(|w| w[0].1 >= w[1].0) {
                return Err(Fault::conflict(format!(
                    "Two suggestions change the same lines of {path}. Apply one of them."
                )));
            }
            let old = file(&s, p.head, &path)?.ok_or_else(|| Fault::not_found("such file any more"))?;
            let mode = walk::at_path(&s, tree, &path).map_err(fault)?.map(|e| e.mode).unwrap_or(objects::Mode::File);
            edits.push((path, Some((mode, applied(&old, &all).into_bytes()))));
        }
        let with = With::over(&s);
        let tree = merge::edited(&with, tree, edits).map_err(fault)?;
        let tree = tree.ok_or_else(|| Fault::Broken("a file that is there is in the way".into()))?;
        let me = change::person(tx, &tx.actor().member)?;
        let mut message =
            format!("Apply {} from review\n\n", if taken.len() == 1 { "suggestion" } else { "suggestions" });
        names.remove(&tx.actor().member);
        for n in names {
            let o = change::person(tx, &n)?;
            message += &format!("Co-authored-by: {} <{}>\n", o.name, o.email);
        }
        let head = with.make(change::commit(tx, tree, vec![p.head], me, &message)?);
        change::store(tx, &from, &with.made())?;
        let to = Move { name: format!("{HEADS}{}", p.from.branch), from: Some(p.head), to: Some(head) };
        gate::move_ref(tx, &from, &to, &Through::Push)?;
        for mut t in taken {
            t.applied = Some(head);
            t.resolved = Some(Resolved { by: tx.actor().author(), at: tx.now() });
            put(tx, &t)?;
            let e = ThreadSettled { pull: p.id, repo: p.repo.clone(), thread: t.id.clone(), resolved: true };
            tx.emit(&p.scope(), &p.subject(), &e)?;
        }
        Ok(Done { head })
    }
}
/// The text with some of its lines replaced. The ranges are in order and apart.
pub fn applied(old: &str, all: &[(u32, u32, String)]) -> String {
    let lines: Vec<&str> = old.split_inclusive('\n').collect();
    let mut out = String::new();
    let mut at = 0;
    for (from, to, new) in all {
        out.extend(lines[at..*from as usize - 1].iter().copied());
        out += new;
        // The end of the last line stays as it was, unless the lines are taken out altogether.
        if !new.is_empty() && !new.ends_with('\n') && lines[*to as usize - 1].ends_with('\n') {
            out.push('\n');
        }
        at = *to as usize;
    }
    out.extend(lines[at..].iter().copied());
    out
}

/// A message was written in the discussion of a pull request without going through here (as the
/// system). It counts the same.
pub fn heard(tx: &mut Tx, pull: u64, id: &str, by: Author, by_person: bool, origin: Origin) -> Result<(), Fault> {
    let Some(p) = tx.get::<Pull>(&pull)? else { return Ok(()) };
    if tx.get::<Thread>(&(pull, id.to_owned()))?.is_some() {
        return Ok(());
    }
    tx.put(&Thread {
        pull,
        repo: p.repo,
        id: id.into(),
        by,
        by_person,
        at: tx.now(),
        on: None,
        base: None,
        suggestion: None,
        origin,
        applied: None,
        topic: None,
        updates: 0,
        promoted: None,
        resolved: None,
    })
}
/// The message is gone, so nothing about it can hold anything up (as the system).
pub fn gone(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    for t in tx.by::<Thread>("id", &(id,), None, 10)?.items {
        tx.remove(&t)?;
        let e = ThreadSettled { pull: t.pull, repo: t.repo.clone(), thread: t.id.clone(), resolved: true };
        tx.emit(&t.scope(), &subject(t.pull), &e)?;
    }
    Ok(())
}
