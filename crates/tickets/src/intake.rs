//! Tickets from people outside the organization, through a public form or email (PLAN-15).
//!
//! Nobody has to join. Whoever sends something gets a secret link, which shows how it stands and
//! what the team answered. Only a hash of the secret is kept. What they write is untrusted.

use crate::customers::SaidIn;
use crate::flow::Flow;
use crate::model::*;
use crate::operation;
use crate::ops::{self, Changed, CreateIn, Fields};
use kernel::access::Place;
use kernel::log::sha256_hex;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

/// The effect that sends an update by email. A worker of the server carries it out.
pub const MAIL: &str = "tickets.mail";
const HOUR: u64 = 3_600_000;

/// Where a ticket from outside came from, and who may follow it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Submission {
    pub ticket: String,
    pub team: String,
    /// SHA-256 of the secret in the submitter's link.
    pub hash: String,
    pub email: Option<String>,
    pub at: u64,
}
impl Record for Submission {
    const TABLE: &'static str = "ticket_submission";
    type Key = String;
    fn key(&self) -> String {
        self.ticket.clone()
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("hash", (&self.hash,)), index("team", (&self.team, self.at))]
    }
}
/// Something said between the team and whoever submitted a ticket.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Exchange {
    pub ticket: String,
    pub team: String,
    pub seq: u64,
    pub at: u64,
    /// The member who wrote it for the team. Absent if the submitter did.
    pub by: Option<Author>,
    pub text: String,
    pub origin: Origin,
}
impl Record for Exchange {
    const TABLE: &'static str = "ticket_exchange";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.ticket.clone(), self.seq)
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
crate::events! {
    Submitted "ticket.submitted" "Someone outside the organization sent a ticket." { ticket: String }
    SubmitterWrote "ticket.submitter_wrote" "Whoever submitted a ticket added something." { ticket: String }
    SubmitterTold "ticket.submitter_told" "The team told whoever submitted a ticket something." { ticket: String }
}

/// What a team's public form says.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Form {
    pub team: String,
    pub name: String,
    pub introduction: String,
}
operation!(ShowForm: FormIn => Form, "intake.form", "Public form", "What a team's public form says. Anyone can read it, without signing in.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FormIn {
    pub team: String,
}
fn open_form(v: &View, team: &str) -> Result<Form, Fault> {
    v.as_system("a form that is open is there for everyone", |v| {
        let introduction = Flow::of(v, team)?.intake.filter(|i| i.form).map(|i| i.introduction);
        let place = v.get::<Place>(&Scope::team(team).0)?;
        match (introduction, place) {
            (Some(introduction), Some(p)) => Ok(Form { team: team.into(), name: p.name, introduction }),
            // The same answer whether there is a team or not.
            _ => Err(Fault::not_found("open form")),
        }
    })
}
impl Query for ShowForm {
    fn run(v: &View, i: FormIn) -> Result<Form, Fault> {
        open_form(v, &i.team)
    }
}

/// Whether this may be an email address.
pub(crate) fn is_address(e: &str) -> bool {
    let (user, host) = e.split_once('@').unwrap_or_default();
    e.len() <= 254 && !user.is_empty() && host.contains('.') && !e.contains(char::is_whitespace)
}
/// Files it in triage, as something from outside, whoever sent it.
fn file(
    tx: &mut Tx,
    team: &str,
    title: &str,
    text: String,
    hash: String,
    from: (Option<String>, SaidIn),
) -> Result<(), Fault> {
    const PER_HOUR: usize = 100;
    if text.len() > 50_000 {
        return Err(Fault::invalid("This is too long. Shorten it to 50,000 bytes."));
    }
    let (email, said_in) = from;
    let email = email.map(|e| e.trim().to_lowercase()).filter(|e| !e.is_empty());
    if email.as_ref().is_some_and(|e| !is_address(e)) {
        return Err(Fault::invalid("This does not look like an email address. Correct it or leave it out."));
    }
    if let Some(e) = &email
        && tx.block(&format!("email:{e}"), &Scope::team(team))?.is_some()
    {
        return Err(Fault::refuse(
            kernel::op::RefusalCode::Forbidden,
            "This team does not take messages from this address.",
        ));
    }
    let since = tx.now().saturating_sub(HOUR);
    let lately = tx.by_from::<Submission>("team", &(team,), &(team, since), PER_HOUR)?.items.len();
    if lately >= PER_HOUR {
        return Err(Fault::conflict("This team got very many messages in the past hour. Send yours again later."));
    }
    if tx.by::<Submission>("hash", &(&hash,), None, 1)?.items.pop().is_some() {
        return Err(Fault::conflict("This was sent already."));
    }
    let i = CreateIn {
        team: team.into(),
        title: title.chars().filter(|c| !c.is_control()).collect(),
        set: Fields { description: Some(text), ..Fields::default() },
        backlog: false,
        blocked_by: vec![],
        parent: None,
        found_while: None,
        unrelated: true,
        temporary_hours: None,
    };
    let mut t = tx.from_outside(|tx| ops::create(tx, i, false))?;
    // Nobody here wrote it, also when a mail server brought it in.
    t.created_by = Author { member: String::new(), client: None, run: None };
    tx.put(&t)?;
    tx.put(&Submission { ticket: t.id.clone(), team: t.team.clone(), hash, email: email.clone(), at: tx.now() })?;
    tx.emit(&t.scope(), &t.subject(), &Submitted { ticket: t.id.clone() })?;
    email.map_or(Ok(()), |e| crate::customers::wrote(tx, &t, &e, said_in))
}

operation!(Submit: SubmitIn => Changed, "intake.submit", "Send to team", "Sends something to a team through its public form, without signing in. It lands in triage. Keep the code to see later how it stands.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SubmitIn {
    pub team: String,
    pub title: String,
    #[serde(default)]
    pub text: String,
    /// Where to send updates, if you want them by email. Only the team sees it.
    #[serde(default)]
    pub email: Option<String>,
    /// SHA-256, in hexadecimal, of a random code that you keep.
    pub code_hash: String,
}
fn is_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
impl Command for Submit {
    fn run(tx: &mut Tx, i: SubmitIn) -> Result<Changed, Fault> {
        open_form(tx, &i.team)?;
        if !is_hash(&i.code_hash) {
            return Err(Fault::invalid("code_hash is the SHA-256 of your code, in lower case hexadecimal."));
        }
        tx.as_system("anyone may use an open form", |tx| {
            file(tx, &i.team, &i.title, i.text, i.code_hash, (i.email, SaidIn::Form))
        })?;
        Ok(Changed {})
    }
}

operation!(Receive: ReceiveIn => Changed, "intake.receive_mail", "Receive email", "Takes in one email for a team, for whoever runs the mail server. A new one becomes a ticket in triage. An answer to an update is added to its ticket.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReceiveIn {
    /// The address it was sent to, which is the one in the team's settings.
    pub to: String,
    /// Whom it is from, as checked by the mail server.
    pub from: String,
    pub subject: String,
    pub text: String,
    pub team: String,
}
impl Command for Receive {
    fn run(tx: &mut Tx, i: ReceiveIn) -> Result<Changed, Fault> {
        tx.require(&Scope::team(&i.team), Level::Write)?;
        let wanted = Flow::of(tx, &i.team)?.intake.and_then(|x| x.email);
        if wanted.is_none_or(|w| !w.eq_ignore_ascii_case(i.to.trim())) {
            return Err(Fault::conflict(format!(
                "This team does not take email at {}. Set the address in its settings.",
                i.to
            )));
        }
        let from = i.from.trim().to_lowercase();
        // Updates carry the ticket in their subject, such as "Re: Printing fails [k3f9x]".
        let known = i.subject.rsplit_once('[').and_then(|(_, rest)| rest.split_once(']')).map(|(id, _)| id.to_owned());
        if let Some(s) = known.map(|id| tx.get::<Submission>(&id)).transpose()?.flatten()
            && s.email.as_ref() == Some(&from)
        {
            return said(tx, &s, None, i.text);
        }
        // Nobody has a link to it, so no code opens it.
        let hash = sha256_hex(format!("mail/{}", tx.new_id()).as_bytes());
        file(tx, &i.team, &i.subject, i.text, hash, (Some(from), SaidIn::Email))?;
        Ok(Changed {})
    }
}

/// What a submitter is told about where their ticket is. Nothing about how the team works.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Progress {
    /// Nobody has decided on it yet.
    Received,
    /// It will be done, and nobody has begun.
    Planned,
    Started,
    Done,
    /// It will not be done, or was asked for before.
    Closed,
}
pub fn progress_of(c: Category) -> Progress {
    match c {
        Category::Triage => Progress::Received,
        Category::Backlog | Category::NotStarted => Progress::Planned,
        Category::InProgress | Category::InReview => Progress::Started,
        Category::Done => Progress::Done,
        Category::Cancelled | Category::Duplicate => Progress::Closed,
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Told {
    pub at: u64,
    /// The team wrote it. Otherwise it is your own.
    pub from_team: bool,
    pub text: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Follow {
    pub team: String,
    pub title: String,
    pub sent_at: u64,
    pub progress: Progress,
    pub said: Vec<Told>,
}
operation!(Status: CodeIn => Follow, "intake.status", "Where it stands", "How something you sent through a public form stands, and what the team said about it. Needs only the code from when you sent it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CodeIn {
    pub code: String,
}
fn by_code(v: &View, code: &str) -> Result<(Submission, Ticket), Fault> {
    let hash = sha256_hex(code.as_bytes());
    let found = v.by::<Submission>("hash", &(&hash,), None, 1)?.items.pop();
    let t = found.as_ref().map(|s| v.get::<Ticket>(&s.ticket)).transpose()?.flatten();
    found.zip(t).ok_or_else(|| Fault::not_found("message with this code"))
}
impl Query for Status {
    fn run(v: &View, i: CodeIn) -> Result<Follow, Fault> {
        v.as_system("whoever has the code sent it", |v| {
            let (s, t) = by_code(v, &i.code)?;
            let team = v.get::<Place>(&t.scope().0)?.map_or_else(|| t.team.clone(), |p| p.name);
            let said = v.list::<Exchange>(&(&s.ticket,), None, 200)?.items;
            let said = said.into_iter().map(|x| Told { at: x.at, from_team: x.by.is_some(), text: x.text }).collect();
            Ok(Follow { team, title: t.title, sent_at: s.at, progress: progress_of(t.category), said })
        })
    }
}
/// Adds to what was said, and passes it on.
fn said(tx: &mut Tx, s: &Submission, by: Option<Author>, text: String) -> Result<Changed, Fault> {
    if text.trim().is_empty() || text.len() > 20_000 {
        return Err(Fault::invalid("Write something, in at most 20,000 bytes."));
    }
    let scope = Scope::team(&s.team);
    if tx.list::<Exchange>(&(&s.ticket,), None, 200)?.items.len() >= 200 {
        return Err(Fault::conflict("There is no room for more messages here. Send a new one."));
    }
    let origin = |tx: &mut Tx| tx.origin(&scope, &[&text], None);
    let origin = if by.is_some() { origin(tx)? } else { tx.from_outside(origin)? };
    let from_team = by.is_some();
    let (ticket, team) = (s.ticket.clone(), s.team.clone());
    tx.put(&Exchange { ticket: ticket.clone(), team, seq: tx.seq(), at: tx.now(), by, text, origin })?;
    let subject = format!("ticket:{ticket}");
    if from_team {
        tx.emit(&scope, &subject, &SubmitterTold { ticket })?;
        mail(tx, s, "said")?;
    } else {
        tx.emit(&scope, &subject, &SubmitterWrote { ticket })?;
    }
    Ok(Changed {})
}
/// Asks for an email about it. It carries only what to look up, and no text (EVT-5).
fn mail(tx: &mut Tx, s: &Submission, about: &str) -> Result<(), Fault> {
    if s.email.is_some() {
        let now = tx.now();
        tx.effect(MAIL, &Scope::team(&s.team), json!({ "ticket": s.ticket, "about": about, "seq": tx.seq() }), now)?;
    }
    Ok(())
}
/// What an email to whoever sent a ticket says.
#[derive(Debug, PartialEq)]
pub struct Update {
    pub to: String,
    pub team: String,
    pub title: String,
    pub progress: Progress,
    /// What the team wrote, if the email is about that.
    pub said: Option<String>,
}
/// Looks up what a waiting email is about. None if there is nothing to send any more.
pub fn update(v: &View, asked: &serde_json::Value) -> Result<Option<Update>, Fault> {
    let ticket = asked["ticket"].as_str().unwrap_or_default().to_owned();
    v.as_system("it goes to whoever sent the ticket", |v| {
        let (Some(s), Some(t)) = (v.get::<Submission>(&ticket)?, v.get::<Ticket>(&ticket)?) else { return Ok(None) };
        let Some(to) = s.email else { return Ok(None) };
        let said = if asked["about"] == "said" {
            let seq = asked["seq"].as_u64().unwrap_or_default();
            let Some(x) = v.get::<Exchange>(&(ticket, seq))? else { return Ok(None) };
            Some(x.text)
        } else {
            None
        };
        let team = v.get::<Place>(&t.scope().0)?.map_or_else(|| t.team.clone(), |p| p.name);
        Ok(Some(Update { to, team, title: t.title, progress: progress_of(t.category), said }))
    })
}

operation!(Add: AddIn => Changed, "intake.add", "Add to message", "Adds something to what you sent through a public form. Needs only the code from when you sent it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AddIn {
    pub code: String,
    pub text: String,
}
impl Command for Add {
    fn run(tx: &mut Tx, i: AddIn) -> Result<Changed, Fault> {
        tx.as_system("whoever has the code sent it", |tx| {
            let (s, _) = by_code(tx, &i.code)?;
            said(tx, &s, None, i.text)
        })
    }
}
operation!(Tell: TellIn => Changed, "intake.tell", "Tell submitter", "Writes to whoever sent a ticket from outside. They see it with their link, and get it by email if they left an address.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TellIn {
    pub ticket: String,
    pub text: String,
}
impl Command for Tell {
    fn run(tx: &mut Tx, i: TellIn) -> Result<Changed, Fault> {
        let t = crate::life::mine(tx, &i.ticket)?;
        let Some(s) = tx.get::<Submission>(&t.id)? else {
            return Err(Fault::conflict("Nobody outside the organization sent this ticket."));
        };
        let actor = tx.actor().clone();
        crate::targets::answered(tx, &t, &actor)?;
        said(tx, &s, Some(actor.author()), i.text)
    }
}
/// The ticket moved. Whoever sent it is told where that matters to them.
pub fn moved(tx: &mut Tx, t: &Ticket, from: Category) -> Result<(), Fault> {
    if !t.created_by.member.is_empty() || progress_of(from) == progress_of(t.category) {
        return Ok(());
    }
    if let Some(s) = tx.get::<Submission>(&t.id)? {
        mail(tx, &s, "moved")?;
    }
    Ok(())
}
/// What the page of a ticket shows about whoever sent it.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FromOutside {
    pub at: u64,
    pub email: Option<String>,
    pub said: Vec<Exchange>,
}
pub fn of(v: &View, ticket: &str) -> Result<Option<FromOutside>, Fault> {
    let Some(s) = v.get::<Submission>(&ticket.to_owned())? else { return Ok(None) };
    let said = v.list::<Exchange>(&(ticket,), None, 200)?.items;
    Ok(Some(FromOutside { at: s.at, email: s.email, said }))
}
