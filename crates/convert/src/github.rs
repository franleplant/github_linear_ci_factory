//! GitHub Actions. A job becomes a step, because both have one machine and one folder, and the
//! steps of a job become the parts of its command.

use crate::script::{self, After, Part, literal, quoted};
use crate::words::{self, Here};
use crate::yaml::Yaml;
use crate::{Making, Note, id, variable};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use workflows::definition::{
    self as here, CacheOf, Definition, Input, InputKind, Keep, OverlapName, Service, Step, Trigger,
};

const PULL: &str = "pull.tried";

pub fn convert(file: &str, y: &Yaml) -> (Definition, Vec<Note>) {
    let mut m = Making::default();
    m.d.name = y.get("name").text().unwrap_or(file).to_owned();
    let mut g = Github { m, y, uploads: BTreeMap::new(), gone: vec![] };
    g.triggers();
    g.around();
    g.jobs();
    g.m.fit();
    g.m.reach();
    (g.m.d, g.m.notes)
}

struct Github<'a> {
    m: Making,
    y: &'a Yaml,
    /// The jobs that keep something under a name, and the folder they keep.
    uploads: BTreeMap<String, Vec<(String, String)>>,
    /// Jobs that cannot run here at all.
    gone: Vec<String>,
}

/// A job as it takes shape.
#[derive(Default)]
struct Job {
    s: Step,
    parts: Vec<Part>,
    /// What the job can answer with, by its name there.
    outputs: Vec<(String, String)>,
    image_from: Option<String>,
}

/// Branches and tags that a trigger is for, as a condition on `what`.
fn named(what: &str, y: &Yaml, except: &Yaml) -> Option<String> {
    // `*` stops at a slash there and does not here, which only matters for names with one.
    let one = |p: &str| {
        let p = p.replace("**", "*");
        match p.contains(['*', '?']) {
            true => format!("{what} matches '{p}'"),
            false => format!("{what} == '{p}'"),
        }
    };
    let (not, yes): (Vec<String>, Vec<String>) = y.texts().into_iter().partition(|p| p.starts_with('!'));
    let mut all = Vec::new();
    if !yes.is_empty() {
        let any: Vec<String> = yes.iter().map(|p| one(p)).collect();
        all.push(if any.len() > 1 { format!("({})", any.join(" || ")) } else { any.join("") });
    }
    let not = not.iter().map(|p| p.trim_start_matches('!').to_owned()).chain(except.texts());
    all.extend(not.map(|p| format!("!({})", one(&p))));
    let odd = |p: &String| p.contains(['\'', '[', ']', '+']);
    (!all.is_empty() && !y.texts().iter().chain(&except.texts()).any(odd)).then(|| all.join(" && "))
}

impl Github<'_> {
    fn triggers(&mut self) {
        let on = self.y.get("on");
        let names: Vec<(String, Yaml)> = match on.map() {
            [] => on
                .all()
                .into_iter()
                .filter_map(|n| Some((n.text()?.to_owned(), Yaml { line: n.line, ..on.clone() })))
                .collect(),
            m => m.to_vec(),
        };
        let nothing = Yaml { line: 0, what: crate::yaml::What::Map(vec![]) };
        for (name, y) in names {
            let line = y.line;
            // From a list there is only its name.
            let y = if y.map().is_empty() && name != "schedule" { &nothing } else { &y };
            let on =
                |event: &str, when: Option<String>| Trigger { event: Some(event.into()), when, ..Trigger::default() };
            match name.as_str() {
                "push" => {
                    let (branches, tags) = (
                        named("event.data.branch", y.get("branches"), y.get("branches-ignore")),
                        named("event.data.tag", y.get("tags"), y.get("tags-ignore")),
                    );
                    let says = |a: &str, b: &str| y.has(a) || y.has(b);
                    let (of_branch, of_tag) = (says("branches", "branches-ignore"), says("tags", "tags-ignore"));
                    if of_branch && branches.is_none() || of_tag && tags.is_none() {
                        let instead = "Add a condition such as event.data.branch matches 'release/*' to the trigger.";
                        self.m.note(
                            line,
                            "push",
                            "Plumbline does not read this pattern, so it starts for all of them.",
                            instead,
                        );
                    }
                    if of_branch || !of_tag {
                        self.m.d.on.push(on("branch.moved", branches));
                    }
                    if of_tag || !of_branch {
                        self.m.d.on.push(on("tag.moved", tags));
                    }
                    self.paths(y, line, "push");
                }
                "pull_request" | "pull_request_target" => {
                    self.m.d.on.push(on(PULL, None));
                    self.paths(y, line, &name);
                    if y.has("branches") || y.has("branches-ignore") {
                        let why = "Here it runs for pull requests into every branch, because the event does not say which one it is.";
                        self.m.note(
                            line,
                            format!("{name}: branches"),
                            why,
                            "Leave the check out of the rules of branches that do not need it.",
                        );
                    }
                    let usual = ["opened", "synchronize", "reopened", "ready_for_review"];
                    let other: Vec<String> =
                        y.get("types").texts().into_iter().filter(|t| !usual.contains(&t.as_str())).collect();
                    if !other.is_empty() {
                        let why = "Here it runs when a pull request has new commits, and not for these.";
                        self.m.note(
                            line,
                            format!("types: {}", other.join(", ")),
                            why,
                            "Add a trigger for each, such as pull.closed or pull.merged.",
                        );
                    }
                }
                "schedule" => {
                    for s in y.list() {
                        let zone = s.get("timezone").text().map(Into::into);
                        let schedule = s.get("cron").text().map(Into::into);
                        self.m.d.on.push(Trigger { schedule, zone, ..Trigger::default() });
                    }
                }
                "workflow_dispatch" => {
                    self.m.d.on.push(Trigger { by_hand: true, ..Trigger::default() });
                    self.inputs(y.get("inputs"));
                }
                "workflow_call" => {
                    self.m.d.on.push(Trigger { called: true, ..Trigger::default() });
                    self.inputs(y.get("inputs"));
                    if y.has("secrets") {
                        let why = "A workflow that runs another gives it no secrets here.";
                        self.m.note(
                            line,
                            "workflow_call: secrets",
                            why,
                            "Set them where this workflow is, and name them in may.secrets.",
                        );
                    }
                    for (n, o) in y.get("outputs").map() {
                        let value = o.get("value").text().unwrap_or_default().replace("jobs.", "needs.");
                        let value = self.template(&value, o.line);
                        self.m.d.outputs.insert(id(n), value.into());
                    }
                }
                "release" => self.m.d.on.push(on("release.published", None)),
                "create" => {
                    self.m.d.on.push(on("branch.moved", Some("event.data.from == null".into())));
                    self.m.d.on.push(on("tag.moved", Some("event.data.from == null".into())));
                }
                "delete" => {
                    self.m.d.on.push(on("branch.deleted", None));
                    self.m.d.on.push(on("tag.deleted", None));
                }
                "merge_group" => {
                    let why = "The merge queue here runs the checks of a pull request by itself.";
                    self.m.note(
                        line,
                        "merge_group",
                        why,
                        "Nothing has to be done, if this workflow also runs for pull requests.",
                    );
                }
                other => {
                    let instead = "Choose the event that says the same from the list in the guide, and add it to on.";
                    self.m.note(line, other, "Nothing here starts it for that.", instead);
                }
            }
        }
    }
    fn paths(&mut self, y: &Yaml, line: usize, on: &str) {
        if y.has("paths") || y.has("paths-ignore") {
            let why = "A workflow here starts for every change. A check that did not run would hold up the merge.";
            let instead = "Name the files a step depends on in its reuse. If none of them changed, its last result is used again at once.";
            self.m.note(line, format!("{on}: paths"), why, instead);
        }
    }
    fn inputs(&mut self, y: &Yaml) {
        for (name, i) in y.map() {
            let name = id(name);
            if self.m.d.inputs.iter().any(|i| i.name == name) {
                continue;
            }
            let options = i.get("options").texts();
            let kind = match i.get("type").text() {
                Some("boolean") => InputKind::YesNo,
                Some("number") => InputKind::Number,
                Some("choice") if !options.is_empty() => InputKind::Choice,
                _ => InputKind::Text,
            };
            let mut default = i.has("default").then(|| i.get("default").json()).filter(|v| !v.is_null());
            if kind == InputKind::Text {
                default = default.map(|d| if d.is_string() { d } else { d.to_string().into() });
            }
            if default.is_none() && !i.get("required").is("true") {
                default = match kind {
                    InputKind::Text => Some("".into()),
                    InputKind::Number => Some(0.into()),
                    InputKind::YesNo => Some(false.into()),
                    InputKind::Choice => options.first().map(|o| o.as_str().into()),
                };
            }
            let options = if kind == InputKind::Choice { options } else { vec![] };
            let about = i.get("description").text().unwrap_or_default().to_owned();
            self.m.d.inputs.push(Input { name, about, kind, options, default });
        }
    }
    /// What is said once for the whole workflow.
    fn around(&mut self) {
        self.m.d.limits.overlap = OverlapName::Both;
        let c = self.y.get("concurrency");
        if !c.is_nothing() {
            let stops = !matches!(c.get("cancel-in-progress").text(), None | Some("false"));
            self.m.d.limits.overlap = if stops { OverlapName::CancelOlder } else { OverlapName::Wait };
            let group = c.get("group").text().or(c.text()).unwrap_or_default().to_owned();
            let ordinary = ["github.ref", "github.head_ref", "github.event.pull_request.number"];
            if !ordinary.iter().any(|o| group.contains(o)) {
                let why = "Here, runs about the same branch or pull request count as the same.";
                self.m.note(
                    c.line,
                    format!("group: {group}"),
                    why,
                    "Set subject to the same text for all of them if every run has to wait for the one before.",
                );
            }
        }
        let p = self.y.get("permissions");
        self.permissions(p);
    }
    fn permissions(&mut self, p: &Yaml) {
        let writes: Vec<&str> = match p.text() {
            Some("write-all") => vec!["write-all"],
            _ => p.map().iter().filter(|(_, v)| v.is("write")).map(|(k, _)| k.as_str()).collect(),
        };
        if writes.contains(&"id-token") {
            let why = "A step proves who it is to services that the workflow names, and finds each proof in a file.";
            self.m.note(p.line, "id-token: write", why, "Add the service to may.prove, and prove = { VARIABLE = \"service\" } to the step. Then tell the service to trust this workflow.");
        }
        let writes: Vec<&str> = writes.into_iter().filter(|w| *w != "id-token").collect();
        if !writes.is_empty() {
            let why = "It may only read until you say what it can change.";
            self.m.note(
                p.line,
                format!("write: {}", writes.join(", ")),
                why,
                "Add this repository to may.write, as `repo:` and its identifier.",
            );
        }
    }

    fn jobs(&mut self) {
        let jobs = self.y.get("jobs");
        let checked = self.m.d.on.iter().any(|t| matches!(t.event.as_deref(), Some(PULL | "branch.moved")));
        // First what they keep, because others take it by its name.
        for (name, j) in jobs.map() {
            for s in j.get("steps").list().iter().filter(|s| uses(s).0 == "actions/upload-artifact") {
                let with = s.get("with");
                let called = with.get("name").text().unwrap_or("artifact").to_owned();
                let path = with.get("path").text().unwrap_or_default().trim().to_owned();
                self.uploads.entry(called).or_default().push((id(name), path));
            }
            let on = j.get("runs-on").texts().join(" ").to_lowercase();
            if on.contains("macos") || on.contains("windows") {
                self.gone.push(name.clone());
                let instead = "Attach such a machine, write a step for it with machines, and name its kind in may.directly. Or keep it in GitHub Actions and report its result with checks.report.";
                self.m.note(
                    j.get("runs-on").line,
                    format!("{name}: runs-on: {on}"),
                    "There are no containers on macOS and Windows, so a person has to allow it, and this job is left out.",
                    instead,
                );
            }
        }
        for (name, j) in jobs.map() {
            if !self.gone.contains(name) {
                let mut step = self.job(name, j);
                if checked && step.run.is_some() {
                    step.check = Some(j.get("name").text().filter(|n| !n.contains("${{")).unwrap_or(name).to_owned());
                }
                self.m.d.steps.push(step);
            }
        }
        // Two jobs can have the same name, and two checks cannot.
        let mut seen = std::collections::BTreeSet::new();
        for s in &mut self.m.d.steps {
            if s.check.as_ref().is_some_and(|c| !seen.insert(c.clone())) {
                s.check = Some(s.id.clone());
            }
        }
    }

    fn job(&mut self, name: &str, y: &Yaml) -> Step {
        let mut j = Job::default();
        j.s.id = id(name);
        if let Some(n) = y.get("name").text() {
            j.s.name = self.template(n, y.get("name").line);
        }
        let needs = y.get("needs").texts();
        let (gone, needs): (Vec<String>, Vec<String>) = needs.into_iter().partition(|n| self.gone.contains(n));
        if !gone.is_empty() {
            let why = "It waited for a job that is left out, and does not any more.";
            self.m.note(
                y.get("needs").line,
                format!("needs: {}", gone.join(", ")),
                why,
                "Make sure that it does not run too early.",
            );
        }
        j.s.needs = Some(needs.iter().map(|n| id(n)).collect());
        if y.has("if") {
            self.job_condition(&mut j.s, y.get("if"));
        }
        j.s.minutes = Making::minutes(y.get("timeout-minutes").number()).or(Some(60));
        j.s.may_fail = y.get("continue-on-error").is("true");
        self.permissions(y.get("permissions"));
        self.machine(name, &mut j, y);
        self.matrix(&mut j.s, y.get("strategy"));
        if y.has("environment") {
            let e = y.get("environment");
            let part = format!("environment: {}", e.text().or(e.get("name").text()).unwrap_or_default());
            let why = "If someone had to approve before this ran, nobody has to now.";
            self.m.note(
                e.line,
                part,
                why,
                "Put a step before it that asks: ask = { question = \"Deploy?\", options = [\"Yes\", \"No\"] }.",
            );
        }
        if y.has("uses") {
            let u = y.get("uses");
            let why = "It is another workflow, which has to be here first.";
            let instead = "Convert that one, then replace this step's run with workflow = { id = \"its identifier\", inputs = {} }.";
            self.m.note(u.line, format!("uses: {}", u.text().unwrap_or_default()), why, instead);
            j.s.run = Some(missing(&format!("run the workflow {} here", u.text().unwrap_or_default())));
            return j.s;
        }
        for (k, v) in self.y.get("env").map().iter().chain(y.get("env").map()) {
            let text = v.text().unwrap_or_default().to_owned();
            self.env(&mut j, k, &text, v.line);
        }
        for (n, s) in y.get("steps").list().iter().enumerate() {
            self.step(name, &mut j, n, s, y);
        }
        for (n, o) in y.get("outputs").map() {
            let value = self.fill(&mut j.s, o.text().unwrap_or_default(), o.line, true);
            j.outputs.push((n.clone(), value));
        }
        let run = script::write(&j.parts, &j.outputs);
        self.defaults(&mut j.s, &run, y.line);
        let made = |n: &str| run.contains(&format!("${{{n}")) || run.contains(&format!("${n}"));
        let mut before = String::new();
        for (n, v) in [
            ("GITHUB_SHA", "$COMMIT"),
            ("GITHUB_WORKSPACE", "$PWD"),
            ("GITHUB_RUN_ID", "$RUN_ID"),
            ("GITHUB_RUN_NUMBER", "$RUN_ID"),
            ("GITHUB_ACTIONS", "true"),
            ("RUNNER_TEMP", "/tmp"),
            ("RUNNER_OS", "Linux"),
        ] {
            if made(n) {
                before.push_str(&format!("export {n}=\"{v}\"\n"));
            }
        }
        j.s.run = Some(if run.trim().is_empty() { "true".into() } else { before + &run });
        j.s
    }
    /// Variables that are always set there.
    fn defaults(&mut self, s: &mut Step, run: &str, line: usize) {
        let made = |n: &str| run.contains(&format!("${{{n}")) || run.contains(&format!("${n}"));
        for (n, v) in [
            ("GITHUB_REF_NAME", "{{ event.data.branch }}"),
            ("GITHUB_REF", "refs/heads/{{ event.data.branch }}"),
            ("GITHUB_ACTOR", "{{ event.actor }}"),
        ] {
            if made(n) && !s.env.contains_key(n) {
                s.env.insert(n.into(), v.into());
            }
        }
        for n in [
            "GITHUB_REPOSITORY",
            "GITHUB_HEAD_REF",
            "GITHUB_BASE_REF",
            "GITHUB_EVENT_PATH",
            "GITHUB_EVENT_NAME",
            "GITHUB_API_URL",
            "GITHUB_SERVER_URL",
            "GITHUB_TOKEN",
        ] {
            if made(n) && !s.env.contains_key(n) && !run.contains(&format!("export {n}=")) {
                self.m.note(
                    line,
                    format!("${n}"),
                    "GitHub sets this variable, and Plumbline has none like it.",
                    "Set it in the step's env, or change the command.",
                );
            }
        }
    }
    fn job_condition(&mut self, s: &mut Step, y: &Yaml) {
        let text = y.text().unwrap_or_default();
        let read = words::read(text).and_then(words::apart);
        let made = read.and_then(|(after, rest)| match rest.as_ref().map(words::condition) {
            None => Some((after, None)),
            Some(Some(c)) => Some((after, Some(c))),
            Some(None) => None,
        });
        match made {
            Some((after, when)) => {
                s.after = match after {
                    words::After::Success => here::After::Success,
                    words::After::Failure => here::After::Failure,
                    words::After::Always => here::After::Any,
                };
                s.when = when;
            }
            None => {
                s.when = Some("false".into());
                let why = "Plumbline does not understand this condition, so this never runs for now.";
                self.m.note(y.line, format!("if: {text}"), why, "Write what it means in the step's when.");
            }
        }
    }
    fn machine(&mut self, name: &str, j: &mut Job, y: &Yaml) {
        let on = y.get("runs-on");
        let labels = on.texts();
        let known = |l: &String| l.starts_with("ubuntu") || l.starts_with("${{ matrix.") || l == "linux" || l == "x64";
        if !on.map().is_empty() || labels.iter().any(|l| !known(l)) {
            let what = if labels.is_empty() {
                on.get("group").text().unwrap_or("group").to_owned()
            } else {
                labels.join(", ")
            };
            let why = "It ran on machines of your own, or on larger ones.";
            self.m.note(
                on.line,
                format!("{name}: runs-on: {what}"),
                why,
                "Set size to medium or large, or machines to the group of machines you added here.",
            );
        }
        let c = y.get("container");
        if let Some(i) = c.text().or(c.get("image").text()) {
            j.s.image = Some(self.template(i, c.line));
            j.image_from = Some("container".into());
        }
        for (k, v) in c.get("env").map() {
            let text = v.text().unwrap_or_default().to_owned();
            self.env(j, k, &text, v.line);
        }
        for what in ["credentials", "options", "volumes"].into_iter().filter(|w| c.has(w)) {
            let instead = if what == "credentials" {
                "Use an image that anyone can fetch, or one from a registry that the machines can use."
            } else {
                "Leave it out, or do it in the command."
            };
            self.m.note(c.get(what).line, format!("container: {what}"), "A step only names its image.", instead);
        }
        for (n, v) in y.get("services").map() {
            let env = v
                .get("env")
                .map()
                .iter()
                .map(|(k, v)| (k.clone(), v.text().unwrap_or_default().to_owned()))
                .collect::<Vec<_>>();
            let env: BTreeMap<String, String> = env.into_iter().map(|(k, t)| (k, self.template(&t, v.line))).collect();
            let ports = v.get("ports").texts();
            let split = |p: &String| p.split_once(':').map_or((p.clone(), p.clone()), |(a, b)| (a.into(), b.into()));
            let first = ports.first().map(split);
            let port = first.as_ref().and_then(|(_, p)| p.trim_end_matches("/tcp").parse().ok());
            if first.as_ref().is_some_and(|(a, b)| a != b) {
                self.m.note(
                    v.line,
                    format!("{n}: ports"),
                    "A service is reached at its own port here.",
                    "Change the port in the command.",
                );
            }
            let image = self.template(v.get("image").text().unwrap_or_default(), v.line);
            let usual = |i: &str| match i.split([':', '@']).next()?.rsplit('/').next()? {
                "postgres" | "postgis" => Some(5432),
                "mysql" | "mariadb" => Some(3306),
                "redis" | "valkey" => Some(6379),
                "mongo" => Some(27017),
                "elasticsearch" | "opensearch" => Some(9200),
                "rabbitmq" => Some(5672),
                _ => None,
            };
            let port = port.or_else(|| usual(&image)).unwrap_or_else(|| {
                self.m.note(
                    v.line,
                    format!("services: {n}"),
                    "It does not say on which port it answers.",
                    "Set its port, which is 80 for now.",
                );
                80
            });
            if j.s.image.is_some() {
                self.m.note(
                    v.line,
                    format!("services: {n}"),
                    "A service is at localhost here, also for a job in a container.",
                    format!("Replace the host {n} with localhost in the commands."),
                );
            }
            j.s.services.push(Service { image, env, port, ..Service::default() });
        }
    }
    fn matrix(&mut self, s: &mut Step, y: &Yaml) {
        let m = y.get("matrix");
        if m.is_nothing() {
            return;
        }
        if m.text().is_some() || m.map().iter().any(|(_, v)| v.text().is_some_and(|t| t.contains("${{"))) {
            s.when = Some("false".into());
            let why = "Its settings are worked out while it runs, so this never runs for now.";
            self.m.note(
                m.line,
                "matrix",
                why,
                "Write the settings in matrix, or give each the output of an earlier step that is a list.",
            );
            return;
        }
        let mut all: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for (k, v) in m.map().iter().filter(|(k, _)| k != "include" && k != "exclude") {
            all.insert(k.clone(), v.list().iter().map(Yaml::json).collect());
        }
        // Systems that machines here do not have.
        for values in all.values_mut() {
            let elsewhere =
                |v: &Value| v.as_str().is_some_and(|s| s.starts_with("macos-") || s.starts_with("windows-"));
            if values.iter().any(elsewhere) {
                let names: Vec<String> =
                    values.iter().filter(|v| elsewhere(v)).filter_map(|v| v.as_str().map(Into::into)).collect();
                values.retain(|v| !elsewhere(v));
                self.m.note(
                    m.line,
                    names.join(", "),
                    "There are no containers on macOS and Windows, so a person has to allow it, and these are left out.",
                    "Attach such a machine, write a step for it with machines, and name its kind in may.directly. Or keep it in GitHub Actions and report its result with checks.report.",
                );
            }
        }
        all.retain(|_, v| !v.is_empty());
        let without: Vec<BTreeMap<String, Value>> = m
            .get("exclude")
            .list()
            .iter()
            .map(|e| e.map().iter().map(|(k, v)| (k.clone(), v.json())).collect())
            .collect();
        let include = m.get("include").list();
        if include.is_empty() {
            (s.matrix, s.without) = (all, without);
            s.without.retain(|w| w.iter().all(|(k, v)| s.matrix.get(k).is_some_and(|all| all.contains(v))));
        } else {
            // Others are added to it, or more is said about some of them, so each is written out.
            let whole = Step { matrix: all.clone(), without, ..Step::default() };
            let mut each: Vec<Map<String, Value>> = match all.is_empty() {
                true => vec![],
                false => whole.combinations().into_iter().filter_map(|v| v.as_object().cloned()).collect(),
            };
            let first = each.len();
            for i in include {
                let i: Map<String, Value> = i.map().iter().map(|(k, v)| (k.clone(), v.json())).collect();
                let fits = |e: &Map<String, Value>| all.keys().all(|k| i.get(k).is_none_or(|v| e.get(k) == Some(v)));
                let mut some = false;
                for e in each.iter_mut().take(first).filter(|e| fits(e)) {
                    e.extend(i.clone());
                    some = true;
                }
                if !some {
                    each.push(i);
                }
            }
            s.each = Some(each.into_iter().map(Value::Object).collect());
        }
        if y.has("max-parallel") {
            self.m.note(
                y.line,
                "max-parallel",
                "All of them start as soon as there are machines.",
                "Use fewer machines for this repository if that is too many at once.",
            );
        }
    }

    /// A value for the commands of a job. What only the machine knows is set there.
    fn env(&mut self, j: &mut Job, name: &str, text: &str, line: usize) {
        let mut plain = true;
        for p in words::pieces(text) {
            if let Err(e) = p {
                let found =
                    words::read(e).and_then(|e| if let words::Expr::Path(p) = e { words::here(&p) } else { None });
                plain &= matches!(found, Some(Here::Known(_) | Here::Fixed(_)));
            }
        }
        if plain {
            let v = self.template(text, line);
            j.s.env.insert(name.into(), v);
            return;
        }
        let v = self.fill(&mut j.s, text, line, true);
        // A secret already has that name.
        if v != format!("${{{name}}}") {
            j.parts.push(Part { run: format!("export {name}=\"{v}\""), lasts: true, ..Part::default() });
        }
    }
    /// Text that Plumbline fills in: `{{ }}` instead of `${{ }}`.
    fn template(&mut self, text: &str, line: usize) -> String {
        let mut out = String::new();
        for p in words::pieces(text) {
            match p {
                Ok(t) => out.push_str(t),
                Err(e) => {
                    let found = match words::read(e) {
                        Some(words::Expr::Path(p)) if p == ["github", "ref"] => {
                            Some("refs/heads/{{ event.data.branch }}".into())
                        }
                        Some(words::Expr::Path(p)) => match words::here(&p) {
                            Some(Here::Known(k)) => Some(format!("{{{{ {k} }}}}")),
                            Some(Here::Fixed(f)) => Some(f),
                            _ => None,
                        },
                        _ => None,
                    };
                    out.push_str(&found.unwrap_or_else(|| {
                        self.m.note(
                            line,
                            format!("${{{{ {e} }}}}"),
                            "Plumbline has no such value here.",
                            "Write what belongs there in its place.",
                        );
                        "MISSING".into()
                    }));
                }
            }
        }
        out
    }
    /// Text for the shell. Every value comes through a variable, so that nothing in it is ever read
    /// as a command. `inside` double quotes, the rest of the text has to be kept as it is.
    fn fill(&mut self, s: &mut Step, text: &str, line: usize, inside: bool) -> String {
        let mut out = String::new();
        for p in words::pieces(text) {
            let e = match p {
                Ok(t) => {
                    out.push_str(&if inside { quoted(t) } else { t.to_owned() });
                    continue;
                }
                Err(e) => e,
            };
            let single = out.rsplit('\n').next().is_some_and(|l| l.matches('\'').count() % 2 == 1);
            if single && !inside {
                self.m.note(
                    line,
                    format!("${{{{ {e} }}}}"),
                    "It stands between single quotes, where the shell does not fill in values.",
                    "Use double quotes around it.",
                );
            }
            let read = words::read(e);
            let found = match &read {
                Some(words::Expr::Path(p)) if *p == ["github", "ref"] => {
                    s.env.insert("GITHUB_REF".into(), "refs/heads/{{ event.data.branch }}".into());
                    Some("${GITHUB_REF}".to_owned())
                }
                Some(words::Expr::Path(p)) => match words::here(p) {
                    Some(Here::Known(k)) => {
                        let all: Vec<&str> =
                            p.iter().map(String::as_str).filter(|x| *x != "github" && *x != "outputs").collect();
                        let n = variable(&all);
                        s.env.insert(n.clone(), format!("{{{{ {k} }}}}"));
                        Some(format!("${{{n}}}"))
                    }
                    Some(Here::Variable(v)) => Some(format!("${{{v}}}")),
                    Some(Here::Secret(n)) => {
                        self.m.secret(s, &n);
                        Some(format!("${{{n}}}"))
                    }
                    Some(Here::Fixed(f)) => Some(f),
                    None => None,
                },
                Some(e) => words::condition(e).map(|c| {
                    let n = format!("VALUE_{}", s.env.len() + 1);
                    s.env.insert(n.clone(), format!("{{{{ {c} }}}}"));
                    format!("${{{n}}}")
                }),
                None => None,
            };
            out.push_str(&found.unwrap_or_else(|| {
                let mut instead = "Write what belongs there. The step stops at this place until you do.";
                if e.starts_with("vars.") {
                    instead = "Set it in the step's env. The step stops at this place until you do.";
                }
                self.m.note(line, format!("${{{{ {e} }}}}"), "Plumbline has no such value.", instead);
                let clean: String = e.chars().filter(|c| c.is_ascii_alphanumeric() || " ._-".contains(*c)).collect();
                format!("${{MISSING:?write what {clean} was}}")
            }));
        }
        out
    }

    fn step(&mut self, job: &str, j: &mut Job, n: usize, y: &Yaml, of: &Yaml) {
        let line = y.line;
        let mut part = Part {
            title: y.get("name").text().unwrap_or_default().to_owned(),
            id: y.get("id").text().map(Into::into),
            ..Part::default()
        };
        part.may_fail = y.get("continue-on-error").is("true");
        if y.has("if") && !self.condition(j, &mut part, y.get("if")) {
            return;
        }
        for (k, v) in y.get("env").map() {
            let v = self.fill(&mut j.s, v.text().unwrap_or_default(), v.line, true);
            if v != format!("${{{k}}}") {
                part.env.push((k.clone(), v));
            }
        }
        if let Some(run) = y.get("run").text() {
            let default = |what: &str| {
                let own = y.get(what).text().or(of.get("defaults").get("run").get(what).text());
                own.or(self.y.get("defaults").get("run").get(what).text()).map(ToOwned::to_owned)
            };
            let (folder, shell) = (default("working-directory"), default("shell"));
            let run = self.fill(&mut j.s, run, y.get("run").line, false);
            if run.contains("<<") && (run.contains("GITHUB_ENV") || run.contains("GITHUB_OUTPUT")) {
                self.m.note(
                    line,
                    "GITHUB_OUTPUT with <<",
                    "Only values of one line are passed on between the parts of a step.",
                    "Keep longer ones in a file.",
                );
            }
            part.folder = folder.map(|f| self.fill(&mut j.s, &f, line, true));
            part.run = match shell.as_deref() {
                None | Some("bash" | "sh" | "bash -e {0}") => run,
                Some("python") => format!("python3 - <<'PYTHON'\n{}\nPYTHON", run.trim_end()),
                Some(other) => {
                    self.m.note(
                        line,
                        format!("shell: {other}"),
                        "Commands here are read by bash.",
                        "Write the command for bash.",
                    );
                    missing(&format!("write the command for bash instead of {other}"))
                }
            };
            if run_docker(&part.run) {
                self.m.note(line, "docker", "A step runs in a container of its own and has no Docker inside.", "Build images with a program that needs none, such as buildah or kaniko, or start a database as a service of the step.");
            }
            j.parts.push(part);
            return;
        }
        let (action, version) = uses(y);
        if action.is_empty() {
            return;
        }
        if part.title.is_empty() {
            part.title = format!("{action}{}", if version.is_empty() { String::new() } else { format!("@{version}") });
        }
        self.action(job, j, part, &action, y, n);
    }
    /// Whether anything is left to do.
    fn condition(&mut self, j: &mut Job, part: &mut Part, y: &Yaml) -> bool {
        let text = y.text().unwrap_or_default();
        let Some((after, rest)) = words::read(text).and_then(words::apart) else {
            return self.unread(part, y, text);
        };
        part.after = match after {
            words::After::Success => After::Success,
            words::After::Failure => After::Failure,
            words::After::Always => After::Always,
        };
        let Some(rest) = rest else { return true };
        // What only this machine knows is asked of the shell.
        if let words::Expr::Two(op @ ("==" | "!="), a, b) = &rest
            && let (words::Expr::Path(p), words::Expr::Value(v)) = (&**a, &**b)
            && let Some(Here::Variable(n)) = words::here(p)
        {
            let v = v.as_str().map_or_else(|| v.to_string(), Into::into);
            let op = if *op == "==" { "=" } else { "!=" };
            part.only_if = Some(format!("[ \"${{{n}:-}}\" {op} {} ]", literal(&v)));
            return true;
        }
        let Some(c) = words::condition(&rest) else { return self.unread(part, y, text) };
        let n = format!("IF_{}", j.s.env.len() + 1);
        j.s.env.insert(n.clone(), format!("{{{{ {c} }}}}"));
        // Nothing, no, zero and an empty text do not count there either.
        part.only_if = Some(format!("case \"${n}\" in ''|false|0|null) false ;; esac"));
        true
    }
    fn unread(&mut self, part: &mut Part, y: &Yaml, text: &str) -> bool {
        let why = "Plumbline does not understand this condition, so this part never runs for now.";
        self.m.note(y.line, format!("if: {text}"), why, "Write what it means in place of false in the command.");
        part.only_if = Some("false".into());
        true
    }

    fn action(&mut self, job: &str, j: &mut Job, mut part: Part, action: &str, y: &Yaml, _n: usize) {
        let with = y.get("with");
        let line = y.line;
        let arg = |n: &str| with.get(n).text().map(ToOwned::to_owned);
        // Programs that there have a program to install them have an image here.
        let language = match action {
            "actions/setup-node" => Some(("node-version", "node", "22")),
            "actions/setup-python" => Some(("python-version", "python", "3")),
            "actions/setup-go" => Some(("go-version", "golang", "1")),
            "actions/setup-java" => Some(("java-version", "eclipse-temurin", "21")),
            "ruby/setup-ruby" => Some(("ruby-version", "ruby", "3")),
            "dtolnay/rust-toolchain" | "actions-rs/toolchain" | "actions-rust-lang/setup-rust-toolchain" => {
                Some(("toolchain", "rust", "1"))
            }
            "shivammathur/setup-php" => Some(("php-version", "php", "8")),
            "denoland/setup-deno" => Some(("deno-version", "denoland/deno", "latest")),
            "oven-sh/setup-bun" => Some(("bun-version", "oven/bun", "latest")),
            "actions/setup-dotnet" => Some(("dotnet-version", "mcr.microsoft.com/dotnet/sdk", "8.0")),
            _ => None,
        };
        if let Some((key, image, usual)) = language {
            let said = arg(key).or_else(|| {
                (image == "rust").then(|| uses(y).1).filter(|v| v.starts_with(|c: char| c.is_ascii_digit()))
            });
            let lines: Vec<String> =
                said.iter().flat_map(|s| s.lines()).map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect();
            if lines.len() > 1 {
                self.m.note(
                    line,
                    format!("{key}: {}", lines.join(", ")),
                    "A step has one image, so only the first is there.",
                    "Make a matrix with one image for each version.",
                );
            }
            let version = match lines.first() {
                Some(v) if v.contains("${{") => self.template(v, line),
                Some(v) => {
                    let v = v
                        .trim_start_matches(['v', '^', '~', '=', '>', ' '])
                        .trim_end_matches(".x")
                        .trim_end_matches("-dev");
                    let v = v.trim_end_matches("/*").to_owned();
                    if matches!(v.as_str(), "stable" | "oldstable" | "node" | "x" | "nightly" | "beta") {
                        usual.into()
                    } else {
                        v
                    }
                }
                None => {
                    let file = arg(&format!("{key}-file"));
                    let part = file.map_or_else(|| action.to_owned(), |f| format!("{key}-file: {f}"));
                    self.m.note(
                        line,
                        part,
                        format!("The version is not written here, so it is {usual}."),
                        "Set the version in the step's image.",
                    );
                    usual.into()
                }
            };
            match &j.image_from {
                None => {
                    j.s.image = Some(format!("{image}:{version}"));
                    j.image_from = Some(action.into());
                }
                Some(first) => self.m.note(
                    line,
                    action,
                    format!("A step has one image, and that already comes from {first}."),
                    "Use an image that has both, or install this one in the command.",
                ),
            }
            for (name, paths, key) in kept_by(action, arg("cache").as_deref()) {
                cache(&mut j.s, name, paths, &[key]);
            }
            return;
        }
        match action {
            "actions/checkout" => {
                for (k, instead) in [
                    ("repository", "Clone it in the command, with a key if it is private."),
                    ("ref", "Fetch and check out what you need in the command."),
                    ("submodules", "Run git submodule update --init in the command."),
                    ("lfs", "Run git lfs pull in the command."),
                ] {
                    if arg(k).is_some_and(|v| v != "false") {
                        self.m.note(
                            line,
                            format!("checkout: {k}"),
                            "A step starts with the commit that the run is about, and nothing else.",
                            instead,
                        );
                    }
                }
                if arg("fetch-depth").is_some_and(|d| d == "0") {
                    part.title = "Fetch all of history".into();
                    part.run = "git fetch --quiet --unshallow --tags origin".into();
                    j.parts.push(part);
                }
            }
            "actions/cache" | "actions/cache/restore" => {
                let paths: Vec<String> = arg("path")
                    .iter()
                    .flat_map(|p| p.lines())
                    .map(|p| p.trim().replace('~', "/root"))
                    .filter(|p| !p.is_empty())
                    .collect();
                let key = arg("key").unwrap_or_default();
                let files: Vec<&str> = key
                    .split('\'')
                    .skip(1)
                    .step_by(2)
                    .filter(|_| key.contains("hashFiles"))
                    .filter(|f| f.contains(['.', '/', '*']))
                    .collect();
                let name = id(paths
                    .first()
                    .and_then(|p| p.trim_end_matches('/').rsplit('/').next())
                    .unwrap_or("cache")
                    .trim_start_matches('.'));
                let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
                cache(&mut j.s, &name, &paths, &files);
            }
            "actions/cache/save" => {}
            "Swatinem/rust-cache" => {
                cache(&mut j.s, "cargo", &["/usr/local/cargo/registry", "target"], &["Cargo.lock"])
            }
            "gradle/actions/setup-gradle" | "gradle/gradle-build-action" => {
                cache(&mut j.s, "gradle", &["/root/.gradle/caches"], &["**/*.gradle*"])
            }
            "actions/upload-artifact" => {
                let days = arg("retention-days").and_then(|d| d.parse().ok());
                for path in arg("path").iter().flat_map(|p| p.lines()).map(str::trim).filter(|p| !p.is_empty()) {
                    let whole = path.trim_start_matches("./").trim_end_matches('/');
                    if path.starts_with('!')
                        || path.starts_with(['/', '~'])
                        || path.contains("..")
                        || path.contains("${{")
                    {
                        self.m.note(
                            line,
                            format!("path: {path}"),
                            "Only files in the step's own folder can be kept, and by a fixed name.",
                            "Copy them to a folder of their own first, and keep that.",
                        );
                        continue;
                    }
                    let last = whole.rsplit('/').next().unwrap_or_default();
                    // Without a dot or a star it is most likely a folder.
                    let path = if last.contains(['.', '*']) { whole.to_owned() } else { format!("{whole}/**") };
                    j.s.keep.push(Keep { path, days, format: result(whole), about: None });
                }
            }
            "actions/download-artifact" => self.download(j, part, with, line),
            "pnpm/action-setup" => {
                part.run = "corepack enable".into();
                j.parts.push(part);
            }
            "astral-sh/setup-uv" => {
                part.run = "pip install uv".into();
                j.parts.push(part);
            }
            "codecov/codecov-action"
            | "coverallsapp/github-action"
            | "codecov/test-results-action"
            | "dorny/test-reporter"
            | "mikepenz/action-junit-report"
            | "EnricoMi/publish-unit-test-result-action" => {
                let instead = "Keep the file with its format, such as keep = [{ path = \"lcov.info\", format = \"lcov\" }], and Plumbline shows it.";
                self.m.note(line, action, "Plumbline reads test results and coverage itself.", instead);
            }
            _ => {
                let (why, instead) = advice(action);
                self.m.note(line, format!("{job}: uses: {action}"), why, instead);
                part.run = missing(&format!("do what {action} did"));
                j.parts.push(part);
            }
        }
    }
    fn download(&mut self, j: &mut Job, mut part: Part, with: &Yaml, line: usize) {
        let name = with.get("name").text().map(ToOwned::to_owned);
        let mut from: Vec<(String, String)> = match &name {
            Some(n) => self.uploads.get(n).cloned().unwrap_or_default(),
            None => self.uploads.values().flatten().cloned().collect(),
        };
        from.retain(|(job, _)| j.s.needs.iter().flatten().any(|n| n == job));
        if from.is_empty() {
            let what = name.unwrap_or_else(|| "download-artifact".into());
            self.m.note(
                line,
                format!("download: {what}"),
                "No earlier step that this one needs keeps it.",
                "Name the step that makes it in needs and in take.",
            );
            part.run = missing(&format!("take {what} from the step that makes it"));
            j.parts.push(part);
            return;
        }
        for (job, _) in &from {
            if !j.s.take.contains(job) {
                j.s.take.push(job.clone());
            }
        }
        // There, what was kept starts at its own folder. Here it is where it was.
        let into = with.get("path").text().unwrap_or(".").trim_start_matches("./").trim_end_matches('/').to_owned();
        let [(_, path)] = &from[..] else { return };
        let was =
            path.lines().next().unwrap_or_default().trim().trim_start_matches("./").trim_end_matches('/').to_owned();
        if path.lines().count() == 1 && !was.contains(['*', '$']) && !into.contains('$') && was != into {
            let (was, into) = (literal(&was), literal(if into.is_empty() { "." } else { &into }));
            part.run =
                format!("mkdir -p {into}\nif [ -d {was} ]; then cp -a {was}/. {into}/; else cp -a {was} {into}/; fi");
            j.parts.push(part);
        }
    }
}

/// `actions/checkout` and what comes after the @.
fn uses(y: &Yaml) -> (String, String) {
    let u = y.get("uses").text().unwrap_or_default();
    let (a, v) = u.split_once('@').unwrap_or((u, ""));
    (a.to_owned(), v.to_owned())
}
/// A command that fails, so that a check cannot pass without what is missing.
fn missing(what: &str) -> String {
    format!("echo {} >&2\nexit 1", literal(&format!("Not converted: {what}, or take this out.")))
}
fn run_docker(run: &str) -> bool {
    run.lines().any(|l| l.trim_start().starts_with("docker ") || l.trim_start().starts_with("docker-compose "))
}
fn result(path: &str) -> Option<String> {
    let p = path.to_lowercase();
    let found = if p.ends_with("lcov.info") {
        "lcov"
    } else if p.ends_with(".xml") && (p.contains("junit") || p.contains("test") || p.contains("report")) {
        "junit"
    } else {
        return None;
    };
    Some(found.into())
}
fn cache(s: &mut Step, name: &str, paths: &[&str], key: &[&str]) {
    if paths.is_empty() || s.cache.iter().any(|c| c.name == name) {
        return;
    }
    let all = |l: &[&str]| l.iter().map(|x| (*x).to_owned()).collect();
    s.cache.push(CacheOf { name: name.into(), paths: all(paths), key: all(key) });
}
type Kept = (&'static str, &'static [&'static str], &'static str);
fn kept_by(action: &str, asked: Option<&str>) -> Vec<Kept> {
    let one: Kept = match (action, asked) {
        ("actions/setup-go", None | Some("true")) => ("go", &["/go/pkg/mod", "/root/.cache/go-build"], "go.sum"),
        (_, Some("npm")) => ("npm", &["/root/.npm"], "package-lock.json"),
        (_, Some("yarn")) => ("yarn", &["/usr/local/share/.cache/yarn"], "yarn.lock"),
        (_, Some("pnpm")) => ("pnpm", &["/root/.local/share/pnpm/store"], "pnpm-lock.yaml"),
        (_, Some("pip")) => ("pip", &["/root/.cache/pip"], "requirements*.txt"),
        (_, Some("poetry")) => ("poetry", &["/root/.cache/pypoetry"], "poetry.lock"),
        (_, Some("maven")) => ("maven", &["/root/.m2/repository"], "pom.xml"),
        (_, Some("gradle")) => ("gradle", &["/root/.gradle/caches"], "build.gradle*"),
        _ => return vec![],
    };
    vec![one]
}
/// Why a program is missing, and what does the same here.
fn advice(action: &str) -> (&'static str, &'static str) {
    match action {
        a if a.starts_with("./") => (
            "It is a program in this repository that is written for GitHub.",
            "Put its commands into a script, and run that.",
        ),
        a if a.starts_with("docker/") => (
            "A step runs in a container of its own and has no Docker inside.",
            "Build the image with buildah or kaniko in the command.",
        ),
        a if a.starts_with("docker://") => {
            ("A step has one image for all it does.", "Make a step of its own with this image.")
        }
        "softprops/action-gh-release" | "actions/create-release" | "ncipollo/release-action" => {
            ("Releases are made here, and not on GitHub.", "Add a step with act = { op = \"code.create_release\" }.")
        }
        "peter-evans/create-pull-request" => (
            "Pull requests are opened here, and not on GitHub.",
            "Push the branch in the command, and add a step with act = { op = \"pulls.open\" }.",
        ),
        "actions/github-script" => (
            "It is a script that talks to GitHub.",
            "Do the same with a step that has act, which can do anything Plumbline can.",
        ),
        "slackapi/slack-github-action" | "8398a7/action-slack" => {
            ("Talk happens here.", "Add a step with act = { op = \"chat.post\" }, or call for Slack itself.")
        }
        a if a.starts_with("github/codeql-action") => (
            "It is a service of GitHub.",
            "Run a scanner in the command. Known vulnerabilities in dependencies are found by Plumbline.",
        ),
        "actions/deploy-pages" | "actions/configure-pages" | "actions/upload-pages-artifact" => {
            ("GitHub Pages is a service of GitHub.", "Publish the files with the command of whoever hosts them.")
        }
        a if a.starts_with("aws-actions/") || a.starts_with("google-github-actions/") || a.starts_with("azure/") => (
            "It signs in with an identity that GitHub gives out.",
            "Give the step a secret that the service accepts, and sign in with its own command.",
        ),
        _ => (
            "It is a program from GitHub's marketplace, which only runs there.",
            "Write the commands that do the same.",
        ),
    }
}
