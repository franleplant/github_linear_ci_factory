//! Ways to look at tickets: grouped and sorted, as a graph of what waits on what, and saved to
//! come back to (PLAN-2, TKT-8).

use crate::dates::DAY;
use crate::flow::Flow;
use crate::links;
use crate::model::*;
use crate::operation;
use crate::ops::{Changed, Filter};
use kernel::access::Place;
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use rules::plan;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    #[default]
    List,
    Board,
    Timeline,
    Graph,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GroupBy {
    Status,
    Assignee,
    Priority,
    Type,
    Label,
    Project,
    Milestone,
    Cycle,
    Parent,
    Team,
    /// One of the team's own fields, by its identifier.
    Field(String),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SortBy {
    #[default]
    Priority,
    Created,
    Updated,
    Due,
    Title,
    Estimate,
    /// How many customers want it, the most first.
    Wanted,
}

/// What to look at and how. A saved view is one of these with a name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Look {
    /// Teams to look in. Every team you can read, if left out.
    pub teams: Vec<String>,
    /// `assignee` can be `me`, and `cycle` can be `current` when looking in one team.
    pub filter: Filter,
    /// Also tickets closed in this many past days.
    pub closed_days: u32,
    pub layout: Layout,
    pub group: Option<GroupBy>,
    pub sort: SortBy,
    /// The other way round.
    pub reverse: bool,
    /// What to show of each ticket: `labels`, `assignee`, `estimate`, `due`, `criteria`, `project`,
    /// `cycle`, or one of the team's own fields. The usual ones, if left out.
    pub fields: Vec<String>,
}

/// Every ticket that fits, or as many as can be looked at in one request.
pub(crate) fn find(v: &View, look: &Look) -> Result<(Vec<Ticket>, bool), Fault> {
    const LOOK: usize = 10_000;
    let mut teams = look.teams.clone();
    if teams.is_empty() {
        let places = v.list::<Place>(&(), None, 1000)?.items;
        teams = places.iter().filter_map(|p| p.scope.0.strip_prefix("team:").map(str::to_owned)).collect();
    }
    let mut f = look.filter.clone();
    if f.assignee.as_deref() == Some("me") {
        f.assignee = Some(v.actor().member.clone());
    }
    let (mut out, mut looked) = (Vec::new(), 0);
    for team in &teams {
        v.require(&Scope::team(team), Level::Read)?;
        let flow = Flow::of(v, team)?;
        if look.filter.cycle.as_deref() == Some("current") {
            f.cycle = crate::cycles::current(v, &flow)?;
            if f.cycle.is_none() {
                continue;
            }
        }
        let since = v.now().saturating_sub(u64::from(look.closed_days) * DAY);
        // Once all tickets are in it, the index by category spares reading everything else that is open.
        let mut parts: Vec<(bool, Option<Category>)> = Vec::new();
        if !f.categories.is_empty() && v.is_put_again(BY_CATEGORY)? {
            for &c in f.categories.iter().filter(|c| !c.is_closed()) {
                if !parts.contains(&(false, Some(c))) {
                    parts.push((false, Some(c)));
                }
            }
        } else {
            parts.push((false, None));
        }
        if look.closed_days > 0 {
            parts.push((true, None));
        }
        for (closed, category) in parts {
            let mut after = None;
            loop {
                let page = match category {
                    Some(c) => v.by::<Ticket>(BY_CATEGORY, &(team, c.name()), after.as_deref(), 500)?,
                    None => v.by::<Ticket>("listed", &(team, closed), after.as_deref(), 500)?,
                };
                looked += page.items.len();
                // Closed ones come latest first, so the first that is too old is the end.
                let old = page.items.last().is_some_and(|t| closed && t.closed_at.unwrap_or(0) < since);
                for t in page.items {
                    let mut t = t.at(v.now());
                    flow.fit(&mut t);
                    if (!closed || t.closed_at.unwrap_or(0) >= since) && f.matches(&t, v.now()) {
                        out.push(t);
                    }
                }
                after = page.next;
                if after.is_none() || old {
                    break;
                }
                if looked >= LOOK {
                    return Ok((out, true));
                }
            }
        }
    }
    Ok((out, false))
}
pub(crate) fn sort(all: &mut [Ticket], by: SortBy, reverse: bool) {
    match by {
        SortBy::Priority => all.sort_by_key(|t| (t.priority, t.created_seq)),
        SortBy::Created => all.sort_by_key(|t| Reverse(t.created_seq)),
        SortBy::Updated => all.sort_by_key(|t| Reverse((t.updated_at, t.created_seq))),
        // Those without come last.
        SortBy::Due => all.sort_by_key(|t| (t.due.is_none(), t.due.clone(), t.priority, t.created_seq)),
        SortBy::Title => all.sort_by_key(|t| (t.title.to_lowercase(), t.created_seq)),
        SortBy::Wanted => all.sort_by_key(|t| (Reverse(t.wanted), t.priority, t.created_seq)),
        SortBy::Estimate => all.sort_by_key(|t| (Reverse(t.estimate), t.created_seq)),
    }
    if reverse {
        all.reverse();
    }
}
/// The groups a ticket is in. Only labels can put it in more than one.
fn groups(t: &Ticket, by: &GroupBy) -> Vec<Option<String>> {
    match by {
        GroupBy::Status => vec![Some(t.status.clone())],
        GroupBy::Assignee => vec![t.assignee.clone()],
        GroupBy::Priority => vec![Some(t.priority.to_string())],
        GroupBy::Type => vec![Some(t.kind.clone())],
        GroupBy::Label if t.labels.is_empty() => vec![None],
        GroupBy::Label => t.labels.iter().cloned().map(Some).collect(),
        GroupBy::Project => vec![t.project.clone()],
        GroupBy::Milestone => vec![t.milestone.clone()],
        GroupBy::Cycle => vec![t.cycle.clone()],
        GroupBy::Parent => vec![t.parent.clone()],
        GroupBy::Team => vec![Some(t.team.clone())],
        GroupBy::Field(id) => vec![t.fields.get(id).map(|v| match v {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        })],
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TicketGroup {
    /// What its tickets have in common, such as a status or a member's identifier. Absent for
    /// those that have none.
    pub key: Option<String>,
    /// How many there are, also those left out below.
    pub count: usize,
    /// The sum of their estimates.
    pub estimate: u64,
    pub tickets: Vec<Brief>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SeenTickets {
    /// In the order to show them. One group without a key if nothing was asked to group by.
    pub groups: Vec<TicketGroup>,
    /// There was too much to look at everything. Narrow it down.
    pub cut: bool,
}
operation!(Show: ShowIn => SeenTickets, "views.show", "Look at tickets", "Tickets of one or more teams, filtered, grouped and sorted as you say. Give the identifier of a saved view, or say what you want to see.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ShowIn {
    /// A saved view. What `look` says is then not used.
    #[serde(default)]
    pub view: Option<String>,
    #[serde(default)]
    pub look: Look,
    /// At most this many tickets in each group. 100 if left out, 500 at most.
    #[serde(default)]
    pub limit: Option<usize>,
}
fn wanted(v: &View, view: Option<&String>, look: Look) -> Result<Look, Fault> {
    Ok(match view {
        Some(id) => load(v, id)?.look,
        None => look,
    })
}
impl Query for Show {
    fn run(v: &View, i: ShowIn) -> Result<SeenTickets, Fault> {
        let look = wanted(v, i.view.as_ref(), i.look)?;
        let limit = i.limit.unwrap_or(100).clamp(1, 500);
        let (mut all, cut) = find(v, &look)?;
        sort(&mut all, look.sort, look.reverse);
        let mut out: Vec<TicketGroup> = Vec::new();
        // Every status of the team has a place on a board, also an empty one.
        if look.group == Some(GroupBy::Status)
            && let [team] = &look.teams[..]
        {
            let open = |c: Category| !c.is_closed() || (look.closed_days > 0 && c == Category::Done);
            let statuses = Flow::of(v, team)?.statuses;
            let shown = statuses.into_iter().filter(|s| open(s.category) && s.category != Category::Triage);
            out.extend(shown.map(|s| TicketGroup { key: Some(s.id), count: 0, estimate: 0, tickets: vec![] }));
        }
        let mut at: BTreeMap<Option<String>, usize> = out.iter().enumerate().map(|(n, g)| (g.key.clone(), n)).collect();
        for t in all {
            let keys = look.group.as_ref().map_or_else(|| vec![None], |by| groups(&t, by));
            for key in keys {
                let n = *at.entry(key.clone()).or_insert_with(|| {
                    out.push(TicketGroup { key, count: 0, estimate: 0, tickets: vec![] });
                    out.len() - 1
                });
                let g = &mut out[n];
                g.count += 1;
                g.estimate += u64::from(t.estimate.unwrap_or(0));
                if g.tickets.len() < limit {
                    g.tickets.push(t.brief(v.now()));
                }
            }
        }
        // Statuses keep the team's order. The others go by name, and those without come last.
        if look.group.as_ref().is_some_and(|g| *g != GroupBy::Status) {
            out.sort_by(|a, b| (a.key.is_none(), &a.key).cmp(&(b.key.is_none(), &b.key)));
        }
        Ok(SeenTickets { groups: out, cut })
    }
}

/// An unfinished ticket and what it waits on among the others shown.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TicketNode {
    pub ticket: Brief,
    /// Tickets in this graph that have to finish first.
    pub waits_on: Vec<String>,
    /// How many of what it waits on are not in this graph.
    pub elsewhere: usize,
    /// Finishing only this one makes these ready, unless someone put them off.
    pub unblocks: Vec<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TicketGraph {
    pub nodes: Vec<TicketNode>,
    /// The longest chain of work that is left, the one to start with first. Estimates count, and a
    /// ticket without one counts as 1.
    pub chain: Vec<String>,
    /// How much work the chain is.
    pub length: u64,
    pub cut: bool,
}
operation!(ShowGraph: ShowIn => TicketGraph, "views.graph", "Graph of tickets", "What waits on what among the open tickets that fit, the longest chain of work that is left, and what finishing each ticket makes ready.");
impl Query for ShowGraph {
    fn run(v: &View, i: ShowIn) -> Result<TicketGraph, Fault> {
        let mut look = wanted(v, i.view.as_ref(), i.look)?;
        look.closed_days = 0;
        let (mut all, mut cut) = find(v, &look)?;
        sort(&mut all, SortBy::Priority, false);
        let limit = i.limit.unwrap_or(200).clamp(1, 500);
        cut |= all.len() > limit;
        all.truncate(limit);
        graph(v, all, cut)
    }
}
pub(crate) fn graph(v: &View, all: Vec<Ticket>, cut: bool) -> Result<TicketGraph, Fault> {
    let at: BTreeMap<String, usize> = all.iter().enumerate().map(|(n, t)| (t.id.clone(), n)).collect();
    let (mut inside, mut elsewhere) = (Vec::new(), Vec::new());
    for t in &all {
        let on = links::unfinished(v, &t.id)?;
        inside.push(on.iter().filter_map(|id| at.get(id).copied()).collect::<Vec<usize>>());
        elsewhere.push(on.iter().filter(|id| !at.contains_key(*id)).count());
    }
    let weight: Vec<u64> = all.iter().map(|t| u64::from(t.estimate.unwrap_or(1)).max(1)).collect();
    let chain = plan::longest_chain(&inside, &weight);
    let length = chain.iter().map(|i| weight[*i]).sum();
    let name = |i: &usize| all[*i].id.clone();
    let mut nodes = Vec::new();
    for (i, t) in all.iter().enumerate() {
        let next = plan::unblocked_by(&inside, i).into_iter().filter(|n| elsewhere[*n] == 0);
        nodes.push(TicketNode {
            ticket: t.brief(v.now()),
            waits_on: inside[i].iter().map(name).collect(),
            elsewhere: elsewhere[i],
            unblocks: next.map(|n| name(&n)).collect(),
        });
    }
    Ok(TicketGraph { chain: chain.iter().map(name).collect(), nodes, length, cut })
}

/// A way of looking at tickets that someone keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SavedView {
    pub id: String,
    pub name: String,
    /// The team it is shared with, or the member it belongs to alone.
    pub place: Scope,
    pub owner: String,
    pub look: Look,
    pub changed_at: u64,
}
impl Record for SavedView {
    const TABLE: &'static str = "ticket_view";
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
}
/// Someone keeps a view within reach.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Pin {
    pub member: String,
    pub view: String,
}
impl Record for Pin {
    const TABLE: &'static str = "ticket_view_pin";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.member.clone(), self.view.clone())
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
}
crate::events! {
    ViewSaved "view.saved" "A view of tickets was saved or changed." { view: String }
    ViewRemoved "view.removed" "A view of tickets was removed." { view: String }
    ViewPinned "view.pinned" "Someone pinned or unpinned a view." { view: String, pinned: bool }
}
pub(crate) fn load(v: &View, id: &str) -> Result<SavedView, Fault> {
    v.get::<SavedView>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such view"))
}
fn subject(id: &str) -> String {
    format!("view:{id}")
}

operation!(Save: SaveIn => SavedView, "views.save", "Save view", "Keeps a way of looking at tickets, for yourself or for a team.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SaveIn {
    /// Changes this one. Leave it out for a new view.
    #[serde(default)]
    pub view: Option<String>,
    pub name: String,
    /// Share it with this team. Otherwise only you see it.
    #[serde(default)]
    pub share_with: Option<String>,
    pub look: Look,
}
impl Command for Save {
    fn run(tx: &mut Tx, i: SaveIn) -> Result<SavedView, Fault> {
        if i.name.trim().is_empty() || i.name.chars().count() > 100 {
            return Err(Fault::invalid("A view has a name of up to 100 characters."));
        }
        let me = tx.actor().member.clone();
        let old = match &i.view {
            Some(id) => Some(load(tx, id)?),
            None => None,
        };
        let place = i.share_with.as_ref().map_or_else(|| Scope::member(&me), |t| Scope::team(t));
        tx.require(&place, Level::Write)?;
        if let Some(o) = old.as_ref().filter(|o| o.place != place) {
            tx.require(&o.place, Level::Write)?;
            tx.remove(o)?;
        }
        let s = SavedView {
            id: old.as_ref().map_or_else(|| tx.new_id()[..8].to_owned(), |o| o.id.clone()),
            name: i.name.trim().into(),
            place,
            owner: old.map_or(me, |o| o.owner),
            look: i.look,
            changed_at: tx.now(),
        };
        tx.put(&s)?;
        tx.emit(&s.place, &subject(&s.id), &ViewSaved { view: s.id.clone() })?;
        Ok(s)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichView {
    pub view: String,
}
operation!(Get: WhichView => SavedView, "views.get", "View", "A saved view: what it shows and how.");
impl Query for Get {
    fn run(v: &View, i: WhichView) -> Result<SavedView, Fault> {
        load(v, &i.view)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListedView {
    #[serde(flatten)]
    pub view: SavedView,
    pub pinned: bool,
}
operation!(List: ListIn => Vec<ListedView>, "views.list", "Views", "The saved views you can use: your own and those shared with your teams. Pinned ones come first.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    /// Only those shared with this team, and your own.
    #[serde(default)]
    pub team: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Vec<ListedView>, Fault> {
        let me = &v.actor().member;
        let pins: BTreeSet<String> = v.list::<Pin>(&(me,), None, 500)?.items.into_iter().map(|p| p.view).collect();
        let wanted =
            |s: &SavedView| s.place == Scope::member(me) || i.team.as_ref().is_none_or(|t| s.place == Scope::team(t));
        let mut all: Vec<ListedView> = Vec::new();
        let Page { items, .. } = v.by::<SavedView>("place", &(), None, 1000)?;
        for view in items.into_iter().filter(wanted) {
            all.push(ListedView { pinned: pins.contains(&view.id), view });
        }
        all.sort_by_key(|l| (!l.pinned, l.view.name.to_lowercase()));
        Ok(all)
    }
}
operation!(PinView: PinIn => Changed, "views.pin", "Pin view", "Keeps a view within reach for you, or stops doing so.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PinIn {
    pub view: String,
    pub pinned: bool,
}
impl Command for PinView {
    fn run(tx: &mut Tx, i: PinIn) -> Result<Changed, Fault> {
        load(tx, &i.view)?;
        let p = Pin { member: tx.actor().member.clone(), view: i.view.clone() };
        if i.pinned {
            tx.put(&p)?;
        } else {
            tx.remove(&p)?;
        }
        let e = ViewPinned { view: i.view.clone(), pinned: i.pinned };
        tx.emit(&p.scope(), &subject(&i.view), &e)?;
        Ok(Changed {})
    }
}
pub struct Remove;
impl Operation for Remove {
    const NAME: &'static str = "views.remove";
    const TITLE: &'static str = "Remove view";
    const ABOUT: &'static str = "Removes a saved view for everyone who uses it. The tickets stay as they are.";
    const DESTRUCTIVE: bool = true;
    type In = WhichView;
    type Out = Changed;
}
impl Command for Remove {
    fn run(tx: &mut Tx, i: WhichView) -> Result<Changed, Fault> {
        let s = load(tx, &i.view)?;
        tx.remove(&s)?;
        tx.emit(&s.place, &subject(&s.id), &ViewRemoved { view: s.id.clone() })?;
        Ok(Changed {})
    }
}
