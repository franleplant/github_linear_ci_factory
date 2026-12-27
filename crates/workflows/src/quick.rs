//! Checks for a repository that has none, proposed from what is in it (CI-1). Only well-known files are
//! looked at. What they say is used if it is plain, such as a version number, and never as a part of a
//! command: the text that is proposed holds nothing that somebody in the repository could have worded.

use crate::in_code::{Code, Repositories};
use crate::model::{Status, Workflow};
use crate::ops::operation;
use kernel::*;
use rules::access::Level;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Propose>()
}

operation!(Propose: ProposeIn => Proposal, "workflows.propose", "Propose checks", "Looks at the files of a repository and proposes a workflow that tests it. Nothing is saved: to accept it, save the text with `on` set.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowsProposeIn")]
pub struct ProposeIn {
    pub repo: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowProposal")]
pub struct Proposal {
    /// The workflow, ready to be saved. Absent if nothing in the repository says how to test it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// What it does, and which file each part comes from.
    pub parts: Vec<Part>,
    /// Folders that look like they need a check, but that say nothing about how to test them.
    pub without: Vec<String>,
    /// The version it was made for. Absent while the repository is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// How many workflows the repository already has.
    pub already: usize,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowProposalPart")]
pub struct Part {
    pub step: String,
    /// The file that shows how, such as `web/package.json`.
    pub from: String,
    pub image: String,
    pub commands: Vec<String>,
    /// Addresses it can reach, to fetch what it needs.
    pub reach: Vec<String>,
}
impl Query for Propose {
    fn run(v: &View, i: ProposeIn) -> Result<Proposal, Fault> {
        let place = Scope::repo(&i.repo);
        v.require(&place, Level::Read)?;
        let code = v.service::<Repositories>()?.0.clone();
        let already = v.by::<Workflow>("place", &(&place.0,), None, 100)?.items;
        let already = already.iter().filter(|w| w.status != Status::Removed).count();
        let Some(commit) = code.newest(v, &i.repo)? else { return Ok(Proposal { already, ..Proposal::default() }) };
        let (files, texts) = look(v, code.as_ref(), &i.repo, &commit)?;
        Ok(Proposal { commit: Some(commit), already, ..propose(&files, &texts) })
    }
}
type Seen = (BTreeSet<String>, BTreeMap<String, String>);
fn look(v: &View, code: &dyn Code, repo: &str, commit: &str) -> Result<Seen, Fault> {
    let files = code.files(v, repo, commit)?;
    let mut texts = BTreeMap::new();
    for path in files.iter().filter(|f| place_of(f).is_some_and(|(_, name)| READ.contains(&name))).take(60) {
        if let Some(t) = code.text(v, repo, commit, path)? {
            texts.insert(path.clone(), t);
        }
    }
    Ok((files.into_iter().collect(), texts))
}

/// The workflow that describes the workbenches of a repository, made from what is in it (CI-20).
pub(crate) fn workbench(v: &View, code: &dyn Code, repo: &str, commit: &str) -> Result<String, Fault> {
    let (files, texts) = look(v, code, repo, commit)?;
    let mut found = projects(&files, &texts, true).0;
    // What policy keeps out of reach would keep it from being turned on.
    let policy = v.policy(&Scope::repo(repo))?;
    for (.., w) in &mut found {
        w.reach.retain(|r| policy.of(&[(*r).to_owned()]).len() == 1);
    }
    Ok(environment(&found))
}
/// What someone needs who works on the code of a repository, going by what is in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tools {
    /// The container image with the programs for it.
    pub image: String,
    /// Where it fetches what it needs.
    pub reach: Vec<String>,
}
/// The tools for the newest version of a repository. None if nothing in it says what it needs.
pub fn tools(v: &View, repo: &str) -> Result<Option<Tools>, Fault> {
    let Ok(code) = v.service::<Repositories>().map(|r| r.0.clone()) else { return Ok(None) };
    let Some(commit) = code.newest(v, repo)? else { return Ok(None) };
    let (files, texts) = look(v, code.as_ref(), repo, &commit)?;
    let Some(mut tools) = suited(&projects(&files, &texts, true).0) else { return Ok(None) };
    // What policy keeps out of reach would keep a workflow from being turned on.
    let policy = v.policy(&Scope::repo(repo))?;
    tools.reach.retain(|r| policy.of(std::slice::from_ref(r)).len() == 1);
    Ok(Some(tools))
}
/// One image has the tools for one kind of project. The nearest to the top decides.
fn suited(found: &[Found]) -> Option<Tools> {
    let image = &found.iter().min_by_key(|f| f.1.matches('/').count())?.3.image;
    let with = found.iter().filter(|f| f.3.image == *image);
    let reach: BTreeSet<&str> = with.flat_map(|f| f.3.reach.iter().copied()).collect();
    Some(Tools { image: image.clone(), reach: reach.into_iter().map(str::to_owned).collect() })
}

/// The commands of a check that only prepare what the others need.
const PREPARES: [&str; 13] = [
    "npm install",
    "npm ci",
    "corepack ",
    "pnpm install",
    "yarn install",
    "bun install",
    "rustup component",
    "pip install",
    "uv sync",
    "poetry install",
    "poetry run pip",
    "bundle install",
    "composer install",
];
fn environment(found: &[Found]) -> String {
    let mut t = String::from(
        "name = \"Workbenches\"\nabout = \"What people get who open a workbench here\"\n\
         # Nothing starts it. Change it as you like: whoever opens a workbench next gets the new one.\n",
    );
    // One image has the tools for one kind of project. The nearest to the top decides.
    let first = found.iter().min_by_key(|f| f.1.matches('/').count());
    let image = first.map_or("docker.io/library/buildpack-deps:stable", |f| &f.3.image);
    let (with, without): (Vec<&Found>, Vec<&Found>) = found.iter().partition(|f| f.3.image == image);
    let reach: BTreeSet<&str> = with.iter().flat_map(|f| f.3.reach.iter().copied()).collect();
    if !reach.is_empty() {
        let _ = write!(
            t,
            "\n# Where it fetches what it needs. It cannot reach anything else.\n[may]\nreach = [{}]\n",
            list(reach)
        );
    }
    let _ = write!(t, "\n[[steps]]\nid = \"workbench\"\nimage = \"{image}\"\n");
    let mut setup = String::new();
    let mut caches = Vec::new();
    for (step, folder, from, w) in &with {
        let ready: Vec<&String> = w.commands.iter().filter(|c| PREPARES.iter().any(|p| c.starts_with(p))).collect();
        if !ready.is_empty() {
            let _ = writeln!(setup, "# From {from}");
            let there = folder.trim_end_matches('/');
            let (open, close) = if there.is_empty() { (String::new(), "") } else { (format!("(cd {there} && "), ")") };
            for c in ready {
                let _ = writeln!(setup, "{open}{c}{close}");
            }
        }
        for (name, paths) in &w.cache {
            // What is in its own folder is the work itself, and is not put in place of it.
            let paths: Vec<&str> = paths.iter().copied().filter(|p| p.starts_with('/')).collect();
            if !paths.is_empty() {
                let key = w.key.iter().map(|k| format!("{folder}{k}"));
                let cache = format!("{{ name = \"{step}-{name}\", paths = [{}], key = [{}] }}", list(paths), list(key));
                caches.push(cache);
            }
        }
    }
    if !setup.is_empty() {
        let _ = write!(t, "setup = \"\"\"\n{setup}\"\"\"\n");
    }
    if !caches.is_empty() {
        let _ = writeln!(t, "cache = [{}]", caches.join(", "));
    }
    t.push_str("# It stops when nobody used it for so many minutes, and keeps what was not pushed for so many days.\n");
    t.push_str("workbench = { idle = 30, keep = 14 }\n");
    for (_, _, from, _) in without {
        let _ = writeln!(t, "# {from} needs another image, so nothing is prepared for it.");
    }
    t
}

/// The files whose contents matter.
const READ: [&str; 14] = [
    "package.json",
    ".nvmrc",
    ".node-version",
    "go.mod",
    "pyproject.toml",
    ".python-version",
    "Gemfile.lock",
    ".ruby-version",
    "Makefile",
    "requirements.txt",
    "uv.lock",
    "Cargo.toml",
    "composer.json",
    "global.json",
];
/// Folders with code of others, or that only stand for something.
const PASSED: [&str; 12] = [
    "node_modules",
    "vendor",
    "third_party",
    "examples",
    "example",
    "fixtures",
    "testdata",
    "test",
    "tests",
    "docs",
    "dist",
    "templates",
];

/// The folder, with a slash at its end unless it is the top, and the name. None if it is not looked at.
fn place_of(path: &str) -> Option<(&str, &str)> {
    let (folder, name) = path.rfind('/').map_or(("", path), |i| path.split_at(i + 1));
    let parts: Vec<&str> = folder.split('/').filter(|p| !p.is_empty()).collect();
    let plain = |p: &&str| {
        p.starts_with(|c: char| c.is_ascii_alphanumeric())
            && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
            && !PASSED.contains(p)
    };
    (parts.len() <= 2 && parts.iter().all(plain)).then_some((folder, name))
}

/// A version such as `22` or `3.12.1`, at the start of `s`.
fn number(s: &str) -> Option<String> {
    let s = s.trim().trim_start_matches(['v', '>', '=', '~', '^', ' ']);
    let end = s.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(s.len());
    let n = s[..end].trim_end_matches('.');
    (!n.is_empty() && n.len() < 12 && n.split('.').all(|p| !p.is_empty())).then(|| n.to_owned())
}

struct Folder<'a> {
    /// Also what says nothing about how to test it.
    anyway: bool,
    at: &'a str,
    files: &'a BTreeSet<String>,
    texts: &'a BTreeMap<String, String>,
}
impl Folder<'_> {
    fn has(&self, name: &str) -> bool {
        self.files.contains(&format!("{}{name}", self.at))
    }
    fn first<'n>(&self, names: &[&'n str]) -> Option<&'n str> {
        names.iter().copied().find(|n| self.has(n))
    }
    fn text(&self, name: &str) -> &str {
        self.texts.get(&format!("{}{name}", self.at)).map_or("", String::as_str)
    }
    /// Whether any file inside fits.
    fn any(&self, f: impl Fn(&str) -> bool) -> bool {
        let inside = self.files.range(self.at.to_owned()..).map_while(|p| p.strip_prefix(self.at));
        inside.filter(|p| !p.contains("node_modules/")).any(f)
    }
}

#[derive(Default)]
struct Way {
    image: String,
    commands: Vec<String>,
    reach: Vec<&'static str>,
    cache: Vec<(&'static str, Vec<&'static str>)>,
    /// The files that say whether the cache is still right.
    key: Vec<&'static str>,
    junit: Option<&'static str>,
}
impl Way {
    fn new(image: impl Into<String>, reach: &[&'static str]) -> Way {
        Way { image: image.into(), reach: reach.to_vec(), ..Way::default() }
    }
    fn run(&mut self, commands: &[&str]) {
        self.commands.extend(commands.iter().map(|c| (*c).to_owned()));
    }
}

fn node(f: &Folder) -> Option<Way> {
    let package: serde_json::Value = serde_json::from_str(f.text("package.json")).ok()?;
    let script = |n: &str| package["scripts"][n].as_str().filter(|s| !s.contains("no test specified")).is_some();
    let wanted: Vec<&str> =
        ["lint", "typecheck", "type-check", "build", "test"].into_iter().filter(|s| script(s)).collect();
    if wanted.is_empty() && !f.anyway {
        return None;
    }
    let said = [f.text(".nvmrc"), f.text(".node-version"), package["engines"]["node"].as_str().unwrap_or("")];
    let version = said.into_iter().find_map(number).unwrap_or_else(|| "24".into());
    let mut w = Way::new(format!("docker.io/library/node:{version}"), &["registry.npmjs.org"]);
    let run = if f.has("pnpm-lock.yaml") {
        w.run(&["npm install --global corepack@latest", "corepack enable", "pnpm install --frozen-lockfile"]);
        w.key = vec!["pnpm-lock.yaml"];
        w.cache = vec![("pnpm", vec!["/root/.local/share/pnpm/store"])];
        "pnpm run"
    } else if f.has("yarn.lock") {
        w.reach.push("registry.yarnpkg.com");
        w.reach.push("repo.yarnpkg.com");
        w.run(&[
            "npm install --global --force corepack@latest",
            "corepack enable",
            "yarn install --immutable || yarn install --frozen-lockfile",
        ]);
        w.key = vec!["yarn.lock"];
        "yarn run"
    } else if let Some(lock) = f.first(&["bun.lock", "bun.lockb"]) {
        w.image = "docker.io/oven/bun:1".into();
        w.run(&["bun install --frozen-lockfile"]);
        w.key = vec![lock];
        w.cache = vec![("bun", vec!["/root/.bun/install/cache"])];
        "bun run"
    } else {
        let lock = f.first(&["package-lock.json", "npm-shrinkwrap.json"]);
        w.run(&[if lock.is_some() { "npm ci" } else { "npm install" }]);
        w.key = vec![lock.unwrap_or("package.json")];
        w.cache = vec![("npm", vec!["/root/.npm"])];
        "npm run"
    };
    // These name only files unless they are asked, and then nobody sees which tests ran.
    let test = package["scripts"]["test"].as_str().unwrap_or_default();
    let each =
        names_each(test).map_or(String::new(), |f| format!("{}{f}", if run == "npm run" { " -- " } else { " " }));
    w.commands.extend(wanted.iter().map(|s| format!("{run} {s}{}", if *s == "test" { each.as_str() } else { "" })));
    Some(w)
}
/// What to add to a script so that its test program names each test, if it is one that needs that.
fn names_each(script: &str) -> Option<&'static str> {
    // Only what comes last gets what is added.
    let last = script.rsplit(['&', '|', ';']).next()?;
    let mut words = last.split_whitespace().skip_while(|w| w.contains('=') || *w == "npx" || *w == "cross-env");
    match words.next()? {
        "vitest" if !last.contains("--reporter") => Some("--reporter=verbose"),
        "jest" if !["--verbose", "--reporters", "--json", "--silent"].iter().any(|f| last.contains(f)) => {
            Some("--verbose")
        }
        _ => None,
    }
}
fn rust(f: &Folder) -> Option<Way> {
    let mut w = Way::new("docker.io/library/rust:1", &["index.crates.io", "static.crates.io"]);
    let formatted = f.first(&["rustfmt.toml", ".rustfmt.toml"]).is_some();
    let linted = f.first(&["clippy.toml", ".clippy.toml"]).is_some() || f.text("Cargo.toml").contains("lints.clippy]");
    // The version that the repository names is fetched by the tool itself.
    if formatted || linted || f.first(&["rust-toolchain.toml", "rust-toolchain"]).is_some() {
        w.reach.push("static.rust-lang.org");
    }
    if formatted {
        w.run(&["rustup component add rustfmt", "cargo fmt --all --check"]);
    }
    if linted {
        w.run(&["rustup component add clippy", "cargo clippy --workspace --all-targets"]);
    }
    let locked = f.has("Cargo.lock");
    w.run(&[if locked { "cargo test --workspace --locked" } else { "cargo test --workspace" }]);
    w.key = vec![if locked { "Cargo.lock" } else { "Cargo.toml" }];
    w.cache = vec![("cargo", vec!["/usr/local/cargo/registry", "target"])];
    Some(w)
}
fn go(f: &Folder) -> Option<Way> {
    let version = f.text("go.mod").lines().find_map(|l| number(l.strip_prefix("go ")?));
    let mut w = Way::new(
        format!("docker.io/library/golang:{}", version.unwrap_or_else(|| "1".into())),
        &["proxy.golang.org", "sum.golang.org"],
    );
    w.run(&["go vet ./...", "go test -v ./..."]);
    w.key = vec![if f.has("go.sum") { "go.sum" } else { "go.mod" }];
    w.cache = vec![("go", vec!["/go/pkg/mod", "/root/.cache/go-build"])];
    Some(w)
}
fn python(f: &Folder) -> Option<Way> {
    let is_test = |p: &str| {
        let name = p.rsplit('/').next().unwrap_or(p);
        p.ends_with(".py") && (name.starts_with("test_") || name.ends_with("_test.py") || name == "tests.py")
    };
    if !f.any(is_test) && !f.anyway {
        return None;
    }
    let project: toml::Table = f.text("pyproject.toml").parse().unwrap_or_default();
    let about = project.get("project");
    let asked = about.and_then(|p| p.get("requires-python")?.as_str()).unwrap_or("");
    let version = number(f.text(".python-version"))
        .or_else(|| number(asked))
        .filter(|v| v.starts_with("3."))
        .unwrap_or_else(|| "3.13".into());
    let mut w = Way::new(format!("docker.io/library/python:{version}"), &["pypi.org", "files.pythonhosted.org"]);
    w.cache = vec![("pip", vec!["/root/.cache/pip"])];
    let mut start = "";
    if f.has("uv.lock") {
        w.run(&["pip install uv", "uv sync --frozen --all-extras --all-groups"]);
        w.key = vec!["uv.lock"];
        start = "uv run --frozen --with pytest ";
    } else if f.has("poetry.lock") {
        w.run(&["pip install poetry", "poetry install", "poetry run pip install pytest"]);
        w.key = vec!["poetry.lock"];
        start = "poetry run ";
    } else {
        let lists = [
            "requirements.txt",
            "requirements-dev.txt",
            "requirements-test.txt",
            "dev-requirements.txt",
            "test-requirements.txt",
        ];
        for l in lists.into_iter().filter(|l| f.has(l)) {
            w.commands.push(format!("pip install -r {l}"));
            w.key.push(l);
        }
        if project.contains_key("build-system") || about.is_some() || f.has("setup.py") {
            let extra = about.and_then(|p| p.get("optional-dependencies")?.as_table());
            let extra =
                ["test", "tests", "testing", "dev"].into_iter().find(|e| extra.is_some_and(|x| x.contains_key(*e)));
            w.commands.push(extra.map_or("pip install -e .".into(), |e| format!("pip install -e '.[{e}]'")));
            w.key.extend(f.first(&["pyproject.toml", "setup.py"]));
        }
    }
    let texts = [f.text("requirements.txt"), f.text("pyproject.toml")].concat().to_lowercase();
    if f.has("manage.py") && !texts.contains("pytest") {
        w.commands.push(format!("{start}python manage.py test"));
    } else {
        if start.is_empty() {
            w.run(&["pip install pytest"]);
        }
        w.commands.push(format!("{start}python -m pytest --junitxml=results.xml"));
        w.junit = Some("results.xml");
    }
    if w.key.is_empty() {
        w.cache.clear();
    }
    Some(w)
}
fn maven(_: &Folder) -> Option<Way> {
    let mut w = Way::new("docker.io/library/maven:3-eclipse-temurin-21", &["repo.maven.apache.org"]);
    w.run(&["mvn --batch-mode verify"]);
    w.key = vec!["pom.xml"];
    w.cache = vec![("maven", vec!["/root/.m2/repository"])];
    w.junit = Some("**/target/surefire-reports/*.xml");
    Some(w)
}
fn gradle(f: &Folder) -> Option<Way> {
    let hosts = ["repo.maven.apache.org", "plugins.gradle.org", "plugins-artifacts.gradle.org"];
    let mut w = Way::new("docker.io/library/gradle:8-jdk21", &hosts);
    if f.has("gradlew") && f.has("gradle/wrapper/gradle-wrapper.jar") {
        w.image = "docker.io/library/eclipse-temurin:21".into();
        w.reach.extend(["services.gradle.org", "github.com", "release-assets.githubusercontent.com"]);
        w.run(&["sh ./gradlew --no-daemon check"]);
    } else {
        w.run(&["gradle --no-daemon check"]);
    }
    w.key = f.first(&["build.gradle.kts", "build.gradle"]).into_iter().collect();
    w.cache = vec![("gradle", vec!["/root/.gradle"])];
    w.junit = Some("**/build/test-results/**/*.xml");
    Some(w)
}
fn ruby(f: &Folder) -> Option<Way> {
    let test = if f.has(".rspec") || f.any(|p| p.starts_with("spec/") && p.ends_with("_spec.rb")) {
        "bundle exec rspec"
    } else if f.has("Rakefile") && f.any(|p| p.starts_with("test/") && p.ends_with(".rb")) {
        "bundle exec rake test"
    } else if f.anyway {
        ""
    } else {
        return None;
    };
    let version = number(f.text(".ruby-version")).unwrap_or_else(|| "3".into());
    let mut w = Way::new(format!("docker.io/library/ruby:{version}"), &["rubygems.org", "index.rubygems.org"]);
    w.run(&["bundle install", test]);
    w.key = vec![if f.has("Gemfile.lock") { "Gemfile.lock" } else { "Gemfile" }];
    w.cache = vec![("gems", vec!["/usr/local/bundle"])];
    Some(w)
}
fn php(f: &Folder) -> Option<Way> {
    if !f.anyway {
        f.first(&["phpunit.xml", "phpunit.xml.dist"])?;
    }
    let hosts = ["repo.packagist.org", "api.github.com", "codeload.github.com"];
    let mut w = Way::new("docker.io/library/composer:2", &hosts);
    w.run(&["composer install --no-interaction", "vendor/bin/phpunit --log-junit results.xml"]);
    w.key = vec![if f.has("composer.lock") { "composer.lock" } else { "composer.json" }];
    w.cache = vec![("composer", vec!["/tmp/cache"])];
    w.junit = Some("results.xml");
    Some(w)
}
fn dotnet(_: &Folder) -> Option<Way> {
    let mut w = Way::new("mcr.microsoft.com/dotnet/sdk:9.0", &["api.nuget.org"]);
    w.run(&["dotnet test"]);
    Some(w)
}
fn make(f: &Folder) -> Option<Way> {
    let target = |t: &str| f.text("Makefile").lines().any(|l| l.starts_with(&format!("{t}:")));
    let t = ["check", "test"].into_iter().find(|t| target(t))?;
    let mut w = Way::new("docker.io/library/buildpack-deps:stable", &[]);
    w.commands.push(format!("make {t}"));
    Some(w)
}

type Finds = fn(&Folder) -> Option<Way>;
/// What a kind of project is called, the files that show there is one, and how it is tested.
const KINDS: [(&str, &[&str], Finds); 9] = [
    ("node", &["package.json"], node),
    ("rust", &["Cargo.toml"], rust),
    ("go", &["go.mod"], go),
    ("python", &["pyproject.toml", "setup.py", "requirements.txt"], python),
    ("maven", &["pom.xml"], maven),
    ("gradle", &["build.gradle.kts", "build.gradle"], gradle),
    ("ruby", &["Gemfile"], ruby),
    ("php", &["composer.json"], php),
    ("dotnet", &["global.json"], dotnet),
];

/// The step, the folder, the file that shows how, and what to do.
type Found = (String, String, String, Way);
/// The projects in a repository, and the files of those that say nothing about how to test them.
fn projects(files: &BTreeSet<String>, texts: &BTreeMap<String, String>, anyway: bool) -> (Vec<Found>, Vec<String>) {
    let mut found: Vec<Found> = Vec::new();
    let mut without = Vec::new();
    for (kind, marks, how) in KINDS {
        // The shallowest file of a folder speaks for the folders in it.
        let mut at: Vec<(&str, &str)> = Vec::new();
        for (folder, name) in files.iter().filter_map(|f| place_of(f)) {
            if marks.contains(&name) && at.iter().all(|(f, _)| *f != folder) {
                at.push((folder, name));
            }
        }
        let all = at.clone();
        at.retain(|(f, _)| all.iter().all(|(o, _)| o == f || !f.starts_with(o)));
        for (folder, name) in at.into_iter().take(4) {
            let path = format!("{folder}{name}");
            match how(&Folder { anyway, at: folder, files, texts }) {
                Some(way) => {
                    let id: String = folder.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
                    let id = format!("{}{kind}", id.to_lowercase());
                    let id = if found.iter().any(|f| f.0 == id) { format!("{id}-{}", found.len()) } else { id };
                    found.push((id, folder.to_owned(), path, way));
                }
                None => without.push(path),
            }
        }
    }
    (found, without)
}
/// What to propose for these files, given the contents of those named in [`READ`].
pub fn propose(files: &BTreeSet<String>, texts: &BTreeMap<String, String>) -> Proposal {
    let (mut found, without) = projects(files, texts, false);
    if found.is_empty()
        && let Some(way) = make(&Folder { anyway: false, at: "", files, texts })
    {
        found.push(("make".into(), String::new(), "Makefile".into(), way));
    }
    if found.is_empty() {
        return Proposal { without, ..Proposal::default() };
    }
    let parts = found
        .iter()
        .map(|(step, _, from, w)| Part {
            step: step.clone(),
            from: from.clone(),
            image: w.image.clone(),
            commands: w.commands.clone(),
            reach: w.reach.iter().map(|r| (*r).to_owned()).collect(),
        })
        .collect();
    Proposal { text: Some(write(&found)), parts, without, ..Proposal::default() }
}

fn list<S: AsRef<str>>(all: impl IntoIterator<Item = S>) -> String {
    all.into_iter().map(|s| format!("{:?}", s.as_ref())).collect::<Vec<_>>().join(", ")
}
/// All that goes in here is made of plain characters, so that `{:?}` writes it as TOML does.
fn write(found: &[Found]) -> String {
    let mut t = String::from(
        "name = \"Checks\"\nabout = \"Tests each new version of any branch\"\n\
         on = [{ event = \"branch.moved\" }, { by_hand = true }]\n\
         # Every version gets its own result, also if the next one is already there.\nlimits = { overlap = \"both\" }\n",
    );
    let reach: BTreeSet<&str> = found.iter().flat_map(|f| f.3.reach.iter().copied()).collect();
    if !reach.is_empty() {
        let _ = write!(
            t,
            "\n# Where the steps fetch what they need. They cannot reach anything else.\n[may]\nreach = [{}]\n",
            list(reach)
        );
    }
    for (step, folder, from, w) in found {
        let _ = write!(t, "\n# From {from}\n[[steps]]\nid = \"{step}\"\n");
        if found.len() > 1 {
            t.push_str("needs = []\n");
        }
        let _ = write!(t, "image = \"{}\"\nenv = {{ CI = \"true\" }}\nrun = \"\"\"\n", w.image);
        if !folder.is_empty() {
            let _ = writeln!(t, "cd {}", folder.trim_end_matches('/'));
        }
        for c in &w.commands {
            let _ = writeln!(t, "{c}");
        }
        t.push_str("\"\"\"\n");
        for (name, paths) in &w.cache {
            let paths = paths.iter().map(|p| if p.starts_with('/') { (*p).to_owned() } else { format!("{folder}{p}") });
            let key = w.key.iter().map(|k| format!("{folder}{k}"));
            // One name for each folder, as the caches of two would replace each other.
            let _ = writeln!(
                t,
                "cache = [{{ name = \"{step}-{name}\", paths = [{}], key = [{}] }}]",
                list(paths),
                list(key)
            );
        }
        if let Some(j) = w.junit {
            let _ = writeln!(t, "keep = [{{ path = \"{folder}{j}\", format = \"junit\" }}]");
        }
        let check = if found.len() == 1 { "tests" } else { step.as_str() };
        let _ = write!(
            t,
            "# Reported for each version. Branch rules can require it by this name.\ncheck = \"{check}\"\nminutes = 30\n"
        );
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definition::{Known, problems, read};
    use proptest::prelude::*;

    fn made(files: &[(&str, &str)]) -> Proposal {
        let names = files.iter().map(|f| f.0.to_owned()).collect();
        propose(&names, &files.iter().map(|f| (f.0.to_owned(), f.1.to_owned())).collect())
    }
    #[test]
    fn a_repository_with_two_projects_gets_a_check_for_each() {
        let p = made(&[
            ("Cargo.toml", "[workspace]"),
            ("Cargo.lock", ""),
            ("crates/a/Cargo.toml", ""),
            ("rustfmt.toml", ""),
            (
                "web/package.json",
                r#"{"scripts":{"test":"vitest","build":"vite build","start":"x"},"engines":{"node":">=22.1"}}"#,
            ),
            ("web/package-lock.json", ""),
            ("web/node_modules/x/package.json", "{}"),
            ("tools/package.json", r#"{"scripts":{"test":"echo \"Error: no test specified\" && exit 1"}}"#),
        ]);
        let steps: Vec<_> = p.parts.iter().map(|s| (s.step.as_str(), s.commands.join("; "))).collect();
        assert_eq!(steps[0], ("web-node", "npm ci; npm run build; npm run test -- --reporter=verbose".into()));
        assert_eq!(steps[1].0, "rust");
        assert!(steps[1].1.ends_with("cargo fmt --all --check; cargo test --workspace --locked"));
        assert_eq!((steps.len(), &p.parts[0].image[..]), (2, "docker.io/library/node:22.1"));
        assert_eq!(p.without, ["tools/package.json"]);
        assert!(p.text.unwrap().contains("cd web\nnpm ci\n"));
    }
    #[test]
    fn who_works_on_code_gets_the_tools_of_the_project_nearest_to_the_top() {
        let suits = |files: &[(&str, &str)]| {
            let names = files.iter().map(|f| f.0.to_owned()).collect();
            let texts = files.iter().map(|f| (f.0.to_owned(), f.1.to_owned())).collect();
            suited(&projects(&names, &texts, true).0)
        };
        let node =
            suits(&[("package.json", r#"{"scripts":{"test":"vitest"}}"#), ("tools/go.mod", "module x\n\ngo 1.24\n")]);
        let node = node.unwrap();
        assert!(node.image.contains("node") && node.reach.iter().any(|r| r.contains("npmjs")), "{node:?}");
        assert!(!node.reach.iter().any(|r| r.contains("golang")), "{node:?}");
        assert_eq!(suits(&[("README.md", "")]), None);
    }
    #[test]
    fn a_proposal_asks_the_test_program_to_name_each_test() {
        let last = |files: &[(&str, &str)]| made(files).parts[0].commands.last().unwrap().clone();
        let node = |test: &str, lock: &str| {
            let package = format!(r#"{{"scripts":{{"test":"{test}"}}}}"#);
            last(&[("package.json", &package), (lock, "")])
        };
        assert_eq!(node("jest", "package-lock.json"), "npm run test -- --verbose");
        assert_eq!(node("vitest run", "pnpm-lock.yaml"), "pnpm run test --reporter=verbose");
        assert_eq!(node("node --test", "package-lock.json"), "npm run test");
        assert_eq!(last(&[("go.mod", "module x\n\ngo 1.24\n")]), "go test -v ./...");
    }
    #[test]
    fn a_makefile_is_used_only_if_nothing_else_says_how() {
        assert_eq!(made(&[("Makefile", "all:\ntest: all\n")]).parts[0].commands, ["make test"]);
        assert_eq!(made(&[("Makefile", "test:\n"), ("go.mod", "module x\n\ngo 1.24\n")]).parts[0].step, "go");
        assert_eq!(made(&[("README.md", "")]), Proposal::default());
    }

    #[test]
    fn a_workbench_has_what_the_nearest_project_needs() {
        let files = |all: &[&str]| all.iter().map(|f| (*f).to_owned()).collect::<BTreeSet<_>>();
        let of = |all: &[&str]| environment(&projects(&files(all), &BTreeMap::new(), true).0);
        let sound = |t: &str| {
            let d = read(t).unwrap();
            let known = Known { event: &|_| true, op: &|_| true };
            assert_eq!(problems(&d, &known), [], "{t}");
            d.steps[0].clone()
        };
        let s = sound(&of(&[]));
        assert_eq!((s.setup, s.image.as_deref()), (None, Some("docker.io/library/buildpack-deps:stable")));
        assert_eq!(
            sound(&of(&["requirements.txt"])).setup.unwrap(),
            "# From requirements.txt\npip install -r requirements.txt\npip install pytest\n"
        );
        let both = sound(&of(&["go.mod", "deep/web/package.json", "tools/go.mod"]));
        assert_eq!((both.setup, both.cache.len()), (None, 1));
    }

    const NAMES: [&str; 34] = [
        "package.json",
        "package-lock.json",
        "pnpm-lock.yaml",
        "yarn.lock",
        "bun.lock",
        ".nvmrc",
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
        "clippy.toml",
        "rustfmt.toml",
        "go.mod",
        "go.sum",
        "pyproject.toml",
        "uv.lock",
        "poetry.lock",
        "requirements.txt",
        "setup.py",
        "manage.py",
        "test_a.py",
        "tests/test_b.py",
        ".python-version",
        "pom.xml",
        "gradlew",
        "build.gradle",
        "gradle/wrapper/gradle-wrapper.jar",
        "Gemfile",
        ".rspec",
        ".ruby-version",
        "composer.json",
        "phpunit.xml",
        "global.json",
        "Makefile",
        "Rakefile",
    ];
    const FOLDERS: [&str; 7] = ["", "web/", "a/b/", "$(touch x)/", "a\"b/", "a.b/", "-n/"];
    const TEXTS: [&str; 8] = [
        "",
        "22",
        "22; touch x",
        "\"\"\"\n[[steps]]\nid = \"bad\"",
        "go 1.23\"\n",
        "test: x\ncheck:",
        r#"{"scripts":{"test":"$(touch x)","lint":"l"},"engines":{"node":"20\"\nrun"}}"#,
        "[project]\nrequires-python = \">=3.11'\"\n[project.optional-dependencies]\ndev = []\n",
    ];
    proptest! {
        /// Whatever a repository holds, what is proposed can be saved as it is, and says nothing that
        /// the repository worded.
        #[test]
        fn a_proposal_is_always_a_sound_workflow(files in prop::collection::vec((0..FOLDERS.len(), 0..NAMES.len(), 0..TEXTS.len()), 0..24)) {
            let files: BTreeMap<String, String> =
                files.into_iter().map(|(f, n, t)| (format!("{}{}", FOLDERS[f], NAMES[n]), TEXTS[t].to_owned())).collect();
            let p = propose(&files.keys().cloned().collect(), &files);
            prop_assert_eq!(p.text.is_some(), !p.parts.is_empty());
            if let Some(text) = p.text {
                let d = read(&text).map_err(|e| TestCaseError::fail(format!("{e:?}\n{text}")))?;
                let known = Known { event: &|_| true, op: &|_| true };
                let wrong = problems(&d, &known);
                prop_assert!(wrong.is_empty(), "{:?}\n{}", wrong, text);
                prop_assert_eq!(d.steps.len(), p.parts.len());
                prop_assert!(!text.contains("touch") && d.step("bad").is_none(), "{}", text);
            }
        }
    }
}
