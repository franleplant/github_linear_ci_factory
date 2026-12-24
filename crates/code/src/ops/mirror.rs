//! Setting up mirrors, and seeing how they do (CODE-15).

use super::repos::Which;
use super::{find, to_change};
use crate::mirror::{self, Direction, Mirror, Mirroring, NewMirror};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MirrorHealth {
    /// It has not been tried yet.
    Waiting,
    /// Both sides were the same when it last looked.
    InStep,
    /// `problem` says why, and it is tried again.
    Failing,
}
/// How a repository and another Git host are kept in step.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MirrorView {
    pub direction: Direction,
    /// Such as `github.com`.
    pub host: String,
    pub state: MirrorHealth,
    /// Patterns for the branches it is for. All branches and tags if empty.
    pub branches: Vec<String>,
    /// How many branches and tags are in step.
    pub known: usize,
    /// Milliseconds since 1970, as are the other times.
    pub tried_at: Option<u64>,
    pub good_at: Option<u64>,
    pub set_by: kernel::Author,
    /// What went wrong, and what to do. For those who can write.
    pub problem: Option<String>,
    /// The whole address, for those who manage the repository.
    pub url: Option<String>,
    pub user: Option<String>,
}
fn show(m: Mirror, level: Level) -> MirrorView {
    let state = match (m.failures, m.good_at) {
        (1.., _) => MirrorHealth::Failing,
        (0, Some(_)) => MirrorHealth::InStep,
        (0, None) => MirrorHealth::Waiting,
    };
    let manages = level >= Level::Manage;
    MirrorView {
        host: m.host().into(),
        direction: m.direction,
        state,
        known: m.known.len(),
        tried_at: m.tried_at,
        good_at: m.good_at,
        set_by: m.set_by,
        problem: m.problem.filter(|_| level >= Level::Write),
        url: manages.then_some(m.url),
        user: Some(m.user).filter(|u| manages && !u.is_empty()),
        branches: m.branches,
    }
}

operation!(Mirrors: Which => Vec<MirrorView>, "code.mirrors", "Mirrors", "The other Git hosts a repository is kept in step with, in which direction, and whether that works.");
impl Query for Mirrors {
    fn run(v: &View, i: Which) -> Result<Vec<MirrorView>, Fault> {
        let r = find(v, &i.repo)?;
        let level = v.level(&r.scope())?;
        let all = v.list::<Mirror>(&(&r.id,), None, usize::MAX)?.items;
        Ok(all.into_iter().map(|m| show(m, level)).collect())
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetMirrorIn {
    pub repo: String,
    /// `from`: the other host decides, and its branches come here. `to`: what changes here is sent there.
    pub direction: Direction,
    /// The address for Git, such as https://github.com/acme/app.git.
    pub url: String,
    /// The name to sign in with there. Many hosts take any name with an access token.
    #[serde(default)]
    pub user: Option<String>,
    /// A password or access token for the other host. It is kept sealed and never shown. Left out,
    /// the one given before for the same address and name is used.
    #[serde(default)]
    pub secret: Option<String>,
    /// Only these branches, such as main or release/*. All branches and tags if left out.
    #[serde(default)]
    pub branches: Vec<String>,
}
operation!(SetMirror: SetMirrorIn => MirrorView, "code.set_mirror", "Set mirror", "Keeps a repository in step with one on another Git host. With `from`, the other host decides: its branches cannot be changed or protected here. With `to`, everything the branches contain is sent there. Large files kept with Git LFS stay where they are.", DESTRUCTIVE);
impl Command for SetMirror {
    fn run(tx: &mut Tx, i: SetMirrorIn) -> Result<MirrorView, Fault> {
        let r = to_change(tx, &i.repo, Level::Manage)?;
        crate::fix::no_copy(tx, &r.id)?;
        tx.allow(Action::ChangeAccess, &r.scope())?;
        let url = i.url.trim().trim_end_matches('/').to_owned();
        let local = tx.service::<Mirroring>()?.local;
        let own = Some(&url).filter(|u| local && u.starts_with("http://localhost:"));
        let rest = url.strip_prefix("https://").or(own.and_then(|u| u.strip_prefix("http://"))).unwrap_or_default();
        let plain = |c: char| c.is_ascii_graphic() && !"@?#\\\"'<>".contains(c);
        if !rest.split_once('/').is_some_and(|(h, p)| !h.is_empty() && !p.is_empty())
            || !rest.chars().all(plain)
            || url.len() > 500
        {
            return Err(Fault::invalid(
                "Give the address that starts with https://, such as https://github.com/acme/app.git, without a name or password in it.",
            ));
        }
        let user = i.user.unwrap_or_default().trim().to_owned();
        let secret = i.secret.filter(|s| !s.is_empty());
        if user.contains(':') || user.len() > 200 || secret.as_ref().is_some_and(|s| s.len() > 4000) {
            return Err(Fault::invalid("The name to sign in with has at most 200 characters and no colon."));
        }
        if i.branches.len() > 100 || i.branches.iter().any(|b| b.trim().is_empty() || b.len() > 200) {
            return Err(Fault::invalid("Name at most 100 branches or patterns, such as main or release/*."));
        }
        let new =
            NewMirror { direction: i.direction, url, user, secret, branches: i.branches, pulls: None, beside: false };
        let me = tx.actor().author();
        let m = mirror::set(tx, &r, me, new)?;
        let e = crate::model::MirrorSet { repo: r.id.clone(), direction: i.direction };
        tx.emit(&r.scope(), &r.subject(), &e)?;
        Ok(show(m, Level::Manage))
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichMirror {
    pub repo: String,
    pub direction: Direction,
}
fn there(tx: &Tx, i: &WhichMirror, level: Level) -> Result<Mirror, Fault> {
    let r = to_change(tx, &i.repo, level)?;
    mirror::get(tx, &r.id, i.direction)?.ok_or_else(|| Fault::not_found("such mirror"))
}
operation!(StopMirror: WhichMirror => Vec<MirrorView>, "code.stop_mirror", "Stop mirror", "Ends a mirror. What was copied stays on both sides. Branches that the other host decided can be changed and protected here from now on.", DESTRUCTIVE);
impl Command for StopMirror {
    fn run(tx: &mut Tx, i: WhichMirror) -> Result<Vec<MirrorView>, Fault> {
        let m = there(tx, &i, Level::Manage)?;
        tx.allow(Action::ChangeAccess, &m.scope())?;
        tx.remove(&m)?;
        let e = crate::model::MirrorStopped { repo: m.repo.clone(), direction: i.direction };
        tx.emit(&m.scope(), &format!("repo:{}", m.repo), &e)?;
        Mirrors::run(tx, Which { repo: m.repo })
    }
}
operation!(MirrorNow: WhichMirror => MirrorView, "code.mirror_now", "Mirror now", "Brings a mirror in step now, without waiting for the next time.");
impl Command for MirrorNow {
    fn run(tx: &mut Tx, i: WhichMirror) -> Result<MirrorView, Fault> {
        let mut m = there(tx, &i, Level::Write)?;
        mirror::soon(tx, &mut m, 0)?;
        let level = tx.level(&m.scope())?;
        Ok(show(m, level))
    }
}
