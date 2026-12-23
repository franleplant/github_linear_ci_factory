//! The documentation, inside the product and for agents (QUAL-13). The pages are the files in
//! `docs/guide`, written by whoever builds an area, and `docs/reference`, generated from the
//! registry. Anyone may read them, signed in or not.

use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

include!(concat!(env!("OUT_DIR"), "/pages.rs"));

pub fn register(r: Registry) -> Registry {
    r.query::<List>().query::<Read>().query::<Search>()
}

/// The first heading, and the first paragraph after it on one line.
fn heading(text: &str) -> (String, String) {
    let mut lines = text.lines().filter(|l| !l.starts_with("<!--"));
    let title = lines.find_map(|l| l.strip_prefix("# ")).unwrap_or_default().to_owned();
    let about: Vec<&str> = lines.skip_while(|l| l.is_empty()).take_while(|l| !l.is_empty()).collect();
    (title, about.join(" "))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DocPage {
    /// Pass it to `docs.read`.
    pub page: String,
    pub title: String,
    pub about: String,
}
fn page(name: &str, text: &str) -> DocPage {
    let (title, about) = heading(text);
    DocPage { page: name.into(), title, about }
}

pub struct List;
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DocPages {
    pub pages: Vec<DocPage>,
}
impl Operation for List {
    const NAME: &'static str = "docs.list";
    const TITLE: &'static str = "Documentation";
    const ABOUT: &'static str =
        "Every page of the documentation: a guide and a reference for each area, and guides to getting connected.";
    type In = ListIn;
    type Out = DocPages;
}
impl Query for List {
    fn run(_: &View, _: ListIn) -> Result<DocPages, Fault> {
        Ok(DocPages { pages: PAGES.iter().map(|(name, text)| page(name, text)).collect() })
    }
}

pub struct Read;
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReadIn {
    /// Such as `guide/tickets` or `reference/tickets`.
    pub page: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DocText {
    pub page: String,
    pub title: String,
    /// In Markdown.
    pub text: String,
}
impl Operation for Read {
    const NAME: &'static str = "docs.read";
    const TITLE: &'static str = "Read documentation";
    const ABOUT: &'static str = "One page of the documentation, as Markdown. The names are in the list of pages.";
    type In = ReadIn;
    type Out = DocText;
}
impl Query for Read {
    fn run(_: &View, i: ReadIn) -> Result<DocText, Fault> {
        let (name, text) = PAGES.iter().find(|(n, _)| *n == i.page).ok_or_else(|| Fault::not_found("such page"))?;
        Ok(DocText { page: (*name).into(), title: heading(text).0, text: (*text).into() })
    }
}

pub struct Search;
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SearchIn {
    /// One or more words. A section has to contain all of them.
    pub words: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DocHit {
    pub page: String,
    pub title: String,
    pub section: String,
    /// The first line that has one of the words.
    pub line: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DocHits {
    /// 30 at most, guides first.
    pub hits: Vec<DocHit>,
    /// How many more there are. Use more words to see fewer.
    pub more: usize,
}
impl Operation for Search {
    const NAME: &'static str = "docs.search";
    const TITLE: &'static str = "Search documentation";
    const ABOUT: &'static str = "Finds the sections of the documentation that contain all the given words.";
    type In = SearchIn;
    type Out = DocHits;
}
impl Query for Search {
    fn run(_: &View, i: SearchIn) -> Result<DocHits, Fault> {
        let words: Vec<String> = i.words.split_whitespace().map(str::to_lowercase).collect();
        if words.is_empty() {
            return Err(Fault::invalid("Say what to look for."));
        }
        let mut hits = Vec::new();
        for (name, text) in PAGES {
            let title = heading(text).0;
            for section in text.split("\n## ") {
                let low = section.to_lowercase();
                if !words.iter().all(|w| low.contains(w)) {
                    continue;
                }
                let has = |l: &&str| words.iter().any(|w| l.to_lowercase().contains(w));
                hits.push(DocHit {
                    page: (*name).into(),
                    title: title.clone(),
                    section: section.lines().next().unwrap_or_default().trim_start_matches("# ").into(),
                    line: section.lines().find(has).unwrap_or_default().chars().take(200).collect(),
                });
            }
        }
        let more = hits.len().saturating_sub(30);
        hits.truncate(30);
        Ok(DocHits { hits, more })
    }
}
