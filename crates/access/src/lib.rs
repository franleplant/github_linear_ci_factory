//! Members, teams, access and tokens (ACC). What decides access is in `kernel::access`; this
//! is how people and agents change it.

use kernel::access::{Place, TeamMember, names};
use kernel::tx::Page;
use kernel::*;
use rules::access as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub fn register(r: Registry) -> Registry {
    r.query::<Me>()
        .query::<Members>()
        .command::<AddMember>()
        .query::<Teams>()
        .command::<CreateTeam>()
        .command::<GiveAccess>()
        .command::<AddToken>()
        .command::<RevokeToken>()
        .event::<MemberAdded>()
        .event::<TeamCreated>()
        .event::<AccessGiven>()
        .event::<TokenAdded>()
        .event::<TokenRevoked>()
}

/// Makes the first owner of a new organization. Refused once there is one.
pub fn found(tx: &mut Tx, owner: &str, token_hash: &str) -> Result<Member, Fault> {
    if !tx.list::<Member>(&(), None, 1)?.items.is_empty() {
        return Err(Fault::conflict("This organization already has an owner."));
    }
    let id = tx.new_id();
    let m = Member::new(id.clone(), owner.into(), MemberKind::Person, Role::Owner);
    tx.put(&m)?;
    let token = Token {
        hash: token_hash.into(),
        member: id.clone(),
        name: "First sign-in".into(),
        caps: vec![],
        expires: None,
    };
    tx.put(&token)?;
    tx.emit(&Scope::org(), &format!("member:{id}"), &MemberAdded { member: id })?;
    Ok(m)
}

#[derive(Serialize, JsonSchema)]
pub struct MemberAdded {
    pub member: String,
}
impl EventType for MemberAdded {
    const KIND: &'static str = "member.added";
    const ABOUT: &'static str = "Someone joined the organization, or an agent was created.";
}
#[derive(Serialize, JsonSchema)]
pub struct TeamCreated {
    pub team: String,
}
impl EventType for TeamCreated {
    const KIND: &'static str = "team.created";
    const ABOUT: &'static str = "A team was created.";
}
#[derive(Serialize, JsonSchema)]
pub struct AccessGiven {
    pub to: Subject,
    pub level: names::LevelName,
}
impl EventType for AccessGiven {
    const KIND: &'static str = "access.given";
    const ABOUT: &'static str = "A member or team was given a new access level to a place, higher or lower.";
}
#[derive(Serialize, JsonSchema)]
pub struct TokenAdded {}
impl EventType for TokenAdded {
    const KIND: &'static str = "token.added";
    const ABOUT: &'static str = "A member created an access token.";
}
#[derive(Serialize, JsonSchema)]
pub struct TokenRevoked {}
impl EventType for TokenRevoked {
    const KIND: &'static str = "token.revoked";
    const ABOUT: &'static str = "An access token was revoked.";
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Nothing {}

/// A page of a list.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Paging {
    /// The `next` value of the page before.
    #[serde(default)]
    pub after: Option<String>,
}

pub struct Me;
impl Operation for Me {
    const NAME: &'static str = "access.me";
    const TITLE: &'static str = "Who am I";
    const ABOUT: &'static str = "The member you are signed in as.";
    type In = Nothing;
    type Out = Member;
}
impl Query for Me {
    fn run(view: &View, _: Nothing) -> Result<Member, Fault> {
        view.get(&view.actor().member)?.ok_or_else(|| Fault::refuse(op::RefusalCode::SignIn, "Sign in to do this."))
    }
}

pub struct Members;
impl Operation for Members {
    const NAME: &'static str = "access.members";
    const TITLE: &'static str = "Members";
    const ABOUT: &'static str = "Everyone in the organization, people and agents.";
    type In = Paging;
    type Out = Page<Member>;
}
impl Query for Members {
    fn run(view: &View, i: Paging) -> Result<Page<Member>, Fault> {
        view.list(&(), i.after.as_deref(), 100)
    }
}

pub struct AddMember;
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AddMemberIn {
    pub name: String,
    pub kind: MemberKind,
    /// `member` if left out. Only an owner can appoint owners and administrators.
    #[serde(default)]
    pub role: Option<names::RoleName>,
    /// The person or team accountable for an agent. You, if left out.
    #[serde(default)]
    pub sponsor: Option<Subject>,
}
impl Operation for AddMember {
    const NAME: &'static str = "access.add_member";
    const TITLE: &'static str = "Add member";
    const ABOUT: &'static str = "Adds a person, or an agent with a sponsor, to the organization.";
    type In = AddMemberIn;
    type Out = Member;
}
impl Command for AddMember {
    fn run(tx: &mut Tx, i: AddMemberIn) -> Result<Member, Fault> {
        let name = named(&i.name)?;
        tx.require(&Scope::org(), Level::Manage)?;
        let role: Role = i.role.unwrap_or(names::RoleName::Member).into();
        let me = tx.get::<Member>(&tx.actor().member.clone())?;
        let mine = me.as_ref().map_or(Role::Outsider, |m| m.role);
        if !rule::may_set_role(mine, me.as_ref().is_some_and(Member::is_agent), false, Role::Outsider, role) {
            return Err(Fault::refuse(
                op::RefusalCode::Forbidden,
                "Only an owner can appoint owners and administrators.",
            ));
        }
        let mut m = Member::new(tx.new_id(), name, i.kind, role);
        m.created_by = me.map(|m| m.id);
        if m.is_agent() {
            let sponsor = i.sponsor.unwrap_or_else(|| Subject::Member(tx.actor().member.clone()));
            m.sponsor = Some(sponsor);
            if tx.is_paused(&m)? {
                return Err(Fault::invalid(
                    "An agent's sponsor has to be a person in the organization, or a team with a person in it.",
                ));
            }
        }
        tx.put(&m)?;
        tx.emit(&Scope::org(), &format!("member:{}", m.id), &MemberAdded { member: m.id.clone() })?;
        Ok(m)
    }
}

pub struct Teams;
impl Operation for Teams {
    const NAME: &'static str = "access.teams";
    const TITLE: &'static str = "Teams";
    const ABOUT: &'static str = "The teams you can see.";
    type In = Paging;
    type Out = Page<Place>;
}
impl Query for Teams {
    fn run(view: &View, i: Paging) -> Result<Page<Place>, Fault> {
        let mut page: Page<Place> = view.list(&(), i.after.as_deref(), 100)?;
        page.items.retain(|p| p.scope.0.starts_with("team:"));
        Ok(page)
    }
}

pub struct CreateTeam;
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateTeamIn {
    pub name: String,
    /// Short lower-case name used in addresses, such as `core`. Cannot be changed.
    pub handle: String,
    /// Who can read it without being invited. `organization` if left out.
    #[serde(default)]
    pub visibility: Option<names::VisibilityName>,
}
impl Operation for CreateTeam {
    const NAME: &'static str = "access.create_team";
    const TITLE: &'static str = "Create team";
    const ABOUT: &'static str = "Creates a team, with you managing it.";
    type In = CreateTeamIn;
    type Out = Place;
}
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
            return Err(Fault::conflict("There is already a team with this handle."));
        }
        let place = Place {
            scope: scope.clone(),
            name,
            visibility: i.visibility.unwrap_or(names::VisibilityName::Organization).into(),
        };
        let me = tx.actor().member.clone();
        // The creator cannot manage a place that does not exist yet.
        tx.as_system("a new team is managed by whoever created it", |tx| {
            tx.put(&place)?;
            tx.put(&TeamMember { team: i.handle.clone(), member: me.clone() })?;
            let members = Subject::Team(i.handle.clone());
            tx.put(&Grant { scope: scope.clone(), subject: members, level: Level::Write })?;
            tx.put(&Grant { scope: scope.clone(), subject: Subject::Member(me), level: Level::Manage })
        })?;
        tx.emit(&scope, &scope.0, &TeamCreated { team: i.handle })?;
        Ok(place)
    }
}

pub struct GiveAccess;
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GiveAccessIn {
    pub place: Scope,
    pub to: Subject,
    /// `none` takes access away.
    pub level: names::LevelName,
}
impl Operation for GiveAccess {
    const NAME: &'static str = "access.give";
    const TITLE: &'static str = "Give access";
    const ABOUT: &'static str = "Sets what a member or team can do in a team, repository or channel.";
    const DESTRUCTIVE: bool = true;
    type In = GiveAccessIn;
    type Out = Grant;
}
impl Command for GiveAccess {
    fn run(tx: &mut Tx, i: GiveAccessIn) -> Result<Grant, Fault> {
        tx.require(&i.place, Level::Manage)?;
        if tx.get::<Place>(&i.place.0)?.is_none() {
            return Err(Fault::not_found("such place"));
        }
        let g = Grant { scope: i.place, subject: i.to, level: i.level.into() };
        may_give(tx, &g)?;
        tx.put(&g)?;
        tx.emit(&g.scope, &g.scope.0, &AccessGiven { to: g.subject.clone(), level: i.level })?;
        Ok(g)
    }
}

/// Whether the actor may make this change to who has access (ACC-12).
fn may_give(tx: &Tx, g: &Grant) -> Result<(), Fault> {
    let me = tx.actor().member.clone();
    let agent = tx.get::<Member>(&me)?.is_some_and(|m| m.is_agent());
    let to_itself = match &g.subject {
        Subject::Member(m) if *m == me => true,
        Subject::Member(m) => tx.get::<Member>(m)?.is_some_and(|m| m.is_agent() && m.created_by.as_ref() == Some(&me)),
        Subject::Team(t) => tx.is_taken::<TeamMember>(&(t.clone(), me))?,
    };
    let giving = rule::Giving {
        giver: tx.level(&g.scope)?,
        giver_is_agent: agent,
        to_itself,
        before: tx.get::<Grant>(&g.key())?.map_or(Level::None, |g| g.level),
        after: g.level,
    };
    match rule::may_give(giving) {
        Ok(()) => Ok(()),
        Err(rule::NotGiven::NeedsManage) => tx.require(&g.scope, Level::Manage),
        Err(rule::NotGiven::AgentRaisingItself) => Err(Fault::refuse(
            op::RefusalCode::Forbidden,
            "An agent cannot give more access to itself, to a team it is in, or to an agent it created. Ask a person who manages this place.",
        )),
    }
}

pub struct AddToken;
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AddTokenIn {
    pub name: String,
    /// SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes. Whoever makes
    /// the token keeps the secret; Plumbline never sees it.
    pub hash: String,
    /// The member it signs in as: you, or an agent you sponsor. You, if left out.
    #[serde(default)]
    pub member: Option<String>,
    #[serde(default)]
    pub caps: Option<Caps>,
    /// Milliseconds since 1970.
    #[serde(default)]
    pub expires: Option<u64>,
}
impl Operation for AddToken {
    const NAME: &'static str = "access.add_token";
    const TITLE: &'static str = "Create access token";
    const ABOUT: &'static str = "Creates a token for signing in from a program, limited to what you choose.";
    type In = AddTokenIn;
    type Out = Token;
}
impl Command for AddToken {
    fn run(tx: &mut Tx, i: AddTokenIn) -> Result<Token, Fault> {
        let name = named(&i.name)?;
        let hexadecimal = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
        if i.hash.len() != 64 || !i.hash.chars().all(hexadecimal) {
            return Err(Fault::invalid("The hash is not a SHA-256 in lower-case hexadecimal."));
        }
        if tx.is_taken::<Token>(&i.hash)? {
            return Err(Fault::conflict("This token already exists."));
        }
        let me = tx.actor().clone();
        if me.asked_by.is_some() || me.run.is_some() {
            return Err(Fault::refuse(
                op::RefusalCode::Forbidden,
                "A run cannot create access tokens that outlive it.",
            ));
        }
        let member = i.member.unwrap_or_else(|| me.member.clone());
        if member != me.member {
            let agent: Option<Member> = tx.get(&member)?;
            if agent.is_none_or(|a| a.sponsor != Some(Subject::Member(me.member.clone()))) {
                return Err(Fault::refuse(
                    op::RefusalCode::Forbidden,
                    "You can create tokens for yourself and for agents you sponsor.",
                ));
            }
        }
        tx.require(&Scope::member(&me.member), Level::Write)?;
        let mut caps = me.caps;
        caps.extend(i.caps);
        let t = Token { hash: i.hash, member: member.clone(), name, caps, expires: i.expires };
        tx.as_system("checked above: the member is the actor or an agent they sponsor", |tx| tx.put(&t))?;
        tx.emit(&Scope::member(&member), &format!("member:{member}"), &TokenAdded {})?;
        Ok(t)
    }
}

pub struct RevokeToken;
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RevokeTokenIn {
    pub hash: String,
}
impl Operation for RevokeToken {
    const NAME: &'static str = "access.revoke_token";
    const TITLE: &'static str = "Revoke access token";
    const ABOUT: &'static str = "Stops an access token from working, at once.";
    const DESTRUCTIVE: bool = true;
    type In = RevokeTokenIn;
    type Out = Nothing;
}
impl Command for RevokeToken {
    fn run(tx: &mut Tx, i: RevokeTokenIn) -> Result<Nothing, Fault> {
        let t: Token = tx.get(&i.hash)?.ok_or_else(|| Fault::not_found("such token"))?;
        tx.remove(&t)?;
        tx.emit(&Scope::member(&t.member), &format!("member:{}", t.member), &TokenRevoked {})?;
        Ok(Nothing {})
    }
}

fn named(name: &str) -> Result<String, Fault> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 200 {
        return Err(Fault::invalid("A name has 1 to 200 characters."));
    }
    Ok(name.to_owned())
}
