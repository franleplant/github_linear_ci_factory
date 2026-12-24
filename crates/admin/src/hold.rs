//! Legal holds: content of named people and places that is kept although it is deleted or its time is
//! over (ADM-14). What keeps it is in [`kernel::hold`]. Here owners set, confirm and end them.

use kernel::hold::{Hold, Kept, Said, Whose};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const DAY: u64 = 24 * 3_600_000;
/// How often an owner is asked whether a hold is still needed, unless they choose otherwise.
const USUAL: u32 = 90;
const MOST: u32 = 366;
/// How many copies go at once when a hold ends.
const FEW: usize = 200;
const ASK: &str = "hold.ask";
const CLEAR: &str = "hold.clear";

macro_rules! events {
    ($($name:ident $kind:literal $about:literal;)+) => {
        $(#[derive(Serialize, JsonSchema)]
        pub struct $name { pub hold: String }
        impl EventType for $name {
            const KIND: &'static str = $kind;
            const ABOUT: &'static str = $about;
        })+
        fn all_events(r: Registry) -> Registry {
            r$(.event::<$name>())+
        }
    };
}
events! {
    HoldBegan "hold.began" "An owner began a legal hold. Only owners see this.";
    HoldAsked "hold.asked" "It is time to say whether a legal hold is still needed. Only owners see this.";
    HoldConfirmed "hold.confirmed" "An owner said that a legal hold is still needed. Only owners see this.";
    HoldEnded "hold.ended" "An owner ended a legal hold. Only owners see this.";
}

pub fn register(r: Registry) -> Registry {
    all_events(r.query::<List>().command::<Begin>().command::<Confirm>().command::<End>())
        .timer(ASK, ask)
        .timer(CLEAR, clear)
}

fn subject(id: &str) -> String {
    format!("hold:{id}")
}
/// Owners who are people. Others are not told that there is such a thing here.
fn may(v: &View) -> Result<(), Fault> {
    if v.level(&Scope::owners())? < Level::Read {
        return Err(Fault::refuse(
            op::RefusalCode::Forbidden,
            "Only an owner of the organization, who is a person, looks after legal holds.",
        ));
    }
    Ok(())
}
fn reason(text: &str) -> Result<String, Fault> {
    match text.trim() {
        "" => Err(Fault::invalid("Give a reason. It is kept with the hold.")),
        t if t.len() > 1000 => Err(Fault::invalid("Give a reason of at most 1,000 characters.")),
        t => Ok(t.to_owned()),
    }
}
fn find(v: &View, id: &str) -> Result<Hold, Fault> {
    may(v)?;
    v.get::<Hold>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such hold"))
}
fn standing(v: &View, id: &str) -> Result<Hold, Fault> {
    let h = find(v, id)?;
    if h.ended.is_some() {
        Err(Fault::conflict("This hold has ended. Begin another one if you need it."))
    } else {
        Ok(h)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "HoldsNothing")]
pub struct Nothing {}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Holds {
    /// Those that stand first, and in each group the newest first.
    pub holds: Vec<HoldShown>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HoldShown {
    #[serde(flatten)]
    pub hold: Hold,
    /// How many versions it kept so far that were deleted or changed. An announced export of the
    /// organization has them.
    pub kept: usize,
    /// Its time to be confirmed has come.
    pub due: bool,
}
operation!(List: Nothing => Holds, "holds.list", "Legal holds", "What is kept despite deletion and retention, with who decided it, when and why. Only owners who are people can see it. What was kept is not shown here: an export of the organization with private conversations has it.");
impl Query for List {
    fn run(v: &View, _: Nothing) -> Result<Holds, Fault> {
        may(v)?;
        let mut all = v.list::<Hold>(&(), None, usize::MAX)?.items;
        all.sort_by_key(|h| (h.ended.is_some(), std::cmp::Reverse(h.at), h.id.clone()));
        let shown = |hold: Hold| {
            let kept = v.list::<Kept>(&(&hold.id,), None, usize::MAX)?.items.len();
            Ok(HoldShown { kept, due: hold.ended.is_none() && hold.confirm_by <= v.now(), hold })
        };
        Ok(Holds { holds: all.into_iter().map(shown).collect::<Result<_, Fault>>()? })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct BeginHold {
    pub on: Whose,
    /// Why, such as the name of a case. Only owners read it.
    pub reason: String,
    /// After how many days you are asked whether it is still needed: 90 if left out, at most 366.
    #[serde(default)]
    pub days: Option<u32>,
}
operation!(Begin: BeginHold => Hold, "holds.begin", "Begin legal hold", "From now on, keeps what a member wrote, or what is in a place, although someone deletes or changes it or its time is over. To everyone else it still looks deleted. Nobody is told but the owners. What was deleted before cannot be brought back.", NEEDS_PERSON);
impl Command for Begin {
    fn run(tx: &mut Tx, i: BeginHold) -> Result<Hold, Fault> {
        may(tx)?;
        let reason = reason(&i.reason)?;
        let days = i.days.unwrap_or(USUAL);
        if !(1..=MOST).contains(&days) {
            return Err(Fault::invalid("Choose between 1 and 366 days."));
        }
        let there =
            tx.as_system("an owner can name what they cannot see, and learns nothing about it", |tx| match &i.on {
                Whose::Member(m) => Ok(tx.get::<Member>(m)?.is_some()),
                Whose::Place(p) => Ok(tx.get::<Place>(&p.0)?.is_some()),
            })?;
        if !there {
            return Err(Fault::not_found("such member or place"));
        }
        let all = tx.list::<Hold>(&(), None, usize::MAX)?.items;
        if all.iter().any(|h| h.ended.is_none() && h.on == i.on && h.reason == reason) {
            return Err(Fault::conflict(
                "There is a hold on this for the same reason already. Renew that one, or give another reason.",
            ));
        }
        let (id, at) = (tx.new_id(), tx.now());
        let confirm_by = at + u64::from(days) * DAY;
        let h =
            Hold { id, on: i.on, reason, by: tx.actor().author(), at, days, confirm_by, confirmed: None, ended: None };
        tx.put(&h)?;
        ask_at(tx, &h)?;
        tx.emit(&h.scope(), &subject(&h.id), &HoldBegan { hold: h.id.clone() })?;
        Ok(h)
    }
}
fn ask_at(tx: &mut Tx, h: &Hold) -> Result<(), Fault> {
    tx.at(ASK, &h.scope(), json!({ "hold": h.id, "due": h.confirm_by }), h.confirm_by).map(drop)
}
fn ask(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["hold"].as_str().unwrap_or_default().to_owned();
    let Some(h) = tx.get::<Hold>(&id)?.filter(|h| h.ended.is_none() && payload["due"] == h.confirm_by) else {
        return Ok(());
    };
    tx.emit(&h.scope(), &subject(&id), &HoldAsked { hold: id.clone() })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DecideHold {
    pub hold: String,
    pub reason: String,
}
operation!(Confirm: DecideHold => Hold, "holds.confirm", "Confirm legal hold", "Says that a legal hold is still needed, and why. Its owners are asked again after the same time.", NEEDS_PERSON);
impl Command for Confirm {
    fn run(tx: &mut Tx, i: DecideHold) -> Result<Hold, Fault> {
        let mut h = standing(tx, &i.hold)?;
        let at = tx.now();
        h.confirmed = Some(Said { by: tx.actor().author(), at, reason: reason(&i.reason)? });
        h.confirm_by = at + u64::from(h.days) * DAY;
        tx.put(&h)?;
        ask_at(tx, &h)?;
        tx.emit(&h.scope(), &subject(&h.id), &HoldConfirmed { hold: h.id.clone() })?;
        Ok(h)
    }
}
operation!(End: DecideHold => Hold, "holds.end", "End legal hold", "Ends a legal hold. What it kept is erased for good, unless another hold keeps it too. That there was a hold stays on record.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for End {
    fn run(tx: &mut Tx, i: DecideHold) -> Result<Hold, Fault> {
        let mut h = standing(tx, &i.hold)?;
        h.ended = Some(Said { by: tx.actor().author(), at: tx.now(), reason: reason(&i.reason)? });
        tx.put(&h)?;
        let now = tx.now();
        tx.at(CLEAR, &h.scope(), json!({ "hold": h.id }), now)?;
        tx.emit(&h.scope(), &subject(&h.id), &HoldEnded { hold: h.id.clone() })?;
        Ok(h)
    }
}
/// A few copies at a time, because there can be many.
fn clear(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["hold"].as_str().unwrap_or_default().to_owned();
    let page = tx.list::<Kept>(&(&id,), None, FEW)?;
    for k in &page.items {
        tx.remove(k)?;
    }
    let now = tx.now();
    if page.next.is_some() { tx.at(CLEAR, &Scope::owners(), payload.clone(), now).map(drop) } else { Ok(()) }
}
