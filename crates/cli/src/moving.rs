//! Work with an agent that moves between this folder and Plumbline (FAC-38). Everything that is sent is shown
//! first, without the credentials that can be recognized, and is sent only after a yes.

use crate::command::How;
use crate::run::{Io, Result, misused};
use crate::sign_in;
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

const SEND: &str = "\
Lets an agent there go on with work that you began with an agent here.

  plumbline send-work FILE --to AGENT --place PLACE [--next TEXT] [--ticket ID] [--plan FILE] [--yes]

  FILE      The conversation: a session file of Claude Code (~/.claude/projects/…/….jsonl), or any text.
  --to      The agent there, by name.
  --place   The team or repository that it is work for, such as team:core.
  --next    What is to be done next.
  --ticket  The ticket it is for. The hold on it goes along.
  --plan    A file with one step on each line. Those that begin with [x] are done.
  --yes     Send it without asking. Nothing starts before you accept it in Plumbline.

If this folder is a Git repository, the branch you are on goes along. Push it first.
";
const TAKE: &str = "\
Goes on here with the work of an agent there. That agent stops, and you hold its ticket.

  plumbline take-work RUN [--save FILE] [--yes]
";
/// As much of a conversation as the server takes, in bytes.
const LONGEST: usize = 100_000;

type Options<'a> = Vec<(&'a str, &'a str)>;
/// The words by themselves, the options with their values, and whether `--yes` is there.
fn options<'a>(args: &'a [String], known: &[&str], help: &str) -> Result<(Vec<&'a str>, Options<'a>, bool)> {
    let (mut words, mut given, mut yes) = (Vec::new(), Vec::new(), false);
    let mut args = args.iter().map(String::as_str);
    while let Some(a) = args.next() {
        match a {
            "--yes" => yes = true,
            a if known.contains(&a) => given.push((a, args.next().ok_or_else(|| misused(help))?)),
            a if a.starts_with('-') => return Err(misused(help)),
            a => words.push(a),
        }
    }
    Ok((words, given, yes))
}
fn file(here: &Path, name: &str) -> Result<String> {
    let read = std::fs::read(here.join(name)).map_err(|e| misused(format!("{name} cannot be read: {e}")))?;
    Ok(String::from_utf8_lossy(&read).into_owned())
}
fn git(here: &Path, args: &[&str]) -> Option<String> {
    let o = Command::new("git").args(args).current_dir(here).output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&o.stdout).trim().to_owned()).filter(|t| !t.is_empty())
}
/// The branch that this folder is on, if its code is kept there: the repository as the server calls it.
fn changes(here: &Path, url: &str, org: &str) -> Option<Value> {
    let remote = git(here, &["remote", "get-url", "origin"])?;
    let after = |s: &str| s.split_once("://").map_or(s, |x| x.1).rsplit('@').next().unwrap_or_default().to_owned();
    let repo = after(&remote).strip_prefix(&format!("{}/git/{org}/", after(url)))?.trim_end_matches(".git").to_owned();
    let branch = git(here, &["branch", "--show-current"])?;
    Some(json!({ "repo": repo, "branch": branch, "commit": git(here, &["rev-parse", "HEAD"])? }))
}

/// What people and programs said, and the plan if there is one.
fn conversation(text: &str) -> (Vec<Value>, Vec<Value>) {
    let lines: Vec<Value> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    if !lines.iter().any(|l| l["message"]["content"].is_string() || l["message"]["content"].is_array()) {
        return (vec![json!({ "by": "person", "text": text })], vec![]);
    }
    let (mut said, mut plan) = (Vec::new(), Vec::new());
    for l in lines.iter().filter(|l| l["isMeta"] != true && l["isSidechain"] != true) {
        let who = if l["type"] == "assistant" { "agent" } else { "person" };
        if l["type"] != "assistant" && l["type"] != "user" {
            continue;
        }
        let mut say = |by: &str, text: String| {
            if !text.trim().is_empty() {
                said.push(json!({ "by": by, "text": text }));
            }
        };
        let content = &l["message"]["content"];
        if let Some(t) = content.as_str() {
            say(who, t.into());
        }
        for b in content.as_array().into_iter().flatten() {
            match b["type"].as_str().unwrap_or_default() {
                "text" => say(who, words(&b["text"])),
                "tool_result" => say("tool", words(&b["content"])),
                "tool_use" => {
                    if let Some(all) = b["input"]["todos"].as_array() {
                        let step = |t: &Value| json!({ "text": t["content"], "done": t["status"] == "completed" });
                        plan = all.iter().filter(|t| t["content"].is_string()).map(step).collect();
                    } else {
                        say(who, format!("{} {}", b["name"].as_str().unwrap_or_default(), b["input"]));
                    }
                }
                _ => {}
            }
        }
    }
    (said, plan)
}
fn words(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(all) => all.iter().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}
/// Every text without what can be recognized as a credential, and how many there were.
fn cleaned(v: &mut Value) -> u64 {
    match v {
        Value::String(s) => {
            let (text, n) = secrets::without(s);
            *s = text;
            n
        }
        Value::Array(all) => all.iter_mut().map(cleaned).sum(),
        Value::Object(o) => o.values_mut().map(cleaned).sum(),
        _ => 0,
    }
}

/// All of it, for people to read.
fn shown(w: &Value) -> String {
    let mut out = String::new();
    for m in w["conversation"].as_array().into_iter().flatten() {
        let by = match m["by"].as_str() {
            Some("agent") => "Agent",
            Some("tool") => "Result of a tool",
            _ => "Person",
        };
        out += &format!("{by}:\n{}\n\n", m["text"].as_str().unwrap_or_default().trim());
    }
    let steps: Vec<_> = w["plan"].as_array().into_iter().flatten().collect();
    if !steps.is_empty() {
        out += "Plan:\n";
        for s in steps {
            out += &format!(
                "- [{}] {}\n",
                if s["done"] == true { "x" } else { " " },
                s["text"].as_str().unwrap_or_default()
            );
        }
        out.push('\n');
    }
    for c in w["changes"].as_array().into_iter().flatten() {
        let part = |name: &str| c[name].as_str().unwrap_or_default().to_owned();
        out += &format!("Changes: branch {} of {}, at {}\n", part("branch"), part("repo"), part("commit"));
    }
    if let Some(t) = w["ticket"].as_str() {
        out += &format!("Ticket: {t}\n");
    }
    if let Some(n) = w["next"].as_str().filter(|n| !n.is_empty()) {
        out += &format!("Next: {n}\n");
    }
    out
}
fn agreed(io: &mut Io, question: &str, yes: bool) -> Result<bool> {
    if yes {
        return Ok(true);
    }
    let _ = write!(io.err, "{question} [y/N] ");
    let _ = io.err.flush();
    let mut line = String::new();
    io.input.read_line(&mut line).map_err(|e| misused(e.to_string()))?;
    Ok(matches!(line.trim(), "y" | "Y" | "yes"))
}
fn left(n: u64) -> String {
    if n == 0 { String::new() } else { format!("Credentials that were left out: {n}\n") }
}

pub(crate) fn send(args: &[String], io: &mut Io, here: &Path) -> Result<()> {
    let (words, given, yes) = options(args, &["--to", "--place", "--next", "--ticket", "--plan"], SEND)?;
    let get = |name: &str| given.iter().find(|g| g.0 == name).map(|g| g.1);
    let ([from], Some(to), Some(place)) = (words.as_slice(), get("--to"), get("--place")) else {
        return Err(misused(SEND));
    };
    let (said, mut plan) = conversation(&file(here, from)?);
    if let Some(p) = get("--plan") {
        let step = |l: &str| {
            let l = l.trim().trim_start_matches(['-', '*']).trim();
            let open = l.strip_prefix("[ ]").unwrap_or(l);
            l.strip_prefix("[x]")
                .map_or_else(|| json!({ "text": open.trim() }), |l| json!({ "text": l.trim(), "done": true }))
        };
        plan = file(here, p)?.lines().filter(|l| !l.trim().is_empty()).map(step).collect();
    }
    let mut size = 0;
    let fits = said.iter().rev().take_while(|m| {
        size += m["text"].as_str().map_or(0, str::len) + 20;
        size <= LONGEST
    });
    let fits = fits.count();
    let older = said.len() - fits;
    let client = sign_in::current(io.env)?;
    let changes: Vec<Value> = changes(here, &client.to.url, &client.to.org).into_iter().collect();
    let mut work = json!({
        "next": get("--next").unwrap_or_default(), "conversation": said[older..], "plan": plan,
        "changes": changes, "ticket": get("--ticket"),
    });
    let n = cleaned(&mut work);
    let _ = writeln!(io.out, "This would be sent to {to}, for {place}:\n\n{}{}", shown(&work), left(n));
    if older > 0 {
        let _ = writeln!(io.out, "The conversation is long, so its first {older} parts stay here.");
    }
    if git(here, &["status", "--porcelain"]).is_some() {
        let _ = writeln!(io.out, "Changes that you did not commit stay here.");
    }
    if !agreed(io, "Send exactly this?", yes)? {
        let _ = writeln!(io.out, "Nothing was sent.");
        return Ok(());
    }
    let sent = client.ask("moves.send", &json!({ "agent": to, "place": place, "work": work }), &How::default())?;
    let id = sent["output"]["id"].as_str().unwrap_or_default();
    let _ = writeln!(io.out, "Sent. Nothing starts before you accept it here:\n{}/agents/moved/{id}", client.to.url);
    Ok(())
}

pub(crate) fn take(args: &[String], io: &mut Io, here: &Path) -> Result<()> {
    let (words, given, yes) = options(args, &["--save"], TAKE)?;
    let [run] = words.as_slice() else { return Err(misused(TAKE)) };
    let client = sign_in::current(io.env)?;
    let found = client.ask("moves.look", &json!({ "run": run }), &How::default())?["output"].clone();
    let text = shown(&found["work"]);
    let _ = writeln!(
        io.out,
        "You would get this:\n\n{text}{}",
        left(found["left"]["credentials"].as_u64().unwrap_or_default())
    );
    let _ = writeln!(io.out, "What the agent changed and did not push stays there and is lost.");
    if !agreed(io, "Stop the agent and take this?", yes)? {
        let _ = writeln!(io.out, "Nothing was changed.");
        return Ok(());
    }
    client.ask("moves.take", &json!({ "run": run, "digest": found["digest"] }), &How::default())?;
    let name = given.first().map_or_else(|| format!("work-{run}.md"), |g| g.1.to_owned());
    std::fs::write(here.join(&name), text)
        .map_err(|e| misused(format!("It is yours now, but {name} cannot be written: {e}")))?;
    let _ = writeln!(io.out, "It is yours now. The conversation is in {name}. Give that to your agent to go on.");
    for c in found["work"]["changes"].as_array().into_iter().flatten() {
        let _ = writeln!(
            io.out,
            "Get the changes with: git fetch origin && git switch {}",
            c["branch"].as_str().unwrap_or_default()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_of_claude_code_is_read() {
        let lines = [
            json!({ "type": "summary", "summary": "x" }),
            json!({ "type": "user", "message": { "role": "user", "content": "Sort it." } }),
            json!({ "type": "assistant", "message": { "content": [
                { "type": "thinking", "thinking": "hm" }, { "type": "text", "text": "I will." },
                { "type": "tool_use", "name": "TodoWrite", "input": { "todos": [{ "content": "Sort", "status": "completed" }, { "content": "Test", "status": "pending" }] } },
                { "type": "tool_use", "name": "Bash", "input": { "command": "ls" } },
            ] } }),
            json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "content": [{ "type": "text", "text": "a.txt" }] }] } }),
            json!({ "type": "user", "isSidechain": true, "message": { "content": "for a helper" } }),
        ];
        let text = lines.map(|l| l.to_string()).join("\n");
        let (said, plan) = conversation(&text);
        let all: Vec<_> = said.iter().map(|m| (m["by"].as_str().unwrap(), m["text"].as_str().unwrap())).collect();
        assert_eq!(
            all,
            [("person", "Sort it."), ("agent", "I will."), ("agent", "Bash {\"command\":\"ls\"}"), ("tool", "a.txt")]
        );
        assert_eq!(json!(plan), json!([{ "text": "Sort", "done": true }, { "text": "Test", "done": false }]));
        assert_eq!(conversation("Only words.").0, [json!({ "by": "person", "text": "Only words." })]);
    }
}
