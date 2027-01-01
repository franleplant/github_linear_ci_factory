//! Changes of agents that merged before the agents heard a correction, and may have the same fault (FAC-32).
//! Nobody looks at them again because of it. They are found by the lines that they added, or else by what the
//! agent wrote about them, for a person to judge. What was repaired since is left out.

use ::corrections::{Correction, EarlierLine, EarlierWork, Found, KeptAt, Look};
use ::evidence::change::{self, FileChange};
use ::pulls::model::Version;
use ::pulls::{Pull, State};
use ::trouble::heard::sentences;
use code::model::Repo;
use code::packs::{Reader, fault};
use kernel::*;
use objects::{Source, walk};
use std::collections::{BTreeMap, BTreeSet};
use tickets::model::{Category, Ticket};
use tickets::ops::{CreateIn, Fields, create_whole};
use tickets::work::ReopenIn;

/// So many merged changes of one agent are looked through, and of all of them together.
const EACH: usize = 50;
const TOGETHER: usize = 100;
/// So much text is read for that, in bytes.
const TEXT: usize = 32 << 20;

/// The merged change with this name, if it is one.
fn pull(v: &View, about: &str) -> Result<Option<Pull>, Fault> {
    let id = about.strip_prefix("pull:").and_then(|n| n.parse::<u64>().ok());
    let p = id.map(|n| v.get::<Pull>(&n)).transpose()?.flatten();
    Ok(p.filter(|p| p.state == State::Merged && p.hidden.is_none()))
}
fn files(s: &Reader, p: &Pull) -> Result<Vec<FileChange>, Fault> {
    let Some(l) = &p.landed else { return Ok(vec![]) };
    match change::files(s, Some(l.before), l.commit).map_err(fault) {
        // Its commits are not there any more, so nobody can say what it added.
        Err(Fault::Refused(_)) => Ok(vec![]),
        other => other,
    }
}
fn added(f: &FileChange) -> impl Iterator<Item = (u32, &str)> {
    let lines: Vec<&str> = f.after.as_deref().unwrap_or_default().lines().collect();
    let all = f.hunks.iter().flat_map(|h| h.after.clone());
    all.filter_map(move |n| Some((n + 1, *lines.get(n as usize)?)))
}
/// Whether the branch that it went into still has the line. Someone may have repaired it since.
fn is_there(v: &View, s: &Reader, p: &Pull, path: &str, line: &str) -> Result<bool, Fault> {
    let repo = ::pulls::change::repo(v, &p.repo)?;
    let Some(tip) = ::pulls::change::tip(v, &repo, &p.into)? else { return Ok(false) };
    let tree = s.commit(tip).map_err(fault)?.tree;
    let Some(e) = walk::at_path(s, tree, path).map_err(fault)? else { return Ok(false) };
    let text = s.blob(e.id).map_err(fault)?;
    Ok(String::from_utf8_lossy(&text).lines().any(|l| l.trim() == line.trim()))
}

pub fn merged(v: &View, c: &Correction, who: &BTreeSet<String>, since: u64, look: &Look) -> Result<Found, Fault> {
    let (mut all, mut cut) = (Vec::new(), false);
    for agent in who {
        let its = v.by::<Pull>("author", &(agent, true), None, EACH)?;
        cut |= its.next.is_some() && its.items.last().is_some_and(|p| p.closed_at.is_some_and(|at| at >= since));
        for p in its.items {
            if p.state != State::Merged || p.hidden.is_some() || p.landed.as_ref().is_none_or(|l| l.at < since) {
                continue;
            }
            // Written before its agent heard of it, whenever it merged.
            let at = v.get::<Version>(&(p.id, p.versions))?.map_or(p.created_at, |x| x.at);
            if (look.before)(v, agent, at)? && !::corrections::is_done_again(v, c, &p.subject())? {
                all.push((at, p));
            }
        }
    }
    all.sort_by_key(|(at, p)| std::cmp::Reverse((*at, p.id)));
    cut |= all.len() > TOGETHER;
    all.truncate(TOGETHER);

    let mut readers: BTreeMap<String, Reader> = BTreeMap::new();
    let first = pull(v, &c.about)?;
    for p in all.iter().map(|(_, p)| p).chain(&first) {
        if !readers.contains_key(&p.repo) {
            readers.insert(p.repo.clone(), Reader::open(v, &p.repo)?);
        }
    }
    // What was wrong in the change that was corrected, if a line of it names that. Another has the same fault
    // if a line names all of the same.
    let sign = match first.as_ref().and_then(|p| Some((p, readers.get(&p.repo)?))) {
        Some((p, s)) => {
            let all = files(s, p)?;
            let named = all.iter().flat_map(added).map(|(_, l)| look.names(l)).filter(|n| n.len() >= look.enough);
            named.fold(BTreeSet::new(), |best, n| if n.len() > best.len() { n } else { best })
        }
        None => BTreeSet::new(),
    };
    let has_it = |names: &BTreeSet<String>| match sign.is_empty() {
        true => names.len() >= look.enough,
        false => names.is_superset(&sign),
    };

    let (mut items, mut looked_at, mut left) = (Vec::new(), 0, TEXT);
    let mut tickets = BTreeSet::new();
    for (at, p) in all {
        let Some(s) = readers.get(&p.repo) else { continue };
        if left == 0 {
            cut = true;
            break;
        }
        looked_at += 1;
        let its = files(s, &p)?;
        left = left.saturating_sub(its.iter().filter_map(|f| f.after.as_ref()).map(String::len).sum());
        let (mut line, mut repaired) = (None, false);
        for (f, n, text) in its.iter().filter(|f| !f.generated).flat_map(|f| added(f).map(move |(n, l)| (f, n, l))) {
            if !has_it(&look.names(text)) {
                continue;
            }
            if is_there(v, s, &p, &f.path, text)? {
                line = Some(EarlierLine { path: f.path.clone(), line: n, text: chat::text::excerpt(text.trim(), 160) });
                break;
            }
            repaired = true;
        }
        let words = || std::iter::once(p.title.as_str()).chain(sentences(&p.description));
        let said = words().find(|s| look.names(s).len() >= look.enough);
        if line.is_none() && (repaired || (said.is_none() && p.subject() != c.about)) {
            continue;
        }
        // The title is shown anyway.
        let said = said.filter(|s| line.is_none() && *s != p.title).map(|s| chat::text::excerpt(s, 160));
        let way = way(v, team_of(c), &p)?;
        if matches!(way, Some(Way::Open { .. })) {
            continue;
        }
        let cannot = way.is_none();
        if let Some(Way::Again { ticket, .. }) = way {
            tickets.insert(tickets::model::subject(&ticket));
        }
        items.push(EarlierWork { about: p.subject(), title: p.title, agent: p.author.member, at, said, line, cannot });
    }
    Ok(Found { items, tickets, looked_at, cut })
}

enum Way {
    /// The ticket that it was made for is open again already.
    Open { ticket: String },
    /// It was made for this ticket, which its agent goes on with, if that is still there.
    Again { ticket: String, same_agent: bool },
    /// It was made for none, so there is a new one in this team.
    New { team: String, agent: Option<String> },
}
/// The team that it is for, where a new ticket belongs.
fn team_of(c: &Correction) -> Option<String> {
    c.kept.as_ref().filter(|k| k.at == KeptAt::Team).and_then(|k| k.team.clone())
}
/// Whether this person can have this merged change repaired.
pub fn can_repair(v: &View, p: &Pull) -> Result<bool, Fault> {
    Ok(crate::exchanges::is_agent(v, &p.author.member)? && way(v, None, p)?.is_some())
}
/// How this person can have it done again. `None` if there is no team where they and the agent both work.
fn way(v: &View, kept: Option<String>, p: &Pull) -> Result<Option<Way>, Fault> {
    let agent = &p.author.member;
    let active = v.as_system("only whether the agent is still there", |v| {
        Ok(v.get::<Member>(agent)?.is_some_and(|m| m.active))
    })?;
    for id in p.closes.iter().filter(|_| p.links_count) {
        if let Some(t) = v.get::<Ticket>(id)?
            && v.level(&t.scope())? >= Level::Write
        {
            if !t.category.is_closed() {
                return Ok(Some(Way::Open { ticket: t.id }));
            }
            if t.category != Category::Done {
                continue;
            }
            let same_agent = active && t.assignee.as_ref() == Some(agent);
            return Ok(Some(Way::Again { ticket: t.id, same_agent }));
        }
    }
    for team in kept.into_iter().chain(v.teams_of(agent)?) {
        let does = v.as_system("whether the agent can work on tickets of this team", |v| {
            Ok(v.level_for(&Actor::member(agent, "run"), &Scope::team(&team))? >= Level::Write)
        })?;
        if v.level(&Scope::team(&team))? >= Level::Write && (does || !active) {
            return Ok(Some(Way::New { team, agent: active.then(|| agent.clone()) }));
        }
    }
    Ok(None)
}

/// Whom a new ticket goes to, and what it is about.
type New = (Option<String>, Vec<Pull>);

/// Has merged changes repaired, each by the agent that made it: in the ticket that it was made for, or in one
/// new ticket for all others of the agent in that repository. Gives the ticket of each.
pub fn repair(tx: &mut Tx, c: &Correction, work: &[&str]) -> Result<Vec<(String, String)>, Fault> {
    let mut given: Vec<(String, String)> = Vec::new();
    let mut new: BTreeMap<(String, String, String), New> = BTreeMap::new();
    for about in work {
        let p = pull(tx, about)?;
        let is_agents = match &p {
            Some(p) => crate::exchanges::is_agent(tx, &p.author.member)?,
            None => false,
        };
        let Some(p) = p.filter(|_| is_agents) else {
            return Err(Fault::not_found("merged pull request of an agent with that name. Give one such as pull:12"));
        };
        match way(tx, team_of(c), &p)? {
            Some(Way::Open { ticket }) => given.push((p.subject(), ticket)),
            Some(Way::Again { ticket, same_agent }) => {
                let why = Some(c.text.clone());
                tickets::work::reopen(tx, ReopenIn { ticket: ticket.clone(), why, same_agent })?;
                given.push((p.subject(), ticket));
            }
            Some(Way::New { team, agent }) => {
                let key = (team, p.repo.clone(), p.author.member.clone());
                new.entry(key).or_insert_with(|| (agent, vec![])).1.push(p);
            }
            None => {
                return Err(Fault::conflict(format!(
                    "Pull request {} was made for no ticket that you can open again, and you can write in no team of its agent. Leave it out, or ask someone who can.",
                    p.id
                )));
            }
        }
    }
    for ((team, repo, _), (assignee, pulls)) in new {
        // Whoever reads the ticket may not be able to read the repository, so nothing of its words is here.
        let (title, says) = match pulls.as_slice() {
            [p] => (format!("Put pull request {} right", p.id), "this merged. Change what it does"),
            all => (format!("Put {} merged pull requests right", all.len()), "these merged. Change what they do"),
        };
        let list: Vec<String> = pulls.iter().map(|p| format!("- {}", p.subject())).collect();
        let description = format!("> {}\n\nThis was said after {says} differently:\n\n{}", c.text, list.join("\n"));
        let known = tx.get::<Repo>(&repo)?.map(|_| vec![repo]);
        let set = Fields { description: Some(description), assignee, repositories: known, ..Fields::default() };
        let i = CreateIn {
            team,
            title,
            set,
            backlog: false,
            blocked_by: vec![],
            parent: None,
            found_while: None,
            unrelated: true,
            temporary_hours: None,
        };
        let t = create_whole(tx, i)?;
        given.extend(pulls.iter().map(|p| (p.subject(), t.id.clone())));
    }
    Ok(given)
}
