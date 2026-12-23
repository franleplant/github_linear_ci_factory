use kernel::record::index;
use kernel::trust::Origin;
use kernel::{EventType, Fault, Record, Scope, Subject, View};
use objects::Oid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RepoState {
    Active,
    /// Can be read and not changed.
    Archived,
    /// Can be restored for 30 days.
    Deleted,
}

/// A Git repository with its settings. Who can read it is in its place, `repo:<id>`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Repo {
    /// Never changes, unlike the name.
    pub id: String,
    pub name: String,
    pub description: String,
    pub default_branch: String,
    pub state: RepoState,
    pub created_by: String,
    /// Milliseconds since 1970.
    pub created_at: u64,
}
impl Repo {
    pub fn scope(&self) -> Scope {
        Scope::repo(&self.id)
    }
    pub fn subject(&self) -> String {
        self.scope().0
    }
    /// The code in it.
    pub fn reader(&self, v: &View) -> Result<crate::packs::Reader, Fault> {
        crate::packs::Reader::open(v, &self.id)
    }
}
impl Record for Repo {
    const TABLE: &'static str = "repo";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Repo::scope(self)
    }
}

/// Which repository a name stands for. Names that a repository used to have still lead to it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RepoName {
    /// In lower case, because names that differ only in case would confuse people and systems.
    pub name: String,
    pub repo: String,
}
impl Record for RepoName {
    const TABLE: &'static str = "repo_name";
    type Key = String;
    fn key(&self) -> String {
        self.name.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("repo", (&self.repo,))]
    }
}

pub const HEADS: &str = "refs/heads/";
pub const TAGS: &str = "refs/tags/";

/// A branch, a tag, or a name Plumbline keeps for itself, and what it points at. Only
/// [`crate::gate`] makes or changes one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Ref {
    pub(crate) repo: String,
    /// In full, such as `refs/heads/main`.
    pub(crate) name: String,
    pub(crate) target: Oid,
    pub(crate) moved_by: String,
    /// Milliseconds since 1970.
    pub(crate) moved_at: u64,
    /// Whether what it points at can be relied on (ACC-14). A run that looks at a branch which
    /// cannot be is marked.
    pub(crate) origin: Origin,
}
impl Ref {
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn branch(&self) -> Option<&str> {
        self.name.strip_prefix(HEADS)
    }
    pub fn tag(&self) -> Option<&str> {
        self.name.strip_prefix(TAGS)
    }
    pub fn target(&self) -> Oid {
        self.target
    }
    pub fn moved_by(&self) -> &str {
        &self.moved_by
    }
    pub fn moved_at(&self) -> u64 {
        self.moved_at
    }
    pub fn origin(&self) -> &Origin {
        &self.origin
    }
}
impl Record for Ref {
    const TABLE: &'static str = "ref";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.name.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}

/// Some of a repository's objects, in the file store. Everything an object in a repository refers
/// to is in one of the repository's packs too.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pack {
    pub repo: String,
    /// Where the pack is in the file store.
    pub hash: String,
    /// Where its index is.
    pub index: String,
    pub size: u64,
    pub objects: u64,
}
impl Record for Pack {
    const TABLE: &'static str = "pack";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.hash.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// Who may push to a branch directly. Merging a pull request is not a push.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MayPush {
    /// Anyone with write access.
    #[default]
    Writers,
    Managers,
    /// These, as long as they have write access.
    Only(Vec<Subject>),
    /// Changes come only through pull requests.
    Nobody,
}

/// How strong evidence has to be, strongest first (EV-4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Strength {
    Proved,
    CheckedWithinLimits,
    Tested,
    Demonstrated,
    Reviewed,
    Asserted,
}

/// What a change does, as far as reading it tells (EV-21).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    PublicInterface,
    StoredData,
    Permissions,
    Dependencies,
    Configuration,
    Cost,
    /// It touches code that the repository marks as critical (CODE-10).
    CriticalCode,
}

/// Evidence a change has to come with (EV-21).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EvidenceDemand {
    /// Changes to paths these patterns cover, such as `billing/**`. All changes, if empty.
    #[serde(default)]
    pub paths: Vec<String>,
    /// Only changes that do one of these. All changes, if empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<ChangeKind>,
    /// At least one claim supported at this level or a stronger one.
    pub at_least: Strength,
    /// Also a recording or picture of the same steps before and after the change.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub before_and_after: bool,
}

/// Whether approvals by agents count. One that a program gives with a person's access token is not
/// the person's own, so it counts like an agent's (ACC-11).
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AgentApprovals {
    #[default]
    Never,
    Always,
    /// Only for changes that touch nothing but paths these patterns cover, such as `docs/**`.
    Within(Vec<String>),
}

/// Which approvals count, and what else has to be settled in review (PR-5, PR-6, PR-11).
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub struct ReviewRules {
    #[serde(default)]
    pub agents: AgentApprovals,
    /// Agents with the same sponsor count as independent of each other and of their sponsor.
    #[serde(default)]
    pub same_sponsor: bool,
    /// Approvals by those who asked for the work or sponsor it do not count.
    #[serde(default)]
    pub not_by_askers: bool,
    /// An approval goes on counting after new commits.
    #[serde(default)]
    pub keep: bool,
    /// Threads begun by people have to be resolved.
    #[serde(default)]
    pub threads: bool,
    /// A pull request that merges by itself may contain what nobody with write access accepted.
    /// It will then run with this branch's secrets (ACC-14).
    #[serde(default)]
    pub allow_untrusted: bool,
}

/// How a pull request's commits are put on a branch (MQ-11).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// All of them, with a commit that joins the two.
    Merge,
    /// One commit with everything.
    Squash,
    /// All of them, made again on top of the branch.
    Rebase,
}

/// What a rule asks of the branches it covers. Several rules can cover one branch, and then all
/// of them hold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BranchRule {
    /// The branches it covers: a name, or a pattern such as `release/*`.
    pub pattern: String,
    /// Say what it would have refused, and refuse nothing.
    #[serde(default)]
    pub report_only: bool,
    #[serde(default)]
    pub push: MayPush,
    /// The merge queue is the only way in.
    #[serde(default)]
    pub queue: bool,
    /// Checks that have to pass on exactly the contents the branch would have.
    #[serde(default)]
    pub checks: Vec<String>,
    #[serde(default)]
    pub evidence: Vec<EvidenceDemand>,
    /// How many approvals a pull request needs.
    #[serde(default)]
    pub approvals: u32,
    #[serde(default)]
    pub review: ReviewRules,
    /// Left out: squash where merge commits are not allowed, and a merge commit elsewhere. Where
    /// several rules say, the one set last counts.
    #[serde(default)]
    pub method: Option<Method>,
    /// No merge commits.
    #[serde(default)]
    pub linear: bool,
    /// Let a push take commits off the branch.
    #[serde(default)]
    pub allow_rewrite: bool,
    #[serde(default)]
    pub allow_delete: bool,
    /// Who may merge without the approvals or evidence, or ahead of others in the queue, giving a
    /// reason. Nobody can merge without the checks.
    #[serde(default)]
    pub bypass: Vec<Subject>,
}

/// A rule as it is kept. Every version stays, so that a merge can always show what it was judged
/// by (PR-17).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Rule {
    pub id: String,
    pub repo: String,
    /// Goes up by one with each change.
    pub version: u64,
    #[serde(flatten)]
    pub rule: BranchRule,
    pub set_by: String,
    /// Milliseconds since 1970.
    pub set_at: u64,
    /// This version ended the rule.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
}
impl Record for Rule {
    const TABLE: &'static str = "branch_rule";
    const WRITE: kernel::Level = kernel::Level::Manage;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.id.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}
/// An earlier version of a rule, or the current one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct RuleVersion(pub Rule);
impl Record for RuleVersion {
    const TABLE: &'static str = "branch_rule_version";
    const WRITE: kernel::Level = kernel::Level::Manage;
    type Key = (String, String, u64);
    fn key(&self) -> Self::Key {
        (self.0.repo.clone(), self.0.id.clone(), self.0.version)
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.0.repo)
    }
}

macro_rules! events {
    ($($name:ident $kind:literal $about:literal { $($(#[$m:meta])* $f:ident: $t:ty),* $(,)? })+) => {$(
        #[derive(Serialize, JsonSchema)]
        pub struct $name { $($(#[$m])* pub $f: $t),* }
        impl EventType for $name {
            const KIND: &'static str = $kind;
            const ABOUT: &'static str = $about;
        }
    )+};
}
events! {
    Created "repository.created" "A repository was created." { repo: String }
    Changed "repository.changed" "A repository was renamed, or its settings changed." { repo: String }
    BranchMoved "branch.moved" "Commits were pushed or merged to a branch, or a branch was created." {
        repo: String,
        branch: String,
        /// Absent when the branch is new.
        from: Option<Oid>,
        to: Oid,
        /// Commits that were on the branch no longer are.
        rewritten: bool,
    }
    BranchDeleted "branch.deleted" "A branch was deleted." { repo: String, branch: String, from: Oid }
    TagMoved "tag.moved" "A tag was created or moved." { repo: String, tag: String, from: Option<Oid>, to: Oid }
    TagDeleted "tag.deleted" "A tag was deleted." { repo: String, tag: String, from: Oid }
    RulesChanged "branch_rule.changed" "A rule for branches was added, changed or removed." {
        repo: String,
        rule: String,
        version: u64,
        /// Checks that were required before and are not any more.
        checks_removed: Vec<String>,
    }
    Judged "branch_rule.would_refuse" "A rule that only reports would have refused a change to a branch." {
        repo: String,
        branch: String,
        rule: String,
        missing: Vec<crate::gate::Need>,
    }
    CheckReported "check.reported" "A check passed or failed on an exact version of the code." {
        repo: String,
        check: String,
        tree: Oid,
        passed: bool,
    }
}
