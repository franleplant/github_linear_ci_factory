//! Making what was read, a few items in each commit.

use crate::item::{Data, Item, Missed, Person, What};
use crate::model::*;
use crate::{Ready, Targets};
use files::store::Files;
use kernel::outbox::Effect;
use kernel::*;
use rules::sync::{Settled, Side, settle};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub const WRITE: &str = "imports.write";
pub const ACCEPT: &str = "imports.accept";
const HOLD: u64 = 2 * 60_000;
/// Items in one commit.
const FEW: usize = 40;
/// How often it looks whether what it waits for is there.
const AGAIN_IN: u64 = 3000;
/// After every phase, tickets and comments are looked at once more, now that all they mention is
/// here, and then what is no longer there.
const AGAIN: u8 = What::PHASES;
const GONE: u8 = AGAIN + What::PHASES;

/// The import that something is made for.
pub struct Into {
    pub import: Import,
}
impl Into {
    /// The member here for someone there. Someone without one gets a member without access, so that
    /// what they wrote still has its author.
    pub fn member(&self, tx: &mut Tx, person: &str) -> Result<String, Fault> {
        let found = tx.get::<Known>(&person.to_owned())?;
        let Some(mut k) = found else { return Err(Fault::Broken(format!("nobody read {person}"))) };
        if let Some(m) = k.member.clone().or(k.stand_in.clone()) {
            return Ok(m);
        }
        let mut m = Member::new(tx.new_id(), k.name.clone(), MemberKind::Person, Role::Outsider);
        m.active = false;
        tx.put(&m)?;
        k.stand_in = Some(m.id.clone());
        tx.put(&k)?;
        Ok(m.id)
    }
    /// The member here, if someone chose one or their address says so.
    pub fn matched(&self, v: &View, person: &str) -> Result<Option<String>, Fault> {
        Ok(v.get::<Known>(&person.to_owned())?.and_then(|k| k.member))
    }
    /// Who wrote it, or else whoever imports it. It is shown as brought by the import, so that
    /// nothing passes as written here by a person who did not (ACC-11).
    pub fn author(&self, tx: &mut Tx, member: &str) -> Result<Author, Fault> {
        let id = format!("import-{}-{member}", self.import.id);
        if tx.get::<Client>(&id)?.is_none() {
            let name = format!("{} import", self.import.from.name());
            tx.put(&Client { id: id.clone(), name, member: member.into() })?;
        }
        Ok(Author { member: member.into(), client: Some(id), run: None })
    }
    /// What an item of this import became.
    pub fn subject(&self, v: &View, key: &str) -> Result<Option<String>, Fault> {
        let found = |key: String| v.get::<Arrived>(&(self.import.id.clone(), key));
        if let Some(a) = found(key.to_owned())? {
            return Ok(Some(a.subject));
        }
        let called = v.get::<Called>(&(self.import.id.clone(), key.to_owned()))?;
        Ok(called.map(|c| found(c.key)).transpose()?.flatten().map(|a| a.subject))
    }
    /// The key for the service, to be sealed again for something else that reads from it.
    pub fn key(&self, v: &View) -> Result<Option<String>, Fault> {
        crate::read::key(v, &self.import)
    }
    /// The repositories that came with this, each with what was read about it.
    pub fn repositories(&self, v: &View) -> Result<Vec<(String, crate::item::Repository)>, Fault> {
        let mut out = Vec::new();
        if self.import.step.is_some() {
            // Nobody reads all of them again.
            for name in &self.import.within {
                if let Some(a) = v.get::<Arrived>(&(self.import.id.clone(), name.clone()))?
                    && a.what == What::Repository
                {
                    let from = format!("{}.git", a.url.unwrap_or_default());
                    let pulls = "refs/pull/*/head".into();
                    out.push((a.subject, crate::item::Repository { from, pulls, ..Default::default() }));
                }
            }
            return Ok(out);
        }
        for c in v.list::<Chunk>(&(&self.import.id, u64::from(What::Repository.phase())), None, usize::MAX)?.items {
            for item in serde_json::from_slice::<Vec<Item>>(&v.service::<Files>()?.read(&c.hash)?)? {
                if let (Data::Repository(r), Some(s)) = (item.data, self.subject(v, &item.key)?) {
                    out.push((s, r));
                }
            }
        }
        Ok(out)
    }
    /// The files among these that were brought from there, by their hash.
    pub fn files(&self, v: &View, all: &[(String, String)]) -> Result<BTreeMap<String, files::store::Kept>, Fault> {
        let mine = v.list::<Carried>(&(&self.import.id,), None, usize::MAX)?.items;
        let kept = mine.into_iter().filter_map(|c| c.kept).filter(|k| all.iter().any(|a| a.1 == k.0));
        Ok(kept.map(|(hash, size, media)| (hash.clone(), files::store::Kept { hash, size, media })).collect())
    }
    /// The contents of a file from there, if it could be brought.
    pub fn file(&self, v: &View, url: &str) -> Result<Option<files::store::Kept>, Fault> {
        let c = v.get::<Carried>(&(self.import.id.clone(), crate::read::place_of(url).to_owned()))?;
        Ok(c.and_then(|c| c.kept).map(|(hash, size, media)| files::store::Kept { hash, size, media }))
    }
    /// The person there who is this member.
    pub fn person(&self, v: &View, member: &str) -> Result<Option<Known>, Fault> {
        for k in v.by::<Known>("member", &(member,), None, 20)?.items {
            if v.get::<Seen>(&(self.import.id.clone(), k.key.clone()))?.is_some() {
                return Ok(Some(k));
            }
        }
        Ok(None)
    }
    /// The key there of something here.
    pub fn there(&self, v: &View, subject: &str) -> Result<Option<Arrived>, Fault> {
        let all = v.by::<Arrived>("subject", &(subject,), None, 20)?.items;
        Ok(all.into_iter().find(|a| a.import == self.import.id))
    }
    /// Text that was written here, with what it mentions called as it is there.
    pub fn told(&self, v: &View, text: &str) -> Result<String, Fault> {
        const KINDS: [&str; 3] = ["@member:", "ticket:", "pull:"];
        let mut out = String::new();
        let mut rest = text;
        // How many marks began the code that this is in.
        let mut code = 0;
        while let Some(c) = rest.chars().next() {
            let within = out.chars().last().is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '/' | '`'));
            if c == '`' {
                let marks = rest.len() - rest.trim_start_matches('`').len();
                code = if code == 0 {
                    marks
                } else if code == marks {
                    0
                } else {
                    code
                };
                out.push_str(&rest[..marks]);
                rest = &rest[marks..];
                continue;
            }
            let kind = KINDS.iter().find(|k| !within && code == 0 && rest.starts_with(**k));
            if let Some(k) = kind {
                let id = &rest[k.len()..];
                let id = &id[..id.find(|c: char| !c.is_alphanumeric() && c != '-').unwrap_or(id.len())];
                let word = &rest[..k.len() + id.len()];
                let called = if *k == "@member:" {
                    match self.person(v, id)? {
                        Some(p) => p.key.strip_prefix("github:").map(|l| format!("@{l}")).or(Some(p.name)),
                        None => v.get::<Member>(&id.to_owned())?.map(|m| m.name),
                    }
                } else {
                    self.there(v, word)?.map(|a| a.label)
                };
                out.push_str(called.as_deref().unwrap_or(word));
                rest = &rest[word.len()..];
                continue;
            }
            out.push(c);
            rest = &rest[c.len_utf8()..];
            // A name that means someone here is often someone else's there.
            if c == '@' && !within && code == 0 && rest.starts_with(char::is_alphanumeric) {
                out.push(crate::services::send::NOBODY);
            }
        }
        Ok(out)
    }
    /// Text of an item, with links to what it mentions.
    pub fn text(&self, v: &View, item: &Item, text: &str) -> Result<String, Fault> {
        let mut text = text.to_owned();
        for (word, key) in &item.mentions {
            if let Some(person) = key.strip_prefix("person ") {
                // Only whoever is a member can be mentioned. Of the others, their name is left.
                if let Some(k) = v.get::<Known>(&person.to_owned())? {
                    text = whole(&text, word, &k.member.map_or(k.name, |m| format!("@member:{m}")));
                }
                continue;
            }
            if let Some(subject) = self.subject(v, key)? {
                text = whole(&text, word, &subject);
            }
        }
        Ok(text)
    }
}
/// Replaces a word where it is not a part of a longer one, or of an address.
fn whole(text: &str, word: &str, with: &str) -> String {
    if word.is_empty() {
        return text.into();
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(word) {
        let (before, after) = (&rest[..at], &rest[at + word.len()..]);
        let part = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '/' | ':');
        let last = out.chars().last();
        let starts = !before.chars().last().or(last).is_some_and(part);
        // A dot ends a sentence, unless more follows at once: `bd-1.2`.
        let mut next = after.chars();
        let ends = match next.next() {
            Some('.') => !next.next().is_some_and(char::is_alphanumeric),
            c => !c.is_some_and(part),
        };
        out.push_str(before);
        out.push_str(if starts && ends { with } else { word });
        rest = after;
    }
    out + rest
}

/// Remembers someone, and finds the member they are.
pub fn matched(tx: &mut Tx, p: &Person, account: Option<&str>) -> Result<(), Fault> {
    let old = tx.get::<Known>(&p.key)?;
    let mut k = old.clone().unwrap_or(Known {
        key: p.key.clone(),
        name: String::new(),
        email: None,
        member: None,
        matched: Matched::No,
        stand_in: None,
    });
    (k.name, k.email) = (p.name.clone(), p.email.clone().or(k.email));
    if let (Some(a), true) = (account, k.matched != Matched::Chosen) {
        let of = tx.by::<Member>("account", &(a,), None, 1)?.items.into_iter().next();
        if let Some(m) = of.filter(|m| m.active && m.role != Role::Outsider) {
            (k.member, k.matched) = (Some(m.id), Matched::Email);
        }
    }
    if old.as_ref() != Some(&k) {
        tx.put(&k)?;
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Next {
    import: String,
    round: u32,
    at: At,
}
pub fn ask(tx: &mut Tx, i: &Import) -> Result<(), Fault> {
    after(tx, i, 0)
}
fn after(tx: &mut Tx, i: &Import, at: u64) -> Result<(), Fault> {
    let next = Next { import: i.id.clone(), round: i.round, at: i.next };
    tx.effect(WRITE, &place(), serde_json::to_value(next)?, at).map(drop)
}

pub fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(e) = engine.take_effect(realm, WRITE, "imports", HOLD, now)? else { return Ok(false) };
    let next = |e: &Effect| serde_json::from_value::<Next>(e.payload.clone());
    // An item that is refused is left out, and those before it are written without it.
    let mut left: Option<(usize, String)> = None;
    let mut few = FEW;
    loop {
        let (n, out, most) = (next(&e)?, left.clone(), few);
        match engine.system(realm, "imports.write", now, move |tx| step(tx, &n, most, out.as_ref())) {
            Ok(_) => break,
            Err(Fault::Refused(r)) if left.is_none() => {
                let Some(at) = r.detail["import_item"].as_u64() else { return Err(Fault::Refused(r)) };
                // Up to it first, in a commit that then says why it is left out.
                (left, few) = (Some((at as usize, r.message)), at as usize + 1);
            }
            Err(e) => return Err(e),
        }
    }
    engine.finish_effect(realm, &e, Value::Null, now).map(|_| true)
}

fn step(tx: &mut Tx, n: &Next, few: usize, left: Option<&(usize, String)>) -> Result<Value, Fault> {
    let Some(mut i) = tx.get::<Import>(&n.import)? else { return Ok(Value::Null) };
    // Stopped, or another server did this.
    if i.state != State::Writing || i.round != n.round || i.next != n.at {
        return Ok(Value::Null);
    }
    let (pass, chunk, from) = i.next;
    if i.next == (0, 0, 0) && crate::fetch::next(tx, &i)? {
        return Ok(Value::Null);
    }
    if pass == GONE {
        if i.since.is_some() {
            // What was not read did not change.
            clear(tx, &i)?;
            return crate::step::looked(tx, i).map(|()| Value::Null);
        }
        return gone(tx, i);
    }
    let needed =
        i.since.is_none() || !tx.list::<Chunk>(&(&i.id, u64::from(What::Pull.phase())), None, 1)?.items.is_empty();
    if (chunk, from) == (0, 0) && pass == What::Pull.phase() && needed {
        let wait = match tx.service::<Targets>()?.0.ready(tx, &Into { import: i.clone() })? {
            Ready::Yes => None,
            Ready::No(why) => Some(why),
        };
        if let Some(why) = wait {
            if i.problem != why {
                i.problem = why;
                tx.put(&i)?;
            }
            return after(tx, &i, tx.now() + AGAIN_IN).map(|()| Value::Null);
        }
        i.problem = None;
    }
    let phase = pass % What::PHASES;
    let found = tx.get::<Chunk>(&(i.id.clone(), phase.into(), chunk.into()))?;
    let Some(c) = found else {
        // Each part that was read begins at a number of its own.
        let all = tx.list::<Chunk>(&(&i.id, u64::from(phase)), None, usize::MAX)?.items;
        i.next = match all.iter().map(|c| c.n).find(|n| *n > chunk) {
            Some(n) => (pass, n, 0),
            None => (pass + 1, 0, 0),
        };
        tx.put(&i)?;
        ask(tx, &i)?;
        return Ok(Value::Null);
    };
    let items: Vec<Item> = serde_json::from_slice(&tx.service::<Files>()?.read(&c.hash)?)?;
    let first = pass < AGAIN;
    let mut to = Into { import: i.clone() };
    let mut done = 0;
    for (k, item) in items.iter().skip(from as usize).take(few).enumerate() {
        done += 1;
        if !first && (item.mentions.is_empty() || to.subject(tx, &item.key)?.is_none()) {
            continue;
        }
        if first {
            i.written += 1;
        }
        let why = left.filter(|l| l.0 == k).map(|l| l.1.clone());
        let outcome = match why {
            Some(why) => Err(why),
            None => tx.from_outside(|tx| one(tx, &to, item)).map(Ok).map_err(|e| marked(e, k))?,
        };
        let count = i.count(item.what());
        match outcome {
            Ok(Became::Made) if first => count.made += 1,
            Ok(Became::Changed) if first => count.changed += 1,
            Ok(_) => {}
            Err(_) if !first => {}
            Err(why) => {
                count.left_out += 1;
                // One line for what was left out is enough, without all that was said there.
                let on = match &item.data {
                    Data::Comment(c) => Some(&c.on),
                    Data::Review(r) => Some(&r.on),
                    _ => None,
                };
                if let Some(on) = on
                    && to.subject(tx, on)?.is_none()
                {
                    continue;
                }
                let key = item.label();
                miss(tx, &mut i, Missed { key, part: None, why, instead: None })?;
            }
        }
        to.import.missed = i.missed;
    }
    i.next = if from as usize + done >= items.len() { (pass, chunk + 1, 0) } else { (pass, chunk, from + done as u32) };
    tx.put(&i)?;
    ask(tx, &i)?;
    Ok(Value::Null)
}
/// Which item it was. A defect in one of them must not hold up the others either.
fn marked(f: Fault, k: usize) -> Fault {
    let f = match f {
        Fault::Broken(why) => {
            Fault::conflict(format!("Plumbline could not save it: {why}. Report this to whoever runs the server."))
        }
        f => f,
    };
    match f {
        Fault::Refused(r) => Fault::Refused(r).with(json!({ "import_item": k })),
        f => f,
    }
}

pub enum Became {
    Made,
    Changed,
    Same,
}
pub fn fields(v: Value) -> Result<Map<String, Value>, Fault> {
    match v {
        Value::Object(m) => Ok(m),
        _ => Err(Fault::Broken("an imported thing without fields".into())),
    }
}

pub fn one(tx: &mut Tx, to: &Into, item: &Item) -> Result<Became, Fault> {
    let target = &tx.service::<Targets>()?.0;
    let id = &to.import.id;
    let theirs = fields(target.map(tx, to, item)?)?;
    let old = tx.get::<Arrived>(&(id.clone(), item.key.clone()))?;
    let what = item.what();
    for name in &item.names {
        let c = Called { import: id.clone(), name: name.clone(), key: item.key.clone() };
        // Names are for finding what a text means, and in a text a comment has none.
        if matches!(what, What::Ticket | What::Pull) && tx.get::<Called>(&c.key())?.as_ref() != Some(&c) {
            tx.put(&c)?;
        }
    }
    let Some(mut a) = old else {
        let around = Around::before(tx, to, item)?;
        let subject = target.save(tx, to, what, (item.at, Some(&item.data)), None, Value::Object(theirs.clone()))?;
        around.after(tx)?;
        let ours = target.now(tx, what, &subject)?.unwrap_or_default();
        tx.put(&Arrived {
            import: id.clone(),
            key: item.key.clone(),
            what,
            label: item.label(),
            hash: target.content(tx, what, &subject)?.map(|c| c.1.hash),
            subject,
            url: item.url.clone(),
            by: item.by.clone(),
            at: item.at,
            theirs: Value::Object(theirs),
            ours,
            round: to.import.round,
        })?;
        return Ok(Became::Made);
    };
    a.round = to.import.round;
    a.url.clone_from(&item.url);
    a.label = item.label();
    let Some(now) = target.now(tx, what, &a.subject)? else {
        // Someone took it away here, which an import does not undo.
        tx.put(&a)?;
        return Ok(Became::Same);
    };
    let now = fields(now)?;
    let mut new = now.clone();
    let mut taken = Vec::new();
    for (field, their) in &theirs {
        let our = &now[field];
        let (had, was) = (&a.ours[field], &a.theirs[field]);
        let key = (id.clone(), item.key.clone(), field.clone());
        let open = tx.get::<Conflict>(&key)?;
        match settle(Side { before: had, now: our }, Side { before: was, now: their }) {
            Settled::Keep => {}
            Settled::Conflict => {
                let c = Conflict {
                    import: key.0,
                    key: key.1,
                    label: item.label(),
                    field: key.2,
                    subject: a.subject.clone(),
                    ours: our.clone(),
                    theirs: their.clone(),
                };
                if open.as_ref() != Some(&c) {
                    tx.put(&c)?;
                }
                continue;
            }
            Settled::Same => {
                (a.ours[field], a.theirs[field]) = (our.clone(), their.clone());
            }
            Settled::Take => {
                new.insert(field.clone(), their.clone());
                a.theirs[field] = their.clone();
                taken.push(field.clone());
            }
        }
        if let Some(c) = open {
            tx.remove(&c)?;
            // They took their change back, so ours can be told after all.
            if to.import.step.is_some() && our != &a.ours[field] {
                crate::step::due(tx, id, &a.subject)?;
            }
        }
    }
    if taken.is_empty() {
        tx.put(&a)?;
        return Ok(Became::Same);
    }
    write(tx, to, Some(&item.data), &mut a, now, new)?;
    Ok(Became::Changed)
}
/// Saves `new` over `now`, and remembers what came of it.
fn write(
    tx: &mut Tx,
    to: &Into,
    data: Option<&Data>,
    a: &mut Arrived,
    now: Map<String, Value>,
    new: Map<String, Value>,
) -> Result<(), Fault> {
    let target = &tx.service::<Targets>()?.0;
    let same_text = target.content(tx, a.what, &a.subject)?.map(|c| c.1.hash) == a.hash;
    // A link that becomes another kind is another one.
    a.subject = target.save(tx, to, a.what, (a.at, data), Some(&a.subject), Value::Object(new.clone()))?;
    let after = target.now(tx, a.what, &a.subject)?.unwrap_or_default();
    for (field, v) in new {
        // What was taken, and what changed because of it. What someone wrote here stays theirs.
        if now[&field] != v || now[&field] != after[&field] {
            a.ours[&field] = after[&field].clone();
        }
    }
    // Text that someone here had a part in is not the import's to accept.
    a.hash = if same_text { target.content(tx, a.what, &a.subject)?.map(|c| c.1.hash) } else { None };
    tx.put(a)
}

/// Making a link can change what it links, such as closing a duplicate. That is not a change that
/// somebody made here.
struct Around(Option<(Arrived, Value)>);
impl Around {
    fn before(tx: &Tx, to: &Into, item: &Item) -> Result<Self, Fault> {
        let crate::item::Data::Link { from, .. } = &item.data else { return Ok(Around(None)) };
        let Some(a) = tx.get::<Arrived>(&(to.import.id.clone(), from.clone()))? else { return Ok(Around(None)) };
        let now = tx.service::<Targets>()?.0.now(tx, a.what, &a.subject)?;
        Ok(Around(now.map(|n| (a, n))))
    }
    fn after(self, tx: &mut Tx) -> Result<(), Fault> {
        let Some((mut a, before)) = self.0 else { return Ok(()) };
        let now = tx.service::<Targets>()?.0.now(tx, a.what, &a.subject)?.unwrap_or_default();
        if now == before {
            return Ok(());
        }
        for (field, v) in fields(now)? {
            if before[&field] != v {
                a.ours[&field] = v;
            }
        }
        tx.put(&a)
    }
}

/// What was read is done with.
pub fn clear(tx: &mut Tx, i: &Import) -> Result<(), Fault> {
    for c in tx.list::<Chunk>(&(&i.id,), None, usize::MAX)?.items {
        tx.remove(&c)?;
    }
    Ok(())
}
/// Adds a line to the report, unless it is there already.
pub fn miss_once(tx: &mut Tx, i: &mut Import, m: Missed) -> Result<(), Fault> {
    let all = tx.list::<Line>(&(&i.id,), None, usize::MAX)?.items;
    if all.iter().any(|l| l.missed == m) { Ok(()) } else { miss(tx, i, m) }
}
/// Remembers what both sides say after something was told there.
pub fn sent(
    tx: &mut Tx,
    i: &Import,
    subject: &str,
    what: What,
    key: String,
    ours: Map<String, Value>,
    there: crate::item::Batch,
) -> Result<(), Fault> {
    for p in &there.people {
        matched(tx, p, None)?;
        tx.put(&Seen { import: i.id.clone(), person: p.key.clone() })?;
    }
    let to = Into { import: i.clone() };
    let target = &tx.service::<Targets>()?.0;
    let old = tx.get::<Arrived>(&(i.id.clone(), key.clone()))?;
    let item = there.items.into_iter().find(|x| x.key == key);
    let theirs = item.as_ref().map(|x| target.map(tx, &to, x)).transpose()?;
    let Some(mut a) = old else {
        for name in item.iter().flat_map(|x| &x.names).filter(|_| what == What::Ticket) {
            tx.put(&Called { import: i.id.clone(), name: name.clone(), key: key.clone() })?;
        }
        return tx.put(&Arrived {
            import: i.id.clone(),
            what,
            label: item.as_ref().map_or_else(|| key.clone(), Item::label),
            subject: subject.into(),
            url: item.as_ref().and_then(|x| x.url.clone()),
            by: item.as_ref().and_then(|x| x.by.clone()),
            at: item.as_ref().map_or(tx.now(), |x| x.at),
            // Nothing is known of it if it went away at once.
            theirs: theirs.unwrap_or_else(|| Value::Object(ours.clone())),
            ours: Value::Object(ours),
            hash: None,
            round: i.round,
            key,
        });
    };
    for (field, v) in ours {
        if let Some(t) = &theirs {
            a.theirs[&field] = t[&field].clone();
        }
        a.ours[&field] = v;
    }
    tx.put(&a)
}

/// What was there before and is not now.
fn gone(tx: &mut Tx, mut i: Import) -> Result<Value, Fault> {
    let page = tx.by::<Arrived>("round", &(&i.id,), None, FEW)?.items;
    let old: Vec<Arrived> = page.into_iter().filter(|a| a.round < i.round).collect();
    if old.is_empty() {
        if i.step.is_none() {
            tx.service::<Targets>()?.0.done(tx, &Into { import: i.clone() })?;
        }
        clear(tx, &i)?;
        if i.step.is_some() {
            return crate::step::looked(tx, i).map(|()| Value::Null);
        }
        enter(tx, &mut i, State::Done)?;
        return Ok(Value::Null);
    }
    for mut a in old {
        let target = &tx.service::<Targets>()?.0;
        let unchanged = target.now(tx, a.what, &a.subject)?.is_none_or(|n| n == a.ours);
        if unchanged && target.remove(tx, a.what, &a.subject)? {
            tx.remove(&a)?;
            i.count(a.what).changed += 1;
            continue;
        }
        a.round = i.round;
        tx.put(&a)?;
        let m = Missed {
            key: a.label,
            part: None,
            why: "It was imported before and is no longer there. It stays here.".into(),
            instead: Some("Close or delete it here if it is not needed.".into()),
        };
        miss(tx, &mut i, m)?;
    }
    tx.put(&i)?;
    ask(tx, &i)?;
    Ok(Value::Null)
}

/// Someone made it here what it is there, and so there is no conflict any more.
pub fn agreed(tx: &mut Tx, to: &Into, subject: &str) -> Result<(), Fault> {
    let Some(mut a) = to.there(tx, subject)? else { return Ok(()) };
    let all = tx.list::<Conflict>(&(&a.import, &a.key), None, usize::MAX)?.items;
    if all.is_empty() {
        return Ok(());
    }
    let now = tx.service::<Targets>()?.0.now(tx, a.what, subject)?.unwrap_or_default();
    for c in all.into_iter().filter(|c| now[&c.field] == c.theirs) {
        (a.ours[&c.field], a.theirs[&c.field]) = (c.theirs.clone(), c.theirs.clone());
        tx.remove(&c)?;
    }
    tx.put(&a)
}

/// A person decided a conflict.
pub fn decide(tx: &mut Tx, i: Import, c: Conflict, take: bool) -> Result<(), Fault> {
    let found = tx.get::<Arrived>(&(i.id.clone(), c.key.clone()))?;
    let mut a = found.ok_or_else(|| Fault::not_found("such imported item"))?;
    let target = &tx.service::<Targets>()?.0;
    let now = target.now(tx, a.what, &a.subject)?;
    let now = fields(now.ok_or_else(|| Fault::conflict("It is no longer here, so there is nothing to decide."))?)?;
    // As if both had said this, and then it was changed here if ours stays. So it is sent there if
    // the two are kept in step, and a later change there does not replace it unseen.
    a.theirs[&c.field] = c.theirs.clone();
    a.ours[&c.field] = if take { now[&c.field].clone() } else { c.theirs.clone() };
    if take {
        let mut new = now.clone();
        new.insert(c.field.clone(), c.theirs.clone());
        tx.from_outside(|tx| write(tx, &Into { import: i }, None, &mut a, now, new))?;
    } else {
        tx.put(&a)?;
        if i.step.is_some() {
            crate::step::due(tx, &c.import, &a.subject)?;
        }
    }
    tx.remove(&c)
}

#[derive(Serialize, Deserialize)]
struct Accepting {
    import: String,
    at: u64,
    after: Option<String>,
}
pub fn accept(tx: &mut Tx, i: &Import, after: Option<String>) -> Result<(), Fault> {
    let at = i.accepted.as_ref().map_or(0, |a| a.at);
    let next = Accepting { import: i.id.clone(), at, after };
    tx.effect(ACCEPT, &place(), serde_json::to_value(next)?, 0).map(drop)
}
pub fn accepting(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(e) = engine.take_effect(realm, ACCEPT, "imports", HOLD, now)? else { return Ok(false) };
    let n: Accepting = serde_json::from_value(e.payload.clone())?;
    engine.system(realm, "imports.accepting", now, move |tx| accept_some(tx, n))?;
    engine.finish_effect(realm, &e, Value::Null, now).map(|_| true)
}
fn accept_some(tx: &mut Tx, n: Accepting) -> Result<Value, Fault> {
    let Some(mut i) = tx.get::<Import>(&n.import)? else { return Ok(Value::Null) };
    let Some(mut d) = i.accepted.clone().filter(|d| d.at == n.at && d.going) else { return Ok(Value::Null) };
    let page = tx.list::<Arrived>(&(&i.id,), n.after.as_deref(), 200)?;
    for a in &page.items {
        let target = &tx.service::<Targets>()?.0;
        let mut found = Vec::new();
        if a.what == What::Repository && !d.only_members {
            found = target.code(tx, &a.subject, d.at)?;
            d.code |= !found.is_empty();
        }
        // Only exactly what the import wrote. What others changed since is not a part of it.
        if let Some((scope, origin)) = target.content(tx, a.what, &a.subject)?
            && a.hash.as_ref() == Some(&origin.hash)
            && !tx.is_trusted(&scope, &origin)?
        {
            let who = a.by.as_ref().map(|p| tx.get::<Known>(p)).transpose()?.flatten().and_then(|k| k.member);
            let writes =
                |who: String| Ok::<_, Fault>(tx.level_for(&Actor::member(&who, "system"), &scope)? >= Level::Write);
            if !d.only_members || who.map(writes).transpose()?.unwrap_or(false) {
                d.count += 1;
                found.push((scope, origin));
            }
        }
        for (scope, origin) in found {
            match tx.accept_import(&scope, &origin, &i.id, &d.by) {
                Ok(()) => {}
                Err(Fault::Refused(r)) => {
                    d.going = false;
                    (i.accepted, i.problem) = (Some(d), Some(r.message));
                    tx.put(&i)?;
                    return Ok(Value::Null);
                }
                Err(e) => return Err(e),
            }
        }
    }
    d.going = page.next.is_some();
    i.accepted = Some(d);
    tx.put(&i)?;
    if page.next.is_some() {
        accept(tx, &i, page.next)?;
    }
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::whole;

    #[test]
    fn only_whole_words_become_links() {
        let t = "bd-1, bd-1.2, (bd-1) abd-1 bd-12 https://x.org/bd-1 and bd-1. bd-1";
        let want = "ticket:a, bd-1.2, (ticket:a) abd-1 bd-12 https://x.org/bd-1 and ticket:a. ticket:a";
        assert_eq!(whole(t, "bd-1", "ticket:a"), want);
        // What was written once is not taken apart again.
        assert_eq!(whole(want, "ticket", "x"), want);
    }
}
