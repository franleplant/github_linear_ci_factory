//! What chat is told about the rest of the product. An area whose objects people talk about adds
//! its kind here.

use ::evidence::glance::{self, Glance};
use ::pulls::model::Review;
use ::pulls::{Pull, State};
use access::model::MemberAdded;
use approvals::Approval;
use chat::model::{Decision, Outcome};
use chat::questions::{Question, QuestionKind, QuestionState};
use chat::{Card, CardAction, Objects, Serves, Tone};
use code::advice::Advice;
use kernel::{Command, Fault, Level, Member, MemberKind, Record, Role, Scope, Tx, View};
use security::Report;
use serde_json::json;
use tickets::cycles::Cycle;
use tickets::documents;
use tickets::documents::Doc;
use tickets::flow::Flow;
use tickets::model::{Await, Category, OutsideKind, Ticket};
use tickets::ops::{Create, CreateIn, Fields, is_short_id};
use tickets::projects::{Health, Initiative, Project, ProjectState};
use tickets::proposals::{Proposal, ProposalState};
use tickets::templates::Template;
use workflows::model::{Run, RunState, run_subject};

pub struct Product;

fn run_card(v: &View, id: &str) -> Result<Option<Card>, Fault> {
    let Some(r) = v.get::<Run>(&id.to_owned())? else { return Ok(None) };
    let tone = match r.state {
        RunState::Queued | RunState::Waiting | RunState::Paused => Tone::Waiting,
        RunState::Running | RunState::Cancelling => Tone::Active,
        RunState::Succeeded if r.partly => Tone::Active,
        RunState::Succeeded => Tone::Done,
        RunState::Failed | RunState::Cancelled => Tone::Off,
    };
    Ok(Some(Card {
        object: run_subject(&r.id),
        kind: "Run".into(),
        title: r.name,
        state: if r.partly && r.state == RunState::Succeeded {
            "Partly done"
        } else {
            crate::bridges::state_name(r.state)
        }
        .into(),
        tone,
        path: format!("/at/run:{}", r.id),
        actions: Vec::new(),
    }))
}

fn proposal_card(v: &View, id: &str) -> Result<Option<Card>, Fault> {
    let Some(p) = v.get::<Proposal>(&id.to_owned())? else { return Ok(None) };
    let (state, tone) = match p.state {
        ProposalState::Asked => ("Asked for", Tone::Waiting),
        ProposalState::Written => ("Ready to read", Tone::Active),
        ProposalState::Created => ("Created", Tone::Done),
        ProposalState::Dropped => ("Dropped", Tone::Off),
    };
    Ok(Some(Card {
        object: format!("proposal:{id}"),
        kind: "Proposal".into(),
        title: chat::text::excerpt(&p.goal, 140),
        state: state.into(),
        tone,
        path: format!("/tickets/proposal/{id}"),
        actions: Vec::new(),
    }))
}
fn template_card(v: &View, id: &str) -> Result<Option<Card>, Fault> {
    let Some(t) = v.get::<Template>(&id.to_owned())? else { return Ok(None) };
    Ok(Some(Card {
        object: format!("template:{id}"),
        kind: "Template".into(),
        title: t.name,
        state: "Ready to use".into(),
        tone: Tone::Off,
        path: format!("/tickets/template/{id}"),
        actions: Vec::new(),
    }))
}

/// The ticket a question was asked for: it names it, or it is about a change or a run for one.
fn ticket_of(v: &View, d: &Decision) -> Result<Option<Ticket>, Fault> {
    let mut about = d.about.clone();
    about.extend(d.run.iter().map(|r| format!("run:{r}")));
    // Helpers are asked by a run, which was asked by another one, and so on.
    let mut at = 0;
    while let Some(o) = about.get(at).filter(|_| at < 20).cloned() {
        at += 1;
        match o.split_once(':') {
            Some(("ticket", id)) => {
                if let Some(t) = v.get::<Ticket>(&id.to_owned())? {
                    return Ok(Some(t));
                }
            }
            Some(("pull", id)) => {
                about.extend(pull(v, id)?.into_iter().flat_map(|p| p.closes).map(|t| format!("ticket:{t}")));
            }
            Some(("run", id)) => {
                let Some(r) = v.get::<Run>(&id.to_owned())? else { continue };
                about.extend(r.cause.event["subject"].as_str().map(str::to_owned));
                about.push(r.about);
                about.extend(r.cause.run.map(|r| format!("run:{r}")));
            }
            _ => {}
        }
    }
    Ok(None)
}
pub fn serves(v: &View, d: &Decision) -> Result<Serves, Fault> {
    let ticket = ticket_of(v, d)?;
    let project = match ticket.as_ref().and_then(|t| t.project.clone()) {
        Some(p) => v.get::<Project>(&p)?,
        None => None,
    };
    let initiative = match project.as_ref().and_then(|p| p.initiative.clone()) {
        Some(i) => v.get::<Initiative>(&i)?,
        None => None,
    };
    let said = |goal: &String| Some(goal.trim().to_owned()).filter(|g| !g.is_empty());
    // The nearest one that says what it is for.
    let own = project.map(|p| (format!("project:{}", p.id), said(&p.goal), p.name));
    let above = initiative.map(|i| (format!("initiative:{}", i.id), said(&i.goal), i.name));
    let (within, goal) = match (own, above) {
        (Some((id, Some(goal), _)), _) | (Some((_, None, _)), Some((id, Some(goal), _))) => (Some(id), Some(goal)),
        (Some((id, None, name)), _) => (Some(id), Some(name)),
        (None, _) => (None, None),
    };
    let mut waits = Vec::new();
    if d.state == Outcome::Open {
        let kind = OutsideKind::Decision.name();
        for a in v.by::<Await>("on", &(kind, &d.id), None, 20)?.items {
            waits.push(format!("ticket:{}", a.ticket));
        }
        waits.extend(d.run.iter().map(|r| format!("run:{r}")));
    }
    let goal = goal.map(|g| ::chat::text::excerpt(&g, 300));
    Ok(Serves { ticket: ticket.map(|t| format!("ticket:{}", t.id)), within, goal, waits })
}

/// An object with nothing to do to it from here.
fn plain(object: String, kind: &str, title: String, (state, tone): (&str, Tone), path: String) -> Option<Card> {
    Some(Card { object, kind: kind.into(), title, state: state.into(), tone, path, actions: Vec::new() })
}
fn document_card(v: &View, id: &str) -> Result<Option<Card>, Fault> {
    let Some(d) = v.get::<Doc>(&id.to_owned())? else { return Ok(None) };
    let state = if d.archived_at.is_some() { ("Put away", Tone::Off) } else { ("", Tone::Off) };
    Ok(plain(format!("document:{id}"), "Document", d.title, state, format!("/docs/d/{id}")))
}
fn project_card(v: &View, id: &str) -> Result<Option<Card>, Fault> {
    let Some(p) = v.get::<Project>(&id.to_owned())? else { return Ok(None) };
    // How it goes says more than that it goes.
    let state = match (p.state, p.health) {
        (ProjectState::Planned, _) => ("Planned", Tone::Off),
        (ProjectState::Active, Some(Health::AtRisk)) => ("At risk", Tone::Waiting),
        (ProjectState::Active, Some(Health::OffTrack)) => ("Off track", Tone::Waiting),
        (ProjectState::Active, Some(Health::OnTrack)) => ("On track", Tone::Active),
        (ProjectState::Active, None) => ("Active", Tone::Active),
        (ProjectState::Paused, _) => ("Paused", Tone::Off),
        (ProjectState::Done, _) => ("Done", Tone::Done),
        (ProjectState::Cancelled, _) => ("Cancelled", Tone::Off),
    };
    Ok(plain(format!("project:{id}"), "Project", p.name, state, format!("/plans/p/{id}")))
}
fn initiative_card(v: &View, id: &str) -> Result<Option<Card>, Fault> {
    let Some(i) = v.get::<Initiative>(&id.to_owned())? else { return Ok(None) };
    let state = if i.over { ("Over", Tone::Done) } else { ("Active", Tone::Active) };
    Ok(plain(format!("initiative:{id}"), "Goal", i.name, state, format!("/plans/i/{id}")))
}
fn cycle_card(v: &View, id: &str) -> Result<Option<Card>, Fault> {
    let Some(c) = v.get::<Cycle>(&id.to_owned())? else { return Ok(None) };
    let state = if c.ended.is_some() { ("Over", Tone::Done) } else { ("", Tone::Off) };
    let title = format!("Cycle {}, {} to {}", c.number, c.start, c.end);
    Ok(plain(format!("cycle:{id}"), "Cycle", title, state, format!("/plans/c/{id}")))
}
fn approval_card(v: &View, id: &str) -> Result<Option<Card>, Fault> {
    let Some(a) = v.get::<Approval>(&id.to_owned())? else { return Ok(None) };
    let state = match a.state {
        approvals::State::Waiting => ("Waits for a person", Tone::Waiting),
        approvals::State::Approved => ("Approved", Tone::Active),
        approvals::State::Refused => ("Refused", Tone::Off),
        approvals::State::Used => ("Approved and done", Tone::Done),
        approvals::State::Lapsed => ("Lapsed", Tone::Off),
    };
    let title = v.registry().ops.get(a.operation.as_str()).map_or(a.operation.clone(), |o| o.title.into());
    Ok(plain(a.subject(), "Approval", title, state, format!("/agents/approval/{id}")))
}
fn question_card(v: &View, id: &str) -> Result<Option<Card>, Fault> {
    let Some(q) = v.get::<Question>(&id.to_owned())? else { return Ok(None) };
    let state = match (q.state(), q.kind) {
        (QuestionState::Closed, _) => ("Closed", Tone::Off),
        (QuestionState::Answered, _) => ("Answered", Tone::Done),
        (QuestionState::Open, QuestionKind::Question) => ("Waits for an answer", Tone::Waiting),
        (QuestionState::Open, QuestionKind::Discussion) => ("Open", Tone::Active),
    };
    let kind = if q.kind == QuestionKind::Question { "Question" } else { "Discussion" };
    Ok(plain(q.subject(), kind, q.title, state, format!("/code/~question/{id}")))
}
fn report_card(v: &View, id: &str) -> Result<Option<Card>, Fault> {
    let Some(r) = v.get::<Report>(&id.to_owned())? else { return Ok(None) };
    let state = match (&r.closed, r.fixed.is_empty()) {
        (Some(_), _) => ("Closed", Tone::Off),
        (None, false) => ("Fixed", Tone::Done),
        (None, true) => ("Open", Tone::Waiting),
    };
    Ok(plain(r.subject(), "Private report", r.title, state, format!("/code/~reports/{id}")))
}
fn advisory_card(v: &View, id: &str) -> Result<Option<Card>, Fault> {
    let Some(a) = v.get::<Advice>(&id.to_owned())? else { return Ok(None) };
    let state = if a.withdrawn.is_some() { ("Withdrawn", Tone::Off) } else { ("Published", Tone::Done) };
    Ok(plain(a.subject(), "Advisory", a.text.title, state, format!("/code/~advisories/{id}")))
}
/// The page of each kind that has one, and the kind.
const PAGES: [(&str, &str); 7] = [
    ("/docs/d/", "document"),
    ("/plans/p/", "project"),
    ("/plans/i/", "initiative"),
    ("/plans/c/", "cycle"),
    ("/code/~question/", "topic"),
    ("/code/~reports/", "vulnerability"),
    ("/code/~advisories/", "advisory"),
];

/// Pull requests count up from 1.
fn is_number(s: &str) -> bool {
    (1..=7).contains(&s.len()) && !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit())
}
pub(crate) fn pull(v: &View, id: &str) -> Result<Option<Pull>, Fault> {
    if is_number(id) { v.get::<Pull>(&id.parse().unwrap_or_default()) } else { Ok(None) }
}
/// Whether to offer this reader to approve it from elsewhere: they may, none of the work is theirs,
/// and they have not yet. What came from outside is approved only on its own page, because there
/// approving also accepts it, and whoever does that has to see what it is.
fn can_approve(v: &View, p: &Pull) -> Result<bool, Fault> {
    let me = &v.actor().member;
    if p.state != State::Open
        || p.content.untrusted.is_some()
        || p.is_author(me)
        || p.contributors.iter().any(|c| c.member == *me)
    {
        return Ok(false);
    }
    let mine = |r: &Review| r.by.member == *me && r.head == p.head && r.set_aside.is_none();
    Ok(v.level(&p.scope())? >= Level::Write && !v.list::<Review>(&(p.id,), None, usize::MAX)?.items.iter().any(mine))
}
fn pull_card(v: &View, p: Pull) -> Result<Card, Fault> {
    let (state, tone) = match p.state {
        State::Draft => ("Draft", Tone::Off),
        State::Open if p.needs_work => ("Needs work", Tone::Waiting),
        State::Open => ("In review", Tone::Active),
        State::Queued => ("In the merge queue", Tone::Active),
        State::Merged => ("Merged", Tone::Done),
        State::Closed => ("Closed", Tone::Off),
    };
    let mut actions = Vec::new();
    if can_approve(v, &p)? {
        // Exactly the version that the card was about. If there is a newer one, it says nothing about that.
        actions.push(CardAction {
            op: "pulls.approve".into(),
            label: "Approve".into(),
            input: json!({ "pull": p.id, "head": p.head }),
        });
    }
    Ok(Card {
        object: p.subject(),
        kind: "Pull request".into(),
        title: p.title,
        state: state.into(),
        tone,
        path: format!("/pulls/{}", p.id),
        actions,
    })
}

/// What evidence or a claim says. The web app plays it below its card.
fn evidence_card(object: &str, kind: &str, page: &str, g: Glance) -> Card {
    Card {
        object: object.into(),
        kind: kind.into(),
        title: chat::text::excerpt(&g.title, 140),
        state: g.state.into(),
        tone: match g.good {
            Some(true) => Tone::Done,
            Some(false) => Tone::Failed,
            None => Tone::Waiting,
        },
        path: format!("/evidence/{page}"),
        actions: vec![],
    }
}

impl Objects for Product {
    fn hears(v: &View, conversation: &str, place: &Scope) -> Result<Vec<chat::hears::Hears>, Fault> {
        crate::bridges::who_hears(v, conversation, place)
    }
    fn built_on(v: &View, d: &Decision) -> Result<Vec<chat::decisions::BuiltOn>, Fault> {
        crate::built_on::of(v, d)
    }
    fn send_back(tx: &mut Tx, new: &Decision, all: Vec<chat::decisions::BuiltOn>) -> Result<(), Fault> {
        crate::built_on::send_back(tx, new, all)
    }
    fn whom(v: &View, agent: &str, about: &[String], means: bool) -> Result<(Vec<String>, Vec<String>), Fault> {
        crate::bridges::whom(v, agent, about, means)
    }
    fn first_run(v: &View, run: &str) -> Result<String, Fault> {
        let mut first = run.to_owned();
        // Runs lead to others only so many times (WF-13), so this ends.
        while let Some(before) = v.get::<Run>(&first)?.and_then(|r| r.cause.run) {
            first = before;
        }
        Ok(first)
    }
    fn workflow(v: &View, run: &str) -> Result<Option<String>, Fault> {
        Ok(v.get::<Run>(&run.to_owned())?.map(|r| r.workflow))
    }
    const MAY_STAND: &'static [&'static str] = &[
        "tickets.cancel",
        "tickets.create",
        "tickets.update",
        "tickets.move",
        "tickets.set_status",
        "tickets.link",
        "tickets.unlink",
        "tickets.reopen",
        "tickets.release",
        "tickets.put_off",
        "tickets.finish",
        "documents.create",
        "documents.edit",
        "documents.archive",
        "documents.restore",
        "projects.edit",
        "projects.post_update",
        "initiatives.edit",
        "pulls.create",
        "pulls.edit",
        "pulls.close",
        "pulls.reopen",
        "pulls.ready",
        "pulls.unready",
        "pulls.comment",
        "pulls.ask_review",
        "pulls.revert",
        "pulls.resolve_thread",
        "queue.add",
        "queue.remove",
        "runs.rerun",
        "runs.cancel",
        "runs.pause",
        "workflows.start",
        "tests.assign",
        "chat.post",
        "chat.create_channel",
        "chat.archive_channel",
    ];
    const KINDS: &'static [&'static str] = &[
        "ticket",
        "run",
        "proposal",
        "template",
        "pull",
        "evidence",
        "claim",
        "document",
        "project",
        "initiative",
        "cycle",
        "approval",
        "topic",
        "vulnerability",
        "advisory",
    ];

    fn place(v: &View, object: &str) -> Result<Option<Scope>, Fault> {
        match object.split_once(':') {
            Some(("ticket", id)) => Ok(v.get::<Ticket>(&id.to_owned())?.map(|t| t.scope())),
            Some(("proposal", id)) => Ok(v.get::<Proposal>(&id.to_owned())?.map(|p| p.scope())),
            Some(("template", id)) => Ok(v.get::<Template>(&id.to_owned())?.map(|t| t.scope())),
            Some(("run", id)) => Ok(v.get::<Run>(&id.to_owned())?.map(|r| r.place)),
            Some(("pull", id)) => Ok(pull(v, id)?.map(|p| p.scope())),
            Some(("document", id)) => Ok(v.get::<Doc>(&id.to_owned())?.map(|d| d.scope())),
            Some(("project", id)) => Ok(v.get::<Project>(&id.to_owned())?.map(|p| p.scope())),
            Some(("initiative", id)) => Ok(v.get::<Initiative>(&id.to_owned())?.map(|i| i.scope())),
            Some(("cycle", id)) => Ok(v.get::<Cycle>(&id.to_owned())?.map(|c| c.scope())),
            Some(("approval", id)) => Ok(v.get::<Approval>(&id.to_owned())?.map(|a| a.place)),
            Some(("topic", id)) => Ok(v.get::<Question>(&id.to_owned())?.map(|q| q.scope())),
            Some(("vulnerability", id)) => Ok(v.get::<Report>(&id.to_owned())?.map(|r| r.scope())),
            Some(("advisory", id)) => Ok(v.get::<Advice>(&id.to_owned())?.map(|a| a.scope())),
            Some(("evidence", id)) => Ok(glance::result(v, id)?.map(|g| g.scope)),
            Some(("claim", id)) => Ok(glance::claim(v, id)?.map(|g| g.scope)),
            _ => Ok(None),
        }
    }

    fn serves(v: &View, d: &Decision) -> Result<Serves, Fault> {
        serves(v, d)
    }

    fn card(v: &View, object: &str) -> Result<Option<Card>, Fault> {
        let id = match object.split_once(':') {
            Some(("ticket", id)) => id,
            Some(("run", id)) => return run_card(v, id),
            Some(("proposal", id)) => return proposal_card(v, id),
            Some(("template", id)) => return template_card(v, id),
            Some(("pull", id)) => return pull(v, id)?.map(|p| pull_card(v, p)).transpose(),
            Some(("document", id)) => return document_card(v, id),
            Some(("project", id)) => return project_card(v, id),
            Some(("initiative", id)) => return initiative_card(v, id),
            Some(("cycle", id)) => return cycle_card(v, id),
            Some(("approval", id)) => return approval_card(v, id),
            Some(("topic", id)) => return question_card(v, id),
            Some(("vulnerability", id)) => return report_card(v, id),
            Some(("advisory", id)) => return advisory_card(v, id),
            Some(("evidence", id)) => {
                let g = glance::result(v, id)?;
                return Ok(g.map(|g| evidence_card(object, "Evidence", &format!("e/{id}"), g)));
            }
            Some(("claim", id)) => {
                let g = glance::claim(v, id)?;
                return Ok(g.map(|g| evidence_card(object, "Claim", &format!("c/{id}"), g)));
            }
            _ => return Ok(None),
        };
        let Some(t) = v.get::<Ticket>(&id.to_owned())?.map(|t| t.at(v.now())) else { return Ok(None) };
        let tone = match t.category {
            Category::InProgress | Category::InReview => Tone::Active,
            Category::Done => Tone::Done,
            _ => Tone::Off,
        };
        // The team's own name for it.
        let state = Flow::of(v, &t.team)?.status(&t.status).map_or(t.status.clone(), |s| s.name.clone());
        let mut actions = Vec::new();
        if t.is_ready(v.now()) && v.level(&t.scope())? >= Level::Write {
            actions.push(CardAction {
                op: "tickets.claim".into(),
                label: "Claim".into(),
                input: json!({ "ticket": t.id }),
            });
        }
        Ok(Some(Card {
            object: t.subject(),
            kind: "Ticket".into(),
            title: t.title,
            state,
            tone,
            path: format!("/tickets/t/{}", t.id),
            actions,
        }))
    }

    fn repository(v: &View, which: &str) -> Result<Scope, Fault> {
        Ok(code::ops::find(v, which)?.scope())
    }

    fn welcome(tx: &mut Tx, account: &str, name: &str) -> Result<Member, Fault> {
        let before = tx.by::<Member>("account", &(account,), None, 1)?.items.into_iter().next();
        let m = match before {
            Some(m) if m.active && m.role != Role::Outsider => return Ok(m),
            Some(m) => Member { role: Role::Guest, active: true, name: name.into(), ..m },
            None => {
                let m = Member::new(tx.new_id(), name.into(), MemberKind::Person, Role::Guest);
                Member { account: Some(account.into()), ..m }
            }
        };
        tx.put(&m)?;
        access::teams::forget(tx, &Scope::org(), &m.id)?;
        tx.emit(&Scope::org(), &format!("member:{}", m.id), &MemberAdded { member: m.id.clone() })?;
        Ok(m)
    }

    fn part(tx: &mut Tx, guest: Member) -> Result<(), Fault> {
        access::members::remove(tx, guest, Some("What was shared with them ended.".into())).map(|_| ())
    }

    fn written(word: &str) -> Option<String> {
        if let Some(id) = word.strip_prefix('#').filter(|id| is_short_id(id)) {
            return Some(format!("ticket:{id}"));
        }
        if let Some(n) = word.strip_prefix('#').filter(|n| is_number(n)) {
            return Some(format!("pull:{n}"));
        }
        // An address, with or without the host: /acme/at/ticket:k3f9, or the page of a ticket.
        let path = word.split(['?', '#']).next().unwrap_or_default();
        if let Some((_, name)) = path.split_once("/at/") {
            let known = name.split_once(':').is_some_and(|(kind, _)| Self::KINDS.contains(&kind));
            return (known && chat::text::is_object(name)).then(|| name.to_owned());
        }
        let page = PAGES.iter().find_map(|(at, kind)| Some(format!("{kind}:{}", path.split_once(at)?.1)));
        if let Some(object) = page {
            return chat::text::is_object(&object).then_some(object);
        }
        if let Some((_, rest)) = path.split_once("/pulls/") {
            let n = rest.split('/').next().filter(|n| is_number(n))?;
            return Some(format!("pull:{n}"));
        }
        let (_, id) = path.split_once("/tickets/t/")?;
        is_short_id(id).then(|| format!("ticket:{id}"))
    }

    fn make_ticket(tx: &mut Tx, team: &str, title: &str, description: &str) -> Result<String, Fault> {
        let input = CreateIn {
            team: team.into(),
            title: title.into(),
            set: Fields { description: Some(description.into()), ..Fields::default() },
            backlog: false,
            blocked_by: vec![],
            parent: None,
            found_while: None,
            unrelated: false,
            temporary_hours: None,
        };
        Ok(Create::run(tx, input)?.subject())
    }

    fn make_document(tx: &mut Tx, team: &str, title: &str, text: &str) -> Result<String, Fault> {
        let input =
            documents::CreateIn { title: title.into(), team: Some(team.into()), project: None, text: text.into() };
        Ok(documents::Create::run(tx, input)?.subject())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A standing answer never approves, accepts, gives access or spends what a person has to agree to.
    #[test]
    fn standing_answers_are_only_for_everyday_work() {
        let r = crate::registry();
        for name in Product::MAY_STAND {
            let op = r.ops.get(name).unwrap_or_else(|| panic!("there is no {name}"));
            assert!(!op.is_query() && !op.destructive && !op.needs_person && !op.personal, "{name}");
        }
    }

    #[test]
    fn addresses_and_short_names_are_recognised() {
        for word in ["#k3f9x", "/acme/at/ticket:k3f9x", "https://plumb.example/tickets/t/k3f9x?tab=log"] {
            assert_eq!(Product::written(word), Some("ticket:k3f9x".into()), "{word}");
        }
        assert_eq!(Product::written("https://plumb.example/docs/d/k3f9x"), Some("document:k3f9x".into()));
        assert_eq!(Product::written("/plans/c/core-12"), Some("cycle:core-12".into()));
        for word in ["#12", "/acme/at/pull:12", "https://plumb.example/acme/pulls/12/code?since=2"] {
            assert_eq!(Product::written(word), Some("pull:12".into()), "{word}");
        }
        let film = "https://plumb.example/acme/at/evidence:fq364nv1ag1b.0#play:refund@12.5";
        assert_eq!(Product::written(film), Some("evidence:fq364nv1ag1b.0".into()));
        for word in [
            "#general",
            "#012",
            "#12345678",
            "/acme/pulls/new",
            "/acme/at/other:k3f9x",
            "/tickets/t/",
            "/docs/d/",
            "k3f9x",
        ] {
            assert_eq!(Product::written(word), None, "{word}");
        }
    }
}
