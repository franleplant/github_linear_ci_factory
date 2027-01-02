//! What a person or agent can do with pull requests.

use crate::change;
use crate::comments::{LineComment, SayIn};
use crate::count;
use crate::doubts::{self, AtEnd, Doubt, DoubtKind, Unaddressed, Unsure};
use crate::kept;
use crate::life::{self, act, save};
use crate::model::*;
use crate::named;
use crate::others::{About, Beside, BesideHow, InShort, LeftOver, Merges, others};
use crate::ready::{self, Asking, Counted, Item};
use crate::returned::{self, CameBack};
use crate::templates;
use code::map::How;
use code::model::Method;
use kernel::tx::{Happened, Page};
use kernel::*;
use objects::{Oid, Source};
use rules::pulls::Cause;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub fn register(r: Registry) -> Registry {
    r.command::<Create>()
        .query::<Get>()
        .query::<List>()
        .query::<Versions>()
        .query::<Commits>()
        .query::<Checks>()
        .query::<History>()
        .command::<Edit>()
        .command::<Ready>()
        .command::<Unready>()
        .command::<Close>()
        .command::<Reopen>()
        .command::<Approve>()
        .command::<RequestChanges>()
        .command::<Remark>()
        .command::<SetAsideReview>()
        .command::<AskReview>()
        .command::<AcceptContent>()
        .command::<AcceptRules>()
        .command::<TryMerge>()
        .command::<Merge>()
        .command::<AutoMerge>()
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Which {
    pub pull: u64,
}
fn title(t: &str) -> Result<String, Fault> {
    let t = t.trim();
    if t.is_empty() || t.chars().count() > 300 || t.contains('\n') {
        return Err(Fault::invalid("A title is one line of 1 to 300 characters."));
    }
    Ok(t.to_owned())
}
/// People have to be able to tell what a change is for (PR-2).
pub(crate) fn intent(description: &str, closes: &[String]) -> Result<(), Fault> {
    if description.trim().is_empty() && closes.is_empty() {
        return Err(Fault::invalid("Say what was asked and what this changes, or link the ticket it is for."));
    }
    if description.len() > 200_000 {
        return Err(Fault::invalid("A description has at most 200,000 bytes. Put the rest in a file."));
    }
    Ok(())
}
fn once<T: PartialEq>(all: Vec<T>) -> Vec<T> {
    let mut out = Vec::new();
    for x in all {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

/// The tickets it closes, if whoever links them can see them.
fn tickets(v: &View, named: Vec<String>) -> Result<Vec<String>, Fault> {
    let named = once(named.into_iter().map(|t| t.trim_start_matches("ticket:").to_owned()).collect());
    for t in &named {
        if v.place_of(&format!("ticket:{t}"))?.is_none() {
            return Err(Fault::not_found("such ticket to close"));
        }
    }
    Ok(named)
}
/// Adds the tickets that a description says it closes. One that is not there, or that whoever wrote
/// it cannot see, is only text.
fn add_named(v: &View, closes: &mut Vec<String>, description: &str) -> Result<(), Fault> {
    for t in named::closed_by(description) {
        if !closes.contains(&t) && v.place_of(&format!("ticket:{t}"))?.is_some() {
            closes.push(t);
        }
    }
    Ok(())
}
/// Leaves out links to what the reader may not know about, and says how many there were.
pub(crate) fn seen(v: &View, mut p: Pull) -> Result<(Pull, u32), Fault> {
    let all = p.closes.len() + p.after.len();
    let known = |s: String| Ok::<_, Fault>(v.place_of(&s)?.is_some());
    let (mut closes, mut after) = (Vec::new(), Vec::new());
    for t in std::mem::take(&mut p.closes) {
        if known(format!("ticket:{t}"))? {
            closes.push(t);
        }
    }
    for a in std::mem::take(&mut p.after) {
        if known(subject(a))? {
            after.push(a);
        }
    }
    (p.closes, p.after) = (closes, after);
    let hidden = all - p.closes.len() - p.after.len();
    Ok((p, hidden as u32))
}

/// A pull request with everything needed to judge it.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Detail {
    pub pull: Pull,
    /// How many tickets and pull requests it is linked to that you cannot see.
    pub hidden_links: u32,
    /// What is still needed before it can merge. Empty when nothing is, or when it is finished.
    pub needed: Vec<Item>,
    /// Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has
    /// their runs.
    pub failing: Vec<String>,
    /// Why the rules are there that ask for some of it, and who can change them.
    pub behind: Vec<rulebook::Behind>,
    /// Whether it can merge, and how its evidence stands, in one line. That nothing is needed means
    /// only that the rules are met.
    pub verdict: String,
    /// How its evidence stands. `evidence.view` has all of it.
    pub stands: Option<InShort>,
    /// It merges through the queue.
    pub needs_queue: bool,
    /// How its commits will be put on the branch.
    pub method: Method,
    /// Approvals, and whether they count.
    pub approvals: Vec<Counted>,
    /// Reviews, oldest first.
    pub reviews: Vec<Review>,
    /// You asked for changes, and what came of that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_before: Option<CameBack>,
    /// Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_over: Option<LeftOver>,
    /// An agent or a program changed what a person had asked for in its ticket, and no person agreed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reworded: Option<RewordedFor>,
    /// The evidence on it now, by identifier.
    pub evidence: Vec<String>,
    /// Which of the reviews you may set aside.
    pub may_set_aside: Vec<u64>,
    /// The description was written for an earlier version.
    pub description_is_old: bool,
    /// What its author tried, assumed and is least sure of, and what people said about it.
    pub unsure: Vec<Doubt>,
    /// Criteria of its tickets that no evidence addresses, and that the author did not mention.
    pub unaddressed: Vec<Unaddressed>,
    /// What the agent that made it said when its work was over, and did not say here.
    #[serde(default, skip_serializing_if = "AtEnd::is_empty")]
    pub at_end: AtEnd,
    /// The commits come from outside and nobody has accepted them.
    pub untrusted: bool,
    /// What you may do here: `read`, `write` or `manage`.
    pub access: access::names::LevelName,
    /// Pull requests that take this one back, or will once they merge. Not those that were closed.
    pub reverted_by: Vec<u64>,
    /// One of those merged, so it was taken back.
    pub taken_back: bool,
    /// Pass as `expect` when changing it, to be refused if it changed in between.
    pub version: u64,
}
/// Tickets that ask for something else than the person who wrote them did.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RewordedFor {
    /// Those that you can see. `reworded` of tickets.get says what is different.
    pub tickets: Vec<String>,
    /// There is one that you cannot see.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unseen: bool,
}
fn reworded(v: &View, p: &Pull) -> Result<Option<RewordedFor>, Fault> {
    let all = (others(v)?.reworded)(v, p)?;
    let mut tickets = Vec::new();
    for t in &all {
        tickets.extend(v.place_of(&format!("ticket:{t}"))?.map(|_| t.clone()));
    }
    Ok((!all.is_empty()).then_some(RewordedFor { unseen: tickets.len() < all.len(), tickets }))
}
pub fn show(v: &View, p: Pull) -> Result<Detail, Fault> {
    let s =
        v.as_system("what is missing does not depend on who looks", |v| ready::standing(v, &p, &Asking::default()))?;
    let (pull, hidden_links) = seen(v, p.clone())?;
    let reviews = count::reviews(v, p.id)?;
    let unsure = doubts::all(v, p.id)?;
    let decide = |r: &&Review| r.set_aside.is_none() && r.verdict != Verdict::Comment && !p.state.is_finished();
    let decide: Vec<&Review> = reviews.iter().filter(decide).collect();
    let stands = (others(v)?.stands)(v, &p)?;
    let verdict = s.verdict(&p, stands.as_ref());
    let back = v.by::<Pull>("reverts", &(p.id,), None, 100)?.items;
    let (needed, failing) =
        if p.state.is_finished() { (vec![], vec![]) } else { (ready::visible(v, s.items)?, s.failing) };
    Ok(Detail {
        failing,
        verdict,
        stands,
        behind: rulebook::behind(v, &ready::rules_of(&needed, &p.repo))?,
        needed,
        may_set_aside: count::may_set_aside(v, &p, &decide)?,
        needs_queue: s.needs_queue,
        method: s.method,
        approvals: s.approvals,
        evidence: s.evidence,
        reviews,
        asked_before: returned::before(v, &p, &v.actor().member)?,
        left_over: (others(v)?.left_over)(v, &p)?,
        reworded: reworded(v, &p)?,
        description_is_old: p.description_is_old(),
        unaddressed: doubts::unaddressed(v, &p, &unsure)?,
        at_end: doubts::at_end(v, &p, &unsure)?,
        unsure,
        untrusted: !v.is_trusted(&p.scope(), &p.content)?,
        access: v.level(&p.scope())?.into(),
        taken_back: back.iter().any(|r| r.landed.is_some()),
        reverted_by: back.into_iter().filter(|r| r.state != State::Closed).map(|r| r.id).collect(),
        version: v.version(&p.subject())?,
        hidden_links,
        pull,
    })
}

operation!(Create: CreateIn => Detail, "pulls.create", "New pull request", "Proposes the commits of a branch for another branch. Say what was asked and what changes, or link the ticket.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateIn {
    /// The repository the change goes into, by name or identifier.
    pub repo: String,
    /// The branch with the change.
    pub branch: String,
    /// The repository that branch is in, if it is a fork.
    #[serde(default)]
    pub from_repo: Option<String>,
    /// The branch it goes into. The default branch if left out.
    #[serde(default)]
    pub into: Option<String>,
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// Tickets that are done when this merges. Saying "Closes #k3f9" in the description does the same.
    #[serde(default)]
    pub closes: Vec<String>,
    /// Pull requests that have to merge first.
    #[serde(default)]
    pub after: Vec<u64>,
    /// Not ready for review yet.
    #[serde(default)]
    pub draft: bool,
    /// What you tried and gave up, assumed, and are least sure of. An agent has to say this before
    /// its pull request can be reviewed. Give empty lists if there is nothing to say.
    #[serde(default)]
    pub unsure: Option<Unsure>,
    /// Which of the repository's templates the description follows, if it has several. See
    /// pulls.templates.
    #[serde(default)]
    pub template: Option<String>,
}
impl Command for Create {
    fn run(tx: &mut Tx, i: CreateIn) -> Result<Detail, Fault> {
        let p = open(tx, i, None)?;
        show(tx, p)
    }
}
/// Opens one, perhaps to take back another.
pub(crate) fn open(tx: &mut Tx, i: CreateIn, reverts: Option<u64>) -> Result<Pull, Fault> {
    let repo = code::ops::find(tx, &i.repo)?;
    let from = i.from_repo.as_deref().map(|r| code::ops::find(tx, r)).transpose()?.unwrap_or_else(|| repo.clone());
    tx.allow(Action::Comment, &repo.scope())?;
    if repo.state != code::model::RepoState::Active {
        return Err(Fault::conflict("This repository is archived. Someone who manages it can open it again."));
    }
    let into = i.into.unwrap_or_else(|| repo.default_branch.clone());
    let title = title(&i.title)?;
    let mut closes = tickets(tx, i.closes)?;
    add_named(tx, &mut closes, &i.description)?;
    intent(&i.description, &closes)?;
    let head = change::tip(tx, &from, &i.branch)?
        .ok_or_else(|| Fault::not_found("branch with that name to take the change from"))?;
    if change::tip(tx, &repo, &into)?.is_none() {
        return Err(Fault::not_found("branch with that name to merge into"));
    }
    if (&from.id, &i.branch) == (&repo.id, &into) {
        return Err(Fault::invalid("A pull request goes from one branch to another. Choose a different one."));
    }
    alone(tx, &Branch { repo: from.id.clone(), branch: i.branch.clone() }, &repo.id, &into)?;
    let after = i.after;
    let template = match i.template {
        Some(t) => templates::choose(&templates::read(tx, &repo, &into)?, Some(&t))?.map(|t| t.name),
        None => None,
    };
    let origin = tx.origin(&repo.scope(), &[&title, &i.description], None)?;
    let write = tx.level(&repo.scope())? >= Level::Write;
    let who = tx.actor().clone();
    let p = tx.as_system("whoever may comment here may propose a change", |tx| {
        let mut p = Pull {
            hidden: None,
            id: number(tx)?,
            repo: repo.id.clone(),
            title,
            description: i.description,
            content: origin.clone(),
            origin,
            author: who.author(),
            asked_by: who.asked_by.clone(),
            state: if i.draft { State::Draft } else { State::Open },
            from: Branch { repo: from.id, branch: i.branch },
            into,
            head,
            versions: 0,
            contributors: Default::default(),
            described: head,
            said_unsure: i.unsure.is_some(),
            template,
            closes,
            links_count: write,
            after: vec![],
            reviewers: vec![],
            owners_asked: vec![],
            maker_asked: false,
            auto: None,
            by_hand: false,
            needs_work: i.draft,
            waits_for: None,
            rules_accepted: None,
            left_queue: None,
            trial: None,
            created_at: tx.now(),
            updated_at: tx.now(),
            closed_at: None,
            landed: None,
            reverts,
        };
        life::take_up(tx, &mut p, head, Why::Opened)?;
        if p.trial.as_ref().is_some_and(|t| t.base == Some(head)) {
            return Err(Fault::conflict(format!(
                "{} already has every commit of this branch. Push something new to it first.",
                p.into
            )));
        }
        Ok(p)
    })?;
    let mut p = p;
    p.after = waits(tx, &p, after)?;
    if !i.draft {
        templates::filled(tx, &p)?;
        doubts::has_to_say(tx, &p)?;
    }
    doubts::add(tx, &p, i.unsure.unwrap_or_default())?;
    save(tx, &mut p)?;
    let e = Created { pull: p.id, repo: p.repo.clone(), into: p.into.clone(), draft: i.draft };
    tx.emit(&p.scope(), &p.subject(), &e)?;
    Ok(p)
}
/// One open pull request for each pair of branches, so that nobody reviews the same thing twice.
pub(crate) fn alone(v: &View, from: &Branch, repo: &str, into: &str) -> Result<(), Fault> {
    let open = v.by::<Pull>("from", &(&from.repo, &from.branch), None, usize::MAX)?.items;
    match open.iter().find(|p| p.repo == repo && p.into == into) {
        Some(p) => Err(Fault::conflict(format!("Pull request {} already proposes this branch for {into}.", p.id))
            .with(serde_json::json!({ "pull": p.id }))),
        None => Ok(()),
    }
}
/// The pull requests to wait for, if they exist and none waits for this one.
fn waits(tx: &mut Tx, p: &Pull, after: Vec<u64>) -> Result<Vec<u64>, Fault> {
    let after = once(after);
    for a in &after {
        get(tx, *a)?;
        let mut open = vec![*a];
        let mut seen = std::collections::BTreeSet::new();
        while let Some(x) = open.pop() {
            if x == p.id {
                return Err(Fault::conflict(
                    "These pull requests would wait for each other in a circle, so none of them could merge.",
                ));
            }
            if seen.insert(x) {
                let next =
                    tx.as_system("a circle through what the actor cannot see is still one", |tx| tx.get::<Pull>(&x))?;
                open.extend(next.map(|n| n.after).unwrap_or_default());
            }
        }
    }
    Ok(after)
}

/// Whoever may change the work that a pull request is for said that it lets another go in first, or
/// that it does not any more. Answers `false` if the other waits for this one already.
pub fn wait_for(tx: &mut Tx, pull: u64, first: u64, on: bool) -> Result<bool, Fault> {
    let (Some(mut p), Some(f)) = (tx.get::<Pull>(&pull)?, tx.get::<Pull>(&first)?) else { return Ok(true) };
    if p.state.is_finished() || p.after.contains(&first) == on || (on && f.state.is_finished()) {
        return Ok(true);
    }
    let mut after = p.after.clone();
    if on {
        after.push(first);
        match waits(tx, &p, after) {
            Ok(all) => p.after = all,
            Err(Fault::Refused(_)) => return Ok(false),
            Err(e) => return Err(e),
        }
    } else {
        p.after.retain(|a| *a != first);
    }
    save(tx, &mut p)?;
    tx.emit(&p.scope(), &p.subject(), &Edited { pull: p.id, repo: p.repo.clone() })?;
    Ok(true)
}

operation!(Get: Which => Detail, "pulls.get", "Pull request", "One pull request: what it is for, its reviews, and everything it still needs before it can merge.");
impl Query for Get {
    fn run(v: &View, i: Which) -> Result<Detail, Fault> {
        show(v, get(v, i.pull)?)
    }
}

/// A pull request in a list.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Listed {
    pub pull: Pull,
    /// What its repository is called.
    pub repo_name: String,
    /// Changes were asked for and not answered yet.
    pub changes_requested: bool,
    pub approvals: u32,
    /// How its evidence stands. What it waits for is on the pull request.
    pub stands: Option<InShort>,
    /// How much there is to read. Absent if that is not known.
    pub size: Option<Size>,
    /// How careful a look it needs, and why. Absent if that is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<Weight>,
    /// With `waiting`: since when it waits for your review, in milliseconds since 1970.
    pub asked_at: Option<u64>,
    /// With `waiting`: nobody was asked to look at it, nothing is missing, and it merges once you merge it. This says
    /// how.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merges: Option<Merges>,
    /// With `waiting`: what its agent or its checks say against letting it go unread. What exactly is in `pulls.get`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doubtful: Option<Doubtful>,
    /// With `waiting`: the agent that made it is not done yet, so it may still say that something is left.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_work: bool,
    /// With `waiting`: another change to know of before you let this one go. See `overlaps.list`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beside: Option<Beside>,
    /// With `waiting`: nobody may want it any more, such as because its ticket was cancelled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_over: Option<LeftOver>,
    /// With `waiting`: another change that it may not go together with is in a place that you cannot see.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub beside_unseen: bool,
    /// With `waiting`: you asked for changes before, and what came of that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_before: Option<CameBack>,
}
fn beside(v: &View, p: &Pull) -> Result<Option<Beside>, Fault> {
    if let Some(b) = crate::stack::sent_back_below(v, p)? {
        return Ok(Some(Beside { how: BesideHow::SentBack, pull: b.id }));
    }
    (others(v)?.beside)(v, p)
}
/// Why a change is not to be let go without reading it. The most serious one is named.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Doubtful {
    /// A check failed, whether or not a rule asks for it.
    Failed,
    /// Its agent says that something is left.
    Left,
    /// Its agent left or guessed something that you cannot see.
    Hidden,
    /// An agent or a program changed what a person had asked for in its ticket, and no person agreed.
    Reworded,
    /// It rests on a guess that nobody has settled.
    Guessed,
    /// Nothing shows what a person wanted evidence for, although there are new commits.
    Unshown,
}
fn doubtful(v: &View, p: &Pull) -> Result<Option<Doubtful>, Fault> {
    let now = v.as_system("what failed does not depend on who looks", |v| ready::standing(v, p, &Asking::default()))?;
    let failed = !now.failing.is_empty() || now.items.iter().any(|i| i.what == ready::What::CheckFailed);
    let known = doubts::all(v, p.id)?;
    let end = doubts::at_end(v, p, &known)?;
    let open = known.iter().any(|d| d.kind == DoubtKind::Assumed && d.settled.is_none());
    Ok(match () {
        () if failed => Some(Doubtful::Failed),
        () if !(others(v)?.reworded)(v, p)?.is_empty() => Some(Doubtful::Reworded),
        () if !end.left.is_empty() => Some(Doubtful::Left),
        () if end.hidden => Some(Doubtful::Hidden),
        () if doubts::came_back(v, p)?.iter().any(|b| b.unshown > 0) => Some(Doubtful::Unshown),
        () if open || !end.assumed.is_empty() => Some(Doubtful::Guessed),
        () => None,
    })
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    /// Only this repository.
    #[serde(default)]
    pub repo: Option<String>,
    /// Only by this member.
    #[serde(default)]
    pub author: Option<String>,
    /// Only those this member or team was asked to review.
    #[serde(default)]
    pub reviewer: Option<Subject>,
    /// Only those that wait for your own review: asked of you, or of a team you are in while nobody
    /// in it has answered. Those of agents that you answer for are there too if they wait for a person and nobody
    /// was asked. They come all at once, the one that waited longest first.
    #[serde(default)]
    pub waiting: bool,
    /// Merged and closed ones instead of open ones.
    #[serde(default)]
    pub finished: bool,
    #[serde(default)]
    pub after: Option<String>,
}
operation!(List: ListIn => Page<Listed>, "pulls.list", "Pull requests", "Pull requests you can see, newest first: open ones, or finished ones. Narrow them by repository, author or reviewer, or ask for those that wait for your own review.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<Listed>, Fault> {
        const MANY: usize = 50;
        let repo = i.repo.as_deref().map(|r| code::ops::find(v, r)).transpose()?.map(|r| r.id);
        let mut out = Vec::new();
        let mut asked = BTreeMap::new();
        let mut at = i.after;
        if i.waiting {
            for w in waiting_for(v, &v.actor().member)? {
                if repo.as_ref().is_none_or(|r| *r == w.pull.repo) {
                    asked.insert(w.pull.id, (w.since, None));
                    out.push(w.pull);
                }
            }
            for u in (others(v)?.unasked)(v)? {
                if repo.as_ref().is_none_or(|r| *r == u.pull.repo) && !asked.contains_key(&u.pull.id) {
                    asked.insert(u.pull.id, (u.pull.updated_at, u.merges));
                    out.push(u.pull);
                }
            }
            out.sort_by_key(|p| (asked.get(&p.id).map(|a| a.0), p.id));
            at = None;
        }
        let mut more = !i.waiting;
        while more {
            let (after, some) = (at.as_deref(), MANY - out.len());
            let page = match (&i.reviewer, &i.author, &repo) {
                (Some(s), _, _) if !i.finished => v.by::<Pull>("reviewer", &s.parts(), after, some)?,
                (_, Some(a), _) => v.by::<Pull>("author", &(a, i.finished), after, some)?,
                (_, _, Some(r)) => v.by::<Pull>("repo", &(r, i.finished), after, some)?,
                _ => v.by::<Pull>("all", &(i.finished,), after, some)?,
            };
            let fits = |p: &Pull| {
                repo.as_ref().is_none_or(|r| *r == p.repo)
                    && i.author.as_ref().is_none_or(|a| *a == p.author.member)
                    && i.reviewer.as_ref().is_none_or(|s| p.reviewers.iter().any(|a| a.who == *s))
            };
            out.extend(page.items.into_iter().filter(fits));
            at = page.next;
            more = at.is_some() && out.len() < MANY;
        }
        let mut items = Vec::new();
        for pull in out {
            let all = count::reviews(v, pull.id)?;
            let now = count::latest(&all);
            let answered = |r: &Review| r.answered || r.head != pull.head;
            let last = v.get::<Version>(&(pull.id, pull.versions))?;
            let weight = match &last {
                // From before this was kept when commits arrive.
                Some(Version { weight: None, base, head, .. }) if i.waiting => {
                    let onto = crate::files::onto(v, &pull)?;
                    crate::unattended::weigh(&change::repo(v, &pull.repo)?.reader(v)?, onto, *base, *head)?
                }
                last => last.as_ref().and_then(|x| x.weight.clone()),
            };
            let waits = asked.get(&pull.id);
            items.push(Listed {
                weight,
                stands: (others(v)?.stands)(v, &pull)?,
                repo_name: change::repo(v, &pull.repo)?.name,
                changes_requested: now.iter().any(|r| r.verdict == Verdict::RequestChanges && !answered(r)),
                approvals: now.iter().filter(|r| r.verdict == Verdict::Approve).count() as u32,
                size: match last {
                    // From before this was counted when commits arrive.
                    Some(Version { size: None, base, head, .. }) if i.waiting => {
                        crate::files::size(&change::repo(v, &pull.repo)?.reader(v)?, base, head)?
                    }
                    last => last.and_then(|x| x.size),
                },
                asked_at: waits.map(|w| w.0),
                merges: waits.and_then(|w| w.1),
                doubtful: waits.map_or(Ok(None), |_| doubtful(v, &pull))?,
                left_over: waits.map_or(Ok(None), |_| (others(v)?.left_over)(v, &pull))?,
                beside: waits.map_or(Ok(None), |_| beside(v, &pull))?,
                asked_before: waits.map_or(Ok(None), |_| returned::before(v, &pull, &v.actor().member))?,
                beside_unseen: waits.map_or(Ok(false), |_| (others(v)?.beside_unseen)(v, &pull))?,
                at_work: waits.map_or(Ok(false), |_| (others(v)?.at_work)(v, &pull))?,
                pull: seen(v, pull)?.0,
            });
        }
        Ok(Page { items, next: at })
    }
}
/// A review that someone still has to give.
pub struct Waiting {
    pub pull: Pull,
    /// They were asked by name, and not only as part of a team.
    pub by_name: bool,
    /// Milliseconds since 1970.
    pub since: u64,
}
/// Reviews that were asked of someone, or of a team they are in, and that were not given since. The
/// one that waited longest comes first.
pub fn waiting_for(v: &View, member: &str) -> Result<Vec<Waiting>, Fault> {
    const MOST: usize = 500;
    let teams = v.teams_of(member)?;
    let mut all: BTreeMap<u64, Waiting> = BTreeMap::new();
    for (kind, id) in [("member", member)].into_iter().chain(teams.iter().map(|t| ("team", t.as_str()))) {
        for pull in v.by::<Pull>("reviewer", &(kind, id), None, MOST)?.items {
            let since = pull.reviewers.iter().find(|a| a.who.parts() == (kind, id)).map_or(0, |a| a.at);
            if pull.state != State::Open || pull.is_author(member) || all.contains_key(&pull.id) {
                continue;
            }
            // Whoever was asked by name is taken off once they answer. For a team, anyone in it does.
            let mut is_given = false;
            if kind == "team" {
                for r in count::reviews(v, pull.id)?.iter().filter(|r| r.at >= since) {
                    is_given |= r.by.member == member || v.is_in_team(&r.by.member, id)?;
                }
            }
            if !is_given {
                all.insert(pull.id, Waiting { pull, by_name: kind == "member", since });
            }
        }
    }
    let mut all: Vec<_> = all.into_values().collect();
    all.sort_by_key(|w| (w.since, w.pull.id));
    Ok(all)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct VersionsOut {
    /// Oldest first.
    pub versions: Vec<Version>,
}
operation!(Versions: Which => VersionsOut, "pulls.versions", "Versions", "Every version of a pull request's commits, with who pushed it and when.");
impl Query for Versions {
    fn run(v: &View, i: Which) -> Result<VersionsOut, Fault> {
        let p = get(v, i.pull)?;
        Ok(VersionsOut { versions: v.list::<Version>(&(p.id,), None, usize::MAX)?.items })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Brought {
    pub id: Oid,
    pub title: String,
    pub message: String,
    /// As the commit says. Nobody checks this.
    pub author: String,
    /// The member who pushed it, if known.
    pub pushed_by: Option<Contributor>,
    /// Milliseconds since 1970, as the commit says.
    pub at: i64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CommitsOut {
    /// Oldest first, 500 at most.
    pub commits: Vec<Brought>,
}
operation!(Commits: Which => CommitsOut, "pulls.commits", "Commits", "The commits of a pull request that its target branch does not have, oldest first.");
impl Query for Commits {
    fn run(v: &View, i: Which) -> Result<CommitsOut, Fault> {
        let p = get(v, i.pull)?;
        let repo = change::repo(v, &p.repo)?;
        // After it merged, those it brought and not those that are missing now.
        let onto = match &p.landed {
            Some(l) => Some(l.before),
            None => change::tip(v, &repo, &p.into)?,
        };
        let Some(onto) = onto else { return Ok(CommitsOut { commits: vec![] }) };
        let mut commits = Vec::new();
        for (id, c) in change::commits(&repo.reader(v)?, onto, p.head, 500)? {
            let pushed = v.as_system("the pull request says who made it", |v| {
                v.get::<Pushed>(&(p.from.repo.clone(), id.to_string()))
            })?;
            commits.push(Brought {
                id,
                title: c.title().into(),
                author: c.author.name.clone(),
                at: c.author.at.saturating_mul(1000),
                message: c.message,
                pushed_by: pushed.map(|p| p.by),
            });
        }
        Ok(CommitsOut { commits })
    }
}

/// How a check has settled on the contents that would land.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "PullCheckState")]
pub enum CheckState {
    /// It has not settled on exactly these contents yet.
    Waiting,
    Passed,
    Failed,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PullCheck")]
pub struct CheckView {
    pub check: String,
    pub state: CheckState,
    /// A branch rule asks for it.
    pub required: bool,
    pub run: Option<String>,
    /// Milliseconds since 1970.
    pub at: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChecksOut {
    /// All the files as they would be on the target branch, or as they were when it merged. Absent
    /// while the two sides do not go together.
    pub tree: Option<Oid>,
    /// Where the target branch was for that.
    pub onto: Option<Oid>,
    pub checks: Vec<CheckView>,
}
operation!(Checks: Which => ChecksOut, "pulls.checks", "Checks", "How each check settled on exactly what this pull request would leave on its target branch, and which ones are required.");
impl Query for Checks {
    fn run(v: &View, i: Which) -> Result<ChecksOut, Fault> {
        let p = get(v, i.pull)?;
        let repo = change::repo(v, &p.repo)?;
        let (tree, onto) = match &p.landed {
            Some(l) => (Some(repo.reader(v)?.commit(l.commit).map_err(code::packs::fault)?.tree), Some(l.before)),
            None => {
                // What it says is only about where the two are now.
                let now = p.trial.as_ref().filter(|t| t.head == p.head);
                (now.and_then(|t| t.tree), now.map(|t| t.onto))
            }
        };
        let required: std::collections::BTreeSet<String> =
            code::gate::rules_for(v, &repo, &p.into)?.into_iter().flat_map(|r| r.rule.checks).collect();
        let settled = match tree {
            Some(t) => v.list::<code::checks::CheckResult>(&(&repo.id, t.to_string()), None, usize::MAX)?.items,
            None => vec![],
        };
        let waiting = required.iter().filter(|c| !settled.iter().any(|s| s.check == **c));
        let mut checks: Vec<CheckView> = waiting
            .map(|c| CheckView { check: c.clone(), state: CheckState::Waiting, required: true, run: None, at: None })
            .collect();
        checks.extend(settled.into_iter().map(|s| CheckView {
            state: if s.passed { CheckState::Passed } else { CheckState::Failed },
            required: required.contains(&s.check),
            check: s.check,
            run: Some(s.run),
            at: Some(s.at),
        }));
        // What needs attention first.
        checks.sort_by_key(|c| (c.state != CheckState::Failed, c.state != CheckState::Waiting, c.check.clone()));
        Ok(ChecksOut { tree, onto, checks })
    }
}

operation!(History: HistoryIn => Vec<Happened>, "pulls.history", "History", "Everything that happened to a pull request, latest first, with who did it, for whom, and through which route.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PullHistoryIn")]
pub struct HistoryIn {
    pub pull: u64,
    /// Continue before this log position, from the last one you saw.
    #[serde(default)]
    pub before: Option<u64>,
}
impl Query for History {
    fn run(v: &View, i: HistoryIn) -> Result<Vec<Happened>, Fault> {
        v.history(&get(v, i.pull)?.subject(), i.before, 50)
    }
}

/// One the actor wrote, or could write to.
pub(crate) fn mine(tx: &Tx, id: u64) -> Result<Pull, Fault> {
    let p = get(tx, id)?;
    if !p.is_author(&tx.actor().member) {
        tx.require(&p.scope(), Level::Write)?;
    }
    Ok(p)
}

operation!(Edit: EditIn => Detail, "pulls.edit", "Edit pull request", "Changes what a pull request says, the branch it goes into, the tickets it closes, or what it waits for. Leave out what stays. Sending the description again confirms that it fits the latest commits.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EditIn {
    pub pull: u64,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub into: Option<String>,
    #[serde(default)]
    pub closes: Option<Vec<String>>,
    /// Pull requests that have to merge first.
    #[serde(default)]
    pub after: Option<Vec<u64>>,
    /// Another of the repository's templates for the description.
    #[serde(default)]
    pub template: Option<String>,
}
impl Command for Edit {
    fn run(tx: &mut Tx, i: EditIn) -> Result<Detail, Fault> {
        let mut p = mine(tx, i.pull)?;
        if p.state == State::Merged && (i.into.is_some() || i.closes.is_some() || i.after.is_some()) {
            return Err(Fault::conflict("This is merged, so only its title and description can still change."));
        }
        // A template that came later asks for nothing until someone writes the description again.
        let asks = i.template.is_some()
            || i.description.as_ref().is_some_and(|d| *d != p.description)
            || i.into.as_ref().is_some_and(|b| *b != p.into);
        if let Some(t) = &i.title {
            p.title = title(t)?;
        }
        // Only what is new in it, so that a link someone took away does not come back.
        let mut added = vec![];
        if let Some(d) = i.description {
            if p.state != State::Merged {
                let before = named::closed_by(&p.description);
                add_named(tx, &mut added, &d)?;
                added.retain(|t| !before.contains(t) && !p.closes.contains(t));
            }
            p.description = d;
            p.described = p.head;
        }
        if let Some(c) = i.closes {
            // What they cannot see stays: they were never shown it, so leaving it out says nothing.
            let (shown, _) = seen(tx, p.clone())?;
            p.closes.retain(|t| !shown.closes.contains(t));
            p.closes.extend(tickets(tx, c)?);
            added.retain(|t| !p.closes.contains(t));
            p.links_count = tx.level(&p.scope())? >= Level::Write;
        } else if !added.is_empty() {
            p.links_count = tx.level(&p.scope())? >= Level::Write;
        }
        p.closes.extend(added);
        intent(&p.description, &p.closes)?;
        p.origin = tx.origin(&p.scope(), &[&p.title, &p.description], Some(&p.origin))?;
        if let Some(a) = i.after {
            let (shown, _) = seen(tx, p.clone())?;
            let mut all: Vec<u64> = p.after.iter().filter(|a| !shown.after.contains(a)).copied().collect();
            all.extend(waits(tx, &p, a)?);
            p.after = all;
        }
        if let Some(into) = i.into.filter(|into| *into != p.into) {
            let repo = change::repo(tx, &p.repo)?;
            if change::tip(tx, &repo, &into)?.is_none() {
                return Err(Fault::not_found("branch with that name to merge into"));
            }
            if (&p.from.repo, &p.from.branch) == (&p.repo, &into) {
                return Err(Fault::invalid("A pull request goes from one branch to another. Choose a different one."));
            }
            if !p.state.is_finished() {
                alone(tx, &p.from, &p.repo, &into)?;
            }
            p.into = into;
            tx.as_system("it is judged by the rules of its new target", |tx| {
                life::unqueue(tx, &mut p, "It goes into a different branch now.")?;
                change::refresh(tx, &mut p)
            })?;
        }
        if let Some(t) = i.template {
            let all = templates::read(tx, &change::repo(tx, &p.repo)?, &p.into)?;
            p.template = templates::choose(&all, Some(&t))?.map(|t| t.name);
        }
        if asks && p.state != State::Draft && !p.state.is_finished() {
            templates::filled(tx, &p)?;
        }
        save(tx, &mut p)?;
        tx.emit(&p.scope(), &p.subject(), &Edited { pull: p.id, repo: p.repo.clone() })?;
        show(tx, p)
    }
}

fn step(tx: &mut Tx, id: u64, cause: Cause) -> Result<Detail, Fault> {
    let mut p = get(tx, id)?;
    act(tx, &mut p, cause, None)?;
    show(tx, p)
}
operation!(Ready: Which => Detail, "pulls.ready", "Mark ready", "Says that a draft is ready for review.");
impl Command for Ready {
    fn run(tx: &mut Tx, i: Which) -> Result<Detail, Fault> {
        let p = get(tx, i.pull)?;
        if p.state == State::Draft {
            templates::filled(tx, &p)?;
        }
        if p.is_author(&tx.actor().member) {
            doubts::has_to_say(tx, &p)?;
        }
        step(tx, i.pull, Cause::MarkedReady)
    }
}
operation!(Unready: Which => Detail, "pulls.unready", "Mark as draft", "Says that a pull request is not ready after all. It leaves the merge queue if it is in it.");
impl Command for Unready {
    fn run(tx: &mut Tx, i: Which) -> Result<Detail, Fault> {
        let p = mine(tx, i.pull)?;
        tx.as_system("a draft is not in the queue", |tx| life::unqueue(tx, &mut p.clone(), "It is a draft again."))?;
        step(tx, i.pull, Cause::MarkedDraft)
    }
}
operation!(Close: Which => Detail, "pulls.close", "Close", "Closes a pull request without merging it. It can be reopened while its branch exists.");
impl Command for Close {
    fn run(tx: &mut Tx, i: Which) -> Result<Detail, Fault> {
        step(tx, i.pull, Cause::Closed)
    }
}
operation!(Reopen: Which => Detail, "pulls.reopen", "Reopen", "Opens a closed pull request again, with whatever its branch has now.");
impl Command for Reopen {
    fn run(tx: &mut Tx, i: Which) -> Result<Detail, Fault> {
        let mut p = get(tx, i.pull)?;
        if p.state == State::Closed {
            alone(tx, &p.from, &p.repo, &p.into)?;
            templates::filled(tx, &p)?;
        }
        act(tx, &mut p, Cause::Reopened { as_draft: false }, None)?;
        let head = life::head_of(tx, &p)?.filter(|h| *h != p.head);
        tx.as_system("reopening takes up what was pushed since", |tx| match head {
            Some(h) => {
                life::take_up(tx, &mut p, h, Why::Reopened)?;
                tx.put(&p)
            }
            None => {
                change::refresh(tx, &mut p)?;
                tx.put(&p)
            }
        })?;
        show(tx, p)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReviewIn {
    pub pull: u64,
    /// The last commit you looked at. What you say is about that version, whatever was pushed since.
    pub head: Oid,
    /// It can be left out when you approve, or when `comments` say it all.
    #[serde(default)]
    pub text: String,
    /// Comments on lines that go with it. The author hears of all of it at once.
    #[serde(default)]
    pub comments: Vec<LineComment>,
    /// Also sends what you kept with `pulls.keep_comment`.
    #[serde(default)]
    pub with_kept: bool,
}
fn review(tx: &mut Tx, i: ReviewIn, verdict: Verdict) -> Result<Detail, Fault> {
    let mut p = get(tx, i.pull)?;
    tx.allow(Action::Comment, &p.scope())?;
    if p.state.is_finished() && verdict != Verdict::Comment {
        return Err(Fault::conflict("This pull request is finished, so there is nothing left to decide."));
    }
    if verdict == Verdict::Approve && p.is_author(&tx.actor().member) {
        return Err(Fault::conflict("This is your own pull request. Someone else has to approve it."));
    }
    let versions = tx.list::<Version>(&(p.id,), None, usize::MAX)?.items;
    let Some(seen) = versions.iter().rev().find(|v| v.head == i.head) else {
        return Err(Fault::invalid("This commit was never the latest one of this pull request. Read it again."));
    };
    let mut lined = if i.with_kept { kept::take(tx, p.id)? } else { vec![] };
    lined.extend(i.comments);
    if verdict != Verdict::Approve && i.text.trim().is_empty() && lined.is_empty() {
        return Err(Fault::invalid("Say what you think, or what has to change."));
    }
    let comments = lined.len() as u32;
    for c in lined {
        c.check(tx, &p)?;
        SayIn { pull: p.id, text: c.text, on: Some(c.on), suggestion: c.suggestion, topic: None }.say(tx, true)?;
    }
    let r = Review {
        pull: p.id,
        repo: p.repo.clone(),
        id: tx.seq(),
        by: tx.actor().author(),
        in_person: tx.actor().in_person,
        verdict,
        origin: tx.origin(&p.scope(), &[&i.text], None)?,
        text: i.text,
        comments,
        version: seen.number,
        head: seen.head,
        evidence: tx.as_system("what was on the page", |tx| (others(tx)?.evidence)(tx, &p, &[], About::Merge))?.shown,
        at: tx.now(),
        answered: false,
        set_aside: None,
    };
    let current = r.head == p.head;
    tx.as_system("whoever may comment may review", |tx| tx.put(&r))?;
    let may_accept = tx.actor().in_person && code::fix::require_write(tx, &p.repo).is_ok();
    if verdict == Verdict::Approve && current && may_accept && !tx.is_trusted(&p.scope(), &p.content)? {
        tx.accept(&p.scope(), &p.content, kernel::trust::How::Review { pull: p.id.to_string() })?;
    }
    // They did what they were asked to.
    let me = Subject::Member(r.by.member.clone());
    if p.reviewers.iter().any(|a| a.who == me) {
        p.reviewers.retain(|a| a.who != me);
        save(tx, &mut p)?;
    }
    if tx.actor().is_on_screen() {
        let how = if verdict == Verdict::Approve { How::Approved } else { How::Reviewed };
        let paths = change::paths(tx, &p)?;
        code::map::looked(tx, &p.repo, paths.iter().map(String::as_str), how, Some(&p.subject()))?;
    }
    if verdict == Verdict::Approve {
        let mine = |r: &Review| r.by.member == tx.actor().member;
        let before: Vec<u64> = count::reviews(tx, p.id)?.iter().filter(|r| mine(r)).map(|r| r.id).collect();
        tx.as_system("what they had asked for", |tx| crate::hand::not_wanted(tx, p.id, &before))?;
    }
    tx.emit(&p.scope(), &p.subject(), &Reviewed { pull: p.id, repo: p.repo.clone(), review: r.id, verdict })?;
    show(tx, get(tx, p.id)?)
}
operation!(Approve: ReviewIn => Detail, "pulls.approve", "Approve", "Says that a version of a pull request should merge. It counts if you have write access and did not work on it yourself, unless the branch's rules say otherwise.");
impl Command for Approve {
    fn run(tx: &mut Tx, i: ReviewIn) -> Result<Detail, Fault> {
        review(tx, i, Verdict::Approve)
    }
}
operation!(RequestChanges: ReviewIn => Detail, "pulls.request_changes", "Request changes", "Says what has to change first. If you have write access, this holds up the merge until you approve or someone who manages the repository sets it aside. An agent of Plumbline that made it then goes on with it by itself.");
impl Command for RequestChanges {
    fn run(tx: &mut Tx, i: ReviewIn) -> Result<Detail, Fault> {
        review(tx, i, Verdict::RequestChanges)
    }
}
operation!(Remark: ReviewIn => Detail, "pulls.remark", "Review without a verdict", "Says what you think of a version without approving it or asking for changes.");
impl Command for Remark {
    fn run(tx: &mut Tx, i: ReviewIn) -> Result<Detail, Fault> {
        review(tx, i, Verdict::Comment)
    }
}

operation!(SetAsideReview: SetAsideIn => Detail, "pulls.set_aside_review", "Set review aside", "Makes a review stop counting, with a reason. Reviewers can do this with their own, and those who manage the repository with any. If an agent asked for changes, anyone whose approval would count can too.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetAsideIn {
    pub pull: u64,
    pub review: u64,
    pub reason: String,
}
impl Command for SetAsideReview {
    fn run(tx: &mut Tx, i: SetAsideIn) -> Result<Detail, Fault> {
        let p = get(tx, i.pull)?;
        let mut r = tx.get::<Review>(&(p.id, i.review))?.ok_or_else(|| Fault::not_found("such review"))?;
        if !count::may_set_aside(tx, &p, &[&r])?.contains(&r.id) {
            tx.require(&p.scope(), Level::Manage)?;
        }
        if i.reason.trim().is_empty() {
            return Err(Fault::invalid("Give a reason. The reviewer will see it."));
        }
        if p.state.is_finished() {
            return Err(Fault::conflict("This pull request is finished, and its reviews stay as they were."));
        }
        r.set_aside = Some(SetAside { by: tx.actor().author(), reason: i.reason, at: tx.now() });
        tx.as_system("their own review", |tx| {
            tx.put(&r)?;
            crate::hand::not_wanted(tx, p.id, &[r.id])
        })?;
        tx.emit(&p.scope(), &p.subject(), &ReviewSetAside { pull: p.id, repo: p.repo.clone(), review: r.id })?;
        show(tx, p)
    }
}

operation!(AskReview: AskIn => Detail, "pulls.ask_review", "Ask for review", "Asks members or teams to review a pull request, or to look again after changes. Can also take a request back.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AskIn {
    pub pull: u64,
    pub who: Vec<Subject>,
    /// Take the request back instead.
    #[serde(default)]
    pub take_back: bool,
}
impl Command for AskReview {
    fn run(tx: &mut Tx, i: AskIn) -> Result<Detail, Fault> {
        let mut p = mine(tx, i.pull)?;
        if p.state.is_finished() {
            return Err(Fault::conflict("This pull request is finished, so there is nothing left to review."));
        }
        for who in once(i.who) {
            p.reviewers.retain(|a| a.who != who);
            if i.take_back {
                continue;
            }
            if let Subject::Member(m) = &who {
                let level = tx.level_for(&Actor::member(m, "system"), &p.scope())?;
                if level < Level::Read {
                    return Err(Fault::invalid(
                        "Someone you asked cannot see this repository. Give them access first.",
                    ));
                }
                for mut r in count::reviews(tx, p.id)?.into_iter().filter(|r| r.by.member == *m && !r.answered) {
                    r.answered = true;
                    tx.as_system("asking again answers what they said before", |tx| tx.put(&r))?;
                }
            }
            crate::reviewers::ask(tx, &mut p, who)?;
        }
        save(tx, &mut p)?;
        show(tx, p)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Exactly {
    pub pull: u64,
    /// The last commit you looked at. Only exactly this is accepted.
    pub head: Oid,
}
fn exactly(tx: &Tx, i: &Exactly) -> Result<Pull, Fault> {
    let p = get(tx, i.pull)?;
    if p.head != i.head {
        return Err(Fault::conflict("There are newer commits. Look at them, then accept those."));
    }
    Ok(p)
}
operation!(AcceptContent: Exactly => Detail, "pulls.accept_content", "Accept commits from outside", "Says that you read these exact commits and that they can be relied on. Checks and agents may then use them with the repository's secrets.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for AcceptContent {
    fn run(tx: &mut Tx, i: Exactly) -> Result<Detail, Fault> {
        let p = exactly(tx, &i)?;
        if code::fix::original(tx, &p.repo)?.is_some() {
            code::fix::require_write(tx, &p.repo)?;
        }
        tx.accept(&p.scope(), &p.content, kernel::trust::How::Review { pull: p.id.to_string() })?;
        tx.emit(&p.scope(), &p.subject(), &Accepted { pull: p.id, repo: p.repo.clone(), head: p.head })?;
        show(tx, p)
    }
}
operation!(AcceptRules: Exactly => Detail, "pulls.accept_rules", "Accept change to rules", "Accepts what these exact commits do to code owners, critical paths, or the definitions of checks. For those who manage the repository.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for AcceptRules {
    fn run(tx: &mut Tx, i: Exactly) -> Result<Detail, Fault> {
        let mut p = exactly(tx, &i)?;
        tx.allow(Action::AcceptRuleChange, &p.scope())?;
        p.rules_accepted = Some(RulesAccepted { by: tx.actor().author(), head: p.head, at: tx.now() });
        save(tx, &mut p)?;
        tx.emit(&p.scope(), &p.subject(), &Accepted { pull: p.id, repo: p.repo.clone(), head: p.head })?;
        show(tx, p)
    }
}

operation!(TryMerge: Which => Detail, "pulls.try_merge", "Test with the latest version", "Puts the pull request together with its target branch as that is now, so that checks run on exactly what would land.");
impl Command for TryMerge {
    fn run(tx: &mut Tx, i: Which) -> Result<Detail, Fault> {
        let mut p = mine(tx, i.pull)?;
        if p.state.is_finished() {
            return Err(Fault::conflict("This pull request is finished, so there is nothing left to test."));
        }
        tx.as_system("commits of Plumbline's own, kept apart from every branch", |tx| change::refresh(tx, &mut p))?;
        save(tx, &mut p)?;
        show(tx, p)
    }
}

operation!(Merge: MergeIn => Detail, "pulls.merge", "Merge", "Merges a pull request into its branch, if nothing is missing any more. Where the branch has a merge queue, add it to that instead.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MergeIn {
    pub pull: u64,
    /// The last commit you looked at. Refused if there are newer ones.
    pub head: Oid,
    /// Merge without the approvals or evidence that are missing, for this reason. Only people whom
    /// the branch's rules name can do this. Checks cannot be skipped.
    #[serde(default)]
    pub bypass: Option<String>,
}
impl Command for Merge {
    fn run(tx: &mut Tx, i: MergeIn) -> Result<Detail, Fault> {
        let mut p = get(tx, i.pull)?;
        if p.head != i.head {
            return Err(Fault::conflict("There are newer commits. Look at them before you merge."));
        }
        // Who may not write is told that, and nothing else.
        if tx.level(&p.scope())? >= Level::Write {
            life::still_wanted(tx, &p)?;
        }
        let mut asking = Asking::default();
        let mut bypass = None;
        if let Some(reason) = i.bypass {
            if reason.trim().is_empty() {
                return Err(Fault::invalid(
                    "Give a reason for merging without what is missing. It is kept with the pull request.",
                ));
            }
            tx.allow(Action::AcceptRuleChange, &p.scope())?;
            asking.waived_by = Some(tx.actor().member.clone());
            bypass = Some(Bypass { by: tx.actor().author(), reason });
        }
        life::merge(tx, &mut p, &asking, bypass)?;
        show(tx, p)
    }
}

operation!(AutoMerge: AutoIn => Detail, "pulls.auto_merge", "Merge when ready", "Merges a pull request, or adds it to the merge queue, as soon as nothing is missing any more. New commits do not stop it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AutoIn {
    pub pull: u64,
    /// `false` to take it back. It then waits for a person, whatever a policy says.
    pub on: bool,
}
impl Command for AutoMerge {
    fn run(tx: &mut Tx, i: AutoIn) -> Result<Detail, Fault> {
        let mut p = if i.on { get(tx, i.pull)? } else { mine(tx, i.pull)? };
        if i.on {
            code::fix::require_write(tx, &p.repo)?;
            life::still_wanted(tx, &p)?;
            if !matches!(p.state, State::Open) {
                return Err(Fault::conflict(
                    "Only an open pull request can merge once it is ready. Mark a draft ready first.",
                ));
            }
        }
        p.auto = i.on.then(|| Auto { by: tx.actor().clone(), at: tx.now(), under: None });
        p.by_hand = !i.on;
        save(tx, &mut p)?;
        tx.emit(&p.scope(), &p.subject(), &crate::model::AutoMerge { pull: p.id, repo: p.repo.clone(), on: i.on })?;
        // It may be ready already, which the reaction to this has found by the time anyone looks.
        show(tx, p)
    }
}
