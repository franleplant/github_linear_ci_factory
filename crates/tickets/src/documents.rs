//! Documents that several people write at once (PLAN-11).
//!
//! An edit says which version of the text it was made to. The log puts edits in order, and one that
//! was made to an older version is refused, so the writer first takes in what others did. Everyone
//! who applies the same edits in the same order has the same text. `rules::splice` keeps a comment
//! on its words. `versions` is what a document said before, and `remarks` the comments.

use crate::model::Ticket;
use crate::ops::Changed;
use crate::remarks::DocComment;
use crate::trust::{self, Checked};
use crate::{operation, projects};
use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use rules::splice::{self, Splice};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The most characters a document has.
const LONGEST: usize = 300_000;
/// After so many edits the whole text is kept once more, so that an old one is found quickly.
pub const KEEP: u64 = 100;

/// Where the words of a comment are now, in characters from the start.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Marked {
    pub comment: String,
    pub from: usize,
    pub to: usize,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Doc {
    pub id: String,
    /// The team or project it belongs to, such as `team:core`. Its readers can read it.
    pub place: Scope,
    pub title: String,
    /// Markdown. A reference such as `#k3f9a`, `pull:12` or `@name` is shown as a link with its
    /// current title and state.
    pub text: String,
    /// How many edits its text has had.
    pub version: u64,
    pub marks: Vec<Marked>,
    pub created_by: Author,
    pub created_at: u64,
    pub changed_by: Author,
    pub changed_at: u64,
    /// Since when it is put away.
    pub archived_at: Option<u64>,
    /// The last person who said that it is right, and which version they meant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<Checked>,
    pub origin: Origin,
}
impl Record for Doc {
    const TABLE: &'static str = "document";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let (away, latest) = (self.archived_at.is_some(), u64::MAX - self.changed_at);
        let mut all = vec![index("all", (away, latest)), index("place", (&self.place.0, away, latest))];
        if !away {
            all.extend(mentions(&self.text).into_iter().map(|subject| index("about", (subject, latest))));
        }
        all
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
/// At `at`, in characters of the text before the edit, takes out `remove` characters and puts in
/// `insert`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Put {
    pub at: usize,
    #[serde(default)]
    pub remove: usize,
    #[serde(default)]
    pub insert: String,
}
/// One edit of a document's text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DocEdit {
    pub document: String,
    /// The version it led to.
    pub version: u64,
    pub place: Scope,
    pub by: Author,
    pub at: u64,
    pub puts: Vec<Put>,
    pub origin: Origin,
}
impl Record for DocEdit {
    const TABLE: &'static str = "document_edit";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.document.clone(), self.version)
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
/// The whole text at some version.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DocKept {
    pub document: String,
    pub version: u64,
    pub place: Scope,
    pub text: String,
    pub origin: Origin,
}
impl Record for DocKept {
    const TABLE: &'static str = "document_kept";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.document.clone(), self.version)
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
crate::events! {
    DocCreated "document.created" "A document was created." { document: String }
    DocChanged "document.changed" "The text of a document changed. While someone types, this comes several times a minute." { document: String, version: u64 }
    DocRenamed "document.renamed" "A document has a new title." { document: String }
    DocArchived "document.archived" "A document was put away, or brought back." { document: String, archived: bool }
    DocCommented "document.commented" "Someone commented on a document or replied to a comment." { document: String, comment: String }
    DocResolved "document.comment_resolved" "A comment on a document was settled, or opened again." { document: String, comment: String, resolved: bool }
    DocChecked "document.checked" "A person said that a document is right as it is, or took that back." { document: String, version: u64, right: bool }
}
impl Doc {
    pub fn subject(&self) -> String {
        format!("document:{}", self.id)
    }
    fn stamp(&mut self, tx: &Tx) -> Result<(), Fault> {
        self.origin = tx.origin(&self.place, &[&self.title, &self.text], Some(&self.origin))?;
        self.changed_by = tx.actor().author();
        self.changed_at = tx.now();
        Ok(())
    }
}

/// The objects a text refers to, as events name them.
fn mentions(text: &str) -> BTreeSet<String> {
    let inside = |c: char| c.is_ascii_alphanumeric() || "_./-:#".contains(c);
    let words = text.split(|c: char| !inside(c)).map(|w| w.trim_end_matches(['.', '/', '-', ':', '_', '#']));
    let id = |s: &str| (5..=12).contains(&s.len()) && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    words
        .filter_map(|w| match (w.strip_prefix('#'), w.split_once(':')) {
            (Some(t), _) if id(t) => Some(format!("ticket:{t}")),
            (None, Some((kind, name)))
                if !kind.is_empty() && kind.chars().all(|c| c.is_ascii_lowercase()) && !name.starts_with('/') =>
            {
                Some(w.to_owned())
            }
            _ => None,
        })
        .take(500)
        .collect()
}

pub fn load(v: &View, id: &str) -> Result<Doc, Fault> {
    v.get::<Doc>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such document"))
}
/// The document, if the actor can change it now.
pub fn open(tx: &Tx, id: &str) -> Result<Doc, Fault> {
    let d = load(tx, id)?;
    tx.require(&d.place, Level::Write)?;
    if d.archived_at.is_some() {
        return Err(Fault::conflict("This document is put away. Bring it back first."));
    }
    Ok(d)
}
/// The sizes of an edit, which are all the rules need.
pub fn sizes(puts: &[Put]) -> Vec<Splice> {
    puts.iter().map(|p| Splice { at: p.at, remove: p.remove, insert: p.insert.chars().count() }).collect()
}
/// The text after an edit that fits it.
pub fn applied(text: &str, puts: &[Put]) -> String {
    let mut new = String::with_capacity(text.len() + puts.iter().map(|p| p.insert.len()).sum::<usize>());
    let (mut rest, mut at) = (text.chars(), 0);
    for p in puts {
        new.extend(rest.by_ref().take(p.at - at));
        new.push_str(&p.insert);
        rest.by_ref().take(p.remove).for_each(drop);
        at = p.at + p.remove;
    }
    new.extend(rest);
    new
}
/// Lines end the same way everywhere, or places counted in one copy would be wrong in another.
fn one_ending(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}
/// Carries out one edit on the text as it is now.
pub fn change(tx: &mut Tx, d: &mut Doc, mut puts: Vec<Put>) -> Result<(), Fault> {
    for p in puts.iter_mut().filter(|p| p.insert.contains('\r')) {
        p.insert = one_ending(&p.insert);
    }
    puts.retain(|p| p.remove > 0 || !p.insert.is_empty());
    if puts.is_empty() {
        return Ok(());
    }
    let sizes = sizes(&puts);
    if !splice::fits(&sizes, d.text.chars().count()) {
        return Err(Fault::invalid("The places in this edit are not in order, overlap, or are outside the text."));
    }
    let text = applied(&d.text, &puts);
    if text.chars().count() > LONGEST {
        return Err(Fault::invalid("A document has at most 300,000 characters. Split it and link the parts."));
    }
    d.text = text;
    d.version += 1;
    for m in &mut d.marks {
        (m.from, m.to) = splice::moved_range(m.from, m.to, &sizes);
    }
    d.stamp(tx)?;
    let e = DocEdit {
        document: d.id.clone(),
        version: d.version,
        place: d.place.clone(),
        by: tx.actor().author(),
        at: tx.now(),
        puts,
        origin: d.origin.clone(),
    };
    tx.put(&e)?;
    if d.version.is_multiple_of(KEEP) {
        keep(tx, d)?;
    }
    tx.put(d)?;
    tx.emit(&d.place, &d.subject(), &DocChanged { document: d.id.clone(), version: d.version })
}
fn keep(tx: &mut Tx, d: &Doc) -> Result<(), Fault> {
    let (document, version, place) = (d.id.clone(), d.version, d.place.clone());
    tx.put(&DocKept { document, version, place, text: d.text.clone(), origin: d.origin.clone() })
}
/// The edit that turns one text into another, which leaves alone what both begin and end with.
pub fn between(old: &str, new: &str) -> Vec<Put> {
    let (old, new): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
    let at = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let end = old[at..].iter().rev().zip(new[at..].iter().rev()).take_while(|(a, b)| a == b).count();
    let insert = new[at..new.len() - end].iter().collect();
    vec![Put { at, remove: old.len() - end - at, insert }]
}
/// Where a passage is, in characters. It has to be there once.
pub fn find(text: &str, passage: &str) -> Result<(usize, usize), Fault> {
    let passage = one_ending(passage);
    let passage = passage.as_str();
    if passage.is_empty() {
        return Err(Fault::invalid("Quote the passage as it is in the text."));
    }
    let start: String = passage.chars().take(60).collect();
    // One that overlaps itself is there twice, too.
    let first = text.find(passage);
    let step = passage.chars().next().map_or(1, char::len_utf8);
    match first {
        None => Err(Fault::not_found("such passage in the document. Read it again and quote it exactly")
            .with(serde_json::json!({ "looked_for": start }))),
        Some(at) if text[at + step..].contains(passage) => {
            Err(Fault::conflict("This passage is there more than once. Quote more of the text around it.")
                .with(serde_json::json!({ "looked_for": start })))
        }
        Some(at) => {
            let from = text[..at].chars().count();
            Ok((from, from + passage.chars().count()))
        }
    }
}
fn check_title(title: &str) -> Result<String, Fault> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 200 {
        return Err(Fault::invalid("Give it a title of up to 200 characters."));
    }
    Ok(title.into())
}

operation!(Create: CreateIn => Doc, "documents.create", "New document", "Creates a document for a team or a project, such as a specification. Everyone who can write there can write in it, at the same time.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateIn {
    pub title: String,
    /// The team it belongs to. Leave it out if you give a project.
    #[serde(default)]
    pub team: Option<String>,
    #[serde(default)]
    pub project: Option<String>,
    /// Markdown.
    #[serde(default)]
    pub text: String,
}
impl Command for Create {
    fn run(tx: &mut Tx, i: CreateIn) -> Result<Doc, Fault> {
        let place = match (&i.team, &i.project) {
            (Some(t), None) => Scope::team(t),
            (None, Some(p)) => {
                tx.get::<projects::Project>(p)?.ok_or_else(|| Fault::not_found("such project"))?;
                projects::place(p)
            }
            _ => return Err(Fault::invalid("Say which team or which project it belongs to, one of them.")),
        };
        tx.require(&place, Level::Write)?;
        if i.text.chars().count() > LONGEST {
            return Err(Fault::invalid("A document has at most 300,000 characters. Split it and link the parts."));
        }
        let (title, text, me) = (check_title(&i.title)?, one_ending(&i.text), tx.actor().author());
        let d = Doc {
            id: tx.new_id()[..8].to_owned(),
            origin: tx.origin(&place, &[&title, &text], None)?,
            place,
            title,
            text,
            version: 0,
            marks: vec![],
            created_by: me.clone(),
            created_at: tx.now(),
            changed_by: me,
            changed_at: tx.now(),
            archived_at: None,
            checked: None,
        };
        tx.put(&d)?;
        keep(tx, &d)?;
        trust::has_read(tx, &d, 0)?;
        tx.emit(&d.place, &d.subject(), &DocCreated { document: d.id.clone() })?;
        Ok(d)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichDoc {
    pub document: String,
}
operation!(Get: WhichDoc => DocDetail, "documents.get", "Document", "The text of a document, its comments, and whether you can write in it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DocDetail {
    pub document: Doc,
    /// The place it belongs to, by name.
    pub place_name: String,
    /// Oldest first.
    pub comments: Vec<DocComment>,
    pub can_write: bool,
    /// A person began it or said that it is right. Otherwise agents alone wrote it, as far as is
    /// known.
    #[serde(default)]
    pub by_person: bool,
    /// A person stands for the text as it is now.
    #[serde(default)]
    pub still_checked: bool,
    /// What others changed since you read it, if you had read it before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub news: Option<trust::News>,
}
impl Query for Get {
    fn run(v: &View, i: WhichDoc) -> Result<DocDetail, Fault> {
        let document = load(v, &i.document)?;
        let name = v.get::<kernel::access::Place>(&document.place.0)?.map(|p| p.name);
        Ok(DocDetail {
            place_name: name.unwrap_or_else(|| document.place.0.clone()),
            comments: v.by::<DocComment>("document", &(&document.id,), None, usize::MAX)?.items,
            still_checked: document.is_checked(),
            news: trust::news(v, &document)?,
            by_person: trust::by_person(v, &document)?,
            can_write: document.archived_at.is_none() && v.level(&document.place)? >= Level::Write,
            document,
        })
    }
}

/// A document in a list.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct DocBrief {
    pub id: String,
    pub title: String,
    pub place: Scope,
    pub changed_by: Author,
    pub changed_at: u64,
    pub open_comments: u32,
    pub archived: bool,
    /// A person began it or said that it is right. The others were written by agents alone, as far
    /// as is known.
    #[serde(default)]
    pub by_person: bool,
    /// You read it, or began it.
    #[serde(default)]
    pub read: bool,
    /// Others changed it since you read it.
    #[serde(default)]
    pub changed_since_read: bool,
    /// The last person who said that it is right. It holds for the text as it is now only if
    /// `still_checked`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checked: Option<Checked>,
    #[serde(default)]
    pub still_checked: bool,
}
fn brief(v: &View, d: Doc) -> Result<DocBrief, Fault> {
    let comments = v.by::<DocComment>("document", &(&d.id,), None, usize::MAX)?.items;
    let open = comments.iter().filter(|c| c.resolved.is_none()).count();
    let read = trust::read_by_me(v, &d.id)?;
    let changed_since_read = match &read {
        Some(r) => !trust::by_others(v, &d, r.version, 1)?.is_empty(),
        None => false,
    };
    Ok(DocBrief {
        by_person: trust::by_person(v, &d)?,
        read: read.is_some(),
        changed_since_read,
        still_checked: d.is_checked(),
        checked: d.checked,
        id: d.id,
        title: d.title,
        place: d.place,
        changed_by: d.changed_by,
        changed_at: d.changed_at,
        open_comments: u32::try_from(open).unwrap_or(u32::MAX),
        archived: d.archived_at.is_some(),
    })
}
operation!(List: ListIn => Page<DocBrief>, "documents.list", "Documents", "Documents you can read, the one changed last first: all of them, or those of a team, of a project, or that mention an object.");
#[derive(Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct ListIn {
    pub team: Option<String>,
    pub project: Option<String>,
    /// Only those whose text refers to this, such as `ticket:k3f9a` or `pull:12`.
    pub about: Option<String>,
    /// Those that are put away, instead.
    pub archived: bool,
    pub after: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<DocBrief>, Fault> {
        let place = i.project.as_deref().map(projects::place).or_else(|| i.team.as_deref().map(Scope::team));
        let after = i.after.as_deref();
        let found = match (&i.about, place) {
            (Some(subject), None) => v.by::<Doc>("about", &(subject,), after, 50)?,
            (None, Some(p)) => {
                v.require(&p, Level::Read)?;
                v.by::<Doc>("place", &(&p.0, i.archived), after, 50)?
            }
            (None, None) => v.by::<Doc>("all", &(i.archived,), after, 50)?,
            _ => return Err(Fault::invalid("Ask for a place or for what it is about, one of them.")),
        };
        let items = found.items.into_iter().map(|d| brief(v, d)).collect::<Result<_, _>>()?;
        Ok(Page { items, next: found.next })
    }
}

operation!(Type: TypeIn => Typed, "documents.type", "Type in document", "Carries out an edit made to a certain version of the text, as an editor does while someone types. If the text has changed since, take in the edits from documents.since first. To change a passage you can quote, use documents.edit.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TypeIn {
    pub document: String,
    /// The version of the text that the places are counted in.
    pub version: u64,
    /// In order, without overlap, at most 1,000.
    pub puts: Vec<Put>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Typed {
    /// The version the text has now.
    pub version: u64,
}
impl Command for Type {
    fn run(tx: &mut Tx, i: TypeIn) -> Result<Typed, Fault> {
        let mut d = open(tx, &i.document)?;
        if i.version != d.version {
            return Err(Fault::refuse(
                RefusalCode::Stale,
                "Others have written in the meantime. Take in their edits from documents.since, then send yours again.",
            )
            .with(serde_json::json!({ "version": d.version })));
        }
        if i.puts.len() > 1000 {
            return Err(Fault::invalid("An edit has at most 1,000 places. Send it in parts."));
        }
        change(tx, &mut d, i.puts)?;
        Ok(Typed { version: d.version })
    }
}

operation!(Since: SinceIn => DocEdits, "documents.since", "Edits since", "The edits of a document's text after a version, in order, to bring a copy up to date.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SinceIn {
    pub document: String,
    pub version: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DocEdits {
    /// At most 200. Ask again from the last one if there are more.
    pub edits: Vec<DocEdit>,
    /// The version the text has now.
    pub version: u64,
}
impl Query for Since {
    fn run(v: &View, i: SinceIn) -> Result<DocEdits, Fault> {
        let d = load(v, &i.document)?;
        let to = d.version.min(i.version.saturating_add(200));
        Ok(DocEdits { edits: edits(v, &d, i.version, to)?, version: d.version })
    }
}
/// The edits that led from one version to another.
pub fn edits(v: &View, d: &Doc, from: u64, to: u64) -> Result<Vec<DocEdit>, Fault> {
    let one = |n| v.get::<DocEdit>(&(d.id.clone(), n))?.ok_or_else(|| Fault::Broken(format!("edit {n} is missing")));
    (from.saturating_add(1)..=to).map(one).collect()
}

operation!(Edit: EditIn => Doc, "documents.edit", "Edit document", "Changes the title, or replaces passages you quote. Works while others write in it: only what you quote is changed, and comments stay on their words.");
#[derive(Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct EditIn {
    pub document: String,
    pub title: Option<String>,
    /// Carried out one after another.
    pub replace: Vec<Replace>,
    /// Goes at the end, as a paragraph of its own.
    pub append: Option<String>,
    /// All of the text anew. Prefer `replace`, which leaves alone what others write.
    pub text: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Replace {
    /// A passage exactly as it is in the text. It has to be there once.
    pub find: String,
    /// What to put there. Empty takes the passage out.
    pub with: String,
}
impl Command for Edit {
    fn run(tx: &mut Tx, i: EditIn) -> Result<Doc, Fault> {
        let mut d = open(tx, &i.document)?;
        if let Some(t) = &i.title {
            let title = check_title(t)?;
            if title != d.title {
                d.title = title;
                d.stamp(tx)?;
                tx.put(&d)?;
                tx.emit(&d.place, &d.subject(), &DocRenamed { document: d.id.clone() })?;
            }
        }
        if let Some(t) = &i.text {
            let puts = between(&d.text, &one_ending(t));
            change(tx, &mut d, puts)?;
        }
        if i.replace.len() > 100 {
            return Err(Fault::invalid("Replace at most 100 passages at a time."));
        }
        for r in i.replace {
            let (from, to) = find(&d.text, &r.find)?;
            change(tx, &mut d, vec![Put { at: from, remove: to - from, insert: r.with }])?;
        }
        if let Some(more) = i.append.filter(|m| !m.trim().is_empty()) {
            let end = d.text.trim_end();
            let gap = if end.is_empty() { "" } else { "\n\n" };
            let new = format!("{end}{gap}{}\n", more.trim_end());
            let puts = between(&d.text, &new);
            change(tx, &mut d, puts)?;
        }
        Ok(d)
    }
}

operation!(Archive: ArchiveIn => Changed, "documents.archive", "Put document away", "Takes a document out of the lists, or brings it back. Nobody can write in it meanwhile, and links to it still work.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ArchiveIn {
    pub document: String,
    /// `false` brings it back.
    pub archived: bool,
}
impl Command for Archive {
    fn run(tx: &mut Tx, i: ArchiveIn) -> Result<Changed, Fault> {
        let mut d = load(tx, &i.document)?;
        tx.require(&d.place, Level::Write)?;
        if d.archived_at.is_some() != i.archived {
            d.archived_at = i.archived.then(|| tx.now());
            tx.put(&d)?;
            tx.emit(&d.place, &d.subject(), &DocArchived { document: d.id.clone(), archived: i.archived })?;
        }
        Ok(Changed {})
    }
}

/// A part of a document: from and to in a version of it, or a passage that is there once.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Passage {
    /// The passage exactly as it is in the text. Leave the rest out if you give this.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quote: Option<String>,
    /// The version of the text that `from` and `to` are counted in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<u64>,
    /// In characters from the start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<usize>,
}
impl Passage {
    /// Where it is now. Nothing if it does not say.
    pub fn now(&self, v: &View, d: &Doc) -> Result<Option<(usize, usize)>, Fault> {
        let (from, to) = match (&self.quote, self.from, self.to) {
            (Some(q), ..) => return find(&d.text, q).map(Some),
            (None, Some(from), Some(to)) => (from, to),
            (None, None, None) => return Ok(None),
            _ => return Err(Fault::invalid("Say where the passage begins and where it ends.")),
        };
        let version = self.version.unwrap_or(d.version);
        if version > d.version || d.version - version > 1000 {
            return Err(Fault::refuse(
                RefusalCode::Stale,
                "The text has changed a lot since. Choose the passage again.",
            ));
        }
        let mut place = (from, to);
        for e in edits(v, d, version, d.version)? {
            place = splice::moved_range(place.0, place.1, &sizes(&e.puts));
        }
        if place.0 >= place.1 || place.1 > d.text.chars().count() {
            return Err(Fault::conflict("This passage is no longer in the text. Choose another."));
        }
        Ok(Some(place))
    }
}
pub fn part(text: &str, (from, to): (usize, usize)) -> String {
    text.chars().skip(from).take(to - from).collect()
}

operation!(MakeTicket: MakeTicketIn => Ticket, "documents.make_ticket", "New ticket from passage", "Creates a ticket from a passage of a document. The passage becomes its description, and the document gets a link to the ticket behind it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MakeTicketIn {
    pub document: String,
    #[serde(flatten)]
    pub passage: Passage,
    /// The first line of the passage, if left out.
    #[serde(default)]
    pub title: Option<String>,
    /// The team of the document or the one that leads its project, if left out.
    #[serde(default)]
    pub team: Option<String>,
}
impl Command for MakeTicket {
    fn run(tx: &mut Tx, i: MakeTicketIn) -> Result<Ticket, Fault> {
        let mut d = open(tx, &i.document)?;
        let Some(place) = i.passage.now(tx, &d)? else {
            return Err(Fault::invalid("Say which passage of the document becomes the ticket."));
        };
        let said = part(&d.text, place);
        let project = d.place.0.strip_prefix("project:").map(str::to_owned);
        let team = match (i.team, d.place.0.strip_prefix("team:"), &project) {
            (Some(t), ..) => t,
            (None, Some(t), _) => t.to_owned(),
            (None, None, Some(p)) => {
                let p = tx.get::<projects::Project>(p)?.ok_or_else(|| Fault::not_found("such project"))?;
                p.teams.into_iter().next().unwrap_or_default()
            }
            _ => return Err(Fault::invalid("Say which team the ticket is for.")),
        };
        tx.require(&Scope::team(&team), Level::Write)?;
        let first = said.lines().map(plain).find(|l| !l.is_empty()).unwrap_or_default();
        let title = i.title.unwrap_or_else(|| first.chars().take(200).collect());
        // A passage that says no more than the title is not said twice.
        let more = if plain(said.trim()) == title.trim() { String::new() } else { format!("{}\n\n", said.trim()) };
        let new = crate::ops::CreateIn {
            team: team.clone(),
            title,
            set: crate::ops::Fields {
                description: Some(format!("{more}From {}", d.subject())),
                project: project.filter(|p| projects::check(tx, &team, p).is_ok()),
                ..crate::ops::Fields::default()
            },
            backlog: false,
            blocked_by: vec![],
            parent: None,
            found_while: None,
            unrelated: true,
            temporary_hours: None,
        };
        // What came from outside stays marked so in the ticket.
        let trusted = tx.is_trusted(&d.place, &d.origin)?;
        let make = |tx: &mut Tx| crate::ops::create(tx, new, true);
        let t = if trusted { make(tx)? } else { tx.from_outside(make)? };
        let at = place.0 + said.trim_end().chars().count();
        change(tx, &mut d, vec![Put { at, remove: 0, insert: format!(" #{}", t.id) }])?;
        Ok(t)
    }
}
/// A line without what marks it as a heading, a list item, a quote or a task.
fn plain(line: &str) -> &str {
    let mut l = line.trim();
    for mark in ["#", ">", "-", "*", "+", "[ ]", "[x]"] {
        l = l.trim_start_matches(mark).trim_start();
    }
    let digits = l.trim_start_matches(|c: char| c.is_ascii_digit());
    match digits.strip_prefix(". ") {
        Some(rest) if digits.len() < l.len() => rest.trim(),
        _ => l,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn references_in_a_text_are_found() {
        let found = mentions("See #k3f9a, pull:12. and (ticket:ab12c) at https://a.example/x:y, or note: this #x");
        assert_eq!(found.into_iter().collect::<Vec<_>>(), ["pull:12", "ticket:ab12c", "ticket:k3f9a"]);
    }
    #[test]
    fn a_line_becomes_a_title_without_its_marks() {
        for (line, title) in [("## Goal", "Goal"), ("- [ ] Do it", "Do it"), ("12. Then", "Then"), ("3 cats", "3 cats")]
        {
            assert_eq!(plain(line), title);
        }
    }
    #[test]
    fn a_passage_is_quoted_exactly_and_is_there_once() {
        assert_eq!(find("a é b é", "b").ok(), Some((4, 5)));
        for (text, quoted) in [("a é b é", "é"), ("aaa", "aa"), ("abc", "x"), ("abc", "")] {
            assert!(find(text, quoted).is_err(), "{quoted} in {text}");
        }
    }
    proptest! {
        #[test]
        fn one_text_becomes_the_other(a in "[abé ]{0,12}", b in "[abé ]{0,12}") {
            prop_assert_eq!(applied(&a, &between(&a, &b)), b);
        }
    }
}
