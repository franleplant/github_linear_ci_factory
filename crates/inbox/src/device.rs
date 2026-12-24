//! The browsers that alert someone while Plumbline is closed (NAV-17). What is shown there is what
//! they chose for the browser in [`crate::routes`], and it is written when it is sent, as whoever it
//! goes to.
//!
//! The company behind a browser passes an alert on. It learns the address of this installation and
//! when something was sent, and not what it says, because only the browser can open it.

use crate::home::{self, Action};
use crate::model::{DevicesChanged, Kind, operation, subject};
use crate::ops::me;
use crate::routes::Out;
use kernel::log::sha256_hex;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Sends one alert to one browser. An effect, whose payload is an [`Alert`]. Its result is `gone` if
/// that browser takes no more of them.
pub const PUSH: &str = "inbox.push";
/// The browsers that one person can have. The one added longest ago makes room.
const MOST: usize = 10;
/// The most answers that an alert offers. More do not fit on the alerts of most devices.
const ANSWERS: usize = 2;
const TITLE: usize = 200;

/// What a browser has to be given to accept alerts from this installation: half of a pair of keys, in
/// base64url. Without it there are none.
pub struct PublicKey(pub String);

/// One browser of one person.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub member: String,
    pub id: String,
    /// What the person calls it, or what it says about itself.
    pub name: String,
    pub added: u64,
    /// Where to send. Whoever knows it can send there, so it is shown to nobody.
    pub address: String,
    /// What only that browser can open is sealed with these two, in base64url.
    pub key: String,
    pub secret: String,
    /// Alerts there show what they are about, which others may see on a locked screen.
    #[serde(default)]
    pub whole: bool,
}
impl Record for Device {
    const TABLE: &'static str = "inbox_device";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.member.clone(), self.id.clone())
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
}
pub(crate) fn of(v: &View, member: &str) -> Result<Vec<Device>, Fault> {
    let mut all = v.list::<Device>(&(member,), None, usize::MAX)?.items;
    all.sort_by(|a, b| (a.added, &a.id).cmp(&(b.added, &b.id)));
    Ok(all)
}

/// What an alert is made from. No text that people wrote, so it is read when it is sent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alert {
    pub member: String,
    pub device: String,
    pub about: String,
    pub seq: u64,
    pub what: String,
    /// It is only to see whether alerts arrive.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub test: bool,
}
/// Puts an alert on its way to each of their browsers.
pub(crate) fn alert(tx: &mut Tx, o: &Out) -> Result<(), Fault> {
    let (member, about) = (o.member.clone(), o.about.clone());
    for d in of(tx, &member)? {
        let a = Alert {
            member: member.clone(),
            device: d.id,
            about: about.clone(),
            seq: o.line.seq,
            what: o.line.what.clone(),
            test: false,
        };
        tx.effect(PUSH, &Scope::member(&member), serde_json::to_value(a)?, tx.now())?;
    }
    Ok(())
}

/// An answer that can be given from an alert.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Answer {
    pub label: String,
    pub op: String,
    pub input: Value,
}
/// An alert as it is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub to: Device,
    pub about: String,
    /// What it is about, if the person wants that shown there.
    pub title: Option<String>,
    /// Whose doing it is.
    pub from: Option<String>,
    pub what: String,
    pub answers: Vec<Answer>,
    /// They were asked for something, so a device that saves power should not hold it back.
    pub pressing: bool,
}
/// Writes an alert with what its reader can read now. Nothing if it was dealt with or cleared in the
/// meantime, is too old to be news, or if they took the browser off (G8).
pub fn write(engine: &Engine, realm: &str, alert: &Value, now: u64) -> Result<Option<Shown>, Fault> {
    let a: Alert = serde_json::from_value(alert.clone())?;
    let reader = Actor::member(&a.member, "system");
    let (shown, _) = engine.look(realm, reader, now, |v| {
        if !v.get::<Member>(&a.member)?.is_some_and(|m| m.is_active_person()) {
            return Ok(None);
        }
        let Some(to) = v.get::<Device>(&(a.member.clone(), a.device.clone()))? else { return Ok(None) };
        if a.test {
            let what = "Alerts from Plumbline arrive here.".into();
            return Ok(Some(Shown {
                to,
                about: a.about.clone(),
                title: None,
                from: None,
                what,
                answers: vec![],
                pressing: true,
            }));
        }
        let out = v.get::<Out>(&(a.member.clone(), a.seq, a.about.clone(), a.what.clone()))?;
        let Some(out) = out.filter(|o| o.browser) else { return Ok(None) };
        if v.level(&out.line.place)? < Level::Read {
            return Ok(None);
        }
        let from = match &out.line.by {
            Some(by) => v.get::<Member>(&by.member)?.map(|m| m.name),
            None => None,
        };
        let title = match to.whole {
            true => (v.service::<crate::Sources>()?.title)(v, &a.about)?.map(|t| t.chars().take(TITLE).collect()),
            false => None,
        };
        let pressing = matches!(out.line.kind, Kind::Decision | Kind::Request | Kind::Mention);
        // Nobody should answer a question that they were not shown.
        let answers = if to.whole { answers(v, &a.member, &a.about)? } else { vec![] };
        Ok(Some(Shown { to, about: a.about.clone(), title, from, what: out.line.what, answers, pressing }))
    })?;
    Ok(shown)
}
/// The options of a decision, if there are few. An approval (FAC-9), and all else that Now has a
/// button for, needs more than a glance and opens Plumbline.
fn answers(v: &View, me: &str, about: &str) -> Result<Vec<Answer>, Fault> {
    if !about.starts_with("decision:") {
        return Ok(vec![]);
    }
    let needs = home::in_order(v, me, &home::teams(v, me)?)?;
    let actions = needs.into_iter().find(|n| n.about == about).map(|n| n.actions).unwrap_or_default();
    if actions.len() > ANSWERS || actions.iter().any(|a| a.op != "decisions.answer") {
        return Ok(vec![]);
    }
    let answer = |a: Action| Some(Answer { label: a.label?, op: a.op, input: a.input });
    Ok(actions.into_iter().filter_map(answer).collect())
}
/// What came of sending one.
pub(crate) fn sent(tx: &mut Tx, alert: &Value, result: &Value) -> Result<(), Fault> {
    let a: Alert = serde_json::from_value(alert.clone())?;
    let key = (a.member.clone(), a.device);
    match tx.get::<Device>(&key)? {
        Some(d) if result["gone"] == true => {
            tx.remove(&d)?;
            tx.emit(&d.scope(), &subject(&a.member), &DevicesChanged { member: a.member, device: d.id })
        }
        _ => Ok(()),
    }
}

/// One of your browsers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AlertDevice {
    pub id: String,
    pub name: String,
    /// Milliseconds since 1970.
    pub added: u64,
    /// Alerts there show the title of what they are about, and the options of a decision.
    pub whole: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AlertDevices {
    /// Added first, first.
    pub items: Vec<AlertDevice>,
    /// What a browser is given to accept alerts from here. Absent if this installation sends none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_key: Option<String>,
}
fn devices(v: &View, member: &str) -> Result<AlertDevices, Fault> {
    let shown = |d: Device| AlertDevice { id: d.id, name: d.name, added: d.added, whole: d.whole };
    let items = of(v, member)?.into_iter().map(shown);
    Ok(AlertDevices { items: items.collect(), public_key: v.service::<PublicKey>().ok().map(|k| k.0.clone()) })
}
operation!(List: crate::ops::Nothing => AlertDevices, "inbox.devices", "Browsers that alert you", "The browsers and phones that alert you while Plumbline is closed, about what you chose for the browser in the notification settings.");
impl Query for List {
    fn run(v: &View, _: crate::ops::Nothing) -> Result<AlertDevices, Fault> {
        devices(v, &me(v)?)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AddIn {
    /// What to call it, such as `Phone`.
    pub name: String,
    /// The `endpoint` of the browser's push subscription. It starts with `https://`.
    pub address: String,
    /// Its key `p256dh`, in base64url.
    pub key: String,
    /// Its secret `auth`, in base64url.
    pub secret: String,
    /// Show there what an alert is about, also on a locked screen, and let a decision be answered from
    /// it. Without this, an alert says only what kind of thing it is and whose doing.
    #[serde(default)]
    pub whole: Option<bool>,
}
operation!(Add: AddIn => AlertDevices, "inbox.add_device", "Alert me in this browser", "Alerts you in a browser or on a phone while Plumbline is closed, about what you chose for the browser in the notification settings. The browser gives the address and the keys. Adding the same one again renews it.");
impl Command for Add {
    fn run(tx: &mut Tx, i: AddIn) -> Result<AlertDevices, Fault> {
        let member = me(tx)?;
        if !tx.get::<Member>(&member)?.is_some_and(|m| m.is_active_person()) {
            return Err(Fault::invalid(
                "Only a person has a browser. Agents find what is new for them with inbox.list.",
            ));
        }
        let name = i.name.trim().to_owned();
        if name.is_empty() || name.chars().count() > 100 {
            return Err(Fault::invalid("Give the browser a name of at most 100 characters."));
        }
        // 65 and 16 bytes. Whether the key is one shows when something is sealed with it.
        let is_base64 = |s: &str, long: usize| {
            s.len() == long && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
        };
        let is_address = i.address.starts_with("https://") || i.address.starts_with("http://localhost");
        if !is_address || i.address.len() > 2000 || !is_base64(&i.key, 87) || !is_base64(&i.secret, 22) {
            return Err(Fault::invalid(
                "This is not what a browser gives for alerts. Choose \"Alert me on this device\" in the notification settings, which sends it.",
            ));
        }
        let id = sha256_hex(i.address.as_bytes()).chars().take(12).collect::<String>();
        let old = tx.get::<Device>(&(member.clone(), id.clone()))?;
        let whole = i.whole.unwrap_or(old.as_ref().is_some_and(|o| o.whole));
        let added = old.map_or(tx.now(), |o| o.added);
        let (address, key, secret) = (i.address, i.key, i.secret);
        let new = Device { member: member.clone(), id, name, added, address, key, secret, whole };
        tx.put(&new)?;
        let all = of(tx, &member)?;
        let over = all.len().saturating_sub(MOST);
        for d in all.iter().filter(|d| d.id != new.id).take(over) {
            tx.remove(d)?;
        }
        tx.emit(&new.scope(), &subject(&member), &DevicesChanged { member: member.clone(), device: new.id })?;
        devices(tx, &member)
    }
}

fn yours(tx: &Tx, member: &str, id: String) -> Result<Device, Fault> {
    let d = tx.get::<Device>(&(member.to_owned(), id))?;
    d.ok_or_else(|| Fault::invalid("You have no such browser. inbox.devices lists yours."))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ShowIn {
    /// From `inbox.devices`.
    pub device: String,
    /// Whether alerts there show what they are about.
    pub whole: bool,
}
operation!(Show: ShowIn => AlertDevices, "inbox.show_in_alerts", "Choose what alerts show", "Chooses whether alerts in one of your browsers or phones show what they are about, which others can then read on a locked screen. If not, they say only what kind of thing it is and whose doing.");
impl Command for Show {
    fn run(tx: &mut Tx, i: ShowIn) -> Result<AlertDevices, Fault> {
        let member = me(tx)?;
        let d = yours(tx, &member, i.device)?;
        tx.put(&Device { whole: i.whole, ..d.clone() })?;
        tx.emit(&d.scope(), &subject(&member), &DevicesChanged { member: member.clone(), device: d.id })?;
        devices(tx, &member)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TestIn {
    /// From `inbox.devices`.
    pub device: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Tested {
    /// The browser that it was sent to.
    pub name: String,
}
operation!(Test: TestIn => Tested, "inbox.test_alert", "Send a test alert", "Sends an alert to one of your browsers or phones, to see whether it arrives.");
impl Command for Test {
    fn run(tx: &mut Tx, i: TestIn) -> Result<Tested, Fault> {
        let member = me(tx)?;
        let d = yours(tx, &member, i.device)?;
        let (about, what) = (subject(&member), String::new());
        let a = Alert { member: member.clone(), device: d.id, about, seq: 0, what, test: true };
        tx.effect(PUSH, &Scope::member(&member), serde_json::to_value(a)?, tx.now())?;
        Ok(Tested { name: d.name })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RemoveIn {
    /// From `inbox.devices`.
    pub device: String,
}
operation!(Remove: RemoveIn => AlertDevices, "inbox.remove_device", "Stop alerts in a browser", "Stops the alerts in one of your browsers or phones, such as one you no longer have.");
impl Command for Remove {
    fn run(tx: &mut Tx, i: RemoveIn) -> Result<AlertDevices, Fault> {
        let member = me(tx)?;
        let d = yours(tx, &member, i.device)?;
        tx.remove(&d)?;
        tx.emit(&d.scope(), &subject(&member), &DevicesChanged { member: member.clone(), device: d.id })?;
        devices(tx, &member)
    }
}
