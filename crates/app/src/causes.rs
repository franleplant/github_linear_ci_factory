//! Which versions reached people before something was reported, and which change in them is the likely
//! cause. See `tickets::cause`.

use ::code::releases::Release;
use ::pulls::doubts::{self, DoubtKind};
use ::pulls::{Pull, State};
use kernel::*;
use std::collections::{BTreeMap, BTreeSet};
use tickets::cause::{Alike, Causes, SameGuess, Suspect, SuspectTouches, WentOut};
use tickets::customers::CustomerRequest;
use tickets::memory::stem;
use tickets::model::Ticket;
use workflows::in_code::Brought;

/// How many versions of one repository are shown, and of all.
const VERSIONS: usize = 3;
/// How many bytes of a description are compared.
const LONGEST: usize = 4000;
/// Repositories whose releases are looked at if the ticket names none.
const REPOSITORIES: usize = 50;
/// What merged so long before counts where nobody says when people got it, and so many changes of a repository.
const RECENT: u64 = 14 * 24 * 3_600_000;
const MERGED: usize = 50;
/// So many changes of a repository, and of an author, are looked through for the same guess, the open and the closed.
const LOOKED_AT: usize = 100;

pub fn causes() -> Causes {
    Causes { went_out, change, taken_back, same_guess, settled }
}

fn number(subject: &str) -> Option<u64> {
    subject.strip_prefix("pull:")?.parse().ok()
}
fn reverts(v: &View, pull: u64) -> Result<Vec<Pull>, Fault> {
    let mut all = v.by::<Pull>("reverts", &(pull,), None, 100)?.items;
    all.retain(|r| r.state != State::Closed);
    Ok(all)
}
/// With what became of it since.
fn suspect(v: &View, p: &Pull, critical: Vec<SuspectTouches>) -> Result<Suspect, Fault> {
    let back = reverts(v, p.id)?;
    let merged = back.iter().find(|r| r.landed.is_some());
    let revert = merged.or(back.first()).map(Pull::subject);
    Ok(Suspect {
        pull: p.subject(),
        title: p.title.clone(),
        by: Some(p.author.clone()),
        words: vec![],
        critical,
        assumed: assumed(v, p)?,
        let_in_by: p.landed.as_ref().map(|l| l.by.clone()),
        merged_at: p.landed.as_ref().map(|l| l.at),
        taken_back: merged.is_some(),
        can_revert: revert.is_none() && v.level(&p.scope())? >= Level::Write,
        revert,
    })
}
fn change(v: &View, pull: u64) -> Result<Option<Suspect>, Fault> {
    let found = v.get::<Pull>(&pull)?.filter(|p| p.landed.is_some());
    found.map(|p| suspect(v, &p, vec![])).transpose()
}
fn taken_back(v: &View, t: &Ticket) -> Result<Option<u64>, Fault> {
    let closers = tickets::links::closers(v, &t.id)?;
    let mut found = None;
    for id in closers.iter().filter_map(|p| p.id.parse::<u64>().ok()) {
        found = v.get::<Pull>(&id)?.filter(|p| p.state != State::Closed).and_then(|p| p.reverts).or(found);
    }
    Ok(found)
}
fn settled(v: &View, pull: u64) -> Result<Vec<String>, Fault> {
    let all = reverts(v, pull)?.into_iter().filter(|r| r.links_count);
    Ok(all.flat_map(|r| r.closes).collect())
}

/// What its author assumed and nobody confirmed or corrected, as far as the reader may know it.
fn assumed(v: &View, p: &Pull) -> Result<Vec<String>, Fault> {
    let known = doubts::all(v, p.id)?;
    let end = doubts::at_end(v, p, &known)?;
    let open = known.into_iter().filter(|d| d.kind == DoubtKind::Assumed && d.settled.is_none());
    Ok(open.map(|d| d.text).chain(end.assumed).collect())
}
fn same_guess(v: &View, pull: u64) -> Result<Alike, Fault> {
    let Some(p) = v.get::<Pull>(&pull)? else { return Ok(Alike::default()) };
    let guesses = assumed(v, &p)?;
    if guesses.is_empty() {
        return Ok(Alike::default());
    }
    let seen = resting_on(v, &p, &guesses, assumed)?;
    // What an agent said where the reader may know nothing of its run stays there, so only what stands on the other
    // change itself counts.
    let on_it = |v: &View, o: &Pull| {
        let open = doubts::all(v, o.id)?.into_iter();
        Ok(open.filter(|d| d.kind == DoubtKind::Assumed && d.settled.is_none()).map(|d| d.text).collect())
    };
    let all = v.as_system("only whether there are more", |v| resting_on(v, &p, &guesses, on_it))?;
    let mut more = false;
    for id in all.iter().filter_map(|g| number(&g.pull)) {
        if v.get::<Pull>(&id)?.is_none() {
            let place = v.as_system("whether it is private", |v| Ok(v.get::<Pull>(&id)?.map(|o| o.scope())))?;
            if let Some(place) = place {
                more |= !tickets::overlap::is_private(v, &place)?;
            }
        }
    }
    Ok(Alike { more, seen })
}
fn resting_on(
    v: &View,
    p: &Pull,
    guesses: &[String],
    assumed: impl Fn(&View, &Pull) -> Result<Vec<String>, Fault>,
) -> Result<Vec<SameGuess>, Fault> {
    let of = |text: &str| tickets::memory::words(text);
    let guesses: Vec<BTreeSet<String>> = guesses.iter().map(|g| of(g)).collect();
    let same = |text: &str| {
        let words = of(text);
        let b: Vec<&str> = words.iter().map(String::as_str).collect();
        guesses.iter().any(|g| rules::fleet::alike(&g.iter().map(String::as_str).collect::<Vec<_>>(), &b))
    };
    let mut near: BTreeMap<u64, Pull> = BTreeMap::new();
    for closed in [false, true] {
        let here = v.by::<Pull>("repo", &(&p.repo, closed), None, LOOKED_AT)?.items;
        let theirs = v.by::<Pull>("author", &(&p.author.member, closed), None, LOOKED_AT)?.items;
        near.extend(here.into_iter().chain(theirs).map(|o| (o.id, o)));
    }
    let mut found = Vec::new();
    for o in near.into_values().rev().filter(|o| o.id != p.id && o.state != State::Closed && o.reverts.is_none()) {
        let Some(text) = assumed(v, &o)?.into_iter().find(|a| same(a)) else { continue };
        // What is taken back already needs no second look.
        if reverts(v, o.id)?.iter().any(|r| r.landed.is_some()) {
            continue;
        }
        let merged = o.landed.is_some();
        found.push(SameGuess { pull: o.subject(), title: o.title, by: o.author, assumed: text, merged });
    }
    Ok(found)
}

/// Words that say nothing about what a text is about.
const EMPTY: [&str; 62] = [
    "about", "add", "after", "all", "also", "any", "anyone", "asked", "back", "been", "before", "but", "can", "cannot",
    "change", "could", "did", "do", "does", "every", "everyone", "get", "had", "have", "how", "if", "into", "its",
    "just", "make", "more", "morning", "new", "no", "now", "one", "only", "our", "out", "since", "so", "some",
    "someone", "than", "their", "them", "then", "there", "they", "too", "today", "two", "use", "was", "we", "were",
    "what", "who", "will", "would", "you", "your",
];
/// The words of a text that say what it is about, by the form in which they are compared.
fn words(text: &str) -> BTreeMap<String, String> {
    let known = tickets::memory::words(text);
    let lower = text.to_lowercase();
    let all = lower.split(|c: char| !c.is_alphanumeric());
    let all = all.filter(|w| w.chars().count() > 2 && !EMPTY.contains(w));
    let mut found = BTreeMap::new();
    for w in all {
        let form = stem(w);
        if known.contains(&form) {
            found.entry(form).or_insert_with(|| w.to_owned());
        }
    }
    found
}
fn beginning(text: &str) -> &str {
    let mut end = text.len().min(LONGEST);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}
/// What a change says about itself, with what it was asked for and the names of its critical files.
fn said_by(
    v: &View,
    p: &Pull,
    critical: &[SuspectTouches],
    assumed: &[String],
) -> Result<BTreeMap<String, String>, Fault> {
    let mut text = format!("{}\n{}", p.title, beginning(&p.description));
    for id in &p.closes {
        if let Some(t) = v.get::<Ticket>(id)? {
            text += &format!("\n{}\n{}", t.title, beginning(&t.description));
        }
    }
    for a in assumed {
        text += &format!("\n{}", beginning(a));
    }
    for c in critical {
        text += &format!("\n{}\n{}", c.path, c.reason.as_deref().unwrap_or_default());
    }
    Ok(words(&text))
}

/// What the ticket and those who reported it say.
fn reported(v: &View, t: &Ticket) -> Result<BTreeMap<String, String>, Fault> {
    let mut text = format!("{}\n{}", t.title, beginning(&t.description));
    for r in v.by::<CustomerRequest>("about", &(t.subject(),), None, 20)?.items {
        text += &format!("\n{}", beginning(&r.text));
    }
    Ok(words(&text))
}

/// The likely ones first: those with the most words in common, then those that touch critical code,
/// then the last merged.
fn rank(
    v: &View,
    report: &BTreeMap<String, String>,
    brings: Vec<(u64, Vec<SuspectTouches>)>,
) -> Result<Vec<Suspect>, Fault> {
    let mut all = Vec::new();
    for (id, critical) in brings {
        let Some(p) = v.get::<Pull>(&id)? else { continue };
        let at = p.landed.as_ref().map_or(0, |l| l.at);
        let s = suspect(v, &p, critical)?;
        let said = said_by(v, &p, &s.critical, &s.assumed)?;
        all.push((s, said, at));
    }
    // What most changes speak of tells none of them from the others.
    let mut common: BTreeMap<String, usize> = BTreeMap::new();
    for form in all.iter().flat_map(|(_, said, _)| said.keys()) {
        *common.entry(form.clone()).or_default() += 1;
    }
    let half = (all.len() / 2).max(1);
    for (s, said, _) in &mut all {
        let shared = report.iter().filter(|(form, _)| said.contains_key(*form) && common[*form] <= half);
        s.words = shared.map(|(_, word)| word.clone()).collect();
        // The guess that has to do with it is the one to read.
        s.assumed.sort_by_key(|a| std::cmp::Reverse(words(a).keys().filter(|form| report.contains_key(*form)).count()));
    }
    all.sort_by_key(|(s, _, at)| (std::cmp::Reverse((s.words.len(), !s.critical.is_empty(), *at)), number(&s.pull)));
    Ok(all.into_iter().map(|(s, _, _)| s).collect())
}
fn touched(b: &Brought) -> Vec<SuspectTouches> {
    b.because.iter().map(|t| SuspectTouches { path: t.path.clone(), reason: t.reason.clone() }).collect()
}

/// Whether it has to do with the ticket: its team works there, or a change speaks of the same.
fn is_near(v: &View, t: &Ticket, w: &WentOut) -> Result<bool, Fault> {
    if t.repositories.contains(&w.repo) || w.changes.iter().any(|c| !c.words.is_empty()) {
        return Ok(true);
    }
    for id in w.changes.iter().filter_map(|c| number(&c.pull)) {
        for closed in v.get::<Pull>(&id)?.map(|p| p.closes).unwrap_or_default() {
            if v.get::<Ticket>(&closed)?.is_some_and(|x| x.team == t.team) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// What merged lately in repositories where nothing is deployed or released from here, so that nobody knows when people
/// got it. If the ticket names none of them, only the newest changes of all are looked at, however many there are.
fn merged(
    v: &View,
    report: &BTreeMap<String, String>,
    (quiet, named): (&[String], bool),
    before: u64,
) -> Result<Vec<WentOut>, Fault> {
    let mut newest = Vec::new();
    if named {
        for repo in quiet {
            newest.extend(v.by::<Pull>("repo", &(repo, true), None, 4 * MERGED)?.items);
        }
    } else if !quiet.is_empty() {
        newest = v.by::<Pull>("all", &(true,), None, 4 * MERGED)?.items;
    }
    let mut by_repo: BTreeMap<String, Vec<(u64, u64)>> = BTreeMap::new();
    for p in newest.into_iter().filter(|p| quiet.contains(&p.repo)) {
        let Some(at) = p.landed.as_ref().map(|l| l.at) else { continue };
        let main = v.get::<::code::Repo>(&p.repo)?.is_some_and(|r| r.default_branch == p.into);
        if main && at <= before && at.saturating_add(RECENT) >= before {
            by_repo.entry(p.repo).or_default().push((at, p.id));
        }
    }
    let mut found = Vec::new();
    for (repo, mut all) in by_repo {
        all.sort_unstable_by(|a, b| b.cmp(a));
        all.truncate(MERGED);
        let at = all.first().map_or(0, |(at, _)| *at);
        let changes = rank(v, report, all.into_iter().map(|(_, id)| (id, vec![])).collect())?;
        found.push(WentOut {
            repo,
            at,
            deployment: None,
            target: None,
            can_go_back: false,
            went_back: false,
            tag: None,
            release: None,
            changes,
        });
    }
    Ok(found)
}

fn went_out(v: &View, t: &Ticket, before: u64) -> Result<Vec<WentOut>, Fault> {
    let report = reported(v, t)?;
    let named = |repo: &String| t.repositories.is_empty() || t.repositories.contains(repo);
    let mut all = Vec::new();
    // Where a repository is deployed, that says when people got something, and not its releases.
    let mut deployed = BTreeSet::new();
    let mut releases: BTreeMap<String, Vec<Release>> = BTreeMap::new();
    for o in workflows::reach::went_out(v, before, VERSIONS)? {
        let repo = o.detail.deployment.contents.repo.clone();
        deployed.insert(repo.clone());
        // The same commit again, such as after going back, brought nothing.
        if !named(&repo) || o.detail.brings.is_empty() {
            continue;
        }
        if !releases.contains_key(&repo) {
            releases.insert(repo.clone(), ::code::releases::published(v, &repo)?);
        }
        let d = &o.detail.deployment;
        let same = |r: &&Release| r.commit.is_some_and(|c| c.to_string() == d.contents.commit);
        let release = releases[&repo].iter().find(same);
        let brings = o.detail.brings.iter().filter_map(|b| Some((number(&b.pull)?, touched(b)))).collect();
        all.push(WentOut {
            at: d.began_at.unwrap_or(d.created_at),
            deployment: Some(d.id.clone()),
            target: Some(d.target.clone()),
            can_go_back: o.can_go_back,
            went_back: o.went_back,
            tag: release.map(|r| r.tag.clone()),
            release: release.map(|r| r.id.clone()),
            changes: rank(v, &report, brings)?,
            repo,
        });
    }
    let repos = match t.repositories.is_empty() {
        true => v.list::<::code::Repo>(&(), None, REPOSITORIES)?.items.into_iter().map(|r| r.id).collect(),
        false => t.repositories.clone(),
    };
    // What was there before the first deployment did not come with one.
    let mut ever = deployed.clone();
    for o in workflows::reach::went_out(v, u64::MAX, 1)? {
        ever.insert(o.detail.deployment.contents.repo);
    }
    let mut quiet = Vec::new();
    for repo in repos.into_iter().filter(|r| !deployed.contains(r)) {
        let out = ::code::releases::published(v, &repo)?;
        if out.is_empty() && !ever.contains(&repo) {
            quiet.push(repo.clone());
        }
        for r in out.into_iter().filter(|r| r.published_at.is_some_and(|at| at <= before)).take(VERSIONS) {
            let brings = r.pulls.iter().filter_map(|p| {
                let critical = p.critical.iter();
                let critical =
                    critical.map(|c| SuspectTouches { path: c.path.clone(), reason: c.reason.clone() }).collect();
                Some((number(&p.subject)?, critical))
            });
            let changes = rank(v, &report, brings.collect())?;
            if changes.is_empty() {
                continue;
            }
            all.push(WentOut {
                repo: repo.clone(),
                at: r.published_at.unwrap_or(r.made_at),
                deployment: None,
                target: None,
                can_go_back: false,
                went_back: false,
                tag: Some(r.tag.clone()),
                release: Some(r.id.clone()),
                changes,
            });
        }
    }
    all.extend(merged(v, &report, (&quiet, !t.repositories.is_empty()), before)?);
    let mut near = Vec::new();
    for w in all {
        if is_near(v, t, &w)? {
            near.push(w);
        }
    }
    // Those that speak of the same are not left out for later ones that do not.
    near.sort_by_key(|w| std::cmp::Reverse((w.changes.iter().any(|c| !c.words.is_empty()), w.at)));
    near.truncate(VERSIONS);
    near.sort_by_key(|w| std::cmp::Reverse(w.at));
    Ok(near)
}
