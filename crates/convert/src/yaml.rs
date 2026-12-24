//! YAML as pipelines use it: with names for parts that are used again, in the order it was
//! written, and with the line of everything.

use saphyr_parser::{Event, Parser, ScalarStyle};
use std::collections::BTreeMap;

/// Parts can be used again inside of parts, which makes a short text very large.
const MOST: usize = 50_000;

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// The text, and whether it stands there without quotes, so that `3` is a number.
    Text(String, bool),
    List(Vec<Yaml>),
    Map(Vec<(String, Yaml)>),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Yaml {
    pub line: usize,
    pub what: What,
}
static NOTHING: Yaml = Yaml { line: 0, what: What::Text(String::new(), true) };

impl Yaml {
    pub fn get(&self, name: &str) -> &Yaml {
        self.map().iter().find(|(k, _)| k == name).map_or(&NOTHING, |(_, v)| v)
    }
    pub fn has(&self, name: &str) -> bool {
        self.map().iter().any(|(k, _)| k == name)
    }
    pub fn map(&self) -> &[(String, Yaml)] {
        if let What::Map(m) = &self.what { m } else { &[] }
    }
    pub fn list(&self) -> &[Yaml] {
        if let What::List(l) = &self.what { l } else { &[] }
    }
    /// A list, or the one thing that stands in its place.
    pub fn all(&self) -> Vec<&Yaml> {
        match &self.what {
            What::List(l) => l.iter().collect(),
            _ if self.is_nothing() => vec![],
            _ => vec![self],
        }
    }
    pub fn texts(&self) -> Vec<String> {
        self.all().into_iter().filter_map(Yaml::text).map(Into::into).collect()
    }
    pub fn text(&self) -> Option<&str> {
        match &self.what {
            What::Text(t, plain) if !(*plain && matches!(t.as_str(), "" | "~" | "null")) => Some(t),
            _ => None,
        }
    }
    pub fn is_nothing(&self) -> bool {
        matches!(&self.what, What::Text(..)) && self.text().is_none()
    }
    pub fn is(&self, text: &str) -> bool {
        self.text() == Some(text)
    }
    pub fn number(&self) -> Option<f64> {
        self.text().and_then(|t| t.parse().ok())
    }
    /// The value as it is meant: numbers and yes or no without quotes are that.
    pub fn json(&self) -> serde_json::Value {
        match &self.what {
            What::Text(t, true) => match t.as_str() {
                "" | "~" | "null" => serde_json::Value::Null,
                "true" => true.into(),
                "false" => false.into(),
                // `22.10` is a version here more often than a number.
                t => t.parse::<i64>().map_or_else(|_| t.into(), Into::into),
            },
            What::Text(t, false) => t.as_str().into(),
            What::List(l) => l.iter().map(Yaml::json).collect(),
            What::Map(m) => m.iter().map(|(k, v)| (k.clone(), v.json())).collect::<serde_json::Map<_, _>>().into(),
        }
    }
    fn size(&self) -> usize {
        1 + match &self.what {
            What::Text(..) => 0,
            What::List(l) => l.iter().map(Yaml::size).sum(),
            What::Map(m) => m.iter().map(|(_, v)| v.size()).sum(),
        }
    }
}

enum Open {
    List(usize, usize, Vec<Yaml>),
    /// With the name that waits for its value.
    Map(usize, usize, Vec<(String, Yaml)>, Option<String>),
}

pub fn read(text: &str) -> Result<Yaml, String> {
    let mut open: Vec<Open> = Vec::new();
    let mut named: BTreeMap<usize, Yaml> = BTreeMap::new();
    let mut size = 0;
    for event in Parser::new_from_str(text) {
        let (event, span) = event.map_err(|e| format!("This is not YAML: {e}."))?;
        let line = span.start.line();
        let (name, done) = match event {
            Event::Scalar(t, style, name, _) => {
                (name, Yaml { line, what: What::Text(t.into_owned(), style == ScalarStyle::Plain) })
            }
            Event::Alias(name) => (0, named.get(&name).cloned().ok_or("A part is used inside itself.")?),
            Event::SequenceStart(..) | Event::MappingStart(..) if open.len() > 100 => {
                return Err(format!("Too many things are inside each other in line {line}."));
            }
            Event::SequenceStart(name, _) => {
                open.push(Open::List(name, line, vec![]));
                continue;
            }
            Event::MappingStart(name, _) => {
                open.push(Open::Map(name, line, vec![], None));
                continue;
            }
            Event::SequenceEnd | Event::MappingEnd => match open.pop() {
                Some(Open::List(name, line, l)) => (name, Yaml { line, what: What::List(l) }),
                Some(Open::Map(name, line, m, _)) => (name, Yaml { line, what: What::Map(merged(m)) }),
                None => return Err("This is not YAML.".into()),
            },
            // One file has one pipeline.
            Event::DocumentEnd => return Ok(NOTHING.clone()),
            _ => continue,
        };
        size += done.size();
        if size > MOST {
            return Err("This is too large once every part is put where it is used.".into());
        }
        if name > 0 {
            named.insert(name, done.clone());
        }
        match open.last_mut() {
            None => return Ok(done),
            Some(Open::List(_, _, l)) => l.push(done),
            Some(Open::Map(_, _, m, waits)) => match waits.take() {
                Some(k) => {
                    m.push((k, done));
                }
                None => *waits = Some(done.text().unwrap_or_default().to_owned()),
            },
        }
    }
    Ok(NOTHING.clone())
}
/// `<<` brings in what another part says, unless it is said here.
fn merged(m: Vec<(String, Yaml)>) -> Vec<(String, Yaml)> {
    let (others, mut own): (Vec<_>, Vec<_>) = m.into_iter().partition(|(k, _)| k == "<<");
    for (_, other) in others {
        for o in other.all() {
            for (k, v) in o.map() {
                if !own.iter().any(|(mine, _)| mine == k) {
                    own.push((k.clone(), v.clone()));
                }
            }
        }
    }
    own
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_are_used_again_and_do_not_grow_without_end() {
        let y = read("base: &b\n  image: node\n  tag: 1\njob:\n  <<: *b\n  tag: '2'\n  steps: [a, *b]\n").unwrap();
        let job = y.get("job");
        assert_eq!((job.get("image").text(), job.get("tag").json()), (Some("node"), "2".into()));
        assert_eq!((job.line, job.get("steps").list()[1].get("tag").json()), (5, 1.into()));
        let mut bomb = "a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n".to_owned();
        for n in 1..12 {
            let of = vec![format!("*a{}", n - 1); 10].join(", ");
            bomb += &format!("a{n}: &a{n} [{of}]\n");
        }
        assert!(read(&bomb).unwrap_err().contains("too large"));
        assert!(read("a: [").is_err());
        assert!(read("a: &x [*x]").is_err());
        assert!(read("").unwrap().is_nothing());
    }
    proptest::proptest! {
        #[test]
        fn any_text_can_be_tried(t in "[-a-z:&*\\[\\]{}<|>'\" #\n]{0,80}") {
            let _ = read(&t);
        }
    }
}
