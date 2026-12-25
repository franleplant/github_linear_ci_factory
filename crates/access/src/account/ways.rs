//! Signing up, signing in, confirming and recovering. The server calls these as the system, with
//! randomness, encryption and slow hashing already done, because none of that can be part of a
//! commit. What may follow what is decided here, so a server cannot skip a step.

use super::model::*;
use crate::model::{Profile, named};
use identity::webauthn::{self, Expected};
use kernel::op::RefusalCode;
use kernel::*;
use serde::{Deserialize, Serialize};
use serde_json::json;

const FLOW: u64 = 15 * MINUTE;

fn again() -> Fault {
    Fault::refuse(RefusalCode::Conflict, "This took too long, or was already used. Start again.")
}
fn flow(tx: &Tx, hash: &str) -> Result<Flow, Fault> {
    tx.get::<Flow>(&hash.to_owned())?.filter(|f| f.expires > tx.now()).ok_or_else(again)
}
/// The flow with this secret, begun if there is none.
fn begin(tx: &mut Tx, hash: &str) -> Result<Flow, Fault> {
    let until = tx.now() + FLOW;
    match tx.get::<Flow>(&hash.to_owned())? {
        Some(f) if f.expires > tx.now() => Ok(Flow { expires: until, ..f }),
        old => {
            if old.is_none() {
                tx.at("account.forget", &Scope::org(), json!({ "flow": hash }), until)?;
            }
            Ok(Flow { hash: hash.into(), expires: until, ..Flow::default() })
        }
    }
}
pub fn account(view: &View, id: &str) -> Result<Account, Fault> {
    view.get::<Account>(&id.to_owned())?.ok_or_else(|| Fault::refuse(RefusalCode::SignIn, "This account is gone."))
}
fn by_email(tx: &Tx, email: &str) -> Result<Option<Account>, Fault> {
    match tx.get::<Address>(&email.to_owned())? {
        Some(a) => tx.get::<Account>(&a.account),
        None => Ok(None),
    }
}
pub fn sessions(view: &View, account: &str) -> Result<Vec<Session>, Fault> {
    Ok(view.by::<Session>("account", &(account,), None, usize::MAX)?.items)
}
pub fn passkeys(view: &View, account: &str) -> Result<Vec<Passkey>, Fault> {
    Ok(view.by::<Passkey>("account", &(account,), None, usize::MAX)?.items)
}

/// The browser asking: the secret of its session if it has one, and of a new one if it is about
/// to get one. All as SHA-256.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Browser {
    pub session: Option<String>,
    pub fresh: String,
    pub device: String,
}
/// What the server puts in the cookie: the session that is good now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Signed {
    pub account: String,
    /// The fresh session was used, and not the one the browser had.
    pub fresh: bool,
    /// The account did not exist before.
    pub created: bool,
    /// A new recovery code took the place of the old one.
    pub recovery: bool,
}

fn live(view: &View, b: &Browser) -> Result<Option<Session>, Fault> {
    let Some(h) = &b.session else { return Ok(None) };
    Ok(view.get::<Session>(h)?.filter(|s| s.is_live(view.now())))
}

/// Signs the browser in, or confirms who is using it if it already was.
fn signed(tx: &mut Tx, b: &Browser, id: &str) -> Result<Signed, Fault> {
    let now = tx.now();
    let (s, fresh) = match live(tx, b)?.filter(|s| s.account == id) {
        Some(s) => (Session { last_used: now, confirmed: now, only: None, ..s }, false),
        None => {
            // The cookie is about to be replaced, so the session it held would only linger.
            if let Some(old) = live(tx, b)? {
                tx.remove(&old)?;
            }
            let vouched = Default::default();
            let (account, device) = (id.to_owned(), b.device.chars().take(300).collect());
            let hash = b.fresh.clone();
            (Session { hash, account, device, created: now, last_used: now, confirmed: now, only: None, vouched }, true)
        }
    };
    tx.put(&s)?;
    say(tx, id, &SignedIn { device: s.id() })?;
    Ok(Signed { account: id.into(), fresh, created: false, recovery: false })
}

pub fn send_code(tx: &mut Tx, hash: &str, email: &str, code: &str, code_hash: &str) -> Result<(), Fault> {
    let email = email.trim().to_lowercase();
    if !crate::invitations::is_email(&email) {
        return Err(Fault::invalid("This is not an email address. Write one such as name@example.com."));
    }
    count(tx, &format!("mail:{email}"), 5, HOUR)?;
    let mut f = begin(tx, hash)?;
    f.code = Some(Code { email: email.clone(), hash: code_hash.into(), tries: 0 });
    f.email = None;
    tx.put(&f)?;
    send(tx, &email, Mail::Code { code: code.into() })
}

/// What someone can do with an address that is theirs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shown {
    /// The code was wrong, which counts.
    Wrong,
    New,
    /// There is an account with it.
    Known,
}
pub fn check_code(tx: &mut Tx, hash: &str, code_hash: &str) -> Result<Shown, Fault> {
    let mut f = flow(tx, hash)?;
    let Some(mut c) = f.code.take().filter(|c| c.tries < 5) else {
        return Err(Fault::conflict("This code can no longer be used. Ask for a new one."));
    };
    let right = identity::same(c.hash.as_bytes(), code_hash.as_bytes());
    let shown = if right {
        let known = by_email(tx, &c.email)?.is_some();
        f.email = Some(c.email);
        if known { Shown::Known } else { Shown::New }
    } else {
        c.tries += 1;
        f.code = Some(c);
        Shown::Wrong
    };
    tx.put(&f)?;
    Ok(shown)
}

/// Prepares for a passkey: a new one, or one to sign in with.
pub fn challenge(tx: &mut Tx, hash: &str, challenge: &str) -> Result<(), Fault> {
    let mut f = begin(tx, hash)?;
    f.challenge = Some(challenge.into());
    tx.put(&f)
}

/// Who is adding a way to sign in, and how they may.
enum Adding {
    /// Signed in and confirmed.
    Own(Account),
    Recovering(Account),
    /// With an address that is theirs and nobody's yet.
    New(String),
}
fn adding(tx: &Tx, f: &Flow, b: &Browser) -> Result<Adding, Fault> {
    if let Some(id) = &f.recover {
        return Ok(Adding::Recovering(account(tx, id)?));
    }
    if let Some(s) = live(tx, b)? {
        let a = account(tx, &s.account)?;
        may_change(tx, &s, &a)?;
        return Ok(Adding::Own(a));
    }
    let email = f.email.clone().ok_or_else(|| Fault::conflict("Show that your email address is yours first."))?;
    if by_email(tx, &email)?.is_some() {
        return Err(Fault::conflict("There is already an account with this address. Sign in, or recover it."));
    }
    Ok(Adding::New(email))
}
/// Changing how to sign in needs the person, and more than an organization's word for who it is.
fn may_change(view: &View, s: &Session, a: &Account) -> Result<(), Fault> {
    if s.only.is_some() && s.only != a.made_by {
        return Err(Fault::refuse(
            RefusalCode::Forbidden,
            "You are signed in through an organization. Sign in with your own passkey or password to change your account.",
        ));
    }
    if s.is_confirmed(view.now()) { Ok(()) } else { Err(Fault::needs_person()) }
}

/// The name of a new account, and the SHA-256 of the recovery code it, or a recovered one, gets.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Starting {
    pub name: String,
    pub recovery: String,
}
/// Finishes signing up, recovering or adding, once `add` put the new way in on the account.
fn add_way(
    tx: &mut Tx,
    f: &mut Flow,
    b: &Browser,
    new: &Starting,
    what: (&str, Change),
    add: impl FnOnce(&mut Tx, &mut Account) -> Result<(), Fault>,
) -> Result<Signed, Fault> {
    let how = adding(tx, f, b)?;
    (f.challenge, f.app, f.recover, f.email) = (None, None, None, None);
    tx.put(f)?;
    let is_new = matches!(how, Adding::New(_));
    let (mut a, starts) = match how {
        Adding::Own(mut a) => {
            tell(tx, &a, &Mail::Changed { what: what.1 })?;
            // From now on they can sign in without the organization that made the account.
            if !a.emails.is_empty() {
                a.made_by = None;
            }
            (a, false)
        }
        Adding::Recovering(mut a) => {
            close(tx, &a.id)?;
            (a.password, a.recovering, a.made_by) = (None, None, None);
            (a, true)
        }
        Adding::New(email) => {
            let a = create(tx, &new.name, vec![email.clone()], None)?;
            tx.put(&Address { email, account: a.id.clone() })?;
            (a, true)
        }
    };
    add(tx, &mut a)?;
    if starts {
        a.recovery = Some(new.recovery.clone());
    }
    tx.put(&a)?;
    say(tx, &a.id, &WayInAdded { what: what.0.into() })?;
    if starts && !is_new {
        say(tx, &a.id, &Recovered {})?;
        tell(tx, &a, &Mail::Changed { what: Change::Recovered })?;
    }
    if !starts {
        return Ok(Signed { account: a.id, fresh: false, created: false, recovery: false });
    }
    Ok(Signed { recovery: true, created: is_new, ..signed(tx, b, &a.id)? })
}
fn create(tx: &mut Tx, name: &str, emails: Vec<String>, made_by: Option<String>) -> Result<Account, Fault> {
    let id = tx.new_id();
    // A guest, because having an account gives nothing in this log but what is one's own.
    tx.put(&Member::new(id.clone(), named(name)?, MemberKind::Person, Role::Guest))?;
    let created = tx.now();
    let a = Account { id, emails, password: None, recovery: None, recovering: None, made_by, deletion: None, created };
    tx.put(&a)?;
    say(tx, &a.id, &AccountCreated {})?;
    Ok(a)
}
/// Takes away every passkey and signs out every device.
fn close(tx: &mut Tx, account: &str) -> Result<(), Fault> {
    for p in passkeys(tx, account)? {
        tx.remove(&p)?;
    }
    for s in sessions(tx, account)? {
        tx.remove(&s)?;
    }
    Ok(())
}

/// Where Plumbline is, which passkeys are tied to.
#[derive(Clone, Debug)]
pub struct Site {
    /// Such as `https://plumbline.example`.
    pub origin: String,
    /// The host name in it.
    pub host: String,
}
fn asked(f: &Flow) -> Result<Vec<u8>, Fault> {
    identity::from_base64url(f.challenge.as_ref().ok_or_else(again)?).map_err(|_| again())
}
fn rejected(e: identity::Rejected) -> Fault {
    Fault::refuse(
        RefusalCode::SignIn,
        format!("This passkey was not accepted: {}. Try again, or sign in another way.", e.0),
    )
}

/// What `navigator.credentials.create` gave.
#[derive(Clone, Debug)]
pub struct Made {
    pub name: String,
    pub client: Vec<u8>,
    pub attestation: Vec<u8>,
}
pub fn add_passkey(
    tx: &mut Tx,
    hash: &str,
    site: &Site,
    b: &Browser,
    new: &Starting,
    made: &Made,
) -> Result<Signed, Fault> {
    let mut f = flow(tx, hash)?;
    let challenge = asked(&f)?;
    let e = Expected { challenge: &challenge, origin: &site.origin, site: &site.host };
    let m = webauthn::register(&made.client, &made.attestation, e).map_err(rejected)?;
    if tx.is_taken::<Passkey>(&m.id)? {
        return Err(Fault::conflict("This passkey is already in use. Choose another one."));
    }
    let name = named(if made.name.trim().is_empty() { "Passkey" } else { &made.name })?;
    add_way(tx, &mut f, b, new, ("passkey", Change::PasskeyAdded), |tx, a| {
        let now = tx.now();
        let (id, account) = (m.id, a.id.clone());
        tx.put(&Passkey { id, account, name, key: m.key, count: m.count, created: now, last_used: now })
    })
}

/// What `navigator.credentials.get` gave.
#[derive(Clone, Debug)]
pub struct Got {
    pub id: String,
    pub client: Vec<u8>,
    pub authenticator: Vec<u8>,
    pub signature: Vec<u8>,
}
pub fn passkey(tx: &mut Tx, hash: &str, site: &Site, b: &Browser, got: &Got) -> Result<Signed, Fault> {
    let mut f = flow(tx, hash)?;
    let challenge = asked(&f)?;
    let e = Expected { challenge: &challenge, origin: &site.origin, site: &site.host };
    let mut p: Passkey = tx.get(&got.id)?.ok_or_else(|| {
        Fault::refuse(
            RefusalCode::SignIn,
            "This passkey is not in use here any more. Sign in another way, or recover your account.",
        )
    })?;
    p.count =
        webauthn::sign_in(&got.client, &got.authenticator, &got.signature, &p.key, p.count, e).map_err(rejected)?;
    p.last_used = tx.now();
    tx.put(&p)?;
    f.challenge = None;
    tx.put(&f)?;
    signed(tx, b, &p.account)
}

/// Remembers the secret shown for an authenticator app until a code from it proves it arrived.
pub fn show_app(tx: &mut Tx, hash: &str, b: &Browser, sealed: &str) -> Result<(), Fault> {
    let mut f = begin(tx, hash)?;
    adding(tx, &f, b)?;
    f.app = Some(sealed.into());
    tx.put(&f)
}
/// The secret from [`show_app`], and an address that a password should not resemble.
pub fn shown_app(tx: &mut Tx, hash: &str) -> Result<(String, String), Fault> {
    count(tx, &format!("app:{hash}"), 10, HOUR)?;
    let f = flow(tx, hash)?;
    Ok((f.app.ok_or_else(again)?, f.email.unwrap_or_default()))
}
/// Sets a password with its second factor. `step` is that of the code that was right.
pub fn set_password(
    tx: &mut Tx,
    hash: &str,
    b: &Browser,
    new: &Starting,
    argon: &str,
    step: u64,
) -> Result<Signed, Fault> {
    let mut f = flow(tx, hash)?;
    let app = f.app.clone().ok_or_else(again)?;
    add_way(tx, &mut f, b, new, ("password", Change::PasswordSet), |_, a| {
        a.password = Some(Password { hash: argon.into(), app, step });
        Ok(())
    })
}

/// The hash to compare a password with, if there is one. Counts the attempt first, so guesses made
/// all at once are counted too. The answer to someone guessing is the same either way.
pub fn try_password(tx: &mut Tx, email: &str) -> Result<Option<String>, Fault> {
    let email = email.trim().to_lowercase();
    count(tx, &format!("password:{email}"), 10, 15 * MINUTE)?;
    Ok(by_email(tx, &email)?.and_then(|a| a.password).map(|p| p.hash))
}
/// The password matched `argon`. Next comes the code.
pub fn password_right(tx: &mut Tx, hash: &str, email: &str, argon: &str) -> Result<(), Fault> {
    let a = by_email(tx, &email.trim().to_lowercase())?.ok_or_else(again)?;
    if a.password.as_ref().map(|p| p.hash.as_str()) != Some(argon) {
        return Err(again());
    }
    let mut f = begin(tx, hash)?;
    f.half = Some(a.id);
    tx.put(&f)
}
/// The app's secret, encrypted, and the last code used.
pub fn try_app(tx: &mut Tx, hash: &str) -> Result<(String, u64), Fault> {
    let id = flow(tx, hash)?.half.ok_or_else(again)?;
    count(tx, &format!("code:{id}"), 5, 15 * MINUTE)?;
    let p = account(tx, &id)?.password.ok_or_else(again)?;
    Ok((p.app, p.step))
}
pub fn app_right(tx: &mut Tx, hash: &str, b: &Browser, step: u64) -> Result<Signed, Fault> {
    let mut f = flow(tx, hash)?;
    let mut a = account(tx, &f.half.take().ok_or_else(again)?)?;
    tx.put(&f)?;
    // Two requests with one code: the second is too late.
    let p = a.password.as_mut().filter(|p| step > p.step).ok_or_else(again)?;
    p.step = step;
    tx.put(&a)?;
    signed(tx, b, &a.id)
}

/// Adds the address just shown to be theirs to the account signed in.
pub fn add_email(tx: &mut Tx, hash: &str, b: &Browser) -> Result<(), Fault> {
    let mut f = flow(tx, hash)?;
    let s = live(tx, b)?.ok_or_else(|| Fault::refuse(RefusalCode::SignIn, "Sign in to do this."))?;
    let mut a = account(tx, &s.account)?;
    may_change(tx, &s, &a)?;
    let email = f.email.take().ok_or_else(again)?;
    if tx.is_taken::<Address>(&email)? {
        return Err(Fault::conflict("This address is already in use. Give another one."));
    }
    if a.emails.len() >= 10 {
        return Err(Fault::invalid("An account has up to 10 addresses."));
    }
    tell(tx, &a, &Mail::Changed { what: Change::EmailAdded })?;
    a.emails.push(email.clone());
    if a.password.is_some() || !passkeys(tx, &a.id)?.is_empty() {
        a.made_by = None;
    }
    tx.put(&f)?;
    tx.put(&a)?;
    tx.put(&Address { email, account: a.id.clone() })?;
    say(tx, &a.id, &WayInAdded { what: "email".into() })
}

/// How far someone got with recovering an account whose address is theirs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Recovery {
    /// They can now add a new way to sign in, which closes all others.
    Ready,
    WrongCode,
    /// Come back at this time, and show the address again.
    Wait(u64),
}
pub fn recover(tx: &mut Tx, hash: &str, code: Option<&str>) -> Result<Recovery, Fault> {
    let mut f = flow(tx, hash)?;
    let email = f.email.clone().ok_or_else(|| Fault::conflict("Show that your email address is yours first."))?;
    let mut a = by_email(tx, &email)?.ok_or_else(again)?;
    let (now, waited) = (tx.now(), a.recovering.is_some_and(|t| t <= tx.now()));
    match code {
        Some(c) => {
            count(tx, &format!("recovery:{}", a.id), 10, HOUR)?;
            if !a.recovery.as_ref().is_some_and(|r| identity::same(r.as_bytes(), c.as_bytes())) {
                return Ok(Recovery::WrongCode);
            }
        }
        None if waited => {}
        None => {
            let ready = a.recovering.unwrap_or(now + RECOVERY);
            if a.recovering.is_none() {
                a.recovering = Some(ready);
                tx.put(&a)?;
                say(tx, &a.id, &RecoveryStarted { ready })?;
                tell(tx, &a, &Mail::RecoveryStarted { ready })?;
            }
            return Ok(Recovery::Wait(ready));
        }
    }
    f.recover = Some(a.id);
    tx.put(&f)?;
    Ok(Recovery::Ready)
}

pub fn sign_out(tx: &mut Tx, session: &str) -> Result<(), Fault> {
    if let Some(s) = tx.get::<Session>(&session.to_owned())? {
        tx.remove(&s)?;
        say(tx, &s.account, &SignedOut { device: s.id() })?;
    }
    Ok(())
}
/// Notes that a session was used.
pub fn used(tx: &mut Tx, session: &str) -> Result<(), Fault> {
    if let Some(s) = tx.get::<Session>(&session.to_owned())?.filter(|s| s.is_live(tx.now())) {
        let last_used = tx.now();
        tx.put(&Session { last_used, ..s })?;
    }
    Ok(())
}

pub fn ask_provider(tx: &mut Tx, hash: &str, asked: Asked) -> Result<(), Fault> {
    let mut f = begin(tx, hash)?;
    f.sso = Some(asked);
    tx.put(&f)
}
pub fn asked_provider(view: &View, hash: &str) -> Result<Asked, Fault> {
    let f = view.get::<Flow>(&hash.to_owned())?.filter(|f| f.expires > view.now());
    f.and_then(|f| f.sso).ok_or_else(again)
}
/// Whom an organization's identity provider vouched for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Vouched {
    pub subject: String,
    pub name: String,
    /// When the provider itself last checked who they are, if it says.
    pub at: Option<u64>,
    /// Names the answer, where nothing else keeps it from being used twice.
    pub answer: Option<String>,
}
/// Signs in someone their organization's identity provider knows.
///
/// The provider decides who is who in its own organization and nowhere else. So an address it
/// names never leads to an account that exists: the person links the two by being signed in to it
/// in the same browser. And a session it alone started opens only that organization.
pub fn provider(tx: &mut Tx, hash: &str, b: &Browser, v: &Vouched) -> Result<Signed, Fault> {
    let mut f = flow(tx, hash)?;
    let org = f.sso.take().ok_or_else(again)?.org;
    tx.put(&f)?;
    let now = tx.now();
    if let Some(id) = v.answer.as_ref().map(|a| format!("{org}/{a}")) {
        if tx.is_taken::<Used>(&id)? {
            return Err(again());
        }
        tx.at("account.forget", &Scope::org(), json!({ "used": id }), now + DAY)?;
        tx.put(&Used { id })?;
    }
    let mine = live(tx, b)?;
    let mut created = false;
    let account = match tx.get::<Link>(&(org.clone(), v.subject.clone()))? {
        Some(l) => l.account,
        None => {
            let own = mine.as_ref().filter(|s| s.only.is_none()).map(|s| s.account.clone());
            let id = match own {
                Some(a) => a,
                None => {
                    created = true;
                    create(tx, &v.name, vec![], Some(org.clone()))?.id
                }
            };
            tx.put(&Link { org: org.clone(), subject: v.subject.clone(), account: id.clone() })?;
            id
        }
    };
    let confirmed = v.at.unwrap_or(0).min(now);
    let (mut s, fresh) = match mine.filter(|s| s.account == account) {
        Some(s) => (s, false),
        None => {
            let device = b.device.chars().take(300).collect();
            let (hash, only) = (b.fresh.clone(), Some(org.clone()));
            let vouched = Default::default();
            (
                Session {
                    hash,
                    account: account.clone(),
                    device,
                    created: now,
                    last_used: now,
                    confirmed,
                    only,
                    vouched,
                },
                true,
            )
        }
    };
    s.last_used = now;
    if s.only.as_ref() == Some(&org) {
        s.confirmed = s.confirmed.max(confirmed);
    }
    s.vouched.insert(org, now);
    tx.put(&s)?;
    say(tx, &account, &SignedIn { device: s.id() })?;
    Ok(Signed { account, fresh, created, recovery: false })
}

/// Removes everything about an account. Its memberships have ended by now.
pub fn erase(tx: &mut Tx, a: &Account) -> Result<(), Fault> {
    tell(tx, a, &Mail::Changed { what: Change::Deleted })?;
    say(tx, &a.id, &AccountDeleted {})?;
    close(tx, &a.id)?;
    for e in &a.emails {
        if let Some(e) = tx.get::<Address>(e)? {
            tx.remove(&e)?;
        }
    }
    for l in tx.by::<Link>("account", &(&a.id,), None, usize::MAX)?.items {
        tx.remove(&l)?;
    }
    for b in tx.list::<Belongs>(&(&a.id,), None, usize::MAX)?.items {
        tx.remove(&b)?;
    }
    for w in tx.list::<Waiting>(&(&a.id,), None, usize::MAX)?.items {
        tx.remove(&w)?;
    }
    if let Some(p) = tx.get::<Profile>(&a.id)? {
        tx.remove(&p)?;
    }
    if let Some(m) = tx.get::<Member>(&a.id)? {
        tx.remove(&m)?;
    }
    tx.remove(a)
}
