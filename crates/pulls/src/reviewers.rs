//! Who should review (PR-7): suggestions with their reasons, and teams that hand reviews out by
//! themselves.

use crate::change;
use crate::model::*;
use crate::ops::Which;
use code::owners;
use code::packs::fault;
use kernel::*;
use objects::Source;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub fn register(r: Registry) -> Registry {
    r.query::<Suggest>().query::<GetSharing>().command::<Share>()
}

/// How many open pull requests wait for someone's review.
fn load(v: &View, member: &str) -> Result<u32, Fault> {
    let all = v.by::<Pull>("reviewer", &("member", member), None, 1000)?.items;
    Ok(all.iter().filter(|p| p.state != State::Draft).count() as u32)
}
/// Whose approval could count: they can write, take part, and did not work on it.
fn could(v: &View, p: &Pull, member: &str) -> Result<Option<Member>, Fault> {
    let Some(m) = v.get::<Member>(&member.to_owned())?.filter(|m| m.active) else { return Ok(None) };
    let write = code::fix::may_write(v, &Actor::member(member, "system"), &p.repo)?;
    Ok((write && !p.worked_on_by(member)).then_some(m))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct SuggestedReviewer {
    pub member: String,
    /// Merged pull requests that changed the same files, which they wrote or approved.
    pub knows: u32,
    /// How many of the files that is.
    pub files: u32,
    /// How many of the files they own, by themselves or with a team, as the target branch says.
    pub owns: u32,
    /// Open pull requests that wait for their review.
    pub waiting: u32,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SuggestOut {
    /// Best first, 5 at most.
    pub reviewers: Vec<SuggestedReviewer>,
}
operation!(Suggest: Which => SuggestOut, "pulls.suggest_reviewers", "Suggest reviewers", "People who own or know the files a pull request changes and are not too busy with other reviews, with the reasons.");
impl Query for Suggest {
    fn run(v: &View, i: Which) -> Result<SuggestOut, Fault> {
        let p = get(v, i.pull)?;
        let known = v.as_system("who owns and knows the files, from this repository alone", |v| who_knows(v, &p))?;
        let mut out = Vec::new();
        for (member, k) in known {
            // Only members whom the reader can see.
            if v.get::<Member>(&member)?.is_none() {
                continue;
            }
            let s = v.as_system("how busy they are, as a number", |v| {
                let fits = could(v, &p, &member)?.is_some_and(|m| !m.is_agent());
                Ok(if fits { Some(load(v, &member)?) } else { None })
            })?;
            let asked = p.reviewers.iter().any(|a| a.who == Subject::Member(member.clone()));
            if let Some(waiting) = s.filter(|_| !asked) {
                out.push(SuggestedReviewer { member, waiting, ..k });
            }
        }
        // Each review they still owe weighs as much as one file they own or know.
        out.sort_by_key(|s| {
            let weight = i64::from(s.waiting) - i64::from(s.files) - i64::from(s.owns);
            (weight, u32::MAX - s.owns, u32::MAX - s.knows, s.member.clone())
        });
        out.truncate(5);
        Ok(SuggestOut { reviewers: out })
    }
}
type Files = BTreeSet<String>;
/// The files a pull request changes, and who owns them as the target branch says.
fn owned(v: &View, p: &Pull) -> Result<(Files, BTreeMap<Subject, Files>), Fault> {
    let Some(t) = &p.trial else { return Ok(Default::default()) };
    let s = change::repo(v, &p.repo)?.reader(v)?;
    let files: Files = change::changed(&s, t.base, p.head)?.into_iter().collect();
    let owners = owners::read(v, &s, s.commit(t.onto).map_err(fault)?.tree)?;
    let owned = owners.split(files.iter().map(String::as_str));
    Ok((files, owned))
}
fn members(v: &View, who: &Subject) -> Result<Vec<String>, Fault> {
    Ok(match who {
        Subject::Member(m) => vec![m.clone()],
        Subject::Team(t) => v.everyone_in(t)?.into_iter().collect(),
    })
}
/// Adds a request for review. A team that shares its reviews hands it to some of its members.
pub(crate) fn ask(tx: &mut Tx, p: &mut Pull, who: Subject) -> Result<(), Fault> {
    let (by, at) = (tx.actor().author(), tx.now());
    let mut asked = vec![(who.clone(), None)];
    if let Subject::Team(t) = &who {
        let some = tx.as_system("the team shares its reviews", |tx| chosen(tx, p, t))?;
        if let Some(some) = some {
            asked = some.into_iter().map(|m| (Subject::Member(m), Some(t.clone()))).collect();
        } else if p.reviewers.iter().any(|a| a.team.as_ref() == Some(t)) {
            return Ok(());
        }
    }
    for (who, team) in asked {
        p.reviewers.push(Asked { who: who.clone(), by: by.clone(), at, team });
        change::tell(tx, p, &ReviewAsked { pull: p.id, repo: p.repo.clone(), who })?;
    }
    Ok(())
}
/// Whoever asked for changes is asked to look again once there is something new, because the merge
/// waits for them and nobody else would tell them. Called as the system.
pub(crate) fn ask_again(tx: &mut Tx, p: &mut Pull, pushed: &str) -> Result<(), Fault> {
    if p.state != State::Open {
        return Ok(());
    }
    let all = crate::count::reviews(tx, p.id)?;
    let before = p.reviewers.len();
    let open = crate::count::latest(&all).into_iter().filter(|r| r.verdict == Verdict::RequestChanges && !r.answered);
    let mut wait: Vec<String> = open.map(|r| r.by.member.clone()).collect();
    // The same for what they corrected, or wanted evidence for.
    wait.extend(crate::doubts::came_back(tx, p)?.into_iter().map(|b| b.by.member));
    for m in wait {
        let who = Subject::Member(m.clone());
        if m == pushed || p.reviewers.iter().any(|a| a.who == who) {
            continue;
        }
        let here = tx.get::<Member>(&m)?.is_some_and(|m| m.active);
        if here && tx.level_for(&Actor::member(&m, "system"), &p.scope())? >= Level::Read {
            ask(tx, p, who)?;
        }
    }
    if p.reviewers.len() > before { crate::life::save(tx, p) } else { Ok(()) }
}
/// Asks the owners of the files that an open pull request changes (CODE-9), each once. Called as
/// the system. Those who worked on it, or cannot see it, are left out, and a team of only such
/// members too.
pub(crate) fn ask_owners(tx: &mut Tx, id: u64) -> Result<(), Fault> {
    let Some(mut p) = tx.get::<Pull>(&id)?.filter(|p| p.state == State::Open) else { return Ok(()) };
    let before = p.owners_asked.len();
    for who in owned(tx, &p)?.1.into_keys() {
        if p.owners_asked.contains(&who) || p.reviewers.iter().any(|a| a.who == who) {
            continue;
        }
        let mut some = false;
        for m in members(tx, &who)? {
            let here = tx.get::<Member>(&m)?.is_some_and(|m| m.active);
            some = some
                || here
                    && !p.worked_on_by(&m)
                    && tx.level_for(&Actor::member(&m, "system"), &p.scope())? >= Level::Read;
        }
        if some {
            p.owners_asked.push(who.clone());
            ask(tx, &mut p, who)?;
        }
    }
    if p.owners_asked.len() > before { crate::life::save(tx, &mut p) } else { Ok(()) }
}

/// What someone made is not taken back behind their back: whoever made the change that this one reverts is asked to
/// review it, and for an agent whoever answers for it, each once. Called as the system.
pub(crate) fn ask_who_made(tx: &mut Tx, id: u64) -> Result<(), Fault> {
    let Some(mut p) = tx.get::<Pull>(&id)?.filter(|p| p.state == State::Open && !p.maker_asked) else { return Ok(()) };
    let Some(original) = p.reverts.map(|r| tx.get::<Pull>(&r)).transpose()?.flatten() else { return Ok(()) };
    let Some(maker) = tx.get::<Member>(&original.author.member)? else { return Ok(()) };
    let who = if maker.is_agent() { maker.sponsor } else { Some(Subject::Member(maker.id)) };
    let Some(who) = who else { return Ok(()) };
    p.maker_asked = true;
    let mut can = false;
    for m in members(tx, &who)? {
        // Whoever takes it back themselves, or has an agent do so, knows.
        let knows = p.worked_on_by(&m) || access::person_behind(tx, &p.author.member)?.is_some_and(|s| s == m);
        can |= !knows
            && tx.get::<Member>(&m)?.is_some_and(|m| m.active)
            && tx.level_for(&Actor::member(&m, "system"), &p.scope())? >= Level::Read;
    }
    if can && !p.reviewers.iter().any(|a| a.who == who) {
        ask(tx, &mut p, who)?;
    }
    crate::life::save(tx, &mut p)
}

/// Members who own some of the files, or had a part in them as author or approver of what was
/// merged lately. How busy they are is left open.
fn who_knows(v: &View, p: &Pull) -> Result<BTreeMap<String, SuggestedReviewer>, Fault> {
    /// Further back says little about who knows a file now.
    const LATELY: usize = 100;
    let repo = change::repo(v, &p.repo)?;
    let s = repo.reader(v)?;
    let paths = |from, to| Ok::<BTreeSet<String>, Fault>(change::changed(&s, from, to)?.into_iter().collect());
    let (mine, owned) = owned(v, p)?;
    let mut owns: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (who, files) in owned {
        for m in members(v, &who)? {
            owns.entry(m).or_default().extend(files.iter().cloned());
        }
    }
    let mut had: BTreeMap<String, (u32, BTreeSet<String>)> = BTreeMap::new();
    for l in v.by::<Pull>("repo", &(&p.repo, true), None, LATELY)?.items {
        let Some(landed) = &l.landed else { continue };
        let both: Vec<String> = paths(Some(landed.before), landed.commit)?.intersection(&mine).cloned().collect();
        if both.is_empty() {
            continue;
        }
        let approved = crate::count::reviews(v, l.id)?.into_iter().filter(|r| r.verdict == Verdict::Approve);
        let who: BTreeSet<String> = approved.map(|r| r.by.member).chain([l.author.member.clone()]).collect();
        for m in who {
            let e = had.entry(m).or_default();
            e.0 += 1;
            e.1.extend(both.iter().cloned());
        }
    }
    let mut out: BTreeMap<String, SuggestedReviewer> = BTreeMap::new();
    for (member, (knows, files)) in had {
        let files = files.len() as u32;
        out.insert(member.clone(), SuggestedReviewer { member, knows, files, ..Default::default() });
    }
    for (member, files) in owns {
        let e = out.entry(member.clone()).or_default();
        (e.member, e.owns) = (member, files.len() as u32);
    }
    Ok(out)
}

/// A team that hands each review it is asked for to some of its members.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TeamReviews")]
pub struct Sharing {
    pub team: String,
    /// How many members review each pull request. `0` leaves it to the team as a whole.
    pub each: u32,
    /// Members who are not chosen for now.
    pub skip: Vec<String>,
}
impl Record for Sharing {
    const TABLE: &'static str = "team_reviews";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.team.clone()
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichTeam {
    pub team: String,
}
operation!(GetSharing: WhichTeam => Sharing, "pulls.team_reviews", "How a team shares reviews", "Whether a team hands reviews to its members by itself, and to how many.");
impl Query for GetSharing {
    fn run(v: &View, i: WhichTeam) -> Result<Sharing, Fault> {
        v.require(&Scope::team(&i.team), Level::Read)?;
        Ok(v.get::<Sharing>(&i.team)?.unwrap_or(Sharing { team: i.team, each: 0, skip: vec![] }))
    }
}
operation!(Share: Sharing => Sharing, "pulls.set_team_reviews", "Share reviews in a team", "Hands each review a team is asked for to its members who have the fewest waiting.");
impl Command for Share {
    fn run(tx: &mut Tx, i: Sharing) -> Result<Sharing, Fault> {
        tx.require(&i.scope(), Level::Manage)?;
        if i.each > 10 {
            return Err(Fault::invalid("At most 10 members review one pull request. Take someone off first."));
        }
        tx.put(&i)?;
        let e = SharingChanged { team: i.team.clone(), each: i.each };
        tx.emit(&i.scope(), &format!("team:{}", i.team), &e)?;
        Ok(i)
    }
}
/// The members a team gives this review to (as the system). `None` if it does not do that, or if
/// nobody in it could.
pub(crate) fn chosen(v: &View, p: &Pull, team: &str) -> Result<Option<Vec<String>>, Fault> {
    let Some(s) = v.get::<Sharing>(&team.to_owned())?.filter(|s| s.each > 0) else { return Ok(None) };
    let mut all = Vec::new();
    for m in v.everyone_in(team)? {
        let asked = p.reviewers.iter().any(|a| a.who == Subject::Member(m.clone()));
        if !s.skip.contains(&m) && !asked && could(v, p, &m)?.is_some_and(|m| !m.is_agent()) {
            // Between equals, a different one for each pull request.
            let turn = kernel::log::sha256_hex(format!("{}/{}", p.id, m).as_bytes());
            all.push((load(v, &m)?, turn, m));
        }
    }
    all.sort();
    all.truncate(s.each as usize);
    Ok((!all.is_empty()).then(|| all.into_iter().map(|a| a.2).collect()))
}
