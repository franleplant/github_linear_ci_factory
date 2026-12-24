//! Works out expressions, and the states that an action leads to, the way TLC does.

use crate::parse::{Bound, Def, Exp, Infix, Module};
use crate::value::Value;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

type Name = Arc<str>;
/// One value for each variable.
pub type State = BTreeMap<Name, Value>;

/// Why something has no answer. Never a sign that the product did something wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// It took more steps than allowed.
    TooLong,
    /// The model says something that this crate, or TLA+ itself, gives no meaning to.
    Unclear(String),
}
type Answer<T> = Result<T, Trouble>;

fn unclear<T>(why: impl Into<String>) -> Answer<T> {
    Err(Trouble::Unclear(why.into()))
}

/// What a name stands for inside an expression. The latest is found first.
#[derive(Clone, Copy)]
pub(crate) struct Scope<'a> {
    name: &'a str,
    is: Local<'a>,
    outer: Option<&'a Scope<'a>>,
}
#[derive(Clone, Copy)]
pub(crate) enum Local<'a> {
    Value(&'a Value),
    /// From `LET`, with what was known there.
    Def(&'a Arc<Def>),
}
pub(crate) type Env<'a> = Option<&'a Scope<'a>>;

pub(crate) struct Run<'m> {
    pub defs: &'m BTreeMap<Name, Result<Arc<Def>, String>>,
    pub variables: &'m [Name],
    /// The definitions that say something about the next state.
    pub steps: &'m BTreeSet<Name>,
    pub constants: &'m BTreeMap<Name, Value>,
    pub now: &'m State,
    pub left: Cell<u64>,
}

/// The next state, as far as it is known.
type Next = State;

impl Run<'_> {
    fn count(&self) -> Answer<()> {
        match self.left.get().checked_sub(1) {
            Some(n) => {
                self.left.set(n);
                Ok(())
            }
            None => Err(Trouble::TooLong),
        }
    }
    fn def(&self, name: &str) -> Answer<&Arc<Def>> {
        match self.defs.get(name) {
            Some(Ok(d)) => Ok(d),
            Some(Err(e)) => unclear(format!("{name}: {e}")),
            None => unclear(format!("{name} is not defined")),
        }
    }

    pub fn eval(&self, e: &Exp, env: Env, next: Option<&Next>) -> Answer<Value> {
        self.count()?;
        let val = |e: &Exp| self.eval(e, env, next);
        let yes = |e: &Exp| self.truth(e, env, next);
        Ok(match e {
            Exp::Bool(b) => Value::Bool(*b),
            Exp::Int(n) => Value::Int(*n),
            Exp::Text(s) => Value::Text(s.clone()),
            Exp::Name(n) => self.name(n, env, next)?,
            Exp::Old => self.name("@", env, next)?,
            Exp::Call(n, args) => self.call(n, args, env, next)?,
            Exp::Prime(e) => {
                let Some(next) = next else { return unclear("the next state is asked for where there is none") };
                match &**e {
                    Exp::Name(n) if self.variables.contains(n) => match next.get(n) {
                        Some(v) => v.clone(),
                        None => return unclear(format!("{n}' is used before it is known")),
                    },
                    // Everything in it is about the next state then.
                    e => Run { now: next, left: self.left.clone(), ..*self }.moved(self, e, env)?,
                }
            }
            Exp::Unchanged(e) => {
                let mut same = true;
                for n in self.named(e)? {
                    same &= next.and_then(|x| x.get(&n)) == self.now.get(&n);
                }
                Value::Bool(same)
            }
            Exp::Not(e) => Value::Bool(!yes(e)?),
            Exp::Minus(e) => Value::Int(int(&val(e)?)?.saturating_neg()),
            Exp::Domain(e) => match val(e)? {
                Value::Fun(f) => Value::set(f.keys().cloned()),
                v => return unclear(format!("DOMAIN of {v}")),
            },
            Exp::Subsets(e) => {
                let of = val(e)?;
                let mut all = vec![BTreeSet::new()];
                for x in set(&of)? {
                    self.left.set(self.left.get().saturating_sub(all.len() as u64));
                    self.count()?;
                    let with = |s: &BTreeSet<Value>| s.iter().chain([x]).cloned().collect::<BTreeSet<_>>();
                    let with: Vec<_> = all.iter().map(with).collect();
                    all.extend(with);
                }
                Value::set(all.into_iter().map(|s| Value::Set(Arc::new(s))))
            }
            Exp::All(all) => {
                for e in all {
                    if !yes(e)? {
                        return Ok(Value::Bool(false));
                    }
                }
                Value::Bool(true)
            }
            Exp::Any(all) => {
                for e in all {
                    if yes(e)? {
                        return Ok(Value::Bool(true));
                    }
                }
                Value::Bool(false)
            }
            Exp::Infix(op, a, b) => self.infix(*op, a, b, env, next)?,
            Exp::Exists(bounds, body) => {
                let mut found = false;
                self.each(bounds, env, next, &mut |env| {
                    found = self.truth(body, env, next)?;
                    Ok(!found)
                })?;
                Value::Bool(found)
            }
            Exp::Every(bounds, body) => {
                let mut all = true;
                self.each(bounds, env, next, &mut |env| {
                    all = self.truth(body, env, next)?;
                    Ok(all)
                })?;
                Value::Bool(all)
            }
            Exp::Set(all) => Value::set(all.iter().map(val).collect::<Answer<Vec<_>>>()?),
            Exp::Seq(all) => Value::seq(all.iter().map(val).collect::<Answer<Vec<_>>>()?),
            Exp::Record(all) => {
                let mut f = BTreeMap::new();
                for (n, e) in all {
                    f.insert(Value::Text(n.clone()), val(e)?);
                }
                Value::Fun(Arc::new(f))
            }
            Exp::Filter(names, of, keep) => {
                let mut out = BTreeSet::new();
                for x in set(&val(of)?)? {
                    let mut keeps = |env: Env| self.truth(keep, env, next);
                    let kept = match &names[..] {
                        [n] => keeps(Some(&Scope { name: n, is: Local::Value(x), outer: env }))?,
                        parts => {
                            let all: Vec<Value> = seq(x)?.into_iter().cloned().collect();
                            bind(parts, &all, env, &mut keeps)?
                        }
                    };
                    if kept {
                        out.insert(x.clone());
                    }
                }
                Value::Set(Arc::new(out))
            }
            Exp::Image(e, bounds) => {
                let mut out = BTreeSet::new();
                self.each(bounds, env, next, &mut |env| {
                    out.insert(self.eval(e, env, next)?);
                    Ok(true)
                })?;
                Value::Set(Arc::new(out))
            }
            Exp::Function(bounds, e) => {
                let [(names, of)] = &bounds[..] else { return unclear("a function of several things") };
                let [n] = &names[..] else { return unclear("a function of several things") };
                let mut f = BTreeMap::new();
                for x in set(&val(of)?)? {
                    let env = Scope { name: n, is: Local::Value(x), outer: env };
                    f.insert(x.clone(), self.eval(e, Some(&env), next)?);
                }
                Value::Fun(Arc::new(f))
            }
            Exp::Functions(..) => return unclear("a set of functions is only good for asking what is in it"),
            Exp::Except(f, all) => {
                let mut v = val(f)?;
                for (way, e) in all {
                    let way = way.iter().map(val).collect::<Answer<Vec<_>>>()?;
                    v = self.replaced(&v, &way, e, env, next)?;
                }
                v
            }
            Exp::At(f, at) => {
                let f = val(f)?;
                let x = match &at[..] {
                    [one] => val(one)?,
                    several => Value::seq(several.iter().map(val).collect::<Answer<Vec<_>>>()?),
                };
                match f.of(&x) {
                    Some(v) => v.clone(),
                    None => return unclear(format!("{f} at {x}")),
                }
            }
            Exp::If(three) => {
                if yes(&three.0)? {
                    val(&three.1)?
                } else {
                    val(&three.2)?
                }
            }
            Exp::Case(all, other) => match self.case(all, other.as_deref(), env, next)? {
                Some(e) => val(e)?,
                None => return unclear("no CASE applies"),
            },
            Exp::Let(defs, e) => self.with(defs, env, &mut |env| self.eval(e, env, next))?,
            Exp::Lambda(..) => return unclear("LAMBDA where a value belongs"),
        })
    }
    /// An expression about the next state, whose steps count for `whole`.
    fn moved(&self, whole: &Run, e: &Exp, env: Env) -> Answer<Value> {
        let v = self.eval(e, env, None);
        whole.left.set(self.left.get());
        v
    }
    fn case<'e>(
        &self,
        all: &'e [(Exp, Exp)],
        other: Option<&'e Exp>,
        env: Env,
        next: Option<&Next>,
    ) -> Answer<Option<&'e Exp>> {
        for (when, e) in all {
            if self.truth(when, env, next)? {
                return Ok(Some(e));
            }
        }
        Ok(other)
    }
    fn with<T>(&self, defs: &[(Name, Arc<Def>)], env: Env, f: &mut dyn FnMut(Env) -> Answer<T>) -> Answer<T> {
        match defs.split_first() {
            None => f(env),
            Some(((name, def), rest)) => self.with(rest, Some(&Scope { name, is: Local::Def(def), outer: env }), f),
        }
    }
    /// Calls `f` for every choice, until it says that it has seen enough.
    fn each(
        &self,
        bounds: &[Bound],
        env: Env,
        next: Option<&Next>,
        f: &mut dyn FnMut(Env) -> Answer<bool>,
    ) -> Answer<bool> {
        let Some(((names, of), rest)) = bounds.split_first() else { return f(env) };
        let of = self.eval(of, env, next)?;
        self.pick(names, set(&of)?, rest, env, next, f)
    }
    fn pick(
        &self,
        names: &[Name],
        of: &BTreeSet<Value>,
        rest: &[Bound],
        env: Env,
        next: Option<&Next>,
        f: &mut dyn FnMut(Env) -> Answer<bool>,
    ) -> Answer<bool> {
        let Some((n, names)) = names.split_first() else { return self.each(rest, env, next, f) };
        for x in of {
            let env = Scope { name: n, is: Local::Value(x), outer: env };
            if !self.pick(names, of, rest, Some(&env), next, f)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn truth(&self, e: &Exp, env: Env, next: Option<&Next>) -> Answer<bool> {
        match self.eval(e, env, next)? {
            Value::Bool(b) => Ok(b),
            v => unclear(format!("{v} is neither true nor false")),
        }
    }
    fn name(&self, n: &str, env: Env, next: Option<&Next>) -> Answer<Value> {
        let mut at = env;
        while let Some(s) = at {
            if s.name == n {
                return match s.is {
                    Local::Value(v) => Ok(v.clone()),
                    Local::Def(d) => self.eval(&d.body, s.outer, next),
                };
            }
            at = s.outer;
        }
        if let Some(v) = self.now.get(n).or_else(|| self.constants.get(n)) {
            return Ok(v.clone());
        }
        let d = self.def(n)?;
        if !d.params.is_empty() {
            return unclear(format!("{n} without what it is about"));
        }
        self.eval(&d.body, None, next)
    }
    fn call(&self, n: &Name, args: &[Exp], env: Env, next: Option<&Next>) -> Answer<Value> {
        let val = |e: &Exp| self.eval(e, env, next);
        if !self.defs.contains_key(n) {
            match (&**n, args) {
                ("Cardinality", [s]) => return Ok(Value::Int(set(&val(s)?)?.len() as i64)),
                ("Len", [s]) => return Ok(Value::Int(seq(&val(s)?)?.len() as i64)),
                ("Append", [s, x]) => {
                    let s = val(s)?;
                    return Ok(Value::seq(seq(&s)?.into_iter().cloned().chain([val(x)?])));
                }
                ("SubSeq", [s, from, to]) => {
                    let (s, from, to) = (val(s)?, int(&val(from)?)?, int(&val(to)?)?);
                    let all = (1..).zip(seq(&s)?).filter(|(i, _)| (from..=to).contains(i));
                    return Ok(Value::seq(all.map(|(_, v)| v.clone())));
                }
                ("SelectSeq", [s, Exp::Lambda(names, keep)]) if names.len() == 1 => {
                    let s = val(s)?;
                    let mut out = Vec::new();
                    for x in seq(&s)? {
                        let env = Scope { name: &names[0], is: Local::Value(x), outer: env };
                        if self.truth(keep, Some(&env), next)? {
                            out.push(x.clone());
                        }
                    }
                    return Ok(Value::seq(out));
                }
                _ => {}
            }
        }
        let args = args.iter().map(val).collect::<Answer<Vec<_>>>()?;
        let (d, outer) = self.meant(n, env)?;
        bind(&d.params, &args, outer, &mut |env| self.eval(&d.body, env, next))
    }
    /// The definition that a name stands for here, and what was known where it was made.
    fn meant<'a>(&'a self, n: &str, env: Env<'a>) -> Answer<(&'a Arc<Def>, Env<'a>)> {
        let mut at = env;
        while let Some(s) = at {
            if let (true, Local::Def(d)) = (s.name == n, s.is) {
                return Ok((d, s.outer));
            }
            at = s.outer;
        }
        Ok((self.def(n)?, None))
    }
    fn replaced(&self, f: &Value, way: &[Value], e: &Exp, env: Env, next: Option<&Next>) -> Answer<Value> {
        let Some((x, rest)) = way.split_first() else {
            return self.eval(e, Some(&Scope { name: "@", is: Local::Value(f), outer: env }), next);
        };
        let Value::Fun(all) = f else { return unclear(format!("EXCEPT of {f}")) };
        // Outside its domain, a function stays as it is.
        let Some(old) = all.get(x) else { return Ok(f.clone()) };
        let new = self.replaced(old, rest, e, env, next)?;
        let mut all = (**all).clone();
        all.insert(x.clone(), new);
        Ok(Value::Fun(Arc::new(all)))
    }
    /// Whether something is in a set, without making sets that never end.
    fn within(&self, x: &Value, of: &Exp, env: Env, next: Option<&Next>) -> Answer<bool> {
        match of {
            Exp::Name(n) if &**n == "Nat" => Ok(matches!(x, Value::Int(n) if *n >= 0)),
            Exp::Name(n) if &**n == "Int" => Ok(matches!(x, Value::Int(_))),
            Exp::Functions(from, to) => {
                let (Value::Fun(f), from) = (x, self.eval(from, env, next)?) else { return Ok(false) };
                if !f.keys().eq(set(&from)?) {
                    return Ok(false);
                }
                for v in f.values() {
                    if !self.within(v, to, env, next)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            Exp::Subsets(of) => {
                for v in set(x)? {
                    if !self.within(v, of, env, next)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            of => Ok(set(&self.eval(of, env, next)?)?.contains(x)),
        }
    }
    fn infix(&self, op: Infix, a: &Exp, b: &Exp, env: Env, next: Option<&Next>) -> Answer<Value> {
        let val = |e: &Exp| self.eval(e, env, next);
        let number = |f: fn(i64, i64) -> i64| Ok(Value::Int(f(int(&val(a)?)?, int(&val(b)?)?)));
        let order = |f: fn(&i64, &i64) -> bool| Ok(Value::Bool(f(&int(&val(a)?)?, &int(&val(b)?)?)));
        let sets = |f: fn(&BTreeSet<Value>, &BTreeSet<Value>) -> BTreeSet<Value>| {
            Ok(Value::Set(Arc::new(f(set(&val(a)?)?, set(&val(b)?)?))))
        };
        match op {
            Infix::Implies => Ok(Value::Bool(!self.truth(a, env, next)? || self.truth(b, env, next)?)),
            Infix::Same => Ok(Value::Bool(self.truth(a, env, next)? == self.truth(b, env, next)?)),
            Infix::Or | Infix::And => unclear("a list is read as a list"),
            Infix::Eq => Ok(Value::Bool(val(a)? == val(b)?)),
            Infix::Ne => Ok(Value::Bool(val(a)? != val(b)?)),
            Infix::Lt => order(i64::lt),
            Infix::Gt => order(i64::gt),
            Infix::Le => order(i64::le),
            Infix::Ge => order(i64::ge),
            Infix::In => Ok(Value::Bool(self.within(&val(a)?, b, env, next)?)),
            Infix::NotIn => Ok(Value::Bool(!self.within(&val(a)?, b, env, next)?)),
            Infix::Within => Ok(Value::Bool(set(&val(a)?)?.is_subset(set(&val(b)?)?))),
            Infix::Union => sets(|a, b| a | b),
            Infix::Both => sets(|a, b| a & b),
            Infix::Without => sets(|a, b| a - b),
            Infix::To => {
                let (a, b) = (int(&val(a)?)?, int(&val(b)?)?);
                if b.saturating_sub(a) > 1_000_000 {
                    return Err(Trouble::TooLong);
                }
                Ok(Value::set((a..=b).map(Value::Int)))
            }
            Infix::Add => number(i64::saturating_add),
            Infix::Sub => number(i64::saturating_sub),
            Infix::Times => number(i64::saturating_mul),
            Infix::Pairs => {
                let (a, b) = (val(a)?, val(b)?);
                let mut out = BTreeSet::new();
                for x in set(&a)? {
                    for y in set(&b)? {
                        self.count()?;
                        out.insert(Value::seq([x.clone(), y.clone()]));
                    }
                }
                Ok(Value::Set(Arc::new(out)))
            }
            Infix::Then => {
                let (a, b) = (val(a)?, val(b)?);
                Ok(Value::seq(seq(&a)?.into_iter().chain(seq(&b)?).cloned()))
            }
        }
    }

    /// The variables that an expression like `<<a, b>>`, or a name for one, lists.
    fn named(&self, e: &Exp) -> Answer<Vec<Name>> {
        Ok(match e {
            Exp::Name(n) if self.variables.contains(n) => vec![n.clone()],
            Exp::Name(n) => self.named(&self.def(n)?.body)?,
            Exp::Seq(all) => {
                let mut out = Vec::new();
                for e in all {
                    out.extend(self.named(e)?);
                }
                out
            }
            _ => return unclear("UNCHANGED of something else than variables"),
        })
    }
    fn is_step(&self, e: &Exp) -> bool {
        says_next(e, self.steps)
    }

    /// Adds to `out` what can come of `next` when `e` is true as well.
    pub fn act(&self, e: &Exp, env: Env, next: Next, out: &mut BTreeSet<Next>) -> Answer<()> {
        self.count()?;
        if !self.is_step(e) {
            if self.truth(e, env, Some(&next))? {
                out.insert(next);
            }
            return Ok(());
        }
        match e {
            Exp::All(all) => {
                let mut states = BTreeSet::from([next]);
                for e in all {
                    let mut after = BTreeSet::new();
                    for s in states {
                        self.act(e, env, s, &mut after)?;
                    }
                    states = after;
                }
                out.append(&mut states);
            }
            Exp::Any(all) => {
                for e in all {
                    self.act(e, env, next.clone(), out)?;
                }
            }
            Exp::Exists(bounds, body) => {
                self.each(bounds, env, Some(&next), &mut |env| {
                    self.act(body, env, next.clone(), out)?;
                    Ok(true)
                })?;
            }
            Exp::If(three) => {
                let e = if self.truth(&three.0, env, Some(&next))? { &three.1 } else { &three.2 };
                self.act(e, env, next, out)?;
            }
            Exp::Case(all, other) => match self.case(all, other.as_deref(), env, Some(&next))? {
                Some(e) => self.act(e, env, next, out)?,
                None => return unclear("no CASE applies"),
            },
            Exp::Let(defs, e) => self.with(defs, env, &mut |env| self.act(e, env, next.clone(), out))?,
            Exp::Unchanged(e) => {
                let mut next = next;
                for n in self.named(e)? {
                    let Some(old) = self.now.get(&n) else { return unclear(format!("{n} has no value")) };
                    match next.get(&n) {
                        Some(new) if new != old => return Ok(()),
                        Some(_) => {}
                        None => drop(next.insert(n, old.clone())),
                    }
                }
                out.insert(next);
            }
            Exp::Infix(op @ (Infix::Eq | Infix::In), a, b) if self.unknown(a, &next).is_some() => {
                let Some(n) = self.unknown(a, &next) else { return Ok(()) };
                let v = self.eval(b, env, Some(&next))?;
                let all = if *op == Infix::Eq { vec![&v] } else { set(&v)?.iter().collect() };
                for v in all {
                    let mut next = next.clone();
                    next.insert(n.clone(), v.clone());
                    out.insert(next);
                }
            }
            Exp::Name(n) if self.steps.contains(n) => {
                let (d, outer) = self.meant(n, env)?;
                self.act(&d.body, outer, next, out)?;
            }
            Exp::Call(n, args) if self.steps.contains(n) => {
                let (d, outer) = self.meant(n, env)?;
                let args = args.iter().map(|e| self.eval(e, env, Some(&next))).collect::<Answer<Vec<_>>>()?;
                bind(&d.params, &args, outer, &mut |env| self.act(&d.body, env, next.clone(), out))?;
            }
            e => {
                if self.truth(e, env, Some(&next))? {
                    out.insert(next);
                }
            }
        }
        Ok(())
    }
    /// The variable in `x'`, if its next value is not known yet.
    fn unknown<'e>(&self, e: &'e Exp, next: &Next) -> Option<&'e Name> {
        match e {
            Exp::Prime(e) => match &**e {
                Exp::Name(n) if self.variables.contains(n) && !next.contains_key(n) => Some(n),
                _ => None,
            },
            _ => None,
        }
    }
    pub fn act_named(&self, name: &str, args: &[Value], out: &mut BTreeSet<Next>) -> Answer<()> {
        let d = self.def(name)?;
        bind(&d.params, args, None, &mut |env| self.act(&d.body, env, Next::new(), out))
    }
}

/// Calls `f` with each name standing for its value.
fn bind<T>(names: &[Name], values: &[Value], env: Env, f: &mut dyn FnMut(Env) -> Answer<T>) -> Answer<T> {
    match (names.split_first(), values.split_first()) {
        (Some((name, names)), Some((v, values))) => {
            bind(names, values, Some(&Scope { name, is: Local::Value(v), outer: env }), f)
        }
        (None, None) => f(env),
        _ => unclear("another number of values than of names"),
    }
}

/// Whether an expression says something about the next state.
fn says_next(e: &Exp, steps: &BTreeSet<Name>) -> bool {
    let is = |e: &Exp| says_next(e, steps);
    let any = |all: &[Exp]| all.iter().any(is);
    let bound = |all: &[Bound]| all.iter().any(|(_, e)| is(e));
    match e {
        Exp::Prime(_) | Exp::Unchanged(_) => true,
        Exp::Bool(_) | Exp::Int(_) | Exp::Text(_) | Exp::Old => false,
        Exp::Name(n) => steps.contains(n),
        Exp::Call(n, args) => steps.contains(n) || any(args),
        Exp::Not(e) | Exp::Minus(e) | Exp::Domain(e) | Exp::Subsets(e) | Exp::Lambda(_, e) => is(e),
        Exp::All(all) | Exp::Any(all) | Exp::Set(all) | Exp::Seq(all) => any(all),
        Exp::Infix(_, a, b) | Exp::Functions(a, b) => is(a) || is(b),
        Exp::Exists(b, e) | Exp::Every(b, e) | Exp::Image(e, b) | Exp::Function(b, e) => bound(b) || is(e),
        Exp::Record(all) => all.iter().any(|(_, e)| is(e)),
        Exp::Filter(_, a, b) => is(a) || is(b),
        Exp::Except(e, all) => is(e) || all.iter().any(|(way, e)| any(way) || is(e)),
        Exp::At(e, at) => is(e) || any(at),
        Exp::If(three) => is(&three.0) || is(&three.1) || is(&three.2),
        Exp::Case(all, other) => all.iter().any(|(a, b)| is(a) || is(b)) || other.as_deref().is_some_and(is),
        Exp::Let(defs, e) => defs.iter().any(|(_, d)| is(&d.body)) || is(e),
    }
}
/// The definitions that say something about the next state, directly or through another. Those inside
/// a `LET` are among them, and have a name of their own in our models.
pub(crate) fn steps(m: &Module) -> BTreeSet<Name> {
    fn inside<'e>(e: &'e Exp, all: &mut Vec<(&'e Name, &'e Exp)>) {
        match e {
            Exp::Let(defs, e) => {
                all.extend(defs.iter().map(|(n, d)| (n, &d.body)));
                inside(e, all);
            }
            Exp::All(list) | Exp::Any(list) => list.iter().for_each(|e| inside(e, all)),
            Exp::Exists(_, e) => inside(e, all),
            Exp::If(three) => {
                inside(&three.1, all);
                inside(&three.2, all);
            }
            _ => {}
        }
    }
    let mut all: Vec<(&Name, &Exp)> = Vec::new();
    for (n, d) in &m.defs {
        if let Ok(d) = d {
            all.push((n, &d.body));
            inside(&d.body, &mut all);
        }
    }
    let mut found = BTreeSet::new();
    loop {
        let before = found.len();
        for (n, e) in &all {
            if !found.contains(*n) && says_next(e, &found) {
                found.insert((*n).clone());
            }
        }
        if found.len() == before {
            return found;
        }
    }
}

fn int(v: &Value) -> Answer<i64> {
    match v {
        Value::Int(n) => Ok(*n),
        v => unclear(format!("{v} is not a number")),
    }
}
fn set(v: &Value) -> Answer<&BTreeSet<Value>> {
    match v {
        Value::Set(s) => Ok(s),
        v => unclear(format!("{v} is not a set")),
    }
}
fn seq(v: &Value) -> Answer<Vec<&Value>> {
    match v {
        Value::Fun(f) if f.keys().zip(1..).all(|(k, n)| *k == Value::Int(n)) => Ok(f.values().collect()),
        v => unclear(format!("{v} is not a sequence")),
    }
}
