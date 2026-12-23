//! Answers short enough for a model to read (MCP-7). A long one is cut, says so, and says how to
//! get the rest.

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The longest answer given without being asked for all of it, in bytes of JSON. About 6,000
/// words, which is what common clients pass on whole.
pub const LIMIT: usize = 24_000;
/// Whatever the room, this much of a text is shown, so that going on always gets further.
const LEAST: usize = 20;
/// An entry of a long list gets at least this part of its room, so that one long entry is cut
/// before the entries after it are left out.
const SHARE: usize = 8;

/// Where to start in a text or list that was cut, by its path in the answer.
pub type From = BTreeMap<String, usize>;

fn size(v: &Value) -> usize {
    v.to_string().len()
}

struct Cutter<'a> {
    from: &'a From,
    /// What was left out, by path: how much is shown, from where, of how much.
    cuts: Map<String, Value>,
}
impl Cutter<'_> {
    fn note(&mut self, path: &str, start: usize, shown: usize, of: usize) {
        if start + shown < of {
            self.cuts.insert(path.into(), json!({ "from": start, "shown": shown, "of": of }));
        }
    }

    /// The value in about this many bytes.
    fn fit(&mut self, v: &Value, path: &str, room: usize) -> Value {
        let inner = |k: &str| if path.is_empty() { k.to_owned() } else { format!("{path}.{k}") };
        let start = self.from.get(path).copied().unwrap_or(0);
        let goes_on = self.from.keys().any(|k| k.starts_with(path));
        if size(v) <= room && !goes_on {
            return v.clone();
        }
        match v {
            Value::String(s) => {
                let mut kept = String::new();
                let (mut used, mut shown) = (2, 0);
                for c in s.chars().skip(start) {
                    // As JSON writes it.
                    used += match c {
                        '"' | '\\' | '\n' | '\r' | '\t' => 2,
                        c if c.is_control() => 6,
                        c => c.len_utf8(),
                    };
                    if used > room && shown >= LEAST {
                        break;
                    }
                    kept.push(c);
                    shown += 1;
                }
                self.note(path, start, shown, s.chars().count());
                kept.into()
            }
            Value::Array(a) => {
                let most = (room / (a.len() - start.min(a.len())).max(1)).max(room / SHARE);
                let mut kept = Vec::new();
                let mut used = 2;
                for (i, v) in a.iter().enumerate().skip(start) {
                    let next = used + size(v).min(most) + 1;
                    if next > room && !kept.is_empty() {
                        break;
                    }
                    used = next;
                    // Entries are named by their place in what is shown.
                    let v = self.fit(v, &inner(&(i - start).to_string()), most);
                    kept.push(v);
                }
                self.note(path, start, kept.len(), a.len());
                kept.into()
            }
            Value::Object(o) => {
                // Short fields whole, and what they leave is shared by the long ones.
                let mut fields: Vec<(&String, &Value, usize)> = o.iter().map(|(k, v)| (k, v, size(v))).collect();
                fields.sort_by_key(|(_, _, n)| *n);
                let mut left = room.saturating_sub(2 + o.keys().map(|k| k.len() + 4).sum::<usize>());
                let mut out = Map::new();
                let count = fields.len();
                for (i, (k, v, _)) in fields.into_iter().enumerate() {
                    let kept = self.fit(v, &inner(k), left / (count - i));
                    left = left.saturating_sub(size(&kept));
                    out.insert(k.clone(), kept);
                }
                out.into()
            }
            other => other.clone(),
        }
    }
}

/// The answer, cut to about `limit` if it is longer, with what was cut under `_cut`.
pub fn compact(answer: &Value, from: &From, limit: usize) -> Value {
    // Room for saying what was cut.
    let whole = size(answer) <= limit && from.is_empty();
    let mut cutter = Cutter { from, cuts: Map::new() };
    let mut out = cutter.fit(answer, "", if whole { limit } else { limit * 9 / 10 });
    if let (Some((path, c)), Some(o)) = (cutter.cuts.iter().next(), out.as_object_mut()) {
        let next = c["from"].as_u64().unwrap_or(0) + c["shown"].as_u64().unwrap_or(0);
        let how = format!(
            "Some of this was left out. Ask again with \"_request\": {{\"from\": {{\"{path}\": {next}}}}} to go on from there, or {{\"full\": true}} for all of it."
        );
        o.insert("_cut".into(), json!({ "what": cutter.cuts, "how": how }));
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
        for seed in 0..100 {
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
        assert!(cut > 50);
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
