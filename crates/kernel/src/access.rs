//! Members, places, and who may do what where (G8, G9, ACC-3 to ACC-6).

use crate::op::{Fault, RefusalCode};
use crate::record::{Record, index, primary, primary_prefix};
use crate::trust::Origin;
use crate::tx::{State, View, made_in_run, untrusted_run};
use rules::access as rule;
use rules::access::{Level, Standing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Deref, DerefMut};
use std::rc::Rc;
use std::sync::{Arc, LazyLock};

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
    /// What only the owners of the organization know, such as its legal holds (ADM-14).
    pub fn owners() -> Self {
        Scope("owners".into())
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
    /// The person or team accountable for an agent. While there is none, or they have left, the
    /// agent can do nothing (ACC-5).
    pub sponsor: Option<Subject>,
    /// The agent or person that created this agent. An agent cannot raise one it created (ACC-12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_by: Option<String>,
    /// Other agents that changed what this agent is. They stay here when someone changes it again.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub changed_by: BTreeSet<String>,
    /// The person's account, which is how they sign in. Agents have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    /// False once they left or were removed. They stay on record, because what they did does.
    pub active: bool,
}
impl Member {
    pub fn new(id: String, name: String, kind: MemberKind, role: rule::Role) -> Self {
        Member {
            id,
            name,
            kind,
            role,
            sponsor: None,
            created_by: None,
            changed_by: BTreeSet::new(),
            account: None,
            active: true,
        }
    }
    /// How the name is written after an @: lower case, with dashes for spaces. Several members can
    /// have the same one.
    pub fn handle(&self) -> String {
        self.name.trim().to_lowercase().replace(' ', "-")
    }
    pub fn is_agent(&self) -> bool {
        self.kind == MemberKind::Agent
    }
    pub fn is_active_person(&self) -> bool {
        self.active && !self.is_agent()
    }
}
impl Record for Member {
    const TABLE: &'static str = "member";
    const IS_DIRECTORY: bool = true;
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("handle", (self.handle(),))];
        if self.active {
            // Owners first.
            all.push(index("role", (u64::from(u8::MAX - rule::rank(self.role)), self.is_agent())));
        }
        if let Some(s) = &self.sponsor {
            let (kind, id) = s.parts();
            all.push(index("sponsor", (kind, id)));
        }
        if let Some(a) = &self.account {
            all.push(index("account", (a,)));
        }
        all
    }
}

/// An agent, with every agent that added it or changed what it is, directly or through others. No one
/// for a person. Two agents with any of these in common are never independent of each other (PR-6).
/// Read it as the system.
pub fn makers(v: &View, member: &str) -> Result<BTreeSet<String>, Fault> {
    let mut all = BTreeSet::new();
    let mut next = vec![member.to_owned()];
    while let Some(id) = next.pop() {
        if all.contains(&id) {
            continue;
        }
        let Some(m) = v.get::<Member>(&id)?.filter(Member::is_agent) else { continue };
        next.extend(m.created_by.into_iter().chain(m.changed_by));
        all.insert(id);
    }
    Ok(all)
}

/// The person who sponsors an agent. An agent is never independent of them (PR-6). No one for a
/// person, or where a team is the sponsor. Read it as the system.
pub fn person_behind(v: &View, member: &str) -> Result<Option<String>, Fault> {
    let m = v.get::<Member>(&member.to_owned())?.filter(Member::is_agent);
    Ok(m.and_then(|m| m.sponsor).and_then(|s| match s {
        Subject::Member(person) => Some(person),
        Subject::Team(_) => None,
    }))
}

/// What holds for a whole organization. There is one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Organization {
    /// No other organization ever has it, also not one that takes over the address later. Empty for
    /// one from before there were ids, until something needs it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub name: String,
    /// Content by any member counts as trusted, and not only by those who can write where it is
    /// (ACC-14).
    #[serde(default)]
    pub trusts_members: bool,
}
impl Record for Organization {
    const TABLE: &'static str = "organization";
    const IS_DIRECTORY: bool = true;
    const WRITE: Level = Level::Manage;
    type Key = ();
    fn key(&self) {}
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
    const IS_DIRECTORY: bool = true;
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.scope.0.clone()
    }
    fn scope(&self) -> Scope {
        self.scope.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        if self.visibility == rule::Visibility::Public { vec![index("public", ())] } else { Vec::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Subject {
    Member(String),
    Team(String),
}
impl Subject {
    pub fn parts(&self) -> (&'static str, &str) {
        match self {
            Subject::Member(m) => ("member", m),
            Subject::Team(t) => ("team", t),
        }
    }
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
    const IS_DIRECTORY: bool = true;
    const WRITE: Level = Level::Manage;
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        grant_key(&self.scope, &self.subject)
    }
    fn scope(&self) -> Scope {
        self.scope.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let (kind, id) = self.subject.parts();
        vec![index("subject", (kind, id))]
    }
}
pub(crate) fn grant_key(scope: &Scope, subject: &Subject) -> (String, String, String) {
    let (kind, id) = subject.parts();
    (scope.0.clone(), kind.into(), id.into())
}

/// Whose copy of code a repository is, if that is a guest or someone outside the organization. Neither
/// manages anything here, and nobody outside can be given access, so this is how they have something
/// of their own (CODE-7).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Copy {
    pub scope: Scope,
    pub member: String,
}
impl Record for Copy {
    const TABLE: &'static str = "own_copy";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.scope.0.clone()
    }
    fn scope(&self) -> Scope {
        self.scope.clone()
    }
}

/// Someone outside the organization who was let into one private place, such as their own report of a
/// vulnerability (CODE-20). They cannot be given access as members are.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LetIn {
    pub scope: Scope,
    pub member: String,
}
impl Record for LetIn {
    const TABLE: &'static str = "let_in";
    const WRITE: Level = Level::Manage;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.scope.0.clone(), self.member.clone())
    }
    fn scope(&self) -> Scope {
        self.scope.clone()
    }
}

/// Access that someone took away from a member or a team, kept until they have it again (FAC-28).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Taken {
    /// Where. `org` if it was their role.
    pub scope: Scope,
    pub from: Subject,
    /// What they had.
    #[serde(with = "names::level")]
    #[schemars(with = "names::LevelName")]
    pub had: Level,
    /// They, or their team, were taken out of this team, and so lost what it can reach.
    pub out_of_team: bool,
    /// Without a member if no member did it, such as when the identity provider takes someone out.
    pub by: Author,
    pub at: u64,
    /// In the words of whoever did it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    pub origin: Origin,
}
impl Record for Taken {
    const TABLE: &'static str = "taken";
    const WRITE: Level = Level::Manage;
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        grant_key(&self.scope, &self.from)
    }
    fn scope(&self) -> Scope {
        self.scope.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("from", self.from.parts())]
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TeamMember {
    pub team: String,
    pub member: String,
}
impl Record for TeamMember {
    const TABLE: &'static str = "team_member";
    const IS_DIRECTORY: bool = true;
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

/// That a team is inside another one, and so has everything the other was given (ACC-15). A team is
/// inside one other at most.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Within {
    pub team: String,
    pub outer: String,
}
impl Record for Within {
    const TABLE: &'static str = "team_within";
    const IS_DIRECTORY: bool = true;
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.team.clone()
    }
    /// Whoever manages the outer team decides what is inside it.
    fn scope(&self) -> Scope {
        Scope::team(&self.outer)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("outer", (&self.outer, &self.team))]
    }
}

/// These teams, and those they are inside of.
pub(crate) fn teams_around(state: &State, teams: Vec<String>) -> Result<Vec<String>, Fault> {
    let keys: Vec<Vec<u8>> = teams.iter().map(primary::<Within>).collect();
    state.read_ahead(&mut keys.iter())?;
    let mut all: Vec<String> = Vec::new();
    for t in teams {
        let outer = |t: &String| Ok::<_, Fault>(state.get::<Within>(t)?.map(|w| w.outer));
        rules::teams::outward(t, outer, |t| {
            let is_new = !all.contains(t);
            if is_new {
                all.push(t.clone());
            }
            is_new
        })?;
    }
    Ok(all)
}
/// The teams that someone is in, by themselves or through a team inside.
pub(crate) fn teams_of(state: &State, member: &str) -> Result<Rc<Vec<String>>, Fault> {
    state.teams_once(member, || teams_around(state, own_teams(state, member)?))
}
/// Whether a stored key says who is in a team, or which team is inside another.
pub(crate) fn is_about_teams(key: &[u8]) -> bool {
    static TABLES: LazyLock<[Vec<u8>; 2]> =
        LazyLock::new(|| [primary_prefix::<TeamMember>(&()), primary_prefix::<Within>(&())]);
    TABLES.iter().any(|t| key.starts_with(t))
}
fn own_teams(state: &State, member: &str) -> Result<Vec<String>, Fault> {
    let own = state.by::<TeamMember>("member", &(member,), None, usize::MAX)?.items;
    Ok(own.into_iter().map(|t| t.team).collect())
}
/// A team, and every team inside it.
pub(crate) fn teams_inside(state: &State, team: &str) -> Result<BTreeSet<String>, Fault> {
    let mut all = BTreeSet::new();
    let mut next = vec![team.to_owned()];
    while let Some(t) = next.pop() {
        if all.insert(t.clone()) {
            next.extend(state.by::<Within>("outer", &(&t,), None, usize::MAX)?.items.into_iter().map(|w| w.team));
        }
    }
    Ok(all)
}
/// Everyone in a team or in one inside it.
pub(crate) fn everyone_in(state: &State, team: &str) -> Result<BTreeSet<String>, Fault> {
    let mut all = BTreeSet::new();
    for t in teams_inside(state, team)? {
        all.extend(state.list::<TeamMember>(&(&t,))?.into_iter().map(|m| m.member));
    }
    Ok(all)
}

/// The level at each of some places. What someone could do can name thousands, and is handed around
/// with every run, so copies share it until one is changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Places(Arc<BTreeMap<Scope, Level>>);
impl Deref for Places {
    type Target = BTreeMap<Scope, Level>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl DerefMut for Places {
    fn deref_mut(&mut self) -> &mut Self::Target {
        Arc::make_mut(&mut self.0)
    }
}
impl FromIterator<(Scope, Level)> for Places {
    fn from_iter<I: IntoIterator<Item = (Scope, Level)>>(all: I) -> Self {
        Places(Arc::new(all.into_iter().collect()))
    }
}
impl From<BTreeMap<Scope, Level>> for Places {
    fn from(all: BTreeMap<Scope, Level>) -> Self {
        Places(Arc::new(all))
    }
}
impl<const N: usize> From<[(Scope, Level); N]> for Places {
    fn from(all: [(Scope, Level); N]) -> Self {
        all.into_iter().collect()
    }
}
impl Places {
    pub fn into_keys(self) -> impl Iterator<Item = Scope> {
        self.into_iter().map(|(place, _)| place)
    }
}
impl IntoIterator for Places {
    type Item = (Scope, Level);
    type IntoIter = std::collections::btree_map::IntoIter<Scope, Level>;
    fn into_iter(self) -> Self::IntoIter {
        Arc::unwrap_or_clone(self.0).into_iter()
    }
}
impl<'a> IntoIterator for &'a Places {
    type Item = (&'a Scope, &'a Level);
    type IntoIter = std::collections::btree_map::Iter<'a, Scope, Level>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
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
    pub places: Places,
    /// The only operations allowed: names such as `tickets.claim`, or `tickets.*` for a whole
    /// area. Every operation, if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operations: Option<BTreeSet<String>>,
}
impl Caps {
    pub fn only(level: Level) -> Self {
        Caps { elsewhere: level, places: Places::default(), operations: None }
    }
    pub fn allows(&self, operation: &str) -> bool {
        self.operations.as_ref().is_none_or(|all| lists(all, operation))
    }
    pub fn at(&self, scope: &Scope) -> Level {
        self.places.get(scope).copied().unwrap_or(self.elsewhere)
    }
    /// Both limits at once.
    #[must_use]
    pub fn and(&self, other: &Caps) -> Caps {
        let operations = match (&self.operations, &other.operations) {
            (Some(a), Some(b)) => Some(in_both(a, b)),
            (a, b) => a.as_ref().or(b.as_ref()).cloned(),
        };
        self.merge(other, operations, |a, b| rule::narrowed(a, &[b]))
    }
    /// What at least one of them allows. For operations that is not said place by place, so give
    /// this only limits that people have.
    #[must_use]
    pub fn or(&self, other: &Caps) -> Caps {
        let operations = match (&self.operations, &other.operations) {
            (Some(a), Some(b)) => Some(a | b),
            _ => None,
        };
        self.merge(other, operations, |a, b| rules::authors::together(&[a, b]))
    }
    fn merge(&self, other: &Caps, operations: Option<BTreeSet<String>>, both: impl Fn(Level, Level) -> Level) -> Caps {
        let elsewhere = both(self.elsewhere, other.elsewhere);
        let all: BTreeSet<&Scope> = self.places.keys().chain(other.places.keys()).collect();
        let places = all.into_iter().map(|p| (p.clone(), both(self.at(p), other.at(p))));
        Caps { elsewhere, places: places.filter(|(_, l)| *l != elsewhere).collect(), operations }
    }
}

/// The operations that both lists have, each as in [`Caps::operations`].
pub fn in_both(a: &BTreeSet<String>, b: &BTreeSet<String>) -> BTreeSet<String> {
    let within = |x: &BTreeSet<String>, y: &BTreeSet<String>| -> Vec<String> {
        x.iter().filter(|o| lists(y, o)).cloned().collect()
    };
    within(a, b).into_iter().chain(within(b, a)).collect()
}
/// Whether a list of operations has this one, by its name or as part of an area such as `tickets.*`.
fn lists(all: &BTreeSet<String>, operation: &str) -> bool {
    let area = operation.split_once('.').map_or(operation, |(a, _)| a);
    all.contains(operation) || all.iter().any(|o| o.strip_suffix(".*") == Some(area))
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
    #[serde(default)]
    pub created: u64,
    /// When it was last used, to within five minutes.
    #[serde(default)]
    pub last_used: Option<u64>,
    /// The program that made this one, if it was not a person. Revoking that revokes this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_by: Option<String>,
    /// The run it was made for. Whoever holds it is that run, and not the member themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_run: Option<ForRun>,
    /// The connected program it is one of the short-lived tokens of. They follow each other, and
    /// what is done with any of them is done by that program.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection: Option<String>,
    /// Whoever answers for it said that it may run out, so nobody is asked about it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub may_end: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ForRun {
    pub run: String,
    /// Who asked for the run, whose access also limits it.
    pub asked_by: Option<String>,
    /// See [`Actor::owner`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// See [`Actor::audience`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audience: Option<Scope>,
    /// See [`Actor::when_untrusted`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when_untrusted: Option<BTreeSet<String>>,
    /// See [`Actor::helps`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub helps: Vec<String>,
}
impl Token {
    /// Names the token without helping anyone to use it.
    pub fn client(&self) -> String {
        self.connection.clone().unwrap_or_else(|| self.hash.chars().take(16).collect())
    }
}

/// When a member was last here: a person in a browser, or anyone with a token. Close enough for
/// seeing who has access and does not use it (ACC-16).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Here {
    pub member: String,
    pub at: u64,
}
impl Record for Here {
    const TABLE: &'static str = "here";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.member.clone()
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
}

/// A program that acts for a member, such as one with an access token. It stays on record after
/// its token is revoked, so that what it did still says so (ACC-11).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Client {
    pub id: String,
    pub name: String,
    pub member: String,
}
impl Record for Client {
    const TABLE: &'static str = "client";
    const IS_DIRECTORY: bool = true;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
}

/// Who did something, to keep on what they made and show beside it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(from = "Kept")]
#[schemars(!from)]
pub struct Author {
    pub member: String,
    /// The program that did it for them. It is then shown as done by that program, and never as
    /// written by the person (ACC-11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
    /// The run it came from (ACC-5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
}
/// How a record may have kept it: some kept only the member before programs were shown.
#[derive(Deserialize)]
#[serde(untagged)]
enum Kept {
    Member(String),
    Whole {
        member: String,
        #[serde(default)]
        client: Option<String>,
        #[serde(default)]
        run: Option<String>,
    },
}
impl From<Kept> for Author {
    fn from(k: Kept) -> Self {
        match k {
            Kept::Member(member) => Author { member, client: None, run: None },
            Kept::Whole { member, client, run } => Author { member, client, run },
        }
    }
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
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("client", (self.client(),))];
        // Those of runs come and go by themselves, so their member is not shown them.
        if self.for_run.is_none() {
            all.push(index("member", (&self.member,)));
        }
        if let Some(p) = &self.made_by {
            all.push(index("made_by", (p,)));
        }
        all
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
    /// Where what an agent finds is going to be told, such as the channel it was mentioned in. It
    /// then sees only what everyone who can read that place may see too (CHAT-8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audience: Option<Scope>,
    /// Who answers for the workflow in which an agent does this, if it is not the member. A workflow
    /// never does more than its owner could, whichever agent works in it (ACC-12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// The members whose work this is a part of: an agent that asked another one for help, and who
    /// answers for its workflow. A helper never does more than any of them could (FAC-10).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub helps: Vec<String>,
    /// From the token, the workflow and the run.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub caps: Vec<Caps>,
    /// `web`, `mcp`, `api`, `cli`, `git`, `run`, or `system`.
    pub route: String,
    /// The program acting for the member, if it is not themselves: a [`Client`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
    /// The signed-in device the person used (ACC-9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// The run this came from (ACC-5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// This run has executed or read untrusted content, so what it produces is untrusted (ACC-14).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub untrusted: bool,
    /// The only operations with which its run can still change anything once it is untrusted
    /// (FAC-14), as in [`Caps::operations`]. There is no such limit if this is absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when_untrusted: Option<BTreeSet<String>>,
    /// The person confirmed this themselves with their own sign-in (ACC-11). Never set for a
    /// token, a connected client or an agent.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_person: bool,
    /// The person who approved exactly this operation with exactly this input, in a run that has to
    /// ask (FAC-9, FAC-27). Only set by Plumbline, on what it then carries out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved_by: Option<String>,
    /// The suggestion of a model that the member agreed to by doing this (NAV-12). Only set by
    /// Plumbline, once it has compared the two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggested: Option<String>,
}
impl Actor {
    pub fn member(id: &str, route: &str) -> Self {
        Actor {
            member: id.into(),
            asked_by: None,
            audience: None,
            owner: None,
            helps: Vec::new(),
            caps: Vec::new(),
            route: route.into(),
            client: None,
            device: None,
            run: None,
            untrusted: false,
            when_untrusted: None,
            in_person: false,
            approved_by: None,
            suggested: None,
        }
    }
    pub fn nobody(route: &str) -> Self {
        Actor::member("", route)
    }
    /// A person at the screen, signed in themselves, and no program or run that acts for them. It
    /// does not say that they confirmed it just now, which is what [`Actor::in_person`] is for.
    pub fn is_on_screen(&self) -> bool {
        self.route == "web" && !self.member.is_empty() && self.client.is_none() && self.run.is_none()
    }
    pub fn author(&self) -> Author {
        Author { member: self.member.clone(), client: self.client.clone(), run: self.run.clone() }
    }
}

/// Why someone has the level they have, one step for each thing that decided it (ACC-7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// Their role in the organization.
    Role,
    /// Anyone, or any member, can read this place.
    Visibility,
    /// They were given it directly.
    Given,
    /// A team they are in, or one that their team is inside of, was given it.
    Team,
    /// It is their own.
    Own,
    /// They are not in the organization, or no longer.
    NotMember,
    /// Nothing gives them any.
    Nothing,
    /// An agent never has more than its sponsor.
    Sponsor,
    /// The agent is paused, because it has no sponsor or its sponsor left, or because an agent that
    /// added or changed it is paused or gone.
    Paused,
    /// An agent never does more than whoever added it or changed what it is.
    AddedBy,
    /// An agent never does more for someone than they could do.
    AskedBy,
    /// A workflow never does more than the person or agent who answers for it.
    Owner,
    /// A helper never does more than whoever it helps.
    Helps,
    /// The access token, workflow or run is limited.
    Limit,
    /// Someone who would read the agent's answer may not see this.
    Audience,
    /// Someone who manages the place blocked them, so they can only read.
    Blocked,
    /// The organization, or the place itself, says how much agents may do there at most.
    Policy,
    /// The organization is being deleted.
    Closing,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Step {
    pub reason: Reason,
    #[serde(with = "names::level")]
    #[schemars(with = "names::LevelName")]
    pub level: Level,
    /// The team, sponsor or person it comes through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub through: Option<Subject>,
}

/// A standing and the steps behind it. The first step is the largest thing that gives access.
/// Each later one is a limit, and the result is the least of them all.
#[derive(Clone, Debug, PartialEq)]
pub struct Decided {
    pub standing: Standing,
    pub steps: Vec<Step>,
}

pub(crate) fn visibility_of(state: &State, scope: &Scope) -> Result<rule::Visibility, Fault> {
    if *scope == Scope::org() {
        return Ok(rule::Visibility::Organization);
    }
    // A place nobody described is sealed: forgetting to create it fails closed.
    let set = state.get::<Place>(&scope.0)?.map_or(rule::Visibility::Sealed, |p| p.visibility);
    if set != rule::Visibility::Public {
        return Ok(set);
    }
    Ok(rules::policy::seen(crate::policy::holds(state, scope)?.rule(), set))
}

pub(crate) fn role_of(state: &State, member: &str) -> Result<rule::Role, Fault> {
    Ok(match state.get::<Member>(&member.to_owned())? {
        Some(m) if m.active => m.role,
        _ => rule::Role::Outsider,
    })
}

/// What someone who is not held back by anything has.
const EVERYTHING: Standing = Standing { level: Level::Manage, inside: true };

/// What someone has by themselves, before every limit.
pub(crate) fn own_of(state: &State, member: &str, scope: &Scope) -> Result<Standing, Fault> {
    own(state, member, scope).map(|(has, _)| has)
}
fn own(state: &State, member: &str, scope: &Scope) -> Result<(Standing, Step), Fault> {
    if crate::closing::closing(state)?.is_some() {
        let step = Step { reason: Reason::Closing, level: Level::None, through: None };
        return Ok((Standing { level: Level::None, inside: false }, step));
    }
    let role = role_of(state, member)?;
    if *scope == Scope::member(member) && role != rule::Role::Outsider {
        let level = Level::Manage;
        return Ok((Standing { level, inside: true }, Step { reason: Reason::Own, level, through: None }));
    }
    if *scope == Scope::owners() {
        let person = state.get::<Member>(&member.to_owned())?.is_some_and(|m| m.is_active_person());
        let yes = rules::hold::may(role == rule::Role::Owner, person, false, false);
        let level = if yes { Level::Manage } else { Level::None };
        let reason = if yes { Reason::Role } else { Reason::Nothing };
        return Ok((Standing { level, inside: yes }, Step { reason, level, through: None }));
    }
    let visibility = visibility_of(state, scope)?;
    if role == rule::Role::Outsider
        && let Some(standing) = rule::own_copy(role, visibility)
        && state.get::<Copy>(&scope.0)?.is_some_and(|c| c.member == member)
        && state.get::<Member>(&member.to_owned())?.is_some_and(|m| m.active)
    {
        return Ok((standing, Step { reason: Reason::Own, level: standing.level, through: None }));
    }
    if role == rule::Role::Outsider
        && let Some(standing) = rule::let_in(role, visibility)
        && state.get::<LetIn>(&(scope.0.clone(), member.to_owned()))?.is_some()
        && state.get::<Member>(&member.to_owned())?.is_some_and(|m| m.active)
    {
        return Ok((standing, Step { reason: Reason::Given, level: standing.level, through: None }));
    }
    if !rule::does_giving_count(role, visibility) {
        return Ok(with_grant(role, visibility, None));
    }
    let given = given(state, Some(member), &teams_of(state, member)?, scope)?;
    Ok(with_grant(role, visibility, given))
}

/// More teams than this are not asked about one by one.
const MANY: usize = 8;
/// The most that a member, or one of these teams, was given at a place. The first of them if several
/// were given the same.
fn given(
    state: &State,
    member: Option<&str>,
    teams: &[String],
    scope: &Scope,
) -> Result<Option<(Level, Subject)>, Fault> {
    let mut all: Vec<Grant> = Vec::new();
    let mut subjects: Vec<Subject> = member.iter().map(|m| Subject::Member((*m).to_owned())).collect();
    if teams.len() > MANY {
        // Few teams are given something at one place, however many someone is in.
        all = state.list::<Grant>(&(&scope.0, "team"))?;
        let place = |g: &Grant| teams.iter().position(|t| matches!(&g.subject, Subject::Team(x) if x == t));
        all.retain(|g| place(g).is_some());
        all.sort_by_key(place);
    } else {
        subjects.extend(teams.iter().cloned().map(Subject::Team));
    }
    let keys: Vec<Vec<u8>> = subjects.iter().map(|s| primary::<Grant>(&grant_key(scope, s))).collect();
    state.read_ahead(&mut keys.iter())?;
    let mut most: Option<(Level, Subject)> = None;
    let mut count = |g: Grant| {
        if g.level > most.as_ref().map_or(Level::None, |(l, _)| *l) {
            most = Some((g.level, g.subject));
        }
    };
    for s in subjects {
        state.get::<Grant>(&grant_key(scope, &s))?.into_iter().for_each(&mut count);
    }
    all.into_iter().for_each(count);
    Ok(most)
}

fn with_grant(role: rule::Role, visibility: rule::Visibility, given: Option<(Level, Subject)>) -> (Standing, Step) {
    let granted = given.as_ref().map_or(Level::None, |(l, _)| *l);
    let standing = Standing {
        level: rule::own_level(role, visibility, granted),
        inside: rule::is_inside(role, visibility, granted),
    };
    let without = rule::own_level(role, visibility, Level::None);
    let (reason, through) = match given.map(|(_, s)| s) {
        _ if standing.level == Level::None && role == rule::Role::Outsider => (Reason::NotMember, None),
        _ if standing.level == Level::None => (Reason::Nothing, None),
        Some(Subject::Member(_)) if standing.level > without => (Reason::Given, None),
        Some(team) if standing.level > without => (Reason::Team, Some(team)),
        _ if standing.level == Level::Manage => (Reason::Role, None),
        _ => (Reason::Visibility, None),
    };
    (standing, Step { reason, level: standing.level, through })
}

/// What a team has, by itself and from those it is inside of.
pub(crate) fn of_team(state: &State, team: &str, scope: &Scope) -> Result<(Standing, Step), Fault> {
    let given = given(state, None, &teams_around(state, vec![team.to_owned()])?, scope)?;
    Ok(with_grant(rule::Role::Member, visibility_of(state, scope)?, given))
}

/// What an agent's sponsor has, or nothing if the agent is paused (ACC-5).
fn sponsor_of(state: &State, agent: &Member, scope: &Scope) -> Result<(Standing, Step), Fault> {
    if is_paused(state, agent)? {
        let step = Step { reason: Reason::Paused, level: Level::None, through: agent.sponsor.clone() };
        return Ok((Standing { level: Level::None, inside: false }, step));
    }
    let (standing, _) = match &agent.sponsor {
        // The agent's own things, such as its inbox, are nobody else's to limit.
        Some(_) if *scope == Scope::member(&agent.id) => own(state, &agent.id, scope)?,
        Some(Subject::Member(m)) => {
            let (has, step) = own(state, m, scope)?;
            (crate::moderation::left(state, m, scope, has)?, step)
        }
        Some(Subject::Team(t)) => of_team(state, t, scope)?,
        None => return Err(Fault::Broken("an agent without a sponsor was not paused".into())),
    };
    let step = Step { reason: Reason::Sponsor, level: standing.level, through: agent.sponsor.clone() };
    Ok((standing, step))
}

/// Whether an agent can do nothing now, because nobody is accountable for it, or because an agent that
/// counts for it is paused or gone itself (CODE-18).
pub(crate) fn is_paused(state: &State, m: &Member) -> Result<bool, Fault> {
    Ok(m.is_agent() && (is_held(state, m)? || held_by(state, m)?.is_some()))
}
/// Whether something holds an agent itself, and not only one that counts for it. Only this passes on.
fn is_held(state: &State, m: &Member) -> Result<bool, Fault> {
    Ok(has_nobody(state, m)? || !crate::held::all(state, &m.id)?.is_empty())
}
/// The first agent that added or changed this one and is paused or gone.
pub(crate) fn held_by(state: &State, m: &Member) -> Result<Option<Member>, Fault> {
    for c in crate::added::all(state, &m.id)? {
        let Some(by) = state.get::<Member>(&c.by)?.filter(Member::is_agent) else { continue };
        if by.id != m.id && (!by.active || is_held(state, &by)?) {
            return Ok(Some(by));
        }
    }
    Ok(None)
}
/// Whether nobody is accountable for an agent now: its sponsor left, or the sponsoring team has no
/// person in it.
fn has_nobody(state: &State, m: &Member) -> Result<bool, Fault> {
    let person = |id: &String| Ok::<_, Fault>(state.get::<Member>(id)?.is_some_and(|p| p.is_active_person()));
    Ok(match &m.sponsor {
        None => true,
        Some(Subject::Member(id)) => !person(id)?,
        Some(Subject::Team(t)) => {
            for x in everyone_in(state, t)? {
                if person(&x)? {
                    return Ok(false);
                }
            }
            true
        }
    })
}

/// What `actor` may do in `scope`: their own standing, narrowed by their sponsor, whoever asked,
/// and every token, workflow and run limit.
pub(crate) fn decide(state: &State, actor: &Actor, scope: &Scope) -> Result<Decided, Fault> {
    let (mut standing, first) = own(state, &actor.member, scope)?;
    let mut steps = vec![first];
    let mut limits = Vec::new();
    let mut limit = |s: Standing, step: Step| {
        standing.inside &= s.inside;
        limits.push(s.level);
        steps.push(step);
    };
    let others = [(actor.asked_by.as_ref(), Reason::AskedBy), (actor.owner.as_ref(), Reason::Owner)];
    let others = others.into_iter().chain(actor.helps.iter().map(|h| (Some(h), Reason::Helps)));
    for (id, reason) in [(Some(&actor.member), Reason::Own)].into_iter().chain(others) {
        let Some(id) = id else { continue };
        if *id != actor.member {
            let (s, step) = own(state, id, scope)?;
            limit(s, Step { reason, through: Some(Subject::Member(id.clone())), ..step });
        }
        // Whoever is blocked can only read, and so can everyone who acts for them (ADM-13).
        if crate::moderation::is_blocked(state, id, scope)? {
            limit(
                rules::moderation::left(EVERYTHING, true),
                Step { reason: Reason::Blocked, level: Level::Read, through: None },
            );
        }
        if let Some(agent) = state.get::<Member>(id)?.filter(Member::is_agent) {
            let (s, step) = sponsor_of(state, &agent, scope)?;
            limit(s, step);
            // Its own things, such as its inbox, are nobody else's to limit.
            let counting = if *scope == Scope::member(id) { Vec::new() } else { crate::added::all(state, id)? };
            for c in counting {
                let through = Some(Subject::Member(c.by.clone()));
                let mut level = c.could.at(scope);
                if let Some(by) = state.get::<Member>(&c.by)?.filter(Member::is_agent) {
                    let now = [own(state, &by.id, scope)?.0.level, sponsor_of(state, &by, scope)?.0.level];
                    level = rule::narrowed(level, &now);
                }
                limit(Standing { level, inside: true }, Step { reason: Reason::AddedBy, level, through });
            }
            // What it keeps for itself, such as its inbox, is no place that others work in.
            if *scope != Scope::member(&agent.id) {
                let level = crate::policy::holds(state, scope)?.rule().agents;
                if level < Level::Manage {
                    limit(Standing { level, inside: true }, Step { reason: Reason::Policy, level, through: None });
                }
            }
        }
    }
    if let Some(audience) = &actor.audience {
        let unseen = if scope == audience { None } else { crate::reads::unseen_by(state, scope, audience)? };
        let level = if unseen.is_some() { Level::None } else { Level::Manage };
        limit(Standing { level, inside: true }, Step { reason: Reason::Audience, level, through: unseen.flatten() });
    }
    let made = match &actor.run {
        Some(run) if !actor.caps.is_empty() => state.get_raw(&made_in_run(run, scope))?.is_some(),
        _ => false,
    };
    for c in &actor.caps {
        // Nobody could list a place that the run made itself.
        let level = if made { Level::Manage } else { c.at(scope) };
        limit(Standing { level, inside: true }, Step { reason: Reason::Limit, level, through: None });
    }
    standing.level = rule::narrowed(standing.level, &limits);
    standing.inside &= standing.level > Level::None;
    Ok(Decided { standing, steps })
}

/// Reads what decides about `actor` at each of these places, because each trip to the database counts
/// where there are many.
pub(crate) fn ahead<'a>(
    state: &State,
    actor: &Actor,
    scopes: impl Iterator<Item = &'a Scope> + Clone,
) -> Result<(), Fault> {
    let mut keys = Vec::new();
    for s in scopes.clone() {
        keys.push(primary::<Place>(&s.0));
        keys.push(primary::<crate::policy::Policy>(&s.0));
    }
    let others = actor.asked_by.iter().chain(&actor.owner).chain(&actor.helps);
    for id in [&actor.member].into_iter().chain(others) {
        let to: Vec<Subject> = match role_of(state, id)? {
            rule::Role::Owner | rule::Role::Admin | rule::Role::Outsider => Vec::new(),
            _ => {
                let teams = teams_of(state, id)?;
                let few = teams.iter().filter(|_| teams.len() <= MANY).cloned().map(Subject::Team);
                few.chain([Subject::Member(id.clone())]).collect()
            }
        };
        for s in scopes.clone() {
            keys.push(crate::moderation::block_key(s, id));
            keys.extend(to.iter().map(|to| primary::<Grant>(&grant_key(s, to))));
        }
    }
    for some in keys.chunks(2000) {
        state.read_ahead(&mut some.iter())?;
    }
    Ok(())
}

/// Everything that `actor` may do at this moment, to limit later what they leave behind (CODE-18). A
/// place that is made afterwards is not in it, nor one that nobody described, unless `also` names it.
pub(crate) fn could(state: &State, actor: &Actor, also: &[Scope]) -> Result<Caps, Fault> {
    let mut all: BTreeSet<Scope> = state.list::<Place>(&())?.into_iter().map(|p| p.scope).collect();
    all.extend(also.iter().cloned());
    all.extend([Scope::org(), Scope::member(&actor.member)]);
    let mut can = Caps::only(Level::None);
    ahead(state, actor, all.iter())?;
    for scope in all {
        let level = decide(state, actor, &scope)?.standing.level;
        if level > Level::None {
            can.places.insert(scope, level);
        }
    }
    let anything = Caps::only(Level::Manage);
    can.operations = actor.caps.iter().fold(anything, |a, b| a.and(b)).operations;
    Ok(can)
}

/// Refuses someone who cannot act at all now, or whose token does not cover the operation.
pub(crate) fn may_run(state: &State, actor: &Actor, operation: &str) -> Result<(), Fault> {
    crate::closing::refuse_if_closing(state)?;
    let paused = |why: String| Err(Fault::refuse(RefusalCode::Forbidden, why));
    if let Some(m) = state.get::<Member>(&actor.member)?.filter(Member::is_agent) {
        if has_nobody(state, &m)? {
            return paused(format!(
                "{} is paused, because nobody answers for it. Someone who manages members can take that on.",
                m.name
            ));
        }
        if let Some(h) = crate::held::all(state, &m.id)?.first() {
            return paused(format!("{} is paused: {} Whoever answers for it can let it go on.", m.name, h.reason()));
        }
        if let Some(by) = held_by(state, &m)? {
            return paused(format!(
                "{} is paused, because {}, which added or changed it, is paused or gone. A person who manages the organization can take it over.",
                m.name, by.name
            ));
        }
        for c in crate::added::all(state, &m.id)? {
            if !c.could.allows(operation) {
                return paused(format!(
                    "{operation} is not among what whoever added or changed {} could do. A person who manages the organization can take it over.",
                    m.name
                ));
            }
        }
    }
    if actor.caps.iter().any(|c| !c.allows(operation)) {
        return Err(Fault::refuse(
            RefusalCode::Forbidden,
            format!("This access token or run is limited, and {operation} is not among what it may do."),
        ));
    }
    Ok(())
}

/// Refuses a change by a run that worked with untrusted content, unless its workflow lists the
/// operation for that case (FAC-14). However it is asked for: by an agent, by a command with the
/// run's token, or by Git.
pub(crate) fn may_change(state: &State, actor: &Actor, operation: &str) -> Result<(), Fault> {
    let Some(listed) = &actor.when_untrusted else { return Ok(()) };
    let untrusted = actor.untrusted
        || match &actor.run {
            Some(run) => state.get_raw(&untrusted_run(run))?.is_some(),
            None => false,
        };
    if rules::agents::may_use(true, true, untrusted, lists(listed, operation)) {
        return Ok(());
    }
    if listed.is_empty() {
        let why = "This has worked with something from outside that nobody accepted, so it can change nothing. A person can look at what it did and send that themselves.";
        return Err(Fault::refuse(RefusalCode::Forbidden, why));
    }
    Err(Fault::refuse(
        RefusalCode::Forbidden,
        format!(
            "This run has worked with something from outside that nobody accepted, and its workflow does not list {operation} for that case. Say what you would have done instead."
        ),
    )
    .with(serde_json::json!({ "when_untrusted": listed })))
}

/// Up to three people who can give access to a place, best known first: those who manage it, then
/// owners and administrators where they have a say.
pub(crate) fn who_can_give(state: &State, scope: &Scope) -> Result<Vec<Member>, Fault> {
    const ENOUGH: usize = 3;
    let mut found: Vec<Member> = Vec::new();
    let mut add = |m: Option<Member>| {
        if let Some(m) = m.filter(Member::is_active_person)
            && !found.iter().any(|f| f.id == m.id)
        {
            found.push(m);
        }
        found.len() >= ENOUGH
    };
    for g in state.list::<Grant>(&(&scope.0,))?.into_iter().filter(|g| g.level == Level::Manage) {
        match g.subject {
            Subject::Member(m) => {
                if add(state.get(&m)?) {
                    return Ok(found);
                }
            }
            Subject::Team(t) => {
                for x in everyone_in(state, &t)? {
                    if add(state.get(&x)?) {
                        return Ok(found);
                    }
                }
            }
        }
    }
    if visibility_of(state, scope)? != rule::Visibility::Sealed {
        for role in [rule::Role::Owner, rule::Role::Admin] {
            for m in state.by::<Member>("role", &(u64::from(u8::MAX - rule::rank(role)), false), None, ENOUGH)?.items {
                if add(Some(m)) {
                    return Ok(found);
                }
            }
        }
    }
    Ok(found)
}

/// The last time that someone took this access away from a member, whether from them, from a team
/// they are in, by taking them or their team out of a team, or them down from a role that had it.
pub(crate) fn taken_from(state: &State, member: &str, scope: &Scope, needs: Level) -> Result<Option<Taken>, Fault> {
    let me = Subject::Member(member.to_owned());
    let mut found = Vec::new();
    found.extend(state.get::<Taken>(&grant_key(scope, &me))?);
    if visibility_of(state, scope)? != rule::Visibility::Sealed {
        found.extend(state.get::<Taken>(&grant_key(&Scope::org(), &me))?);
    }
    let teams = teams_of(state, member)?;
    for t in teams.iter() {
        found.extend(state.get::<Taken>(&grant_key(scope, &Subject::Team(t.clone())))?);
    }
    found.retain(|t| t.had >= needs);
    for g in state.list::<Grant>(&(&scope.0, "team"))? {
        let Subject::Team(team) = &g.subject else { continue };
        if g.level < needs {
            continue;
        }
        // It came through this team, or through one that was inside it.
        for team in teams_inside(state, team)? {
            for from in teams.iter().map(|t| Subject::Team(t.clone())).chain([me.clone()]) {
                let out = state.get::<Taken>(&grant_key(&Scope::team(&team), &from))?;
                found.extend(out.filter(|t| t.out_of_team));
            }
        }
    }
    Ok(found.into_iter().max_by_key(|t| t.at))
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
    mirror!(
        ActionName,
        action,
        rule::Action,
        View,
        Comment,
        ViewTranscript,
        Edit,
        Approve,
        StartWorkflow,
        AnswerDecision,
        AcceptUntrusted,
        ChangeWorkflow,
        ManageSecrets,
        AllowSecret,
        ControlRuns,
        ChangeAccess,
        ChangeRules,
        CloseFlag,
        AcceptRuleChange
    );
    mirror!(VisibilityName, visibility, rule::Visibility, Public, Organization, Private, Sealed);

    pub mod level_map {
        use super::super::{BTreeMap, Places, Scope};
        use super::LevelName;
        use serde::{Deserialize, Serialize};
        pub fn serialize<S: serde::Serializer>(x: &Places, s: S) -> Result<S::Ok, S::Error> {
            x.iter().map(|(k, v)| (k, LevelName::from(*v))).collect::<BTreeMap<_, _>>().serialize(s)
        }
        pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Places, D::Error> {
            let named = BTreeMap::<Scope, LevelName>::deserialize(d)?;
            Ok(named.into_iter().map(|(k, v)| (k, v.into())).collect())
        }
    }
}
