//! Where a correction of an agent can be kept (FAC-32). See `corrections::Places`.

use crate::exchanges::is_agent;
use ::chat::model::Message;
use ::code::model::{HEADS, Ref, Repo};
use ::code::ops::edit::{Edit, EditIn, FileEdit};
use ::corrections::{
    Asked, Choice, Correction, EarlierWork, Kept, KeptAt, Places, Standing, Start, Work, agents_of, told_at,
};
use ::pulls::Pull;
use ::trouble::heard::sentences;
use ::trouble::{self as trouble, TroubleKind};
use agents::definition::Definition;
use agents::hands::{Library, NAMES};
use agents::memory;
use agents::ops::{Agent, AgentVersion, Save, SaveIn, may_change};
use agents::work::{Entry, Part, Session};
use kernel::*;
use pulls::comments::Thread;
use pulls::model::{Review, State};
use pulls::ops::{Create, CreateIn};
use rulebook::{Proposal, ProposalState};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use tickets::model::{Category, Ticket};
use tickets::sent_back::{self, SentBack};
use tickets::work::ReopenIn;
use workflows::model::Run;

pub fn places() -> Places {
    let (merged, repair) = (crate::merged_before::merged, crate::merged_before::repair);
    Places {
        work,
        choices,
        keep,
        change,
        stands,
        like,
        asked,
        finished,
        merged,
        repair,
        redo,
        may_redo,
        is_done,
        tell,
        start,
        believed: crate::beliefs::believed,
        resting: crate::beliefs::resting,
        put_right: crate::beliefs::put_right,
        reword: crate::beliefs::reword,
        came: crate::beliefs::came,
        may_know_of: crate::beliefs::may_know_of,
    }
}

fn work(v: &View, about: &str) -> Result<Option<Work>, Fault> {
    let (kind, id) = about.split_once(':').unwrap_or_default();
    let found = match kind {
        "pull" => match id.parse().ok().map(|n| v.get::<Pull>(&n)).transpose()?.flatten() {
            Some(p) => {
                let author = [(p.author.member.clone(), p.author.run.clone())];
                let all = author.into_iter().chain(p.contributors.iter().map(|c| (c.member.clone(), c.run.clone())));
                let mut found = None;
                for (agent, run) in all {
                    if found.is_none() && is_agent(v, &agent)? {
                        found = Some(Work { agent, place: p.scope(), run });
                    }
                }
                found
            }
            None => None,
        },
        "ticket" => match v.get::<Ticket>(&id.to_owned())? {
            Some(t) => sent_back::whose(v, &t)?.map(|a| Work { agent: a.member, place: t.scope(), run: a.run }),
            None => None,
        },
        "run" => {
            let run = v.get::<Run>(&id.to_owned())?;
            // Whoever sees the run may still not see all that the agent read in it.
            match (run, v.as_system("only which agent it was", |v| v.list::<Session>(&(id,), None, 1))?.items.pop()) {
                (Some(r), Some(s)) => Some(Work { agent: s.agent, place: r.place, run: Some(r.id) }),
                _ => None,
            }
        }
        "message" => match v.by::<Message>("id", &(id,), None, 1)?.items.pop() {
            Some(m) if is_agent(v, &m.by)? => Some(Work { agent: m.by, place: m.place, run: None }),
            _ => None,
        },
        "flag" => agents::flags::whose(v, id)?.map(|(agent, place, run)| Work { agent, place, run }),
        "trouble" => match trouble::one(v, id)? {
            Some(t) => {
                // Of a rule that nobody set, whoever announced it. Otherwise whoever did it last.
                let sign = if t.kind == TroubleKind::Invented { t.signs.first() } else { t.signs.last() };
                sign.map(|s| Work { agent: s.sign.agent.clone(), place: t.place.clone(), run: s.sign.run.clone() })
            }
            None => None,
        },
        // Said on its page, about nothing in particular that it did. Everyone here can read that page.
        "agent" if is_agent(v, id)? => Some(Work { agent: id.to_owned(), place: Scope::org(), run: None }),
        _ => None,
    };
    Ok(match found {
        Some(w) if v.level(&w.place)? >= Level::Read => Some(w),
        _ => None,
    })
}

fn choices(v: &View, c: &Correction) -> Result<Vec<Choice>, Fault> {
    let mut all = Vec::new();
    let only = BTreeSet::from([c.agent.clone()]);
    if let (Some(m), Some(a)) = (v.get::<Member>(&c.agent)?, v.get::<Agent>(&c.agent)?) {
        // Memory is given only where all readers can read what it came from. What was said about the agent
        // itself came from no place of work, and has to reach all of its work.
        if a.definition.memory && !c.about.starts_with("agent:") {
            all.push(Choice {
                at: KeptAt::Memory,
                team: None,
                reaches: only.clone(),
                may: memory::may_teach(v, &c.agent)?,
            });
        }
        all.push(Choice { at: KeptAt::Instructions, team: None, reaches: only, may: may_change(v, &m)? });
    }
    let teams = v.teams_of(&c.agent)?.into_iter().map(|team| (KeptAt::Team, Some(team)));
    for (at, team) in teams.chain([(KeptAt::Everyone, None)]) {
        let place = place_of(team.as_deref());
        if v.level(&place)? >= Level::Read {
            let (reaches, may) = (agents_of(v, &at, team.as_deref())?, v.level(&place)? >= Level::Manage);
            all.push(Choice { at, team, reaches, may });
        }
    }
    if let Some(repo) = c.place.0.strip_prefix("repo:") {
        let known = v.service::<Library>()?.0.read(v, repo, None)?;
        let path = known.first().map_or(NAMES[0], |(g, _)| g.path.as_str());
        let at = KeptAt::Guidance { repo: repo.into(), path: path.into() };
        all.push(Choice { at, team: None, reaches: readers(v, &c.place)?, may: v.level(&c.place)? >= Level::Write });
    }
    Ok(all)
}
/// Where someone decides for all agents that it reaches.
fn place_of(team: Option<&str>) -> Scope {
    team.map_or_else(Scope::org, Scope::team)
}
/// The agents that can read a place, and so its guidance.
fn readers(v: &View, place: &Scope) -> Result<BTreeSet<String>, Fault> {
    let mut all = BTreeSet::new();
    for m in v.list::<Member>(&(), None, usize::MAX)?.items {
        if m.active && m.is_agent() && v.level_for(&Actor::member(&m.id, "run"), place)? >= Level::Read {
            all.insert(m.id);
        }
    }
    Ok(all)
}

fn keep(tx: &mut Tx, c: &Correction, at: &KeptAt, team: Option<&str>) -> Result<Option<String>, Fault> {
    match at {
        KeptAt::Memory => memory::teach(tx, &c.agent, None, Some(&c.text), &c.place, c.run.as_deref()).map(|()| None),
        KeptAt::Instructions => instruct(tx, c, None, Some(&c.text)).map(|()| None),
        KeptAt::Guidance { repo, path } => {
            if !NAMES.contains(&path.as_str()) {
                return Err(Fault::invalid(format!("Agents read guidance only from {}.", NAMES.join(", "))));
            }
            guide(tx, c, repo, path, None, Some(&c.text)).map(Some)
        }
        KeptAt::Team => {
            // Only teams of whoever was corrected were shown as a choice.
            let team = team.ok_or_else(|| Fault::invalid("Say which team, as its choice does."))?;
            if !tx.is_in_team(&c.agent, team)? {
                return Err(Fault::not_found("such team of this agent"));
            }
            tx.require(&Scope::team(team), Level::Manage).map(|()| None)
        }
        KeptAt::Everyone => tx.require(&Scope::org(), Level::Manage).map(|()| None),
        KeptAt::Rule { proposal } => match tx.get::<Proposal>(proposal)? {
            Some(p) if !matches!(p.state, ProposalState::Declined | ProposalState::Dropped) => Ok(None),
            Some(_) => Err(Fault::conflict("This rule was declined or dropped. Propose another.")),
            None => Err(Fault::not_found("proposed rule with this identifier")),
        },
    }
}
fn change(tx: &mut Tx, c: &Correction, k: &Kept, new: Option<&str>) -> Result<Option<String>, Fault> {
    match &k.at {
        KeptAt::Memory => memory::teach(tx, &c.agent, Some(&c.text), new, &c.place, c.run.as_deref()).map(|()| None),
        KeptAt::Instructions => instruct(tx, c, Some(&c.text), new).map(|()| None),
        KeptAt::Guidance { repo, path } => guide(tx, c, repo, path, Some(&c.text), new).map(Some),
        // Its text is only here.
        KeptAt::Team | KeptAt::Everyone => tx.require(&place_of(k.team.as_deref()), Level::Manage).map(|()| None),
        KeptAt::Rule { .. } => match new {
            Some(_) => Err(Fault::conflict("This is kept as a rule. Change the rule, which says what counts.")),
            None => Err(Fault::conflict("This is kept as a rule. End the rule, and this ends with it.")),
        },
    }
}

/// A text with one line of it replaced, added at the end if there was none, or taken out.
fn with_line(text: &str, old: Option<&str>, new: Option<&str>) -> Option<String> {
    let line = |t: &str| format!("- {}", t.trim());
    let Some(old) = old.map(line) else {
        return new.map(|n| format!("{}\n{}\n", text.trim_end(), line(n)));
    };
    let new = new.map(line);
    text.contains(&old).then(|| match new {
        Some(n) => text.replacen(&old, &n, 1),
        None => text.replacen(&format!("{old}\n"), "", 1).replacen(&old, "", 1),
    })
}
fn instruct(tx: &mut Tx, c: &Correction, old: Option<&str>, new: Option<&str>) -> Result<(), Fault> {
    let agent = tx.get::<Agent>(&c.agent)?;
    let a =
        agent.ok_or_else(|| Fault::conflict("This agent works elsewhere, so its instructions are not kept here."))?;
    let instructions = match with_line(&a.definition.instructions, old, new) {
        Some(t) => t.trim_end().to_owned(),
        // Someone took it out already.
        None if new.is_none() => return Ok(()),
        None => return Err(gone()),
    };
    let saved = tx.get::<AgentVersion>(&(a.id.clone(), a.version))?;
    let text = saved.ok_or_else(|| Fault::Broken("agents: a version without its text".into()))?.text;
    let definition = Definition { instructions, ..a.definition };
    let save = SaveIn { agent: Some(a.id), text: Some(text), definition: Some(definition), sponsor: None };
    Save::run(tx, save).map(drop)
}
fn gone() -> Fault {
    Fault::conflict(
        "Someone took this out or reworded it where it was kept. Retire it, and propose another if it should hold.",
    )
}

/// Proposes a change to the guidance of a repository, like any other pull request.
fn guide(
    tx: &mut Tx,
    c: &Correction,
    repo: &str,
    path: &str,
    old: Option<&str>,
    new: Option<&str>,
) -> Result<String, Fault> {
    let place = Scope::repo(repo);
    tx.require(&place, Level::Write)?;
    let missing = || Fault::not_found("such repository");
    let r = tx.get::<Repo>(&repo.to_owned())?.ok_or_else(missing)?;
    let known = tx.service::<Library>()?.0.read(tx, repo, None)?;
    let before = known.into_iter().find(|(g, _)| g.path == path).map(|(_, t)| t);
    let text = with_line(before.as_deref().unwrap_or("# How to work here\n"), old, new).ok_or_else(gone)?;
    let from = tx.get::<Ref>(&(repo.to_owned(), format!("{HEADS}{}", r.default_branch)))?.map(|f| f.target());
    let from = from.ok_or_else(|| Fault::conflict("This repository has no code yet."))?;
    let path = path.to_owned();
    let edit = if before.is_some() { FileEdit::Write { path, text } } else { FileEdit::Add { path, text } };
    let title = match (old, new) {
        (None, _) => "Say how agents should work here",
        (_, Some(_)) => "Change how agents should work here",
        _ => "Take back how agents should work here",
    };
    let branch = format!("correction-{}", &tx.new_id()[..8]);
    let edit = EditIn {
        repo: repo.into(),
        branch: None,
        from: Some(from),
        new_branch: Some(branch.clone()),
        message: title.into(),
        changes: vec![edit],
    };
    Edit::run(tx, edit)?;
    // Whoever can read the repository may not be able to read what was corrected.
    let because = if c.place == place { format!("\n\nBecause of {}.", c.about) } else { String::new() };
    let says = new.or(old).unwrap_or_default();
    let create = json!({ "repo": repo, "branch": branch, "title": title, "description": format!("> {says}{because}") });
    let create: CreateIn = serde_json::from_value(create).map_err(|e| Fault::invalid(e.to_string()))?;
    Ok(Create::run(tx, create)?.pull.subject())
}

fn stands(v: &View, c: &Correction, k: &Kept) -> Result<Standing, Fault> {
    let is = |there: bool| if there { Standing::Holds } else { Standing::Gone };
    Ok(match &k.at {
        KeptAt::Memory => is(memory::knows(v, &c.agent, &c.text)?),
        KeptAt::Instructions => {
            is(v.get::<Agent>(&c.agent)?.is_some_and(|a| a.definition.instructions.contains(&c.text)))
        }
        KeptAt::Guidance { repo, .. } => {
            let number = k.through.as_ref().and_then(|p| p.strip_prefix("pull:")?.parse().ok());
            let pull = number.map(|n| v.get::<Pull>(&n)).transpose()?.flatten();
            let all = v.service::<Library>()?.0.read(v, repo, None)?;
            match pull {
                _ if all.iter().any(|(_, t)| t.contains(&c.text)) => Standing::Holds,
                Some(p) if !matches!(p.state, State::Merged | State::Closed) => Standing::Waits,
                _ => Standing::Gone,
            }
        }
        KeptAt::Team => {
            let place = place_of(k.team.as_deref());
            is(v.get::<kernel::access::Place>(&place.0)?.is_some())
        }
        KeptAt::Everyone => Standing::Holds,
        KeptAt::Rule { proposal } => match v.get::<Proposal>(proposal)?.map(|p| p.state) {
            Some(ProposalState::Open) => Standing::Waits,
            Some(ProposalState::Agreed) => Standing::Holds,
            _ => Standing::Gone,
        },
    })
}

/// When these agents did the same again, for what Plumbline watches for by itself.
fn like(v: &View, c: &Correction, who: &BTreeSet<String>) -> Result<Option<Vec<u64>>, Fault> {
    match c.about.split_once(':') {
        Some(("flag", id)) => agents::flags::same_kind(v, id, who),
        Some(("trouble", id)) => trouble::same_kind(v, id, who),
        Some(("pull" | "ticket", _)) => asked_again(v, c, who),
        _ => Ok(None),
    }
}

/// How many reviews and comments are looked at.
const LOOKED_AT: usize = 500;
const DAY: u64 = 24 * 3_600_000;

/// What people asked for in reviews of these agents' changes, or when they opened a ticket of theirs again, in words like those of the correction, from
/// a week before it was kept, and from then on only of agents that had heard it. Not known if nobody ever
/// did, as it was corrected for another reason.
fn asked_again(v: &View, c: &Correction, who: &BTreeSet<String>) -> Result<Option<Vec<u64>>, Fault> {
    let Some(kept) = c.kept.as_ref().map(|k| k.when) else { return Ok(None) };
    let last = u64::MAX - kept.saturating_add(7 * DAY);
    let mut pulls = BTreeSet::new();
    let mut all = Vec::new();
    for r in v.by_from::<Review>("asked", &(), &(last,), LOOKED_AT)?.items {
        if r.at < kept.saturating_sub(7 * DAY) {
            break;
        }
        if !sentences(&r.text).any(|s| ::corrections::says_the_same(s, &c.text)) {
            continue;
        }
        let Some(w) = work(v, &format!("pull:{}", r.pull))?.filter(|w| who.contains(&w.agent)) else { continue };
        let knew = !c.is_for_many() || told_at(v, c, &w.agent)?.is_some_and(|t| t <= r.at);
        // Asked twice about one version of a change, it is one time.
        if (r.at < kept || knew) && pulls.insert((r.pull, r.version)) {
            all.push(r.at);
        }
    }
    for s in v.by_from::<SentBack>("latest", &(), &(last,), LOOKED_AT)?.items {
        if s.at < kept.saturating_sub(7 * DAY) {
            break;
        }
        if !who.contains(&s.did.member) || !sentences(&s.why).any(|w| ::corrections::says_the_same(w, &c.text)) {
            continue;
        }
        let knew = !c.is_for_many() || told_at(v, c, &s.did.member)?.is_some_and(|t| t <= s.done_at);
        // Finished before, it says nothing about whether the agent heeds it.
        if s.at < kept || (knew && s.done_at >= kept) {
            all.push(s.at);
        }
    }
    all.sort_unstable_by_key(|at| std::cmp::Reverse(*at));
    Ok((!all.is_empty()).then_some(all))
}
/// One entry for each sentence of a review that asks for changes, of a comment on lines, and of why a ticket
/// was opened again.
fn asked(v: &View, person: &str) -> Result<Vec<Asked>, Fault> {
    let since = v.now().saturating_sub(28 * DAY);
    let mut said = Vec::new();
    for r in v.by::<Review>("asked", &(), None, LOOKED_AT)?.items {
        if r.by.member == person && r.at >= since {
            said.push((r.pull, r.at, r.text));
        }
    }
    for t in v.by::<Thread>("asked", &(), None, LOOKED_AT)?.items {
        if t.by.member == person && t.at >= since {
            let m = v.by::<Message>("id", &(&t.id,), None, 1)?.items.pop();
            said.extend(m.map(|m| (t.pull, t.at, m.text)));
        }
    }
    said.sort_by_key(|(_, at, _)| std::cmp::Reverse(*at));
    let mut agents = BTreeMap::new();
    let mut all = Vec::new();
    for (pull, at, text) in said {
        let about = format!("pull:{pull}");
        if let std::collections::btree_map::Entry::Vacant(e) = agents.entry(pull) {
            e.insert(work(v, &about)?.map(|w| w.agent));
        }
        if let Some(Some(agent)) = agents.get(&pull) {
            let one = |s: &str| Asked { about: about.clone(), agent: agent.clone(), at, text: s.to_owned() };
            all.extend(sentences(&text).filter(|s| !s.is_empty()).map(one));
        }
    }
    for s in v.by::<SentBack>("latest", &(), None, LOOKED_AT)?.items {
        // It may be in another team by now.
        if s.by.member != person || s.at < since || v.get::<Ticket>(&s.ticket)?.is_none() {
            continue;
        }
        let one = |w: &str| Asked {
            about: tickets::model::subject(&s.ticket),
            agent: s.did.member.clone(),
            at: s.at,
            text: w.to_owned(),
        };
        all.extend(sentences(&s.why).filter(|w| !w.is_empty()).map(one));
    }
    all.sort_by_key(|a| std::cmp::Reverse(a.at));
    Ok(all)
}
/// So many finished tickets of an agent are looked through, and of all of them together.
const EACH: usize = 50;
const TOGETHER: usize = 300;

fn finished(v: &View, who: &BTreeSet<String>, since: u64) -> Result<(Vec<EarlierWork>, bool), Fault> {
    let (mut all, mut cut) = (Vec::new(), false);
    for agent in who {
        // The latest closed first.
        let its = v.by::<Ticket>("assignee", &(agent, true), None, EACH)?;
        cut |= its.next.is_some() && its.items.last().is_some_and(|t| t.closed_at.is_some_and(|at| at >= since));
        all.extend(its.items.into_iter().filter_map(|t| {
            let at = t.closed_at.filter(|at| *at >= since && t.category == Category::Done)?;
            let by = t.word.as_ref().filter(|w| w.by.member == *agent)?.by.clone();
            Some((at, t, by))
        }));
    }
    all.sort_by(|a, b| (b.0, &a.1.id).cmp(&(a.0, &b.1.id)));
    cut |= all.len() > TOGETHER;
    all.truncate(TOGETHER);
    let one = |(at, t, by): (u64, Ticket, Author)| {
        let said = crate::away::how_it_ended(v, &t, &by)?;
        Ok(EarlierWork { about: t.subject(), title: t.title, agent: by.member, at, said, line: None, cannot: false })
    };
    Ok((all.into_iter().map(one).collect::<Result<_, Fault>>()?, cut))
}
fn is_done(v: &View, ticket: &str) -> Result<Option<bool>, Fault> {
    Ok(v.get::<Ticket>(&ticket.to_owned())?.map(|t| t.category == Category::Done))
}
fn may_redo(v: &View, about: &str) -> Result<bool, Fault> {
    let t = v.get::<Ticket>(&about.trim_start_matches("ticket:").to_owned())?;
    t.map_or(Ok(false), |t| Ok(v.level(&t.scope())? >= Level::Write))
}
fn redo(tx: &mut Tx, about: &str, why: &str) -> Result<(), Fault> {
    let none = || Fault::not_found("finished ticket of an agent with that name. Give one such as ticket:k3f9");
    let id = about.strip_prefix("ticket:").ok_or_else(none)?;
    let t = tx.get::<Ticket>(&id.to_owned())?.ok_or_else(none)?;
    let Some(w) = t.word.as_ref().filter(|_| t.category == Category::Done) else { return Err(none()) };
    // One that stopped since cannot do it again. Then it is for whoever takes it.
    let there = tx.as_system("only whether the agent is still there", |tx| {
        Ok(tx.get::<Member>(&w.by.member)?.is_some_and(|m| m.active))
    })?;
    let same_agent = there && t.assignee.as_ref() == Some(&w.by.member);
    tickets::work::reopen(tx, ReopenIn { ticket: id.into(), why: Some(why.into()), same_agent }).map(drop)
}
fn tell(tx: &mut Tx, agent: &str, text: &str) -> Result<bool, Fault> {
    let by = tx.actor().author();
    tx.as_system("a person who may decide it said it to this agent", |tx| agents::own::tell_agent(tx, agent, &by, text))
}
/// What holds for an agent because of its teams, for the start of its task.
pub fn for_teams(v: &View, agent: &str) -> Result<Vec<String>, Fault> {
    Ok(::corrections::for_agent(v, agent)?.into_iter().map(|c| c.text).collect())
}
/// The same for whoever begins on a ticket, with where each comes from.
pub fn for_reader(v: &View) -> Result<Vec<(String, String)>, Fault> {
    let me = &v.actor().member;
    if !is_agent(v, me)? {
        return Ok(vec![]);
    }
    Ok(::corrections::for_agent(v, me)?.into_iter().map(|c| (c.subject(), c.text)).collect())
}

fn start(v: &View, e: &Event) -> Result<Option<Start>, Fault> {
    let n = |f: &str| e.data[f].as_u64().unwrap_or_default();
    let run = e.data["run"].as_str().unwrap_or_default().to_owned();
    // It says how many entries there are, so the newest is the one before.
    let newest = n("entry").saturating_sub(1);
    let Some(entry) = v.get::<Entry>(&(run.clone(), n("at"), n("item"), newest))? else { return Ok(None) };
    let Part::Began { system, .. } = entry.part else { return Ok(None) };
    let session = v.get::<Session>(&(run.clone(), n("at"), n("item")))?;
    Ok(session.map(|s| Start { run, agent: s.agent, told: system }))
}

#[cfg(test)]
mod tests {
    use super::with_line;

    #[test]
    fn a_line_is_added_changed_and_taken_out_and_the_rest_stays() {
        let first = with_line("Be brief.", None, Some("Round up.")).unwrap();
        assert_eq!(first, "Be brief.\n- Round up.\n");
        let second = with_line(&first, Some("Round up."), Some("Round down.")).unwrap();
        assert_eq!(second, "Be brief.\n- Round down.\n");
        assert_eq!(with_line(&second, Some("Round down."), None).unwrap(), "Be brief.\n");
        assert_eq!(with_line("Be brief.", Some("Round up."), None), None);
    }
}
