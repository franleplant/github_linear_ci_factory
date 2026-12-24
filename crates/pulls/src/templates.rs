//! What a repository wants to be told in every pull request (CODE-21), in `.forge/pull-requests/`:
//!
//! ```text
//! # Change to the product
//! For anything that people notice.
//!
//! ## What changes (required)
//! In plain words, for someone who does not read code.
//!
//! ## How to undo it
//! ```
//!
//! Each file is one template. A change is asked for what the branch it goes to says (CODE-17), so
//! nobody gets around a part by taking it out in the same change.

use crate::change;
use crate::model::*;
use code::Repo;
use code::packs::fault;
use kernel::*;
use objects::{Mode, Source, walk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

pub const FOLDER: &str = ".forge/pull-requests";
/// Where other products keep the only one. Its parts can be left out, as they can there.
const ELSEWHERE: [&str; 4] = [
    ".github/pull_request_template.md",
    ".github/PULL_REQUEST_TEMPLATE.md",
    "pull_request_template.md",
    "docs/pull_request_template.md",
];
/// More would be a list that nobody reads.
const MOST: usize = 20;

pub fn register(r: Registry) -> Registry {
    r.query::<List>()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TemplatePart {
    /// The heading that it has in a description.
    pub name: String,
    /// A pull request cannot be reviewed without it.
    pub required: bool,
    /// What to write there.
    pub hint: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PullTemplate")]
pub struct Template {
    /// What to give as `template`: the name of the file without its ending.
    pub name: String,
    pub title: String,
    /// When to use it.
    pub about: String,
    pub parts: Vec<TemplatePart>,
    /// The file it is in.
    pub file: String,
}

/// A heading of a text in Markdown, with what stands below it.
struct Section<'a> {
    depth: usize,
    name: &'a str,
    text: String,
}
/// What comes before the first heading, and each heading. Marks inside of code are not headings.
fn sections(text: &str) -> (String, Vec<Section<'_>>) {
    let (mut before, mut all): (String, Vec<Section<'_>>) = (String::new(), Vec::new());
    let mut fence: Option<&str> = None;
    for l in text.lines() {
        let t = l.trim();
        let mark = ["```", "~~~"].into_iter().find(|m| t.starts_with(m));
        let depth = t.bytes().take_while(|b| *b == b'#').count();
        let heading = fence.is_none() && mark.is_none() && (1..=6).contains(&depth) && t[depth..].starts_with(' ');
        match (fence, mark) {
            (None, Some(m)) => fence = Some(m),
            (Some(f), Some(m)) if f == m => fence = None,
            _ => {}
        }
        if heading {
            all.push(Section { depth, name: t[depth..].trim().trim_end_matches('#').trim_end(), text: String::new() });
            continue;
        }
        let to = all.last_mut().map_or(&mut before, |s| &mut s.text);
        to.push_str(l);
        to.push('\n');
    }
    (before, all)
}
/// A name without the mark that says it is required, and whether it had one.
fn required(name: &str) -> (&str, bool) {
    const MARK: &str = "(required)";
    let at = name.len().checked_sub(MARK.len()).filter(|n| name.is_char_boundary(*n));
    match at.map(|n| name.split_at(n)) {
        Some((rest, mark)) if mark.eq_ignore_ascii_case(MARK) => (rest.trim_end(), true),
        _ => (name, false),
    }
}
fn same(a: &str, b: &str) -> bool {
    let plain = |s: &str| required(s).0.trim_end_matches(':').to_lowercase();
    plain(a) == plain(b)
}
/// What someone reads of a text: without comments, and however its lines are broken.
fn said(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once("<!--") {
        out.push_str(before);
        rest = after.split_once("-->").map_or("", |(_, r)| r);
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn parse(name: &str, file: &str, text: &str) -> Template {
    let (before, all) = sections(text);
    let mut out = Template {
        name: name.into(),
        title: name.into(),
        about: before.trim().into(),
        parts: vec![],
        file: file.into(),
    };
    for (n, s) in all.into_iter().enumerate() {
        let (part, required) = required(s.name);
        if n == 0 && s.depth == 1 && !required {
            out.title = part.to_owned();
            out.about = format!("{}\n{}", out.about, s.text.trim()).trim().to_owned();
        } else if !part.is_empty() && !out.parts.iter().any(|p| same(&p.name, part)) {
            out.parts.push(TemplatePart { name: part.to_owned(), required, hint: s.text.trim().to_owned() });
        }
    }
    out
}
impl Template {
    /// The parts that have to be filled in and are not.
    fn missing(&self, description: &str) -> Vec<&TemplatePart> {
        let (_, all) = sections(description);
        let is_part = |s: &Section| self.parts.iter().any(|p| same(&p.name, s.name));
        let filled = |p: &TemplatePart| {
            all.iter().enumerate().filter(|(_, s)| same(&p.name, s.name)).any(|(n, s)| {
                // Smaller headings below it belong to it.
                let below = all[n + 1..].iter().take_while(|x| x.depth > s.depth && !is_part(x));
                let text = below.fold(s.text.clone(), |t, x| t + &x.text);
                let text = said(&text);
                !text.is_empty() && text != said(&p.hint)
            })
        };
        self.parts.iter().filter(|p| p.required && !filled(p)).collect()
    }
}

/// The templates of a repository, as they are on a branch.
pub fn read(v: &View, repo: &Repo, branch: &str) -> Result<Vec<Template>, Fault> {
    let Some(tip) = change::tip(v, repo, branch)? else { return Ok(vec![]) };
    let s = repo.reader(v)?;
    let tree = s.commit(tip).map_err(fault)?.tree;
    let text = |id| -> Result<String, Fault> { Ok(String::from_utf8_lossy(&s.blob(id).map_err(fault)?).into_owned()) };
    let mut out = Vec::new();
    if let Some(folder) = walk::at_path(&s, tree, FOLDER).map_err(fault)?.filter(|e| e.mode == Mode::Folder) {
        for e in s.tree(folder.id).map_err(fault)? {
            let file = e.text();
            let Some(name) = file.strip_suffix(".md").filter(|n| !n.is_empty()) else { continue };
            if matches!(e.mode, Mode::File | Mode::Executable) && out.len() < MOST {
                out.push(parse(name, &format!("{FOLDER}/{file}"), &text(e.id)?));
            }
        }
        return Ok(out);
    }
    for file in ELSEWHERE {
        let there = walk::at_path(&s, tree, file).map_err(fault)?;
        if let Some(e) = there.filter(|e| matches!(e.mode, Mode::File | Mode::Executable)) {
            return Ok(vec![parse("default", file, &text(e.id)?)]);
        }
    }
    Ok(out)
}

/// The one that a pull request follows. The only one there is needs no name.
pub(crate) fn choose(all: &[Template], named: Option<&str>) -> Result<Option<Template>, Fault> {
    let names = || all.iter().map(|t| t.name.as_str()).collect::<Vec<_>>();
    match (named, all) {
        (Some(n), _) => match all.iter().find(|t| t.name == n) {
            Some(t) => Ok(Some(t.clone())),
            None => Err(Fault::invalid(match all {
                [] => "This repository has no templates for pull requests. Leave out `template`.".into(),
                _ => format!("There is no such template. Choose one of these: {}.", names().join(", ")),
            })),
        },
        (None, []) => Ok(None),
        (None, [one]) => Ok(Some(one.clone())),
        (None, _) => Err(Fault::invalid(format!(
            "This repository has several templates for pull requests. Give one of these as `template`: {}.",
            names().join(", ")
        ))
        .with(json!({ "templates": names() }))),
    }
}
/// Refuses a pull request that leaves out what its repository asks everyone for. One that takes
/// back another is let through, as that is often urgent and says so by itself.
pub(crate) fn filled(v: &View, p: &Pull) -> Result<(), Fault> {
    if p.reverts.is_some() {
        return Ok(());
    }
    let all = read(v, &change::repo(v, &p.repo)?, &p.into)?;
    // A template that was taken away since asks for nothing, and another may have come.
    let named = p.template.as_deref().filter(|n| all.iter().any(|t| t.name == *n));
    let Some(t) = choose(&all, named)? else { return Ok(()) };
    let missing: Vec<&str> = t.missing(&p.description).into_iter().map(|p| p.name.as_str()).collect();
    if missing.is_empty() {
        return Ok(());
    }
    let wanted = missing.iter().map(|m| format!("“## {m}”")).collect::<Vec<_>>().join(", ");
    Err(Fault::invalid(format!(
        "This repository asks for more in the description. Write something of your own below each of these headings: {wanted}. What belongs there is in pulls.templates."
    ))
    .with(json!({ "template": t.name, "missing": missing })))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TemplatesIn {
    pub repo: String,
    /// The branch that the change goes into. The default branch if left out.
    #[serde(default)]
    pub into: Option<String>,
}
operation!(List: TemplatesIn => Vec<Template>, "pulls.templates", "Pull request templates", "What a repository wants to be told in a pull request: the headings of its description, which of them have to be filled in, and what belongs there. Read this before you open one. They are files in .forge/pull-requests.");
impl Query for List {
    fn run(v: &View, i: TemplatesIn) -> Result<Vec<Template>, Fault> {
        let repo = code::ops::find(v, &i.repo)?;
        let into = i.into.unwrap_or_else(|| repo.default_branch.clone());
        read(v, &repo, &into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const TEXT: &str = "# Change to the product\nFor anything people notice.\n\n## What changes (required)\nIn plain words.\n\n## How to undo it\n\n## Risk (Required)\n";
    fn missing(description: &str) -> Vec<String> {
        parse("product", "f", TEXT).missing(description).iter().map(|p| p.name.clone()).collect()
    }

    #[test]
    fn a_file_says_what_is_asked() {
        let t = parse("product", "f", TEXT);
        assert_eq!((t.title.as_str(), t.about.as_str()), ("Change to the product", "For anything people notice."));
        let parts: Vec<_> = t.parts.iter().map(|p| (p.name.as_str(), p.required, p.hint.as_str())).collect();
        assert_eq!(
            parts,
            [("What changes", true, "In plain words."), ("How to undo it", false, ""), ("Risk", true, "")]
        );
    }
    #[test]
    fn a_part_is_filled_in_only_by_words_of_ones_own() {
        assert_eq!(missing(""), ["What changes", "Risk"]);
        assert_eq!(missing("## What changes\nCakes.\n## Risk\nNone."), [""; 0]);
        assert_eq!(missing("### what changes:\n#### Cakes\nThey are round.\n### RISK (required)\nNone."), [""; 0]);
        // The hint, a comment, a heading alone, and a heading inside of code say nothing.
        assert_eq!(missing("## What changes\nIn  plain\nwords.\n## Risk\n<!-- none -->"), ["What changes", "Risk"]);
        assert_eq!(missing("## What changes\n## Risk\nNone."), ["What changes"]);
        assert_eq!(missing("```\n## What changes\nCakes.\n```\n## Risk\nNone."), ["What changes"]);
        assert_eq!(missing("## Risk\nNone.\n<!-- ## What changes\nCakes."), ["What changes"]);
    }
    proptest! {
        /// Whatever the order, and whatever else is said, exactly the empty parts are missing.
        #[test]
        fn what_is_left_out_is_named(filled in proptest::collection::vec(any::<bool>(), 1..6), extra in "[a-zé #`<>!-]{0,40}", turn in 0usize..6) {
            let text: String = (0..filled.len()).map(|n| format!("## Part {n} (required)\nHint {n}\n")).collect();
            let t = parse("x", "f", &text);
            let mut parts: Vec<String> = filled.iter().enumerate()
                .map(|(n, f)| format!("## Part {n}\n{}\n", if *f { "words" } else { "" })).collect();
            let by = turn % parts.len();
            parts.rotate_left(by);
            let all = parts.concat();
            let left: Vec<String> = filled.iter().enumerate().filter(|(_, f)| !**f).map(|(n, _)| format!("Part {n}")).collect();
            let got: Vec<String> = t.missing(&all).iter().map(|p| p.name.clone()).collect();
            prop_assert_eq!(&got, &left);
            // Any other text never panics, and cannot fill in more than it has headings for.
            prop_assert!(t.missing(&extra).len() == filled.len());
        }
    }
}
