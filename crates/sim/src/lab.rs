//! A repository with people, code, pull requests and runs, for trying evidence on. Pull requests
//! here are branches named `pr-1` going into `main`, made by whoever pushed to them.

use crate::world;
use code::model::{HEADS, Ref};
use code::packs::Packs;
use evidence::format::{Exit, Format};
use evidence::intake::{self, Produced};
use evidence::model::{Batch, Made};
use files::store::Files;
use kernel::store::Store;
use kernel::{Actor, Engine, Fault};
use objects::{Commit, Entry, Kind, Mode, Object, Oid, Person};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const REALM: &str = "lab";

pub struct Lab {
    pub store: Arc<dyn Store>,
    pub files: Files,
    pub engine: Engine,
    pub repo: String,
    /// Manages everything.
    pub boss: Actor,
    /// Write.
    pub ada: Actor,
    pub ben: Actor,
    pub now: u64,
    /// What the next commits say.
    pub message: &'static str,
    asked: u64,
}

/// A step's output, as the runner hands it in.
#[derive(Clone)]
pub struct Ran<'a> {
    pub commit: Oid,
    pub format: Format,
    pub output: &'a str,
    pub beside: Vec<(&'a str, Vec<u8>)>,
    pub exit: Exit,
    pub retry: bool,
    pub inputs: Option<Vec<String>>,
    pub step: &'a str,
}
impl<'a> Ran<'a> {
    pub fn new(commit: Oid, format: Format, output: &'a str) -> Self {
        Ran { commit, format, output, beside: vec![], exit: Exit::Success, retry: false, inputs: None, step: "check" }
    }
}

pub fn engine(store: &Arc<dyn Store>, files: &Files) -> Engine {
    app::engine(store.clone(), files.clone())
}

impl Drop for Lab {
    fn drop(&mut self) {
        world::conforms_after_all(&self.engine, REALM);
    }
}
impl Lab {
    pub fn new(store: Arc<dyn Store>) -> Self {
        let files = Files::memory();
        let engine = engine(&store, &files);
        let boss = Actor { in_person: true, ..Actor::member(&world::found(&engine, REALM).owner, "web") };
        let nobody = Actor::nobody("api");
        let mut l = Lab {
            store,
            files,
            engine,
            repo: String::new(),
            ada: nobody.clone(),
            ben: nobody,
            boss,
            now: 1000,
            message: "change",
            asked: 0,
        };
        let boss = l.boss.clone();
        l.repo = l.ask(&boss, "code.create", json!({ "name": "shop" })).unwrap()["id"].as_str().unwrap().to_owned();
        l.ada = l.member("Ada", "person", "write");
        l.ben = l.member("Ben", "person", "write");
        l
    }
    pub fn member(&mut self, name: &str, kind: &str, level: &str) -> Actor {
        let boss = self.boss.clone();
        let m = self.ask(&boss, "access.add_member", json!({ "name": name, "kind": kind })).unwrap();
        let id = m["id"].as_str().unwrap().to_owned();
        let place = format!("repo:{}", self.repo);
        self.ask(&boss, "access.give", json!({ "place": place, "to": { "member": id }, "level": level })).unwrap();
        Actor::member(&id, "api")
    }
    /// Asks until the store answers.
    pub fn ask(&mut self, who: &Actor, op: &str, input: Value) -> Result<Value, Fault> {
        self.now += 1;
        self.asked += 1;
        let key = format!("lab {}", self.asked);
        world::insist(&self.engine, REALM, who, op, input, &key, self.now).map(|r| r.output)
    }
    pub fn system(
        &mut self,
        f: impl Fn(&mut kernel::Tx) -> Result<Value, Fault> + Send + Sync + 'static,
    ) -> Result<Value, Fault> {
        self.now += 1;
        let f = Arc::new(f);
        loop {
            let f = f.clone();
            match self.engine.system(REALM, "test", self.now, move |tx| f(tx)) {
                Err(Fault::Store(_)) => {}
                answer => return answer.map(|r| r.output),
            }
        }
    }
    /// Everything that is due happens.
    pub fn ring(&mut self) {
        self.now += 1;
        let (e, now) = (&self.engine, self.now);
        let ring = |kind: &str| loop {
            match e.ring(REALM, kind, now) {
                Err(Fault::Store(_)) => {}
                answer => break answer.unwrap(),
            }
        };
        while e.registry().timers.keys().any(|kind| ring(kind)) {}
    }
    /// Pushes a commit with exactly these files. A new branch `pr-1` becomes pull request 1.
    pub fn push(&mut self, who: &Actor, branch: &str, parents: &[Oid], files: &[(&str, &str)]) -> Oid {
        let mut all = BTreeMap::new();
        let id = commit(&mut all, parents, files, self.message);
        let objects: Vec<Object> = all.into_values().collect();
        let pack = Packs::new(self.files.clone()).keep(&self.repo, &objects).unwrap();
        let name = format!("{HEADS}{branch}");
        let from = self.tip(branch);
        let packed = json!(pack);
        self.system(move |tx| {
            tx.put(&serde_json::from_value::<code::model::Pack>(packed.clone())?)?;
            Ok(Value::Null)
        })
        .unwrap();
        let moves = json!([{ "name": name, "from": from, "to": id }]);
        let input = json!({ "repo": self.repo, "moves": moves, "all_or_nothing": true });
        self.ask(who, "code.push", input).unwrap();
        if let (Some(n), None) = (branch.strip_prefix("pr-"), from) {
            let input = json!({ "repo": self.repo, "branch": branch, "title": "A change", "description": "Why.", "unsure": {} });
            let made = self.ask(who, "pulls.create", input).unwrap();
            assert_eq!(made["pull"]["id"].to_string(), n, "branches of pull requests are named in order");
        }
        id
    }
    pub fn tip(&mut self, branch: &str) -> Option<Oid> {
        let key = (self.repo.clone(), format!("{HEADS}{branch}"));
        let v = self.system(move |tx| Ok(json!(tx.get::<Ref>(&key)?.map(|r| r.target())))).unwrap();
        serde_json::from_value(v).unwrap()
    }
    /// A run of ours hands in what a step made.
    pub fn ran(&mut self, r: &Ran) -> Batch {
        let mut kept = vec![("output".to_owned(), self.files.put(&mut r.output.as_bytes()).unwrap())];
        for (name, bytes) in &r.beside {
            kept.push(((*name).to_owned(), self.files.put(&mut bytes.as_slice()).unwrap()));
        }
        let (repo, by) = (self.repo.clone(), self.boss.member.clone());
        let (commit, format, exit, retry) = (r.commit, r.format, r.exit, r.retry);
        let (step, inputs) = (r.step.to_owned(), r.inputs.clone());
        let v = self.system(move |tx| {
            let p = Produced {
                repo: repo.clone(),
                commit,
                made: Made {
                    run: "run1".into(),
                    step: step.clone(),
                    command: "make check".into(),
                    environment: None,
                    model: false,
                    retry,
                },
                inputs: inputs.clone(),
                format,
                printed: None,
                exit,
                files: kept.clone(),
                by: kernel::Author { member: by.clone(), client: None, run: Some("run1".into()) },
            };
            Ok(json!(intake::produced(tx, p)?))
        });
        serde_json::from_value(v.unwrap()).unwrap()
    }
    /// Someone sends in the output of a tool they ran elsewhere.
    pub fn report(&mut self, who: &Actor, commit: Oid, format: &str, output: &str) -> Value {
        use base64::Engine as _;
        let base64 = base64::engine::general_purpose::STANDARD.encode(output);
        let f = self.ask(who, "files.put", json!({ "name": "output", "base64": base64 })).unwrap();
        let input = json!({ "repo": self.repo, "commit": commit, "format": format, "files": [f["id"]] });
        self.ask(who, "evidence.submit", input).unwrap()
    }
    pub fn view(&mut self, who: &Actor, on: &str) -> Value {
        if on.starts_with("pull:") {
            // What was kept for lists says the same as judging everything now. Whatever goes into a
            // branch that moved is looked at right after.
            self.ring();
            let page = self.ask(who, "evidence.view", json!({ "on": on })).unwrap();
            let kept = loop {
                match self.engine.look(REALM, who.clone(), self.now, |v| evidence::position::of(v, on)) {
                    Err(Fault::Store(_)) => {}
                    answer => break answer.unwrap().0,
                }
            };
            assert_eq!(json!(kept), page["position"], "{on}");
            self.catalog(who);
            return page;
        }
        self.ask(who, "evidence.view", json!({ "on": on })).unwrap()
    }
    /// The catalog of the shop, after checking that the overview says the same as judging it now.
    pub fn catalog(&mut self, who: &Actor) -> Value {
        self.ring();
        let catalog = self.ask(who, "evidence.properties", json!({ "repo": self.repo })).unwrap();
        let all = self.ask(who, "evidence.overview", json!({})).unwrap();
        let kept = all["items"].as_array().unwrap().iter().find(|r| r["repo"] == json!(self.repo)).unwrap();
        let properties = catalog["properties"].as_array().unwrap();
        let is = |p: &&Value, what: &str| p[what] == true || p["standing"][what] == true;
        for what in ["supported", "failing", "weaker", "stopped"] {
            assert_eq!(kept[what], json!(properties.iter().filter(|p| is(p, what)).count()), "{what}: {kept}");
        }
        let look = |p: &&Value| ["failing", "weaker", "stopped"].iter().any(|w| is(p, w));
        let expected: Vec<&Value> = properties.iter().filter(look).map(|p| &p["claim"]["id"]).collect();
        let named: Vec<&Value> = kept["look_at"].as_array().unwrap().iter().map(|p| &p["claim"]).collect();
        assert_eq!((&kept["properties"], &kept["to_look_at"]), (&json!(properties.len()), &json!(expected.len())));
        assert!(named.len() == expected.len().min(5) && named.iter().all(|c| expected.contains(c)), "{kept}");
        catalog
    }
}

fn folder(all: &mut BTreeMap<Oid, Object>, files: &[(&str, &str)]) -> Oid {
    let mut inside: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
    let mut entries = Vec::new();
    for (path, text) in files {
        if let Some((at, rest)) = path.split_once('/') {
            inside.entry(at).or_default().push((rest, text));
        } else {
            let o = Object::new(Kind::Blob, text.as_bytes().to_vec());
            entries.push(Entry { mode: Mode::File, name: (*path).into(), id: o.id() });
            all.insert(o.id(), o);
        }
    }
    for (name, files) in inside {
        entries.push(Entry { mode: Mode::Folder, name: name.into(), id: folder(all, &files) });
    }
    let tree = Object::from_tree(entries);
    let id = tree.id();
    all.insert(id, tree);
    id
}
fn commit(all: &mut BTreeMap<Oid, Object>, parents: &[Oid], files: &[(&str, &str)], message: &str) -> Oid {
    let tree = folder(all, files);
    let ada = Person { name: "Ada".into(), email: "a@x".into(), at: 1, zone: 0 };
    let c = Object::from_commit(&Commit {
        tree,
        parents: parents.to_vec(),
        author: ada.clone(),
        committer: ada,
        signature: None,
        message: message.into(),
    });
    let id = c.id();
    all.insert(id, c);
    id
}
