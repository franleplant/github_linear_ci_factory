//! A public place for questions about a repository (CHAT-18). A question is a title and a
//! conversation, `topic:ID`, whose first message says what is asked. So replies, reactions,
//! edits and what is kept from outsiders work as everywhere else, and what someone wrote there is
//! as little trusted as they are.

use crate::messages::{self, New, became, post};
use crate::model::*;
use crate::objects::Objects;
use crate::reading::{Writer, author, line, operation};
use crate::spot::{self, me, save};
use kernel::access::Place;
use kernel::moderation::Hidden;
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use rules::access::Visibility;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::marker::PhantomData;

/// Whether a repository takes questions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct QuestionPlace {
    pub repo: Scope,
    pub open: bool,
    /// What to know before asking, in Markdown.
    pub about: String,
}
impl Record for QuestionPlace {
    const TABLE: &'static str = "question_place";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.repo.0.clone()
    }
    fn scope(&self) -> Scope {
        self.repo.clone()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum QuestionKind {
    /// It can have an answer.
    #[default]
    Question,
    /// To talk about something, without one answer.
    Discussion,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum QuestionState {
    Open,
    Answered,
    Closed,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct QuestionAnswer {
    pub message: String,
    pub marked_by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct QuestionClosed {
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
    pub reason: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Question {
    pub id: String,
    pub repo: Scope,
    pub kind: QuestionKind,
    pub title: String,
    /// Whether the title comes from someone who is not trusted here (ACC-14).
    pub origin: Origin,
    /// The message that says what is asked.
    pub message: String,
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
    pub answer: Option<QuestionAnswer>,
    pub closed: Option<QuestionClosed>,
    /// The tickets that were made from it.
    pub tickets: Vec<String>,
    /// Someone who manages the repository hid what it says (ADM-13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden: Option<Hidden>,
}
impl Question {
    pub fn subject(&self) -> String {
        format!("topic:{}", self.id)
    }
    pub fn state(&self) -> QuestionState {
        match (&self.closed, &self.answer) {
            (Some(_), _) => QuestionState::Closed,
            (None, Some(_)) => QuestionState::Answered,
            (None, None) => QuestionState::Open,
        }
    }
}
impl Record for Question {
    const TABLE: &'static str = "topic";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.repo.clone()
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
    fn veiled(&self) -> Option<(String, Self)> {
        self.hidden.as_ref()?;
        Some((self.by.member.clone(), Question { title: "Hidden question".into(), ..self.clone() }))
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![
            index("repo", (&self.repo.0, newest(self.at))),
            index("state", (&self.repo.0, self.state() as u64, newest(self.at))),
        ]
    }
}

/// Whether people can ask there now. What is no longer public takes no more questions.
fn is_open(v: &View, repo: &Scope) -> Result<bool, Fault> {
    let public = v.get::<Place>(&repo.0)?.is_some_and(|p| p.visibility == Visibility::Public);
    Ok(public && v.get::<QuestionPlace>(&repo.0)?.is_some_and(|p| p.open))
}
fn question(v: &View, id: &str) -> Result<Question, Fault> {
    v.get::<Question>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such question"))
}
/// The question, for whoever asked it or can write to the repository.
fn to_change(tx: &Tx, id: &str) -> Result<Question, Fault> {
    let my = me(tx)?;
    let q = question(tx, id)?;
    if q.by.member == my {
        tx.allow(Action::Comment, &q.repo)?;
    } else {
        tx.require(&q.repo, Level::Write)?;
    }
    tx.may_speak(tx.actor(), &q.repo, &[&q.subject()])?;
    Ok(q)
}
fn titled(text: &str) -> Result<String, Fault> {
    let t = text.trim();
    if t.is_empty() || t.chars().count() > 200 || t.contains('\n') {
        return Err(Fault::invalid("A title is one line of 1 to 200 characters. Say the rest in the text."));
    }
    Ok(t.to_owned())
}
fn changed(tx: &mut Tx, q: &Question) -> Result<(), Fault> {
    save(tx, q)?;
    tx.emit(&q.repo, &q.subject(), &QuestionChanged { question: q.id.clone(), repo: q.repo.0.clone() })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichQuestionPlace {
    /// The name or identifier of a repository.
    pub repo: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct QuestionPlaceOut {
    /// Whether people can ask now.
    pub open: bool,
    /// Only a public repository can take questions.
    pub is_public: bool,
    /// Markdown.
    pub about: String,
    pub can_manage: bool,
}
operation!(GetPlace: WhichQuestionPlace => QuestionPlaceOut, "questions.place", "Where questions are asked", "Whether a repository takes questions from anyone who is signed in, and what to know before asking.");
impl<O: Objects> Query for GetPlace<O> {
    fn run(v: &View, i: WhichQuestionPlace) -> Result<QuestionPlaceOut, Fault> {
        let repo = O::repository(v, &i.repo)?;
        place_out(v, &repo)
    }
}
fn place_out(v: &View, repo: &Scope) -> Result<QuestionPlaceOut, Fault> {
    Ok(QuestionPlaceOut {
        open: is_open(v, repo)?,
        is_public: v.get::<Place>(&repo.0)?.is_some_and(|p| p.visibility == Visibility::Public),
        about: v.get::<QuestionPlace>(&repo.0)?.map(|p| p.about).unwrap_or_default(),
        can_manage: v.level(repo)? >= Level::Manage,
    })
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetQuestionPlace {
    /// The name or identifier of a public repository.
    pub repo: String,
    pub open: bool,
    /// What to know before asking, in Markdown. As it is, if left out.
    #[serde(default)]
    pub about: Option<String>,
}
operation!(SetPlace: SetQuestionPlace => QuestionPlaceOut, "questions.set_place", "Take questions", "Lets anyone who is signed in ask questions about a public repository, or ends that. Questions that are there stay readable.");
impl<O: Objects> Command for SetPlace<O> {
    fn run(tx: &mut Tx, i: SetQuestionPlace) -> Result<QuestionPlaceOut, Fault> {
        me(tx)?;
        let repo = O::repository(tx, &i.repo)?;
        tx.require(&repo, Level::Manage)?;
        let before = tx.get::<QuestionPlace>(&repo.0)?;
        let about = i.about.or(before.map(|b| b.about)).unwrap_or_default();
        if about.chars().count() > 5000 {
            return Err(Fault::invalid("Say what to know before asking in up to 5,000 characters."));
        }
        if i.open && !place_out(tx, &repo)?.is_public {
            return Err(Fault::conflict(
                "Only a public repository can take questions from everyone. In this one, its members can talk in a channel.",
            ));
        }
        tx.put(&QuestionPlace { repo: repo.clone(), open: i.open, about })?;
        tx.emit(&repo, &repo.0, &QuestionPlaceChanged { repo: repo.0.clone(), open: i.open })?;
        place_out(tx, &repo)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AskQuestion {
    /// The name or identifier of a repository that takes questions.
    pub repo: String,
    /// The question in one line.
    pub title: String,
    /// What you tried, what happened and what you expected, in Markdown.
    pub text: String,
    #[serde(default)]
    pub kind: QuestionKind,
}
operation!(Ask: AskQuestion => Question, "questions.ask", "Ask a question", "Asks a question about a public repository, or starts a discussion there. Everyone can read it, also without signing in.");
impl<O: Objects> Command for Ask<O> {
    fn run(tx: &mut Tx, i: AskQuestion) -> Result<Question, Fault> {
        me(tx)?;
        let repo = O::repository(tx, &i.repo)?;
        tx.allow(Action::Comment, &repo)?;
        if !is_open(tx, &repo)? {
            return Err(Fault::conflict(
                "This repository takes no questions. Someone who manages it can turn them on, if it is public.",
            ));
        }
        let title = titled(&i.title)?;
        let mut q = Question {
            id: tx.new_id(),
            kind: i.kind,
            origin: tx.origin(&repo, &[&title], None)?,
            title,
            message: String::new(),
            by: tx.actor().author(),
            at: tx.now(),
            answer: None,
            closed: None,
            tickets: vec![],
            hidden: None,
            repo,
        };
        // Its conversation is there only once it is.
        save(tx, &q)?;
        let who = tx.actor().clone();
        q.message = post::<O>(tx, &who, &q.subject(), New { text: i.text, ..New::default() })?.message.id;
        save(tx, &q)?;
        tx.emit(&q.repo, &q.subject(), &QuestionAsked { question: q.id.clone(), repo: q.repo.0.clone() })?;
        Ok(q)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichQuestion {
    pub question: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct QuestionLine {
    #[serde(flatten)]
    pub question: Question,
    pub state: QuestionState,
    pub asked_by: Writer,
    pub replies: u64,
    /// When something was last said, in milliseconds since 1970.
    pub last_at: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct QuestionPage {
    #[serde(flatten)]
    pub line: QuestionLine,
    pub repo_name: String,
    /// What is asked, in Markdown.
    pub text: String,
    /// What the answer says, and who wrote it.
    pub answer_text: Option<String>,
    pub answered_by: Option<Writer>,
    /// Whether you can mark an answer, rename it and close it.
    pub can_change: bool,
    /// Whether you asked it.
    pub is_yours: bool,
}
fn as_line(v: &View, q: Question) -> Result<QuestionLine, Fault> {
    let l = line(v, &q.subject())?;
    Ok(QuestionLine {
        state: q.state(),
        asked_by: author(v, &q.by.member)?,
        replies: l.as_ref().map_or(0, |l| l.count.saturating_sub(1)),
        last_at: l.map_or(q.at, |l| l.last_at),
        question: q,
    })
}
operation!(Get: WhichQuestion => QuestionPage, "questions.get", "Question", "One question: what is asked, the answer if one is marked, and what was made from it. Its conversation is topic: and its identifier.");
impl<O: Objects> Query for Get<O> {
    fn run(v: &View, i: WhichQuestion) -> Result<QuestionPage, Fault> {
        let q = question(v, &i.question)?;
        let said = |id: &String| spot::message_by_id(v, id);
        let answer = q.answer.as_ref().map(|a| said(&a.message)).transpose()?.flatten();
        let my = &v.actor().member;
        let is_yours = !my.is_empty() && q.by.member == *my;
        let goes_on = is_yours || v.level(&q.repo)? >= Level::Write;
        let held = match v.may_speak(v.actor(), &q.repo, &[&q.subject()]) {
            Err(Fault::Refused(_)) => true,
            Ok(()) => false,
            Err(other) => return Err(other),
        };
        Ok(QuestionPage {
            repo_name: v.get::<Place>(&q.repo.0)?.map(|p| p.name).unwrap_or_default(),
            text: said(&q.message)?.map(|m| m.text).unwrap_or_default(),
            answered_by: answer.as_ref().map(|m| author(v, &m.by)).transpose()?,
            answer_text: answer.map(|m| m.text),
            can_change: goes_on && !held,
            is_yours,
            line: as_line(v, q)?,
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct QuestionsIn {
    /// The name or identifier of a repository.
    pub repo: String,
    /// Only those that are open, answered or closed.
    #[serde(default)]
    pub state: Option<QuestionState>,
    /// Only those with all these words in the title.
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub after: Option<String>,
}
operation!(Questions: QuestionsIn => Page<QuestionLine>, "questions.list", "Questions", "The questions and discussions about a repository, newest first. Look here before you ask.");
impl<O: Objects> Query for Questions<O> {
    fn run(v: &View, i: QuestionsIn) -> Result<Page<QuestionLine>, Fault> {
        const ENOUGH: usize = 30;
        let repo = O::repository(v, &i.repo)?;
        let wanted = crate::text::words(i.text.as_deref().unwrap_or_default());
        let (mut items, mut after) = (Vec::new(), i.after);
        // A page that has nothing that fits is no reason to stop.
        loop {
            let page = match i.state {
                Some(s) => v.by::<Question>("state", &(&repo.0, s as u64), after.as_deref(), 50)?,
                None => v.by::<Question>("repo", &(&repo.0,), after.as_deref(), 50)?,
            };
            for q in page.items {
                if wanted.is_subset(&crate::text::words(&q.title)) {
                    items.push(as_line(v, q)?);
                }
            }
            after = page.next;
            if after.is_none() || items.len() >= ENOUGH {
                return Ok(Page { items, next: after });
            }
        }
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RenameQuestion {
    pub question: String,
    pub title: String,
}
operation!(Rename: RenameQuestion => Question, "questions.rename", "Rename question", "Changes the title of a question, so that others find it. Whoever asked can, and everyone who can write to the repository. To change what it says, edit its first message.");
impl<O: Objects> Command for Rename<O> {
    fn run(tx: &mut Tx, i: RenameQuestion) -> Result<Question, Fault> {
        let mut q = to_change(tx, &i.question)?;
        q.title = titled(&i.title)?;
        q.origin = tx.origin(&q.repo, &[&q.title], Some(&q.origin))?;
        changed(tx, &q)?;
        Ok(q)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MarkAnswer {
    pub question: String,
    /// A reply to the question. Left out, it has no answer any more.
    #[serde(default)]
    pub message: Option<String>,
}
operation!(Mark: MarkAnswer => Question, "questions.mark_answer", "Mark as the answer", "Says which reply answers a question, or that none does. Whoever asked can, and everyone who can write to the repository.");
impl<O: Objects> Command for Mark<O> {
    fn run(tx: &mut Tx, i: MarkAnswer) -> Result<Question, Fault> {
        let mut q = to_change(tx, &i.question)?;
        if q.kind == QuestionKind::Discussion {
            return Err(Fault::conflict("This is a discussion, which has no answer. Close it when it is over."));
        }
        if q.closed.is_some() {
            return Err(Fault::conflict("This question is closed. Open it again first."));
        }
        q.answer = match i.message {
            None => None,
            Some(id) => {
                let m = spot::message(tx, &id)?;
                if m.conversation != q.subject() || m.id == q.message || m.deleted_by.is_some() {
                    return Err(Fault::invalid("The answer is one of the replies to this question."));
                }
                Some(QuestionAnswer { message: m.id, marked_by: tx.actor().author(), at: tx.now() })
            }
        };
        save(tx, &q)?;
        let message = q.answer.as_ref().map(|a| a.message.clone());
        tx.emit(&q.repo, &q.subject(), &QuestionAnswered { question: q.id.clone(), repo: q.repo.0.clone(), message })?;
        Ok(q)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CloseQuestion {
    pub question: String,
    /// Why, for whoever asked and whoever finds it later.
    pub reason: String,
}
operation!(Close: CloseQuestion => Question, "questions.close", "Close question", "Closes a question that is not one, was asked before, or no longer matters. It stays readable. Whoever asked can, and everyone who can write to the repository.");
impl<O: Objects> Command for Close<O> {
    fn run(tx: &mut Tx, i: CloseQuestion) -> Result<Question, Fault> {
        let mut q = to_change(tx, &i.question)?;
        let reason = i.reason.trim().to_owned();
        if reason.is_empty() || reason.chars().count() > 500 {
            return Err(Fault::invalid("Say why in 1 to 500 characters, such as where it was asked before."));
        }
        if q.closed.is_none() {
            q.closed = Some(QuestionClosed { by: tx.actor().author(), at: tx.now(), reason });
            changed(tx, &q)?;
        }
        Ok(q)
    }
}
operation!(Reopen: WhichQuestion => Question, "questions.reopen", "Open question again", "Opens a closed question again. Its answer is as it was.");
impl<O: Objects> Command for Reopen<O> {
    fn run(tx: &mut Tx, i: WhichQuestion) -> Result<Question, Fault> {
        let mut q = to_change(tx, &i.question)?;
        // Whoever closed a question of someone else decides whether that was right.
        if q.closed.as_ref().is_some_and(|c| c.by.member != tx.actor().member) {
            tx.require(&q.repo, Level::Write)?;
        }
        if q.closed.take().is_some() {
            changed(tx, &q)?;
        }
        Ok(q)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TicketFromQuestion {
    pub question: String,
    pub team: String,
    /// The title of the question, if left out.
    #[serde(default)]
    pub title: Option<String>,
}
operation!(ToTicket: TicketFromQuestion => Question, "questions.make_ticket", "Make a ticket of a question", "Creates a ticket in a team from what is asked and from the answer, if there is one. Each links to the other. Whoever asked can, and everyone who can write to the repository, if they can create tickets in that team. What someone from outside wrote stays marked as untrusted.");
impl<O: Objects> Command for ToTicket<O> {
    fn run(tx: &mut Tx, i: TicketFromQuestion) -> Result<Question, Fault> {
        let mut q = to_change(tx, &i.question)?;
        let team = Scope::team(&i.team);
        let mut first = spot::message(tx, &q.message)?;
        let mut said = vec![first.clone()];
        said.extend(q.answer.as_ref().map(|a| spot::message(tx, &a.message)).transpose()?);
        let (mut text, mut trusted) = messages::copied(tx, &said, &team)?;
        // The title may be the words of someone else than the text.
        trusted &= i.title.is_some() || tx.is_trusted(&q.repo, &q.origin)?;
        text.push_str(&format!("From topic:{}", q.id));
        let title = i.title.as_deref().map(titled).transpose()?.unwrap_or_else(|| q.title.clone());
        let create = |tx: &mut Tx| O::make_ticket(tx, &i.team, &title, &text);
        let object = if trusted { create(tx)? } else { tx.from_outside(create)? };
        if first.deleted_by.is_none() {
            became(tx, &mut first, object.clone())?;
        }
        q.tickets.push(object);
        changed(tx, &q)?;
        Ok(q)
    }
}

/// Hides what a question says, or shows it again. It was decided that they may.
pub fn hide(tx: &mut Tx, id: &str, h: Option<Hidden>) -> Result<Option<String>, Fault> {
    let Some(mut q) = tx.get::<Question>(&id.to_owned())? else { return Ok(None) };
    q.hidden = h;
    let first = q.message.clone();
    changed(tx, &q)?;
    Ok(Some(first))
}

/// An answer that was deleted answers nothing.
pub(crate) fn on_message(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.kind != "message.deleted" {
        return Ok(());
    }
    let Some(m) = e.data.get("message").and_then(|m| m.as_str()) else { return Ok(()) };
    let Some(id) = e.data.get("conversation").and_then(|c| c.as_str()).and_then(|c| c.strip_prefix("topic:")) else {
        return Ok(());
    };
    let Some(mut q) = tx.get::<Question>(&id.to_owned())? else { return Ok(()) };
    if q.answer.as_ref().is_some_and(|a| a.message == m) {
        q.answer = None;
        changed(tx, &q)?;
    }
    Ok(())
}
