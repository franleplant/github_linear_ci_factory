//! Repository tasks: `cargo xtask generate [--check]` and `cargo xtask evidence [--complete]`.

mod evidence;
mod reference;
mod typescript;

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Writes files that come from the registry, or with `check` says which are out of date.
fn generate(check: bool) -> Result<String, String> {
    let registry = app::registry();
    let mut files = reference::pages(&registry);
    files.push(("web/src/api/ops.gen.ts".into(), typescript::client(&registry)?));
    let mut old = Vec::new();
    for (path, new) in &files {
        if read(&root().join(path)).ok().as_ref() != Some(new) {
            old.push(path.clone());
            if !check {
                std::fs::write(root().join(path), new).map_err(|e| format!("{path}: {e}"))?;
            }
        }
    }
    // A page about something that is no longer there.
    for f in std::fs::read_dir(root().join("docs/reference")).map_err(|e| e.to_string())? {
        let name = format!("docs/reference/{}", f.map_err(|e| e.to_string())?.file_name().to_string_lossy());
        if !files.iter().any(|(path, _)| *path == name) {
            if !check {
                std::fs::remove_file(root().join(&name)).map_err(|e| e.to_string())?;
            }
            old.push(name);
        }
    }
    match (old.is_empty(), check) {
        (true, _) => Ok("Generated files are up to date.".into()),
        (false, false) => Ok(format!("Wrote {}.", old.join(", "))),
        (false, true) => Err(format!("Run `cargo xtask generate` and commit it. Out of date: {}", old.join(", "))),
    }
}

/// Promises the operations of these areas as they are now (MCP-15). From then on a test refuses
/// changes that break programs which use them.
fn promise(areas: &[String]) -> Result<String, String> {
    let path = root().join("docs/api/promised.json");
    let mut all: BTreeMap<String, Value> = serde_json::from_str(&read(&path)?).map_err(|e| e.to_string())?;
    let mut added = 0;
    for op in app::registry().ops.values() {
        let area = op.name.split('.').next().unwrap_or_default();
        if !areas.iter().any(|a| a == area) {
            continue;
        }
        let mut new = json!({ "input": op.input, "output": op.output, "needs_person": op.needs_person });
        without_words(&mut new);
        if let Some(old) = all.get(op.name) {
            let broken = server::promise::breaks(old, &new);
            if !broken.is_empty() {
                return Err(format!("{} was promised, and this breaks it: {}", op.name, broken.join(", ")));
            }
        }
        all.insert(op.name.into(), new);
        added += 1;
    }
    if added == 0 {
        return Err("Name areas, such as `cargo xtask promise docs work`.".into());
    }
    let lines: Vec<String> = all.iter().map(|(k, v)| format!("{}: {v}", json!(k))).collect();
    std::fs::write(path, format!("{{\n{}\n}}\n", lines.join(",\n"))).map_err(|e| e.to_string())?;
    Ok(format!("Promised {added} operations."))
}
/// Words can change without breaking anything.
fn without_words(v: &mut Value) {
    match v {
        Value::Object(o) => {
            o.retain(|k, v| !(["description", "title"].contains(&k.as_str()) && v.is_string()));
            o.values_mut().for_each(without_words);
        }
        Value::Array(a) => a.iter_mut().for_each(without_words),
        _ => {}
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let result = match args.first().map(String::as_str) {
        Some("generate") => generate(has("--check")),
        Some("evidence") => evidence::check(has("--complete")),
        Some("commands") => Ok(reference::commands(&app::registry())),
        Some("promise") => promise(&args[1..]),
        _ => Err("cargo xtask generate [--check] | promise AREA... | evidence [--complete] | commands".into()),
    };
    match result {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
