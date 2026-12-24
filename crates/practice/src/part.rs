//! What a prepared answer looks like when it is written down, and what is checked before it is used.

use regex::Regex;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// One role that the practice model can play.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// The name of its file.
    #[serde(skip)]
    pub name: String,
    /// What it is for, in a sentence to people.
    pub about: String,
    /// What someone can try to see it. Empty if there is nothing in particular.
    #[serde(default)]
    pub r#try: String,
    /// All of these have to be in what the model is told at first, or it is for another part.
    #[serde(default)]
    pub when: Vec<Pattern>,
    /// Tools that it needs, which tell agents, drafts and questions apart.
    #[serde(default)]
    pub tools: Vec<String>,
    /// What it takes from what it is told at first. If one is not there, it is for another part.
    #[serde(default)]
    pub find: BTreeMap<String, Pattern>,
    /// Its answers, one after another.
    pub says: Vec<Line>,
    /// Answers for one of several cases, reached through `then`.
    #[serde(default)]
    pub scenes: BTreeMap<String, Vec<Line>>,
}

/// One answer of the model.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    /// Waits until the last results have this, by asking for the same again.
    #[serde(default)]
    pub until: Option<Pattern>,
    /// What it takes from the last results. It gives up if one is not there.
    #[serde(default)]
    pub find: BTreeMap<String, Pattern>,
    /// What it thinks aloud.
    #[serde(default)]
    pub thought: String,
    /// What it says.
    #[serde(default)]
    pub text: String,
    /// The tools it calls, each a name and an input. `<<name>>` stands for something it found.
    #[serde(default)]
    pub uses: Vec<(String, Value)>,
    /// Where it goes on, depending on what comes back. The next line, if nothing fits.
    #[serde(default)]
    pub then: Vec<Turn>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    pub heard: Pattern,
    pub scene: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "String")]
pub struct Pattern(pub Regex);
impl TryFrom<String> for Pattern {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        Regex::new(&text).map(Pattern).map_err(|e| e.to_string())
    }
}
impl Pattern {
    /// The first group, or all of it if there is none.
    pub fn find<'a>(&self, text: &'a str) -> Option<&'a str> {
        let c = self.0.captures(text)?;
        c.get(1).or_else(|| c.get(0)).map(|m| m.as_str())
    }
}

/// Reads a part, and refuses one that could go wrong while it is played.
pub fn read(name: &str, text: &str) -> Result<Part, String> {
    let mut p: Part = toml::from_str(text).map_err(|e| format!("{name}: {e}"))?;
    p.name = name.into();
    let known: BTreeSet<String> = p.find.keys().cloned().collect();
    lines(&p, &p.says, known, &mut BTreeSet::new()).map_err(|e| format!("{name}: {e}"))?;
    Ok(p)
}

/// Follows every way through the part, and checks that each answer only uses what was found before.
fn lines(p: &Part, all: &[Line], mut known: BTreeSet<String>, seen: &mut BTreeSet<String>) -> Result<(), String> {
    if all.is_empty() {
        return Err("there has to be something to say".into());
    }
    for (n, l) in all.iter().enumerate() {
        known.extend(l.find.keys().cloned());
        if l.uses.is_empty() && l.text.is_empty() {
            return Err(format!("answer {} says nothing and uses nothing", n + 1));
        }
        let mut names = names(&l.text);
        names.extend(self::names(&l.thought));
        l.uses.iter().for_each(|(_, input)| in_value(input, &mut names));
        for name in names {
            let (name, change) = name.split_once('|').unwrap_or((&name, ""));
            if !known.contains(name) {
                return Err(format!("answer {} uses <<{name}>>, which was not found before", n + 1));
            }
            if !crate::play::CHANGES.contains(&change) {
                return Err(format!("answer {} changes <<{name}>> by {change}, which is not known", n + 1));
            }
        }
        for t in &l.then {
            let scene = p.scenes.get(&t.scene).ok_or_else(|| format!("there is no scene {}", t.scene))?;
            // A scene that is on the way to itself could be played for ever.
            if !seen.insert(t.scene.clone()) {
                return Err(format!("the scene {} can come twice", t.scene));
            }
            lines(p, scene, known.clone(), seen)?;
            seen.remove(&t.scene);
        }
    }
    Ok(())
}
/// What stands between `<<` and `>>`.
fn names(text: &str) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    crate::play::put(text, |name, how| {
        all.insert(if how.is_empty() { name.to_owned() } else { format!("{name}|{how}") });
        String::new()
    });
    all
}
fn in_value(v: &Value, all: &mut BTreeSet<String>) {
    match v {
        Value::String(s) => all.extend(names(s)),
        Value::Array(a) => a.iter().for_each(|v| in_value(v, all)),
        Value::Object(o) => o.values().for_each(|v| in_value(v, all)),
        _ => {}
    }
}
