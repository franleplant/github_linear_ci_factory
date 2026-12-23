//! Answers short enough for a model to read (MCP-7). A long one is cut, says so, and says how to
//! get the rest.

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The longest answer given without being asked for all of it, in bytes of JSON. About 6,000
/// words, which is what common clients pass on whole.
pub const LIMIT: usize = 24_000;
/// How much of a text is kept when there are lists to shorten too.
const TEXT: usize = 1_000;

/// Where to start in a text or list that was cut, by its path in the answer.
pub type From = BTreeMap<String, usize>;

fn size(v: &Value) -> usize {
    v.to_string().len()
}

/// Visits every text and list with its path.
fn each(v: &mut Value, path: &str, f: &mut dyn FnMut(&str, &mut Value)) {
    if v.is_string() || v.is_array() {
        f(path, v);
    }
    let inner = |k: &str| if path.is_empty() { k.to_owned() } else { format!("{path}.{k}") };
    match v {
        Value::Object(o) => o.iter_mut().for_each(|(k, v)| each(v, &inner(k), f)),
        Value::Array(a) => a.iter_mut().enumerate().for_each(|(i, v)| each(v, &inner(&i.to_string()), f)),
        _ => {}
    }
}
fn at<'a>(v: &'a mut Value, path: &str) -> Option<&'a mut Value> {
    path.split('.').try_fold(v, |v, part| match v {
        Value::Array(a) => a.get_mut(part.parse::<usize>().ok()?),
        other => other.get_mut(part),
    })
}

/// What was left out, by path: how much is shown, from where, of how much.
type Cuts = Map<String, Value>;

/// The answer, cut to `limit` if it is longer, with what was cut under `_cut`.
pub fn compact(answer: &Value, from: &From, limit: usize) -> Value {
    let mut out = answer.clone();
    let mut cuts = Cuts::new();
    let mut whole: BTreeMap<String, usize> = BTreeMap::new();
    for (path, skip) in from {
        match at(&mut out, path) {
            Some(Value::String(s)) => {
                whole.insert(path.clone(), s.chars().count());
                *s = s.chars().skip(*skip).collect();
            }
            Some(Value::Array(a)) => {
                whole.insert(path.clone(), a.len());
                a.drain(..(*skip).min(a.len()));
            }
            _ => {}
        }
    }
    let note = |cuts: &mut Cuts, path: &str, shown: usize, of: usize| {
        let start = from.get(path).copied().unwrap_or(0);
        let of = whole.get(path).copied().unwrap_or(of);
        cuts.insert(path.into(), json!({ "from": start, "shown": shown, "of": of }));
    };
    // Room for saying what was cut.
    let room = limit.saturating_sub(600);
    while size(&out) > limit {
        let over = size(&out) - room;
        // The longest text if it is most of it, then the largest list, then any long text.
        let (mut text, mut list) = ((0, String::new()), (0, String::new()));
        each(&mut out, "", &mut |path, v| {
            let n = size(v);
            let best = if v.is_string() { &mut text } else { &mut list };
            let can = v.as_array().is_none_or(|a| a.len() > 1) && n > 40;
            if can && n > best.0 {
                *best = (n, path.to_owned());
            }
        });
        let use_text = text.0 > 0 && (list.0 == 0 || text.0 > limit / 2 || (text.0 > 4 * TEXT && list.0 < limit / 2));
        let path = if use_text { text.1 } else { list.1 };
        match at(&mut out, &path) {
            Some(Value::String(s)) => {
                let all = s.chars().count();
                let per = text.0.div_ceil(all.max(1));
                let keep = all.saturating_sub(over.div_ceil(per.max(1)) + 1).max(all.min(20));
                *s = s.chars().take(keep.min(all - 1)).collect();
                let shown = s.chars().count();
                note(&mut cuts, &path, shown, all);
            }
            Some(Value::Array(a)) => {
                let all = a.len();
                let (mut kept, mut bytes) = (0, 0);
                let room = list.0.saturating_sub(over);
                while kept < all && (bytes < room || kept == 0) {
                    bytes += size(&a[kept]) + 1;
                    kept += 1;
                }
                a.truncate(if bytes > room { kept.saturating_sub(1).max(1) } else { kept }.min(all - 1));
                let shown = a.len();
                // Cuts inside entries that are gone, or that belonged to a shorter list, no longer matter.
                let inside = format!("{path}.");
                cuts.retain(|p, _| {
                    p.strip_prefix(&inside)
                        .and_then(|rest| rest.split('.').next()?.parse::<usize>().ok())
                        .is_none_or(|i| i < shown)
                });
                let of = cuts.get(&path).and_then(|c| c["of"].as_u64()).map_or(all, |n| n as usize);
                note(&mut cuts, &path, shown, of);
            }
            // Nothing left that can be cut.
            _ => break,
        }
    }
    // An earlier cut of the same thing knows how much there was.
    if !cuts.is_empty() {
        let first = cuts
            .iter()
            .next()
            .map(|(p, c)| (p.clone(), c["from"].as_u64().unwrap_or(0) + c["shown"].as_u64().unwrap_or(0)));
        let (path, next) = first.unwrap_or_default();
        let how = format!(
            "Some of this was left out. Ask again with \"_request\": {{\"from\": {{\"{path}\": {next}}}}} to go on from there, or {{\"full\": true}} for all of it."
        );
        if let Some(o) = out.as_object_mut() {
            o.insert("_cut".into(), json!({ "what": cuts, "how": how }));
        }
    }
    out
}

/// Without what says nothing: null and empty fields. For the text a model reads.
pub fn brief(v: &Value) -> Value {
    match v {
        Value::Object(o) => {
            let says = |v: &Value| !(v.is_null() || v == "" || v.as_object().is_some_and(Map::is_empty));
            Value::Object(o.iter().map(|(k, v)| (k.clone(), brief(v))).filter(|(_, v)| says(v)).collect())
        }
        Value::Array(a) => a.iter().map(brief).collect(),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::rng::Rng;

    fn random(rng: &mut Rng, depth: usize) -> Value {
        match rng.below(if depth == 0 { 3 } else { 5 }) {
            0 => json!(rng.below(1000)),
            1 => "é\"x ".repeat(rng.below(400)).into(),
            2 => Value::Null,
            3 => (0..rng.below(30)).map(|_| random(rng, depth - 1)).collect(),
            _ => Value::Object((0..rng.below(6)).map(|i| (format!("f{i}"), random(rng, depth - 1))).collect()),
        }
    }

    #[test]
    fn a_long_answer_is_cut_and_nothing_is_lost_by_following_what_it_says() {
        let (mut cut, mut parts) = (0, 0);
        for seed in 0..400 {
            let mut rng = Rng(seed);
            let list: Vec<Value> = (0..rng.below(60)).map(|_| random(&mut rng, 2)).collect();
            let answer = json!({ "items": list, "text": "ab ☕\n".repeat(rng.below(1200)), "next": "x" });
            let limit = 3000;
            let short = compact(&answer, &From::new(), limit);
            if size(&answer) <= limit {
                assert_eq!(short, answer);
                continue;
            }
            cut += 1;
            assert!(short["_cut"]["how"].is_string(), "seed {seed}");
            assert_eq!(short["next"], "x");
            // Going on from where each part ends gives all of the text back.
            let whole = answer["text"].as_str().unwrap();
            let (mut got, mut from) = (String::new(), From::new());
            loop {
                let part = compact(&answer, &from, limit);
                let text = part["text"].as_str().unwrap();
                got.push_str(text);
                parts += 1;
                if part["_cut"]["what"]["text"].is_null() {
                    break;
                }
                assert!(!text.is_empty(), "seed {seed}: no progress");
                assert_eq!(part["_cut"]["what"]["text"]["of"], whole.chars().count());
                from.insert("text".into(), got.chars().count());
            }
            assert_eq!(got, whole, "seed {seed}");
            // And the same for the list, whose entries may themselves be cut.
            let (mut count, mut from) = (0, From::new());
            loop {
                let part = compact(&answer, &from, limit);
                let n = part["items"].as_array().unwrap().len();
                count += n;
                parts += 1;
                if part["_cut"]["what"]["items"].is_null() {
                    break;
                }
                assert!(n > 0, "seed {seed}: no progress");
                from.insert("items".into(), count);
            }
            assert_eq!(count, answer["items"].as_array().unwrap().len(), "seed {seed}");
        }
        println!("{cut} answers were cut, and read back in {parts} parts");
        assert!(cut > 200);
    }

    #[test]
    fn an_answer_is_no_longer_than_the_limit_when_it_can_be_cut() {
        let answer = json!({ "text": "x".repeat(100_000) });
        assert!(size(&compact(&answer, &From::new(), LIMIT)) <= LIMIT);
        let answer = json!({ "items": vec![json!({ "id": "abc", "title": "T".repeat(80) }); 5000] });
        let short = compact(&answer, &From::new(), LIMIT);
        assert!(size(&short) <= LIMIT && size(&short) > LIMIT / 2);
        assert_eq!(short["_cut"]["what"]["items"]["of"], 5000);
    }
}
