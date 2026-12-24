use code::advice::AdviceText;
use kernel::record::index;
use kernel::{Author, EventType, Origin, Record, Registry, Scope};
use packages::advisory::Severity;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A vulnerability that someone reported in private.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SecurityReport")]
pub struct Report {
    pub id: String,
    /// The repository it is about, by identifier.
    pub repo: String,
    pub title: String,
    /// Markdown: what goes wrong, how to see it, and what someone could do with it.
    pub description: String,
    /// Reports count as written outside, whoever wrote them, until a person accepts them (ACC-14).
    pub origin: Origin,
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
    /// How bad it is, as far as anyone has said.
    pub severity: Option<Severity>,
    /// Members who were let in, apart from the reporter and those who manage the repository.
    pub people: Vec<String>,
    pub closed: Option<Closed>,
    /// The private copy of the repository in which it is fixed, by identifier.
    #[serde(default)]
    pub fix: Option<String>,
    /// Where the fix was merged. It is public from then on.
    #[serde(default)]
    pub fixed: Vec<Fixed>,
    /// What will be said in public.
    #[serde(default)]
    pub draft: Option<Draft>,
    /// The advisory that was published for it, by identifier.
    #[serde(default)]
    pub advisory: Option<String>,
    /// The name to thank in the advisory. The reporter decides, and nobody is named without it.
    pub credit: Option<String>,
}
/// Why nothing more happens with a report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SecurityReportClosed")]
pub struct Closed {
    pub by: Author,
    pub at: u64,
    pub reason: String,
}
/// What an advisory will say, once a person who manages the repository publishes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AdvisoryDraft")]
pub struct Draft {
    /// Goes up with every change, so that nobody publishes something else than they read.
    pub version: u64,
    #[serde(flatten)]
    pub text: AdviceText,
    pub by: Author,
    pub at: u64,
    /// Who agreed that exactly this is published in the moment in which the fix merges.
    pub agreed: Option<Author>,
}
/// A branch that has the fix.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SecurityReportFixed")]
pub struct Fixed {
    pub branch: String,
    pub commit: String,
    pub at: u64,
}
impl Report {
    /// Nothing more has to happen.
    pub fn is_done(&self) -> bool {
        self.closed.is_some() || !self.fixed.is_empty()
    }
    pub fn place(id: &str) -> Scope {
        Scope(format!("vulnerability:{id}"))
    }
    pub fn subject(&self) -> String {
        format!("vulnerability:{}", self.id)
    }
}
impl Record for Report {
    const TABLE: &'static str = "security_report";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Self::place(&self.id)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let (closed, newest) = (self.is_done(), u64::MAX - self.at);
        let mut all = vec![
            index("all", (closed, newest)),
            index("repo", (&self.repo, closed, newest)),
            index("by", (&self.repo, closed, &self.by.member)),
        ];
        all.extend(self.fix.as_ref().map(|f| index("fix", (f,))));
        all
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}

macro_rules! events {
    ($($name:ident $kind:literal $about:literal { $($f:ident: $t:ty),* })+) => {
        $(
            #[derive(Serialize, JsonSchema)]
            pub struct $name { $(pub $f: $t),* }
            impl EventType for $name {
                const KIND: &'static str = $kind;
                const ABOUT: &'static str = $about;
                const AUDITED: bool = true;
            }
        )+
        pub(crate) fn register_events(r: Registry) -> Registry {
            r$(.event::<$name>())+
        }
    };
}
events! {
    Reported "security.reported" "Someone reported a vulnerability in private." { report: String }
    ReportChanged "security.report_changed" "The text, the severity or the thanks of a private report changed." { report: String }
    PeopleChanged "security.people_changed" "Someone can see a private report now, or no longer." { report: String, member: String, let_in: bool }
    FixStarted "security.fix_started" "A private copy of the repository was made, in which a reported vulnerability is fixed." { report: String, repo: String }
    FixMerged "security.fix_merged" "The fix of a reported vulnerability was merged, so everyone who can read the repository sees it." { report: String, branch: String, commit: String }
    AdvisoryDrafted "security.advisory_drafted" "Someone wrote or changed what will be said in public about a vulnerability." { report: String }
    AdvisoryAgreed "security.advisory_agreed" "The advisory is published in the moment in which the fix merges, or no longer." { report: String, agreed: bool }
    ReportPublished "security.report_published" "The advisory for a private report was published." { report: String, advisory: String }
    AdvisoryPublished "security.advisory_published" "A repository published an advisory about a vulnerability, or corrected one." { repo: String, advisory: String }
    AdvisoryWithdrawn "security.advisory_withdrawn" "A repository took an advisory back." { repo: String, advisory: String }
    ReportClosed "security.report_closed" "A private report was closed without a fix." { report: String }
    ReportReopened "security.report_reopened" "A closed private report was opened again." { report: String }
}
