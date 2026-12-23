//! The reference in `docs/reference`: one page for each area, from the registry, with the
//! examples its guide uses (QUAL-13).

use app::Registry;
use cli::command;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::Path;

const TOP: &str = "<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->\n";

/// Lines of the examples in all guides, by the operation they use.
fn examples() -> BTreeMap<String, Vec<String>> {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, text) in docs::PAGES.iter().filter(|(n, _)| n.starts_with("guide/")) {
        for block in text.split("```sh\n").skip(1).filter_map(|b| b.split("\n```").next()) {
            for line in block.lines() {
                let Some(rest) = line.split_once("plumbline ").map(|(_, r)| r) else { continue };
                let mut words = rest.split([' ', ')']).filter(|w| !w.starts_with("--"));
                if let (Some(area), Some(action)) = (words.next(), words.next()) {
                    let all = found.entry(format!("{area}.{}", action.replace('-', "_"))).or_default();
                    // An area's own guide comes first, and a few are enough.
                    let at = if *name == format!("guide/{area}") { 0 } else { all.len() };
                    if !all.iter().any(|l| l == line) {
                        all.insert(at.min(all.len()), line.to_owned());
                    }
                }
            }
        }
    }
    found
}

fn cell(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").replace('|', "\\|")
}

/// What an operation takes or answers, field by field.
fn fields(schema: &Value, out: &mut String) {
    let Some(all) = schema["properties"].as_object().filter(|p| !p.is_empty()) else { return };
    let needed = command::needed(schema);
    out.push_str("| Field | Value | |\n|---|---|---|\n");
    for (f, s) in all {
        let about = plain(&cell(s["description"].as_str().unwrap_or_default()));
        let optional = if needed.contains(&f.as_str()) { "" } else { "Optional. " };
        let _ =
            writeln!(out, "| `{f}` | {} | {} |", cell(&command::takes(schema, s)), format!("{optional}{about}").trim());
    }
    out.push('\n');
}

/// Without the requirement numbers that are there for whoever reads the code.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(" (") {
        out.push_str(before);
        let (inside, left) = after.split_once(')').unwrap_or((after, ""));
        let number = |w: &str| {
            let (area, n) = w.trim().split_once('-').unwrap_or(("", ""));
            !area.is_empty() && area.bytes().all(|b| b.is_ascii_uppercase()) && n.parse::<u32>().is_ok()
        };
        if inside.split(',').all(number) {
            rest = left;
        } else {
            out.push_str(" (");
            rest = after;
        }
    }
    out + rest
}

/// Where in `web/src` each operation is used. The name is checked by the TypeScript compiler, so
/// a mention is a use.
fn on_screen(dir: &Path, place: &str, r: &Registry, found: &mut BTreeMap<&'static str, BTreeSet<String>>) {
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (path, name) = (f.path(), f.file_name().to_string_lossy().into_owned());
        if path.is_dir() && name == "api" {
            // It carries requests, and shows nothing.
        } else if path.is_dir() {
            // `areas/tickets` is the tickets area; `help` and `shell` are themselves.
            let inner = if name == "areas" || !place.is_empty() { place.to_owned() } else { name.clone() };
            let inner = if dir.ends_with("areas") { name } else { inner };
            on_screen(&path, &inner, r, found);
        } else if (name.ends_with(".ts") || name.ends_with(".tsx")) && !name.contains(".gen.") {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            for op in r.ops.keys() {
                if text.contains(&format!("\"{op}\"")) {
                    found.entry(op).or_default().insert(place.to_owned());
                }
            }
        }
    }
}

/// The parity page (MCP-2).
fn parity(r: &Registry) -> String {
    let mut found = BTreeMap::new();
    on_screen(&crate::root().join("web/src"), "", r, &mut found);
    let mut out = format!(
        "{TOP}# What agents can do\n\nEverything on screen has a counterpart for agents, with the same rules and the same result. This page lists each one, and is made from the product itself.\n\n{} views and actions. {} are on screen, and each has an MCP tool, a command, and an API request. The screen can use nothing else, so there are no gaps. The checks refuse a change that would make one.\n",
        r.ops.len(),
        found.len()
    );
    let mut area = "";
    for op in r.ops.values() {
        let own = op.name.split('.').next().unwrap_or_default();
        if own != area {
            area = own;
            let _ =
                write!(out, "\n## {area}\n\n| View or action | On screen | MCP | Command line |\n|---|---|---|---|\n");
        }
        let places = found.get(op.name).map_or("Not on screen".into(), |p| {
            let named =
                |p: &String| if matches!(p.as_str(), "" | "ui" | "shell") { "everywhere".into() } else { p.clone() };
            p.iter().map(named).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(", ")
        });
        let _ = writeln!(
            out,
            "| {} | {places} | `{}` | `plumbline {}` |",
            op.title,
            op.name.replace('.', "_"),
            command::words(op.name)
        );
    }
    out.push_str("\n## Left to a person\n\nAn agent cannot do these. It is told what is needed and given a link for the person.\n\n- Enter or set up a person's own sign-in: a password, passkey, or second factor.\n- See the value of a new access token. Whoever creates a token makes its secret, and Plumbline never has it.\n");
    for op in r.ops.values().filter(|o| o.needs_person) {
        let _ = writeln!(out, "- {}. {}", op.title, op.about);
    }
    out.push_str("- Confirm what a policy reserves for a person.\n\n## Addresses that are not operations\n\n| Address | What it is | What an agent uses |\n|---|---|---|\n");
    for d in server::http::doors() {
        let _ = writeln!(out, "| `{}` | {} | {} |", d.path, d.what, d.instead);
    }
    out
}

pub fn pages(r: &Registry) -> Vec<(String, String)> {
    let examples = examples();
    let mut areas: BTreeMap<&str, String> = BTreeMap::new();
    for op in r.ops.values() {
        let area = op.name.split('.').next().unwrap_or_default();
        let page = areas.entry(area).or_insert_with(|| {
            let guide = if docs::PAGES.iter().any(|(p, _)| *p == format!("guide/{area}")) {
                format!(" [The guide](../guide/{area}.md) explains how it fits together.")
            } else {
                String::new()
            };
            format!("{TOP}# Reference: {area}\n\nEverything that can be done with {area}.{guide}\n")
        });
        let (input, output) = (Value::from(op.input.clone()), Value::from(op.output.clone()));
        let _ = write!(page, "\n## {}\n\n{}\n\n", op.title, op.about);
        for (is, says) in [
            (op.is_query(), "Changes nothing."),
            (op.destructive, "Has consequences that are hard to undo. Preview it first."),
            (op.needs_person, "A person has to confirm it with their own sign-in."),
            (!server::promise::is_promised(op.name), "Not settled yet: it can still change without notice."),
        ] {
            if is {
                let _ = write!(page, "{says}\n\n");
            }
        }
        let _ = write!(
            page,
            "| Through | Call |\n|---|---|\n| MCP | `{}` |\n| Command line | `plumbline {}` |\n| API | `POST /api/v1/ORGANIZATION/{}` |\n\n",
            op.name.replace('.', "_"),
            command::words(op.name),
            op.name
        );
        if input["properties"].as_object().is_some_and(|p| !p.is_empty()) {
            page.push_str("It takes:\n\n");
            fields(&input, page);
        }
        if output["properties"].as_object().is_some_and(|p| !p.is_empty()) {
            page.push_str("It answers:\n\n");
            fields(&output, page);
        }
        if let Some(lines) = examples.get(op.name) {
            let some: Vec<&str> = lines.iter().take(3).map(String::as_str).collect();
            let _ = write!(page, "```sh\n{}\n```\n", some.join("\n"));
        }
    }
    let mut events = format!(
        "{TOP}# Reference: events\n\nWhat Plumbline records as having happened. Workflows can start from any of these, clients can follow them, and web requests can carry them.\n"
    );
    for e in r.events.values() {
        let _ = write!(events, "\n## {}\n\n{}\n\n", e.kind, e.about);
        fields(&Value::from(e.data.clone()), &mut events);
    }
    areas.insert("events", events);
    areas.insert("parity", parity(r));
    areas.into_iter().map(|(a, text)| (format!("docs/reference/{a}.md"), format!("{}\n", text.trim_end()))).collect()
}

/// A few commands for each operation, for comparing the web app's with these.
pub fn commands(r: &Registry) -> String {
    let mut rng = sim::rng::Rng(1);
    let mut seen = sim::inputs::Seen::default();
    for odd in ["--preview", "it's", "a b", "$HOME", "=", "é"] {
        seen.add("id", odd);
    }
    let mut out = Vec::new();
    for op in r.ops.values() {
        let schema = Value::from(op.input.clone());
        for _ in 0..40 {
            let input = sim::inputs::make(&mut rng, &seen, &schema, &schema, "");
            // A browser puts names that are numbers first, so only their order would differ.
            if numbered(&input) {
                continue;
            }
            out.push(serde_json::json!({ "op": op.name, "input": input, "command": command::line(op.name, &schema, &input) }));
        }
    }
    Value::from(out).to_string()
}

fn numbered(v: &Value) -> bool {
    match v {
        Value::Object(o) => o.iter().any(|(k, v)| k.parse::<u32>().is_ok() || numbered(v)),
        Value::Array(a) => a.iter().any(numbered),
        _ => false,
    }
}
