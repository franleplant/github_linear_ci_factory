//! What people follow (NAV-11).

use crate::model::*;
use crate::sort::Sources;
use crate::tell::changed;
use kernel::tx::Happened;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BTreeMap;

/// What can be followed besides repositories and the paths in them, by the first part of its name.
const OBJECTS: [&str; 5] = ["ticket", "project", "document", "pull", "workflow"];

fn is_object(subject: &str) -> bool {
    subject.split_once(':').is_some_and(|(kind, id)| OBJECTS.contains(&kind) && !id.is_empty())
}
/// Whether a file is what a followed path names, or is under it.
fn is_under(file: &str, path: &str) -> bool {
    file.strip_prefix(path).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// What was chosen about an object and about what it is in, nearest first: by one member, or by
/// everyone.
fn choices(v: &View, about: &str, place: &Scope, member: Option<&str>) -> Result<Vec<Follow>, Fault> {
    let sources = v.service::<Sources>()?;
    let at = |s: String| -> Result<Vec<Follow>, Fault> {
        match member {
            Some(m) => Ok(v.get::<Follow>(&(m.to_owned(), s))?.into_iter().collect()),
            None => Ok(v.by::<Follow>("subject", &(s,), None, usize::MAX)?.items),
        }
    };
    let mut all = at(about.to_owned())?;
    for s in (sources.around)(v, about)? {
        all.extend(at(s)?);
    }
    if place.0.starts_with("repo:") && place.0 != about {
        let mut on_paths = match member {
            Some(m) => v.by::<Follow>("path", &(&place.0, m), None, usize::MAX)?.items,
            None => v.by::<Follow>("path", &(&place.0,), None, usize::MAX)?.items,
        };
        if !on_paths.is_empty() {
            let files = (sources.paths)(v, about)?;
            on_paths.retain(|f| f.path().is_some_and(|(_, p)| files.iter().any(|f| is_under(f, p))));
            // The longest is the nearest.
            on_paths.sort_by_key(|f| Reverse(f.subject.len()));
            all.extend(on_paths);
        }
        all.extend(at(place.0.clone())?);
    }
    Ok(all)
}

/// What one member chose nearest to an object.
pub(crate) fn chosen(v: &View, member: &str, about: &str, place: &Scope) -> Result<Option<Follow>, Fault> {
    Ok(choices(v, about, place, Some(member))?.into_iter().next())
}

/// Everyone who hears news of an object, and through what.
pub(crate) fn followers(v: &View, about: &str, place: &Scope) -> Result<Vec<(String, String)>, Fault> {
    let mut nearest = BTreeMap::new();
    for f in choices(v, about, place, None)? {
        nearest.entry(f.member).or_insert((f.following, f.subject));
    }
    let on = nearest.into_iter().filter(|(_, (following, _))| *following == Following::On);
    Ok(on.map(|(member, (_, through))| (member, through)).collect())
}

/// Whoever does something to an object, or is asked to, follows it from then on, unless they chose
/// otherwise. Agents are left out: they are told what is meant for them, and they take part in a
/// great deal.
pub(crate) fn takes_part(tx: &mut Tx, member: &str, about: &str, at: u64) -> Result<(), Fault> {
    if crate::routes::chosen(tx, member)?.only_by_hand {
        return Ok(());
    }
    if !is_object(about) || !tx.get::<Member>(&member.to_owned())?.is_some_and(|m| m.is_active_person()) {
        return Ok(());
    }
    if tx.get::<Follow>(&(member.to_owned(), about.to_owned()))?.is_some() {
        return Ok(());
    }
    tx.put(&Follow { member: member.into(), subject: about.into(), following: Following::On, chosen: false, at })?;
    changed(tx, member)
}
pub(crate) fn took_part(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    // What a run did is not what whoever answers for it did.
    if h.actor.run.is_some() { Ok(()) } else { takes_part(tx, &h.actor.member, &h.event.subject, h.at) }
}

fn me(v: &View) -> Result<String, Fault> {
    let me = v.actor().member.clone();
    if me.is_empty() { Err(Fault::refuse(kernel::op::RefusalCode::SignIn, "Sign in to do this.")) } else { Ok(me) }
}

/// Where something that can be followed is, if whoever asks can read it.
fn place_of(v: &View, subject: &str) -> Result<Option<Scope>, Fault> {
    let repo = subject.split_once('#').map_or(subject, |(r, _)| r);
    if repo.starts_with("repo:") {
        let scope = Scope(repo.to_owned());
        return Ok((v.level(&scope)? >= Level::Read && v.is_taken::<Place>(&scope.0)?).then_some(scope));
    }
    if is_object(subject) { v.place_of(subject) } else { Ok(None) }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Which {
    /// What it is about, such as `ticket:k3f9`, `project:k3f9`, `pull:12`, `workflow:k3f9`,
    /// `repo:k3f9`, or a path in a repository, such as `repo:k3f9#src/api`.
    pub subject: String,
}
/// Whether you follow something.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "FollowState")]
pub struct Standing {
    pub subject: String,
    pub title: Option<String>,
    /// What counts for it. Absent if nothing was chosen for it or for what it is in.
    pub following: Option<Following>,
    /// Where that was chosen: the object itself, or what it is in.
    pub through: Option<String>,
    /// You chose it. Otherwise it came from taking part.
    pub chosen: bool,
    /// Milliseconds since 1970.
    pub at: Option<u64>,
}
fn standing(v: &View, f: Option<Follow>, subject: String) -> Result<Standing, Fault> {
    Ok(Standing {
        title: (v.service::<Sources>()?.title)(v, &subject)?,
        subject,
        following: f.as_ref().map(|f| f.following),
        chosen: f.as_ref().is_some_and(|f| f.chosen),
        at: f.as_ref().map(|f| f.at),
        through: f.map(|f| f.subject),
    })
}
fn nearest(v: &View, subject: String) -> Result<Standing, Fault> {
    let me = me(v)?;
    let place = place_of(v, &subject)?.ok_or_else(|| Fault::not_found("such thing to follow"))?;
    let own = v.get::<Follow>(&(me.clone(), subject.clone()))?;
    let f = match own {
        Some(own) => Some(own),
        // A path is in its folders and its repository.
        None if subject.contains('#') => {
            let mut all = v.by::<Follow>("path", &(&place.0, &me), None, usize::MAX)?.items;
            all.retain(|f| is_under(&subject, &f.subject));
            all.sort_by_key(|f| Reverse(f.subject.len()));
            all.into_iter().next().map_or_else(|| v.get::<Follow>(&(me, place.0.clone())), |f| Ok(Some(f)))?
        }
        None => chosen(v, &me, &subject, &place)?,
    };
    standing(v, f, subject)
}

operation!(Get: Which => Standing, "inbox.follows", "Whether you follow it", "Whether you follow an object, a repository or a path in it, and whether you chose that for it or for something it is in.");
impl Query for Get {
    fn run(v: &View, i: Which) -> Result<Standing, Fault> {
        nearest(v, i.subject)
    }
}

/// What to do about something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FollowChoice {
    /// Hear all news of it.
    Follow,
    /// Hear no news of it, even after taking part.
    Unfollow,
    /// Hear only what is meant for exactly you, such as a request or a decision.
    Mute,
    /// Forget what was chosen: what it is in counts again, and taking part follows it.
    Automatic,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetIn {
    /// As in `inbox.follows`.
    pub subject: String,
    pub choice: FollowChoice,
}
operation!(Set: SetIn => Standing, "inbox.follow", "Follow or mute", "Chooses what you hear of a ticket, project, document, pull request, workflow, repository, or a path in a repository. What was chosen nearest to an object counts: the object itself, then what it is in.");
impl Command for Set {
    fn run(tx: &mut Tx, i: SetIn) -> Result<Standing, Fault> {
        let me = me(tx)?;
        let subject = i.subject.trim_end_matches('/').to_owned();
        let old = tx.get::<Follow>(&(me.clone(), subject.clone()))?;
        // What one can no longer see can still be given up.
        let giving_up = i.choice == FollowChoice::Automatic && old.is_some();
        if !giving_up && place_of(tx, &subject)?.is_none() {
            return Err(Fault::not_found("such thing to follow"));
        }
        if subject.ends_with('#') {
            return Err(Fault::invalid(
                "Name a path after the #, or leave the # out to choose for the whole repository.",
            ));
        }
        let following = match i.choice {
            FollowChoice::Follow => Some(Following::On),
            FollowChoice::Unfollow => Some(Following::Off),
            FollowChoice::Mute => Some(Following::Muted),
            FollowChoice::Automatic => None,
        };
        match (following, old) {
            (Some(following), _) => {
                let f = Follow { member: me.clone(), subject: subject.clone(), following, chosen: true, at: tx.now() };
                tx.put(&f)?;
            }
            (None, Some(old)) => tx.remove(&old)?,
            (None, None) => {}
        }
        tx.emit(&Scope::member(&me), &crate::model::subject(&me), &FollowChanged { member: me.clone() })?;
        if giving_up && place_of(tx, &subject)?.is_none() { standing(tx, None, subject) } else { nearest(tx, subject) }
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    /// From the previous page.
    #[serde(default)]
    pub after: Option<String>,
    /// How many at most, up to 200. 50 if left out.
    #[serde(default)]
    pub limit: Option<usize>,
}
operation!(List: ListIn => kernel::tx::Page<Standing>, "inbox.following", "What you follow", "Everything you follow, muted, or chose not to follow, and what taking part made you follow. The latest comes first.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<kernel::tx::Page<Standing>, Fault> {
        let me = me(v)?;
        let page = v.by::<Follow>("latest", &(me,), i.after.as_deref(), i.limit.unwrap_or(50).clamp(1, 200))?;
        let mut items = Vec::new();
        for f in page.items {
            let subject = f.subject.clone();
            items.push(standing(v, Some(f), subject)?);
        }
        Ok(kernel::tx::Page { items, next: page.next })
    }
}
