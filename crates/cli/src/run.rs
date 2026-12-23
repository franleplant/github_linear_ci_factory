//! Carrying out one command.

use crate::command::{self, HOW, How};
use crate::config::{self, Connection};
use crate::{PROGRAM, offline, show};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Write};
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig};

/// Where a command reads from and writes to.
pub struct Io<'a> {
    pub input: &'a mut dyn BufRead,
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub env: &'a dyn Fn(&str) -> Option<String>,
}

/// What a script can tell from the exit code.
const OK: u8 = 0;
const REFUSED: u8 = 1;
const MISUSED: u8 = 2;
const UNREACHABLE: u8 = 3;

pub enum Failed {
    Refused(Value),
    Misused(String),
    Unreachable(String),
}
pub(crate) type Result<T> = std::result::Result<T, Failed>;

pub(crate) fn misused(e: impl Into<String>) -> Failed {
    Failed::Misused(e.into())
}

pub(crate) fn refused(e: impl Into<String>) -> Failed {
    Failed::Refused(json!({ "message": e.into() }))
}

pub fn run(args: &[String], io: &mut Io) -> u8 {
    let failed = match carry_out(args, io) {
        Ok(()) => return OK,
        Err(f) => f,
    };
    let (code, text) = match failed {
        Failed::Refused(r) => {
            let mut text = r["message"].as_str().map_or_else(|| r.to_string(), Into::into);
            if let Some(detail) = r["detail"].as_object().filter(|d| !d.is_empty()) {
                text = format!("{text}\n\n{}", show::answer(&Value::from(detail.clone())).trim_end());
            }
            if let Some(link) = r["link"].as_str() {
                text = format!("{text}\n\nOpen this to see what is asked and confirm it:\n{link}");
            }
            if args.iter().any(|a| a == "--json") {
                text = r.to_string();
            }
            (REFUSED, text)
        }
        Failed::Misused(e) => (MISUSED, e),
        Failed::Unreachable(e) => (UNREACHABLE, e),
    };
    let _ = writeln!(io.err, "{text}");
    code
}

const HELP: &str = "\
Everything in Plumbline, from the command line.

  plumbline sign-in ADDRESS ORGANIZATION   Connect. Reads an access token from standard input.
  plumbline sign-out                       Forget the connection.
  plumbline AREA                           What an area can do.
  plumbline AREA ACTION --help             What an action takes.
  plumbline follow                         Print what happens, as it happens.
  plumbline offline                        Work on tickets without a connection.
  plumbline new-secret                     Print a random secret for a new access token.
  plumbline hash SECRET                    Print the hash to create that token with.
";

fn carry_out(args: &[String], io: &mut Io) -> Result<()> {
    let mut how = How::default();
    let (given, used) = command::read(args, &Value::Null, &mut how, &mut || read_all(io.input)).map_err(misused)?;
    let args = &args[used..];
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut say = |text: &str| {
        let _ = write!(io.out, "{text}");
        let _ = io.out.flush();
    };
    let here = || {
        let folder = (io.env)("PLUMBLINE_FOLDER").map_or_else(std::env::current_dir, |f| Ok(f.into()));
        folder.map_err(|e| misused(format!("This folder cannot be read: {e}")))
    };
    match words.as_slice() {
        _ if how.offline || words.contains(&"--offline") => {
            let answer = offline::carry_out(args, &given, &mut how, &here()?)?;
            say(&offline::shown(&answer, &how)?);
            Ok(())
        }
        ["offline", rest @ ..] => {
            let connected = || config::load(io.env).map_err(misused).map(Client::new);
            let words: Vec<&str> = rest.iter().copied().filter(|w| *w != "--json").collect();
            how.json |= words.len() < rest.len();
            let answer = offline::manage(&words, connected, &here()?)?;
            say(&offline::shown(&answer, &how)?);
            Ok(())
        }
        [] | ["help"] => {
            say(HELP);
            // Without a connection there is nothing more to list yet.
            if let Ok(c) = config::load(io.env)
                && let Ok(catalog) = Client::new(c).catalog()
            {
                say(&format!("\nAreas: {}\n", areas(&catalog).join(", ")));
            }
            Ok(())
        }
        ["version"] => {
            say(&format!("{PROGRAM} {}\n", env!("CARGO_PKG_VERSION")));
            Ok(())
        }
        ["new-secret"] => {
            let mut random = [0; 32];
            getrandom::fill(&mut random).map_err(|e| misused(e.to_string()))?;
            say(&format!("{}\n", hex(&random)));
            Ok(())
        }
        ["hash", secret] => {
            say(&format!("{}\n", hex(&Sha256::digest(secret.as_bytes()))));
            Ok(())
        }
        ["sign-in", url, org] => {
            let token = match (io.env)("PLUMBLINE_TOKEN") {
                Some(t) => t,
                None => {
                    let _ = write!(io.err, "Access token: ");
                    let _ = io.err.flush();
                    let mut line = String::new();
                    io.input.read_line(&mut line).map_err(|e| misused(e.to_string()))?;
                    line.trim().to_owned()
                }
            };
            let c = Connection { url: url.trim_end_matches('/').into(), org: (*org).into(), token };
            let me = Client::new(c.clone()).ask("access.me", &json!({}), &how)?;
            let path = config::save(io.env, &c).map_err(misused)?;
            let name = me["output"]["name"].as_str().unwrap_or_default().to_owned();
            let _ = writeln!(io.out, "Signed in to {org} as {name}. Saved in {}.", path.display());
            Ok(())
        }
        ["sign-out"] => {
            config::forget(io.env).map_err(misused)?;
            say("Signed out.\n");
            Ok(())
        }
        ["follow", ..] => {
            let schema = json!({ "properties": { "after": { "type": "integer" } } });
            let (given, _) =
                command::read(&args[1..], &schema, &mut how, &mut || read_all(io.input)).map_err(misused)?;
            follow(&Client::new(config::load(io.env).map_err(misused)?), given["after"].as_u64(), how.json, io.out)
        }
        [area] | [area, "help"] => {
            let catalog = Client::new(config::load(io.env).map_err(misused)?).catalog()?;
            say(&area_help(&catalog, area)?);
            Ok(())
        }
        [area, action, ..] => {
            let client = Client::new(config::load(io.env).map_err(misused)?);
            let catalog = client.catalog()?;
            let name = format!("{area}.{}", action.replace('-', "_"));
            let ops = catalog["ops"].as_array().cloned().unwrap_or_default();
            let Some(op) = ops.iter().find(|o| o["name"] == name.as_str()) else {
                let known = area_help(&catalog, area)?;
                return Err(misused(format!("There is no action {action} here.\n\n{known}")));
            };
            let schema = &op["input"];
            let (mut input, _) =
                command::read(&args[2..], schema, &mut how, &mut || read_all(io.input)).map_err(misused)?;
            if let (Some(i), Some(g)) = (input.as_object_mut(), given.as_object()) {
                i.extend(g.clone());
            }
            if how.help {
                say(&op_help(op));
                return Ok(());
            }
            let answer = match client.ask(&name, &input, &how) {
                Err(Failed::Refused(r)) if r["code"] == "invalid" && !how.json => {
                    let message = r["message"].as_str().unwrap_or_default();
                    return Err(Failed::Refused(json!({ "message": format!("{message}\n\n{}", usage(op)) })));
                }
                other => other?,
            };
            let output = &answer["output"];
            say(&if let Some(path) = &how.only {
                let found = show::only(output, path);
                format!("{}\n", found.ok_or_else(|| misused(format!("The answer has no {path}. It is: {output}")))?)
            } else if how.json {
                let shown = if how.preview {
                    json!({ "preview": true, "would_answer": output, "events": answer["events"] })
                } else {
                    output.clone()
                };
                format!("{shown}\n")
            } else if how.preview {
                format!(
                    "Nothing was changed. This would happen:\n\n{}\n{}",
                    events(&answer["events"]),
                    show::answer(output)
                )
            } else {
                show::answer(output)
            });
            Ok(())
        }
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn read_all(input: &mut dyn BufRead) -> std::result::Result<String, String> {
    let mut text = String::new();
    input.read_to_string(&mut text).map_err(|e| e.to_string())?;
    Ok(text)
}
fn events(v: &Value) -> String {
    let of = |e: &Value| {
        format!("  {} {}\n", e["subject"].as_str().unwrap_or_default(), e["kind"].as_str().unwrap_or_default())
    };
    v.as_array().into_iter().flatten().map(of).collect()
}

fn areas(catalog: &Value) -> Vec<String> {
    let mut all: Vec<String> = catalog["ops"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| Some(o["name"].as_str()?.split_once('.')?.0.to_owned()))
        .collect();
    all.dedup();
    all
}

fn area_help(catalog: &Value, area: &str) -> Result<String> {
    let mut out = String::new();
    for op in catalog["ops"].as_array().into_iter().flatten() {
        let name = op["name"].as_str().unwrap_or_default();
        if name.split_once('.').is_some_and(|(a, _)| a == area) {
            out.push_str(&format!(
                "  {PROGRAM} {}\n      {}\n",
                command::words(name),
                op["about"].as_str().unwrap_or_default()
            ));
        }
    }
    if out.is_empty() {
        return Err(misused(format!("There is no area called {area}. There are {}.", areas(catalog).join(", "))));
    }
    Ok(out)
}

/// One line showing how to call it.
pub fn usage(op: &Value) -> String {
    let schema = &op["input"];
    let mut line = format!("{PROGRAM} {}", command::words(op["name"].as_str().unwrap_or_default()));
    let needed = command::needed(schema);
    for f in &needed {
        line.push_str(&format!(
            " {} {}",
            command::option(f),
            command::takes(schema, &schema["properties"][*f]).replace(' ', "-")
        ));
    }
    if schema["properties"].as_object().is_some_and(|p| p.len() > needed.len()) {
        line.push_str(" [options]");
    }
    line
}

fn op_help(op: &Value) -> String {
    let schema = &op["input"];
    let needed = command::needed(schema);
    let mut out = format!("{}\n\n{}\n\n", op["about"].as_str().unwrap_or_default(), usage(op));
    for (f, s) in schema["properties"].as_object().into_iter().flatten() {
        let must = if needed.contains(&f.as_str()) { " Needed." } else { "" };
        let about = s["description"].as_str().unwrap_or_default().replace('\n', " ");
        let line = format!("  {} {}\n", command::option(f), command::takes(schema, s));
        out.push_str(&line);
        if !(about.is_empty() && must.is_empty()) {
            out.push_str(&format!("      {}\n", format!("{about}{must}").trim()));
        }
    }
    out.push_str(&format!("\nWith any command:\n{HOW}\n"));
    out
}

pub(crate) struct Client {
    pub(crate) to: Connection,
    http: ureq::Agent,
}
impl Client {
    fn new(to: Connection) -> Self {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            // The certificates this machine trusts, which may include an organization's own.
            .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
            .timeout_connect(Some(Duration::from_secs(10)))
            .user_agent(format!("{PROGRAM}/{}", env!("CARGO_PKG_VERSION")));
        Client { to, http: config.build().into() }
    }
    fn unreachable(&self, e: impl std::fmt::Display) -> Failed {
        Failed::Unreachable(format!("{} cannot be reached: {e}", self.to.url))
    }
    pub(crate) fn catalog(&self) -> Result<Value> {
        let mut r = self.http.get(format!("{}/api/catalog", self.to.url)).call().map_err(|e| self.unreachable(e))?;
        r.body_mut().read_json().map_err(|e| self.unreachable(format!("it did not answer as Plumbline does ({e})")))
    }
    pub(crate) fn ask(&self, op: &str, input: &Value, how: &How) -> Result<Value> {
        // One key for every attempt, so that a lost answer can be asked for again (MCP-9).
        let mut random = [0; 16];
        getrandom::fill(&mut random).map_err(|e| misused(e.to_string()))?;
        let key = how.key.clone().unwrap_or_else(|| hex(&random));
        let mut attempt = 0;
        loop {
            let mut r = self
                .http
                .post(format!("{}/api/v1/{}/{op}", self.to.url, self.to.org))
                .header("client", "cli")
                .header("idempotency-key", &key);
            if !self.to.token.is_empty() {
                r = r.header("authorization", format!("Bearer {}", self.to.token));
            }
            if let Some(e) = &how.expect {
                r = r.header("expect-version", e);
            }
            if how.preview {
                r = r.header("preview", "true");
            }
            let answer = r.send_json(input).map_err(|e| self.unreachable(e)).and_then(|mut r| {
                let ok = r.status().is_success();
                let status = r.status();
                let body: Value = r
                    .body_mut()
                    .with_config()
                    .limit(1 << 30)
                    .read_json()
                    .map_err(|e| self.unreachable(format!("{status}, {e}")))?;
                if ok { Ok(body) } else { Err(Failed::Refused(body)) }
            });
            let soon = Duration::from_millis(200 << attempt);
            let wait = match &answer {
                Err(Failed::Unreachable(_)) => Some(soon),
                Err(Failed::Refused(r)) if r["try_again"] == "with_the_same_key" => Some(soon),
                // The server says how long.
                Err(Failed::Refused(r)) if r["code"] == "too_many" => {
                    Some(Duration::from_secs(r["detail"]["seconds"].as_u64().unwrap_or(1).min(60)))
                }
                _ => None,
            };
            let Some(wait) = wait.filter(|_| attempt < 3) else { return answer };
            std::thread::sleep(wait);
            attempt += 1;
        }
    }
}

/// Prints what happens until the connection is closed for good. After a break it goes on from
/// the last thing it printed.
fn follow(client: &Client, after: Option<u64>, as_json: bool, out: &mut dyn Write) -> Result<()> {
    let mut after = after;
    let mut failures = 0;
    loop {
        let from = after.map_or(String::new(), |n| format!("?after={n}"));
        let r = client
            .http
            .get(format!("{}/api/v1/{}/follow{from}", client.to.url, client.to.org))
            .header("authorization", format!("Bearer {}", client.to.token))
            .call();
        match r {
            Ok(mut r) if !r.status().is_success() => {
                return Err(Failed::Refused(
                    r.body_mut().read_json().unwrap_or_else(|e| json!({ "message": e.to_string() })),
                ));
            }
            Ok(r) => {
                for line in BufReader::new(r.into_body().into_reader()).lines() {
                    let Ok(line) = line else { break };
                    failures = 0;
                    let Some(data) = line.strip_prefix("data:") else { continue };
                    let Ok(e) = serde_json::from_str::<Value>(data) else { continue };
                    after = e["seq"].as_u64().or(after);
                    let text = if as_json {
                        e.to_string()
                    } else {
                        format!(
                            "{}  {}  {}  by {} through {}",
                            show::date(e["at"].as_u64().unwrap_or(0)),
                            e["event"]["subject"].as_str().unwrap_or_default(),
                            e["event"]["kind"].as_str().unwrap_or_default(),
                            e["actor"]["member"].as_str().unwrap_or_default(),
                            e["actor"]["route"].as_str().unwrap_or_default(),
                        )
                    };
                    // Whoever was reading has gone.
                    if writeln!(out, "{text}").and_then(|()| out.flush()).is_err() {
                        return Ok(());
                    }
                }
            }
            Err(e) if failures > 8 => return Err(client.unreachable(e)),
            Err(_) => {}
        }
        failures += 1;
        std::thread::sleep(Duration::from_millis((100 << failures.min(6)).min(5000)));
    }
}
