//! Connections to outside services (FAC-19). A connection is a place, such as `connection:sentry`:
//! whoever can read it can use it through agents, and what comes from it can only be put where
//! nobody else reads (FAC-27). The services are described by the files in `services/`. Any MCP
//! server says itself which tools it has.
//!
//! Agents name its tools as `@sentry.get_issue`. `reach` carries out what they ask for.

use crate::keys::{self, AboutKey, Before, Went};
use crate::{event, operation};
use kernel::access::Place;
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use workflows::vault::{self, Vault};

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Services>()
        .query::<List>()
        .query::<Get>()
        .command::<Connect>()
        .command::<Allow>()
        .command::<FindTools>()
        .command::<Disconnect>()
        .command::<Receive>()
        .event::<Changed>()
        .event::<Gone>()
        .event::<Used>()
        .event::<KeyRefused>()
        .event::<Received>()
        .effect(LOOK, |_, _, _| Ok(()))
}
event!(Changed "connection.changed" "An outside service was connected, or its connection was changed." { connection: String });
event!(Gone "connection.removed" "An outside service was disconnected." { connection: String });
event!(KeyRefused "connection.key_refused" "A connected service refused its new key, so agents go on with the one before." { connection: String });
event!(Used "connection.used" "An agent used a tool of a connected service." { connection: String, tool: String, run: String, member: String });
/// Never in the log itself, because what a service says is text that people wrote. Workflows get it
/// with `event.data.kind`, such as `issue.created`, and all of it in `event.data.body`.
#[derive(Serialize, JsonSchema)]
pub struct Received {
    pub connection: String,
    /// What the service calls what happened, such as `issue.created`.
    pub kind: String,
    /// What it said, as it said it.
    pub body: Value,
}
impl EventType for Received {
    const KIND: &'static str = "connection.received";
    const ABOUT: &'static str = "A connected service said that something happened there.";
}

/// Asks an MCP server which tools it has, and another service whether it accepts its key.
pub(crate) const LOOK: &str = "connections.look";
/// The most that a service can send at once.
const LARGEST: usize = 1 << 20;
/// How old a signed message can be if its service says when it was sent, in milliseconds.
const FRESH: u64 = 5 * 60_000;

const FILES: [(&str, &str); 9] = [
    ("github", include_str!("../services/github.toml")),
    ("gitlab", include_str!("../services/gitlab.toml")),
    ("slack", include_str!("../services/slack.toml")),
    ("linear", include_str!("../services/linear.toml")),
    ("jira", include_str!("../services/jira.toml")),
    ("sentry", include_str!("../services/sentry.toml")),
    ("pagerduty", include_str!("../services/pagerduty.toml")),
    ("email", include_str!("../services/email.toml")),
    ("mcp", include_str!("../services/mcp.toml")),
];
#[derive(Clone, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct File {
    pub name: String,
    pub about: String,
    pub address: Option<String>,
    /// What to give as address instead, if one can have the service to oneself.
    pub own: Option<String>,
    /// What to give as key, and where to get it.
    pub key: Option<String>,
    pub key_optional: bool,
    /// The header that lets us in. `{key}` is the key, and `{base64}` the same encoded.
    pub auth: Option<(String, String)>,
    pub headers: BTreeMap<String, String>,
    /// What can be asked with any key, only to see whether it is accepted.
    pub check: Option<String>,
    /// Where the answer to that says when the key ends, as `header:x` or `body:a.b`.
    pub ends: Option<String>,
    /// Where an answer says that it failed although its status does not.
    pub fails: Option<String>,
    pub mail: bool,
    pub speaks_mcp: bool,
    pub events: Option<Events>,
    pub tools: Vec<Spec>,
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum How {
    /// HMAC-SHA256 of the body, in hexadecimal. There can be several, for a secret being replaced.
    Hmac,
    /// The same, of the time and the body.
    Slack,
    /// The same, with the time in the body.
    Linear,
    /// The secret itself.
    Token,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Events {
    /// How to make the service send them.
    setup: String,
    /// The service makes the secret, rather than we.
    #[serde(default)]
    theirs: bool,
    signature: String,
    how: How,
    /// What says what happened, joined with dots.
    kind: Vec<String>,
    /// What names one delivery, so that the same one sent twice counts once.
    #[serde(default)]
    delivery: Option<String>,
    examples: Vec<String>,
}
/// A tool of a service, as an ordinary web request.
#[derive(Clone, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct Spec {
    pub name: String,
    pub about: String,
    pub changes: bool,
    pub method: Option<String>,
    pub path: String,
    /// What it takes, all of it text, with what each is.
    pub input: BTreeMap<String, String>,
    /// What can be left out.
    pub optional: Vec<String>,
    pub headers: BTreeMap<String, String>,
    pub body: Option<Value>,
    /// The parts of the answer that are worth reading, by name.
    pub keep: Vec<String>,
}
impl Spec {
    fn schema(&self) -> Value {
        let about = |a: &String| json!({ "type": "string", "description": a });
        let properties: serde_json::Map<String, Value> =
            self.input.iter().map(|(n, a)| (n.clone(), about(a))).collect();
        let required: Vec<&String> = self.input.keys().filter(|n| !self.optional.contains(n)).collect();
        json!({ "type": "object", "additionalProperties": false, "required": required, "properties": properties })
    }
}
pub(crate) fn service(id: &str) -> Result<File, Fault> {
    let text = FILES.iter().find(|(x, _)| *x == id).ok_or_else(|| Fault::not_found("such service"))?.1;
    toml::from_str(text).map_err(|e| Fault::Broken(format!("agents: a service cannot be read: {e}")))
}

/// What can be seen of a connection. Its key and its secret cannot be read back by anyone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Connection {
    /// Its short name, as in `@sentry.get_issue` and `connection:sentry`.
    pub id: String,
    /// Which kind of service it is, such as `sentry`.
    pub service: String,
    pub name: String,
    /// Where it is reached. Nothing for email.
    pub address: Option<String>,
    pub tools: Vec<Tool>,
    pub has_key: bool,
    /// Only those who can read the connection can read what is in the service. Agents may then tell
    /// it what all of them can read. If not, a run that read something that is not public can tell
    /// it nothing.
    pub inside: bool,
    pub connected_by: kernel::Author,
    pub at: u64,
    /// The last time it sent something, if it ever did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard_at: Option<u64>,
    /// The last time an agent used one of its tools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used_at: Option<u64>,
    /// The last thing that went wrong with it, in words, until it works again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trouble: Option<String>,
    /// When its key was entered and when it ends, as far as anyone knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about_key: Option<AboutKey>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ConnectionTool")]
pub struct Tool {
    pub name: String,
    pub about: String,
    /// It changes something there. For an MCP server, this is what the server says.
    pub changes: bool,
    /// Agents can use it.
    pub allowed: bool,
    /// The server describes it differently than when it was allowed, so that has to be done again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub differs: bool,
    /// What it takes, as a JSON schema.
    pub input: Value,
}
pub fn place(id: &str) -> Scope {
    Scope(format!("connection:{id}"))
}
impl Record for Connection {
    const TABLE: &'static str = "connection";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        place(&self.id)
    }
}
/// Kept apart, where nobody can read, and sealed.
#[derive(Clone, Serialize, Deserialize)]
struct Keys {
    connection: String,
    key: Option<String>,
    #[serde(default)]
    before: Option<Before>,
    /// What the service signs with.
    secret: Option<String>,
}
impl Record for Keys {
    const TABLE: &'static str = "connection_key";
    type Key = String;
    fn key(&self) -> String {
        self.connection.clone()
    }
    fn scope(&self) -> Scope {
        Scope("connection_keys".into())
    }
}
/// The last deliveries of a service, which sends again what it thinks was lost.
#[derive(Clone, Serialize, Deserialize)]
struct Heard {
    connection: String,
    last: Vec<String>,
}
impl Record for Heard {
    const TABLE: &'static str = "connection_heard";
    type Key = String;
    fn key(&self) -> String {
        self.connection.clone()
    }
    fn scope(&self) -> Scope {
        Scope("connection_keys".into())
    }
}
const REMEMBERED: usize = 200;
const SEALED: &str = "keys are stored and used by Plumbline itself, and never shown";
/// What a sealed key is bound to. With the address in it, it cannot be sent anywhere else.
fn bound(c: &Connection) -> String {
    format!("connection {} {}", c.id, c.address.as_deref().unwrap_or_default())
}
fn bound_secret(id: &str) -> String {
    format!("connection {id} secret")
}
/// The keys of a connection, opened. For the server itself, never for an answer.
pub(crate) struct Open {
    pub key: Option<String>,
    /// The one before, until the new one was let in.
    pub before: Option<String>,
    /// Tells later whether the key is still the same.
    pub mark: Option<String>,
}
pub(crate) fn open_keys(v: &View, c: &Connection) -> Result<Open, Fault> {
    let keys = v.as_system(SEALED, |v| v.get::<Keys>(&c.id))?;
    let (mark, before) = keys.map_or((None, None), |k| (k.key, k.before.map(|b| b.sealed)));
    let open = |k: &Option<String>| match k {
        Some(k) => v.service::<Vault>()?.open(&bound(c), k).map(Some),
        None => Ok(None),
    };
    Ok(Open { key: open(&mark)?, before: open(&before)?, mark })
}
/// Which of two keys let us in. From then on only that one is there.
pub(crate) fn key_went(tx: &mut Tx, id: &str, mark: Option<&str>, went: Went) -> Result<(), Fault> {
    let now = tx.now();
    let refused = tx.as_system(SEALED, |tx| {
        let Some(k) = tx.get::<Keys>(&id.to_owned())?.filter(|k| k.key.as_deref() == mark) else { return Ok(false) };
        let Some(c) = tx.get::<Connection>(&id.to_owned())? else { return Ok(false) };
        let Some(b) = k.before.clone() else { return Ok(false) };
        let (key, about) = match went {
            Went::Before => (Some(b.sealed), AboutKey { refused: Some(now), untried: false, ..b.about }),
            _ => (k.key.clone(), AboutKey { untried: false, ..c.about_key.clone().unwrap_or_default() }),
        };
        tx.put(&Keys { key, before: None, ..k })?;
        tx.put(&Connection { about_key: Some(about), ..c })?;
        Ok(went == Went::Before)
    })?;
    if refused { tx.emit(&place(id), &place(id).0, &KeyRefused { connection: id.into() }) } else { Ok(()) }
}
/// The agents that list a tool of it.
pub fn users(v: &View, id: &str) -> Result<Vec<String>, Fault> {
    let tool = format!("@{id}.");
    keys::users(v, |d| Ok(d.tools.iter().any(|t| t.starts_with(&tool))))
}

/// Whether there is such a tool, `sentry.get_issue`, or `sentry.*`, that whoever asks can see.
pub(crate) fn is_tool(v: &View, name: &str) -> bool {
    let Some((id, tool)) = name.split_once('.') else { return false };
    let found = v.get::<Connection>(&id.to_owned()).ok().flatten();
    found.is_some_and(|c| tool == "*" || c.tools.iter().any(|t| t.name == tool))
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ServicesIn")]
pub struct ServicesIn {}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "OutsideServices")]
pub struct ServicesOut {
    pub items: Vec<ServiceView>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "OutsideService")]
pub struct ServiceView {
    pub id: String,
    pub name: String,
    pub about: String,
    /// Where it is reached, if everyone uses the same address.
    pub address: Option<String>,
    /// What to give as address, if you have the service to yourself.
    pub own_address: Option<String>,
    /// What to give as key, and where to get it. Nothing if it needs none.
    pub key: Option<String>,
    pub key_optional: bool,
    /// It says by itself when a key ends.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tells_end: bool,
    pub tools: Vec<Tool>,
    /// How to make it start workflows, if it can.
    pub setup: Option<String>,
    /// The service makes the secret for that. If not, you make one.
    pub gives_secret: bool,
    /// Some of what it can say that happened.
    pub examples: Vec<String>,
}
operation!(Services: ServicesIn => ServicesOut, "connections.services", "Services to connect", "The outside services that can be connected, what each needs, and which tools agents then have.");
impl Query for Services {
    fn run(v: &View, _: ServicesIn) -> Result<ServicesOut, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        let items = FILES.iter().map(|(id, _)| {
            let f = service(id)?;
            Ok(ServiceView {
                id: (*id).into(),
                tools: tools(&f, None),
                setup: f.events.as_ref().map(|e| e.setup.clone()),
                gives_secret: f.events.as_ref().is_some_and(|e| e.theirs),
                examples: f.events.map(|e| e.examples).unwrap_or_default(),
                name: f.name,
                about: f.about,
                address: f.address,
                own_address: f.own,
                key: f.key,
                key_optional: f.key_optional,
                tells_end: f.ends.is_some(),
            })
        });
        Ok(ServicesOut { items: items.collect::<Result<_, Fault>>()? })
    }
}
/// The tools of a service. Without a choice, those that only read are allowed.
fn tools(f: &File, chosen: Option<&[String]>) -> Vec<Tool> {
    let tool = |s: &Spec| Tool {
        name: s.name.clone(),
        about: s.about.clone(),
        changes: s.changes,
        allowed: chosen.map_or(!s.changes, |all| all.contains(&s.name)),
        differs: false,
        input: s.schema(),
    };
    f.tools.iter().map(tool).collect()
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ConnectionsIn")]
pub struct ListIn {}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "Connections")]
pub struct ListOut {
    pub items: Vec<Connection>,
}
operation!(List: ListIn => ListOut, "connections.list", "Connections", "The outside services that are connected and that you can use, with the tools each gives agents. Never their keys.");
impl Query for List {
    fn run(v: &View, _: ListIn) -> Result<ListOut, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        Ok(ListOut { items: v.list(&(), None, 200)?.items })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WhichConnection")]
pub struct Which {
    pub connection: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ConnectionPage {
    pub connection: Connection,
    pub can_manage: bool,
    /// The end of the address to which it sends what happens, after your organization's own.
    pub hook: Option<String>,
    pub setup: Option<String>,
    pub gives_secret: bool,
    /// Whether it has a secret, without which nothing it sends is accepted.
    pub listens: bool,
    pub examples: Vec<String>,
    /// Work of agents waits for it, because it does not let them in or does not answer. Only for those who manage it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stops: Option<crate::stopped::Stops>,
    /// The agents that list a tool of it, by what they are made of. Only for those who manage it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used_by: Option<Vec<String>>,
}
operation!(Get: Which => ConnectionPage, "connections.get", "Connection", "One connected service: its tools, which of them agents can use, and how it starts workflows.");
impl Query for Get {
    fn run(v: &View, i: Which) -> Result<ConnectionPage, Fault> {
        let c = v.get::<Connection>(&i.connection)?.ok_or_else(|| Fault::not_found("such connection"))?;
        let f = service(&c.service)?;
        let keys = v.as_system("only whether there is one", |v| v.get::<Keys>(&c.id))?;
        let can_manage = v.level(&place(&c.id))? >= Level::Manage;
        let who = |v: &View| users(v, &c.id);
        let used_by = can_manage.then(|| v.as_system("they manage it, and hear only which agents need it", who));
        Ok(ConnectionPage {
            can_manage,
            used_by: used_by.transpose()?,
            hook: f.events.as_ref().map(|_| format!("connections/{}", c.id)),
            setup: f.events.as_ref().map(|e| e.setup.clone()),
            gives_secret: f.events.as_ref().is_some_and(|e| e.theirs),
            stops: crate::stopped::stops(v, &c.id)?,
            listens: keys.is_some_and(|k| k.secret.is_some()),
            examples: f.events.map(|e| e.examples).unwrap_or_default(),
            connection: c,
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ConnectionConnectIn")]
pub struct ConnectIn {
    /// To change one that is connected, its short name. A new one if left out.
    #[serde(default)]
    pub connection: Option<String>,
    /// Which service, such as `github`, from `connections.services`. `mcp` for any MCP server.
    #[serde(default)]
    pub service: Option<String>,
    /// For a new one: its short name in tools and workflows, such as `sentry`. The service's if left
    /// out. Cannot be changed.
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    /// Where it is reached, if not where everyone reaches it.
    #[serde(default)]
    pub address: Option<String>,
    /// What lets agents in there. Leave out to keep the one there is. If the service refuses a new one,
    /// agents go on with the one before.
    #[serde(default)]
    pub key: Option<String>,
    /// When the key ends, so that whoever manages the connection hears of it before. 0 if it does not.
    /// GitHub and GitLab say it themselves.
    #[serde(default)]
    pub key_ends: Option<u64>,
    /// What the service signs with when it says that something happened. Either the service made it,
    /// or you make one, of at least 16 random characters, and give it to the service too.
    #[serde(default)]
    pub secret: Option<String>,
    /// Only for those you give access. Everyone in the organization can use it if left out.
    #[serde(default)]
    pub private: Option<bool>,
    /// Whether only those who can use this connection can read what is in the service.
    #[serde(default)]
    pub inside: Option<bool>,
    /// Which tools agents can use. Those that only read, if left out for a new one.
    #[serde(default)]
    pub tools: Option<Vec<String>>,
}
operation!(Connect: ConnectIn => Connection, "connections.connect", "Connect a service", "Connects an outside service with a key of yours, or changes one that is connected. The key is sealed and nobody can read it back. Agents can use the tools you allow, and workflows can start from what happens there.");
impl Command for Connect {
    fn run(tx: &mut Tx, i: ConnectIn) -> Result<Connection, Fault> {
        if tx.actor().run.is_some() {
            return Err(Fault::refuse(RefusalCode::Forbidden, "A run cannot connect services. Ask a person to do it."));
        }
        let old = match &i.connection {
            Some(id) => Some(tx.get::<Connection>(id)?.ok_or_else(|| Fault::not_found("such connection"))?),
            None => None,
        };
        let id = match &old {
            Some(c) => c.id.clone(),
            None => i.id.clone().or(i.service.clone()).unwrap_or_default(),
        };
        tx.require(&if old.is_some() { place(&id) } else { Scope::org() }, Level::Manage)?;
        let kind = old.as_ref().map(|c| c.service.clone()).or(i.service).unwrap_or_default();
        let f = service(&kind)?;
        let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
        if id.is_empty() || id.len() > 30 || !id.chars().all(fits) {
            return Err(Fault::invalid("A short name has 1 to 30 lower-case letters, digits or dashes."));
        }
        if old.is_none() && tx.is_taken::<Place>(&place(&id).0)? {
            return Err(Fault::conflict(format!(
                "There is already a connection called {id}. Give this one another short name."
            )));
        }
        let old = old.as_ref();
        let address = i.address.map(|a| a.trim().trim_end_matches('/').to_owned()).filter(|a| !a.is_empty());
        let address = address.or(old.and_then(|c| c.address.clone())).or(f.address.clone());
        let c = Connection {
            name: i.name.or(old.map(|c| c.name.clone())).unwrap_or(f.name.clone()).trim().to_owned(),
            tools: match (old, &i.tools) {
                (None, chosen) => tools(&f, chosen.as_deref()),
                (Some(c), None) => c.tools.clone(),
                (Some(c), Some(chosen)) => choose(&c.tools, chosen)?,
            },
            has_key: i.key.is_some() || old.is_some_and(|c| c.has_key),
            inside: i.inside.or(old.map(|c| c.inside)).unwrap_or(false),
            connected_by: tx.actor().author(),
            at: old.map_or(tx.now(), |c| c.at),
            used_at: old.and_then(|c| c.used_at),
            heard_at: old.and_then(|c| c.heard_at),
            trouble: None,
            about_key: old.and_then(|c| c.about_key.clone()),
            service: kind,
            address,
            id,
        };
        if c.name.is_empty() || c.name.chars().count() > 60 {
            return Err(Fault::invalid("A name has 1 to 60 characters."));
        }
        match &c.address {
            None if !f.mail => return Err(Fault::invalid(format!("Give the address. {}", f.own.unwrap_or_default()))),
            Some(a) if !a.starts_with("https://") && !a.starts_with("http://") || a.contains(['@', '?', '#', ' ']) => {
                return Err(Fault::invalid(
                    "The address starts with https://, or with http:// inside your own network, and has no user, query or fragment in it.",
                ));
            }
            _ => {}
        }
        if let Some(k) = i.key.as_deref().map(str::trim)
            && (k.len() < 4 || k.len() > 10_000 || !k.chars().all(|c| c.is_ascii_graphic()))
        {
            return Err(Fault::invalid("This does not look like a key. Copy it again, without spaces."));
        }
        if !c.has_key && f.key.is_some() && !f.key_optional {
            return Err(Fault::invalid(format!("Give a key. {}", f.key.unwrap_or_default())));
        }
        if i.key.is_none() && c.has_key && old.is_some_and(|o| bound(o) != bound(&c)) {
            return Err(Fault::invalid(
                "Give the key again, because the address changed. A key is only ever sent where it was given for.",
            ));
        }
        let ends = keys::end(tx.now(), i.key_ends)?;
        let about_key = keep(tx, &c, old, &f, i.key.as_deref().map(str::trim), ends, i.secret)?;
        let c = Connection { about_key, ..c };
        if old.is_none() || i.private.is_some() {
            open(tx, &c, i.private.unwrap_or(false), old.is_none())?;
        }
        tx.as_system("whether they may was decided above", |tx| tx.put(&c))?;
        if (f.speaks_mcp || f.check.is_some())
            && (old.is_none() || i.key.is_some() || old.is_some_and(|o| o.address != c.address))
        {
            look(tx, &c.id)?;
        }
        crate::stopped::ends(tx, &c.id)?;
        tx.emit(&place(&c.id), &place(&c.id).0, &Changed { connection: c.id.clone() })?;
        Ok(c)
    }
}
/// Seals what was given. Says what is known of the key then.
fn keep(
    tx: &mut Tx,
    c: &Connection,
    old: Option<&Connection>,
    f: &File,
    key: Option<&str>,
    ends: Option<Option<u64>>,
    secret: Option<String>,
) -> Result<Option<AboutKey>, Fault> {
    let had = tx.as_system(SEALED, |tx| tx.get::<Keys>(&c.id))?;
    let mut keys = had.unwrap_or(Keys { connection: c.id.clone(), key: None, before: None, secret: None });
    let mut about = c.about_key.clone().or(c.has_key.then(|| AboutKey { since: c.at, ..AboutKey::default() }));
    if let Some(a) = &mut about {
        a.refused = None;
    }
    if let Some(k) = key {
        let sealed = tx.service::<Vault>()?.seal(&bound(c), k)?;
        // One for another address cannot be used here.
        let same = old.is_some_and(|o| bound(o) == bound(c));
        let had = keys.key.take().zip(about).map(|(sealed, about)| Before { sealed, about }).filter(|_| same);
        let before = keys.before.take().filter(|_| same);
        let (now_known, before) = keys::replaces(tx.now(), had, before, &sealed, None);
        (keys.key, keys.before, about) = (Some(sealed), before, Some(now_known));
    }
    if let (Some(a), Some(ends)) = (&mut about, ends) {
        a.ends = ends;
    }
    let given = secret.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    if let Some(s) = &given {
        if f.events.is_none() {
            return Err(Fault::invalid("This service does not start workflows, so it needs no secret."));
        }
        if s.len() < 16 {
            return Err(Fault::invalid("This is too short for a secret. Copy it again."));
        }
        keys.secret = Some(tx.service::<Vault>()?.seal(&bound_secret(&c.id), s)?);
    }
    tx.as_system(SEALED, |tx| tx.put(&keys))?;
    Ok(about)
}
/// Makes it a place, or changes who can use it.
fn open(tx: &mut Tx, c: &Connection, private: bool, new: bool) -> Result<(), Fault> {
    let visibility = if private { Visibility::Private } else { Visibility::Organization };
    let me = tx.actor().member.clone();
    tx.as_system("whoever connects a service manages it", |tx| {
        tx.put(&Place { scope: place(&c.id), name: c.name.clone(), visibility })?;
        if new {
            tx.put(&Grant { scope: place(&c.id), subject: Subject::Member(me), level: Level::Manage })?;
        }
        Ok(())
    })
}
fn look(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    tx.effect(LOOK, &place(id), json!({ "connection": id }), tx.now()).map(drop)
}
fn choose(tools: &[Tool], chosen: &[String]) -> Result<Vec<Tool>, Fault> {
    if let Some(no) = chosen.iter().find(|n| !tools.iter().any(|t| t.name == **n)) {
        return Err(Fault::invalid(format!(
            "It has no tool called {no}. Choose among those that are listed with the service."
        )));
    }
    let set = |t: &Tool| {
        let allowed = chosen.contains(&t.name);
        Tool { allowed, differs: t.differs && !allowed, ..t.clone() }
    };
    Ok(tools.iter().map(set).collect())
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ConnectionAllowIn")]
pub struct AllowIn {
    pub connection: String,
    /// All that agents can use from now on, by name. The others are not allowed.
    pub tools: Vec<String>,
}
operation!(Allow: AllowIn => Connection, "connections.allow", "Choose tools", "Says which tools of a connected service agents can use.");
impl Command for Allow {
    fn run(tx: &mut Tx, i: AllowIn) -> Result<Connection, Fault> {
        let c = managed(tx, &i.connection)?;
        let c = Connection { tools: choose(&c.tools, &i.tools)?, ..c };
        tx.put(&c)?;
        tx.emit(&place(&c.id), &place(&c.id).0, &Changed { connection: c.id.clone() })?;
        Ok(c)
    }
}
fn managed(tx: &Tx, id: &str) -> Result<Connection, Fault> {
    let c = tx.get::<Connection>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such connection"))?;
    if tx.actor().run.is_some() {
        return Err(Fault::refuse(RefusalCode::Forbidden, "A run cannot change connections. Ask a person to do it."));
    }
    tx.require(&place(id), Level::Manage)?;
    Ok(c)
}
operation!(FindTools: Which => Connection, "connections.find_tools", "Look for tools again", "Asks a connected MCP server which tools it has now. New tools, and those it describes differently, have to be allowed before agents can use them.");
impl Command for FindTools {
    fn run(tx: &mut Tx, i: Which) -> Result<Connection, Fault> {
        let c = managed(tx, &i.connection)?;
        if !service(&c.service)?.speaks_mcp {
            return Err(Fault::invalid(
                "The tools of this service come with Plumbline, so there is nothing to look for.",
            ));
        }
        look(tx, &c.id)?;
        Ok(c)
    }
}
/// What the server said it has. A tool stays allowed only while it is described as it was when a
/// person allowed it, because its description is what agents go by.
pub(crate) fn found(tx: &mut Tx, id: &str, said: Result<Vec<Tool>, String>) -> Result<(), Fault> {
    let Some(mut c) = tx.get::<Connection>(&id.to_owned())? else { return Ok(()) };
    match said {
        Err(why) => c.trouble = Some(why),
        Ok(tools) => {
            let known = |t: Tool| match c.tools.iter().find(|o| o.name == t.name) {
                Some(o) if o.about == t.about && o.input == t.input && o.changes == t.changes => o.clone(),
                Some(o) => Tool { differs: o.allowed || o.differs, ..t },
                None => t,
            };
            c.tools = tools.into_iter().map(known).collect();
            c.trouble = None;
            crate::stopped::ends(tx, id)?;
        }
    }
    tx.put(&c)?;
    tx.emit(&place(&c.id), &place(&c.id).0, &Changed { connection: c.id.clone() })
}
/// Whether the service accepts its key, and when that ends if it says so.
pub(crate) fn checked(tx: &mut Tx, id: &str, trouble: Option<&str>, ends: Option<u64>) -> Result<(), Fault> {
    let Some(mut c) = tx.get::<Connection>(&id.to_owned())? else { return Ok(()) };
    let before = c.clone();
    c.trouble = trouble.map(Into::into);
    if let (Some(a), Some(_)) = (&mut c.about_key, ends) {
        a.ends = ends;
    }
    if c == before {
        return Ok(());
    }
    tx.put(&c)?;
    tx.emit(&place(&c.id), &place(&c.id).0, &Changed { connection: c.id.clone() })
}
/// Remembers what is wrong with it, so that people see it where they can put it right.
pub(crate) fn went(tx: &mut Tx, id: &str, trouble: Option<&str>) -> Result<(), Fault> {
    if let Some(c) = tx.get::<Connection>(&id.to_owned())?
        && c.trouble.as_deref() != trouble
    {
        tx.put(&Connection { trouble: trouble.map(Into::into), ..c })?;
    }
    Ok(())
}

operation!(Disconnect: Which => Connection, "connections.disconnect", "Disconnect a service", "Removes a connection with its key. Agents can no longer use its tools, and it starts no more workflows.", DESTRUCTIVE);
impl Command for Disconnect {
    fn run(tx: &mut Tx, i: Which) -> Result<Connection, Fault> {
        let c = managed(tx, &i.connection)?;
        let at = place(&c.id);
        tx.emit(&at, &at.0, &Gone { connection: c.id.clone() })?;
        crate::memory::source_goes(tx, &at)?;
        tx.as_system("a connection goes with its key and with who could use it", |tx| {
            crate::stopped::gone(tx, &c.id)?;
            tx.remove(&c)?;
            if let Some(k) = tx.get::<Keys>(&c.id)? {
                tx.remove(&k)?;
            }
            if let Some(h) = tx.get::<Heard>(&c.id)? {
                tx.remove(&h)?;
            }
            for g in tx.list::<Grant>(&(&at.0,), None, usize::MAX)?.items {
                tx.remove(&g)?;
            }
            match tx.get::<Place>(&at.0)? {
                Some(p) => tx.remove(&p),
                None => Ok(()),
            }
        })?;
        Ok(c)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ConnectionReceiveIn")]
pub struct ReceiveIn {
    pub connection: String,
    /// The request's headers, with names in lower case.
    pub headers: BTreeMap<String, String>,
    /// The request's body, exactly as it was signed.
    pub body: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ConnectionReceived")]
pub struct Taken {
    pub received: bool,
    /// What Slack wants to have back, to see that the address is ours.
    pub challenge: Option<String>,
}
operation!(Receive: ReceiveIn => Taken, "connections.receive", "Receive from a service", "For connected services: says that something happened there, which can start workflows. It is let in by its signature and needs no account.");
impl Command for Receive {
    fn run(tx: &mut Tx, i: ReceiveIn) -> Result<Taken, Fault> {
        tx.as_system("the sender is let in by its signature", |tx| {
            // The same for everything that is wrong, so that nothing can be found out by trying.
            let no = || Fault::refuse(RefusalCode::SignIn, "Nothing listens here, or the signature is wrong.");
            let c = tx.get::<Connection>(&i.connection)?.ok_or_else(no)?;
            let f = service(&c.service)?;
            let e = f.events.as_ref().ok_or_else(no)?;
            let secret = tx.get::<Keys>(&c.id)?.and_then(|k| k.secret).ok_or_else(no)?;
            let secret = tx.service::<Vault>()?.open(&bound_secret(&c.id), &secret)?;
            if !is_signed(e, &secret, &i.headers, &i.body, tx.now()) {
                return Err(no());
            }
            if i.body.len() > LARGEST {
                return Err(Fault::invalid("This is too large."));
            }
            let body = if f.mail { letter(&i.body) } else { serde_json::from_str(&i.body).unwrap_or(Value::Null) };
            let heard = tx.get::<Heard>(&c.id)?.unwrap_or(Heard { connection: c.id.clone(), last: Vec::new() });
            if let Some(d) = e.delivery.as_ref().and_then(|p| part(p, &i.headers, &body)) {
                if heard.last.contains(&d) {
                    return Ok(Taken { received: true, challenge: None });
                }
                let last = heard.last.iter().rev().take(REMEMBERED - 1).rev().cloned().chain([d]).collect();
                tx.put(&Heard { last, ..heard })?;
            }
            tx.put(&Connection { heard_at: Some(tx.now()), ..c.clone() })?;
            if c.service == "slack" && body["type"] == "url_verification" {
                return Ok(Taken { received: true, challenge: body["challenge"].as_str().map(Into::into) });
            }
            let kind = kind(e, &i.headers, &body);
            let data = json!({ "connection": c.id, "kind": kind, "body": cut(body) });
            let at = place(&c.id);
            workflows::triggers::arrived(tx, Received::KIND, &at.0, &at, data)?;
            Ok(Taken { received: true, challenge: None })
        })
    }
}
fn is_signed(e: &Events, secret: &str, headers: &BTreeMap<String, String>, body: &str, now: u64) -> bool {
    let Some(given) = headers.get(&e.signature) else { return false };
    // Several can be given while a secret is being replaced. Some begin with the name of the method.
    let any = |signed: &[u8]| {
        given.split(',').any(|s| {
            let s = s.trim();
            vault::signed(secret, signed, s.split_once('=').map_or(s, |(_, s)| s))
        })
    };
    let fresh = |at: Option<u64>| at.is_some_and(|at| at.abs_diff(now) <= FRESH);
    match e.how {
        How::Hmac => any(body.as_bytes()),
        How::Token => vault::same(secret, given),
        How::Slack => {
            let at = headers.get("x-slack-request-timestamp").map(String::as_str).unwrap_or_default();
            fresh(at.parse::<u64>().ok().and_then(|s| s.checked_mul(1000))) && any(format!("v0:{at}:{body}").as_bytes())
        }
        How::Linear => {
            let at = |v: Value| v["webhookTimestamp"].as_u64();
            any(body.as_bytes()) && fresh(serde_json::from_str(body).ok().and_then(at))
        }
    }
}
/// `header:x` or `body:a.b` of what was sent, or the text itself.
pub(crate) fn part(p: &str, headers: &BTreeMap<String, String>, body: &Value) -> Option<String> {
    let found = match p.split_once(':') {
        Some(("header", name)) => headers.get(name).cloned(),
        Some((_, path)) => path.split('.').try_fold(body, |v, k| v.get(k)).and_then(Value::as_str).map(Into::into),
        None => Some(p.into()),
    };
    found.filter(|f| !f.is_empty())
}
/// What happened, in the service's own words.
fn kind(e: &Events, headers: &BTreeMap<String, String>, body: &Value) -> String {
    let all: Vec<String> = e.kind.iter().filter_map(|p| part(p, headers, body)).collect();
    if all.is_empty() { "unknown".into() } else { all.join(".") }
}
/// An event is kept with its run, so a very long one loses its long texts.
fn cut(v: Value) -> Value {
    let mut most = 8_000;
    let mut out = v;
    while out.to_string().len() > workflows::engine::OUTPUT && most > 50 {
        shorten(&mut out, most);
        most /= 2;
    }
    if out.to_string().len() > workflows::engine::OUTPUT { json!({ "too_long": true }) } else { out }
}
fn shorten(v: &mut Value, most: usize) {
    match v {
        Value::String(s) if s.len() > most => *s = workflows::expr::cut(s, most),
        Value::Array(a) => {
            a.truncate(most / 40);
            a.iter_mut().for_each(|v| shorten(v, most));
        }
        Value::Object(o) => o.values_mut().for_each(|v| shorten(v, most)),
        _ => {}
    }
}
/// An email as it was sent, as far as one needs to answer it: who, about what, and its text.
fn letter(raw: &str) -> Value {
    let raw = raw.replace("\r\n", "\n");
    let (head, text) = raw.split_once("\n\n").unwrap_or((&raw, ""));
    let head = head.replace("\n ", " ").replace("\n\t", " ");
    let field = |name: &str| {
        let found = head.lines().filter_map(|l| l.split_once(':')).find(|(n, _)| n.eq_ignore_ascii_case(name));
        found.map(|(_, v)| v.trim().to_owned())
    };
    json!({ "from": field("from"), "to": field("to"), "subject": field("subject"), "date": field("date"), "message_id": field("message-id"), "text": text.trim() })
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_service_is_whole() {
        for (id, _) in FILES {
            let f = service(id).unwrap();
            assert!(!f.name.is_empty() && !f.about.is_empty(), "{id}");
            assert!(f.mail || f.address.is_some() || f.own.is_some(), "{id}");
            assert!(f.mail || (f.key.is_some() && f.auth.is_some()), "{id}");
            for t in &f.tools {
                assert!(!t.about.is_empty() && t.changes == (t.changes && t.path != "-"), "{id} {}", t.name);
                let uses = format!("{} {} {}", t.path, json!(t.body), json!(t.headers));
                for name in t.input.keys().filter(|_| !f.mail) {
                    assert!(uses.contains(&format!("{{{{ {name} }}}}")), "{id} {}: {name} is not used", t.name);
                }
                let about = json!(t.input);
                let left = workflows::expr::fill(&json!(uses), &about).unwrap();
                assert!(!left.as_str().unwrap().contains("{{"), "{id} {}", t.name);
            }
        }
    }

    #[test]
    fn a_letter_is_read_with_folded_lines() {
        let l = letter("From: Ana <ana@example.com>\r\nSubject: It is\r\n broken\r\n\r\nSince noon.\r\n");
        assert_eq!(
            (&l["from"], &l["subject"], &l["text"]),
            (&json!("Ana <ana@example.com>"), &json!("It is broken"), &json!("Since noon."))
        );
    }
}
