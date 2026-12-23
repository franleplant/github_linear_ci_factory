//! Who is asking: someone signed in on a device, or a program with an access token.

use crate::auth::{device_of, front, look, session};
use crate::http::{COOKIE, Shared, text, work};
use crate::now;
use access::account::model::{Account, Session};
use access::sso;
use axum::http::HeaderMap;
use kernel::op::{ACCOUNTS, RefusalCode};
use kernel::{Actor, Engine, Fault, Member};
use serde_json::json;

enum Shown {
    Nothing,
    /// An access token, and how it came.
    Token(String, &'static str),
    /// The cookie of a signed-in device.
    Device(String),
}
fn shown(org: &str, h: &HeaderMap, bearer_route: &'static str) -> Shown {
    if let Some(b) = text(h, "authorization").and_then(|v| v.strip_prefix("Bearer ")) {
        return Shown::Token(b.into(), bearer_route);
    }
    let token = text(h, "cookie")
        .into_iter()
        .flat_map(|c| c.split(';'))
        .find_map(|c| c.trim().strip_prefix(COOKIE)?.strip_prefix('=')?.split_once('.'))
        .filter(|(o, _)| *o == org);
    match (token, device_of(h).filter(|d| !d.is_empty())) {
        (Some((_, t)), _) => Shown::Token(t.into(), "web"),
        (None, Some(d)) => Shown::Device(d.into()),
        (None, None) => Shown::Nothing,
    }
}

/// Who asks to see something in an organization.
pub(crate) async fn who(e: &Shared, org: &str, h: &HeaderMap, bearer_route: &'static str) -> Result<Actor, Fault> {
    let (e, org, shown) = (e.clone(), org.to_owned(), shown(org, h, bearer_route));
    work(move || in_organization(&e, &org, shown, bearer_route, false)).await
}
/// Who asks for an operation, and in which log it runs.
pub(crate) async fn who_runs(
    e: &Shared,
    org: &str,
    h: &HeaderMap,
    op: &str,
    route: &'static str,
) -> Result<(String, Actor), Fault> {
    let (e, org, shown, op) = (e.clone(), org.to_owned(), shown(org, h, route), op.to_owned());
    work(move || {
        let info = e.registry().ops.get(op.as_str());
        if let (true, Shown::Device(d)) = (info.is_some_and(|o| o.personal), &shown) {
            let s = session(&e, d)?.ok_or_else(signed_out)?;
            return Ok((ACCOUNTS.into(), of_account(&e, &s)?));
        }
        let acts = info.is_some_and(|o| !o.is_query());
        let actor = in_organization(&e, &org, shown, route, acts)?;
        place(&e, &org, actor, &op, e.now())
    })
    .await
}
/// Where an operation runs for a member: in their organization, or for what concerns their own
/// account, in the log of accounts, with every limit they have.
pub fn place(e: &Engine, org: &str, actor: Actor, op: &str, now: u64) -> Result<(String, Actor), Fault> {
    if !e.registry().ops.get(op).is_some_and(|o| o.personal) {
        return Ok((org.into(), actor));
    }
    let id = actor.member.clone();
    let look = |v: &kernel::View| v.as_system("their own account", |v| v.get::<Member>(&id));
    match e.look(org, Actor::nobody("system"), now, look)?.0.and_then(|m| m.account) {
        // Not in person: a program shows this token, and a person would have a device.
        Some(account) => Ok((ACCOUNTS.into(), Actor { member: account, in_person: false, ..actor })),
        None if actor.member.is_empty() => Err(Fault::refuse(RefusalCode::SignIn, "Sign in to do this.")),
        None => Err(Fault::conflict("This member has no account of their own, because nobody signs in as them.")),
    }
}

fn signed_out() -> Fault {
    Fault::refuse(RefusalCode::SignIn, "You are signed out. Sign in again.")
}
fn of_account(e: &Engine, s: &Session) -> Result<Actor, Fault> {
    let a = look(e, |v| v.get::<Account>(&s.account))?.ok_or_else(signed_out)?;
    if s.only.is_some() && s.only != a.made_by {
        return Err(Fault::refuse(
            RefusalCode::Forbidden,
            "You are signed in through an organization, which opens nothing else. Sign in with your own passkey or \
             password to see your account.",
        ));
    }
    let in_person = s.is_confirmed(now());
    Ok(Actor { in_person, device: Some(s.id()), ..Actor::member(&s.account, "web") })
}

fn in_organization(e: &Shared, org: &str, shown: Shown, route: &'static str, acts: bool) -> Result<Actor, Fault> {
    if org == ACCOUNTS {
        return Err(Fault::not_found("such organization"));
    }
    let cookie = match shown {
        Shown::Nothing => return Ok(Actor::nobody(route)),
        Shown::Token(t, route) => return e.sign_in(org, &t, route, e.now()),
        Shown::Device(d) => d,
    };
    // Being signed out is no reason to refuse what everyone can see.
    let Some(s) = session(e, &cookie)? else { return Ok(Actor::nobody("web")) };
    let entry = |v: &kernel::View| v.as_system("how they stand here", |v| sso::entry(v, &s.account));
    let entry = e.look(org, Actor::nobody("system"), now(), entry)?.0;
    let through = |message: String| {
        let site = front(e, |f| Ok(f.site.origin.clone()));
        let at = site.map(|o| format!("{o}/auth/sso/{org}")).unwrap_or_default();
        Err(Fault::refuse(RefusalCode::SignIn, message).with(json!({ "single_sign_on": at })))
    };
    if s.only.as_ref().is_some_and(|o| o != org) && entry.member.is_some() {
        return Err(Fault::refuse(
            RefusalCode::SignIn,
            "You are signed in through another organization, which opens nothing else. Sign in with your own passkey or password.",
        ));
    }
    /// How long an organization that requires its provider takes its word.
    const VOUCHED: u64 = 7 * 24 * 60 * 60 * 1000;
    if entry.provider_only && s.vouched.get(org).is_none_or(|at| at + VOUCHED <= now()) {
        return through("This organization asks you to sign in through its identity provider.".into());
    }
    let member = match entry.member {
        Some(m) => m.id,
        // Someone from outside takes part under their name in what is public.
        None if acts && entry.has_public => {
            let name = look(e, |v| v.get::<Member>(&s.account))?.map(|m| m.name).unwrap_or_default();
            let account = s.account.clone();
            let take = move |tx: &mut kernel::Tx| Ok(sso::take_part(tx, &account, &name)?.id.into());
            e.system(org, "member.takes_part", now(), take)?.output.as_str().unwrap_or_default().into()
        }
        None => return Ok(Actor::nobody("web")),
    };
    Ok(Actor { in_person: s.is_confirmed(now()), device: Some(s.id()), ..Actor::member(&member, "web") })
}
