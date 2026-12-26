//! Carrying out one command.

use crate::command::{self, HOW, How};
use crate::config::{self, Connection};
use crate::{PROGRAM, connect, moving, offline, show, sign_in};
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
    code(carry_out(args, io), args, io.err)
}
/// Carries a connection between a workbench and whoever started this program, at its own input and
/// output, which nothing else may hold.
pub fn let_in(which: &str, err: &mut dyn Write, env: config::Env) -> u8 {
    code(connect::carry(env, which), &[], err)
}
/// Says what went wrong, and gives the code for it.
fn code(done: Result<()>, args: &[String], err: &mut dyn Write) -> u8 {
    let Err(failed) = done else { return OK };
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
    let _ = writeln!(err, "{text}");
    code
}

const HELP: &str = "\
Everything in Plumbline, from the command line.

  plumbline sign-in ADDRESS ORGANIZATION   Sign in with your browser, and decide what this may do.
  plumbline sign-in … --with-token         The same with an access token, read from standard input.
  plumbline sign-out                       Forget the connection.
  plumbline AREA                           What an area can do.
  plumbline AREA ACTION --help             What an action takes.
  plumbline follow                         Print what happens, as it happens.
  plumbline clone REPOSITORY               Clone a repository with Git, with a copy of its tickets inside.
  plumbline offline                        Work on tickets without a connection.
  plumbline send-work FILE                 Let an agent there go on with work from here.
  plumbline take-work RUN                  Go on here with the work of an agent there.
  plumbline connect WORKBENCH              Let SSH, and so your own editor, in to a workbench of yours.
  plumbline connect --setup                Print the settings for SSH that do this for every workbench.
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
            let connected = || sign_in::current(io.env);
            let words: Vec<&str> = rest.iter().copied().filter(|w| *w != "--json").collect();
            how.json |= words.len() < rest.len();
            let answer = offline::manage(&words, connected, &here()?)?;
            say(&offline::shown(&answer, &how)?);
            Ok(())
        }
        ["clone", rest @ ..] => {
            let words: Vec<&str> = rest.iter().copied().filter(|w| *w != "--json").collect();
            how.json |= words.len() < rest.len();
            let answer = offline::clone(&words, &sign_in::current(io.env)?, &here()?)?;
            say(&offline::shown(&answer, &how)?);
            Ok(())
        }
        // Git asks for this by itself in what `clone` made. It is no command for people.
        ["git-credential", what] => {
            if *what == "get"
                && let Ok(asked) = read_all(io.input).map(|b| String::from_utf8_lossy(&b).into_owned())
                && let Some(answer) = offline::credential(&sign_in::current(io.env)?.to, &asked)
            {
                say(&answer);
            }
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
        ["connect", "--setup"] => {
            say(&connect::setup());
            Ok(())
        }
        ["connect", ..] => Err(misused(format!(
            "Say which workbench: `{PROGRAM} connect ID`. SSH does it by itself after `{PROGRAM} connect --setup`."
        ))),
        ["new-secret"] => {
            say(&format!("{}\n", random()?));
            Ok(())
        }
        ["hash", secret] => {
            say(&format!("{}\n", hex(&Sha256::digest(secret.as_bytes()))));
            Ok(())
        }
        ["sign-in", url, org] | ["sign-in", url, org, "--with-token"] => {
            let mut c = Connection { url: url.trim_end_matches('/').into(), org: (*org).into(), ..Default::default() };
            match (io.env)("PLUMBLINE_TOKEN") {
                Some(t) => c.token = t,
                None if words.len() == 4 => {
                    let _ = write!(io.err, "Access token: ");
                    let _ = io.err.flush();
                    let mut line = String::new();
                    io.input.read_line(&mut line).map_err(|e| misused(e.to_string()))?;
                    c.token = line.trim().to_owned();
                }
                None => c = sign_in::with_browser(io.env, &c, io.err)?,
            }
            let me = Client::new(c.clone()).ask("access.me", &json!({}), &how)?;
            let _turn = config::turn(io.env).map_err(misused)?;
            let path = config::save(io.env, &c).map_err(misused)?;
            let name = me["output"]["name"].as_str().unwrap_or_default().to_owned();
            let _ = writeln!(io.out, "Signed in to {org} as {name}. Saved in {}.", path.display());
            Ok(())
        }
        ["sign-out"] => {
            say(if sign_in::out(io.env)? {
                "Signed out.\n"
            } else {
                "Signed out here. The server could not be told, so also disconnect this program there, under Connected programs.\n"
            });
            Ok(())
        }
        ["send-work", ..] => {
            let here = here()?;
            moving::send(&args[1..], io, &here)
        }
        ["take-work", ..] => {
            let here = here()?;
            moving::take(&args[1..], io, &here)
        }
        ["follow", ..] => {
            let schema = json!({ "properties": { "after": { "type": "integer" } } });
            let (given, _) =
                command::read(&args[1..], &schema, &mut how, &mut || read_all(io.input)).map_err(misused)?;
            follow(&|| sign_in::current(io.env), given["after"].as_u64(), how.json, io.out)
        }
        [area] | [area, "help"] => {
            let area = area.replace('-', "_");
            let catalog = sign_in::current(io.env)?.area(&area)?;
            say(&area_help(&catalog, &area)?);
            Ok(())
        }
        [area, action, ..] => {
            let area = &area.replace('-', "_");
            let client = sign_in::current(io.env)?;
            let catalog = client.area(area)?;
            let name = format!("{area}.{}", action.replace('-', "_"));
            let ops = catalog["ops"].as_array().cloned().unwrap_or_default();
            let Some(op) = ops.iter().find(|o| o["name"] == name.as_str()) else {
                // Such as the name that the screen has for it: "Take ticket" for `claim`.
                let near = json!({ "ops": ops.iter().filter(|o| is_near(o, action)).collect::<Vec<_>>() });
                return Err(misused(match area_help(&near, area) {
                    Ok(few) => format!(
                        "There is no action {action} here. Perhaps you mean:\n\n{few}\n`{PROGRAM} {}` lists all of them.",
                        area.replace('_', "-")
                    ),
                    Err(_) => format!("There is no action {action} here.\n\n{}", area_help(&catalog, area)?),
                }));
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

/// Something nobody can guess.
pub(crate) fn random() -> Result<String> {
    let mut random = [0; 32];
    getrandom::fill(&mut random).map_err(|e| misused(e.to_string()))?;
    Ok(hex(&random))
}
pub(crate) fn base64url(bytes: &[u8]) -> String {
    base64(bytes).trim_end_matches('=').replace('+', "-").replace('/', "_")
}
pub(crate) fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for three in bytes.chunks(3) {
        let n = three.iter().fold(0_usize, |n, b| n << 8 | usize::from(*b)) << (8 * (3 - three.len()));
        let letter = |i: usize| char::from(LETTERS[n >> (18 - 6 * i) & 63]);
        out.extend((0..=three.len()).map(letter));
        out.extend((three.len()..3).map(|_| '='));
    }
    out
}
/// For a place in a web address.
pub(crate) fn escaped(text: &str) -> String {
    let one = |b: u8| match b {
        b if b.is_ascii_alphanumeric() || b"-._~".contains(&b) => char::from(b).to_string(),
        b => format!("%{b:02X}"),
    };
    text.bytes().map(one).collect()
}
pub(crate) fn unescaped(text: &str) -> String {
    let (mut out, mut rest) = (Vec::new(), text.as_bytes());
    while let Some((&b, after)) = rest.split_first() {
        let code = after.get(..2).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
        out.push(match (b, code) {
            (b'%', Some(code)) => code,
            (b'+', _) => b' ',
            _ => b,
        });
        rest = if b == b'%' && code.is_some() { &after[2..] } else { after };
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn read_all(input: &mut dyn BufRead) -> std::result::Result<Vec<u8>, String> {
    let mut all = Vec::new();
    input.read_to_end(&mut all).map_err(|e| e.to_string())?;
    Ok(all)
}
fn events(v: &Value) -> String {
    let of = |e: &Value| {
        format!("  {} {}\n", e["subject"].as_str().unwrap_or_default(), e["kind"].as_str().unwrap_or_default())
    };
    v.as_array().into_iter().flatten().map(of).collect()
}

fn areas(catalog: &Value) -> Vec<String> {
    if let Some(all) = catalog["areas"].as_array() {
        return all.iter().filter_map(|a| Some(a.as_str()?.to_owned())).collect();
    }
    let mut all: Vec<String> = catalog["ops"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| Some(o["name"].as_str()?.split_once('.')?.0.to_owned()))
        .collect();
    all.dedup();
    all
}

/// Broken between words, so that a terminal does not break it inside one.
fn wrapped(text: &str, indent: &str) -> String {
    let (mut out, mut at) = (String::new(), 0);
    for word in text.split_whitespace() {
        let long = word.chars().count();
        if at > 0 && at + 1 + long > PAGE {
            out.push('\n');
            at = 0;
        }
        out.push_str(if at == 0 { indent } else { " " });
        out.push_str(word);
        at += long + if at == 0 { indent.len() } else { 1 };
    }
    out.push('\n');
    out
}
/// As wide as the narrowest terminal in common use.
const PAGE: usize = 80;

fn is_near(op: &Value, word: &str) -> bool {
    let word = word.to_lowercase();
    let all = format!("{} {}", op["name"].as_str().unwrap_or_default(), op["title"].as_str().unwrap_or_default());
    all.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .skip(1)
        .any(|w| w == word || (word.len() > 3 && w.starts_with(&word)))
}
fn area_help(catalog: &Value, area: &str) -> Result<String> {
    let mut out = String::new();
    for op in catalog["ops"].as_array().into_iter().flatten() {
        let name = op["name"].as_str().unwrap_or_default();
        if name.split_once('.').is_some_and(|(a, _)| a == area) {
            out.push_str(&format!(
                "  {PROGRAM} {}\n{}",
                command::words(name),
                wrapped(op["about"].as_str().unwrap_or_default(), "      ")
            ));
        }
    }
    if out.is_empty() {
        let all = areas(catalog);
        let near = all.iter().find(|a| area.len() > 2 && (a.starts_with(area) || area.starts_with(a.as_str())));
        let perhaps = near.map(|a| format!(" Perhaps you mean {}.", a.replace('_', "-"))).unwrap_or_default();
        return Err(misused(format!(
            "There is no area called {area}.{perhaps} There are {}.",
            all.join(", ").replace('_', "-")
        )));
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
    let mut out = format!("{}\n{}\n\n", wrapped(op["about"].as_str().unwrap_or_default(), ""), usage(op));
    for (f, s) in schema["properties"].as_object().into_iter().flatten() {
        let must = if needed.contains(&f.as_str()) { " Needed." } else { "" };
        let about = s["description"].as_str().unwrap_or_default().replace('\n', " ");
        let line = format!("  {} {}\n", command::option(f), command::takes(schema, s));
        out.push_str(&line);
        if !(about.is_empty() && must.is_empty()) {
            out.push_str(&wrapped(&format!("{about}{must}"), "      "));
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
    pub(crate) fn new(to: Connection) -> Self {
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
        self.get("/api/catalog")
    }
    /// Only what one area can do, which is a small part of it all.
    fn area(&self, area: &str) -> Result<Value> {
        if !area.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)) {
            return self.catalog();
        }
        match self.get(&format!("/api/catalog/{area}")) {
            // A server from before this was there.
            Err(Failed::Refused(_)) => self.catalog(),
            other => other,
        }
    }
    pub(crate) fn get(&self, path: &str) -> Result<Value> {
        self.answered(self.http.get(format!("{}{path}", self.to.url)).call())
    }
    pub(crate) fn form(&self, to: &str, fields: &[(&str, &str)]) -> Result<Value> {
        self.answered(self.http.post(to).send_form(fields.iter().copied()))
    }
    fn answered(&self, r: std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value> {
        let mut r = r.map_err(|e| self.unreachable(e))?;
        let ok = r.status().is_success();
        let body = r.body_mut().read_to_string().map_err(|e| self.unreachable(e))?;
        // Some answers say all there is to say by arriving.
        let v = if ok && body.is_empty() { Ok(Value::Null) } else { serde_json::from_str(&body) };
        let v = v.map_err(|e| self.unreachable(format!("it did not answer as Plumbline does ({e})")))?;
        if ok { Ok(v) } else { Err(Failed::Refused(v)) }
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
fn follow(
    connected: &dyn Fn() -> Result<Client>,
    after: Option<u64>,
    as_json: bool,
    out: &mut dyn Write,
) -> Result<()> {
    let mut after = after;
    let mut failures = 0;
    loop {
        let from = after.map_or(String::new(), |n| format!("?after={n}"));
        // The access token may have ended since the last time.
        let client = connected()?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_goes_into_an_address_comes_out_the_same() {
        for text in ["", "a", "a b+c", "50%", "%zz%4", "é&=?/#", "http://127.0.0.1:1/"] {
            assert_eq!(unescaped(&escaped(text)), text);
        }
        assert_eq!(unescaped("a+b%2Fc%"), "a b/c%");
        for (bytes, text) in [("", ""), ("f", "Zg"), ("fo", "Zm8"), ("foo", "Zm9v"), ("\u{7ff}\u{7ff}", "37_fvw")] {
            assert_eq!(base64url(bytes.as_bytes()), text);
        }
    }
}
