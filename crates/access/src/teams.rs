use crate::groups;
use crate::model::*;
use kernel::access::{Place, TeamMember, Within, names};
use kernel::tx::Page;
use kernel::*;
use rules::access as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A team, and what you may do in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TeamView {
    #[serde(flatten)]
    pub place: Place,
    /// Your own level: `read`, `write` or `manage`.
    #[serde(with = "names::level")]
    #[schemars(with = "names::LevelName")]
    pub access: rule::Level,
}
operation!(Teams: Paging => Page<TeamView>, "access.teams", "Teams", "The teams you can see, and what you may do in each.");
impl Query for Teams {
    fn run(view: &View, i: Paging) -> Result<Page<TeamView>, Fault> {
        // Places are in the order of their kinds, and an organization can have any number of
        // repositories before its first team.
        let mut page: Page<Place> = match &i.after {
            Some(after) => view.list(&(), Some(after), 100)?,
            None => view.list_from(&"team:", 100)?,
        };
        let read = page.items.len();
        page.items.retain(|p| p.scope.0.starts_with("team:"));
        if page.items.len() < read {
            page.next = None;
        }
        let next = page.next.take();
        let mut items = Vec::with_capacity(page.items.len());
        for place in page.items {
            items.push(TeamView { access: view.level(&place.scope)?, place });
        }
        Ok(Page { items, next })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichTeam {
    /// Its handle, such as `core`.
    pub team: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TeamPage {
    pub place: Place,
    /// Who is in it, by member identifier. Not those of the teams inside it.
    pub members: Vec<String>,
    /// The team it is inside of, whose access it also has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside: Option<String>,
    /// The teams directly inside it, which have its access too.
    pub teams: Vec<String>,
    /// The group of the identity provider that says who is in it. Then people are added and taken
    /// out there, and only agents here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follows: Option<groups::GroupOut>,
    /// What the team was given elsewhere, where you can see it.
    pub access: Vec<Grant>,
    pub can_manage: bool,
}
pub(crate) fn team(view: &View, handle: &str) -> Result<Place, Fault> {
    view.get::<Place>(&Scope::team(handle).0)?.ok_or_else(|| Fault::not_found("such team"))
}
operation!(GetTeam: WhichTeam => TeamPage, "access.team", "Team", "One team: who is in it and what it can reach.");
impl Query for GetTeam {
    fn run(view: &View, i: WhichTeam) -> Result<TeamPage, Fault> {
        let place = team(view, &i.team)?;
        let members = view.list::<TeamMember>(&(&i.team,), None, usize::MAX)?.items;
        let mut access = view.by::<Grant>("subject", &("team", &i.team), None, usize::MAX)?.items;
        access.retain(|g| g.scope != place.scope && g.level > Level::None);
        // One that they cannot see is left out.
        let outer = view.get::<Within>(&i.team)?.map(|w| w.outer);
        let inside = match outer {
            Some(o) => view.get::<Place>(&Scope::team(&o).0)?.map(|_| o),
            None => None,
        };
        let mut teams = Vec::new();
        for w in view.by::<Within>("outer", &(&i.team,), None, usize::MAX)?.items {
            if view.get::<Place>(&Scope::team(&w.team).0)?.is_some() {
                teams.push(w.team);
            }
        }
        Ok(TeamPage {
            inside,
            teams,
            follows: groups::followed(view, &i.team)?,
            can_manage: view.level(&place.scope)? >= Level::Manage,
            members: members.into_iter().map(|m| m.member).collect(),
            access,
            place,
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateTeamIn {
    pub name: String,
    /// Short lower-case name used in addresses, such as `core`. Cannot be changed.
    pub handle: String,
    /// Who can read it without being invited. `organization` if left out.
    #[serde(default)]
    pub visibility: Option<names::VisibilityName>,
}
operation!(CreateTeam: CreateTeamIn => Place, "access.create_team", "New team", "Creates a team, with you in it and managing it. Everyone in a team can write to it.");
impl Command for CreateTeam {
    fn run(tx: &mut Tx, i: CreateTeamIn) -> Result<Place, Fault> {
        let name = named(&i.name)?;
        let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
        if i.handle.is_empty() || i.handle.len() > 40 || !i.handle.chars().all(fits) {
            return Err(Fault::invalid("A handle has 1 to 40 lower-case letters, digits or dashes."));
        }
        tx.require(&Scope::org(), Level::Manage)?;
        let scope = Scope::team(&i.handle);
        if tx.is_taken::<Place>(&scope.0)? {
            return Err(Fault::conflict("There is already a team with this handle. Choose another."));
        }
        let visibility = visible(i.visibility.unwrap_or(names::VisibilityName::Organization))?;
        tx.may_be(&scope, visibility)?;
        let place = Place { scope: scope.clone(), name, visibility };
        let me = tx.actor().member.clone();
        // The creator cannot manage a place that does not exist yet.
        tx.as_system("a new team is managed by whoever created it", |tx| {
            tx.put_new_place(&place)?;
            tx.put(&TeamMember { team: i.handle.clone(), member: me.clone() })?;
            let members = Subject::Team(i.handle.clone());
            tx.put(&Grant { scope: scope.clone(), subject: members, level: Level::Write })?;
            tx.put(&Grant { scope: scope.clone(), subject: Subject::Member(me), level: Level::Manage })
        })?;
        tx.emit(&scope, &scope.0, &TeamCreated { team: i.handle })?;
        Ok(place)
    }
}
/// Only private channels are closed to administrators (ACC-13).
fn visible(v: names::VisibilityName) -> Result<Visibility, Fault> {
    match v.into() {
        Visibility::Sealed => Err(Fault::invalid("A team can be public, visible to the organization, or private.")),
        v => Ok(v),
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChangeTeamIn {
    pub team: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub visibility: Option<names::VisibilityName>,
}
operation!(ChangeTeam: ChangeTeamIn => Place, "access.change_team", "Change team", "Renames a team or changes who can read it without being invited.", DESTRUCTIVE);
impl Command for ChangeTeam {
    fn run(tx: &mut Tx, i: ChangeTeamIn) -> Result<Place, Fault> {
        let mut place = team(tx, &i.team)?;
        tx.allow(Action::ChangeAccess, &place.scope)?;
        if let Some(name) = &i.name {
            place.name = named(name)?;
        }
        if let Some(v) = i.visibility {
            place.visibility = visible(v)?;
            tx.may_be(&place.scope, place.visibility)?;
        }
        tx.put(&place)?;
        let e = TeamChanged { team: i.team, visibility: place.visibility.into() };
        tx.emit(&place.scope, &place.scope.0, &e)?;
        Ok(place)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct InTeam {
    pub team: String,
    pub member: String,
}
operation!(AddToTeam: InTeam => TeamMember, "access.add_to_team", "Add to team", "Puts a member in a team, with everything the team can reach.", DESTRUCTIVE);
impl Command for AddToTeam {
    fn run(tx: &mut Tx, i: InTeam) -> Result<TeamMember, Fault> {
        let place = team(tx, &i.team)?;
        tx.allow(Action::ChangeAccess, &place.scope)?;
        let who = member(tx, &i.member)?;
        if me(tx)?.is_some_and(|a| a.is_agent() && is_own(&a, &who)) {
            return Err(forbidden(RAISING));
        }
        let t = TeamMember { team: i.team, member: i.member };
        if tx.get::<TeamMember>(&t.key())?.is_some() {
            return Ok(t);
        }
        groups::by_hand(tx, &t.team, &t.member)?;
        tx.put(&t)?;
        forget(tx, &place.scope, &t.member)?;
        tx.emit(&place.scope, &place.scope.0, &TeamJoined { team: t.team.clone(), member: t.member.clone() })?;
        Ok(t)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct OutOfTeam {
    pub team: String,
    pub member: String,
    /// Why. They are shown it. An agent has to say, unless it leaves itself.
    #[serde(default)]
    pub why: Option<String>,
}
operation!(RemoveFromTeam: OutOfTeam => Nothing, "access.remove_from_team", "Remove from team", "Takes a member out of a team, or lets you leave it. What they were given directly stays.", DESTRUCTIVE);
impl Command for RemoveFromTeam {
    fn run(tx: &mut Tx, i: OutOfTeam) -> Result<Nothing, Fault> {
        let place = team(tx, &i.team)?;
        let why = reason(tx, i.why.as_deref(), i.member != tx.actor().member)?;
        if i.member == tx.actor().member {
            tx.require(&Scope::member(&i.member), Level::Manage)?;
        } else {
            tx.allow(Action::ChangeAccess, &place.scope)?;
        }
        let t = TeamMember { team: i.team, member: i.member };
        if tx.get::<TeamMember>(&t.key())?.is_none() {
            return Err(Fault::conflict("They are not in this team."));
        }
        groups::by_hand(tx, &t.team, &t.member)?;
        let managers = Managers::of(tx, std::slice::from_ref(&t.member), None)?;
        tx.as_system("decided above", |tx| tx.remove(&t))?;
        managers.still(tx)?;
        let from = Subject::Member(t.member.clone());
        let had = tx.list::<Grant>(&(&place.scope.0, "team", &t.team), None, 1)?.items.pop();
        remember(tx, (&place.scope, &from), (had.map_or(Level::Read, |g| g.level), Level::None), true, why)?;
        tx.emit(&place.scope, &place.scope.0, &TeamLeft { team: t.team, member: t.member })?;
        Ok(Nothing {})
    }
}

pub(crate) const RAISING: &str = "An agent cannot give more access to itself, to a team it is in, or to an agent it created. Ask a person who manages this place.";

fn member(tx: &View, id: &str) -> Result<Member, Fault> {
    let found = tx.as_system("whoever manages a place may give access to it by identifier", |v| {
        v.get::<Member>(&id.to_owned())
    })?;
    found.filter(|m| m.active && m.role != Role::Outsider).ok_or_else(|| Fault::not_found("such member"))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichPlace {
    /// Such as `team:core` or `repo:web`.
    pub place: Scope,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PlaceAccess {
    pub place: Place,
    pub given: Vec<Grant>,
    /// Access that was taken away and not given back, for those who can give it.
    pub taken: Vec<Taken>,
    pub can_manage: bool,
}
operation!(WhoHasAccess: WhichPlace => PlaceAccess, "access.place", "Who has access", "Who was given access to a team, repository or channel, and who can read it without that. Owners and administrators manage every place except private channels.");
impl Query for WhoHasAccess {
    fn run(view: &View, i: WhichPlace) -> Result<PlaceAccess, Fault> {
        let place = view.get::<Place>(&i.place.0)?.ok_or_else(|| Fault::not_found("such place"))?;
        view.allow(Action::ViewTranscript, &i.place)?;
        let mut given = view.list::<Grant>(&(&i.place.0,), None, usize::MAX)?.items;
        given.retain(|g| g.level > Level::None);
        let can_manage = view.level(&i.place)? >= Level::Manage;
        let taken = if can_manage { view.list::<Taken>(&(&i.place.0,), None, 100)?.items } else { Vec::new() };
        Ok(PlaceAccess { can_manage, place, given, taken })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GiveAccessIn {
    pub place: Scope,
    pub to: Subject,
    /// `none` takes access away.
    pub level: names::LevelName,
    /// Why, if they get less than they had. They are shown it. An agent has to say.
    #[serde(default)]
    pub why: Option<String>,
}
operation!(GiveAccess: GiveAccessIn => Grant, "access.give", "Give access", "Sets what a member or team can do in a team, repository or channel.", DESTRUCTIVE);
impl Command for GiveAccess {
    fn run(tx: &mut Tx, i: GiveAccessIn) -> Result<Grant, Fault> {
        tx.allow(Action::ChangeAccess, &i.place)?;
        if tx.get::<Place>(&i.place.0)?.is_none() {
            return Err(Fault::not_found("such place"));
        }
        let actor = me(tx)?;
        let own = match &i.to {
            Subject::Member(m) => {
                let to = member(tx, m)?;
                if to.role == rule::Role::Guest && i.level == names::LevelName::Manage {
                    return Err(Fault::invalid(GUEST));
                }
                actor.as_ref().is_some_and(|a| is_own(a, &to))
            }
            Subject::Team(t) => {
                team(tx, t)?;
                holds_own(tx, actor.as_ref(), t)?
            }
        };
        let g = Grant { scope: i.place, subject: i.to, level: i.level.into() };
        let giving = rule::Giving {
            giver: tx.level(&g.scope)?,
            giver_is_agent: actor.is_some_and(|a| a.is_agent()),
            to_itself: own,
            before: tx.get::<Grant>(&g.key())?.map_or(Level::None, |g| g.level),
            after: g.level,
        };
        match rule::may_give(giving) {
            Ok(()) => {}
            Err(rule::NotGiven::NeedsManage) => tx.require(&g.scope, Level::Manage)?,
            Err(rule::NotGiven::AgentRaisingItself) => return Err(forbidden(RAISING)),
        }
        let why = reason(tx, i.why.as_deref(), giving.after < giving.before)?;
        let who = match &g.subject {
            Subject::Member(m) => vec![m.clone()],
            Subject::Team(t) => tx.everyone_in(t)?.into_iter().collect(),
        };
        let managers = Managers::of(tx, &who, Some(&g.scope))?;
        if g.level == Level::None {
            tx.remove(&g)?
        } else {
            tx.put(&g)?
        }
        managers.still(tx)?;
        remember(tx, (&g.scope, &g.subject), (giving.before, giving.after), false, why)?;
        tx.emit(&g.scope, &g.scope.0, &AccessGiven { to: g.subject.clone(), level: i.level })?;
        Ok(g)
    }
}
/// Why someone takes access away: in their own words, and always if an agent does it (FAC-28).
pub(crate) fn reason(tx: &Tx, why: Option<&str>, takes_away: bool) -> Result<Option<String>, Fault> {
    let why = why.map(str::trim).filter(|w| !w.is_empty());
    if why.is_some_and(|w| w.chars().count() > 500) {
        return Err(Fault::invalid("Give the reason in 500 characters or fewer."));
    }
    if takes_away && why.is_none() && me(tx)?.is_some_and(|a| a.is_agent()) {
        return Err(Fault::invalid(
            "Say in `why` why you take this access away. Whoever loses it is shown the reason.",
        ));
    }
    Ok(why.map(str::to_owned))
}
/// Keeps who took access away and why, until it is given back. `before` and `after` are what
/// `from` has at `scope`. What someone gives up themselves is not kept.
pub(crate) fn remember(
    tx: &mut Tx,
    (scope, from): (&Scope, &Subject),
    (before, after): (Level, Level),
    out_of_team: bool,
    why: Option<String>,
) -> Result<(), Fault> {
    tx.as_system("part of a change that was allowed", |tx| {
        let old = tx.list::<Taken>(&(&scope.0, from.parts().0, from.parts().1), None, 1)?.items.pop();
        if after >= before {
            return match old {
                Some(old) if !old.out_of_team && after >= old.had => tx.remove(&old),
                _ => Ok(()),
            };
        }
        if *from == Subject::Member(tx.actor().member.clone()) {
            return Ok(());
        }
        let had = old.as_ref().map_or(before, |o| o.had.max(before));
        let out_of_team = out_of_team || old.is_some_and(|o| o.out_of_team);
        let origin = tx.origin(scope, &[why.as_deref().unwrap_or_default()], None)?;
        let (by, at) = (tx.actor().author(), tx.now());
        tx.put(&Taken { scope: scope.clone(), from: from.clone(), had, out_of_team, by, at, why, origin })
    })
}
/// Forgets it, because they are back.
pub fn forget(tx: &mut Tx, scope: &Scope, member: &str) -> Result<(), Fault> {
    forget_of(tx, scope, &Subject::Member(member.to_owned()))
}
pub(crate) fn forget_of(tx: &mut Tx, scope: &Scope, who: &Subject) -> Result<(), Fault> {
    tx.as_system("part of a change that was allowed", |tx| {
        match tx.list::<Taken>(&(&scope.0, who.parts().0, who.parts().1), None, 1)?.items.pop() {
            Some(old) => tx.remove(&old),
            None => Ok(()),
        }
    })
}
/// The people who manage something before an agent changes it, so that they still do afterwards.
pub(crate) struct Managers(Vec<(String, Scope)>);
impl Managers {
    /// Of `who`, those who manage `place`, or anything if it is left out.
    pub(crate) fn of(tx: &View, who: &[String], place: Option<&Scope>) -> Result<Self, Fault> {
        let mut found = Vec::new();
        if !me(tx)?.is_some_and(|a| a.is_agent()) {
            return Ok(Managers(found));
        }
        tx.as_system("only to refuse, and without saying where", |v| {
            for id in who {
                if !v.get::<Member>(id)?.is_some_and(|m| m.is_active_person()) {
                    continue;
                }
                let places = match place {
                    Some(p) => vec![p.clone()],
                    None => given_to(v, id)?,
                };
                for p in places {
                    if v.level_for(&Actor::member(id, "system"), &p)? == Level::Manage {
                        found.push((id.clone(), p));
                    }
                }
            }
            Ok(Managers(found))
        })
    }
    /// Refuses the change if one of them no longer does.
    pub(crate) fn still(&self, tx: &View) -> Result<(), Fault> {
        for (id, place) in &self.0 {
            let after = tx.level_for(&Actor::member(id, "system"), place)?;
            if !rule::may_lower(true, true, Level::Manage, after) {
                return Err(forbidden(
                    "An agent cannot take manage access away from a person. Ask a person who manages this to do it.",
                ));
            }
        }
        Ok(())
    }
}
/// Where someone may have more than others: the organization, and what was given to them or a team.
fn given_to(v: &View, member: &str) -> Result<Vec<Scope>, Fault> {
    let mut all = vec![Scope::org()];
    let teams = v.teams_of(member)?;
    let teams = teams.iter().map(|t| ("team", t.as_str()));
    for subject in [("member", member)].into_iter().chain(teams) {
        let given = v.by::<Grant>("subject", &subject, None, usize::MAX)?.items;
        all.extend(given.into_iter().filter(|g| g.level == Level::Manage).map(|g| g.scope));
    }
    Ok(all)
}

/// Whether the actor, or an agent it created, is in a team or in one inside it.
pub(crate) fn holds_own(tx: &View, actor: Option<&Member>, team: &str) -> Result<bool, Fault> {
    let Some(a) = actor else { return Ok(false) };
    tx.as_system("only whether one of its own is in the team", |v| {
        for id in v.everyone_in(team)? {
            if v.get::<Member>(&id)?.is_some_and(|m| is_own(a, &m)) {
                return Ok(true);
            }
        }
        Ok(false)
    })
}
