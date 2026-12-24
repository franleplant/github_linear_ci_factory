//! Signing in through an organization's identity provider.
//!
//! - `GET /auth/sso/{org}?then=/path`: sends the browser to the provider. With `confirm`, the
//!   provider is asked to check again who it is.
//! - `/auth/sso/back`: where providers send the browser, with either protocol.
//! - `GET /auth/sso/{org}/metadata`: what a SAML provider wants to know about Plumbline.
//! - `POST /auth/sso/{org}/secret`: keeps the secret an owner got from the provider.

use crate::auth::{Visit, front, look};
use crate::front::{Front, random};
use crate::http::{Door, Shared, fault, work};
use crate::who::who;
use crate::{now, outside};
use access::account::model::{Account, Asked};
use access::account::ways::{self, Vouched};
use access::sso::{Provider, SingleSignOn, let_in, set_secret, settings};
use axum::Json;
use axum::extract::{Form, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use identity::saml::encode_uri;
use identity::{base64url, oidc, saml, sha256};
use kernel::{Actor, Engine, Fault, Tx};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(crate) fn doors() -> Vec<Door> {
    vec![
        Door::new(
            "/auth/sso/back",
            "Signs a person in through their organization's identity provider.",
            "Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request.",
            || get(back_get).post(back_post),
        ),
        Door::new(
            "/auth/sso/finish",
            "Signs a person in through their organization's identity provider.",
            "Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request.",
            || post(finish),
        ),
        Door::new(
            "/auth/sso/{org}",
            "Signs a person in through their organization's identity provider.",
            "Left to the person: these are their own credentials (MCP-3). An agent sends its access token with each request.",
            || get(begin),
        ),
        Door::new(
            "/auth/sso/{org}/metadata",
            "What an identity provider needs to know about Plumbline.",
            "The same address, which anyone can read.",
            || get(metadata),
        ),
        Door::new(
            "/auth/sso/{org}/secret",
            "Keeps the secret that an identity provider gave for Plumbline.",
            "Left to an administrator: it is a secret of the organization that must not pass through an agent.",
            || post(keep_secret),
        ),
    ]
}

fn settings_of(e: &Engine, org: &str) -> Result<SingleSignOn, Fault> {
    let read = |v: &kernel::View| v.as_system("to sign someone in", settings);
    Ok(e.look(org, Actor::nobody("system"), now(), read)?.0)
}
fn back(origin: &str) -> String {
    format!("{origin}/auth/sso/back")
}
/// What Plumbline is called at a SAML provider. Each organization is its own, so that what is said
/// for one cannot be used at another.
fn entity(origin: &str, org: &str) -> String {
    format!("{origin}/{org}")
}
/// Whether this Plumbline runs on someone's own machine.
fn is_local(origin: &str) -> bool {
    origin.starts_with("http://")
}

/// Where an OpenID Connect provider does what.
struct Places {
    authorize: String,
    token: String,
    keys: String,
    posts_secret: bool,
}
fn places(issuer: &str, local: bool) -> Result<Places, Fault> {
    let d = outside::get(&format!("{}/.well-known/openid-configuration", issuer.trim_end_matches('/')), local)?;
    if d["issuer"] != issuer {
        return Err(Fault::conflict(format!(
            "The provider calls itself {}, and not {issuer}. An owner has to correct this in the settings.",
            d["issuer"]
        )));
    }
    let place = |name: &str| {
        let p = d[name].as_str().filter(|p| p.starts_with("https://") || local);
        p.map(str::to_owned).ok_or_else(|| Fault::conflict(format!("The provider does not say where its {name} is.")))
    };
    let methods = d["token_endpoint_auth_methods_supported"].as_array();
    Ok(Places {
        authorize: place("authorization_endpoint")?,
        token: place("token_endpoint")?,
        keys: place("jwks_uri")?,
        posts_secret: methods.is_some_and(|m| m.iter().any(|m| m == "client_secret_post")),
    })
}

#[derive(Deserialize)]
struct Begin {
    #[serde(default)]
    then: Option<String>,
    #[serde(default)]
    confirm: Option<String>,
}
async fn begin(State(e): State<Shared>, Path(org): Path<String>, Query(q): Query<Begin>, h: HeaderMap) -> Response {
    let run = move || {
        let v = Visit::new(e, &h)?;
        let origin = front(v.engine(), |f| Ok(f.site.origin.clone()))?;
        let provider = settings_of(v.engine(), &org)?
            .provider
            .ok_or_else(|| Fault::conflict("This organization has not set up single sign-on. Sign in another way."))?;
        // Only somewhere in the web app.
        let then = q.then.filter(|t| t.starts_with('/') && !t.starts_with("//") && !t.contains(['\\', '\r', '\n']));
        let then = then.unwrap_or_else(|| format!("/{org}/"));
        let (nonce, verifier) = (format!("_{}", base64url(&random::<24>()?)), base64url(&random::<32>()?));
        let confirm = q.confirm.is_some();
        let to = match &provider {
            Provider::Oidc { issuer, client } => {
                let p = places(issuer, is_local(&origin))?;
                let challenge = base64url(&sha256(verifier.as_bytes()));
                let back = back(&origin);
                let mut asked = vec![
                    ("response_type", "code"),
                    ("client_id", client),
                    ("redirect_uri", &back),
                    ("scope", "openid email profile"),
                    ("state", &nonce),
                    ("nonce", &nonce),
                    ("code_challenge", &challenge),
                    ("code_challenge_method", "S256"),
                ];
                if confirm {
                    asked.extend([("prompt", "login"), ("max_age", "0")]);
                }
                let asked: Vec<String> = asked.iter().map(|(k, v)| format!("{k}={}", encode_uri(v))).collect();
                let separator = if p.authorize.contains('?') { '&' } else { '?' };
                format!("{}{separator}{}", p.authorize, asked.join("&"))
            }
            Provider::Saml { address, .. } => {
                saml::request(address, &nonce, now(), &entity(&origin, &org), &back(&origin), &nonce, confirm)
            }
        };
        let (flow, asked) = (v.flow(), Asked { org, nonce, verifier, then });
        v.change("account.ask_provider", move |tx| ways::ask_provider(tx, &flow, asked))?;
        Ok(v.going_on(go(&to)))
    };
    work(run).await.unwrap_or_else(|f| page(&f))
}
fn go(to: &str) -> Response {
    match HeaderValue::from_str(to) {
        Ok(to) => (StatusCode::SEE_OTHER, [(header::LOCATION, to)]).into_response(),
        Err(_) => fault(Fault::conflict(
            "The provider's address cannot be used. An owner can correct it in the settings for single sign-on.",
        )),
    }
}
fn escaped(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}
/// A refusal for someone whose browser is between two sites, where the web app is not running.
fn page(f: &Fault) -> Response {
    let (status, message) = match f {
        Fault::Refused(r) => (StatusCode::FORBIDDEN, r.message.clone()),
        other => {
            eprintln!("single sign-on: {other:?}");
            (StatusCode::SERVICE_UNAVAILABLE, "Plumbline cannot do this now. Try again in a moment.".into())
        }
    };
    let html = format!(
        "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content='width=device-width'>\
         <title>Not signed in</title><body style='font:16px/1.5 system-ui;max-width:34rem;margin:15vh auto;padding:0 1rem'>\
         <h1 style='font-size:1.25rem'>Not signed in</h1><p>{}</p><p><a href='/'>Back to signing in</a></p>",
        escaped(&message)
    );
    (status, Html(html)).into_response()
}

/// The provider's site sent the browser here, so our cookies may have stayed behind. This page
/// sends the same on from our own site, and then they come along.
fn pass_on(fields: &BTreeMap<String, String>) -> Response {
    let wanted = ["code", "state", "error", "error_description", "SAMLResponse", "RelayState"];
    let inputs: String = fields
        .iter()
        .filter(|(k, _)| wanted.contains(&k.as_str()))
        .map(|(k, v)| format!("<input type=hidden name=\"{k}\" value=\"{}\">", escaped(v)))
        .collect();
    const GO: &str = "document.forms[0].submit()";
    // This one script and no other, whatever the fields say.
    let may = format!(
        "default-src 'none'; script-src 'sha256-{}'; form-action 'self'; frame-ancestors 'none'; base-uri 'none'",
        identity::base64(&sha256(GO.as_bytes()))
    );
    let html = format!(
        "<!doctype html><html lang=en><meta charset=utf-8><title>Signing in</title><form method=post action=/auth/sso/finish>\
         {inputs}<noscript><button>Go on</button></noscript></form><script>{GO}</script>"
    );
    let headers = [
        (header::CACHE_CONTROL, "no-store"),
        (header::REFERRER_POLICY, "same-origin"),
        (header::CONTENT_SECURITY_POLICY, may.as_str()),
    ];
    (headers, Html(html)).into_response()
}
async fn back_get(Query(q): Query<BTreeMap<String, String>>) -> Response {
    pass_on(&q)
}
async fn back_post(Form(f): Form<BTreeMap<String, String>>) -> Response {
    pass_on(&f)
}

async fn finish(State(e): State<Shared>, h: HeaderMap, Form(f): Form<BTreeMap<String, String>>) -> Response {
    work(move || finished(&Visit::new(e, &h)?, &f)).await.unwrap_or_else(|f| page(&f))
}
/// Whom the provider vouched for, and the address it gave.
type Known = (Vouched, Option<String>);

fn finished(v: &Visit, f: &BTreeMap<String, String>) -> Result<Response, Fault> {
    let given = |name: &str| f.get(name).map(String::as_str).unwrap_or_default();
    let flow = v.flow();
    let asked = look(v.engine(), |v| ways::asked_provider(v, &flow))?;
    if !identity::same(
        asked.nonce.as_bytes(),
        given(if f.contains_key("SAMLResponse") { "RelayState" } else { "state" }).as_bytes(),
    ) {
        return Err(Fault::conflict("This does not belong to the sign-in you started. Start again."));
    }
    if f.contains_key("error") {
        let why = Some(given("error_description")).filter(|d| !d.is_empty()).unwrap_or_else(|| given("error"));
        return Err(Fault::conflict(format!("Your identity provider said: {why}")));
    }
    let origin = front(v.engine(), |f| Ok(f.site.origin.clone()))?;
    let s = settings_of(v.engine(), &asked.org)?;
    let (person, email) = match &s.provider {
        Some(Provider::Oidc { issuer, client }) => {
            oidc(v.engine(), &origin, &asked, &s, issuer, client, given("code"))?
        }
        Some(Provider::Saml { issuer, certificates, .. }) => {
            let keys: Vec<_> = certificates.iter().filter_map(|c| saml::certificate(c).ok()).collect();
            let e = saml::Expected {
                issuer,
                audience: &entity(&origin, &asked.org),
                address: &back(&origin),
                request: &asked.nonce,
                now: now(),
            };
            let p = saml::check(given("SAMLResponse"), &keys, &e).map_err(rejected)?;
            let name = p.name.or_else(|| p.email.clone()).unwrap_or_else(|| p.subject.clone());
            (Vouched { subject: p.subject, name, at: p.at, answer: Some(p.assertion) }, p.email)
        }
        None => return Err(Fault::conflict("This organization no longer uses single sign-on. Sign in another way.")),
    };
    let (cookie, b) = v.browser()?;
    let (subject, name) = (person.subject.clone(), person.name.clone());
    let signed = v.change("account.sign_in", move |tx| ways::provider(tx, &flow, &b, &person))?;
    let account = signed.account.clone();
    let enter = move |tx: &mut Tx| Ok(let_in(tx, &account, &name, &subject, email.as_deref())?.id.into());
    if let Err(refused) = v.engine().system(&asked.org, "member.lets_in", now(), enter) {
        if signed.created {
            // Nobody asked for an account that opens nothing.
            let id = signed.account.clone();
            v.change("account.not_let_in", move |tx| match tx.get::<Account>(&id)? {
                Some(a) => ways::erase(tx, &a),
                None => Ok(()),
            })?;
        }
        return Err(refused);
    }
    Ok(v.signed_in(go(&asked.then), &cookie, &signed))
}
fn rejected(e: identity::Rejected) -> Fault {
    Fault::conflict(format!("What your identity provider sent was not accepted: {}.", e.0))
}
fn oidc(
    e: &Engine,
    origin: &str,
    asked: &Asked,
    s: &SingleSignOn,
    issuer: &str,
    client: &str,
    code: &str,
) -> Result<Known, Fault> {
    let p = places(issuer, is_local(origin))?;
    let secret = match &s.secret {
        Some(sealed) => {
            let open = |f: &Front| f.open(&format!("sso/{}", asked.org), sealed);
            Some(String::from_utf8(front(e, open)?).map_err(|_| Fault::Broken("a secret that is not text".into()))?)
        }
        None => None,
    };
    let back = back(origin);
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", &back),
        ("client_id", client),
        ("code_verifier", &asked.verifier),
    ];
    let mut basic = None;
    match &secret {
        Some(s) if p.posts_secret => form.push(("client_secret", s)),
        Some(s) => basic = Some((client, s.as_str())),
        None => {}
    }
    let answer = outside::post_form(&p.token, &form, basic, is_local(origin))?;
    let keys = outside::get(&p.keys, is_local(origin))?;
    let token = answer["id_token"].as_str().unwrap_or_default();
    let who = oidc::check(token, &keys, &oidc::Expected { issuer, client, nonce: &asked.nonce, now: now() });
    let who = who.map_err(rejected)?;
    let name = who.name.or_else(|| who.email.clone()).unwrap_or_else(|| who.subject.clone());
    Ok((Vouched { subject: who.subject, name, at: who.at, answer: None }, who.email))
}

async fn metadata(State(e): State<Shared>, Path(org): Path<String>) -> Response {
    let run = move || front(&e, |f| Ok(f.site.origin.clone()));
    match work(run).await {
        Ok(origin) => {
            let (id, back) = (escaped(&entity(&origin, &org)), escaped(&back(&origin)));
            let xml = format!(
                "<?xml version=\"1.0\"?>\n<EntityDescriptor xmlns=\"urn:oasis:names:tc:SAML:2.0:metadata\" entityID=\"{id}\">\
                 <SPSSODescriptor AuthnRequestsSigned=\"false\" WantAssertionsSigned=\"true\" \
                 protocolSupportEnumeration=\"urn:oasis:names:tc:SAML:2.0:protocol\"><AssertionConsumerService index=\"0\" \
                 isDefault=\"true\" Binding=\"urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST\" Location=\"{back}\"/>\
                 </SPSSODescriptor></EntityDescriptor>\n"
            );
            ([(header::CONTENT_TYPE, "application/samlmetadata+xml")], xml).into_response()
        }
        Err(f) => fault(f),
    }
}

#[derive(Deserialize)]
struct Secret {
    /// Forgotten, if left out.
    #[serde(default)]
    secret: Option<String>,
}
async fn keep_secret(
    State(e): State<Shared>,
    Path(org): Path<String>,
    h: HeaderMap,
    Json(i): Json<Secret>,
) -> Response {
    let actor = match who(&e, &org, &h, "api").await {
        Ok(a) => a,
        Err(f) => return fault(f),
    };
    let run = move || {
        let seal = |s: &String| front(&e, |f| f.seal(&format!("sso/{org}"), s.trim().as_bytes()));
        let sealed = i.secret.as_ref().filter(|s| !s.trim().is_empty()).map(seal).transpose()?;
        e.act(&org, "access.set_sign_on_secret", actor, now(), move |tx| {
            set_secret(tx, sealed)?;
            Ok(Value::Null)
        })
    };
    match work(run).await {
        Ok(_) => Json(json!({})).into_response(),
        Err(f) => fault(f),
    }
}
