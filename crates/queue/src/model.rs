use kernel::record::index;
use kernel::trust::Untrusted;
use kernel::{Actor, Author, EventType, Record, Scope};
use objects::Oid;
use pulls::model::Bypass;
use rules::queue as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

macro_rules! same {
    ($(#[$about:meta])* $name:ident as $schema:literal = $rule:path { $($(#[$m:meta])* $v:ident),+ }) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
        #[serde(rename_all = "snake_case")]
        #[schemars(rename = $schema)]
        pub enum $name { $($(#[$m])* $v),+ }
        impl From<$name> for $rule {
            fn from(s: $name) -> Self { use $rule as R; match s { $($name::$v => R::$v),+ } }
        }
        impl From<$rule> for $name {
            fn from(s: $rule) -> Self { use $rule as R; match s { $(R::$v => $name::$v),+ } }
        }
    };
}
same! { State as "QueueEntryState" = rule::State {
    /// For a place, for company, or to be tested again.
    Waiting,
    Testing,
    /// Everything passed. It merges once everything ahead of it has.
    Passed,
    Merged,
    Removed
} }
same! { Verdict as "QueueVerdict" = rule::Verdict { Untested, Testing, Passed, Failed } }
impl State {
    pub fn is_final(self) -> bool {
        matches!(self, State::Merged | State::Removed)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "QueuePriority")]
pub enum Priority {
    Low,
    #[default]
    Normal,
    High,
}

/// How a queue works. Every number has a value when nobody has set one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
#[schemars(rename = "QueueSettings")]
pub struct Settings {
    /// The most entries that are tested and merged together.
    pub most: u32,
    /// Wait until there are this many to test together.
    pub least: u32,
    /// But no longer than this many minutes.
    pub wait_minutes: u32,
    /// How many groups are tested at the same time, each on the expectation that those ahead pass.
    pub at_once: u32,
    /// How many times a failed check is tried again on the same contents.
    pub retries: u32,
    /// How many times later entries may go ahead of one.
    pub overtakes: u32,
    /// How many times a pull request can be removed for a failed or timed-out check before its own
    /// contents have to change. No limit, if absent. Those that merge with no person involved
    /// always have one, and for them the same contents count in every pull request.
    pub failures: Option<u32>,
    /// A test that takes longer than this has failed.
    pub test_minutes: u32,
    /// How many hours a pause or a freeze by an agent can last. 0 if agents cannot set one.
    pub agent_hours: u32,
}
pub const FAILURES: u32 = 3;
impl Default for Settings {
    fn default() -> Self {
        Settings {
            most: 4,
            least: 1,
            wait_minutes: 5,
            at_once: 3,
            retries: 1,
            overtakes: 3,
            failures: Some(FAILURES),
            test_minutes: 60,
            agent_hours: 24,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueHalt")]
pub struct Halt {
    pub by: Author,
    pub reason: String,
    /// Milliseconds since 1970.
    pub at: u64,
    /// When it ends by itself. A pause that a person set can go on until someone ends it.
    #[serde(default)]
    pub until: Option<u64>,
    /// An agent set it. Only a person can make it last longer.
    #[serde(default)]
    pub by_agent: bool,
}

/// The queue of one branch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MergeQueue")]
pub struct Line {
    pub repo: String,
    pub branch: String,
    pub settings: Settings,
    /// Tests in the order in which they land, by identifier.
    pub groups: Vec<String>,
    /// Entries behind them, in order.
    pub waiting: Vec<String>,
    /// Nothing is tested or merged.
    pub paused: Option<Halt>,
    /// Nothing is merged.
    pub frozen: Option<Halt>,
    /// From when an agent can pause it or freeze merging again, after one did.
    #[serde(default)]
    pub agents_from: Option<u64>,
    /// How long the latest tests took that passed, in milliseconds.
    pub took: Vec<u64>,
    /// Removed entries for which it is still being found out what they do not go together with.
    #[serde(default)]
    pub searches: Vec<String>,
    /// When it next looks at its own time limits.
    pub alarm: Option<u64>,
}
impl Line {
    pub fn new(repo: &str, branch: &str) -> Self {
        Line {
            repo: repo.into(),
            branch: branch.into(),
            settings: Settings::default(),
            groups: vec![],
            waiting: vec![],
            paused: None,
            frozen: None,
            agents_from: None,
            took: vec![],
            searches: vec![],
            alarm: None,
        }
    }
    pub fn subject(&self) -> String {
        subject(&self.repo, &self.branch)
    }
    pub fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    pub fn is_frozen(&self, now: u64) -> bool {
        self.frozen.as_ref().is_some_and(|f| rule::holds(f.until, now))
    }
    pub fn is_paused(&self, now: u64) -> bool {
        self.paused.as_ref().is_some_and(|p| rule::holds(p.until, now))
    }
}
pub fn subject(repo: &str, branch: &str) -> String {
    format!("queue:{repo}/{branch}")
}
impl Record for Line {
    const TABLE: &'static str = "merge_queue";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.branch.clone())
    }
    fn scope(&self) -> Scope {
        Line::scope(self)
    }
}

/// A pull request in an entry, at the version that was queued.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueuedPull")]
pub struct Queued {
    pub pull: u64,
    pub head: Oid,
    /// Stands for what the pull request itself changes. It stays the same when the branch moves on,
    /// and when a new commit changes nothing.
    pub own: String,
}

/// Why an entry left without merging.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "QueueRemovalCause")]
pub enum Cause {
    CheckFailed,
    TimedOut,
    /// Its checks passed without trying again a case that failed before.
    Untried,
    /// It does not go together with what is ahead of it.
    Conflict,
    /// The branch, or something ahead, has everything in it already.
    NothingLeft,
    /// Approvals, evidence or permissions no longer hold, or a new rule cannot be met here.
    Policy,
    /// New commits, another target branch, a draft again, or closed.
    Changed,
    BranchGone,
    /// Someone took it out.
    ByHand,
}

impl Cause {
    /// Whether it counts towards the limit on queueing the same contents (MQ-5).
    pub fn is_failure(self) -> bool {
        matches!(self, Cause::CheckFailed | Cause::TimedOut)
    }
}

/// Why an entry is not in the queue any more, with what shows it (MQ-4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueRemoval")]
pub struct Removal {
    pub cause: Cause,
    /// In plain words.
    pub text: String,
    /// Who took it out, if someone did.
    pub by: Option<Author>,
    /// The test that showed it.
    pub test: Option<String>,
    /// Checks that failed, or files that do not go together.
    pub about: Vec<String>,
    /// The pull requests it does not go together with, if that is the cause.
    pub with: Vec<u64>,
    /// Whether that is still being found out.
    #[serde(default)]
    pub asking: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "QueueStep")]
pub enum Step {
    Added,
    /// In a test, by identifier.
    Testing {
        test: String,
    },
    Passed {
        test: String,
    },
    /// Its turn has to come again.
    SentBack {
        why: String,
    },
    /// A check failed and is tried again.
    Retried {
        test: String,
        check: String,
    },
    Moved {
        priority: Priority,
        urgent: bool,
        by: Author,
        reason: String,
    },
    Overtaken {
        by: String,
    },
    Merged {
        commit: Oid,
    },
    Removed,
}
/// Something that happened to an entry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueNote")]
pub struct Note {
    /// Milliseconds since 1970.
    pub at: u64,
    pub what: Step,
}

/// What held an entry up that others did, by how often (MQ-6).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueDelays")]
pub struct Delays {
    pub urgent: u32,
    pub pauses: u32,
    pub freezes: u32,
}

/// One pull request in the queue, or a stack of them that lands as one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueEntry")]
pub struct Entry {
    pub id: String,
    pub repo: String,
    pub branch: String,
    /// The lowest of a stack first.
    pub pulls: Vec<Queued>,
    pub state: State,
    /// Who queued it, with all their limits, because it is them who merges.
    pub by: Actor,
    /// It was queued because someone asked for it to merge once it is ready.
    pub automatic: bool,
    pub bypass: Option<Bypass>,
    pub priority: Priority,
    /// Ahead of everything else.
    pub urgent: bool,
    /// How many times something that came later went ahead of it.
    pub overtaken: u32,
    pub delays: Delays,
    /// How many times it was tested.
    pub tests: u32,
    /// Milliseconds since 1970.
    pub at: u64,
    pub ended: Option<u64>,
    pub history: Vec<Note>,
    pub removal: Option<Removal>,
    /// What the branch moved to.
    pub commit: Option<Oid>,
    /// Something private is here, such as the fix of a vulnerability, and this says no more about it
    /// (CODE-20).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
}
impl Entry {
    pub fn subject(&self) -> String {
        format!("queue_entry:{}", self.id)
    }
    pub fn has(&self, pull: u64) -> bool {
        self.pulls.iter().any(|p| p.pull == pull)
    }
    pub fn ids(&self) -> Vec<u64> {
        self.pulls.iter().map(|p| p.pull).collect()
    }
    pub fn place(&self) -> rule::Place {
        rule::Place { priority: self.priority as u8, urgent: self.urgent, overtaken: self.overtaken }
    }
}
impl Record for Entry {
    const TABLE: &'static str = "queue_entry";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all: Vec<_> =
            self.pulls.iter().map(|p| index("pull", (p.pull, self.state.is_final(), u64::MAX - self.at))).collect();
        // Newest first.
        all.extend(self.ended.map(|e| index("ended", (&self.repo, &self.branch, u64::MAX - e))));
        if self.removal.as_ref().is_some_and(|r| r.cause.is_failure()) {
            all.extend(self.pulls.iter().map(|p| index("failed", (&self.repo, &self.branch, &p.own))));
        }
        all
    }
}

/// One try of a check.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueTry")]
pub struct Try {
    pub run: String,
    pub passed: bool,
    /// Its run ended without saying anything about the check.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silent: bool,
    /// Tests that failed before for a pull request, and that this run neither passed nor failed
    /// although it was asked to. It does not count as a pass then. The first of them, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub untried: Vec<String>,
    /// Tests that failed before for a pull request and failed again in this run, although it gave
    /// the check as passed. The first of them, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failing: Vec<String>,
    /// Milliseconds since 1970.
    pub at: u64,
}
/// A check that has to pass on a combined version.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueCheck")]
pub struct Check {
    pub name: String,
    /// It passed before on exactly these contents, in this run.
    pub before: Option<String>,
    pub tries: Vec<Try>,
    /// How many of them are from an earlier test of the same contents, for the same entry.
    #[serde(default)]
    pub carried: u32,
    /// It cannot be tried again, although the limit would allow it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub over: bool,
    /// This run passed without trying again what failed before for one of the pull requests, so it
    /// does not count, and the check runs once more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redo: Option<String>,
    /// This run passed, and tests that failed before are still being tried in it. It counts, or
    /// not, once the run has ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub awaits: Option<String>,
}
impl Check {
    pub fn verdict(&self, retries: u32) -> Verdict {
        if self.before.is_some() {
            return Verdict::Passed;
        }
        let tries: Vec<bool> = self.tries.iter().map(|t| t.passed).collect();
        match rule::judged(&tries, retries as usize).into() {
            Verdict::Testing if self.over => Verdict::Failed,
            v => v,
        }
    }
    /// The run that shows that it passed, if it did.
    pub fn passed_in(&self) -> Option<String> {
        self.before.clone().or_else(|| self.tries.iter().find(|t| t.passed).map(|t| t.run.clone()))
    }
    /// What its last try left out, if that is why it did not pass.
    pub fn left_out(&self) -> Option<&Vec<String>> {
        self.tries.last().map(|t| &t.untried).filter(|u| !u.is_empty())
    }
    /// It failed and then passed on the same contents (MQ-5).
    pub fn is_unreliable(&self) -> bool {
        self.tries.iter().any(|t| t.passed) && self.tries.iter().any(|t| !t.passed)
    }
}

/// Why a group fails whatever its checks say.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "QueueTrouble")]
pub enum Trouble {
    /// These files do not go together with what is ahead.
    Conflict {
        files: Vec<String>,
    },
    /// It changes nothing any more.
    NothingLeft,
    /// Its commits cannot be put on the branch one by one, as the branch wants them.
    Commits,
    TimedOut,
    /// The rules of the branch refuse the result, for this reason.
    Refused {
        why: String,
    },
    /// Evidence that the rules ask for is not there for what was tested (MQ-2).
    Evidence {
        why: String,
    },
}

/// What a pull request adds to a combined version.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueuePart")]
pub struct Part {
    pub entry: String,
    pub pull: u64,
    pub before: Oid,
    pub commit: Oid,
}

/// Entries tested together, on top of the branch and of everything ahead of them. The commit is
/// the very one that the branch moves to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "QueueTest")]
pub struct Test {
    pub id: String,
    pub repo: String,
    pub branch: String,
    pub entries: Vec<String>,
    /// Pull requests ahead of it that are part of what is tested and were not merged yet.
    pub ahead: Vec<u64>,
    /// What it is built on: where the branch was, or the commit of the group ahead.
    pub onto: Oid,
    /// In order. The last one has the commit that is tested.
    pub parts: Vec<Part>,
    pub commit: Oid,
    pub tree: Oid,
    pub checks: Vec<Check>,
    pub trouble: Option<Trouble>,
    pub begun: bool,
    /// Milliseconds since 1970.
    pub at: u64,
    /// When it has taken too long.
    pub until: u64,
    pub ended: Option<u64>,
    /// How it ended, once it has.
    pub passed: Option<bool>,
    /// Not a group of the queue: it finds out which entry another one does not go together with.
    #[serde(default)]
    pub asks: bool,
    /// The test that this is the rest of, when that was split. It has the same contents and so the
    /// same result.
    #[serde(default)]
    pub rest_of: Option<String>,
    /// Why what is in it cannot be relied on, if it cannot (ACC-14).
    #[serde(default)]
    pub untrusted: Option<Untrusted>,
    /// Its checks may have passed, and runs still have to make evidence again that the rules ask
    /// for (MQ-2).
    #[serde(default)]
    pub proving: bool,
    /// The workflow files that count here as this version has them, because people who manage the
    /// repository accepted every change to them (CODE-17).
    #[serde(default)]
    pub redefined: Vec<String>,
    /// In millionths of a dollar.
    pub cost: u64,
}
impl Test {
    pub fn subject(&self) -> String {
        format!("queue_test:{}", self.id)
    }
    /// Whether it says anything worth keeping.
    pub fn is_kept(&self) -> bool {
        self.begun || self.trouble.is_some()
    }
    pub fn kept_as(&self) -> String {
        format!("refs/queue/{}", self.id)
    }
    pub fn verdict(&self, retries: u32) -> Verdict {
        if self.trouble.is_some() {
            return Verdict::Failed;
        }
        if !self.begun {
            return Verdict::Untested;
        }
        let all = self.checks.iter().map(|c| c.verdict(retries).into());
        let more = if self.proving { rule::Verdict::Testing } else { rule::Verdict::Passed };
        all.fold(more, rule::both).into()
    }
}
impl Record for Test {
    const TABLE: &'static str = "queue_test";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("tree", (&self.repo, self.tree.to_string(), self.at))];
        if self.begun && self.rest_of.is_none() {
            all.push(index("commit", (&self.repo, self.commit.to_string())));
        }
        if self.asks {
            all.extend(self.entries.iter().map(|e| index("asks", (e, self.at))));
        }
        if self.is_kept() && self.rest_of.is_none() {
            all.push(index("at", (&self.repo, &self.branch, u64::MAX - self.at)));
        }
        all
    }
}

/// Which pull request ahead of it a removed entry does not go together with (MQ-4). It is tested
/// again with fewer of them, half as many each time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Search {
    pub entry: String,
    pub repo: String,
    pub branch: String,
    /// The checks that failed.
    pub checks: Vec<String>,
    /// Where the branch was before all of them.
    pub start: Oid,
    /// What it had behind it, in order, with where the branch was or would have been after each.
    pub ahead: Vec<(u64, Oid)>,
    /// With this many of them it passed. Nothing, if that is not known of any number.
    pub good: Option<usize>,
    /// With this many of them it failed.
    pub bad: usize,
    pub test: Option<String>,
}
impl Record for Search {
    const TABLE: &'static str = "queue_search";
    type Key = String;
    fn key(&self) -> String {
        self.entry.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// A run in which a test failed for a pull request. What failed has to pass each time the pull
/// request is queued after that (MQ-5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Failure {
    pub pull: u64,
    pub repo: String,
    pub workflow: String,
    pub run: String,
    /// Milliseconds since 1970.
    pub at: u64,
}
impl Record for Failure {
    const TABLE: &'static str = "queue_failure";
    type Key = (u64, String, String);
    fn key(&self) -> Self::Key {
        (self.pull, self.workflow.clone(), self.run.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// A test that failed for a pull request, with the case or seed if it gave one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Case {
    pub workflow: String,
    pub step: String,
    pub test: String,
    pub seed: Option<String>,
}
impl Case {
    /// Short, however long the name of the test is.
    pub fn key(&self) -> String {
        let all = serde_json::json!([self.workflow, self.step, self.test, self.seed]);
        kernel::log::sha256_hex(all.to_string().as_bytes())
    }
}
/// Someone accepted that a case which failed before can no longer be tried (EV-10, MQ-5). If the
/// same case fails again later, it has to pass again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LetGo {
    pub repo: String,
    pub pull: u64,
    pub case: Case,
    pub by: Author,
    pub reason: String,
    pub at: u64,
}
impl Record for LetGo {
    const TABLE: &'static str = "queue_let_go";
    type Key = (u64, String);
    fn key(&self) -> Self::Key {
        (self.pull, self.case.key())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// Someone allowed a pull request one more try with contents that failed too often. It is used up
/// when that try fails (MQ-5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Allowance {
    pub repo: String,
    pub branch: String,
    pub pull: u64,
    /// As in [`Queued`].
    pub own: String,
    pub by: Author,
    pub reason: String,
    pub at: u64,
}
impl Record for Allowance {
    const TABLE: &'static str = "queue_allowance";
    type Key = (String, String, u64, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.branch.clone(), self.pull, self.own.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

macro_rules! events {
    ($($name:ident $kind:literal $about:literal $($audited:ident)? { $($(#[$m:meta])* $f:ident: $t:ty),* $(,)? })+) => {
        $(
            #[derive(Serialize, JsonSchema)]
            pub struct $name { $($(#[$m])* pub $f: $t),* }
            impl EventType for $name {
                const KIND: &'static str = $kind;
                const ABOUT: &'static str = $about;
                $(const $audited: bool = true;)?
            }
        )+
        pub(crate) fn register_events(r: kernel::Registry) -> kernel::Registry {
            r$(.event::<$name>())+
        }
    };
}
events! {
    Added "queue.added" "A pull request, or a stack of them, was added to a merge queue." {
        repo: String,
        branch: String,
        entry: String,
        pulls: Vec<u64>,
        /// How many entries are in line now, with this one.
        in_line: u64,
        /// The last commit of the branch.
        tip: Option<Oid>,
    }
    Testing "queue.testing" "A combined version is ready for checks to run on: exactly what would be on the branch." {
        repo: String,
        branch: String,
        /// Has exactly those files.
        commit: Oid,
        tree: Oid,
        /// The commit before it on the branch.
        onto: Oid,
        test: String,
        pulls: Vec<u64>,
        /// The entries in it, in the order in which they would land.
        entries: Vec<String>,
        /// It only finds out who is responsible for a failure, and nothing lands because of it.
        asks: bool,
    }
    Tested "queue.tested" "All checks passed on a combined version, or one failed for good." {
        repo: String,
        branch: String,
        commit: Oid,
        test: String,
        passed: bool,
        /// The commit before it on the branch.
        onto: Oid,
        /// The entries in it, in the order in which they would land.
        entries: Vec<String>,
        /// Every check that was required.
        checks: Vec<String>,
    }
    Unreliable "queue.unreliable_check" "A check failed and then passed on exactly the same contents." { repo: String, branch: String, commit: Oid, check: String, run: String }
    Merged "queue.merged" "An entry of a merge queue reached its branch." { repo: String, branch: String, entry: String, pulls: Vec<u64>, commit: Oid, checks: Vec<String> }
    Removed "queue.removed" "An entry left a merge queue without merging." { repo: String, branch: String, entry: String, pulls: Vec<u64>, cause: Cause }
    Explained "queue.explained" "It was found out which other pull request an entry did not go together with." { repo: String, branch: String, entry: String, with: Vec<u64> }
    Moved "queue.moved" "An entry's priority changed, or it was put ahead of all others." AUDITED { repo: String, branch: String, entry: String, pulls: Vec<u64>, priority: Priority, urgent: bool }
    TryAllowed "queue.try_allowed" "Someone allowed one more try for a pull request that failed too often in a merge queue." AUDITED { repo: String, branch: String, pull: u64 }
    CasesLetGo "queue.cases_let_go" "Someone accepted that tests which failed before for a pull request can no longer be tried again." AUDITED { repo: String, pull: u64, count: u64 }
    Paused "queue.paused" "A merge queue was paused. It tests and merges nothing until someone resumes it, or until the time given." AUDITED { repo: String, branch: String, until: Option<u64> }
    Resumed "queue.resumed" "A paused merge queue goes on." AUDITED { repo: String, branch: String }
    Frozen "queue.frozen" "Merging through a queue was frozen for a time. Testing goes on." AUDITED { repo: String, branch: String, until: u64 }
    Thawed "queue.thawed" "A freeze was ended early." AUDITED { repo: String, branch: String }
    AgentsLet "queue.agents_let_pause" "Someone let agents pause a merge queue or freeze its merges again, before a day had passed since one did." AUDITED { repo: String, branch: String }
    Changed "queue.changed" "Someone changed how a merge queue works." AUDITED { repo: String, branch: String }
}
