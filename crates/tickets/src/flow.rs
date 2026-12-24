//! How a team works: its statuses, types, fields, and what happens by itself (PLAN-1, PLAN-10).

use crate::model::{Category, Proof, Ticket};
use crate::{dates, operation};
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StatusDef {
    /// Lower case, such as `ready_for_design`. Permanent, unlike the name.
    pub id: String,
    pub name: String,
    pub category: Category,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TypeDef {
    pub id: String,
    pub name: String,
    /// What the description of a new one starts with, such as headings to fill in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Acceptance criteria of a new one, if none are given.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub criteria: Vec<String>,
    /// What has to be filled in: `description`, `criteria`, `labels`, `estimate`, `due`, or
    /// one of the team's own fields, such as `fields.severity`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required: Vec<String>,
}
impl TypeDef {
    pub fn new(id: String, name: String) -> Self {
        TypeDef { id, name, description: String::new(), criteria: vec![], required: vec![] }
    }
}
/// What a type can require, and what it is called.
const CAN_REQUIRE: [(&str, &str); 5] = [
    ("description", "a description"),
    ("criteria", "acceptance criteria"),
    ("labels", "a label"),
    ("estimate", "an estimate"),
    ("due", "a due date"),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FieldType {
    Text,
    Number,
    /// `YYYY-MM-DD`.
    Date,
    Flag,
    /// One of `options`.
    Choice,
    /// A member's identifier.
    Member,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FieldDef {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: FieldType,
    #[serde(default)]
    pub options: Vec<String>,
}
/// How soon some tickets must be answered or resolved (PLAN-12).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Target {
    pub name: String,
    /// Applies to tickets at least this urgent. 0 is urgent, 4 is lowest.
    #[serde(default = "lowest")]
    pub priority: u8,
    /// Only tickets of this type.
    #[serde(default)]
    pub kind: Option<String>,
    /// Only tickets with this label.
    #[serde(default)]
    pub label: Option<String>,
    /// Someone of the team has to respond within this many hours: take it, plan it, change it, or
    /// write to whoever sent it.
    #[serde(default)]
    pub answer_hours: Option<u32>,
    /// It has to be closed within this many hours.
    #[serde(default)]
    pub resolve_hours: Option<u32>,
}
fn lowest() -> u8 {
    4
}
/// Repeating cycles (PLAN-5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CyclePlan {
    /// The first day of a cycle. Those after follow without a gap.
    pub first_day: String,
    /// 1 to 8.
    pub weeks: u32,
    /// How much fits, in estimates, or in tickets where they have none.
    #[serde(default)]
    pub capacity: Option<u32>,
}
/// Whether people outside the organization can file tickets (PLAN-15).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Intake {
    /// Shown above the form.
    pub introduction: String,
    /// The public form is open.
    pub form: bool,
    /// Email to this address becomes a ticket. Absent to accept none.
    #[serde(default)]
    pub email: Option<String>,
}

/// A team's way of working. Teams that never changed anything have the default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Flow {
    pub team: String,
    /// In the order they are shown. Each category has at least one, and Plumbline uses the first.
    pub statuses: Vec<StatusDef>,
    pub types: Vec<TypeDef>,
    pub fields: Vec<FieldDef>,
    /// How long an agent's hold lasts without a sign of life.
    pub agent_minutes: u64,
    /// The same for people. Absent, as it is at first, if theirs do not run out (TKT-12).
    pub person_minutes: Option<u64>,
    /// What new tickets ask of their acceptance criteria.
    pub proof: Proof,
    /// Opening a pull request that closes a ticket puts it in review.
    pub review_on_open: bool,
    /// A ticket completes by itself once its pull requests merged and nothing is missing.
    pub complete_on_merge: bool,
    /// Reverting a change reopens the tickets it closed.
    pub reopen_on_revert: bool,
    /// Flag a ticket whose pull request waited on others for longer than this.
    pub review_hours: Option<u32>,
    /// Summarize tickets closed this many days ago (TKT-17). Absent to keep them as they are.
    pub compact_days: Option<u32>,
    pub targets: Vec<Target>,
    pub cycles: Option<CyclePlan>,
    pub intake: Option<Intake>,
}
impl Default for Flow {
    fn default() -> Self {
        use Category::*;
        let named = |id: &str, name: &str| (id.to_owned(), name.to_owned());
        let statuses = [
            ("triage", "Triage", Triage),
            ("backlog", "Backlog", Backlog),
            ("not_started", "Not started", NotStarted),
            ("in_progress", "In progress", InProgress),
            ("in_review", "In review", InReview),
            ("done", "Done", Done),
            ("cancelled", "Cancelled", Cancelled),
            ("duplicate", "Duplicate", Duplicate),
        ];
        let types = [("task", "Task"), ("bug", "Bug"), ("feature", "Feature"), ("epic", "Epic"), ("chore", "Chore")];
        Flow {
            team: String::new(),
            statuses: statuses
                .map(|(i, n, category)| {
                    let (id, name) = named(i, n);
                    StatusDef { id, name, category }
                })
                .into(),
            types: types
                .map(|(i, n)| {
                    let (id, name) = named(i, n);
                    TypeDef::new(id, name)
                })
                .into(),
            fields: Vec::new(),
            agent_minutes: 30,
            person_minutes: None,
            proof: Proof::None,
            review_on_open: true,
            complete_on_merge: true,
            reopen_on_revert: true,
            review_hours: Some(48),
            compact_days: Some(90),
            targets: Vec::new(),
            cycles: None,
            intake: None,
        }
    }
}
impl Record for Flow {
    const TABLE: &'static str = "ticket_flow";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.team.clone()
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
}

impl Flow {
    pub fn of(v: &View, team: &str) -> Result<Flow, Fault> {
        Ok(v.get::<Flow>(&team.to_owned())?.unwrap_or_else(|| Flow { team: team.into(), ..Flow::default() }))
    }
    /// The status Plumbline gives a ticket that enters this category.
    pub fn first(&self, c: Category) -> String {
        self.statuses.iter().find(|s| s.category == c).map(|s| s.id.clone()).unwrap_or_default()
    }
    pub fn status(&self, id: &str) -> Result<&StatusDef, Fault> {
        self.statuses.iter().find(|s| s.id == id).ok_or_else(|| {
            let known: Vec<&str> = self.statuses.iter().map(|s| s.id.as_str()).collect();
            Fault::invalid(format!("This team has no status \"{id}\". It has {}.", known.join(", ")))
        })
    }
    pub fn check_type(&self, id: &str) -> Result<(), Fault> {
        if self.types.iter().any(|t| t.id == id) {
            return Ok(());
        }
        let known: Vec<&str> = self.types.iter().map(|t| t.id.as_str()).collect();
        Err(Fault::invalid(format!("This team has no type \"{id}\". It has {}.", known.join(", "))))
    }
    /// What tickets of its type require and this one does not have. A description that still says
    /// only what the template says is not filled in.
    pub fn lacks(&self, t: &Ticket) -> Vec<String> {
        // One that an agent keeps for its own steps is nobody else's to read (TKT-19).
        if t.temporary_until.is_some() {
            return vec![];
        }
        let Some(of) = self.types.iter().find(|x| x.id == t.kind) else { return vec![] };
        let is_there = |name: &String| match name.as_str() {
            "description" => !t.description.trim().is_empty() && t.description.trim() != of.description.trim(),
            "criteria" => !t.criteria.is_empty(),
            "labels" => !t.labels.is_empty(),
            "estimate" => t.estimate.is_some(),
            "due" => t.due.is_some(),
            own => own.strip_prefix("fields.").is_none_or(|f| t.fields.contains_key(f)),
        };
        of.required.iter().filter(|r| !is_there(r)).cloned().collect()
    }
    /// Refuses a ticket that lacks any of this, and says what to fill in.
    pub fn refuse_without(&self, t: &Ticket, lacks: &[String]) -> Result<(), Fault> {
        if lacks.is_empty() {
            return Ok(());
        }
        let name = |id: &String| {
            let own = id.strip_prefix("fields.").and_then(|f| self.fields.iter().find(|x| x.id == f));
            let built_in = CAN_REQUIRE.iter().find(|(x, _)| x == id).map(|(_, name)| (*name).to_owned());
            own.map(|f| f.name.clone()).or(built_in).unwrap_or_else(|| id.clone())
        };
        let mut names: Vec<String> = lacks.iter().map(name).collect();
        let last = names.pop().unwrap_or_default();
        let names = if names.is_empty() { last } else { format!("{} and {last}", names.join(", ")) };
        let of = self.types.iter().find(|x| x.id == t.kind);
        let (kind, starts) = of.map(|k| (k.name.clone(), k.description.clone())).unwrap_or_default();
        let said = format!("In this team, a ticket of the type {kind} needs {names}. Fill that in first.");
        Err(Fault::invalid(said).with(serde_json::json!({ "missing": lacks, "description_starts_with": starts })))
    }
    pub fn check_field(&self, id: &str, v: &Value) -> Result<(), Fault> {
        let Some(f) = self.fields.iter().find(|f| f.id == id) else {
            return Err(Fault::invalid(format!(
                "This team has no field \"{id}\". Fields are set up in the team's settings."
            )));
        };
        let fits = match f.kind {
            FieldType::Text | FieldType::Member => v.is_string(),
            FieldType::Number => v.is_number(),
            FieldType::Flag => v.is_boolean(),
            FieldType::Date => return dates::parse(v.as_str().unwrap_or_default()).map(|_| ()),
            FieldType::Choice => v.as_str().is_some_and(|v| f.options.iter().any(|o| o == v)),
        };
        if fits {
            return Ok(());
        }
        let wants = match f.kind {
            FieldType::Choice => format!("one of {}", f.options.join(", ")),
            FieldType::Number => "a number".into(),
            FieldType::Flag => "true or false".into(),
            _ => "text".into(),
        };
        Err(Fault::invalid(format!("{} needs {wants}.", f.name)))
    }
    /// A ticket whose status the team has since removed shows as the first in its category.
    pub fn fit(&self, t: &mut Ticket) {
        if !self.statuses.iter().any(|s| s.id == t.status && s.category == t.category) {
            t.status = self.first(t.category);
        }
    }

    fn check(&self) -> Result<(), Fault> {
        let ids = |all: Vec<&str>, what: &str| {
            for (i, id) in all.iter().enumerate() {
                let good = !id.is_empty()
                    && id.len() <= 40
                    && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
                if !good {
                    return Err(Fault::invalid(format!(
                        "\"{id}\" cannot identify a {what}. Use lower case letters, digits, - and _."
                    )));
                }
                if all[..i].contains(id) {
                    return Err(Fault::invalid(format!("Two of the {what} entries are called \"{id}\".")));
                }
            }
            Ok(())
        };
        ids(self.statuses.iter().map(|s| s.id.as_str()).collect(), "status")?;
        ids(self.types.iter().map(|s| s.id.as_str()).collect(), "type")?;
        ids(self.fields.iter().map(|s| s.id.as_str()).collect(), "field")?;
        for c in rules::tickets::Category::ALL.map(Category::from) {
            if self.first(c).is_empty() {
                let name = serde_json::to_value(c)?;
                let name = name.as_str().unwrap_or_default().replace('_', " ");
                return Err(Fault::invalid(format!("Every category needs a status, and \"{name}\" would have none.")));
            }
        }
        if self.types.is_empty() {
            return Err(Fault::invalid("A team needs at least one type of ticket."));
        }
        for k in &self.types {
            if k.description.len() > 20_000 || k.criteria.len() > 100 {
                let said = "The template of a type has a description of up to 20,000 bytes and up to 100 criteria.";
                return Err(Fault::invalid(said));
            }
            for r in &k.required {
                let own = r.strip_prefix("fields.").is_some_and(|f| self.fields.iter().any(|x| x.id == f));
                if !own && !CAN_REQUIRE.iter().any(|(x, _)| x == r) {
                    let known: Vec<&str> = CAN_REQUIRE.iter().map(|(x, _)| *x).collect();
                    return Err(Fault::invalid(format!(
                        "{} requires \"{r}\", which tickets here do not have. A type can require {}, or a field of the team, such as fields.severity.",
                        k.name,
                        known.join(", ")
                    )));
                }
            }
        }
        for m in [Some(self.agent_minutes), self.person_minutes].into_iter().flatten() {
            check_minutes(m)?;
        }
        if let Some(c) = &self.cycles {
            dates::parse(&c.first_day)?;
            if !(1..=8).contains(&c.weeks) {
                return Err(Fault::invalid("A cycle lasts from 1 to 8 weeks."));
            }
        }
        Ok(())
    }
}
pub fn check_minutes(m: u64) -> Result<(), Fault> {
    if (1..=1440).contains(&m) { Ok(()) } else { Err(Fault::invalid("A hold lasts from 1 to 1440 minutes.")) }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichTeam {
    pub team: String,
}
/// How a team works, and the version to quote when changing it.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FlowNow {
    #[serde(flatten)]
    pub flow: Flow,
    pub version: u64,
}
operation!(GetFlow: WhichTeam => FlowNow, "teams.workflow", "Team workflow", "How a team works: its statuses, types and fields, how long holds last, and what happens by itself.");
impl Query for GetFlow {
    fn run(v: &View, i: WhichTeam) -> Result<FlowNow, Fault> {
        v.require(&Scope::team(&i.team), Level::Read)?;
        let flow = Flow::of(v, &i.team)?;
        Ok(FlowNow { version: v.version(&format!("team:{}", flow.team))?, flow })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetFlowIn {
    #[serde(flatten)]
    pub flow: Flow,
    /// The version that you read. If someone changed how the team works since, nothing is replaced.
    #[serde(default)]
    pub version: Option<u64>,
}
operation!(SetFlow: SetFlowIn => Flow, "teams.set_workflow", "Change team workflow", "Replaces how a team works. Read it first, change what you want, and send all of it back.");
impl Command for SetFlow {
    fn run(tx: &mut Tx, SetFlowIn { flow, version }: SetFlowIn) -> Result<Flow, Fault> {
        tx.require(&Scope::team(&flow.team), Level::Manage)?;
        let now = tx.version(&format!("team:{}", flow.team))?;
        if version.is_some_and(|read| read < now) {
            return Err(Fault::refuse(
                RefusalCode::Stale,
                "Someone changed how this team works since you read it. Read it again, and then make your change.",
            ));
        }
        flow.check()?;
        let Flow { cycles, targets, review_hours, .. } = Flow::of(tx, &flow.team)?;
        tx.put(&flow)?;
        if flow.cycles != cycles {
            crate::cycles::lay_out(tx, &flow)?;
        }
        if (&flow.targets, flow.review_hours) != (&targets, review_hours) {
            for t in tx.by::<Ticket>("listed", &(&flow.team, false), None, usize::MAX)?.items {
                crate::targets::set(tx, &t)?;
                for pull in tx.by::<crate::model::Pull>("closes", &(&t.id,), None, 1_000)?.items {
                    crate::targets::review(tx, &t, &pull)?;
                }
            }
        }
        crate::compact::due(tx, &flow.team, tx.now())?;
        tx.emit(&flow.scope(), &format!("team:{}", flow.team), &said::FlowChanged { team: flow.team.clone() })?;
        Ok(flow)
    }
}
pub mod said {
    crate::events! {
        FlowChanged "team.workflow_changed" "Someone changed how a team works." { team: String }
    }
}
