//! What each area knows of the time while someone was away (NAV-13). See `inbox::away`.

use ::chat::model::{Decision, Outcome};
use ::chat::text::excerpt;
use ::find::wish::End;
use ::inbox::away::{All, Away, AwayLine, AwaySpent, FinishedTicket, GoalMoved, Reader};
use ::pulls::Pull;
use ::pulls::model::{Review, Verdict};
use agents::instead::{self, What};
use agents::work::Session;
use kernel::*;
use objects::Source as _;
use std::collections::{BTreeMap, BTreeSet};
use tickets::model::{Category, Note, Ticket};
use tickets::projects::{self, Initiative, Project, ProjectState};
use tickets::word::OnWord;
use workflows::deploy::{self, Deployment, Target};
use workflows::model::{DeploymentState, Run};
use workflows::usage;

/// How many of each kind are looked through.
const LOOK: usize = 1000;
const TITLE: usize = 120;
/// How often an answer that replaces another is followed. Each replaces an earlier one, so it ends anyway.
const REPLACED: usize = 100;
/// How many finished tickets of a goal are named.
const NAMED: usize = 20;
const DAY: u64 = 24 * 60 * 60_000;
/// A change of this many lines or files is a large one.
const LARGE: (u64, usize) = (1000, 50);
/// How many changes are measured, because each is read from the repository.
const MEASURED: usize = 50;

pub fn away() -> Away {
    Away { decided, goals, came, alone, flags, spent }
}

fn decided(v: &View, r: &Reader, since: u64) -> Result<All, Fault> {
    // The latest first.
    let all = v.by::<Decision>("state", &(true,), None, LOOK)?;
    let open = v.by::<Decision>("state", &(false,), None, LOOK)?;
    let at_least = all.next.is_some();
    let mut lines = Vec::new();
    let mut led = None;
    let mut told = BTreeSet::new();
    // One whose time ran out counts as over at once, and may still be filed as open.
    for d in all.items.into_iter().chain(open.items).map(|d| d.at(v.now())) {
        if d.closed_at.unwrap_or(0) <= since {
            continue;
        }
        // If someone decided it differently later, only what holds now is told, once. It concerns those whom
        // the first question did.
        let asked = first(v, d.clone())?;
        let d = latest(v, d)?;
        if !told.insert(d.id.clone()) {
            continue;
        }
        let at = d.closed_at.unwrap_or(0);
        // A standing answer of theirs was given without them all the same (NAV-14).
        let standing = d.settled.as_ref().map(|s| s.set_by.clone());
        let mine = standing.is_none() && d.closed_by.as_ref().is_some_and(|c| c.member == r.me);
        if at <= since || mine || !matches!(d.state, Outcome::Answered | Outcome::Expired) {
            continue;
        }
        let me = r.me.to_owned();
        let mut concerns = asked.ask.contains(&me) || asked.told.contains(&me) || r.is_theirs(&asked.asked_by.member);
        concerns = concerns || standing.as_ref().is_some_and(|s| s == r.me);
        for about in &d.about {
            concerns = concerns || r.follows(v, about, &d.place)?;
        }
        // Whoever leads a goal answers for what is decided about its work.
        for ticket in d.about.iter().filter_map(|a| a.strip_prefix("ticket:")) {
            if concerns {
                break;
            }
            let Some(goal) = v.get::<Ticket>(&ticket.to_owned())?.and_then(|t| t.project) else { continue };
            if led.is_none() {
                led = Some(theirs(v, r)?.into_iter().map(|p| p.id).collect::<BTreeSet<_>>());
            }
            concerns = led.as_ref().is_some_and(|l| l.contains(&goal));
        }
        if !concerns {
            continue;
        }
        let what = match (d.state, d.chosen) {
            _ if standing.is_some() => "A standing answer settled this, so nobody was asked.",
            (Outcome::Answered, _) => "Someone else decided this.",
            (_, Some(_)) => "Nobody answered in time, so the default that was announced counts.",
            _ => "Nobody answered in time, and nothing was decided.",
        };
        // Work that ended after the answer went by it, so changing it now comes late.
        let done = |t: &Ticket| t.category == Category::Done && t.closed_at.is_some_and(|c| c >= at);
        let mut see = None;
        for ticket in d.about.iter().filter_map(|a| a.strip_prefix("ticket:")) {
            see = see.or(v.get::<Ticket>(&ticket.to_owned())?.filter(done).map(|t| t.subject()));
        }
        lines.push(AwayLine {
            about: d.subject(),
            title: excerpt(&d.question, TITLE),
            what: if see.is_some() { format!("{what} The work was finished with it.") } else { what.into() },
            wrong: false,
            ordinary: false,
            see,
            can_change: ::chat::decisions::can_change(v, &d)?,
            answer: d.chosen.and_then(|c| d.options.get(c)).map(|o| o.label.clone()),
            by: standing.map(|member| Author { member, client: None, run: None }).or(d.closed_by),
            at,
        });
    }
    // What someone else told their agents, to end that they were in each other's way (FAC-37).
    let ended = <::trouble::List as Query>::run(v, ::trouble::TroublesIn { ended: true })?.items;
    for t in ended {
        let Some(s) = t.settled.clone().filter(|s| s.at > since && s.by.member != r.me) else { continue };
        lines.push(AwayLine {
            about: format!("trouble:{}", t.id),
            title: crate::home::trouble_in_words(&t),
            what: "Someone else told them what to do.".into(),
            answer: s.say,
            by: Some(s.by),
            ..nothing(String::new(), String::new(), s.at)
        });
    }
    // What their agents needed, and someone else decided.
    let (settled, cut) = instead::since(v, since, LOOK)?;
    let mut last = BTreeSet::new();
    // One answer for the access tokens of several agents is one line.
    let of_tokens = |s: &instead::Settled| matches!(s.what, What::KeptToken | What::LetTokenEnd);
    let mut at_once = BTreeMap::<_, BTreeSet<String>>::new();
    for s in settled.iter().filter(|s| of_tokens(s)) {
        at_once.entry((s.at, s.by.member.clone())).or_default().insert(s.agent.clone());
    }
    for s in settled {
        let (about, mut title) = instead::about(v, &s)?;
        let mut several = false;
        if of_tokens(&s) {
            match at_once.remove(&(s.at, s.by.member.clone())).map(|a| a.len()) {
                None => continue,
                Some(1) => {}
                Some(n) => (title, several) = (format!("Access tokens of {n} agents"), true),
            }
        }
        // Only the last about each, because that is what holds.
        if !several && !last.insert(title.clone()) {
            continue;
        }
        let what = match s.what {
            What::GaveMore => "It was given more to spend on this.",
            What::Ended => "It was ended.",
            What::Told => "It was told what to do.",
            What::GaveAccess { .. } => "It was given the access that it asked for.",
            What::KeptToken => "Kept with the same secret.",
            What::LetTokenEnd => "May run out.",
            What::RefusedAccess { .. } => "It was refused the access that it asked for.",
        };
        lines.push(AwayLine { what: what.into(), by: Some(s.by), ..nothing(about, title, s.at) });
    }
    lines.sort_by(|a, b| (b.at, &a.about).cmp(&(a.at, &b.about)));
    Ok(All { lines, at_least: at_least || cut })
}
/// The question as it was asked first.
fn first(v: &View, mut d: Decision) -> Result<Decision, Fault> {
    for _ in 0..REPLACED {
        match d.instead_of.as_ref().map(|id| v.get::<Decision>(id)).transpose()?.flatten() {
            Some(before) => d = before,
            None => break,
        }
    }
    Ok(d)
}
/// The decision that holds now, if others replaced this one.
fn latest(v: &View, mut d: Decision) -> Result<Decision, Fault> {
    for _ in 0..REPLACED {
        let next = d.replaced_by.as_ref().map(|id| v.get::<Decision>(id)).transpose()?.flatten();
        match next.map(|n| n.at(v.now())).filter(|n| matches!(n.state, Outcome::Answered | Outcome::Expired)) {
            Some(next) => d = next,
            None => break,
        }
    }
    Ok(d)
}

/// The goals that they lead or follow, or that belong to something larger that they do.
fn theirs(v: &View, r: &Reader) -> Result<Vec<Project>, Fault> {
    let goals = v.list::<Initiative>(&(), None, LOOK)?.items;
    let mut led = BTreeSet::new();
    for g in goals {
        if r.is_theirs(&g.owner) || r.follows(v, &format!("initiative:{}", g.id), &g.scope())? {
            led.insert(g.id);
        }
    }
    let mut all = Vec::new();
    for p in v.list::<Project>(&(), None, LOOK)?.items {
        if p.lead.as_ref().is_some_and(|l| r.is_theirs(l))
            || p.initiative.as_ref().is_some_and(|i| led.contains(i))
            || r.follows(v, &format!("project:{}", p.id), &p.scope())?
        {
            all.push(p);
        }
    }
    Ok(all)
}

fn goals(v: &View, r: &Reader, since: u64) -> Result<Vec<GoalMoved>, Fault> {
    let mut all = Vec::new();
    for p in theirs(v, r)? {
        let about = format!("project:{}", p.id);
        let stuck = p.state != ProjectState::Paused && !p.state.over();
        let now = projects::movement(v, &p)?;
        let stuck = stuck && now.is_stuck() && now.after.is_empty();
        let mut g =
            GoalMoved { about, title: p.name, done: 0, added: 0, open: 0, stuck, left: None, finished: Vec::new() };
        for t in v.by::<Ticket>("project", &(&p.id,), None, usize::MAX)?.items {
            g.added += u64::from(t.created_at > since);
            g.open += u64::from(!t.category.is_closed());
            if let Some(at) = t.closed_at.filter(|at| t.category == Category::Done && *at > since) {
                g.done += 1;
                let (word, about) = (t.on_word(), t.subject());
                let only_said = word == Some(OnWord::Said);
                let left = matches!(word, Some(OnWord::Left | OnWord::Shaken));
                if left {
                    g.left = Some(g.left.unwrap_or_default() + 1);
                }
                g.finished.push(FinishedTicket {
                    about,
                    title: t.title,
                    at,
                    only_said,
                    left,
                    said: None,
                    costly: None,
                });
            }
        }
        g.finished.sort_by(|a, b| (b.at, &a.about).cmp(&(a.at, &b.about)));
        g.finished.truncate(NAMED);
        if g.stuck || g.done + g.added > 0 || p.ended_at.is_some_and(|at| at > since) {
            all.push(g);
        }
    }
    Ok(all)
}

/// From where on one of these took far more than the others: four times the middle one, and a dollar at least.
/// Among fewer than four nothing is usual.
fn far_more(mut costs: Vec<u64>) -> Option<u64> {
    const LEAST: u64 = 1_000_000;
    costs.sort_unstable();
    let usual = costs.get(costs.len() / 2).copied().filter(|_| costs.len() >= 4)?;
    Some(usual.saturating_mul(4).max(LEAST))
}
/// What the agent that finished a ticket said at the end, in one line. Its word, and no proof.
pub(crate) fn how_it_ended(v: &View, t: &Ticket, by: &Author) -> Result<Option<String>, Fault> {
    const SAID: usize = 160;
    let mut said = crate::last_words::of(v, t, by)?.said;
    if said.is_empty() {
        // One that works elsewhere has no last words, only its note.
        let note = v.list::<Note>(&(&t.id,), None, 1)?.items.pop();
        let note = note.filter(|n| n.author.member == by.member && n.seq > t.reopened);
        said = note.map(|n| if n.findings.is_empty() { n.progress } else { n.findings }).unwrap_or_default();
    }
    let line = said.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok(Some(excerpt(&line, SAID)).filter(|s| !s.is_empty()))
}
/// Whoever has little time sees here which work is not what they wanted, without opening each ticket.
fn came(v: &View, goals: &mut [GoalMoved]) -> Result<(), Fault> {
    let mut costs = Vec::new();
    for f in goals.iter_mut().flat_map(|g| &mut g.finished) {
        let id = f.about.trim_start_matches("ticket:").to_owned();
        let Some(t) = v.get::<Ticket>(&id)? else { continue };
        let Some(by) = t.word.as_ref().map(|w| w.by.clone()) else { continue };
        f.said = how_it_ended(v, &t, &by)?;
        if let Some(run) = &by.run
            && v.get::<Run>(run)?.is_some()
        {
            let all = v.as_system("what a run cost is for all who can see the run, as asked above", |v| {
                v.list::<Session>(&(run,), None, LOOK)
            })?;
            let cost = all.items.iter().filter(|s| s.agent == by.member).map(|s| s.cost).sum();
            f.costly = Some(cost);
            costs.push(cost);
        }
    }
    let most = far_more(costs);
    for f in goals.iter_mut().flat_map(|g| &mut g.finished) {
        f.costly = f.costly.filter(|c| most.is_some_and(|m| *c >= m));
    }
    Ok(())
}

/// A line that says nothing yet.
fn nothing(about: String, title: String, at: u64) -> AwayLine {
    let what = String::new();
    AwayLine {
        about,
        title,
        what,
        answer: None,
        by: None,
        at,
        wrong: false,
        ordinary: false,
        see: None,
        can_change: false,
    }
}
fn is_person(v: &View, member: &str) -> Result<bool, Fault> {
    Ok(v.get::<Member>(&member.to_owned())?.is_some_and(|m| !m.is_agent()))
}

/// What stands out about a change that merged by itself.
struct Standing {
    /// The most important first.
    rank: u8,
    what: &'static str,
    see: Option<String>,
}
impl Standing {
    /// Still wrong.
    const WRONG: u8 = 0;
    const ORDINARY: u8 = 9;
    fn new(rank: u8, what: &'static str) -> Self {
        Standing { rank, what, see: None }
    }
    fn line(self, line: AwayLine) -> (u8, AwayLine) {
        let (wrong, ordinary) = (self.rank == Self::WRONG, self.rank == Self::ORDINARY);
        (self.rank, AwayLine { what: self.what.into(), see: self.see, wrong, ordinary, ..line })
    }
}
/// First what became of it, then what it was like when it merged. `fails` has the changes after which the
/// checks of a main branch began to fail.
fn standing(v: &View, p: &Pull, fails: &BTreeSet<String>, measure: bool) -> Result<Standing, Fault> {
    let reverts = v.by::<Pull>("reverts", &(p.id,), None, 100)?.items;
    if let Some(r) = reverts.iter().find(|r| r.landed.is_some()) {
        return Ok(Standing { see: Some(r.subject()), ..Standing::new(4, "It was taken back since.") });
    }
    // It is still in there, and someone has said that it should not be.
    if let Some(r) = reverts.iter().find(|r| !r.state.is_finished()) {
        let what = "Someone proposed to take it back, and that is not merged yet.";
        return Ok(Standing { see: Some(r.subject()), ..Standing::new(Standing::WRONG, what) });
    }
    let mut repaired = None;
    let brought = <tickets::cause::BroughtBy as Query>::run(v, tickets::cause::BroughtByIn { pull: p.id })?.tickets;
    for t in brought {
        let id = t.strip_prefix("ticket:").unwrap_or(&t).to_owned();
        if v.get::<Ticket>(&id)?.is_some_and(|t| !t.category.is_closed()) {
            let what = "It is said to have brought a fault that is still there.";
            return Ok(Standing { see: Some(t), ..Standing::new(Standing::WRONG, what) });
        }
        repaired = repaired.or(Some(t));
    }
    if fails.contains(&p.subject()) {
        return Ok(Standing::new(Standing::WRONG, "The checks of the main branch fail since it merged."));
    }
    let evidence = ::evidence::position::of(v, &p.subject())?;
    if evidence.as_ref().is_some_and(|e| e.failing > 0) {
        return Ok(Standing::new(Standing::WRONG, "Its evidence speaks against something that it claims."));
    }
    let wish = ::find::wish::of(v, &p.subject())?;
    if wish.is_some_and(|w| w.end == End::Agent && !w.cut) {
        return Ok(Standing::new(1, "Nobody asked for this."));
    }
    if evidence.as_ref().is_some_and(|e| e.claims + e.claims_not_shown == 0) {
        return Ok(Standing::new(2, "It makes no claims about what it does."));
    }
    if evidence.is_some_and(|e| e.weakened > 0) {
        return Ok(Standing::new(2, "It weakens a check."));
    }
    if repaired.is_some() {
        return Ok(Standing {
            see: repaired,
            ..Standing::new(4, "It is said to have brought a fault that is settled since.")
        });
    }
    let (true, Some(l)) = (measure, &p.landed) else { return Ok(Standing::new(5, "It merged.")) };
    let s = ::pulls::change::repo(v, &p.repo)?.reader(v)?;
    let tree = |c| Ok::<_, Fault>(s.commit(c).map_err(::code::packs::fault)?.tree);
    let all = ::code::ops::browse::changes(&s, Some(tree(l.before)?), tree(l.commit)?)?;
    let lines = |f: &::code::ops::browse::FileChange| {
        u64::from(f.lines_added.unwrap_or(0)) + u64::from(f.lines_removed.unwrap_or(0))
    };
    if all.total >= LARGE.1 || all.files.iter().map(lines).sum::<u64>() >= LARGE.0 {
        return Ok(Standing::new(3, "It is a large change."));
    }
    Ok(Standing::new(Standing::ORDINARY, "It merged."))
}

/// Changes where no person wrote, approved, asked for or did the merge, and deployments that no person
/// asked for or approved. Those that deserve a look come first, or else they get lost among the rest.
fn alone(v: &View, r: &Reader, since: u64) -> Result<All, Fault> {
    let pulls = v.by::<Pull>("merged", &(), None, LOOK)?;
    let mut at_least = pulls.next.is_some();
    let mut lines = Vec::new();
    // Those in which agents undo each other are told as one thing, which waits for a word from them.
    let undone = crate::home::undone(v)?;
    let fails = crate::home::failing_main(v)?.into_iter().map(|n| n.about).collect();
    for p in pulls.items {
        let Some(landed) = p.landed.as_ref().filter(|l| l.at > since) else {
            at_least = false;
            break;
        };
        let by_policy = p.auto.as_ref().is_some_and(|a| a.under.is_some());
        if is_person(v, &p.author.member)? || !by_policy && is_person(v, &landed.by.member)? {
            continue;
        }
        let mut approved = false;
        for review in v.list::<Review>(&(p.id,), None, usize::MAX)?.items {
            approved |= review.verdict == Verdict::Approve && is_person(v, &review.by.member)?;
        }
        if approved || !(r.is_theirs(&p.author.member) || r.follows(v, &p.subject(), &p.scope())?) {
            continue;
        }
        if undone.contains(&p.subject()) {
            continue;
        }
        let stands = standing(v, &p, &fails, lines.len() < MEASURED)?;
        let line = AwayLine { by: Some(p.author.clone()), ..nothing(p.subject(), p.title, landed.at) };
        lines.push(stands.line(line));
    }
    for t in v.list::<Target>(&(), None, usize::MAX)?.items {
        for d in v.by::<Deployment>("target", &(&t.place.0, &t.name), None, 100)?.items {
            let Some(at) = d.live_at.filter(|at| *at > since) else { continue };
            let mut person = is_person(v, &d.asked_by.member)?;
            for a in d.approvals.iter().filter(|a| a.approved) {
                person = person || is_person(v, &a.by.member)?;
            }
            let about = deploy::subject(&d.id);
            // Whoever manages a place answers for what runs there.
            if person || !(v.level(&t.place)? >= Level::Manage || r.follows(v, &about, &t.place)?) {
                continue;
            }
            let stands = match d.state {
                DeploymentState::RolledBack => Standing::new(4, "It was deployed, and rolled back since."),
                _ if d.failed_at.is_some() => Standing::new(Standing::WRONG, "It was deployed, and something failed."),
                _ => Standing::new(Standing::ORDINARY, "It was deployed."),
            };
            let title = format!("{} to {}", d.name, d.target);
            let by = Some(d.asked_by).filter(|a| !a.member.is_empty());
            lines.push(stands.line(AwayLine { by, ..nothing(about, title, at) }));
        }
    }
    lines.sort_by(|(r, a), (q, b)| (r, b.at, &a.about).cmp(&(q, a.at, &b.about)));
    Ok(All { lines: lines.into_iter().map(|l| l.1).collect(), at_least })
}

fn flags(v: &View, _: &Reader, since: u64) -> Result<All, Fault> {
    let mut lines = Vec::new();
    let mut at_least = false;
    for decided in [false, true] {
        let all = <agents::flags::List as Query>::run(v, agents::flags::FlagsIn { run: None, agent: None, decided })?;
        at_least |= all.cut;
        for f in all.items {
            let last = f.flag.decisions.last();
            let at = last.map_or(f.flag.at, |d| d.at);
            // One that is still open counts however old it is.
            if last.is_some() && at <= since {
                continue;
            }
            lines.push(AwayLine {
                about: format!("flag:{}", f.flag.id),
                title: f.title,
                what: match last {
                    None => "Nobody has looked at this yet.",
                    Some(d) if d.harmless => "Someone looked, and nothing was wrong.",
                    Some(_) => "Someone looked, and it was a problem.",
                }
                .into(),
                by: last.map(|d| d.by.clone()),
                ..nothing(String::new(), String::new(), at)
            });
        }
    }
    Ok(All { lines, at_least })
}

fn spent(v: &View, since: u64) -> Result<AwaySpent, Fault> {
    let days = v.now() / DAY - since / DAY + 1;
    let input = usage::UsageIn { place: None, workflow: None, days: Some(days) };
    let all = <usage::Get as Query>::run(v, input)?.all;
    Ok(AwaySpent { cost: all.cost, runs: all.runs, since: since / DAY * DAY })
}

#[cfg(test)]
mod tests {
    use super::far_more;

    #[test]
    fn one_costly_ticket_stands_out_and_ordinary_differences_do_not() {
        const DOLLAR: u64 = 1_000_000;
        assert_eq!(far_more(vec![DOLLAR, 9 * DOLLAR, DOLLAR, DOLLAR]), Some(4 * DOLLAR));
        // Four times nearly nothing is still nearly nothing.
        assert_eq!(far_more(vec![10, 900, 10, 10]), Some(DOLLAR));
        assert_eq!(far_more(vec![10, 9 * DOLLAR, 10]), None);
    }
}
