//! The HTTP API as an OpenAPI document (MCP-15), and which operations are on their way out.
//!
//! Made from the registry on each request, so it cannot say something else than the server does.

use kernel::Registry;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// The version in every address. A change that breaks programs gets a new one.
pub const VERSION: &str = "1";
/// At least this long between saying that an operation goes and its end.
pub const NOTICE_DAYS: u64 = 366;

/// An operation that will end. Say so here, and keep it working until then.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Leaving {
    pub op: String,
    /// When this was first said, in milliseconds since 1970.
    pub said: u64,
    pub until: u64,
    /// What to use, in a sentence.
    pub instead: String,
}

pub fn leaving() -> Vec<Leaving> {
    serde_json::from_str(include_str!("../../../docs/api/leaving.json")).unwrap_or_default()
}

/// A schema whose parts are in `components`, where OpenAPI wants them.
fn moved(schema: &Value, parts: &mut Map<String, Value>) -> Value {
    match schema {
        Value::Object(o) => {
            for (name, part) in o.get("$defs").and_then(Value::as_object).into_iter().flatten() {
                if !parts.contains_key(name) {
                    parts.insert(name.clone(), Value::Null);
                    let part = moved(part, parts);
                    parts.insert(name.clone(), part);
                }
            }
            let kept = o.iter().filter(|(k, _)| !["$defs", "$schema"].contains(&k.as_str()));
            Value::Object(
                kept.map(|(k, v)| match (k.as_str(), v.as_str().and_then(|r| r.strip_prefix("#/$defs/"))) {
                    ("$ref", Some(name)) => (k.clone(), format!("#/components/schemas/{name}").into()),
                    _ => (k.clone(), moved(v, parts)),
                })
                .collect(),
            )
        }
        Value::Array(a) => a.iter().map(|v| moved(v, parts)).collect(),
        other => other.clone(),
    }
}

pub fn openapi(r: &Registry, address: &str) -> Value {
    let mut parts = Map::new();
    let leaving = leaving();
    let mut paths = Map::new();
    for o in r.ops.values() {
        let (input, output) = (moved(&o.input.clone().into(), &mut parts), moved(&o.output.clone().into(), &mut parts));
        let area = o.name.split('.').next().unwrap_or_default();
        let mut about = o.about.to_owned();
        if o.needs_person {
            about.push_str(" A person has to confirm it with their own sign-in, so an access token is not enough.");
        }
        let end = leaving.iter().find(|l| l.op == o.name);
        if let Some(l) = end {
            about = format!("{about} It ends. {}", l.instead);
        }
        let headers: &[&str] = if o.is_query() { &[] } else { &["Key", "Expect", "Preview", "Suggestion"] };
        let parameters: Vec<Value> =
            headers.iter().map(|h| json!({ "$ref": format!("#/components/parameters/{h}") })).collect();
        let answer = json!({
            "type": "object",
            "required": ["seq", "output", "events", "repeated"],
            "properties": {
                "seq": { "type": "integer", "description": "The position in the organization's history that this is about." },
                "output": output,
                "events": { "type": "array", "items": { "type": "object" }, "description": "What this caused." },
                "repeated": { "type": "boolean", "description": "Whether this is the first answer to the same key again." },
            },
        });
        let mut call = json!({
            "operationId": o.name, "tags": [area], "summary": o.title, "description": about,
            "parameters": parameters,
            "requestBody": { "required": true, "content": { "application/json": { "schema": input } } },
            "responses": {
                "200": { "description": "Done.", "content": { "application/json": { "schema": answer } } },
                "429": { "$ref": "#/components/responses/TooMany" },
                "default": { "$ref": "#/components/responses/Refused" },
            },
        });
        if end.is_some() {
            call["deprecated"] = true.into();
        }
        if !crate::promise::is_promised(o.name) {
            call["x-may-change"] = true.into();
        }
        paths.insert(
            format!("/api/v{VERSION}/{{organization}}/{}", o.name),
            json!({
                "parameters": [{ "$ref": "#/components/parameters/Organization" }],
                "post": call,
            }),
        );
    }
    let header = |name: &str, about: &str| json!({ "name": name, "in": "header", "required": false, "description": about, "schema": { "type": "string" } });
    let refusal = json!({
        "type": "object",
        "required": ["code", "message", "try_again"],
        "properties": {
            "code": { "type": "string" },
            "message": { "type": "string", "description": "What is wrong and what to do, for a person." },
            "try_again": { "enum": ["no", "later", "after_a_change", "with_the_same_key"] },
            "detail": {},
        },
    });
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "Plumbline",
            "version": VERSION,
            "description": format!(
                "Every operation is one request. {} requests in a minute are fine for each sign-in, and {} at once. Without signing in, {} and {} are fine for each address. \
                 An operation that will end says so for at least {NOTICE_DAYS} days.",
                crate::limits::A_MINUTE,
                crate::limits::AT_ONCE,
                crate::limits::OUTSIDE_A_MINUTE,
                crate::limits::OUTSIDE_AT_ONCE
            ),
        },
        "servers": [{ "url": address }],
        "security": [{ "token": [] }],
        "paths": paths,
        "components": {
            "securitySchemes": { "token": { "type": "http", "scheme": "bearer", "description": "An access token." } },
            "parameters": {
                "Organization": { "name": "organization", "in": "path", "required": true, "schema": { "type": "string" } },
                "Key": header("Idempotency-Key", "Repeating the request with the same key has no further effect, and gives the first answer."),
                "Expect": header("Expect-Version", "Refuses if the object changed since that version, such as ticket:k3f9@12."),
                "Suggestion": header("Suggestion", "The identifier of the suggestion that you agree to. The record then says that a model suggested it. Refused if this is not exactly what was suggested."),
                "Preview": header("Preview", "With the value true, says what would happen, and changes nothing."),
            },
            "responses": {
                "Refused": { "description": "It was refused, and says why.", "content": { "application/json": { "schema": refusal.clone() } } },
                "TooMany": {
                    "description": "Too many requests. Wait as long as it says.",
                    "headers": { "Retry-After": { "description": "Seconds.", "schema": { "type": "integer" } } },
                    "content": { "application/json": { "schema": refusal } },
                },
            },
            "schemas": parts,
        },
    })
}

/// A date as headers write it, such as `Wed, 23 Dec 2026 05:00:00 GMT`.
pub fn http_date(at: u64) -> String {
    let (days, seconds) = (at / 86_400_000, at / 1000 % 86_400);
    // The civil calendar from a count of days, with years that begin in March.
    let z = days + 719_468;
    let era = z / 146_097;
    let of_era = z % 146_097;
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let day = of_year - (153 * m + 2) / 5 + 1;
    let month = if m < 10 { m + 3 } else { m - 9 };
    let year = year + era * 400 + u64::from(month <= 2);
    let name = |all: &'static str, n: u64| all.split(' ').nth(usize::try_from(n).unwrap_or(0)).unwrap_or_default();
    format!(
        "{}, {day:02} {} {year} {:02}:{:02}:{:02} GMT",
        name("Thu Fri Sat Sun Mon Tue Wed", days % 7),
        name("Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec", month - 1),
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}
