//! Which requirements have which evidence, and how strong it is.
//!
//! `proof/claims/*.toml` hold the claims. This checks that each points at a real requirement and
//! a check that exists, and says what is still missing. It does not run the checks: CI does.

use crate::{read, root};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// The levels of EV-4 that a repository check can reach, strongest first.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(rename_all = "snake_case")]
enum Level {
    Proved,
    CheckedWithinLimits,
    Tested,
    Demonstrated,
}
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
enum Covers {
    Code,
    Model,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Claim {
    /// Identifiers of requirements, guarantees and journeys in PRODUCT.md.
    supports: Vec<String>,
    /// What is true if the check passes, in one sentence.
    claim: String,
    level: Level,
    covers: Covers,
    /// The file that holds the check, and the name it has there.
    file: String,
    check: String,
    /// What the check assumes or leaves out. Required, because there is always something.
    limits: String,
    /// The requirement has nothing left to build or show. Left out while it is partly done.
    #[serde(default)]
    completes: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    claim: Vec<Claim>,
}

/// Identifiers in PRODUCT.md, in order: requirements, guarantees, and journeys. Withdrawn requirements stay in the file but need nothing.
fn requirements(product: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in product.lines() {
        let line = line.trim_start();
        let start = ["- **", "| **", "**"].iter().find_map(|p| line.strip_prefix(p));
        let Some(id) = start.and_then(|s| s.split([' ', '*', '.']).next()) else { continue };
        let guarantee = id.strip_prefix('G').is_some_and(|n| n.parse::<u32>().is_ok());
        let requirement = id.rsplit_once('-').is_some_and(|(area, n)| {
            n.parse::<u32>().is_ok() && !area.is_empty() && area.chars().all(|c| c.is_ascii_uppercase())
        });
        let journey = id.strip_prefix('J').is_some_and(|n| n.parse::<u32>().is_ok());
        if (guarantee || requirement || journey) && !line.to_lowercase().contains("withdrawn") {
            found.push(id.to_owned());
        }
    }
    found
}

pub fn check(complete: bool) -> Result<String, String> {
    let wanted = requirements(&read(&root().join("PRODUCT.md"))?);
    let known: BTreeSet<&String> = wanted.iter().collect();
    let mut wrong = Vec::new();
    let mut have: BTreeMap<String, Vec<(Level, Covers, bool)>> = BTreeMap::new();
    let mut files: Vec<_> = std::fs::read_dir(root().join("proof/claims"))
        .map_err(|e| e.to_string())?
        .filter_map(|f| Some(f.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .collect();
    files.sort();
    let mut claims = 0;
    for path in files {
        let file: File = toml::from_str(&read(&path)?).map_err(|e| format!("{}: {e}", path.display()))?;
        for c in file.claim {
            claims += 1;
            let holds = read(&root().join(&c.file)).is_ok_and(|text| text.contains(&c.check));
            if !holds {
                wrong.push(format!("{}: there is no `{}` in {}", c.claim, c.check, c.file));
            }
            if c.limits.trim().is_empty() {
                wrong.push(format!("{}: say what it assumes or leaves out", c.claim));
            }
            for id in c.supports {
                if !known.contains(&id) {
                    wrong.push(format!("{}: {id} is not in PRODUCT.md", c.claim));
                }
                have.entry(id).or_default().push((c.level, c.covers, c.completes));
            }
        }
    }
    if !wrong.is_empty() {
        return Err(wrong.join("\n"));
    }
    let mut out = String::new();
    let (mut done, mut some) = (0, 0);
    let mut missing = Vec::new();
    for id in &wanted {
        let empty = Vec::new();
        let e = have.get(id).unwrap_or(&empty);
        // Section 9: a guarantee needs its rule proved or checked, and evidence about the code.
        let strong =
            e.iter().any(|(l, ..)| *l <= Level::CheckedWithinLimits) && e.iter().any(|(_, c, _)| *c == Covers::Code);
        let is_done = e.iter().any(|(.., completes)| *completes) && (!id.starts_with('G') || strong);
        if is_done {
            done += 1;
        } else {
            missing.push(id.as_str());
            if let Some(best) = e.iter().map(|(l, ..)| *l).min() {
                some += 1;
                let _ = writeln!(out, "partly: {id}, best so far {best:?}");
            }
        }
    }
    let _ = write!(
        out,
        "{} requirements, guarantees and journeys: {done} complete, {some} partly shown, {} with nothing. {claims} claims, all pointing at real checks.",
        wanted.len(),
        wanted.len() - done - some
    );
    if complete && !missing.is_empty() {
        return Err(format!("{out}\nNot complete: {}", missing.join(", ")));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_what_needs_evidence() {
        let product = "**J1. From a message.** Text.\n- **ACC-4 Kinds.** Text.\n| **G1** | Text. |\n\
                       **Merge queue** J2.\n- **OLD-1 Withdrawn.** Text.\n- **Trust.** Text.";
        assert_eq!(super::requirements(product), ["J1", "ACC-4", "G1"]);
    }
}
