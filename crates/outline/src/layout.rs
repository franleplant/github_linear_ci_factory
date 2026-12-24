//! Which folders are parts, and what a name written in one file leads to.

use crate::manifest::{dependencies, is_manifest, provides};
use std::collections::{BTreeMap, BTreeSet};
use symbols::Language;

/// One part of a repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// Its folder. Empty for everything that is in no other part.
    pub path: String,
    /// The package it is, if it is one.
    pub package: Option<String>,
    pub files: usize,
    /// The packages of this repository that it says it uses, by the path of their part, with the
    /// file that says so and the line.
    pub declared: BTreeMap<String, (String, u32)>,
}
/// All files of a repository, and how they are divided.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub parts: Vec<Part>,
    files: BTreeSet<String>,
    /// Files by their name alone.
    named: BTreeMap<String, Vec<String>>,
    /// Folders of packages, by the names that code uses for them.
    packages: BTreeMap<String, String>,
    /// The packages that each Rust package says it uses, by its folder and by the names in code.
    crates: BTreeMap<String, BTreeSet<String>>,
    /// Go modules with their folders.
    modules: Vec<(String, String)>,
}

/// With more parts than this nobody sees anything. The smallest ones join the rest.
const MOST: usize = 300;
/// Folders with what others wrote, or what tools made.
const NOT_OURS: [&str; 9] =
    ["node_modules", "vendor", "third_party", "target", "dist", "build", "testdata", "fixtures", "__pycache__"];
/// Folders that only hold others.
const HOLDERS: [&str; 10] = ["src", "lib", "app", "internal", "pkg", "cmd", "packages", "apps", "services", "crates"];

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |p| p.0)
}
fn join(a: &str, b: &str) -> String {
    match (a, b) {
        ("", b) => b.into(),
        (a, "") => a.into(),
        (a, b) => format!("{a}/{b}"),
    }
}
/// Whether `path` is `within`, or somewhere in it.
pub fn is_in(path: &str, within: &str) -> bool {
    within.is_empty() || path.strip_prefix(within).is_some_and(|r| r.is_empty() || r.starts_with('/'))
}
fn is_ours(path: &str) -> bool {
    path.split('/').all(|p| !p.starts_with('.') && !NOT_OURS.contains(&p))
}
/// Whether the text of this file is needed to find the parts.
pub fn is_wanted(path: &str) -> bool {
    is_manifest(path) && is_ours(path)
}

impl Layout {
    /// From the paths of all files, and the text of those that [`is_wanted`].
    pub fn new(files: BTreeSet<String>, manifests: &BTreeMap<String, String>) -> Self {
        let mut l = Layout::default();
        let mut found: BTreeMap<String, Option<String>> = BTreeMap::new();
        for (path, text) in manifests.iter().filter(|(p, _)| files.contains(*p) && is_wanted(p)) {
            let (at, name) = (folder(path).to_owned(), provides(path, text));
            if path.ends_with("go.mod")
                && let Some(n) = &name
            {
                l.modules.push((n.clone(), at.clone()));
            }
            if let Some(n) = &name {
                l.packages.insert(n.clone(), at.clone());
                l.packages.entry(n.replace('-', "_")).or_insert_with(|| at.clone());
            }
            if path.ends_with("Cargo.toml") {
                let names = dependencies(path, text).into_keys().map(|n| n.replace('-', "_"));
                // Its tests and programs also use it by its own name.
                l.crates.insert(at.clone(), names.chain(name.iter().map(|n| n.replace('-', "_"))).collect());
            }
            let known = found.entry(at).or_default();
            *known = known.take().or(name);
        }
        // The longest first, so that a module inside another one is found before it.
        l.modules.sort_by_key(|m| std::cmp::Reverse(m.0.len()));
        let mut paths: BTreeSet<String> = found.keys().filter(|p| !p.is_empty()).cloned().collect();
        let packages = paths.clone();
        let tops: BTreeSet<&str> = files.iter().filter_map(|f| f.split_once('/')).map(|f| f.0).collect();
        for top in tops.into_iter().filter(|t| is_ours(t)) {
            if !packages.iter().any(|p| is_in(p, top)) {
                split(&files, top, HOLDERS.contains(&top), &mut paths);
            }
        }
        l.parts = paths
            .into_iter()
            .map(|path| Part {
                package: found.get(&path).cloned().flatten(),
                path,
                files: 0,
                declared: BTreeMap::new(),
            })
            .collect();
        l.parts.insert(
            0,
            Part {
                path: String::new(),
                package: found.get("").cloned().flatten(),
                files: 0,
                declared: BTreeMap::new(),
            },
        );
        l.count(&files);
        if l.parts.len() > MOST {
            let mut sizes: Vec<usize> = l.parts.iter().skip(1).map(|p| p.files).collect();
            sizes.sort_unstable_by(|a, b| b.cmp(a));
            let least = sizes[MOST - 2];
            let mut left = MOST - 1;
            l.parts.retain(|p| {
                let stays = p.path.is_empty() || (p.files >= least && left > 0);
                left -= usize::from(stays && !p.path.is_empty());
                stays
            });
            l.count(&files);
        }
        l.parts.retain(|p| p.files > 0 || p.path.is_empty());
        for f in &files {
            let name = f.rsplit('/').next().unwrap_or(f);
            if matches!(Language::of(name), Some(Language::Java | Language::Lean | Language::Python)) {
                l.named.entry(name.to_owned()).or_default().push(f.clone());
            }
        }
        l.files = files;
        for (path, text) in manifests {
            // What all packages of a workspace may use is used by none of them yet.
            if path.ends_with("Cargo.toml") && provides(path, text).is_none() {
                continue;
            }
            let own = l.part_of(path).to_owned();
            for name in dependencies(path, text).keys() {
                let Some(to) = l.packages.get(name).map(|at| l.part_of(at).to_owned()).filter(|to| *to != own) else {
                    continue;
                };
                let line = (1..).zip(text.lines()).find(|(_, t)| t.contains(name.as_str())).map_or(1, |t| t.0);
                if let Some(p) = l.parts.iter_mut().find(|p| p.path == own) {
                    p.declared.entry(to).or_insert_with(|| (path.clone(), line));
                }
            }
        }
        l
    }
    fn count(&mut self, files: &BTreeSet<String>) {
        let mut n: BTreeMap<String, usize> = BTreeMap::new();
        for f in files {
            *n.entry(self.part_of(f).to_owned()).or_default() += 1;
        }
        for p in &mut self.parts {
            p.files = n.get(&p.path).copied().unwrap_or(0);
        }
    }
    /// The path of the part that a file or folder is in.
    pub fn part_of(&self, path: &str) -> &str {
        part_of(self.parts.iter().map(|p| p.path.as_str()), path)
    }

    /// The file or folder of this repository that `name`, written in the file `from`, leads to.
    /// Nothing for what comes from elsewhere, or cannot be told by its name.
    pub fn leads_to(&self, from: &str, name: &str) -> Option<String> {
        match Language::of(from)? {
            Language::Rust => self.rust(from, name),
            Language::TypeScript | Language::Tsx | Language::JavaScript => self.web(from, name),
            Language::Python => self.python(from, name),
            Language::Go => self.modules.iter().find_map(|(m, at)| {
                let rest = name.strip_prefix(m.as_str()).filter(|r| r.is_empty() || r.starts_with('/'))?;
                Some(join(at, rest.trim_start_matches('/'))).filter(|p| self.is_there(p))
            }),
            Language::Java => {
                // The class, or what holds the name that was asked for.
                let parts: Vec<&str> = name.split('.').collect();
                (1..=parts.len()).rev().find_map(|n| self.ending(&format!("{}.java", parts[..n].join("/")), from))
            }
            Language::Lean => self.ending(&format!("{}.lean", name.replace('.', "/")), from),
        }
    }
    /// Whether a name can lead to another part, now or once other files are there. As long as the
    /// parts and the names of packages are the same, this is too.
    pub fn may_lead(&self, from: &str, name: &str) -> bool {
        let own = self.part_of(from);
        match Language::of(from) {
            None => false,
            Some(Language::Rust) => match name.split("::").next() {
                Some("crate") => {
                    let mut at = folder(from);
                    while !at.is_empty() && at.rsplit('/').next() != Some("src") {
                        at = folder(at);
                    }
                    // Something in its package is another part.
                    self.parts.iter().any(|p| p.path != own && is_in(&p.path, at)) || self.part_of(at) != own
                }
                first => first.is_some_and(|f| self.another_crate(from, f).is_some()),
            },
            Some(Language::TypeScript | Language::Tsx | Language::JavaScript) if name.starts_with('.') => {
                beside(from, name).is_some_and(|at| self.part_of(&at) != own)
            }
            Some(Language::TypeScript | Language::Tsx | Language::JavaScript) => {
                self.packages.keys().any(|p| is_in(name, p))
            }
            Some(Language::Go) => self.modules.iter().any(|m| is_in(name, &m.0)),
            Some(Language::Python | Language::Java | Language::Lean) => true,
        }
    }
    /// Whether there is a file, or a folder with something in it, at this path.
    fn is_there(&self, path: &str) -> bool {
        self.files.contains(path) || self.is_folder(path)
    }
    fn is_folder(&self, path: &str) -> bool {
        let inside = format!("{path}/");
        path.is_empty() || self.files.range(inside.clone()..).next().is_some_and(|f| f.starts_with(&inside))
    }
    /// The file whose path ends this way, and if there are several, the one closest to `from`.
    fn ending(&self, end: &str, from: &str) -> Option<String> {
        let all = self.named.get(end.rsplit('/').next()?)?;
        let fits = all.iter().filter(|f| f.strip_suffix(end).is_some_and(|b| b.is_empty() || b.ends_with('/')));
        let shared = |f: &&String| f.split('/').zip(from.split('/')).take_while(|(a, b)| a == b).count();
        fits.max_by_key(shared).cloned()
    }
    /// The folder of the package that a file calls by this name. It has to say that it uses it,
    /// because a module of its own can have the same name.
    fn another_crate(&self, from: &str, name: &str) -> Option<&String> {
        let mut at = folder(from);
        let uses = loop {
            if let Some(uses) = self.crates.get(at) {
                break uses;
            }
            at = if at.is_empty() { return None } else { folder(at) };
        };
        let there = self.packages.get(name).filter(|_| uses.contains(name))?;
        self.crates.contains_key(there).then_some(there)
    }
    fn rust(&self, from: &str, name: &str) -> Option<String> {
        let mut parts = name.split("::");
        let first = parts.next()?;
        if first != "crate" {
            return self.another_crate(from, first).cloned();
        }
        // The nearest `src` folder that belongs to a package.
        let mut at = folder(from);
        let root = loop {
            if at.rsplit('/').next() == Some("src") {
                break at;
            }
            at = at.rsplit_once('/')?.0;
        };
        let mut best = root.to_owned();
        for p in parts {
            let next = join(&best, p);
            if self.files.contains(&format!("{next}.rs")) && !self.is_folder(&next) {
                return Some(format!("{next}.rs"));
            }
            if !self.is_folder(&next) {
                break;
            }
            best = next;
        }
        Some(best)
    }
    fn web(&self, from: &str, name: &str) -> Option<String> {
        if !name.starts_with('.') {
            // `@shop/ui/button` is something inside of the package `@shop/ui`.
            let mut at = name;
            loop {
                if let Some(p) = self.packages.get(at).filter(|p| self.files.contains(&join(p, "package.json"))) {
                    return Some(p.clone());
                }
                at = at.rsplit_once('/')?.0;
            }
        }
        let at = beside(from, name)?;
        // Code asks for `a.js` where the file is `a.ts`.
        let bare = at.strip_suffix(".js").or(at.strip_suffix(".jsx")).unwrap_or(&at);
        let ends = ["ts", "tsx", "js", "jsx", "mts", "mjs", "d.ts"];
        let file = ends.iter().map(|e| format!("{bare}.{e}")).find(|f| self.files.contains(f));
        file.or_else(|| Some(at).filter(|p| self.is_there(p)))
    }
    fn python(&self, from: &str, name: &str) -> Option<String> {
        let names = name.trim_start_matches('.');
        let dots = name.len() - names.len();
        let parts: Vec<&str> = names.split('.').filter(|p| !p.is_empty()).collect();
        if dots > 0 {
            let mut at = folder(from);
            for _ in 1..dots {
                at = if at.is_empty() { return None } else { folder(at) };
            }
            return Some(self.deepest(at, &parts).unwrap_or_else(|| at.into()));
        }
        // From the folder of the file up, and then wherever a package of that name begins.
        let mut at = folder(from);
        loop {
            if let Some(found) = self.deepest(at, &parts) {
                return Some(found);
            }
            if at.is_empty() {
                break;
            }
            at = folder(at);
        }
        let first = parts.first()?;
        let inside = format!("/{first}/__init__.py");
        let init = self.named.get("__init__.py").into_iter().flatten().find(|f| f.ends_with(&inside));
        let root = init.map(|f| folder(folder(f)))?;
        self.deepest(root, &parts)
    }
    /// The module that is furthest along these names. At least the first has to be there.
    fn deepest(&self, at: &str, parts: &[&str]) -> Option<String> {
        let mut found = None;
        let mut here = at.to_owned();
        for p in parts {
            here = join(&here, p);
            let file = format!("{here}.py");
            if self.files.contains(&file) {
                return Some(file);
            }
            if !self.is_folder(&here) {
                break;
            }
            found = Some(here.clone());
        }
        found
    }
}

/// What a path is that starts from the folder of a file. Nothing, if it leads out of the repository.
fn beside(from: &str, name: &str) -> Option<String> {
    let mut at: Vec<&str> = folder(from).split('/').filter(|p| !p.is_empty()).collect();
    for p in name.split('/') {
        match p {
            "" | "." => {}
            ".." => drop(at.pop()?),
            p => at.push(p),
        }
    }
    Some(at.join("/"))
}

/// The deepest of these folders that a path is in. Nothing but the whole repository, if there is
/// no other.
pub fn part_of<'a>(parts: impl Iterator<Item = &'a str>, path: &str) -> &'a str {
    parts.filter(|p| is_in(path, p)).max_by_key(|p| p.len()).unwrap_or("")
}

/// A folder as one part, or as many if it only holds others.
fn split(files: &BTreeSet<String>, at: &str, holds: bool, out: &mut BTreeSet<String>) {
    let start = format!("{at}/");
    let inside = || files.range(start.clone()..).take_while(|f| f.starts_with(&start)).map(|f| &f[start.len()..]);
    let folders: BTreeSet<&str> =
        inside().filter_map(|f| f.split_once('/')).map(|f| f.0).filter(|f| is_ours(f)).collect();
    let direct = inside().filter(|f| !f.contains('/')).count();
    let one = folders.iter().next().filter(|_| folders.len() == 1);
    match one {
        // `src/shop/…`, and Java's `src/main/java/com/shop/…`.
        Some(only) if holds && direct <= 1 => split(files, &join(at, only), true, out),
        _ if holds && at == "src" && folders.contains("main") => {
            for f in folders {
                split(files, &join(at, f), f == "main", out);
            }
        }
        _ if holds && folders.len() > 1 => {
            // What is directly in it stays together.
            if direct > 0 {
                out.insert(at.into());
            }
            out.extend(folders.into_iter().map(|f| join(at, f)));
        }
        _ => drop(out.insert(at.into())),
    }
}
