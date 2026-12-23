//! A stand-in for a model that says what a test wants it to say.

use agents::talk::{Answer, Ask, Block, Failure, Kind, Models, Raw, Stop, Use, Used};
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

type Lines = VecDeque<Vec<(&'static str, Value)>>;
type Answers = dyn Fn(&Ask) -> Vec<(&'static str, Value)> + Send + Sync;

#[derive(Default)]
pub struct Script {
    lines: Mutex<Lines>,
    /// For agents that work side by side: what each says, by its name.
    of: Mutex<BTreeMap<String, Lines>>,
    /// Works out every answer from what is asked, if it is set.
    answers: Mutex<Option<Box<Answers>>>,
    /// Every request, in order.
    pub heard: Mutex<Vec<Ask>>,
}
impl Script {
    /// What to ask for next, one list for each answer. `say` is not a tool: it only speaks.
    pub fn says(&self, lines: Vec<Vec<(&'static str, Value)>>) {
        self.lines.lock().unwrap().extend(lines);
    }
    pub fn says_as(&self, agent: &str, lines: Vec<Vec<(&'static str, Value)>>) {
        self.of.lock().unwrap().entry(agent.into()).or_default().extend(lines);
    }
    /// From now on, answers with what this makes of each request.
    pub fn answers(&self, f: impl Fn(&Ask) -> Vec<(&'static str, Value)> + Send + Sync + 'static) {
        *self.answers.lock().unwrap() = Some(Box::new(f));
    }
}
impl Models for Script {
    fn answer(&self, ask: &Ask) -> Result<Answer, Failure> {
        self.heard.lock().unwrap().push(ask.clone());
        let mut of = self.of.lock().unwrap();
        let own = of.iter_mut().find(|(name, _)| ask.system.starts_with(&format!("You are {name}, ")));
        let made = self.answers.lock().unwrap().as_ref().map(|f| f(ask));
        let next = match own {
            _ if made.is_some() => made,
            Some((_, lines)) => lines.pop_front(),
            None => self.lines.lock().unwrap().pop_front(),
        };
        let next = next.expect("the script is over");
        let block = |(n, (name, input)): (usize, (&str, Value))| match name {
            "say" => Block::Text(input.as_str().unwrap_or_default().into()),
            _ => Block::Use(Use { id: format!("{}-{n}", ask.turns.len()), name: name.into(), input }),
        };
        let blocks: Vec<Block> = next.into_iter().enumerate().map(block).collect();
        let raw = Raw { kind: Kind::Compatible, content: json!(blocks) };
        let used = Used { input: 1000, output: 100, cache_read: 0, cache_write: 0 };
        let stop = if blocks.iter().any(|b| matches!(b, Block::Use(_))) { Stop::Use } else { Stop::End };
        Ok(Answer { blocks, raw, stop, used })
    }
}
