//! A stand-in for a model: one that works, dawdles, is cut off, refuses, does not answer, and asks
//! for things that make no sense. It checks what every provider would check of a conversation, and
//! that no request is larger than what was set aside for it allowed.

use crate::rng::Rng;
use agents::talk::{Answer, Ask, Block, Failure, Kind, Models, Raw, Stop, Trouble, Turn, Use, Used};
use kernel::{Actor, Engine};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Mutex;

pub struct Mind {
    rng: Mutex<Rng>,
    /// The latest of each conversation, by the task it began with.
    known: Mutex<BTreeMap<String, Vec<Turn>>>,
}
impl Mind {
    pub fn new(seed: u64) -> Mind {
        Mind { rng: Mutex::new(Rng(seed)), known: Mutex::default() }
    }
}
/// Every byte counts as a token, which is the most there can be.
fn size(ask: &Ask) -> u64 {
    let turns = ask.turns.iter().map(|t| match t {
        Turn::Told(t) => t.len(),
        Turn::Results(all) => all.iter().map(|d| d.text.len() + d.id.len()).sum(),
        Turn::Model { raw, .. } => raw.content.to_string().len(),
    });
    let tools = ask.tools.iter().map(|t| t.about.len() + t.input.to_string().len());
    (ask.system.len() + turns.sum::<usize>() + tools.sum::<usize>()) as u64
}
/// What was said before stays as it was, and everything asked for has its result.
pub fn check(old: Option<&Vec<Turn>>, ask: &Ask) {
    if let Some(old) = old {
        let fresh = !ask.turns.iter().any(|t| matches!(t, Turn::Model { .. }));
        assert!(fresh || ask.turns.starts_with(old), "history was changed: {:?}", ask.turns);
    }
    assert!(matches!(ask.turns[0], Turn::Told(_)));
    for (n, t) in ask.turns.iter().enumerate() {
        let Turn::Model { blocks, .. } = t else { continue };
        let asked: Vec<&str> =
            blocks.iter().filter_map(|b| if let Block::Use(u) = b { Some(u.id.as_str()) } else { None }).collect();
        match ask.turns.get(n + 1) {
            Some(Turn::Results(r)) => assert_eq!(asked, r.iter().map(|d| d.id.as_str()).collect::<Vec<_>>()),
            next => assert!(asked.is_empty() && matches!(next, Some(Turn::Told(_))), "{next:?} after {asked:?}"),
        }
    }
}
impl Models for Mind {
    fn answer(&self, ask: &Ask) -> Result<Answer, Failure> {
        let mut rng = self.rng.lock().unwrap();
        let Turn::Told(task) = &ask.turns[0] else { panic!("a conversation begins with its task") };
        check(self.known.lock().unwrap().insert(task.clone(), ask.turns.clone()).as_ref(), ask);
        assert_eq!(ask.to.key, crate::runs::MODEL_KEY);
        let fail = |trouble, may_cost| Err(Failure { trouble, why: "It is a stand-in.".into(), may_cost });
        let run = task.split_whitespace().nth(1).unwrap_or_default().to_owned();
        let mut ticket = || {
            let id = format!("u{}", rng.roll());
            let input = json!({ "team": "core", "title": format!("did {run} {id}") });
            Block::Use(Use { id, name: "use".into(), input: json!({ "operation": "tickets.create", "input": input }) })
        };
        let (a, b) = (ticket(), ticket());
        let finish = |how: &str| json!({ "outcome": how, "summary": "All of it.", "produced": ["ticket:x"] });
        let text = |t: &str| Block::Text(t.into());
        let mut stop = Stop::Use;
        let folding = matches!(ask.turns.last(), Some(Turn::Told(t)) if t.starts_with("This conversation is almost"));
        let blocks = match rng.below(24) {
            0 => return fail(Trouble::Busy, false),
            1 => return fail(Trouble::Busy, true),
            2 if rng.one_in(3) => return fail(Trouble::Invalid, false),
            3 if rng.one_in(3) => {
                stop = Stop::Refused;
                vec![text("No")]
            }
            4 => {
                stop = Stop::Length;
                vec![text("I will"), a]
            }
            5 => {
                stop = Stop::End;
                vec![]
            }
            _ if folding => {
                stop = Stop::End;
                vec![text("I was at it.")]
            }
            6 | 7 => vec![plan(&mut rng)],
            8 => vec![tool(&mut rng, "find", json!({ "words": "create tickets" }))],
            9 => vec![tool(&mut rng, "fly", json!({})), tool(&mut rng, "use", json!([])), a],
            // Not allowed, since the workflow does not let it.
            10 => vec![tool(&mut rng, "use", json!({ "operation": "access.create_team", "input": { "name": "X" } }))],
            11..=13 => vec![Block::Thought("Two things.".into()), a, b],
            14 => {
                stop = Stop::End;
                vec![text("That is all.")]
            }
            15 => vec![tool(&mut rng, "finish", finish("failed"))],
            17 | 20..=23 if ask.tools.iter().any(|t| t.name == "run") => {
                let mut command = || {
                    let id = format!("u{}", rng.roll());
                    let input = json!({ "command": format!("do {id}") });
                    Block::Use(Use { id, name: "run".into(), input })
                };
                vec![command(), command()]
            }
            18 | 19 if ask.tools.iter().any(|t| t.name == "helper") => {
                let many = rng.one_in(2);
                let mut help = || {
                    let id = format!("u{}", rng.roll());
                    let agent = if ask.system.starts_with("You are a,") { "b" } else { "a" };
                    let mut input = json!({ "agent": agent, "task": format!("Work {run} helping {id}") });
                    if rng.one_in(3) {
                        input["wait"] = json!(false);
                    }
                    if rng.one_in(2) {
                        input["dollars"] = json!(0.05);
                    }
                    Block::Use(Use { id, name: "helper".into(), input })
                };
                if many { vec![help(), a, help()] } else { vec![help()] }
            }
            16 => vec![tool(&mut rng, "finish", json!({ "outcome": "splendid" }))],
            _ => vec![a, tool(&mut rng, "finish", finish("done")), b],
        };
        let raw = json!(blocks);
        let output = (raw.to_string().len() as u64).min(ask.most);
        let input = size(ask);
        let read = if rng.one_in(2) { input / 2 } else { 0 };
        let used = Used { input: input - read, output, cache_read: read, cache_write: 0 };
        Ok(Answer { blocks, raw: Raw { kind: Kind::Compatible, content: raw }, stop, used })
    }
}
fn tool(rng: &mut Rng, name: &str, input: Value) -> Block {
    Block::Use(Use { id: format!("u{}", rng.roll()), name: name.into(), input })
}
fn plan(rng: &mut Rng) -> Block {
    let done = rng.one_in(2);
    tool(rng, "plan", json!({ "milestones": [{ "text": "Look", "done": done }, { "text": "Do it", "done": false }] }))
}

/// Records nobody may read, as the simulation has to see them.
pub fn hidden<R: kernel::Record>(e: &Engine, now: u64) -> Vec<R> {
    let all =
        |v: &kernel::View| v.as_system("the simulation checks", |v| Ok(v.list::<R>(&(), None, usize::MAX)?.items));
    loop {
        if let Ok(r) = e.look("runs", Actor::nobody("system"), now, all) {
            return r.0;
        }
    }
}
