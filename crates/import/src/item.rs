//! What other services have, in words that fit all of them.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ImportedWhat")]
pub enum What {
    Repository,
    Project,
    Cycle,
    Channel,
    Ticket,
    Pull,
    Release,
    Comment,
    Review,
    Link,
}
impl What {
    /// What has to be there before it. Lower ones are written first.
    pub const fn phase(self) -> u8 {
        match self {
            What::Repository | What::Project | What::Cycle | What::Channel => 0,
            What::Ticket => 1,
            What::Pull | What::Release => 2,
            What::Comment | What::Review => 3,
            What::Link => 4,
        }
    }
    pub const PHASES: u8 = 5;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    /// Never changes there and is different for everything in one import, such as `bd-12`.
    pub key: String,
    /// What people call it there, which can change: the name it has now, and then earlier ones.
    #[serde(default)]
    pub names: Vec<String>,
    /// Where to look at it, if it has an address.
    #[serde(default)]
    pub url: Option<String>,
    /// The [`Person`] who wrote it.
    #[serde(default)]
    pub by: Option<String>,
    /// When they did. Milliseconds since 1970.
    pub at: u64,
    /// What its text calls other items, and their key or name. The text then links to them here.
    #[serde(default)]
    pub mentions: Vec<(String, String)>,
    pub data: Data,
}
impl Item {
    /// Files that have to be here before it can be written.
    pub fn files(&self) -> &[Attached] {
        match &self.data {
            Data::Release(r) => &r.files,
            Data::Comment(c) => &c.files,
            _ => &[],
        }
    }
    pub fn what(&self) -> What {
        match self.data {
            Data::Repository(_) => What::Repository,
            Data::Pull(_) => What::Pull,
            Data::Review(_) => What::Review,
            Data::Release(_) => What::Release,
            Data::Project(_) => What::Project,
            Data::Cycle(_) => What::Cycle,
            Data::Channel(_) => What::Channel,
            Data::Ticket(_) => What::Ticket,
            Data::Comment(_) => What::Comment,
            Data::Link { .. } => What::Link,
        }
    }
    /// What people know it by.
    pub fn label(&self) -> String {
        self.names.first().unwrap_or(&self.key).clone()
    }
    /// What to call it in a list.
    pub fn title(&self) -> String {
        let t = match &self.data {
            Data::Ticket(t) => t.title.clone(),
            Data::Project(p) => p.name.clone(),
            Data::Cycle(c) => format!("{}, {} to {}", self.label(), c.start, c.end),
            Data::Channel(c) if c.direct => format!("Between {}", self.label()),
            Data::Channel(c) => format!("#{}", c.name),
            Data::Comment(c) => match c.files.first() {
                Some(f) if c.text.is_empty() => f.name.clone(),
                _ => c.text.clone(),
            },
            Data::Repository(r) => r.name.clone(),
            Data::Pull(p) => p.title.clone(),
            Data::Review(r) => match (r.text.is_empty(), r.verdict) {
                (false, _) => r.text.clone(),
                (true, Verdict::Approve) => "Approved".into(),
                (true, _) => "Asked for changes".into(),
            },
            Data::Release(r) => r.title.clone(),
            Data::Link { from, to, kind } => format!("{from} {} {to}", kind.words()),
        };
        let line = t.lines().next().unwrap_or_default();
        // Shown as it is, so what makes words bold would only be in the way.
        line.replace("**", "").chars().take(200).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Data {
    Repository(Repository),
    Pull(Box<Pull>),
    Review(Review),
    Release(Release),
    Project(Project),
    Cycle(Cycle),
    Channel(Channel),
    Ticket(Box<Ticket>),
    Comment(Comment),
    Link { from: String, to: String, kind: Link },
}

/// What someone said about something.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Comment {
    /// The key of what it is about.
    pub on: String,
    /// The comment it answers.
    pub under: Option<String>,
    pub text: String,
    /// The lines of a pull request that it is about.
    pub lines: Option<Lines>,
    /// Nothing more has to be done about it.
    pub settled: bool,
    pub files: Vec<Attached>,
    /// An emoji, and the person who chose it.
    pub reactions: Vec<(String, String)>,
}
/// Where people talk about anything.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Channel {
    pub name: String,
    pub purpose: String,
    pub topic: String,
    /// Only for those who are in it.
    pub private: bool,
    /// Between a few people, without a name of its own.
    pub direct: bool,
    pub archived: bool,
    pub members: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lines {
    pub path: String,
    /// As they were before the change.
    pub before: bool,
    pub from: u32,
    pub to: u32,
    pub commit: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Repository {
    pub name: String,
    pub description: String,
    pub private: bool,
    pub archived: bool,
    /// Without any commit.
    pub empty: bool,
    /// Its address for Git.
    pub from: String,
    /// Where the commits of its pull requests are, such as `refs/pull/*/head`.
    pub pulls: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PullCourse {
    Draft,
    Open,
    Merged,
    Closed,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pull {
    /// The key of the repository.
    pub repo: String,
    pub title: String,
    pub description: String,
    pub course: PullCourse,
    /// With whose copy it is in before it, such as `ada:fix`, if it is not in the repository.
    pub branch: String,
    pub into: String,
    pub head: String,
    pub merged: Option<Merged>,
    pub closed_at: Option<u64>,
    /// The keys of tickets that are done when it merges.
    pub closes: Vec<String>,
    /// Who was asked to review it and did not yet.
    pub reviewers: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Merged {
    pub commit: String,
    /// Where the target branch was before, if it took over several commits as they are.
    #[serde(default)]
    pub before: Option<String>,
    pub at: u64,
    pub by: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Approve,
    RequestChanges,
    Comment,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Review {
    /// The key of the pull request.
    pub on: String,
    pub verdict: Verdict,
    pub text: String,
    /// What they looked at.
    pub commit: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Release {
    /// The key of the repository.
    pub repo: String,
    pub tag: String,
    pub title: String,
    pub notes: String,
    pub early: bool,
    /// Nothing for a draft.
    pub published_at: Option<u64>,
    pub files: Vec<Attached>,
}
/// A file there, which is brought here before what it belongs to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attached {
    pub url: String,
    pub name: String,
    pub size: Option<u64>,
}

/// How a project is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Course {
    #[default]
    Planned,
    Active,
    Paused,
    Done,
    Cancelled,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub goal: String,
    pub course: Course,
    pub lead: Option<String>,
    /// `2026-12-24`.
    pub start: Option<String>,
    pub target: Option<String>,
    pub milestones: Vec<Milestone>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Milestone {
    pub key: String,
    pub name: String,
    pub date: Option<String>,
}
/// Weeks that a team plans together. A service gives them oldest first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cycle {
    /// 0 for the one after the last.
    pub number: u32,
    /// The first and the last day.
    pub start: String,
    pub end: String,
}

/// How far along a ticket is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Triage,
    Backlog,
    #[default]
    NotStarted,
    InProgress,
    InReview,
    Done,
    Cancelled,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ticket {
    pub title: String,
    pub description: String,
    pub criteria: Vec<String>,
    pub kind: String,
    pub stage: Stage,
    /// What the stage is called there, if that says more than the stage does.
    pub status: Option<String>,
    /// 0 is the most urgent and 4 the least.
    pub priority: u8,
    pub assignee: Option<String>,
    pub labels: Vec<String>,
    pub estimate: Option<u32>,
    /// `2026-12-24`.
    pub start: Option<String>,
    pub due: Option<String>,
    pub put_off: Option<u64>,
    pub project: Option<String>,
    /// The key of a milestone of the project.
    pub milestone: Option<String>,
    pub cycle: Option<String>,
    pub reason: Option<String>,
    pub closed_at: Option<u64>,
}

/// `from … to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Link {
    BlockedBy,
    ChildOf,
    RelatedTo,
    FoundWhile,
    Replaces,
    DuplicateOf,
}
impl Link {
    pub fn words(self) -> &'static str {
        match self {
            Link::BlockedBy => "is blocked by",
            Link::ChildOf => "is a part of",
            Link::RelatedTo => "is related to",
            Link::FoundWhile => "was found while working on",
            Link::Replaces => "replaces",
            Link::DuplicateOf => "is a duplicate of",
        }
    }
}

/// Someone there, who may be a member here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Person {
    /// Different for everyone in all of the service, such as `github:ada`.
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub email: Option<String>,
}

/// Something that cannot come along, or not all of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NotImported")]
pub struct Missed {
    /// What it is called there.
    pub key: String,
    /// The part of it, if the rest is imported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    pub why: String,
    /// What to do about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead: Option<String>,
}

/// Some of what is there.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Batch {
    pub items: Vec<Item>,
    pub people: Vec<Person>,
    pub missed: Vec<Missed>,
    /// Where to go on reading. Nothing if this was the end.
    pub next: Option<String>,
}
