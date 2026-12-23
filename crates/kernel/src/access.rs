//! Members, places, and who may do what where (G8, G9, ACC-3 to ACC-6).

use crate::op::Fault;
use crate::record::{Record, index};
use crate::tx::State;
use rules::access as rule;
use rules::access::Level;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A place with its own access: `org`, `team:…`, `repo:…`, `channel:…`, `member:…`. Everything
/// stored is in exactly one, and access is never set on anything smaller.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct Scope(pub String);

impl Scope {
    pub fn org() -> Self {
        Scope("org".into())
    }
    pub fn team(id: &str) -> Self {
        Scope(format!("team:{id}"))
    }
    pub fn repo(id: &str) -> Self {
        Scope(format!("repo:{id}"))
    }
    pub fn channel(id: &str) -> Self {
        Scope(format!("channel:{id}"))
    }
    /// A member's own things, such as their inbox and drafts.
    pub fn member(id: &str) -> Self {
        Scope(format!("member:{id}"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MemberKind {
    Person,
    Agent,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub kind: MemberKind,
    #[serde(with = "names::role")]
    #[schemars(with = "names::RoleName")]
    pub role: rule::Role,
    /// The person accountable for an agent. An agent without one can do nothing (ACC-5).
    pub sponsor: Option<String>,
    pub active: bool,
}
impl Record for Member {
    const TABLE: &'static str = "member";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// A place and its visibility.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Place {
    pub scope: Scope,
    pub name: String,
    #[serde(with = "names::visibility")]
    #[schemars(with = "names::VisibilityName")]
    pub visibility: rule::Visibility,
}
impl Record for Place {
    const TABLE: &'static str = "place";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.scope.0.clone()
    }
    fn scope(&self) -> Scope {
        self.scope.clone()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Subject {
    Member(String),
    Team(String),
}

/// Access given to a member or a team.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Grant {
    pub scope: Scope,
    pub subject: Subject,
    #[serde(with = "names::level")]
    #[schemars(with = "names::LevelName")]
    pub level: Level,
}
impl Record for Grant {
    const TABLE: &'static str = "grant";
    const WRITE: Level = Level::Manage;
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        grant_key(&self.scope, &self.subject)
    }
    fn scope(&self) -> Scope {
        self.scope.clone()
    }
}
fn grant_key(scope: &Scope, subject: &Subject) -> (String, String, String) {
    let (kind, id) = match subject {
        Subject::Member(m) => ("member", m),
        Subject::Team(t) => ("team", t),
    };
    (scope.0.clone(), kind.into(), id.clone())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TeamMember {
    pub team: String,
    pub member: String,
}
impl Record for TeamMember {
    const TABLE: &'static str = "team_member";
    const WRITE: Level = Level::Manage;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.team.clone(), self.member.clone())
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("member", (&self.member, &self.team))]
    }
}

/// A limit on what a token or a run may do, whoever is behind it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Caps {
    /// The limit for places not listed in `places`.
    #[serde(with = "names::level")]
    #[schemars(with = "names::LevelName")]
    pub elsewhere: Level,
    #[serde(with = "names::level_map")]
    #[schemars(with = "BTreeMap<Scope, names::LevelName>")]
    pub places: BTreeMap<Scope, Level>,
}
impl Caps {
    pub fn only(level: Level) -> Self {
        Caps { elsewhere: level, places: BTreeMap::new() }
    }
    fn at(&self, scope: &Scope) -> Level {
        self.places.get(scope).copied().unwrap_or(self.elsewhere)
    }
}

/// An access token. Only its SHA-256 is stored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Token {
    pub hash: String,
    pub member: String,
    pub name: String,
    /// Its own limits, and those of the token it was made with, so a limited token cannot make a
    /// stronger one.
    pub caps: Vec<Caps>,
    /// Milliseconds since 1970.
    pub expires: Option<u64>,
}
impl Record for Token {
    const TABLE: &'static str = "token";
    type Key = String;
    fn key(&self) -> String {
        self.hash.clone()
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
}

/// Who is asking, and every limit their authority passed through on the way here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Actor {
    /// Empty for someone who has not signed in.
    pub member: String,
    /// The person who asked an agent to do this. The agent then cannot do what they could not
    /// (FAC-26), unless its workflow offers the action to people like them, in which case the
    /// workflow leaves this empty and records who asked in the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_by: Option<String>,
    /// From the token, the workflow and the run.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub caps: Vec<Caps>,
    /// `web`, `mcp`, `api`, `cli`, `git`, `run`, or `system`.
    pub route: String,
    /// The run this came from (ACC-5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// This run has executed or read untrusted content, so what it produces is untrusted (ACC-14).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub untrusted: bool,
    /// The person confirmed this themselves with their own sign-in (ACC-11). Never set for a
    /// token, a connected client or an agent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_person: bool,
}
impl Actor {
    pub fn member(id: &str, route: &str) -> Self {
        Actor {
            member: id.into(),
            asked_by: None,
            caps: Vec::new(),
            route: route.into(),
            run: None,
            untrusted: false,
            in_person: false,
        }
    }
    pub fn nobody(route: &str) -> Self {
        Actor::member("", route)
    }
}

fn own_level(state: &State, member: &str, scope: &Scope) -> Result<Level, Fault> {
    let found: Option<Member> = state.get(&member.to_owned())?;
    let role = match &found {
        Some(m) if m.active => m.role,
        _ => rule::Role::Outsider,
    };
    let visibility = if *scope == Scope::member(member) && role != rule::Role::Outsider {
        return Ok(Level::Manage);
    } else if *scope == Scope::org() {
        rule::Visibility::Organization
    } else {
        // A place nobody described is sealed: forgetting to create it fails closed.
        state.get::<Place>(&scope.0)?.map_or(rule::Visibility::Sealed, |p| p.visibility)
    };
    let mut granted = Level::None;
    let mut subjects = vec![Subject::Member(member.to_owned())];
    for t in state.by::<TeamMember>("member", &(member,), None, usize::MAX)?.items {
        subjects.push(Subject::Team(t.team));
    }
    for s in subjects {
        if let Some(g) = state.get::<Grant>(&grant_key(scope, &s))? {
            granted = granted.max(g.level);
        }
    }
    Ok(rule::own_level(role, visibility, granted))
}

/// What `actor` may do in `scope`: their own standing, narrowed by their sponsor, whoever asked,
/// and every token, workflow and run limit.
pub(crate) fn level(state: &State, actor: &Actor, scope: &Scope) -> Result<Level, Fault> {
    let own = own_level(state, &actor.member, scope)?;
    let mut limits: Vec<Level> = actor.caps.iter().map(|c| c.at(scope)).collect();
    let mut people = BTreeSet::new();
    for id in [Some(&actor.member), actor.asked_by.as_ref()].into_iter().flatten() {
        if *id != actor.member {
            limits.push(own_level(state, id, scope)?);
        }
        if let Some(Member { kind: MemberKind::Agent, sponsor, .. }) = state.get(id)? {
            people.insert(sponsor.unwrap_or_default());
        }
    }
    for sponsor in people {
        limits.push(if *scope == Scope::member(&actor.member) {
            // An agent's own uploads and inbox are its own. Its sponsor only has to be here still.
            own_level(state, &sponsor, &Scope::member(&sponsor))?
        } else {
            own_level(state, &sponsor, scope)?
        });
    }
    Ok(rule::narrowed(own, &limits))
}

/// How the rule types, which know nothing of JSON, are written down.
pub mod names {
    use super::rule;
    use schemars::JsonSchema;
    use serde::{Deserialize, Serialize};

    macro_rules! mirror {
        ($name:ident, $module:ident, $of:path, $($v:ident),+) => {
            #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
            #[serde(rename_all = "snake_case")]
            pub enum $name { $($v),+ }
            impl From<$of> for $name {
                fn from(x: $of) -> Self { use $of as O; match x { $(O::$v => $name::$v),+ } }
            }
            impl From<$name> for $of {
                fn from(x: $name) -> Self { use $of as O; match x { $($name::$v => O::$v),+ } }
            }
            pub mod $module {
                use super::*;
                pub fn serialize<S: serde::Serializer>(x: &$of, s: S) -> Result<S::Ok, S::Error> {
                    $name::from(*x).serialize(s)
                }
                pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<$of, D::Error> {
                    $name::deserialize(d).map(Into::into)
                }
            }
        };
    }
    mirror!(LevelName, level, rule::Level, None, Read, Write, Manage);
    mirror!(RoleName, role, rule::Role, Owner, Admin, Member, Guest, Outsider);
    mirror!(VisibilityName, visibility, rule::Visibility, Public, Organization, Private, Sealed);

    pub mod level_map {
        use super::super::{BTreeMap, Level, Scope};
        use super::LevelName;
        use serde::{Deserialize, Serialize};
        pub fn serialize<S: serde::Serializer>(x: &BTreeMap<Scope, Level>, s: S) -> Result<S::Ok, S::Error> {
            x.iter().map(|(k, v)| (k, LevelName::from(*v))).collect::<BTreeMap<_, _>>().serialize(s)
        }
        pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<Scope, Level>, D::Error> {
            let named = BTreeMap::<Scope, LevelName>::deserialize(d)?;
            Ok(named.into_iter().map(|(k, v)| (k, v.into())).collect())
        }
    }
}
