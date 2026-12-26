//! Claims, and which checks are evidence for them (EV-3, EV-5, EV-22, EV-26).

use crate::intake::{links, sha};
use crate::links::Change;
use crate::model::*;
use crate::standing::{self, Pool, accepts_now};
use kernel::trust::Origin;
use kernel::*;
use objects::names;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A claim, wherever it is kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ClaimText")]
pub struct Known {
    pub id: String,
    pub text: String,
    pub from: Basis,
    /// Whoever added it. Absent for a ticket's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Author>,
}
impl From<Claim> for Known {
    fn from(c: Claim) -> Self {
        Known { id: c.id, text: c.text, from: c.from, by: Some(c.by) }
    }
}
pub(crate) fn of_ticket(ticket: &str, criterion: &str, text: String) -> Known {
    let from = Basis::Ticket { ticket: ticket.into(), criterion: criterion.into() };
    Known { id: format!("{ticket}-{criterion}"), text, from, by: None }
}

/// A claim of a repository or a ticket, by its identifier.
pub fn find(v: &View, repo: &str, id: &str) -> Result<Known, Fault> {
    if let Some(c) = v.get::<Claim>(&(repo.to_owned(), id.to_owned()))? {
        return Ok(c.into());
    }
    let none = || Fault::not_found("such claim in this repository");
    let (ticket, criterion) = id.rsplit_once('-').ok_or_else(none)?;
    let text = (links(v)?.criterion)(v, ticket, criterion)?.ok_or_else(none)?;
    Ok(of_ticket(ticket, criterion, text))
}
pub fn exists(v: &View, repo: &str, id: &str) -> Result<bool, Fault> {
    match find(v, repo, id) {
        Ok(_) => Ok(true),
        Err(Fault::Refused(_)) => Ok(false),
        Err(e) => Err(e),
    }
}
pub fn state(v: &View, repo: &str, claim: &str) -> Result<State, Fault> {
    let none = || State { repo: repo.into(), claim: claim.into(), ..Default::default() };
    Ok(v.get::<State>(&(repo.to_owned(), claim.to_owned()))?.unwrap_or_else(none))
}
pub fn covers(patterns: &[String], path: &str) -> bool {
    patterns.is_empty()
        || patterns.iter().any(|p| {
            let folder = p.trim_end_matches('/');
            names::matches(p, path) || path.strip_prefix(folder).is_some_and(|r| r.starts_with('/'))
        })
}
/// The claims a change has to answer to: of its tickets, of the repository where it touches what
/// they are about, of its author, and of its reviewers.
pub fn of_change(v: &View, c: &Change, paths: &[String]) -> Result<Vec<Known>, Fault> {
    let mut out: Vec<Known> =
        (links(v)?.criteria)(v, &c.subject)?.into_iter().map(|t| of_ticket(&t.ticket, &t.id, t.text)).collect();
    out.extend(v.by::<Claim>("on", &(&c.subject,), None, usize::MAX)?.items.into_iter().map(Known::from));
    let whole = c.subject.starts_with("repo:");
    for s in v.list::<Claim>(&(&c.repo,), None, usize::MAX)?.items {
        if let Basis::Repository { paths: about } = &s.from
            && (whole || paths.iter().any(|p| covers(about, p)))
        {
            out.push(s.into());
        }
    }
    Ok(out)
}

/// Whether anyone linked a check to a criterion of a ticket, disputed it or withdrew it.
pub fn is_addressed(v: &View, repo: &str, ticket: &str, criterion: &str) -> Result<bool, Fault> {
    let id = format!("{ticket}-{criterion}");
    let s = state(v, repo, &id)?;
    let linked = !v.list::<Match>(&(repo, &id), None, 1)?.items.is_empty();
    Ok(linked || s.disputed.is_some() || s.withdrawn.is_some())
}

/// The change behind `pull:12`, `repo:app` for its main branch, or `compare:app:main...topic`.
pub fn change(v: &View, on: &str) -> Result<Change, Fault> {
    let l = links(v)?;
    if let Some(repo) = on.strip_prefix("repo:") {
        let empty = || Fault::conflict("Nothing has been pushed to this repository's main branch yet.");
        return standing::main(v, repo)?.ok_or_else(empty);
    }
    if let Some((repo, range)) = on.strip_prefix("compare:").and_then(|r| r.split_once(':')) {
        let r = (l.repository)(v, repo)?;
        let (from, to) = range.split_once("...").unwrap_or((r.default_branch.as_str(), range));
        let (from, head) = ((l.resolve)(v, &r.id, from)?, (l.resolve)(v, &r.id, to)?);
        let code = (l.code)(v, &r.id)?;
        let base = objects::walk::merge_bases(&&*code, from, head).map_err(crate::intake::damaged)?.first().copied();
        let subject = format!("compare:{}:{range}", r.id);
        return Ok(Change {
            subject,
            repo: r.id,
            base,
            head,
            target: Some(from),
            together: None,
            stage: crate::links::Stage::Proposed,
            producers: vec![],
            open: false,
        });
    }
    (l.change)(v, on)?.ok_or_else(|| Fault::not_found("pull request or comparison with this name"))
}

pub(crate) fn said(tx: &Tx, repo: &str, why: &str, needed: &str) -> Result<Said, Fault> {
    let why = why.trim();
    if !needed.is_empty() && why.is_empty() {
        return Err(Fault::invalid(needed));
    }
    if why.len() > 20_000 {
        return Err(Fault::invalid("This text is over 20,000 bytes. Shorten it, or link to a document."));
    }
    let origin = tx.origin(&Scope::repo(repo), &[why], None)?;
    Ok(Said { by: tx.actor().author(), at: tx.now(), why: why.into(), origin })
}
fn subject(claim: &str) -> String {
    format!("claim:{claim}")
}
/// Whether an agent and one of the others were added or changed by each other, or by the same agent,
/// directly or through others, or one of the others is the person who sponsors it. Then they are never
/// independent (PR-6).
pub(crate) fn related(v: &View, who: &str, others: &[String]) -> Result<bool, Fault> {
    v.as_system("who made an agent decides who is independent, and is not shown", |v| {
        if kernel::access::person_behind(v, who)?.is_some_and(|p| others.contains(&p)) {
            return Ok(true);
        }
        let makers = kernel::access::makers(v, who)?;
        for o in others {
            if !makers.is_disjoint(&kernel::access::makers(v, o)?) {
                return Ok(true);
            }
        }
        Ok(false)
    })
}
/// Whoever made a change, an agent of the same sponsor, or one that an agent among them added or
/// changed, cannot be the one to accept something about it (PR-6).
pub fn independent(v: &View, others: &[String]) -> Result<bool, Fault> {
    let me = &v.actor().member;
    if others.contains(me) {
        return Ok(false);
    }
    let sponsor = |id: &String| -> Result<Option<Subject>, Fault> {
        v.as_system("sponsors decide who is independent, and are not shown", |v| {
            Ok(v.get::<Member>(id)?.filter(Member::is_agent).and_then(|m| m.sponsor))
        })
    };
    if related(v, me, others)? {
        return Ok(false);
    }
    let Some(mine) = sponsor(me)? else { return Ok(true) };
    for o in others {
        let is_mine = match &mine {
            Subject::Member(m) => m == o,
            Subject::Team(t) => v.is_in_team(o, t)?,
        };
        if is_mine || sponsor(o)?.as_ref() == Some(&mine) {
            return Ok(false);
        }
    }
    Ok(true)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Done {}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AddIn {
    /// The pull request it is about, such as `pull:12`. Leave it out for a claim that the
    /// repository says always holds.
    #[serde(default)]
    pub on: Option<String>,
    /// The repository, for a claim that always holds.
    #[serde(default)]
    pub repo: Option<String>,
    /// One sentence that can be true or false, such as "A refund never exceeds what was paid".
    pub text: String,
    /// For a repository's claim: look at it for changes to these paths only.
    #[serde(default)]
    pub paths: Vec<String>,
}
operation!(Add: AddIn => Claim, "evidence.add_claim", "Add claim", "Says something that should hold, for a pull request or always in a repository, so that evidence can be linked to it. If a ticket that the pull request finishes asks for the same in the same words, you get that claim, and there is still only one.");
fn words(text: &str) -> Result<String, Fault> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() || text.chars().count() > 500 {
        return Err(Fault::invalid("A claim is one sentence of at most 500 characters."));
    }
    Ok(text)
}
/// The claim of a change with these words, wherever it comes from. Saying it twice would let one of the two stand
/// there with nothing to show it.
fn said_before(v: &View, repo: &str, on: &str, text: &str) -> Result<Option<Known>, Fault> {
    let plain = |t: &str| t.trim_end_matches(['.', '!']).to_lowercase();
    for k in of_change(v, &change(v, on)?, &[])? {
        let of_this = !matches!(k.from, Basis::Repository { .. });
        if of_this && plain(&k.text) == plain(text) && state(v, repo, &k.id)?.withdrawn.is_none() {
            return Ok(Some(k));
        }
    }
    Ok(None)
}
impl Command for Add {
    fn run(tx: &mut Tx, i: AddIn) -> Result<Claim, Fault> {
        let me = tx.actor().member.clone();
        let (repo, from) = match (&i.on, &i.repo) {
            (Some(on), _) if !on.starts_with("repo:") => {
                let c = change(tx, on)?;
                tx.allow(Action::Comment, &Scope::repo(&c.repo))?;
                let on = c.subject;
                // Before there is a pull request, whoever says what a change should do is its author.
                let author = c.producers.is_empty() || c.producers.contains(&me);
                (c.repo, if author { Basis::Author { on } } else { Basis::Reviewer { on } })
            }
            (None, Some(r)) => {
                let r = (links(tx)?.repository)(tx, r)?;
                tx.require(&Scope::repo(&r.id), Level::Write)?;
                (r.id, Basis::Repository { paths: i.paths })
            }
            _ => return Err(Fault::invalid("Give either `on`, for a pull request, or `repo`.")),
        };
        let text = words(&i.text)?;
        let origin = tx.origin(&Scope::repo(&repo), &[&text], None)?;
        if let Some(on) = &i.on
            && let Some(known) = said_before(tx, &repo, on, &text)?
        {
            return Ok(match tx.get::<Claim>(&(repo.clone(), known.id.clone()))? {
                Some(c) => c,
                None => Claim {
                    id: known.id,
                    repo,
                    text: known.text,
                    from: known.from,
                    by: tx.actor().author(),
                    at: tx.now(),
                    origin,
                },
            });
        }
        let c = Claim { id: tx.new_id(), repo, text, from, by: tx.actor().author(), at: tx.now(), origin };
        tx.as_system("commenting is enough to ask for a claim, which was checked", |tx| tx.put(&c))?;
        let e = ClaimAdded { repo: c.repo.clone(), claim: c.id.clone(), on: i.on };
        tx.emit(&c.scope(), &subject(&c.id), &e)?;
        standing::changed(tx, &c.repo, None)?;
        Ok(c)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EditIn {
    pub repo: String,
    pub claim: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub paths: Option<Vec<String>>,
}
operation!(Edit: EditIn => Claim, "evidence.edit_claim", "Edit claim", "Changes the words of a claim, or which paths it is about. Matches that were accepted for the old words have to be accepted again.");
impl Command for Edit {
    fn run(tx: &mut Tx, i: EditIn) -> Result<Claim, Fault> {
        let repo = (links(tx)?.repository)(tx, &i.repo)?.id;
        let mut c = tx.get::<Claim>(&(repo.clone(), i.claim.clone()))?.ok_or_else(|| {
            Fault::not_found(
                "claim with this identifier that is kept in a repository (a ticket's are edited on the ticket)",
            )
        })?;
        may_take_back(tx, &repo, &c.clone().into())?;
        if let Some(t) = i.text {
            c.text = words(&t)?;
            c.origin = tx.origin(&c.scope(), &[&c.text], Some(&c.origin))?;
        }
        if let (Some(p), Basis::Repository { paths }) = (i.paths, &mut c.from) {
            *paths = p;
        }
        tx.as_system("whether the actor may change it was decided above", |tx| tx.put(&c))?;
        tx.emit(&c.scope(), &subject(&c.id), &ClaimEdited { repo: repo.clone(), claim: c.id.clone() })?;
        standing::changed(tx, &repo, None)?;
        Ok(c)
    }
}
/// The source of a claim, or someone who manages the repository (EV-3).
fn may_take_back(tx: &Tx, repo: &str, c: &Known) -> Result<(), Fault> {
    let mine =
        c.by.as_ref().is_some_and(|b| b.member == tx.actor().member) && !matches!(c.from, Basis::Repository { .. });
    if mine { Ok(()) } else { tx.require(&Scope::repo(repo), Level::Manage) }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReasonIn {
    pub repo: String,
    pub claim: String,
    pub why: String,
    /// Takes it back.
    #[serde(default)]
    pub undo: bool,
}
operation!(Withdraw: ReasonIn => State, "evidence.withdraw_claim", "Withdraw claim", "Stops counting a claim, with a reason that stays on record. For whoever it came from, or someone who manages the repository.");
impl Command for Withdraw {
    fn run(tx: &mut Tx, i: ReasonIn) -> Result<State, Fault> {
        let repo = (links(tx)?.repository)(tx, &i.repo)?.id;
        let c = find(tx, &repo, &i.claim)?;
        may_take_back(tx, &repo, &c)?;
        let mut s = state(tx, &repo, &c.id)?;
        s.withdrawn = if i.undo { None } else { Some(said(tx, &repo, &i.why, "Say why it no longer counts.")?) };
        tx.as_system("whether the actor may withdraw it was decided above", |tx| tx.put(&s))?;
        if !i.undo {
            settle(tx, &mut s, false)?;
        }
        let e = ClaimWithdrawn { repo: repo.clone(), claim: c.id.clone(), withdrawn: !i.undo };
        tx.emit(&s.scope(), &subject(&c.id), &e)?;
        standing::changed(tx, &repo, None)?;
        Ok(s)
    }
}
operation!(Dispute: ReasonIn => State, "evidence.dispute_claim", "Dispute claim", "Says that a claim is wrong or does not belong here. Everyone sees it, and the claim still counts until whoever it came from withdraws it.");
impl Command for Dispute {
    fn run(tx: &mut Tx, i: ReasonIn) -> Result<State, Fault> {
        let repo = (links(tx)?.repository)(tx, &i.repo)?.id;
        let c = find(tx, &repo, &i.claim)?;
        tx.allow(Action::Comment, &Scope::repo(&repo))?;
        let mut s = state(tx, &repo, &c.id)?;
        s.disputed = if i.undo { None } else { Some(said(tx, &repo, &i.why, "Say what is wrong with it.")?) };
        tx.as_system("commenting is enough, which was checked", |tx| tx.put(&s))?;
        let e = ClaimDisputed { repo: repo.clone(), claim: c.id.clone(), disputed: !i.undo };
        tx.emit(&s.scope(), &subject(&c.id), &e)?;
        standing::changed(tx, &repo, None)?;
        Ok(s)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AskIn {
    pub repo: String,
    pub claim: String,
    pub at_least: Strength,
    /// What is missing, for whoever supplies it.
    pub why: String,
    /// A person or agent who should supply it.
    #[serde(default)]
    pub assignee: Option<String>,
    /// The change it is asked for on.
    #[serde(default)]
    pub on: Option<String>,
}
operation!(Ask: AskIn => State, "evidence.ask", "Ask for stronger evidence", "Asks for a claim to be supported more strongly, and can name a person or agent to supply it. It shows on the claim until the evidence is there.");
impl Command for Ask {
    fn run(tx: &mut Tx, i: AskIn) -> Result<State, Fault> {
        let repo = (links(tx)?.repository)(tx, &i.repo)?.id;
        let c = find(tx, &repo, &i.claim)?;
        tx.allow(Action::Comment, &Scope::repo(&repo))?;
        if let Some(a) = &i.assignee
            && !tx.get::<Member>(a)?.is_some_and(|m| m.active)
        {
            return Err(Fault::not_found("such active member"));
        }
        if let Some(a) = &i.assignee
            && tx.get::<Member>(a)?.is_some_and(|m| m.is_agent())
            && tx.level(&Scope::repo(&repo))? < Level::Write
        {
            return Err(Fault::refuse(
                kernel::op::RefusalCode::Forbidden,
                "Asking an agent starts its work, and that needs write access to the repository. Ask a person, or leave out who should supply it.",
            ));
        }
        if let Some(on) = &i.on
            && change(tx, on)?.repo != repo
        {
            return Err(Fault::invalid(
                "That change is in another repository than the claim. Name one of this repository.",
            ));
        }
        let mut s = state(tx, &repo, &c.id)?;
        settle(tx, &mut s, false)?;
        let said = said(tx, &repo, &i.why, "Say what is missing.")?;
        s.wanted = Some(Wanted {
            at_least: i.at_least,
            said,
            assignee: i.assignee.clone(),
            on: i.on.clone(),
            run: None,
            not_started: None,
        });
        tx.as_system("commenting is enough, which was checked", |tx| tx.put(&s))?;
        let e = EvidenceWanted { repo, claim: c.id.clone(), at_least: i.at_least, assignee: i.assignee, on: i.on };
        tx.emit(&s.scope(), &subject(&c.id), &e)?;
        Ok(s)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct StopAskingIn {
    pub repo: String,
    pub claim: String,
}
operation!(StopAsking: StopAskingIn => State, "evidence.stop_asking", "Stop asking for stronger evidence", "Takes back that stronger evidence is asked for. For whoever asked, or someone who manages the repository. An agent that works on it already goes on until its run is stopped.");
impl Command for StopAsking {
    fn run(tx: &mut Tx, i: StopAskingIn) -> Result<State, Fault> {
        let repo = (links(tx)?.repository)(tx, &i.repo)?.id;
        let c = find(tx, &repo, &i.claim)?;
        let mut s = state(tx, &repo, &c.id)?;
        let Some(w) = &s.wanted else {
            return Err(Fault::conflict(
                "Nobody asks for stronger evidence for this claim, so there is nothing to take back.",
            ));
        };
        if w.said.by.member != tx.actor().member {
            tx.require(&Scope::repo(&repo), Level::Manage)?;
        }
        settle(tx, &mut s, false)?;
        Ok(s)
    }
}

/// What was asked for is there, or is not asked for any more.
fn settle(tx: &mut Tx, s: &mut State, supplied: bool) -> Result<(), Fault> {
    let Some(w) = s.wanted.take() else { return Ok(()) };
    tx.as_system("whoever changes this was checked, or it follows from what ran", |tx| tx.put(&*s))?;
    let e = EvidenceSettled { repo: s.repo.clone(), claim: s.claim.clone(), on: w.on, supplied };
    tx.emit(&s.scope(), &subject(&s.claim), &e)
}
/// Settles what was asked for wherever a claim is now supported as strongly as someone wanted.
pub(crate) fn settle_supplied(tx: &mut Tx, repo: &str) -> Result<(), Fault> {
    for mut s in tx.list::<State>(&(repo,), None, usize::MAX)?.items {
        let Some(w) = &s.wanted else { continue };
        let on = w.on.clone().unwrap_or_else(|| format!("repo:{repo}"));
        // The change, the claim or its ticket can be gone. Then there is nothing to look at.
        let found = change(tx, &on).and_then(|on| Ok((on, find(tx, repo, &s.claim)?)));
        let (on, claim) = match found {
            Err(Fault::Refused(_)) => continue,
            found => found?,
        };
        let now = standing::judge(tx, &standing::Pool::open(tx, &on)?, claim)?;
        // A test that passes without the change too is what they had, and not what they asked for.
        if now.standing.supported && now.standing.strength >= w.at_least && !now.idle {
            settle(tx, &mut s, true)?;
        }
    }
    Ok(())
}

/// Evidence that someone asked for, for whoever starts an agent on it.
pub struct Asked {
    pub wanted: Wanted,
    /// The words of the claim.
    pub text: String,
    pub from: Basis,
    /// Some of it came from outside. What a ticket says is for the caller to look at.
    pub untrusted: bool,
}
pub fn asked(v: &View, repo: &str, claim: &str) -> Result<Option<Asked>, Fault> {
    let s = state(v, repo, claim)?;
    let Some(wanted) = s.wanted.filter(|_| s.withdrawn.is_none()) else { return Ok(None) };
    let c = find(v, repo, claim)?;
    let kept = v.get::<Claim>(&(repo.to_owned(), claim.to_owned()))?;
    let untrusted = wanted.said.origin.untrusted.is_some() || kept.is_some_and(|c| c.origin.untrusted.is_some());
    Ok(Some(Asked { wanted, text: c.text, from: c.from, untrusted }))
}
/// Notes the run of the agent that was asked, or why it did not start.
pub fn taken_up(tx: &mut Tx, repo: &str, claim: &str, run: Result<String, String>) -> Result<(), Fault> {
    let mut s = state(tx, repo, claim)?;
    let Some(w) = &mut s.wanted else { return Ok(()) };
    match run {
        Ok(run) => w.run = Some(run),
        Err(why) => w.not_started = Some(why),
    }
    tx.as_system("whoever asked was checked", |tx| tx.put(&s))
}

/// Records that a check is evidence for a claim. The caller decided that this may be said.
#[allow(clippy::too_many_arguments)]
pub(crate) fn link(
    tx: &mut Tx,
    repo: &str,
    claim: &str,
    check: &str,
    reading: String,
    model: bool,
    tied_by: Vec<String>,
    origin: Origin,
    by: &Author,
) -> Result<Match, Fault> {
    let key = (repo.to_owned(), claim.to_owned(), check.to_owned());
    let accepted = tx.get::<Match>(&key)?.and_then(|m| m.accepted);
    let m = Match {
        repo: repo.into(),
        claim: claim.into(),
        check: check.into(),
        reading,
        model,
        tied_by,
        by: by.clone(),
        at: tx.now(),
        origin,
        // It only holds while everything it was given for is the same.
        accepted,
    };
    tx.put(&m)?;
    // So that results from before the link are found too.
    for name in m.tied_by.iter().chain([&m.check]) {
        if !tx.list::<Seen>(&(repo, name), None, 1)?.items.is_empty() {
            continue;
        }
        for b in tx.by::<Batch>("repo", &(repo,), None, 200)?.items {
            let report = crate::intake::load(tx, &b)?;
            if report.items.iter().any(|i| crate::intake::check_name(&report, &i.name) == *name) {
                tx.put(&Seen { repo: repo.into(), check: name.clone(), seq: b.seq, batch: b.id })?;
            }
        }
    }
    tx.emit(&m.scope(), &subject(claim), &MatchProposed { repo: repo.into(), claim: claim.into() })?;
    Ok(m)
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LinkIn {
    pub repo: String,
    pub claim: String,
    /// The tool and what it calls the check, such as `Kani/proofs::a_cap_holds`, as evidence
    /// shows it.
    pub check: String,
    /// What the check states, in plain language, for whoever reviews it.
    pub reading: String,
    /// It is about a model, and not about the code itself.
    #[serde(default)]
    pub model: bool,
    /// Checks that run the code against the model.
    #[serde(default)]
    pub tied_by: Vec<String>,
}
operation!(Link: LinkIn => Match, "evidence.link", "Link check to claim", "Says that a check is evidence for a claim, with what it states in plain language. Someone who did not work on the change then confirms that it fits.");
impl Command for Link {
    fn run(tx: &mut Tx, i: LinkIn) -> Result<Match, Fault> {
        let repo = (links(tx)?.repository)(tx, &i.repo)?.id;
        let c = find(tx, &repo, &i.claim)?;
        tx.require(&Scope::repo(&repo), Level::Write)?;
        if !i.check.contains('/') || i.check.len() > 1000 {
            return Err(Fault::invalid("Name the check as evidence shows it: the tool, a slash, and the check."));
        }
        if i.reading.trim().is_empty() || i.reading.len() > 4000 {
            return Err(Fault::invalid("Say in plain language what the check states, in at most 4,000 bytes."));
        }
        let old = tx.get::<Match>(&(repo.clone(), c.id.clone(), i.check.clone()))?.map(|m| m.origin);
        let origin = tx.origin(&Scope::repo(&repo), &[&i.reading], old.as_ref())?;
        let me = tx.actor().author();
        let m = link(tx, &repo, &c.id, &i.check, i.reading.trim().into(), i.model, i.tied_by, origin, &me)?;
        standing::changed(tx, &repo, None)?;
        Ok(m)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UnlinkIn {
    pub repo: String,
    pub claim: String,
    pub check: String,
}
operation!(Unlink: UnlinkIn => Done, "evidence.unlink", "Unlink check from claim", "Says that a check is not evidence for a claim after all. The check and its results stay.");
impl Command for Unlink {
    fn run(tx: &mut Tx, i: UnlinkIn) -> Result<Done, Fault> {
        let repo = (links(tx)?.repository)(tx, &i.repo)?.id;
        let m = tx.get::<Match>(&(repo.clone(), i.claim, i.check))?.ok_or_else(|| Fault::not_found("such link"))?;
        tx.remove(&m)?;
        tx.emit(&m.scope(), &subject(&m.claim), &MatchRemoved { repo: repo.clone(), claim: m.claim.clone() })?;
        standing::changed(tx, &repo, None)?;
        Ok(Done {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AcceptIn {
    /// What you are looking at: a pull request such as `pull:12`, or `repo:NAME` for the main
    /// branch.
    pub on: String,
    pub claim: String,
    pub check: String,
    /// The statement you read, if you want to be sure that it has not changed since.
    #[serde(default)]
    pub statement: Option<String>,
}
operation!(AcceptMatch: AcceptIn => Match, "evidence.accept_match", "Confirm that it fits", "Says, after comparing the two, that what a check states is what the claim means. Not for whoever made the change or proposed the link. Changing either asks for it again.");
impl Command for AcceptMatch {
    fn run(tx: &mut Tx, i: AcceptIn) -> Result<Match, Fault> {
        if i.on.starts_with("compare:") {
            return Err(Fault::conflict(
                "Accept matches on a pull request or on the main branch, where it is known who made the change.",
            ));
        }
        let c = change(tx, &i.on)?;
        tx.allow(Action::Approve, &Scope::repo(&c.repo))?;
        let k = find(tx, &c.repo, &i.claim)?;
        let found = tx.get::<Match>(&(c.repo.clone(), k.id.clone(), i.check))?;
        let mut m = found.ok_or_else(|| Fault::not_found("such link between a check and this claim"))?;
        let others: Vec<String> = c.producers.iter().cloned().chain([m.by.member.clone()]).collect();
        if !independent(tx, &others)? {
            return Err(Fault::conflict(
                "Someone who took part in this change, or who proposed the link, cannot accept it. Nor can an agent of theirs. Ask another reviewer.",
            ));
        }
        let pool = Pool::open(tx, &c)?;
        let (of, shot) = accepts_now(&pool, &k.text, &m)?;
        let Some(shot) = shot else {
            return Err(Fault::conflict("This check has no result here yet, so there is nothing to compare."));
        };
        let states = shot.says.map(|s| s.text);
        if i.statement.is_some() && i.statement != states {
            return Err(Fault::conflict("The check states something else now. Read it again.").with(states));
        }
        m.accepted = Some(Accepted { by: tx.actor().author(), at: tx.now(), on: Some(c.subject.clone()), of });
        tx.put(&m)?;
        tx.emit(&m.scope(), &subject(&k.id), &MatchAccepted { repo: c.repo.clone(), claim: k.id.clone() })?;
        standing::changed(tx, &c.repo, None)?;
        Ok(m)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TakeBackIn {
    pub repo: String,
    pub claim: String,
    pub check: String,
}
operation!(TakeBackMatch: TakeBackIn => Match, "evidence.take_back_match", "Take back that it fits", "Takes back that a check matches a claim, whoever accepted it. The check stays linked, and someone can compare the two again.");
impl Command for TakeBackMatch {
    fn run(tx: &mut Tx, i: TakeBackIn) -> Result<Match, Fault> {
        let repo = (links(tx)?.repository)(tx, &i.repo)?.id;
        tx.allow(Action::Approve, &Scope::repo(&repo))?;
        let found = tx.get::<Match>(&(repo.clone(), i.claim, i.check))?;
        let mut m = found.ok_or_else(|| Fault::not_found("such link between a check and this claim"))?;
        if m.accepted.take().is_none() {
            return Err(Fault::conflict("Nobody has accepted this match, so there is nothing to take back."));
        }
        tx.put(&m)?;
        tx.emit(&m.scope(), &subject(&m.claim), &MatchTakenBack { repo: repo.clone(), claim: m.claim.clone() })?;
        standing::changed(tx, &repo, None)?;
        Ok(m)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReviewIn {
    pub on: String,
    pub claim: String,
    /// False if you found that it does not hold.
    pub holds: bool,
    /// What you looked at, and how.
    pub why: String,
}
operation!(Review: ReviewIn => Vouch, "evidence.review_claim", "Review claim", "Says that you examined this version and whether the claim holds. It counts as reviewed evidence, and not as more than that.");
impl Command for Review {
    fn run(tx: &mut Tx, i: ReviewIn) -> Result<Vouch, Fault> {
        let c = change(tx, &i.on)?;
        tx.allow(Action::Approve, &Scope::repo(&c.repo))?;
        let k = find(tx, &c.repo, &i.claim)?;
        let said = said(tx, &c.repo, &i.why, "Say what you looked at, so that others can judge it.")?;
        let tree = (links(tx)?.code)(tx, &c.repo)?.commit(c.head).map_err(crate::intake::damaged)?.tree;
        let v = Vouch {
            repo: c.repo.clone(),
            claim: k.id.clone(),
            id: tx.new_id(),
            tree,
            commit: c.head,
            holds: i.holds,
            said,
            of: sha(&[&k.text]),
        };
        tx.put(&v)?;
        let e = Reviewed { repo: c.repo.clone(), claim: k.id.clone(), holds: i.holds };
        tx.emit(&v.scope(), &subject(&k.id), &e)?;
        standing::changed(tx, &c.repo, None)?;
        Ok(v)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgainstIn {
    pub repo: String,
    pub claim: String,
    /// The evidence, as `batch.number` or the batch.
    pub evidence: String,
}
operation!(AcceptReport: AgainstIn => Done, "evidence.accept_report", "Accept report against claim", "Takes a failing result that was sent in as true. The claim is then shown as failing, whatever else supports it.");
impl Command for AcceptReport {
    fn run(tx: &mut Tx, i: AgainstIn) -> Result<Done, Fault> {
        let repo = (links(tx)?.repository)(tx, &i.repo)?.id;
        let k = find(tx, &repo, &i.claim)?;
        let batch = i.evidence.split('.').next().unwrap_or_default().to_owned();
        let b = tx.get::<Batch>(&batch)?.filter(|b| b.repo == repo && !b.ours());
        let b = b.ok_or_else(|| Fault::not_found("such report in this repository"))?;
        let a = Against {
            repo: repo.clone(),
            claim: k.id.clone(),
            batch: b.id.clone(),
            by: tx.actor().author(),
            at: tx.now(),
        };
        tx.put(&a)?;
        let e = ReportAccepted { repo: repo.clone(), claim: k.id.clone(), batch: b.id };
        tx.emit(&a.scope(), &subject(&k.id), &e)?;
        standing::changed(tx, &repo, None)?;
        Ok(Done {})
    }
}
