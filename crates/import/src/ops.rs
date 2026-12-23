use crate::item::{Item, Missed, What};
use crate::model::*;
use crate::{Targets, read, write};
use files::store::Files;
use kernel::access::Place;
use kernel::*;
use rules::access::{Role, Visibility};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub fn register(r: Registry) -> Registry {
    r.query::<Sources>()
        .command::<Start>()
        .query::<List>()
        .query::<Get>()
        .query::<Items>()
        .query::<People>()
        .command::<MatchPerson>()
        .query::<NotImported>()
        .query::<Conflicts>()
        .command::<SettleConflict>()
        .command::<Begin>()
        .command::<Stop>()
        .command::<Repeat>()
        .command::<Accept>()
        .query::<Of>()
}

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $extra:ident)*) => {
        pub struct $name;
        impl Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            $(const $extra: bool = true;)*
            type In = $in;
            type Out = $out;
        }
    };
}

/// Imports bring in content for everyone and in the name of others.
fn admin(v: &View) -> Result<(), Fault> {
    if v.level(&Scope::org())? >= Level::Manage {
        return Ok(());
    }
    let why = "Only administrators of the organization can import. Ask one of them.";
    Err(Fault::refuse(op::RefusalCode::Forbidden, why))
}
fn mine(v: &View, id: &str) -> Result<Import, Fault> {
    admin(v)?;
    load(v, id)
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ImportNothing")]
pub struct Nothing {}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichImport {
    pub import: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ImportPage {
    pub import: String,
    /// The `next` value of the page before.
    #[serde(default)]
    pub after: Option<String>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ImportSource {
    pub from: Service,
    pub name: String,
    /// What it brings.
    pub brings: Vec<What>,
    /// How to give Plumbline what is there.
    pub how: String,
    /// Which files it reads, by the end of their name. Empty if it reads none.
    pub files: Vec<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ImportSources {
    pub sources: Vec<ImportSource>,
}
operation!(Sources: Nothing => ImportSources, "imports.sources", "Import sources", "Services that Plumbline can import from, what it brings from each, and how to start.");
impl Query for Sources {
    fn run(_: &View, _: Nothing) -> Result<ImportSources, Fault> {
        let one = |from: Service| match from {
            Service::Beads => ImportSource {
                from,
                name: from.name().into(),
                brings: vec![What::Ticket, What::Comment, What::Link],
                how: "Run `bd export -o issues.jsonl` in the project, and choose that file.".into(),
                files: vec![".jsonl".into()],
            },
        };
        Ok(ImportSources { sources: Service::ALL.map(one).into() })
    }
}

operation!(Start: StartImport => Import, "imports.start", "Read import", "Reads everything there is in another service, for you to look at. Nothing is written until imports.begin.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct StartImport {
    pub from: Service,
    /// The team that gets the tickets.
    pub team: String,
    /// A file you uploaded, such as the export of Beads.
    #[serde(default)]
    pub file: Option<String>,
    /// What to call it. The name of the file, if left out.
    #[serde(default)]
    pub name: Option<String>,
}
impl Command for Start {
    fn run(tx: &mut Tx, i: StartImport) -> Result<Import, Fault> {
        admin(tx)?;
        let team = Scope::team(&i.team);
        if tx.get::<Place>(&team.0)?.is_none() {
            return Err(Fault::not_found("such team"));
        }
        let file = i
            .file
            .ok_or_else(|| Fault::invalid(format!("Choose the file to import from. {} gives one.", i.from.name())))?;
        let f = take(tx, &file)?;
        let name = i.name.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()).unwrap_or(f.name);
        if tx.get::<Place>(&place().0)?.is_none() {
            let p = Place { scope: place(), name: "Imports".into(), visibility: Visibility::Private };
            tx.as_system("the first import, by someone who may", |tx| tx.put(&p))?;
        }
        let mut new = Import {
            id: tx.new_id(),
            from: i.from,
            name: name.chars().take(200).collect(),
            team: i.team,
            file: Some(f.hash),
            state: State::Reading,
            round: 1,
            by: tx.actor().member.clone(),
            at: tx.now(),
            changed_at: tx.now(),
            counts: BTreeMap::new(),
            total: 0,
            written: 0,
            missed: 0,
            problem: None,
            accepted: None,
            elsewhere: None,
            next: (0, 0, 0),
        };
        enter(tx, &mut new, State::Reading)?;
        read::ask(tx, &new, 0, None)?;
        Ok(new)
    }
}
/// The import keeps the contents, so the upload itself is done with.
fn take(tx: &mut Tx, file: &str) -> Result<files::File, Fault> {
    let mine = Scope::member(&tx.actor().member);
    let f = tx.get::<files::File>(&file.to_owned())?.filter(|f| f.place == mine);
    let f = f.ok_or_else(|| Fault::not_found("unused file of yours with this identifier"))?;
    tx.remove(&f)?;
    Ok(f)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListImports {
    #[serde(default)]
    pub after: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ImportList {
    pub items: Vec<Import>,
    pub next: Option<String>,
}
operation!(List: ListImports => ImportList, "imports.list", "Imports", "What was imported or is being imported, newest first.");
impl Query for List {
    fn run(v: &View, i: ListImports) -> Result<ImportList, Fault> {
        admin(v)?;
        let page = v.by::<Import>("newest", &(), i.after.as_deref(), 50)?;
        Ok(ImportList { items: page.items, next: page.next })
    }
}
operation!(Get: WhichImport => Import, "imports.get", "Import", "How far an import is: what it found, what it made and changed here, and what it left out.");
impl Query for Get {
    fn run(v: &View, i: WhichImport) -> Result<Import, Fault> {
        mine(v, &i.import)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FoundItem {
    pub key: String,
    pub what: What,
    pub title: String,
    pub by: Option<String>,
    /// Milliseconds since 1970.
    pub at: u64,
    pub url: Option<String>,
    /// What it already is here, from an earlier round.
    pub subject: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FoundItems {
    pub items: Vec<FoundItem>,
    pub next: Option<String>,
}
operation!(Items: ImportPage => FoundItems, "imports.items", "What was found", "Everything an import found, to look at before it is written: tickets first, then comments, then links.");
impl Query for Items {
    fn run(v: &View, i: ImportPage) -> Result<FoundItems, Fault> {
        let import = mine(v, &i.import)?;
        let page = v.list::<Chunk>(&(&import.id,), i.after.as_deref(), 1)?;
        let mut out = Vec::new();
        for c in page.items {
            let items: Vec<Item> = serde_json::from_slice(&v.service::<Files>()?.read(&c.hash)?)?;
            for item in items {
                let by = item.by.as_ref().map(|k| v.get::<Known>(k)).transpose()?.flatten().map(|k| k.name);
                let known = v.get::<Arrived>(&(import.id.clone(), item.key.clone()))?;
                out.push(FoundItem {
                    what: item.what(),
                    title: item.title(),
                    by,
                    at: item.at,
                    subject: known.map(|a| a.subject),
                    url: item.url,
                    key: item.key,
                });
            }
        }
        Ok(FoundItems { items: out, next: page.next })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ImportPeople {
    pub items: Vec<Known>,
    pub next: Option<String>,
}
operation!(People: ImportPage => ImportPeople, "imports.people", "People in an import", "Who wrote what an import found, and which members they are here.");
impl Query for People {
    fn run(v: &View, i: ImportPage) -> Result<ImportPeople, Fault> {
        let import = mine(v, &i.import)?;
        let page = v.list::<Seen>(&(&import.id,), i.after.as_deref(), 100)?;
        let mut items = Vec::new();
        for s in page.items {
            items.extend(v.get::<Known>(&s.person)?);
        }
        Ok(ImportPeople { items, next: page.next })
    }
}

operation!(MatchPerson: Match => Known, "imports.match_person", "Match person", "Says which member someone in the other service is, or that they are none. If their things are already here, repeat the import to put the member's name on them.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Match {
    /// Such as `beads:ada`.
    pub person: String,
    /// Leave it out if they are not a member here.
    #[serde(default)]
    pub member: Option<String>,
}
impl Command for MatchPerson {
    fn run(tx: &mut Tx, i: Match) -> Result<Known, Fault> {
        admin(tx)?;
        let mut k = tx.get::<Known>(&i.person)?.ok_or_else(|| Fault::not_found("such person in an import"))?;
        if let Some(m) = &i.member {
            let found = tx.get::<Member>(m)?.filter(|m| m.active && m.role != Role::Outsider);
            found.ok_or_else(|| Fault::not_found("such member"))?;
        }
        (k.member, k.matched) = (i.member, Matched::Chosen);
        tx.put(&k)?;
        Ok(k)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Report {
    pub items: Vec<Missed>,
    pub next: Option<String>,
}
operation!(NotImported: ImportPage => Report, "imports.missed", "Not imported", "What an import could not bring along, or not in full, each with the reason and what to do instead.");
impl Query for NotImported {
    fn run(v: &View, i: ImportPage) -> Result<Report, Fault> {
        let import = mine(v, &i.import)?;
        let page = v.list::<Line>(&(&import.id,), i.after.as_deref(), 100)?;
        Ok(Report { items: page.items.into_iter().map(|l| l.missed).collect(), next: page.next })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ImportConflicts {
    pub items: Vec<Conflict>,
    pub next: Option<String>,
}
operation!(Conflicts: ImportPage => ImportConflicts, "imports.conflicts", "Import conflicts", "Fields that were changed both here and there since the last import. They stay as they are here until someone decides.");
impl Query for Conflicts {
    fn run(v: &View, i: ImportPage) -> Result<ImportConflicts, Fault> {
        let import = mine(v, &i.import)?;
        let page = v.list::<Conflict>(&(&import.id,), i.after.as_deref(), 100)?;
        Ok(ImportConflicts { items: page.items, next: page.next })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WhichSide {
    /// As it is here.
    Ours,
    /// As it is in the other service.
    Theirs,
}
operation!(SettleConflict: Settle => Nothing, "imports.settle_conflict", "Settle conflict", "Decides whether a field that changed on both sides stays as it is here or becomes what it is there.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Settle {
    pub import: String,
    pub key: String,
    pub field: String,
    pub take: WhichSide,
}
impl Command for SettleConflict {
    fn run(tx: &mut Tx, s: Settle) -> Result<Nothing, Fault> {
        let i = mine(tx, &s.import)?;
        let c = tx.get::<Conflict>(&(s.import, s.key, s.field))?;
        let c = c.ok_or_else(|| Fault::not_found("such conflict. Someone may have settled it"))?;
        let take = s.take == WhichSide::Theirs;
        tx.as_system("an administrator decides what an import they may run does", |tx| write::decide(tx, i, c, take))?;
        Ok(Nothing {})
    }
}

operation!(Begin: BeginImport => Import, "imports.begin", "Import", "Writes what an import found, or goes on with one that was stopped. Work goes on meanwhile, and nobody is notified of what arrives.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct BeginImport {
    pub import: String,
    /// Import even what another import already brought in, which then exists twice.
    #[serde(default)]
    pub twice: bool,
}
impl Command for Begin {
    fn run(tx: &mut Tx, b: BeginImport) -> Result<Import, Fault> {
        let mut i = mine(tx, &b.import)?;
        match i.state {
            State::Ready | State::Stopped => {}
            State::Reading => return Err(Fault::conflict("It is still being read. Wait until it is ready.")),
            State::Writing => return Ok(i),
            State::Done => return Err(Fault::conflict("It is done. Repeat it to bring in what changed since.")),
            State::Failed => return Err(Fault::conflict("It failed. Repeat it, or start another one.")),
        }
        if let (Some((other, n)), false, 1) = (&i.elsewhere, b.twice, i.round) {
            let m = format!(
                "{n} of these were already brought in by the import {other}. Repeat that one instead, or set `twice` to have them here twice."
            );
            return Err(Fault::conflict(m).with(serde_json::json!({ "import": other, "count": n })));
        }
        enter(tx, &mut i, State::Writing)?;
        write::ask(tx, &i)?;
        Ok(i)
    }
}
operation!(Stop: WhichImport => Import, "imports.stop", "Stop import", "Stops an import where it is. What it wrote stays, and imports.begin goes on from there.");
impl Command for Stop {
    fn run(tx: &mut Tx, w: WhichImport) -> Result<Import, Fault> {
        let mut i = mine(tx, &w.import)?;
        match i.state {
            State::Writing => enter(tx, &mut i, State::Stopped)?,
            // Nothing is here yet, so there is nothing to go on with.
            State::Reading | State::Ready => {
                i.problem = Some("Someone stopped it before it wrote anything. Repeat it to read again.".into());
                enter(tx, &mut i, State::Failed)?;
            }
            _ => {}
        }
        Ok(i)
    }
}
operation!(Repeat: RepeatImport => Import, "imports.repeat", "Repeat import", "Reads the other service again, to bring in what is new or changed. Nothing is added twice, and what was changed here stays.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RepeatImport {
    pub import: String,
    /// A new export, if it reads a file. The last one is read again if this is left out.
    #[serde(default)]
    pub file: Option<String>,
}
impl Command for Repeat {
    fn run(tx: &mut Tx, r: RepeatImport) -> Result<Import, Fault> {
        let mut i = mine(tx, &r.import)?;
        if matches!(i.state, State::Reading | State::Writing) {
            return Err(Fault::conflict("It is still going on. Stop it first, or wait until it is done."));
        }
        if let Some(f) = r.file {
            i.file = Some(take(tx, &f)?.hash);
        }
        for c in tx.list::<Chunk>(&(&i.id,), None, usize::MAX)?.items {
            tx.remove(&c)?;
        }
        for l in tx.list::<Line>(&(&i.id,), None, usize::MAX)?.items {
            tx.remove(&l)?;
        }
        i.round += 1;
        (i.counts, i.total, i.written, i.missed) = (BTreeMap::new(), 0, 0, 0);
        (i.problem, i.elsewhere, i.next) = (None, None, (0, 0, 0));
        enter(tx, &mut i, State::Reading)?;
        read::ask(tx, &i, 0, None)?;
        Ok(i)
    }
}

operation!(Accept: AcceptImport => Import, "imports.accept", "Accept import", "Says that agents may rely on what an import brought, which otherwise counts as written by outsiders. For all of it, or only for what members with write access wrote. What others changed since is not included.", NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AcceptImport {
    pub import: String,
    /// Only what was written by people who are members with write access where it is now.
    #[serde(default)]
    pub only_members: bool,
}
impl Command for Accept {
    fn run(tx: &mut Tx, a: AcceptImport) -> Result<Import, Fault> {
        let mut i = mine(tx, &a.import)?;
        if i.state != State::Done {
            return Err(Fault::conflict("Wait until the import is done, so that you accept all it brought at once."));
        }
        let by = tx.actor().member.clone();
        let (at, round) = (tx.now(), i.round);
        i.problem = None;
        i.accepted = Some(Accepted { by, at, round, only_members: a.only_members, count: 0, going: true });
        tx.put(&i)?;
        write::accept(tx, &i, None)?;
        Ok(i)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AboutSubject {
    /// Such as `ticket:k3f9`.
    pub subject: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CameFrom {
    pub service: String,
    /// What it is called there.
    pub key: String,
    pub url: Option<String>,
    /// When it was written there. Milliseconds since 1970.
    pub at: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Origins {
    pub from: Vec<CameFrom>,
}
operation!(Of: AboutSubject => Origins, "imports.of", "Imported from", "Where something was imported from, for anyone who can read it. Empty if it was made here.");
impl Query for Of {
    fn run(v: &View, i: AboutSubject) -> Result<Origins, Fault> {
        let look = |v: &View| {
            let all = v.by::<Arrived>("subject", &(&i.subject,), None, 20)?.items;
            all.into_iter().map(|a| Ok((v.get::<Import>(&a.import)?, a))).collect::<Result<Vec<_>, Fault>>()
        };
        let all = v.as_system("shown only to those who can read it, checked below", look)?;
        let mut from = Vec::new();
        for (import, a) in all {
            let sees = v.service::<Targets>()?.0.now(v, a.what, &a.subject)?.is_some();
            if let (Some(import), true) = (import, sees) {
                from.push(CameFrom { service: import.from.name().into(), key: a.key, url: a.url, at: a.at });
            }
        }
        Ok(Origins { from })
    }
}
