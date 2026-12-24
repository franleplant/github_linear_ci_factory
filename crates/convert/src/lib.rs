//! Pipelines of other services, written as workflows (ADM-5).
//!
//! Whatever cannot be said the same way here is listed with a reason and what to do, and never left
//! out in silence. A condition that is not understood becomes one that never holds, so that nothing
//! runs that would not have run before.

mod circle;
mod github;
mod ops;
mod script;
mod words;
mod yaml;

pub use ops::register;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use workflows::definition::{self, Definition, Step};

/// A part that needs a person.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PipelineNote")]
pub struct Note {
    /// In the pipeline, from 1.
    pub line: usize,
    /// What it is about, as it is written there.
    pub part: String,
    pub why: String,
    pub instead: String,
}
/// One workflow made of a pipeline, or a part of one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ConvertedPipeline")]
pub struct Converted {
    /// What to call its file, such as `test.toml`.
    pub file: String,
    pub name: String,
    /// The workflow as text.
    pub text: String,
    pub notes: Vec<Note>,
}

/// Where a repository keeps pipelines that can be converted.
pub fn is_pipeline(path: &str) -> bool {
    let named = path.strip_prefix(".github/workflows/").is_some_and(|f| !f.contains('/'));
    named && (path.ends_with(".yml") || path.ends_with(".yaml")) || path == ".circleci/config.yml"
}

/// The workflows that do what this file says. The error says why it cannot be read at all.
pub fn convert(path: &str, text: &str) -> Result<Vec<Converted>, String> {
    let y = yaml::read(text)?;
    if y.map().is_empty() {
        return Err("There is no workflow in it.".into());
    }
    let file = path.rsplit('/').next().unwrap_or(path);
    let base = file.trim_end_matches(".yml").trim_end_matches(".yaml");
    let all = if y.has("jobs") && !path.contains(".circleci") && (y.has("on") || !y.has("version")) {
        vec![(base.to_owned(), github::convert(base, &y))]
    } else if y.has("version") {
        circle::convert(&y)?
    } else {
        return Err(
            "This is no workflow of GitHub Actions or CircleCI. Give a file from .github/workflows or .circleci."
                .into(),
        );
    };
    all.into_iter().map(|(name, (d, notes))| finish(&name, d, notes)).collect()
}
fn finish(file: &str, mut d: Definition, mut notes: Vec<Note>) -> Result<Converted, String> {
    d.about = shortened(&d.about, 500);
    d.may.secrets.sort();
    d.may.secrets.dedup();
    notes.sort_by_key(|n| n.line);
    notes.dedup();
    for s in d.steps.iter_mut() {
        s.run = s.run.take().map(|r| script::braces(&r).unwrap_or(r));
    }
    let text = definition::write(&d)?;
    Ok(Converted { file: format!("{}.toml", id(file)), name: d.name, text, notes })
}
fn shortened(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}
/// A name that steps can have.
fn id(name: &str) -> String {
    let fits = |c: char| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '-' };
    let all: String = name.trim().chars().map(fits).collect();
    let mut all = all.trim_matches('-').to_owned();
    while all.contains("--") {
        all = all.replace("--", "-");
    }
    if !all.starts_with(|c: char| c.is_ascii_alphabetic()) {
        all = format!("step-{all}");
    }
    let all: String = all.chars().take(56).collect();
    all.trim_end_matches('-').to_owned()
}
/// The name of a variable.
fn variable(parts: &[&str]) -> String {
    let fits = |c: char| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' };
    let all: String = parts.join("_").chars().map(fits).collect();
    if all.starts_with(|c: char| c.is_ascii_digit()) { format!("V_{all}") } else { all }
}

/// What is being made, with everything a person has to look at.
#[derive(Default)]
struct Making {
    d: Definition,
    notes: Vec<Note>,
}
impl Making {
    fn note(&mut self, line: usize, part: impl Into<String>, why: impl Into<String>, instead: impl Into<String>) {
        let part = shortened(&part.into(), 200);
        self.notes.push(Note { line, part, why: why.into(), instead: instead.into() });
    }
    fn secret(&mut self, step: &mut Step, name: &str) {
        if !step.secrets.iter().any(|s| s == name) {
            step.secrets.push(name.into());
        }
        if !self.d.may.secrets.iter().any(|s| s == name) {
            self.d.may.secrets.push(name.into());
        }
    }
    /// Minutes, from 1 to a week.
    fn minutes(n: Option<f64>) -> Option<u64> {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        n.map(|n| n.ceil().clamp(1.0, 10_080.0) as u64)
    }
    /// The longest way through the steps has to fit in the run.
    fn fit(&mut self) {
        let all: u64 = self.d.steps.iter().map(|s| s.minutes.unwrap_or(15)).sum();
        if all > 60 {
            self.d.limits.minutes = Some(all.min(10_080));
        }
    }
    /// Commands reach nothing outside unless the workflow says so.
    fn reach(&mut self) {
        const KNOWN: [(&[&str], &[&str]); 9] = [
            (&["npm ", "npx ", "yarn ", "pnpm "], &["registry.npmjs.org", "registry.yarnpkg.com"]),
            (&["pip ", "pip3 ", "poetry ", "uv ", "tox"], &["pypi.org", "files.pythonhosted.org"]),
            (&["cargo "], &["index.crates.io", "static.crates.io", "crates.io"]),
            (&["go "], &["proxy.golang.org", "sum.golang.org"]),
            (&["bundle ", "gem "], &["rubygems.org", "index.rubygems.org"]),
            (
                &["mvn", "gradle"],
                &["repo.maven.apache.org", "repo1.maven.org", "plugins.gradle.org", "services.gradle.org"],
            ),
            (
                &["apt-get ", "apt "],
                &["deb.debian.org", "security.debian.org", "archive.ubuntu.com", "security.ubuntu.com"],
            ),
            (&["apk "], &["dl-cdn.alpinelinux.org"]),
            (&["composer "], &["repo.packagist.org", "packagist.org"]),
        ];
        let mut reach = std::collections::BTreeSet::new();
        for run in self.d.steps.iter().filter_map(|s| s.run.as_ref()) {
            let says = |w: &str| {
                run.match_indices(w).any(|(at, _)| !run[..at].ends_with(|c: char| c.is_alphanumeric() || c == '-'))
            };
            for (_, hosts) in KNOWN.iter().filter(|(words, _)| words.iter().any(|w| says(w))) {
                reach.extend(hosts.iter().map(|h| (*h).to_owned()));
            }
            for (at, _) in run.match_indices("https://") {
                let rest = &run[at + 8..];
                let end =
                    rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '.')).unwrap_or(rest.len());
                let host = rest[..end].trim_end_matches('.');
                if host.contains('.') && !rest[end..].starts_with('@') {
                    reach.insert(host.to_owned());
                }
            }
        }
        self.d.may.reach = reach.into_iter().collect();
        if !self.d.may.reach.is_empty() {
            let part = self.d.may.reach.join(", ");
            let why = "A workflow only reaches the addresses it names. These are the ones its commands seem to need.";
            self.note(0, part, why, "Add others in may.reach if a command cannot connect.");
        }
    }
}

#[cfg(test)]
mod tests;
