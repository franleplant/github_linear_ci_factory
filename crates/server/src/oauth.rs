//! How a program gets to act for someone (MCP-6): OAuth 2.1 as MCP uses it. `crates/connect` decides,
//! and this speaks the protocol. Each organization is an authorization server of its own.
//!
//! A program finds its way from `/mcp/{org}`: the refusal there names the description of the
//! resource, which names the authorization server, whose description names the addresses below.
//! The person decides on a page of the web app, with the operations of `programs`.

use crate::http::{Shared, text, work};
use axum::Json;
use axum::extract::{Form, Path, RawQuery, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodRouter, get, post};
use connect::{Answered, New, WORKS, described};
use kernel::Fault;
use kernel::log::sha256_hex;
use serde::Deserialize;
use serde_json::{Value, json};

/// Programs ask for these. Each has the ones before it in it.
const SCOPES: [&str; 3] = ["read", "write", "manage"];

pub fn issuer(address: &str, org: &str) -> String {
    format!("{address}/oauth/{org}")
}
/// What a refusal says about how to connect (RFC 9728).
pub fn challenge(address: &str, org: &str, was_wrong: bool) -> String {
    let error = if was_wrong { r#"error="invalid_token", "# } else { "" };
    format!(
        r#"Bearer {error}resource_metadata="{address}/.well-known/oauth-protected-resource/mcp/{org}", scope="read write""#
    )
}

/// These can be read by programs in a browser, from anywhere. There is nothing private in them.
fn open(body: Value) -> Response {
    ([(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")], Json(body)).into_response()
}
pub fn resource() -> MethodRouter<Shared> {
    get(|State(s): State<Shared>, Path(org): Path<String>, h: HeaderMap| async move {
        let at = s.address(&h);
        open(json!({
            "resource": format!("{at}/mcp/{org}"),
            "authorization_servers": [issuer(&at, &org)],
            "scopes_supported": ["read", "write"],
            "bearer_methods_supported": ["header"],
            "resource_name": "Plumbline",
            "resource_documentation": format!("{at}/{org}/help/guide/connect"),
        }))
    })
}
pub fn server() -> MethodRouter<Shared> {
    get(|State(s): State<Shared>, Path(org): Path<String>, h: HeaderMap| async move {
        let me = issuer(&s.address(&h), &org);
        open(json!({
            "issuer": me,
            "authorization_endpoint": format!("{me}/authorize"),
            "token_endpoint": format!("{me}/token"),
            "registration_endpoint": format!("{me}/register"),
            "revocation_endpoint": format!("{me}/revoke"),
            "scopes_supported": SCOPES,
            "response_types_supported": ["code"],
            "response_modes_supported": ["query"],
            "grant_types_supported": ["authorization_code", "refresh_token"],
            "token_endpoint_auth_methods_supported": ["none"],
            "revocation_endpoint_auth_methods_supported": ["none"],
            "code_challenge_methods_supported": ["S256"],
            "client_id_metadata_document_supported": true,
            "authorization_response_iss_parameter_supported": true,
        }))
    })
}

/// Sends the person on to the page where they decide, which reads the same values.
pub fn authorize() -> MethodRouter<Shared> {
    get(|State(s): State<Shared>, Path(org): Path<String>, RawQuery(q): RawQuery, h: HeaderMap| async move {
        let to = format!("{}/{org}/programs/new?{}", s.address(&h), q.unwrap_or_default());
        (StatusCode::SEE_OTHER, [(header::LOCATION, to), (header::CACHE_CONTROL, "no-store".into())]).into_response()
    })
}

fn wrong(error: &str, about: &str) -> Response {
    let body = Json(json!({ "error": error, "error_description": about }));
    (StatusCode::BAD_REQUEST, [(header::CACHE_CONTROL, "no-store"), (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")], body)
        .into_response()
}
fn refused(f: Fault) -> Response {
    match f {
        Fault::Refused(r) => wrong("invalid_request", &r.message),
        other => crate::http::fault(other),
    }
}
/// Runs `f` in an organization that exists. Whoever asks has not signed in, and must not be able to
/// make one by naming it.
fn within(
    s: &Shared,
    org: &str,
    name: &'static str,
    f: impl FnOnce(&mut kernel::Tx) -> Result<Value, Fault> + Send + 'static,
) -> Result<Value, Fault> {
    if org == kernel::op::ACCOUNTS {
        return Err(Fault::not_found("such organization"));
    }
    let there =
        s.look(org, kernel::Actor::nobody("system"), s.now(), |v| v.as_system("only whether", |v| v.position()))?;
    if there.0 == 0 {
        return Err(Fault::not_found("such organization"));
    }
    Ok(s.system(org, name, s.now(), f)?.output)
}
/// A new secret. Only its hash is ever kept.
fn secret(kind: &str) -> Result<String, Fault> {
    let mut random = [0; 32];
    getrandom::fill(&mut random).map_err(|e| Fault::Broken(e.to_string()))?;
    Ok(random.iter().fold(kind.to_owned(), |s, b| format!("{s}{b:02x}")))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Ask {
    grant_type: String,
    code: String,
    redirect_uri: Option<String>,
    client_id: String,
    code_verifier: String,
    refresh_token: String,
    resource: Option<String>,
}
pub fn token() -> MethodRouter<Shared> {
    post(give).options(from_anywhere)
}
async fn give(State(s): State<Shared>, Path(org): Path<String>, h: HeaderMap, Form(i): Form<Ask>) -> Response {
    let at = s.address(&h);
    // A token from here is for here, whatever it was asked for (RFC 8707).
    let here = format!("{at}/mcp/{org}");
    let fits = |r: &str| r.split('?').next() == Some(here.as_str()) || r.trim_end_matches('/') == at;
    if i.resource.as_deref().is_some_and(|r| !fits(r)) {
        return wrong("invalid_target", "This server gives access to itself only.");
    }
    let done = work(move || {
        let (access, refresh) = (secret("pla_")?, secret("plr_")?);
        let new = New { access: sha256_hex(access.as_bytes()), refresh: sha256_hex(refresh.as_bytes()) };
        let answer = match i.grant_type.as_str() {
            "authorization_code" => within(&s, &org, "programs.collect", move |tx| {
                let code = sha256_hex(i.code.as_bytes());
                let r = connect::collect(tx, &code, &i.client_id, i.redirect_uri.as_deref(), &i.code_verifier, new)?;
                Ok(serde_json::to_value(r)?)
            }),
            "refresh_token" => within(&s, &org, "programs.renew", move |tx| {
                let shown = sha256_hex(i.refresh_token.as_bytes());
                Ok(serde_json::to_value(connect::renew(tx, &shown, &i.client_id, new)?)?)
            }),
            _ => return Ok(None),
        };
        Ok(Some((serde_json::from_value::<Answered>(answer?)?, access, refresh)))
    });
    match done.await {
        Ok(None) => wrong("unsupported_grant_type", "The grant_type is authorization_code or refresh_token."),
        Ok(Some((Err(_), ..))) => {
            wrong("invalid_grant", "This is not valid any more. Send the person to connect again.")
        }
        Ok(Some((Ok(c), access, refresh))) => {
            let body = json!({
                "access_token": access,
                "token_type": "Bearer",
                "expires_in": WORKS / 1000,
                "refresh_token": refresh,
                "scope": c.level,
            });
            ([(header::CACHE_CONTROL, "no-store"), (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")], Json(body))
                .into_response()
        }
        Err(f) => refused(f),
    }
}

pub fn register() -> MethodRouter<Shared> {
    post(|State(s): State<Shared>, Path(org): Path<String>, Json(i): Json<Value>| async move {
        let d = match described(&i) {
            Ok(d) => d,
            Err(why) => return wrong("invalid_client_metadata", &why),
        };
        let (name, back) = (d.name.clone(), d.back.clone());
        let (at, done) = (
            s.now(),
            work(move || within(&s, &org, "programs.register", move |tx| Ok(connect::register_program(tx, d)?.into()))),
        );
        match done.await {
            Ok(r) => {
                let body = json!({
                    "client_id": r,
                    "client_id_issued_at": at / 1000,
                    "client_name": name,
                    "redirect_uris": back,
                    "grant_types": ["authorization_code", "refresh_token"],
                    "response_types": ["code"],
                    "token_endpoint_auth_method": "none",
                });
                (StatusCode::CREATED, [(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")], Json(body)).into_response()
            }
            Err(f) => refused(f),
        }
    })
    .options(from_anywhere)
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Shown {
    token: String,
}
pub fn revoke() -> MethodRouter<Shared> {
    post(|State(s): State<Shared>, Path(org): Path<String>, Form(i): Form<Shown>| async move {
        let hash = sha256_hex(i.token.as_bytes());
        let done = work(move || {
            within(&s, &org, "programs.give_up", move |tx| connect::give_up(tx, &hash).map(|()| Value::Null))
        });
        match done.await {
            Ok(_) => open(json!({})),
            Err(f) => refused(f),
        }
    })
    .options(from_anywhere)
}

/// Browsers ask first. No cookie counts at these addresses, so there is nothing to protect.
async fn from_anywhere(h: HeaderMap) -> Response {
    let asked = text(&h, "access-control-request-headers").unwrap_or("content-type").to_owned();
    let allow = [
        (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*".to_owned()),
        (header::ACCESS_CONTROL_ALLOW_METHODS, "POST".to_owned()),
        (header::ACCESS_CONTROL_ALLOW_HEADERS, asked),
    ];
    (StatusCode::NO_CONTENT, allow).into_response()
}
