use kernel::access::names;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Declares an operation. What it does is the `Query` or `Command` beside it.
macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $extra:ident)*) => {
        pub struct $name;
        impl kernel::Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            $(const $extra: bool = true;)*
            type In = $in;
            type Out = $out;
        }
    };
}
pub(crate) use operation;

macro_rules! events {
    ($($name:ident $kind:literal $about:literal { $($f:ident: $t:ty),* })+) => {$(
        #[derive(Serialize, JsonSchema)]
        pub struct $name { $(pub $f: $t),* }
        impl EventType for $name {
            const KIND: &'static str = $kind;
            const ABOUT: &'static str = $about;
            const AUDITED: bool = true;
        }
    )+};
}
events! {
    MemberAdded "member.added" "Someone joined the organization, or an agent was created." { member: String }
    MemberChanged "member.changed" "A member's name, description or picture changed." { member: String }
    MemberRemoved "member.removed" "Someone left the organization or was removed from it." { member: String, paused_agents: u64 }
    RoleChanged "member.role_changed" "A member was given another role in the organization." { member: String, from: names::RoleName, to: names::RoleName }
    SponsorChanged "agent.sponsor_changed" "Someone else became accountable for an agent." { agent: String, sponsor: Subject, with_all_of: Option<String> }
    AgentsHandedOver "agents.handed_over" "All agents of someone went to another person or a team, who answers for them now." { from: String, to: Subject, agents: u64 }
    OrganizationChanged "organization.changed" "A setting of the whole organization changed." { trusts_members: bool }
    OrganizationClosed "organization.closed" "An owner deleted the organization. It can be restored until a set time." { until: u64 }
    OrganizationRestored "organization.restored" "An owner restored the organization." {}
    SingleSignOnChanged "organization.single_sign_on_changed" "How members sign in through the identity provider changed." { on: bool, required: bool }
    ProvisioningChanged "organization.provisioning_changed" "Whether the identity provider can add and remove members changed." { on: bool }
    TeamCreated "team.created" "A team was created." { team: String }
    TeamChanged "team.changed" "A team's name or visibility changed." { team: String, visibility: names::VisibilityName }
    TeamJoined "team.joined" "A member was added to a team." { team: String, member: String }
    TeamLeft "team.left" "A member left a team or was taken out of it." { team: String, member: String }
    TeamFollowsGroup "team.follows_group" "A team began to follow a group of the identity provider, or stopped." { team: String, group: Option<String> }
    TeamPlaced "team.placed" "A team was put inside another, and has what that one was given." { team: String, inside: String }
    TeamTakenOut "team.taken_out" "A team was taken out of the one it was inside of." { team: String, out_of: String }
    AccessGiven "access.given" "A member or team was given a new access level to a place, higher or lower." { to: Subject, level: names::LevelName }
    Invited "invitation.sent" "Someone was invited to the organization." { invitation: String, role: names::RoleName }
    InvitationWithdrawn "invitation.withdrawn" "An invitation was withdrawn." { invitation: String }
    InvitationAccepted "invitation.accepted" "Someone accepted an invitation." { invitation: String, member: String }
    TokenAdded "token.added" "A member created an access token." { client: String }
    TokenKept "token.kept" "Someone let an access token work longer." { client: String, until: u64 }
    TokenMayEnd "token.may_end" "Someone decided that an access token may run out." { client: String }
    TokenRevoked "token.revoked" "An access token was revoked." { client: String }
    ReviewRulesChanged "organization.access_review_changed" "When access is reviewed changed, or what follows if nobody confirms it." { every_days: u32, ends: bool }
    ReviewStarted "access_review.started" "A review of who and what has access started." { review: String }
    ReviewAnswered "access_review.answered" "Someone confirmed access in a review, or ended it." { review: String, thing: String, kept: bool }
    ReviewOver "access_review.over" "A review of access is over." { review: String, unanswered: u64, lapsed: u64 }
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

/// What members say about themselves and their agents. Kept apart from [`Member`], which is read
/// for every access check.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Profile {
    pub member: String,
    pub about: String,
    /// A PNG, JPEG or WebP image as a `data:` address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    pub origin: Origin,
}
impl Record for Profile {
    const TABLE: &'static str = "profile";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.member.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}

/// That a member has a picture, and which. Small enough to read for every member at once.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pictured {
    pub member: String,
    /// The start of its SHA-256, so that whoever has shown it knows when it changed.
    pub hash: String,
}
impl Record for Pictured {
    const TABLE: &'static str = "pictured";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.member.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// An open invitation to join. It works for whoever has its secret, or has shown that the email
/// address is theirs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Invitation {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// SHA-256 of the secret in its link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    #[serde(with = "names::role")]
    #[schemars(with = "names::RoleName")]
    pub role: Role,
    /// What they can also do once they join.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Scope>,
    #[serde(with = "names::level")]
    #[schemars(with = "names::LevelName")]
    pub level: Level,
    pub by: kernel::Author,
    /// Milliseconds since 1970.
    pub expires: u64,
}
impl Record for Invitation {
    const TABLE: &'static str = "invitation";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    /// Those who manage what it opens can see and withdraw it.
    fn scope(&self) -> Scope {
        self.place.clone().unwrap_or_else(Scope::org)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        self.hash.iter().map(|h| index("hash", (h,))).collect()
    }
}

pub fn subject(member: &str) -> String {
    format!("member:{member}")
}

pub(crate) fn forbidden(message: &str) -> Fault {
    Fault::refuse(op::RefusalCode::Forbidden, message)
}

pub(crate) fn named(name: &str) -> Result<String, Fault> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 200 {
        return Err(Fault::invalid("A name has 1 to 200 characters."));
    }
    Ok(name.to_owned())
}

/// A SHA-256 the way it is written everywhere here.
pub(crate) fn is_hash(h: &str) -> bool {
    h.len() == 64 && h.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

/// The member asking, if they are one.
pub(crate) fn me(view: &View) -> Result<Option<Member>, Fault> {
    let id = view.actor().member.clone();
    view.as_system("their own", |v| v.get(&id))
}
pub(crate) const GUEST: &str =
    "A guest can read or write where they are invited, and not manage. Give write access, or make them a member first.";
/// Whether an agent created this one, or is this one. It cannot raise either (ACC-12).
pub(crate) fn is_own(agent: &Member, other: &Member) -> bool {
    other.id == agent.id || (other.is_agent() && other.created_by.as_ref() == Some(&agent.id))
}
