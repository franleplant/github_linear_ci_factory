//! Sending evidence in, looking at it, making it again, and the property catalog.

use crate::claims::{self, Done, Known, change};
use crate::format::{Counterexample, Ended, Exit, Format, Item};
use crate::intake::{New, check_name, links, load, take_in};
use crate::links::Behind;
use crate::model::*;
use crate::policy::RepoIn;
use crate::standing::{self, Judged, Pool, Shot};
use files::File;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SubmitIn {
    pub repo: String,
    /// The commit it was made from, as a full identifier, a branch or a tag.
    pub commit: String,
    pub format: Format,
    /// Files you uploaded: the output first, then what goes with it, such as recordings.
    pub files: Vec<String>,
    /// Where it was made, such as the name of a service.
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub link: Option<String>,
}
operation!(Submit: SubmitIn => Batch, "evidence.submit", "Send evidence", "Sends in what a tool printed about one version of the code. It is shown as reported, and only counts if the repository accepts reports from you.");
impl Command for Submit {
    fn run(tx: &mut Tx, i: SubmitIn) -> Result<Batch, Fault> {
        let l = links(tx)?;
        let repo = (l.repository)(tx, &i.repo)?.id;
        let scope = Scope::repo(&repo);
        tx.require(&scope, Level::Write)?;
        if i.files.is_empty() || i.files.len() > 200 {
            return Err(Fault::invalid("Send 1 to 200 files. Upload them first, with files.put."));
        }
        if let Some(l) = &i.link
            && !(l.starts_with("https://") || l.starts_with("http://"))
        {
            return Err(Fault::invalid("The link has to start with https://."));
        }
        let commit = (l.resolve)(tx, &repo, &i.commit)?;
        let mut files: Vec<File> = Vec::new();
        for f in &i.files {
            files.push(files::place(tx, f, &scope)?);
        }
        let by = tx.actor().author();
        tx.from_outside(|tx| {
            let hashes: Vec<&str> = files.iter().map(|f| f.hash.as_str()).collect();
            let origin = tx.origin(&scope, &hashes, None)?;
            let source = Provenance::Reported { from: i.from, link: i.link };
            take_in(tx, New { repo, commit, source, by, origin }, None, i.format, Exit::Unknown, files)
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Which {
    /// `batch.number`, as shown with the evidence.
    pub evidence: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Evidence {
    pub result: Shot,
    pub repo: String,
    /// The output it was read from and what came with it.
    pub files: Vec<File>,
    /// The claims it is linked to in this repository.
    pub claims: Vec<Shows>,
    pub kept_for: Option<String>,
}
/// A claim that a check is linked to.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ClaimShown")]
pub struct Shows {
    pub claim: Known,
    pub link: Match,
}
fn split(id: &str) -> Option<(&str, usize)> {
    let (b, n) = id.split_once('.')?;
    Some((b, n.parse().ok()?))
}
pub(crate) fn one(v: &View, id: &str) -> Result<(Batch, Item, String), Fault> {
    let none = || Fault::not_found("such evidence");
    let (batch, n) = split(id).ok_or_else(none)?;
    let b = v.get::<Batch>(&batch.to_owned())?.ok_or_else(none)?;
    let r = load(v, &b)?;
    let i = r.items.get(n).cloned().ok_or_else(none)?;
    let check = check_name(&r, &i.name);
    Ok((b, i, check))
}
operation!(Get: Which => Evidence, "evidence.get", "Piece of evidence", "Everything about one result: what was checked, how it ended, its limits and assumptions, and how to make it again.");
impl Query for Get {
    fn run(v: &View, i: Which) -> Result<Evidence, Fault> {
        let (b, _, check) = one(v, &i.evidence)?;
        // Seen by itself, evidence is about the version it was made from.
        let c = crate::links::Change {
            subject: String::new(),
            repo: b.repo.clone(),
            base: Some(b.commit),
            head: b.commit,
            target: None,
            together: None,
            stage: crate::links::Stage::Proposed,
            producers: vec![],
            open: false,
        };
        let pool = Pool::open(v, &c)?;
        let result = pool.shot(&b.id, &i.evidence, &check)?.ok_or_else(|| Fault::not_found("such evidence"))?;
        let mut files = Vec::new();
        for f in &b.files {
            files.extend(v.get::<File>(f)?);
        }
        let mut claims = Vec::new();
        for link in v.by::<Match>("check", &(&b.repo, &check), None, 100)?.items {
            match claims::find(v, &b.repo, &link.claim) {
                Ok(claim) => claims.push(Shows { claim, link }),
                // Such as a criterion of a ticket that this reader may not see.
                Err(Fault::Refused(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(Evidence { result, files, claims, kept_for: b.kept_for, repo: b.repo })
    }
}

/// A page that a repository brings along to show some of its evidence.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CustomView")]
pub struct Custom {
    /// The file it is in, on the main branch.
    pub path: String,
    pub html: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CustomOut {
    pub view: Option<Custom>,
    /// The files it could be in, first the one that wins.
    pub looked_for: Vec<String>,
}
/// Large enough for a report with its scripts inside.
const LARGEST_VIEW: usize = 1_000_000;
operation!(CustomView: Which => CustomOut, "evidence.custom_view", "Custom view of evidence", "The page that a repository itself has for this tool or kind of evidence, in .forge/views on its main branch. It is shown shut off from everything but the evidence.");
impl Query for CustomView {
    fn run(v: &View, i: Which) -> Result<CustomOut, Fault> {
        let (b, item, _) = one(v, &i.evidence)?;
        let kind = serde_json::to_value(item.kind)?;
        let tool: String = b.tool.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
        let names = [tool.as_str(), kind.as_str().unwrap_or_default()];
        let looked_for: Vec<String> = names.iter().map(|n| format!(".forge/views/{n}.html")).collect();
        let l = links(v)?;
        // The main branch says how evidence is shown, and not the change that the evidence is about.
        let Some(head) = (l.repository)(v, &b.repo)?.head else { return Ok(CustomOut { view: None, looked_for }) };
        let code = (l.code)(v, &b.repo)?;
        let damaged = crate::intake::damaged;
        let tree = code.commit(head).map_err(damaged)?.tree;
        for path in &looked_for {
            let Some(e) = objects::walk::at_path(&&*code, tree, path).map_err(damaged)? else { continue };
            let html = code.blob(e.id).map_err(damaged)?;
            if html.len() > LARGEST_VIEW {
                return Err(Fault::conflict(format!(
                    "{path} is larger than 1 MB, so it is not shown. Make it smaller."
                )));
            }
            let html = String::from_utf8_lossy(&html).into_owned();
            return Ok(CustomOut { view: Some(Custom { path: path.clone(), html }), looked_for });
        }
        Ok(CustomOut { view: None, looked_for })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    pub repo: String,
    /// Only for this commit, branch or tag.
    #[serde(default)]
    pub commit: Option<String>,
    #[serde(default)]
    pub after: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListOut {
    pub batches: Vec<Batch>,
    /// Pass as `after` for the next page.
    pub next: Option<String>,
}
operation!(List: ListIn => ListOut, "evidence.list", "Evidence of a repository", "What tools said about a repository's versions, newest first.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<ListOut, Fault> {
        let l = links(v)?;
        let repo = (l.repository)(v, &i.repo)?.id;
        let after = i.after.as_deref();
        let p = match &i.commit {
            Some(c) => {
                let c = (l.resolve)(v, &repo, c)?;
                v.by::<Batch>("commit", &(&repo, c.to_string()), after, 50)?
            }
            None => v.by::<Batch>("repo", &(&repo,), after, 50)?,
        };
        Ok(ListOut { batches: p.items, next: p.next })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AboutIn {
    /// `run:ID`, `ticket:ID`, `deployment:ID`, `preview:ID` or `release:REPOSITORY/ID`.
    pub of: String,
}
/// How claims stand on one pull request. For a ticket, only those that are its criteria.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ClaimsOfChange")]
pub struct Showing {
    /// Such as `pull:12`.
    pub on: String,
    pub repo: String,
    /// One sentence about all of these claims.
    pub summary: String,
    pub claims: Vec<crate::standing::Judged>,
    /// Claims of tickets that you cannot see. They count all the same.
    pub claims_not_shown: u32,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AboutOut {
    /// What the tools of a run said, in order.
    pub reports: Vec<Batch>,
    /// The pull requests behind it, each with what shows its claims. For a ticket, those that address it.
    pub changes: Vec<Showing>,
    /// How many more pull requests are in it. Open them for their evidence.
    pub changes_not_shown: u32,
}
operation!(About: AboutIn => AboutOut, "evidence.about", "Evidence behind something", "What a run produced as evidence, how the acceptance criteria of a ticket stand on the pull requests that address it, or what shows the claims of the pull requests in a deployment, preview or release.");
impl Query for About {
    fn run(v: &View, i: AboutIn) -> Result<AboutOut, Fault> {
        const MANY: usize = 100;
        if let Some(run) = i.of.strip_prefix("run:") {
            let reports = v.by::<Batch>("run", &(run,), None, MANY)?.items;
            return Ok(AboutOut { reports, changes: vec![], changes_not_shown: 0 });
        }
        let Some(ticket) = i.of.strip_prefix("ticket:") else {
            return match (links(v)?.behind)(v, &i.of)? {
                Some(b) => behind(v, b, MANY),
                None => Err(Fault::invalid(
                    "Name it with its kind: `run:ID`, `ticket:ID`, `deployment:ID`, `preview:ID` or `release:REPOSITORY/ID`. For a pull request, use evidence.view.",
                )),
            };
        };
        let mut changes = Vec::new();
        for on in (links(v)?.addressing)(v, ticket)? {
            let c = change(v, &on)?;
            let pool = Pool::open(v, &c)?;
            let of = |k: &Known| matches!(&k.from, Basis::Ticket { ticket: t, .. } if t == ticket);
            let mut claims = Vec::new();
            for known in claims::of_change(v, &c, &[])?.into_iter().filter(of) {
                claims.push(crate::standing::judge(v, &pool, known)?);
            }
            let summary = crate::standing::summary(&claims, 0);
            changes.push(Showing { on, repo: c.repo.clone(), summary, claims, claims_not_shown: 0 });
        }
        Ok(AboutOut { reports: vec![], changes, changes_not_shown: 0 })
    }
}
/// The evidence of what something was made from. Judging a change reads all that ran on it, so only
/// the first few are.
fn behind(v: &View, b: Behind, many: usize) -> Result<AboutOut, Fault> {
    const FEW: usize = 10;
    let mut reports = Vec::new();
    for run in &b.runs {
        reports.extend(v.by::<Batch>("run", &(run,), None, many)?.items);
    }
    let mut changes = Vec::new();
    for on in b.changes.iter().take(FEW) {
        let c = change(v, on)?;
        let pool = Pool::open(v, &c)?;
        let paths = crate::standing::paths(&pool)?;
        let claims = crate::standing::of(v, &pool, &paths)?;
        let claims_not_shown = crate::standing::hidden(v, &c, &paths)?;
        let summary = crate::standing::summary(&claims, claims_not_shown);
        changes.push(Showing { on: on.clone(), repo: c.repo.clone(), summary, claims, claims_not_shown });
    }
    Ok(AboutOut { reports, changes_not_shown: b.changes.len().saturating_sub(FEW) as u32, changes })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ResultsIn {
    /// As in the list of a repository's evidence.
    pub report: String,
    /// How many results to pass over.
    #[serde(default)]
    pub from: u32,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ResultsOut {
    pub report: Batch,
    /// Failed ones first.
    pub results: Vec<crate::page::Other>,
    pub next: Option<u32>,
}
operation!(Results: ResultsIn => ResultsOut, "evidence.results", "Results of one report", "Each result in what a tool said, the failed ones first.");
impl Query for Results {
    fn run(v: &View, i: ResultsIn) -> Result<ResultsOut, Fault> {
        const PAGE: usize = 100;
        let b = v.get::<Batch>(&i.report)?.ok_or_else(|| Fault::not_found("such report"))?;
        let r = load(v, &b)?;
        let mut all: Vec<_> = (0..r.items.len()).map(|n| crate::page::brief(&b, &r, n, true)).collect();
        all.sort_by_key(|o| match o.ended {
            Ended::Failed => 0,
            Ended::Undecided => 1,
            Ended::Passed => 2,
        });
        let from = (i.from as usize).min(all.len());
        let next = (from + PAGE < all.len()).then_some((from + PAGE) as u32);
        Ok(ResultsOut { report: b, results: all.into_iter().skip(from).take(PAGE).collect(), next })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Repeated {
    pub run: String,
}
operation!(Repeat: Which => Repeated, "evidence.repeat", "Make evidence again", "Runs the step that made this evidence again, on the same contents. If it says something else, both are shown and the evidence counts as inconsistent.");
impl Command for Repeat {
    fn run(tx: &mut Tx, i: Which) -> Result<Repeated, Fault> {
        let (b, _, _) = one(tx, &i.evidence)?;
        tx.allow(Action::StartWorkflow, &b.scope())?;
        match &b.source {
            Provenance::Run(m) => Ok(Repeated { run: (links(tx)?.repeat)(tx, &m.run, &m.step)? }),
            Provenance::Reported { .. } => Err(Fault::conflict(
                "This was sent in from elsewhere, so it can only be made again there. Its output and origin are shown with it.",
            )),
        }
    }
}

/// A failing case as text that anyone can follow.
fn told(c: &Counterexample) -> String {
    let mut out = String::new();
    for (n, s) in c.steps.iter().enumerate() {
        let _ = write!(out, "{}. {}", n + 1, s.action);
        for ch in &s.changes {
            let _ = match &ch.before {
                Some(b) => write!(out, "\n   - {}: {b} → {}", ch.name, ch.after),
                None => write!(out, "\n   - {} = {}", ch.name, ch.after),
            };
        }
        out.push('\n');
        if c.broke_at == Some(n) {
            out.push_str("   **Here it no longer held.**\n");
        }
    }
    if let Some(n) = c.repeats_from {
        let _ = writeln!(out, "Then it goes back to step {} and repeats forever.", n + 1);
    }
    out
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Opened {
    pub ticket: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TicketIn {
    pub evidence: String,
    /// The team that should look at it.
    pub team: String,
}
operation!(OpenTicket: TicketIn => Opened, "evidence.open_ticket", "Open ticket for failing case", "Opens a ticket with the steps that lead to the failure and how to repeat it.");
impl Command for OpenTicket {
    fn run(tx: &mut Tx, i: TicketIn) -> Result<Opened, Fault> {
        let (b, item, check) = one(tx, &i.evidence)?;
        if item.ended != Ended::Failed {
            return Err(Fault::conflict("This did not fail, so there is no failing case to open a ticket for."));
        }
        let mut text = format!("`{check}` fails at commit {}.\n", b.commit.short());
        if let Some(w) = &item.why {
            let _ = write!(text, "\n```\n{w}\n```\n");
        }
        if let Some(c) = &item.counterexample {
            let _ = write!(text, "\n{}", told(c));
            if let Some(r) = &c.replay {
                let _ = write!(text, "\nTo repeat it:\n\n```\n{r}\n```\n");
            }
        }
        if let Provenance::Run(m) = &b.source {
            let _ = write!(text, "\nIt ran as:\n\n```\n{}\n```\n", m.command);
        }
        if let Some(s) = &item.seed {
            let _ = write!(text, "\nSeed: `{s}`\n");
        }
        let _ = write!(text, "\nEvidence: {}\n", i.evidence);
        let name: String = item.name.chars().take(200).collect();
        Ok(Opened { ticket: (links(tx)?.ticket)(tx, &i.team, &b.repo, &format!("{name} fails"), &text)? })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CatalogProperty")]
pub struct Property {
    #[serde(flatten)]
    pub now: Judged,
    /// How it stood on the main branch, newest first.
    pub history: Vec<Point>,
    /// It was better supported before.
    pub weaker: bool,
    /// Something was linked to it and gives no current result any more.
    pub stopped: bool,
}
/// A claim that no longer counts, with who said so and why.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WithdrawnClaim")]
pub struct Withdrawn {
    pub claim: Known,
    pub said: Said,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Catalog {
    pub repo: String,
    pub commit: Option<objects::Oid>,
    pub summary: String,
    pub properties: Vec<Property>,
    pub withdrawn: Vec<Withdrawn>,
}
operation!(Properties: RepoIn => Catalog, "evidence.properties", "Property catalog", "What a repository says always holds, how strongly each is supported on the main branch, and what weakened or is no longer checked.");
impl Query for Properties {
    fn run(v: &View, i: RepoIn) -> Result<Catalog, Fault> {
        let repo = (links(v)?.repository)(v, &i.repo)?.id;
        let all: Vec<Claim> = v.list::<Claim>(&(&repo,), None, usize::MAX)?.items;
        let standing: Vec<Known> = all.into_iter().filter(|c| c.on().is_none()).map(Known::from).collect();
        let main = standing::main(v, &repo)?;
        let mut out = Catalog {
            repo: repo.clone(),
            commit: main.as_ref().map(|m| m.head),
            summary: String::new(),
            properties: vec![],
            withdrawn: vec![],
        };
        let pool = main.as_ref().map(|m| Pool::open(v, m)).transpose()?;
        for k in standing {
            let state = claims::state(v, &repo, &k.id)?;
            if let Some(w) = state.withdrawn {
                out.withdrawn.push(Withdrawn { claim: k, said: w });
                continue;
            }
            let Some(pool) = &pool else { continue };
            let history = v.list::<Point>(&(&repo, &k.id), None, 50)?.items;
            let now = standing::judge(v, pool, k)?;
            let is = now.standing;
            let better = |p: &Point| (p.standing.supported && !is.supported) || p.standing.strength > is.strength;
            // A failure is worse than weaker.
            let weaker = !is.failing && history.iter().any(better);
            let current = now.support.iter().any(|s| s.result.as_ref().is_some_and(|r| r.current));
            let ever = now.support.iter().any(|s| s.result.is_some()) || history.iter().any(|p| p.standing.supported);
            out.properties.push(Property {
                stopped: ever && !current && now.reviews.iter().all(|r| !r.counts),
                now,
                history,
                weaker,
            });
        }
        let judged: Vec<Judged> = out.properties.iter().map(|p| p.now.clone()).collect();
        out.summary = if judged.is_empty() {
            "This repository does not say yet what should always hold.".into()
        } else {
            standing::summary(&judged, 0)
        };
        out.properties.sort_by_key(|p| {
            let s = p.now.standing;
            (!s.failing, !p.weaker, !p.stopped, s.supported)
        });
        Ok(out)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HistoryIn {
    pub claim: String,
    /// Only needed for a claim that comes from a ticket, which can stand differently in each repository.
    #[serde(default)]
    pub repo: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PastStanding {
    #[serde(flatten)]
    pub point: Point,
    /// The pull request that brought the code it is about, such as `pull:12`.
    pub pull: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct History {
    pub repo: String,
    pub claim: Known,
    pub state: State,
    /// How it stood on the main branch, newest first.
    pub points: Vec<PastStanding>,
    /// What happened to it, newest first.
    pub events: Vec<kernel::tx::Happened>,
}
operation!(ClaimHistory: HistoryIn => History, "evidence.claim_history", "Claim history", "How a claim stood on the main branch over time, and what people and agents did with it.");
impl Query for ClaimHistory {
    fn run(v: &View, i: HistoryIn) -> Result<History, Fault> {
        let repo = match &i.repo {
            Some(r) => (links(v)?.repository)(v, r)?.id,
            None => {
                let found = v.by::<Claim>("id", &(&i.claim,), None, 1)?.items.into_iter().next();
                found
                    .ok_or_else(|| Fault::not_found("such claim. If it comes from a ticket, name the repository too"))?
                    .repo
            }
        };
        let claim = claims::find(v, &repo, &i.claim)?;
        let past = v.list::<Point>(&(&repo, &claim.id), None, 200)?.items.into_iter();
        let points = past.map(|point| {
            let pull = (links(v)?.landed)(v, &repo, point.commit)?;
            Ok(PastStanding { point, pull })
        });
        Ok(History {
            repo: repo.clone(),
            state: claims::state(v, &repo, &claim.id)?,
            points: points.collect::<Result<_, Fault>>()?,
            events: v.history(&format!("claim:{}", claim.id), None, 200)?,
            claim,
        })
    }
}

/// Marks everything a merge relied on, for good (EV-25). For the area that merges.
pub fn merged(tx: &mut Tx, on: &str) -> Result<Done, Fault> {
    let c = change(tx, on)?;
    let shown = crate::policy::lacks(tx, &c, false, vec![])?.shown;
    crate::intake::keep(tx, on, &shown)?;
    Ok(Done {})
}
