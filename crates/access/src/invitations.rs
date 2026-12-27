use crate::account::model::{Mail, send};
use crate::groups;
use crate::members::check_role;
use crate::model::*;
use crate::teams::{forget, remember};
use kernel::access::{Place, TeamMember, names};
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

const DAY: u64 = 24 * 60 * 60 * 1000;

operation!(Invitations: Paging => Page<Invitation>, "access.invitations", "Invitations", "Open invitations you can withdraw.");
impl Query for Invitations {
    fn run(view: &View, i: Paging) -> Result<Page<Invitation>, Fault> {
        let mut page: Page<Invitation> = view.list(&(), i.after.as_deref(), 100)?;
        let mut mine = Vec::new();
        for i in page.items {
            if i.expires > view.now() && view.level(&i.scope())? >= Level::Manage {
                mine.push(i);
            }
        }
        page.items = mine;
        Ok(page)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct InviteIn {
    /// Only someone who has shown that this address is theirs can accept.
    #[serde(default)]
    pub email: Option<String>,
    /// To make a link that works for whoever has it: the SHA-256, in lower-case hexadecimal, of a
    /// random secret of at least 32 bytes that goes in the link.
    #[serde(default)]
    pub hash: Option<String>,
    /// `member` if left out. A guest sees only what they are invited to.
    #[serde(default)]
    pub role: Option<names::RoleName>,
    /// A team, repository or channel they can use once they join.
    #[serde(default)]
    pub place: Option<Scope>,
    /// What they can do there. `read` if left out.
    #[serde(default)]
    pub level: Option<names::LevelName>,
    /// How long it stays open. 7 if left out, 30 at most.
    #[serde(default)]
    pub days: Option<u64>,
}
operation!(Invite: InviteIn => Invitation, "access.invite", "Invite", "Invites a person to the organization by email, by a link, or both. Whoever manages a place can invite guests to it.");
impl Command for Invite {
    fn run(tx: &mut Tx, i: InviteIn) -> Result<Invitation, Fault> {
        let email = i.email.map(|e| e.trim().to_lowercase()).filter(|e| !e.is_empty());
        if email.is_none() && i.hash.is_none() {
            return Err(Fault::invalid("Give an email address, or the hash of a secret for a link."));
        }
        if email.as_ref().is_some_and(|e| !is_email(e)) {
            return Err(Fault::invalid("This is not an email address. Write one such as name@example.com."));
        }
        if i.hash.as_ref().is_some_and(|h| !is_hash(h)) {
            return Err(Fault::invalid("Give the hash as a SHA-256 in lower-case hexadecimal."));
        }
        let days = i.days.unwrap_or(7);
        if !(1..=30).contains(&days) {
            return Err(Fault::invalid("An invitation is open for 1 to 30 days."));
        }
        let role: Role = i.role.unwrap_or(names::RoleName::Member).into();
        if role == Role::Outsider {
            return Err(Fault::invalid("Invite someone as a guest, member, administrator or owner."));
        }
        if let Some(p) = &i.place {
            if tx.get::<Place>(&p.0)?.is_none() {
                return Err(Fault::not_found("such place"));
            }
            tx.allow(Action::ChangeAccess, p)?;
        }
        if role != Role::Guest {
            check_role(tx, me(tx)?.as_ref(), None, role)?;
        } else if i.place.is_none() {
            return Err(Fault::invalid("Say which team, repository or channel the guest is invited to."));
        }
        if role == Role::Guest && i.level == Some(names::LevelName::Manage) {
            return Err(Fault::invalid(GUEST));
        }
        let level = i.level.unwrap_or(names::LevelName::Read).into();
        let v = Invitation {
            id: tx.new_id(),
            email,
            hash: i.hash,
            role,
            place: i.place,
            level,
            by: tx.actor().author(),
            expires: tx.now() + days * DAY,
        };
        tx.put(&v)?;
        if let Some(to) = &v.email {
            let name = tx.as_system("they are invited to it", |v| {
                Ok(v.list::<Organization>(&(), None, 1)?.items.into_iter().next().map(|o| o.name))
            })?;
            let org = tx.realm().to_owned();
            let name = name.unwrap_or_else(|| org.clone());
            let by = me(tx)?.map(|m| m.name).unwrap_or_default();
            // Whoever invites to a place can see it.
            let team = match &v.place {
                Some(p) if p.0.starts_with("team:") => tx.get::<Place>(&p.0)?.map(|p| p.name),
                _ => None,
            };
            send(tx, to, Mail::Invitation { org, name, by, team, invitation: v.id.clone() })?;
        }
        tx.emit(&v.scope(), &format!("invitation:{}", v.id), &Invited { invitation: v.id.clone(), role: role.into() })?;
        Ok(v)
    }
}
pub fn is_email(e: &str) -> bool {
    e.len() <= 254
        && !e.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | ',' | ';' | '"'))
        && e.rsplit_once('@').is_some_and(|(a, d)| {
            !a.is_empty() && d.contains('.') && !d.starts_with('.') && !d.ends_with('.') && !d.contains("..")
        })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichInvitation {
    pub invitation: String,
}
operation!(Withdraw: WhichInvitation => Nothing, "access.withdraw_invitation", "Withdraw invitation", "Stops an invitation from being accepted.", DESTRUCTIVE);
impl Command for Withdraw {
    fn run(tx: &mut Tx, i: WhichInvitation) -> Result<Nothing, Fault> {
        let v: Invitation = tx.get(&i.invitation)?.ok_or_else(|| Fault::not_found("such invitation"))?;
        tx.remove(&v)?;
        tx.emit(&v.scope(), &format!("invitation:{}", v.id), &InvitationWithdrawn { invitation: v.id.clone() })?;
        Ok(Nothing {})
    }
}

/// Someone with an account who wants to join.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Joining {
    pub account: String,
    pub name: String,
    /// Addresses they have shown to be theirs, in lower case.
    pub emails: Vec<String>,
    /// SHA-256 of the secret in the link they followed.
    pub hash: Option<String>,
    /// The invitation, where they followed one sent by email.
    pub invitation: Option<String>,
}

/// Accepts an invitation, as the system. Someone who was here before gets their old membership
/// back. Who invited them has to be able to still.
pub fn accept(tx: &mut Tx, j: &Joining) -> Result<Member, Fault> {
    let gone = || Fault::not_found("open invitation for you");
    let found = match (&j.hash, &j.invitation) {
        (Some(h), _) => tx.by::<Invitation>("hash", &(h,), None, 1)?.items.into_iter().next(),
        (None, Some(id)) => {
            let mine = |v: &Invitation| v.email.as_ref().is_some_and(|e| j.emails.contains(e));
            tx.get::<Invitation>(id)?.filter(mine)
        }
        (None, None) => None,
    };
    let v = found.filter(|v| v.expires > tx.now()).ok_or_else(gone)?;
    let by = Actor::member(&v.by.member, "system");
    let still = tx.explain(&by, &v.scope())?.standing.level >= Level::Manage;
    let owner_still = !matches!(v.role, Role::Owner | Role::Admin)
        || tx.get::<Member>(&v.by.member)?.is_some_and(|m| m.active && m.role == Role::Owner);
    if !still || !owner_still {
        return Err(Fault::conflict("Whoever invited you can no longer do so. Ask for a new invitation."));
    }
    let before = tx.by::<Member>("account", &(&j.account,), None, 1)?.items.into_iter().next();
    let member = match before {
        Some(m) if m.active && m.role != Role::Outsider && v.place.is_none() => {
            return Err(Fault::conflict("You are already in this organization."));
        }
        // An invitation gives, and never takes away.
        Some(m) if m.active && rules::access::rank(m.role) >= rules::access::rank(v.role) => m,
        Some(m) => Member { role: v.role, active: true, name: named(&j.name)?, ..m },
        None => {
            let m = Member::new(tx.new_id(), named(&j.name)?, MemberKind::Person, v.role);
            Member { account: Some(j.account.clone()), ..m }
        }
    };
    tx.put(&member)?;
    forget(tx, &Scope::org(), &member.id)?;
    let joins = match v.place.as_ref().and_then(|p| p.0.strip_prefix("team:")) {
        Some(team) if member.role != Role::Guest && v.level >= Level::Write => join_team(tx, team, &member.id)?,
        _ => false,
    };
    // What everyone in the team can do there comes with being in it.
    if let Some(place) = v.place.as_ref().filter(|_| !joins || v.level > Level::Write) {
        let to = Subject::Member(member.id.clone());
        let now = tx.list::<Grant>(&(&place.0, "member", &member.id), None, 1)?.items.first().map(|g| g.level);
        if now.is_none_or(|l| l < v.level) {
            tx.put(&Grant { scope: place.clone(), subject: to.clone(), level: v.level })?;
            remember(tx, (place, &to), (now.unwrap_or(Level::None), v.level), false, None)?;
        }
    }
    tx.remove(&v)?;
    let e = InvitationAccepted { invitation: v.id.clone(), member: member.id.clone() };
    tx.emit(&v.scope(), &format!("invitation:{}", v.id), &e)?;
    tx.emit(&Scope::org(), &subject(&member.id), &MemberAdded { member: member.id.clone() })?;
    Ok(member)
}
/// Whoever is invited to work in a team is in it, and so in its channels and wherever else it was
/// given access. Says whether they are. Where the identity provider decides who is in the team, they
/// only get access to it.
fn join_team(tx: &mut Tx, team: &str, member: &str) -> Result<bool, Fault> {
    let place = Scope::team(team);
    let writes = tx.list::<Grant>(&(&place.0, "team", team), None, 1)?.items.first().map(|g| g.level);
    let t = TeamMember { team: team.to_owned(), member: member.to_owned() };
    if tx.get::<TeamMember>(&t.key())?.is_none() {
        if groups::followed(tx, team)?.is_some() {
            return Ok(false);
        }
        tx.put(&t)?;
        forget(tx, &place, member)?;
        tx.emit(&place, &place.0, &TeamJoined { team: t.team, member: t.member })?;
    }
    Ok(writes.is_some_and(|l| l >= Level::Write))
}
