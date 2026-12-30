//! What there is to find. An area that has something to find adds its kind here: when it changes,
//! and what is written in it. See `find::Sources`.

use ::chat::model::{Decision, Message, Outcome};
use ::chat::questions::{Question, QuestionState};
use ::chat::{spot, text};
use ::code::advice::Advice;
use ::code::model::{Repo, RepoState};
use ::code::releases::Release;
use ::evidence::model::{Claim, Match};
use ::find::{Asked, Sources, Stands, Thing, Wrote};
use ::import::model::Import;
use ::outgoing::Address;
use ::pulls::model::Review;
use ::pulls::{Pull, State};
use ::queue::model::Line;
use ::security::Report;
use kernel::tx::Happened;
use kernel::*;
use tickets::customers::Customer;
use tickets::cycles::Cycle;
use tickets::dashboards::Dashboard;
use tickets::direction::Direction;
use tickets::documents::Doc;
use tickets::memory::Fact;
use tickets::model::{Category, Note, Ticket};
use tickets::projects::{Initiative, Project, ProjectState};
use tickets::proposals::Proposal;
use tickets::recurring::Recurring;
use tickets::templates::Template;
use tickets::views::SavedView;
use workflows::deploy::Deployment;
use workflows::model::{DeploymentState, Run, RunState, Status, Workflow};

const KINDS: &[&str] = &[
    "ticket",
    "pull",
    "message",
    "decision",
    "claim",
    "release",
    "deployment",
    "project",
    "initiative",
    "document",
    "run",
    "workflow",
    "repo",
    "member",
    "topic",
    "advisory",
    "vulnerability",
    "proposal",
    "direction",
    "template",
    "schedule",
    "view",
    "dashboard",
    "customer",
    "cycle",
    "queue",
    "import",
    "outgoing_address",
    "memory",
];

pub fn sources() -> Sources {
    Sources { kinds: KINDS, touched, thing, wrote, question }
}

/// Every event about one of them changes it. Comments and reviews are events of what they are on.
fn touched(h: &Happened) -> Vec<String> {
    let kind = h.event.subject.split(':').next().unwrap_or_default();
    if KINDS.contains(&kind) { vec![h.event.subject.clone()] } else { vec![] }
}

fn question(v: &View, subject: &str) -> Result<Option<Asked>, Fault> {
    let Some(id) = subject.strip_prefix("decision:") else { return Ok(None) };
    Ok(v.get::<Decision>(&id.to_owned())?.map(|d| Asked { text: d.question, by: d.asked_by.member }))
}

/// Each text by itself, where who wrote it and when is known. Anything else is one text.
fn wrote(v: &View, subject: &str) -> Result<Vec<Wrote>, Fault> {
    let Some(t) = thing(v, subject)? else { return Ok(vec![]) };
    let one = |text: String, by: &Author, at: u64| Wrote { text, by: by.member.clone(), at, changed: false };
    let Some((kind, id)) = subject.split_once(':') else { return Ok(vec![]) };
    let id = id.to_owned();
    let mut all = Vec::new();
    match kind {
        "ticket" => {
            let Some(t) = v.get::<Ticket>(&id)? else { return Ok(vec![]) };
            let begun = lines([t.title, t.description].into_iter().chain(t.criteria.into_iter().map(|c| c.text)));
            let changed = ["title", "description", "criteria"].iter().any(|f| t.changed.contains_key(*f));
            all.push(Wrote { changed, ..one(begun, &t.created_by, t.created_at) });
            for n in v.list::<Note>(&(&t.id,), None, 100)?.items {
                all.push(one(lines([n.progress, n.findings, n.next]), &n.author, n.at));
            }
        }
        "pull" => {
            let Some(p) = id.parse().ok().map(|id| v.get::<Pull>(&id)).transpose()?.flatten() else {
                return Ok(vec![]);
            };
            let changed = p.updated_at > p.created_at;
            all.push(Wrote { changed, ..one(lines([p.title, p.description, p.from.branch]), &p.author, p.created_at) });
            for r in v.list::<Review>(&(p.id,), None, 200)?.items {
                all.push(one(r.text, &r.by, r.at));
            }
        }
        "decision" => {
            let Some(d) = v.get::<Decision>(&id)? else { return Ok(vec![]) };
            let options = d.options.into_iter().flat_map(|o| [o.label, o.consequence]);
            all.push(one(lines([d.question].into_iter().chain(options)), &d.asked_by, d.asked_at));
            if let (Some(by), Some(at)) = (&d.closed_by, d.closed_at) {
                all.push(one(d.comment, by, at));
            }
        }
        "document" => {
            let Some(d) = v.get::<Doc>(&id)? else { return Ok(vec![]) };
            let changed = d.changed_at > d.created_at;
            all.push(Wrote { changed, ..one(lines([d.title, d.text]), &d.created_by, d.created_at) });
        }
        "project" => {
            let Some(p) = v.get::<Project>(&id)? else { return Ok(vec![]) };
            let text = lines([p.name, p.goal].into_iter().chain(p.milestones.into_iter().map(|m| m.name)));
            all.push(Wrote { changed: p.changed_at > p.created_at, ..one(text, &p.created_by, p.created_at) });
        }
        "memory" => {
            let Some(f) = v.get::<Fact>(&id)? else { return Ok(vec![]) };
            let at = if f.earlier.is_empty() { f.at } else { f.confirmed_at };
            // Whoever explains a word did not bring it up, so only what they say about it counts.
            all.push(one(f.text, &f.by, at));
            all.extend(f.earlier.into_iter().map(|e| one(e.text, &e.by, e.at)));
        }
        // A message is changed only by whoever wrote it.
        _ => {
            let changed = !matches!(kind, "message" | "claim");
            let by = t.who.into_iter().next().unwrap_or_default();
            // Their title is the beginning of their text.
            let text = if changed { lines([t.title, t.text]) } else { t.text };
            all.push(Wrote { text, by, at: t.at, changed });
        }
    }
    Ok(all)
}

fn lines(all: impl IntoIterator<Item = String>) -> String {
    all.into_iter().filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join("\n")
}

fn thing(v: &View, subject: &str) -> Result<Option<Thing>, Fault> {
    let Some((kind, id)) = subject.split_once(':') else { return Ok(None) };
    let id = id.to_owned();
    Ok(match kind {
        // What was hidden is found by nobody (ADM-13).
        "ticket" => v.get::<Ticket>(&id)?.filter(|t| t.hidden.is_none()).map(|t| ticket(v, t)).transpose()?,
        "pull" => {
            let p = id.parse().ok().map(|id| v.get::<Pull>(&id)).transpose()?.flatten();
            p.filter(|p| p.hidden.is_none()).map(|p| pull(v, p)).transpose()?
        }
        "message" => spot::message_by_id(v, &id)?.map(|m| message(v, m)).transpose()?.flatten(),
        "decision" => v.get::<Decision>(&id)?.map(|d| decision(d.at(v.now()))),
        "claim" => v.by::<Claim>("id", &(&id,), None, 1)?.items.pop().map(|c| claim(v, c)).transpose()?,
        "release" => {
            let key = id.split_once('/').map(|(repo, id)| (repo.to_owned(), id.to_owned()));
            key.map(|k| v.get::<Release>(&k)).transpose()?.flatten().map(|r| release(v, r)).transpose()?.flatten()
        }
        "project" => v.get::<Project>(&id)?.map(|p| Thing {
            place: p.scope(),
            text: lines([p.goal.clone()].into_iter().chain(p.milestones.iter().map(|m| m.name.clone()))),
            who: p.lead.iter().cloned().chain([p.created_by.member]).collect(),
            stands: Some(match p.state {
                ProjectState::Done => Stands::Done,
                ProjectState::Cancelled => Stands::Cancelled,
                _ => Stands::Open,
            }),
            at: p.changed_at,
            title: p.name,
        }),
        "initiative" => v.get::<Initiative>(&id)?.map(|i| Thing {
            place: i.scope(),
            text: i.goal,
            who: vec![i.owner],
            stands: Some(if i.over { Stands::Closed } else { Stands::Open }),
            at: i.created_at,
            title: i.name,
        }),
        "document" => v.get::<Doc>(&id)?.map(|d| Thing {
            stands: Some(match d.is_checked() {
                _ if d.archived_at.is_some() => Stands::Archived,
                true => Stands::Checked,
                false => Stands::Open,
            }),
            place: d.place,
            text: d.text,
            who: vec![d.created_by.member, d.changed_by.member],
            at: d.changed_at,
            title: d.title,
        }),
        "run" => v.get::<Run>(&id)?.map(|r| Thing {
            place: r.place.clone(),
            text: r.note.clone(),
            who: r.asked_by.iter().cloned().collect(),
            stands: Some(match r.state {
                RunState::Succeeded => Stands::Succeeded,
                RunState::Failed => Stands::Failed,
                RunState::Cancelled => Stands::Cancelled,
                _ => Stands::Open,
            }),
            at: r.created_at,
            title: r.name,
        }),
        "deployment" => v.get::<Deployment>(&id)?.map(|d| Thing {
            title: format!("{} to {}", d.name, d.target),
            place: d.place,
            text: lines([d.note, d.reason, d.contents.commit]),
            who: vec![d.asked_by.member],
            stands: Some(match d.state {
                DeploymentState::Live => Stands::Live,
                DeploymentState::Replaced => Stands::Replaced,
                DeploymentState::RolledBack => Stands::RolledBack,
                DeploymentState::Failed => Stands::Failed,
                DeploymentState::Rejected => Stands::Refused,
                DeploymentState::Withdrawn => Stands::Withdrawn,
                _ => Stands::Open,
            }),
            at: d.created_at,
        }),
        "workflow" => v.get::<Workflow>(&id)?.filter(|w| w.status != Status::Removed).map(|w| Thing {
            place: w.place.clone(),
            text: w.about,
            who: vec![w.owner],
            stands: None,
            at: 0,
            title: w.name,
        }),
        "repo" => v.get::<Repo>(&id)?.filter(|r| r.state != RepoState::Deleted).map(|r| Thing {
            place: r.scope(),
            text: r.description.clone(),
            who: vec![r.created_by.member.clone()],
            stands: None,
            at: r.created_at,
            title: r.name,
        }),
        "member" => v.get::<Member>(&id)?.filter(|m| m.active).map(|m| Thing {
            place: Scope::org(),
            text: String::new(),
            who: vec![],
            stands: None,
            at: 0,
            title: m.name,
        }),
        _ => further(v, kind, &id)?,
    })
}

/// What people look for less often, and by its name.
fn further(v: &View, kind: &str, id: &String) -> Result<Option<Thing>, Fault> {
    // Its scope says who may read it, as it does wherever else it is shown.
    fn named(r: &impl Record, title: &str, text: String, who: Vec<String>, at: u64) -> Thing {
        Thing { title: text::excerpt(title, TITLE), text, place: r.scope(), who, stands: None, at }
    }
    Ok(match kind {
        "topic" => v.get::<Question>(id)?.filter(|q| q.hidden.is_none()).map(|q| Thing {
            stands: Some(match q.state() {
                QuestionState::Open => Stands::Open,
                QuestionState::Answered => Stands::Answered,
                QuestionState::Closed => Stands::Done,
            }),
            // What it says is a message, which is found as one.
            ..named(&q, &q.title, String::new(), vec![q.by.member.clone()], q.at)
        }),
        "advisory" => v.get::<Advice>(id)?.map(|a| {
            named(&a, &a.text.title, a.text.details.clone(), vec![a.by.member.clone()], a.changed_at.unwrap_or(a.at))
        }),
        "vulnerability" => {
            v.get::<Report>(id)?.map(|r| named(&r, &r.title, r.description.clone(), vec![r.by.member.clone()], r.at))
        }
        "proposal" => v.get::<Proposal>(id)?.map(|p| {
            let text = lines([p.goal.clone(), p.remarks.clone()]);
            named(&p, &p.goal, text, vec![p.asked_by.member.clone()], p.written_at.unwrap_or(p.asked_at))
        }),
        "direction" => v.get::<Direction>(id)?.map(|d| {
            let title = if d.goal.trim().is_empty() { &d.why } else { &d.goal };
            named(&d, title, lines([d.goal.clone(), d.why.clone()]), vec![d.by.member.clone()], d.at)
        }),
        "template" => v
            .get::<Template>(id)?
            .map(|t| named(&t, &t.name, t.about.clone(), vec![t.changed_by.member.clone()], t.changed_at)),
        "schedule" => v.get::<Recurring>(id)?.map(|r| named(&r, &r.title, String::new(), vec![r.owner.clone()], 0)),
        "view" => {
            v.get::<SavedView>(id)?.map(|x| named(&x, &x.name, String::new(), vec![x.owner.clone()], x.changed_at))
        }
        "dashboard" => {
            v.get::<Dashboard>(id)?.map(|d| named(&d, &d.name, String::new(), vec![d.by.member.clone()], d.changed_at))
        }
        "customer" => v.get::<Customer>(id)?.map(|c| {
            let text = lines([c.note.clone(), c.email.clone().unwrap_or_default()]);
            named(&c, &c.name, text, vec![c.contact.clone()], c.at)
        }),
        // Those to come are found once they begin.
        "cycle" => v.get::<Cycle>(id)?.map(|c| {
            let title = format!("{} cycle {}", c.team, c.number);
            named(&c, &title, lines([c.id.clone(), c.start.clone(), c.end.clone()]), vec![], 0)
        }),
        "queue" => match id.split_once('/') {
            Some((repo, branch)) => match v.get::<Line>(&(repo.to_owned(), branch.to_owned()))? {
                Some(l) => {
                    let name = v.get::<Repo>(&l.repo)?.map_or(String::new(), |r| r.name);
                    Some(named(&l, &format!("{name} {branch}"), String::new(), vec![], 0))
                }
                None => None,
            },
            None => None,
        },
        "import" => {
            v.get::<Import>(id)?.map(|i| named(&i, &i.name, lines(i.address.clone()), vec![i.by.member.clone()], i.at))
        }
        "memory" => match v.get::<Fact>(id)? {
            Some(f) if f.readable(v)? => Some(Thing {
                stands: f.retired.as_ref().map(|_| Stands::Archived),
                ..named(&f, &f.says(), f.says(), vec![f.by.member.clone()], f.confirmed_at)
            }),
            _ => None,
        },
        "outgoing_address" => v
            .get::<Address>(id)?
            .map(|a| named(&a, &a.name, a.url.clone(), vec![a.authority.member.clone()], a.created)),
        _ => None,
    })
}

fn ticket(v: &View, t: Ticket) -> Result<Thing, Fault> {
    let notes = v.list::<Note>(&(&t.id,), None, 100)?.items;
    let mut all = vec![t.description];
    all.extend(t.criteria.into_iter().map(|c| c.text));
    all.extend(t.reason);
    all.extend(t.reopened_why);
    all.extend(t.labels);
    all.extend(notes.into_iter().flat_map(|n| [n.progress, n.findings, n.next]));
    let mut who = vec![t.created_by.member];
    who.extend(t.assignee);
    who.extend(t.hold.map(|h| h.holder));
    let stands = match t.category {
        Category::Done => Stands::Done,
        Category::Cancelled => Stands::Cancelled,
        Category::Duplicate => Stands::Duplicate,
        _ => Stands::Open,
    };
    let place = Scope::team(&t.team);
    Ok(Thing { title: t.title, text: lines(all), place, who, stands: Some(stands), at: t.updated_at })
}

/// How much of a message or a question stands for its title.
const TITLE: usize = 120;

/// Nothing for what only stands for something else, such as the question of a decision, and for
/// what is past the time that messages are kept.
fn message(v: &View, m: Message) -> Result<Option<Thing>, Fault> {
    let is_itself = m.hidden.is_none()
        && m.deleted_by.is_none()
        && m.decision.is_none()
        && m.repeats.is_none()
        && m.shows.is_none();
    if !is_itself || m.text.trim().is_empty() || !spot::is_kept(v, &m)? {
        return Ok(None);
    }
    Ok(Some(Thing {
        title: text::excerpt(&m.text, TITLE),
        place: m.place,
        text: m.text,
        who: vec![m.by],
        stands: None,
        at: m.at,
    }))
}

fn decision(d: Decision) -> Thing {
    let options = d.options.into_iter().flat_map(|o| [o.label, o.consequence]);
    Thing {
        title: text::excerpt(&d.question, TITLE),
        place: d.place,
        text: lines([d.question, d.comment].into_iter().chain(options)),
        who: [d.asked_by.member].into_iter().chain(d.ask).chain(d.closed_by.map(|c| c.member)).collect(),
        stands: Some(match d.state {
            Outcome::Open => Stands::Open,
            Outcome::Answered => Stands::Answered,
            Outcome::Expired => Stands::Expired,
            Outcome::Withdrawn => Stands::Withdrawn,
        }),
        at: d.closed_at.unwrap_or(d.asked_at),
    }
}

/// What should hold, and with it the checks that are evidence for it. What each run of each check
/// said is not here, because it is the same words every time.
fn claim(v: &View, c: Claim) -> Result<Thing, Fault> {
    let checks = v.list::<Match>(&(&c.repo, &c.id), None, 100)?.items;
    let withdrawn = ::evidence::claims::state(v, &c.repo, &c.id)?.withdrawn.is_some();
    Ok(Thing {
        title: text::excerpt(&c.text, TITLE),
        place: c.scope(),
        who: vec![c.by.member],
        stands: Some(if withdrawn { Stands::Withdrawn } else { Stands::Open }),
        at: c.at,
        text: lines([c.text].into_iter().chain(checks.into_iter().flat_map(|m| [m.check, m.reading]))),
    })
}

/// A draft is only for those who can write there.
fn release(v: &View, r: Release) -> Result<Option<Thing>, Fault> {
    if r.published_at.is_none() && v.level(&r.scope())? < Level::Write {
        return Ok(None);
    }
    let title = if r.title.trim().is_empty() { r.tag.clone() } else { r.title.clone() };
    Ok(Some(Thing {
        title,
        place: r.scope(),
        who: vec![r.made_by.member],
        stands: None,
        at: r.published_at.unwrap_or(r.made_at),
        text: lines([r.tag, r.notes].into_iter().chain(r.files.into_iter().map(|f| f.name))),
    }))
}

fn pull(v: &View, p: Pull) -> Result<Thing, Fault> {
    let reviews = v.list::<Review>(&(p.id,), None, 200)?.items;
    let mut who = vec![p.author.member.clone()];
    who.extend(p.asked_by.clone());
    who.extend(p.reviewers.iter().filter_map(|a| match &a.who {
        Subject::Member(m) => Some(m.clone()),
        Subject::Team(_) => None,
    }));
    who.extend(reviews.iter().map(|r| r.by.member.clone()));
    let stands = Some(match p.state {
        State::Merged => Stands::Merged,
        State::Closed => Stands::Closed,
        State::Draft | State::Open | State::Queued => Stands::Open,
    });
    let text =
        lines([p.description.clone(), p.from.branch.clone()].into_iter().chain(reviews.into_iter().map(|r| r.text)));
    Ok(Thing { place: p.scope(), text, who, stands, at: p.updated_at, title: p.title })
}
