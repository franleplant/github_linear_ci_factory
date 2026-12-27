//! Channels, direct messages, and who is in them (CHAT-1, CHAT-13).

use crate::model::*;
use crate::reading::{Nothing, Writer, author};
use crate::spot::{drop, me, save};
use kernel::access::Place;
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// That everyone in a team is in a channel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TeamJoined {
    pub channel: String,
    pub team: String,
}
impl Record for TeamJoined {
    const TABLE: &'static str = "channel_team";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.channel.clone(), self.team.clone())
    }
    fn scope(&self) -> Scope {
        Scope::channel(&self.channel)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("team", (&self.team, &self.channel))]
    }
}

pub fn teams_of(v: &View, member: &str) -> Result<Vec<String>, Fault> {
    v.teams_of(member)
}

/// The channels someone is in, by themselves or through a team, that they can still read. `my` is
/// the actor.
pub fn mine(v: &View, my: &str) -> Result<Vec<(Channel, Option<Joined>)>, Fault> {
    let mut found: Vec<(Channel, Option<Joined>)> = Vec::new();
    for j in v.by::<Joined>("member", &(my,), None, usize::MAX)?.items {
        if let Some(c) = v.get::<Channel>(&j.channel)? {
            found.push((c, Some(j)));
        }
    }
    for t in teams_of(v, my)? {
        for x in v.by::<TeamJoined>("team", &(&t,), None, usize::MAX)?.items {
            if !found.iter().any(|(c, _)| c.id == x.channel)
                && let Some(c) = v.get::<Channel>(&x.channel)?
            {
                found.push((c, None));
            }
        }
    }
    Ok(found)
}

/// Everyone in a channel, by themselves or through a team.
pub fn everyone(v: &View, channel: &str) -> Result<BTreeSet<String>, Fault> {
    v.as_system("a message reaches everyone in the channel, seen by the writer or not", |v| {
        let mut all: BTreeSet<String> =
            v.list::<Joined>(&(channel,), None, usize::MAX)?.items.into_iter().map(|j| j.member).collect();
        for t in v.list::<TeamJoined>(&(channel,), None, usize::MAX)?.items {
            all.extend(team_members(v, &t.team)?);
        }
        Ok(all)
    })
}
pub fn team_members(v: &View, team: &str) -> Result<Vec<String>, Fault> {
    Ok(v.everyone_in(team)?.into_iter().collect())
}

/// What a channel is called, for whoever reads it. Direct messages are called after the others.
pub fn name_for(v: &View, c: &Channel) -> Result<String, Fault> {
    if c.kind != ChannelKind::Direct {
        return Ok(c.name.clone());
    }
    let my = &v.actor().member;
    let mut names = Vec::new();
    for m in c.between.iter().filter(|m| *m != my) {
        names.push(author(v, m)?.name);
    }
    if names.is_empty() {
        names.push(author(v, my)?.name);
    }
    Ok(names.join(", "))
}

fn channel(v: &View, id: &str) -> Result<Channel, Fault> {
    v.get::<Channel>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such channel"))
}
/// A channel, and not a direct conversation, whose members never change.
pub(crate) fn open_channel(v: &View, id: &str) -> Result<Channel, Fault> {
    let c = channel(v, id)?;
    if c.kind == ChannelKind::Direct {
        return Err(Fault::conflict(
            "A direct conversation always has the same members. Start another one with everyone in it.",
        ));
    }
    Ok(c)
}

/// The person an agent answers to. An agent never reaches more than its sponsor (G9), so a private
/// place it takes part in has to include them.
fn sponsor(agent: &Member) -> Option<Subject> {
    agent.is_agent().then(|| agent.sponsor.clone()).flatten()
}

fn member(v: &View, id: &str) -> Result<Member, Fault> {
    v.as_system("adding someone by identifier", |v| v.get::<Member>(&id.to_owned()))?
        .filter(|m| m.active)
        .ok_or_else(|| Fault::not_found("such member"))
}

fn grant(tx: &mut Tx, c: &Channel, subject: Subject, level: Level) -> Result<(), Fault> {
    save(tx, &Grant { scope: c.place(), subject, level })
}

/// What was said before someone came is not unread to them.
fn from_now(tx: &mut Tx, channel: &str, member: &str) -> Result<(), Fault> {
    let conversation = Scope::channel(channel).0;
    let upto = crate::reading::line(tx, &conversation)?.map_or(0, |l| l.last);
    let r = Reading { member: member.to_owned(), conversation, upto, follows: None };
    if upto == 0 || tx.is_taken::<Reading>(&r.key())? { Ok(()) } else { save(tx, &r) }
}

/// Puts a whole team in a channel.
fn bring(tx: &mut Tx, channel: &str, team: &str) -> Result<(), Fault> {
    let there = everyone(tx, channel)?;
    save(tx, &TeamJoined { channel: channel.to_owned(), team: team.to_owned() })?;
    team_members(tx, team)?.iter().filter(|m| !there.contains(*m)).try_for_each(|m| from_now(tx, channel, m))
}

/// Adds someone, and gives them write access unless they have more.
pub(crate) fn admit(tx: &mut Tx, c: &Channel, m: &Member, level: Level) -> Result<(), Fault> {
    let subject = Subject::Member(m.id.clone());
    if tx.level_for(&Actor::member(&m.id, "system"), &c.place())? < level {
        grant(tx, c, subject, level)?;
    }
    if let Some(s) = sponsor(m) {
        let has = match &s {
            Subject::Member(p) => tx.level_for(&Actor::member(p, "system"), &c.place())?,
            Subject::Team(t) => tx.level_of_team(t, &c.place())?,
        };
        if has < Level::Write {
            match c.kind {
                // Its sponsor could join by themselves at any time.
                ChannelKind::Public => grant(tx, c, s, Level::Write)?,
                _ => {
                    return Err(Fault::conflict(format!(
                        "{} is an agent and never sees more than whoever answers for it, who is not in this private channel. Add them first.",
                        m.name
                    )));
                }
            }
        }
    }
    if !tx.is_taken::<Joined>(&(c.id.clone(), m.id.clone()))? {
        let j = Joined { channel: c.id.clone(), member: m.id.clone(), at: tx.now(), muted: false, bots_muted: false };
        save(tx, &j)?;
        // What was said before they came is not unread to them.
        let last = crate::reading::line(tx, &c.subject())?.map_or(0, |l| l.last);
        let r = Reading { member: m.id.clone(), conversation: c.subject(), upto: last, follows: None };
        if !tx.is_taken::<Reading>(&r.key())? {
            save(tx, &r)?;
        }
        tx.emit(&c.place(), &c.subject(), &ChannelJoined { channel: c.id.clone(), member: m.id.clone() })?;
    }
    Ok(())
}

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $extra:ident)*) => {
        pub struct $name;
        impl Operation for $name {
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

fn fits(what: &str, text: &str, least: usize, most: usize) -> Result<String, Fault> {
    let text = text.trim();
    let n = text.chars().count();
    if n < least || n > most {
        return Err(Fault::invalid(format!("{what} has {least} to {most} characters.")));
    }
    Ok(text.to_owned())
}
/// Refuses a name that another channel the actor can see has. That a hidden channel has it is not
/// said, so two names can then be the same.
fn unused(tx: &Tx, name: &str, but: Option<&str>) -> Result<(), Fault> {
    let same = tx.by::<Channel>("name", &(false, name.to_lowercase()), None, 10)?;
    if same.items.iter().any(|c| Some(c.id.as_str()) != but) {
        return Err(Fault::conflict(format!("There is already a channel called {name}. Choose another name.")));
    }
    Ok(())
}

operation!(CreateChannel: CreateChannelIn => Channel, "chat.create_channel", "New channel", "Creates a channel, with you managing it. Anyone in the organization can find and join it, unless it is private.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateChannelIn {
    pub name: String,
    /// What it is for.
    #[serde(default)]
    pub purpose: String,
    /// Only for those invited. Not even owners of the organization see that it exists.
    #[serde(default)]
    pub private: bool,
    /// Everyone in these teams is in it, now and later.
    #[serde(default)]
    pub teams: Vec<String>,
    #[serde(default)]
    pub members: Vec<String>,
}
impl Command for CreateChannel {
    fn run(tx: &mut Tx, i: CreateChannelIn) -> Result<Channel, Fault> {
        let my = me(tx)?;
        tx.require(&Scope::org(), Level::Read)?;
        let name = fits("A name", i.name.trim_start_matches('#'), 1, 80)?;
        unused(tx, &name, None)?;
        let c = Channel {
            id: tx.new_id(),
            kind: if i.private { ChannelKind::Private } else { ChannelKind::Public },
            name,
            purpose: fits("The purpose", &i.purpose, 0, 500)?,
            topic: String::new(),
            created_by: tx.actor().author(),
            created_at: tx.now(),
            archived: false,
            keep_days: None,
            partner_days: None,
            between: vec![],
            sponsors: vec![],
            over: false,
        };
        let visibility = if i.private { Visibility::Sealed } else { Visibility::Organization };
        let place = Place { scope: c.place(), name: c.name.clone(), visibility };
        tx.as_system("anyone in the organization can make a channel", |tx| tx.put_new_place(&place))?;
        save(tx, &c)?;
        tx.emit(&c.place(), &c.subject(), &ChannelCreated { channel: c.id.clone() })?;
        let creator = member(tx, &my)?;
        if let Some(s) = sponsor(&creator) {
            // Otherwise the agent could not use what it just created.
            grant(tx, &c, s.clone(), Level::Manage)?;
            if let Subject::Member(p) = &s {
                admit(tx, &c, &member(tx, p)?, Level::Manage)?;
            }
        }
        admit(tx, &c, &creator, Level::Manage)?;
        add(tx, &c, &i.members, &i.teams)?;
        Ok(c)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichChannel {
    pub channel: String,
}

operation!(EditChannel: EditChannelIn => Channel, "chat.edit_channel", "Edit channel", "Changes a channel's name, purpose, topic, or how long its messages are kept. What you leave out stays as it is. Anyone who can write can set the topic.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EditChannelIn {
    pub channel: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub purpose: Option<String>,
    #[serde(default)]
    pub topic: Option<String>,
    /// Remove messages after this many days. 0 to follow the organization's setting again.
    #[serde(default)]
    pub keep_days: Option<u32>,
}
impl Command for EditChannel {
    fn run(tx: &mut Tx, i: EditChannelIn) -> Result<Channel, Fault> {
        let mut c = channel(tx, &i.channel)?;
        let only_topic = i.name.is_none() && i.purpose.is_none() && i.keep_days.is_none();
        // Nobody manages a direct conversation, so nobody in it can remove what others wrote.
        tx.require(&c.place(), if only_topic { Level::Write } else { Level::Manage })?;
        if let Some(name) = i.name {
            c.name = fits("A name", name.trim_start_matches('#'), 1, 80)?;
            unused(tx, &c.name, Some(&c.id))?;
        }
        if let Some(p) = i.purpose {
            c.purpose = fits("The purpose", &p, 0, 500)?;
        }
        if let Some(t) = i.topic {
            c.topic = fits("The topic", &t, 0, 250)?;
        }
        if let Some(d) = i.keep_days {
            crate::spot::clear(tx, &c.id, c.keep_days)?;
            c.keep_days = (d > 0).then_some(d);
            crate::people::arm(tx)?;
            tx.emit(&c.place(), &c.subject(), &RetentionChanged { channel: Some(c.id.clone()) })?;
        }
        tx.put(&c)?;
        tx.emit(&c.place(), &c.subject(), &ChannelChanged { channel: c.id.clone() })?;
        Ok(c)
    }
}

operation!(ArchiveChannel: ArchiveIn => Channel, "chat.archive_channel", "Archive channel", "Closes a channel to new messages, or opens it again. Everything in it stays and can be searched.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ArchiveIn {
    pub channel: String,
    /// False to open it again.
    pub archived: bool,
}
impl Command for ArchiveChannel {
    fn run(tx: &mut Tx, i: ArchiveIn) -> Result<Channel, Fault> {
        let mut c = open_channel(tx, &i.channel)?;
        tx.require(&c.place(), Level::Manage)?;
        if c.archived != i.archived {
            c.archived = i.archived;
            tx.put(&c)?;
            tx.emit(&c.place(), &c.subject(), &ChannelArchived { channel: c.id.clone(), archived: c.archived })?;
        }
        Ok(c)
    }
}

operation!(JoinChannel: WhichChannel => Channel, "chat.join_channel", "Join channel", "Joins a public channel, so that you can write in it and see what is new.");
impl Command for JoinChannel {
    fn run(tx: &mut Tx, i: WhichChannel) -> Result<Channel, Fault> {
        let my = me(tx)?;
        let c = open_channel(tx, &i.channel)?;
        // Being able to read it is enough, and those who can are members of the organization, or
        // guests who were invited to read and not to write.
        tx.require(&c.place(), Level::Read)?;
        let m = member(tx, &my)?;
        if m.role == Role::Guest {
            tx.require(&c.place(), Level::Write)?;
        }
        if c.kind != ChannelKind::Public {
            tx.require(&c.place(), Level::Write)?;
        }
        admit(tx, &c, &m, Level::Write)?;
        Ok(c)
    }
}

operation!(LeaveChannel: WhichChannel => Nothing, "chat.leave_channel", "Leave channel", "Leaves a channel. You can join a public one again, but have to be invited to a private one.");
impl Command for LeaveChannel {
    fn run(tx: &mut Tx, i: WhichChannel) -> Result<Nothing, Fault> {
        let my = me(tx)?;
        let c = open_channel(tx, &i.channel)?;
        expel(tx, &c, &my)?;
        Ok(Nothing {})
    }
}

/// Takes someone out, with the access they were given here.
pub(crate) fn expel(tx: &mut Tx, c: &Channel, who: &str) -> Result<(), Fault> {
    let j = tx.as_system("the caller checked", |tx| tx.get::<Joined>(&(c.id.clone(), who.to_owned())))?;
    let key = (c.place().0, "member".to_owned(), who.to_owned());
    let given = tx.as_system("the caller checked", |tx| tx.get::<Grant>(&key))?;
    if given.as_ref().is_some_and(|g| g.level == Level::Manage) {
        let others = tx.as_system("whether anyone is left to manage it", |tx| {
            tx.list::<Grant>(&(&c.place().0,), None, usize::MAX)
        })?;
        let left = others.items.iter().any(|g| g.level == Level::Manage && Some(g) != given.as_ref());
        if c.kind == ChannelKind::Private && !left {
            return Err(Fault::conflict(
                "Nobody else manages this private channel. Give someone else manage access first, or archive it.",
            ));
        }
    }
    if j.is_none() && given.is_none() {
        return Err(Fault::conflict(
            "They are in this channel through a team. Mute it instead, or take the team out of the channel.",
        ));
    }
    if let Some(g) = &given {
        drop(tx, g)?;
    }
    if let Some(j) = &j {
        drop(tx, j)?;
    }
    crate::order::forget(tx, who, &c.id)?;
    tx.emit(&c.place(), &c.subject(), &ChannelLeft { channel: c.id.clone(), member: who.to_owned() })
}

fn add(tx: &mut Tx, c: &Channel, members: &[String], teams: &[String]) -> Result<(), Fault> {
    // People first, so that an agent and its sponsor can be added together.
    let mut all = Vec::new();
    for id in members {
        all.push(member(tx, id)?);
    }
    all.sort_by_key(Member::is_agent);
    if !teams.is_empty() || all.iter().any(|m| c.kind == ChannelKind::Private || m.role == Role::Guest) {
        // This gives access that they did not have.
        tx.require(&c.place(), Level::Manage)?;
    } else {
        tx.require(&c.place(), Level::Write)?;
    }
    for t in teams {
        let place = tx.get::<Place>(&Scope::team(t).0)?;
        if place.is_none() {
            return Err(Fault::not_found("such team"));
        }
        grant(tx, c, Subject::Team(t.clone()), Level::Write)?;
        bring(tx, &c.id, t)?;
    }
    for m in &all {
        admit(tx, c, m, Level::Write)?;
    }
    Ok(())
}

operation!(AddMembers: AddMembersIn => Nothing, "chat.add_members", "Add to channel", "Adds members or whole teams to a channel. In a private channel, or for a guest or a team, this needs manage access.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AddMembersIn {
    pub channel: String,
    #[serde(default)]
    pub members: Vec<String>,
    #[serde(default)]
    pub teams: Vec<String>,
}
impl Command for AddMembers {
    fn run(tx: &mut Tx, i: AddMembersIn) -> Result<Nothing, Fault> {
        me(tx)?;
        let c = open_channel(tx, &i.channel)?;
        add(tx, &c, &i.members, &i.teams)?;
        Ok(Nothing {})
    }
}

operation!(RemoveMember: RemoveMemberIn => Nothing, "chat.remove_member", "Remove from channel", "Takes a member or a team out of a channel. What they wrote stays.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RemoveMemberIn {
    pub channel: String,
    pub who: Subject,
}
impl Command for RemoveMember {
    fn run(tx: &mut Tx, i: RemoveMemberIn) -> Result<Nothing, Fault> {
        let c = open_channel(tx, &i.channel)?;
        tx.require(&c.place(), Level::Manage)?;
        match i.who {
            Subject::Member(m) => expel(tx, &c, &m)?,
            Subject::Team(t) => {
                let j = tx.get::<TeamJoined>(&(c.id.clone(), t.clone()))?;
                tx.remove(&j.ok_or_else(|| Fault::not_found("such team in this channel"))?)?;
                if let Some(g) = tx.get::<Grant>(&(c.place().0, "team".into(), t.clone()))? {
                    tx.remove(&g)?;
                }
                tx.emit(&c.place(), &c.subject(), &ChannelLeft { channel: c.id.clone(), member: format!("team:{t}") })?;
            }
        }
        Ok(Nothing {})
    }
}

operation!(OpenDirect: OpenDirectIn => Channel, "chat.open_direct", "New direct message", "Opens the direct conversation between you and up to 8 others, and creates it the first time. Whoever answers for an agent is always part of it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct OpenDirectIn {
    /// The others. Nobody, for notes to yourself.
    pub members: Vec<String>,
}
impl Command for OpenDirect {
    fn run(tx: &mut Tx, i: OpenDirectIn) -> Result<Channel, Fault> {
        let my = me(tx)?;
        let mut all = BTreeSet::from([my.clone()]);
        all.extend(i.members);
        let mut sponsors = Vec::new();
        for id in &all {
            let m = member(tx, id)?;
            // Guests can only reach those they share a place with.
            if *id != my && tx.level(&Scope::org())? < Level::Read && !share_a_channel(tx, &my, id)? {
                return Err(Fault::not_found("such member"));
            }
            if let Some(sponsor) = sponsor(&m) {
                sponsors.push(Sponsoring { agent: id.clone(), sponsor });
            }
        }
        let by = tx.actor().author();
        between(tx, by, tx.now(), all, sponsors)
    }
}
/// The direct conversation between these, which is made the first time.
fn between(
    tx: &mut Tx,
    by: Author,
    at: u64,
    mut all: BTreeSet<String>,
    sponsors: Vec<Sponsoring>,
) -> Result<Channel, Fault> {
    let between: Vec<String> = all.iter().cloned().collect();
    for s in &sponsors {
        if let Subject::Member(p) = &s.sponsor {
            all.insert(p.clone());
        }
    }
    if all.len() > 9 {
        return Err(Fault::invalid(
            "A direct conversation has at most 9 members, counting those who answer for its agents. Create a private channel for more.",
        ));
    }
    let key = direct_key(&between, &sponsors);
    let found = tx.as_system("the actor is in it", |tx| tx.by::<Channel>("between", &(key,), None, 1))?;
    if let Some(c) = found.items.into_iter().next() {
        return Ok(c);
    }
    let c = Channel {
        id: tx.new_id(),
        kind: ChannelKind::Direct,
        name: String::new(),
        purpose: String::new(),
        topic: String::new(),
        created_by: by,
        created_at: at,
        archived: false,
        keep_days: None,
        partner_days: None,
        between: between.clone(),
        sponsors: sponsors.clone(),
        over: false,
    };
    save(tx, &Place { scope: c.place(), name: "Direct messages".into(), visibility: Visibility::Sealed })?;
    save(tx, &c)?;
    tx.emit(&c.place(), &c.subject(), &ChannelCreated { channel: c.id.clone() })?;
    for m in &all {
        grant(tx, &c, Subject::Member(m.clone()), Level::Write)?;
        // Whoever is here only to answer for an agent is not told of each message, unless they
        // ask to be.
        let muted = !between.contains(m);
        let j = Joined { channel: c.id.clone(), member: m.clone(), at: tx.now(), muted, bots_muted: false };
        save(tx, &j)?;
    }
    for s in &sponsors {
        // A team that sponsors an agent here takes part through its people.
        if let Subject::Team(t) = &s.sponsor {
            grant(tx, &c, s.sponsor.clone(), Level::Write)?;
            save(tx, &TeamJoined { channel: c.id.clone(), team: t.clone() })?;
        }
    }
    Ok(c)
}
/// The same for a conversation that comes from another service. For the system.
pub(crate) fn direct(tx: &mut Tx, by: &str, at: u64, members: &[String]) -> Result<String, Fault> {
    let mut sponsors = Vec::new();
    for id in members {
        if let Some(sponsor) = sponsor(&member(tx, id)?) {
            sponsors.push(Sponsoring { agent: id.clone(), sponsor });
        }
    }
    let c = between(tx, Actor::member(by, "import").author(), at, members.iter().cloned().collect(), sponsors)?;
    // What is older would be shown after it.
    if crate::reading::line(tx, &c.subject())?.is_some_and(|l| l.last > 0) {
        return Err(Fault::conflict(
            "These people have written to each other here already, and older messages would come after those.",
        ));
    }
    Ok(c.id)
}
/// The teams someone reached before a change: for each team they are in themselves, as much of what is
/// around it as `kept` says.
fn reached(tx: &mut Tx, member: &str, kept: impl Fn(&[String]) -> usize) -> Result<BTreeSet<String>, Fault> {
    let own = tx.by::<kernel::access::TeamMember>("member", &(member,), None, usize::MAX)?.items;
    let mut all = BTreeSet::new();
    for t in own {
        let around = tx.teams_around(&t.team)?;
        let kept = kept(&around);
        all.extend(around.into_iter().take(kept));
    }
    Ok(all)
}
/// Notes since when someone who came into these teams reads the direct conversations of their agents,
/// and that what is older in the channels is not news to them.
fn arrive(tx: &mut Tx, teams: &[String], member: &str, before: &BTreeSet<String>) -> Result<(), Fault> {
    for team in teams.iter().filter(|t| !before.contains(*t)) {
        for t in tx.by::<TeamJoined>("team", &(team,), None, usize::MAX)?.items {
            let Some(c) = tx.get::<Channel>(&t.channel)? else { continue };
            let mut there = tx.is_taken::<Joined>(&(t.channel.clone(), member.to_owned()))?;
            for other in before {
                there |= tx.is_taken::<TeamJoined>(&(t.channel.clone(), other.clone()))?;
            }
            if !there && c.sponsors.is_empty() {
                from_now(tx, &c.id, member)?;
            } else if !there {
                let at = tx.now();
                tx.put(&Arrived { channel: t.channel, member: member.to_owned(), at })?;
            }
        }
    }
    Ok(())
}
/// Ends the direct conversations of an agent that got another sponsor. They go on in new ones, so
/// that neither the agent nor whoever answers for it now reads what was said before (CHAT-17).
fn new_sponsor(tx: &mut Tx, agent: &str) -> Result<(), Fault> {
    for j in tx.by::<Joined>("member", &(agent,), None, usize::MAX)?.items {
        let Some(mut c) = tx.get::<Channel>(&j.channel)?.filter(|c| c.kind == ChannelKind::Direct) else { continue };
        tx.remove(&j)?;
        if let Some(g) = tx.get::<Grant>(&(c.place().0, "member".into(), agent.to_owned()))? {
            tx.remove(&g)?;
        }
        c.over = true;
        tx.put(&c)?;
        tx.emit(&c.place(), &c.subject(), &ChannelLeft { channel: c.id.clone(), member: agent.to_owned() })?;
    }
    Ok(())
}
fn share_a_channel(v: &View, a: &str, b: &str) -> Result<bool, Fault> {
    for (c, _) in mine(v, a)? {
        if everyone(v, &c.id)?.contains(b) {
            return Ok(true);
        }
    }
    Ok(false)
}

operation!(Channels: ChannelsIn => Page<ChannelFound>, "chat.channels", "Channels", "Channels you can see and may join, by name, whether or not you are in them.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChannelsIn {
    #[serde(default)]
    pub archived: bool,
    /// Only those with this in the name, topic or purpose.
    #[serde(default)]
    pub text: Option<String>,
    /// Only those you are in, or only those you are not in.
    #[serde(default)]
    pub joined: Option<bool>,
    #[serde(default)]
    pub after: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChannelFound {
    #[serde(flatten)]
    pub channel: Channel,
    pub joined: bool,
    /// How many are in it, people and agents.
    pub members: usize,
    /// When something was last said there. 0 for never.
    pub last_at: u64,
}
impl Query for Channels {
    fn run(v: &View, i: ChannelsIn) -> Result<Page<ChannelFound>, Fault> {
        const ENOUGH: usize = 100;
        let mine: BTreeSet<String> = mine(v, &v.actor().member)?.into_iter().map(|(c, _)| c.id).collect();
        let text = i.text.unwrap_or_default().trim().trim_start_matches('#').to_lowercase();
        let fits = |c: &Channel| {
            i.joined.is_none_or(|j| j == mine.contains(&c.id))
                && [&c.name, &c.topic, &c.purpose].iter().any(|x| x.to_lowercase().contains(&text))
        };
        let (mut items, mut after) = (Vec::new(), i.after);
        // A page that has nothing that fits is no reason to stop.
        loop {
            let page = v.by::<Channel>("name", &(i.archived,), after.as_deref(), ENOUGH)?;
            for c in page.items.into_iter().filter(|c| fits(c)) {
                items.push(ChannelFound {
                    joined: mine.contains(&c.id),
                    members: everyone(v, &c.id)?.len(),
                    last_at: crate::reading::line(v, &c.subject())?.map_or(0, |l| l.last_at),
                    channel: c,
                });
            }
            after = page.next;
            if after.is_none() || items.len() >= ENOUGH / 2 {
                return Ok(Page { items, next: after });
            }
        }
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChannelMember {
    pub author: Writer,
    #[serde(with = "kernel::access::names::level")]
    #[schemars(with = "kernel::access::names::LevelName")]
    pub level: Level,
    /// The team they are here through.
    pub team: Option<String>,
    pub presence: Option<crate::people::PresenceNow>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AnsweringFor {
    pub agent: Writer,
    /// The name of the person or team.
    pub sponsor: String,
    pub by_team: bool,
    /// How many people that is.
    pub people: usize,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChannelOut {
    pub channel: Channel,
    pub name: String,
    pub members: Vec<ChannelMember>,
    pub teams: Vec<String>,
    /// Whether you are in it.
    pub joined: bool,
    pub muted: bool,
    pub bots_muted: bool,
    /// What applies now, from this channel's setting and the organization's.
    pub keep_days: Option<u32>,
    /// For a direct conversation: who answers for the agents in it, and reads it for that reason.
    pub sponsors: Vec<AnsweringFor>,
    /// The organizations it is shared with. Their members read everything here.
    pub shared: Vec<crate::sharing::ShareOut>,
    pub can_manage: bool,
    /// Pass as `expect` when changing the channel, to be refused if it changed in between.
    pub version: u64,
}
operation!(GetChannel: WhichChannel => ChannelOut, "chat.channel", "Channel details", "A channel, who is in it, and how long its messages are kept.");
impl Query for GetChannel {
    fn run(v: &View, i: WhichChannel) -> Result<ChannelOut, Fault> {
        let my = me(v)?;
        let c = channel(v, &i.channel)?;
        let teams: Vec<String> =
            v.list::<TeamJoined>(&(&c.id,), None, 100)?.items.into_iter().map(|t| t.team).collect();
        let mut members = Vec::new();
        for m in everyone(v, &c.id)?.into_iter().take(500) {
            let j = v.get::<Joined>(&(c.id.clone(), m.clone()))?;
            let mut team = None;
            if j.is_none() {
                let of = teams_of(v, &m)?;
                team = teams.iter().find(|t| of.contains(t)).cloned();
            }
            members.push(ChannelMember {
                author: author(v, &m)?,
                level: v.level_for(&Actor::member(&m, "system"), &c.place())?,
                team,
                presence: crate::people::presence(v, &m)?,
            });
        }
        members.sort_by_key(|m| (std::cmp::Reverse(m.level), m.author.name.to_lowercase()));
        let j = v.get::<Joined>(&(c.id.clone(), my.clone()))?;
        Ok(ChannelOut {
            name: name_for(v, &c)?,
            joined: members.iter().any(|m| m.author.id == my),
            muted: is_quiet(&c, j.as_ref()),
            bots_muted: j.is_some_and(|j| j.bots_muted),
            sponsors: c
                .sponsors
                .iter()
                .map(|s| {
                    Ok::<_, Fault>(AnsweringFor {
                        agent: author(v, &s.agent)?,
                        sponsor: match &s.sponsor {
                            Subject::Member(m) => author(v, m)?.name,
                            Subject::Team(t) => v
                                .as_system("everyone in it is told who reads it", |v| {
                                    v.get::<Place>(&Scope::team(t).0)
                                })?
                                .map_or_else(|| t.to_string(), |p| p.name),
                        },
                        by_team: matches!(s.sponsor, Subject::Team(_)),
                        people: match &s.sponsor {
                            Subject::Member(_) => 1,
                            Subject::Team(t) => team_members(v, t)?.len(),
                        },
                    })
                })
                .collect::<Result<_, _>>()?,
            keep_days: crate::spot::days(v, &c)?,
            shared: crate::sharing::of_channel(v, &c)?,
            can_manage: v.level(&c.place())? >= Level::Manage,
            version: v.version(&c.subject())?,
            members,
            teams,
            channel: c,
        })
    }
}

operation!(MuteChannel: MuteIn => Nothing, "chat.mute_channel", "Mute channel", "Chooses what you hear from a channel. Messages that mention you by name still reach you.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MuteIn {
    pub channel: String,
    /// Everything.
    pub muted: bool,
    /// What agents, workflows and connected programs post.
    pub bots_muted: bool,
}
impl Command for MuteChannel {
    fn run(tx: &mut Tx, i: MuteIn) -> Result<Nothing, Fault> {
        let my = me(tx)?;
        let c = channel(tx, &i.channel)?;
        let found = tx.get::<Joined>(&(c.id.clone(), my.clone()))?;
        if found.is_none() && !everyone(tx, &c.id)?.contains(&my) {
            return Err(Fault::conflict("You are not in this channel, so nothing from it reaches you."));
        }
        let at = found.map_or(tx.now(), |j| j.at);
        save(tx, &Joined { channel: c.id.clone(), member: my.clone(), at, muted: i.muted, bots_muted: i.bots_muted })?;
        tx.emit(&Scope::member(&my), &format!("member:{my}"), &ReadingChanged { conversation: c.subject() })?;
        Ok(Nothing {})
    }
}

/// Keeps who is in a channel in step with access given or taken by other means, such as
/// `access.give`, or a member leaving the organization.
pub fn on_access(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.kind == "agent.sponsor_changed" {
        return new_sponsor(tx, e.data["agent"].as_str().unwrap_or_default());
    }
    if e.kind == "team.joined" {
        let (Some(t), Some(m)) = (e.data["team"].as_str(), e.data["member"].as_str()) else { return Ok(()) };
        let before = reached(tx, m, |all| if all.first().is_some_and(|x| x == t) { 0 } else { all.len() })?;
        return arrive(tx, &tx.teams_around(t)?, m, &before);
    }
    if e.kind == "team.placed" {
        let (Some(t), Some(outer)) = (e.data["team"].as_str(), e.data["inside"].as_str()) else { return Ok(()) };
        let new = tx.teams_around(outer)?;
        for m in tx.everyone_in(t)? {
            let before = reached(tx, &m, |all| all.iter().position(|x| x == t).map_or(all.len(), |n| n + 1))?;
            arrive(tx, &new, &m, &before)?;
        }
        return Ok(());
    }
    if e.kind == "member.removed" {
        let Some(m) = e.data["member"].as_str() else { return Ok(()) };
        for j in tx.by::<Joined>("member", &(m,), None, usize::MAX)?.items {
            tx.remove(&j)?;
        }
        return Ok(());
    }
    let Some(id) = e.scope.0.strip_prefix("channel:").filter(|_| e.kind == "access.given") else { return Ok(()) };
    let Some(c) = tx.get::<Channel>(&id.to_owned())? else { return Ok(()) };
    let (Ok(to), gone) = (serde_json::from_value::<Subject>(e.data["to"].clone()), e.data["level"] == "none") else {
        return Ok(());
    };
    match to {
        Subject::Member(m) => {
            let joined = tx.get::<Joined>(&(c.id.clone(), m.clone()))?;
            match joined {
                Some(j) if gone => tx.remove(&j),
                None if !gone => {
                    let j = Joined { channel: c.id, member: m, at: tx.now(), muted: false, bots_muted: false };
                    tx.put(&j)
                }
                _ => Ok(()),
            }
        }
        Subject::Team(t) => {
            if gone {
                tx.remove(&TeamJoined { channel: c.id, team: t })
            } else {
                bring(tx, &c.id, &t)
            }
        }
    }
}
