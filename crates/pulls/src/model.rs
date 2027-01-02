use code::model::Method;
use kernel::record::index;
use kernel::{Actor, Author, EventType, Fault, Record, Scope, Subject, Tx, View};
use objects::Oid;
use rules::pulls as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "PullRequestState")]
pub enum State {
    Draft,
    Open,
    /// In the merge queue.
    Queued,
    Merged,
    Closed,
}
impl State {
    pub fn is_finished(self) -> bool {
        matches!(self, State::Merged | State::Closed)
    }
    pub fn rule(self) -> rule::State {
        match self {
            State::Draft => rule::State::Draft,
            State::Open => rule::State::Open,
            State::Queued => rule::State::Queued,
            State::Merged => rule::State::Merged,
            State::Closed => rule::State::Closed,
        }
    }
}
impl From<rule::State> for State {
    fn from(s: rule::State) -> Self {
        match s {
            rule::State::Draft => State::Draft,
            rule::State::Open => State::Open,
            rule::State::Queued => State::Queued,
            rule::State::Merged => State::Merged,
            rule::State::Closed => State::Closed,
        }
    }
}

/// A branch, which can be in a fork.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PullBranch")]
pub struct Branch {
    pub repo: String,
    pub branch: String,
}

/// Someone who made commits of a change, and the run they made them in.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct Contributor {
    pub member: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// Who asked them to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_by: Option<String>,
}
impl From<&Actor> for Contributor {
    fn from(a: &Actor) -> Self {
        Contributor { member: a.member.clone(), run: a.run.clone(), asked_by: a.asked_by.clone() }
    }
}

/// Someone who was asked to review.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ReviewAsked")]
pub struct Asked {
    pub who: Subject,
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
    /// The team that was asked, and gave it to them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
}

/// What a merge would come to, as it was last worked out. It says nothing once either side moved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MergeTrial")]
pub struct Trial {
    /// Where the target branch was.
    pub onto: Oid,
    pub head: Oid,
    /// Where the two parted.
    pub base: Option<Oid>,
    /// All the files as they would be. Absent if the two do not go together.
    pub tree: Option<Oid>,
    /// A commit with those files, for checks to run on.
    #[serde(default)]
    pub commit: Option<Oid>,
    /// Files that both sides changed in ways that do not go together.
    pub conflicts: Vec<String>,
}

/// How a condition for merging was met (PR-17).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MergeConditionMet")]
pub struct Met {
    /// The branch rule that asked for it. Absent if it always applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    pub what: Condition,
    /// Someone waived it instead.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waived: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "MergeCondition")]
pub enum Condition {
    /// These passed on exactly the contents that merged.
    Checks {
        tree: Oid,
        passed: Vec<Passed>,
    },
    Approvals {
        asked: u32,
        given: Vec<Given>,
    },
    Evidence {
        shown: Vec<String>,
    },
    /// Someone who manages the repository accepted a change to its rules.
    RulesAccepted {
        by: Author,
    },
    /// Content from outside was accepted by a person, or by a rule that this person set.
    ContentAccepted {
        by: String,
    },
    /// It went through the merge queue.
    Queue,
    /// No person asked for the merge. This policy allowed it, at this version.
    Unattended {
        policy: String,
        version: u64,
        set_by: kernel::Author,
    },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Passed {
    pub check: String,
    pub run: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ApprovalGiven")]
pub struct Given {
    pub by: Author,
    pub review: u64,
    /// They asked for the work or sponsor it, which is allowed but worth knowing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked_for_it: bool,
}

/// Someone whom the rules name let it through without approvals or evidence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Bypass {
    pub by: Author,
    pub reason: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RuleUsed {
    pub id: String,
    pub version: u64,
}

/// How a pull request merged, kept for good (PR-17).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Landed {
    /// What the branch moved to.
    pub commit: Oid,
    /// What the merge queue tested, if it went through one: the last commit of its group. Its
    /// evidence is about this version, apart from what carried over (MQ-2).
    #[serde(default)]
    pub tested: Option<Oid>,
    /// Where the branch was. Reverting goes back over exactly this.
    pub before: Oid,
    pub method: Method,
    /// Who merged it, or asked for it to merge by itself.
    pub by: Author,
    /// It merged by itself once it was ready.
    pub automatic: bool,
    /// Milliseconds since 1970.
    pub at: u64,
    /// The branch rules in force, each at its version.
    pub rules: Vec<RuleUsed>,
    pub met: Vec<Met>,
    #[serde(default)]
    pub bypass: Option<Bypass>,
}

/// Someone asked for it to merge as soon as it is ready (PR-15).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Auto {
    /// With all their limits, because it is still them who merges. For a policy, whoever set it.
    pub by: Actor,
    pub at: u64,
    /// Nobody asked, and this policy covers it.
    #[serde(default)]
    pub under: Option<Under>,
}
/// A policy for merging without a person (FAC-25).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnderPolicy")]
pub struct Under {
    pub id: String,
    pub version: u64,
}

/// It was taken out of the merge queue. This waits on the author until it has new commits or is
/// queued again (TKT-24).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LeftQueue {
    /// Why, in plain words.
    pub reason: String,
    pub head: Oid,
    /// Milliseconds since 1970.
    pub at: u64,
}

/// What keeps a pull request from merging, in short, for lists (PR-1). `needed` on the pull request
/// itself says all of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WaitsFor {
    /// In plain words.
    pub text: String,
    pub waits: crate::ready::Waits,
    /// How many more things it needs.
    pub more: u32,
}

/// A person who manages the repository accepted what this change does to how changes are judged.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RulesAccepted {
    pub by: Author,
    pub head: Oid,
    pub at: u64,
}

/// A proposed change to a branch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PullRequest")]
pub struct Pull {
    /// Counts up through the organization.
    pub id: u64,
    /// The repository it goes into.
    pub repo: String,
    pub title: String,
    /// What was asked and what this changes, in plain words.
    pub description: String,
    pub origin: kernel::Origin,
    pub author: Author,
    /// Who asked the author for it.
    pub asked_by: Option<String>,
    pub state: State,
    pub from: Branch,
    /// The branch it goes into.
    pub into: String,
    /// The last commit of the change.
    pub head: Oid,
    /// How many versions there have been.
    pub versions: u64,
    /// Whether the commits can be relied on (ACC-14).
    pub content: kernel::Origin,
    /// Everyone whose commits it has or had.
    pub contributors: BTreeSet<Contributor>,
    /// The last commit when the description was written or confirmed.
    pub described: Oid,
    /// Its author said what they were unsure of, or that there was nothing (PR-19).
    #[serde(default)]
    pub said_unsure: bool,
    /// The template that its description follows, if there was one to choose (CODE-21).
    #[serde(default)]
    pub template: Option<String>,
    /// Tickets it closes when it merges.
    pub closes: Vec<String>,
    /// Someone with write access stands behind those links.
    pub links_count: bool,
    /// Pull requests that have to merge first.
    pub after: Vec<u64>,
    pub reviewers: Vec<Asked>,
    /// Owners of changed files who were asked because of that. Each is asked once, so taking a
    /// request back lasts.
    #[serde(default)]
    pub owners_asked: Vec<Subject>,
    /// It takes an earlier change back, and whoever made that was asked, or needs not be.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub maker_asked: bool,
    pub auto: Option<Auto>,
    /// Someone wants a person to merge it, so no policy does.
    #[serde(default)]
    pub by_hand: bool,
    /// Something it still needs waits on its author (TKT-24), as of the last look.
    pub needs_work: bool,
    /// The first thing it still needs, as of the last look. Absent once it is queued or finished, or
    /// if no rule holds it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<WaitsFor>,
    pub rules_accepted: Option<RulesAccepted>,
    #[serde(default)]
    pub left_queue: Option<LeftQueue>,
    pub trial: Option<Trial>,
    /// Milliseconds since 1970.
    pub created_at: u64,
    pub updated_at: u64,
    pub closed_at: Option<u64>,
    pub landed: Option<Landed>,
    /// The merged pull request that this one takes back.
    pub reverts: Option<u64>,
    /// Someone who manages the place hid what it says (ADM-13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<kernel::moderation::Hidden>,
}
impl Pull {
    pub fn subject(&self) -> String {
        subject(self.id)
    }
    /// Where its commits are kept, so that Git can fetch them and they are not cleared away.
    pub fn kept_as(&self, what: &str) -> String {
        format!("refs/pull/{}/{what}", self.id)
    }
    /// Whether the description was written for an earlier version (PR-2).
    pub fn description_is_old(&self) -> bool {
        self.described != self.head
    }
    pub fn is_author(&self, member: &str) -> bool {
        !member.is_empty() && self.author.member == member
    }
    /// Whether they opened it or brought commits to it.
    pub fn worked_on_by(&self, member: &str) -> bool {
        self.is_author(member) || self.contributors.iter().any(|c| c.member == member)
    }
}
pub fn subject(id: u64) -> String {
    format!("pull:{id}")
}
impl Record for Pull {
    const TABLE: &'static str = "pull";
    type Key = u64;
    fn key(&self) -> u64 {
        self.id
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn veiled(&self) -> Option<(String, Self)> {
        self.hidden.as_ref()?;
        let gone = Pull { title: "Hidden pull request".into(), description: String::new(), ..self.clone() };
        Some((self.author.member.clone(), gone))
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let (finished, newest) = (self.state.is_finished(), u64::MAX - self.id);
        let mut all = vec![
            index("all", (finished, newest)),
            index("repo", (&self.repo, finished, newest)),
            index("author", (&self.author.member, finished, newest)),
        ];
        if !finished {
            all.push(index("from", (&self.from.repo, &self.from.branch)));
            all.push(index("into", (&self.repo, &self.into)));
            for a in &self.reviewers {
                let (kind, id) = a.who.parts();
                all.push(index("reviewer", (kind, id, newest)));
            }
            if let Some(tree) = self.trial.as_ref().and_then(|t| t.tree) {
                all.push(index("tree", (&self.repo, tree.to_string())));
            }
            if self.auto.is_some() {
                all.push(index("auto", (&self.repo,)));
            }
        } else {
            all.push(index("was", (&self.from.repo, &self.from.branch, newest)));
        }
        all.extend(self.after.iter().map(|a| index("after", (*a,))));
        all.extend(self.landed.iter().map(|l| index("landed", (&self.repo, l.commit.to_string()))));
        all.extend(self.landed.iter().map(|l| index("merged", (u64::MAX - l.at, self.id))));
        all.extend(self.reverts.iter().map(|r| index("reverts", (*r,))));
        all
    }
    fn origins(&self) -> Vec<&kernel::Origin> {
        vec![&self.origin, &self.content]
    }
}

/// The last number given out.
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Counter {
    pub last: u64,
}
impl Record for Counter {
    const TABLE: &'static str = "pull_counter";
    type Key = ();
    fn key(&self) {}
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "VersionWhy")]
pub enum Why {
    Opened,
    Pushed,
    /// Pushed, with earlier commits taken off.
    Rewritten,
    /// Closed and opened again, with what had been pushed since.
    Reopened,
}

/// The commits of a pull request at one time (PR-5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PullVersion")]
pub struct Version {
    pub pull: u64,
    pub repo: String,
    /// Counts from 1.
    pub number: u64,
    pub head: Oid,
    /// Where it left the target branch, as that was then.
    pub base: Option<Oid>,
    pub by: Author,
    pub why: Why,
    /// Milliseconds since 1970.
    pub at: u64,
    /// How much there is to read. Absent for versions from before this was counted.
    #[serde(default)]
    pub size: Option<Size>,
    /// How careful a look it needs. Absent for versions from before this was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<Weight>,
}
/// How careful a look a pull request needs, as far as the files that it touches tell. What the target
/// branch marked as critical when these commits came is what counts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PullWeight")]
pub struct Weight {
    pub risk: crate::unattended::Risk,
    /// What makes the risk high. The first few, each reason once.
    pub because: Vec<Risky>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RiskyPart")]
pub struct Risky {
    pub path: String,
    /// Why this code is critical, as the repository says it. Absent for a file that decides how changes are
    /// judged or what runs by itself.
    pub reason: Option<String>,
}
/// How much a pull request changes, as someone who reads it sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PullSize")]
pub struct Size {
    pub files: u32,
    /// Lines, without those in files that programs write.
    pub added: u32,
    pub removed: u32,
}
impl Record for Version {
    const TABLE: &'static str = "pull_version";
    type Key = (u64, u64);
    fn key(&self) -> Self::Key {
        (self.pull, self.number)
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("head", (&self.repo, self.head.to_string()))]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Approve,
    RequestChanges,
    Comment,
}

/// What a reviewer said, about which version, having seen which evidence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Review {
    pub pull: u64,
    pub repo: String,
    /// The log position it was given at.
    pub id: u64,
    pub by: Author,
    /// The person confirmed it with their own sign-in.
    pub in_person: bool,
    pub verdict: Verdict,
    pub text: String,
    /// How many comments on lines went with it.
    #[serde(default)]
    pub comments: u32,
    pub origin: kernel::Origin,
    pub version: u64,
    pub head: Oid,
    /// The evidence that was on the pull request.
    pub evidence: Vec<String>,
    /// Milliseconds since 1970.
    pub at: u64,
    /// The author asked for another look since.
    pub answered: bool,
    pub set_aside: Option<SetAside>,
}
/// It no longer holds anything up, and no longer counts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SetAside {
    pub by: Author,
    pub reason: String,
    pub at: u64,
}
impl Record for Review {
    const TABLE: &'static str = "pull_review";
    type Key = (u64, u64);
    fn key(&self) -> Self::Key {
        (self.pull, self.id)
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        if self.verdict != Verdict::RequestChanges {
            return vec![];
        }
        let mut all = vec![];
        if self.by.run.is_none() && !self.text.is_empty() {
            all.push(index("asked", (u64::MAX - self.at,)));
        }
        if !self.answered && self.set_aside.is_none() {
            all.push(index("waits", (&self.by.member, u64::MAX - self.at)));
        }
        all
    }
    fn origins(&self) -> Vec<&kernel::Origin> {
        vec![&self.origin]
    }
}

/// Who first pushed a commit to a branch that is not the default one. A commit says who made it,
/// but anyone can write anything there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pushed {
    pub repo: String,
    pub commit: Oid,
    pub by: Contributor,
}
impl Record for Pushed {
    const TABLE: &'static str = "pushed";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.commit.to_string())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

pub fn get(v: &View, id: u64) -> Result<Pull, Fault> {
    v.get::<Pull>(&id)?.ok_or_else(|| Fault::not_found("such pull request"))
}
/// The next number.
pub(crate) fn number(tx: &mut Tx) -> Result<u64, Fault> {
    let mut c = tx.get::<Counter>(&())?.unwrap_or_default();
    c.last += 1;
    tx.put(&c)?;
    Ok(c.last)
}

macro_rules! events {
    ($($name:ident $kind:literal $about:literal { $($(#[$m:meta])* $f:ident: $t:ty),* $(,)? })+) => {
        $(
            #[derive(Serialize, JsonSchema)]
            pub struct $name { $($(#[$m])* pub $f: $t),* }
            impl EventType for $name {
                const KIND: &'static str = $kind;
                const ABOUT: &'static str = $about;
            }
        )+
        pub(crate) fn register_events(r: kernel::Registry) -> kernel::Registry {
            r$(.event::<$name>())+
        }
    };
}
events! {
    Created "pull.created" "A pull request was opened, perhaps as a draft." { pull: u64, repo: String, into: String, draft: bool }
    Updated "pull.updated" "A pull request has new commits." { pull: u64, repo: String, version: u64, head: Oid }
    Edited "pull.edited" "A pull request's title, description, links or target branch changed." { pull: u64, repo: String }
    UnsureSaid "pull.unsure_said" "Someone said what they tried, assumed or were least sure of in a pull request." { pull: u64, repo: String }
    AssumptionSettled "pull.assumption_settled" "A person confirmed or corrected something that a pull request assumed." {
        pull: u64,
        repo: String,
        /// Its number on the pull request.
        assumption: u64,
        corrected: bool,
    }
    Moved "pull.moved" "A pull request was marked ready or not ready, queued, taken out of the queue, closed, or reopened." {
        pull: u64,
        repo: String,
        from: State,
        to: State,
        /// Why it left the queue, if it did.
        reason: Option<String>,
    }
    Merged "pull.merged" "A pull request was merged." { pull: u64, repo: String, into: String, commit: Oid, automatic: bool, bypassed: bool }
    Reviewed "pull.reviewed" "Someone approved a pull request, asked for changes, or commented on it." { pull: u64, repo: String, review: u64, verdict: Verdict }
    ReviewSetAside "pull.review_set_aside" "A review no longer counts." { pull: u64, repo: String, review: u64 }
    ReviewAsked "pull.review_asked" "Someone was asked to review a pull request." { pull: u64, repo: String, who: Subject }
    Tried "pull.tried" "The files a pull request would leave on its target branch are ready for checks to run on." {
        pull: u64,
        repo: String,
        /// Has exactly those files.
        commit: Oid,
        tree: Oid,
        /// The branch the change comes from, unless that is in another repository. Checks also run as
        /// it defines them. It is not called `branch`, because these are not that branch's files: a
        /// run on them must not get what only that branch may have.
        source_branch: Option<String>,
        /// The last commit of the pull request.
        head: Oid,
        onto: Oid,
    }
    Accepted "pull.accepted" "A person accepted content from outside, or a change to the rules for judging changes." { pull: u64, repo: String, head: Oid }
    AutoMerge "pull.auto_merge" "Someone asked for a pull request to merge once it is ready, or took that back." { pull: u64, repo: String, on: bool }
    UnattendedChanged "unattended_policy.changed" "A policy for merging without a person was set, changed or removed." { repo: String, policy: String, version: u64, on: bool }
    Retargeted "pull.retargeted" "What a pull request built on has merged, so it goes into the same branch as that did." {
        pull: u64,
        repo: String,
        from: String,
        to: String,
        after: u64,
    }
    HandedOver "pull.handed_over" "Someone asked an agent to settle something about a pull request." { pull: u64, repo: String, request: u64, to: String }
    HandoffEnded "pull.request_ended" "An agent answered what it was asked on a pull request, or does not have to any more." {
        pull: u64,
        repo: String,
        request: u64,
        to: String,
        state: crate::hand::Progress,
    }
    SharingChanged "team.reviews_changed" "A team changed how it shares reviews among its members." { team: String, each: u32 }
    Commented "pull.commented" "Someone commented on a pull request." { pull: u64, repo: String, thread: String, by_person: bool, with_review: bool }
    CommentChanged "pull.comment_changed" "A program brought its comment on a pull request up to date." { pull: u64, repo: String, thread: String }
    CommentPromoted "pull.comment_promoted" "A person showed a program's comment to everyone, or folded it away again." { pull: u64, repo: String, thread: String, promoted: bool }
    ThreadSettled "pull.thread_settled" "A comment on a pull request was resolved, or reopened." { pull: u64, repo: String, thread: String, resolved: bool }
    WorkNeeded "pull.needs_work" "Something a pull request still needs waits on its author, or nothing does any more." { pull: u64, repo: String, needs_work: bool }
    Reverted "pull.reverted" "A merged pull request was taken back by another one." { pull: u64, repo: String, by: u64 }
}
