//! What someone can do with a private report.

use crate::model::*;
use crate::people::{place_of, settle};
use code::Repo;
use kernel::op::RefusalCode;
use kernel::tx::Page;
use kernel::*;
use packages::advisory::Severity;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $flag:ident)*) => {
        pub struct $name;
        impl kernel::Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            $(const $flag: bool = true;)*
            type In = $in;
            type Out = $out;
        }
    };
}
pub(crate) use operation;
pub(crate) fn register(r: Registry) -> Registry {
    crate::advisories::register(r)
        .query::<List>()
        .query::<Get>()
        .command::<Send>()
        .command::<Edit>()
        .command::<Thank>()
        .command::<LetSomeoneIn>()
        .command::<StartFix>()
        .command::<Close>()
        .command::<Reopen>()
}

/// How many open reports someone outside the organization can have in one repository.
const FROM_OUTSIDE: usize = 10;
const LONGEST: usize = 50_000;

/// A report, and what you can do with it.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SecurityReportView")]
pub struct ReportView {
    #[serde(flatten)]
    pub report: Report,
    /// The name of the repository.
    pub repo_name: String,
    /// The name of the private copy in which it is fixed, if you can see that.
    pub fix_name: Option<String>,
    /// You can start the fix, or work on it.
    pub can_fix: bool,
    /// You manage the repository, so you decide what happens with this.
    pub can_manage: bool,
    /// You wrote it, so you decide whether you are thanked.
    pub yours: bool,
}
pub(crate) fn show(v: &View, report: Report) -> Result<ReportView, Fault> {
    let repo = v.as_system("its name, for someone who can see the report", |v| v.get::<Repo>(&report.repo))?;
    let fix = report.fix.as_ref().map(|f| v.get::<Repo>(f)).transpose()?.flatten();
    Ok(ReportView {
        fix_name: fix.map(|r| r.name),
        can_fix: v.level(&report.scope())? >= Level::Write,
        repo_name: repo.map(|r| r.name).unwrap_or_default(),
        can_manage: v.level(&report.scope())? == Level::Manage,
        yours: report.by.member == v.actor().member,
        report,
    })
}
pub(crate) fn find(v: &View, id: &str) -> Result<Report, Fault> {
    v.get::<Report>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such report"))
}
/// The report, for someone who manages its repository.
fn managed(tx: &Tx, id: &str) -> Result<Report, Fault> {
    let r = find(tx, id)?;
    tx.require(&r.scope(), Level::Manage)?;
    Ok(r)
}
fn checked(title: &str, description: &str) -> Result<(), Fault> {
    if title.trim().is_empty() || title.chars().count() > 200 {
        return Err(Fault::invalid("Give it a title of at most 200 characters."));
    }
    if description.trim().is_empty() || description.len() > LONGEST {
        return Err(Fault::invalid("Say what goes wrong and how to see it, in at most 50,000 bytes."));
    }
    Ok(())
}
pub(crate) fn save(tx: &mut Tx, r: &Report) -> Result<(), Fault> {
    tx.as_system("checked by the caller", |tx| tx.put(r))
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SecurityReportIn")]
pub struct SendIn {
    /// The repository, by name or identifier.
    pub repo: String,
    /// What is wrong, in a few words.
    pub title: String,
    /// Markdown: what goes wrong, how to see it, and what someone could do with it.
    pub description: String,
    #[serde(default)]
    pub severity: Option<Severity>,
}
operation!(Send: SendIn => ReportView, "security.report", "Report a vulnerability", "Tells those who manage a repository about a vulnerability in private. Only you, they, and those they let in can see it. Answers come in the discussion of the report. Do not open a ticket for it, because others could read that.");
impl Command for Send {
    fn run(tx: &mut Tx, i: SendIn) -> Result<ReportView, Fault> {
        let repo = code::ops::find(tx, &i.repo)?;
        tx.allow(Action::Comment, &repo.scope())?;
        checked(&i.title, &i.description)?;
        let me = tx.actor().member.clone();
        let who = tx.as_system("their own record", |tx| tx.get::<Member>(&me))?;
        if who.is_none_or(|m| m.role == Role::Outsider) {
            let own = tx.as_system("only how many are their own", |tx| {
                tx.by::<Report>("by", &(&repo.id, false, &me), None, FROM_OUTSIDE)
            })?;
            if own.items.len() >= FROM_OUTSIDE {
                return Err(Fault::conflict(
                    "You have 10 open reports here. Wait for an answer to one of them, or add this to one in its discussion.",
                ));
            }
        }
        let id = tx.new_id();
        let place = Report::place(&id);
        let (title, description) = (i.title.trim().to_owned(), i.description);
        let r = tx.from_outside(|tx| {
            let origin = tx.origin(&place, &[&title, &description], None)?;
            let (by, at) = (tx.actor().author(), tx.now());
            let r = Report {
                id,
                repo: repo.id.clone(),
                title,
                description,
                origin,
                by,
                at,
                severity: i.severity,
                people: vec![],
                closed: None,
                fix: None,
                fixed: vec![],
                draft: None,
                advisory: None,
                credit: None,
            };
            tx.as_system("whoever can read a repository can report something in it", |tx| {
                tx.put_new_place(&place_of(&r))?;
                tx.put(&r)
            })?;
            Ok(r)
        })?;
        settle(tx, &r)?;
        tx.emit(&place, &r.subject(), &Reported { report: r.id.clone() })?;
        show(tx, r)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SecurityReportsIn")]
pub struct ListIn {
    /// Only those about one repository, by name or identifier.
    #[serde(default)]
    pub repo: Option<String>,
    /// Those that are closed, and not those that are open.
    #[serde(default)]
    pub closed: bool,
    #[serde(default)]
    pub after: Option<String>,
}
operation!(List: ListIn => Page<ReportView>, "security.reports", "Private reports", "The private reports of vulnerabilities that you can see, newest first.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<ReportView>, Fault> {
        let page = match &i.repo {
            Some(repo) => {
                let repo = code::ops::find(v, repo)?;
                v.by::<Report>("repo", &(&repo.id, i.closed), i.after.as_deref(), 50)?
            }
            None => v.by::<Report>("all", &(i.closed,), i.after.as_deref(), 50)?,
        };
        let items = page.items.into_iter().map(|r| show(v, r)).collect::<Result<_, _>>()?;
        Ok(Page { items, next: page.next })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WhichSecurityReport")]
pub struct Which {
    pub report: String,
}
operation!(Get: Which => ReportView, "security.get", "Private report", "One private report of a vulnerability. What was said about it is in chat.read, with vulnerability: and its identifier.");
impl Query for Get {
    fn run(v: &View, i: Which) -> Result<ReportView, Fault> {
        let r = find(v, &i.report)?;
        show(v, r)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "EditSecurityReportIn")]
pub struct EditIn {
    pub report: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub severity: Option<Severity>,
}
operation!(Edit: EditIn => ReportView, "security.edit_report", "Edit private report", "Changes the title, the text or the severity of a private report. Whoever wrote it can do this, and those who manage the repository.");
impl Command for Edit {
    fn run(tx: &mut Tx, i: EditIn) -> Result<ReportView, Fault> {
        let mut r = find(tx, &i.report)?;
        tx.allow(Action::Comment, &r.scope())?;
        if r.by.member != tx.actor().member {
            tx.require(&r.scope(), Level::Manage)?;
        }
        r.title = i.title.map_or(r.title, |t| t.trim().to_owned());
        r.description = i.description.unwrap_or(r.description);
        r.severity = i.severity.or(r.severity);
        checked(&r.title, &r.description)?;
        let old = r.origin.clone();
        r.origin = tx.origin(&r.scope(), &[&r.title, &r.description], Some(&old))?;
        save(tx, &r)?;
        tx.emit(&r.scope(), &r.subject(), &ReportChanged { report: r.id.clone() })?;
        show(tx, r)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ThankIn")]
pub struct ThankIn {
    pub report: String,
    /// As it should stand in the advisory. Nobody is named if you leave it out.
    #[serde(default)]
    pub name: Option<String>,
}
operation!(Thank: ThankIn => ReportView, "security.set_credit", "Choose how you are thanked", "Says which name the advisory thanks for a report, or that it names nobody. Only whoever wrote the report decides that.");
impl Command for Thank {
    fn run(tx: &mut Tx, i: ThankIn) -> Result<ReportView, Fault> {
        let mut r = find(tx, &i.report)?;
        tx.allow(Action::Comment, &r.scope())?;
        if r.by.member != tx.actor().member {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Only whoever wrote the report says how they are thanked. Ask them in its discussion.",
            ));
        }
        r.credit = i.name.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty());
        if r.credit.as_ref().is_some_and(|n| n.chars().count() > 100) {
            return Err(Fault::invalid("A name has at most 100 characters."));
        }
        save(tx, &r)?;
        crate::advisories::credit(tx, &r)?;
        tx.emit(&r.scope(), &r.subject(), &ReportChanged { report: r.id.clone() })?;
        show(tx, r)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "LetIntoSecurityReportIn")]
pub struct LetInIn {
    pub report: String,
    pub member: String,
    /// Takes the access away instead.
    #[serde(default)]
    pub remove: bool,
}
operation!(LetSomeoneIn: LetInIn => ReportView, "security.let_in", "Let someone in", "Lets a member see a private report and work on its fix, or takes that away. Those who manage the repository see it anyway.");
impl Command for LetSomeoneIn {
    fn run(tx: &mut Tx, i: LetInIn) -> Result<ReportView, Fault> {
        let mut r = managed(tx, &i.report)?;
        tx.allow(Action::ChangeAccess, &r.scope())?;
        if i.remove {
            if !r.people.contains(&i.member) {
                return Err(Fault::conflict(
                    "They were not let in. Whoever wrote the report, and those who manage the repository, always see it.",
                ));
            }
            r.people.retain(|m| *m != i.member);
        } else {
            let who = tx.get::<Member>(&i.member)?.filter(|m| m.active);
            who.ok_or_else(|| Fault::not_found("such member"))?;
            if r.people.contains(&i.member) {
                return show(tx, r);
            }
            r.people.push(i.member.clone());
        }
        save(tx, &r)?;
        settle(tx, &r)?;
        let e = PeopleChanged { report: r.id.clone(), member: i.member, let_in: !i.remove };
        tx.emit(&r.scope(), &r.subject(), &e)?;
        show(tx, r)
    }
}

operation!(StartFix: Which => ReportView, "security.start_fix", "Start the fix", "Makes a private copy of the repository to fix a vulnerability in. Only those who see the report see it, with its branches, pull requests and checks. The rules of the repository hold there too. What merges in the copy merges in the repository at the same moment, and everyone who can read that can read the fix from then on.");
impl Command for StartFix {
    fn run(tx: &mut Tx, i: Which) -> Result<ReportView, Fault> {
        let mut r = find(tx, &i.report)?;
        tx.require(&r.scope(), Level::Write)?;
        if r.is_done() {
            return Err(Fault::conflict("This report is closed or fixed. If there is more to fix, report that."));
        }
        let (of, before) = tx.as_system("whoever is let into a report can work on its fix", |tx| {
            let before = r.fix.as_ref().map(|f| tx.get::<Repo>(f)).transpose()?.flatten();
            Ok((tx.get::<Repo>(&r.repo)?, before))
        })?;
        if let Some(b) = before {
            return Err(Fault::conflict(match b.state {
                code::model::RepoState::Deleted => {
                    "The private copy for this fix was deleted. Someone who manages the repository can restore it."
                }
                _ => "The fix has its private copy already. Open a pull request there.",
            }));
        }
        let of = of.filter(|o| o.state == code::model::RepoState::Active).ok_or_else(|| {
            Fault::conflict("Nothing can be merged in this repository now, so there is nowhere to put a fix.")
        })?;
        let copy = code::fix::begin(tx, &of)?;
        r.fix = Some(copy.id.clone());
        save(tx, &r)?;
        settle(tx, &r)?;
        tx.emit(&r.scope(), &r.subject(), &FixStarted { report: r.id.clone(), repo: copy.id })?;
        show(tx, r)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CloseSecurityReportIn")]
pub struct CloseIn {
    pub report: String,
    /// Why nothing has to be fixed. Whoever wrote the report reads it.
    pub reason: String,
}
operation!(Close: CloseIn => ReportView, "security.close_report", "Close private report", "Says that a private report needs no fix, with the reason. It stays private, and can be opened again.");
impl Command for Close {
    fn run(tx: &mut Tx, i: CloseIn) -> Result<ReportView, Fault> {
        let mut r = managed(tx, &i.report)?;
        if r.closed.is_some() {
            return Err(Fault::conflict("This report is closed already."));
        }
        if !r.fixed.is_empty() {
            return Err(Fault::conflict("The fix is merged, so there is nothing left to close."));
        }
        let reason = i.reason.trim().to_owned();
        if reason.is_empty() || reason.chars().count() > 2000 {
            return Err(Fault::invalid("Say why nothing has to be fixed, in at most 2,000 characters."));
        }
        r.closed = Some(Closed { by: tx.actor().author(), at: tx.now(), reason });
        save(tx, &r)?;
        tx.emit(&r.scope(), &r.subject(), &ReportClosed { report: r.id.clone() })?;
        show(tx, r)
    }
}
operation!(Reopen: Which => ReportView, "security.reopen_report", "Open report again", "Opens a private report that was closed.");
impl Command for Reopen {
    fn run(tx: &mut Tx, i: Which) -> Result<ReportView, Fault> {
        let mut r = managed(tx, &i.report)?;
        if r.closed.take().is_none() {
            return Err(Fault::conflict("This report is open."));
        }
        save(tx, &r)?;
        tx.emit(&r.scope(), &r.subject(), &ReportReopened { report: r.id.clone() })?;
        show(tx, r)
    }
}
