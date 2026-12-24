//! People signing up, signing in, losing things and getting them back, in several browsers and
//! organizations, over days. A model written separately from the product says who is signed in as
//! whom, what they may do about it, and which organizations they are in, also when what carries
//! news between the logs dies halfway.

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world::ask;
use ::access::account::model::{Account, Session};
use ::access::account::ways::{self, Browser, Got, Made, Recovery, Shown, Signed, Site, Starting};
use identity::base64url;
use identity::webauthn::Expected;
use identity::webauthn::pretend::Authenticator;
use kernel::log::sha256_hex;
use kernel::op::{ACCOUNTS, RefusalCode};
use kernel::*;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::Ordering;

const MINUTE: u64 = 60_000;
const DAY: u64 = 24 * 60 * MINUTE;
const ORGS: [&str; 3] = ["red", "green", "blue"];

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub signed_up: usize,
    pub signed_in: usize,
    pub kept_out: usize,
    pub needs_person: usize,
    pub joined: usize,
    pub recovered: usize,
    pub recovery_stopped: usize,
    pub deleted: usize,
    pub needs_owner: usize,
}

/// A person as they are, whether or not Plumbline knows.
struct Person {
    email: String,
    device: Authenticator,
    /// Written down when it was shown.
    code: String,
}
#[derive(Clone, Default)]
struct Known {
    account: String,
    /// Passkeys that open it, by who holds them.
    opens: BTreeSet<usize>,
    code: String,
    recovering: Option<u64>,
}
struct Live {
    person: usize,
    used: u64,
    confirmed: u64,
}
#[derive(Default)]
struct Model {
    /// By the person whose address it has.
    accounts: BTreeMap<usize, Known>,
    /// By the secret in the cookie.
    sessions: BTreeMap<String, Live>,
    /// Organization, person, and whether they own it.
    within: BTreeMap<(usize, usize), bool>,
}

struct Run {
    engine: Engine,
    store: Arc<FaultyStore>,
    site: Site,
    now: u64,
    n: u64,
}
fn refused<T>(r: Result<T, Fault>, why: &str) -> Refusal {
    match r {
        Err(Fault::Refused(r)) => r,
        Err(e) => panic!("{why}: {e:?}"),
        Ok(_) => panic!("{why}: this should have been refused"),
    }
}
impl Run {
    fn change<T: Serialize + DeserializeOwned>(
        &self,
        f: impl FnOnce(&mut Tx) -> Result<T, Fault> + Send + 'static,
    ) -> Result<T, Fault> {
        let r = self.engine.system(ACCOUNTS, "test", self.now, move |tx| Ok(serde_json::to_value(f(tx)?)?))?;
        Ok(serde_json::from_value(r.output)?)
    }
    fn look<T>(&self, realm: &str, f: impl Fn(&View) -> Result<T, Fault>) -> T {
        let look = |v: &View| v.as_system("to compare with the model", |v| f(v));
        self.engine.look(realm, Actor::nobody("system"), self.now, look).unwrap().0
    }
    fn fresh(&mut self) -> String {
        self.n += 1;
        sha256_hex(format!("secret {}", self.n).as_bytes())
    }
    fn challenge(&mut self, flow: &str) -> String {
        let (flow, c) = (flow.to_owned(), base64url(self.fresh().as_bytes()));
        let again = c.clone();
        self.change(move |tx| ways::challenge(tx, &flow, &c)).unwrap();
        again
    }
    /// Shows that an address is theirs, as someone who reads its mail can.
    fn show(&mut self, flow: &str, email: &str) -> Result<Shown, Fault> {
        let (f, e, hash) = (flow.to_owned(), email.to_owned(), self.fresh());
        let h = hash.clone();
        self.change(move |tx| ways::send_code(tx, &f, &e, "123456", &h))?;
        let (f, wrong) = (flow.to_owned(), self.fresh());
        assert_eq!(self.change(move |tx| ways::check_code(tx, &f, &wrong))?, Shown::Wrong);
        let f = flow.to_owned();
        self.change(move |tx| ways::check_code(tx, &f, &hash))
    }
    /// Adds a new passkey with whatever this flow and browser may do.
    fn add_passkey(&mut self, p: &mut Person, flow: &str, session: Option<String>) -> (Result<Signed, Fault>, String) {
        self.n += 1;
        p.device = Authenticator::new(format!("{} {}", p.email, self.n).as_bytes()).unwrap();
        let c = self.challenge(flow);
        let site = self.site.clone();
        let raw = identity::from_base64url(&c).unwrap();
        let (client, attestation) =
            p.device.create(Expected { challenge: &raw, origin: &site.origin, site: &site.host });
        let (fresh, code) = (self.fresh(), self.fresh());
        let b = Browser { session, fresh: fresh.clone(), device: "browser".into() };
        let new = Starting { name: p.email.clone(), recovery: code.clone() };
        let made = Made { name: String::new(), client, attestation };
        let flow = flow.to_owned();
        let r = self.change(move |tx| ways::add_passkey(tx, &flow, &site, &b, &new, &made));
        if r.as_ref().is_ok_and(|s| s.recovery) {
            p.code = code;
        }
        (r, fresh)
    }
    fn sign_in(&mut self, p: &mut Person, session: Option<String>) -> (Result<Signed, Fault>, String) {
        let flow = self.fresh();
        let c = self.challenge(&flow);
        let site = self.site.clone();
        let raw = identity::from_base64url(&c).unwrap();
        let (client, authenticator, signature) =
            p.device.get(Expected { challenge: &raw, origin: &site.origin, site: &site.host });
        let fresh = self.fresh();
        let b = Browser { session, fresh: fresh.clone(), device: "browser".into() };
        let got = Got { id: base64url(&p.device.id), client, authenticator, signature };
        let twice = (flow.clone(), site.clone(), b.clone(), got.clone());
        let r = self.change(move |tx| ways::passkey(tx, &flow, &site, &b, &got));
        // What was sent once is worth nothing the second time.
        let (flow, site, b, got) = twice;
        refused(self.change(move |tx| ways::passkey(tx, &flow, &site, &b, &got)), "a repeated answer");
        (r, fresh)
    }
    /// Carries news between the logs until there is none, however often that fails.
    fn settle(&mut self) {
        self.store.calm.store(false, Ordering::Relaxed);
        let work = self.engine.registry().workers["accounts"];
        let mut quiet = 0;
        let mut turns = 0;
        while quiet < 3 {
            turns += 1;
            assert!(turns < 2000, "it never settles");
            let mut did = false;
            for realm in self.engine.realms().unwrap() {
                did |= match work(&self.engine, &realm, self.now) {
                    Ok(did) => did,
                    Err(Fault::Store(_)) => true,
                    Err(e) => panic!("{realm}: {e:?}"),
                };
            }
            quiet = if did { 0 } else { quiet + 1 };
            // A worker that died has to be waited for.
            self.now += MINUTE / 2;
        }
        self.store.calm.store(true, Ordering::Relaxed);
    }
}

#[allow(clippy::too_many_lines)]
pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let store = Arc::new(FaultyStore::new(seed ^ 0x5a5a, [0, 3][rng.below(2)]));
    store.calm.store(true, Ordering::Relaxed);
    let engine = Engine::new(app::registry(), store.clone());
    let site = Site { origin: "https://p.example".into(), host: "p.example".into() };
    let mut r = Run { engine, store, site, now: DAY, n: 0 };
    let mut people: Vec<Person> = (0..4)
        .map(|i| Person {
            email: format!("p{i}@example.com"),
            device: Authenticator::new(&[i, 0]).unwrap(),
            code: String::new(),
        })
        .collect();
    let mut m = Model::default();
    let mut t = Tally::default();

    for step in 0..steps {
        let at = format!("seed {seed}, step {step}");
        // Mostly minutes, so that things happen while people are still signed in.
        let jumps = [11 * MINUTE, 61 * MINUTE, DAY, 4 * DAY, 4 * DAY, 31 * DAY];
        r.now += if rng.one_in(3) { jumps[rng.below(jumps.len())] } else { MINUTE };
        let now = r.now;
        let live = |s: &Live| now < s.used + 30 * DAY;
        m.sessions.retain(|_, s| live(s));
        let i = rng.below(people.len());
        // A browser that someone is signed in to, not always their own, or none.
        let cookies: Vec<String> = m.sessions.keys().cloned().collect();
        let cookie = (!cookies.is_empty() && !rng.one_in(4)).then(|| cookies[rng.below(cookies.len())].clone());
        let holder = cookie.as_ref().map(|c| m.sessions[c].person);
        let i = holder.filter(|_| rng.one_in(3)).unwrap_or(i);
        let confirmed = cookie.as_ref().is_some_and(|c| now < m.sessions[c].confirmed + 10 * MINUTE);
        let actor = |p: usize, c: &str, m: &Model| Actor {
            in_person: confirmed,
            device: Some(c[..16].into()),
            ..Actor::member(&m.accounts[&p].account, "web")
        };
        let own = |r: &Run, op: &str, input: Value, m: &Model| {
            let (p, c) = (holder.unwrap(), cookie.as_ref().unwrap());
            ask(&r.engine, ACCOUNTS, &actor(p, c, m), op, input, None, now)
        };
        match rng.below(12) {
            0 | 1 => {
                // Signing up, or trying to with an address that is in use.
                let flow = r.fresh();
                let email = people[i].email.clone();
                let Ok(shown) = r.show(&flow, &email) else { continue };
                assert_eq!(shown == Shown::Known, m.accounts.contains_key(&i), "{at}");
                let old = people[i].device.id.clone();
                let mut p = std::mem::replace(
                    &mut people[i],
                    Person { email, device: Authenticator::new(b"-").unwrap(), code: String::new() },
                );
                let (got, fresh) = if shown == Shown::New {
                    r.add_passkey(&mut p, &flow, None)
                } else {
                    let keep = std::mem::replace(&mut p.device, Authenticator::new(b"-").unwrap());
                    let got = r.add_passkey(&mut p, &flow, None);
                    p.device = keep;
                    assert_eq!(p.device.id, old);
                    got
                };
                if shown == Shown::New {
                    let s = got.unwrap();
                    assert!(s.fresh && s.recovery && s.created, "{at}");
                    let k = Known { account: s.account, opens: [i].into(), code: p.code.clone(), recovering: None };
                    m.accounts.insert(i, k);
                    m.sessions.insert(fresh, Live { person: i, used: now, confirmed: now });
                    t.signed_up += 1;
                } else {
                    refused(got, &at);
                    t.kept_out += 1;
                }
                people[i] = p;
            }
            2 | 3 => {
                let (got, fresh) = r.sign_in(&mut people[i], cookie.clone());
                let opens = m.accounts.get(&i).is_some_and(|k| k.opens.contains(&i));
                if opens {
                    let s = got.unwrap();
                    assert_eq!(s.account, m.accounts[&i].account, "{at}");
                    assert_eq!(s.fresh, holder != Some(i), "{at}: confirming keeps the session");
                    if s.fresh {
                        // The browser's cookie is replaced, so whoever had it is signed out there.
                        if let Some(c) = &cookie {
                            m.sessions.remove(c);
                        }
                        m.sessions.insert(fresh, Live { person: i, used: now, confirmed: now });
                    } else {
                        let l = m.sessions.get_mut(cookie.as_ref().unwrap()).unwrap();
                        (l.used, l.confirmed) = (now, now);
                    }
                    t.signed_in += 1;
                } else {
                    refused(got, &at);
                    t.kept_out += 1;
                }
            }
            4 => {
                // Getting an account back with the code, or by waiting.
                let flow = r.fresh();
                let email = people[i].email.clone();
                let Ok(shown) = r.show(&flow, &email) else { continue };
                if shown == Shown::New {
                    let f = flow.clone();
                    refused(r.change(move |tx| ways::recover(tx, &f, None)), &at);
                    continue;
                }
                let k = m.accounts.get_mut(&i).unwrap();
                let code = match rng.below(3) {
                    0 => Some(people[i].code.clone()),
                    1 => Some("guess".to_owned()),
                    _ => None,
                };
                let f = flow.clone();
                let given = code.clone();
                let got = r.change(move |tx| ways::recover(tx, &f, given.as_deref())).unwrap();
                let expected = match (&code, k.recovering) {
                    (Some(c), _) if *c == k.code => Recovery::Ready,
                    (Some(_), _) => Recovery::WrongCode,
                    (None, Some(ready)) if ready <= now => Recovery::Ready,
                    (None, Some(ready)) => Recovery::Wait(ready),
                    (None, None) => {
                        k.recovering = Some(now + 3 * DAY);
                        Recovery::Wait(now + 3 * DAY)
                    }
                };
                assert_eq!(got, expected, "{at}");
                let mut p = std::mem::replace(
                    &mut people[i],
                    Person { email, device: Authenticator::new(b"-").unwrap(), code: String::new() },
                );
                if got == Recovery::Ready {
                    let (got, fresh) = r.add_passkey(&mut p, &flow, None);
                    assert!(got.unwrap().recovery, "{at}");
                    // Everyone else is out.
                    m.sessions.retain(|_, s| s.person != i);
                    m.sessions.insert(fresh, Live { person: i, used: now, confirmed: now });
                    *k = Known { opens: [i].into(), code: p.code.clone(), recovering: None, ..k.clone() };
                    t.recovered += 1;
                }
                people[i] = p;
            }
            5 if holder.is_some() => {
                let h = holder.unwrap();
                let got = own(&r, "account.cancel_recovery", json!({}), &m);
                let k = m.accounts.get_mut(&h).unwrap();
                assert_eq!(got.is_ok(), k.recovering.is_some(), "{at}");
                t.recovery_stopped += usize::from(k.recovering.take().is_some());
            }
            6 if holder.is_some() => {
                // Signing out one device, or all others.
                let (h, c) = (holder.unwrap(), cookie.clone().unwrap());
                let one = rng.one_in(2);
                let other = cookies[rng.below(cookies.len())].clone();
                let input = if one { json!({ "device": other[..16] }) } else { json!({}) };
                let got = own(&r, "account.sign_out", input, &m);
                let mine = m.sessions[&other].person == h;
                assert_eq!(got.is_ok(), !one || mine, "{at}");
                if got.is_ok() {
                    m.sessions.retain(|k, s| if one { *k != other } else { s.person != h || *k == c });
                }
            }
            7 if holder.is_some() => {
                // Someone else's passkey is added to an account, if whoever is there confirmed.
                let h = holder.unwrap();
                let flow = r.fresh();
                let keep = std::mem::replace(&mut people[i].device, Authenticator::new(b"-").unwrap());
                let mut p = Person { email: people[i].email.clone(), device: keep, code: people[i].code.clone() };
                let known = m.accounts.values().any(|k| k.opens.contains(&i));
                if known {
                    people[i] = p;
                    continue;
                }
                let (got, _) = r.add_passkey(&mut p, &flow, cookie.clone());
                people[i] = p;
                if confirmed {
                    assert!(!got.unwrap().fresh, "{at}");
                    if i == h {
                        m.accounts.get_mut(&h).unwrap().opens.insert(i);
                    } else {
                        // Its holder can now sign in as `h`. Taken off again, as anyone would.
                        let id = base64url(&people[i].device.id);
                        own(&r, "account.remove_passkey", json!({ "passkey": id }), &m).unwrap();
                    }
                } else {
                    assert_eq!(refused(got, &at).code, RefusalCode::NeedsPerson, "{at}");
                    t.needs_person += 1;
                }
            }
            8 | 9 if holder.is_some() => {
                let h = holder.unwrap();
                let o = rng.below(ORGS.len());
                let exists =
                    m.within.keys().any(|(org, _)| *org == o) || r.engine.realms().unwrap().contains(&ORGS[o].into());
                if !exists {
                    own(&r, "account.create_organization", json!({ "name": ORGS[o], "handle": ORGS[o] }), &m).unwrap();
                    r.settle();
                    m.within.insert((o, h), true);
                } else {
                    // Invited by address, though not always the one who accepts.
                    let Some((_, boss)) = m.within.iter().find(|((org, _), owns)| *org == o && **owns).map(|(k, _)| *k)
                    else {
                        continue;
                    };
                    let boss = m.accounts[&boss].account.clone();
                    let boss = r.look(ORGS[o], |v| v.by::<Member>("account", &(&boss,), None, 1)).items[0].id.clone();
                    let input = json!({ "email": people[i].email });
                    let invited =
                        ask(&r.engine, ORGS[o], &Actor::member(&boss, "web"), "access.invite", input, None, now);
                    let id = invited.unwrap().output["id"].clone();
                    if own(&r, "account.join", json!({ "org": ORGS[o], "invitation": id }), &m).is_err() {
                        // Too many in an hour.
                        continue;
                    }
                    r.settle();
                    let listed = own(&r, "account.organizations", json!({}), &m).unwrap().output;
                    let waits = listed["waiting"].as_array().unwrap().iter().find(|w| w["org"] == ORGS[o]).cloned();
                    // Only its own address opens it, and someone who is in already needs nothing.
                    if h == i && !m.within.contains_key(&(o, h)) {
                        assert_eq!(waits, None, "{at}");
                        m.within.insert((o, h), false);
                        t.joined += 1;
                    } else if h != i && !m.within.contains_key(&(o, h)) {
                        assert!(waits.unwrap()["refused"].is_string(), "{at}");
                    }
                }
            }
            10 if holder.is_some() => {
                // Leaving, or handing an organization on.
                let h = holder.unwrap();
                let Some((&(o, _), &owns)) = m.within.iter().find(|((_, p), _)| *p == h) else { continue };
                let me = m.accounts[&h].account.clone();
                let me = r.look(ORGS[o], |v| v.by::<Member>("account", &(&me,), None, 1)).items[0].id.clone();
                let owners = m.within.iter().filter(|((org, _), owns)| *org == o && **owns).count();
                let input = json!({ "member": me });
                let got = ask(&r.engine, ORGS[o], &Actor::member(&me, "web"), "access.remove_member", input, None, now);
                assert_eq!(got.is_ok(), !owns || owners > 1, "{at}");
                if got.is_ok() {
                    m.within.remove(&(o, h));
                    r.settle();
                }
            }
            11 if holder.is_some() => {
                let h = holder.unwrap();
                let got = own(&r, "account.delete", json!({}), &m);
                if !confirmed {
                    assert_eq!(refused(got, &at).code, RefusalCode::NeedsPerson, "{at}");
                    t.needs_person += 1;
                    continue;
                }
                got.unwrap();
                r.settle();
                let stuck = (0..ORGS.len()).any(|o| {
                    let within: Vec<bool> =
                        m.within.iter().filter(|((org, _), _)| *org == o).map(|(_, w)| *w).collect();
                    let owns = m.within.get(&(o, h)) == Some(&true);
                    owns && within.iter().filter(|w| **w).count() == 1
                });
                let id = m.accounts[&h].account.clone();
                let left = r.look(ACCOUNTS, |v| v.get::<Account>(&id));
                assert_eq!(left.is_some(), stuck, "{at}");
                if stuck {
                    t.needs_owner += 1;
                } else {
                    t.deleted += 1;
                    for o in ORGS.iter().filter(|o| r.engine.realms().unwrap().contains(&(**o).to_owned())) {
                        // Nothing in the organization's own records names them any more.
                        let all = r.look(o, |v| Ok(v.list::<Member>(&(), None, 100)?.items));
                        assert!(all.iter().all(|m| m.account.as_ref() != Some(&id)), "{at}");
                        let gone = m.within.contains_key(&(ORGS.iter().position(|x| x == o).unwrap(), h));
                        assert!(!gone || all.iter().any(|m| m.name == "Former member" && !m.active), "{at}");
                    }
                    m.accounts.remove(&h);
                    m.sessions.retain(|_, s| s.person != h);
                    m.within.retain(|(_, p), _| *p != h);
                }
            }
            _ => {}
        }

        // Exactly these browsers are signed in, each as whom the model says.
        let now = r.now;
        let expected: BTreeMap<String, String> = m
            .sessions
            .iter()
            .filter(|(_, s)| now < s.used + 30 * DAY)
            .map(|(c, s)| (c.clone(), m.accounts[&s.person].account.clone()))
            .collect();
        let real = r.look(ACCOUNTS, |v| Ok(v.list::<Session>(&(), None, 1000)?.items));
        let real: BTreeMap<_, _> =
            real.into_iter().filter(|s| s.is_live(now)).map(|s| (s.hash.clone(), s.account)).collect();
        assert_eq!(real, expected, "{at}");
        // And everyone's list of organizations is what those organizations say.
        for (p, k) in &m.accounts {
            let who = Actor::member(&k.account, "web");
            let list = ask(&r.engine, ACCOUNTS, &who, "account.organizations", json!({}), None, now).unwrap().output;
            let list: BTreeSet<String> = list["organizations"]
                .as_array()
                .unwrap()
                .iter()
                .map(|o| o["org"].as_str().unwrap().to_owned())
                .collect();
            let within = m.within.keys().filter(|(_, x)| x == p).map(|(o, _)| ORGS[*o].to_owned()).collect();
            assert_eq!(list, within, "{at}, person {p}");
        }
    }
    t
}

/// Gives the member of this name an account, as if they had signed up and then founded or joined.
/// Its id is `account-of-` and their name in small letters.
pub fn account(engine: &Engine, realm: &'static str, name: &'static str, now: u64) {
    let id = format!("account-of-{}", name.to_lowercase());
    let theirs = id.clone();
    use ::access::account::model::{Account, Belongs, Listed};
    let member = engine
        .system(realm, "test.account", now, move |tx| {
            let all = tx.list::<Member>(&(), None, 100)?.items;
            let mut m = all.into_iter().find(|m| m.name == name).ok_or_else(|| Fault::not_found("such member"))?;
            m.account = Some(theirs);
            tx.put(&m)?;
            Ok(m.id.into())
        })
        .unwrap()
        .output;
    engine
        .system(ACCOUNTS, "test.account", now, move |tx| {
            tx.put(&Member::new(id.clone(), name.into(), MemberKind::Person, Role::Guest))?;
            tx.put(&Account {
                id: id.clone(),
                emails: vec![format!("{}@example.com", name.to_lowercase())],
                password: None,
                recovery: None,
                recovering: None,
                made_by: None,
                deletion: None,
                created: now,
            })?;
            tx.put(&Listed { org: realm.into(), name: realm.into(), at: 1, closing: None })?;
            let member = member.as_str().unwrap_or_default().to_owned();
            tx.put(&Belongs { account: id, org: realm.into(), member, active: true, at: 1 })?;
            Ok(Value::Null)
        })
        .unwrap();
}
