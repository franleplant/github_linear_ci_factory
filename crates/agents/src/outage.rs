//! Models that do not answer, while work waits for them (FAC-2). A run whose agent gets no answer pauses
//! instead of failing. One of those that wait is let go on now and then to try whether it answers. As soon
//! as anything gets an answer, all of them go on.

use crate::event;
use crate::flow;
use crate::providers::Provider;
use crate::talk::{Failure, Trouble};
use crate::work::{Phase, Session};
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use workflows::engine;
use workflows::model::{PauseCause, Run};

const WHY: &str = "what waits for a model goes on once that answers, whoever started it";
const AGAIN: &str = "agents.model_again";
const MINUTE: u64 = 60_000;
/// The longest between two tries, in minutes.
const RARELY: u64 = 15;
/// One that is only busy often answers again soon, and nobody can do anything about it.
const SOON: u64 = 5 * MINUTE;

pub(crate) fn register(r: Registry) -> Registry {
    r.timer(AGAIN, again).event::<Silent>().event::<Answers>()
}
event!(Silent "provider.silent" "A model has not answered for a while, and work waits for it." { provider: String, model: String });
event!(Answers "provider.answers" "Nothing waits for a model any more, because it answers again, its settings were changed, or the work was stopped." { provider: String, model: String });

/// A model that did not answer, and for which work waits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ModelOutage")]
pub struct Outage {
    pub provider: String,
    pub model: String,
    pub since: u64,
    /// How often it was tried again.
    pub tries: u32,
    /// The run that tries it now, or did last.
    pub by: Option<String>,
    /// Those who can do something about it were told.
    pub told: bool,
}
impl Record for Outage {
    const TABLE: &'static str = "model_outage";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.provider.clone(), self.model.clone())
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("since", (self.since,))]
    }
}
impl Outage {
    fn subject(&self) -> String {
        format!("provider:{}", self.provider)
    }
    fn tell(&mut self, tx: &mut Tx) -> Result<(), Fault> {
        self.told = true;
        let e = Silent { provider: self.provider.clone(), model: self.model.clone() };
        tx.emit(&Scope::org(), &self.subject(), &e)
    }
}

/// The work of a session waits from now on, because its model does not answer.
pub(crate) fn begins(tx: &mut Tx, s: &Session, f: &Failure) -> Result<(), Fault> {
    let key = (s.provider.clone(), s.model.name.clone());
    let old = tx.get::<Outage>(&key)?;
    let is_new = old.is_none();
    let mut o =
        old.unwrap_or(Outage { provider: key.0, model: key.1, since: tx.now(), tries: 0, by: None, told: false });
    if is_new {
        ring(tx, &o)?;
    }
    // A key does not get right by waiting.
    if !o.told && matches!(f.trouble, Trouble::Key | Trouble::Lacks) {
        o.tell(tx)?;
    }
    tx.put(&o)
}
fn ring(tx: &mut Tx, o: &Outage) -> Result<(), Fault> {
    let after = MINUTE * 2u64.saturating_pow(o.tries).min(RARELY);
    let which = json!({ "provider": o.provider, "model": o.model, "since": o.since });
    tx.at(AGAIN, &Scope::org(), which, tx.now() + after).map(drop)
}

/// The runs that wait for a model and for nothing else, the one that waits longest first.
pub fn waiting(v: &View, o: &Outage) -> Result<Vec<(Run, Session)>, Fault> {
    let mut all = held(v, o)?;
    all.retain(|(r, _)| flow::waits_for_model(r));
    Ok(all)
}
/// The runs that wait for a model, also those that something else holds too.
fn held(v: &View, o: &Outage) -> Result<Vec<(Run, Session)>, Fault> {
    let mut all = Vec::new();
    for r in v.by::<Run>("open", &(), None, usize::MAX)?.items {
        if !r.stands_for_model() && !r.pause.as_ref().is_some_and(|p| p.has(PauseCause::Model)) {
            continue;
        }
        let sessions = v.list::<Session>(&(&r.id,), None, usize::MAX)?.items;
        let its = |s: &Session| s.phase != Phase::Ended && s.provider == o.provider && s.model.name == o.model;
        if let Some(s) = sessions.into_iter().find(its) {
            all.push((r, s));
        }
    }
    let since = |r: &Run| r.pause.as_ref().map(|p| p.at).or(r.stands.as_ref().map(|s| s.since));
    all.sort_by_key(|(r, _)| (since(r), r.created_at));
    Ok(all)
}

/// One of them tries. If it gets no answer it waits again, and the next one tries later.
fn again(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let text = |name: &str| payload[name].as_str().unwrap_or_default().to_owned();
    let Some(mut o) = tx.get::<Outage>(&(text("provider"), text("model")))? else { return Ok(()) };
    if payload["since"].as_u64() != Some(o.since) {
        return Ok(());
    }
    tx.as_system(WHY, |tx| {
        let by = o.by.as_ref().map(|r| tx.get::<Run>(r)).transpose()?.flatten();
        if by.is_some_and(|r| !r.state.is_final() && r.pause.is_none() && !r.stands_for_model()) {
            return ring(tx, &o);
        }
        let held = held(tx, &o)?;
        if held.is_empty() {
            // They were stopped. The next that gets no answer begins this anew.
            return end(tx, &o);
        }
        let Some((first, _)) = held.into_iter().find(|(r, _)| flow::waits_for_model(r)) else {
            // Something else holds all of them too, so none can try before that is over.
            return ring(tx, &o);
        };
        (o.tries, o.by) = (o.tries + 1, Some(first.id.clone()));
        if !o.told && tx.now().saturating_sub(o.since) >= SOON {
            o.tell(tx)?;
        }
        tx.put(&o)?;
        ring(tx, &o)?;
        engine::over(tx, &first, PauseCause::Model)
    })
}

/// A model answered, or what is known about a provider was changed: all of its models if none is named.
/// What waited goes on, and waits again if that did not help.
pub(crate) fn ends(tx: &mut Tx, provider: &str, model: Option<&str>) -> Result<(), Fault> {
    tx.as_system(WHY, |tx| {
        let all = match model {
            Some(m) => tx.get::<Outage>(&(provider.to_owned(), m.to_owned()))?.into_iter().collect(),
            None => tx.list::<Outage>(&(provider,), None, usize::MAX)?.items,
        };
        for o in all {
            // For those that something else holds too, only this is over.
            let waited = held(tx, &o)?;
            end(tx, &o)?;
            for (r, _) in waited {
                engine::over(tx, &r, PauseCause::Model)?;
            }
        }
        Ok(())
    })
}
fn end(tx: &mut Tx, o: &Outage) -> Result<(), Fault> {
    tx.remove(o)?;
    if o.told {
        let e = Answers { provider: o.provider.clone(), model: o.model.clone() };
        tx.emit(&Scope::org(), &o.subject(), &e)?;
    }
    Ok(())
}

/// Models that have not answered for a while, for which work waits, with their providers.
pub fn known(v: &View) -> Result<Vec<(Outage, Provider)>, Fault> {
    let mut all = Vec::new();
    for o in v.by::<Outage>("since", &(), None, usize::MAX)?.items.into_iter().filter(|o| o.told) {
        if let Some(p) = v.get::<Provider>(&o.provider)? {
            all.push((o, p));
        }
    }
    Ok(all)
}
