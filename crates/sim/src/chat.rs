//! People and an agent talk in channels, threads and a ticket's discussion, over two servers whose
//! store fails, while their own devices lose the connection, come back, and catch up. A simple
//! model written separately from the product says which requests are accepted, and what each
//! device has to show (G12, CHAT-16).

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world::{self, World};
use files::store::Files;
use kernel::op::RefusalCode;
use kernel::{Actor, Engine, Fault, Request};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const REALM: &str = "sim";
const DAY: u64 = 86_400_000;
const ADA: usize = 0;
const BOT: usize = 3;
/// Owns the organization and is in no channel.
const BOSS: usize = 4;
const NAMES: [&str; 4] = ["ada", "ben", "eve", "bot"];
const WORDS: [&str; 4] = ["red", "blue", "green", "pink"];
const FACES: [&str; 2] = ["👍", "🎉"];

#[derive(Clone, Debug)]
struct Said {
    id: String,
    by: usize,
    text: String,
    at: u64,
    deleted: bool,
    pinned: bool,
    faces: BTreeSet<(usize, usize)>,
    /// For the copy of a reply in the channel: the reply.
    copies: Option<String>,
    mentions: BTreeSet<usize>,
}
/// What one device shows of one message.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    id: String,
    text: String,
    deleted: bool,
    pinned: bool,
    faces: BTreeMap<String, u64>,
}
#[derive(Clone, Default)]
struct Talk {
    /// Which place decides who can read it. `None` for a ticket, which everyone here can read.
    channel: Option<usize>,
    all: Vec<Said>,
}
struct Place {
    private: bool,
    members: BTreeSet<usize>,
    /// The channel's own setting, and the organization's for channels of its kind.
    days: [Option<u64>; 2],
    /// Up to when an earlier setting removed everything.
    cleared: u64,
}
struct Later {
    due: u64,
    who: usize,
    channel: usize,
    text: String,
}

struct Model {
    places: Vec<Place>,
    talks: BTreeMap<String, Talk>,
    read: BTreeMap<(usize, String), u64>,
    later: Vec<Later>,
}
impl Model {
    fn can_read(&self, talk: &str, who: usize) -> bool {
        self.talks.get(talk).is_some_and(|t| match t.channel {
            None => true,
            Some(c) => !self.places[c].private || self.places[c].members.contains(&who),
        })
    }
    fn can_write(&self, talk: &str, who: usize) -> bool {
        self.talks.get(talk).is_some_and(|t| t.channel.is_none_or(|c| self.places[c].members.contains(&who)))
    }
    fn kept(&self, talk: &str, at: u64, now: u64) -> bool {
        self.talks[talk].channel.is_none_or(|c| {
            let p = &self.places[c];
            at > p.cleared && p.days.iter().flatten().all(|d| now < at + d * DAY)
        })
    }
    /// Everything `who` should see, by number.
    fn view(&self, talk: &str, now: u64) -> BTreeMap<u64, Line> {
        let all = self.talks[talk].all.iter().zip(1..);
        all.filter(|(m, _)| self.kept(talk, m.at, now))
            .map(|(m, n)| {
                let mut faces = BTreeMap::new();
                for (_, f) in &m.faces {
                    *faces.entry(FACES[*f].to_owned()).or_default() += 1;
                }
                let text = m.text.clone();
                (n, Line { id: m.id.clone(), text, deleted: m.deleted, pinned: m.pinned, faces })
            })
            .collect()
    }
    fn find(&mut self, id: &str) -> Option<(String, &mut Said)> {
        self.talks.iter_mut().find_map(|(k, t)| t.all.iter_mut().find(|m| m.id == id).map(|m| (k.clone(), m)))
    }
    /// Someone's own place in a conversation, after they wrote as number `n`.
    fn wrote(&mut self, who: usize, talk: &str, n: u64) {
        if self.read.get(&(who, talk.to_owned())).copied().unwrap_or(0) + 1 >= n {
            self.read.insert((who, talk.to_owned()), n);
        }
    }
    fn add(&mut self, talk: &str, m: Said) -> u64 {
        let who = m.by;
        let all = &mut self.talks.entry(talk.to_owned()).or_default().all;
        all.push(m);
        let n = all.len() as u64;
        self.wrote(who, talk, n);
        n
    }
}

/// What a device does with an answer to `chat.changes`: the same as the web app
/// (`web/src/areas/chat/stream.ts`).
#[derive(Clone, Default)]
struct Device {
    at: u64,
    seen: BTreeMap<u64, Line>,
}
fn line(m: &Value) -> (u64, Line) {
    let faces = m["reactions"].as_array().unwrap().iter();
    let l = Line {
        id: m["id"].as_str().unwrap().into(),
        text: m["text"].as_str().unwrap().into(),
        deleted: m["deleted_by"].is_string(),
        pinned: m["pinned"].as_bool().unwrap(),
        faces: faces.map(|r| (r["emoji"].as_str().unwrap().into(), r["count"].as_u64().unwrap())).collect(),
    };
    (m["n"].as_u64().unwrap(), l)
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub accepted: usize,
    pub refused: usize,
    /// A device that was behind by several messages has all of them again.
    pub caught_up: usize,
    /// It took more than one answer to get there.
    pub in_parts: usize,
    /// Messages that were gone because of a retention setting.
    pub expired: usize,
    /// Messages that a device had shown and that were edited or removed while it was away.
    pub corrected: usize,
    pub scheduled: usize,
    pub found: usize,
}

struct Sim {
    seed: u64,
    step: usize,
    servers: [Engine; 2],
    people: Vec<Actor>,
    rng: Rng,
    now: u64,
}
impl Sim {
    fn ask(&mut self, who: usize, op: &str, input: Value) -> Result<Value, String> {
        let key = format!("{} {}", self.step, self.rng.roll());
        let s = self.rng.below(2);
        let done = world::insist(&self.servers[s], REALM, &self.people[who], op, input.clone(), &key, self.now);
        if done.is_ok() && self.rng.one_in(4) {
            // The answer was lost on the way, so the device sends it again.
            world::insist(&self.servers[1 - s], REALM, &self.people[who], op, input.clone(), &key, self.now).unwrap();
        }
        match done {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => {
                let fits = matches!(r.code, RefusalCode::Conflict | RefusalCode::NotFound | RefusalCode::Forbidden);
                assert!(fits, "{}: {op} {input}: {r:?}", self.at());
                Err(r.message)
            }
            Err(other) => panic!("{}: {op} {input}: {other:?}", self.at()),
        }
    }
    fn look(&mut self, who: usize, op: &str, input: Value) -> Result<Value, String> {
        let r =
            Request { actor: self.people[who].clone(), op: op.into(), input, key: None, expect: None, preview: false };
        match self.servers[self.rng.below(2)].run(REALM, r, self.now) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r.message),
            Err(other) => panic!("{}: {op}: {other:?}", self.at()),
        }
    }
    fn at(&self) -> String {
        format!("seed {}, step {}", self.seed, self.step)
    }
    fn ring(&mut self, kind: &str) {
        for _ in 0..200 {
            let s = self.rng.below(2);
            match self.servers[s].ring(REALM, kind, self.now) {
                Ok(true) | Err(Fault::Store(_)) => {}
                Ok(false) => return,
                Err(other) => panic!("{}: {kind}: {other:?}", self.at()),
            }
        }
        panic!("{}: {kind} never ends", self.at());
    }
}

/// Runs one simulated history and stops with the seed at the first difference from the model.
pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let store = Arc::new(FaultyStore::new(seed ^ 0xabcd, [0, 3, 10][rng.below(3)]));
    let files = Files::memory();
    let server = || app::engine(store.clone(), files.clone());
    let servers = [server(), server()];
    let World { owner, team } = world::found(&servers[0], REALM);
    let boss = Actor::member(&owner, "web");
    let mut s = Sim { seed, step: 0, servers, people: vec![boss], rng, now: 10 * DAY };
    let id = |v: Value| v["id"].as_str().unwrap().to_owned();
    let mut people = Vec::new();
    for name in &NAMES[..BOT] {
        let m = s.ask(0, "access.add_member", json!({ "name": name, "kind": "person" })).unwrap();
        people.push(Actor::member(&id(m), "web"));
    }
    let sponsor = json!({ "member": people[ADA].member });
    let bot = s.ask(0, "access.add_member", json!({ "name": "bot", "kind": "agent", "sponsor": sponsor })).unwrap();
    people.push(Actor::member(&id(bot), "mcp"));
    let ticket = id(s.ask(0, "tickets.create", json!({ "team": team, "title": "T" })).unwrap());
    let ticket = format!("ticket:{ticket}");
    people.push(s.people[0].clone());
    s.people = people;

    let mut m = Model { places: vec![], talks: BTreeMap::new(), read: BTreeMap::new(), later: vec![] };
    let mut channels = Vec::new();
    for private in [false, true] {
        let c = s.ask(ADA, "chat.create_channel", json!({ "name": format!("c{private}"), "private": private }));
        let c = id(c.unwrap());
        let name = format!("channel:{c}");
        m.places.push(Place { private, members: BTreeSet::from([ADA]), days: [None; 2], cleared: 0 });
        m.talks.insert(name.clone(), Talk { channel: Some(channels.len()), all: vec![] });
        channels.push((c, name));
    }
    m.talks.insert(ticket.clone(), Talk::default());
    let mut devices: BTreeMap<(usize, String), Device> = BTreeMap::new();
    let mut tally = Tally::default();

    for step in 1..=steps {
        s.step = step;
        s.now += [1, 1000, 3_600_000, DAY / 3][s.rng.below(4)];
        if s.rng.one_in(20) {
            // A server is killed. Everything it had in memory is gone.
            let n = s.rng.below(2);
            s.servers[n] = server();
        }
        // What is due happens before anything else at this time.
        s.ring("chat.send");
        m.later.sort_by_key(|l| l.due);
        while m.later.first().is_some_and(|l| l.due <= s.now) {
            let l = m.later.remove(0);
            let talk = channels[l.channel].1.clone();
            if m.can_write(&talk, l.who) {
                let mentions = mentioned(&l.text);
                m.add(&talk, said(String::new(), l.who, &l.text, s.now, mentions));
                tally.scheduled += 1;
            }
        }
        if s.rng.one_in(3) {
            s.ring("chat.expire");
        }

        let who = s.rng.below(4);
        let c = s.rng.below(2);
        let (channel, name) = channels[c].clone();
        let mut names: Vec<String> = m.talks.keys().cloned().collect();
        let some_talk = names.swap_remove(s.rng.below(names.len()));
        let everything: Vec<(String, u64, Said)> =
            m.talks.iter().flat_map(|(k, t)| t.all.iter().zip(1..).map(|(x, n)| (k.clone(), n, x.clone()))).collect();
        let one = everything.get(s.rng.below(everything.len())).cloned();
        let text = some_text(&mut s.rng);
        let at = s.at();
        // Whether the one acting can see the chosen message now.
        let sees = |m: &Model, talk: &str, x: &Said| m.can_read(talk, who) && m.kept(talk, x.at, s.now);

        let mut done = |accepted: bool, expected: bool, what: &str| {
            assert_eq!(accepted, expected, "{at}: {what} by {}: accepted, expected", NAMES[who]);
            if accepted {
                tally.accepted += 1
            } else {
                tally.refused += 1
            }
            accepted
        };
        match s.rng.below(20) {
            0..=5 => {
                // To a channel, a thread, or the ticket.
                let fits = m.can_write(&some_talk, who)
                    && (!some_talk.starts_with("thread:") || thread_is_there(&m, &some_talk, s.now));
                let r = s.ask(who, "chat.post", json!({ "conversation": some_talk, "text": text }));
                if done(r.is_ok(), fits, &format!("posting to {some_talk}")) {
                    let r = r.unwrap();
                    let new = id(r["message"].clone());
                    let n = m.add(&some_talk, said(new, who, &text, s.now, mentioned(&text)));
                    assert_eq!(r["message"]["n"], n, "{at}: number");
                }
            }
            6 | 7 => {
                // A reply, which may begin a thread, and may show in the channel too.
                let Some((talk, _, x)) = one.filter(|(t, ..)| t.starts_with("channel:")) else { continue };
                let thread = format!("thread:{}", x.copies.as_ref().unwrap_or(&x.id));
                // Replying to the copy of a reply goes to that reply's thread, which `find` knows.
                if x.copies.is_some() || x.id.is_empty() {
                    continue;
                }
                let too = s.rng.one_in(3);
                let gone = !m.kept(&talk, x.at, s.now);
                if gone {
                    // Whether it is still there then depends on its replies.
                    continue;
                }
                let input = json!({ "conversation": thread, "text": text, "in_channel_too": too });
                let r = s.ask(who, "chat.post", input);
                if done(r.is_ok(), m.can_write(&talk, who), "replying") {
                    let channel = m.talks[&talk].channel;
                    m.talks.entry(thread.clone()).or_insert(Talk { channel, all: vec![] });
                    let r = r.unwrap();
                    let new = id(r["message"].clone());
                    m.add(&thread, said(new.clone(), who, &text, s.now, mentioned(&text)));
                    if too {
                        let copy = r["message"]["repeated_in"].as_str().unwrap().to_owned();
                        let copy = Said { copies: Some(new), ..said(copy, who, "", s.now, BTreeSet::new()) };
                        m.add(&talk, copy);
                    }
                }
            }
            8 | 9 => {
                let Some((talk, _, x)) = one.filter(|x| !x.2.id.is_empty()) else { continue };
                let fits =
                    sees(&m, &talk, &x) && x.by == who && x.copies.is_none() && !x.deleted && m.can_write(&talk, who);
                let r = s.ask(who, "chat.edit", json!({ "message": x.id, "text": text }));
                if done(r.is_ok(), fits, "editing") {
                    let (_, x) = m.find(&x.id).unwrap();
                    x.text = text.clone();
                    x.mentions.extend(mentioned(&text));
                }
            }
            10 | 11 => {
                let Some((talk, _, x)) = one.filter(|x| !x.2.id.is_empty()) else { continue };
                let manages = m.talks[&talk].channel.is_some() && who == ADA;
                let fits = sees(&m, &talk, &x) && (x.by == who || manages);
                let r = s.ask(who, "chat.delete", json!({ "message": x.id }));
                if done(r.is_ok(), fits, "deleting") {
                    let original = x.copies.unwrap_or(x.id);
                    for t in m.talks.values_mut() {
                        for y in &mut t.all {
                            if y.id == original || y.copies.as_ref() == Some(&original) {
                                (y.deleted, y.pinned) = (true, false);
                                y.text.clear();
                                y.faces.clear();
                            }
                        }
                    }
                }
            }
            12 | 13 => {
                let Some((talk, _, x)) = one.filter(|x| !x.2.id.is_empty()) else { continue };
                let (face, on) = (s.rng.below(2), !s.rng.one_in(3));
                let fits = sees(&m, &talk, &x) && !x.deleted && x.copies.is_none();
                let r = s.ask(who, "chat.react", json!({ "message": x.id, "emoji": FACES[face], "on": on }));
                if done(r.is_ok(), fits, "reacting") {
                    let (_, x) = m.find(&x.id).unwrap();
                    if on {
                        x.faces.insert((who, face))
                    } else {
                        x.faces.remove(&(who, face))
                    };
                }
            }
            14 => {
                let Some((talk, _, x)) = one.filter(|x| !x.2.id.is_empty()) else { continue };
                // On the ticket everyone here only reads and comments.
                let fits = sees(&m, &talk, &x)
                    && !x.deleted
                    && x.copies.is_none()
                    && m.talks[&talk].channel.is_some()
                    && m.can_write(&talk, who);
                let r = s.ask(who, "chat.pin", json!({ "message": x.id, "pinned": true }));
                if done(r.is_ok(), fits, "pinning") {
                    m.find(&x.id).unwrap().1.pinned = true;
                }
            }
            15 | 16 => {
                let other = 1 + s.rng.below(3);
                let inside = m.places[c].members.contains(&other);
                let private = m.places[c].private;
                let last = m.talks[&name].all.len() as u64;
                let member = s.people[other].member.clone();
                let mut enter = || {
                    if !inside {
                        m.places[c].members.insert(other);
                        m.read.entry((other, name.clone())).or_insert(last);
                    }
                };
                match s.rng.below(4) {
                    0 | 1 => {
                        let r = s.ask(ADA, "chat.add_members", json!({ "channel": channel, "members": [member] }));
                        assert!(r.is_ok(), "{at}: {r:?}");
                        enter();
                    }
                    2 => {
                        let r = s.ask(other, "chat.join_channel", json!({ "channel": channel }));
                        assert_eq!(r.is_ok(), !private || inside, "{at}: joining: {r:?}");
                        if r.is_ok() {
                            enter();
                        }
                    }
                    _ => {
                        let input = json!({ "channel": channel, "who": { "member": member } });
                        let r = s.ask(ADA, "chat.remove_member", input);
                        assert_eq!(r.is_ok(), inside, "{at}: removing: {r:?}");
                        m.places[c].members.remove(&other);
                    }
                }
            }
            17 => {
                let last = m.talks[&some_talk].all.len() as u64;
                let upto = s.rng.below(last as usize + 3) as u64;
                let fits = m.can_read(&some_talk, who)
                    && (!some_talk.starts_with("thread:") || thread_is_there(&m, &some_talk, s.now));
                let r = s.ask(who, "chat.mark_read", json!({ "conversation": some_talk, "upto": upto }));
                if done(r.is_ok(), fits, "reading") {
                    let before = m.read.get(&(who, some_talk.clone())).copied().unwrap_or(0);
                    if upto.min(last) > before {
                        m.read.insert((who, some_talk), upto.min(last));
                    }
                }
            }
            18 => {
                let days = Some(s.rng.below(4) as u64).filter(|d| *d > 0);
                let (r, which) = if s.rng.one_in(3) {
                    // For both kinds of channel at once.
                    let input = json!({ "public": days, "private": days });
                    (s.ask(BOSS, "chat.set_retention", input), 1)
                } else {
                    let input = json!({ "channel": channel, "keep_days": days.unwrap_or(0) });
                    (s.ask(ADA, "chat.edit_channel", input), 0)
                };
                assert!(r.is_ok(), "{at}: {r:?}");
                for (_, p) in m.places.iter_mut().enumerate().filter(|(n, _)| which == 1 || *n == c) {
                    p.cleared = p.cleared.max(p.days[which].map_or(0, |d| s.now - d * DAY));
                    p.days[which] = days;
                }
            }
            _ => {
                let due = s.now + 1 + s.rng.below(DAY as usize / 2) as u64;
                let r = s.ask(who, "chat.schedule", json!({ "conversation": name, "text": text, "at": due }));
                if done(r.is_ok(), m.can_write(&name, who), "scheduling") {
                    m.later.push(Later { due, who, channel: c, text });
                }
            }
        }

        // Someone's device is back for a while. It asks for what changed, some at a time, and may
        // lose the connection again before it has everything.
        let reader = s.rng.below(4);
        let talks: Vec<String> = m.talks.keys().cloned().collect();
        for talk in talks {
            if s.rng.one_in(2) {
                continue;
            }
            let there = !talk.starts_with("thread:") || thread_is_there(&m, &talk, s.now);
            let key = (reader, talk.clone());
            if !m.can_read(&talk, reader) || !there {
                let r = s.look(reader, "chat.changes", json!({ "conversation": talk, "after": 0 }));
                assert!(r.is_err(), "{at}: {} can read {talk}", NAMES[reader]);
                // The app forgets what it may no longer show.
                devices.remove(&key);
                continue;
            }
            let mut d = devices.remove(&key).unwrap_or_default();
            let before = d.clone();
            let limit = 1 + s.rng.below(4);
            let mut parts = 0;
            let whole = loop {
                let input = json!({ "conversation": talk, "after": d.at, "limit": limit });
                let r = s.look(reader, "chat.changes", input).unwrap_or_else(|e| panic!("{at}: {talk}: {e}"));
                let at_before = std::mem::replace(&mut d.at, r["at"].as_u64().unwrap());
                assert!(r["more"] == false || d.at > at_before, "{at}: asking again would never end");
                for x in r["messages"].as_array().unwrap() {
                    let (n, l) = line(x);
                    d.seen.insert(n, l);
                }
                let first = r["first"].as_u64().unwrap();
                d.seen.retain(|n, _| *n >= first);
                parts += 1;
                if r["more"] == false {
                    break true;
                }
                if s.rng.one_in(6) {
                    break false;
                }
            };
            if whole {
                for (n, x) in (1..).zip(&mut m.talks.get_mut(&talk).unwrap().all) {
                    // Nobody was told the identifier of a scheduled message, so learn it here.
                    if let Some(l) = d.seen.get(&n).filter(|_| x.id.is_empty()) {
                        x.id.clone_from(&l.id);
                    }
                }
                let right = m.view(&talk, s.now);
                // Gone before anyone had read it.
                let unread_ids = right.values().all(|l| !l.id.is_empty());
                assert!(
                    unread_ids && d.seen == right,
                    "{at}: {talk} for {}: {:#?} is not {right:#?}",
                    NAMES[reader],
                    d.seen
                );
                let news = d.seen.keys().filter(|n| !before.seen.contains_key(n)).count();
                tally.caught_up += usize::from(news > 1);
                tally.in_parts += usize::from(parts > 1);
                tally.expired += before.seen.keys().filter(|n| !d.seen.contains_key(n)).count();
                tally.corrected += before.seen.iter().filter(|(n, l)| d.seen.get(n).is_some_and(|x| x != *l)).count();
                // Opening it afresh shows the end of the same.
                let r = s.look(reader, "chat.read", json!({ "conversation": talk })).unwrap();
                let fresh: BTreeMap<u64, Line> = r["messages"].as_array().unwrap().iter().map(line).collect();
                let last = m.talks[&talk].all.len() as u64;
                let from = last.saturating_sub(1) / 50 * 50 + 1;
                let end: BTreeMap<u64, Line> = right.into_iter().filter(|(n, _)| *n >= from).collect();
                assert_eq!(fresh, end, "{at}: {talk} read afresh");
            }
            devices.insert(key, d);
        }

        // The numbers beside the channels, what mentions the reader, and what a search finds.
        let seen = s.look(reader, "chat.overview", json!({})).unwrap();
        for (n, (channel, name)) in channels.iter().enumerate() {
            let line = seen["channels"].as_array().unwrap().iter().find(|l| l["channel"]["id"] == **channel);
            assert_eq!(line.is_some(), m.places[n].members.contains(&reader), "{at}: listed");
            if let Some(l) = line {
                let gone = m.talks[name].all.iter().take_while(|x| !m.kept(name, x.at, s.now)).count() as u64;
                let upto = m.read.get(&(reader, name.clone())).copied().unwrap_or(0).max(gone);
                assert_eq!(l["unread"], m.talks[name].all.len() as u64 - upto, "{at}: unread for {}", NAMES[reader]);
            }
        }
        let now = s.now;
        let visible = |m: &Model, f: &dyn Fn(&Said) -> bool| -> BTreeSet<(String, u64)> {
            let all = m.talks.iter().filter(|(k, _)| m.can_read(k, reader));
            all.flat_map(|(k, t)| t.all.iter().zip(1..).map(move |(x, n)| (k, x, n)))
                .filter(|(k, x, _)| m.kept(k, x.at, now) && !x.deleted && x.copies.is_none() && f(x))
                .map(|(k, _, n)| (k.clone(), n))
                .collect()
        };
        let ids = |items: &Value, part: &str| -> BTreeSet<(String, u64)> {
            let all = items.as_array().unwrap().iter().map(|i| if part.is_empty() { i } else { &i[part] });
            all.map(|f| &f["message"])
                .map(|x| (x["conversation"].as_str().unwrap().into(), x["n"].as_u64().unwrap()))
                .collect()
        };
        let word = WORDS[s.rng.below(4)];
        let right = visible(&m, &|x| x.text.split(' ').any(|w| w == word));
        let (mut after, mut found) = (Value::Null, BTreeSet::new());
        loop {
            let r = s.look(reader, "chat.search", json!({ "text": word, "after": after })).unwrap();
            found.extend(ids(&r["items"], ""));
            after = r["next"].clone();
            if after.is_null() {
                break;
            }
        }
        assert_eq!(found, right, "{at}: {} looks for {word}", NAMES[reader]);
        tally.found += found.len();
        let r = s.look(reader, "chat.mentions", json!({})).unwrap();
        if r["next"].is_null() {
            let mine = visible(&m, &|x| x.mentions.contains(&reader) && x.by != reader);
            let told = ids(&r["items"], "found");
            assert!(told.is_subset(&mine), "{at}: {told:?} was not meant for {}", NAMES[reader]);
            // Someone who could not read it then is not told later, so only the ticket has to match.
            let on_ticket =
                |all: BTreeSet<(String, u64)>| all.into_iter().filter(|(t, _)| *t == ticket).collect::<Vec<_>>();
            assert_eq!(on_ticket(told), on_ticket(mine), "{at}: mentions of {}", NAMES[reader]);
        }
    }
    tally
}

/// A thread is there as long as the message it is under, or as its newest reply.
fn thread_is_there(m: &Model, thread: &str, now: u64) -> bool {
    let root = thread.trim_start_matches("thread:");
    let above = m.talks.iter().find_map(|(k, t)| t.all.iter().find(|x| x.id == root).map(|x| (k, x.at)));
    let last = m.talks[thread].all.last().map_or(0, |x| x.at);
    above.is_some_and(|(k, at)| m.kept(k, at, now)) || m.kept(thread, last, now)
}
fn said(id: String, by: usize, text: &str, at: u64, mentions: BTreeSet<usize>) -> Said {
    let text = text.to_owned();
    Said { id, by, text, at, deleted: false, pinned: false, faces: BTreeSet::new(), copies: None, mentions }
}
fn some_text(rng: &mut Rng) -> String {
    let mut words = vec![WORDS[rng.below(4)].to_owned(), WORDS[rng.below(4)].to_owned()];
    if rng.one_in(3) {
        words.push(format!("@{}", NAMES[rng.below(4)]));
    }
    words.join(" ")
}
fn mentioned(text: &str) -> BTreeSet<usize> {
    (0..4).filter(|n| text.contains(&format!("@{}", NAMES[*n]))).collect()
}
