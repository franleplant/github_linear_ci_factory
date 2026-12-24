//! Keeping order where people from outside take part (ADM-13): who is blocked, what is locked or
//! hidden, and how much outsiders may add.
//!
//! It is part of the kernel because it holds for everything someone can do at a place, whichever
//! area that belongs to. The operations are in `crates/admin`.

use crate::access::{Author, Member, Scope};
use crate::op::RefusalCode;
use crate::tx::State;
use crate::{Actor, Fault, Record, Tx, View};
use rules::access::{Level, Role, Standing};
use rules::moderation::{self as rule, Held, Order};
use rules::pace::{Pace, Pass, pass};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

/// Who may not take part at a place, or in the whole organization. They still read what they could
/// read. The same for their agents.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Block {
    pub place: Scope,
    /// A member's identifier, or `email:` and an address that wrote to a form.
    pub whom: String,
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
    /// When it ends by itself. Not before someone lifts it, if absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<u64>,
    pub reason: String,
}
impl Record for Block {
    const TABLE: &'static str = "blocked";
    const WRITE: Level = Level::Manage;
    const IS_DIRECTORY: bool = true;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.place.0.clone(), self.whom.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

/// For a while, not everyone who could take part at a place does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct InvitedOnly {
    pub place: Scope,
    pub by: Author,
    pub at: u64,
    pub until: u64,
    /// Guests are held back too, and with them everyone from another organization who shares a
    /// channel. If not, only those who see the place because it is public.
    #[serde(default)]
    pub only_members: bool,
    pub reason: String,
}
impl Record for InvitedOnly {
    const TABLE: &'static str = "invited_only";
    const WRITE: Level = Level::Manage;
    const IS_DIRECTORY: bool = true;
    type Key = String;
    fn key(&self) -> String {
        self.place.0.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

/// A conversation in which only those who can write at the place go on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Lock {
    /// What it is about, such as `pull:12` or `ticket:k3f9`.
    pub on: String,
    pub place: Scope,
    pub by: Author,
    pub at: u64,
    pub reason: String,
}
impl Record for Lock {
    const TABLE: &'static str = "locked";
    const WRITE: Level = Level::Manage;
    const IS_DIRECTORY: bool = true;
    type Key = String;
    fn key(&self) -> String {
        self.on.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

/// Content that someone who manages the place hid. What it says is then shown only to them and to
/// whoever wrote it. It is kept in the content itself: see [`Record::veiled`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Hidden {
    pub by: Author,
    pub at: u64,
    pub why: HiddenAs,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HiddenAs {
    Spam,
    Abuse,
    /// It shows what should be private.
    Private,
    OffTopic,
    Outdated,
    Other,
}

/// How far ahead someone from outside is with what they add. See [`rules::pace`].
#[derive(Clone, Serialize, Deserialize)]
struct Added {
    /// Empty for all outsiders together.
    member: String,
    paid: u64,
}
impl Record for Added {
    const TABLE: &'static str = "added_from_outside";
    type Key = String;
    fn key(&self) -> String {
        self.member.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}
const MINUTE: u64 = 60_000;
/// What one person from outside can add: 60 things at once, and then one in every minute.
const EACH: Pace = Pace { each: MINUTE, ahead: 60 * MINUTE };
/// All of them together: 600 at once, and then ten in a minute. Members are never held up by it.
const ALL: Pace = Pace { each: MINUTE / 10, ahead: 60 * MINUTE };

/// Everyone in whose name something is done.
fn in_name_of<'a>(state: &State, actor: &'a Actor) -> Result<Vec<String>, Fault> {
    let own: Vec<&'a String> =
        [Some(&actor.member), actor.asked_by.as_ref(), actor.owner.as_ref()].into_iter().flatten().collect();
    let mut all = Vec::new();
    for id in own.into_iter().chain(&actor.helps).filter(|m| !m.is_empty()) {
        if let Some(crate::access::Subject::Member(s)) = state.get::<Member>(id)?.and_then(|m| m.sponsor) {
            all.push(s);
        }
        all.push(id.clone());
    }
    Ok(all)
}
pub(crate) fn block_key(scope: &Scope, whom: &str) -> Vec<u8> {
    crate::record::primary::<Block>(&(scope.0.clone(), whom.to_owned()))
}
fn block_of(state: &State, whom: &str, scope: &Scope) -> Result<Option<Block>, Fault> {
    let at = |place: &Scope| state.get::<Block>(&(place.0.clone(), whom.to_owned()));
    let org = Scope::org();
    Ok(match at(&org)? {
        None if *scope != org => at(scope)?,
        found => found,
    })
}
/// Whether someone is blocked, so that they can only read. Everything that ends by itself is ended
/// by a timer, so what is there holds.
pub(crate) fn is_blocked(state: &State, whom: &str, scope: &Scope) -> Result<bool, Fault> {
    // What is their own, such as their inbox, is no place that others look after.
    Ok(!whom.is_empty() && *scope != Scope::member(whom) && block_of(state, whom, scope)?.is_some())
}
/// What is left of what someone has, given whether they are blocked.
pub(crate) fn left(state: &State, whom: &str, scope: &Scope, has: Standing) -> Result<Standing, Fault> {
    Ok(if has.level == Level::None { has } else { rule::left(has, is_blocked(state, whom, scope)?) })
}

/// Refuses what someone says at a place, or about one thing there, where order was called for.
/// Whether they may comment at all is decided before.
pub(crate) fn may_speak(state: &State, actor: &Actor, has: Standing, scope: &Scope, on: &[&str]) -> Result<(), Fault> {
    let mut block = None;
    for id in in_name_of(state, actor)? {
        block = block.or(block_of(state, &id, scope)?);
    }
    let invited = match state.get::<InvitedOnly>(&Scope::org().0)? {
        None if *scope != Scope::org() => state.get::<InvitedOnly>(&scope.0)?,
        found => found,
    };
    let mut locked = false;
    for on in on {
        locked |= state.get::<Lock>(&(*on).to_owned())?.is_some();
    }
    let guest = invited.as_ref().is_some_and(|i| i.only_members)
        && crate::access::role_of(state, &actor.member)? == Role::Guest;
    // For this a guest is like someone from outside.
    let has = Standing { inside: has.inside && !guest, ..has };
    let order = Order { blocked: block.is_some(), invited_only: invited.is_some(), locked };
    let refuse = |what: &str, message: &str, until: Option<u64>| {
        Err(Fault::refuse(RefusalCode::Forbidden, message).with(json!({ "held": what, "until": until })))
    };
    match rule::may_speak(has, order) {
        Ok(()) => Ok(()),
        Err(Held::Blocked) => refuse(
            "blocked",
            "You were blocked here, so you can read and not take part. Write to someone who manages this place if you think that is a mistake.",
            block.and_then(|b| b.until),
        ),
        Err(Held::InvitedOnly) => refuse(
            "invited_only",
            "For now, only those who work here take part. Come back later.",
            invited.map(|i| i.until),
        ),
        Err(Held::Locked) => {
            refuse("locked", "This conversation is locked. Only those who work here can add to it.", None)
        }
    }
}

impl View<'_> {
    /// Refuses someone who may otherwise write or comment at a place, if they are blocked, the
    /// conversation is locked, or only those who are invited take part for now (ADM-13).
    pub fn may_speak(&self, who: &Actor, scope: &Scope, on: &[&str]) -> Result<(), Fault> {
        may_speak(self.state, who, self.standing_for(who, scope)?, scope, on)
    }
    /// The block that keeps someone from taking part at a place, if there is one. `whom` is as in
    /// [`Block::whom`].
    pub fn block(&self, whom: &str, scope: &Scope) -> Result<Option<Block>, Fault> {
        block_of(self.state, whom, scope)
    }
    /// What someone would have at a place if nobody had blocked them. For deciding who may.
    pub fn unblocked(&self, whom: &str, scope: &Scope) -> Result<Level, Fault> {
        Ok(crate::access::own_of(self.state, whom, scope)?.level)
    }
    /// Whether someone may read what was hidden at a place.
    pub(crate) fn sees_hidden(&self, scope: &Scope, by: &str) -> Result<bool, Fault> {
        let level = self.standing(scope)?.level;
        Ok(rule::sees_hidden(level, !by.is_empty() && self.actor().member == by))
    }
}

/// Counts what someone from outside adds, and refuses it when they are too fast (ADM-13). They are
/// held back one by one and all together, so that a crowd of them does not get in the way of
/// members, who are not counted here.
pub(crate) fn count(tx: &mut Tx) -> Result<(), Fault> {
    let actor = tx.actor().clone();
    if actor.member.is_empty() || crate::access::role_of(tx.view.state, &actor.member)? != Role::Outsider {
        return Ok(());
    }
    tx.as_system("how much outsiders add is not theirs to see", |tx| {
        for (member, pace) in [(actor.member, EACH), (String::new(), ALL)] {
            let paid = tx.get::<Added>(&member)?.map_or(0, |a| a.paid);
            match pass(pace, paid, tx.now()) {
                Pass::Yes { paid } => tx.put(&Added { member, paid })?,
                Pass::Wait { time } => {
                    let minutes = time.div_ceil(MINUTE);
                    let message = if member.is_empty() {
                        "Very many people from outside are writing here at the moment. Try again in a few minutes."
                            .into()
                    } else {
                        format!("This is a lot in a short time. Try again in {minutes} minutes.")
                    };
                    return Err(Fault::conflict(message).with(json!({ "held": "too_fast", "minutes": minutes })));
                }
            }
        }
        Ok(())
    })
}
