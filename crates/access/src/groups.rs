//! Teams that follow a group of the organization's identity provider (ACC-15). The provider says who
//! is in the group, and the people of such a team are changed there and not here.

use crate::model::*;
use crate::nested::{PlaceChange, affected, compare, levels, reached};
use crate::teams::{Managers, forget, reason, remember, team};
use kernel::access::TeamMember;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A group as the identity provider describes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ProviderGroup {
    pub id: String,
    pub name: String,
    pub external: Option<String>,
    /// Those in it, by member identifier.
    pub members: BTreeSet<String>,
}
impl Record for ProviderGroup {
    const TABLE: &'static str = "provider_group";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("name", (self.name.to_lowercase(),))];
        all.extend(self.external.iter().map(|e| index("external", (e,))));
        all.extend(self.members.iter().map(|m| index("member", (m,))));
        all
    }
}
/// The group that decides who is in a team.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TeamThatFollows")]
pub struct Follows {
    pub team: String,
    pub group: String,
}
impl Record for Follows {
    const TABLE: &'static str = "team_follows";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.team.clone()
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("group", (&self.group,))]
    }
}

/// A group of the provider that a team can follow.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ProviderGroup")]
pub struct GroupOut {
    pub id: String,
    pub name: String,
    /// How many people are in it.
    pub people: usize,
}
/// The group that a team follows.
pub(crate) fn followed(v: &View, team: &str) -> Result<Option<GroupOut>, Fault> {
    v.as_system("only its name, for those who can see the team", |v| {
        let Some(f) = v.get::<Follows>(&team.to_owned())? else { return Ok(None) };
        Ok(v.get::<ProviderGroup>(&f.group)?.map(out))
    })
}
fn out(g: ProviderGroup) -> GroupOut {
    GroupOut { id: g.id, name: g.name, people: g.members.len() }
}
/// Refuses to change by hand who is in a team that follows a group. Agents are not in such groups.
pub(crate) fn by_hand(v: &View, team: &str, member: &str) -> Result<(), Fault> {
    let is_agent = v.as_system("only whether they are an agent", |v| {
        Ok(v.get::<Member>(&member.to_owned())?.is_some_and(|m| m.is_agent()))
    })?;
    match followed(v, team)? {
        Some(g) if !is_agent => Err(Fault::conflict(format!(
            "The people in this team are those in the group {} of the identity provider. Change them there. Agents can \
             be added and removed here.",
            g.name
        ))),
        _ => Ok(()),
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GroupsIn {
    /// The handle of the team that would follow one of them, such as `payments`.
    pub team: String,
}
operation!(Groups: GroupsIn => Vec<GroupOut>, "access.groups", "Groups of the identity provider", "The groups that the organization's identity provider has told about, for choosing which one a team follows. For those who manage the team.");
impl Query for Groups {
    fn run(v: &View, i: GroupsIn) -> Result<Vec<GroupOut>, Fault> {
        v.require(&team(v, &i.team)?.scope, Level::Manage)?;
        v.as_system("for choosing one, by whoever may link it", |v| {
            let mut all: Vec<_> = v.list::<ProviderGroup>(&(), None, usize::MAX)?.items.into_iter().map(out).collect();
            all.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
            Ok(all)
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FollowGroupIn {
    /// The handle of the team, such as `payments`.
    pub team: String,
    /// The `id` of the group. Leave it out to decide here again who is in the team. Those who are in
    /// it then stay.
    #[serde(default)]
    pub group: Option<String>,
    /// Why. Those who leave the team are shown it. An agent has to say, if anyone does.
    #[serde(default)]
    pub why: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TeamFollows {
    pub team: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// People who come into the team.
    pub joins: Vec<String>,
    /// People who leave it, because they are not in the group.
    pub leaves: Vec<String>,
    /// Where people's and agents' access changes. The first 200 changes.
    pub changes: Vec<PlaceChange>,
    /// Whether there are more changes than those.
    pub more: bool,
    /// At how many more places access changes that you cannot see.
    pub unseen: usize,
}
operation!(FollowGroup: FollowGroupIn => TeamFollows, "access.follow_group", "Follow a group", "Makes the people in a team those in a group of the identity provider, now and whenever the group changes, or stops that. Agents in the team stay. The answer says who joins, who leaves, and who gains and loses access to what. Ask for a preview to see that first.", DESTRUCTIVE);
impl Command for FollowGroup {
    fn run(tx: &mut Tx, i: FollowGroupIn) -> Result<TeamFollows, Fault> {
        let place = team(tx, &i.team)?;
        tx.allow(Action::ChangeAccess, &place.scope)?;
        let old = tx.get::<Follows>(&i.team)?;
        let mut said = TeamFollows {
            team: i.team.clone(),
            group: i.group.clone(),
            joins: vec![],
            leaves: vec![],
            changes: vec![],
            more: false,
            unseen: 0,
        };
        if old.as_ref().map(|f| &f.group) == i.group.as_ref() {
            return Ok(said);
        }
        let subject = place.scope.0.clone();
        let Some(group) = i.group else {
            if let Some(old) = old {
                tx.remove(&old)?;
            }
            tx.emit(&place.scope, &subject, &TeamFollowsGroup { team: i.team, group: None })?;
            return Ok(said);
        };
        let found =
            tx.as_system("whoever manages a team may choose any of them", |v| v.get::<ProviderGroup>(&group))?;
        let found = found.ok_or_else(|| Fault::not_found("such group of the identity provider"))?;
        let (joins, leaves) = difference(tx, &i.team, &found)?;
        let why = reason(tx, i.why.as_deref(), !leaves.is_empty())?;

        let managers = Managers::of(tx, &leaves, None)?;
        let who = affected(tx, &i.team, joins.iter().chain(&leaves).cloned().collect())?;
        let places = reached(tx, &i.team)?;
        let before = levels(tx, &who, &places)?;
        tx.put(&Follows { team: i.team.clone(), group: group.clone() })?;
        tx.emit(&place.scope, &subject, &TeamFollowsGroup { team: i.team.clone(), group: Some(group) })?;
        tx.as_system("decided above", |tx| change(tx, &i.team, &joins, &leaves, why))?;
        managers.still(tx)?;
        let after = levels(tx, &who, &places)?;
        (said.changes, said.more, said.unseen) = compare(tx, &before, &after)?;
        (said.joins, said.leaves) = (joins, leaves);
        Ok(said)
    }
}

/// Who has to come into a team, and who has to leave it, so that its people are those of the group.
fn difference(v: &View, team: &str, g: &ProviderGroup) -> Result<(Vec<String>, Vec<String>), Fault> {
    v.as_system("whoever may link the team sees whom that brings in and takes out", |v| {
        let mut here = BTreeSet::new();
        for t in v.list::<TeamMember>(&(team,), None, usize::MAX)?.items {
            if v.get::<Member>(&t.member)?.is_some_and(|m| !m.is_agent()) {
                here.insert(t.member);
            }
        }
        let mut wanted = BTreeSet::new();
        for id in &g.members {
            if v.get::<Member>(id)?.is_some_and(|m| m.is_active_person() && m.role != Role::Outsider) {
                wanted.insert(id.clone());
            }
        }
        Ok((wanted.difference(&here).cloned().collect(), here.difference(&wanted).cloned().collect()))
    })
}
/// Runs as the system.
fn change(tx: &mut Tx, team: &str, joins: &[String], leaves: &[String], why: Option<String>) -> Result<(), Fault> {
    let place = Scope::team(team);
    for member in joins {
        tx.put(&TeamMember { team: team.to_owned(), member: member.clone() })?;
        forget(tx, &place, member)?;
        tx.emit(&place, &place.0, &TeamJoined { team: team.to_owned(), member: member.clone() })?;
    }
    let had = tx.list::<Grant>(&(&place.0, "team", team), None, 1)?.items.pop().map_or(Level::Read, |g| g.level);
    for member in leaves {
        tx.remove(&TeamMember { team: team.to_owned(), member: member.clone() })?;
        remember(tx, (&place, &Subject::Member(member.clone())), (had, Level::None), true, why.clone())?;
        tx.emit(&place, &place.0, &TeamLeft { team: team.to_owned(), member: member.clone() })?;
    }
    Ok(())
}

// What the provider says. All of it runs as the system.

/// Why someone left a team when nobody here did it.
const PROVIDER: &str = "The identity provider took them out of the group that this team follows.";

/// Brings the teams that follow a group in step with it.
fn settle(tx: &mut Tx, g: &ProviderGroup) -> Result<(), Fault> {
    for f in tx.by::<Follows>("group", &(&g.id,), None, usize::MAX)?.items {
        let (joins, leaves) = difference(tx, &f.team, g)?;
        change(tx, &f.team, &joins, &leaves, Some(PROVIDER.into()))?;
    }
    Ok(())
}
/// Someone came, or came back. The groups they are in may have named them before that.
pub fn on_member(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let Some(m) = e.data["member"].as_str().filter(|_| e.kind == "member.added") else { return Ok(()) };
    for g in tx.by::<ProviderGroup>("member", &(m,), None, usize::MAX)?.items {
        settle(tx, &g)?;
    }
    Ok(())
}

/// All of them in a steady order, or those with a name or external id.
pub fn groups(v: &View, by: Option<(&'static str, &str)>) -> Result<Vec<ProviderGroup>, Fault> {
    Ok(match by {
        Some(("name", name)) => v.by::<ProviderGroup>("name", &(name.to_lowercase(),), None, usize::MAX)?.items,
        Some((order, value)) => v.by::<ProviderGroup>(order, &(value,), None, usize::MAX)?.items,
        None => v.list::<ProviderGroup>(&(), None, usize::MAX)?.items,
    })
}
pub fn group(v: &View, id: &str) -> Result<ProviderGroup, Fault> {
    v.get::<ProviderGroup>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such group"))
}
/// Adds a group, or changes it if it has an `id`. Those in it whom the provider never added here,
/// such as other groups, are left out.
pub fn put_group(tx: &mut Tx, mut g: ProviderGroup) -> Result<ProviderGroup, Fault> {
    g.name = named(&g.name)?;
    let same = groups(tx, Some(("name", &g.name)))?;
    if same.iter().any(|s| s.id != g.id) {
        return Err(Fault::conflict("There is already a group with this displayName."));
    }
    if g.id.is_empty() {
        g.id = tx.new_id();
    } else {
        group(tx, &g.id)?;
    }
    let mut known = BTreeSet::new();
    for m in std::mem::take(&mut g.members) {
        if tx.is_taken::<crate::sso::Provisioned>(&m)? {
            known.insert(m);
        }
    }
    g.members = known;
    tx.put(&g)?;
    settle(tx, &g)?;
    Ok(g)
}
/// The people it brought into teams leave them, and those teams follow nothing any more.
pub fn delete_group(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    let mut g = group(tx, id)?;
    g.members.clear();
    settle(tx, &g)?;
    forget_group(tx, &g)
}
fn forget_group(tx: &mut Tx, g: &ProviderGroup) -> Result<(), Fault> {
    for f in tx.by::<Follows>("group", &(&g.id,), None, usize::MAX)?.items {
        let place = Scope::team(&f.team);
        tx.remove(&f)?;
        tx.emit(&place, &place.0, &TeamFollowsGroup { team: f.team, group: None })?;
    }
    tx.remove(g)
}
/// The provider no longer manages members here, so it says nothing more about its groups. Everyone
/// stays where they are.
pub(crate) fn provider_stops(tx: &mut Tx) -> Result<(), Fault> {
    tx.as_system("part of a change that an owner made", |tx| {
        for g in groups(tx, None)? {
            forget_group(tx, &g)?;
        }
        Ok(())
    })
}
/// Someone the provider added goes on under another identifier, or nowhere.
pub(crate) fn renamed(tx: &mut Tx, from: &str, to: Option<&str>) -> Result<(), Fault> {
    for mut g in tx.by::<ProviderGroup>("member", &(from,), None, usize::MAX)?.items {
        g.members.remove(from);
        g.members.extend(to.map(str::to_owned));
        tx.put(&g)?;
    }
    Ok(())
}
