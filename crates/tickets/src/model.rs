//! What is stored about tickets, and the events they produce.

use kernel::record::index;
use kernel::trust::Origin;
use kernel::{Author, Record, Scope};
use rules::lease::{self, Lease};
use rules::tickets as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

macro_rules! mirror {
    ($(#[$doc:meta])* $name:ident of $of:path { $($(#[$vdoc:meta])* $v:ident),+ }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$vdoc])* $v),+ }
        impl $name {
            pub fn rule(self) -> $of { use $of as O; match self { $($name::$v => O::$v),+ } }
        }
        impl From<$of> for $name {
            fn from(x: $of) -> Self { use $of as O; match x { $(O::$v => $name::$v),+ } }
        }
    };
}
mirror! {
    /// The fixed categories. A team's own statuses each belong to one (PLAN-1).
    Category of rule::Category { Triage, Backlog, NotStarted, InProgress, InReview, Done, Cancelled, Duplicate }
}
mirror! {
    /// What moved a ticket.
    Cause of rule::Cause {
        Planned, Claimed, HoldEnded, TakenOver, ReviewStarted, ReviewEnded, Completed, Finished, Cancelled,
        MarkedDuplicate, Reopened, ByHand
    }
}
impl Category {
    pub fn is_closed(self) -> bool {
        self.rule().is_closed()
    }
    pub fn is_held(self) -> bool {
        self.rule().is_held()
    }
    /// As it is written in an index, so this never changes.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Category::Triage => "triage",
            Category::Backlog => "backlog",
            Category::NotStarted => "not_started",
            Category::InProgress => "in_progress",
            Category::InReview => "in_review",
            Category::Done => "done",
            Category::Cancelled => "cancelled",
            Category::Duplicate => "duplicate",
        }
    }
}

/// A time-limited hold on a ticket.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Hold {
    pub holder: String,
    /// Quote this to act as the holder. It goes up each time the ticket is claimed.
    pub epoch: u64,
    /// Milliseconds since 1970. Absent while the clock is stopped, or if the hold does not run out.
    pub until: Option<u64>,
    /// How long it lasts without a sign of life, in milliseconds. Absent if it does not run out.
    pub length: Option<u64>,
    /// The run in which it was taken, if it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// Set while a pause of all agent work here stops the clock (FAC-34), or while whoever works on it waits for
    /// someone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused: Option<PausedHold>,
    /// Somebody else changed what the ticket asks for, and the agent that holds it has not written a note since.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub changed: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PausedHold {
    /// The pause, as in `fleet.steering`, or `run:ID` for the run that waits, or `decision:ID` for the question that an
    /// agent waits for that works elsewhere.
    pub by: String,
    /// How much time was left, in milliseconds. Absent if the clock did not run.
    pub left: Option<u64>,
}
/// How long nothing has to be heard from a holder before that is said.
const QUIET: u64 = rules::plan::SILENT;
impl PausedHold {
    /// Whether only the agent that works on it waits, and not all agent work here.
    pub fn waits(&self) -> bool {
        Self::is_wait(&self.by)
    }
    pub fn is_wait(by: &str) -> bool {
        by.starts_with("run:") || by.starts_with("decision:")
    }
}
impl Hold {
    /// When the holder last gave a sign of life, if that is hours ago and the hold still lasts. Known
    /// only for a hold that runs out, because every sign of life makes that last its whole length again.
    pub fn quiet_since(&self, now: u64) -> Option<u64> {
        let until = self.until.filter(|u| *u > now)?;
        Some(until.saturating_sub(self.length?)).filter(|at| at + QUIET <= now)
    }
    pub fn new(l: Lease<String>, length: Option<u64>) -> Self {
        let until = (l.until != u64::MAX).then_some(l.until);
        Hold { holder: l.holder, epoch: l.epoch, until, length, run: None, paused: None, changed: false }
    }
    /// The same hold with another end. Nothing pauses it any more.
    pub fn moved(&self, l: Lease<String>, length: Option<u64>) -> Self {
        Hold { run: self.run.clone(), changed: self.changed, ..Hold::new(l, length) }
    }
    pub fn lease(&self) -> Lease<String> {
        Lease { holder: self.holder.clone(), epoch: self.epoch, until: self.until.unwrap_or(u64::MAX) }
    }
    pub fn duration(&self) -> u64 {
        self.length.unwrap_or(u64::MAX)
    }
}

/// Who had a ticket until the hold ran out. Nobody said that they stopped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Had {
    pub holder: String,
    /// When something they did last made the hold longer.
    pub heard: u64,
    /// When it ran out.
    pub ended: u64,
}
/// One thing that has to be true for the ticket to be done. It becomes a claim on the pull request
/// that addresses it (TKT-3).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Criterion {
    pub id: String,
    pub text: String,
    /// Current evidence supports it (EV-4).
    #[serde(default)]
    pub supported: bool,
    /// An independent reviewer accepted that the evidence matches it (EV-26).
    #[serde(default)]
    pub accepted: bool,
}

/// What a ticket asks of its acceptance criteria before it is done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Proof {
    /// Nothing: the criteria are for people to read.
    #[default]
    None,
    /// Every criterion is supported by evidence.
    Supported,
    /// Every criterion is supported, and a reviewer accepted each match.
    Accepted,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Ticket {
    pub id: String,
    pub team: String,
    pub title: String,
    pub description: String,
    /// `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own.
    #[serde(rename = "type")]
    pub kind: String,
    pub category: Category,
    /// One of the team's statuses, within the category.
    pub status: String,
    /// 0 is urgent, 4 is lowest.
    pub priority: u8,
    pub assignee: Option<String>,
    pub labels: Vec<String>,
    /// In whatever unit the team uses.
    pub estimate: Option<u32>,
    /// `YYYY-MM-DD`.
    pub start: Option<String>,
    /// `YYYY-MM-DD`.
    pub due: Option<String>,
    pub project: Option<String>,
    pub milestone: Option<String>,
    pub cycle: Option<String>,
    /// How many cycles it was left over from (PLAN-5).
    #[serde(default)]
    pub rolled_over: u32,
    /// Repositories the work is in.
    pub repositories: Vec<String>,
    /// What someone needs to be able to do to take it, such as `rust` or `design`.
    pub needs: Vec<String>,
    /// The team's own fields.
    pub fields: BTreeMap<String, Value>,
    pub criteria: Vec<Criterion>,
    pub proof: Proof,
    pub created_by: Author,
    pub created_at: u64,
    /// The log position it was created at, which orders tickets of the same priority.
    pub created_seq: u64,
    /// Its place among those created together, such as all that a proposal says.
    #[serde(default)]
    pub created_nth: u64,
    pub updated_at: u64,
    pub closed_at: Option<u64>,
    pub parent: Option<String>,
    pub duplicate_of: Option<String>,
    pub hold: Option<Hold>,
    /// Whose hold ran out, if nobody took it since and it was not moved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub had: Option<Had>,
    /// How many times it has been claimed.
    pub claims: u64,
    /// Not to be started before this time, in milliseconds since 1970.
    pub put_off: Option<u64>,
    /// It waits on something unfinished. Kept up to date in the commit that changes what it waits on.
    pub waiting: bool,
    /// The latest time it or a parent is put off until. 0 if neither is.
    pub later: u64,
    /// How many customers want it.
    #[serde(default)]
    pub wanted: u32,
    /// The log position at which it was last reopened. What merged before then no longer completes it.
    #[serde(default)]
    pub reopened: u64,
    /// Why it was closed, taken over, or completed anyway.
    pub reason: Option<String>,
    /// Why it was last opened again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reopened_why: Option<String>,
    /// Someone completed it although something was missing (PLAN-10).
    #[serde(default)]
    pub completed_anyway: bool,
    /// An agent finished it, and what stands behind that. Gone once a person confirms it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word: Option<crate::word::Word>,
    /// Something that it was built on was opened again after it was finished. Gone once a person confirms it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shaken: Option<crate::shaken::Shaken>,
    /// A person who said that it asks for the right thing, after an agent had changed that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agreed: Option<crate::wording::Agreed>,
    /// Removed at this time, leaving a line on its parent (TKT-19).
    pub temporary_until: Option<u64>,
    /// A short account of an old closed ticket (TKT-17). The ticket itself is kept.
    pub summary: Option<String>,
    /// Where its title, description and criteria came from (ACC-14).
    pub origin: Origin,
    /// The status to go back to when a hold ends.
    #[serde(default)]
    pub home: String,
    /// The log position at which each field last changed, for combining edits made offline (TKT-21).
    #[serde(default)]
    pub changed: BTreeMap<String, u64>,
    /// Someone who manages the place hid what it says (ADM-13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<kernel::moderation::Hidden>,
}
impl Ticket {
    pub fn lease(&self) -> Option<Lease<String>> {
        self.hold.as_ref().map(Hold::lease)
    }
    pub fn has_expired(&self, now: u64) -> bool {
        self.hold.is_some() && !lease::is_valid(&self.lease(), now)
    }
    /// The ticket as it is at `now`. A hold that ran out counts at once, without waiting for
    /// anything to notice (LIFE-3).
    pub fn at(mut self, now: u64) -> Self {
        if self.has_expired(now) {
            self.run_out();
        }
        self
    }
    /// The hold ended by itself, which is kept so that the silence of an agent does not go unnoticed (FAC-21).
    pub fn run_out(&mut self) {
        let had = |h: &Hold| {
            let ended = h.until?;
            Some(Had { holder: h.holder.clone(), heard: ended.saturating_sub(h.length?), ended })
        };
        self.had = self.hold.as_ref().and_then(had);
        self.let_go();
    }
    /// Whose hold ran out, as long as nobody has it since.
    pub fn stopped(&self) -> Option<&Had> {
        let is_free = self.hold.is_none() && self.assignee.is_none() && self.category == Category::NotStarted;
        self.had.as_ref().filter(|_| is_free)
    }
    /// Orders tickets by when they were created, also those of one command.
    pub fn created(&self) -> (u64, u64) {
        (self.created_seq, self.created_nth)
    }
    /// Nobody holds it any more, so anyone can take it.
    pub fn let_go(&mut self) {
        self.hold = None;
        self.assignee = None;
        self.category = Category::NotStarted;
        self.status = std::mem::take(&mut self.home);
    }
    /// The text that is trusted, or not, as one.
    pub fn content(&self) -> Vec<&str> {
        [self.title.as_str(), &self.description]
            .into_iter()
            .chain(self.criteria.iter().map(|c| c.text.as_str()))
            .chain(self.summary.as_deref())
            .collect()
    }
    pub fn standing(&self) -> rule::Standing {
        rule::Standing {
            category: self.category.rule(),
            held: self.hold.is_some(),
            put_off: self.later,
            waiting: self.waiting,
        }
    }
    pub fn is_ready(&self, now: u64) -> bool {
        rule::is_ready(self.standing(), now)
    }
    /// TKT-3.
    pub fn criteria_met(&self) -> bool {
        let (support, acceptance) = (self.proof != Proof::None, self.proof == Proof::Accepted);
        self.criteria.iter().all(|c| rule::criterion_met(support, acceptance, c.supported, c.accepted))
    }
    /// Done, although not everything it said would be true is supported (PLAN-8).
    pub fn done_without_support(&self) -> bool {
        self.category == Category::Done && self.criteria.iter().any(|c| !c.supported)
    }
    pub fn subject(&self) -> String {
        subject(&self.id)
    }
    pub fn brief(&self, now: u64) -> Brief {
        let t = self.clone().at(now);
        Brief {
            word: t.on_word(),
            stopped: None,
            ready: t.is_ready(now),
            holder: t.hold.map(|h| h.holder),
            supported: u32::try_from(t.criteria.iter().filter(|c| c.supported).count()).unwrap_or(u32::MAX),
            criteria: u32::try_from(t.criteria.len()).unwrap_or(u32::MAX),
            id: t.id,
            team: t.team,
            title: t.title,
            kind: t.kind,
            category: t.category,
            status: t.status,
            priority: t.priority,
            assignee: t.assignee,
            labels: t.labels,
            estimate: t.estimate,
            start: t.start,
            due: t.due,
            project: t.project,
            milestone: t.milestone,
            cycle: t.cycle,
            rolled_over: t.rolled_over,
            parent: t.parent,
            waiting: t.waiting,
            wanted: t.wanted,
            put_off: (t.later > now).then_some(t.later),
            created_at: t.created_at,
            updated_at: t.updated_at,
            closed_at: t.closed_at,
            fields: t.fields,
        }
    }
}
pub fn subject(id: &str) -> String {
    format!("ticket:{id}")
}

/// A ticket without its texts, for lists.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Brief {
    pub id: String,
    pub team: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub category: Category,
    pub status: String,
    pub priority: u8,
    pub assignee: Option<String>,
    pub holder: Option<String>,
    pub labels: Vec<String>,
    pub estimate: Option<u32>,
    pub start: Option<String>,
    pub due: Option<String>,
    pub project: Option<String>,
    pub milestone: Option<String>,
    pub cycle: Option<String>,
    pub rolled_over: u32,
    pub parent: Option<String>,
    /// It can be started now.
    pub ready: bool,
    /// It waits on something unfinished.
    pub waiting: bool,
    /// Not to be started before this time, set on it or on a parent.
    pub put_off: Option<u64>,
    /// How many acceptance criteria it has, and how many are supported by evidence.
    pub criteria: u32,
    pub supported: u32,
    /// It is done, and only the agent that did it says so, or that agent says that something is left, or
    /// something that it was built on was opened again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word: Option<crate::word::OnWord>,
    /// The agent that stopped at it, if nobody went on with it since. Only `tickets.list` says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<String>,
    /// How many customers want it.
    #[serde(default)]
    pub wanted: u32,
    pub created_at: u64,
    pub updated_at: u64,
    pub closed_at: Option<u64>,
    pub fields: BTreeMap<String, Value>,
}

/// The index of open tickets by category, and the name under which those from before it are entered.
pub(crate) const BY_CATEGORY: &str = "tickets by category";
/// The index of tickets whose hold ran out, by who had them, the latest first.
pub const HAD: &str = "had";
/// The index of tickets in progress by the words of their title, in all teams (TKT-25).
pub(crate) const BY_WORD: &str = "tickets in progress by word";
/// When a ticket was created, in an index. Its place among those created together is left out if it is
/// not known, as it is for tickets from before it was kept, so theirs are found where they were.
#[derive(Clone, Copy)]
struct Created((u64, u64));
impl kernel::key::KeyPart for Created {
    fn encode(&self, out: &mut Vec<u8>) {
        let (seq, nth) = self.0;
        seq.encode(out);
        if nth > 0 {
            nth.encode(out);
        }
    }
}
impl Record for Ticket {
    const TABLE: &'static str = "ticket";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
    fn veiled(&self) -> Option<(String, Self)> {
        self.hidden.as_ref()?;
        let gone = Ticket {
            title: "Hidden ticket".into(),
            summary: None,
            description: String::new(),
            criteria: vec![],
            fields: BTreeMap::new(),
            ..self.clone()
        };
        Some((self.created_by.member.clone(), gone))
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let (priority, seq, closed) = (u64::from(self.priority), Created(self.created()), self.category.is_closed());
        let kind = if self.temporary_until.is_some() { "temporary" } else { "listed" };
        // The latest closed first, the most urgent open first.
        let order = if closed { u64::MAX - self.closed_at.unwrap_or(0) } else { priority };
        let mut all = vec![index(kind, (&self.team, closed, order, seq))];
        // A view of what is in triage or in review should not read everything else that is open.
        if !closed && self.temporary_until.is_none() {
            all.push(index(BY_CATEGORY, (&self.team, self.category.name(), order, seq)));
        }
        if self.category.is_held() {
            all.extend(crate::memory::words(&self.title).iter().map(|w| index(BY_WORD, (w,))));
        }
        all.extend(crate::word::indexes(self));
        all.extend(crate::shaken::indexes(self));
        if let Some(at) = self.closed_at.filter(|_| self.summary.is_none()) {
            all.push(index("whole", (&self.team, at)));
        }
        // Ready work is found among `free`, holds that ran out, and times that have come, so that a
        // swarm asking for work does not read everything that is waiting or taken (QUAL-3).
        match &self.hold {
            Some(h) => {
                all.push(index("held", (&self.team, h.until.unwrap_or(u64::MAX))));
                all.push(index("holder", (&h.holder, u64::MAX - self.claims, seq)));
            }
            None if self.category == Category::NotStarted && !self.waiting => all.push(if self.later == 0 {
                index("free", (&self.team, priority, seq))
            } else {
                index("later", (&self.team, self.later))
            }),
            None => {}
        }
        if let Some(h) = self.stopped() {
            all.push(index(HAD, (&h.holder, u64::MAX - h.ended, seq)));
        }
        let links = [
            ("parent", &self.parent),
            ("duplicate", &self.duplicate_of),
            ("assignee", &self.assignee),
            ("project", &self.project),
            ("cycle", &self.cycle),
        ];
        for (name, to) in links {
            if let Some(to) = to {
                all.push(index(name, (to, closed, order, seq)));
            }
        }
        all
    }
}

/// `blocker` has to finish before `blocked` can start.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Block {
    pub blocker: String,
    pub blocked: String,
    /// The team of the blocked ticket, whose link this is.
    pub team: String,
}
impl Record for Block {
    const TABLE: &'static str = "ticket_block";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.blocked.clone(), self.blocker.clone())
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("blocker", (&self.blocker,))]
    }
}

/// A link that carries information and holds nothing up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RelationKind {
    /// `ticket` was found while someone worked on `other`.
    FoundWhile,
    RelatedTo,
    /// `ticket` takes the place of `other`.
    Replaces,
    /// `ticket` was closed as a duplicate of `other`. Kept on the ticket itself.
    Duplicates,
}
impl RelationKind {
    fn name(self) -> &'static str {
        match self {
            RelationKind::FoundWhile => "found_while",
            RelationKind::RelatedTo => "related_to",
            RelationKind::Replaces => "replaces",
            RelationKind::Duplicates => "duplicates",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Relation {
    pub ticket: String,
    pub kind: RelationKind,
    pub other: String,
    pub team: String,
}
impl Record for Relation {
    const TABLE: &'static str = "ticket_relation";
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.ticket.clone(), self.kind.name().into(), self.other.clone())
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("other", (&self.other,))]
    }
}

/// What a ticket can wait on besides other tickets (TKT-6). Dates are kept on the ticket.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OutsideKind {
    PullRequest,
    Run,
    Decision,
}
impl OutsideKind {
    pub fn name(self) -> &'static str {
        match self {
            OutsideKind::PullRequest => "pull_request",
            OutsideKind::Run => "run",
            OutsideKind::Decision => "decision",
        }
    }
    pub fn words(self) -> &'static str {
        match self {
            OutsideKind::PullRequest => "pull request",
            OutsideKind::Run => "run",
            OutsideKind::Decision => "decision",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Await {
    pub ticket: String,
    pub on: OutsideKind,
    pub id: String,
    pub team: String,
}
impl Record for Await {
    const TABLE: &'static str = "ticket_await";
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.ticket.clone(), self.on.name().into(), self.id.clone())
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("on", (self.on.name(), &self.id))]
    }
}

/// What tickets need to know about a run or a decision. Its own area reports it through
/// [`crate::outside`], in the commit that changes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Outside {
    pub kind: OutsideKind,
    pub id: String,
    pub scope: Scope,
    /// What to call it, such as the question of a decision.
    pub name: String,
    pub finished: bool,
    /// How it ended, such as the answer that was chosen.
    pub outcome: Option<String>,
    /// The objects it is about, such as `ticket:k3f9a`.
    #[serde(default)]
    pub about: Vec<String>,
    /// Where words in it came from. Absent for a run, whose name is that of its workflow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    /// When it finished. Kept here, whatever is reported.
    #[serde(default)]
    pub finished_at: Option<u64>,
    /// When it was first reported. Kept here, whatever is reported. Absent for those from before it was
    /// kept.
    #[serde(default)]
    pub began_at: Option<u64>,
    /// The one of its kind that took its place, so that only that one still counts. Kept here, whatever is reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
}
impl Record for Outside {
    const TABLE: &'static str = "ticket_outside";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.kind.name().into(), self.id.clone())
    }
    fn scope(&self) -> Scope {
        self.scope.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        self.about.iter().map(|a| index("about", (a, self.kind.name(), &self.id))).collect()
    }
    fn origins(&self) -> Vec<&Origin> {
        self.origin.iter().collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PullState {
    Draft,
    Open,
    Queued,
    Merged,
    Closed,
}
/// What tickets need to know about a pull request, reported by its area like [`Outside`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Pull {
    pub id: String,
    /// The place of its repository.
    pub scope: Scope,
    pub title: String,
    pub branch: String,
    pub state: PullState,
    /// Something in PR-4 waits on its author (TKT-24).
    pub needs_work: bool,
    /// Someone with write access opened it, or accepted its links. Until then they count for nothing.
    pub counts: bool,
    /// Tickets it closes.
    pub closes: Vec<String>,
    /// Pull requests it comes after, including those below it in a stack.
    pub after: Vec<String>,
    /// Since when it has waited only on others. Kept here, whatever is reported.
    #[serde(default)]
    pub waiting_since: Option<u64>,
    /// When others last gave it back to its author, such as with a review. Kept here too.
    #[serde(default)]
    pub given_back_at: Option<u64>,
    /// The log position at which it merged. Kept here too.
    #[serde(default)]
    pub merged: Option<u64>,
}
impl Pull {
    pub fn in_review(&self) -> bool {
        matches!(self.state, PullState::Open | PullState::Queued)
    }
}
impl Record for Pull {
    const TABLE: &'static str = "ticket_pull";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.scope.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        self.closes.iter().map(|t| index("closes", (t,))).collect()
    }
}

/// What the holder leaves for whoever comes next (TKT-13).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Note {
    pub ticket: String,
    pub team: String,
    pub seq: u64,
    pub at: u64,
    pub author: Author,
    /// What has been done.
    pub progress: String,
    /// What was learned, including what did not work.
    pub findings: String,
    /// What to do next.
    pub next: String,
    /// What was taken for granted because nobody had said.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumed: Vec<String>,
    /// What of that a person said is wrong since. What holds instead stands among the acceptance criteria, or with
    /// why the ticket was opened again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wrong: Vec<String>,
    pub origin: Origin,
}
impl Record for Note {
    const TABLE: &'static str = "ticket_note";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        // Latest first.
        (self.ticket.clone(), u64::MAX - self.seq)
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}

/// One change of status, kept for reports (PLAN-14) and never changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Moved {
    pub ticket: String,
    pub team: String,
    pub seq: u64,
    /// Counts moves of one ticket in one commit.
    pub nth: u64,
    pub at: u64,
    pub from: Option<Category>,
    pub to: Category,
    pub status: String,
    pub cause: Option<Cause>,
    /// Who did it, or who held the ticket if Plumbline did.
    pub by: String,
}
impl Record for Moved {
    const TABLE: &'static str = "ticket_moved";
    type Key = (String, u64, u64);
    fn key(&self) -> Self::Key {
        (self.ticket.clone(), self.seq, self.nth)
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("team", (&self.team, self.at))]
    }
}

#[macro_export]
#[doc(hidden)]
macro_rules! events {
    ($($name:ident $kind:literal $about:literal { $($f:ident: $t:ty),* })+) => {
        $(
            #[derive(serde::Serialize, schemars::JsonSchema)]
            pub struct $name { $(pub $f: $t),* }
            impl kernel::EventType for $name {
                const KIND: &'static str = $kind;
                const ABOUT: &'static str = $about;
            }
        )+
        pub fn register_events(r: kernel::Registry) -> kernel::Registry {
            r$(.event::<$name>())+
        }
    };
}
pub mod said {
    use super::{Category, Cause};
    crate::events! {
        Created "ticket.created" "A ticket was created." { ticket: String }
        Imported "ticket.imported" "An import brought a ticket from another service, or changes to it." { ticket: String, import: String, category: Category, holder: Option<String>, epoch: u64 }
        Changed "ticket.changed" "Someone edited a ticket." { ticket: String, fields: Vec<String> }
        Labelled "ticket.labelled" "A ticket got a label that it did not have before. The new ones are named by their places in its list of labels, from 0." { ticket: String, labels: Vec<u64> }
        Assigned "ticket.assigned" "A ticket was assigned to someone, or to no one." { ticket: String, member: Option<String> }
        Moved "ticket.moved" "A ticket changed status." { ticket: String, from: Category, to: Category, status: String, cause: Cause, epoch: Option<u64>, manages: Option<bool> }
        MovedTeam "ticket.moved_team" "A ticket moved from one team to another." { ticket: String, from: String, to: String }
        Linked "ticket.linked" "A ticket was linked to another, or to something it waits on." { ticket: String, other: String, kind: String }
        Unlinked "ticket.unlinked" "A link of a ticket was removed." { ticket: String, other: String, kind: String }
        Claimed "ticket.claimed" "Someone claimed a ticket and holds it." { ticket: String, holder: String, epoch: u64 }
        TakenOver "ticket.taken_over" "Someone with manage access took a ticket over from its holder." { ticket: String, from: String, holder: String, epoch: u64 }
        GivenToAnother "ticket.given_to_another" "Someone with manage access took a ticket from whoever held it and gave it to an agent." { ticket: String, from: String, to: String }
        Released "ticket.released" "The holder gave a ticket back." { ticket: String, holder: String }
        Expired "ticket.hold_expired" "A hold on a ticket ran out, so others can take it." { ticket: String, holder: String }
        Noted "ticket.noted" "The holder wrote down where the work stands." { ticket: String }
        Closed "ticket.closed" "A ticket was finished, cancelled, or closed as a duplicate." { ticket: String, category: Category }
        Partly "ticket.partly_done" "An agent finished a ticket, and says that something of it is left." { ticket: String }
        LeftUndone "ticket.left_undone" "An agent that works elsewhere gave back a ticket that it was given, or was not heard from for hours." { ticket: String, holder: Option<String>, silent: Option<bool> }
        Shaken "ticket.shaken" "Something that a finished ticket was built on was opened again." { ticket: String }
        Agreed "ticket.agreed" "A person said that a ticket asks for the right thing, after an agent had changed that." { ticket: String }
        Confirmed "ticket.confirmed" "A person said that a finished ticket about which there was a doubt is done as it is." { ticket: String }
        Reopened "ticket.reopened" "A closed ticket was opened again." { ticket: String }
        Ready "ticket.ready" "What a ticket waited on has finished, so it can be started." { ticket: String }
        MustWait "ticket.must_wait" "A ticket that someone holds waits on something again." { ticket: String, holder: String }
        BlockerCancelled "ticket.blocker_cancelled" "Something a ticket waited on was cancelled and will not be done." { ticket: String, other: String }
        StepRemoved "ticket.step_removed" "A temporary ticket was removed, leaving a line on its parent." { ticket: String, step: String }
        Summarized "ticket.summarized" "A closed ticket was summarized, so that it costs less to read." { ticket: String }
        ConflictFound "ticket.conflict" "An edit made offline could not be combined with what others did." { ticket: String, conflict: String, field: String }
        ConflictSettled "ticket.conflict_settled" "Someone decided what to do with an edit made offline." { ticket: String, conflict: String, field: String, taken: bool }
        Accepted "ticket.accepted" "A person said that a ticket's text can be relied on, although it came from outside." { ticket: String }
        SupportChanged "ticket.support_changed" "The evidence for an acceptance criterion changed." { ticket: String, criterion: String, supported: bool, accepted: bool }
    }
}
