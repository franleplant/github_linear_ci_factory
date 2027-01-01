//! Compares changes that are not merged yet, so that work on the same code is noticed before it
//! meets as a conflict (TKT-25). What comes of it is kept and shown by `tickets::overlap`.

use ::pulls::Pull;
use ::pulls::change::{repo, tip};
use ::pulls::others::{Beside, BesideHow};
use code::Repo;
use code::packs::{Reader, fault};
use kernel::*;
use objects::diff::{self, Hunk};
use objects::{Mode, Oid, Source, walk};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::ops::Range;
use tickets::direction::Workers;
use tickets::model::Ticket;
use tickets::overlap::{self, SameCode, Underway};

/// Rings right after a change moved.
pub const COMPARE: &str = "overlap.compare";
/// How many files of a change are looked at. One with more is generated, or moves things around.
const FILES: usize = 300;
/// How many other changes one is compared with.
const OTHERS: usize = 100;
/// Longer files are compared as a whole.
const LONGEST: usize = 1 << 20;

/// Notes that a change has to be compared, in a commit of its own, so that a push does not wait for it.
pub fn on_event(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let word = |k: &str| e.data[k].as_str().unwrap_or_default().to_owned();
    match e.kind.as_str() {
        "branch.moved" | "branch.deleted" => {
            let me = tx.actor().clone();
            let what = json!({ "repo": word("repo"), "branch": word("branch"), "by": me.author(), "run": me.run });
            tx.at(COMPARE, &e.scope, what, tx.now()).map(|_| ())
        }
        "pull.created" | "pull.updated" | "pull.moved" | "pull.retargeted" | "pull.edited" => {
            tx.at(COMPARE, &e.scope, json!({ "pull": e.data["pull"] }), tx.now()).map(|_| ())
        }
        "overlap.found" => tell(tx, &word("overlap"), &word("side")),
        "overlap.settled" => settled(tx, &word("overlap"), e.data["waited"].as_str()),
        _ => Ok(()),
    }
}

pub fn compare(tx: &mut Tx, what: &Value) -> Result<(), Fault> {
    let word = |k: &str| what[k].as_str().unwrap_or_default().to_owned();
    if let Some(id) = what["pull"].as_u64() {
        let Some(p) = tx.get::<Pull>(&id)? else { return overlap::no_longer(tx, &::pulls::model::subject(id)) };
        // From now on the pull request stands for its branch.
        overlap::no_longer(tx, &branch_id(&p.from.repo, &p.from.branch))?;
        return pull(tx, &p);
    }
    let id = branch_id(&word("repo"), &word("branch"));
    let found = tx.get::<Repo>(&word("repo"))?;
    let Some((r, head)) = found
        .map(|r| Ok::<_, Fault>((tip(tx, &r, &word("branch"))?, r)))
        .transpose()?
        .and_then(|(head, r)| Some((r, head?)))
    else {
        return overlap::no_longer(tx, &id);
    };
    let pulls = tx.by::<Pull>("from", &(&r.id, word("branch")), None, usize::MAX)?.items;
    if r.default_branch == word("branch") || pulls.iter().any(|p| !p.state.is_finished()) {
        return overlap::no_longer(tx, &id);
    }
    let name = word("branch");
    let named = name.rsplit('/').next().and_then(|n| n.split_once('-')).map(|(id, _)| id.to_owned());
    let ticket = named.map(|id| tx.get::<Ticket>(&id)).transpose()?.flatten();
    let side = match (ticket, what["run"].as_str()) {
        (Some(t), _) => t.subject(),
        (None, Some(run)) => format!("run:{run}"),
        // A branch that is for nothing in particular is nobody's work in progress yet.
        (None, None) => return overlap::no_longer(tx, &id),
    };
    look(
        tx,
        &r,
        &r.default_branch.clone(),
        Underway {
            id,
            repo: r.id.clone(),
            head: head.to_string(),
            sides: vec![side],
            by: serde_json::from_value(what["by"].clone())?,
            files: vec![],
            at: tx.now(),
        },
    )
}
fn branch_id(repo: &str, branch: &str) -> String {
    format!("branch:{repo}/{branch}")
}
fn pull(tx: &mut Tx, p: &Pull) -> Result<(), Fault> {
    if p.state.is_finished() {
        return overlap::no_longer(tx, &p.subject());
    }
    let mut sides: Vec<String> =
        if p.links_count { p.closes.iter().map(|t| format!("ticket:{t}")).collect() } else { vec![] };
    if sides.is_empty() {
        sides.push(p.subject());
    }
    let r = repo(tx, &p.repo)?;
    let u = Underway {
        id: p.subject(),
        repo: r.id.clone(),
        head: p.head.to_string(),
        sides,
        by: Author { member: p.author.member.clone(), client: None, run: p.author.run.clone() },
        files: vec![],
        at: tx.now(),
    };
    look(tx, &r, &p.into, u.clone())?;
    // Someone may have said which goes first before this was proposed.
    for o in overlap::ordered(tx, &u)? {
        let (wait, first) = overlap::in_order(tx, &o, None)?;
        each(&wait, &first, |a, b| ::pulls::ops::wait_for(tx, a, b, true).map(|_| ()))?;
    }
    Ok(())
}
fn each(a: &[u64], b: &[u64], mut f: impl FnMut(u64, u64) -> Result<(), Fault>) -> Result<(), Fault> {
    a.iter().try_for_each(|a| b.iter().filter(|b| *b != a).try_for_each(|b| f(*a, *b)))
}
/// Someone said how two pieces of work go on. The pull requests of the one that waits wait for those of
/// the other, and whoever is at work on either is told.
fn settled(tx: &mut Tx, id: &str, waited: Option<&str>) -> Result<(), Fault> {
    tx.as_system("who settled it may let this one wait, which was checked", |tx| {
        if let Some(w) = waited {
            let (wait, first) = overlap::in_order(tx, id, Some(w))?;
            each(&wait, &first, |a, b| ::pulls::ops::wait_for(tx, a, b, false).map(|_| ()))?;
        }
        let (wait, first) = overlap::in_order(tx, id, None)?;
        each(&wait, &first, |a, b| {
            if ::pulls::ops::wait_for(tx, a, b, true)? {
                return Ok(());
            }
            Err(Fault::conflict(format!(
                "Pull request {b} already waits for pull request {a}, so these two cannot go in this order."
            )))
        })?;
        for (side, said) in overlap::said_of(tx, id)? {
            at_work(tx, &side, how(&said))?;
        }
        Ok(())
    })
}
/// The same sentence for an agent at work and in the inbox.
pub fn how(s: &overlap::Said) -> &'static str {
    use tickets::overlap::SettledHow::*;
    match s.how {
        OneFirst if s.waits => {
            "Other work changes the same as this, and it was decided that it goes in first. This cannot merge before that. Then bring in what merged, and go on."
        }
        OneFirst => "Other work changes the same as this, and it was decided that this goes in first.",
        PutOff => "Other work overlaps with this, and it was decided that one of the two is put off.",
        GoOn | Link => "Other work overlaps with this. Someone looked at both, and both go on.",
    }
}

/// Where a change parted from the branch it goes into.
fn base(s: &Reader, onto: Oid, head: Oid) -> Result<Option<Oid>, Fault> {
    Ok(walk::merge_bases(s, onto, head).map_err(fault)?.first().copied())
}
fn look(tx: &mut Tx, r: &Repo, into: &str, mut u: Underway) -> Result<(), Fault> {
    let Some(onto) = tip(tx, r, into)? else { return overlap::no_longer(tx, &u.id) };
    let s = r.reader(tx)?;
    let head: Oid = u.head.parse().map_err(|_| Fault::Broken("overlap: a commit without a name".into()))?;
    let from = base(&s, onto, head)?;
    let mine = changes(&s, from, head)?;
    u.files = mine.keys().cloned().collect();
    let others = overlap::underway(tx, u.clone())?;
    for o in others.into_iter().take(OTHERS) {
        let Ok(there) = o.head.parse::<Oid>() else { continue };
        // One that is built on the other has its changes on purpose.
        if walk::is_ancestor(&s, there, head).map_err(fault)? || walk::is_ancestor(&s, head, there).map_err(fault)? {
            overlap::same_code(tx, &u, &o, &[])?;
            continue;
        }
        let its_base = base(&s, onto, there)?;
        let theirs = changes(&s, its_base, there)?;
        let mut same = Vec::new();
        for (path, a) in &mine {
            let Some(b) = theirs.get(path) else { continue };
            if let Some((from, to)) = touch(&s, *a, *b)? {
                same.push(SameCode { repo: r.id.clone(), path: path.clone(), from, to });
            }
        }
        overlap::same_code(tx, &u, &o, &same)?;
    }
    Ok(())
}

type Was = (Option<Oid>, Option<Oid>);
/// The files a change touches, with their contents before and after.
fn changes(s: &Reader, base: Option<Oid>, head: Oid) -> Result<BTreeMap<String, Was>, Fault> {
    let tree = |c: Oid| s.commit(c).map(|c| c.tree).map_err(fault);
    let all = diff::trees(s, base.map(tree).transpose()?, Some(tree(head)?)).map_err(fault)?;
    let blob = |w: Option<(Mode, Oid)>| w.map(|w| w.1);
    Ok(all.into_iter().take(FILES).map(|c| (c.path, (blob(c.before), blob(c.after)))).collect())
}
type Lines = (Option<u32>, Option<u32>);
/// Whether two changes of a file touch the same lines, or lines beside each other, and which.
/// Counted as they were before the later of the two began.
fn touch(s: &Reader, a: Was, b: Was) -> Result<Option<Lines>, Fault> {
    const WHOLE: Option<Lines> = Some((None, None));
    let ((Some(a0), Some(a1)), (Some(b0), Some(b1))) = (a, b) else { return Ok(WHOLE) };
    let read = |id: Oid| s.blob(id).map_err(fault);
    let (a0, a1, b0, b1) = (read(a0)?, read(a1)?, read(b0)?, read(b1)?);
    if [&a0, &a1, &b0, &b1].iter().any(|t| t.len() > LONGEST || diff::is_binary(t)) {
        return Ok(WHOLE);
    }
    let between = diff::lines(&a0, &b0);
    let ours: Vec<Range<u32>> = diff::lines(&a0, &a1).into_iter().map(|h| moved(h.before, &between)).collect();
    let theirs: Vec<Range<u32>> = diff::lines(&b0, &b1).into_iter().map(|h| h.before).collect();
    let mut both = ours.iter().flat_map(|x| theirs.iter().filter_map(|y| meet(x, y)));
    let Some(first) = both.next() else { return Ok(None) };
    let all = both.fold(first, |a, b| a.start.min(b.start)..a.end.max(b.end));
    // Shown from 1, and an insertion as the line it comes after.
    Ok(Some((Some(all.start + 1), Some(all.end.max(all.start + 1)))))
}
/// What two stretches of lines have in common. Two that only touch cannot be merged by themselves
/// either, so they count too.
fn meet(a: &Range<u32>, b: &Range<u32>) -> Option<Range<u32>> {
    (a.start <= b.end && b.start <= a.end).then(|| {
        let (from, to) = (a.start.max(b.start), a.end.min(b.end));
        // Of two that touch, both are shown.
        if from < to { from..to } else { a.start.min(b.start)..a.end.max(b.end) }
    })
}
/// Where a stretch of lines is after other changes. It grows to cover those that touch it.
fn moved(r: Range<u32>, between: &[Hunk]) -> Range<u32> {
    let (mut start, mut end) = (i64::from(r.start), i64::from(r.end));
    let (mut from, mut to) = (start, end);
    for h in between {
        let shift = i64::from(h.after.end) - i64::from(h.before.end);
        if h.before.end < r.start || (h.before.end == r.start && !h.before.is_empty()) {
            (from, to) = (start + shift, end + shift);
        } else if h.before.start < r.end || (h.before.start == r.start) {
            from = from.min(i64::from(h.after.start));
            to = (end + shift).max(i64::from(h.after.end));
        }
    }
    (start, end) = (from, to.max(from));
    let line = |n: i64| u32::try_from(n.max(0)).unwrap_or(u32::MAX);
    line(start)..line(end)
}

/// Tells the agents at work on either side. People, and agents that work elsewhere, are told in
/// their inbox.
fn tell(tx: &mut Tx, overlap: &str, side: &str) -> Result<(), Fault> {
    tx.as_system("each is told only what the rule lets them know", |tx| {
        let Some(t) = overlap::to_tell(tx, overlap, side)? else { return Ok(()) };
        at_work(tx, side, &words(&t))
    })
}
/// What whoever builds on a change hears when it is sent back.
pub const BELOW: &str = "Changes were asked for in the pull request that this builds on. Read them there, because this may have to change too.";
/// Another open change that the reader may see, and that changes the same lines or seems to do the same, if nobody
/// has said how both go on.
pub fn beside(v: &View, p: &Pull) -> Result<Option<Beside>, Fault> {
    let mut all = Vec::new();
    for o in overlap::overlaps(v, &p.subject())?.items.into_iter().filter(|o| o.open) {
        let how = match o.alike {
            _ if !o.code.is_empty() => BesideHow::SameLines,
            Some(a) if a >= overlap::TWICE => BesideHow::SameWish,
            _ => BesideHow::SomewhatAlike,
        };
        let pulls = o.other.pulls.iter().filter_map(|s| s.strip_prefix("pull:")?.parse().ok());
        all.extend(pulls.filter(|n| *n != p.id).map(|pull| Beside { how, pull }));
    }
    all.sort_by_key(|b| (b.how as u8, b.pull));
    Ok(all.into_iter().next())
}
/// Tells the runs that are for one side.
fn at_work(tx: &mut Tx, side: &str, words: &str) -> Result<(), Fault> {
    let do_it = tx.service::<Workers>().copied().unwrap_or_default();
    let runs = match side.split_once(':') {
        Some(("ticket", id)) => for_ticket(tx, id)?,
        Some(("run", id)) => vec![id.to_owned()],
        _ => vec![],
    };
    runs.iter().try_for_each(|r| (do_it.tell)(tx, r, words, false))
}
fn for_ticket(tx: &mut Tx, id: &str) -> Result<Vec<String>, Fault> {
    let do_it = tx.service::<Workers>().copied().unwrap_or_default();
    Ok((do_it.runs)(tx, id)?.into_iter().filter(|r| !r.is_over).map(|r| r.id).collect())
}
/// Tells each run that is for a pull request once: the one that made it, and those for its tickets.
pub(crate) fn whoever_makes(tx: &mut Tx, p: &Pull, words: &str) -> Result<(), Fault> {
    let do_it = tx.service::<Workers>().copied().unwrap_or_default();
    let mut runs: std::collections::BTreeSet<String> = crate::last_words::making(tx, p)?.into_iter().collect();
    for t in &p.closes {
        runs.extend(for_ticket(tx, t)?);
    }
    runs.iter().try_for_each(|r| (do_it.tell)(tx, r, words, false))
}
fn words(t: &overlap::ToTell) -> String {
    let what = said(t);
    if t.everything && t.done {
        format!("{what} Read overlaps.list about {} to see what was done, before you go on.", t.side)
    } else if t.everything {
        format!(
            "{what} Read overlaps.list about {} to see what overlaps and what was done there. It stops nobody: settle it with overlaps.settle, and go on.",
            t.side
        )
    } else {
        what.into()
    }
}
/// The same sentence in the inbox.
pub fn said(t: &overlap::ToTell) -> &'static str {
    match (t.everything, t.code) {
        (true, _) if t.done => "Something that seems to be the same as this has just been finished.",
        (true, true) => "Other work in progress changes the same code as this.",
        (true, false) => "Other work in progress seems to ask for the same thing as this.",
        (false, _) => "Other work in progress overlaps with this, in a place that you cannot see.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn text(lines: &[u8]) -> Vec<u8> {
        lines.iter().flat_map(|l| [b'a' + l % 6, b'\n']).collect()
    }
    fn edited(base: &[u8], at: usize, cut: usize, put: &[u8]) -> Vec<u8> {
        let at = at.min(base.len());
        let end = (at + cut).min(base.len());
        [&base[..at], put, &base[end..]].concat()
    }
    proptest! {
        /// Lines that a change does not touch are found again after another change.
        #[test]
        fn lines_are_found_again_after_other_changes(
            base in proptest::collection::vec(0u8..6, 4..30), at in 0usize..30, cut in 0usize..4,
            put in proptest::collection::vec(0u8..6, 0..4), start in 0usize..30, len in 1usize..4,
        ) {
            let now = edited(&base, at, cut, &put);
            let between = diff::lines(&text(&base), &text(&now));
            let start = start.min(base.len() - 1);
            let end = (start + len).min(base.len());
            let r = moved(start as u32..end as u32, &between);
            prop_assert!(r.end as usize <= now.len());
            let free = between.iter().all(|h| h.before.end < start as u32 || h.before.start > end as u32);
            if free {
                prop_assert_eq!(&now[r.start as usize..r.end as usize], &base[start..end]);
            }
        }
        /// Whatever does not go together when it is merged overlaps.
        #[test]
        fn whatever_would_be_a_conflict_overlaps(
            base in proptest::collection::vec(0u8..6, 1..20),
            (a, b) in (0usize..20, 0usize..20), (x, y) in (0usize..3, 0usize..3),
            p in proptest::collection::vec(0u8..6, 0..3), q in proptest::collection::vec(0u8..6, 0..3),
        ) {
            let (ours, theirs) = (text(&edited(&base, a, x, &p)), text(&edited(&base, b, y, &q)));
            let base = text(&base);
            let hunks = |t: &[u8]| diff::lines(&base, t).into_iter().map(|h| h.before).collect::<Vec<_>>();
            let meets = hunks(&ours).iter().any(|x| hunks(&theirs).iter().any(|y| meet(x, y).is_some()));
            let goes_together = objects::merge::settled(&objects::merge::lines(&base, &ours, &theirs)).is_some();
            prop_assert!(goes_together || meets);
        }
    }
}
