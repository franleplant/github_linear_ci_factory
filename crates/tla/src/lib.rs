//! Reads the TLA+ models in `spec/tla` and says what they allow.
//!
//! TLC checks that a model keeps its promises. This says whether something that happened is a step of
//! that same model, from the same file, so that nobody has to write the model down a second time in
//! Rust. It knows the part of TLA+ that our models use, for steps and states, and nothing about what
//! has to happen in the end. `tests/tlc.rs` compares it with TLC.
//!
//! It has no input or output, and stops after a number of steps that the caller chooses.

mod eval;
mod parse;
mod value;

pub use eval::{State, Trouble};
pub use value::Value;

use parse::{Def, Module};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A model with everything it extends.
#[derive(Debug)]
pub struct Model {
    module: Module,
    steps: BTreeSet<Arc<str>>,
}

/// What is allowed after a state, for one choice of constants.
#[derive(Clone, Debug)]
pub struct Allowed<'m> {
    pub model: &'m Model,
    pub constants: BTreeMap<Arc<str>, Value>,
    /// How many steps of working out a question may take.
    pub most: u64,
}

impl Model {
    /// `files` are the model and the files of our own that it extends, in any order. The model is the
    /// one that no other extends.
    pub fn read(files: &[&str]) -> Result<Model, String> {
        let mut all = files.iter().map(|f| parse::module(f)).collect::<Result<Vec<_>, _>>()?;
        let known: Vec<String> = all.iter().map(|m| m.name.clone()).collect();
        for m in &all {
            for e in &m.extends {
                if !known.contains(e) && !["Naturals", "Integers", "Sequences", "FiniteSets"].contains(&&**e) {
                    return Err(format!("{} extends {e}, which is not here", m.name));
                }
            }
        }
        let top = known.iter().position(|n| !all.iter().any(|m| m.extends.contains(n)));
        let mut module = all.remove(top.ok_or("these files extend each other")?);
        for m in all {
            module.constants.extend(m.constants);
            module.variables.extend(m.variables);
            module.defs.extend(m.defs);
        }
        let steps = eval::steps(&module);
        Ok(Model { module, steps })
    }
    pub fn name(&self) -> &str {
        &self.module.name
    }
    pub fn variables(&self) -> impl Iterator<Item = &str> {
        self.module.variables.iter().map(|v| &**v)
    }
    pub fn constants(&self) -> impl Iterator<Item = &str> {
        self.module.constants.iter().map(|v| &**v)
    }
    /// Why a definition cannot be used, if so.
    pub fn is_clear(&self, name: &str) -> Result<(), String> {
        match self.module.defs.get(name) {
            Some(Ok(_)) => Ok(()),
            Some(Err(e)) => Err(e.clone()),
            None => Err(format!("{name} is not defined")),
        }
    }
}

impl Allowed<'_> {
    fn run<'a>(&'a self, now: &'a State) -> eval::Run<'a> {
        let defs: &BTreeMap<Arc<str>, Result<Arc<Def>, String>> = &self.model.module.defs;
        eval::Run {
            defs,
            variables: &self.model.module.variables,
            steps: &self.model.steps,
            constants: &self.constants,
            now,
            left: Cell::new(self.most),
        }
    }
    /// The states in which a definition such as `Init` is true.
    pub fn first(&self, init: &str) -> Result<BTreeSet<State>, Trouble> {
        // `Init` names its variables without a prime, so it is read as if it were a step.
        let empty = State::new();
        let body = parse::primed(&self.model.module, init).map_err(Trouble::Unclear)?;
        let mut out = BTreeSet::new();
        self.run(&empty).act(&body, None, State::new(), &mut out)?;
        self.whole(out)
    }
    /// Every state that an action such as `Claim` leads to with these arguments. None if it is not
    /// allowed now.
    pub fn next(&self, now: &State, action: &str, args: &[Value]) -> Result<BTreeSet<State>, Trouble> {
        let mut out = BTreeSet::new();
        self.run(now).act_named(action, args, &mut out)?;
        self.whole(out)
    }
    /// What something is worth in a state, such as whether an invariant is true.
    pub fn value(&self, now: &State, name: &str) -> Result<Value, Trouble> {
        self.run(now).eval(&parse::Exp::Name(name.into()), None, None)
    }
    fn whole(&self, all: BTreeSet<State>) -> Result<BTreeSet<State>, Trouble> {
        match all.iter().flat_map(|s| self.model.module.variables.iter().find(|v| !s.contains_key(*v))).next() {
            Some(v) => Err(Trouble::Unclear(format!("the step does not say what becomes of {v}"))),
            None => Ok(all),
        }
    }
}
