//! Tickets without a connection (TKT-21). A copy of a team's tickets is kept in `.plumbline`, in the
//! folder where it was made. `--offline` reads and changes the copy with the usual commands. What was
//! changed is kept as a list of edits, and `offline sync` sends them and brings the copy up to date.

use crate::command::{self, How};
use crate::run::{Client, Failed, Result, hex, misused, refused};
use crate::{PROGRAM, show};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

/// As many edits as the server takes at once.
const AT_ONCE: usize = 500;
const FOLDER: &str = ".plumbline";
/// What works on a copy. Everything else needs a connection.
const WORKS: [&str; 7] = ["get", "list", "ready", "create", "update", "link", "unlink"];
const SENDS: [&str; 4] = ["tickets.create", "tickets.update", "tickets.link", "tickets.unlink"];

#[derive(Serialize, Deserialize)]
struct Sending {
    /// Asking again with the same key does it once, even if the first answer was lost.
    key: String,
    count: usize,
}
#[derive(Serialize, Deserialize)]
struct Copy {
    url: String,
    org: String,
    team: String,
    repository: Option<String>,
    /// How far the copy is up to date.
    position: u64,
    /// Where the edits already sent ended up. They are not changes by someone else.
    own: Vec<u64>,
    /// The first edits were sent, and no answer has come yet.
    sending: Option<Sending>,
    /// In the order they were made, as `tickets.sync` takes them.
    edits: Vec<Value>,
    /// What was refused, with the reason. Kept, so that nobody has to type it again.
    refused: Vec<Value>,
    tickets: BTreeMap<String, Value>,
    /// What the commands take, as the server said.
    inputs: BTreeMap<String, Value>,
}

/// The open copy. Another command waits until this one is done with it.
struct Held {
    path: PathBuf,
    _lock: File,
    copy: Copy,
}
fn wrong(path: &Path) -> impl Fn(std::io::Error) -> Failed {
    move |e| misused(format!("{}: {e}", path.display()))
}
fn lock(folder: &Path) -> Result<File> {
    let path = folder.join("lock");
    let f = File::create(&path).map_err(wrong(&path))?;
    f.lock().map_err(wrong(&path))?;
    Ok(f)
}
impl Held {
    /// The copy in this folder or the nearest one around it.
    fn open(from: &Path) -> Result<Self> {
        let folder = from.ancestors().map(|a| a.join(FOLDER)).find(|f| f.join("tickets.json").is_file());
        let folder = folder.ok_or_else(|| {
            misused(format!(
                "There is no copy of tickets here. While connected, run `{PROGRAM} offline start TEAM` in this folder."
            ))
        })?;
        let _lock = lock(&folder)?;
        let path = folder.join("tickets.json");
        let text = std::fs::read_to_string(&path).map_err(wrong(&path))?;
        let copy =
            serde_json::from_str(&text).map_err(|e| misused(format!("{} cannot be read: {e}", path.display())))?;
        Ok(Held { path, _lock, copy })
    }
    /// All of it or nothing, also if the machine stops halfway.
    fn save(&self) -> Result<()> {
        let new = self.path.with_extension("new");
        let text = serde_json::to_string(&self.copy).map_err(|e| misused(e.to_string()))?;
        let write = || {
            let mut f = File::create(&new)?;
            f.write_all(text.as_bytes())?;
            f.sync_all()?;
            crate::config::patiently(|| std::fs::rename(&new, &self.path))
        };
        write().map_err(wrong(&self.path))
    }
}

/// `plumbline offline …`
pub fn manage(words: &[&str], client: impl Fn() -> Result<Client>, here: &Path) -> Result<Value> {
    match words {
        ["start", team, rest @ ..] => {
            let repository = match rest {
                [] => None,
                ["--repository", r] => Some((*r).to_owned()),
                _ => return Err(misused(HELP)),
            };
            start(&client()?, team, repository, here)
        }
        ["sync"] => {
            let mut held = Held::open(here)?;
            sync(&client()?, &mut held)
        }
        ["status"] => {
            let c = Held::open(here)?.copy;
            Ok(json!({
                "team": c.team, "tickets": c.tickets.len(), "not_sent": c.edits.iter().map(said).collect::<Vec<_>>(),
                "refused": c.refused,
            }))
        }
        ["stop"] => {
            let held = Held::open(here)?;
            if !(held.copy.edits.is_empty() && held.copy.refused.is_empty()) {
                return Err(misused(format!(
                    "The copy has changes that Plumbline does not have. See them with `{PROGRAM} offline status`, and send them with `{PROGRAM} offline sync`. To throw them away, delete {}.",
                    held.path.display()
                )));
            }
            for name in ["tickets.json", ".gitignore"] {
                let path = held.path.with_file_name(name);
                std::fs::remove_file(&path).map_err(wrong(&path))?;
            }
            // Windows can keep a file that is open, and with it the folder.
            let path = held.path.with_file_name("lock");
            let _ = std::fs::remove_file(&path);
            drop(held);
            let _ = std::fs::remove_file(&path);
            // Stays if something else is in it.
            let _ = path.parent().map(std::fs::remove_dir);
            Ok(json!({ "stopped": true }))
        }
        _ => Err(misused(HELP)),
    }
}
pub const HELP: &str = "\
Tickets without a connection.

  plumbline offline start TEAM [--repository NAME]   Keep a copy of a team's tickets in this folder.
  plumbline --offline tickets ACTION                 Read or change the copy: get, list, ready, create, update, link, unlink.
  plumbline offline status                           What has not been sent yet.
  plumbline offline sync                             Send it, and bring the copy up to date.
  plumbline offline stop                             Remove the copy.
";

/// One line about an edit.
fn said(e: &Value) -> Value {
    let (what, inside) = e.as_object().and_then(|o| o.iter().next()).map_or(("", &Value::Null), |(k, v)| (k, v));
    let about = ["new", "change", "link"].iter().map(|k| &inside[*k]).find(|v| v.is_object());
    let mut about = about.cloned().unwrap_or_default();
    let ticket = inside["ticket"].as_str().or(about["ticket"].as_str()).unwrap_or_default().to_owned();
    if let Some(o) = about.as_object_mut() {
        o.remove("ticket");
    }
    json!({ "ticket": ticket, "edit": what, "says": about.to_string() })
}

fn start(client: &Client, team: &str, repository: Option<String>, here: &Path) -> Result<Value> {
    let folder = here.join(FOLDER);
    let path = folder.join("tickets.json");
    if path.exists() {
        return Err(misused(format!("There is a copy here already. Use `{PROGRAM} offline sync`.")));
    }
    let catalog = client.catalog()?;
    let ops = catalog["ops"].as_array().cloned().unwrap_or_default();
    let inputs = ops
        .iter()
        .filter_map(|o| Some((o["name"].as_str()?, &o["input"])))
        .filter(|(name, _)| SENDS.contains(name))
        .map(|(name, input)| (name.to_owned(), input.clone()))
        .collect();
    let mut copy = Copy {
        url: client.to.url.clone(),
        org: client.to.org.clone(),
        team: team.into(),
        repository,
        position: 0,
        own: vec![],
        sending: None,
        edits: vec![],
        refused: vec![],
        tickets: BTreeMap::new(),
        inputs,
    };
    all(client, &mut copy)?;
    std::fs::create_dir_all(&folder).map_err(wrong(&folder))?;
    // It is about this machine, and may hold what others may not read, so Git leaves it alone.
    let ignore = folder.join(".gitignore");
    std::fs::write(&ignore, "*\n").map_err(wrong(&ignore))?;
    let _lock = lock(&folder)?;
    let held = Held { path, _lock, copy };
    held.save()?;
    Ok(json!({ "tickets": held.copy.tickets.len(), "folder": folder.display().to_string() }))
}

/// `plumbline clone …`: a repository as Git clones it, with a copy of its tickets inside (ADM-8).
pub fn clone(words: &[&str], client: &Client, here: &Path) -> Result<Value> {
    let (names, team) = match words {
        [names @ .., "--team", team] => (names, Some(*team)),
        names => (names, None),
    };
    let (repository, to) = match names {
        [name] => (*name, *name),
        [name, to] => (*name, *to),
        _ => return Err(misused(CLONE)),
    };
    if [repository, to].iter().any(|w| w.starts_with('-')) {
        return Err(misused(CLONE));
    }
    let id = client.ask("code.repository", &json!({ "repo": repository }), &How::default())?["output"].take();
    let id = [&id["id"], &id["repo"]["id"]].into_iter().find_map(Value::as_str).unwrap_or(repository).to_owned();
    let team = match team {
        Some(t) => t.to_owned(),
        None => team_of(client, &id)?,
    };
    let folder = here.join(to);
    let to = &client.to;
    let secret = STANDARD.encode(format!("token:{}", to.token));
    // Given to Git this way, it is neither seen by other programs nor kept in the clone.
    let done = std::process::Command::new("git")
        .args(["clone", "--quiet", "--", &format!("{}/git/{}/{repository}.git", to.url, to.org)])
        .arg(&folder)
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", format!("http.{}/.extraHeader", to.url))
        .env("GIT_CONFIG_VALUE_0", format!("Authorization: Basic {secret}"))
        .env("GIT_TERMINAL_PROMPT", "0")
        .output();
    let done = done.map_err(|e| misused(format!("Git could not be started: {e}")))?;
    if !done.status.success() {
        return Err(misused(format!("Git could not clone it: {}", String::from_utf8_lossy(&done.stderr).trim())));
    }
    // Git asks this program from now on, so that a push from there works as well as the clone did, and
    // the token is still written down nowhere else.
    if let Ok(program) = std::env::current_exe() {
        let quoted = program.display().to_string().replace('\\', "/").replace('\'', "'\\''");
        let kept = std::process::Command::new("git")
            .arg("-C")
            .arg(&folder)
            .args(["config", "--local", &format!("credential.{}.helper", to.url)])
            .arg(format!("!'{quoted}' git-credential"))
            .output();
        if !kept.is_ok_and(|k| k.status.success()) {
            return Err(misused(
                "It is cloned, but Git could not be told how to sign in there. Give it an access token as the password.",
            ));
        }
    }
    start(client, &team, Some(id), &folder)
}
/// What Git gets when it asks how to sign in: nothing, if it is about another server.
pub fn credential(to: &crate::config::Connection, asked: &str) -> Option<String> {
    let of = |name: &str| asked.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('=')).unwrap_or_default();
    let is_here = to.url.split_once("://").is_some_and(|(protocol, rest)| {
        protocol == of("protocol") && rest.split('/').next().is_some_and(|host| host == of("host"))
    });
    (is_here && !to.token.is_empty()).then(|| format!("username=token\npassword={}\n", to.token))
}
/// The only team there is, or the only one with tickets for this repository.
fn team_of(client: &Client, repository: &str) -> Result<String> {
    let teams = client.ask("access.teams", &json!({}), &How::default())?["output"]["items"].take();
    let name = |t: &Value| t["scope"].as_str().and_then(|s| s.strip_prefix("team:")).map(ToOwned::to_owned);
    let teams = teams.as_array().cloned().unwrap_or_default();
    let all: Vec<String> = teams.iter().filter_map(name).collect();
    if let [one] = all.as_slice() {
        return Ok(one.clone());
    }
    let mut with = Vec::new();
    for t in &all {
        let asked = json!({ "team": t, "repository": repository });
        let found = client.ask("tickets.pull", &asked, &How::default())?["output"]["tickets"].take();
        if found.as_array().is_some_and(|f| !f.is_empty()) {
            with.push(t.clone());
        }
    }
    match with.as_slice() {
        [one] => Ok(one.clone()),
        // Of several, the one whose tickets they can work on.
        many if many.iter().filter(|t| writes(&teams, t)).count() == 1 => {
            Ok(many.iter().find(|t| writes(&teams, t)).cloned().unwrap_or_default())
        }
        [] => Err(misused("No team has tickets for this repository yet. Say which one with `--team TEAM`.")),
        many => Err(misused(format!(
            "Several teams have tickets for this repository: {}. Say which one with `--team TEAM`.",
            many.join(", ")
        ))),
    }
}
fn writes(teams: &[Value], team: &str) -> bool {
    let at = format!("team:{team}");
    teams.iter().any(|t| t["scope"] == at.as_str() && t["access"] != "read")
}
const CLONE: &str = "\
  plumbline clone REPOSITORY [FOLDER] [--team TEAM]   Clone a repository with Git, with a copy of its tickets inside.
";

fn asked(copy: &Copy) -> Map<String, Value> {
    let mut i = Map::from_iter([("team".to_owned(), json!(copy.team))]);
    if let Some(r) = &copy.repository {
        i.insert("repository".into(), json!(r));
    }
    i
}
fn keep(copy: &mut Copy, pulled: &Value) {
    for t in pulled["tickets"].as_array().into_iter().flatten() {
        if let Some(id) = t["ticket"]["id"].as_str() {
            copy.tickets.insert(id.into(), t.clone());
        }
    }
    for id in pulled["gone"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        copy.tickets.remove(id);
    }
}
/// Every ticket, a page at a time. What changes meanwhile comes with the next `latest`.
fn all(client: &Client, copy: &mut Copy) -> Result<()> {
    let mut i = asked(copy);
    let mut position = None;
    loop {
        let page = client.ask("tickets.pull", &i.clone().into(), &How::default())?["output"].take();
        position = position.or(page["position"].as_u64());
        keep(copy, &page);
        let Some(next) = page["next"].as_str() else { break };
        i.insert("after".into(), json!(next));
    }
    copy.position = position.unwrap_or_default();
    latest(client, copy)
}
fn latest(client: &Client, copy: &mut Copy) -> Result<()> {
    loop {
        let mut i = asked(copy);
        i.insert("since".into(), json!(copy.position));
        let page = client.ask("tickets.pull", &i.into(), &How::default())?["output"].take();
        keep(copy, &page);
        copy.position = page["position"].as_u64().unwrap_or(copy.position);
        if page["next"].is_null() {
            return Ok(());
        }
    }
}

fn sync(client: &Client, held: &mut Held) -> Result<Value> {
    if (&client.to.url, &client.to.org) != (&held.copy.url, &held.copy.org) {
        let c = &held.copy;
        return Err(misused(format!("This copy is of {} at {}, and you are connected elsewhere.", c.org, c.url)));
    }
    let (mut taken, mut conflicts, mut refusals) = (0, Vec::new(), 0);
    while !held.copy.edits.is_empty() {
        if held.copy.sending.is_none() {
            let key = random(32)?;
            held.copy.sending = Some(Sending { key, count: held.copy.edits.len().min(AT_ONCE) });
            held.save()?;
        }
        let c = &held.copy;
        let Some(Sending { key, count }) = &c.sending else { break };
        let (key, count) = (key.clone(), *count);
        let batch = c.edits.get(..count).unwrap_or(&c.edits).to_vec();
        let input = json!({ "position": c.position, "own": c.own, "edits": batch });
        let answer = match client.ask("tickets.sync", &input, &How { key: Some(key), ..How::default() }) {
            // Nothing of it was done, so it can be sent anew once the reason is gone.
            Err(Failed::Refused(r)) => {
                held.copy.sending = None;
                held.save()?;
                return Err(Failed::Refused(r));
            }
            other => other?,
        };
        let out = &answer["output"];
        taken += out["taken"].as_u64().unwrap_or(0);
        conflicts.extend(out["conflicts"].as_array().into_iter().flatten().map(|c| {
            json!({ "id": c["id"], "ticket": c["ticket"], "field": c["field"], "yours": c["theirs"].to_string(), "why": c["why"] })
        }));
        for r in out["refused"].as_array().into_iter().flatten() {
            let edit = r[0].as_u64().and_then(|n| batch.get(usize::try_from(n).ok()?.checked_sub(1)?));
            let mut line = edit.map(said).unwrap_or_default();
            line["why"] = r[1].clone();
            held.copy.refused.push(line);
            refusals += 1;
        }
        held.copy.own.extend(answer["seq"].as_u64());
        held.copy.edits.drain(..batch.len());
        held.copy.sending = None;
        held.save()?;
    }
    latest(client, &mut held.copy)?;
    held.copy.own.clear();
    held.save()?;
    let mut out = json!({ "sent": taken, "tickets": held.copy.tickets.len() });
    if !conflicts.is_empty() {
        out["conflicts"] = conflicts.into();
        out["next"] = json!(format!(
            "Decide each with `{PROGRAM} tickets settle-conflict ID --take`, or `--take=false` to keep what the ticket says now."
        ));
    }
    if refusals > 0 {
        out["refused"] = held.copy.refused.iter().rev().take(refusals).rev().cloned().collect();
    }
    Ok(out)
}

fn random(length: usize) -> Result<String> {
    let mut bytes = vec![0; length / 2];
    getrandom::fill(&mut bytes).map_err(|e| misused(e.to_string()))?;
    Ok(hex(&bytes))
}

/// `plumbline --offline tickets …`
pub fn carry_out(args: &[String], given: &Value, how: &mut How, here: &Path) -> Result<Value> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let action = match words.as_slice() {
        ["tickets", action, ..] if WORKS.contains(action) => *action,
        _ => {
            return Err(misused(format!(
                "Only tickets can be used offline, with {}. Everything else needs a connection.",
                WORKS.join(", ")
            )));
        }
    };
    let mut held = Held::open(here)?;
    let own = json!({
        "get": { "properties": { "ticket": { "type": "string" } }, "required": ["ticket"] },
        "list": { "properties": { "team": { "type": "string" }, "closed": { "type": "boolean" }, "text": { "type": "string" } } },
        "ready": { "properties": { "team": { "type": "string" } } },
    });
    let schema = held.copy.inputs.get(&format!("tickets.{action}")).unwrap_or(&own[action]).clone();
    let mut no_input = || Err("--input - cannot be used offline.".to_owned());
    let (mut input, _) =
        command::read(args.get(2..).unwrap_or_default(), &schema, how, &mut no_input).map_err(misused)?;
    if let (Some(i), Some(g)) = (input.as_object_mut(), given.as_object()) {
        i.extend(g.clone());
    }
    if how.help {
        return Err(misused(format!("{HELP}\nWhat an action takes: {PROGRAM} tickets {action} --help")));
    }
    let view = view(&held.copy);
    if let Some(team) = input["team"].as_str().filter(|t| *t != held.copy.team) {
        return Err(misused(format!("This copy has the tickets of {}, and not of {team}.", held.copy.team)));
    }
    for f in command::needed(&schema).into_iter().filter(|f| *f != "team") {
        if input[f].is_null() {
            return Err(misused(format!("{} is missing.", command::option(f))));
        }
    }
    let known = |id: &Value| {
        let id = id.as_str().unwrap_or_default();
        view.get(id).ok_or_else(|| refused(format!("There is no ticket {id} in this copy.")))
    };
    let closed = |t: &Value| ["done", "cancelled", "duplicate"].contains(&t["category"].as_str().unwrap_or_default());
    let edit = match action {
        "get" => return known(&input["ticket"]).cloned(),
        "list" => {
            let words = input["text"].as_str().unwrap_or_default().to_lowercase();
            let wanted = |t: &Value| {
                closed(t) == (input["closed"] == true)
                    && format!("{} {}", t["title"], t["description"]).to_lowercase().contains(&words)
            };
            return Ok(brief(view.values().filter(|c| wanted(&c["ticket"]))));
        }
        "ready" => {
            let now =
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
            let is_ready = |c: &&Value| {
                let t = &c["ticket"];
                t["category"] == "not_started"
                    && t["hold"].is_null()
                    && t["waiting"] != true
                    && u128::from(t["later"].as_u64().unwrap_or(0)) <= now
            };
            return Ok(brief(view.values().filter(is_ready)));
        }
        "create" => {
            input["team"] = json!(held.copy.team);
            for other in input["blocked_by"].as_array().into_iter().flatten().chain(input.get("parent")) {
                known(other)?;
            }
            // As long as the ones made by the server, so that two people never make the same.
            json!({ "create": { "ticket": random(16)?, "new": input } })
        }
        "update" => {
            known(&input["ticket"])?;
            json!({ "update": { "change": input } })
        }
        _ => {
            known(&input["ticket"])?;
            let kind = input["kind"].as_str().unwrap_or_default();
            if !["blocked_by", "child_of", "related_to", "found_while", "replaces"].contains(&kind) {
                return Err(refused(format!("A link of the kind {kind} needs a connection.")));
            }
            known(&input["other"])?;
            json!({ action: { "link": input } })
        }
    };
    let ticket = ["/create/ticket", "/update/change/ticket", "/link/link/ticket", "/unlink/link/ticket"];
    let id = ticket.iter().find_map(|p| edit.pointer(p)?.as_str()).unwrap_or_default().to_owned();
    if !how.preview {
        held.copy.edits.push(edit);
        held.save()?;
        return Ok(self::view(&held.copy).remove(&id).unwrap_or_default());
    }
    held.copy.edits.push(edit);
    Ok(self::view(&held.copy).remove(&id).unwrap_or_default())
}

fn brief<'a>(of: impl Iterator<Item = &'a Value>) -> Value {
    let mut all: Vec<&Value> = of.collect();
    all.sort_by_key(|c| (c["ticket"]["priority"].as_u64(), c["ticket"]["created_seq"].as_u64().unwrap_or(u64::MAX)));
    let line = |c: &&Value| {
        let t = &c["ticket"];
        json!({
            "id": t["id"], "title": t["title"], "status": t["status"], "priority": t["priority"],
            "labels": t["labels"], "assignee": t["assignee"], "waiting": t["waiting"], "not_sent": c["not_sent"],
        })
    };
    all.iter().map(line).collect()
}

/// The tickets with the edits made to them.
fn view(copy: &Copy) -> BTreeMap<String, Value> {
    let mut all = copy.tickets.clone();
    let mut linked = false;
    for e in &copy.edits {
        let Some((what, e)) = e.as_object().and_then(|o| o.iter().next()) else { continue };
        let id = ["/ticket", "/change/ticket", "/link/ticket"].iter().find_map(|p| e.pointer(p)?.as_str());
        let Some(id) = id else { continue };
        if what == "create" {
            let new = &e["new"];
            let status = if new["backlog"] == true { "backlog" } else { "not_started" };
            let mut t = json!({
                "id": id, "team": copy.team, "title": "", "description": "", "type": "task", "category": status,
                "status": status, "priority": 2, "labels": [], "criteria": [], "waiting": false, "parent": new["parent"],
            });
            change(&mut t, new);
            all.insert(id.into(), json!({ "ticket": t, "blocked_by": new["blocked_by"].as_array().cloned().unwrap_or_default(), "relations": [] }));
            linked = true;
        }
        let Some(c) = all.get_mut(id) else { continue };
        c["not_sent"] = json!(true);
        if what == "update" {
            change(&mut c["ticket"], &e["change"]);
        }
        if what == "link" || what == "unlink" {
            linked = true;
            let (kind, other) = (&e["link"]["kind"], &e["link"]["other"]);
            let (list, one) = match kind.as_str() {
                Some("child_of") => {
                    c["ticket"]["parent"] = if what == "link" { other.clone() } else { Value::Null };
                    continue;
                }
                Some("blocked_by") => (&mut c["blocked_by"], other.clone()),
                _ => (&mut c["relations"], json!([kind, other])),
            };
            if let Some(list) = list.as_array_mut() {
                list.retain(|o| *o != one);
                if what == "link" {
                    list.push(one);
                }
            }
        }
    }
    if linked {
        waits(&mut all);
    }
    all
}
fn change(t: &mut Value, by: &Value) {
    for (field, v) in by.as_object().into_iter().flatten() {
        match field.as_str() {
            "ticket" | "clear" | "blocked_by" | "backlog" | "unrelated" => {}
            "fields" => {
                for (k, v) in v.as_object().into_iter().flatten() {
                    t["fields"][k] = v.clone();
                }
            }
            "criteria" => t["criteria"] = v.as_array().into_iter().flatten().map(|c| json!({ "text": c })).collect(),
            _ => t[field] = v.clone(),
        }
    }
    for field in by["clear"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        t[field] = Value::Null;
    }
}
/// Works out again which tickets wait, after links were changed here. A ticket waits on what it is
/// blocked by, on its parts, and on whatever its parents wait on. What is not in the copy counts as
/// finished unless the server said that the ticket waits.
fn waits(all: &mut BTreeMap<String, Value>) {
    let open = |c: Option<&Value>| {
        c.is_some_and(|c| {
            !["done", "cancelled", "duplicate"].contains(&c["ticket"]["category"].as_str().unwrap_or("done"))
        })
    };
    let mut waiting = BTreeMap::new();
    for (id, c) in all.iter() {
        let unknown = |c: &Value| {
            c["blocked_by"].as_array().into_iter().flatten().any(|b| !b.as_str().is_some_and(|b| all.contains_key(b)))
        };
        let is_blocked = |c: &Value| {
            c["blocked_by"].as_array().into_iter().flatten().any(|b| open(b.as_str().and_then(|b| all.get(b))))
        };
        let parts = all.values().any(|p| p["ticket"]["parent"] == id.as_str() && open(Some(p)));
        let (mut now, mut at, mut steps) = (parts || is_blocked(c), c, 0);
        while let Some(parent) = at["ticket"]["parent"].as_str().and_then(|p| all.get(p)) {
            now |= is_blocked(parent);
            (at, steps) = (parent, steps + 1);
            // A circle made here is for the server to hold back.
            if steps > 100 {
                break;
            }
        }
        waiting.insert(id.clone(), now || (unknown(c) && c["ticket"]["waiting"] == true));
    }
    for (id, w) in waiting {
        if let Some(c) = all.get_mut(&id) {
            c["ticket"]["waiting"] = json!(w);
        }
    }
}

/// An answer about the copy, for a person or a program.
pub fn shown(answer: &Value, how: &How) -> Result<String> {
    if let Some(path) = &how.only {
        let found = show::only(answer, path);
        // `tickets create` answers with the ticket itself when there is a connection.
        let found = found.or_else(|| show::only(&answer["ticket"], path));
        return found
            .map(|f| format!("{f}\n"))
            .ok_or_else(|| misused(format!("The answer has no {path}. It is: {answer}")));
    }
    Ok(if how.json { format!("{answer}\n") } else { show::answer(answer) })
}
