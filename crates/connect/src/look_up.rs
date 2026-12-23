//! Reads what a program with an address says about itself (Client ID Metadata Documents).

use crate::LOOK_UP;
use crate::model::Program;
use crate::ops::{back_is_sound, host_of};
use kernel::{Actor, Engine, Fault, Tx};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use workflows::outside::{Ask, Outside};

const HOLD: u64 = 90_000;
/// What a document may hold.
const LARGEST: usize = 64 << 10;

/// What a program says about itself, in its document or when it registers.
pub struct Described {
    pub name: String,
    pub website: Option<String>,
    pub back: Vec<String>,
}
/// Reads a description, or says in a sentence what is wrong with it.
pub fn described(d: &Value) -> Result<Described, String> {
    let back: Vec<String> =
        d["redirect_uris"].as_array().into_iter().flatten().filter_map(Value::as_str).map(Into::into).collect();
    if back.is_empty() || back.len() > 50 || !back.iter().all(|b| back_is_sound(b)) {
        return Err(
            "Its redirect_uris have to be web addresses with https, or addresses on the person's own machine.".into()
        );
    }
    let name = d["client_name"].as_str().unwrap_or_default().trim();
    if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
        return Err("It needs a client_name of up to 100 characters.".into());
    }
    // There is nowhere to keep a secret in a program that others can read.
    if d["token_endpoint_auth_method"].as_str().is_some_and(|m| m != "none") {
        return Err("Its token_endpoint_auth_method has to be none.".into());
    }
    let website = d["client_uri"].as_str().filter(|u| host_of(u).is_some() && u.len() < 500).map(Into::into);
    Ok(Described { name: name.into(), website, back })
}

pub(crate) fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(wish) = engine.take_effect(realm, LOOK_UP, "server", HOLD, now)? else { return Ok(false) };
    let id = wish.payload["program"].as_str().unwrap_or_default().to_owned();
    let network = engine.look(realm, Actor::nobody("system"), now, |v| v.service::<Outside>().cloned())?.0;
    let headers = BTreeMap::from([("accept".to_owned(), "application/json".to_owned())]);
    let ask = Ask { method: "GET".into(), url: id.clone(), headers, body: None };
    let found = match network.0.call(&ask) {
        Err(u) => Err(format!("The page about this program could not be read: {}", u.why)),
        Ok(a) if a.status != 200 => Err(format!("The page about this program answered {}.", a.status)),
        Ok(a) if a.body.len() > LARGEST => Err("The page about this program is too long.".into()),
        Ok(a) => match serde_json::from_str::<Value>(&a.body) {
            Ok(d) if d["client_id"] == id.as_str() => described(&d),
            Ok(_) => Err("The page about this program describes another one.".into()),
            Err(_) => Err("The page about this program is not a description of one.".into()),
        },
    };
    let result = match found {
        Ok(d) => json!({ "name": d.name, "website": d.website, "back": d.back }),
        Err(why) => json!({ "problem": why }),
    };
    engine.finish_effect(realm, &wish, result, now)?;
    Ok(true)
}

pub(crate) fn found(tx: &mut Tx, payload: &Value, result: &Value) -> Result<(), Fault> {
    let Some(mut p) = tx.get::<Program>(&payload["program"].as_str().unwrap_or_default().to_owned())? else {
        return Ok(());
    };
    (p.looking, p.at) = (false, tx.now());
    p.problem = result["problem"].as_str().map(Into::into);
    if p.problem.is_none() {
        p.name = result["name"].as_str().unwrap_or_default().into();
        p.website = result["website"].as_str().map(Into::into);
        p.back = serde_json::from_value(result["back"].clone())?;
    }
    tx.put(&p)
}
