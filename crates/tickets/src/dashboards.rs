//! Pages of numbers and lists that someone chose, such as for a wall screen (PLAN-18).
//!
//! A dashboard says what to show and never what it said. Each number is worked out for whoever looks,
//! from what they may read, so sharing a page gives nobody more to see. What a tile is about is left
//! out for those who cannot see that place.

use crate::insights;
use crate::model::{Brief, Ticket};
use crate::operation;
use crate::ops::Changed;
use crate::projects;
use crate::views::{self, Look, SavedView};
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

const MOST_TILES: usize = 30;
/// How many of what is behind a number are shown beside it.
const ROWS: usize = 8;

/// What a tile shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TileOf")]
#[serde(tag = "of", rename_all = "snake_case")]
pub enum Show {
    /// How many tickets fit, and the first of them.
    Tickets {
        /// A saved view. What `look` says is then not used.
        #[serde(default)]
        view: Option<String>,
        #[serde(default)]
        look: Box<Look>,
    },
    /// Tickets that a team finished, by week.
    Finished {
        team: String,
        /// 1 to 52.
        weeks: u32,
    },
    /// How far a project is, in percent.
    Project { project: String },
    /// Runs by day, and how many of them failed.
    Runs {
        /// Such as `team:payments` or `repo:k3f9`. Everything the reader can see, if left out.
        #[serde(default)]
        place: Option<Scope>,
        days: u32,
    },
    /// What runs cost by day, in millionths of a dollar.
    Cost {
        #[serde(default)]
        place: Option<Scope>,
        days: u32,
    },
    /// How many of the things that repositories say always hold are supported by evidence.
    Evidence {
        /// Only this repository, by its identifier.
        #[serde(default)]
        repo: Option<String>,
    },
    /// How many entries wait or are tested in merge queues.
    Queue {
        #[serde(default)]
        repo: Option<String>,
    },
}
/// Where a number came from on one day or in one week.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TilePoint")]
pub struct Point {
    /// When the day or week began, in milliseconds since 1970.
    pub at: u64,
    pub number: u64,
    /// How many of them failed.
    pub bad: u64,
}
/// One of the things behind a number.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TileRow")]
pub struct Row {
    /// Such as `ticket:k3f9`.
    pub subject: String,
    pub name: String,
    pub number: u64,
    /// Out of how many.
    pub out_of: Option<u64>,
    /// How many of them failed, or need a look.
    pub bad: u64,
    /// How far it is, if it is a ticket.
    pub ticket: Option<Brief>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TileNumbers")]
pub struct Numbers {
    pub number: u64,
    pub out_of: Option<u64>,
    /// How many of them failed, or need a look.
    pub bad: u64,
    /// The oldest first. Days on which nothing happened are left out.
    pub points: Vec<Point>,
    /// The first of what is behind the number.
    pub rows: Vec<Row>,
    /// How many more there are.
    pub more: u64,
    /// Something may be left out, because the reader does not see everything there is.
    pub leaves_out: bool,
}
impl Numbers {
    /// Keeps the first rows, and says how many more there are.
    pub fn with_rows(self, mut rows: Vec<Row>) -> Self {
        let more = rows.len().saturating_sub(ROWS) as u64;
        rows.truncate(ROWS);
        Numbers { rows, more, ..self }
    }
}
/// The numbers of other areas: runs, cost, evidence and queues. Filled in by `crates/app`.
#[derive(Clone, Copy)]
pub struct Others(pub fn(&View, &Show) -> Result<Numbers, Fault>);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Tile {
    pub id: String,
    /// What it is called on the page. Named after what it shows, if empty.
    pub title: String,
    /// It takes the whole width.
    pub wide: bool,
    pub show: Show,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Dashboard {
    pub id: String,
    pub name: String,
    /// The place it is shared with, or the member it belongs to alone.
    pub place: Scope,
    /// Who made it. They can change it, and so can whoever manages the place.
    pub by: Author,
    pub tiles: Vec<Tile>,
    pub changed_at: u64,
    pub origin: Origin,
}
impl Record for Dashboard {
    const TABLE: &'static str = "dashboard";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("place", (&self.place.0, self.name.to_lowercase()))]
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
fn subject(id: &str) -> String {
    format!("dashboard:{id}")
}
crate::events! {
    DashboardSaved "dashboard.saved" "A page of numbers was made or changed." { dashboard: String }
    DashboardRemoved "dashboard.removed" "A page of numbers was removed." { dashboard: String }
}
fn load(v: &View, id: &str) -> Result<Dashboard, Fault> {
    v.get::<Dashboard>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such dashboard"))
}
fn may_change(v: &View, d: &Dashboard) -> Result<bool, Fault> {
    let level = v.level(&d.place)?;
    Ok(level >= Level::Manage || (level >= Level::Read && d.by.member == v.actor().member))
}

/// What a tile is about, as far as the reader may know it, and whether something of it was left out.
fn seen(v: &View, show: &Show) -> Result<(Option<Show>, bool), Fault> {
    let reads = |p: &Scope| Ok::<_, Fault>(v.level(p)? >= Level::Read);
    let is_there = match show {
        Show::Tickets { view: Some(id), .. } => v.get::<SavedView>(id)?.is_some(),
        Show::Tickets { view: None, look } => {
            if let Some(p) = &look.filter.project
                && v.get::<projects::Project>(p)?.is_none()
            {
                return Ok((None, true));
            }
            if let Some(p) = &look.filter.parent
                && v.get::<Ticket>(p)?.is_none()
            {
                return Ok((None, true));
            }
            let mut teams = Vec::new();
            for t in &look.teams {
                if reads(&Scope::team(t))? {
                    teams.push(t.clone());
                }
            }
            let fewer = teams.len() < look.teams.len();
            if fewer && teams.is_empty() {
                return Ok((None, true));
            }
            return Ok((Some(Show::Tickets { view: None, look: Box::new(Look { teams, ..(**look).clone() }) }), fewer));
        }
        Show::Finished { team, .. } => reads(&Scope::team(team))?,
        Show::Project { project } => v.get::<projects::Project>(project)?.is_some(),
        Show::Runs { place: Some(p), .. } | Show::Cost { place: Some(p), .. } => reads(p)?,
        Show::Evidence { repo: Some(r) } | Show::Queue { repo: Some(r) } => reads(&Scope::repo(r))?,
        Show::Runs { .. } | Show::Cost { .. } | Show::Evidence { .. } | Show::Queue { .. } => true,
    };
    Ok((is_there.then(|| show.clone()), !is_there))
}
/// Whether it is about everything there is, of which most people see only a part. Nobody is told
/// whether there is more, because that would say that a private place exists.
fn is_about_everything(v: &View, show: &Show) -> Result<bool, Fault> {
    Ok(match show {
        Show::Tickets { view: Some(id), .. } => v.get::<SavedView>(id)?.is_none_or(|s| s.look.teams.is_empty()),
        Show::Tickets { view: None, look } => look.teams.is_empty(),
        Show::Runs { place, .. } | Show::Cost { place, .. } => place.is_none(),
        Show::Evidence { repo } | Show::Queue { repo } => repo.is_none(),
        // A project says how many of its tickets are elsewhere.
        Show::Finished { .. } | Show::Project { .. } => false,
    })
}
fn numbers(v: &View, show: &Show) -> Result<Numbers, Fault> {
    Ok(match show {
        Show::Tickets { view, look } => {
            let look = match view {
                Some(id) => views::load(v, id)?.look,
                None => (**look).clone(),
            };
            let (mut all, cut) = views::find(v, &look)?;
            views::sort(&mut all, look.sort, look.reverse);
            let row = |t: &Ticket| Row {
                subject: t.subject(),
                name: t.title.clone(),
                ticket: Some(t.brief(v.now())),
                ..Row::default()
            };
            let n = all.len() as u64;
            let shown = Numbers { number: n, leaves_out: cut, ..Numbers::default() };
            let more = all.len().saturating_sub(ROWS) as u64;
            Numbers { rows: all.iter().take(ROWS).map(row).collect(), more, ..shown }
        }
        Show::Finished { team, weeks } => {
            let i = insights::ReportIn { team: team.clone(), weeks: Some(*weeks), project: None, cycle: None };
            let r = insights::Report::run(v, i)?;
            let points: Vec<Point> =
                r.weeks.iter().map(|w| Point { at: w.from, number: w.finished.value, bad: 0 }).collect();
            Numbers { number: points.iter().map(|p| p.number).sum(), points, ..Numbers::default() }
        }
        Show::Project { project } => {
            let p = projects::Get::run(v, projects::WhichProject { project: project.clone() })?;
            let row = |m: &projects::MilestoneStanding| Row {
                subject: format!("project:{project}"),
                name: m.milestone.name.clone(),
                number: m.progress.percent.into(),
                out_of: Some(100),
                ..Row::default()
            };
            let hidden = p.progress.hidden > 0;
            let number = p.progress.percent.into();
            let shown = Numbers { number, out_of: Some(100), leaves_out: hidden, ..Numbers::default() };
            shown.with_rows(p.milestones.iter().map(row).collect())
        }
        other => {
            let of = *v.service::<Others>()?;
            (of.0)(v, other)?
        }
    })
}

/// A tile with what it says to this reader.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TileSeen {
    pub id: String,
    pub title: String,
    pub wide: bool,
    /// Absent if it is about something that you cannot see.
    pub show: Option<Show>,
    /// What it is about, by name, where that is one thing.
    pub about: Option<String>,
    pub numbers: Option<Numbers>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DashboardSeen {
    pub id: String,
    pub name: String,
    pub place: Scope,
    pub by: Author,
    pub changed_at: u64,
    pub tiles: Vec<TileSeen>,
    pub can_change: bool,
    /// To be sent with a change, so that nothing newer is overwritten.
    pub version: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichDashboard {
    pub dashboard: String,
}
fn name_of(v: &View, show: &Show) -> Result<Option<String>, Fault> {
    let place = |p: &Scope| Ok::<_, Fault>(v.get::<access::Place>(&p.0)?.map(|p| p.name));
    match show {
        Show::Tickets { view: Some(id), .. } => Ok(v.get::<SavedView>(id)?.map(|s| s.name)),
        Show::Tickets { view: None, look } => match &look.teams[..] {
            [team] => place(&Scope::team(team)),
            _ => Ok(None),
        },
        Show::Finished { team, .. } => place(&Scope::team(team)),
        Show::Project { project } => Ok(v.get::<projects::Project>(project)?.map(|p| p.name)),
        Show::Runs { place: Some(p), .. } | Show::Cost { place: Some(p), .. } => place(p),
        Show::Evidence { repo: Some(r) } | Show::Queue { repo: Some(r) } => place(&Scope::repo(r)),
        _ => Ok(None),
    }
}
operation!(Get: WhichDashboard => DashboardSeen, "dashboards.get", "Dashboard", "A page of numbers and lists, worked out for you from what you may read. Each says whether it may leave something out.");
impl Query for Get {
    fn run(v: &View, i: WhichDashboard) -> Result<DashboardSeen, Fault> {
        let d = load(v, &i.dashboard)?;
        let all = v.level(&Scope::org())? >= Level::Manage;
        let mut tiles = Vec::new();
        for t in &d.tiles {
            let (show, mut leaves_out) = seen(v, &t.show)?;
            let mut shown = None;
            if let Some(show) = &show {
                leaves_out |= !all && is_about_everything(v, show)?;
                shown = match numbers(v, show) {
                    Ok(n) => Some(Numbers { leaves_out: n.leaves_out || leaves_out, ..n }),
                    // Such as a view of a team that they cannot see.
                    Err(Fault::Refused(_)) => None,
                    Err(other) => return Err(other),
                };
            }
            tiles.push(TileSeen {
                id: t.id.clone(),
                title: t.title.clone(),
                wide: t.wide,
                about: show.as_ref().map(|s| name_of(v, s)).transpose()?.flatten(),
                show,
                numbers: shown,
            });
        }
        let can_change = may_change(v, &d)?;
        let version = v.version(&subject(&d.id))?;
        let Dashboard { id, name, place, by, changed_at, .. } = d;
        Ok(DashboardSeen { id, name, place, by, changed_at, tiles, can_change, version })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DashboardShort {
    pub id: String,
    pub name: String,
    pub place: Scope,
    pub by: Author,
    pub tiles: u32,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DashboardsIn")]
pub struct ListIn {
    #[serde(default)]
    pub after: Option<String>,
}
operation!(List: ListIn => Page<DashboardShort>, "dashboards.list", "Dashboards", "Pages of numbers and lists: your own, and those shared with a place that you can see.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<DashboardShort>, Fault> {
        let page = v.by::<Dashboard>("place", &(), i.after.as_deref(), 200)?;
        let short = |d: Dashboard| DashboardShort {
            tiles: u32::try_from(d.tiles.len()).unwrap_or(u32::MAX),
            id: d.id,
            name: d.name,
            place: d.place,
            by: d.by,
        };
        Ok(Page { items: page.items.into_iter().map(short).collect(), next: page.next })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TileIn {
    /// The one that this changes. Leave it out for a new one.
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub wide: bool,
    /// What it shows. Send back what you were shown to keep it, also where that was nothing.
    #[serde(default)]
    pub show: Option<Show>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DashboardSaveIn")]
pub struct SaveIn {
    /// Changes this one. Leave it out for a new one.
    #[serde(default)]
    pub dashboard: Option<String>,
    pub name: String,
    /// A place to share it with, such as `team:payments` or `org`. Only you see it otherwise.
    #[serde(default)]
    pub share_with: Option<Scope>,
    /// All of its tiles, in order.
    pub tiles: Vec<TileIn>,
}
operation!(Save: SaveIn => DashboardSeen, "dashboards.save", "Save dashboard", "Puts chosen numbers and lists on one page, for yourself or for everyone who can see a place. Each reader sees only what they may read. Only whoever made it, or someone who manages the place, can change it.");
impl Command for Save {
    fn run(tx: &mut Tx, i: SaveIn) -> Result<DashboardSeen, Fault> {
        let name = i.name.trim().to_owned();
        if name.is_empty() || name.chars().count() > 100 || i.tiles.len() > MOST_TILES {
            return Err(Fault::invalid("A dashboard has a name of up to 100 characters, and up to 30 tiles."));
        }
        let me = tx.actor().member.clone();
        let place = i.share_with.unwrap_or_else(|| Scope::member(&me));
        // Whoever can read a place can share a page there, since it shows nobody more than they may read.
        tx.require(&place, Level::Read)?;
        let old = i.dashboard.as_deref().map(|id| load(tx, id)).transpose()?;
        if let Some(o) = &old
            && !may_change(tx, o)?
        {
            return Err(Fault::refuse(
                kernel::op::RefusalCode::Forbidden,
                "Only whoever made this dashboard, or someone who manages the place it is shared with, can change it. Save one of your own instead.",
            ));
        }
        let mut tiles = Vec::new();
        for t in i.tiles {
            let was = old.iter().flat_map(|o| &o.tiles).find(|o| Some(&o.id) == t.id.as_ref());
            let show = match (was, t.show) {
                // What they were not shown stays as it is.
                (Some(w), show) if seen(tx, &w.show)?.0 == show => w.show.clone(),
                (_, Some(show)) => check(tx, show)?,
                (_, None) => return Err(Fault::invalid("Say what each new tile shows.")),
            };
            if t.title.chars().count() > 100 {
                return Err(Fault::invalid("The title of a tile has up to 100 characters."));
            }
            let id = was.map_or_else(|| tx.new_id()[..8].to_owned(), |w| w.id.clone());
            tiles.push(Tile { id, title: t.title.trim().into(), wide: t.wide, show });
        }
        let texts: Vec<&str> = [name.as_str()].into_iter().chain(tiles.iter().map(|t| t.title.as_str())).collect();
        let d = Dashboard {
            id: old.as_ref().map_or_else(|| tx.new_id()[..8].to_owned(), |o| o.id.clone()),
            origin: tx.origin(&place, &texts, old.as_ref().map(|o| &o.origin))?,
            name,
            place,
            by: old.as_ref().map_or_else(|| tx.actor().author(), |o| o.by.clone()),
            tiles,
            changed_at: tx.now(),
        };
        tx.as_system("whoever can read a place can share a page there", |tx| {
            if let Some(o) = old.filter(|o| o.place != d.place) {
                tx.remove(&o)?;
            }
            tx.put(&d)
        })?;
        tx.emit(&d.place, &subject(&d.id), &DashboardSaved { dashboard: d.id.clone() })?;
        Get::run(tx, WhichDashboard { dashboard: d.id })
    }
}
/// Refuses a tile about something that is not there, or that they cannot see.
fn check(v: &View, show: Show) -> Result<Show, Fault> {
    if seen(v, &show)?.1 {
        return Err(Fault::not_found("such place, view, project or ticket for one of the tiles"));
    }
    let fits = match &show {
        Show::Finished { weeks, .. } => (1..=52).contains(weeks),
        Show::Runs { days, .. } | Show::Cost { days, .. } => (1..=366).contains(days),
        _ => true,
    };
    if !fits {
        return Err(Fault::invalid("A tile goes back 1 to 52 weeks, or 1 to 366 days."));
    }
    Ok(show)
}
pub struct Remove;
impl Operation for Remove {
    const NAME: &'static str = "dashboards.remove";
    const TITLE: &'static str = "Remove dashboard";
    const ABOUT: &'static str = "Removes a page of numbers for everyone who sees it. What it shows stays as it is.";
    const DESTRUCTIVE: bool = true;
    type In = WhichDashboard;
    type Out = Changed;
}
impl Command for Remove {
    fn run(tx: &mut Tx, i: WhichDashboard) -> Result<Changed, Fault> {
        let d = load(tx, &i.dashboard)?;
        if !may_change(tx, &d)? {
            return Err(Fault::refuse(
                kernel::op::RefusalCode::Forbidden,
                "Only whoever made this dashboard, or someone who manages the place it is shared with, can remove it.",
            ));
        }
        tx.as_system("whoever made it can remove it", |tx| tx.remove(&d))?;
        tx.emit(&d.place, &subject(&d.id), &DashboardRemoved { dashboard: d.id.clone() })?;
        Ok(Changed {})
    }
}
