use crate::follow::{entry, fault};
use crate::index::{Hit, Wanted, fit};
use crate::trace::Links;
use crate::words::{Sought, extract};
use crate::{Indexed, Sources, Thing};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// How long an extract is, in letters.
const EXTRACT: usize = 180;
/// How many are looked at for one page at most. Whoever can read little of what fits gets a
/// shorter page, and can go on from there.
const LOOKS: usize = 400;
/// How many come first because they are connected to what someone is looking at.
const NEAR: usize = 5;

#[derive(Default, Serialize, Deserialize, JsonSchema)]
pub struct FindIn {
    /// Words to look for. Each has to be there, or be the beginning of a word there. Words in
    /// quotes have to be there exactly so. Can be empty, to see the latest that the filters let by.
    #[serde(default)]
    pub text: String,
    /// Only these kinds, such as `ticket` or `pull`. All kinds if left out.
    #[serde(default)]
    pub kinds: Vec<String>,
    /// Only in this place, such as `team:core` or `repo:k3f9`.
    #[serde(default)]
    pub place: Option<Scope>,
    /// Only what this member made or works on.
    #[serde(default)]
    pub who: Option<String>,
    /// Only what is still open, or only what is closed.
    #[serde(default)]
    pub open: Option<bool>,
    /// Only what changed since this time, in milliseconds since 1970.
    #[serde(default)]
    pub since: Option<u64>,
    /// The object you are looking at, such as `ticket:k3f9`. Up to 5 things that are directly
    /// connected to it come first, if they fit. Everything else that fits is still found.
    #[serde(default)]
    pub about: Option<String>,
    /// From the previous page. Everything else has to be the same as it was there.
    #[serde(default)]
    pub after: Option<String>,
    /// How many at most, up to 50. 20 if left out.
    #[serde(default)]
    pub limit: Option<usize>,
}
/// A piece of an extract.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ExtractPiece {
    pub text: String,
    /// It is what you looked for.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub found: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FoundThing {
    /// Its name, such as `ticket:k3f9`.
    pub subject: String,
    pub title: String,
    /// Where the words are in its text, if they are not only in its title.
    pub extract: Vec<ExtractPiece>,
    pub place: Scope,
    /// Whether it is still open. Absent for what never ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    /// Whether it is still open, or how it ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands: Option<crate::Stands>,
    /// When it last changed, in milliseconds since 1970.
    pub at: u64,
    /// It comes first because it is connected to what you are looking at.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub near: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FindOut {
    /// Best first: those with every word in the title, then the latest. Before them comes what is
    /// connected to `about`.
    pub items: Vec<FoundThing>,
    /// Pass as `after` to go on. Absent when nothing else fits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

fn cursor(h: &Hit) -> String {
    format!("{}.{}.{}", h.fit, h.at, h.subject)
}
fn read_cursor(text: &str) -> Result<Hit, Fault> {
    let mut parts = text.splitn(3, '.');
    let mut number = || parts.next().and_then(|n| n.parse::<u64>().ok());
    let (fit, at) = (number().and_then(|n| u8::try_from(n).ok()), number());
    match (fit, at, parts.next()) {
        (Some(fit), Some(at), Some(s)) => Ok(Hit { fit, at, subject: s.into(), place: String::new() }),
        _ => Err(Fault::invalid("Pass `next` from the previous page as `after`, exactly as it was.")),
    }
}

pub struct Find;
impl Operation for Find {
    const NAME: &'static str = "search.find";
    const TITLE: &'static str = "Search everything";
    const ABOUT: &'static str = "Finds tickets, pull requests, documents, runs, people and everything else that you can read, by their words. What is written now is found within a minute.";
    type In = FindIn;
    type Out = FindOut;
}
impl Query for Find {
    fn run(v: &View, i: FindIn) -> Result<FindOut, Fault> {
        search(v, i)
    }
}
/// An extract is one line, so a heading is told from what follows by a colon and not by its marks.
fn headings_said(text: &str) -> String {
    let line = |l: &str| {
        let name = l.trim_start_matches('#');
        let marks = l.len() - name.len();
        if !(1..=6).contains(&marks) || !name.starts_with(' ') {
            return l.to_owned();
        }
        let name = name.trim();
        let end = if name.ends_with(|c: char| c.is_alphanumeric()) { ":" } else { "" };
        format!("{name}{end}")
    };
    text.lines().map(line).collect::<Vec<_>>().join("\n")
}
fn shown(subject: String, t: Thing, sought: &Sought, near: bool) -> FoundThing {
    let pieces = extract(&headings_said(&t.text), sought, EXTRACT).unwrap_or_default();
    let extract = pieces.into_iter().map(|(text, found)| ExtractPiece { text, found }).collect();
    let open = t.is_open();
    FoundThing { subject, title: t.title, extract, place: t.place, open, stands: t.stands, at: t.at, near }
}
/// What is directly connected to an object and fits, as whoever asks sees it. It is read and not
/// looked up, so what was written a moment ago is there too.
fn near(v: &View, about: &str, wanted: &Wanted, most: usize) -> Result<Vec<FoundThing>, Fault> {
    let sources = v.service::<Sources>()?;
    let Some(around) = (v.service::<Links>()?.0)(v, about)? else { return Ok(vec![]) };
    let mut seen = BTreeSet::from([about.to_owned()]);
    let mut all = Vec::new();
    for subject in around.belongs_to.into_iter().chain(around.before).chain(around.after).take(LOOKS) {
        if !seen.insert(subject.clone()) {
            continue;
        }
        let Some(t) = (sources.thing)(v, &subject)? else { continue };
        if v.level(&t.place)? < Level::Read || !wanted.sought.has_phrases(&[&t.title, &t.text]) {
            continue;
        }
        if let Some(how) = fit(&entry(&subject, &t), wanted) {
            all.push((how, shown(subject, t, &wanted.sought, true)));
        }
    }
    all.sort_by(|(a, x), (b, y)| (b, y.at, &x.subject).cmp(&(a, x.at, &y.subject)));
    Ok(all.into_iter().take(most).map(|(_, f)| f).collect())
}
pub(crate) fn search(v: &View, i: FindIn) -> Result<FindOut, Fault> {
    let sources = v.service::<Sources>()?;
    if let Some(k) = i.kinds.iter().find(|k| !sources.kinds.contains(&k.as_str())) {
        let known = sources.kinds.join(", ");
        return Err(Fault::invalid(format!("There is nothing called {k} to look for. There are: {known}.")));
    }
    if i.text.len() > 1000 {
        return Err(Fault::invalid("Look for fewer words, at most 1,000 letters."));
    }
    let limit = i.limit.unwrap_or(20).clamp(1, 50);
    let mut wanted = Wanted {
        sought: Sought::read(&i.text),
        kinds: i.kinds,
        places: i.place.into_iter().map(|p| p.0).collect(),
        not_places: vec![],
        who: i.who,
        open: i.open,
        since: i.since,
    };
    let mut out = FindOut { items: vec![], next: None };
    let narrow = wanted.who.is_some() || !wanted.places.is_empty() || !wanted.kinds.is_empty();
    if wanted.sought.is_empty() && (!i.text.trim().is_empty() || !narrow) {
        return Ok(out);
    }
    let mut after = i.after.as_deref().map(read_cursor).transpose()?;
    let first = match &i.about {
        Some(about) => near(v, about, &wanted, NEAR.min(limit / 2))?,
        None => vec![],
    };
    // They are in their usual place too, and are left out there.
    let is_first: BTreeSet<String> = first.iter().map(|f| f.subject.clone()).collect();
    if after.is_none() {
        out.items = first;
    }
    let mut readable = BTreeMap::new();
    let mut looked = 0;
    // Few at a time would mean many questions to the index when most of it is hidden.
    let at_once = limit.max(20);
    loop {
        let index = &v.service::<Indexed>()?.0;
        let page = index.find(v.realm(), &wanted, after.as_ref(), at_once).map_err(fault)?;
        let is_last = page.len() < at_once;
        // Whether whoever asks may know of the last one, because the cursor names it.
        let mut may_name = false;
        for hit in page {
            looked += 1;
            may_name = false;
            after = Some(hit.clone());
            let place = Scope(hit.place.clone());
            let level = match readable.get(&place) {
                Some(l) => *l,
                None => v.level(&place)?,
            };
            readable.insert(place, level);
            if level < Level::Read {
                // From the next page on, nothing in it is even looked at.
                if !wanted.not_places.contains(&hit.place) {
                    wanted.not_places.push(hit.place);
                }
                continue;
            }
            // As it is now, and as whoever asks sees it.
            let Some(t) = (sources.thing)(v, &hit.subject)? else { continue };
            if v.level(&t.place)? < Level::Read {
                continue;
            }
            may_name = true;
            if is_first.contains(&hit.subject) || !wanted.sought.has_phrases(&[&t.title, &t.text]) {
                continue;
            }
            out.items.push(shown(hit.subject, t, &wanted.sought, false));
            if out.items.len() == limit {
                out.next = after.as_ref().map(cursor);
                return Ok(out);
            }
        }
        if is_last {
            return Ok(out);
        }
        if looked >= LOOKS && may_name {
            out.next = after.as_ref().map(cursor);
            return Ok(out);
        }
    }
}
