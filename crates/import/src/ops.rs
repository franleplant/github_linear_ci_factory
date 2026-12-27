use crate::item::{Item, Missed, What};
use crate::model::*;
use crate::{Targets, read, step, write};
use files::store::Files;
use kernel::access::Place;
use kernel::*;
use rules::access::{Role, Visibility};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use workflows::vault::Vault;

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
        .command::<KeepInStep>()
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
    /// What to give when starting.
    pub asks: Vec<Asks>,
    /// What to write in `within`, to import only a part.
    pub within: String,
    /// The page of that service where one gets the key or the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub there: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ImportAsks")]
pub enum Asks {
    File,
    Address,
    User,
    Key,
    Within,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ImportSources {
    pub sources: Vec<ImportSource>,
}
operation!(Sources: Nothing => ImportSources, "imports.sources", "Import sources", "Services that Plumbline can import from, what it brings from each, and how to start.");
impl Query for Sources {
    fn run(_: &View, _: Nothing) -> Result<ImportSources, Fault> {
        let one = |from: Service| {
            match from {
            Service::GitHub | Service::GitLab => ImportSource {
                from,
                name: from.name().into(),
                brings: vec![
                    What::Repository,
                    What::Project,
                    What::Ticket,
                    What::Pull,
                    What::Review,
                    What::Comment,
                    What::Link,
                    What::Release,
                ],
                how: if from == Service::GitHub {
                    "Make a personal access token on GitHub, under Settings, Developer settings. It only has to read `Contents`, `Issues`, `Pull requests` and `Metadata` of these repositories."
                } else {
                    "Make a personal access token on GitLab, under Preferences, Access tokens. It needs read_api and read_repository."
                }
                .into(),
                files: vec![],
                asks: vec![Asks::Within, Asks::Key, Asks::Address],
                within: "The repositories, such as acme/shop.".into(),
                there: Some(if from == Service::GitHub {
                    "https://github.com/settings/personal-access-tokens/new?name=Plumbline&contents=read&issues=read&pull_requests=read"
                } else {
                    "https://gitlab.com/-/user_settings/personal_access_tokens?name=Plumbline&scopes=read_api,read_repository"
                }.into()),
            },
            Service::Linear => ImportSource {
                from,
                name: from.name().into(),
                brings: vec![What::Project, What::Cycle, What::Ticket, What::Comment, What::Link],
                how: "Make a personal key in Linear, under Settings, Security and access. It only has to read.".into(),
                files: vec![],
                asks: vec![Asks::Key, Asks::Within],
                within: "Keys of teams in Linear, such as ENG. One team at a time keeps its cycles apart.".into(),
                there: Some("https://linear.app/settings/account/security".into()),
            },
            Service::Jira => ImportSource {
                from,
                name: from.name().into(),
                brings: vec![What::Project, What::Cycle, What::Ticket, What::Comment, What::Link],
                how: "Make an API token at id.atlassian.com, under Security, and give the address of your account with it."
                    .into(),
                files: vec![],
                asks: vec![Asks::Address, Asks::User, Asks::Key, Asks::Within],
                within: "Keys of projects in Jira, such as SHOP.".into(),
                there: Some("https://id.atlassian.com/manage-profile/security/api-tokens".into()),
            },
            Service::Slack => ImportSource {
                asks: vec![Asks::File],
                within: String::new(),
                from,
                name: from.name().into(),
                brings: vec![What::Channel, What::Comment],
                how: "Export everything in Slack, under Settings, Import/Export Data, and choose the ZIP file it gives you."
                    .into(),
                files: vec![".zip".into()],
                there: Some("https://slack.com/help/articles/201658943-Export-your-workspace-data".into()),
            },
            Service::Beads => ImportSource {
                asks: vec![Asks::File],
                within: String::new(),
                from,
                name: from.name().into(),
                brings: vec![What::Ticket, What::Comment, What::Link],
                how: "Run `bd export -o issues.jsonl` in the project, and choose that file.".into(),
                files: vec![".jsonl".into()],
                there: None,
            },
        }
        };
        Ok(ImportSources { sources: Service::ALL.map(one).into() })
    }
}

operation!(Start: StartImport => Import, "imports.start", "Read import", "Reads everything there is in another service, for you to look at. Nothing is written until imports.begin.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct StartImport {
    pub from: Service,
    /// The team that gets the tickets. Not needed for what brings none, such as Slack.
    #[serde(default)]
    pub team: Option<String>,
    /// Makes a team with this name for the tickets, if you give no `team`.
    #[serde(default)]
    pub new_team: Option<String>,
    /// A file you uploaded, such as the export of Beads.
    #[serde(default)]
    pub file: Option<String>,
    /// Where the service is, such as `https://shop.atlassian.net`.
    #[serde(default)]
    pub address: Option<String>,
    /// The account that the key belongs to, for Jira: an email address.
    #[serde(default)]
    pub user: Option<String>,
    /// What opens the service. It is sealed, and nobody can read it back.
    #[serde(default)]
    pub key: Option<String>,
    /// Only these teams or projects of the service, by their keys, such as `ENG`.
    #[serde(default)]
    pub within: Vec<String>,
    /// What to call it. The name of the file or the service, if left out.
    #[serde(default)]
    pub name: Option<String>,
}
impl Command for Start {
    fn run(tx: &mut Tx, i: StartImport) -> Result<Import, Fault> {
        admin(tx)?;
        let given = |s: Option<String>| s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        let mut team = given(i.team).filter(|_| i.from != Service::Slack);
        let new_team = given(i.new_team).filter(|_| i.from != Service::Slack && team.is_none());
        match &team {
            Some(t) if tx.get::<Place>(&Scope::team(t).0)?.is_none() => return Err(Fault::not_found("such team")),
            None if i.from != Service::Slack && new_team.is_none() => {
                return Err(Fault::invalid("Say which team gets the tickets, or give a name for a new one."));
            }
            _ => {}
        }
        let (mut file, mut called) = (None, i.from.name().to_owned());
        let within: Vec<String> = i.within.into_iter().filter_map(|w| given(Some(w))).collect();
        let (key, mut address, user) = (given(i.key), None, given(i.user));
        let name = i.from.name();
        if matches!(i.from, Service::Slack | Service::Beads) {
            let id = given(i.file).ok_or_else(|| Fault::invalid(format!("Choose a file. {name} writes one.")))?;
            let f = take(tx, &id)?;
            (file, called) = (Some(f.hash), f.name);
        } else {
            if key.is_none() {
                return Err(Fault::invalid(format!("Give a key that {name} accepts.")));
            }
            if !within.is_empty() {
                called = format!("{name} {}", within.join(", "));
            }
            address = Some(match i.from {
                Service::Jira => place_of(given(i.address))?,
                Service::GitHub => match given(i.address) {
                    None => crate::services::github::ADDRESS.into(),
                    some => place_of(some)?,
                },
                Service::GitLab => match given(i.address) {
                    None => crate::services::gitlab::ADDRESS.into(),
                    some => place_of(some)?,
                },
                _ => given(i.address).unwrap_or_else(|| crate::services::linear::ADDRESS.into()),
            });
            let repository = |w: &String| w.split('/').filter(|p| !p.is_empty()).count() >= 2;
            let code = matches!(i.from, Service::GitHub | Service::GitLab);
            if code && (within.is_empty() || !within.iter().all(repository)) {
                return Err(Fault::invalid("Say which repositories, each with its owner, such as acme/shop."));
            }
            if i.from == Service::Jira && user.is_none() {
                return Err(Fault::invalid("Give the email address of the account in Jira that made the token."));
            }
            let common = |o: &Import| {
                let all = o.within.is_empty() || within.is_empty();
                all || o.within.iter().any(|w| within.contains(w))
            };
            let known = tx.list::<Import>(&(), None, usize::MAX)?.items;
            let same = |o: &&Import| o.from == i.from && o.address == address && o.state != State::Failed && common(o);
            if let Some(o) = known.iter().find(same) {
                return Err(Fault::conflict(format!(
                    "The import \"{}\" already covers some of this, which would then be here twice. Repeat that one.",
                    o.name
                )));
            }
        }
        let name = given(i.name).unwrap_or(called);
        if tx.get::<Place>(&place().0)?.is_none() {
            let p = Place { scope: place(), name: "Imports".into(), visibility: Visibility::Private };
            tx.as_system("the first import, by someone who may", |tx| tx.put(&p))?;
        }
        if let Some(name) = new_team {
            team = Some(tx.service::<Targets>()?.0.team(tx, &name)?);
        }
        let mut new = Import {
            id: tx.new_id(),
            from: i.from,
            name: name.chars().take(200).collect(),
            team: team.unwrap_or_default(),
            file,
            address,
            user,
            within,
            state: State::Reading,
            round: 1,
            by: tx.actor().author(),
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
            began: 0,
            read_at: tx.now(),
            since: None,
            step: None,
        };
        if let Some(k) = key {
            keep(tx, &new, &k)?;
        }
        enter(tx, &mut new, State::Reading)?;
        read::ask(tx, &new, 0, None)?;
        Ok(new)
    }
}
fn keep(tx: &mut Tx, i: &Import, key: &str) -> Result<(), Fault> {
    let sealed = tx.service::<Vault>()?.seal(&bound(i), key)?;
    let k = Key { import: i.id.clone(), sealed };
    tx.as_system("keys are used by Plumbline itself, and never shown", |tx| tx.put(&k))
}
/// The address of a site, without what comes after it.
fn place_of(address: Option<String>) -> Result<String, Fault> {
    let wrong = || Fault::invalid("Give the address as you see it in the browser, such as https://shop.atlassian.net.");
    let a = address.ok_or_else(wrong)?;
    let site = a.strip_prefix("https://").unwrap_or(&a).split('/').next().unwrap_or_default();
    if site.is_empty() || site.contains(['@', ' ', '?', '#']) {
        return Err(wrong());
    }
    Ok(format!("https://{site}"))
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
                let mut title = item.title();
                for (word, key) in &item.mentions {
                    if let Some(person) = key.strip_prefix("person ")
                        && let Some(k) = v.get::<Known>(&person.to_owned())?
                    {
                        title = title.replace(word, &format!("@{}", k.name));
                    }
                }
                out.push(FoundItem {
                    what: item.what(),
                    title,
                    by,
                    at: item.at,
                    subject: known.map(|a| a.subject),
                    key: item.label(),
                    url: item.url,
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
        if let (Some(e), false, 1) = (&i.elsewhere, b.twice, i.round) {
            let m = format!(
                "{} of these were already brought in by the import {}. Repeat that one instead, or set `twice` to have them here twice.",
                e.count, e.import
            );
            return Err(Fault::conflict(m).with(e));
        }
        if i.next == (0, 0, 0) {
            i.began = tx.now();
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
        if i.looks() {
            return Err(Fault::conflict("It is kept in step. Turn that off to stop it."));
        }
        match i.state {
            State::Writing => enter(tx, &mut i, State::Stopped)?,
            // Nothing is here yet, so there is nothing to go on with.
            State::Reading | State::Ready => {
                i.problem = Some("Someone stopped it before it wrote anything. Try again to read it once more.".into());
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
    /// Another key, if the last one no longer works.
    #[serde(default)]
    pub key: Option<String>,
}
impl Command for Repeat {
    fn run(tx: &mut Tx, r: RepeatImport) -> Result<Import, Fault> {
        let mut i = mine(tx, &r.import)?;
        if matches!(i.state, State::Reading | State::Writing) && !i.looks() {
            return Err(Fault::conflict("It is still going on. Stop it first, or wait until it is done."));
        }
        if let Some(f) = r.file {
            i.file = Some(take(tx, &f)?.hash);
        }
        if let Some(k) = r.key.filter(|k| !k.trim().is_empty()) {
            keep(tx, &i, k.trim())?;
        }
        write::clear(tx, &i)?;
        for l in tx.list::<Line>(&(&i.id,), None, usize::MAX)?.items {
            tx.remove(&l)?;
        }
        i.round += 1;
        (i.read_at, i.since) = (tx.now(), None);
        if let Some(s) = &mut i.step {
            s.looking = tx.now();
        }
        (i.counts, i.total, i.written, i.missed) = (BTreeMap::new(), 0, 0, 0);
        (i.problem, i.elsewhere, i.next) = (None, None, (0, 0, 0));
        enter(tx, &mut i, State::Reading)?;
        read::ask(tx, &i, 0, None)?;
        Ok(i)
    }
}

operation!(KeepInStep: KeepIn => Import, "imports.keep_in_step", "Keep in step", "Keeps an import and the service it came from in step, in both directions, about once a minute: what changes there changes here, and what changes here is changed there with the key of the import. A field that changed on both sides waits for someone to decide. For GitHub, Linear and Jira.", NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct KeepIn {
    pub import: String,
    /// False ends it. Everything stays as it is on both sides.
    pub on: bool,
}
impl Command for KeepInStep {
    fn run(tx: &mut Tx, k: KeepIn) -> Result<Import, Fault> {
        let mut i = mine(tx, &k.import)?;
        match (k.on, i.step.is_some()) {
            (true, false) => {
                if !crate::services::send::can(i.from) {
                    let m =
                        format!("{} cannot be kept in step. Repeat the import to bring in what is new.", i.from.name());
                    return Err(Fault::invalid(m));
                }
                if i.state != State::Done {
                    return Err(Fault::conflict("Import it first, and wait until that is done."));
                }
                step::begin(tx, &mut i)?;
            }
            (false, true) => {
                if i.looks() {
                    // What was read and not written yet comes when someone repeats it.
                    write::clear(tx, &i)?;
                    i.state = State::Done;
                }
                i.since = None;
                tx.as_system("the import owns what it set up", |tx| step::end(tx, &mut i))?;
                tx.put(&i)?;
            }
            _ => {}
        }
        Ok(i)
    }
}

operation!(Accept: AcceptImport => Import, "imports.accept", "Accept import", "Says that agents may rely on what an import brought, which otherwise counts as written by outsiders. For all of it, or only for what members with write access wrote, which leaves out code. All of it includes branches, tags and pull requests that merged, but not the commits of others, which are accepted by approving them. What others changed since is not included.", NEEDS_PERSON);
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
        i.accepted = Some(Accepted { by, at, round, only_members: a.only_members, count: 0, code: false, going: true });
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
                from.push(CameFrom { service: import.from.name().into(), key: a.label, url: a.url, at: a.at });
            }
        }
        Ok(Origins { from })
    }
}
