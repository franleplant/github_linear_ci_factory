//! Which other pull request a failed entry does not go together with (MQ-4). The entry is out of
//! the queue by then, and nobody waits for this: tests of its own find it out, on what the branch
//! would have been without some of those ahead of it.

use crate::build;
use crate::line::{self, Working, announce, settle_test};
use crate::model::*;
use kernel::*;
use objects::Oid;
use pulls::Pull;
use pulls::change;

/// How many merged entries are considered at most.
const BACK: usize = 100;

/// What an entry was tested on top of that its author may not have known.
pub struct Before {
    pub pulls: Vec<Queued>,
    /// In order, with the commit of the branch after each.
    pub ahead: Vec<(u64, Oid)>,
    start: Option<Oid>,
}
impl Before {
    pub fn search(self, e: &Entry, checks: Vec<String>) -> Search {
        Search {
            entry: e.id.clone(),
            repo: e.repo.clone(),
            branch: e.branch.clone(),
            checks,
            start: self.start.unwrap_or(Oid([0; 20])),
            bad: self.ahead.len(),
            ahead: self.ahead,
            good: None,
            test: None,
        }
    }
}
/// Everything ahead in line, and what merged since the entry was queued, or since its pull request
/// was last put together with the branch.
pub fn before(v: &View, w: &Working, e: &Entry, group: usize) -> Result<Before, Fault> {
    let mut parts = Vec::new();
    let known = match &e.pulls[..] {
        [one] => pulls::model::get(v, one.pull)?.trial.map(|t| t.onto),
        _ => None,
    };
    // Back from where the branch is, one landed pull request after the other.
    let (mut merged, mut since) = (Vec::new(), 0);
    let mut at = change::tip(v, &w.repo, &w.line.branch)?;
    while let Some(tip) = at.filter(|_| merged.len() < BACK) {
        let landed = v.by::<Pull>("landed", &(&w.line.repo, tip.to_string()), None, 1)?.items.pop();
        let Some((l, p)) = landed.and_then(|p| Some((p.landed.clone()?, p))) else { break };
        merged.push((Queued { pull: p.id, head: p.head, own: String::new() }, l.before, l.commit));
        if l.at >= e.at {
            since = merged.len();
        }
        if Some(l.before) == known {
            since = merged.len();
            break;
        }
        if known.is_none() && l.at < e.at {
            break;
        }
        at = Some(l.before);
    }
    merged.truncate(since);
    parts.extend(merged.into_iter().rev());
    for t in &w.groups[..group] {
        for p in &t.parts {
            let head = line::entry(v, &p.entry)?.pulls.into_iter().find(|q| q.pull == p.pull);
            parts.extend(head.map(|q| (q, p.before, p.commit)));
        }
    }
    Ok(Before {
        start: parts.first().map(|p| p.1),
        ahead: parts.iter().map(|p| (p.0.pull, p.2)).collect(),
        pulls: parts.into_iter().map(|p| p.0).collect(),
    })
}

/// When the tests of this kind that still run have taken too long.
pub fn until(v: &View, l: &Line) -> Result<Vec<u64>, Fault> {
    let mut out = Vec::new();
    for s in &l.searches {
        let Some(test) = v.get::<Search>(s)?.and_then(|s| s.test) else { continue };
        out.extend(v.get::<Test>(&test)?.filter(|t| t.ended.is_none()).map(|t| t.until));
    }
    Ok(out)
}

/// Goes on with every search of a queue.
pub fn go(tx: &mut Tx, w: &mut Working) -> Result<(), Fault> {
    let mut left = Vec::new();
    for id in std::mem::take(&mut w.line.searches) {
        let Some(mut s) = tx.get::<Search>(&id)? else { continue };
        match look(tx, w, &mut s)? {
            Found::NotYet => {
                tx.put(&s)?;
                left.push(id);
            }
            found => {
                tell(tx, &s, found)?;
                tx.remove(&s)?;
            }
        }
    }
    w.line.searches = left;
    Ok(())
}
enum Found {
    NotYet,
    With(u64),
    /// It fails without any of them.
    Alone,
    Unknown,
}
fn look(tx: &mut Tx, w: &Working, s: &mut Search) -> Result<Found, Fault> {
    loop {
        let with = match s.good {
            None if s.bad == 0 => return Ok(Found::Alone),
            None => 0,
            Some(good) if s.bad == good + 1 => return Ok(Found::With(s.ahead[good].0)),
            Some(good) => good.midpoint(s.bad),
        };
        let mut t = match &s.test {
            Some(id) => tx.get::<Test>(id)?.ok_or_else(|| Fault::Broken("queue: a test is missing".into()))?,
            None if w.line.is_paused(tx.now()) => return Ok(Found::NotYet),
            None => match begin(tx, w, s, with)? {
                Some(t) => t,
                None => return Ok(Found::Unknown),
            },
        };
        s.test = Some(t.id.clone());
        let retries = w.retries();
        if t.verdict(retries) == Verdict::Testing {
            if t.until > tx.now() {
                return Ok(Found::NotYet);
            }
            t.trouble = Some(Trouble::TimedOut);
        }
        let passed = settle_test(tx, &mut t, retries)?;
        code::gate::keep_made(tx, &w.repo, &t.kept_as(), None, None)?;
        tx.put(&t)?;
        s.test = None;
        match passed {
            _ if t.trouble.is_some() => return Ok(Found::Unknown),
            Some(true) => s.good = Some(with),
            _ => s.bad = with,
        }
    }
}
/// Tests the entry on what the branch had, or would have had, after so many of them.
fn begin(tx: &mut Tx, w: &Working, s: &Search, with: usize) -> Result<Option<Test>, Fault> {
    let e = line::entry(tx, &s.entry)?;
    let onto = if with == 0 { s.start } else { s.ahead[with - 1].1 };
    let method = change::method(&code::gate::rules_for(tx, &w.repo, &s.branch)?);
    let Ok(parts) = build::put_on(tx, &w.repo, method, &e, onto)? else { return Ok(None) };
    let mut untrusted = None;
    for q in &e.pulls {
        let p = pulls::model::get(tx, q.pull)?;
        if !tx.is_trusted(&p.scope(), &p.content)? {
            untrusted = untrusted.or(p.content.untrusted);
        }
    }
    for (id, _) in &s.ahead[..with] {
        let p = pulls::model::get(tx, *id)?;
        if !tx.is_trusted(&p.scope(), &p.content)? {
            untrusted = untrusted.or(p.content.untrusted);
        }
    }
    let Some(commit) = parts.last().map(|p| p.commit) else { return Ok(None) };
    let t = w.test(tx, vec![e.id.clone()], onto, parts, commit, untrusted)?;
    let checks = build::checks_for(tx, &Test { asks: true, ..t.clone() }, s.checks.clone())?;
    let ahead: Vec<u64> = s.ahead[..with].iter().map(|a| a.0).collect();
    let t = Test {
        redefined: build::redefined(tx, &w.repo, &s.branch, commit, &[ahead.clone(), e.ids()].concat())?,
        ahead,
        checks,
        asks: true,
        begun: true,
        until: tx.now().saturating_add(u64::from(w.line.settings.test_minutes.max(1)) * line::MINUTE),
        ..t
    };
    tx.put(&t)?;
    if t.verdict(w.retries()) == Verdict::Testing {
        announce(tx, &t, e.ids())?;
    }
    Ok(Some(t))
}
/// Tells the author, on the entry and on its pull requests.
fn tell(tx: &mut Tx, s: &Search, found: Found) -> Result<(), Fault> {
    let mut e = line::entry(tx, &s.entry)?;
    let Some(r) = &mut e.removal else { return Ok(()) };
    r.asking = false;
    let checks = line::listed(&r.about);
    match found {
        Found::With(p) => {
            r.with = vec![p];
            r.text = format!("{checks} failed together with pull request {p}, and passed without it.");
        }
        Found::Alone => r.text = format!("{checks} failed on {}, whatever was ahead of it.", s.branch),
        Found::NotYet | Found::Unknown => {}
    }
    let (text, with) = (r.text.clone(), r.with.clone());
    tx.put(&e)?;
    for q in &e.pulls {
        pulls::life::explain_left(tx, q.pull, q.head, &text)?;
    }
    let ev = Explained { repo: e.repo.clone(), branch: e.branch.clone(), entry: e.id.clone(), with };
    tx.emit(&Scope::repo(&e.repo), &e.subject(), &ev)
}
