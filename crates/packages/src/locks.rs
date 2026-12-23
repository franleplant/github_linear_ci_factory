//! Reading the files that say which packages, in which versions, a piece of software uses.

use crate::Ecosystem;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// One package in one version.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct Package {
    pub ecosystem: Ecosystem,
    pub name: String,
    pub version: String,
    /// Asked for by the software itself, and not only by another package. Absent if the file does
    /// not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct: Option<bool>,
    /// As the package says, such as `MIT OR Apache-2.0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    /// It comes from the place where everyone gets it, so it can be asked about there.
    pub public: bool,
}

type Reader = fn(&str) -> Option<Vec<Package>>;
/// File names, and how each is read. If a folder has several for one ecosystem, the first says
/// more than those after it.
const KNOWN: [(&str, Ecosystem, Reader); 17] = [
    ("Cargo.lock", Ecosystem::Cargo, cargo),
    ("package-lock.json", Ecosystem::Npm, npm),
    ("npm-shrinkwrap.json", Ecosystem::Npm, npm),
    ("pnpm-lock.yaml", Ecosystem::Npm, pnpm),
    ("yarn.lock", Ecosystem::Npm, yarn),
    ("go.mod", Ecosystem::Go, go),
    ("uv.lock", Ecosystem::PyPI, python),
    ("poetry.lock", Ecosystem::PyPI, python),
    ("pdm.lock", Ecosystem::PyPI, python),
    ("Pipfile.lock", Ecosystem::PyPI, pipfile),
    ("requirements.txt", Ecosystem::PyPI, requirements),
    ("Gemfile.lock", Ecosystem::RubyGems, gemfile),
    ("composer.lock", Ecosystem::Packagist, composer),
    ("packages.lock.json", Ecosystem::NuGet, nuget),
    ("gradle.lockfile", Ecosystem::Maven, gradle),
    ("buildscript-gradle.lockfile", Ecosystem::Maven, gradle),
    ("pom.xml", Ecosystem::Maven, pom),
];

/// Whether a file is one that names packages. Copies of other people's code are left out.
pub fn is_known(path: &str) -> bool {
    let mut parts = path.rsplit('/');
    let name = parts.next().unwrap_or(path);
    KNOWN.iter().any(|k| k.0 == name) && !parts.any(|p| ["node_modules", "vendor", ".venv"].contains(&p))
}
/// Out of these paths, those to read: one for each folder and ecosystem.
pub fn choose<'a>(paths: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut best: BTreeMap<(&str, Ecosystem), (usize, &str)> = BTreeMap::new();
    for path in paths.into_iter().filter(|p| is_known(p)) {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        let Some((i, k)) = KNOWN.iter().enumerate().find(|(_, k)| k.0 == name) else { continue };
        let at = best.entry((folder, k.1)).or_insert((i, path));
        if i < at.0 {
            *at = (i, path);
        }
    }
    let mut out: Vec<&str> = best.into_values().map(|(_, p)| p).collect();
    out.sort_unstable();
    out
}
/// The packages in a file, each version once. Nothing if it cannot be read.
pub fn read(path: &str, text: &str) -> Option<Vec<Package>> {
    let name = path.rsplit('/').next().unwrap_or(path);
    let (_, e, read) = KNOWN.iter().find(|k| k.0 == name)?;
    let mut once: BTreeMap<(String, String), Package> = BTreeMap::new();
    for mut p in read(text)? {
        p.name = e.same_name(&p.name);
        if p.name.is_empty() || p.version.is_empty() || p.name.len() > 300 || p.version.len() > 200 {
            continue;
        }
        let at = once.entry((p.name.clone(), p.version.clone())).or_insert_with(|| p.clone());
        if p.direct == Some(true) {
            at.direct = p.direct;
        }
        at.license = at.license.take().or(p.license);
    }
    Some(once.into_values().collect())
}

fn package(ecosystem: Ecosystem, name: &str, version: &str) -> Package {
    Package {
        ecosystem,
        name: name.trim().to_owned(),
        version: version.trim().to_owned(),
        direct: None,
        license: None,
        public: true,
    }
}
fn names(v: &Value) -> impl Iterator<Item = &str> {
    v.as_object().into_iter().flatten().map(|(k, _)| k.as_str())
}

fn cargo(text: &str) -> Option<Vec<Package>> {
    let v: toml::Value = toml::from_str(text).ok()?;
    let all = v.get("package")?.as_array()?;
    let get = |p: &toml::Value, k: &str| p.get(k).and_then(toml::Value::as_str).unwrap_or_default().to_owned();
    let own = all.iter().filter(|p| p.get("source").is_none());
    let asked = own.filter_map(|p| p.get("dependencies")?.as_array()).flatten().filter_map(toml::Value::as_str);
    // As `name`, or `name version` if there are several.
    let asked: BTreeSet<Vec<&str>> = asked.map(|d| d.split(' ').take(2).collect()).collect();
    let one = |p: &toml::Value| {
        let (name, version, source) = (get(p, "name"), get(p, "version"), get(p, "source"));
        let direct = asked.contains(&vec![name.as_str()]) || asked.contains(&vec![name.as_str(), version.as_str()]);
        (!source.is_empty()).then(|| Package {
            direct: Some(direct),
            public: source.contains("github.com/rust-lang/crates.io-index") || source.contains("index.crates.io"),
            ..package(Ecosystem::Cargo, &name, &version)
        })
    };
    Some(all.iter().filter_map(one).collect())
}

fn is_npm(url: Option<&str>) -> bool {
    url.is_none_or(|u| u.starts_with("https://registry.npmjs.org/") || u.starts_with("https://registry.yarnpkg.com/"))
}
fn npm(text: &str) -> Option<Vec<Package>> {
    let v: Value = serde_json::from_str(text).ok()?;
    let mut out = Vec::new();
    if let Some(all) = v["packages"].as_object() {
        // The software itself and the parts it is made of.
        let own = all.iter().filter(|(at, _)| !at.contains("node_modules/"));
        let asked: BTreeSet<&str> = own
            .flat_map(|(_, p)| ["dependencies", "devDependencies", "optionalDependencies"].map(|k| &p[k]))
            .flat_map(names)
            .collect();
        for (at, p) in all {
            let Some((_, name)) = at.rsplit_once("node_modules/") else { continue };
            if p["link"] == true {
                continue;
            }
            let license = match &p["license"] {
                Value::String(s) => Some(s.clone()),
                other => other["type"].as_str().map(str::to_owned),
            };
            out.push(Package {
                direct: Some(at.matches("node_modules/").count() == 1 && asked.contains(name)),
                license,
                public: is_npm(p["resolved"].as_str()),
                ..package(Ecosystem::Npm, p["name"].as_str().unwrap_or(name), p["version"].as_str().unwrap_or_default())
            });
        }
        return Some(out);
    }
    // The older form, with packages inside packages.
    let mut open = vec![v["dependencies"].as_object()?];
    while let Some(all) = open.pop() {
        for (name, p) in all {
            let version = p["version"].as_str().unwrap_or_default();
            if version.starts_with(|c: char| c.is_ascii_digit()) {
                out.push(Package { public: is_npm(p["resolved"].as_str()), ..package(Ecosystem::Npm, name, version) });
            }
            open.extend(p["dependencies"].as_object());
        }
    }
    Some(out)
}
/// `@scope/name@^1.0` without what follows the name.
fn npm_name(spec: &str) -> &str {
    spec.char_indices().skip(1).find(|(_, c)| *c == '@').map_or(spec, |(i, _)| &spec[..i])
}
fn yarn(text: &str) -> Option<Vec<Package>> {
    let mut out: Vec<Package> = Vec::new();
    let mut name = None;
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if !line.starts_with(' ') {
            let first = line.trim_end_matches(':').split(',').next().unwrap_or_default().trim().trim_matches('"');
            let ours = first.contains("@workspace:") || first.contains("@patch:") || first == "__metadata";
            name = (!ours).then(|| match first.split_once("@npm:") {
                // Kept under another name than its own.
                Some((_, real)) if real.trim_start_matches('@').contains('@') => npm_name(real).to_owned(),
                _ => npm_name(first).to_owned(),
            });
        } else if let Some(n) = &name {
            let line = line.trim();
            let value = |key: &str| {
                let rest = line.strip_prefix(key)?;
                Some(rest.trim_start_matches(':').trim().trim_matches('"').to_owned())
            };
            if let Some(v) = value("version").filter(|_| line.starts_with("version ") || line.starts_with("version:")) {
                out.push(package(Ecosystem::Npm, n, &v));
            } else if let (Some(url), Some(last)) = (value("resolved "), out.last_mut().filter(|p| p.name == *n)) {
                last.public = is_npm(Some(&url));
            }
        }
    }
    Some(out)
}
fn pnpm(text: &str) -> Option<Vec<Package>> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in text.lines() {
        if !line.starts_with(' ') && !line.trim().is_empty() {
            inside = line.starts_with("packages:");
            continue;
        }
        let Some(key) = line.strip_prefix("  ").filter(|l| inside && !l.starts_with(' ')) else { continue };
        let Some(key) = key.trim_end().strip_suffix(':') else { continue };
        let key = key.trim_matches(['\'', '"']);
        let key = key.split('(').next().unwrap_or(key);
        // Before version 6 it was `/name/1.0.0`, and then `/name@1.0.0`.
        let bare = key.trim_start_matches('/');
        let digit = |i: usize| bare[i + 1..].starts_with(|c: char| c.is_ascii_digit());
        let old = bare.match_indices('/').map(|(i, _)| i).find(|i| key.starts_with('/') && digit(*i));
        let (name, version) = match old {
            Some(i) => (&bare[..i], &bare[i + 1..]),
            None => match npm_name(bare) {
                whole if whole.len() == bare.len() => continue,
                name => (name, &bare[name.len() + 1..]),
            },
        };
        let version = version.split('_').next().unwrap_or(version);
        if version.starts_with(|c: char| c.is_ascii_digit()) {
            out.push(package(Ecosystem::Npm, name, version));
        }
    }
    Some(out)
}

fn go(text: &str) -> Option<Vec<Package>> {
    let mut out = Vec::new();
    let mut block = "";
    for line in text.lines() {
        let (line, note) = line.split_once("//").unwrap_or((line, ""));
        let mut words: Vec<&str> = line.split_whitespace().collect();
        match (block, words.as_slice()) {
            ("", [word, "("]) => {
                block = word;
                continue;
            }
            (_, [")"]) => {
                block = "";
                continue;
            }
            ("", ["require", ..]) => drop(words.remove(0)),
            ("require", _) => {}
            _ => continue,
        }
        if let [name, version] = words[..] {
            out.push(Package {
                direct: Some(note.trim() != "indirect"),
                ..package(Ecosystem::Go, name.trim_matches('"'), version.trim_start_matches('v'))
            });
        }
    }
    Some(out)
}

fn python(text: &str) -> Option<Vec<Package>> {
    let v: toml::Value = toml::from_str(text).ok()?;
    let one = |p: &toml::Value| {
        let get = |k: &str| p.get(k).and_then(toml::Value::as_str);
        let source = p.get("source");
        let from = |k: &str| source.and_then(|s| s.get(k)).and_then(toml::Value::as_str);
        // Parts of the software itself.
        if ["virtual", "editable", "directory"].iter().any(|k| from(k).is_some()) || from("type") == Some("directory") {
            return None;
        }
        let public = match (from("registry").or(from("url")), source) {
            (Some(url), _) => url.starts_with("https://pypi.org/"),
            (None, Some(_)) => false,
            (None, None) => true,
        };
        Some(Package { public, ..package(Ecosystem::PyPI, get("name")?, get("version")?) })
    };
    Some(v.get("package")?.as_array()?.iter().filter_map(one).collect())
}
fn pipfile(text: &str) -> Option<Vec<Package>> {
    let v: Value = serde_json::from_str(text).ok()?;
    let all = ["default", "develop"].into_iter().filter_map(|k| v[k].as_object()).flatten();
    let one = |(name, p): (&String, &Value)| {
        Some(package(Ecosystem::PyPI, name, p["version"].as_str()?.trim_start_matches('=')))
    };
    Some(all.filter_map(one).collect())
}
fn requirements(text: &str) -> Option<Vec<Package>> {
    let one = |line: &str| {
        let line = line.split(['#', ';']).next()?.trim();
        let (name, version) = line.split_once("==")?;
        let version = version.trim_start_matches('=').split([' ', ',', '\\']).find(|v| !v.is_empty())?;
        let name = name.split('[').next()?;
        let fits = |c: char| c.is_ascii_alphanumeric() || "-_. ".contains(c);
        let whole = name.chars().all(fits) && !version.contains('*');
        whole.then(|| package(Ecosystem::PyPI, name, version))
    };
    Some(text.lines().filter_map(one).collect())
}

fn gemfile(text: &str) -> Option<Vec<Package>> {
    let mut section = "";
    let (mut out, mut asked) = (Vec::new(), BTreeSet::new());
    let mut public = false;
    for line in text.lines() {
        let depth = line.len() - line.trim_start().len();
        let line = line.trim();
        match (depth, section) {
            (0, _) if !line.is_empty() => section = line,
            (2, "GEM") => {
                if let Some(at) = line.strip_prefix("remote:") {
                    public = at.trim().trim_end_matches('/') == "https://rubygems.org";
                }
            }
            (4, "GEM") => {
                if let Some((name, version)) = line.trim_end_matches(')').split_once(" (") {
                    // After the dash is the platform it was built for.
                    let version = version.split('-').next().unwrap_or(version);
                    out.push(Package { public, ..package(Ecosystem::RubyGems, name, version) });
                }
            }
            (2, "DEPENDENCIES") => {
                asked.insert(line.split([' ', '!']).next().unwrap_or(line).to_owned());
            }
            _ => {}
        }
    }
    for p in &mut out {
        p.direct = Some(asked.contains(&p.name));
    }
    Some(out)
}
fn composer(text: &str) -> Option<Vec<Package>> {
    let v: Value = serde_json::from_str(text).ok()?;
    let all = ["packages", "packages-dev"].into_iter().filter_map(|k| v[k].as_array()).flatten();
    let one = |p: &Value| {
        let licenses: Vec<&str> = p["license"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let public = p["notification-url"].as_str().is_none_or(|u| u.starts_with("https://packagist.org/"));
        Some(Package {
            license: (!licenses.is_empty()).then(|| licenses.join(" OR ")),
            public,
            ..package(Ecosystem::Packagist, p["name"].as_str()?, p["version"].as_str()?.trim_start_matches('v'))
        })
    };
    Some(all.filter_map(one).collect())
}
fn nuget(text: &str) -> Option<Vec<Package>> {
    let v: Value = serde_json::from_str(text).ok()?;
    let all = v["dependencies"].as_object()?.values().filter_map(Value::as_object).flatten();
    let one = |(name, p): (&String, &Value)| {
        Some(Package {
            direct: Some(p["type"] == "Direct"),
            ..package(Ecosystem::NuGet, name, p["resolved"].as_str()?)
        })
    };
    Some(all.filter_map(one).collect())
}

fn gradle(text: &str) -> Option<Vec<Package>> {
    let one = |line: &str| {
        let mut parts = line.split('=').next()?.split(':');
        let (group, name, version) = (parts.next()?, parts.next()?, parts.next()?);
        (!line.starts_with('#')).then(|| package(Ecosystem::Maven, &format!("{group}:{name}"), version))
    };
    Some(text.lines().filter_map(one).collect())
}
/// Only versions that are written there. Maven has no lock file, and works out the rest from
/// other files.
fn pom(text: &str) -> Option<Vec<Package>> {
    let doc = roxmltree::Document::parse(text).ok()?;
    let root = doc.root_element();
    let child = |n: roxmltree::Node, name: &str| {
        n.children().find(|c| c.tag_name().name() == name).and_then(|c| c.text()).map(|t| t.trim().to_owned())
    };
    let mut known: BTreeMap<String, String> = BTreeMap::new();
    for p in root.children().filter(|c| c.tag_name().name() == "properties").flat_map(|p| p.children()) {
        if let Some(t) = p.text().filter(|_| p.is_element()) {
            known.insert(p.tag_name().name().to_owned(), t.trim().to_owned());
        }
    }
    let parent = root.children().find(|c| c.tag_name().name() == "parent");
    for what in ["groupId", "version"] {
        let own = child(root, what).or_else(|| parent.and_then(|p| child(p, what)));
        if let Some(v) = own {
            known.insert(format!("project.{what}"), v);
        }
    }
    let fill = |mut s: String| {
        // One can name another, and a few steps are enough for all that make sense.
        for _ in 0..5 {
            let Some((before, rest)) = s.split_once("${") else { return Some(s) };
            let (name, after) = rest.split_once('}')?;
            s = format!("{before}{}{after}", known.get(name)?);
        }
        None
    };
    let one = |n: roxmltree::Node| {
        let (group, name) = (fill(child(n, "groupId")?)?, fill(child(n, "artifactId")?)?);
        let version = fill(child(n, "version")?)?;
        let version = version.trim_matches(['[', ']']);
        let direct = !n.ancestors().any(|a| a.tag_name().name() == "dependencyManagement");
        let whole = !version.contains([',', '(', ')']);
        whole
            .then(|| Package { direct: Some(direct), ..package(Ecosystem::Maven, &format!("{group}:{name}"), version) })
    };
    Some(doc.descendants().filter(|n| n.tag_name().name() == "dependency").filter_map(one).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// `name version`, with `!` if it was asked for by name.
    fn found(path: &str, text: &str) -> Vec<String> {
        let one = |p: Package| {
            let license = p.license.map(|l| format!(" {l}")).unwrap_or_default();
            let private = if p.public { "" } else { " private" };
            format!("{} {}{}{license}{private}", p.name, p.version, if p.direct == Some(true) { "!" } else { "" })
        };
        read(path, text).unwrap().into_iter().map(one).collect()
    }

    #[test]
    fn this_repository_can_be_read() {
        let own = std::fs::read_to_string("../../Cargo.lock").unwrap();
        let all = found("Cargo.lock", &own);
        assert!(all.len() > 100 && all.iter().any(|p| p.starts_with("serde 1.") && p.ends_with('!')));
        assert!(!all.iter().any(|p| p.starts_with("packages ")));
        let own = std::fs::read_to_string("../../web/package-lock.json").unwrap();
        let all = found("web/package-lock.json", &own);
        assert!(all.iter().any(|p| p.starts_with("react 19.") && p.ends_with("! MIT")), "{all:?}");
    }

    #[test]
    fn each_kind_of_file_is_read_as_its_tool_writes_it() {
        let npm = r#"{"lockfileVersion":3,"packages":{"":{"dependencies":{"a":"^1"}},
            "node_modules/a":{"version":"1.0.0","license":"MIT","resolved":"https://registry.npmjs.org/a/-/a-1.0.0.tgz"},
            "node_modules/a/node_modules/@s/b":{"version":"2.0.0","resolved":"https://npm.example/b.tgz"},
            "node_modules/c":{"name":"real","version":"3.0.0"},"node_modules/own":{"link":true,"resolved":"own"}}}"#;
        assert_eq!(found("package-lock.json", npm), ["@s/b 2.0.0 private", "a 1.0.0! MIT", "real 3.0.0"]);
        let old = r#"{"lockfileVersion":1,"dependencies":{"a":{"version":"1.0.0","dependencies":{"b":{"version":"2.0.0"}}},"g":{"version":"git+ssh://x"}}}"#;
        assert_eq!(found("package-lock.json", old), ["a 1.0.0", "b 2.0.0"]);
        let yarn = "# yarn lockfile v1\n\n\"@s/a@^1.0\", \"@s/a@^1.1\":\n  version \"1.1.0\"\n  resolved \"https://registry.yarnpkg.com/@s/a/-/a-1.1.0.tgz#x\"\n  dependencies:\n    version \"^2\"\n\nb@^2:\n  version \"2.0.0\"\n  resolved \"https://npm.example/b.tgz\"\n";
        assert_eq!(found("yarn.lock", yarn)[0], "@s/a 1.1.0");
        assert!(found("yarn.lock", yarn).contains(&"b 2.0.0 private".into()));
        let berry = "__metadata:\n  version: 8\n\n\"a@npm:^1.0\":\n  version: 1.0.3\n  resolution: \"a@npm:1.0.3\"\n\n\"alias@npm:real@^2\":\n  version: 2.0.0\n\n\"own@workspace:.\":\n  version: 0.0.0\n";
        assert_eq!(found("yarn.lock", berry), ["a 1.0.3", "real 2.0.0"]);
        let pnpm = "lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n      a:\n        version: 1.0.0\npackages:\n\n  '@s/a@1.0.0':\n    resolution: {integrity: x}\n\n  b@2.0.0(react@19.0.0):\n    engines: {node: '>=1'}\n\nsnapshots:\n\n  c@3.0.0: {}\n";
        assert_eq!(found("pnpm-lock.yaml", pnpm), ["@s/a 1.0.0", "b 2.0.0"]);
        assert_eq!(
            found("pnpm-lock.yaml", "packages:\n\n  /@s/a/1.0.0_x@1:\n    dev: false\n  /b/2.0.0:\n    dev: true\n"),
            ["@s/a 1.0.0", "b 2.0.0"]
        );
        let go = "module x\n\ngo 1.22\n\nrequire example.com/a v1.2.3\n\nrequire (\n\texample.com/b v0.0.0-20200101000000-abcdefabcdef // indirect\n\tgithub.com/C/d/v2 v2.0.0+incompatible\n)\n\nreplace (\n\texample.com/a => ../a\n)\n";
        assert_eq!(
            found("go.mod", go),
            [
                "example.com/a 1.2.3!",
                "example.com/b 0.0.0-20200101000000-abcdefabcdef",
                "github.com/C/d/v2 2.0.0+incompatible!"
            ]
        );
        let uv = "version = 1\n[[package]]\nname = \"A_b\"\nversion = \"1.0\"\nsource = { registry = \"https://pypi.org/simple\" }\n[[package]]\nname = \"own\"\nversion = \"0\"\nsource = { editable = \".\" }\n[[package]]\nname = \"c\"\nversion = \"2\"\nsource = { registry = \"https://pypi.example/simple\" }\n";
        assert_eq!(found("uv.lock", uv), ["a-b 1.0", "c 2 private"]);
        assert_eq!(
            found(
                "Pipfile.lock",
                r#"{"default":{"a":{"version":"==1.0"}},"develop":{"b":{"version":"==2"},"c":{"git":"x"}}}"#
            ),
            ["a 1.0", "b 2"]
        );
        assert_eq!(
            found(
                "requirements.txt",
                "# x\nDjango[argon2]==4.2.1 ; python_version > '3'\nflask>=2\nb == 1.0 \\\n  --hash=sha256:x\nw==1.*\n-r other.txt\n"
            ),
            ["b 1.0", "django 4.2.1"]
        );
        let gems = "GEM\n  remote: https://rubygems.org/\n  specs:\n    nokogiri (1.16.0-x86_64-linux)\n      racc (~> 1.4)\n    racc (1.7.3)\n\nPLATFORMS\n  x86_64-linux\n\nDEPENDENCIES\n  nokogiri (~> 1.16)\n\nBUNDLED WITH\n   2.5.0\n";
        assert_eq!(found("Gemfile.lock", gems), ["nokogiri 1.16.0!", "racc 1.7.3"]);
        assert_eq!(
            found(
                "composer.lock",
                r#"{"packages":[{"name":"A/b","version":"v1.2.0","license":["MIT","GPL-2.0"]}],"packages-dev":[]}"#
            ),
            ["a/b 1.2.0 MIT OR GPL-2.0"]
        );
        assert_eq!(
            found(
                "packages.lock.json",
                r#"{"dependencies":{"net8.0":{"A.B":{"type":"Direct","resolved":"1.0.0"},"c":{"type":"Transitive","resolved":"2.0.0"},"own":{"type":"Project"}}}}"#
            ),
            ["a.b 1.0.0!", "c 2.0.0"]
        );
        assert_eq!(
            found(
                "gradle.lockfile",
                "# This is a Gradle generated file\ncom.a:b:1.0=compileClasspath,runtimeClasspath\nempty=annotationProcessor\n"
            ),
            ["com.a:b 1.0"]
        );
        let pom = "<project xmlns='http://maven.apache.org/POM/4.0.0'><groupId>g</groupId><version>9</version><properties><v>1.2</v></properties><dependencyManagement><dependencies><dependency><groupId>m</groupId><artifactId>n</artifactId><version>3</version></dependency></dependencies></dependencyManagement><dependencies><dependency><groupId>a</groupId><artifactId>b</artifactId><version>${v}</version></dependency><dependency><groupId>${project.groupId}</groupId><artifactId>c</artifactId><version>${project.version}</version></dependency><dependency><groupId>a</groupId><artifactId>d</artifactId></dependency></dependencies></project>";
        assert_eq!(found("pom.xml", pom), ["a:b 1.2!", "g:c 9!", "m:n 3"]);
    }

    #[test]
    fn one_file_is_read_for_each_folder_and_ecosystem() {
        let all = [
            "yarn.lock",
            "package-lock.json",
            "api/go.mod",
            "api/requirements.txt",
            "api/uv.lock",
            "x/node_modules/a/yarn.lock",
            "README.md",
        ];
        assert_eq!(choose(all), ["api/go.mod", "api/uv.lock", "package-lock.json"]);
    }

    proptest! {
        #[test]
        fn a_damaged_file_does_no_harm(which in 0..KNOWN.len(), text in "([ a-z@/:\"'{}\\[\\]=.0-9\n$<>()-]{0,40}\n?){0,8}") {
            let _ = read(KNOWN[which].0, &text);
        }
    }
}
