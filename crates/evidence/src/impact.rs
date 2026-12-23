//! What a change can affect beyond itself (EV-18), and whether it can be taken back.

use crate::change::FileChange;
use crate::source::{self, Language, Symbol, What};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ImpactKind")]
pub enum Affects {
    PublicInterface,
    StoredData,
    Permissions,
    Dependencies,
    Configuration,
    Cost,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ImpactEffect")]
pub struct Effect {
    pub affects: Affects,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// What it is about, such as a function or a package.
    pub what: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// Something that relies on how it was can stop working.
    pub breaking: bool,
}

/// Whether taking the change back restores how things were.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "RevertSafety")]
pub enum Revert {
    /// Nothing was found that would outlast it.
    Safe,
    /// It changes stored data or infrastructure, which stay as they are when code goes back.
    Care,
    /// It deletes something that taking it back does not bring back.
    Loses,
}

pub fn effects(files: &[FileChange]) -> Vec<Effect> {
    let mut out = Vec::new();
    for f in files.iter().filter(|f| !f.generated || is_manifest(&f.path)) {
        interface(f, &mut out);
        data(f, &mut out);
        packages(f, &mut out);
        configuration(f, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

pub fn revert(effects: &[Effect]) -> Revert {
    let data = || effects.iter().filter(|e| e.affects == Affects::StoredData);
    if data().any(|e| e.breaking) {
        Revert::Loses
    } else if data().next().is_some() || effects.iter().any(|e| e.affects == Affects::Cost) {
        Revert::Care
    } else {
        Revert::Safe
    }
}

/// The declaration without its body, in one line.
fn signature(l: Language, text: &str, s: &Symbol) -> String {
    let all = source::lines(text, s.at, s.to);
    let end = match l {
        Language::Python => {
            let mut depth = 0;
            all.char_indices()
                .find(|(_, c)| {
                    depth += i32::from("([{".contains(*c)) - i32::from(")]}".contains(*c));
                    *c == ':' && depth == 0
                })
                .map(|(i, _)| i)
        }
        _ => all.find('{').or_else(|| all.find(';')).or_else(|| all.find("=>")),
    };
    let is_type = s.what == What::Type && l != Language::Python;
    let said = if is_type { &all[..] } else { &all[..end.unwrap_or(all.len())] };
    said.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What other code can use, by name, with its declaration.
fn public(f: &FileChange, text: Option<&String>) -> BTreeMap<String, (u32, String)> {
    let Some((text, l)) = text.zip(f.language()) else { return BTreeMap::new() };
    let mut out = BTreeMap::new();
    for s in source::symbols(l, text) {
        let said = signature(l, text, &s);
        let open = match l {
            Language::Rust => said.starts_with("pub ") && !matches!(s.what, What::Module),
            Language::TypeScript => said.starts_with("export "),
            Language::Go => s.name.chars().next().is_some_and(char::is_uppercase),
            Language::Java => said.starts_with("public "),
            Language::Python => !s.name.starts_with('_') && !source::lines(text, s.at, s.at).starts_with([' ', '\t']),
            Language::Lean | Language::Tla => false,
        };
        if open && s.what != What::Test {
            out.insert(s.name, (s.at, said));
        }
    }
    out
}

fn interface(f: &FileChange, out: &mut Vec<Effect>) {
    let described = [".proto", ".graphql", ".gql"].iter().any(|e| f.path.ends_with(e)) || {
        let name = f.path.rsplit('/').next().unwrap_or_default().to_lowercase();
        name.starts_with("openapi.") || name.starts_with("swagger.")
    };
    if described && !f.hunks.is_empty() {
        out.push(Effect {
            affects: Affects::PublicInterface,
            path: f.path.clone(),
            line: None,
            what: "description of an interface".into(),
            before: None,
            after: None,
            breaking: f.hunks.iter().any(|h| !h.before.is_empty()),
        });
    }
    if f.is_test() {
        return;
    }
    let (old, new) = (public(f, f.before.as_ref()), public(f, f.after.as_ref()));
    for (name, (_, was)) in &old {
        let now = new.get(name);
        if now.is_none_or(|n| n.1 != *was) {
            out.push(Effect {
                affects: Affects::PublicInterface,
                path: f.path.clone(),
                line: now.map(|n| n.0),
                what: name.clone(),
                before: Some(was.clone()),
                after: now.map(|n| n.1.clone()),
                breaking: true,
            });
        }
    }
    for (name, (line, now)) in new.iter().filter(|(n, _)| !old.contains_key(*n)) {
        out.push(Effect {
            affects: Affects::PublicInterface,
            path: f.path.clone(),
            line: Some(*line),
            what: name.clone(),
            before: None,
            after: Some(now.clone()),
            breaking: false,
        });
    }
}

/// Lines of the new version that the change added.
fn added(f: &FileChange) -> Vec<(u32, &str)> {
    let Some(text) = &f.after else { return vec![] };
    let lines: Vec<&str> = text.lines().collect();
    let all = f.hunks.iter().flat_map(|h| h.after.clone());
    all.filter_map(|n| Some((n + 1, *lines.get(n as usize)?))).collect()
}

fn data(f: &FileChange, out: &mut Vec<Effect>) {
    let migration = f.path.split('/').any(|p| matches!(p, "migrations" | "migrate" | "alembic"));
    if !f.path.ends_with(".sql") && !migration {
        return;
    }
    let mut effect = |line, what: &str, after: Option<String>, breaking| {
        out.push(Effect {
            affects: Affects::StoredData,
            path: f.path.clone(),
            line,
            what: what.into(),
            before: None,
            after,
            breaking,
        });
    };
    let mut some = false;
    for (n, l) in added(f) {
        let sql = l.split("--").next().unwrap_or_default().to_lowercase();
        let has = |w: &str| sql.contains(w);
        let loses = has("drop table")
            || has("drop column")
            || has("delete from")
            || has("truncate ")
            || (has("alter column") && has(" type "))
            || has("drop_table")
            || has("drop_column")
            || has("remove_column");
        let changes = has("create table")
            || has("alter table")
            || has("create index")
            || has("create unique")
            || has("update ")
            || has("insert into")
            || has("create_table")
            || has("add_column");
        if loses || changes {
            some = true;
            effect(
                Some(n),
                if loses { "deletes stored data" } else { "changes how data is stored" },
                Some(l.trim().to_owned()),
                loses,
            );
        }
    }
    if !some && !f.hunks.is_empty() && migration {
        effect(None, "a migration", None, false);
    }
}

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
                    out.insert(n.into(), rest.trim_start_matches('=').trim().trim_matches('"').into());
                } else if plain || (name == "pyproject.toml" && l.starts_with(['"', '\'']) && section == "project") {
                    out.insert(n.into(), rest.into());
                }
            }
        }
    }
    out
}

fn packages(f: &FileChange, out: &mut Vec<Effect>) {
    if !is_manifest(&f.path) {
        return;
    }
    let read = |t: &Option<String>| t.as_ref().map(|t| dependencies(&f.path, t)).unwrap_or_default();
    let (old, new) = (read(&f.before), read(&f.after));
    let line = |n: &str| f.after.as_ref()?.lines().position(|l| l.contains(n)).map(|l| l as u32 + 1);
    for (n, v) in &old {
        if new.get(n) != Some(v) {
            let after = new.get(n).cloned();
            let line = after.as_ref().and_then(|_| line(n));
            out.push(Effect {
                affects: Affects::Dependencies,
                path: f.path.clone(),
                line,
                what: n.clone(),
                before: Some(v.clone()),
                after,
                breaking: false,
            });
        }
    }
    for (n, v) in new.iter().filter(|(n, _)| !old.contains_key(*n)) {
        out.push(Effect {
            affects: Affects::Dependencies,
            path: f.path.clone(),
            line: line(n),
            what: n.clone(),
            before: None,
            after: Some(v.clone()),
            breaking: false,
        });
    }
}

fn configuration(f: &FileChange, out: &mut Vec<Effect>) {
    let name = f.path.rsplit('/').next().unwrap_or(&f.path);
    let ends = |e: &[&str]| e.iter().any(|e| name.ends_with(e));
    let infrastructure = ends(&[".tf", ".tfvars"])
        || f.path.split('/').any(|p| matches!(p, "k8s" | "helm" | "deploy" | "infra" | "kubernetes"));
    let configures = infrastructure
        || name.starts_with(".env")
        || name.starts_with("Dockerfile")
        || name.starts_with("docker-compose")
        || name == "flake.nix"
        || f.path.split('/').rev().skip(1).any(|p| matches!(p, "config" | "conf" | "settings"))
        || f.path.starts_with(".forge/")
        || f.path.starts_with(".github/workflows/");
    if !configures || f.hunks.is_empty() {
        return;
    }
    let mut some = false;
    for (n, l) in added(f) {
        let low = l.to_lowercase();
        let key = low.split([':', '=']).next().unwrap_or_default().trim().trim_matches(['"', '-', ' ']).to_owned();
        let costs = [
            "replicas", "instance", "machine", "cpu", "memory", "gpu", "min_size", "max_size", "budget", "size",
            "schedule", "cron", "disk", "storage",
        ];
        let permits = [
            "permission",
            "permissions",
            "role",
            "roles",
            "policy",
            "grant",
            "allow",
            "principal",
            "secrets",
            "access",
        ];
        let hits = |list: &[&str]| key.split(['_', '-', '.', ' ']).any(|w| list.contains(&w));
        let affects = if hits(&permits) {
            Affects::Permissions
        } else if hits(&costs) {
            Affects::Cost
        } else {
            continue;
        };
        some = true;
        out.push(Effect {
            affects,
            path: f.path.clone(),
            line: Some(n),
            what: key,
            before: None,
            after: Some(hide(l.trim())),
            breaking: false,
        });
    }
    if !some || !infrastructure {
        out.push(Effect {
            affects: Affects::Configuration,
            path: f.path.clone(),
            line: None,
            what: name.into(),
            before: None,
            after: None,
            breaking: false,
        });
    }
}
/// A value that looks like a secret is not repeated where more people may look.
fn hide(l: &str) -> String {
    let low = l.to_lowercase();
    match l.split_once(['=', ':']) {
        Some((k, _)) if ["secret", "password", "token", "key"].iter().any(|w| low.contains(w)) => format!("{k} …"),
        _ => l.to_owned(),
    }
}
