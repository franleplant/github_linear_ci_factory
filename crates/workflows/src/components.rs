//! Workflows and steps that others use (WF-18). A component is a workflow that can be `called`, with its
//! inputs, outputs, versions and help. It runs as a run of its own through `workflow`. If it has a single
//! step, that step can also be put in another workflow with `uses`, where it shares the files and access
//! of that workflow. Some are built in.
//!
//! What `uses` names is copied in when a workflow is saved, for one exact version. So nobody can change
//! what someone else's workflow does, and whoever turns one on or accepts it sees everything it does.

use crate::definition::{Definition, Input, Problem, Step};
use crate::model::*;
use crate::ops::operation;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Catalog>().query::<One>()
}

/// Those that are built in, with every version there was. A version never changes: others rely on it.
const BUILT_IN: [(&str, &[&str]); 9] = [
    ("node-test", &[include_str!("../components/node-test@1.toml")]),
    ("python-test", &[include_str!("../components/python-test@1.toml")]),
    ("go-test", &[include_str!("../components/go-test@1.toml")]),
    ("rust-test", &[include_str!("../components/rust-test@1.toml")]),
    ("web-check", &[include_str!("../components/web-check@1.toml")]),
    ("shell-check", &[include_str!("../components/shell-check@1.toml")]),
    ("find-secrets", &[include_str!("../components/find-secrets@1.toml")]),
    ("open-ticket", &[include_str!("../components/open-ticket@1.toml")]),
    ("ask-to-go-on", &[include_str!("../components/ask-to-go-on@1.toml")]),
];

fn built_in(id: &str, version: Option<u64>) -> Option<(Definition, String, u64)> {
    let all = BUILT_IN.iter().find(|(name, _)| *name == id)?.1;
    let n = version.unwrap_or(all.len() as u64);
    let text = all.get(usize::try_from(n.checked_sub(1)?).ok()?)?;
    Some((crate::definition::read(text).ok()?, (*text).to_owned(), n))
}
/// A component by its name, for whoever may see it.
fn find(v: &View, id: &str, version: Option<u64>) -> Result<Option<(Definition, String, u64)>, Fault> {
    if let Some(b) = built_in(id, version) {
        return Ok(Some(b));
    }
    let Some(w) = v.get::<Workflow>(&id.to_owned())? else { return Ok(None) };
    if !matches!(w.status, Status::On | Status::Paused) || version.is_some_and(|n| n > w.version) {
        return Ok(None);
    }
    let n = version.unwrap_or(w.version);
    let found = v.get::<Version>(&(w.id, n))?;
    Ok(found.filter(|x| is_component(&x.definition)).map(|x| (x.definition, x.text, n)))
}
pub fn is_component(d: &Definition) -> bool {
    d.on.iter().any(|t| t.called)
}

/// Why its step cannot be put in another workflow, or that step.
fn single(d: &Definition) -> Result<&Step, &'static str> {
    let [s] = d.steps.as_slice() else {
        return Err("It has several steps. Run it as a whole, with workflow instead of uses.");
    };
    let placed = s.when.is_some() || s.is_many() || s.cleanup || s.check.is_some() || !s.take.is_empty();
    if placed || s.uses.is_some() || d.when.is_some() {
        return Err("Its step depends on where it is. Run it as a whole, with workflow instead of uses.");
    }
    if s.workflow.is_some() || s.preview.is_some() || s.workbench.is_some() || s.deploy.is_some() {
        return Err("Its step starts something of its own. Run it as a whole, with workflow instead of uses.");
    }
    // Inside another workflow it sees what it is given, and nothing else of that workflow.
    if crate::definition::reads(s).iter().any(|name| !["inputs", "run", "secrets"].contains(&name.as_str())) {
        return Err("Its step reads more than its inputs. Run it as a whole, with workflow instead of uses.");
    }
    Ok(s)
}

/// Puts what the steps of `d` name with `uses` in their place, and says what is wrong with that.
pub fn put_in(v: &View, d: Definition) -> Result<(Definition, Vec<Problem>), Fault> {
    let mut found = BTreeMap::new();
    for name in d.steps.iter().filter_map(|s| s.uses.as_ref()) {
        if let Some((id, n)) = parts(name) {
            found.insert(name.clone(), find(v, id, Some(n))?);
        }
    }
    let mut d = d;
    let missing = d.settle_in();
    let (d, wrong) = expand(d, |name| found.get(name).cloned().flatten().map(|f| f.0));
    Ok((d, missing.into_iter().chain(wrong).collect()))
}
/// `NAME@VERSION`
pub(crate) fn parts(name: &str) -> Option<(&str, u64)> {
    let (id, n) = name.split_once('@')?;
    n.parse().ok().filter(|n| *n > 0).map(|n| (id, n))
}
fn expand(mut d: Definition, find: impl Fn(&str) -> Option<Definition>) -> (Definition, Vec<Problem>) {
    let mut wrong = Vec::new();
    for at in 0..d.steps.len() {
        let Some(name) = d.steps[at].uses.clone() else { continue };
        let mut say = |field: &str, message: String| {
            wrong.push(Problem { line: None, step: Some(at), field: field.into(), message });
        };
        if parts(&name).is_none() {
            say("uses", "Name a component and its version, such as node-test@1.".into());
            continue;
        }
        let Some(c) = find(&name) else {
            say(
                "uses",
                format!(
                    "There is no component {name}, or you do not have access to it. The catalog lists those you can use."
                ),
            );
            continue;
        };
        let inner = match single(&c) {
            Ok(s) => s,
            Err(why) => {
                say("uses", why.into());
                continue;
            }
        };
        let own = &d.steps[at];
        let given = match given(&c.inputs, &own.with) {
            Ok(g) => g,
            Err(why) => {
                say("with", why);
                continue;
            }
        };
        let step = Step {
            // What says where it is and what follows from it is up to whoever uses it.
            id: own.id.clone(),
            name: if own.name.is_empty() { c.name.clone() } else { own.name.clone() },
            needs: own.needs.clone(),
            after: own.after,
            when: own.when.clone(),
            each: own.each.clone(),
            matrix: own.matrix.clone(),
            without: own.without.clone(),
            may_fail: own.may_fail,
            cleanup: own.cleanup,
            check: own.check.clone(),
            take: own.take.clone(),
            keep: inner.keep.iter().chain(&own.keep).cloned().collect(),
            minutes: own.minutes.or(inner.minutes),
            retries: own.retries.max(inner.retries),
            machines: own.machines.clone().or(inner.machines.clone()),
            size: if own.size == Default::default() { inner.size } else { own.size },
            uses: Some(name.clone()),
            with: given,
            // What that says is in the step already.
            environment: None,
            ..inner.clone()
        };
        let mut rest = own.clone();
        let blank = Step::default();
        (rest.id, rest.name, rest.needs, rest.after) = (blank.id, blank.name, blank.needs, blank.after);
        (rest.when, rest.each, rest.matrix, rest.without) = (blank.when, blank.each, blank.matrix, blank.without);
        (rest.may_fail, rest.cleanup, rest.check, rest.take) = (blank.may_fail, blank.cleanup, blank.check, blank.take);
        (rest.keep, rest.minutes, rest.retries, rest.machines) =
            (blank.keep, blank.minutes, blank.retries, blank.machines);
        (rest.size, rest.uses, rest.with) = (blank.size, blank.uses, blank.with);
        if rest != Step::default() {
            say(
                "uses",
                format!(
                    "{name} already says what this step does. Leave out everything else but where it is in the workflow, its limits, and what to keep and take."
                ),
            );
        }
        // It gets no access of its own: whoever turns this workflow on has to see all of it here.
        let mut add = |field: &str, all: Vec<String>, had: &BTreeSet<&str>| {
            for x in all.iter().filter(|x| !had.contains(x.as_str())) {
                say(field, format!("{name} needs {x}. Add it to {field}, so that whoever turns this on sees it."));
            }
        };
        let reach = c.may.reach.iter().filter(|h| !d.may.reach.iter().any(|r| crate::definition::reaches(r, h)));
        add("may.reach", reach.cloned().collect(), &BTreeSet::new());
        let had = d.may.secrets.iter().map(String::as_str).collect();
        add("may.secrets", c.may.secrets.clone(), &had);
        let had = d.may.prove.iter().map(String::as_str).collect();
        add("may.prove", c.may.prove.clone(), &had);
        let had = d.may.directly.iter().map(String::as_str).collect();
        add("may.directly", c.may.directly.clone(), &had);
        for (field, need, have) in [
            ("may.read", &c.may.read, &d.may.read),
            ("may.write", &c.may.write, &d.may.write),
            ("may.manage", &c.may.manage, &d.may.manage),
        ] {
            let more = d.may.write.iter().chain(&d.may.manage).filter(|_| field != "may.manage");
            let had = have.iter().chain(more).map(|s| s.0.as_str()).collect();
            add(field, need.iter().map(|s| s.0.clone()).collect(), &had);
        }
        d.steps[at] = step;
    }
    (d, wrong)
}
/// Fills in the defaults. A value with `{{ }}` is only known in a run.
fn given(
    inputs: &[Input],
    with: &BTreeMap<String, serde_json::Value>,
) -> Result<BTreeMap<String, serde_json::Value>, String> {
    let open = |v: &serde_json::Value| v.as_str().is_some_and(|s| s.contains("{{"));
    let known: Vec<Input> = inputs.iter().filter(|i| !with.get(&i.name).is_some_and(open)).cloned().collect();
    let plain = with.iter().filter(|(k, v)| !(open(v) && inputs.iter().any(|i| i.name == **k)));
    let d = Definition { inputs: known, ..Definition::default() };
    let mut all = crate::definition::inputs(&d, &plain.map(|(k, v)| (k.clone(), v.clone())).collect())?;
    all.extend(with.iter().filter(|(_, v)| open(v)).map(|(k, v)| (k.clone(), v.clone())));
    Ok(all)
}

/// The components that a workflow uses in some way, without their versions.
pub(crate) fn used(d: &Definition) -> Vec<String> {
    let names = d.steps.iter().filter_map(|s| s.uses.as_deref().and_then(parts)).map(|p| p.0.to_owned());
    let all: BTreeSet<String> =
        names.chain(d.steps.iter().filter_map(|s| s.workflow.as_ref()).map(|c| c.id.clone())).collect();
    all.into_iter().collect()
}
pub(crate) fn indexes(uses: &[String]) -> impl Iterator<Item = (&'static str, Vec<u8>)> {
    uses.iter().map(|u| index("uses", (u,)))
}

/// What the catalog shows of each.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Component {
    /// Its name if it is built in, and the workflow's identifier otherwise.
    pub id: String,
    pub name: String,
    pub about: String,
    pub built_in: bool,
    pub version: u64,
    /// Where it is kept, unless it is built in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Scope>,
    /// It can be put in another workflow as a step, with `uses`.
    pub as_step: bool,
}
fn shown(id: &str, d: &Definition, version: u64, place: Option<Scope>) -> Component {
    Component {
        id: id.to_owned(),
        name: d.name.clone(),
        about: d.about.clone(),
        built_in: place.is_none(),
        version,
        place,
        as_step: single(d).is_ok(),
    }
}

operation!(Catalog: CatalogIn => CatalogOut, "components.list", "Components", "Steps and workflows that you can use in yours: those that are built in, and those that your organization shares.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ComponentsIn")]
pub struct CatalogIn {
    /// Only those with this in their name or description.
    #[serde(default)]
    pub search: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ComponentsOut")]
pub struct CatalogOut {
    /// Your organization's first.
    pub items: Vec<Component>,
}
impl Query for Catalog {
    fn run(v: &View, i: CatalogIn) -> Result<CatalogOut, Fault> {
        let mut items = Vec::new();
        for w in v.by::<Workflow>("component", &(), None, 1000)?.items {
            if let Some((d, _, n)) = find(v, &w.id, None)? {
                items.push(shown(&w.id, &d, n, Some(w.place)));
            }
        }
        items.sort_by_key(|c| c.name.to_lowercase());
        for (id, _) in BUILT_IN {
            items.extend(built_in(id, None).map(|(d, _, n)| shown(id, &d, n, None)));
        }
        if let Some(s) = i.search.map(|s| s.to_lowercase()) {
            items.retain(|c| {
                s.split_whitespace().all(|w| format!("{} {} {}", c.id, c.name, c.about).to_lowercase().contains(w))
            });
        }
        Ok(CatalogOut { items })
    }
}

operation!(One: OneIn => ComponentPage, "components.get", "Component", "One component: how to use it, what it asks for and gives back, its text, and which workflows use it.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ComponentIn")]
pub struct OneIn {
    pub component: String,
    /// The newest if left out.
    #[serde(default)]
    pub version: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ComponentPage")]
pub struct ComponentPage {
    pub component: Component,
    pub help: String,
    pub inputs: Vec<Input>,
    /// The names of what a workflow that runs it gets back.
    pub outputs: Vec<String>,
    /// What a workflow that uses it as a step has to allow itself.
    pub needs: crate::definition::May,
    /// A step that uses it, to put in a workflow.
    pub example: String,
    /// A whole workflow with that step, to begin with.
    pub start: String,
    pub text: String,
    pub newest: u64,
    /// The workflows that you can see and that use it, in any version.
    pub used_by: Vec<ComponentUser>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ComponentUser {
    pub workflow: String,
    pub name: String,
    /// The versions of the component that its steps name. Empty if it always runs the newest.
    pub versions: Vec<u64>,
}
impl Query for One {
    fn run(v: &View, i: OneIn) -> Result<ComponentPage, Fault> {
        let missing = || Fault::not_found("such component");
        let (d, text, version) = find(v, &i.component, i.version)?.ok_or_else(missing)?;
        let (_, _, newest) = find(v, &i.component, None)?.ok_or_else(missing)?;
        let place = v.get::<Workflow>(&i.component)?.map(|w| w.place);
        let component = shown(&i.component, &d, version, place);
        let mut used_by = Vec::new();
        for w in v.by::<Workflow>("uses", &(&i.component,), None, 100)?.items {
            let d = crate::engine::version(v, &w.id, w.version)?.definition;
            let named = d.steps.iter().filter_map(|s| s.uses.as_deref().and_then(parts)).filter(|p| p.0 == i.component);
            let pinned = d
                .steps
                .iter()
                .filter_map(|s| s.workflow.as_ref())
                .filter(|c| c.id == i.component)
                .filter_map(|c| c.version);
            let versions: BTreeSet<u64> = named.map(|p| p.1).chain(pinned).collect();
            used_by.push(ComponentUser { workflow: w.id, name: w.name, versions: versions.into_iter().collect() });
        }
        let example = example(&component, &d);
        Ok(ComponentPage {
            start: start(&d, &example)?,
            example,
            component,
            help: d.help,
            inputs: d.inputs,
            outputs: d.outputs.into_keys().collect(),
            needs: d.may,
            text,
            newest,
            used_by,
        })
    }
}
fn start(d: &Definition, step: &str) -> Result<String, Fault> {
    let may = serde_json::to_value(&d.may)?;
    let may: String = may.as_object().into_iter().flatten().map(|(k, v)| format!("{k} = {v}\n")).collect();
    let may = if may.is_empty() { may } else { format!("[may]\n{may}\n") };
    let name = serde_json::to_string(&d.name)?;
    Ok(format!("name = {name}\non = [{{ by_hand = true }}]\n\n{may}{step}"))
}
fn example(c: &Component, d: &Definition) -> String {
    // Those that have to be given. The others have defaults.
    let asked: Vec<String> = d
        .inputs
        .iter()
        .filter(|i| i.default.is_none())
        .map(|i| match i.kind {
            crate::definition::InputKind::Number => format!("{} = 1", i.name),
            crate::definition::InputKind::YesNo => format!("{} = true", i.name),
            crate::definition::InputKind::Choice => {
                format!("{} = {:?}", i.name, i.options.first().map_or("", String::as_str))
            }
            crate::definition::InputKind::Text => format!("{} = \"\"", i.name),
        })
        .collect();
    let given =
        |field: &str| if asked.is_empty() { String::new() } else { format!("{field} = {{ {} }}", asked.join(", ")) };
    if c.as_step {
        let with = given("with");
        let step = if c.built_in { &c.id } else { "shared" };
        let end = if with.is_empty() { "" } else { "\n" };
        format!("[[steps]]\nid = \"{step}\"\nuses = \"{}@{}\"\n{with}{end}", c.id, c.version)
    } else {
        let inputs = given(", inputs");
        format!("[[steps]]\nid = \"go\"\nworkflow = {{ id = \"{}\", version = {}{inputs} }}\n", c.id, c.version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definition::{Known, problems, read};

    fn whole(text: &str) -> (Definition, Vec<String>) {
        let find = |name: &str| parts(name).and_then(|(id, n)| built_in(id, Some(n))).map(|b| b.0);
        let (d, mut wrong) = expand(read(text).unwrap(), find);
        let known = Known { event: &|_| true, op: &|_| true };
        wrong.extend(problems(&d, &known));
        (d, wrong.into_iter().map(|p| format!("{}: {}", p.field, p.message)).collect())
    }
    /// What is built in works in a workflow exactly as its page shows it.
    #[test]
    fn every_built_in_component_can_be_used_as_its_example_says() {
        for (id, versions) in BUILT_IN {
            for n in 1..=versions.len() as u64 {
                let (d, text, _) = built_in(id, Some(n)).unwrap();
                assert_eq!(whole(&text).1, [""; 0], "{id}");
                assert!(
                    !d.about.is_empty() && !d.help.trim().is_empty() && d.inputs.iter().all(|i| !i.about.is_empty()),
                    "{id}"
                );
                let c = shown(id, &d, n, None);
                assert!(c.as_step, "{id}");
                let (used, wrong) = whole(&start(&d, &example(&c, &d)).unwrap());
                assert_eq!(wrong, [""; 0], "{id}");
                assert_eq!(
                    (used.steps[0].kind(), used.steps[0].uses.clone()),
                    (d.steps[0].kind(), Some(format!("{id}@{n}")))
                );
            }
        }
    }
    #[test]
    fn what_a_component_needs_is_asked_of_whoever_uses_it() {
        let step = |more: &str| whole(&format!("name = 'W'\n[[steps]]\nid = 'a'\nuses = 'node-test@1'\n{more}")).1;
        assert_eq!(
            step(""),
            [
                "may.reach: node-test@1 needs registry.npmjs.org. Add it to may.reach, so that whoever turns this on sees it."
            ]
        );
        assert!(step("with = { nodes = '22' }")[0].contains("There is no input called nodes."));
        assert!(step("run = 'x'").iter().any(|p| p.contains("already says what this step does")));
        assert!(
            step("with = { node = '{{ inputs.version }}' }")
                .iter()
                .any(|p| p == "with: There is no input called version."),
            "{:?}",
            step("with = { node = '{{ inputs.version }}' }")
        );
        assert!(
            whole("name = 'W'\n[[steps]]\nid = 'a'\nuses = 'nothing@1'\n").1[0]
                .contains("There is no component nothing@1")
        );
        assert!(whole("name = 'W'\n[[steps]]\nid = 'a'\nuses = 'node-test'\n").1[0].contains("and its version"));
    }
}
