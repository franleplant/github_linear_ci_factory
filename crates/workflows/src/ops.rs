//! What people and agents do with workflows and runs.

use crate::definition::{self, Definition, Known, Problem};
use crate::engine::{self, Start, version};
use crate::explain;
use crate::expr;
use crate::in_code::{Repositories, Waits};
use crate::model::*;
use crate::{authors, components};
use crate::{person, triggers};
use kernel::access::names::LevelName;
use kernel::op::RefusalCode;
use kernel::tx::Page;
use kernel::*;
use rules::budget;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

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
pub(crate) use operation;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<CheckText>()
        .query::<Rewrite>()
        .command::<Save>()
        .command::<TurnOn>()
        .command::<Review>()
        .command::<TurnOff>()
        .command::<Remove>()
        .command::<TakeOver>()
        .command::<TakeOverAll>()
        .query::<List>()
        .query::<Get>()
        .query::<Versions>()
        .command::<StartByHand>()
        .query::<History>()
        .query::<Why>()
        .command::<Replay>()
        .query::<Runs>()
        .query::<GetRun>()
        .command::<Cancel>()
        .command::<PauseRun>()
        .command::<Resume>()
        .command::<Repeat>()
        .command::<RecordStep>()
        .query::<Checks>()
        .query::<Budgets>()
        .query::<Language>()
        .query::<AllBudgets>()
        .command::<SetBudget>()
        .command::<LetGoOn>()
        .command::<StopAll>()
        .command::<Lift>()
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichWorkflow {
    pub workflow: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichRun {
    pub run: String,
}

pub(crate) fn workflow(v: &View, id: &str) -> Result<Workflow, Fault> {
    v.get::<Workflow>(&id.to_owned())?
        .filter(|w| w.status != Status::Removed)
        .ok_or_else(|| Fault::not_found("such workflow"))
}
pub(crate) fn run(v: &View, id: &str) -> Result<Run, Fault> {
    v.get::<Run>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such run"))
}
/// Its text is changed where it is kept, or the two would disagree.
fn in_code(w: &Workflow) -> Result<(), Fault> {
    if w.of_agent.is_some() {
        return Err(Fault::conflict("This belongs to an agent, and says what the agent does. Change the agent."));
    }
    match &w.path {
        None => Ok(()),
        Some(p) => Err(Fault::conflict(format!("This workflow is kept in its repository, in {p}. Change it there."))),
    }
}
/// Anyone who can write can stop or repeat what they started. Other people's runs need manage
/// access (ACC-13).
pub fn may_control(tx: &View, r: &Run) -> Result<(), Fault> {
    let mine = r.cause.author.as_ref().is_some_and(|a| a.member == tx.actor().member);
    tx.require(&r.place, if mine { Level::Write } else { Level::Manage })
}

/// What is wrong with a workflow, also by what it refers to.
pub fn problems(v: &View, d: &Definition) -> Vec<Problem> {
    let r = v.registry();
    let known = Known { event: &|e| r.events.contains_key(e), op: &|o| r.ops.contains_key(o) };
    let mut all = definition::problems(d, &known);
    for (step, s) in d.steps.iter().enumerate() {
        let Some((act, op)) = s.act.as_ref().and_then(|a| Some((a, r.ops.get(a.op.as_str())?))) else { continue };
        let needs = op.input.schema().get("required").and_then(Value::as_array).into_iter().flatten();
        let is_empty = |n: &&str| act.input.get(*n).is_none_or(|v| v.is_null() || v.as_str() == Some(""));
        let mut empty: Vec<&str> = needs.filter_map(Value::as_str).filter(is_empty).collect();
        // A message may be a file alone, so its text is not always needed.
        if act.op == "chat.post" && is_empty(&"text") && is_empty(&"files") {
            empty.push("text");
        }
        if !empty.is_empty() {
            let message = format!("Say what goes into it: {}.", empty.join(", "));
            all.push(Problem { line: None, step: Some(step), field: "act.input".into(), message });
        }
    }
    all
}
pub(crate) fn sound(v: &View, text: &str) -> Result<Definition, Fault> {
    let refuse = |all: Vec<Problem>| {
        let first = all.first().map(|p| p.message.clone()).unwrap_or_default();
        Err(Fault::invalid(format!("This workflow has mistakes. {first}")).with(json!({ "problems": all })))
    };
    match definition::read(text) {
        Err(p) => refuse(vec![p]),
        Ok(d) => {
            let (d, mut all) = components::put_in(v, d)?;
            all.extend(problems(v, &d));
            if all.is_empty() { Ok(d) } else { refuse(all) }
        }
    }
}
/// No one can give a workflow what they do not have (ACC-12).
pub(crate) fn may_grant(tx: &Tx, place: &Scope, d: &Definition) -> Result<(), Fault> {
    for (at, level) in d.caps(place).places {
        if tx.level(&at)? < level {
            let level = json!(LevelName::from(level));
            let level = level.as_str().unwrap_or_default();
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                format!(
                    "This workflow asks for {level} access to {}, which you do not have yourself. Remove it, or ask someone who has it to turn the workflow on.",
                    at.0
                ),
            ));
        }
    }
    Ok(())
}

/// Event kinds, each with a place.
type KindsAt = Vec<(String, Scope)>;
/// The event kinds that a workflow listens to, and where: in a place, and also inside of one.
pub(crate) fn listens(place: &Scope, d: &Definition) -> (KindsAt, KindsAt) {
    let all = |inside: bool| {
        let on = d.on.iter().filter(|t| t.everywhere || !inside);
        let one = |t: &definition::Trigger| Some((t.event.clone()?, t.at(place).clone()));
        on.filter_map(one).collect::<BTreeSet<_>>().into_iter().collect()
    };
    (all(false), all(true))
}
/// What whoever writes a workflow could expect and does not get, though nothing is wrong with it.
fn notes(v: &View, place: &Scope, d: &Definition) -> Result<Vec<String>, Fault> {
    let mut all = BTreeSet::new();
    for l in lacks(v, place, d) {
        let step = d.steps.get(l.step).map_or("", |s| if s.name.is_empty() { &s.id } else { &s.name });
        all.insert(format!("{step} will be refused, because the workflow may not {} yet.", l.level.verb(&l.place)));
    }
    for t in d.on.iter().filter(|t| t.place.is_none()) {
        let Some(kind) = &t.event else { continue };
        let team = place.0.strip_prefix("team:");
        let has_inside = match team {
            Some(team) => v.as_system("only whether there is any", |v| v.teams_inside(team))?.len() > 1,
            None => *place == Scope::org(),
        };
        all.extend(match (t.everywhere, has_inside, team) {
            (true, false, None) => Some("Nothing is inside of a repository, so everywhere = true changes nothing.".into()),
            (false, true, None) => Some(format!("It starts from {kind} only when that happens to the organization itself. To hear it in every team, repository and channel too, add everywhere = true to what starts it.")),
            (false, true, Some(_)) => Some(format!("It starts from {kind} only in this team, and not in the teams inside it. To hear it there too, add everywhere = true to what starts it.")),
            _ => None,
        });
    }
    all.extend(unanswered(d));
    Ok(all.into_iter().collect())
}
/// Where the answer to a question makes no difference, or not the one its writer thinks.
fn unanswered(d: &Definition) -> Vec<String> {
    let mut all = Vec::new();
    for ask in d.steps.iter().filter(|s| s.ask.is_some()) {
        let options = ask.ask.as_ref().map(|a| a.options.as_slice()).unwrap_or_default();
        let named = |s: &definition::Step| if s.name.is_empty() { s.id.clone() } else { s.name.clone() };
        let output = ["steps", ask.id.as_str(), "output"];
        let answer = ["steps", ask.id.as_str(), "output", "answer"];
        for (at, s) in d.steps.iter().enumerate() {
            let when = s.when.as_deref().and_then(|w| expr::parse(w).ok());
            for other in when.iter().flat_map(|e| compared(e, &answer)).filter(|o| !options.contains(o)) {
                all.push(format!(
                    "{} waits for the answer {other}, which nobody can give to {}. Choose one of its answers.",
                    named(s),
                    named(ask)
                ));
            }
            if when.iter().any(|e| !compared(e, &output).is_empty()) {
                all.push(format!(
                    "{} never runs, because it compares all that {} gives with a text. Compare {} with it.",
                    named(s),
                    named(ask),
                    answer.join(".")
                ));
            }
            // Whoever reads the answer in any other way knows that there is one.
            let reads = serde_json::to_string(s).is_ok_and(|text| text.contains(&output.join(".")));
            if !s.cleanup && !reads && d.needs(at).contains(&ask.id) && s.workflow.is_none() {
                all.push(format!(
                    "{} goes on whatever the answer to {} is. Say under which answer it runs.",
                    named(s),
                    named(ask)
                ));
            }
        }
    }
    all
}
/// The texts that a condition compares a value with.
fn compared(e: &expr::Expr, path: &[&str]) -> Vec<String> {
    use expr::{Expr, Op};
    match e {
        Expr::Two(Op::Equal | Op::NotEqual, a, b) => match (a.as_ref(), b.as_ref()) {
            (Expr::Path(p), Expr::Value(Value::String(s))) | (Expr::Value(Value::String(s)), Expr::Path(p))
                if p.iter().map(String::as_str).eq(path.iter().copied()) =>
            {
                vec![s.clone()]
            }
            _ => vec![],
        },
        Expr::Two(Op::And | Op::Or, a, b) => [compared(a, path), compared(b, path)].concat(),
        Expr::Not(e) => compared(e, path),
        _ => vec![],
    }
}

/// Something a step does where the workflow may not do it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowLacks")]
pub struct Lacks {
    /// The step's position in `steps`.
    pub step: usize,
    pub place: Scope,
    /// Which list of `may` the place has to be in.
    pub level: May,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "WorkflowLacksLevel")]
pub enum May {
    Read,
    Write,
}
impl May {
    fn verb(self, at: &Scope) -> String {
        let at = if *at == Scope::org() { "the whole organization" } else { &at.0 };
        match self {
            May::Read => format!("read {at}"),
            May::Write => format!("change things in {at}"),
        }
    }
}
/// The places that the input of an action names: teams, repositories and channels.
fn named(input: &Value) -> BTreeSet<Scope> {
    let is_place = |s: &str| {
        s.split_once(':').is_some_and(|(kind, id)| {
            ["team", "repo", "channel"].contains(&kind)
                && !id.is_empty()
                && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
    };
    let one = |(field, value): (&String, &Value)| {
        let s = value.as_str()?;
        let whole = if field == "team" || field == "repo" { format!("{field}:{s}") } else { s.to_owned() };
        [s, &whole].into_iter().find(|s| is_place(s)).map(|s| Scope(s.to_owned()))
    };
    // What people read is no place, also if it is written like one.
    let fields = ["team", "repo", "conversation", "channel", "place"];
    input.as_object().into_iter().flatten().filter(|(f, _)| fields.contains(&f.as_str())).filter_map(one).collect()
}
/// What an action needs and the workflow does not let it do, by the places that its input names.
fn act_lacks(v: &View, place: &Scope, d: &Definition, op: &str, input: &Value) -> Vec<(Scope, May)> {
    let Some(op) = v.registry().ops.get(op) else { return Vec::new() };
    let (level, may) = if op.is_query() { (Level::Read, May::Read) } else { (Level::Write, May::Write) };
    let caps = d.caps(place);
    named(input).into_iter().filter(|at| caps.at(at) < level).map(|at| (at, may)).collect()
}
fn lacks(v: &View, place: &Scope, d: &Definition) -> Vec<Lacks> {
    let acts = d.steps.iter().enumerate().filter_map(|(step, s)| Some((step, s.act.as_ref()?)));
    acts.flat_map(|(step, act)| {
        let all = act_lacks(v, place, d, &act.op, &act.input);
        all.into_iter().map(move |(place, level)| Lacks { step, place, level })
    })
    .collect()
}
/// Why an action was refused, if it is because the workflow was not given that place.
pub(crate) fn why_refused(v: &View, place: &Scope, d: &Definition, op: &str, input: &Value) -> Option<String> {
    let (at, level) = act_lacks(v, place, d, op, input).into_iter().next()?;
    Some(format!("This workflow may not {}. Change the workflow, and let it.", level.verb(&at)))
}

pub(crate) fn ability(at: &Scope, level: Level) -> String {
    let at = if *at == Scope::org() { "the whole organization" } else { &at.0 };
    match level {
        Level::Manage => format!("Manage {at}, including who has access"),
        Level::Write => format!("Change things in {at}"),
        // Whoever is in the organization can do that.
        _ if at == "the whole organization" => format!("Read {at}, and open channels in it"),
        _ => format!("Read {at}"),
    }
}
/// What a workflow may do, in words for whoever turns it on (WF-9).
fn abilities(place: &Scope, d: &Definition) -> Vec<String> {
    let mut all = Vec::new();
    all.extend(d.caps(place).places.iter().map(|(at, level)| ability(at, *level)));
    all.extend(d.on.iter().filter(|t| t.everywhere).filter_map(|t| {
        let at = t.at(place);
        let inside =
            if *at == Scope::org() { "team, repository or channel".into() } else { format!("team inside {}", at.0) };
        let kind = t.event.as_ref()?;
        let of = match kind.split('.').next() {
            Some("ticket") => "tickets",
            Some("pull") => "pull requests",
            Some("check") => "checks",
            Some("run") => "runs",
            Some("message") => "messages",
            _ => kind.as_str(),
        };
        Some(format!("Hear of {of} in every {inside} that everyone here can read, and read the one it happened in"))
    }));
    if d.may.reach.is_empty() {
        let but = if d.may.directly.is_empty() { "" } else { ", but for what it runs directly" };
        all.push(format!("Reach nothing on the network{but}"));
    }
    all.extend(d.may.reach.iter().map(|a| format!("Reach {a}")));
    all.extend(d.may.secrets.iter().map(|s| format!("Use the secret {s}")));
    all.extend(d.may.prove.iter().map(|s| format!("Prove to {s} which workflow it is")));
    let on = |k: &String| {
        format!("Run commands directly on {k} machines, where they can reach anything, and nothing shuts them in")
    };
    all.extend(d.may.directly.iter().map(on));
    all.extend(d.may.deploy.iter().map(|t| format!("Deploy to {t}")));
    #[allow(clippy::cast_precision_loss)]
    let dollars = d.limits.cost() as f64 / 1e6;
    all.push(format!("Spend up to ${dollars:.2} in a run, and start up to {} times an hour", d.limits.per_hour()));
    all
}

operation!(CheckText: CheckIn => Checked, "workflows.check", "Check a workflow", "Finds the mistakes in a workflow's text without saving it, and says in words what it could do.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowCheckIn")]
pub struct CheckIn {
    pub place: Scope,
    /// The workflow in TOML.
    pub text: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowChecked")]
pub struct Checked {
    pub problems: Vec<Problem>,
    /// The same workflow as data, if the text could be read.
    pub definition: Option<Definition>,
    /// What it could do if it were turned on.
    pub abilities: Vec<String>,
    /// What it does not do, where whoever wrote it could think that it does. Nothing is wrong.
    pub notes: Vec<String>,
    /// Where its actions would be refused, because the workflow does not say that it may do that.
    #[serde(default)]
    pub lacks: Vec<Lacks>,
}
impl Query for CheckText {
    fn run(v: &View, i: CheckIn) -> Result<Checked, Fault> {
        v.require(&i.place, Level::Read)?;
        Ok(match definition::read(&i.text) {
            Err(p) => Checked {
                problems: vec![p],
                definition: None,
                abilities: Vec::new(),
                notes: Vec::new(),
                lacks: Vec::new(),
            },
            Ok(d) => {
                let (d, mut all) = components::put_in(v, d)?;
                all.extend(problems(v, &d));
                let notes = notes(v, &i.place, &d)?;
                let lacks = lacks(v, &i.place, &d);
                Checked { problems: all, abilities: abilities(&i.place, &d), notes, lacks, definition: Some(d) }
            }
        })
    }
}

operation!(Language: Nothing => WrittenAs, "workflows.language", "How workflows are written", "Everything that the text of a workflow can have, with what each part is for, as a JSON schema. The text is TOML.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowLanguageIn")]
pub struct Nothing {}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowLanguage")]
pub struct WrittenAs {
    pub schema: Value,
}
impl Query for Language {
    fn run(_: &View, _: Nothing) -> Result<WrittenAs, Fault> {
        Ok(WrittenAs { schema: schemars::schema_for!(Definition).to_value() })
    }
}

operation!(Rewrite: RewriteIn => RewriteOut, "workflows.rewrite", "Change a workflow as data", "Gives the text of a workflow that was changed as data, such as on the canvas. Only what changed is written again, so comments and order stay. Saves nothing.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowRewriteIn")]
pub struct RewriteIn {
    pub place: Scope,
    /// The text as it was. Empty for a new workflow.
    pub text: String,
    /// What the workflow should be.
    pub definition: Definition,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowRewritten")]
pub struct RewriteOut {
    pub text: String,
}
impl Query for Rewrite {
    fn run(v: &View, i: RewriteIn) -> Result<RewriteOut, Fault> {
        v.require(&i.place, Level::Read)?;
        Ok(RewriteOut { text: crate::rewrite::rewrite(&i.text, &i.definition).map_err(Fault::invalid)? })
    }
}

operation!(Save: SaveIn => Workflow, "workflows.save", "Save workflow", "Creates a workflow, or saves a new version of one. A new one does nothing until it is turned on.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowSaveIn")]
pub struct SaveIn {
    /// Leave out to create one.
    #[serde(default)]
    pub workflow: Option<String>,
    /// Where to create it, such as `team:core`. It cannot be moved later.
    #[serde(default)]
    pub place: Option<Scope>,
    /// The workflow in TOML. `workflows.check` says what is wrong with it, if anything.
    pub text: String,
    /// Also turns a new one on, which takes manage access.
    #[serde(default)]
    pub on: bool,
}
impl Command for Save {
    fn run(tx: &mut Tx, i: SaveIn) -> Result<Workflow, Fault> {
        let mut w = match (&i.workflow, i.place) {
            (Some(id), None) => workflow(tx, id)?,
            (None, Some(place)) => Workflow {
                id: tx.new_id(),
                place,
                owner: tx.actor().member.clone(),
                name: String::new(),
                about: String::new(),
                status: Status::Draft,
                version: 0,
                latest: 0,
                reviewed: false,
                waits: None,
                path: None,
                of_agent: None,
                listens: Vec::new(),
                everywhere: Vec::new(),
                uses: Vec::new(),
                shared: false,
                repairs: false,
                held: false,
                paused_by: None,
                missed: 0,
                created_at: tx.now(),
                created_by: tx.actor().author(),
            },
            _ => return Err(Fault::invalid("Give either the workflow to change, or the place to create one in.")),
        };
        in_code(&w)?;
        // A draft does nothing, so writing one needs no more than write access.
        tx.require(&w.place, if w.status == Status::Draft { Level::Write } else { Level::Manage })?;
        let d = sound(tx, &i.text)?;
        let mut wait = None;
        if w.status != Status::Draft {
            let who = authors::who(tx, &[&d])?;
            let beyond = authors::needed(tx, &w, &d)?.beyond(&who.could);
            let force = version(tx, &w.id, w.version)?.definition;
            // A person accepts it later where one is asked for.
            if w.reviewed || who.outside || !beyond.is_empty() {
                wait = Some((crate::in_code::widens(Some(&force), &d, &w.place), beyond, who.outside));
            } else {
                person::may_use_secrets(tx, &w.place, Some(&force), &d)?;
                person::may_change(tx, &w.place, &[&force, &d])?;
            }
        }
        if let Some((widens, beyond, outside)) = wait {
            let by = tx.actor().author();
            let number = crate::in_code::save(tx, &mut w, &i.text, &d)?;
            // A newer change takes the place of one that still waited.
            w.waits = Some(Waits { version: number, widens, beyond, outside, accepted: Vec::new(), by });
            tx.put(&w)?;
            tx.emit(&w.place, &subject(&w.id), &Waiting { workflow: w.id.clone(), version: number })?;
            return Ok(w);
        }
        crate::proofs::ready(tx, &w.place, &d)?;
        let before = w.version;
        w.latest += 1;
        if let Some(q) = w.waits.take() {
            tx.emit(&w.place, &subject(&w.id), &Declined { workflow: w.id.clone(), version: q.version })?;
        }
        w.version = w.latest;
        w.name = d.name.trim().to_owned();
        w.about.clone_from(&d.about);
        (w.listens, w.everywhere) = listens(&w.place, &d);
        (w.uses, w.shared) = (components::used(&d), components::is_component(&d));
        w.repairs = explain::repairs(&d);
        let v = Version {
            workflow: w.id.clone(),
            number: w.version,
            place: w.place.clone(),
            text: i.text,
            definition: d,
            by: tx.actor().author(),
            at: tx.now(),
        };
        tx.put(&v)?;
        tx.put(&w)?;
        authors::changed(tx, &w, w.version, &v.definition, before)?;
        if w.status != Status::Draft {
            triggers::arm(tx, &w, &v.definition)?;
            tell_owner(tx, &w, false)?;
        }
        tx.emit(&w.place, &subject(&w.id), &Saved { workflow: w.id.clone(), version: w.version })?;
        if i.on && w.status == Status::Draft { TurnOn::run(tx, WhichWorkflow { workflow: w.id }) } else { Ok(w) }
    }
}

operation!(TurnOn: WhichWorkflow => Workflow, "workflows.turn_on", "Turn on", "Lets a workflow start runs. Whoever first turns it on becomes accountable for it.");
impl Command for TurnOn {
    fn run(tx: &mut Tx, i: WhichWorkflow) -> Result<Workflow, Fault> {
        let mut w = workflow(tx, &i.workflow)?;
        tx.require(&w.place, Level::Manage)?;
        if w.status == Status::On {
            return Ok(w);
        }
        if w.status == Status::Draft {
            in_code(&w)?;
        }
        let v = version(tx, &w.id, w.version)?;
        // What it refers to may have changed since it was saved.
        sound(tx, &v.text)?;
        may_grant(tx, &w.place, &v.definition)?;
        let policy = tx.policy(&w.place)?;
        let allowed = policy.of(&v.definition.may.reach);
        let kept: Vec<&str> =
            v.definition.may.reach.iter().filter(|r| !allowed.contains(r)).map(String::as_str).collect();
        if !kept.is_empty() {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                format!("Policy does not let workflows here reach {}. Take that out of may.reach, or ask an administrator to change the policy under Settings.", kept.join(", ")),
            )
            .with(json!({ "policy": "reach", "hosts": kept })));
        }
        if w.status == Status::Draft {
            person::may_use_secrets(tx, &w.place, None, &v.definition)?;
        }
        person::may_change(tx, &w.place, &[&v.definition])?;
        for name in &v.definition.may.secrets {
            let found = crate::secrets::find(tx, &w.place, name)?.is_some()
                || crate::secrets::may_be_of_target(tx, &w.place, &v.definition.may.deploy, name)?;
            if !found {
                return Err(Fault::conflict(format!("There is no secret called {name} here yet. Add it first.")));
            }
        }
        let who = authors::who(tx, &[&v.definition])?;
        if who.outside {
            let why = "This run has read something from outside that nobody accepted, so a person who manages the workflow has to turn it on.";
            return Err(Fault::refuse(RefusalCode::NeedsPerson, why));
        }
        // A person who turns on a draft has the whole of it in front of them.
        let accepts = w.status == Status::Draft && tx.actor().in_person;
        if w.is_paused_by_hand()
            && let Some(by) = &w.paused_by
            && engine::is_by_person(tx, by)?
            && !engine::is_by_person(tx, &tx.actor().author())?
        {
            let why =
                "A person paused this workflow, so only a person can turn it on again. Ask someone who manages it.";
            return Err(Fault::refuse(RefusalCode::NeedsPerson, why));
        }
        if !accepts && let Some(a) = authors::away(tx, &w.id, w.version)? {
            // It is no longer paused by hand, and goes on with the agent.
            if w.paused_by.take().is_some() {
                w.held = true;
                tx.put(&w)?;
                tx.emit(&w.place, &subject(&w.id), &PausedWith { workflow: w.id.clone(), agent: a })?;
                return Ok(w);
            }
            let name = authors::member(tx, &a)?.map_or(a, |m| m.name);
            return Err(Fault::conflict(format!(
                "{name}, an agent that added or changed this workflow, is paused or gone. A person can accept the workflow as it stands, and then it goes on without that agent."
            )));
        }
        if w.status == Status::Draft {
            // An agent answers for nothing, so whoever answers for the agent does (ACC-12).
            w.owner = authors::owner(tx, &tx.actor().member)?;
            let number = w.version;
            if accepts {
                authors::accepted(tx, &w, number, who.could)?;
            } else {
                authors::changed(tx, &w, number, &v.definition, number)?;
            }
        }
        // While it is paused its schedules go on, to count what it misses.
        let first = w.status == Status::Draft;
        (w.status, w.held, w.paused_by) = (Status::On, false, None);
        tx.put(&w)?;
        if first {
            triggers::arm(tx, &w, &v.definition)?;
            tell_owner(tx, &w, true)?;
        }
        tx.emit(&w.place, &subject(&w.id), &TurnedOn { workflow: w.id.clone(), version: w.version })?;
        Ok(w)
    }
}

/// Whoever answers for a workflow hears what an agent did to it (CODE-18).
pub(crate) fn tell_owner(tx: &mut Tx, w: &Workflow, new: bool) -> Result<(), Fault> {
    let agent = tx.actor().member.clone();
    if authors::member(tx, &agent)?.is_some_and(|m| m.is_agent()) {
        let e = ByAgent { workflow: w.id.clone(), agent, owner: w.owner.clone(), new };
        tx.emit(&w.place, &subject(&w.id), &e)?;
    }
    Ok(())
}

operation!(Review: ReviewIn => Workflow, "workflows.review", "Ask for a second person", "Decides whether changes to a workflow that is on wait until someone other than their author accepts them. For workflows that are not kept in a repository, where pull requests do this.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowReviewIn")]
pub struct ReviewIn {
    pub workflow: String,
    pub needed: bool,
}
impl Command for Review {
    fn run(tx: &mut Tx, i: ReviewIn) -> Result<Workflow, Fault> {
        let mut w = workflow(tx, &i.workflow)?;
        tx.require(&w.place, Level::Manage)?;
        in_code(&w)?;
        if w.reviewed == i.needed {
            return Ok(w);
        }
        // Or the author of a change would only have to switch this off.
        if w.waits.is_some() {
            return Err(Fault::conflict("A change waits to be accepted. Accept or decline it first."));
        }
        w.reviewed = i.needed;
        tx.put(&w)?;
        tx.emit(&w.place, &subject(&w.id), &ReviewSet { workflow: w.id.clone(), reviewed: i.needed })?;
        Ok(w)
    }
}

operation!(TurnOff: WhichWorkflow => Workflow, "workflows.pause", "Pause workflow", "Stops a workflow from starting runs. Runs already started go on. Events it misses are kept, and can be replayed.");
impl Command for TurnOff {
    fn run(tx: &mut Tx, i: WhichWorkflow) -> Result<Workflow, Fault> {
        let mut w = workflow(tx, &i.workflow)?;
        tx.require(&w.place, Level::Manage)?;
        if w.is_paused_by_hand() {
            return Err(Fault::conflict("This workflow is already paused."));
        }
        // One that is paused with an agent can be paused by hand too, and then does not go on with it.
        if !matches!(w.status, Status::On | Status::Paused) {
            return Err(Fault::conflict("This workflow is not on."));
        }
        person::may_change(tx, &w.place, &[&version(tx, &w.id, w.version)?.definition])?;
        (w.status, w.paused_by) = (Status::Paused, Some(tx.actor().author()));
        tx.put(&w)?;
        tx.emit(&w.place, &subject(&w.id), &TurnedOff { workflow: w.id.clone() })?;
        Ok(w)
    }
}

operation!(Remove: WhichWorkflow => Done, "workflows.remove", "Remove workflow", "Removes a workflow and stops its runs. The record of its runs is kept.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowDone")]
pub struct Done {}
impl Command for Remove {
    fn run(tx: &mut Tx, i: WhichWorkflow) -> Result<Done, Fault> {
        let mut w = workflow(tx, &i.workflow)?;
        tx.require(&w.place, Level::Manage)?;
        in_code(&w)?;
        if w.status != Status::Draft {
            person::may_change(tx, &w.place, &[&version(tx, &w.id, w.version)?.definition])?;
        }
        w.status = Status::Removed;
        tx.put(&w)?;
        for r in tx.by::<Run>("unfinished", &(&w.id,), None, usize::MAX)?.items {
            tx.as_system("whoever manages the workflow may stop its runs", |tx| {
                engine::stop(tx, &r.id, "Its workflow was removed.")
            })?;
        }
        tx.emit(&w.place, &subject(&w.id), &Removed { workflow: w.id.clone() })?;
        Ok(Done {})
    }
}

operation!(TakeOver: WhichWorkflow => Workflow, "workflows.take_over", "Take over", "Makes you accountable for a workflow. From then on it can do no more than you can, and runs go on that waited because its owner had left.");
impl Command for TakeOver {
    fn run(tx: &mut Tx, i: WhichWorkflow) -> Result<Workflow, Fault> {
        let w = workflow(tx, &i.workflow)?;
        let could = could_take(tx, &w)?;
        take(tx, w, could)
    }
}
/// Whether the actor may answer for it, without changing anything.
fn could_take(v: &Tx, w: &Workflow) -> Result<authors::Could, Fault> {
    v.require(&w.place, Level::Manage)?;
    if v.actor().run.is_some() {
        return Err(Fault::refuse(RefusalCode::Forbidden, "A run cannot take over a workflow. Ask a person to do it."));
    }
    let d = version(v, &w.id, w.version)?.definition;
    may_grant(v, &w.place, &d)?;
    let who = authors::who(v, &[&d])?;
    if !who.is_person() || (!v.actor().in_person && authors::by_agents(v, &w.id, w.version)?) {
        return Err(Fault::refuse(
            RefusalCode::NeedsPerson,
            "An agent added or changed this workflow, so a person has to take it over, signed in themselves.",
        ));
    }
    Ok(who.could)
}
fn take(tx: &mut Tx, mut w: Workflow, could: authors::Could) -> Result<Workflow, Fault> {
    authors::accepted(tx, &w, w.version, could)?;
    w.owner = tx.actor().member.clone();
    go_on(&mut w);
    tx.put(&w)?;
    tx.emit(&w.place, &subject(&w.id), &TakenOver { workflow: w.id.clone(), owner: w.owner.clone() })?;
    runs_go_on(tx, &w)?;
    Ok(w)
}

operation!(TakeOverAll: OwnedBy => TakenOverAll, "workflows.take_over_all", "Take over all", "Makes you accountable for every workflow of someone, such as after they left. Those that you may not take over stay as they are, each with the reason.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct OwnedBy {
    /// The member who is accountable for them now, or was when they left.
    pub owner: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TakenOverAll {
    pub taken: Vec<Workflow>,
    pub left: Vec<LeftWithThem>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LeftWithThem {
    pub workflow: String,
    pub name: String,
    pub why: String,
}
impl Command for TakeOverAll {
    fn run(tx: &mut Tx, i: OwnedBy) -> Result<TakenOverAll, Fault> {
        if i.owner == tx.actor().member {
            return Err(Fault::invalid("You are accountable for these already."));
        }
        let mut done = TakenOverAll { taken: vec![], left: vec![] };
        for w in owned(tx, &i.owner)? {
            match could_take(tx, &w) {
                Ok(could) => done.taken.push(take(tx, w, could)?),
                Err(Fault::Refused(r)) => {
                    done.left.push(LeftWithThem { workflow: w.id, name: w.name, why: r.message.clone() });
                }
                Err(e) => return Err(e),
            }
        }
        match done.left.first() {
            Some(l) if done.taken.is_empty() => {
                Err(Fault::refuse(RefusalCode::Forbidden, format!("{}: {}", l.name, l.why)))
            }
            _ => Ok(done),
        }
    }
}
/// Those that the reader can see. What an agent is asked directly goes with the agent.
fn owned(v: &View, owner: &str) -> Result<Vec<Workflow>, Fault> {
    let mut all = v.by::<Workflow>(BY_OWNER, &(owner,), None, usize::MAX)?.items;
    all.retain(|w| w.of_agent.is_none());
    Ok(all)
}

/// Nothing that an agent does holds it any more.
pub(crate) fn go_on(w: &mut Workflow) {
    if std::mem::take(&mut w.held) && w.paused_by.is_none() {
        w.status = Status::On;
    }
}
/// A person answers for it now, so its runs no longer wait for an owner or for an agent.
pub(crate) fn runs_go_on(tx: &mut Tx, w: &Workflow) -> Result<(), Fault> {
    tx.as_system("what paused its runs is gone", |tx| {
        for r in tx.by::<Run>("unfinished", &(&w.id,), None, usize::MAX)?.items {
            engine::over(tx, &r, PauseCause::Owner)?;
            // It may have changed by that.
            if let Some(r) = tx.get::<Run>(&r.id)? {
                engine::over(tx, &r, PauseCause::Author)?;
            }
        }
        Ok(())
    })
}

/// The records of one place, or of all that the reader can see. They have an index by place.
pub(crate) fn in_places<R: Record>(v: &View, place: Option<&Scope>, after: Option<&str>) -> Result<Page<R>, Fault> {
    match place {
        Some(p) => {
            v.require(p, Level::Read)?;
            v.by("place", &(&p.0,), after, 100)
        }
        None => v.by("place", &(), after, 100),
    }
}

operation!(List: ListIn => Page<Workflow>, "workflows.list", "Workflows", "The workflows of a team, a repository or the organization, by name. All that you can see, if you name no place.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowListIn")]
pub struct ListIn {
    #[serde(default)]
    pub place: Option<Scope>,
    /// Only those that this member is accountable for, wherever they are.
    #[serde(default)]
    pub owner: Option<String>,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<Workflow>, Fault> {
        if let Some(o) = &i.owner {
            let items = owned(v, o)?.into_iter().filter(|w| i.place.as_ref().is_none_or(|p| *p == w.place)).collect();
            return Ok(Page { items, next: None });
        }
        let mut page = in_places::<Workflow>(v, i.place.as_ref(), i.after.as_deref())?;
        // What an agent is asked directly is seen where the agent is.
        page.items.retain(|w| w.of_agent.is_none());
        Ok(page)
    }
}

operation!(Get: GetIn => WorkflowDetail, "workflows.get", "Workflow", "One workflow: its text, the same as data, what it may do, and what it may do in words.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowGetIn")]
pub struct GetIn {
    pub workflow: String,
    /// The current one if left out.
    #[serde(default)]
    pub version: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WorkflowDetail {
    pub workflow: Workflow,
    pub version: Version,
    pub abilities: Vec<String>,
    /// What it does not do, where whoever wrote it could think that it does.
    pub notes: Vec<String>,
    /// Who made it what it is, and what it cannot do because of them.
    pub authors: authors::Shown,
    /// When its next schedule is due, if it has one and is on.
    pub next_at: Option<u64>,
    /// Give this back when saving, to not undo what someone else changed meanwhile.
    pub at: u64,
}
impl Query for Get {
    fn run(v: &View, i: GetIn) -> Result<WorkflowDetail, Fault> {
        let w = v.get::<Workflow>(&i.workflow)?.ok_or_else(|| Fault::not_found("such workflow"))?;
        let number = i.version.unwrap_or(w.version);
        let version = v.get::<Version>(&(w.id.clone(), number))?.ok_or_else(|| Fault::not_found("such version"))?;
        let next_at = triggers::due(&version.definition, v.now()).map(|(_, at)| at).min();
        Ok(WorkflowDetail {
            abilities: abilities(&w.place, &version.definition),
            notes: notes(v, &w.place, &version.definition)?,
            authors: authors::shown(v, &w, number, &version.definition)?,
            at: v.version(&subject(&w.id))?,
            next_at: next_at.filter(|_| w.status == Status::On && number == w.version),
            workflow: w,
            version,
        })
    }
}

operation!(Versions: VersionsIn => Page<VersionLine>, "workflows.versions", "Versions", "Every saved version of a workflow, oldest first. To restore one, save its text again.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowVersionsIn")]
pub struct VersionsIn {
    pub workflow: String,
    #[serde(default)]
    pub after: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowVersionLine")]
pub struct VersionLine {
    pub number: u64,
    pub by: Author,
    pub at: u64,
}
impl Query for Versions {
    fn run(v: &View, i: VersionsIn) -> Result<Page<VersionLine>, Fault> {
        let w = workflow(v, &i.workflow)?;
        let page = v.list::<Version>(&(&w.id,), i.after.as_deref(), 100)?;
        let line = |v: Version| VersionLine { number: v.number, by: v.by, at: v.at };
        Ok(Page { items: page.items.into_iter().map(line).collect(), next: page.next })
    }
}

pub(crate) fn started(tx: &mut Tx, w: &Workflow, number: u64, s: Start) -> Result<Run, Fault> {
    let run =
        tx.as_system("checked by the caller: starting a run is allowed here", |tx| engine::start(tx, w, number, s))?;
    run.map_err(|(reason, why)| Fault::conflict(why).with(json!({ "reason": reason })))
}

operation!(StartByHand: StartIn => Run, "workflows.start", "Start", "Starts a workflow by hand with values for its inputs, if the workflow allows that.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowStartIn")]
pub struct StartIn {
    pub workflow: String,
    #[serde(default)]
    pub inputs: BTreeMap<String, Value>,
    /// The exact version it is about. For the workflow of a repository, the newest of the default
    /// branch if left out.
    #[serde(default)]
    pub contents: Option<Contents>,
}
impl Command for StartByHand {
    fn run(tx: &mut Tx, i: StartIn) -> Result<Run, Fault> {
        let w = workflow(tx, &i.workflow)?;
        tx.require(&w.place, Level::Write)?;
        let d = version(tx, &w.id, w.version)?.definition;
        let Some(by_hand) = d.on.iter().find(|t| t.by_hand) else {
            return Err(Fault::conflict(
                "This workflow cannot be started by hand. Its author can add that as a trigger.",
            ));
        };
        if w.status != Status::On {
            return Err(Fault::conflict("This workflow is not on."));
        }
        let contents = match (i.contents, w.place.0.strip_prefix("repo:")) {
            (None, Some(repo)) => Repositories::newest(tx, repo)?,
            (given, _) => given,
        };
        if let Some(c) = &contents {
            // Checks say something about a repository, so whoever starts them has to be able to.
            tx.require(&Scope::repo(&c.repo), Level::Write)?;
        }
        let inputs = definition::inputs(&d, &i.inputs).map_err(Fault::invalid)?;
        let me = tx.actor().clone();
        let event = json!({
            "kind": "started", "subject": subject(&w.id), "place": w.place, "data": contents,
            "at": tx.now(), "actor": me.member,
        });
        let parent = me.run.as_ref().map(|r| tx.get::<Run>(r)).transpose()?.flatten();
        let cause = Cause {
            by: StartedBy::Hand,
            event,
            run: me.run.clone(),
            author: Some(me.author()),
            repeats: None,
            replays: None,
        };
        let s = Start {
            inputs,
            contents,
            asked_by: (!by_hand.lends_access).then(|| me.asked_by.unwrap_or(me.member)),
            untrusted: tx.in_untrusted_run(),
            parent,
            ..Start::new(cause)
        };
        started(tx, &w, w.version, s)
    }
}

operation!(History: HistoryIn => Page<Considered>, "workflows.history", "What it considered", "The events a workflow looked at, newest first, with the run each started or the reason it did not.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowHistoryIn")]
pub struct HistoryIn {
    pub workflow: String,
    /// Only events missed while it was paused and not replayed yet, oldest first.
    #[serde(default)]
    pub missed: bool,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for History {
    fn run(v: &View, i: HistoryIn) -> Result<Page<Considered>, Fault> {
        let w = workflow(v, &i.workflow)?;
        v.by(if i.missed { "missed" } else { "workflow" }, &(&w.id,), i.after.as_deref(), 50)
    }
}

operation!(Why: WhyIn => WhyOut, "workflows.why", "Why it did or did not start", "For one event, given by its log position: which workflows considered it, and what stopped each that did not run.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowWhyIn")]
pub struct WhyIn {
    pub seq: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowWhyOut")]
pub struct WhyOut {
    pub considered: Vec<Considered>,
}
impl Query for Why {
    fn run(v: &View, i: WhyIn) -> Result<WhyOut, Fault> {
        Ok(WhyOut { considered: v.by("event", &(i.seq,), None, 1000)?.items })
    }
}

operation!(Replay: ReplayIn => Run, "workflows.replay", "Replay event", "Starts a workflow on purpose from an event it considered before, such as one it missed while paused.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowReplayIn")]
pub struct ReplayIn {
    /// The identifier from the workflow's history.
    pub considered: String,
}
impl Command for Replay {
    fn run(tx: &mut Tx, i: ReplayIn) -> Result<Run, Fault> {
        let mut c = tx.get::<Considered>(&i.considered)?.ok_or_else(|| Fault::not_found("such event"))?;
        let w = workflow(tx, &c.workflow)?;
        tx.require(&w.place, Level::Manage)?;
        if w.status != Status::On {
            return Err(Fault::conflict("Turn the workflow on first."));
        }
        let place: Scope = serde_json::from_value(c.event["place"].clone())?;
        let d = version(tx, &w.id, w.version)?.definition;
        let heard = triggers::place_heard(tx, &w, &d, StartedBy::Event, &c.event)?;
        let me = authors::reader(tx, &w, &d, heard.as_ref())?;
        if tx.level_for(&me, &place)? < Level::Read {
            return Err(Fault::conflict("The workflow or its owner cannot read the place where this happened."));
        }
        let first = match &c.outcome {
            Outcome::Started { run } => Some(run.clone()),
            Outcome::Not { .. } => c.replayed.clone(),
        };
        let cause = Cause {
            by: StartedBy::Event,
            event: c.event.clone(),
            author: Some(tx.actor().author()),
            run: tx.actor().run.clone(),
            repeats: first,
            replays: Some(c.id.clone()),
        };
        let parent = tx.actor().run.clone().map(|r| tx.get::<Run>(&r)).transpose()?.flatten();
        let untrusted = c.event["untrusted"] == true || tx.in_untrusted_run();
        let run = started(tx, &w, w.version, Start { untrusted, parent, ..Start::new(cause) })?;
        c.replayed = Some(run.id.clone());
        tx.put(&c)?;
        Ok(run)
    }
}

operation!(Runs: RunsIn => Page<Run>, "runs.list", "Runs", "Runs of a workflow or of a place, newest first. All that you can see, if you name neither.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RunsIn {
    #[serde(default)]
    pub workflow: Option<String>,
    #[serde(default)]
    pub place: Option<Scope>,
    /// Only those that have not ended, oldest first.
    #[serde(default)]
    pub open: bool,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for Runs {
    fn run(v: &View, i: RunsIn) -> Result<Page<Run>, Fault> {
        let after = i.after.as_deref();
        let found = match (i.workflow, i.place) {
            (Some(w), None) => {
                let w = v.get::<Workflow>(&w)?.ok_or_else(|| Fault::not_found("such workflow"))?;
                v.by(if i.open { "unfinished" } else { "workflow" }, &(&w.id,), after, 50)
            }
            (None, Some(p)) => {
                v.require(&p, Level::Read)?;
                v.by(if i.open { "open" } else { "place" }, &(&p.0,), after, 50)
            }
            (None, None) => v.by(if i.open { "going" } else { "newest" }, &(), after, 50),
            _ => Err(Fault::invalid("Give either a workflow or a place, not both.")),
        };
        all_known(v, found?)
    }
}

/// Leaves out what a run put out, for those who cannot read everything it read (FAC-13).
fn known(v: &View, r: Run) -> Result<Run, Fault> {
    if r.output.is_null() || v.may_know_run(&r.id)? {
        return Ok(r);
    }
    Ok(Run { output: Value::Null, ..r })
}
fn all_known(v: &View, page: Page<Run>) -> Result<Page<Run>, Fault> {
    let items = page.items.into_iter().map(|r| known(v, r)).collect::<Result<_, _>>()?;
    Ok(Page { items, next: page.next })
}
/// Refuses to show what a run made or printed to those who cannot read everything it read.
pub fn may_know(v: &View, run: &str) -> Result<(), Fault> {
    if v.may_know_run(run)? {
        return Ok(());
    }
    Err(Fault::refuse(
        kernel::op::RefusalCode::Forbidden,
        "This run read something you cannot, so its record is only for those who can read all of it.",
    ))
}

operation!(GetRun: WhichRun => RunDetail, "runs.get", "Run", "One run: what started it, every step with its state and output, what it cost, and the runs it led to.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RunDetail {
    pub run: Run,
    pub steps: Vec<StepRun>,
    pub definition: Definition,
    /// What it spent and what is set aside, in millionths of a dollar.
    pub money: Option<Money>,
    pub led_to: Vec<Run>,
    /// The runs that led to this one, the first of them first.
    pub led_by: Vec<LedBy>,
    /// The run read something you cannot, so what its steps put out is left out here.
    pub hidden: bool,
    /// Pass as `expect` when changing the run.
    pub at: u64,
}
/// A run in a chain of runs that started each other.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LedBy {
    pub run: String,
    /// The workflow's name.
    pub name: String,
}
/// Follows a run back to where it began (WF-13), as far as the reader can see.
fn led_by(v: &View, r: &Run) -> Result<Vec<LedBy>, Fault> {
    let mut all = Vec::new();
    let mut next = r.cause.run.clone();
    // An event that a run caused is never older than it, so this ends. The depth says when.
    while let Some(before) = next.take().filter(|_| all.len() as u64 <= rules::runs::DEPTH) {
        if let Some(b) = v.get::<Run>(&before)? {
            next = b.cause.run;
            all.push(LedBy { run: b.id, name: b.name });
        }
    }
    all.reverse();
    Ok(all)
}
impl Query for GetRun {
    fn run(v: &View, i: WhichRun) -> Result<RunDetail, Fault> {
        let r = known(v, run(v, &i.run)?)?;
        let hidden = !v.may_know_run(&r.id)?;
        let mut steps = v.list::<StepRun>(&(&r.id,), None, usize::MAX)?.items;
        for s in steps.iter_mut().filter(|_| hidden) {
            (s.output, s.each, s.note) = (Value::Null, None, String::new());
        }
        Ok(RunDetail {
            steps,
            hidden,
            definition: crate::trial::definition(v, &r)?,
            money: v.get(&format!("run:{}", r.id))?,
            led_to: all_known(v, v.by("cause", &(&r.id,), None, 100)?)?.items,
            led_by: led_by(v, &r)?,
            at: v.version(&run_subject(&r.id))?,
            run: r,
        })
    }
}

operation!(Cancel: WhichRun => Run, "runs.cancel", "Cancel run", "Stops a run. Its cleanup steps still run.");
impl Command for Cancel {
    fn run(tx: &mut Tx, i: WhichRun) -> Result<Run, Fault> {
        let r = run(tx, &i.run)?;
        may_control(tx, &r)?;
        let stopped = tx.as_system("checked above", |tx| engine::stop(tx, &r.id, "Stopped by hand."))?;
        if !stopped {
            return Err(Fault::conflict("This run has ended or is already stopping."));
        }
        run(tx, &i.run)
    }
}

operation!(PauseRun: WhichRun => Run, "runs.pause", "Pause run", "Stops a run for now. The machine of an agent in it holds still with its files for up to two hours, and the agent goes on there when the run is resumed. After that, and for every other step, what was being done starts again on a new machine.");
impl Command for PauseRun {
    fn run(tx: &mut Tx, i: WhichRun) -> Result<Run, Fault> {
        let r = run(tx, &i.run)?;
        may_control(tx, &r)?;
        let by = Some(tx.actor().author());
        if !tx.as_system("checked above", |tx| engine::pause(tx, &r.id, PauseCause::Person, by))? {
            return Err(Fault::conflict(match r.state {
                RunState::Paused => "This run is already paused by hand.",
                _ => "Only a run that is queued, running or waiting can be paused.",
            }));
        }
        run(tx, &i.run)
    }
}

operation!(Resume: WhichRun => Run, "runs.resume", "Resume run", "Lets a paused run go on from where it was. If something else keeps it paused too, it goes on once that is gone, and the answer says what it is.");
impl Command for Resume {
    fn run(tx: &mut Tx, i: WhichRun) -> Result<Run, Fault> {
        let r = run(tx, &i.run)?;
        may_control(tx, &r)?;
        let person = engine::is_by_person(tx, &tx.actor().author())?;
        let how = rules::runs::End::Wanted { person };
        tx.as_system("checked above", |tx| engine::resume(tx, &r.id, how))?.map_err(Fault::conflict)?;
        run(tx, &i.run)
    }
}

operation!(Repeat: RepeatIn => Run, "runs.rerun", "Run again", "Makes a new run like a finished one, from the start or only from what did not succeed. The first run's record does not change.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunRepeatIn")]
pub struct RepeatIn {
    pub run: String,
    /// Keep the results of the steps that succeeded.
    #[serde(default)]
    pub from_failed: bool,
    /// Go by the workflow as it is now, once someone repaired it, and not as it was then.
    #[serde(default)]
    pub changed: bool,
}
impl Command for Repeat {
    fn run(tx: &mut Tx, i: RepeatIn) -> Result<Run, Fault> {
        let old = run(tx, &i.run)?;
        if !old.state.is_final() {
            may_control(tx, &old)?;
            return Err(Fault::conflict("This run has not ended yet."));
        }
        if i.changed && (old.contents.is_some() || old.edited) {
            return Err(Fault::conflict(
                "This run was about a version of a repository, so it goes by the workflow of that time. Push a new version instead.",
            ));
        }
        repeat(tx, &old, i.from_failed, i.changed, None)
    }
}
/// Makes a run like another that has ended or was just stopped. An agent's task gets `more` at its end.
pub fn again(tx: &mut Tx, old: &Run, from_failed: bool, more: Option<&str>) -> Result<Run, Fault> {
    repeat(tx, old, from_failed, false, more)
}
fn repeat(tx: &mut Tx, old: &Run, from_failed: bool, changed: bool, more: Option<&str>) -> Result<Run, Fault> {
    may_control(tx, old)?;
    let mut inputs = old.inputs.clone();
    if let (Some(more), Some(Value::String(task))) = (more, inputs.get_mut("task")) {
        *task += &format!("\n\n{more}");
    }
    if old.trial.is_some() {
        return Err(Fault::conflict("This was a test. Test the workflow again instead."));
    }
    if old.within.is_some() {
        return Err(Fault::conflict("This helped an agent with its work. Run again what it helped with instead."));
    }
    let w = workflow(tx, &old.workflow)?;
    // A version that only a branch has was never turned on.
    if w.status != Status::On && !old.edited {
        return Err(Fault::conflict("This workflow is not on."));
    }
    let me = tx.actor().clone();
    let cause =
        Cause { repeats: Some(old.id.clone()), author: Some(me.author()), run: me.run.clone(), ..old.cause.clone() };
    let parent = me.run.as_ref().map(|r| tx.get::<Run>(r)).transpose()?.flatten();
    // What failed before has to pass now, and not only by chance (MQ-5).
    let mut cases = crate::results::failed(tx, &old.id)?;
    cases.extend(old.cases.iter().cloned());
    cases.sort();
    cases.dedup();
    // From the start, the new run reads everything again, so what came from outside and was accepted
    // since does not count against it (ACC-14). Results that it keeps do, and so do inputs, which
    // say nothing about where they come from.
    let again = !from_failed && old.inputs.is_empty() && old.cause.run.is_none();
    let accepted = match tx.service::<Repositories>() {
        Ok(r) if again => r.0.clone().was_accepted(tx, &old.cause.event)?,
        _ => false,
    };
    let s = Start {
        cases,
        inputs,
        contents: old.contents.clone(),
        // Repeating does not get around a limit the first run had.
        asked_by: old.asked_by.clone(),
        audience: old.audience.clone(),
        // What its steps read counts only where their results are kept.
        untrusted: (old.began_untrusted && !accepted)
            || (from_failed && (old.untrusted || tx.is_untrusted_run(&old.id)?))
            || tx.in_untrusted_run(),
        most: Some(old.limits.cost()),
        called: old.name.strip_prefix(&format!("{}: ", w.name)).map(str::to_owned),
        edited: old.edited,
        parent,
        ..Start::new(cause)
    };
    let new = started(tx, &w, if changed { w.version } else { old.version }, s)?;
    if from_failed {
        tx.as_system("the new run was allowed above", |tx| engine::keep_successes(tx, old, &new))?;
    }
    Ok(new)
}

operation!(RecordStep: RecordIn => Run, "runs.record_step", "Say what happened", "For a step whose result nobody knows, such as an interrupted call: records whether it was done, so the run can go on.", NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "StepRecordIn")]
pub struct RecordIn {
    pub run: String,
    /// The step's position, from `runs.get`.
    pub at: u64,
    #[serde(default)]
    pub item: u64,
    pub done: bool,
}
impl Command for RecordStep {
    fn run(tx: &mut Tx, i: RecordIn) -> Result<Run, Fault> {
        let r = run(tx, &i.run)?;
        tx.require(&r.place, Level::Write)?;
        let me = tx.actor().clone();
        if !me.in_person {
            let why = "A person has to say what happened, signed in themselves.";
            return Err(Fault::refuse(RefusalCode::NeedsPerson, why));
        }
        let known =
            tx.as_system("checked above", |tx| engine::settle_unknown(tx, &r.id, i.at, i.item, i.done, &me.member))?;
        if !known {
            return Err(Fault::conflict("The result of this step is not in doubt."));
        }
        run(tx, &i.run)
    }
}

operation!(Checks: ChecksIn => ChecksOut, "checks.list", "Checks", "Every check on one exact version of a repository, with all of its results.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChecksIn {
    pub repo: String,
    pub commit: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChecksOut {
    pub checks: Vec<Check>,
}
impl Query for Checks {
    fn run(v: &View, i: ChecksIn) -> Result<ChecksOut, Fault> {
        v.require(&Scope::repo(&i.repo), Level::Read)?;
        Ok(ChecksOut { checks: crate::checks(v, &i.repo, &i.commit)? })
    }
}

/// `org`, a team or repository, or `workflow:…`, and the place that decides who may change it.
fn budget_place(v: &View, id: &str) -> Result<Scope, Fault> {
    match id.split_once(':') {
        None if id == "org" => Ok(Scope::org()),
        // An agent is a member, and members are the organization's.
        Some(("agent", _)) => Ok(Scope::org()),
        Some(("team" | "repo", _)) => Ok(Scope(id.to_owned())),
        Some(("workflow", w)) => Ok(workflow(v, w)?.place),
        Some(("run", r)) => Ok(run(v, r)?.place),
        _ => Err(Fault::invalid("A budget belongs to `org`, team:…, repo:…, workflow:…, agent:… or run:….")),
    }
}

operation!(Budgets: BudgetIn => BudgetOut, "budgets.get", "Budget", "What a team, repository, workflow, agent, run or the organization may spend, and has spent. Amounts are in millionths of a dollar.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct BudgetIn {
    /// `org`, `team:…`, `repo:…`, `workflow:…`, `agent:…` or `run:…`.
    pub budget: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct BudgetOut {
    /// Absent when nobody set one, so there is no limit here.
    pub budget: Option<Money>,
}
impl Query for Budgets {
    fn run(v: &View, i: BudgetIn) -> Result<BudgetOut, Fault> {
        v.require(&budget_place(v, &i.budget)?, Level::Read)?;
        Ok(BudgetOut { budget: v.get::<Money>(&i.budget)?.map(|m| m.at(v.now())) })
    }
}

operation!(AllBudgets: AllBudgetsIn => Page<Money>, "budgets.list", "Budgets", "The budgets of teams, repositories, workflows and the organization that you can see. Those of single runs are on the run.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AllBudgetsIn {
    #[serde(default)]
    pub place: Option<Scope>,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for AllBudgets {
    fn run(v: &View, i: AllBudgetsIn) -> Result<Page<Money>, Fault> {
        let mut page = in_places::<Money>(v, i.place.as_ref(), i.after.as_deref())?;
        page.items = page.items.into_iter().map(|m| m.at(v.now())).collect();
        Ok(page)
    }
}

/// Whether the work of the agent that asks, or of an agent it made, may count against a budget. That
/// of a place holds everyone who works there.
fn holds_asker(v: &View, id: &str) -> Result<bool, Fault> {
    let whose = match id.split_once(':') {
        Some(("agent", a)) => a.to_owned(),
        Some(("workflow", w)) => {
            let w = workflow(v, w)?;
            w.of_agent.unwrap_or(w.owner)
        }
        _ => return Ok(true),
    };
    let me = &v.actor().member;
    v.as_system("only to refuse", |v| Ok(kernel::access::makers(v, &whose)?.contains(me)))
}

operation!(SetBudget: SetBudgetIn => Money, "budgets.set", "Set budget", "Limits what a team, repository, workflow, agent, run or the organization may spend. Work that does not fit is paused, not lost, and goes on when you raise the budget. An agent can lower a budget, and cannot raise one that its own work may count against.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetBudgetIn {
    /// `org`, `team:…`, `repo:…`, `workflow:…`, `agent:…` or `run:…`.
    pub budget: String,
    pub dollars: f64,
    /// Start again from nothing after this many days. 30 if left out. A run's budget never starts again.
    #[serde(default)]
    pub days: Option<u64>,
}
impl Command for SetBudget {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn run(tx: &mut Tx, i: SetBudgetIn) -> Result<Money, Fault> {
        let place = budget_place(tx, &i.budget)?;
        // Whoever answers for an agent can change all else about it, and so what it may spend.
        let is_person = || {
            let me = tx.actor().member.clone();
            Ok::<_, Fault>(tx.get::<Member>(&me)?.is_some_and(|m| m.is_active_person()))
        };
        let own = i.budget.starts_with("agent:") && is_person()? && crate::jumps::answers(tx, &i.budget)?;
        tx.require(&place, if own { Level::Read } else { Level::Manage })?;
        if tx.actor().run.is_some() {
            return Err(Fault::refuse(RefusalCode::Forbidden, "A run cannot change a budget. Ask a person to do it."));
        }
        if !(0.0..=1e9).contains(&i.dollars) || i.days.is_some_and(|d| d == 0 || d > 366) {
            return Err(Fault::invalid("Give a positive amount, and a period from 1 to 366 days."));
        }
        let limit = (i.dollars * 1e6).round() as u64;
        let period = (!i.budget.starts_with("run:")).then(|| i.days.unwrap_or(30) * 86_400_000);
        let fresh = Money {
            id: i.budget.clone(),
            place,
            limit,
            spent: 0,
            aside: 0,
            period,
            since: tx.now(),
            told: Told::Little,
            extra: 0,
            first: vec![],
        };
        let old = tx.get::<Money>(&i.budget)?;
        let before = old.as_ref().map(|m| budget::Allowance { limit: m.limit, period: m.period });
        let by_agent = tx.as_system("whether an agent asks", |tx| tx.get::<Member>(&tx.actor().member.clone()))?;
        let by_agent = by_agent.is_some_and(|m| m.is_agent());
        let holds = by_agent && holds_asker(tx, &i.budget)?;
        if !budget::may_change(by_agent, holds, before, budget::Allowance { limit, period }) {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "An agent cannot raise a budget that its own work may count against, or let it start again sooner. Ask a person who manages this place. You can lower it.",
            ));
        }
        // What goes first was chosen for the money that there was.
        let more = before.is_none_or(|b| b.limit < limit) || old.as_ref().is_some_and(|m| !m.first.is_empty());
        let was_up = old.as_ref().is_some_and(|m| m.told == Told::Up);
        let mut m = old.map_or(fresh, |m| m.at(tx.now()));
        (m.period, m.extra, m.first) = (period, 0, vec![]);
        m.set(m.budget().with_limit(limit));
        m.told = rules::budget::used(m.budget(), false).into();
        tx.as_system("they may set it, as checked above", |tx| tx.put(&m))?;
        tx.emit(&m.place, &format!("budget:{}", m.id), &BudgetSet { budget: m.id.clone() })?;
        if was_up {
            engine::until_renewed(tx, &m)?;
        }
        if more {
            engine::has_more(tx, &m.id)?;
        }
        Ok(m)
    }
}

/// Whether the actor decides what becomes of the money of a budget: a person who manages its place, or who
/// answers for the agent that it is for.
pub fn may_share(v: &View, m: &Money) -> Result<bool, Fault> {
    let me = v.actor().member.clone();
    let person = v.actor().run.is_none() && v.get::<Member>(&me)?.is_some_and(|m| m.is_active_person());
    Ok(person && (v.level(&m.place)? >= Level::Manage || crate::jumps::answers(v, &m.id)?))
}
operation!(LetGoOn: LetGoOnIn => Money, "budgets.let_go_on", "Let work go on", "Lets work go on that waits because a budget is used up. You can add money for this period only, and say which runs go first. Everything else then waits until those are over or the budget starts again. Call it again to choose others, or with no runs to let everything go on. Only a person does this. See budgets.waiting for what waits.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LetGoOnIn {
    /// `org`, `team:…`, `repo:…`, `workflow:…` or `agent:…`.
    pub budget: String,
    /// The runs that go first. All work goes on if left out.
    #[serde(default)]
    pub runs: Vec<String>,
    /// So much more may be spent until the budget starts again. Nothing more if left out.
    #[serde(default)]
    pub dollars: f64,
}
impl Command for LetGoOn {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn run(tx: &mut Tx, i: LetGoOnIn) -> Result<Money, Fault> {
        tx.require(&budget_place(tx, &i.budget)?, Level::Read)?;
        let m = tx.get::<Money>(&i.budget)?.ok_or_else(|| Fault::not_found("such budget"))?;
        if !may_share(tx, &m)? {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Only a person who manages this place decides what its money goes to. Ask one of them.",
            ));
        }
        if !(0.0..=1e6).contains(&i.dollars) || i.runs.len() > 100 {
            return Err(Fault::invalid("Give a positive amount, and at most 100 runs."));
        }
        if !i.runs.is_empty() && (i.budget.starts_with("agent:") || i.budget.starts_with("run:")) {
            return Err(Fault::invalid(
                "This budget is for one agent or one run, so nothing goes first. Leave out the runs.",
            ));
        }
        for id in &i.runs {
            let r = tx.get::<Run>(id)?.ok_or_else(|| Fault::not_found("such run"))?;
            if r.state.is_final() || !r.draws.contains(&m.id) {
                return Err(Fault::conflict(format!(
                    "{} is over, or does not spend from this budget. Look at budgets.waiting again.",
                    r.name
                )));
            }
        }
        let extra = (i.dollars * 1e6).round() as u64;
        let mut m = m.at(tx.now());
        m.set(m.budget().with_limit(m.limit.saturating_add(extra)));
        m.extra = m.extra.saturating_add(extra);
        m.first = i.runs.into_iter().collect::<BTreeSet<_>>().into_iter().collect();
        m.told = budget::used(m.budget(), false).into();
        tx.as_system("they may share it out, as checked above", |tx| tx.put(&m))?;
        tx.emit(&m.place, &format!("budget:{}", m.id), &BudgetShared { budget: m.id.clone() })?;
        // What waits behind the first goes on then, however much is left.
        engine::until_renewed(tx, &m)?;
        engine::has_more(tx, &m.id)?;
        Ok(m)
    }
}

operation!(StopAll: PlaceIn => Stop, "agents.stop_all", "Stop all agents", "Stops all agent activity in a place at once. Every agent run there pauses, nothing is cleaned up, and no new one starts until it is lifted. Machines are taken away with everything on them that was not pushed. To look for a moment and go on after that, use fleet.steer with a pause.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentStopIn")]
pub struct PlaceIn {
    /// `org`, a team or a repository.
    pub place: Scope,
}
/// Runs in a place, or in all of them for the organization.
fn open_runs(tx: &Tx, place: &Scope) -> Result<Vec<Run>, Fault> {
    let all = if *place == Scope::org() {
        tx.by::<Run>("open", &(), None, usize::MAX)?.items
    } else {
        tx.by::<Run>("open", &(&place.0,), None, usize::MAX)?.items
    };
    Ok(all.into_iter().filter(|r| r.has_agent).collect())
}
impl Command for StopAll {
    fn run(tx: &mut Tx, i: PlaceIn) -> Result<Stop, Fault> {
        tx.require(&i.place, Level::Manage)?;
        if let Some(s) = tx.get::<Stop>(&i.place.0)? {
            return Ok(s);
        }
        let s = Stop { place: i.place, by: tx.actor().author(), at: tx.now() };
        tx.put(&s)?;
        tx.as_system("an emergency stop covers every run in the place", |tx| {
            for r in open_runs(tx, &s.place)? {
                engine::pause(tx, &r.id, PauseCause::Emergency, Some(s.by.clone()))?;
            }
            Ok(())
        })?;
        tx.emit(&s.place, &s.place.0, &StopSet { place: s.place.clone() })?;
        Ok(s)
    }
}

operation!(Lift: LiftIn => Lifted, "agents.lift_stop", "Lift emergency stop", "Lets agents work again. Runs that were paused stay paused unless you choose to continue them all.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentStopLiftIn")]
pub struct LiftIn {
    pub place: Scope,
    /// Continue every run the stop paused.
    #[serde(default)]
    pub resume: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentStopLifted")]
pub struct Lifted {
    /// Runs that were paused by it and have not ended.
    pub runs: Vec<String>,
}
impl Command for Lift {
    fn run(tx: &mut Tx, i: LiftIn) -> Result<Lifted, Fault> {
        tx.require(&i.place, Level::Manage)?;
        if tx.actor().run.is_some() {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "A run cannot lift an emergency stop. Ask a person to do it.",
            ));
        }
        let s = tx.get::<Stop>(&i.place.0)?.ok_or_else(|| Fault::conflict("There is no emergency stop here."))?;
        tx.remove(&s)?;
        let runs = tx.as_system("an emergency stop covers every run in the place", |tx| {
            let mut runs = Vec::new();
            for r in open_runs(tx, &s.place)? {
                if engine::stop_lifted(tx, &r.id, s.at)? {
                    if i.resume {
                        engine::over(tx, &r, PauseCause::Emergency)?;
                    }
                    runs.push(r.id);
                }
            }
            Ok(runs)
        })?;
        tx.emit(&s.place, &s.place.0, &StopLifted { place: s.place.clone() })?;
        Ok(Lifted { runs })
    }
}
