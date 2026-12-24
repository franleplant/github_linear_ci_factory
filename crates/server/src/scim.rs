//! Members added and removed by an identity provider: SCIM 2.0 (RFC 7643 and 7644), users and groups.
//! `/scim/{org}/Users` and `/scim/{org}/Groups`, with the secret an owner made as a bearer token.
//!
//! A group gives nothing by itself. Whoever manages a team decides that it follows one (ACC-15).

use crate::auth::look;
use crate::http::{Door, Shared, text, work};
use crate::now;
use access::account::model::Address;
use access::groups::{ProviderGroup, delete_group, group, groups, put_group};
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
use std::collections::BTreeSet;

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
        Door::new(
            "/scim/{org}/Groups",
            "An identity provider keeps the groups that teams follow current.",
            "This same address with an access token, or the operations of access, such as access_groups.",
            || get(list_groups).post(create_group),
        ),
        Door::new(
            "/scim/{org}/Groups/{id}",
            "An identity provider keeps the groups that teams follow current.",
            "This same address with an access token, or the operations of access, such as access_groups.",
            || get(read_group).put(replace_group).patch(change_group).delete(remove_group),
        ),
    ]
}

const USER: &str = "urn:ietf:params:scim:schemas:core:2.0:User";
const GROUP: &str = "urn:ietf:params:scim:schemas:core:2.0:Group";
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
    fn put_group(&self, g: ProviderGroup) -> Result<ProviderGroup, Fault> {
        let put = move |tx: &mut Tx| Ok(serde_json::to_value(put_group(tx, g)?)?);
        Ok(serde_json::from_value(self.engine.system(&self.org, "scim.put_group", now(), put)?.output)?)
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
    /// Entra asks for groups without `members`, which can be many.
    #[serde(default)]
    excluded_attributes: Option<String>,
}
impl Find {
    fn page<T>(&self, all: &[T], shown: impl Fn(&T) -> Value) -> Value {
        let (from, count) = (self.start_index.unwrap_or(1).max(1), self.count.unwrap_or(100).min(200));
        let page: Vec<Value> = all.iter().skip(from - 1).take(count).map(shown).collect();
        json!({ "schemas": [LIST], "totalResults": all.len(), "startIndex": from, "itemsPerPage": page.len(), "Resources": page })
    }
    fn has_members(&self) -> bool {
        !self
            .excluded_attributes
            .as_deref()
            .is_some_and(|x| x.split(',').any(|a| a.trim().eq_ignore_ascii_case("members")))
    }
}
/// `userName eq "ana@example.com"`, which is what providers ask before adding someone, or
/// `displayName eq "Payments"` for a group.
fn filter(f: &str) -> Result<(&'static str, String), Fault> {
    let no = || {
        Fault::invalid(
            "Only userName eq \"…\", or displayName eq \"…\" for groups, and externalId eq \"…\" can be used as a filter.",
        )
    };
    let mut parts = f.trim().splitn(3, ' ');
    let (Some(field), Some(op), Some(value)) = (parts.next(), parts.next(), parts.next()) else { return Err(no()) };
    let field = match field.to_lowercase().as_str() {
        "username" => "user_name",
        "displayname" => "name",
        "externalid" => "external",
        _ => return Err(no()),
    };
    let value: String = serde_json::from_str(value.trim()).map_err(|_| no())?;
    if op.eq_ignore_ascii_case("eq") { Ok((field, value)) } else { Err(no()) }
}
async fn list(State(e): State<Shared>, Path(org): Path<String>, Query(q): Query<Find>, h: HeaderMap) -> Response {
    with(e, org, h, move |p| {
        let by = q.filter.as_deref().map(filter).transpose()?;
        if by.as_ref().is_some_and(|(f, _)| *f == "name") {
            return Err(Fault::invalid("Users are found by userName or externalId."));
        }
        let all = p.see(|v| users(v, by.as_ref().map(|(f, v)| (*f, v.as_str()))))?;
        let body = q.page(&all, |u| shown(&p.org, u));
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

// Groups.

fn shown_group(org: &str, g: &ProviderGroup, with_members: bool) -> Value {
    let mut v = json!({
        "schemas": [GROUP], "id": g.id, "displayName": g.name,
        "meta": { "resourceType": "Group", "location": format!("/scim/{org}/Groups/{}", g.id) }
    });
    if let Some(e) = &g.external {
        v["externalId"] = json!(e);
    }
    if with_members {
        let one = |m: &String| json!({ "value": m, "type": "User", "$ref": format!("/scim/{org}/Users/{m}") });
        v["members"] = g.members.iter().map(one).collect();
    }
    v
}
/// The identifiers in a list of members, or of one.
fn members_of(v: &Value) -> Result<BTreeSet<String>, Fault> {
    let one = |m: &Value| m["value"].as_str().or(m.as_str()).map(str::to_owned).ok_or_else(|| missing("members"));
    match v {
        Value::Null => Ok(BTreeSet::new()),
        Value::Array(all) => all.iter().map(one).collect(),
        single => Ok(BTreeSet::from([one(single)?])),
    }
}
fn named_group(v: &Value) -> Result<String, Fault> {
    v.as_str().map(str::trim).filter(|n| !n.is_empty()).map(str::to_owned).ok_or_else(|| missing("displayName"))
}
fn group_from(v: &Value, id: String) -> Result<ProviderGroup, Fault> {
    let external = v["externalId"].as_str().map(str::to_owned);
    Ok(ProviderGroup { id, name: named_group(&v["displayName"])?, external, members: members_of(&v["members"])? })
}
/// Applies a PATCH. Providers send who came and who went, and not everyone each time.
fn patched_group(mut g: ProviderGroup, patch: &Value) -> Result<ProviderGroup, Fault> {
    for op in patch["Operations"].as_array().ok_or_else(|| missing("Operations"))? {
        let kind = op["op"].as_str().unwrap_or_default().to_lowercase();
        if !matches!(kind.as_str(), "add" | "replace" | "remove") {
            return Err(missing("op"));
        }
        let path = op["path"].as_str().map(|p| p.strip_prefix(GROUP).map_or(p, |p| p.trim_start_matches(':')));
        match path {
            Some(path) => patch_one(&mut g, &kind, path, &op["value"])?,
            None => {
                for (path, value) in op["value"].as_object().ok_or_else(|| missing("value"))? {
                    patch_one(&mut g, &kind, path, value)?;
                }
            }
        }
    }
    Ok(g)
}
fn patch_one(g: &mut ProviderGroup, kind: &str, path: &str, value: &Value) -> Result<(), Fault> {
    match (path.to_lowercase().as_str(), kind) {
        ("members", "add") => g.members.extend(members_of(value)?),
        ("members", "replace") => g.members = members_of(value)?,
        ("members", _) if value.is_null() => g.members.clear(),
        ("members", _) => {
            let gone = members_of(value)?;
            g.members.retain(|m| !gone.contains(m));
        }
        ("displayname", "add" | "replace") => g.name = named_group(value)?,
        ("externalid", _) => g.external = value.as_str().map(str::to_owned),
        // `members[value eq "k3f9"]`
        (p, "remove") if p.starts_with("members[") => {
            let one = path["members[".len()..].trim_end_matches(']').trim();
            let id = one.split_once(" eq ").filter(|(field, _)| field.trim().eq_ignore_ascii_case("value"));
            let id = id.and_then(|(_, id)| serde_json::from_str::<String>(id.trim()).ok());
            g.members.remove(&id.ok_or_else(|| missing("path"))?);
        }
        // To leave out a change to who is in it without a word would keep someone in who has to go.
        (p, _) if p.starts_with("members") => return Err(missing("path")),
        _ => {}
    }
    Ok(())
}
async fn list_groups(
    State(e): State<Shared>,
    Path(org): Path<String>,
    Query(q): Query<Find>,
    h: HeaderMap,
) -> Response {
    with(e, org, h, move |p| {
        let by = q.filter.as_deref().map(filter).transpose()?;
        if by.as_ref().is_some_and(|(f, _)| *f == "user_name") {
            return Err(Fault::invalid("Groups are found by displayName or externalId."));
        }
        let all = p.see(|v| groups(v, by.as_ref().map(|(f, v)| (*f, v.as_str()))))?;
        Ok(reply(StatusCode::OK, &q.page(&all, |g| shown_group(&p.org, g, q.has_members()))))
    })
    .await
}
async fn create_group(State(e): State<Shared>, Path(org): Path<String>, h: HeaderMap, body: String) -> Response {
    with(e, org, h, move |p| {
        let made = p.put_group(group_from(&json_of(&body)?, String::new())?)?;
        Ok(reply(StatusCode::CREATED, &shown_group(&p.org, &made, true)))
    })
    .await
}
async fn read_group(
    State(e): State<Shared>,
    Path((org, id)): Path<(String, String)>,
    Query(q): Query<Find>,
    h: HeaderMap,
) -> Response {
    with(e, org, h, move |p| {
        Ok(reply(StatusCode::OK, &shown_group(&p.org, &p.see(|v| group(v, &id))?, q.has_members())))
    })
    .await
}
async fn replace_group(
    State(e): State<Shared>,
    Path((org, id)): Path<(String, String)>,
    h: HeaderMap,
    body: String,
) -> Response {
    with(e, org, h, move |p| {
        let put = p.put_group(group_from(&json_of(&body)?, id)?)?;
        Ok(reply(StatusCode::OK, &shown_group(&p.org, &put, true)))
    })
    .await
}
async fn change_group(
    State(e): State<Shared>,
    Path((org, id)): Path<(String, String)>,
    h: HeaderMap,
    body: String,
) -> Response {
    with(e, org, h, move |p| {
        let patch = json_of(&body)?;
        // In one commit, or of two changes at the same time one would be lost.
        let change = move |tx: &mut Tx| {
            let g = patched_group(group(tx, &id)?, &patch)?;
            Ok(serde_json::to_value(put_group(tx, g)?)?)
        };
        let put = serde_json::from_value(p.engine.system(&p.org, "scim.put_group", now(), change)?.output)?;
        Ok(reply(StatusCode::OK, &shown_group(&p.org, &put, true)))
    })
    .await
}
async fn remove_group(State(e): State<Shared>, Path((org, id)): Path<(String, String)>, h: HeaderMap) -> Response {
    with(e, org, h, move |p| {
        let gone = move |tx: &mut Tx| delete_group(tx, &id).map(|()| Value::Null);
        p.engine.system(&p.org, "scim.delete_group", now(), gone)?;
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
    let kind = |name: &str, schema: &str| {
        json!({
            "schemas": ["urn:ietf:params:scim:schemas:core:2.0:ResourceType"],
            "id": name, "name": name, "endpoint": format!("/{name}s"), "schema": schema,
            "meta": { "location": format!("/scim/{org}/ResourceTypes/{name}") }
        })
    };
    let all = [kind("User", USER), kind("Group", GROUP)];
    reply(StatusCode::OK, &json!({ "schemas": [LIST], "totalResults": all.len(), "Resources": all }))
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
    #[test]
    fn the_ways_providers_change_groups() {
        let of = |ids: &[&str]| ids.iter().map(|i| (*i).to_owned()).collect::<BTreeSet<_>>();
        let g = ProviderGroup { id: "g".into(), name: "Payments".into(), external: None, members: of(&["a", "b"]) };
        let after = |ops: Value| patched_group(g.clone(), &json!({ "Operations": ops }));
        // Entra, Okta, and those that send everyone.
        let add = json!([{ "op": "Add", "path": "members", "value": [{ "value": "c" }] }]);
        assert_eq!(after(add).unwrap().members, of(&["a", "b", "c"]));
        let out = json!([{ "op": "remove", "path": "members[value eq \"a\"]" }]);
        assert_eq!(after(out).unwrap().members, of(&["b"]));
        let out = json!([{ "op": "Remove", "path": "members", "value": [{ "value": "b" }] }]);
        assert_eq!(after(out).unwrap().members, of(&["a"]));
        let all = json!([{ "op": "replace", "value": { "displayName": "Pay", "members": [{ "value": "c" }] } }]);
        let all = after(all).unwrap();
        assert_eq!((all.name.as_str(), all.members), ("Pay", of(&["c"])));
        assert_eq!(after(json!([{ "op": "remove", "path": "members" }])).unwrap().members, of(&[]));
        // What is not understood about who is in it is refused, and what is not kept is ignored.
        assert!(after(json!([{ "op": "remove", "path": "members[type eq \"User\"]" }])).is_err());
        assert!(after(json!([{ "op": "add", "path": "members", "value": [{ "name": "c" }] }])).is_err());
        assert_eq!(after(json!([{ "op": "add", "path": "notes", "value": "x" }])).unwrap(), g);
    }
}
