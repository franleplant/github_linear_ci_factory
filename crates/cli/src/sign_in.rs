//! Signing in with the browser, and staying signed in (MCP-6). It is the same standard way that
//! any other program connects, so no secret that lasts is ever typed or copied.

use crate::config::{self, Connection, Env, Lasting};
use crate::run::{Client, Failed, Result, misused, refused};
use crate::{PROGRAM, run};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn text<'a>(v: &'a Value, name: &str) -> Result<&'a str> {
    v[name]
        .as_str()
        .ok_or_else(|| misused(format!("The server's answer has no {name}. Is this the address of Plumbline?")))
}

fn ended() -> Failed {
    misused(format!("You are no longer signed in. Run `{PROGRAM} sign-in ADDRESS ORGANIZATION` again."))
}

/// What the server says about how to sign in to an organization.
fn server(client: &Client) -> Result<Value> {
    client.get(&format!("/.well-known/oauth-authorization-server/oauth/{}", client.to.org))
}

/// Takes what the server gave, in place of what was there.
fn take(to: &Connection, given: &Value) -> Result<Connection> {
    let lasting = Lasting {
        refresh: text(given, "refresh_token")?.into(),
        ends: now().saturating_add(given["expires_in"].as_u64().unwrap_or(0)),
    };
    Ok(Connection { token: text(given, "access_token")?.into(), lasting: Some(lasting), ..to.clone() })
}

/// Opens a page in the person's browser. If that does not work, they have the link.
fn open(env: Env, page: &str) {
    let (program, args): (String, &[&str]) = match env("BROWSER") {
        Some(b) => (b, &[]),
        None if cfg!(target_os = "macos") => ("open".into(), &[]),
        None if cfg!(windows) => ("rundll32".into(), &["url.dll,FileProtocolHandler"]),
        None => ("xdg-open".into(), &[]),
    };
    let mut c = std::process::Command::new(program);
    let quiet = std::process::Stdio::null;
    let _ = c.args(args).arg(page).stdin(quiet()).stdout(quiet()).stderr(quiet()).spawn();
}

/// Reads the address that a browser asks for, and what follows the question mark.
fn asked(stream: &TcpStream) -> Option<(String, BTreeMap<String, String>)> {
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let mut line = String::new();
    BufReader::new(stream.take(16_384)).read_line(&mut line).ok()?;
    let path = line.strip_prefix("GET ")?.split(' ').next()?;
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let pairs = query.split('&').filter_map(|p| p.split_once('='));
    Some((path.into(), pairs.map(|(k, v)| (k.into(), run::unescaped(v))).collect()))
}

fn page(mut stream: &TcpStream, status: &str, title: &str, words: &str) {
    let body = format!(
        "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><meta name=color-scheme content=\"light dark\"><title>{title}</title><body style=\"font:16px/1.5 system-ui;display:grid;place-content:center;min-height:90vh;margin:1rem\"><h1>{title}</h1><p>{words}</p>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\ncontent-type: text/html\r\ncontent-length: {}\r\nconnection: close\r\ncache-control: no-store\r\nreferrer-policy: no-referrer\r\n\r\n{body}",
        body.len()
    );
}

/// Waits for the person's answer, which their browser brings.
fn answer(at: &TcpListener, state: &str, issuer: &str) -> Result<String> {
    for stream in at.incoming() {
        let Ok(stream) = stream else { continue };
        // Browsers also ask for an icon, and anything else on this machine can knock here.
        match asked(&stream) {
            Some((path, with)) if path == "/" && with.get("state").is_some_and(|s| s == state) => {
                if with.get("iss").is_none_or(|i| i != issuer) {
                    page(&stream, "400 Bad Request", "Not signed in", "This answer came from another server.");
                    return Err(refused(
                        "The answer came from another server than the one you named, so it was not used.",
                    ));
                }
                if let Some(code) = with.get("code") {
                    page(&stream, "200 OK", "Signed in", "You can close this page and go back to the command line.");
                    return Ok(code.clone());
                }
                page(&stream, "200 OK", "Not signed in", "You can close this page.");
                return Err(refused("It was not allowed, so you are not signed in."));
            }
            _ => page(&stream, "404 Not Found", "Nothing here", "This page only waits for a sign-in."),
        }
    }
    Err(refused("Nothing came back from the browser."))
}

/// Signs in with the browser.
pub fn with_browser(env: Env, to: &Connection, err: &mut dyn Write) -> Result<Connection> {
    let client = Client::new(to.clone());
    let server = server(&client)?;
    let wrong = |e: std::io::Error| misused(format!("This machine does not let the browser answer: {e}"));
    let at = TcpListener::bind("127.0.0.1:0").map_err(wrong)?;
    let back = format!("http://127.0.0.1:{}/", at.local_addr().map_err(wrong)?.port());
    let (state, verifier) = (run::random()?, run::random()?);
    let challenge = run::base64url(&Sha256::digest(verifier.as_bytes()));
    let ask = [
        ("response_type", "code"),
        ("client_id", PROGRAM),
        ("redirect_uri", &back),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("scope", "manage"),
        ("state", &state),
    ];
    let ask: Vec<String> = ask.iter().map(|(k, v)| format!("{k}={}", run::escaped(v))).collect();
    let link = format!("{}?{}", text(&server, "authorization_endpoint")?, ask.join("&"));
    let _ = writeln!(
        err,
        "Decide in your browser what this may do:\n\n  {link}\n\nWaiting for your answer. Without a browser on this machine, use --with-token."
    );
    let _ = err.flush();
    open(env, &link);
    let code = answer(&at, &state, text(&server, "issuer")?)?;
    let form = [
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("client_id", PROGRAM),
        ("redirect_uri", &back),
        ("code_verifier", &verifier),
    ];
    take(to, &client.form(text(&server, "token_endpoint")?, &form)?)
}

/// What to use now. An access token that is about to end is replaced first. Several of these
/// programs can run at once, and a refresh token works once, so they take turns.
pub fn current(env: Env) -> Result<Client> {
    let to = config::load(env).map_err(misused)?;
    let fresh = |c: &Connection| c.lasting.as_ref().is_none_or(|l| now() + 60 < l.ends);
    if fresh(&to) {
        return Ok(Client::new(to));
    }
    let _turn = config::turn(env).map_err(misused)?;
    let to = config::load(env).map_err(misused)?;
    let Some(lasting) = to.lasting.clone().filter(|_| !fresh(&to)) else { return Ok(Client::new(to)) };
    let client = Client::new(to.clone());
    let form = [("grant_type", "refresh_token"), ("refresh_token", lasting.refresh.as_str()), ("client_id", PROGRAM)];
    let at = format!("{}/oauth/{}/token", to.url, to.org);
    // Once more if the answer got lost: the server expects that.
    let given = match client.form(&at, &form) {
        Err(Failed::Unreachable(_)) => client.form(&at, &form),
        other => other,
    };
    let to = match given {
        Ok(given) => take(&to, &given)?,
        Err(Failed::Refused(r)) if r["error"] == "invalid_grant" => return Err(ended()),
        Err(e) => return Err(e),
    };
    config::save(env, &to).map_err(misused)?;
    Ok(Client::new(to))
}

/// Tells the server that this connection is over, and forgets it.
pub fn out(env: Env) -> Result<bool> {
    let _turn = config::turn(env).map_err(misused)?;
    let to = config::saved(env);
    let told = to.lasting.as_ref().is_none_or(|l| {
        let at = format!("{}/oauth/{}/revoke", to.url, to.org);
        Client::new(to.clone()).form(&at, &[("token", &l.refresh), ("client_id", PROGRAM)]).is_ok()
    });
    config::forget(env).map_err(misused)?;
    Ok(told)
}
