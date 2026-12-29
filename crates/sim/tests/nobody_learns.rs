//! G8 over the whole registry. An owner does whatever any operation allows in private places, with
//! a different word in every text. Someone without access then asks every operation, naming the same
//! things, and must never be told one of those words or change anything there. An operation is
//! covered from the moment it is added.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use agents::talk::{Answer, Block, Failure, Kind, Minds, Models, Raw, Stop, Use, Used};
use files::store::Files;
use kernel::store::MemStore;
use kernel::{Actor, Engine, Fault, Reply};
use rules::access::Level;
use serde_json::{Value, json};
use sim::inputs::{self, Seen, WORKFLOW};
use sim::rng::Rng;
use sim::world;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use workflows::outside::{Ask, Network, Outside, Unanswered};
use workflows::vault::Vault;

const TEXTS: &[&str] = &[
    "title",
    "text",
    "description",
    "name",
    "goal",
    "reason",
    "progress",
    "findings",
    "next",
    "message",
    "body",
    "summary",
    "note",
    "remarks",
    "about",
    "answer",
    "question",
];

const HELPER: &str = "name = 'Helper'\ninstructions = 'Help.'";

const KEY: &str = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhscHR4f";
const REPORT: &str =
    "<testsuite name='hush0'><testcase classname='hush0' name='hush0'><failure>hush0</failure></testcase></testsuite>";

/// The words in some text, by number.
fn words(text: &str) -> BTreeSet<usize> {
    text.split("hush").skip(1).filter_map(|t| t.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).collect()
}
/// Puts a word into the texts of an input, so that it is known where it came from.
fn mark(rng: &mut Rng, v: &mut Value, field: &str, word: &str) {
    match v {
        Value::Object(o) => o.iter_mut().for_each(|(k, v)| mark(rng, v, k, word)),
        Value::Array(a) => a.iter_mut().for_each(|v| mark(rng, v, field, word)),
        Value::String(s) if s == WORKFLOW => *s = s.replace("Try", word).replace("Built", word),
        Value::String(s) if TEXTS.contains(&field) && !rng.one_in(4) => *s = word.into(),
        _ => {}
    }
}

/// What chance hardly ever finds: a time that is still to come, and the name of the repository, typed
/// again to confirm. Without it an owner is refused every time, and what they do is never looked at.
fn fit(rng: &mut Rng, input: &mut Value, op: &str, now: u64) {
    let (field, with) = match op {
        "chat.schedule" => ("at", json!(now + 100_000)),
        "inbox.put_off" => ("until", json!(now + 100_000)),
        "code.offer_transfer" => ("confirm", json!("hush0")),
        _ => return,
    };
    if input.is_object() && !rng.one_in(4) {
        input[field] = with;
    }
}

/// A model that is done at once, and repeats every word it was told. It cannot give away more than
/// that, so what it says is only hidden from someone if something it read is.
struct Model;
impl Models for Model {
    fn answer(&self, ask: &agents::talk::Ask) -> Result<Answer, Failure> {
        let told = words(&format!("{} {:?}", ask.system, ask.turns));
        let summary = told.iter().fold(String::from("Done."), |all, w| format!("{all} hush{w}"));
        let input = json!({ "outcome": "done", "summary": summary, "produced": [] });
        let blocks = vec![Block::Use(Use { id: "a".into(), name: "finish".into(), input })];
        let raw = Raw { kind: Kind::Compatible, content: json!(blocks) };
        let used = Used { input: 10, output: 10, cache_read: 0, cache_write: 0 };
        Ok(Answer { blocks, raw, stop: Stop::Use, used })
    }
}

/// A network where nothing can be reached.
struct Unplugged;
impl Network for Unplugged {
    fn call(&self, _: &Ask) -> Result<workflows::outside::Answer, Unanswered> {
        Err(Unanswered { may_have_arrived: false, why: "It cannot be reached.".into() })
    }
}

struct Org {
    engine: Engine,
    /// The owner, and someone else who manages the same places, since some things take two.
    insiders: [Actor; 2],
    /// Guests see only where they are invited. Members also see what is open to the organization.
    outsiders: [Actor; 2],
    seen: Seen,
    /// The words of texts that were only ever put where no outsider can read, for each of them.
    hidden: [BTreeSet<usize>; 2],
    now: u64,
}
impl Org {
    fn new() -> Self {
        let files = Files::memory();
        let engine = app::engine(Arc::new(MemStore::default()), files.clone())
            .with(Vault::new(vec![[7; 32]]).unwrap())
            .with(Outside(Arc::new(Unplugged)))
            .with(Minds::new(Arc::new(Model)));
        let w = world::found(&engine, "r");
        let owner = Actor { in_person: true, ..Actor::member(&w.owner, "web") };
        let ask = |op: &str, input: Value| {
            world::ask(&engine, "r", &owner, op, input, None, 1).unwrap_or_else(|e| panic!("{op}: {e:?}")).output
        };
        ask("access.change_team", json!({ "team": "core", "visibility": "private" }));
        let outsiders = ["guest", "member"].map(|role| {
            let m = ask("access.add_member", json!({ "name": role, "kind": "person", "role": role }));
            Actor::member(m["id"].as_str().unwrap(), "mcp")
        });
        let other = ask("access.add_member", json!({ "name": "other", "kind": "person", "role": "admin" }));
        let other = Actor { in_person: true, ..Actor::member(other["id"].as_str().unwrap(), "web") };
        let mut seen = Seen::first();
        let repo = ask("code.create", json!({ "name": "hush0", "visibility": "private" }));
        let id = repo["id"].as_str().unwrap();
        let push = |branch, from, parents: &[objects::Oid], text| {
            let p = world::Pushing { repo: id, branch, from, parents, files: &[("hush0", text)] };
            world::push(&engine, &files, "r", &owner, &p, 1).unwrap()
        };
        let first = push("main", None, &[], "hush0 one");
        let head = push("hush0", None, &[first], "hush0 two").to_string();
        for (field, text) in [
            ("repo", id),
            ("repo", "hush0"),
            ("branch", "hush0"),
            ("path", "hush0"),
            ("at", "main"),
            ("head", &head),
            ("pattern", "main"),
            ("text", HELPER),
            ("commit", &head),
            ("from", &head),
            ("on", "pull:1"),
        ] {
            seen.add(field, text);
        }
        seen.add("place", &format!("repo:{id}"));
        let mut learn = |op: &str, input: Value| {
            let r = ask(op, input);
            seen.learn_from(op, &Value::from(engine.registry().ops[op].output.clone()), &r);
            // An agent that was saved comes with what may be missing for it.
            [&r["id"], &r["agent"]["id"]].into_iter().find(|id| !id.is_null()).cloned().unwrap_or_default()
        };
        let ticket = learn("tickets.create", json!({ "team": "core", "title": "hush0" }));
        for (op, input) in [
            ("access.add_member", json!({ "name": "agent", "kind": "agent" })),
            (
                "code.set_rule",
                json!({ "repo": id, "rule": { "pattern": "main", "queue": true, "checks": ["hush0"] }, "reason": "We agreed on it." }),
            ),
            ("secrets.set", json!({ "place": "team:core", "name": "NPM_TOKEN", "value": "hush0 hush0" })),
            ("pulls.create", json!({ "repo": id, "branch": "hush0", "title": "hush0", "description": "hush0" })),
            ("queue.add", json!({ "pull": 1, "head": head })),
            ("projects.create", json!({ "name": "hush0", "goal": "hush0", "teams": ["core"] })),
            ("initiatives.create", json!({ "name": "hush0", "goal": "hush0", "teams": ["core"] })),
            ("documents.create", json!({ "team": "core", "title": "hush0", "text": "hush0" })),
            ("evidence.add_claim", json!({ "repo": id, "text": "hush0" })),
            (
                "rules.propose",
                json!({ "op": "code.set_rule", "reason": "hush0",
                "input": { "repo": id, "rule": { "pattern": "hush0" }, "reason": "hush0" } }),
            ),
            ("outgoing.create", json!({ "name": "hush0", "url": "https://example.com/hook", "place": "team:core" })),
            (
                "connections.connect",
                json!({ "service": "gitlab", "name": "hush0", "key": "hush0-key", "private": true }),
            ),
            ("code.add_key", json!({ "name": "laptop", "key": KEY })),
            ("chat.add_emoji", json!({ "name": "wave", "base64": "iVBORw0KGgo=" })),
            ("security.report", json!({ "repo": id, "title": "hush0", "description": "hush0" })),
            ("recurring.save", json!({ "team": "core", "title": "hush0", "rhythm": { "days": 3 } })),
            ("proposals.ask", json!({ "team": "core", "goal": "hush0" })),
        ] {
            learn(op, input);
        }
        let report = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, REPORT);
        let file = learn("files.put", json!({ "name": "hush0.xml", "base64": report }));
        learn("evidence.submit", json!({ "repo": id, "commit": head, "format": "junit", "files": [file] }));
        let w = learn("workflows.save", json!({ "place": "team:core", "text": WORKFLOW.replace("Try", "hush0") }));
        learn("workflows.turn_on", json!({ "workflow": w }));
        learn("workflows.start", json!({ "workflow": w }));
        let model = json!({ "name": "big", "context": 100_000, "output": 4000, "costs": { "input": 1, "output": 5 } });
        let input = json!({ "kind": "compatible", "address": "https://models.example.com/v1", "key": "hush0-key", "models": [model], "uses": ["agents", "drafts", "answers", "suggestions", "retellings", "descriptions"] });
        learn("providers.connect", input);
        let agent = learn("agents.save", json!({ "text": HELPER }));
        let text = "name = 'Look'\non = [{ by_hand = true }]\nmay = { write = ['team:core'] }\n[[steps]]\nid = 'look'\n[steps.agent]\nagent = 'Helper'\ntask = 'hush0'\n";
        let w = learn("workflows.save", json!({ "place": "team:core", "text": text }));
        learn("workflows.turn_on", json!({ "workflow": w }));
        let run = learn("workflows.start", json!({ "workflow": w }));
        learn("agents.save", json!({ "agent": agent, "text": HELPER.replace("Help.", "Help well.") }));
        learn("pulls.comment", json!({ "pull": 1, "text": "hush0" }));
        // The report is read in the background, and the agent works there, one step after another.
        for _ in 0..4 {
            for kind in engine.registry().timers.keys() {
                engine.ring("r", kind, 1).unwrap();
            }
            for work in engine.registry().workers.values() {
                work(&engine, "r", 1).unwrap();
            }
        }
        // What only comes about once an agent has worked.
        let about = format!("run:{}", run.as_str().unwrap());
        learn("corrections.propose", json!({ "about": about, "text": "hush0" }));
        let said = json!([{ "by": "person", "text": "hush0" }]);
        learn(
            "moves.send",
            json!({ "agent": "Helper", "place": "team:core", "work": { "next": "hush0", "conversation": said } }),
        );
        learn("fleet.steer", json!({ "of": "team:core", "kind": "priority", "priority": 1, "why": "hush0" }));
        let bead = json!({ "id": "bd-1", "title": "hush0", "description": "hush0", "status": "open", "priority": 2, "issue_type": "task" });
        let bead = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, format!("{bead}\n"));
        let file = learn("files.put", json!({ "name": "issues.jsonl", "base64": bead }));
        let import = learn("imports.start", json!({ "from": "beads", "team": "core", "file": file }));
        let channel = learn("chat.create_channel", json!({ "name": "hush0", "private": true }));
        let draft = learn("agents.draft", json!({ "what": "agent", "wish": "hush0" }));
        let both = learn("agents.compare", json!({ "agent": "Helper", "first": 1, "second": 2, "dollars": 0.1 }));
        seen.add("import", import.as_str().unwrap());
        seen.add("channels", channel.as_str().unwrap());
        seen.add("draft", draft.as_str().unwrap());
        seen.add("comparison", both.as_str().unwrap());
        let batch = ask("evidence.list", json!({ "repo": id }))["batches"][0]["id"].clone();
        seen.add("evidence", &format!("{}.0", batch.as_str().unwrap()));
        for about in ["pull:1", &format!("ticket:{}", ticket.as_str().unwrap())] {
            seen.add("of", about);
        }
        let hidden = [BTreeSet::from([0]), BTreeSet::from([0])];
        Org { outsiders, seen, hidden, now: 10, insiders: [owner.clone(), other], engine }
    }
    fn ask(&self, who: &Actor, op: &str, input: &Value) -> Result<Reply, Fault> {
        let ask = || world::ask(&self.engine, "r", who, op, input.clone(), None, self.now);
        let stopped = |_| Err(Fault::Broken("it stopped the program".into()));
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(ask)).unwrap_or_else(stopped)
    }
    /// What the server does by itself.
    fn work(&self, met: &mut Met) {
        for kind in self.engine.registry().timers.keys() {
            // One that fails is put off by the engine. That it can fail is not what this looks for.
            let _ = self.engine.ring("r", kind, self.now);
        }
        for work in self.engine.registry().workers.values() {
            if let Err(e) = work(&self.engine, "r", self.now) {
                met.wrong.entry("a worker breaks".into()).or_insert_with(|| format!("{e:?}"));
            }
        }
        // The sample project's team is for everyone. What an owner moves there is not hidden any more,
        // which this could not tell from a leak.
        let _ =
            self.ask(&self.insiders[0], "access.change_team", &json!({ "team": "sample", "visibility": "private" }));
    }
    fn position(&self) -> u64 {
        self.engine.look("r", Actor::nobody("system"), self.now, |v| v.position()).unwrap().0
    }
    /// Where something happened after a position in the log that `who` cannot read, and where they can.
    fn places(&self, after: u64, who: &Actor) -> (BTreeSet<String>, BTreeSet<String>) {
        let look = |v: &kernel::View| {
            let (mut no, mut yes) = (BTreeSet::new(), BTreeSet::new());
            for r in v.as_system("a test looks at what happened", |v| v.log(after, 1000))? {
                for e in r.events {
                    // Everyone may change what is their own, such as leaving.
                    let own = e.subject.contains(&who.member) || e.data.to_string().contains(&who.member);
                    let can = own || v.level_for(who, &e.scope)? >= Level::Read;
                    if can { &mut yes } else { &mut no }.insert(e.scope.0);
                }
            }
            Ok((no, yes))
        };
        self.engine.look("r", who.clone(), self.now, look).unwrap().0
    }
    /// Whether a conversation is a channel that someone cannot read.
    fn is_closed_to(&self, who: &Actor, conversation: &Value) -> bool {
        let Some(place) = conversation.as_str().filter(|c| c.starts_with("channel:")) else { return false };
        let level = |v: &kernel::View| v.level_for(who, &kernel::Scope(place.into()));
        self.engine.look("r", who.clone(), self.now, level).unwrap().0 < Level::Read
    }
}

#[derive(Default)]
struct Met {
    /// How often an insider did it, and how often an outsider asked.
    owner: BTreeMap<&'static str, usize>,
    asked: BTreeMap<&'static str, usize>,
    wrong: BTreeMap<String, String>,
    /// Why an insider was refused, and how often.
    refused: BTreeMap<&'static str, BTreeMap<String, usize>>,
}

impl Met {
    fn broke(&mut self, op: &str, input: &Value, e: &Fault) {
        // Operations that need a service this test does not have are not tried further.
        if !matches!(e, Fault::Broken(why) if why.starts_with("this server was started without")) {
            self.wrong.entry(format!("{op} breaks")).or_insert_with(|| format!("{input}: {e:?}"));
        }
    }
}

fn history(seed: u64, met: &mut Met) {
    let mut rng = Rng(seed);
    let mut org = Org::new();
    let ops: Vec<_> = org.engine.registry().ops.values().filter(|o| !o.personal).cloned().collect();
    let mut area = "";
    for n in 1..1500 {
        org.now += [0, 1, 60_000][rng.below(3)];
        let near: Vec<_> = ops.iter().filter(|o| o.name.split('.').next() == Some(area)).collect();
        let op =
            if rng.one_in(2) && !near.is_empty() { near[rng.below(near.len())] } else { &ops[rng.below(ops.len())] };
        let schema = Value::from(op.input.clone());
        let mut input = inputs::make(&mut rng, &org.seen, &schema, &schema, "");
        if rng.one_in(3) {
            // Someone without access. The key of a machine is access, so they have another one.
            if let Some(k) = input.get_mut("key") {
                *k = "another".into();
            }
            let i = rng.below(2);
            let who = org.outsiders[i].clone();
            let before = org.position();
            let answer = org.ask(&who, op.name, &input);
            *met.asked.entry(op.name).or_default() += 1;
            let said = match &answer {
                Ok(r) => r.output.to_string(),
                Err(Fault::Refused(r)) => serde_json::to_string(r).unwrap(),
                Err(e) => {
                    met.broke(op.name, &input, e);
                    continue;
                }
            };
            let given = words(&input.to_string());
            let told: Vec<_> =
                words(&said).intersection(&org.hidden[i]).filter(|w| !given.contains(w)).copied().collect();
            if !told.is_empty() {
                met.wrong
                    .entry(format!("{} tells", op.name))
                    .or_insert_with(|| format!("seed {seed} {n} {who:?} {input}: {said}"));
            }
            if answer.is_ok() && !op.is_query() {
                let (no, _) = org.places(before, &who);
                if !no.is_empty() {
                    met.wrong
                        .entry(format!("{} changes", op.name))
                        .or_insert_with(|| format!("seed {seed} {n} {no:?} {input}: {said}"));
                }
                // They wrote down what they were given here, where others may read it.
                org.hidden.iter_mut().for_each(|h| h.retain(|w| !given.contains(w)));
            }
            continue;
        }
        // Who can see what is set up once and stays, or nothing would be hidden for long.
        if op.name.starts_with("access.") {
            continue;
        }
        if rng.one_in(5) {
            org.work(met);
        }
        mark(&mut rng, &mut input, "", &format!("hush{n}"));
        fit(&mut rng, &mut input, op.name, org.now);
        let before = org.position();
        let r = match org.ask(&org.insiders[rng.below(2)], op.name, &input) {
            Ok(r) => r,
            Err(Fault::Refused(r)) => {
                *met.refused.entry(op.name).or_default().entry(r.message.clone()).or_default() += 1;
                continue;
            }
            Err(e) => {
                met.broke(op.name, &input, &e);
                continue;
            }
        };
        area = op.name.split('.').next().unwrap_or_default();
        *met.owner.entry(op.name).or_default() += 1;
        org.seen.learn_from(op.name, &Value::from(op.output.clone()), &r.output);
        // A connection that was private is opened to everyone, with the name it was given before.
        let opened = op.name == "connections.connect" && input["private"] == false;
        // Everyone is told of an export with private conversations, and what it is for (ACC-13).
        // So whoever gives a secret as the reason has told it.
        if op.name == "exports.start" && input["private"] == true {
            let given = words(&input.to_string());
            org.hidden.iter_mut().for_each(|h| h.retain(|w| !given.contains(w)));
            continue;
        }
        // Whoever is let into a private report reads all of it, and what its repository is called.
        if op.name == "security.let_in" && input["remove"] != true {
            let given = words(&r.output.to_string());
            for (who, hidden) in org.outsiders.iter().zip(&mut org.hidden) {
                if input["member"] == who.member.as_str() {
                    hidden.retain(|w| !given.contains(w));
                }
            }
        }
        for i in 0..2 {
            let (no, yes) = org.places(before, &org.outsiders[i]);
            // Until it is posted, only whoever wrote it has it. Then whoever reads the conversation does.
            let posted_later =
                op.name == "chat.schedule" && !org.is_closed_to(&org.outsiders[i], &input["conversation"]);
            if posted_later {
                continue;
            }
            if yes.is_empty() && !no.is_empty() {
                org.hidden[i].insert(n);
            } else if !op.is_query() {
                let mut given = words(&input.to_string());
                if opened {
                    given.extend(words(&r.output.to_string()));
                }
                // Whoever opens a ticket for a failing case puts what failed where that team reads it.
                if op.name == "evidence.open_ticket" {
                    let which = json!({ "ticket": r.output["ticket"], "full": true });
                    let ticket = org.ask(&org.insiders[0], "tickets.get", &which).unwrap();
                    given.extend(words(&ticket.output.to_string()));
                }
                org.hidden[i].retain(|w| !given.contains(w));
            }
        }
    }
}

#[test]
fn nobody_learns_or_changes_what_they_have_no_access_to() {
    let mut met = Met::default();
    let all: Vec<_> = app::registry().ops.values().filter(|o| !o.personal).map(|o| o.name).collect();
    let never_met = |met: &Met| -> Vec<&str> {
        let never = all.iter().filter(|o| !met.owner.contains_key(*o) && !o.starts_with("access."));
        never.copied().collect()
    };
    // Every operation that is added makes each of the others rarer. So if these histories got to too few,
    // more are tried, and what each of them finds counts as much.
    for seed in 0..400 {
        if seed >= 150 && never_met(&met).len() * 4 < all.len() {
            break;
        }
        history(seed, &mut met);
    }
    let never = never_met(&met);
    println!(
        "{} operations, asked {} times; an insider never got to {} of them: {never:?}",
        all.len(),
        met.asked.values().sum::<usize>(),
        never.len()
    );
    for op in &never {
        let mut why: Vec<_> = met.refused.get(op).into_iter().flatten().collect();
        why.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        println!("  {op}: {:?}", why.iter().take(3).collect::<Vec<_>>());
    }
    for (what, how) in &met.wrong {
        println!("{what}: {}", how.chars().take(2000).collect::<String>());
    }
    assert!(met.wrong.is_empty(), "{:?}", met.wrong.keys());
    assert!(never.len() * 4 < all.len(), "the owner has to get to more of them, or little is hidden");
    assert!(all.iter().all(|o| met.asked.contains_key(o)), "some were never asked");
}

/// What one organization gives another on purpose, with a code or by an answer to a wish.
const BETWEEN: &[&str] = &["chat.join_channel", "code.take_over"];

/// Two organizations in one installation. The first does whatever any operation allows. The owner of
/// the second, who may do anything there, asks every operation for the same things by their names.
fn beside(seed: u64, met: &mut Met) -> (usize, usize) {
    let mut rng = Rng(seed);
    let mut org = Org::new();
    let owner = Actor { in_person: true, ..Actor::member(&world::found(&org.engine, "s").owner, "web") };
    let ops: Vec<_> = org.engine.registry().ops.values().filter(|o| !BETWEEN.contains(&o.name)).cloned().collect();
    // Words in the first organization, and those that the second one was told by this test.
    let (mut theirs, mut given) = (BTreeSet::from([0]), BTreeSet::new());
    for n in 1..1500 {
        org.now += [0, 1, 60_000][rng.below(3)];
        let op = &ops[rng.below(ops.len())];
        let schema = Value::from(op.input.clone());
        let mut input = inputs::make(&mut rng, &org.seen, &schema, &schema, "");
        if rng.one_in(2) {
            mark(&mut rng, &mut input, "", &format!("hush{n}"));
            if let Ok(r) = org.ask(&org.insiders[0], op.name, &input) {
                theirs.extend(words(&input.to_string()));
                org.seen.learn_from(op.name, &Value::from(op.output.clone()), &r.output);
                *met.owner.entry(op.name).or_default() += 1;
            }
            if rng.one_in(5) {
                org.work(met);
            }
            continue;
        }
        given.extend(words(&input.to_string()));
        let before = org.position();
        let ask = || world::ask(&org.engine, "s", &owner, op.name, input.clone(), None, org.now);
        let stopped = |_| Err(Fault::Broken("it stopped the program".into()));
        let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(ask)).unwrap_or_else(stopped);
        *met.asked.entry(op.name).or_default() += 1;
        for work in org.engine.registry().workers.values() {
            let _ = work(&org.engine, "s", org.now);
        }
        let said = match &answer {
            Ok(r) => r.output.to_string(),
            Err(Fault::Refused(r)) => serde_json::to_string(r).unwrap(),
            Err(e) => {
                met.broke(op.name, &input, e);
                continue;
            }
        };
        if words(&said).iter().any(|w| theirs.contains(w) && !given.contains(w)) {
            met.wrong.entry(format!("{} tells", op.name)).or_insert_with(|| format!("seed {seed} {n} {input}: {said}"));
        }
        if org.position() != before {
            met.wrong
                .entry(format!("{} changes", op.name))
                .or_insert_with(|| format!("seed {seed} {n} {input}: {said}"));
        }
    }
    (theirs.len(), theirs.difference(&given).count())
}

#[test]
fn an_organization_learns_and_changes_nothing_of_another_in_the_same_installation() {
    let mut met = Met::default();
    let (mut all, mut kept) = (0, 0);
    for seed in 0..25 {
        let (words, untold) = beside(seed, &mut met);
        all += words;
        kept += untold;
    }
    println!("{} words, {kept} of them never told; asked {} times", all, met.asked.values().sum::<usize>());
    for (what, how) in &met.wrong {
        println!("{what}: {}", how.chars().take(2000).collect::<String>());
    }
    assert!(met.wrong.is_empty(), "{:?}", met.wrong.keys());
    assert!(kept * 3 > all, "too little is hidden for this to show anything");
    let ops = app::registry().ops;
    let missed: Vec<_> = ops.keys().filter(|o| !met.asked.contains_key(*o) && !BETWEEN.contains(o)).collect();
    assert!(missed.is_empty(), "never asked: {missed:?}");
}
