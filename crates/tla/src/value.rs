use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

/// A value of TLA+. A sequence is a function from 1, 2, 3 and so on, and a record one from names, as
/// in TLA+ itself.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Value {
    Bool(bool),
    Int(i64),
    /// Also stands for what TLC calls a model value.
    Text(Arc<str>),
    Set(Arc<BTreeSet<Value>>),
    Fun(Arc<BTreeMap<Value, Value>>),
}

impl Value {
    pub fn text(s: &str) -> Value {
        Value::Text(s.into())
    }
    pub fn set(all: impl IntoIterator<Item = Value>) -> Value {
        Value::Set(Arc::new(all.into_iter().collect()))
    }
    pub fn fun(all: impl IntoIterator<Item = (Value, Value)>) -> Value {
        Value::Fun(Arc::new(all.into_iter().collect()))
    }
    pub fn seq(all: impl IntoIterator<Item = Value>) -> Value {
        Value::fun((1..).map(Value::Int).zip(all))
    }
    /// The value of a function at a name, such as a field of a record.
    pub fn at(&self, name: &str) -> Option<&Value> {
        self.of(&Value::text(name))
    }
    pub fn of(&self, x: &Value) -> Option<&Value> {
        match self {
            Value::Fun(f) => f.get(x),
            _ => None,
        }
    }
    /// The members of a set, or what a function gives, in order.
    pub fn members(&self) -> Vec<&Value> {
        match self {
            Value::Set(s) => s.iter().collect(),
            Value::Fun(f) => f.values().collect(),
            _ => vec![],
        }
    }
}
impl From<&str> for Value {
    fn from(s: &str) -> Value {
        Value::text(s)
    }
}
impl From<bool> for Value {
    fn from(b: bool) -> Value {
        Value::Bool(b)
    }
}
impl From<i64> for Value {
    fn from(n: i64) -> Value {
        Value::Int(n)
    }
}

/// As TLA+ writes it, for messages.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let list = |f: &mut fmt::Formatter, all: Vec<String>| write!(f, "{}", all.join(", "));
        match self {
            Value::Bool(b) => write!(f, "{}", if *b { "TRUE" } else { "FALSE" }),
            Value::Int(n) => write!(f, "{n}"),
            Value::Text(s) => write!(f, "\"{s}\""),
            Value::Set(s) => {
                write!(f, "{{")?;
                list(f, s.iter().map(ToString::to_string).collect())?;
                write!(f, "}}")
            }
            Value::Fun(m) if m.keys().zip(1..).all(|(k, n)| *k == Value::Int(n)) => {
                write!(f, "<<")?;
                list(f, m.values().map(ToString::to_string).collect())?;
                write!(f, ">>")
            }
            Value::Fun(m) => {
                write!(f, "(")?;
                let all: Vec<_> = m.iter().map(|(k, v)| format!("{k} :> {v}")).collect();
                write!(f, "{})", all.join(" @@ "))
            }
        }
    }
}
