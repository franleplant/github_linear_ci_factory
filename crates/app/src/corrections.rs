//! Where a correction of an agent can be kept (FAC-32). See `corrections::Places`.

use crate::exchanges::is_agent;
use ::chat::model::Message;
use ::code::model::{HEADS, Ref, Repo};
use ::code::ops::edit::{Edit, EditIn, FileEdit};
use ::corrections::{Choice, Correction, Kept, KeptAt, Places, Standing, Start, Work};
use ::pulls::Pull;
use agents::definition::Definition;
use agents::hands::{Library, NAMES};
use agents::memory;
use agents::ops::{Agent, AgentVersion, Save, SaveIn, may_change};
use agents::work::{Entry, Part, Session};
use kernel::*;
use pulls::model::State;
use pulls::ops::{Create, CreateIn};
use rulebook::{Proposal, ProposalState};
use serde_json::json;
use std::collections::BTreeSet;
use workflows::model::Run;

pub fn places() -> Places {
    Places { work, choices, keep, change, stands, start }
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
        if a.definition.memory {
            all.push(Choice { at: KeptAt::Memory, reaches: only.clone(), may: memory::may_teach(v, &c.agent)? });
        }
        all.push(Choice { at: KeptAt::Instructions, reaches: only, may: may_change(v, &m)? });
    }
    if let Some(repo) = c.place.0.strip_prefix("repo:") {
        let known = v.service::<Library>()?.0.read(v, repo, None)?;
        let path = known.first().map_or(NAMES[0], |(g, _)| g.path.as_str());
        let at = KeptAt::Guidance { repo: repo.into(), path: path.into() };
        all.push(Choice { at, reaches: readers(v, &c.place)?, may: v.level(&c.place)? >= Level::Write });
    }
    Ok(all)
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

fn keep(tx: &mut Tx, c: &Correction, at: &KeptAt) -> Result<Option<String>, Fault> {
    match at {
        KeptAt::Memory => memory::teach(tx, &c.agent, None, Some(&c.text), &c.place, c.run.as_deref()).map(|()| None),
        KeptAt::Instructions => instruct(tx, c, None, Some(&c.text)).map(|()| None),
        KeptAt::Guidance { repo, path } => {
            if !NAMES.contains(&path.as_str()) {
                return Err(Fault::invalid(format!("Agents read guidance only from {}.", NAMES.join(", "))));
            }
            guide(tx, c, repo, path, None, Some(&c.text)).map(Some)
        }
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
        KeptAt::Rule { proposal } => match v.get::<Proposal>(proposal)?.map(|p| p.state) {
            Some(ProposalState::Open) => Standing::Waits,
            Some(ProposalState::Agreed) => Standing::Holds,
            _ => Standing::Gone,
        },
    })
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
