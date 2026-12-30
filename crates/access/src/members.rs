use crate::handing;
use crate::model::*;
use crate::teams::{Managers, reason, remember};
use crate::tokens;
use kernel::access::{TeamMember, names};
use kernel::tx::Page;
use kernel::*;
use rules::access as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Short names used in addresses.
pub struct Handle;
impl Handle {
    pub fn fits(h: &str) -> bool {
        (1..=40).contains(&h.len())
            && h.starts_with(|c: char| c.is_ascii_lowercase())
            && h.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    }
}

/// Makes the first owner of a new organization. Refused once there is one.
pub fn found(tx: &mut Tx, organization: &str, owner: &str, how: Founder) -> Result<Member, Fault> {
    if !tx.list::<Member>(&(), None, 1)?.items.is_empty() {
        return Err(Fault::conflict("This organization already has an owner."));
    }
    let id = tx.new_id();
    tx.put(&Organization { id, name: named(organization)?, trusts_members: false })?;
    let mut m = Member::new(tx.new_id(), named(owner)?, MemberKind::Person, Role::Owner);
    match how {
        Founder::Account(a) => m.account = Some(a),
        Founder::Token(hash) => {
            let t = Token {
                hash,
                member: m.id.clone(),
                name: "First sign-in".into(),
                caps: vec![],
                expires: None,
                created: tx.now(),
                last_used: None,
                made_by: None,
                for_run: None,
                connection: None,
                may_end: false,
            };
            tx.put(&Client { id: t.client(), name: t.name.clone(), member: m.id.clone() })?;
            tx.put(&t)?;
        }
    }
    tx.put(&m)?;
    tx.emit(&Scope::org(), &subject(&m.id), &MemberAdded { member: m.id.clone() })?;
    Ok(m)
}
/// How the first owner signs in.
pub enum Founder {
    Account(String),
    /// The SHA-256 of an access token.
    Token(String),
}

operation!(Me: Nothing => Member, "access.me", "Who am I", "The member you are signed in as.");
impl Query for Me {
    fn run(view: &View, _: Nothing) -> Result<Member, Fault> {
        me(view)?
            .filter(|m| m.active && m.role != Role::Outsider)
            .ok_or_else(|| Fault::refuse(op::RefusalCode::SignIn, "Sign in to do this."))
    }
}

/// The agents here that whoever asks may know of.
pub fn agents(view: &View) -> Result<Vec<String>, Fault> {
    let circle = circle(view)?;
    let all = view.as_system("filtered below", |v| v.list::<Member>(&(), None, usize::MAX))?.items;
    let known = |m: &Member| circle.as_ref().is_none_or(|c| c.contains(&m.id));
    Ok(all.into_iter().filter(|m| m.active && m.is_agent() && known(m)).map(|m| m.id).collect())
}

/// The members someone may know of, or `None` for all. Members see each other. A guest sees those
/// who can write where the guest was invited. Anyone sees those who can write to something public.
fn circle(view: &View) -> Result<Option<BTreeSet<String>>, Fault> {
    if view.level(&Scope::org())? >= Level::Read {
        return Ok(None);
    }
    let me = view.actor().member.clone();
    view.as_system("only who shares a place with them is told", |v| {
        let mut places = BTreeSet::new();
        for p in v.by::<kernel::Place>("public", &(), None, usize::MAX)?.items {
            // Policy may keep it from being public for now.
            if v.seen(&p.scope)? == Visibility::Public {
                places.insert(p.scope);
            }
        }
        let mut subjects = vec![Subject::Member(me.clone())];
        subjects.extend(v.teams_of(&me)?.into_iter().map(Subject::Team));
        for s in subjects {
            places.extend(grants_of(v, &s)?.into_iter().map(|g| g.scope));
        }
        let mut known = BTreeSet::from([me]);
        for p in places {
            for g in v.list::<Grant>(&(&p.0,), None, usize::MAX)?.items {
                match g.subject {
                    _ if g.level < Level::Write => {}
                    Subject::Member(m) => drop(known.insert(m)),
                    Subject::Team(t) => {
                        known.extend(v.everyone_in(&t)?);
                    }
                }
            }
        }
        Ok(Some(known))
    })
}
/// Who last said what someone may do in a place.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GivenBy {
    pub place: Scope,
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
}
/// How far back in the changes of one place is looked for who gave access.
const LOOKS_BACK: usize = 200;
fn given(view: &View, member: &str, access: &[Grant]) -> Result<Vec<GivenBy>, Fault> {
    let to = serde_json::to_value(Subject::Member(member.into()))?;
    let mut all = Vec::new();
    for g in access {
        let seen = view.history(&g.scope.0, None, LOOKS_BACK)?;
        let last = seen.into_iter().find(|h| h.event.kind == "access.given" && h.event.data["to"] == to);
        all.extend(last.map(|h| GivenBy { place: g.scope.clone(), by: h.actor.author(), at: h.at }));
    }
    Ok(all)
}
fn grants_of(view: &View, who: &Subject) -> Result<Vec<Grant>, Fault> {
    let mut all = view.by::<Grant>("subject", &who.parts(), None, usize::MAX)?.items;
    all.retain(|g| g.level > Level::None);
    Ok(all)
}
pub(crate) fn known(view: &View, id: &str) -> Result<Member, Fault> {
    let m = view.as_system("filtered below", |v| v.get::<Member>(&id.to_owned()))?;
    let public = |m: &Member| {
        // Outsiders are on record only because they took part in something public.
        Ok::<_, Fault>(m.role == Role::Outsider && !view.actor().member.is_empty() && m.active)
    };
    match m {
        Some(m) if public(&m)? || circle(view)?.is_none_or(|c| c.contains(&m.id)) => Ok(m),
        _ => Err(Fault::not_found("such member")),
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MembersIn {
    /// The `next` value of the page before.
    #[serde(default)]
    pub after: Option<String>,
    /// Those who left as well.
    #[serde(default)]
    pub left: bool,
    /// How many to look through for one page. 200 if left out, 10,000 at most.
    #[serde(default)]
    pub limit: Option<usize>,
}
operation!(Members: MembersIn => Page<Member>, "access.members", "Members", "Everyone in the organization, people and agents. A guest sees those they share a place with.");
impl Query for Members {
    fn run(view: &View, i: MembersIn) -> Result<Page<Member>, Fault> {
        let circle = circle(view)?;
        let limit = i.limit.unwrap_or(200).clamp(1, 10_000);
        let mut page = view.as_system("filtered below", |v| v.list::<Member>(&(), i.after.as_deref(), limit))?;
        page.items.retain(|m| {
            (i.left || m.active) && m.role != Role::Outsider && circle.as_ref().is_none_or(|c| c.contains(&m.id))
        });
        Ok(page)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichMember {
    pub member: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MemberPage {
    pub member: Member,
    pub about: String,
    /// The agent can do nothing until someone becomes its sponsor.
    pub paused: bool,
    /// The teams they are in that you can see.
    pub teams: Vec<String>,
    /// What they were given, where you can see it.
    pub access: Vec<Grant>,
    /// Who gave them that, where it is still found among the latest changes of the place.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub given: Vec<GivenBy>,
    /// Who took away what their role gave them, and why, for themselves and those who manage members.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken: Option<Taken>,
    /// The agents they answer for.
    pub sponsors: Vec<Member>,
    /// The agents that went from them to someone else together, the latest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub handed_on: Vec<handing::HandedOn>,
    /// What you can do here.
    pub can: MemberCan,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MemberCan {
    pub edit: bool,
    pub change_role: bool,
    pub remove: bool,
    pub sponsor: bool,
}
operation!(Get: WhichMember => MemberPage, "access.member", "Member", "One member: their profile, teams, access, and the agents they answer for.");
impl Query for Get {
    fn run(view: &View, i: WhichMember) -> Result<MemberPage, Fault> {
        let member = known(view, &i.member)?;
        let teams: Vec<TeamMember> = view.by::<TeamMember>("member", &(&member.id,), None, usize::MAX)?.items;
        let access = grants_of(view, &Subject::Member(member.id.clone()))?;
        let about = view.as_system("the member is known to them", |v| v.get::<Profile>(&member.id))?;
        let mine = me(view)?;
        let actor = mine.as_ref();
        let may_know = actor.is_some_and(|a| a.id == member.id) || view.level(&Scope::org())? >= Level::Manage;
        let taken = if may_know { view.taken_from(&member.id, &Scope::org(), Level::Read)? } else { None };
        Ok(MemberPage {
            given: given(view, &member.id, &access)?,
            taken,
            about: about.map(|p| p.about).unwrap_or_default(),
            paused: member.active && view.is_paused(&member)?,
            teams: teams.into_iter().map(|t| t.team).collect(),
            access,
            sponsors: view.by::<Member>("sponsor", &("member", &member.id), None, 1000)?.items,
            handed_on: handing::of(view, &member.id)?,
            can: MemberCan {
                edit: member.active && may_edit(view, actor, &member)?,
                change_role: member.active && may_set(view, actor, &member, member.role)?,
                remove: member.active
                    && (actor.is_some_and(|a| a.id == member.id) || may_set(view, actor, &member, Role::Outsider)?),
                sponsor: member.active
                    && match actor {
                        Some(a) => may_sponsor(view, a, &member, &Subject::Member(a.id.clone()))?,
                        None => false,
                    },
            },
            member,
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhoIs {
    pub name: String,
    pub kind: MemberKind,
    pub active: bool,
    pub has_picture: bool,
    /// Who answers for the agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sponsor: Option<String>,
    /// The program that acted for them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
}
operation!(Who: Author => WhoIs, "access.who", "Who did this", "The names to show beside something: the member, who answers for it if it is an agent, and the program that acted for them.");
impl Query for Who {
    fn run(view: &View, i: Author) -> Result<WhoIs, Fault> {
        let m = known(view, &i.member)?;
        view.as_system("names of a member they may know of", |v| {
            let sponsor = match &m.sponsor {
                Some(Subject::Member(s)) => v.get::<Member>(s)?.map(|s| s.name),
                Some(Subject::Team(t)) => v.get::<kernel::Place>(&Scope::team(t).0)?.map(|p| p.name),
                None => None,
            };
            let client = i.client.map(|c| v.get::<Client>(&c)).transpose()?.flatten();
            Ok(WhoIs {
                has_picture: v.get::<Profile>(&m.id)?.is_some_and(|p| p.picture.is_some()),
                name: m.name,
                kind: m.kind,
                active: m.active,
                sponsor,
                client: client.filter(|c| c.member == m.id).map(|c| c.name),
            })
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PictureOut {
    /// A `data:` address, if they have a picture.
    pub picture: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PicturesOut {
    /// For each member who has one, by identifier, something that changes when the picture does.
    pub pictures: std::collections::BTreeMap<String, String>,
}
operation!(Pictures: Nothing => PicturesOut, "access.pictures", "Pictures", "Which members have a picture. Get one with access.picture.");
impl Query for Pictures {
    fn run(view: &View, _: Nothing) -> Result<PicturesOut, Fault> {
        let circle = circle(view)?;
        let all = view.as_system("filtered below", |v| v.list::<Pictured>(&(), None, usize::MAX))?.items;
        let seen = all.into_iter().filter(|p| circle.as_ref().is_none_or(|c| c.contains(&p.member)));
        Ok(PicturesOut { pictures: seen.map(|p| (p.member, p.hash)).collect() })
    }
}
operation!(Picture: WhichMember => PictureOut, "access.picture", "Picture", "A member's picture.");
impl Query for Picture {
    fn run(view: &View, i: WhichMember) -> Result<PictureOut, Fault> {
        let m = known(view, &i.member)?;
        let profile = view.as_system("a member they may know of", |v| v.get::<Profile>(&m.id))?;
        Ok(PictureOut { picture: profile.and_then(|p| p.picture) })
    }
}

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
    /// What the agent is for.
    #[serde(default)]
    pub about: String,
}
operation!(AddMember: AddMemberIn => Member, "access.add_member", "Add member", "Creates an agent that someone answers for, or adds a person who will sign in later. To invite a person, use access.invite.");
impl Command for AddMember {
    fn run(tx: &mut Tx, i: AddMemberIn) -> Result<Member, Fault> {
        let name = named(&i.name)?;
        tx.require(&Scope::org(), Level::Manage)?;
        let role: Role = i.role.unwrap_or(names::RoleName::Member).into();
        let actor = me(tx)?;
        let mut m = Member::new(tx.new_id(), name, i.kind, role);
        m.created_by = actor.as_ref().map(|a| a.id.clone());
        check_role(tx, actor.as_ref(), None, role)?;
        if m.is_agent() {
            if tx.in_untrusted_run() {
                return Err(Fault::refuse(
                    op::RefusalCode::Forbidden,
                    "This run has read something from outside that nobody accepted, so it cannot add an agent. Ask a person to accept it, or to add the agent.",
                ));
            }
            is_new_name(tx, &m.name)?;
            m.sponsor = Some(i.sponsor.unwrap_or_else(|| Subject::Member(tx.actor().member.clone())));
            check_sponsor(tx, &m)?;
        }
        tx.put(&m)?;
        if m.is_agent() {
            tx.changed_agent(&m.id)?;
        }
        if !i.about.is_empty() {
            let about = about(i.about)?;
            let origin = tx.origin(&Scope::org(), &[&about], None)?;
            tx.put(&Profile { member: m.id.clone(), about, picture: None, origin })?;
        }
        tx.emit(&Scope::org(), &subject(&m.id), &MemberAdded { member: m.id.clone() })?;
        Ok(m)
    }
}

fn about(text: String) -> Result<String, Fault> {
    if text.chars().count() > 2000 {
        return Err(Fault::invalid("A description has up to 2,000 characters."));
    }
    Ok(text)
}

fn check_sponsor(view: &View, agent: &Member) -> Result<(), Fault> {
    if view.is_paused(agent)? {
        return Err(Fault::invalid(
            "Whoever answers for an agent has to be a person in the organization, or a team with a person in it.",
        ));
    }
    Ok(())
}

/// Whether the actor may move `who`, or someone new, to `after`. The organization's own level is
/// asked too, so that a limited token does not carry its owner's role.
pub(crate) fn may_set_from(
    view: &View,
    actor: Option<&Member>,
    who: Option<&Member>,
    after: Role,
) -> Result<bool, Fault> {
    let Some(a) = actor.filter(|a| a.active) else { return Ok(false) };
    let before = who.map_or(Role::Outsider, |w| w.role);
    let own = who.is_some_and(|w| is_own(a, w));
    Ok(view.level(&Scope::org())? >= Level::Manage && rule::may_set_role(a.role, a.is_agent(), own, before, after))
}
fn may_set(view: &View, actor: Option<&Member>, who: &Member, after: Role) -> Result<bool, Fault> {
    may_set_from(view, actor, Some(who), after)
}
pub(crate) fn check_role(view: &View, actor: Option<&Member>, who: Option<&Member>, after: Role) -> Result<(), Fault> {
    if may_set_from(view, actor, who, after)? {
        return Ok(());
    }
    view.require(&Scope::org(), Level::Manage)?;
    Err(forbidden(if actor.is_some_and(|a| a.is_agent() && who.is_some_and(|w| is_own(a, w))) {
        "An agent cannot raise its own role, or that of an agent it created. Ask a person who manages members."
    } else {
        "Only an owner can appoint, change or remove owners and administrators."
    }))
}

/// Refuses to leave the organization without a person who owns it.
fn keeps_an_owner(view: &View, without: &Member) -> Result<(), Fault> {
    if without.role != Role::Owner || without.is_agent() {
        return Ok(());
    }
    let first = u64::from(u8::MAX - rule::rank(Role::Owner));
    let owners =
        view.as_system("only whether there is another", |v| v.by::<Member>("role", &(first, false), None, 2))?;
    if owners.items.iter().any(|m| m.id != without.id) {
        return Ok(());
    }
    Err(Fault::conflict("This is the only owner. Make another person an owner first."))
}

/// Whether an organization would be left without a person who owns it, also when nobody else is in
/// it: it is handed over first (ACC-13).
pub(crate) fn is_needed_owner(view: &View, m: &Member) -> bool {
    m.active && keeps_an_owner(view, m).is_err()
}

fn active(tx: &Tx, id: &str) -> Result<Member, Fault> {
    tx.get::<Member>(&id.to_owned())?.filter(|m| m.active).ok_or_else(|| Fault::not_found("such member"))
}

/// What a member can do in the organization itself, by their role.
fn at_large(tx: &Tx, member: &str) -> Result<Level, Fault> {
    tx.level_for(&Actor::member(member, "system"), &Scope::org())
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetRoleIn {
    pub member: String,
    pub role: names::RoleName,
    /// Why, if they can do less with it. They are shown it. An agent has to say.
    #[serde(default)]
    pub why: Option<String>,
}
operation!(SetRole: SetRoleIn => Member, "access.set_role", "Change role", "Changes a member's role in the organization. Only an owner can appoint or change owners and administrators.", DESTRUCTIVE);
impl Command for SetRole {
    fn run(tx: &mut Tx, i: SetRoleIn) -> Result<Member, Fault> {
        let mut m = active(tx, &i.member)?;
        let (from, to): (Role, Role) = (m.role, i.role.into());
        if to == Role::Outsider {
            return Err(Fault::invalid("To take someone out of the organization, remove them."));
        }
        check_role(tx, me(tx)?.as_ref(), Some(&m), to)?;
        if to != Role::Owner {
            keeps_an_owner(tx, &m)?;
        }
        let why = reason(tx, i.why.as_deref(), rule::rank(to) < rule::rank(from))?;
        let managers = Managers::of(tx, std::slice::from_ref(&m.id), None)?;
        let before = at_large(tx, &m.id)?;
        m.role = to;
        tx.put(&m)?;
        managers.still(tx)?;
        let levels = (before, at_large(tx, &m.id)?);
        remember(tx, (&Scope::org(), &Subject::Member(m.id.clone())), levels, false, why)?;
        let e = RoleChanged { member: m.id.clone(), from: from.into(), to: i.role };
        tx.emit(&Scope::org(), &subject(&m.id), &e)?;
        Ok(m)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Removed {
    /// The agents they answered for, which can do nothing until someone takes them over.
    pub paused: Vec<Member>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RemoveMemberIn {
    pub member: String,
    /// Why. It stays on their page here. An agent has to say, unless it leaves itself.
    #[serde(default)]
    pub why: Option<String>,
    /// Who answers for their agents from now on, so that those go on without a pause.
    #[serde(default)]
    pub agents_to: Option<Subject>,
    /// Gives that one the same access where the agents would lose some, as far as you may.
    #[serde(default)]
    pub with_access: bool,
}
operation!(RemoveMember: RemoveMemberIn => Removed, "access.remove_member", "Remove from organization", "Takes someone out of the organization, or lets you leave it. Their access and tokens end at once, their agents pause unless you name who answers for them from now on, and what they made stays.", DESTRUCTIVE);
impl Command for RemoveMember {
    fn run(tx: &mut Tx, i: RemoveMemberIn) -> Result<Removed, Fault> {
        let m = known(tx, &i.member)?;
        if !m.active {
            return Err(Fault::conflict("They have already left."));
        }
        let why = reason(tx, i.why.as_deref(), m.id != tx.actor().member)?;
        if m.id == tx.actor().member {
            // Leaving is always one's own to decide, but not for a program with a narrower token.
            tx.require(&Scope::member(&m.id), Level::Manage)?;
        } else {
            check_role(tx, me(tx)?.as_ref(), Some(&m), Role::Outsider)?;
        }
        if let Some(to) = i.agents_to {
            hand_over(tx, &m.id, &to, i.with_access)?;
        }
        let managers = Managers::of(tx, std::slice::from_ref(&m.id), None)?;
        let removed = remove(tx, m, why)?;
        managers.still(tx)?;
        Ok(removed)
    }
}
/// Refuses whoever may not take someone out of the organization.
pub(crate) fn may_remove(tx: &Tx, member: &str) -> Result<(), Fault> {
    let m = active(tx, member)?;
    if m.is_agent() && tokens::answers_for(tx, member)? {
        return Ok(());
    }
    check_role(tx, me(tx)?.as_ref(), Some(&m), Role::Outsider)
}
/// Ends whatever membership is left of someone who deleted their account, and calls them `name`
/// from then on (ACC-10).
pub fn leave_for_good(tx: &mut Tx, m: Member, name: &str) -> Result<(), Fault> {
    end(tx, m, Some(name)).map(|_| ())
}
/// Ends a membership.
pub fn remove(tx: &mut Tx, m: Member, why: Option<String>) -> Result<Removed, Fault> {
    keeps_an_owner(tx, &m)?;
    let (from, had) = (Subject::Member(m.id.clone()), at_large(tx, &m.id)?.max(Level::Read));
    let removed = end(tx, m, None)?;
    remember(tx, (&Scope::org(), &from), (had, Level::None), false, why)?;
    Ok(removed)
}
/// Whether the actor may retire an agent: whoever answers for it, or manages members (LIFE-8).
pub fn may_retire(view: &View, agent: &Member) -> Result<bool, Fault> {
    let Some(a) = me(view)?.filter(|a| a.active && !a.is_agent()) else { return Ok(false) };
    if !agent.is_agent() || !agent.active {
        return Ok(false);
    }
    let answers = match &agent.sponsor {
        Some(s) => is_sponsor(view, &a, s)? && view.level(&Scope::member(&a.id))? >= Level::Manage,
        None => false,
    };
    Ok(answers || may_set(view, Some(&a), agent, Role::Outsider)?)
}
/// Refuses to call an agent as one that was retired, so that its history is never taken for that
/// of another (LIFE-8).
pub fn is_new_name(view: &View, name: &str) -> Result<(), Fault> {
    let handle = Member::new(String::new(), name.into(), MemberKind::Agent, Role::Member).handle();
    let retired = view.as_system("only whether the name was used", |v| {
        Ok(v.by::<Member>("handle", &(handle,), None, usize::MAX)?.items.into_iter().any(|m| m.is_agent() && !m.active))
    })?;
    if retired {
        return Err(Fault::conflict(format!(
            "There was an agent called {name}, and what it did stays under that name. Choose another one."
        )));
    }
    Ok(())
}
fn end(tx: &mut Tx, mut m: Member, name: Option<&str>) -> Result<Removed, Fault> {
    tx.as_system("what comes with leaving, which was allowed", |tx| {
        for t in tx.by::<TeamMember>("member", &(&m.id,), None, usize::MAX)?.items {
            tx.remove(&t)?;
        }
        for g in tx.by::<Grant>("subject", &("member", &m.id), None, usize::MAX)?.items {
            tx.remove(&g)?;
        }
        // What was taken from them before says nothing once they are out. Leaving is kept after this.
        for t in tx.by::<Taken>("from", &("member", &m.id), None, usize::MAX)?.items {
            tx.remove(&t)?;
        }
        for t in tx.by::<Token>("member", &(&m.id,), None, usize::MAX)?.items {
            tx.remove(&t)?;
        }
        let was_here = m.active;
        m.active = false;
        if let Some(name) = name {
            name.clone_into(&mut m.name);
            m.account = None;
            if let Some(p) = tx.get::<Profile>(&m.id)? {
                tx.remove(&p)?;
            }
            if let Some(p) = tx.get::<Pictured>(&m.id)? {
                tx.remove(&p)?;
            }
        }
        tx.put(&m)?;
        let mut paused = Vec::new();
        for a in tx.by::<Member>("sponsor", &("member", &m.id), None, usize::MAX)?.items {
            if a.active {
                paused.push(a);
            }
        }
        let e = MemberRemoved { member: m.id.clone(), paused_agents: paused.len() as u64 };
        if was_here {
            tx.emit(&Scope::org(), &subject(&m.id), &e)?;
        }
        Ok(Removed { paused })
    })
}

fn is_sponsor(view: &View, who: &Member, sponsor: &Subject) -> Result<bool, Fault> {
    match sponsor {
        Subject::Member(m) => Ok(*m == who.id),
        Subject::Team(t) => view.is_in_team(&who.id, t),
    }
}
fn may_sponsor(view: &View, giver: &Member, agent: &Member, new: &Subject) -> Result<bool, Fault> {
    if !agent.is_agent() || !giver.active {
        return Ok(false);
    }
    let own_things = view.level(&Scope::member(&giver.id))? >= Level::Manage;
    Ok(rule::may_change_sponsor(rule::Sponsoring {
        giver_is_agent: giver.is_agent(),
        to_itself: is_own(giver, agent),
        giver_manages_members: view.level(&Scope::org())? >= Level::Manage,
        giver_is_member: own_things && matches!(giver.role, Role::Owner | Role::Admin | Role::Member),
        giver_is_sponsor: match &agent.sponsor {
            Some(s) => is_sponsor(view, giver, s)?,
            None => false,
        },
        paused: view.is_paused(agent)?,
        takes_it_on: is_sponsor(view, giver, new)?,
    }))
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetSponsorIn {
    pub agent: String,
    /// You, if left out.
    #[serde(default)]
    pub sponsor: Option<Subject>,
}
operation!(SetSponsor: SetSponsorIn => Member, "access.set_sponsor", "Answer for agent", "Has you, another person or a team answer for an agent. A paused agent goes on, with whatever they can do.", DESTRUCTIVE);
impl Command for SetSponsor {
    fn run(tx: &mut Tx, i: SetSponsorIn) -> Result<Member, Fault> {
        let agent = active(tx, &i.agent)?;
        if !agent.is_agent() {
            return Err(Fault::invalid("Only for agents does someone else answer."));
        }
        let new = i.sponsor.unwrap_or_else(|| Subject::Member(tx.actor().member.clone()));
        answers_from_now_on(tx, agent, new, None)
    }
}
/// `with_all_of` if it goes together with all other agents of someone.
fn answers_from_now_on(
    tx: &mut Tx,
    mut agent: Member,
    new: Subject,
    with_all_of: Option<&str>,
) -> Result<Member, Fault> {
    let allowed = match me(tx)? {
        Some(giver) => may_sponsor(tx, &giver, &agent, &new)?,
        None => false,
    };
    if !allowed {
        return Err(forbidden(
            "Someone who manages members can change who answers for an agent, and whoever does can hand it to a team they \
                 are in. Any member can take over an agent that is paused. An agent cannot change its own.",
        ));
    }
    agent.sponsor = Some(new.clone());
    check_sponsor(tx, &agent)?;
    tx.as_system("decided above", |tx| tx.put(&agent))?;
    tx.emit(
        &Scope::org(),
        &subject(&agent.id),
        &SponsorChanged { agent: agent.id.clone(), sponsor: new, with_all_of: with_all_of.map(str::to_owned) },
    )?;
    Ok(agent)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HandOverIn {
    /// Whoever answers for the agents now, or did when they left.
    pub from: String,
    /// Who answers for them from now on.
    pub to: Subject,
    /// Gives that one the same access where the agents would lose some, as far as you may.
    #[serde(default)]
    pub with_access: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HandedOver {
    pub agents: Vec<Member>,
}
operation!(HandOver: HandOverIn => HandedOver, "access.hand_over", "Hand over agents", "Has another person or a team answer for all agents of someone, also after they left. From then on each can do what they can, and no more.", DESTRUCTIVE);
impl Command for HandOver {
    fn run(tx: &mut Tx, i: HandOverIn) -> Result<HandedOver, Fault> {
        let from = known(tx, &i.from)?;
        Ok(HandedOver { agents: hand_over(tx, &from.id, &i.to, i.with_access)? })
    }
}
/// All of them, or none if the actor may not decide it for one.
fn hand_over(tx: &mut Tx, from: &str, to: &Subject, with_access: bool) -> Result<Vec<Member>, Fault> {
    if *to == Subject::Member(from.to_owned()) {
        return Err(Fault::invalid("They answer for these agents already. Name someone else, or a team."));
    }
    // Whether the actor may is asked for each.
    let all = handing::agents_of(tx, from)?;
    if with_access {
        handing::give(tx, &all, to)?;
    }
    let less = handing::lost(tx, &all, to)?;
    let mut moved = Vec::new();
    for a in all {
        moved.push(answers_from_now_on(tx, a, to.clone(), Some(from))?);
    }
    if !moved.is_empty() {
        handing::keep(tx, from, to, &moved, less)?;
    }
    Ok(moved)
}

/// People edit themselves and the agents they answer for. Those who manage members edit anyone.
fn may_edit(view: &View, actor: Option<&Member>, who: &Member) -> Result<bool, Fault> {
    let Some(a) = actor else { return Ok(false) };
    let own = a.id == who.id
        || match &who.sponsor {
            Some(s) => !a.is_agent() && is_sponsor(view, a, s)?,
            None => false,
        };
    Ok((own && view.level(&Scope::member(&a.id))? >= Level::Write) || view.level(&Scope::org())? >= Level::Manage)
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetProfileIn {
    pub member: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub about: Option<String>,
    /// A PNG, JPEG or WebP image of up to 100 KB as a `data:` address. Empty to remove it.
    #[serde(default)]
    pub picture: Option<String>,
}
operation!(SetProfile: SetProfileIn => Member, "access.set_profile", "Edit profile", "Changes the name, description or picture of you, or of an agent you answer for.");
impl Command for SetProfile {
    fn run(tx: &mut Tx, i: SetProfileIn) -> Result<Member, Fault> {
        let mut m = known(tx, &i.member)?;
        if !m.active || !may_edit(tx, me(tx)?.as_ref(), &m)? {
            return Err(forbidden(
                "You can edit yourself and agents you answer for. For others, ask an administrator.",
            ));
        }
        if let Some(name) = &i.name {
            let name = named(name)?;
            if m.is_agent() && name != m.name {
                is_new_name(tx, &name)?;
            }
            m.name = name;
        }
        tx.as_system("decided above", |tx| {
            let old = tx.get::<Profile>(&m.id)?;
            let mut p = match old.clone() {
                Some(p) => p,
                None => {
                    let origin = tx.origin(&Scope::org(), &[""], None)?;
                    Profile { member: m.id.clone(), about: String::new(), picture: None, origin }
                }
            };
            if let Some(text) = i.about {
                p.about = about(text)?;
                p.origin = tx.origin(&Scope::org(), &[&p.about], old.as_ref().map(|p| &p.origin))?;
            }
            if let Some(picture) = i.picture {
                p.picture = (!picture.is_empty()).then(|| is_picture(picture)).transpose()?;
                let old = tx.get::<Pictured>(&m.id)?;
                match (&p.picture, old) {
                    (Some(p), _) => {
                        let hash = log::sha256_hex(p.as_bytes()).chars().take(12).collect();
                        tx.put(&Pictured { member: m.id.clone(), hash })?;
                    }
                    (None, Some(old)) => tx.remove(&old)?,
                    (None, None) => {}
                }
            }
            tx.put(&p)?;
            tx.put(&m)
        })?;
        tx.emit(&Scope::org(), &subject(&m.id), &MemberChanged { member: m.id.clone() })?;
        Ok(m)
    }
}
/// Checks what the bytes say they are, and not only the label.
fn is_picture(address: String) -> Result<String, Fault> {
    // The first bytes of each kind, in base64. WebP starts as any RIFF file does.
    let kinds = [("image/png", "iVBORw0KGgo"), ("image/jpeg", "/9j/"), ("image/webp", "UklGR")];
    let good = kinds.iter().any(|(kind, start)| {
        address
            .strip_prefix("data:")
            .and_then(|a| a.strip_prefix(kind))
            .and_then(|a| a.strip_prefix(";base64,"))
            .is_some_and(|data| {
                data.starts_with(start)
                    && data.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))
            })
    });
    if !good || address.len() > 140_000 {
        return Err(Fault::invalid("A picture is a PNG, JPEG or WebP image of up to 100 KB."));
    }
    Ok(address)
}

operation!(GetOrganization: Nothing => Organization, "access.organization", "Organization", "The organization's name and settings.");
impl Query for GetOrganization {
    fn run(view: &View, _: Nothing) -> Result<Organization, Fault> {
        let is_in = me(view)?.is_some_and(|m| m.active && m.role != Role::Outsider);
        let found = view.as_system("everyone in it can know its settings", |v| v.get::<Organization>(&()))?;
        found.filter(|_| is_in).ok_or_else(|| Fault::not_found("such organization"))
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChangeOrganizationIn {
    #[serde(default)]
    pub name: Option<String>,
    /// Trust what any member writes, even where they cannot write to the repository or team.
    #[serde(default)]
    pub trusts_members: Option<bool>,
}
operation!(ChangeOrganization: ChangeOrganizationIn => Organization, "access.change_organization", "Change organization", "Changes the organization's name, or whether content by any member is trusted, which only a person can.", DESTRUCTIVE);
impl Command for ChangeOrganization {
    fn run(tx: &mut Tx, i: ChangeOrganizationIn) -> Result<Organization, Fault> {
        tx.require(&Scope::org(), Level::Manage)?;
        let mut o = tx.get::<Organization>(&())?.ok_or_else(|| Fault::not_found("such organization"))?;
        if let Some(name) = &i.name {
            o.name = named(name)?;
        }
        if let Some(trusts) = i.trusts_members.filter(|t| *t != o.trusts_members) {
            tx.allow(Action::ChangeRules, &Scope::org())?;
            o.trusts_members = trusts;
        }
        tx.put(&o)?;
        tx.emit(&Scope::org(), "organization", &OrganizationChanged { trusts_members: o.trusts_members })?;
        Ok(o)
    }
}
