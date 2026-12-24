//! The map of a repository (CODE-19): its parts, who last looked, and what is said about each.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::talk::Minds;
use code::map;
use files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use objects::Oid;
use serde_json::{Value, json};
use sim::rng::Rng;
use sim::script::Script;
use sim::world::{self, Pushing};
use std::collections::BTreeMap;
use std::sync::Arc;
use workflows::vault::Vault;

const DAY: u64 = 24 * 60 * 60 * 1000;
/// Commits of the test say when they were made, in seconds, and this is after all of them.
const NOW: u64 = 1_000 * DAY;

type Tree = BTreeMap<String, String>;
struct Org {
    engine: Engine,
    files: Files,
    boss: Actor,
    repo: String,
    tip: Option<Oid>,
    script: Arc<Script>,
}
impl Org {
    fn new() -> Self {
        let files = Files::memory();
        let script = Arc::new(Script::default());
        let engine = app::engine(Arc::new(MemStore::default()), files.clone())
            .with(Vault::new(vec![[7; 32]]).unwrap())
            .with(Minds::new(script.clone()));
        let id = world::found(&engine, "r").owner;
        let boss = Actor { in_person: true, ..Actor::member(&id, "web") };
        let mut o = Org { engine, files, boss, repo: String::new(), tip: None, script };
        o.repo = o.ok(&o.boss, "code.create", json!({ "name": "shop" }), NOW)["id"].as_str().unwrap().into();
        o
    }
    fn ask(&self, who: &Actor, op: &str, input: Value, now: u64) -> Result<Value, Refusal> {
        match world::ask(&self.engine, "r", who, op, input, None, now) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r),
            Err(other) => panic!("{op}: {other:?}"),
        }
    }
    fn ok(&self, who: &Actor, op: &str, input: Value, now: u64) -> Value {
        self.ask(who, op, input, now).unwrap_or_else(|r| panic!("{op}: {}", r.message))
    }
    fn push(&mut self, tree: &Tree, now: u64) {
        let files: Vec<(&str, &str)> = tree.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
        self.tip = Some(self.branch("main", self.tip, &files, now));
        self.read(now);
    }
    fn branch(&self, branch: &str, from: Option<Oid>, files: &[(&str, &str)], now: u64) -> Oid {
        let parents: Vec<Oid> = self.tip.into_iter().collect();
        let from = from.filter(|_| branch == "main");
        let p = Pushing { repo: &self.repo, branch, from, parents: &parents, files };
        world::push(&self.engine, &self.files, "r", &self.boss, &p, now).unwrap()
    }
    fn read(&self, now: u64) {
        while map::read(&self.engine, "r", now).unwrap() {}
    }
    fn part(&self, part: &str, now: u64) -> Value {
        self.ok(&self.boss, "code.part", json!({ "repo": "shop", "part": part }), now)
    }
    /// Everything about the parts that comes from the code as it is.
    fn parts(&self, now: u64) -> Vec<Value> {
        let map = self.ok(&self.boss, "code.map", json!({ "repo": "shop" }), now);
        assert_eq!(map["reading"], false);
        let mut names: Vec<&str> =
            map["parts"].as_array().unwrap().iter().map(|p| p["path"].as_str().unwrap()).collect();
        names.sort_unstable();
        let one = |n: &str| {
            let d = self.part(n, now);
            json!([n, d["files"], d["package"], d["does"]["text"], d["does"]["line"], d["uses_at"], d["used_at"]])
        };
        names.into_iter().map(one).collect()
    }
}
fn tree(files: &[(&str, &str)]) -> Tree {
    files.iter().map(|(p, t)| ((*p).to_owned(), (*t).to_owned())).collect()
}
fn shop() -> Tree {
    tree(&[
        ("pay/Cargo.toml", "[package]\nname = \"pay\"\n[dependencies]\nstock = { path = \"../stock\" }\n"),
        ("pay/src/lib.rs", "//! Takes money.\n\nuse stock::Shelf;\n"),
        ("stock/Cargo.toml", "[package]\nname = \"stock\"\n"),
        ("stock/src/lib.rs", "pub struct Shelf;\n"),
        ("README.md", "# Shop\n\nSells cakes.\n"),
    ])
}

#[test]
fn a_map_shows_each_part_with_what_it_uses_and_where() {
    let mut o = Org::new();
    let empty = o.ok(&o.boss, "code.map", json!({ "repo": "shop" }), NOW);
    assert_eq!((&empty["commit"], &empty["parts"]), (&Value::Null, &json!([])));
    o.push(&shop(), NOW);
    let pay = o.part("pay", NOW);
    assert_eq!(pay["does"]["text"], "Takes money.");
    assert_eq!((&pay["does"]["written_by"], &pay["does"]["path"]), (&json!("code"), &json!("pay/src/lib.rs")));
    assert_eq!(pay["uses_at"], json!([{ "part": "stock", "files": 1, "path": "pay/src/lib.rs", "line": 3 }]));
    let stock = o.part("stock/src/lib.rs", NOW);
    assert_eq!((&stock["path"], &stock["used_by"], &stock["does"]), (&json!("stock"), &json!(["pay"]), &Value::Null));
    assert_eq!(o.part("", NOW)["does"]["text"], "Sells cakes.");
    let r = o.ask(&o.boss, "code.part", json!({ "repo": "shop", "part": "nowhere" }), NOW).unwrap_err();
    assert_eq!(r.code, op::RefusalCode::NotFound);
}

/// A map that followed many changes says the same as one that is made of the result.
#[test]
fn following_changes_gives_the_same_map_as_starting_over() {
    for seed in 0..40 {
        let mut rng = Rng(seed);
        let mut o = Org::new();
        let mut t = shop();
        for _ in 0..12 {
            for _ in 0..=rng.below(3) {
                let names = ["pay", "stock", "web", "docs"];
                let at = names[rng.below(4)];
                let other = names[rng.below(4)];
                let (path, text) = match rng.below(5) {
                    0 => (
                        format!("{at}/Cargo.toml"),
                        format!("[package]\nname = \"{at}\"\n[dependencies]\n{other} = \"1\"\n"),
                    ),
                    1 => (format!("{at}/src/lib.rs"), format!("//! About {}.\nuse {other}::a;\n", rng.below(100))),
                    2 => (format!("{at}/src/b.rs"), format!("fn f() {{ {other}::a() }}\n")),
                    3 => (format!("{at}/a.ts"), format!("import '../{other}/a';\n")),
                    _ => (format!("{at}/README.md"), format!("Number {}.\n", rng.below(100))),
                };
                if rng.one_in(3) {
                    t.remove(&path)
                } else {
                    t.insert(path, text)
                };
            }
            t.insert("last".into(), rng.below(1000).to_string());
            // Now and then the map is behind by more than one change.
            if rng.one_in(3) {
                let files: Vec<(&str, &str)> = t.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
                o.tip = Some(o.branch("main", o.tip, &files, NOW));
            } else {
                o.push(&t, NOW);
            }
        }
        o.read(NOW);
        let mut fresh = Org::new();
        fresh.push(&t, NOW);
        assert_eq!(o.parts(NOW), fresh.parts(NOW), "seed {seed}");
    }
}

#[test]
fn a_part_stands_out_when_it_changes_often_and_no_person_looks() {
    let mut o = Org::new();
    let mut t = shop();
    o.push(&t, NOW);
    let unseen = |o: &Org, now: u64| {
        let map = o.ok(&o.boss, "code.map", json!({ "repo": "shop" }), now);
        let all = map["parts"].as_array().unwrap().iter();
        all.filter(|p| !p["unseen"].is_null())
            .map(|p| format!("{} {}", p["path"].as_str().unwrap(), p["unseen"]))
            .collect::<Vec<_>>()
    };
    for n in 1..=5 {
        t.insert("pay/src/lib.rs".into(), format!("// {n}\n"));
        o.push(&t, NOW + n * DAY);
    }
    assert_eq!(unseen(&o, NOW + 6 * DAY), Vec::<String>::new(), "it is not long ago yet");
    let later = NOW + 8 * DAY;
    assert_eq!(unseen(&o, later), ["pay 6"]);

    // Whatever a program does for them is not a person looking.
    let program = Actor { client: Some("helper".into()), ..o.boss.clone() };
    let input = json!({ "repo": "shop", "path": "pay/src/lib.rs" });
    assert_eq!(o.ok(&program, "code.note_read", input.clone(), later)["by_person"], false);
    o.ok(&o.boss, "code.note_read", json!({ "repo": "shop", "path": "stock/src/lib.rs" }), later);
    assert_eq!(unseen(&o, later), ["pay 6"], "they read something else");
    o.ok(&o.boss, "code.note_read", input, later);
    assert_eq!(unseen(&o, later), Vec::<String>::new());
    let looked = o.part("pay", later)["looks"].clone();
    assert_eq!(looked, json!([{ "how": "read", "at": later, "by": null, "subject": null }]));

    // It begins again after that.
    for n in 1..=5 {
        t.insert("pay/src/lib.rs".into(), format!("// again {n}\n"));
        o.push(&t, later + n * DAY);
    }
    assert_eq!(unseen(&o, later + 6 * DAY), Vec::<String>::new());
    assert_eq!(unseen(&o, later + 8 * DAY), ["pay 5"]);
}

#[test]
fn a_review_by_a_person_is_known_for_the_files_it_was_about() {
    let mut o = Org::new();
    o.push(&shop(), NOW);
    let ann = o.ok(&o.boss, "access.add_member", json!({ "name": "Ann", "kind": "person" }), NOW)["id"].clone();
    let place = format!("repo:{}", o.repo);
    o.ok(&o.boss, "access.give", json!({ "place": place, "to": { "member": ann }, "level": "write" }), NOW);
    let ann = Actor { in_person: true, ..Actor::member(ann.as_str().unwrap(), "web") };
    let mut t = shop();
    t.insert("pay/src/card.rs".into(), "// new\n".into());
    let files: Vec<(&str, &str)> = t.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect();
    let head = o.branch("cards", None, &files, NOW);
    let input = json!({ "repo": "shop", "branch": "cards", "title": "Cards", "description": "Why." });
    let pull = o.ok(&o.boss, "pulls.create", input, NOW)["pull"]["id"].clone();
    let review = json!({ "pull": pull, "head": head });
    let program = Actor { client: Some("helper".into()), ..ann.clone() };
    o.ok(&program, "pulls.approve", review.clone(), NOW + 1);
    assert_eq!(o.part("pay", NOW + 1)["looks"], json!([]));
    o.ok(&ann, "pulls.approve", review, NOW + 2);
    let approved = json!([{ "how": "approved", "at": NOW + 2, "by": ann.member, "subject": format!("pull:{pull}") }]);
    assert_eq!(o.part("pay", NOW + 3)["looks"], approved);
    assert_eq!(o.part("stock", NOW + 3)["looks"], json!([]));

    // A map that is made later finds it too.
    let repo = o.repo.clone();
    let forget = move |tx: &mut Tx| {
        let m = tx.get::<map::MapOf>(&repo)?.unwrap();
        map::forget(tx, &m.repo, usize::MAX)?;
        let r = tx.get(&repo)?.unwrap();
        map::soon(tx, &r)?;
        Ok(Value::Null)
    };
    o.engine.system("r", "test", NOW + 4, forget).unwrap();
    o.read(NOW + 4);
    assert_eq!(o.part("pay", NOW + 5)["looks"], approved);
}

#[test]
fn a_description_is_marked_and_a_person_has_the_last_word() {
    let mut o = Org::new();
    let mut t = shop();
    o.push(&t, NOW);
    let program = Actor { client: Some("helper".into()), ..o.boss.clone() };
    let say = |who: &Actor, text: &str| {
        o.ask(who, "code.describe_part", json!({ "repo": "shop", "part": "stock", "text": text }), NOW)
    };
    let said = say(&program, "Counts the cakes.").unwrap()["does"].clone();
    assert_eq!(
        (&said["text"], &said["written_by"], &said["out_of_date"]),
        (&json!("Counts the cakes."), &json!("program"), &json!(false))
    );
    assert_eq!(said["commit"], json!(o.tip));
    let said = say(&o.boss, "Knows what is on the shelves.").unwrap()["does"].clone();
    assert_eq!((&said["written_by"], &said["by"]["member"]), (&json!("person"), &json!(o.boss.member)));
    assert!(say(&program, "Counts the cakes.").unwrap_err().message.starts_with("A person wrote this"));
    assert!(say(&program, "").is_err());
    assert!(say(&o.boss, &"a".repeat(1001)).is_err());

    // A change elsewhere leaves it as it is.
    t.insert("pay/src/lib.rs".into(), "// other\n".into());
    o.push(&t, NOW + 1);
    assert_eq!(o.part("stock", NOW + 1)["does"]["out_of_date"], false);
    t.insert("stock/src/lib.rs".into(), "// other\n".into());
    o.push(&t, NOW + 2);
    let does = o.part("stock", NOW + 2)["does"].clone();
    assert_eq!((&does["out_of_date"], &does["text"]), (&json!(true), &json!("Knows what is on the shelves.")));
    let input = json!({ "repo": "shop", "part": "stock", "text": "" });
    assert_eq!(o.ok(&o.boss, "code.describe_part", input, NOW + 3)["does"], Value::Null);
}

#[test]
fn a_model_describes_what_nobody_has_and_never_replaces_a_person() {
    let mut o = Org::new();
    let mut t = shop();
    t.insert("web/shelf.ts".into(), "export function draw() {}\n".into());
    o.push(&t, NOW);
    let ask = |o: &Org, parts: Value| {
        o.ask(&o.boss, "code.write_descriptions", json!({ "repo": "shop", "parts": parts }), NOW)
    };
    assert!(ask(&o, Value::Null).unwrap_err().message.starts_with("No model is connected yet"));
    let model = json!({ "name": "big", "context": 400_000, "output": 4000, "costs": { "input": 1, "output": 5 } });
    let input = json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "a-secret-key", "models": [model], "uses": ["descriptions"] });
    o.ok(&o.boss, "providers.connect", input, NOW);

    // Of what the code does not say itself. Asked twice, it is done once.
    assert_eq!(ask(&o, Value::Null).unwrap()["parts"], json!(["stock", "web"]));
    ask(&o, Value::Null).unwrap();
    assert_eq!(o.ok(&o.boss, "code.map", json!({ "repo": "shop" }), NOW)["writing"], 2);
    let work = |o: &Org| while app::words::work(&o.engine, "r", NOW).unwrap() {};
    o.script.answers(|ask| {
        let agents::talk::Turn::Told(told) = &ask.turns[0] else { panic!("not told") };
        assert!(!told.contains("Takes money"), "it is shown only the part it describes: {told}");
        let shown = if told.contains("web/shelf.ts\n  draw\n") { "Draws the shelves." } else { "Knows what is there." };
        vec![("describe", json!({ "text": shown }))]
    });
    work(&o);
    let heard = |o: &Org| o.script.heard.lock().unwrap().len();
    assert_eq!(heard(&o), 2);
    let does = o.part("web", NOW)["does"].clone();
    assert_eq!(
        (&does["text"], &does["written_by"], &does["model"]),
        (&json!("Draws the shelves."), &json!("program"), &json!("big"))
    );
    assert_eq!((&does["out_of_date"], &does["commit"]), (&json!(false), &json!(o.tip)));
    assert_eq!(ask(&o, Value::Null).unwrap()["parts"], json!([]));

    // Out of date once its code changes, and then written again. What a person says stays.
    t.insert("web/shelf.ts".into(), "export function paint() {}\n".into());
    t.insert("stock/src/lib.rs".into(), "pub struct Room;\n".into());
    o.push(&t, NOW);
    assert_eq!(o.part("web", NOW)["does"]["out_of_date"], true);
    assert_eq!(ask(&o, Value::Null).unwrap()["parts"], json!(["stock", "web"]));
    o.ok(&o.boss, "code.describe_part", json!({ "repo": "shop", "part": "stock", "text": "Our shelves." }), NOW);
    work(&o);
    assert_eq!(o.part("web", NOW)["does"]["out_of_date"], false);
    assert_eq!(o.part("stock", NOW)["does"]["text"], "Our shelves.");
    assert!(ask(&o, json!(["stock"])).unwrap_err().message.starts_with("A person described stock"));

    // If nothing comes of it, the map says why, and it can be asked again.
    o.script.answers(|_| vec![("say", json!("I would rather not."))]);
    ask(&o, json!(["pay"])).unwrap();
    work(&o);
    let map = o.ok(&o.boss, "code.map", json!({ "repo": "shop" }), NOW);
    assert_eq!(
        (&map["writing"], &map["problem"]),
        (&json!(0), &json!("The model did not describe it. Ask again, or write it yourself."))
    );
    assert_eq!(o.part("pay", NOW)["does"]["text"], "Takes money.");
}
