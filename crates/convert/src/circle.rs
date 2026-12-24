//! CircleCI. Each of its workflows becomes one here, and each job in it a step.

use crate::script::{self, After, Part, literal, quoted};
use crate::yaml::Yaml;
use crate::{Making, Note, id, shortened, variable};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use workflows::definition::{
    Ask, CacheOf, Definition, Input, InputKind, Keep, OverlapName, Service, Size, Step, Trigger,
};

type Named = Vec<(String, (Definition, Vec<Note>))>;

/// Settings of a job, a command or an executor, already known when it is written out.
type Given = BTreeMap<String, String>;

pub fn convert(y: &Yaml) -> Result<Named, String> {
    let flows: Vec<(&String, &Yaml)> =
        y.get("workflows").map().iter().filter(|(n, _)| n != "version").map(|(n, w)| (n, w)).collect();
    let mut all = Vec::new();
    let nothing = Yaml { line: 0, what: crate::yaml::What::Map(vec![]) };
    if flows.is_empty() {
        // Then the job that is called build runs for every push.
        if !y.get("jobs").has("build") {
            return Err("It has no workflows, and no job called build.".into());
        }
        let mut c = Circle::new(y, "build");
        c.on(&nothing);
        c.job("build", "build", &nothing);
        all.push(("build".to_owned(), c.done()));
    }
    for (name, w) in flows {
        let mut c = Circle::new(y, name);
        c.on(w);
        c.workflow(w);
        all.push((name.clone(), c.done()));
    }
    Ok(all)
}

struct Circle<'a> {
    m: Making,
    y: &'a Yaml,
    /// Orbs that were spoken of already.
    said: BTreeSet<String>,
    /// Jobs that hand files on to those after them.
    gives: BTreeSet<String>,
    depth: usize,
}

impl<'a> Circle<'a> {
    fn new(y: &'a Yaml, name: &str) -> Self {
        let mut m = Making::default();
        m.d.name = name.to_owned();
        m.d.limits.overlap = OverlapName::Both;
        let mut c = Circle { m, y, said: BTreeSet::new(), gives: BTreeSet::new(), depth: 0 };
        if y.get("setup").is("true") {
            let why = "It writes the workflow that runs next, and Plumbline reads workflows only from the repository.";
            c.m.note(y.get("setup").line, "setup: true", why, "Write the workflows it makes as files of their own.");
        }
        for (name, p) in y.get("parameters").map() {
            let default = p.get("default").json();
            let options = p.get("enum").texts();
            let kind = match p.get("type").text() {
                Some("boolean") => InputKind::YesNo,
                Some("integer") => InputKind::Number,
                Some("enum") if !options.is_empty() => InputKind::Choice,
                _ => InputKind::Text,
            };
            let default = match (kind, default) {
                (InputKind::Text | InputKind::Choice, Value::Null) => Some("".into()),
                (InputKind::Text | InputKind::Choice, d) if !d.is_string() => Some(d.to_string().into()),
                (_, Value::Null) => None,
                (_, d) => Some(d),
            };
            let about = p.get("description").text().unwrap_or_default().to_owned();
            let options = if kind == InputKind::Choice { options } else { vec![] };
            c.m.d.inputs.push(Input { name: id(name), about, kind, options, default });
        }
        c
    }
    fn done(mut self) -> (Definition, Vec<Note>) {
        self.m.fit();
        self.m.reach();
        (self.m.d, self.m.notes)
    }
    fn on(&mut self, w: &Yaml) {
        let mut timed = false;
        for t in w.get("triggers").list() {
            let s = t.get("schedule");
            if let Some(cron) = s.get("cron").text() {
                timed = true;
                self.m.d.on.push(Trigger { schedule: Some(cron.into()), ..Trigger::default() });
                let only = s.get("filters").get("branches").get("only").texts();
                if only.iter().any(|b| b != "main" && b != "master") {
                    let why = "A schedule here is about the main branch.";
                    self.m.note(
                        s.line,
                        format!("schedule on {}", only.join(", ")),
                        why,
                        "Fetch and check out the other branch in the command.",
                    );
                }
            }
        }
        if !timed {
            let on = |event: &str| Trigger { event: Some(event.into()), ..Trigger::default() };
            self.m.d.on.push(on("branch.moved"));
            let jobs = w.get("jobs").list();
            if jobs.iter().any(|j| j.map().iter().any(|(_, j)| j.get("filters").has("tags"))) {
                self.m.d.on.push(on("tag.moved"));
            }
        }
        if !self.m.d.inputs.is_empty() {
            self.m.d.on.push(Trigger { by_hand: true, ..Trigger::default() });
        }
        let (says, except) = (w.get("when"), w.get("unless"));
        let made = |y: &Yaml| if y.is_nothing() { Some(None) } else { condition(y).map(Some) };
        match (made(says), made(except)) {
            (Some(a), Some(b)) => {
                let b = b.map(|b| format!("!({b})"));
                self.m.d.when = match (a, b) {
                    (Some(a), Some(b)) => Some(format!("({a}) && {b}")),
                    (a, b) => a.or(b),
                };
            }
            _ => {
                self.m.d.when = Some("false".into());
                let line = says.line.max(except.line);
                self.m.note(
                    line,
                    "when",
                    "Plumbline does not understand this condition, so this never runs for now.",
                    "Write what it means in when.",
                );
            }
        }
    }

    fn workflow(&mut self, w: &Yaml) {
        let mut ids: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut later: Vec<(usize, Vec<String>, usize)> = Vec::new();
        for j in w.get("jobs").list() {
            let nothing = Yaml { line: j.line, what: crate::yaml::What::Map(vec![]) };
            let (job, with) = match (j.text(), j.map().first()) {
                (Some(t), _) => (t.to_owned(), &nothing),
                (None, Some((n, w))) => (n.clone(), w),
                _ => continue,
            };
            let name = with.get("name").text().unwrap_or(&job).to_owned();
            let mut own = id(&name);
            let mut n = 2;
            while self.m.d.steps.iter().any(|s| s.id == own) {
                own = format!("{}-{n}", id(&name));
                n += 1;
            }
            let needs: Vec<String> = with
                .get("requires")
                .all()
                .iter()
                .filter_map(|r| r.text().or(r.map().first().map(|m| m.0.as_str())).map(Into::into))
                .collect();
            if with.get("requires").list().iter().any(|r| !r.map().is_empty()) {
                let why = "It asks how the job before it has to end, and here all of them have to succeed.";
                self.m.note(
                    with.get("requires").line,
                    "requires",
                    why,
                    "Set after = \"failure\" or after = \"any\" if it is for that.",
                );
            }
            ids.entry(name.clone()).or_default().push(own.clone());
            if with.get("type").is("approval") {
                let ask = Ask {
                    question: format!("Go on with {name}?"),
                    options: vec!["Go on".into(), "Stop".into()],
                    of: vec![],
                    recommend: None,
                    hours: None,
                };
                self.m.d.steps.push(Step {
                    id: own,
                    name: name.clone(),
                    ask: Some(ask),
                    needs: Some(vec![]),
                    ..Step::default()
                });
            } else {
                self.job(&job, &own, with);
            }
            let at = self.m.d.steps.len() - 1;
            self.filters(at, with.get("filters"));
            later.push((at, needs, with.line));
        }
        for (at, needs, line) in later {
            let mut all = Vec::new();
            for n in needs {
                match ids.get(&n) {
                    Some(i) => all.extend(i.clone()),
                    None => self.m.note(
                        line,
                        format!("requires: {n}"),
                        "There is no job of that name in this workflow.",
                        "Correct it in needs.",
                    ),
                }
            }
            let asked: Vec<&String> =
                all.iter().filter(|a| self.m.d.steps.iter().any(|s| s.id == **a && s.ask.is_some())).collect();
            // An answer is an answer, and only one of them means to go on.
            let agreed: Vec<String> = asked.iter().map(|a| format!("steps.{a}.output.answer == 'Go on'")).collect();
            let s = &mut self.m.d.steps[at];
            if !agreed.is_empty() {
                let before = s.when.take().map(|w| format!("({w})"));
                s.when = Some(before.into_iter().chain(agreed).collect::<Vec<_>>().join(" && "));
            }
            s.needs = Some(all.clone());
        }
        // What was handed on through the workspace comes from all the steps before.
        let needs: BTreeMap<String, Vec<String>> =
            self.m.d.steps.iter().map(|s| (s.id.clone(), s.needs.clone().unwrap_or_default())).collect();
        for s in &mut self.m.d.steps {
            if s.take != [HANDED_ON] {
                continue;
            }
            let (mut before, mut left) = (BTreeSet::new(), needs[&s.id].clone());
            while let Some(n) = left.pop() {
                if before.insert(n.clone()) {
                    left.extend(needs.get(&n).cloned().unwrap_or_default());
                }
            }
            s.take = before.intersection(&self.gives).cloned().collect();
        }
    }
    /// Without filters a job runs for every branch and for no tag.
    fn filters(&mut self, at: usize, y: &Yaml) {
        let tags_too = self.m.d.on.iter().any(|t| t.event.as_deref() == Some("tag.moved"));
        let of = |what: &str, y: &Yaml| -> Option<Vec<String>> {
            let one = |p: &String| pattern(what, p);
            let only: Option<Vec<String>> = y.get("only").texts().iter().map(one).collect();
            let not: Option<Vec<String>> = y.get("ignore").texts().iter().map(one).collect();
            let only = only?;
            let mut all: Vec<String> = if only.is_empty() { vec![] } else { vec![format!("({})", only.join(" || "))] };
            all.extend(not?.into_iter().map(|n| format!("!({n})")));
            Some(all)
        };
        let (Some(b), Some(t)) = (of("event.data.branch", y.get("branches")), of("event.data.tag", y.get("tags")))
        else {
            self.m.d.steps[at].when = Some("false".into());
            let why = "Plumbline does not read regular expressions, so this never runs for now.";
            self.m.note(
                y.line,
                "filters",
                why,
                "Write a condition such as event.data.branch matches 'release/*' in when.",
            );
            return;
        };
        let mut b = b;
        let mut any = Vec::new();
        if tags_too && !b.is_empty() || y.has("tags") {
            b.insert(0, "event.kind == 'branch.moved'".into());
        }
        if !b.is_empty() {
            any.push(b.join(" && "));
        }
        if y.has("tags") {
            any.push(["event.kind == 'tag.moved'".to_owned()].into_iter().chain(t).collect::<Vec<_>>().join(" && "));
        }
        let mut when = match any.len() {
            0 if tags_too => Some("event.kind == 'branch.moved'".into()),
            0 => None,
            1 => any.pop(),
            _ => Some(any.iter().map(|a| format!("({a})")).collect::<Vec<_>>().join(" || ")),
        };
        let s = &mut self.m.d.steps[at];
        if let Some(w) = s.when.take() {
            when = Some(when.map_or(w.clone(), |n| format!("({w}) && ({n})")));
        }
        s.when = when;
    }

    fn job(&mut self, job: &str, own: &str, with: &Yaml) {
        let mut s = Step { id: own.into(), needs: Some(vec![]), minutes: Some(60), ..Step::default() };
        let y = self.y.get("jobs").get(job);
        if y.is_nothing() {
            self.orb(job, with.line);
            s.run = Some(missing(&format!("do what the job {job} did")));
            self.m.d.steps.push(s);
            return;
        }
        self.matrix(&mut s, with.get("matrix"));
        let mut given = given(y.get("parameters"), with, &Given::new());
        for n in s.matrix.keys() {
            // Filled in when it runs.
            let v = variable(&["matrix", n]);
            s.env.insert(v.clone(), format!("{{{{ each.{n} }}}}"));
            given.insert(n.clone(), format!("{MARK}{v}{MARK}"));
        }
        for c in with.get("context").texts() {
            self.m.note(
                with.get("context").line,
                format!("context: {c}"),
                "It holds secrets that are not written in this file.",
                "Add them as secrets here, and name them in the step's secrets and in may.secrets.",
            );
        }
        self.machine(&mut s, y, &given);
        let mut parts = Vec::new();
        for (k, v) in y.get("environment").map() {
            parts.push(Part {
                run: format!("export {k}=\"{}\"", self.inside(v.text().unwrap_or_default(), &given, v.line)),
                lasts: true,
                ..Part::default()
            });
        }
        let folder = y.get("working_directory").text().filter(|f| !f.starts_with(['~', '/']));
        for y in [with.get("pre-steps"), y.get("steps"), with.get("post-steps")] {
            for one in y.list() {
                self.step(&mut s, &mut parts, one, &given);
            }
        }
        if let Some(f) = folder {
            let run = format!("mkdir -p {0}\ncd {0}", literal(f));
            parts.insert(0, Part { run, lasts: true, ..Part::default() });
        }
        if let Some(n) = y.get("parallelism").number().filter(|n| *n > 1.0) {
            let why = "Here it runs once, because the tests are shared out in another way.";
            self.m.note(y.get("parallelism").line, format!("parallelism: {n}"), why, format!("Set split = {{ into = {n}, files = \"tests/**\" }} and run the tests named in the step's environment."));
        }
        let run = script::write(&parts, &[]);
        self.variables(&mut s, &run, y.line);
        let mut before = String::new();
        for (n, v) in [
            ("CIRCLE_SHA1", "$COMMIT"),
            ("CIRCLE_BUILD_NUM", "$RUN_ID"),
            ("CIRCLE_WORKFLOW_ID", "$RUN_ID"),
            ("CIRCLE_WORKING_DIRECTORY", "$PWD"),
            ("CI", "true"),
            ("CIRCLECI", "true"),
        ] {
            if uses(&run, n) {
                before.push_str(&format!("export {n}=\"{v}\"\n"));
            }
        }
        if uses(&run, "BASH_ENV") {
            before.push_str("export BASH_ENV=$(mktemp)\n");
        }
        s.run = Some(if run.trim().is_empty() { "true".into() } else { before + &run });
        if self.m.d.on.iter().any(|t| t.event.as_deref() == Some("branch.moved")) {
            s.check = Some(own.into());
        }
        self.m.d.steps.push(s);
    }
    fn variables(&mut self, s: &mut Step, run: &str, line: usize) {
        for (n, v) in [
            ("CIRCLE_BRANCH", "{{ event.data.branch }}"),
            ("CIRCLE_TAG", "{{ event.data.tag }}"),
            ("CIRCLE_USERNAME", "{{ event.actor }}"),
        ] {
            if uses(run, n) {
                s.env.insert(n.into(), v.into());
            }
        }
        for (name, _) in self.y.get("parameters").map() {
            let n = variable(&["input", name]);
            if uses(run, &n) {
                s.env.insert(n, format!("{{{{ inputs.{} }}}}", id(name)));
            }
        }
        for n in [
            "CIRCLE_PULL_REQUEST",
            "CIRCLE_PR_NUMBER",
            "CIRCLE_PROJECT_REPONAME",
            "CIRCLE_PROJECT_USERNAME",
            "CIRCLE_REPOSITORY_URL",
            "CIRCLE_TOKEN",
            "CIRCLE_NODE_INDEX",
            "CIRCLE_NODE_TOTAL",
            "CIRCLE_OIDC_TOKEN",
        ] {
            if uses(run, n) {
                self.m.note(
                    line,
                    format!("${n}"),
                    "CircleCI sets this variable, and Plumbline has none like it.",
                    "Set it in the step's env, or change the command.",
                );
            }
        }
        // Settings of the project there, which this file does not hold. Those that look like a
        // secret are asked for as one.
        let hints = ["TOKEN", "SECRET", "PASSWORD", "_KEY", "CREDENTIALS"];
        for at in run.match_indices('$').map(|(at, _)| at + 1) {
            let rest = run[at..].trim_start_matches('{');
            let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(rest.len());
            let n = &rest[..end];
            let made = s.env.contains_key(n)
                || run.contains(&format!("{n}="))
                || n.starts_with("CIRCLE_")
                || n == "FORGE_TOKEN";
            if hints.iter().any(|h| n.ends_with(h)) && !made {
                self.m.secret(s, n);
            }
        }
    }
    fn matrix(&mut self, s: &mut Step, y: &Yaml) {
        for (n, v) in y.get("parameters").map() {
            s.matrix.insert(n.clone(), v.all().iter().map(|v| v.json()).collect());
        }
        for e in y.get("exclude").list() {
            s.without.push(e.map().iter().map(|(k, v)| (k.clone(), v.json())).collect());
        }
        if y.has("alias") {
            self.m.note(
                y.line,
                "alias",
                "Steps wait for all of a matrix by its name.",
                "Check the needs of the steps after it.",
            );
        }
    }
    /// Where the job runs. The folder and shell of an executor are its own business.
    fn machine(&mut self, s: &mut Step, y: &Yaml, given: &Given) {
        let e = y.get("executor");
        let mut given = given.clone();
        let mut from = y;
        if let Some(n) = e.text().or(e.get("name").text()) {
            let n = self.known(n, &given, e.line);
            from = self.y.get("executors").get(&n);
            if from.is_nothing() {
                self.orb(&n, e.line);
                return;
            }
            given = self::given(from.get("parameters"), e, &given);
        }
        let size = y.get("resource_class").text().or(from.get("resource_class").text()).unwrap_or_default().to_owned();
        s.size = match size.as_str() {
            "" | "small" | "medium" | "arm.medium" => Size::Small,
            "medium+" | "large" | "arm.large" => Size::Medium,
            s if s.contains("xlarge") => Size::Large,
            other => {
                self.m.note(
                    y.line,
                    format!("resource_class: {other}"),
                    "It is a machine of your own, or one that is not here.",
                    "Set machines to the group of machines you added here, or size.",
                );
                Size::Small
            }
        };
        if from.has("macos") || from.has("windows") || size.contains("windows") {
            s.when = Some("false".into());
            let why = "There are no containers on macOS and Windows, so a person has to allow it, and this never runs for now.";
            self.m.note(
                from.line,
                "macos or windows",
                why,
                "Attach such a machine, write a step for it with machines, and name its kind in may.directly. Or keep it in CircleCI and report its result with checks.report.",
            );
        }
        if from.has("machine") {
            self.m.note(
                from.get("machine").line,
                "machine",
                "It is a whole machine there, and a container here, with no Docker inside.",
                "Set the step's image to one that has what its commands need.",
            );
        }
        for (n, d) in from.get("docker").list().iter().enumerate() {
            let image = self.template(d.get("image").text().unwrap_or_default(), &given, d.line);
            if d.has("auth") || d.has("aws_auth") {
                self.m.note(
                    d.line,
                    format!("{image}: auth"),
                    "A step only names its image.",
                    "Use an image that anyone can fetch, or one that the machines can use.",
                );
            }
            let env: Vec<(String, String)> = d
                .get("environment")
                .map()
                .iter()
                .map(|(k, v)| (k.clone(), self.template(v.text().unwrap_or_default(), &given, v.line)))
                .collect();
            if n == 0 {
                s.image = Some(image);
                s.env.extend(env);
                continue;
            }
            let port = [
                "postgres:5432",
                "postgis:5432",
                "mysql:3306",
                "mariadb:3306",
                "redis:6379",
                "mongo:27017",
                "elasticsearch:9200",
                "rabbitmq:5672",
            ]
            .iter()
            .filter_map(|p| p.split_once(':'))
            .find(|(n, _)| image.contains(n))
            .and_then(|(_, p)| p.parse().ok());
            let port = port.unwrap_or_else(|| {
                self.m.note(
                    d.line,
                    image.clone(),
                    "It does not say on which port it answers.",
                    "Set its port, which is 80 for now.",
                );
                80
            });
            if d.has("command") || d.has("entrypoint") {
                self.m.note(
                    d.line,
                    format!("{image}: command"),
                    "It starts the way its image says.",
                    "Set the service's run to the command, if it needs one.",
                );
            }
            s.services.push(Service { image, port, env: env.into_iter().collect(), ..Service::default() });
        }
    }

    fn step(&mut self, s: &mut Step, parts: &mut Vec<Part>, y: &Yaml, given: &Given) {
        let nothing = Yaml { line: y.line, what: crate::yaml::What::Map(vec![]) };
        let (name, with) = match (y.text(), y.map().first()) {
            (Some(t), _) => (t, &nothing),
            (None, Some((n, w))) => (n.as_str(), w),
            _ => return,
        };
        let line = y.line;
        match name {
            "checkout" => {
                if with.has("path") {
                    self.m.note(
                        line,
                        "checkout: path",
                        "A step starts in the folder with the commit.",
                        "Copy it to where it is needed.",
                    );
                }
            }
            "run" => {
                let command = with.text().or(with.get("command").text()).unwrap_or_default();
                let mut p =
                    Part { title: self.words(with.get("name").text().unwrap_or_default(), given), ..Part::default() };
                p.run = self.shell(command, given, line, false);
                p.folder = with
                    .get("working_directory")
                    .text()
                    .filter(|f| *f != "~/project")
                    .map(|f| self.inside(f, given, line));
                for (k, v) in with.get("environment").map() {
                    p.env.push((k.clone(), self.inside(v.text().unwrap_or_default(), given, v.line)));
                }
                p.after = match with.get("when").text() {
                    Some("always") => After::Always,
                    Some("on_fail") => After::Failure,
                    _ => After::Success,
                };
                if with.get("background").is("true") {
                    let why = "It goes on in the background while the later parts run.";
                    self.m.note(
                        line,
                        format!("background: {}", p.title),
                        why,
                        "Better make it a service of the step if it is a server.",
                    );
                    p.run = format!("{{\n{}\n}} &", p.run.trim_end());
                }
                if command.contains("circleci ") {
                    self.m.note(
                        line,
                        "circleci",
                        "This program is only on CircleCI's machines.",
                        "Use split for sharing out tests, and otherwise write the command that does the same.",
                    );
                }
                if command.lines().any(|l| l.trim_start().starts_with("docker ")) {
                    self.m.note(
                        line,
                        "docker",
                        "A step runs in a container of its own and has no Docker inside.",
                        "Build images with a program that needs none, such as buildah or kaniko.",
                    );
                }
                parts.push(p);
            }
            "setup_remote_docker" => {
                self.m.note(
                    line,
                    name,
                    "A step runs in a container of its own and has no Docker inside.",
                    "Build images with a program that needs none, such as buildah or kaniko.",
                );
            }
            "restore_cache" => {}
            "save_cache" => {
                let key = with.get("key").text().unwrap_or_default();
                let files: Vec<String> =
                    key.split("checksum").skip(1).filter_map(|k| Some(k.split('"').nth(1)?.to_owned())).collect();
                let paths: Vec<String> = with.get("paths").texts().iter().map(|p| p.replace('~', "/root")).collect();
                let name = id(paths
                    .first()
                    .and_then(|p| p.trim_end_matches('/').rsplit('/').next())
                    .unwrap_or("cache")
                    .trim_start_matches('.'));
                if !paths.is_empty() && !s.cache.iter().any(|c| c.name == name) {
                    s.cache.push(CacheOf { name, paths, key: files });
                }
            }
            "store_artifacts" | "store_test_results" => {
                let format = if name == "store_test_results" { Some("junit") } else { None };
                let path = self.words(with.get("path").text().unwrap_or_default(), given);
                self.keep(s, &path, format, line);
            }
            "persist_to_workspace" => {
                self.gives.insert(s.id.clone());
                let root = with.get("root").text().unwrap_or(".").trim_end_matches('/').to_owned();
                for p in with.get("paths").texts() {
                    let p = if root == "." { p } else { format!("{root}/{p}") };
                    self.keep(s, &p, None, line);
                }
            }
            "attach_workspace" => {
                s.take = vec![HANDED_ON.into()];
                let at = with.get("at").text().unwrap_or(".");
                if at != "." {
                    self.m.note(
                        line,
                        format!("attach_workspace: at: {at}"),
                        "Files that are taken are where they were in the step that kept them.",
                        "Change the paths in the command if that was another folder.",
                    );
                }
            }
            "add_ssh_keys" => {
                self.m.note(
                    line,
                    name,
                    "Its keys are not written in this file.",
                    "Add the key as a secret, name it in the step's secrets, and add it with ssh-add in the command.",
                );
            }
            "when" | "unless" => self.either(s, parts, name, with, given),
            _ => self.command(s, parts, name, with, given, line),
        }
    }
    /// Steps that depend on settings, which are known by now.
    fn either(&mut self, s: &mut Step, parts: &mut Vec<Part>, name: &str, with: &Yaml, given: &Given) {
        match settled(with.get("condition"), given) {
            Some(yes) => {
                if yes == (name == "when") {
                    for one in with.get("steps").list() {
                        self.step(s, parts, one, given);
                    }
                }
            }
            None => {
                let why = "Plumbline does not know whether it holds before the run, so these parts are left out.";
                self.m.note(with.line, name, why, "Add their commands with an if of the shell.");
                parts.push(Part {
                    run: missing("decide whether to run what depends on a condition"),
                    ..Part::default()
                });
            }
        }
    }
    fn command(&mut self, s: &mut Step, parts: &mut Vec<Part>, name: &str, with: &Yaml, given: &Given, line: usize) {
        let c = self.y.get("commands").get(name);
        // Commands can use commands, and a file can make them go in a circle.
        if c.is_nothing() || self.depth > 10 || parts.len() > 500 {
            self.orb(name, line);
            parts.push(Part { title: name.into(), run: missing(&format!("do what {name} did")), ..Part::default() });
            return;
        }
        let inner = self::given(c.get("parameters"), with, given);
        self.depth += 1;
        for one in c.get("steps").list() {
            self.step(s, parts, one, &inner);
        }
        self.depth -= 1;
    }
    fn orb(&mut self, name: &str, line: usize) {
        if !self.said.insert(name.to_owned()) {
            return;
        }
        let from = name.split('/').next().unwrap_or_default();
        let from = self.y.get("orbs").get(from).text().map(|o| format!(" ({o})")).unwrap_or_default();
        self.m.note(
            line,
            format!("{name}{from}"),
            "It comes from an orb, which is kept by CircleCI and not in this file.",
            "Write the commands that do the same.",
        );
    }
    fn keep(&mut self, s: &mut Step, path: &str, format: Option<&str>, line: usize) {
        let whole = path.trim_start_matches("~/project/").trim_start_matches("./").trim_end_matches('/');
        if whole.starts_with(['/', '~']) || whole.contains("..") || whole.contains(MARK) {
            let why = "Only files in the step's own folder can be kept, and by a fixed name.";
            self.m.note(
                line,
                format!("path: {}", path.replace(MARK, "")),
                why,
                "Copy them to a folder of their own first, and keep that.",
            );
            return;
        }
        let last = whole.rsplit('/').next().unwrap_or_default();
        let folder = !last.contains(['.', '*']) || whole.is_empty() || whole == ".";
        let whole = if whole == "." { "" } else { whole };
        let path = match (folder, whole.is_empty()) {
            (true, true) => "**".to_owned(),
            (true, false) if format.is_some() => format!("{whole}/**/*.xml"),
            (true, false) => format!("{whole}/**"),
            (false, _) => whole.to_owned(),
        };
        s.keep.push(Keep { path, days: None, format: format.map(Into::into), about: None });
    }

    /// Text with the settings filled in. One that is only known in the run is between marks.
    fn known(&mut self, text: &str, given: &Given, line: usize) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.find("<<") {
            let Some(end) = rest[at..].find(">>") else { break };
            let name = rest[at + 2..at + end].trim();
            // Otherwise it is text for a command, which the shell starts with the same signs.
            if name.contains('\n')
                || !(name.starts_with("parameters.") || name.starts_with("pipeline.") || name.starts_with("matrix."))
            {
                out.push_str(&rest[..at + 2]);
                rest = &rest[at + 2..];
                continue;
            }
            out.push_str(&rest[..at]);
            let value = match name {
                "pipeline.git.branch" => Some(format!("{MARK}CIRCLE_BRANCH{MARK}")),
                "pipeline.git.tag" => Some(format!("{MARK}CIRCLE_TAG{MARK}")),
                "pipeline.git.revision" => Some(format!("{MARK}COMMIT{MARK}")),
                "pipeline.number" | "pipeline.id" => Some(format!("{MARK}RUN_ID{MARK}")),
                n if n.starts_with("pipeline.parameters.") => {
                    Some(format!("{MARK}input_{}{MARK}", n.trim_start_matches("pipeline.parameters.")))
                }
                n => given.get(n.trim_start_matches("parameters.").trim_start_matches("matrix.")).cloned(),
            };
            out.push_str(&value.unwrap_or_else(|| {
                self.m.note(
                    line,
                    format!("<< {name} >>"),
                    "Plumbline has no such value.",
                    "Write what belongs there. The step stops at this place until you do.",
                );
                format!("{MARK}?{name}{MARK}")
            }));
            rest = &rest[at + end + 2..];
        }
        out + rest
    }
    /// For a title.
    fn words(&mut self, text: &str, given: &Given) -> String {
        self.known(text, given, 0).replace(MARK, "")
    }
    fn inside(&mut self, text: &str, given: &Given, line: usize) -> String {
        // A dollar there stays one, because it does not fill in variables in settings.
        self.shell(text, given, line, true)
    }
    fn shell(&mut self, text: &str, given: &Given, line: usize, inside: bool) -> String {
        let text = self.known(text, given, line);
        let mut out = String::new();
        for (n, p) in text.split(MARK).enumerate() {
            if n % 2 == 0 {
                out.push_str(&if inside { quoted(p) } else { p.to_owned() });
            } else if let Some(name) = p.strip_prefix('?') {
                let clean: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || " ._-".contains(*c)).collect();
                out.push_str(&format!("${{MISSING:?write what {clean} was}}"));
            } else {
                out.push_str(&format!("${{{}}}", variable(&[p])));
            }
        }
        out
    }
    /// For what is not a command, such as an image.
    fn template(&mut self, text: &str, given: &Given, line: usize) -> String {
        let text = self.known(text, given, line);
        let mut out = String::new();
        for (n, p) in text.split(MARK).enumerate() {
            if n % 2 == 0 {
                out.push_str(p);
            } else if let Some(i) = p.strip_prefix("input_") {
                out.push_str(&format!("{{{{ inputs.{} }}}}", id(i)));
            } else if let Some((k, _)) = given.iter().find(|(_, v)| **v == format!("{MARK}{p}{MARK}")) {
                out.push_str(&format!("{{{{ each.{k} }}}}"));
            } else if p == "CIRCLE_BRANCH" {
                out.push_str("{{ event.data.branch }}");
            } else {
                out.push_str("MISSING");
            }
        }
        out
    }
}

/// Stands around the name of a variable until the text is written for where it is used.
const MARK: char = '\u{1}';
/// Until it is known which steps come before.
const HANDED_ON: &str = "workspace";

fn uses(run: &str, n: &str) -> bool {
    run.contains(&format!("${{{n}")) || run.contains(&format!("${n}"))
}
fn missing(what: &str) -> String {
    format!("echo {} >&2\nexit 1", literal(&shortened(&format!("Not converted: {what}, or take this out."), 300)))
}
/// What it is called with, or the default. `outer` is for settings that are handed on.
fn given(says: &Yaml, with: &Yaml, outer: &Given) -> Given {
    let hand = |text: &str| {
        let name = text
            .trim()
            .strip_prefix("<<")
            .and_then(|t| t.strip_suffix(">>"))
            .map(|t| t.trim().trim_start_matches("parameters."));
        name.and_then(|n| outer.get(n).cloned()).unwrap_or_else(|| text.to_owned())
    };
    let mut all = Given::new();
    for (n, p) in says.map() {
        let v = if with.has(n) { with.get(n) } else { p.get("default") };
        if let Some(t) = v.text() {
            all.insert(n.clone(), hand(t));
        }
    }
    all
}
/// Whether a condition holds, if that is known without a run.
fn settled(y: &Yaml, given: &Given) -> Option<bool> {
    let value = |y: &Yaml| {
        let t = y.text()?.trim().to_owned();
        let Some(n) = t.strip_prefix("<<").and_then(|t| t.strip_suffix(">>")) else { return Some(t) };
        given.get(n.trim().strip_prefix("parameters.")?).filter(|v| !v.contains(MARK)).cloned()
    };
    if let Some(m) = y.map().first() {
        let each = |y: &Yaml| y.list().iter().map(|y| settled(y, given)).collect::<Option<Vec<bool>>>();
        return match m.0.as_str() {
            "and" => Some(each(&m.1)?.into_iter().all(|x| x)),
            "or" => Some(each(&m.1)?.into_iter().any(|x| x)),
            "not" => Some(!settled(&m.1, given)?),
            "equal" => {
                let all = m.1.list().iter().map(value).collect::<Option<Vec<String>>>()?;
                Some(all.windows(2).all(|w| w[0] == w[1]))
            }
            _ => None,
        };
    }
    value(y).map(|v| !matches!(v.as_str(), "" | "false" | "0" | "null"))
}
/// A condition on a whole workflow, which is about the pipeline.
fn condition(y: &Yaml) -> Option<String> {
    let value = |y: &Yaml| {
        let t = y.text()?.trim();
        let Some(n) = t.strip_prefix("<<").and_then(|t| t.strip_suffix(">>")) else {
            return match t {
                "true" | "false" => Some(t.to_owned()),
                t => (!t.contains('\'')).then(|| format!("'{t}'")),
            };
        };
        Some(match n.trim() {
            "pipeline.git.branch" => "event.data.branch".to_owned(),
            "pipeline.git.tag" => "event.data.tag".to_owned(),
            n => format!("inputs.{}", id(n.strip_prefix("pipeline.parameters.")?)),
        })
    };
    if let Some(m) = y.map().first() {
        let each = |y: &Yaml, with: &str| {
            let all = y.list().iter().map(|y| Some(format!("({})", condition(y)?))).collect::<Option<Vec<_>>>()?;
            (!all.is_empty()).then(|| all.join(with))
        };
        return match m.0.as_str() {
            "and" => each(&m.1, " && "),
            "or" => each(&m.1, " || "),
            "not" => Some(format!("!({})", condition(&m.1)?)),
            "equal" => {
                let all = m.1.list().iter().map(value).collect::<Option<Vec<_>>>()?;
                let pairs: Vec<String> = all.windows(2).map(|w| format!("{} == {}", w[0], w[1])).collect();
                (!pairs.is_empty()).then(|| pairs.join(" && "))
            }
            _ => None,
        };
    }
    value(y)
}
/// A name, or a regular expression that says no more than a star does.
fn pattern(what: &str, p: &str) -> Option<String> {
    if p.contains('\'') {
        return None;
    }
    let Some(r) = p.strip_prefix('/').and_then(|p| p.strip_suffix('/')) else {
        return Some(format!("{what} == '{p}'"));
    };
    // The whole name has to fit there, with or without these.
    let r = r.trim_start_matches('^').trim_end_matches('$').replace(".*", "*").replace("\\.", ".").replace("\\/", "/");
    // Versions, which are the usual reason to write one.
    let r = r.replace("[0-9]+", "*").replace("\\d+", "*").replace("(*)", "*");
    if r.contains(['\\', '(', ')', '[', ']', '+', '?', '|', '{', '^', '$']) {
        return None;
    }
    Some(if r == "*" { format!("{what} != null") } else { format!("{what} matches '{r}'") })
}
