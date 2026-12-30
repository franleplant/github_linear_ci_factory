//! Where models come from (FAC-2). An organization connects providers with keys of its own, which
//! are sealed and cannot be read back. Without one, everything but agents works.

use crate::definition::millionths;
use crate::keys::{self, AboutKey, Before, How, Went};
use crate::talk::{Connection, Failure, Kind, Trouble};
use crate::uses::{self, ModelUse};
use crate::{event, operation};
use kernel::tx::Page;
use kernel::*;
use rules::agents::Price;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use workflows::vault::Vault;

pub(crate) fn register(r: Registry) -> Registry {
    crate::uses::register(r)
        .command::<Connect>()
        .query::<List>()
        .command::<Disconnect>()
        .query::<UsedBy>()
        .event::<KeyRefused>()
        .event::<ProviderSet>()
        .event::<ProviderGone>()
}
event!(ProviderSet "provider.connected" "A model provider was connected, or its settings were changed." { provider: String });
event!(ProviderGone "provider.disconnected" "A model provider was disconnected." { provider: String });

event!(KeyRefused "provider.key_refused" "A model provider refused its new key, so the one before is used again." { provider: String });

/// A model and what it costs, in dollars for a million tokens.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Model {
    /// What the provider calls it, such as `claude-opus-5-6`.
    pub name: String,
    /// What people read. The name if left out.
    #[serde(default)]
    pub title: String,
    /// How many tokens it can take in.
    pub context: u64,
    /// How many tokens it can write in one answer.
    pub output: u64,
    #[serde(default)]
    pub costs: Costs,
    /// What it costs when more than this many tokens go in, if that is different.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub long: Option<Long>,
    /// Whether it can look at pictures, such as screenshots.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sees: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ModelCosts")]
pub struct Costs {
    pub input: f64,
    pub output: f64,
    /// Read again from an earlier request. The same as `input` if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_read: Option<f64>,
    /// Kept for a later request. The same as `input` if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ModelLongCosts")]
pub struct Long {
    pub over: u64,
    pub costs: Costs,
}
impl Costs {
    fn price(&self) -> Price {
        Price {
            input: millionths(self.input),
            output: millionths(self.output),
            cache_read: millionths(self.cache_read.unwrap_or(self.input)),
            cache_write: millionths(self.cache_write.unwrap_or(self.input)),
        }
    }
    fn is_sound(&self) -> bool {
        [Some(self.input), Some(self.output), self.cache_read, self.cache_write]
            .into_iter()
            .flatten()
            .all(|c| (0.0..=10_000.0).contains(&c))
    }
}
impl Model {
    /// The price of a request with this many tokens going in.
    pub fn price(&self, input: u64) -> Price {
        self.long.as_ref().filter(|l| input > l.over).map_or(&self.costs, |l| &l.costs).price()
    }
    pub fn title(&self) -> &str {
        if self.title.is_empty() { &self.name } else { &self.title }
    }
}

/// The models of the Claude API, as its price list was in December 2026. Whoever connects it can
/// change them.
fn claude() -> Vec<Model> {
    let model = |name: &str, title: &str, input: f64, output: f64, cache_read: f64| Model {
        name: name.into(),
        title: title.into(),
        context: 1_000_000,
        output: 128_000,
        costs: Costs { input, output, cache_read: Some(cache_read), cache_write: Some(input * 1.25) },
        long: None,
        sees: true,
    };
    let mut haiku = model("claude-haiku-5-5", "Claude Haiku 5.5", 0.1, 0.5, 0.01);
    let dearer = Costs { input: 0.5, output: 2.5, cache_read: Some(0.05), cache_write: Some(0.625) };
    haiku.long = Some(Long { over: 100_000, costs: dearer });
    vec![
        model("claude-opus-5-6", "Claude Opus 5.6", 4.0, 20.0, 0.2),
        model("claude-sonnet-5-6", "Claude Sonnet 5.6", 2.0, 10.0, 0.1),
        haiku,
        model("claude-fable-5-2", "Claude Fable 5.2", 8.0, 40.0, 0.2),
    ]
}

/// What can be seen of a provider. Its key cannot be read back by anyone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ModelProvider")]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// Where it is reached.
    pub address: String,
    pub models: Vec<Model>,
    pub has_key: bool,
    pub connected_by: kernel::Author,
    /// The position in the log at which it was connected. Earlier ones are preferred.
    pub since: u64,
    /// The last thing that went wrong with it, in words, until it answers again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trouble: Option<String>,
    /// How it went when someone last tried it with `providers.try`, since its settings changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tried: Option<crate::tryout::Tried>,
    /// When its key was entered and when it ends, as far as anyone knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about_key: Option<AboutKey>,
}
impl Record for Provider {
    const TABLE: &'static str = "model_provider";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![record::index("since", (self.since,))]
    }
}
/// Kept apart, where nobody can read, and sealed.
#[derive(Clone, Serialize, Deserialize)]
struct Key {
    provider: String,
    sealed: String,
    #[serde(default)]
    before: Option<Before>,
}
impl Record for Key {
    const TABLE: &'static str = "model_provider_key";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.provider.clone()
    }
    fn scope(&self) -> Scope {
        Scope("provider_keys".into())
    }
}
fn subject(p: &Provider) -> String {
    format!("provider:{}", p.id)
}
/// What a sealed key is bound to. With the address in it, a key cannot be sent anywhere but where
/// it was given for, whatever happens to the record.
fn bound(p: &Provider) -> String {
    format!("provider {} {}", p.id, p.address)
}

const CLAUDE: &str = "https://api.anthropic.com";

operation!(Connect: ConnectIn => Provider, "providers.connect", "Connect model provider", "Connects a service whose models agents think with, using your organization's own key, or changes one. The key is sealed and nobody can read it back. The provider receives only what the parts of Plumbline send that you turn on.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ConnectIn {
    /// To change one that is connected. A new one if left out.
    #[serde(default)]
    pub provider: Option<String>,
    /// `anthropic` for the Claude API, or `compatible` for a service that speaks the chat
    /// completions protocol, such as a model of your own.
    pub kind: Kind,
    #[serde(default)]
    pub name: Option<String>,
    /// Where it is reached, such as `https://models.example.com/v1`. The Claude API's own if left out.
    #[serde(default)]
    pub address: Option<String>,
    /// For the Claude API, an API key from the Claude Console. Leave out to keep the one there is,
    /// or if your service asks for none. If a new one is refused, the one before is used again.
    #[serde(default)]
    pub key: Option<String>,
    /// When the key ends, so that those who manage the organization hear of it before. 0 if it does not.
    #[serde(default)]
    pub key_ends: Option<u64>,
    /// The models agents can use. Known already for the Claude API.
    #[serde(default)]
    pub models: Option<Vec<Model>>,
    /// Which parts of Plumbline may send content to a model from now on. `providers.uses` says what
    /// each sends. If left out this stays as it is, and with a first provider only agents may.
    #[serde(default)]
    pub uses: Option<BTreeSet<ModelUse>>,
}
impl Command for Connect {
    fn run(tx: &mut Tx, i: ConnectIn) -> Result<Provider, Fault> {
        tx.require(&Scope::org(), Level::Manage)?;
        if tx.actor().run.is_some() {
            return Err(Fault::refuse(
                op::RefusalCode::Forbidden,
                "A run cannot change where models come from. Ask a person to do it.",
            ));
        }
        let old = match &i.provider {
            Some(id) => Some(tx.get::<Provider>(id)?.ok_or_else(|| Fault::not_found("such provider"))?),
            None => None,
        };
        let (name, address, models) = match i.kind {
            Kind::Anthropic => ("Claude API", Some(CLAUDE), claude()),
            Kind::Compatible => ("Our own model", None, Vec::new()),
        };
        let old = old.as_ref();
        let ends = keys::end(tx.now(), i.key_ends)?;
        let mut p = Provider {
            id: old.map_or_else(|| tx.new_id(), |o| o.id.clone()),
            name: i.name.or(old.map(|o| o.name.clone())).unwrap_or_else(|| name.into()).trim().to_owned(),
            kind: i.kind,
            address: i
                .address
                .or(old.map(|o| o.address.clone()))
                .or(address.map(Into::into))
                .ok_or_else(|| Fault::invalid("Give the address where the service is reached."))?
                .trim_end_matches('/')
                .to_owned(),
            models: i.models.or(old.map(|o| o.models.clone())).unwrap_or(models),
            has_key: i.key.is_some() || old.is_some_and(|o| o.has_key),
            connected_by: tx.actor().author(),
            since: old.map_or(tx.seq(), |o| o.since),
            trouble: None,
            // How the old settings did says nothing about these.
            tried: None,
            about_key: old.and_then(|o| {
                // One from before anyone kept this.
                let known = o.about_key.clone().or(o.has_key.then(AboutKey::default));
                known.map(|a| AboutKey { refused: None, ..a })
            }),
        };
        if p.name.is_empty() || p.name.chars().count() > 60 {
            return Err(Fault::invalid("A name has 1 to 60 characters."));
        }
        let sealed = p.address.starts_with("https://");
        if !(sealed || p.address.starts_with("http://")) || p.address.contains(['@', '?', '#', ' ']) {
            return Err(Fault::invalid(
                "The address starts with https://, or with http:// inside your own network, and has no user, query or fragment in it.",
            ));
        }
        if p.models.is_empty() || p.models.len() > 100 {
            return Err(Fault::invalid("Name at least one model, with how much it takes in, writes and costs."));
        }
        for m in &p.models {
            let sound = m.costs.is_sound() && m.long.as_ref().is_none_or(|l| l.costs.is_sound());
            if m.name.is_empty() || m.name.len() > 200 || m.context < 8_000 || m.output < 1_000 || !sound {
                return Err(Fault::invalid(format!(
                    "{} is not right. A model has a name, takes in at least 8,000 tokens, writes at least 1,000, and costs up to 10,000 dollars for a million.",
                    m.title()
                )));
            }
        }
        match &i.key {
            Some(k) => {
                let k = k.trim();
                if k.len() < 8 || k.len() > 10_000 || !k.chars().all(|c| c.is_ascii_graphic()) {
                    return Err(Fault::invalid("This does not look like a key. Copy it again, without spaces."));
                }
                let sealed = tx.service::<Vault>()?.seal(&bound(&p), k)?;
                let known = p.about_key.take();
                p.about_key = tx.as_system("a key is stored where nobody can read it", |tx| {
                    // One for another address cannot be used here.
                    let had = tx.get::<Key>(&p.id)?.filter(|_| old.is_some_and(|o| bound(o) == bound(&p)));
                    let (had, before) = had.map_or((None, None), |k| (Some(k.sealed), k.before));
                    let had = had.zip(known).map(|(sealed, about)| Before { sealed, about });
                    let (about, before) = keys::replaces(tx.now(), had, before, &sealed, None);
                    tx.put(&Key { provider: p.id.clone(), sealed, before })?;
                    Ok::<_, Fault>(Some(about))
                })?;
            }
            None if p.kind == Kind::Anthropic && !p.has_key => {
                return Err(Fault::invalid(
                    "Give an API key. You can make one in the Claude Console, at platform.claude.com, under API keys.",
                ));
            }
            None if p.has_key && old.is_some_and(|o| bound(o) != bound(&p)) => {
                return Err(Fault::invalid(
                    "Give the key again, because the address changed. A key is only ever sent where it was given for.",
                ));
            }
            None => {}
        }
        if let (Some(a), Some(ends)) = (&mut p.about_key, ends) {
            a.ends = ends;
        }
        if let Some(o) = old {
            crate::tryout::nobody_waits(tx, o)?;
        }
        tx.put(&p)?;
        tx.emit(&Scope::org(), &subject(&p), &ProviderSet { provider: p.id.clone() })?;
        crate::outage::ends(tx, &p.id, None)?;
        if let Some(on) = i.uses {
            uses::set(tx, on)?;
        }
        Ok(p)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ProvidersIn")]
pub struct ListIn {}
operation!(List: ListIn => Page<Provider>, "providers.list", "Model providers", "The services whose models agents think with: which models each has, what they cost, and whether it answers. What each receives is in providers.uses. Never their keys.");
impl Query for List {
    fn run(v: &View, _: ListIn) -> Result<Page<Provider>, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        v.by("since", &(), None, 100)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichProvider {
    pub provider: String,
}
operation!(Disconnect: WhichProvider => Provider, "providers.disconnect", "Disconnect model provider", "Removes a provider and its key. Agents that use its models go on with their fallback, or stop and say what is missing.", DESTRUCTIVE);
impl Command for Disconnect {
    fn run(tx: &mut Tx, i: WhichProvider) -> Result<Provider, Fault> {
        let p = tx.get::<Provider>(&i.provider)?.ok_or_else(|| Fault::not_found("such provider"))?;
        crate::tryout::nobody_waits(tx, &p)?;
        tx.remove(&p)?;
        tx.as_system("the key goes with its provider", |tx| match tx.get::<Key>(&p.id)? {
            Some(k) => tx.remove(&k),
            None => Ok(()),
        })?;
        tx.emit(&Scope::org(), &subject(&p), &ProviderGone { provider: p.id.clone() })?;
        // What waited for it thinks with another, or says what is missing.
        crate::outage::ends(tx, &p.id, None)?;
        Ok(p)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ProviderUsedBy")]
pub struct Users {
    pub agents: Vec<String>,
}
operation!(UsedBy: WhichProvider => Users, "providers.used_by", "Agents that need a provider", "The agents whose next task would think with a model of this provider, as they are now. Only for those who manage the organization.");
impl Query for UsedBy {
    fn run(v: &View, i: WhichProvider) -> Result<Users, Fault> {
        v.require(&Scope::org(), Level::Manage)?;
        let p = v.get::<Provider>(&i.provider)?.ok_or_else(|| Fault::not_found("such provider"))?;
        Ok(Users { agents: users(v, &p.id)? })
    }
}
pub fn users(v: &View, id: &str) -> Result<Vec<String>, Fault> {
    v.as_system("they manage the organization, and hear only which agents need it", |v| {
        keys::users(v, |d| Ok(crate::work::choose(v, d)?.is_ok_and(|(p, ..)| p.id == id)))
    })
}

/// The provider that has this model, or the first model there is. None for what may not use one.
pub fn find(v: &View, what: ModelUse, model: Option<&str>) -> Result<Option<(Provider, Model)>, Fault> {
    if !uses::is_on(v, what)? {
        return Ok(None);
    }
    for p in v.by::<Provider>("since", &(), None, usize::MAX)?.items {
        let m = p.models.iter().find(|m| model.is_none_or(|name| m.name == name)).cloned();
        if let Some(m) = m {
            return Ok(Some((p, m)));
        }
    }
    Ok(None)
}
/// How to reach a provider for this use, as things are at this moment. If it was disconnected or the
/// use was turned off, this leads nowhere, and [`crate::talk::Minds`] says so without sending anything.
/// For the server itself, never for an answer. Runs as the system.
pub fn way(v: &View, what: ModelUse, provider: &str) -> Result<Connection, Fault> {
    match v.get::<Provider>(&provider.to_owned())? {
        Some(p) if uses::is_on(v, what)? => connection(v, &p),
        _ => Ok(Connection { kind: Kind::Compatible, address: String::new(), key: String::new() }),
    }
}
/// Asks a provider, and again with the key before if it refuses a new one. Says which of them it accepted, if
/// that was not known.
pub fn reached<T>(
    e: &Engine,
    realm: &str,
    provider: &str,
    to: &Connection,
    now: u64,
    ask: impl Fn(&Connection) -> Result<T, Failure>,
) -> Result<(Result<T, Failure>, bool), Fault> {
    let first = ask(to);
    let look = |v: &View| {
        v.as_system("the server itself asks the model", |v| {
            let Some(p) = v.get::<Provider>(&provider.to_owned())? else { return Ok(None) };
            let Some(k) = v.get::<Key>(&p.id)? else { return Ok(None) };
            if p.address != to.address {
                return Ok(None);
            }
            let vault = v.service::<Vault>()?;
            let key = vault.open(&bound(&p), &k.sealed)?;
            // It was replaced while this was asked, or someone else found out that it is refused.
            if key != to.key {
                return Ok(Some((key, None)));
            }
            let Some(b) = &k.before else { return Ok(None) };
            Ok(Some((vault.open(&bound(&p), &b.sealed)?, Some(k.sealed))))
        })
    };
    let Some((other, mark)) = e.look(realm, Actor::nobody("system"), now, look)?.0 else { return Ok((first, false)) };
    let how = |r: &Result<T, Failure>| match r {
        Ok(_) => How::In,
        Err(f) if f.trouble == Trouble::Key => How::Refused,
        Err(_) => How::Unsure,
    };
    let (result, went) = keys::either(first, how, || Ok(ask(&Connection { key: other, ..to.clone() })))?;
    if let Some((went, mark)) = went.zip(mark.clone()) {
        let id = provider.to_owned();
        e.system(realm, "providers.key_went", now, move |tx| {
            key_went(tx, &id, &mark, went).map(|()| serde_json::Value::Null)
        })?;
    }
    Ok((result, mark.is_some() && went == Some(Went::Before)))
}
/// Which of two keys let us in. From then on only that one is there.
fn key_went(tx: &mut Tx, id: &str, mark: &str, went: Went) -> Result<(), Fault> {
    let Some(p) = tx.get::<Provider>(&id.to_owned())? else { return Ok(()) };
    let Some(k) = tx.get::<Key>(&p.id)?.filter(|k| k.sealed == mark) else { return Ok(()) };
    let Some(b) = k.before.clone() else { return Ok(()) };
    let (sealed, about) = match went {
        Went::Before => (b.sealed, AboutKey { refused: Some(tx.now()), untried: false, ..b.about }),
        _ => (k.sealed.clone(), AboutKey { untried: false, ..p.about_key.clone().unwrap_or_default() }),
    };
    tx.put(&Key { sealed, before: None, ..k })?;
    let p = Provider { about_key: Some(about), ..p };
    tx.put(&p)?;
    let event = KeyRefused { provider: p.id.clone() };
    if went == Went::Before { tx.emit(&Scope::org(), &subject(&p), &event) } else { Ok(()) }
}
/// Only for trying whether it works, which sends nothing of the organization's.
pub(crate) fn connection(v: &View, p: &Provider) -> Result<Connection, Fault> {
    let key = match v.get::<Key>(&p.id)? {
        Some(k) => v.service::<Vault>()?.open(&bound(p), &k.sealed)?,
        None => String::new(),
    };
    Ok(Connection { kind: p.kind, address: p.address.clone(), key })
}
/// Remembers how a provider last answered, so that people see what is wrong where they can fix it.
pub(crate) fn answered(tx: &mut Tx, provider: &str, trouble: Option<&str>) -> Result<(), Fault> {
    if let Some(p) = tx.get::<Provider>(&provider.to_owned())?
        && p.trouble.as_deref() != trouble
    {
        tx.put(&Provider { trouble: trouble.map(Into::into), ..p })?;
    }
    Ok(())
}
