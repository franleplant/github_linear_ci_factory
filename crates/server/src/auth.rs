//! Signing up, signing in and recovering, for the web app. These are the only actions that are not
//! operations, because they are how a person shows that it is them, which nobody can do for them
//! (MCP-3). What may follow what is decided in `access::account::ways`.
//!
//! Everything is `POST /auth/…` with JSON. Two cookies: `account` is the signed-in device, and
//! `flow` ties the steps of one attempt together.

use crate::front::{Front, random, secret};
use crate::http::{Door, Shared, fault, text, work};
use crate::now;
use access::account::model::{Account, Session};
use access::account::ways::{self, Browser, Got, Made, Recovery, Shown, Signed, Site, Starting};
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use identity::{base64url, from_base64url, password, totp};
use kernel::log::sha256_hex;
use kernel::op::{ACCOUNTS, RefusalCode};
use kernel::{Actor, Engine, Fault, Tx};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::Semaphore;

const ACCOUNT: &str = "account";
const FLOW: &str = "flow";

pub(crate) fn doors() -> Vec<Door> {
    vec![
        Door::new(
            "/auth/start",
            "Says whether anyone uses this Plumbline yet, and how it sends mail.",
            "Only decides which first screen a person sees. An agent has an organization and an access token before it connects.",
            || post(start),
        ),
        Door::new(
            "/auth/email",
            "Sends a code to an email address.",
            "Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request.",
            || post(email),
        ),
        Door::new(
            "/auth/email/check",
            "Takes the code from an email.",
            "Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request.",
            || post(email_check),
        ),
        Door::new(
            "/auth/email/add",
            "Adds a proven address to an account.",
            "Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request.",
            || post(email_add),
        ),
        Door::new(
            "/auth/passkey",
            "Asks a passkey to prove who is there.",
            "Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request.",
            || post(passkey_ask),
        ),
        Door::new(
            "/auth/passkey/add",
            "Adds a passkey.",
            "Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request.",
            || post(passkey_add),
        ),
        Door::new(
            "/auth/passkey/check",
            "Signs in with a passkey.",
            "Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request.",
            || post(passkey_check),
        ),
        Door::new(
            "/auth/password",
            "Takes a password.",
            "Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request.",
            || post(password_check),
        ),
        Door::new(
            "/auth/password/code",
            "Takes a code from an authenticator app.",
            "Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request.",
            || post(password_code),
        ),
        Door::new(
            "/auth/password/new",
            "Starts setting a password.",
            "Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request.",
            || post(password_new),
        ),
        Door::new(
            "/auth/password/set",
            "Sets a password.",
            "Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request.",
            || post(password_set),
        ),
        Door::new(
            "/auth/recover",
            "Gets an account back.",
            "Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request.",
            || post(recover),
        ),
        Door::new(
            "/auth/sign-out",
            "Signs a device out.",
            "account_sign_out ends any of a person's devices. An agent is not signed in between requests.",
            || post(sign_out),
        ),
    ]
}

/// One request: whose browser, and what goes back in cookies.
pub(crate) struct Visit {
    engine: Shared,
    site: Site,
    secure: bool,
    session: Option<String>,
    device: String,
    /// The secret of this attempt, and whether it is new.
    flow: (String, bool),
}
fn cookie<'a>(h: &'a HeaderMap, name: &str) -> Option<&'a str> {
    text(h, "cookie")?.split(';').find_map(|c| c.trim().strip_prefix(name)?.strip_prefix('='))
}
/// The secret of the signed-in device.
pub(crate) fn device_of(h: &HeaderMap) -> Option<&str> {
    cookie(h, ACCOUNT)
}
/// Looks as the system in the log of accounts.
pub(crate) fn look<T>(e: &Engine, f: impl Fn(&kernel::View) -> Result<T, Fault>) -> Result<T, Fault> {
    let read = |v: &kernel::View| v.as_system("the server's own work on signing in", |v| f(v));
    Ok(e.look(ACCOUNTS, Actor::nobody("system"), now(), read)?.0)
}
pub(crate) fn front<T>(e: &Engine, f: impl Fn(&Front) -> Result<T, Fault>) -> Result<T, Fault> {
    look(e, |v| f(v.service::<Front>()?))
}

impl Visit {
    pub(crate) fn new(engine: Shared, h: &HeaderMap) -> Result<Self, Fault> {
        let (site, secure) = front(&engine, |f| Ok((f.site.clone(), f.secure)))?;
        // Cookies already stay away from other sites. This also keeps other ports of the same host out.
        if text(h, "origin").is_some_and(|o| o != site.origin && o != "null") {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                format!("Sign in at {}. This is another address of the same Plumbline.", site.origin),
            ));
        }
        let flow = match cookie(h, FLOW).filter(|c| !c.is_empty()) {
            Some(f) => (f.to_owned(), false),
            None => (secret()?.0, true),
        };
        Ok(Visit {
            engine,
            site,
            secure,
            session: device_of(h).filter(|c| !c.is_empty()).map(|c| sha256_hex(c.as_bytes())),
            device: text(h, "user-agent").unwrap_or("Unknown browser").to_owned(),
            flow,
        })
    }
    pub(crate) fn flow(&self) -> String {
        sha256_hex(self.flow.0.as_bytes())
    }
    /// Makes a change in the log of accounts, as the system.
    pub(crate) fn change<T: Serialize + DeserializeOwned>(
        &self,
        name: &'static str,
        f: impl FnOnce(&mut Tx) -> Result<T, Fault> + Send + 'static,
    ) -> Result<T, Fault> {
        let r = self.engine.system(ACCOUNTS, name, now(), move |tx| Ok(serde_json::to_value(f(tx)?)?))?;
        Ok(serde_json::from_value(r.output)?)
    }
    pub(crate) fn engine(&self) -> &Engine {
        &self.engine
    }
    pub(crate) fn browser(&self) -> Result<(String, Browser), Fault> {
        let (cookie, fresh) = secret()?;
        Ok((cookie, Browser { session: self.session.clone(), fresh, device: self.device.clone() }))
    }
    fn put(&self, r: &mut Response, name: &str, value: &str, seconds: u32, same: &str) {
        let secure = if self.secure { "; Secure" } else { "" };
        let c = format!("{name}={value}; HttpOnly; SameSite={same}; Path=/; Max-Age={seconds}{secure}");
        if let Ok(v) = HeaderValue::from_str(&c) {
            r.headers_mut().append(header::SET_COOKIE, v);
        }
    }
    /// Remembers this attempt for the next step.
    pub(crate) fn going_on(&self, mut r: Response) -> Response {
        if self.flow.1 {
            // Coming back from an identity provider is a visit from another site.
            self.put(&mut r, FLOW, &self.flow.0, 60 * 60, "Lax");
        }
        r
    }
    pub(crate) fn signed_in(&self, mut r: Response, cookie: &str, s: &Signed) -> Response {
        if s.fresh {
            self.put(&mut r, ACCOUNT, cookie, 60 * 60 * 24 * 400, "Strict");
        }
        self.put(&mut r, FLOW, "", 0, "Lax");
        r
    }
}

/// Runs one step on a thread that may wait.
async fn step<I: Send + 'static>(
    e: Shared,
    h: HeaderMap,
    i: I,
    f: impl FnOnce(&Visit, I) -> Result<Response, Fault> + Send + 'static,
) -> Response {
    work(move || f(&Visit::new(e, &h)?, i)).await.unwrap_or_else(fault)
}
fn answer(v: Value) -> Response {
    Json(v).into_response()
}

/// Checking a password takes 19 MiB, so only a few are checked at once.
static CHECKING: Semaphore = Semaphore::const_new(8);

/// Whether nobody has begun to use this Plumbline yet. Says nothing about anyone.
pub fn is_new(e: &Engine) -> Result<bool, Fault> {
    Ok(e.realms()?.iter().all(|r| r == ACCOUNTS) && look(e, |v| v.list::<Account>(&(), None, 1))?.items.is_empty())
}
/// What the first screen has to know before anyone is signed in.
async fn start(State(e): State<Shared>) -> Response {
    let known = move || Ok(json!({ "new": is_new(&e)?, "prints_mail": front(&e, |f| Ok(f.prints_mail))? }));
    work(known).await.map_or_else(fault, answer)
}

#[derive(Deserialize)]
struct Email {
    email: String,
}
async fn email(State(e): State<Shared>, h: HeaderMap, Json(i): Json<Email>) -> Response {
    step(e, h, i, |v, i| {
        let code = loop {
            // Numbers above the last whole million would make some codes likelier.
            let n = u32::from_be_bytes(random()?);
            if n < 4_294_000_000 {
                break format!("{:06}", n % 1_000_000);
            }
        };
        let (flow, hash) = (v.flow(), code_hash(v, &code));
        v.change("account.send_code", move |tx| ways::send_code(tx, &flow, &i.email, &code, &hash))?;
        Ok(v.going_on(answer(json!({}))))
    })
    .await
}
/// Six digits are quickly tried, so what is kept of them depends on the cookie too.
fn code_hash(v: &Visit, code: &str) -> String {
    let digits: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    sha256_hex(format!("{}/{digits}", v.flow.0).as_bytes())
}
#[derive(Deserialize)]
struct Typed {
    code: String,
}
async fn email_check(State(e): State<Shared>, h: HeaderMap, Json(i): Json<Typed>) -> Response {
    step(e, h, i, |v, i| {
        let (flow, hash) = (v.flow(), code_hash(v, &i.code));
        match v.change("account.check_code", move |tx| ways::check_code(tx, &flow, &hash))? {
            Shown::Wrong => Err(Fault::invalid("That is not the code. Look at the newest email.")),
            Shown::New => Ok(answer(json!({ "account": false }))),
            Shown::Known => Ok(answer(json!({ "account": true }))),
        }
    })
    .await
}
async fn email_add(State(e): State<Shared>, h: HeaderMap) -> Response {
    step(e, h, (), |v, ()| {
        let (flow, (_, b)) = (v.flow(), v.browser()?);
        v.change("account.add_email", move |tx| ways::add_email(tx, &flow, &b))?;
        Ok(answer(json!({})))
    })
    .await
}

#[derive(Deserialize)]
struct Ask {
    /// To make a passkey, and not to use one.
    #[serde(default)]
    new: bool,
}
async fn passkey_ask(State(e): State<Shared>, h: HeaderMap, Json(i): Json<Ask>) -> Response {
    step(e, h, i, |v, i| {
        let c = base64url(&random::<32>()?);
        let (flow, challenge) = (v.flow(), c.clone());
        v.change("account.challenge", move |tx| ways::challenge(tx, &flow, &challenge))?;
        // Tells two accounts on one device apart. It says nothing about the person.
        let user = if i.new { base64url(&random::<32>()?) } else { String::new() };
        Ok(v.going_on(answer(json!({ "challenge": c, "site": v.site.host, "user": user }))))
    })
    .await
}

fn bytes(s: &str) -> Result<Vec<u8>, Fault> {
    from_base64url(s).map_err(|_| Fault::invalid("This is not what a browser sends."))
}
/// A code of 100 bits that a person can write down, and what is kept of it.
fn recovery_code() -> Result<(String, String), Fault> {
    let all = totp::base32(&random::<13>()?);
    let code: Vec<&str> = [0, 5, 10, 15].iter().filter_map(|i| all.get(*i..i + 5)).collect();
    let code = code.join("-");
    let hash = recovery_hash(&code);
    Ok((code, hash))
}
fn recovery_hash(typed: &str) -> String {
    let plain: String = typed.chars().filter(char::is_ascii_alphanumeric).collect();
    sha256_hex(plain.to_uppercase().as_bytes())
}
fn finish(v: &Visit, cookie: &str, s: &Signed, code: &str) -> Response {
    let r = answer(if s.recovery { json!({ "recovery_code": code }) } else { json!({}) });
    v.signed_in(r, cookie, s)
}

#[derive(Deserialize)]
struct Made_ {
    /// Of the person, if they are new.
    #[serde(default)]
    name: String,
    #[serde(default)]
    passkey: String,
    client: String,
    attestation: String,
}
async fn passkey_add(State(e): State<Shared>, h: HeaderMap, Json(i): Json<Made_>) -> Response {
    step(e, h, i, |v, i| {
        let (flow, site, (cookie, b)) = (v.flow(), v.site.clone(), v.browser()?);
        let (code, recovery) = recovery_code()?;
        let new = Starting { name: i.name, recovery };
        let made = Made { name: i.passkey, client: bytes(&i.client)?, attestation: bytes(&i.attestation)? };
        let s = v.change("account.add_passkey", move |tx| ways::add_passkey(tx, &flow, &site, &b, &new, &made))?;
        Ok(finish(v, &cookie, &s, &code))
    })
    .await
}
#[derive(Deserialize)]
struct Got_ {
    id: String,
    client: String,
    authenticator: String,
    signature: String,
}
async fn passkey_check(State(e): State<Shared>, h: HeaderMap, Json(i): Json<Got_>) -> Response {
    step(e, h, i, |v, i| {
        let (flow, site, (cookie, b)) = (v.flow(), v.site.clone(), v.browser()?);
        let got = Got {
            id: i.id,
            client: bytes(&i.client)?,
            authenticator: bytes(&i.authenticator)?,
            signature: bytes(&i.signature)?,
        };
        let s = v.change("account.sign_in", move |tx| ways::passkey(tx, &flow, &site, &b, &got))?;
        Ok(finish(v, &cookie, &s, ""))
    })
    .await
}

#[derive(Deserialize)]
struct WithPassword {
    email: String,
    password: String,
}
async fn password_check(State(e): State<Shared>, h: HeaderMap, Json(i): Json<WithPassword>) -> Response {
    let _turn = CHECKING.acquire().await;
    step(e, h, i, |v, i| {
        let (flow, email) = (v.flow(), i.email.clone());
        let argon = v.change("account.try_password", move |tx| ways::try_password(tx, &email))?;
        let right = password::is_right(&i.password, argon.as_deref().unwrap_or(password::NOBODY));
        let Some(argon) = argon.filter(|_| right) else {
            return Err(Fault::refuse(
                RefusalCode::SignIn,
                "The address or the password is not right. Try again, or sign in another way.",
            ));
        };
        v.change("account.password_right", move |tx| ways::password_right(tx, &flow, &i.email, &argon))?;
        Ok(v.going_on(answer(json!({}))))
    })
    .await
}
fn wrong_code() -> Fault {
    Fault::invalid("That is not the code in your app now. Try the next one.")
}
async fn password_code(State(e): State<Shared>, h: HeaderMap, Json(i): Json<Typed>) -> Response {
    step(e, h, i, |v, i| {
        let (flow, (cookie, b)) = (v.flow(), v.browser()?);
        let f = flow.clone();
        let (sealed, last) = v.change("account.try_app", move |tx| ways::try_app(tx, &f))?;
        let app = front(&v.engine, |f| f.open("app", &sealed))?;
        let step = totp::check(&app, &i.code, now(), Some(last)).ok_or_else(wrong_code)?;
        let s = v.change("account.sign_in", move |tx| ways::app_right(tx, &flow, &b, step))?;
        Ok(finish(v, &cookie, &s, ""))
    })
    .await
}
async fn password_new(State(e): State<Shared>, h: HeaderMap) -> Response {
    step(e, h, (), |v, ()| {
        let app = random::<20>()?;
        let (sealed, flow, (_, b)) = (front(&v.engine, |f| f.seal("app", &app))?, v.flow(), v.browser()?);
        v.change("account.show_app", move |tx| ways::show_app(tx, &flow, &b, &sealed))?;
        let secret = totp::base32(&app);
        let address = format!("otpauth://totp/Plumbline?secret={secret}&issuer=Plumbline");
        Ok(v.going_on(answer(json!({ "secret": secret, "address": address }))))
    })
    .await
}
#[derive(Deserialize)]
struct NewPassword {
    #[serde(default)]
    name: String,
    password: String,
    code: String,
}
async fn password_set(State(e): State<Shared>, h: HeaderMap, Json(i): Json<NewPassword>) -> Response {
    let _turn = CHECKING.acquire().await;
    step(e, h, i, |v, i| {
        let (flow, (cookie, b)) = (v.flow(), v.browser()?);
        let f = flow.clone();
        let (sealed, email) = v.change("account.shown_app", move |tx| ways::shown_app(tx, &f))?;
        if !password::is_good(&i.password, &email) {
            let least = password::SHORTEST;
            return Err(Fault::invalid(format!(
                "Choose a password of at least {least} different enough characters, without your address in it."
            )));
        }
        let app = front(&v.engine, |f| f.open("app", &sealed))?;
        let step = totp::check(&app, &i.code, now(), None).ok_or_else(wrong_code)?;
        let argon = password::hash(&i.password, &random()?).map_err(|e| Fault::Broken(e.0.into()))?;
        let (code, recovery) = recovery_code()?;
        let new = Starting { name: i.name, recovery };
        let s = v.change("account.set_password", move |tx| ways::set_password(tx, &flow, &b, &new, &argon, step))?;
        Ok(finish(v, &cookie, &s, &code))
    })
    .await
}

#[derive(Deserialize)]
struct Recover {
    #[serde(default)]
    code: Option<String>,
}
async fn recover(State(e): State<Shared>, h: HeaderMap, Json(i): Json<Recover>) -> Response {
    step(e, h, i, |v, i| {
        let (flow, code) = (v.flow(), i.code.map(|c| recovery_hash(&c)));
        match v.change("account.recover", move |tx| ways::recover(tx, &flow, code.as_deref()))? {
            Recovery::Ready => Ok(answer(json!({ "ready": true }))),
            Recovery::Wait(at) => Ok(answer(json!({ "ready": false, "at": at }))),
            Recovery::WrongCode => Err(Fault::invalid(
                "That is not your recovery code. Look for the newest one, because a new code replaces the one before.",
            )),
        }
    })
    .await
}

async fn sign_out(State(e): State<Shared>, h: HeaderMap) -> Response {
    step(e, h, (), |v, ()| {
        if let Some(s) = v.session.clone() {
            v.change("account.sign_out", move |tx| ways::sign_out(tx, &s))?;
        }
        let mut r = StatusCode::NO_CONTENT.into_response();
        v.put(&mut r, ACCOUNT, "", 0, "Strict");
        Ok(r)
    })
    .await
}

/// The signed-in device behind a cookie. Notes that it was used, now and then.
pub(crate) fn session(e: &Engine, cookie: &str) -> Result<Option<Session>, Fault> {
    /// Close enough to be useful, and not a commit for every request.
    const OFTEN: u64 = 5 * 60 * 1000;
    let hash = sha256_hex(cookie.as_bytes());
    let found = look(e, |v| v.get::<Session>(&hash))?.filter(|s| s.is_live(now()));
    if found.as_ref().is_some_and(|s| s.last_used + OFTEN <= now()) {
        let _ = e.system(ACCOUNTS, "account.used", now(), move |tx| {
            ways::used(tx, &hash)?;
            Ok(Value::Null)
        });
    }
    Ok(found)
}
