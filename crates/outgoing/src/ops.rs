use crate::model::*;
use crate::{REPEAT, SEND, sign};
use files::store::Files;
use kernel::access::Place;
use kernel::event::Event;
use kernel::tx::{Happened, Page};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use work::Work;

const SECOND: u64 = 1000;
const MINUTE: u64 = 60 * SECOND;
const HOUR: u64 = 60 * MINUTE;
/// How long to wait after each failure. About three days in all.
pub const WAITS: [u64; 9] =
    [5 * SECOND, MINUTE, 5 * MINUTE, 30 * MINUTE, 2 * HOUR, 5 * HOUR, 10 * HOUR, 24 * HOUR, 30 * HOUR];
/// Each event is matched with every address, so there are only so many.
const MOST: usize = 50;
const KEEP: usize = 20;

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $flag:ident)*) => {
        pub struct $name;
        impl Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            $(const $flag: bool = true;)*
            type In = $in;
            type Out = $out;
        }
    };
}

/// An address as it is shown.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AddressView {
    pub id: String,
    pub name: String,
    pub url: String,
    pub place: Scope,
    /// The kinds of event it is sent. Empty for all.
    pub kinds: Vec<String>,
    pub active: bool,
    /// Why it is not active, if Plumbline stopped it.
    pub problem: Option<String>,
    /// Whoever set it up. It is sent only what they can see.
    pub by: String,
    /// The program that did it for them, if one did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client: Option<String>,
    /// Milliseconds since 1970.
    pub created: u64,
    /// Checks the signature on what arrives.
    pub public_key: String,
}
fn show(v: &View, a: Address) -> Result<AddressView, Fault> {
    let public_key = sign::public(v.service::<Files>()?, &a.key_name())?;
    let (by, client, place) = (a.authority.member, a.authority.client, a.place);
    let Address { id, name, url, kinds, active, problem, created, .. } = a;
    Ok(AddressView { id, name, url, place, kinds, active, problem, by, client, created, public_key })
}
impl Address {
    /// Names its signing key.
    pub fn key_name(&self) -> String {
        format!("{}/{}", self.id, self.key)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Which {
    pub address: String,
}
fn find(v: &View, id: &str) -> Result<Address, Fault> {
    let a = v.get::<Address>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such address"))?;
    // It can hold a password for the other service, so only those who manage it see it.
    v.require(&a.place, Level::Manage)?;
    Ok(a)
}

fn checked(tx: &Tx, name: &str, url: &str, kinds: &[String]) -> Result<(), Fault> {
    if name.trim().is_empty() || name.chars().count() > 100 {
        return Err(Fault::invalid("Give it a name of up to 100 characters."));
    }
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    let host = rest.and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or_default();
    if host.is_empty() || url.len() > 2000 || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(Fault::invalid("Give a web address in full, such as https://example.com/plumbline."));
    }
    let known = &tx.registry().events;
    let fits = |k: &String| known.keys().any(|e| e == k || (k.ends_with('.') && e.starts_with(k.as_str())));
    match kinds.iter().find(|k| !fits(k)) {
        Some(k) => Err(Fault::invalid(format!(
            "There is no event called {k}. The documentation lists them under reference/events. A name that ends in a dot, such as ticket., stands for all that start with it."
        ))),
        None => Ok(()),
    }
}

operation!(Create: CreateIn => AddressView, "outgoing.create", "New outgoing address", "Sends what happens to a web address of yours, as signed web requests. It gets only what you can see yourself.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateIn {
    pub name: String,
    /// Such as `https://example.com/plumbline`.
    pub url: String,
    /// The kinds of event to send, such as `ticket.closed`, or `ticket.` for all about tickets. All kinds, if left out.
    #[serde(default)]
    pub kinds: Vec<String>,
    /// Only what happens here, such as `team:core`. The whole organization, if left out.
    #[serde(default)]
    pub place: Option<Scope>,
}
impl Command for Create {
    fn run(tx: &mut Tx, i: CreateIn) -> Result<AddressView, Fault> {
        let place = i.place.unwrap_or_else(Scope::org);
        if place != Scope::org() && tx.get::<Place>(&place.0)?.is_none() {
            return Err(Fault::not_found("such place"));
        }
        tx.require(&place, Level::Manage)?;
        checked(tx, &i.name, &i.url, &i.kinds)?;
        let all = tx.as_system("the limit counts those of others too", |tx| tx.list::<Address>(&(), None, MOST))?;
        if all.items.len() == MOST {
            return Err(Fault::conflict(format!(
                "There are {MOST} addresses already, which is the most. Remove one that is not needed."
            )));
        }
        let a = Address {
            id: tx.new_id(),
            name: i.name.trim().into(),
            url: i.url,
            place,
            kinds: i.kinds,
            active: true,
            problem: None,
            authority: tx.actor().clone(),
            created: tx.now(),
            key: 1,
        };
        save(tx, a)
    }
}
fn save(tx: &mut Tx, a: Address) -> Result<AddressView, Fault> {
    tx.put(&a)?;
    tx.emit(&a.place, &a.subject(), &Changed { address: a.id.clone(), removed: false })?;
    show(tx, a)
}

operation!(Edit: EditIn => AddressView, "outgoing.edit", "Edit outgoing address", "Changes where events are sent, which ones, or whether they are sent at all. From then on it is sent what you can see.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EditIn {
    pub address: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub kinds: Option<Vec<String>>,
    /// Stops and starts it. What happens while it is stopped is not sent later.
    #[serde(default)]
    pub active: Option<bool>,
    /// Make a new signing key. What is sent from then on is signed with it.
    #[serde(default)]
    pub new_key: bool,
}
impl Command for Edit {
    fn run(tx: &mut Tx, i: EditIn) -> Result<AddressView, Fault> {
        let mut a = find(tx, &i.address)?;
        a.name = i.name.map_or(a.name, |n| n.trim().to_owned());
        a.url = i.url.unwrap_or(a.url);
        a.kinds = i.kinds.unwrap_or(a.kinds);
        if let Some(active) = i.active {
            (a.active, a.problem) = (active, None);
        }
        a.key += u64::from(i.new_key);
        // Otherwise someone could point it at their own server and see more than they may.
        a.authority = tx.actor().clone();
        checked(tx, &a.name, &a.url, &a.kinds)?;
        save(tx, a)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Removed {}
operation!(Remove: Which => Removed, "outgoing.remove", "Remove outgoing address", "Stops sending to an address for good. What is still on its way is not sent.", DESTRUCTIVE);
impl Command for Remove {
    fn run(tx: &mut Tx, i: Which) -> Result<Removed, Fault> {
        let a = find(tx, &i.address)?;
        tx.remove(&a)?;
        tx.emit(&a.place, &a.subject(), &Changed { address: a.id.clone(), removed: true })?;
        Ok(Removed {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Nothing {}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Addresses {
    pub addresses: Vec<AddressView>,
}
operation!(List: Nothing => Addresses, "outgoing.list", "Outgoing web requests", "The addresses you manage that are told what happens in the organization.");
impl Query for List {
    fn run(v: &View, _: Nothing) -> Result<Addresses, Fault> {
        let mut addresses = Vec::new();
        for a in v.list::<Address>(&(), None, MOST)?.items {
            if v.level(&a.place)? >= Level::Manage {
                addresses.push(show(v, a)?);
            }
        }
        Ok(Addresses { addresses })
    }
}
operation!(Get: Which => AddressView, "outgoing.address", "Outgoing address", "One address that is told what happens, and the key that checks what it is sent.");
impl Query for Get {
    fn run(v: &View, i: Which) -> Result<AddressView, Fault> {
        let a = find(v, &i.address)?;
        show(v, a)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeliveriesIn {
    pub address: String,
    /// Only those whose every attempt failed.
    #[serde(default)]
    pub failed: bool,
    #[serde(default)]
    pub after: Option<String>,
}
operation!(Deliveries: DeliveriesIn => Page<Delivery>, "outgoing.deliveries", "Deliveries", "What was sent to an address, newest first, with each attempt and what came of it.");
impl Query for Deliveries {
    fn run(v: &View, i: DeliveriesIn) -> Result<Page<Delivery>, Fault> {
        let a = find(v, &i.address)?;
        if i.failed {
            v.by::<Delivery>("failed", &(&a.id, false), i.after.as_deref(), 50)
        } else {
            v.by::<Delivery>("address", &(&a.id,), i.after.as_deref(), 50)
        }
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichDelivery {
    pub delivery: String,
}
fn find_delivery(v: &View, id: &str) -> Result<(Address, Delivery), Fault> {
    let d = v.get::<Delivery>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such delivery"))?;
    Ok((find(v, &d.address)?, d))
}
operation!(One: WhichDelivery => Delivery, "outgoing.delivery", "Delivery", "One web request: exactly what is sent, and each attempt.");
impl Query for One {
    fn run(v: &View, i: WhichDelivery) -> Result<Delivery, Fault> {
        Ok(find_delivery(v, &i.delivery)?.1)
    }
}

/// Puts one on its way. A later call takes the place of this one, so each is only ever sent once at a time.
fn send(tx: &mut Tx, mut d: Delivery, due: u64) -> Result<Delivery, Fault> {
    (d.state, d.next, d.turn) = (State::Waiting, Some(due), d.turn + 1);
    tx.put(&d)?;
    // The time does not tell two of them apart: an earlier one can be due at the same moment.
    tx.effect(SEND, &d.place, json!({ "delivery": d.id, "turn": d.turn }), due)?;
    Ok(d)
}
/// The one that an effect was made for, unless it has come to rest or is to be sent at another time.
fn on_its_way(v: &View, payload: &Value) -> Result<Option<Delivery>, Fault> {
    let id = payload["delivery"].as_str().unwrap_or_default().to_owned();
    let this = |d: &Delivery| match payload["turn"].as_u64() {
        Some(turn) => d.turn == turn,
        // Put on its way before there were turns.
        None => d.turn == 0 && d.next == payload["due"].as_u64(),
    };
    Ok(v.get::<Delivery>(&id)?.filter(|d| d.state == State::Waiting && this(d)))
}
fn delivery(tx: &mut Tx, a: &Address, body: &Body, place: &Scope) -> Result<Delivery, Fault> {
    Ok(Delivery {
        id: tx.new_id(),
        address: a.id.clone(),
        kind: body.kind.clone(),
        place: place.clone(),
        body: serde_json::to_string(body)?,
        state: State::Waiting,
        created: tx.now(),
        next: None,
        attempts: Vec::new(),
        failures: 0,
        turn: 0,
    })
}
fn told(tx: &Tx, h: &Happened) -> Body {
    let e = &h.event;
    Body {
        kind: e.kind.clone(),
        timestamp: h.at,
        data: BodyData {
            organization: tx.realm().into(),
            seq: h.seq,
            subject: e.subject.clone(),
            place: e.scope.0.clone(),
            by: h.actor.member.clone(),
            route: h.actor.route.clone(),
            untrusted: e.untrusted,
            event: e.data.clone(),
        },
    }
}

operation!(Try: Which => Delivery, "outgoing.try", "Send a test", "Sends a request of the kind outgoing.test to an address now, to see whether it arrives.");
impl Command for Try {
    fn run(tx: &mut Tx, i: Which) -> Result<Delivery, Fault> {
        let a = find(tx, &i.address)?;
        let (kind, subject, scope) = ("outgoing.test".into(), a.subject(), a.place.clone());
        let event = Event { kind, subject, scope, data: json!({}), untrusted: false, audited: false };
        let h = Happened { seq: tx.seq(), at: tx.now(), actor: tx.actor().clone(), event };
        let d = delivery(tx, &a, &told(tx, &h), &a.place)?;
        let now = tx.now();
        send(tx, d, now)
    }
}

operation!(Repeat: WhichDelivery => Delivery, "outgoing.repeat", "Send again", "Sends a request again now, with the same id and content, whether or not it arrived before.");
impl Command for Repeat {
    fn run(tx: &mut Tx, i: WhichDelivery) -> Result<Delivery, Fault> {
        let (_, mut d) = find_delivery(tx, &i.delivery)?;
        // Between attempts, this is the next one.
        if d.state == State::Waiting && d.next.is_none_or(|n| n <= tx.now()) {
            return Err(Fault::conflict("This is on its way already. Wait for what comes of it."));
        }
        d.failures = 0;
        let now = tx.now();
        tx.as_system("they manage the address and can see what it says", |tx| send(tx, d, now))
    }
}

operation!(RepeatAll: Which => Work, "outgoing.repeat_failed", "Send all that failed again", "Sends every request to an address again whose attempts all failed, a few at a time. Answers at once with the work, to follow or cancel.");
impl Command for RepeatAll {
    fn run(tx: &mut Tx, i: Which) -> Result<Work, Fault> {
        let a = find(tx, &i.address)?;
        let of = tx.by::<Delivery>("failed", &(&a.id, false), None, 100_000)?.items.len() as u64;
        if of == 0 {
            return Err(Fault::conflict("Nothing has failed that is not on its way again."));
        }
        let w = work::start(tx, Self::NAME, &a.subject(), &a.place, Some(of))?;
        let next = json!({ "work": w.id, "address": a.id, "by": tx.actor() });
        tx.at(REPEAT, &a.place, next, tx.now())?;
        Ok(w)
    }
}
/// A part of it each second, so that the receiver is not overrun.
pub(crate) fn repeat_some(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    const PART: usize = 20;
    let (work, address) =
        (payload["work"].as_str().unwrap_or_default(), payload["address"].as_str().unwrap_or_default());
    let by: Actor = serde_json::from_value(payload["by"].clone())?;
    if !work::goes_on(tx, work)? {
        return Ok(());
    }
    let Some(a) = tx.get::<Address>(&address.to_owned())? else {
        return work::end(tx, work, Some("The address was removed.".into()));
    };
    let mut done = 0;
    let mut after = None;
    'all: loop {
        let page = tx.by::<Delivery>("failed", &(&a.id, false), after.as_deref(), PART)?;
        for mut d in page.items {
            // Whoever asked may since have lost sight of some.
            if tx.level_for(&by, &d.place)? < Level::Read {
                continue;
            }
            d.failures = 0;
            let now = tx.now();
            send(tx, d, now)?;
            done += 1;
            if done == PART {
                break 'all;
            }
        }
        after = page.next;
        if after.is_none() {
            break;
        }
    }
    work::advance(tx, work, done as u64)?;
    let w = tx.get::<Work>(&work.to_owned())?;
    if done < PART || w.is_some_and(|w| w.of.is_some_and(|of| w.done >= of)) {
        return work::end(tx, work, None);
    }
    tx.at(REPEAT, &a.place, payload.clone(), tx.now() + SECOND).map(drop)
}

fn is_for(a: &Address, e: &Event) -> bool {
    a.active && a.wants(&e.kind) && (a.place == Scope::org() || a.place == e.scope)
}
pub(crate) fn concerns(v: &View, e: &Event) -> Result<bool, Fault> {
    Ok(v.list::<Address>(&(), None, MOST)?.items.iter().any(|a| is_for(a, e)))
}

/// Just after anything happens: one request for each address that wants it and whose owner can see
/// it. What happened before an address was set up is not for it.
pub(crate) fn send_on(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let e = &h.event;
    for a in tx.list::<Address>(&(), None, MOST)?.items {
        if !is_for(&a, e) || h.at < a.created || tx.level_for(&a.authority, &e.scope)? < Level::Read {
            continue;
        }
        let d = delivery(tx, &a, &told(tx, h), &e.scope)?;
        let now = tx.now();
        send(tx, d, now)?;
    }
    Ok(())
}

/// What the server needs in order to send one. `None` if it is not to be sent any more.
#[derive(Debug, PartialEq)]
pub struct ToSend {
    pub url: String,
    pub id: String,
    pub body: String,
    pub signature: String,
}
pub fn to_send(v: &View, payload: &Value) -> Result<Option<ToSend>, Fault> {
    let Some(d) = on_its_way(v, payload)? else { return Ok(None) };
    let Some(a) = v.get::<Address>(&d.address)? else { return Ok(None) };
    // Access may have ended since it happened.
    if v.level_for(&a.authority, &d.place)? < Level::Read {
        return Ok(None);
    }
    let signature = sign::signature(v.service::<Files>()?, &a.key_name(), &d.id, v.now() / 1000, &d.body)?;
    Ok(Some(ToSend { url: a.url, id: d.id, body: d.body, signature }))
}

/// What came of sending one: an [`Attempt`], or null if it was not to be sent any more.
pub(crate) fn sent(tx: &mut Tx, payload: &Value, result: &Value) -> Result<(), Fault> {
    let Some(mut d) = on_its_way(tx, payload)? else { return Ok(()) };
    let a = tx.get::<Address>(&d.address)?;
    let Some(attempt) = serde_json::from_value::<Option<Attempt>>(result.clone())? else {
        (d.state, d.next) = (State::Failed, None);
        return tx.put(&d);
    };
    let arrived = attempt.status.is_some_and(|s| (200..300).contains(&s));
    let gone = attempt.status == Some(410);
    d.attempts.push(attempt);
    let extra = d.attempts.len().saturating_sub(KEEP);
    d.attempts.drain(..extra);
    if arrived {
        (d.state, d.next, d.failures) = (State::Delivered, None, 0);
        return tx.put(&d);
    }
    d.failures += 1;
    // A test is sent once. Someone is waiting to see what comes of it.
    let wait = WAITS.get(d.failures - 1).filter(|_| !gone && d.kind != "outgoing.test");
    if let (Some(wait), Some(_)) = (wait, &a) {
        let due = tx.now() + wait;
        return send(tx, d, due).map(drop);
    }
    (d.state, d.next) = (State::Failed, None);
    tx.put(&d)?;
    // Nothing sent since this one was made has arrived, or it says that it does not want any.
    let Some(mut a) = a.filter(|a| a.active && d.kind != "outgoing.test") else { return Ok(()) };
    let recent = tx.by::<Delivery>("address", &(&a.id,), None, 1000)?.items;
    let nothing_arrives = recent.iter().filter(|r| r.created >= d.created).all(|r| r.state != State::Delivered);
    if gone || nothing_arrives {
        a.active = false;
        a.problem = Some(if gone {
            "The address answered that it is gone (410). Make it active again when it is back.".into()
        } else {
            "Nothing arrived there for days. Make it active again when it is back, and send again what failed.".into()
        });
        tx.put(&a)?;
        tx.emit(&a.place, &a.subject(), &Stopped { address: a.id.clone() })?;
    }
    Ok(())
}
