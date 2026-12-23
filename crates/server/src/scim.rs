//! Members added and removed by an identity provider: SCIM 2.0 (RFC 7643 and 7644), users only.
//! `/scim/{org}/Users`, with the secret an owner made as a bearer token.
//!
//! Teams are not taken from the provider, and it is told so in `ServiceProviderConfig`.

use crate::auth::look;
use crate::http::{Door, Shared, text, work};
use crate::now;
use access::account::model::Address;
use access::sso::{User, delete_user, put_user, settings, user, users};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use kernel::log::sha256_hex;
use kernel::op::RefusalCode;
use kernel::{Actor, Engine, Fault, Tx, View};
use serde::Deserialize;
use serde_json::{Value, json};

pub(crate) fn doors() -> Vec<Door> {
    vec![
        Door::new(
            "/scim/{org}/ServiceProviderConfig",
            "An identity provider keeps the members of an organization current.",
            "This same address with an access token, or the operations of access, such as access_members.",
            || get(config),
        ),
        Door::new(
            "/scim/{org}/ResourceTypes",
            "An identity provider keeps the members of an organization current.",
            "This same address with an access token, or the operations of access, such as access_members.",
            || get(types),
        ),
        Door::new(
            "/scim/{org}/Users",
            "An identity provider keeps the members of an organization current.",
            "This same address with an access token, or the operations of access, such as access_members.",
            || get(list).post(create),
        ),
        Door::new(
            "/scim/{org}/Users/{id}",
            "An identity provider keeps the members of an organization current.",
            "This same address with an access token, or the operations of access, such as access_members.",
            || get(read).put(replace).patch(change).delete(remove),
        ),
    ]
}

const USER: &str = "urn:ietf:params:scim:schemas:core:2.0:User";
const LIST: &str = "urn:ietf:params:scim:api:messages:2.0:ListResponse";

fn reply(status: StatusCode, body: &Value) -> Response {
    (status, [(header::CONTENT_TYPE, "application/scim+json")], body.to_string()).into_response()
}
fn refused(f: Fault) -> Response {
    let (status, detail) = match f {
        Fault::Refused(r) => {
            let status = match r.code {
                RefusalCode::NotFound => StatusCode::NOT_FOUND,
                RefusalCode::SignIn => StatusCode::UNAUTHORIZED,
                RefusalCode::Invalid => StatusCode::BAD_REQUEST,
                RefusalCode::Conflict => StatusCode::CONFLICT,
                _ => StatusCode::FORBIDDEN,
            };
            (status, r.message)
        }
        other => {
            eprintln!("scim: {other:?}");
            (StatusCode::SERVICE_UNAVAILABLE, "Plumbline cannot do this now. Try again.".into())
        }
    };
    let schema = "urn:ietf:params:scim:api:messages:2.0:Error";
    let mut body = json!({ "schemas": [schema], "status": status.as_u16().to_string(), "detail": detail });
    if status == StatusCode::CONFLICT {
        body["scimType"] = "uniqueness".into();
    }
    reply(status, &body)
}

/// Runs `f` if the request has the organization's secret.
async fn with(
    e: Shared,
    org: String,
    h: HeaderMap,
    f: impl FnOnce(&Provisioning) -> Result<Response, Fault> + Send + 'static,
) -> Response {
    let secret = text(&h, "authorization").and_then(|v| v.strip_prefix("Bearer ")).unwrap_or_default();
    let hash = sha256_hex(secret.as_bytes());
    let run = move || {
        let p = Provisioning { engine: &e, org };
        if p.see(|v| Ok(settings(v)?.provisioning))?.is_none_or(|h| !identity::same(h.as_bytes(), hash.as_bytes())) {
            return Err(Fault::refuse(
                RefusalCode::SignIn,
                "This is not the secret an owner of the organization made.",
            ));
        }
        f(&p)
    };
    work(run).await.unwrap_or_else(refused)
}
struct Provisioning<'a> {
    engine: &'a Engine,
    org: String,
}
impl Provisioning<'_> {
    fn see<T>(&self, f: impl Fn(&View) -> Result<T, Fault>) -> Result<T, Fault> {
        let look = |v: &View| v.as_system("for the organization's identity provider", |v| f(v));
        Ok(self.engine.look(&self.org, Actor::nobody("scim"), now(), look)?.0)
    }
    fn put(&self, u: User) -> Result<User, Fault> {
        // Only an address its owner has shown to be theirs says who a member here is.
        let email = u.email.clone().unwrap_or_else(|| u.user_name.to_lowercase());
        let account = look(self.engine, |v| v.get::<Address>(&email))?.map(|a| a.account);
        let put = move |tx: &mut Tx| Ok(serde_json::to_value(put_user(tx, u, account.as_deref())?)?);
        Ok(serde_json::from_value(self.engine.system(&self.org, "scim.put_user", now(), put)?.output)?)
    }
}

fn shown(org: &str, u: &User) -> Value {
    let mut v = json!({
        "schemas": [USER], "id": u.id, "userName": u.user_name, "displayName": u.name, "name": { "formatted": u.name },
        "active": u.active,
        "meta": { "resourceType": "User", "location": format!("/scim/{org}/Users/{}", u.id.as_deref().unwrap_or_default()) }
    });
    if let Some(e) = &u.external {
        v["externalId"] = json!(e);
    }
    if let Some(e) = &u.email {
        v["emails"] = json!([{ "value": e, "primary": true }]);
    }
    v
}

fn missing(what: &str) -> Fault {
    Fault::invalid(format!("{what} is missing or not what it should be."))
}
/// Some providers write true and false as text.
fn yes(v: &Value) -> Option<bool> {
    v.as_bool().or_else(|| v.as_str().and_then(|s| s.to_lowercase().parse().ok()))
}
/// Reads a user from what a provider sends, over what is known.
fn read_user(v: &Value, id: Option<String>) -> Result<User, Fault> {
    let word = |v: &Value| v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    let user_name = word(&v["userName"]).ok_or_else(|| missing("userName"))?;
    let emails = v["emails"].as_array().map(Vec::as_slice).unwrap_or_default();
    let email = emails.iter().find(|e| yes(&e["primary"]) == Some(true)).or(emails.first());
    let email = email.and_then(|e| word(&e["value"])).map(|e| e.to_lowercase());
    let n = &v["name"];
    let both = [word(&n["givenName"]), word(&n["familyName"])].into_iter().flatten().collect::<Vec<_>>().join(" ");
    let name = word(&v["displayName"]).or_else(|| word(&n["formatted"])).unwrap_or(both);
    let active = if v["active"].is_null() { true } else { yes(&v["active"]).ok_or_else(|| missing("active"))? };
    Ok(User { id, user_name, external: word(&v["externalId"]), email, name, active })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Find {
    #[serde(default)]
    filter: Option<String>,
    #[serde(default)]
    start_index: Option<usize>,
    #[serde(default)]
    count: Option<usize>,
}
/// `userName eq "ana@example.com"`, which is what providers ask before adding someone.
fn filter(f: &str) -> Result<(&'static str, String), Fault> {
    let no = || Fault::invalid("Only userName eq \"…\" and externalId eq \"…\" can be used as a filter.");
    let mut parts = f.trim().splitn(3, ' ');
    let (Some(field), Some(op), Some(value)) = (parts.next(), parts.next(), parts.next()) else { return Err(no()) };
    let field = match field.to_lowercase().as_str() {
        "username" => "user_name",
        "externalid" => "external",
        _ => return Err(no()),
    };
    let value: String = serde_json::from_str(value.trim()).map_err(|_| no())?;
    if op.eq_ignore_ascii_case("eq") { Ok((field, value)) } else { Err(no()) }
}
async fn list(State(e): State<Shared>, Path(org): Path<String>, Query(q): Query<Find>, h: HeaderMap) -> Response {
    with(e, org, h, move |p| {
        let by = q.filter.as_deref().map(filter).transpose()?;
        let all = p.see(|v| users(v, by.as_ref().map(|(f, v)| (*f, v.as_str()))))?;
        let (from, count) = (q.start_index.unwrap_or(1).max(1), q.count.unwrap_or(100).min(200));
        let page: Vec<Value> = all.iter().skip(from - 1).take(count).map(|u| shown(&p.org, u)).collect();
        let body = json!({
            "schemas": [LIST], "totalResults": all.len(), "startIndex": from, "itemsPerPage": page.len(), "Resources": page
        });
        Ok(reply(StatusCode::OK, &body))
    })
    .await
}
/// The body, which comes with a content type of its own.
fn json_of(body: &str) -> Result<Value, Fault> {
    serde_json::from_str(body).map_err(|_| Fault::invalid("The body is not JSON."))
}
async fn create(State(e): State<Shared>, Path(org): Path<String>, h: HeaderMap, body: String) -> Response {
    with(e, org, h, move |p| {
        let made = p.put(read_user(&json_of(&body)?, None)?)?;
        Ok(reply(StatusCode::CREATED, &shown(&p.org, &made)))
    })
    .await
}
async fn read(State(e): State<Shared>, Path((org, id)): Path<(String, String)>, h: HeaderMap) -> Response {
    with(e, org, h, move |p| Ok(reply(StatusCode::OK, &shown(&p.org, &p.see(|v| user(v, &id))?)))).await
}
async fn replace(
    State(e): State<Shared>,
    Path((org, id)): Path<(String, String)>,
    h: HeaderMap,
    body: String,
) -> Response {
    with(e, org, h, move |p| {
        let put = p.put(read_user(&json_of(&body)?, Some(id))?)?;
        Ok(reply(StatusCode::OK, &shown(&p.org, &put)))
    })
    .await
}

/// Applies the changes of a PATCH to a user as shown. What Plumbline does not keep is ignored, as
/// providers send all they have.
fn patched(mut user: Value, patch: &Value) -> Result<Value, Fault> {
    let ops = patch["Operations"].as_array().ok_or_else(|| missing("Operations"))?;
    for op in ops {
        let kind = op["op"].as_str().unwrap_or_default().to_lowercase();
        let value = if kind == "remove" { Value::Null } else { op["value"].clone() };
        if !matches!(kind.as_str(), "add" | "replace" | "remove") {
            return Err(missing("op"));
        }
        match op["path"].as_str() {
            Some(path) => set(&mut user, path, value),
            None => {
                for (k, v) in value.as_object().ok_or_else(|| missing("value"))? {
                    set(&mut user, k, v.clone());
                }
            }
        }
    }
    Ok(user)
}
fn set(user: &mut Value, path: &str, value: Value) {
    let path = path.strip_prefix(USER).map_or(path, |p| p.trim_start_matches(':')).to_lowercase();
    match path.as_str() {
        "active" => user["active"] = value,
        "username" => user["userName"] = value,
        "externalid" => user["externalId"] = value,
        "displayname" => user["displayName"] = value,
        "name" | "name.formatted" => {
            let whole = if path == "name" { read_name(&value) } else { value };
            user["displayName"] = whole;
        }
        "emails" => user["emails"] = value,
        p if p.starts_with("emails[") && p.ends_with("].value") => user["emails"] = json!([{ "value": value }]),
        _ => {}
    }
}
fn read_name(n: &Value) -> Value {
    if n["formatted"].is_string() {
        return n["formatted"].clone();
    }
    let parts: Vec<&str> = [&n["givenName"], &n["familyName"]].into_iter().filter_map(Value::as_str).collect();
    parts.join(" ").into()
}
async fn change(
    State(e): State<Shared>,
    Path((org, id)): Path<(String, String)>,
    h: HeaderMap,
    body: String,
) -> Response {
    with(e, org, h, move |p| {
        let now = shown(&p.org, &p.see(|v| user(v, &id))?);
        let put = p.put(read_user(&patched(now, &json_of(&body)?)?, Some(id))?)?;
        Ok(reply(StatusCode::OK, &shown(&p.org, &put)))
    })
    .await
}
async fn remove(State(e): State<Shared>, Path((org, id)): Path<(String, String)>, h: HeaderMap) -> Response {
    with(e, org, h, move |p| {
        let gone = move |tx: &mut Tx| delete_user(tx, &id).map(|()| Value::Null);
        p.engine.system(&p.org, "scim.delete_user", now(), gone)?;
        Ok(StatusCode::NO_CONTENT.into_response())
    })
    .await
}

async fn config() -> Response {
    let no = json!({ "supported": false });
    reply(
        StatusCode::OK,
        &json!({
            "schemas": ["urn:ietf:params:scim:schemas:core:2.0:ServiceProviderConfig"],
            "patch": { "supported": true },
            "bulk": { "supported": false, "maxOperations": 0, "maxPayloadSize": 0 },
            "filter": { "supported": true, "maxResults": 200 },
            "changePassword": no, "sort": no, "etag": no,
            "authenticationSchemes": [{
                "type": "oauthbearertoken", "name": "Bearer token", "description": "The secret an owner made in Plumbline."
            }]
        }),
    )
}
async fn types(Path(org): Path<String>) -> Response {
    let user = json!({
        "schemas": ["urn:ietf:params:scim:schemas:core:2.0:ResourceType"],
        "id": "User", "name": "User", "endpoint": "/Users", "schema": USER,
        "meta": { "location": format!("/scim/{org}/ResourceTypes/User") }
    });
    reply(StatusCode::OK, &json!({ "schemas": [LIST], "totalResults": 1, "Resources": [user] }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_ways_providers_write_changes() {
        let ana = User {
            id: Some("1".into()),
            user_name: "ana@example.com".into(),
            external: None,
            email: Some("ana@example.com".into()),
            name: "Ana".into(),
            active: true,
        };
        let after = |ops: Value| {
            let v = patched(shown("acme", &ana), &json!({ "Operations": ops })).unwrap();
            read_user(&v, ana.id.clone()).unwrap()
        };
        // Okta, and Entra with its capital letters and words for truth.
        assert!(!after(json!([{ "op": "replace", "value": { "active": false } }])).active);
        assert!(!after(json!([{ "op": "Replace", "path": "active", "value": "False" }])).active);
        let path = "emails[type eq \"work\"].value";
        let changed = after(
            json!([{ "op": "Add", "path": path, "value": "B@example.com" }, { "op": "replace", "path": "displayName", "value": "Bo" }]),
        );
        assert_eq!((changed.email.as_deref(), changed.name.as_str()), (Some("b@example.com"), "Bo"));
        assert_eq!(after(json!([{ "op": "add", "path": "title", "value": "Dr" }])), ana);
        assert!(patched(json!({}), &json!({ "Operations": [{ "op": "move" }] })).is_err());
        assert_eq!(filter("userName eq \"a b\"").unwrap(), ("user_name", "a b".into()));
        assert!(filter("userName sw \"a\"").is_err() && filter("title eq \"a\"").is_err());
    }
}
