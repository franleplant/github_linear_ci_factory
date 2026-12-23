//! Changing a text through its form (WF-1). The canvas changes a workflow as data, but what is
//! kept is the text that a person wrote. So only what changed is written again: comments, order
//! and spacing stay everywhere else. Agents are kept and changed the same way.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, TableLike, Value as Written};

/// The text that says `now`, as close to `text` as it can be. A text that cannot be read is
/// written anew.
pub fn rewrite<T: Serialize + DeserializeOwned + PartialEq>(text: &str, now: &T) -> Result<String, String> {
    let new = toml::to_string_pretty(now).map_err(|e| format!("This cannot be written as text: {e}."))?;
    // What is kept has to say exactly what was asked for, whatever the old text looked like.
    let says = |t: &str| toml::from_str::<T>(t).is_ok_and(|t| t == *now);
    match changed::<T>(text, now, &new) {
        Some(t) if says(&t) => Ok(t),
        _ if says(&new) => Ok(new),
        _ => Err("This cannot be written as text without changing what it means.".into()),
    }
}
fn changed<T: Serialize + DeserializeOwned + PartialEq>(text: &str, now: &T, new: &str) -> Option<String> {
    let was = toml::from_str::<T>(text).ok()?;
    if was == *now {
        return Some(text.to_owned());
    }
    let (was, now) = (serde_json::to_value(was).ok()?, serde_json::to_value(now).ok()?);
    let mut kept = text.parse::<DocumentMut>().ok()?;
    let new = new.parse::<DocumentMut>().ok()?;
    table(kept.as_table_mut(), was.as_object()?, now.as_object()?, new.as_table());
    in_order(kept.as_table_mut(), &mut 0);
    Some(kept.to_string())
}

/// `was` is what `kept` says now, and `new` is how `now` is written from nothing.
fn table(kept: &mut dyn TableLike, was: &Map<String, Value>, now: &Map<String, Value>, new: &dyn TableLike) {
    for k in was.keys().filter(|k| !now.contains_key(*k)) {
        kept.remove(k);
    }
    for (k, now) in now {
        let was = was.get(k);
        if was == Some(now) {
            continue;
        }
        let Some(new) = new.get(k) else { continue };
        match kept.get_mut(k) {
            Some(kept) => item(kept, was.unwrap_or(&Value::Null), now, new),
            None => {
                kept.insert(k, new.clone());
            }
        }
    }
}
fn item(kept: &mut Item, was: &Value, now: &Value, new: &Item) {
    if let (Some(was), Some(now), Some(new)) = (was.as_object(), now.as_object(), new.as_table_like())
        && let Some(like) = kept.as_table_like_mut()
    {
        table(like, was, now, new);
        // It was only written as part of the name of what was in it, so it has to be written itself.
        if let Some(t) = kept.as_table_mut().filter(|t| t.is_empty()) {
            t.set_implicit(false);
        }
        return;
    }
    if let (Some(was), Some(now)) = (was.as_array().filter(|w| !w.is_empty()), now.as_array()) {
        let new = parts(new);
        match kept {
            Item::ArrayOfTables(all)
                if !now.is_empty() && now.iter().all(Value::is_object) && new.len() == now.len() =>
            {
                *all = tables(all, was, now, &new);
                return;
            }
            Item::Value(Written::Array(all)) if new.len() == now.len() => return values(all, was, now, &new),
            _ => {}
        }
    }
    let around = kept.as_value().map(|v| v.decor().clone());
    *kept = new.clone();
    if let (Some(v), Some(d)) = (kept.as_value_mut(), around) {
        *v.decor_mut() = d;
    }
}
/// Each entry of a list, as an item of its own.
fn parts(list: &Item) -> Vec<Item> {
    match list {
        Item::ArrayOfTables(all) => all.iter().map(|t| Item::Table(t.clone())).collect(),
        Item::Value(Written::Array(all)) => all.iter().map(|v| Item::Value(v.clone())).collect(),
        _ => Vec::new(),
    }
}

/// Which old entry each new one continues: the one with the same name, or the same contents, or
/// else the one in the same place.
fn continues(was: &[Value], now: &[Value]) -> Vec<Option<usize>> {
    let name = |v: &Value| ["id", "name"].iter().find_map(|k| v.get(k).filter(|n| n.is_string()).cloned());
    let mut left: Vec<bool> = was.iter().map(|_| true).collect();
    let mut found = vec![None; now.len()];
    type Same<'a> = &'a dyn Fn(&Value, &Value) -> bool;
    let same: [Same<'_>; 2] = [&|a, b| a == b, &|a, b| name(a).is_some() && name(a) == name(b)];
    for same in same {
        for (n, v) in now.iter().enumerate().filter(|(n, _)| found[*n].is_none()).collect::<Vec<_>>() {
            found[n] = (0..was.len()).find(|w| left[*w] && same(&was[*w], v));
            found[n].into_iter().for_each(|w| left[w] = false);
        }
    }
    for n in 0..now.len().min(was.len()) {
        // One with a name of its own is another thing, unless nothing else could have become it.
        if found[n].is_none() && left[n] && (was.len() == now.len() || name(&now[n]).is_none()) {
            found[n] = Some(n);
            left[n] = false;
        }
    }
    found
}
fn tables(kept: &ArrayOfTables, was: &[Value], now: &[Value], new: &[Item]) -> ArrayOfTables {
    let mut out = ArrayOfTables::new();
    for ((now, new), from) in now.iter().zip(new).zip(continues(was, now)) {
        let old = from.and_then(|w| Some((kept.get(w)?, was.get(w)?)));
        let mut one = Item::Table(match (old, new) {
            (Some((t, _)), _) => t.clone(),
            (None, Item::Table(t)) => t.clone(),
            // Written in one line where the others are tables.
            (None, other) => other.clone().into_table().unwrap_or_default(),
        });
        if let Some((_, was)) = old {
            item(&mut one, was, now, new);
        }
        if let Item::Table(t) = one {
            out.push(t);
        }
    }
    out
}
fn values(kept: &mut Array, was: &[Value], now: &[Value], new: &[Item]) {
    let old = kept.iter().cloned().collect::<Vec<_>>();
    let mut out = Vec::new();
    for ((now, new), from) in now.iter().zip(new).zip(continues(was, now)) {
        let before = from.and_then(|w| Some((old.get(w)?, was.get(w)?)));
        let mut one = before.map_or_else(|| new.clone(), |(v, _)| Item::Value(v.clone()));
        match before {
            Some((_, was)) if was != now => item(&mut one, was, now, new),
            Some(_) => {}
            // As the others are written: on lines of their own, or one after another.
            None => {
                if let Some(v) = one.as_value_mut() {
                    let space =
                        |d: &toml_edit::Decor| d.prefix().and_then(|p| p.as_str()).unwrap_or_default().to_owned();
                    let near = old.last().map(|v| space(v.decor())).unwrap_or_default();
                    let near = near.rsplit_once('\n').map_or_else(String::new, |(_, indent)| format!("\n{indent}"));
                    *v.decor_mut() = toml_edit::Decor::new(near, "");
                }
            }
        }
        out.extend(one.into_value().ok());
    }
    let lines = out.iter().any(|v| v.decor().prefix().and_then(|p| p.as_str()).is_some_and(|p| p.contains('\n')));
    // What is written after the last entry is about that entry, so a new one goes after it.
    let added = lines && now.len() > was.len() && continues(was, now).last() == Some(&None);
    let after = kept.trailing().as_str().unwrap_or_default().to_owned();
    if let (true, Some((note, end)), Some(v)) = (added && after.contains('#'), after.rsplit_once('\n'), out.last_mut())
    {
        let own = v.decor().prefix().and_then(|p| p.as_str()).unwrap_or_default().to_owned();
        v.decor_mut().set_prefix(format!("{note}{own}"));
        kept.set_trailing(format!("\n{end}"));
    }
    kept.clear();
    for (n, mut v) in out.into_iter().enumerate() {
        if !lines {
            let after = v.decor().suffix().cloned();
            v.decor_mut().set_prefix(if n == 0 { "" } else { " " });
            after.into_iter().for_each(|a| v.decor_mut().set_suffix(a));
        }
        kept.push_formatted(v);
    }
}

/// Tables are written by the position they had. After entries moved, this gives each a new one:
/// the order of the parts stays, and each part keeps what is inside it.
fn in_order(t: &mut Table, last: &mut isize) {
    fn first(i: &Item) -> isize {
        let of =
            |t: &Table| t.position().unwrap_or_else(|| t.iter().map(|(_, i)| first(i)).min().unwrap_or(isize::MAX));
        match i {
            Item::Table(t) => of(t),
            Item::ArrayOfTables(all) => all.iter().map(of).min().unwrap_or(isize::MAX),
            _ => isize::MAX,
        }
    }
    let mut all = t.iter_mut().map(|(_, i)| i).filter(|i| i.is_table() || i.is_array_of_tables()).collect::<Vec<_>>();
    all.sort_by_key(|i| first(i));
    let mut place = |t: &mut Table| {
        *last += 1;
        t.set_position(Some(*last));
        in_order(t, last);
    };
    for i in all {
        match i {
            Item::Table(t) => place(t),
            Item::ArrayOfTables(all) => all.iter_mut().for_each(&mut place),
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "rewrite_tests.rs"]
mod tests;
