//! What the files in which packages describe themselves say.

use std::collections::BTreeMap;

/// Whether a file describes a package, by its name.
pub fn is_manifest(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    matches!(name, "Cargo.toml" | "package.json" | "go.mod" | "pyproject.toml" | "pom.xml" | "lakefile.toml")
        || (name.starts_with("requirements") && name.ends_with(".txt"))
}

/// Packages a manifest asks for, with their versions.
pub fn dependencies(path: &str, text: &str) -> BTreeMap<String, String> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let mut out = BTreeMap::new();
    let mut section = String::new();
    match name {
        "package.json" => {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return out };
            for k in ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"] {
                for (n, version) in v[k].as_object().into_iter().flatten() {
                    out.insert(n.clone(), version.as_str().unwrap_or_default().to_owned());
                }
            }
        }
        "go.mod" => {
            for l in text.lines().map(|l| l.split("//").next().unwrap_or_default().trim()) {
                let mut words = l.trim_start_matches("require ").split_whitespace();
                if let (Some(n), Some(v)) = (words.next(), words.next())
                    && v.starts_with('v')
                    && n.contains('.')
                {
                    out.insert(n.into(), v.into());
                }
            }
        }
        "pom.xml" => {
            for d in text.split("<dependency>").skip(1) {
                let part = |t: &str| Some(d.split_once(&format!("<{t}>"))?.1.split('<').next()?.trim().to_owned());
                if let Some(n) = part("artifactId") {
                    out.insert(
                        format!("{}:{n}", part("groupId").unwrap_or_default()),
                        part("version").unwrap_or_default(),
                    );
                }
            }
        }
        _ => {
            let plain = name.starts_with("requirements");
            for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
                if l.starts_with('[') {
                    section = l.trim_matches(['[', ']']).to_owned();
                    // `[dependencies.serde]`
                    if let Some((_, n)) = section.split_once("dependencies.") {
                        out.insert(n.to_owned(), String::new());
                    }
                    continue;
                }
                let listed = l.trim_start_matches(['"', '\'']);
                let is_name = |c: char| c.is_alphanumeric() || "-_.".contains(c);
                let end = listed.find(|c| !is_name(c)).unwrap_or(listed.len());
                let (n, rest) = listed.split_at(end);
                if n.is_empty() {
                    continue;
                }
                let rest = rest.trim().trim_end_matches([',', '"', '\'']);
                if section.ends_with("dependencies") && rest.starts_with('=') {
                    // `serde.workspace = true` is about `serde`.
                    let n = if name == "Cargo.toml" { n.split('.').next().unwrap_or(n) } else { n };
                    out.insert(n.into(), rest.trim_start_matches('=').trim().trim_matches('"').into());
                } else if plain || (name == "pyproject.toml" && l.starts_with(['"', '\'']) && section == "project") {
                    out.insert(n.into(), rest.into());
                }
            }
        }
    }
    out
}

/// The name a manifest gives its own package.
pub fn provides(path: &str, text: &str) -> Option<String> {
    match path.rsplit('/').next()? {
        "package.json" => serde_json::from_str::<serde_json::Value>(text).ok()?["name"].as_str().map(str::to_owned),
        "go.mod" => text.lines().find_map(|l| l.strip_prefix("module ")).map(|m| m.trim().to_owned()),
        "Cargo.toml" | "pyproject.toml" => {
            let mut inside = false;
            text.lines().map(str::trim).find_map(|l| {
                if l.starts_with('[') {
                    inside = matches!(l, "[package]" | "[project]");
                }
                let (k, v) = l.split_once('=')?;
                (inside && k.trim() == "name").then(|| v.trim().trim_matches(['"', '\'']).to_owned())
            })
        }
        _ => None,
    }
}
