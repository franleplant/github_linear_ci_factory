//! What the log says about tickets, as steps of `spec/tla/Tickets.tla`.
//!
//! Everything here comes from events. Nothing is read from the tickets themselves, because then a
//! mistake in the product would be in both.

use crate::{Judged, Verdict};
use kernel::record::index;
use kernel::tx::Happened;
use kernel::*;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock};
use tla::{Allowed, Model, State, Trouble, Value};

pub const TEXT: &str = include_str!("../../../spec/tla/Tickets.tla");
static MODEL: LazyLock<Result<Model, String>> = LazyLock::new(|| Model::read(&[TEXT]));

/// More tickets than this are not looked at together.
const TOGETHER: usize = 60;
/// How much work one question may be.
const MOST: u64 = 3_000_000;
/// The limits in the model are there for TLC. Nothing is limited here.
const NO_LIMIT: i64 = 1 << 40;
const NOBODY: &str = "nobody";

/// What the events so far say about one ticket.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Known {
    pub ticket: String,
    pub closed: bool,
    pub holder: Option<String>,
    /// How many times it was held.
    pub number: u64,
    pub parent: Option<String>,
    pub blockers: BTreeSet<String>,
    /// What it was closed as a duplicate of.
    pub original: Option<String>,
    /// Its events did not say everything, because an older release wrote them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unsure: bool,
}
impl Record for Known {
    const TABLE: &'static str = "conformance_ticket";
    type Key = String;
    fn key(&self) -> String {
        self.ticket.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all: Vec<_> = self.parent.iter().map(|p| index("parent", (p,))).collect();
        all.extend(self.blockers.iter().map(|b| index("blocker", (b,))));
        all.extend(self.original.iter().map(|o| index("original", (o,))));
        all
    }
}
impl Known {
    fn points_to(&self, id: &str) -> bool {
        self.parent.as_deref() == Some(id) || self.original.as_deref() == Some(id) || self.blockers.contains(id)
    }
}

/// Where what is known is kept.
pub trait Kept {
    fn get(&self, ticket: &str) -> Result<Option<Known>, Fault>;
    /// Every ticket with a link to this one.
    fn pointing(&self, ticket: &str) -> Result<Vec<Known>, Fault>;
}
impl Kept for View<'_> {
    fn get(&self, ticket: &str) -> Result<Option<Known>, Fault> {
        View::get(self, &ticket.to_owned())
    }
    fn pointing(&self, ticket: &str) -> Result<Vec<Known>, Fault> {
        let mut all = Vec::new();
        for index in ["parent", "blocker", "original"] {
            all.extend(self.by::<Known>(index, &(ticket,), None, usize::MAX)?.items);
        }
        Ok(all)
    }
}

/// What was kept, and what the events since then changed.
pub struct Tickets<'a> {
    kept: &'a dyn Kept,
    pub changed: BTreeMap<String, Known>,
}

/// A step of the model, by its name there.
struct Step<'a> {
    name: &'static str,
    about: &'a str,
    args: Vec<Value>,
    /// Who did it, and whether they manage the team. `None` if the event does not say.
    by: &'a str,
    manages: Option<bool>,
    /// The number of the hold that they gave.
    gave: Option<u64>,
    /// Whether everything that is waited for has to be known, or only what this ticket waits for.
    deep: bool,
}

/// A stretch of the model's state: some tickets, and what is known about them.
type Part = BTreeMap<String, Known>;

impl<'a> Tickets<'a> {
    pub fn new(kept: &'a dyn Kept) -> Self {
        Tickets { kept, changed: BTreeMap::new() }
    }
    fn get(&self, id: &str) -> Result<Option<Known>, Fault> {
        match self.changed.get(id) {
            Some(k) => Ok(Some(k.clone())),
            None => self.kept.get(id),
        }
    }
    fn pointing(&self, id: &str) -> Result<Vec<Known>, Fault> {
        let mut all: BTreeMap<String, Known> =
            self.kept.pointing(id)?.into_iter().map(|k| (k.ticket.clone(), k)).collect();
        all.extend(self.changed.iter().map(|(id, k)| (id.clone(), k.clone())));
        Ok(all.into_values().filter(|k| k.points_to(id)).collect())
    }

    /// Reads everything that one command did.
    pub fn read(&mut self, did: &[Happened]) -> Result<Vec<Judged>, Fault> {
        let mut out = Vec::new();
        for h in did {
            let (kind, d) = (h.event.kind.as_str(), &h.event.data);
            let (Some(t), true) = (d["ticket"].as_str(), kind.starts_with("ticket.")) else { continue };
            // The same command says in another event how the ticket moved.
            let moves = |cause: &str| {
                did.iter().find(|o| {
                    o.event.kind == "ticket.moved" && o.event.data["ticket"] == t && o.event.data["cause"] == cause
                })
            };
            let by = h.actor.member.as_str();
            let step = |name, args: &[&str]| {
                let args = args.iter().map(|a| Value::text(a)).collect();
                Step { name, about: t, args, by, manages: Some(true), gave: None, deep: false }
            };
            let text = |k: &str| d[k].as_str().unwrap_or_default();
            let step = match kind {
                "ticket.created" => {
                    let new = Known { ticket: t.into(), ..Known::default() };
                    self.changed.insert(t.into(), new);
                    continue;
                }
                "ticket.imported" => {
                    self.import(t, d)?;
                    continue;
                }
                "ticket.linked" | "ticket.unlinked" => {
                    let link = match text("kind") {
                        "blocked_by" => "blocks",
                        "child_of" => "parent",
                        "duplicate_of" if kind == "ticket.linked" => match moves("marked_duplicate") {
                            Some(m) => {
                                let gave = m.event.data["epoch"].as_u64();
                                let mut s = step("MarkDuplicate", &[by, t, text("other")]);
                                s.args.push(number(gave.unwrap_or(0)));
                                out.push(self.judge(h, Step { gave, manages: manages(m), deep: true, ..s })?);
                                continue;
                            }
                            // It was closed before, in another service.
                            None => {
                                if let Some(k) = self.get(t)? {
                                    let k = Known { original: Some(text("other").into()), closed: true, ..k };
                                    self.changed.insert(t.into(), k);
                                }
                                continue;
                            }
                        },
                        _ => continue,
                    };
                    let name = if kind == "ticket.linked" { "AddLink" } else { "Unlink" };
                    Step { deep: name == "AddLink", ..step(name, &[link, t, text("other")]) }
                }
                "ticket.claimed" => match (moves("by_hand"), moves("review_started")) {
                    (Some(m), _) => Step { manages: manages(m), ..step("SetHeld", &[by, t, text("holder")]) },
                    (None, Some(_)) => step("OpenReview", &[text("holder"), t]),
                    (None, None) => step("Claim", &[text("holder"), t]),
                },
                "ticket.taken_over" => {
                    let m = moves("taken_over").and_then(manages);
                    Step { manages: m, ..step("TakeOver", &[by, t, text("holder")]) }
                }
                "ticket.released" | "ticket.hold_expired" => step("Expire", &[t]),
                "ticket.reopened" => step("Reopen", &[t]),
                "ticket.step_removed" => Step { about: text("step"), ..step("Remove", &[text("step")]) },
                "ticket.moved" => {
                    let (gave, manages) = (d["epoch"].as_u64(), manages(h));
                    let with = |name, n: u64| {
                        let mut s = step(name, &[by, t]);
                        s.args.push(number(n));
                        Step { gave, manages, ..s }
                    };
                    match (text("cause"), text("to")) {
                        // Someone who finishes work in review gives the number of a hold. Pull requests do not.
                        ("completed", _) if gave.is_none() => step("Merged", &[t]),
                        ("completed" | "finished", _) => {
                            let live =
                                self.get(t)?.is_some_and(|k| k.holder.as_deref() == Some(by) && Some(k.number) == gave);
                            if live || manages == Some(false) {
                                with("Finish", gave.unwrap_or(0))
                            } else {
                                Step { manages, ..step("ManagerFinishes", &[by, t]) }
                            }
                        }
                        ("cancelled", _) => with("Cancel", gave.unwrap_or(0)),
                        ("by_hand", "done" | "cancelled" | "duplicate") => {
                            Step { manages, ..step("SetClosed", &[by, t]) }
                        }
                        // Older releases did not say who holds it now.
                        ("by_hand", "in_progress" | "in_review") if manages.is_none() => {
                            if let Some(k) = self.get(t)? {
                                self.changed.insert(t.into(), Known { unsure: true, ..k });
                            }
                            continue;
                        }
                        // Who holds it now is in another event.
                        ("by_hand", "in_progress" | "in_review") => continue,
                        ("by_hand", _) => Step { manages, ..step("SetOpen", &[by, t]) },
                        _ => continue,
                    }
                }
                _ => continue,
            };
            out.push(self.judge(h, step)?);
        }
        Ok(out)
    }

    fn import(&mut self, t: &str, d: &Json) -> Result<(), Fault> {
        let old = self.get(t)?.unwrap_or_default();
        let category = d["category"].as_str();
        let closed = matches!(category, Some("done" | "cancelled" | "duplicate"));
        let k = Known {
            ticket: t.into(),
            closed,
            holder: d["holder"].as_str().map(Into::into),
            number: d["epoch"].as_u64().unwrap_or(old.number),
            original: old.original.filter(|_| category == Some("duplicate")),
            unsure: category.is_none(),
            ..old
        };
        self.changed.insert(t.into(), k);
        Ok(())
    }

    /// Asks the model whether it could have done this too, and takes over what it then has.
    fn judge(&mut self, h: &Happened, s: Step) -> Result<Judged, Fault> {
        let verdict = self.ask(&s, h)?;
        if !matches!(verdict, Verdict::Allowed) {
            // It happened all the same, so what follows is judged from here.
            self.adopt(&s, h)?;
        }
        Ok(Judged { seq: h.seq, at: h.at, subject: format!("ticket:{}", s.about), step: s.name.into(), verdict })
    }

    fn ask(&mut self, s: &Step, h: &Happened) -> Result<Verdict, Fault> {
        let model = match &*MODEL {
            Ok(m) => m,
            Err(e) => return Err(Fault::Broken(format!("Tickets.tla: {e}"))),
        };
        let Some(some) = self.around(s)? else { return Ok(Verdict::Unknown) };
        if some.len() > TOGETHER {
            return Ok(Verdict::TooLarge);
        }
        // Without knowing whether they manage the team, nothing about who may do it can be said.
        let managers = Value::set(s.manages.unwrap_or(true).then(|| Value::text(s.by)));
        let sessions = some.values().filter_map(|k| k.holder.as_deref()).chain([s.by, given(h)]);
        let sessions: BTreeSet<Value> = sessions.map(Value::text).collect();
        let limit = |n: &str| (n.into(), Value::Int(NO_LIMIT));
        let constants: BTreeMap<Arc<str>, Value> = BTreeMap::from([
            ("Tickets".into(), Value::set(some.keys().map(|t| Value::text(t)))),
            ("Sessions".into(), Value::Set(Arc::new(sessions.clone()))),
            ("Managers".into(), managers),
            ("Bug".into(), "none".into()),
            limit("MaxLinks"),
            limit("MaxStall"),
            limit("MaxReopen"),
            limit("MaxHand"),
        ]);
        let allowed = Allowed { model, constants, most: MOST };
        let next = allowed.next(&state(&some, &sessions, s), s.name, &s.args);
        let after = match next {
            Ok(all) => match all.into_iter().next() {
                Some(next) => next,
                None => return Ok(Verdict::NotAllowed),
            },
            Err(Trouble::TooLong) => return Ok(Verdict::TooLarge),
            Err(Trouble::Unclear(e)) => return Err(Fault::Broken(format!("Tickets.tla, {}: {e}", s.name))),
        };
        let after = known(some, &after);
        // The model says which number the next hold has.
        let same = h.event.data["epoch"].as_u64().is_none_or(|n| {
            !["ticket.claimed", "ticket.taken_over"].contains(&&*h.event.kind)
                || after.get(s.about).is_some_and(|k| k.number == n)
        });
        if !same {
            return Ok(Verdict::NotAllowed);
        }
        for (id, k) in after {
            if self.get(&id)?.as_ref() != Some(&k) {
                self.changed.insert(id, k);
            }
        }
        Ok(Verdict::Allowed)
    }

    /// The tickets that decide about a step. `None` if something is not known about one of them.
    fn around(&self, s: &Step) -> Result<Option<Part>, Fault> {
        let mut todo = vec![s.about.to_owned()];
        if s.deep
            && let Some(Value::Text(other)) = s.args.get(2)
        {
            todo.push(other.to_string());
        }
        if s.name == "Remove" {
            todo.extend(self.pointing(s.about)?.into_iter().map(|k| k.ticket));
        }
        let mut found = Part::new();
        // What the first ones wait for, and with `deep` what those wait for in turn. A ticket also
        // waits for the blockers of its parents, and a duplicate is finished when its original is.
        let mut far: BTreeSet<String> = BTreeSet::new();
        while let Some(id) = todo.pop() {
            if found.contains_key(&id) {
                continue;
            }
            let Some(k) = self.get(&id)?.filter(|k| !k.unsure) else { return Ok(None) };
            let near = s.deep || !far.contains(&id);
            todo.extend(k.original.clone());
            far.extend(k.original.clone());
            if near {
                todo.extend(k.parent.clone());
                for b in &k.blockers {
                    todo.push(b.clone());
                    far.insert(b.clone());
                }
                // A parent that is only here for its blockers does not need its other children.
                if s.deep || id == s.about {
                    for c in self.pointing(&id)?.into_iter().filter(|c| c.parent.as_ref() == Some(&id)) {
                        far.insert(c.ticket.clone());
                        todo.push(c.ticket);
                    }
                }
            }
            found.insert(id, k);
            if found.len() > TOGETHER {
                break;
            }
        }
        Ok(Some(found))
    }

    /// What the event says, whatever the model thinks of it.
    fn adopt(&mut self, s: &Step, h: &Happened) -> Result<(), Fault> {
        let d = &h.event.data;
        let mut k = self.get(s.about)?.unwrap_or(Known { ticket: s.about.into(), unsure: true, ..Known::default() });
        let other = || d["other"].as_str().unwrap_or_default().to_owned();
        match s.name {
            "AddLink" if d["kind"] == "blocked_by" => drop(k.blockers.insert(other())),
            "AddLink" => k.parent = Some(other()),
            "Unlink" if d["kind"] == "blocked_by" => drop(k.blockers.remove(&other())),
            "Unlink" => k.parent = None,
            "Claim" | "OpenReview" | "TakeOver" | "SetHeld" => {
                k.holder = d["holder"].as_str().map(Into::into);
                k.number = d["epoch"].as_u64().unwrap_or(k.number + 1);
                (k.closed, k.original) = (false, None);
            }
            "Expire" => k.holder = None,
            "Reopen" | "SetOpen" => (k.closed, k.holder, k.original) = (false, None, None),
            "MarkDuplicate" => (k.closed, k.holder, k.original) = (true, None, Some(other())),
            "Remove" => {
                for mut c in self.pointing(s.about)? {
                    c.blockers.remove(s.about);
                    if c.original.as_deref() == Some(s.about) {
                        c.original = None;
                    }
                    if c.parent.as_deref() == Some(s.about) {
                        c.parent.clone_from(&k.parent);
                    }
                    self.changed.insert(c.ticket.clone(), c);
                }
                k = Known { ticket: k.ticket, number: k.number, closed: true, ..Known::default() };
            }
            // Merged, ManagerFinishes, Finish, Cancel, SetClosed
            _ => (k.closed, k.holder) = (true, None),
        }
        self.changed.insert(s.about.into(), k);
        Ok(())
    }
}

fn number(n: u64) -> Value {
    Value::Int(i64::try_from(n).unwrap_or(i64::MAX))
}
fn manages(moved: &Happened) -> Option<bool> {
    moved.event.data["manages"].as_bool()
}
/// Who got a ticket in this event.
fn given(h: &Happened) -> &str {
    h.event.data["holder"].as_str().unwrap_or(NOBODY)
}
fn pair(a: &str, b: &str) -> Value {
    Value::seq([Value::text(a), Value::text(b)])
}

/// The model's state, for these tickets.
fn state(some: &Part, sessions: &BTreeSet<Value>, s: &Step) -> State {
    let of = |f: &dyn Fn(&Known) -> Value| Value::fun(some.values().map(|k| (Value::text(&k.ticket), f(k))));
    let here = |id: &&String| some.contains_key(*id);
    let mut blocks = BTreeSet::new();
    let (mut parent, mut same) = (BTreeSet::new(), BTreeSet::new());
    for k in some.values() {
        blocks.extend(k.blockers.iter().filter(here).map(|b| pair(&k.ticket, b)));
        parent.extend(k.parent.iter().filter(here).map(|p| pair(&k.ticket, p)));
        same.extend(k.original.iter().filter(here).map(|o| pair(&k.ticket, o)));
    }
    // Whoever gives a number believes that it is theirs. Whether it is, the model says.
    let gave = s.gave.map(|n| Value::seq([Value::text(s.about), number(n)]));
    let belief = sessions.iter().map(|x| {
        let own = *x == Value::text(s.by);
        (x.clone(), Value::set(gave.clone().filter(|_| own)))
    });
    let last = [("how", "none".into()), ("by", NOBODY.into()), ("number", Value::Int(0))];
    BTreeMap::from([
        ("status".into(), of(&|k| if k.closed { "done" } else { "open" }.into())),
        ("holder".into(), of(&|k| Value::text(k.holder.as_deref().unwrap_or(NOBODY)))),
        ("number".into(), of(&|k| number(k.number))),
        ("blocks".into(), Value::Set(Arc::new(blocks))),
        ("parent".into(), Value::Set(Arc::new(parent))),
        ("same".into(), Value::Set(Arc::new(same))),
        ("belief".into(), Value::fun(belief)),
        ("checked".into(), Value::seq(["none", "none", "none"].map(Value::from))),
        ("stalls".into(), Value::Int(0)),
        ("reopens".into(), Value::Int(0)),
        ("hands".into(), Value::Int(0)),
        ("last".into(), Value::fun(last.map(|(k, v)| (Value::text(k), v)))),
    ])
}

/// The same tickets as the model's next state has them. Links to tickets that were not looked at stay.
fn known(before: Part, after: &State) -> Part {
    let ids: BTreeSet<String> = before.keys().cloned().collect();
    let text = |v: Option<&Value>| match v {
        Some(Value::Text(s)) => s.to_string(),
        _ => String::new(),
    };
    let pairs = |name: &str, of: &str| -> Vec<String> {
        let all = after.get(name).map(Value::members).unwrap_or_default();
        let is = |p: &&&Value| p.of(&Value::Int(1)) == Some(&Value::text(of));
        all.iter().filter(is).map(|p| text(p.of(&Value::Int(2)))).collect()
    };
    let at = |name: &str, of: &str| after.get(name).and_then(|f| f.at(of));
    let one = |(id, k): (String, Known)| {
        let outside = |all: Option<String>| all.filter(|x| !ids.contains(x));
        let holder = text(at("holder", &id));
        let mut blockers: BTreeSet<String> = k.blockers.iter().filter(|b| !ids.contains(*b)).cloned().collect();
        blockers.extend(pairs("blocks", &id));
        let k = Known {
            closed: at("status", &id) == Some(&"done".into()),
            holder: Some(holder).filter(|h| h != NOBODY),
            number: match at("number", &id) {
                Some(Value::Int(n)) => u64::try_from(*n).unwrap_or(0),
                _ => k.number,
            },
            parent: pairs("parent", &id).pop().or(outside(k.parent)),
            original: pairs("same", &id).pop().or(outside(k.original)),
            blockers,
            ticket: k.ticket,
            unsure: k.unsure,
        };
        (id, k)
    };
    before.into_iter().map(one).collect()
}
