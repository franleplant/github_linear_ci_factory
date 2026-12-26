use crate::mirror::Direction;
use kernel::access::names::VisibilityName;
use kernel::record::index;
use kernel::trust::Origin;
use kernel::{Author, EventType, Fault, Record, Scope, Subject, View};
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
    /// Another organization has it now. What is left here is for reading what was said about it.
    Moved,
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
    pub created_by: Author,
    /// Milliseconds since 1970.
    pub created_at: u64,
    /// A branch is deleted by itself once all that is on it has merged.
    #[serde(default)]
    pub delete_merged: bool,
}
impl Repo {
    /// Whether it is one of this organization's repositories: neither deleted nor given away.
    pub fn is_here(&self) -> bool {
        matches!(self.state, RepoState::Active | RepoState::Archived)
    }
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
    pub(crate) moved_by: Author,
    /// Milliseconds since 1970.
    pub(crate) moved_at: u64,
    /// Whether what it points at can be relied on (ACC-14). A run that looks at a branch which
    /// cannot be is marked.
    pub(crate) origin: Origin,
    /// Stays with a branch while it exists. Another one of the same name later has its own. `None` for
    /// one from before there were ids, until it moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) id: Option<String>,
}
impl Ref {
    /// What no other branch or tag ever has, also not one of the same name later. None for one that is
    /// older than such ids and was not moved since.
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }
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
        &self.moved_by.member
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
    /// Up to which version of [`::secrets::VERSION`] it was looked through for credentials.
    #[serde(default)]
    pub looked: u64,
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
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("looked", (self.looked,))]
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

/// What a change to code marked critical needs on top (CODE-10).
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub struct CriticalDemand {
    /// This many approvals, if the rule does not ask for more anyway.
    #[serde(default)]
    pub approvals: u32,
    /// Evidence of this strength or more for the critical code that changes.
    #[serde(default)]
    pub evidence: Option<Strength>,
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
    /// Agents with the same sponsor count as independent of each other, and of a team that sponsors them.
    /// Agents are never independent of a person who sponsors them, of an agent that added or changed
    /// them, or of others it did that to.
    #[serde(default)]
    pub same_sponsor: bool,
    /// Approvals by those who asked for the work or answer for it do not count.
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
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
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
    /// Checks that another service runs and reports, which have to pass on exactly those contents too.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reported: Vec<OutsideCheck>,
    #[serde(default)]
    pub evidence: Vec<EvidenceDemand>,
    /// How many approvals a pull request needs.
    #[serde(default)]
    pub approvals: u32,
    /// What it asks for as well when a change touches critical code.
    #[serde(default)]
    pub critical: Option<CriticalDemand>,
    #[serde(default)]
    pub review: ReviewRules,
    /// Left out: squash where merge commits are not allowed, and a merge commit elsewhere. Where
    /// several rules say, the one set last counts.
    #[serde(default)]
    pub method: Option<Method>,
    /// No merge commits.
    #[serde(default)]
    pub linear: bool,
    /// Every commit it gains is signed by a member, or by Plumbline for one.
    #[serde(default)]
    pub signed: bool,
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

/// A check that counts only as one member reports it (CI-19).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OutsideCheck {
    pub check: String,
    /// The member that the service signs in as. What anyone else reports under this name does not count.
    pub by: String,
}

impl BranchRule {
    /// How many approvals a change needs, by whether it touches critical code.
    pub fn approvals_for(&self, critical: bool) -> u32 {
        let more = self.critical.as_ref().filter(|_| critical).map_or(0, |c| c.approvals);
        self.approvals.max(more)
    }
    /// Whether it asks for more approvals than elsewhere because a change touches critical code.
    pub fn more_approvals(&self) -> bool {
        self.approvals_for(true) > self.approvals
    }
    /// Whether it asks for more evidence than elsewhere because a change touches critical code.
    pub fn more_evidence(&self) -> bool {
        self.critical.as_ref().is_some_and(|c| c.evidence.is_some())
    }
    /// Whether a change needs any evidence, by whether it touches critical code.
    pub fn asks_evidence(&self, critical: bool) -> bool {
        !self.evidence.is_empty() || critical && self.more_evidence()
    }
}

/// A rule as it is kept. Every version stays, so that a merge can always show what it was judged
/// by (PR-17).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Rule {
    pub id: String,
    /// `*` if it holds in every repository of the organization.
    pub repo: String,
    /// Goes up by one with each change.
    pub version: u64,
    #[serde(flatten)]
    pub rule: BranchRule,
    pub set_by: kernel::Author,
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
        rules_of(&self.repo)
    }
}
/// What stands for all repositories where a rule names one. No repository can have it as a name.
pub const EVERY: &str = "*";
fn rules_of(repo: &str) -> Scope {
    if repo == EVERY { Scope::org() } else { Scope::repo(repo) }
}
/// What a version of a rule would have refused while it only reports.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RuleTrial")]
pub struct Trial {
    /// Where the changes were, also if the rule holds for every repository.
    pub repo: String,
    pub rule: String,
    /// The version that this is about. Changing the rule starts again.
    pub version: u64,
    /// How many changes it would have refused.
    pub refused: u64,
    /// The latest of them, newest first.
    pub latest: Vec<WouldRefuse>,
}
/// A change to a branch that a rule on trial would have refused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WouldRefuse {
    /// Milliseconds since 1970.
    pub at: u64,
    pub by: kernel::Author,
    pub branch: String,
    /// Where the branch went. Absent if it was deleted.
    pub commit: Option<Oid>,
    /// What was missing, in words.
    pub missing: Vec<String>,
}
impl Trial {
    /// How many changes are kept.
    pub const LATEST: usize = 20;
}
impl Record for Trial {
    const TABLE: &'static str = "branch_rule_trial";
    const WRITE: kernel::Level = kernel::Level::Write;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.rule.clone())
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
        rules_of(&self.0.repo)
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
    VisibilityChanged "repository.visibility_changed" "More or fewer people can see a repository." {
        repo: String,
        from: VisibilityName,
        to: VisibilityName,
    }
    Forked "repository.forked" "Someone made a copy of a repository." { repo: String, fork: String }
    RepoDeleted "repository.deleted" "A repository was deleted. It can be restored for 30 days." { repo: String }
    RepoRestored "repository.restored" "A deleted repository was brought back." { repo: String }
    TransferOffered "repository.transfer_offered" "A repository can be taken over by another organization, or no longer." { repo: String, open: bool }
    RepoMoved "repository.moved" "Another organization took a repository over." { repo: String, org: String }
    RepoArrived "repository.arrived" "A repository from another organization is here, or could not be taken over." { repo: String, arrived: bool }
    MirrorSet "repository.mirror_set" "A repository is kept in step with another Git host." {
        repo: String,
        direction: Direction,
    }
    MirrorStopped "repository.mirror_stopped" "A repository is no longer kept in step with another Git host." {
        repo: String,
        direction: Direction,
    }
    MirrorState "repository.mirror_state" "A mirror stopped working, or works again." {
        repo: String,
        direction: Direction,
        works: bool,
    }
    BranchMoved "branch.moved" "Commits were pushed or merged to a branch, or a branch was created." {
        repo: String,
        branch: String,
        /// Absent when the branch is new.
        from: Option<Oid>,
        to: Oid,
        /// Commits that were on the branch no longer are.
        rewritten: bool,
        /// The branch itself. Another one of the same name later has another id.
        id: String,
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
    KeyAdded "signing_key.added" "A member added a key that their signatures are recognized by." {
        member: String,
        /// Its fingerprint.
        key: String,
    }
    ChangeAccepted "repository.change_accepted" "A person accepted a change to a file that decides what automation may do." {
        repo: String,
        from: Option<Oid>,
        to: Option<Oid>,
    }
    ReleasePublished "release.published" "A version of a repository was released." {
        repo: String,
        release: String,
        tag: String,
        commit: Oid,
    }
    ReleaseChanged "release.changed" "The notes or files of a release changed, or a draft was saved." { repo: String, release: String }
    PartDescribed "repository.part_described" "What the map of a repository says about one of its parts was written or corrected." {
        repo: String,
        by_person: bool,
    }
    FileLocked "repository.file_locked" "Someone locked a file that cannot be merged." { repo: String, lock: String }
    FileUnlocked "repository.file_unlocked" "A locked file can be changed by others again." {
        repo: String,
        lock: String,
        /// Who had locked it.
        of: String,
    }
    ReleaseGone "release.deleted" "A release was deleted. Its tag stays." { repo: String, release: String }
    VulnerabilitiesFound "repository.vulnerabilities_found" "Packages that a repository uses turned out to have known vulnerabilities." {
        repo: String,
        /// How many that were not known before.
        count: u64,
    }
    VulnerabilitiesGone "repository.vulnerabilities_gone" "Known vulnerabilities are not in a repository any more, because its packages changed or an advisory did." {
        repo: String,
        count: u64,
    }
    PackagesChanged "repository.packages_changed" "The packages that a repository uses changed, and were compared with what is known about them." { repo: String }
    VulnerabilityDismissed "repository.vulnerability_dismissed" "Someone said that a known vulnerability does no harm in a repository." {
        repo: String,
        vulnerability: String,
    }
    SecretFound "repository.secret_found" "A credential was found in a repository's history." {
        repo: String,
        secret: String,
        /// What kind of credential it is.
        kind: String,
    }
    SecretAllowed "repository.secret_allowed" "Someone allowed a credential to be in a repository." { repo: String, secret: String }
    KeyRemoved "signing_key.removed" "A key stopped being recognized." { member: String, key: String }
}
