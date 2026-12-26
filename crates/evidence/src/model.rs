//! What is stored about claims and evidence.
//!
//! What a tool said is a [`Report`](crate::format::Report) in the file store. A [`Batch`] says
//! where it came from and what it ran on, which nobody can change afterwards.

use kernel::record::index;
use kernel::trust::Origin;
use kernel::*;
use objects::Oid;
use rules::evidence as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How strong evidence is, weakest first (EV-4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "EvidenceStrength")]
pub enum Strength {
    Asserted,
    Reviewed,
    Demonstrated,
    Tested,
    CheckedWithinLimits,
    Proved,
}
impl Strength {
    pub fn word(self) -> &'static str {
        match self {
            Strength::Proved => "Proved",
            Strength::CheckedWithinLimits => "Checked within limits",
            Strength::Tested => "Tested",
            Strength::Demonstrated => "Demonstrated",
            Strength::Reviewed => "Reviewed",
            Strength::Asserted => "Someone says so",
        }
    }
}
impl From<rule::Level> for Strength {
    fn from(l: rule::Level) -> Self {
        match l {
            rule::Level::Asserted => Strength::Asserted,
            rule::Level::Reviewed => Strength::Reviewed,
            rule::Level::Demonstrated => Strength::Demonstrated,
            rule::Level::Tested => Strength::Tested,
            rule::Level::Checked => Strength::CheckedWithinLimits,
            rule::Level::Proved => Strength::Proved,
        }
    }
}
impl From<Strength> for rule::Level {
    fn from(s: Strength) -> Self {
        match s {
            Strength::Asserted => rule::Level::Asserted,
            Strength::Reviewed => rule::Level::Reviewed,
            Strength::Demonstrated => rule::Level::Demonstrated,
            Strength::Tested => rule::Level::Tested,
            Strength::CheckedWithinLimits => rule::Level::Checked,
            Strength::Proved => rule::Level::Proved,
        }
    }
}

/// How evidence came to be (EV-8).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "EvidenceSource")]
pub enum Provenance {
    /// A run of ours made it.
    Run(Made),
    /// Someone sent it in.
    Reported {
        /// Where it was made, in the words of whoever sent it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        link: Option<String>,
    },
}
/// What it takes to make it again, here or elsewhere (EV-11).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MadeBy")]
pub struct Made {
    pub run: String,
    pub step: String,
    pub command: String,
    /// Such as the image it ran in, by its hash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    /// It says something about a model of the code only, so it needs a tie to the code (EV-6).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub model: bool,
    /// It ran again after a failure, within the limit of the policy, and included the failing case
    /// where one was recorded (MQ-5).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub retry: bool,
}

/// The only files a check could read, and what was in them (EV-9).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CheckInputs")]
pub struct Inputs {
    pub paths: Vec<String>,
    pub hash: String,
}

/// One tool's output, from one run of it on one version of the code.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "EvidenceBatch")]
pub struct Batch {
    pub id: String,
    pub repo: String,
    pub commit: Oid,
    /// The exact contents of all files in that commit.
    pub tree: Oid,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub source: Provenance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inputs: Option<Inputs>,
    /// The hash of the report in the file store.
    pub(crate) report: String,
    /// Files that belong to it: the output itself first, then recordings and pictures.
    pub files: Vec<String>,
    pub results: u32,
    pub failed: u32,
    /// Neither passed nor failed.
    pub undecided: u32,
    /// The member it was made or sent in by. For a run, whoever it ran for.
    pub by: Author,
    pub at: u64,
    /// Orders results of one check on the same contents.
    pub seq: u64,
    pub origin: Origin,
    /// It justified a merge, and so is kept as long as the repository exists (EV-25).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_for: Option<String>,
}
impl Batch {
    pub fn ours(&self) -> bool {
        matches!(self.source, Provenance::Run(_))
    }
    pub fn retry(&self) -> bool {
        matches!(&self.source, Provenance::Run(m) if m.retry)
    }
}
impl Batch {
    /// The report it was read from, in the file store.
    pub fn report(&self) -> &str {
        &self.report
    }
}
impl Record for Batch {
    const TABLE: &'static str = "evidence_batch";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let run = match &self.source {
            Provenance::Run(m) => Some(index("run", (&m.run, self.seq))),
            Provenance::Reported { .. } => None,
        };
        let own = [
            index("tree", (&self.repo, self.tree.to_string(), self.seq)),
            index("commit", (&self.repo, self.commit.to_string(), self.seq)),
            // Newest first.
            index("repo", (&self.repo, u64::MAX - self.seq)),
        ];
        own.into_iter().chain(run).collect()
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}

/// The result of a check that is linked to a claim, for following it over time (EV-23).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    pub repo: String,
    pub check: String,
    pub seq: u64,
    pub batch: String,
}
impl Record for Seen {
    const TABLE: &'static str = "evidence_seen";
    type Key = (String, String, u64, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.check.clone(), u64::MAX - self.seq, self.batch.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// Where a claim comes from (EV-3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ClaimSource")]
pub enum Basis {
    /// An acceptance criterion of a ticket.
    Ticket { ticket: String, criterion: String },
    /// The repository says it always holds. With `paths`, it is looked at for changes to these.
    Repository { paths: Vec<String> },
    /// Whoever made the change says so.
    Author { on: String },
    /// A reviewer asked for it.
    Reviewer { on: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Claim {
    /// Stays the same across pull requests, and when the words change.
    pub id: String,
    pub repo: String,
    pub text: String,
    pub from: Basis,
    pub by: Author,
    pub at: u64,
    pub origin: Origin,
}
impl Claim {
    /// The change it was made for, if it is not the repository's.
    pub fn on(&self) -> Option<&str> {
        match &self.from {
            Basis::Author { on } | Basis::Reviewer { on } => Some(on),
            _ => None,
        }
    }
}
impl Record for Claim {
    const TABLE: &'static str = "claim";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.id.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let on = self.on().map(|on| index("on", (on, &self.id)));
        on.into_iter().chain([index("id", (&self.id,))]).collect()
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}

/// Something a member said about a claim, and when.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SaidAbout")]
pub struct Said {
    pub by: Author,
    pub at: u64,
    pub why: String,
    pub origin: Origin,
}
/// Stronger support that someone asked for (EV-22).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WantedEvidence")]
pub struct Wanted {
    pub at_least: Strength,
    #[serde(flatten)]
    pub said: Said,
    /// Who is to supply it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    /// The change it is asked for on. Without one it is asked for on the main branch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
    /// The run in which the agent that was asked works on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// Why the agent that was asked did not start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_started: Option<String>,
}

/// What happened to a claim in one repository. Kept apart from the claim, because the claims of a
/// ticket live with the ticket.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ClaimState")]
pub struct State {
    pub repo: String,
    pub claim: String,
    /// The author disagrees with it. It still counts (EV-3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disputed: Option<Said>,
    /// It no longer counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn: Option<Said>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wanted: Option<Wanted>,
}
impl Record for State {
    const TABLE: &'static str = "claim_state";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.claim.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn origins(&self) -> Vec<&Origin> {
        let said = [&self.disputed, &self.withdrawn].into_iter().flatten().map(|s| &s.origin);
        said.chain(self.wanted.as_ref().map(|w| &w.said.origin)).collect()
    }
}

/// An independent reviewer accepted that a check matches a claim (EV-26). It holds for exactly
/// what they saw.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AcceptedMatch")]
pub struct Accepted {
    pub by: Author,
    pub at: u64,
    /// The change they accepted it on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
    /// A hash of the claim's words, what the check states, and what the match says about it.
    pub(crate) of: String,
}

/// A check is evidence for a claim.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ClaimMatch")]
pub struct Match {
    pub repo: String,
    pub claim: String,
    /// The tool and what it calls the check, such as `Kani/proofs::a_cap_holds`.
    pub check: String,
    /// What the check states, in plain language.
    pub reading: String,
    /// It is about a model, and not about the code itself (EV-6).
    pub model: bool,
    /// Checks that run the code against the model.
    #[serde(default)]
    pub tied_by: Vec<String>,
    pub by: Author,
    pub at: u64,
    pub origin: Origin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted: Option<Accepted>,
}
impl Record for Match {
    const TABLE: &'static str = "claim_match";
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.claim.clone(), self.check.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let own = index("check", (&self.repo, &self.check));
        std::iter::once(own).chain(self.tied_by.iter().map(|c| index("check", (&self.repo, c)))).collect()
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}

/// Someone looked at one version and says that a claim holds (EV-4, reviewed).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ClaimReview")]
pub struct Vouch {
    pub repo: String,
    pub claim: String,
    pub id: String,
    pub tree: Oid,
    pub commit: Oid,
    /// False when they found that it does not hold.
    pub holds: bool,
    pub said: Said,
    /// The claim's words they looked at, as a hash.
    pub(crate) of: String,
}
impl Record for Vouch {
    const TABLE: &'static str = "claim_vouch";
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.claim.clone(), self.id.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.said.origin]
    }
}

/// Someone with write access takes a report that a claim does not hold as true (EV-5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Against {
    pub repo: String,
    pub claim: String,
    /// The batch it is in.
    pub batch: String,
    pub by: Author,
    pub at: u64,
}
impl Record for Against {
    const TABLE: &'static str = "claim_against";
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.claim.clone(), self.batch.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// Someone accepts exactly this weakening of a check (EV-10).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WarningAccepted {
    pub repo: String,
    pub on: String,
    /// Identifies the warning with its old and new text.
    pub warning: String,
    pub said: Said,
}
impl Record for WarningAccepted {
    const TABLE: &'static str = "warning_accepted";
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.on.clone(), self.warning.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.said.origin]
    }
}

/// A reader added a piece of code to the critical ones, or took one away (EV-12).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PickedCode")]
pub struct Pick {
    pub repo: String,
    pub on: String,
    pub path: String,
    /// The function or type. Without one, the file's changes outside of any.
    pub name: Option<String>,
    pub shown: bool,
    pub said: Said,
}
impl Record for Pick {
    const TABLE: &'static str = "critical_pick";
    type Key = (String, String, String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.on.clone(), self.path.clone(), self.name.clone().unwrap_or_default())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.said.origin]
    }
}

/// A source of reports that a repository takes at its word (EV-8).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TrustedSource")]
pub struct Trusted {
    /// The member that sends them in, such as the one an outside service uses.
    pub member: String,
    /// Only what this tool says. All of it, if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
}
fn yes() -> bool {
    true
}
/// What a repository asks of evidence as such. What each branch needs is in the branch's rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "EvidenceSettings")]
pub struct Settings {
    /// Reports from these count, and stay labelled as reported.
    #[serde(default)]
    pub trusted: Vec<Trusted>,
    /// A pass within the retry limit counts.
    #[serde(default = "yes")]
    pub retries_count: bool,
    /// Evidence that a branch requires only counts once its match to the claim is accepted.
    #[serde(default)]
    pub matches_accepted: bool,
    /// Someone who did not make the change has to accept each weakened check before it merges.
    #[serde(default = "yes")]
    pub warnings_accepted: bool,
    /// The tests that an agent's claims rest on are tried without its change by themselves, once for each
    /// version on which nothing happens for two minutes.
    #[serde(default = "yes")]
    pub tries_without: bool,
    /// How long evidence that justified no merge is kept. For good, if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_days: Option<u32>,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            trusted: vec![],
            retries_count: true,
            matches_accepted: false,
            warnings_accepted: true,
            tries_without: true,
            keep_days: None,
        }
    }
}
/// The settings of one repository, with who set them. Every version stays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "EvidencePolicy")]
pub struct Policy {
    pub repo: String,
    /// 0 when nobody has set anything.
    pub version: u64,
    #[serde(flatten)]
    pub settings: Settings,
    pub set_by: Author,
    pub set_at: u64,
}
impl Record for Policy {
    const TABLE: &'static str = "evidence_policy";
    const WRITE: Level = Level::Manage;
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), u64::MAX - self.version)
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}
impl Policy {
    pub fn of(v: &View, repo: &str) -> Result<Policy, Fault> {
        let last = v.list::<Policy>(&(repo,), None, 1)?.items.into_iter().next();
        let none = || Policy {
            repo: repo.into(),
            version: 0,
            settings: Settings::default(),
            set_by: Author { member: String::new(), client: None, run: None },
            set_at: 0,
        };
        Ok(last.unwrap_or_else(none))
    }
    /// What holds in a repository: its own settings, and what the organization asks for (ADM-2).
    pub fn in_force(v: &View, repo: &str) -> Result<Policy, Fault> {
        let mut p = Policy::of(v, repo)?;
        let asked = v.policy(&Scope::repo(repo))?.rule();
        let s = &mut p.settings;
        s.retries_count &= asked.retries_count;
        s.matches_accepted |= !asked.matches_unread;
        s.warnings_accepted |= !asked.warnings_unread;
        s.keep_days = rules::policy::kept(asked, s.keep_days);
        Ok(p)
    }
    pub fn trusts(&self, b: &Batch) -> bool {
        self.settings.trusted.iter().any(|t| t.member == b.by.member && t.tool.as_ref().is_none_or(|x| *x == b.tool))
    }
}

/// A merged pull request with a ticket that is not finished. Evidence that comes after the merge can
/// still finish it (TKT-3), so it is followed until then.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Unfinished {
    pub repo: String,
    pub on: String,
    pub tickets: Vec<String>,
}
impl Record for Unfinished {
    const TABLE: &'static str = "evidence_unfinished";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.on.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// How a claim stood on the main branch from one moment on (EV-23).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ClaimPoint")]
pub struct Point {
    pub repo: String,
    pub claim: String,
    pub seq: u64,
    pub at: u64,
    pub commit: Oid,
    pub standing: Shown,
}
impl Record for Point {
    const TABLE: &'static str = "claim_point";
    type Key = (String, String, u64);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.claim.clone(), u64::MAX - self.seq)
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// The first line about a claim (EV-4), as the rule in `rules::evidence` gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ClaimStanding")]
pub struct Shown {
    /// Current evidence says that it does not hold.
    pub failing: bool,
    /// The strongest that counts. `asserted` when nothing does.
    pub strength: Strength,
    pub supported: bool,
    /// An independent reviewer accepted that the evidence matches the claim.
    pub matched: bool,
}
impl From<rule::Standing> for Shown {
    fn from(s: rule::Standing) -> Self {
        let (failing, strength, matched) = match s.headline() {
            rule::Headline::Failing => (true, Strength::Asserted, false),
            rule::Headline::Nothing => (false, Strength::Asserted, false),
            rule::Headline::Shown { level, matched } => (false, level.into(), matched),
        };
        Shown { failing, strength, supported: s.is_supported(), matched }
    }
}

macro_rules! events {
    ($($name:ident $kind:literal $about:literal $(($audited:ident))? { $($(#[$m:meta])* $f:ident: $t:ty),* $(,)? })+) => {
        $(
            #[derive(Serialize, JsonSchema)]
            pub struct $name { $($(#[$m])* pub $f: $t),* }
            impl EventType for $name {
                const KIND: &'static str = $kind;
                const ABOUT: &'static str = $about;
                $(const $audited: bool = true;)?
            }
        )+
        pub fn register_events(r: Registry) -> Registry {
            r$(.event::<$name>())+
        }
    };
}
events! {
    Arrived "evidence.arrived" "A tool's results came in for a version of the code." {
        repo: String, batch: String, commit: Oid, tool: String, reported: bool, failed: u32,
    }
    Removed "evidence.removed" "Evidence that justified no merge was removed after the time set for it." { repo: String, batch: String }
    ClaimAdded "claim.added" "A claim was added to a repository or a pull request." { repo: String, claim: String, on: Option<String> }
    ClaimEdited "claim.edited" "The words of a claim, or where it applies, changed." { repo: String, claim: String }
    ClaimDisputed "claim.disputed" "The author of a change disputes a claim, or no longer does." { repo: String, claim: String, disputed: bool }
    SaidNotShown "claim.not_shown" "Someone who worked on a change said that nothing shows a claim there, or took that back. Without a claim, it is about the recording from before and after." {
        repo: String, on: String, claim: Option<String>, taken_back: bool,
    }
    ClaimWithdrawn "claim.withdrawn" "A claim no longer counts, or counts again." (AUDITED) { repo: String, claim: String, withdrawn: bool }
    EvidenceWanted "claim.evidence_wanted" "Someone asked for stronger evidence for a claim." {
        repo: String, claim: String, at_least: Strength, assignee: Option<String>, on: Option<String>,
    }
    EvidenceSettled "claim.evidence_settled" "Stronger evidence that someone asked for is there, or is not asked for any more." {
        repo: String, claim: String, on: Option<String>, supplied: bool,
    }
    MatchProposed "claim.match_proposed" "Someone says that a check is evidence for a claim." { repo: String, claim: String }
    MatchAccepted "claim.match_accepted" "A reviewer accepted that a check matches a claim." { repo: String, claim: String }
    MatchTakenBack "claim.match_taken_back" "Someone took back that a check matches a claim." { repo: String, claim: String }
    MatchRemoved "claim.match_removed" "A check is no longer linked to a claim." { repo: String, claim: String }
    Reviewed "claim.reviewed" "Someone examined whether a claim holds." { repo: String, claim: String, holds: bool }
    ReportAccepted "claim.report_accepted" "Someone took a report against a claim as true." { repo: String, claim: String, batch: String }
    WarningSettled "evidence.warning_accepted" "Someone accepted that a change weakens a check." (AUDITED) { repo: String, on: String, warning: String }
    Picked "evidence.critical_code_picked" "A reader changed which code is shown as critical in a change." { repo: String, on: String, shown: bool }
    WithoutTried "evidence.tried_without" "The tests of a pull request are tried on the code as it was before it, or that ended." {
        repo: String, on: String, state: crate::without::TryState,
    }
    PolicyChanged "evidence.policy_changed" "What a repository asks of evidence changed." (AUDITED) { repo: String, version: u64 }
    StandingChanged "claim.standing_changed" "How well a claim is supported on the main branch changed." {
        repo: String,
        claim: String,
        before: Option<Shown>,
        after: Shown,
        /// It was supported and no longer is, or by something less strong.
        weaker: bool,
    }
}
