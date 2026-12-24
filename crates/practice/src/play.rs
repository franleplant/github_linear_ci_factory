//! Works out what comes next in a conversation. A pure function of the parts and the conversation.

use crate::part::{Line, Part};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// A conversation, the same for both protocols.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Conversation {
    /// The tools it may call.
    pub tools: Vec<String>,
    /// What it was told at first, and then what it heard after each of its answers.
    pub heard: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Answer {
    /// The part it comes from.
    pub part: String,
    pub thought: String,
    pub text: String,
    pub uses: Vec<(String, Value)>,
    /// How often in a row it has asked for the same because it waits for something.
    pub waited: u32,
}

/// How often it asks for the same before it gives up. With the pauses in [`pause`], about ten minutes.
pub const PATIENCE: u32 = 60;
/// Seconds before it asks for the same again.
pub fn pause(waited: u32) -> u64 {
    u64::from(waited.min(10))
}

/// What can be done to something that was found: `<<name|change>>`.
pub const CHANGES: &[&str] = &["", "first", "word", "number"];
fn change(text: &str, how: &str) -> String {
    let words = || text.split_whitespace().filter(|w| !w.starts_with(['@', '<']));
    match how {
        // The first sentence, without names it is addressed to, as a title.
        "first" => {
            let all = words().collect::<Vec<_>>().join(" ");
            let one = all.split_inclusive(['.', '?', '!']).next().unwrap_or_default();
            one.trim_end_matches('.').chars().take(100).collect()
        }
        // The longest word, which most often tells what it is about.
        "word" => {
            let plain = |w: &str| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
            words().map(plain).rev().max_by_key(|w| w.chars().count()).unwrap_or_default()
        }
        _ => text.to_owned(),
    }
}

type Found = BTreeMap<String, String>;
/// Puts something in each `<<name>>` or `<<name|change>>`, and leaves a `<<` that belongs to a command.
pub fn put(text: &str, mut what: impl FnMut(&str, &str) -> String) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(">>") {
        let place = before
            .rsplit_once("<<")
            .filter(|(_, n)| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '|')));
        if let Some((start, name)) = place {
            let (name, how) = name.split_once('|').unwrap_or((name, ""));
            out += start;
            out += &what(name, how);
        } else {
            out += before;
            out += ">>";
        }
        rest = after;
    }
    out + rest
}
fn fill(text: &str, found: &Found) -> String {
    put(text, |name, how| found.get(name).map(|v| change(v, how)).unwrap_or_default())
}
fn fill_all(v: &Value, found: &Found) -> Value {
    match v {
        Value::String(s) => {
            let text = fill(s, found);
            let is_number = s.starts_with("<<") && s.ends_with("|number>>");
            match text.parse::<u64>() {
                Ok(n) if is_number => n.into(),
                _ => text.into(),
            }
        }
        Value::Array(a) => a.iter().map(|v| fill_all(v, found)).collect(),
        Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), fill_all(v, found))).collect(),
        v => v.clone(),
    }
}
/// Results are JSON, so text in them is written with escapes.
fn unescaped(text: &str) -> String {
    serde_json::from_str(&format!("\"{text}\"")).unwrap_or_else(|_| text.to_owned())
}

/// The part for a conversation, and what it found in what it was told.
fn cast<'a>(parts: &'a [Part], c: &Conversation) -> Option<(&'a Part, Found)> {
    let told = c.heard.first().map_or("", String::as_str);
    parts.iter().find_map(|p| {
        let fits = p.when.iter().all(|w| w.0.is_match(told)) && p.tools.iter().all(|t| c.tools.contains(t));
        let find =
            |(name, pattern): (&String, &crate::part::Pattern)| Some((name.clone(), pattern.find(told)?.to_owned()));
        fits.then(|| p.find.iter().map(find).collect::<Option<Found>>()).flatten().map(|found| (p, found))
    })
}

/// The answer to a conversation.
pub fn answer(parts: &[Part], c: &Conversation) -> Answer {
    let Some((part, mut found)) = cast(parts, c) else {
        return Answer {
            text: "This is a practice model, and it has no answer prepared for this.".into(),
            ..Answer::default()
        };
    };
    let (mut scene, mut at): (&[Line], usize) = (&part.says, 0);
    let mut last = Answer { part: part.name.clone(), ..Answer::default() };
    // Goes through all it has answered so far, to know where it is.
    for (n, heard) in c.heard.iter().enumerate() {
        if n > 0 && last.waited == 0 {
            let line = scene.get(at.saturating_sub(1));
            let turn = line.and_then(|l| l.then.iter().find(|t| t.heard.0.is_match(heard)));
            if let Some(next) = turn.and_then(|t| part.scenes.get(&t.scene)) {
                (scene, at) = (next, 0);
            }
        }
        // After its last answer it can only repeat it, such as when someone said more meanwhile.
        let Some(line) = scene.get(at).or(scene.last()) else { break };
        if line.until.as_ref().is_some_and(|u| !u.0.is_match(heard)) {
            last.waited += 1;
            last.thought = "It is not there yet, so I look again.".into();
            if last.waited > PATIENCE {
                return stuck(c, part, "what it waited for did not come");
            }
            continue;
        }
        for (name, pattern) in &line.find {
            match pattern.find(heard) {
                Some(text) => found.insert(name.clone(), unescaped(text)),
                // It was found when this line was played the first time.
                None if at >= scene.len() => None,
                None => return stuck(c, part, &format!("the last answer has no {name} in it")),
            };
        }
        last = Answer {
            part: part.name.clone(),
            thought: fill(&line.thought, &found),
            text: fill(&line.text, &found),
            uses: line.uses.iter().map(|(name, input)| (name.clone(), fill_all(input, &found))).collect(),
            waited: 0,
        };
        at = (at + 1).min(scene.len());
    }
    last
}

/// Says plainly that it cannot go on.
fn stuck(c: &Conversation, part: &Part, why: &str) -> Answer {
    let text = format!(
        "This is a practice model with prepared answers. It could not go on with the one called {}, because {why}.",
        part.name
    );
    let can_finish = c.tools.iter().any(|t| t == "finish");
    let uses =
        if can_finish { vec![("finish".into(), json!({ "outcome": "failed", "summary": text }))] } else { vec![] };
    let text = if can_finish { String::new() } else { text };
    Answer { part: part.name.clone(), text, uses, ..Answer::default() }
}
