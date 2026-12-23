//! People and an agent work on tickets, choose what they follow, and clear and put off what
//! reaches them, while they lose and get back access, on two servers whose store fails. A model
//! written separately from the product goes through the log and says what everyone's inbox has in
//! it, line for line (NAV-3, NAV-11, G8).

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world;
use files::store::Files;
use kernel::tx::Happened;
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub told: usize,
    /// Nobody was told, because they had muted it, chose not to follow it, or could not read it.
    pub muted: usize,
    pub off: usize,
    pub hidden: usize,
    /// Items that were dealt with elsewhere.
    pub settled: usize,
    /// Lines that stayed because they came after what was seen.
    pub unseen: usize,
    pub cleared: usize,
    pub put_off: usize,
    pub came_back: usize,
    pub brought_back: usize,
    /// The same thing happened again and was counted.
    pub again: usize,
}
impl Tally {
    pub fn add(&mut self, o: Tally) {
        self.told += o.told;
        self.muted += o.muted;
        self.off += o.off;
        self.hidden += o.hidden;
        self.settled += o.settled;
        self.unseen += o.unseen;
        self.cleared += o.cleared;
        self.put_off += o.put_off;
        self.came_back += o.came_back;
        self.brought_back += o.brought_back;
        self.again += o.again;
    }
}

const REALM: &str = "inbox";
const HOUR: u64 = 3_600_000;
/// The private team. Everyone can read the other one.
const PRIVATE: &str = "team:h";
const PEOPLE: usize = 4;
/// The last one is an agent, which follows nothing by itself.
const AGENT: usize = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Choice {
    Follow,
    Unfollow,
    Mute,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Sort {
    /// Meant for exactly them.
    Asked,
    /// About something of theirs.
    Theirs,
    News,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Fate {
    Open,
    Cleared(u64),
    Settled,
}
#[derive(Clone, Debug)]
struct Said {
    what: &'static str,
    sort: Sort,
    waits: Option<&'static str>,
    times: u64,
    seq: u64,
    fate: Fate,
}
#[derive(Clone, Debug, Default)]
struct Item {
    said: Vec<Said>,
    away_until: Option<u64>,
}
impl Item {
    fn open(&self) -> impl Iterator<Item = &Said> {
        self.said.iter().filter(|s| s.fate == Fate::Open)
    }
}
#[derive(Clone)]
struct T {
    subject: String,
    private: bool,
    project: bool,
    assignee: Option<usize>,
    holder: Option<usize>,
    closed: bool,
}
#[derive(Default)]
struct Model {
    tickets: Vec<T>,
    items: BTreeMap<(usize, String), Item>,
    /// What each chose or came to follow by taking part.
    chosen: BTreeMap<(usize, String), Choice>,
    can_read: [bool; PEOPLE],
    project: String,
    tally: Tally,
}
impl Model {
    fn ticket(&self, subject: &str) -> Option<&T> {
        self.tickets.iter().find(|t| t.subject == subject)
    }
    fn reads(&self, who: usize, subject: &str) -> bool {
        self.can_read[who] || self.ticket(subject).is_none_or(|t| !t.private)
    }
    /// What was chosen for the object, or else for its project.
    fn choice(&self, who: usize, subject: &str) -> Option<Choice> {
        let own = self.chosen.get(&(who, subject.to_owned()));
        let project = self.ticket(subject).is_some_and(|t| t.project);
        own.or_else(|| self.chosen.get(&(who, self.project.clone())).filter(|_| project)).copied()
    }
    fn takes_part(&mut self, who: usize, subject: &str) {
        if who != AGENT {
            self.chosen.entry((who, subject.to_owned())).or_insert(Choice::Follow);
        }
    }
    fn tell(
        &mut self,
        h: &Happened,
        by: Option<usize>,
        to: usize,
        what: &'static str,
        sort: Sort,
        waits: Option<&'static str>,
    ) {
        let subject = h.event.subject.clone();
        let choice = self.choice(to, &subject);
        let wanted = match sort {
            Sort::Asked => true,
            Sort::Theirs => choice != Some(Choice::Mute),
            Sort::News => choice == Some(Choice::Follow),
        };
        if by == Some(to) {
            return;
        }
        if !wanted {
            match choice {
                Some(Choice::Mute) => self.tally.muted += 1,
                Some(Choice::Unfollow) => self.tally.off += 1,
                _ => {}
            }
            return;
        }
        if !self.reads(to, &subject) {
            self.tally.hidden += 1;
            return;
        }
        // To begin with, news of what programs do is only for the summary.
        if sort == Sort::News && by.is_none_or(|b| b == AGENT) {
            return;
        }
        let item = self.items.entry((to, subject.clone())).or_default();
        if sort == Sort::News && item.open().any(|s| s.seq == h.seq) {
            return;
        }
        let same = item.said.iter().position(|s| s.fate == Fate::Open && s.what == what && s.sort == sort);
        let times = same.map_or(0, |i| item.said.remove(i).times);
        self.tally.again += usize::from(times > 0);
        item.said.push(Said { what, sort, waits, times: times + 1, seq: h.seq, fate: Fate::Open });
        if sort != Sort::News {
            item.away_until = None;
        }
        self.tally.told += 1;
        if sort == Sort::Asked {
            self.takes_part(to, &subject);
        }
    }
    fn news(&mut self, h: &Happened, by: Option<usize>, what: &'static str) {
        (0..PEOPLE).for_each(|to| self.tell(h, by, to, what, Sort::News, None));
    }
    fn settle(&mut self, subject: &str, who: Option<usize>, which: impl Fn(&Said) -> bool) {
        for ((m, s), item) in &mut self.items {
            if s != subject || who.is_some_and(|w| w != *m) {
                continue;
            }
            let before = item.open().count();
            for s in item.said.iter_mut().filter(|s| which(s)) {
                s.fate = Fate::Settled;
            }
            if before > 0 && item.open().count() == 0 {
                item.away_until = None;
                self.tally.settled += 1;
            }
        }
    }
    /// One event of the log, as NAV-3 and TKT say who should know of it.
    fn hear(&mut self, h: &Happened, who: &[Actor]) {
        let find = |id: &Value| who.iter().position(|a| *id == a.member.as_str());
        let by = find(&json!(h.actor.member));
        let subject = h.event.subject.clone();
        if let Some(by) = by.filter(|_| subject.starts_with("ticket:") || subject.starts_with("project:")) {
            self.takes_part(by, &subject);
        }
        let data = &h.event.data;
        let t = self.ticket(&subject).cloned();
        match (h.event.kind.as_str(), t) {
            ("ticket.created", _) => self.news(h, by, "This ticket was created."),
            ("ticket.assigned", Some(t)) => {
                self.settle(&subject, None, |s| s.waits == Some("assigned"));
                if let Some(to) = find(&data["member"]).filter(|to| t.assignee == Some(*to) && !t.closed) {
                    self.tell(h, by, to, "This ticket was assigned to you.", Sort::Asked, Some("assigned"));
                }
            }
            ("ticket.claimed", _) => {
                let holder = find(&data["holder"]);
                self.settle(&subject, holder, |s| s.waits.is_some());
            }
            ("ticket.moved", _) => match data["cause"].as_str().unwrap() {
                "claimed" => self.news(h, by, "Someone began to work on this ticket."),
                "planned" | "by_hand" if !["done", "cancelled"].contains(&data["to"].as_str().unwrap()) => {
                    self.news(h, by, "This ticket changed status.");
                }
                _ => {}
            },
            ("ticket.hold_expired", _) => {
                let what = "Your hold on this ticket ran out, so others can take it.";
                self.tell(h, by, find(&data["holder"]).unwrap(), what, Sort::Theirs, Some("hold"));
            }
            ("ticket.taken_over", _) => {
                let what = "Someone else took this ticket over from you.";
                self.tell(h, by, find(&data["from"]).unwrap(), what, Sort::Theirs, None);
            }
            ("ticket.ready", Some(t)) => {
                let what = "Nothing holds this ticket up any more.";
                if let Some(to) = t.assignee.filter(|_| t.holder.is_none()) {
                    self.tell(h, by, to, what, Sort::Theirs, None);
                }
                self.news(h, by, what);
            }
            ("ticket.closed", _) => {
                self.settle(&subject, None, |_| true);
                let cancelled = data["category"] == "cancelled";
                self.news(h, by, if cancelled { "This ticket was cancelled." } else { "This ticket was finished." });
            }
            ("ticket.reopened", _) => self.news(h, by, "This ticket was opened again."),
            _ => {}
        }
    }
    /// What someone's inbox should show: for each object, what was said, newest first, and how often.
    fn shows(&self, who: usize, now: u64, later: bool) -> BTreeMap<String, Vec<(String, u64)>> {
        let mut out = BTreeMap::new();
        for ((m, subject), item) in &self.items {
            let away = item.away_until.is_some_and(|u| now < u);
            if *m != who || away != later || !self.reads(who, subject) {
                continue;
            }
            let said: Vec<(String, u64)> = item.open().map(|s| (s.what.to_owned(), s.times)).collect();
            if !said.is_empty() {
                out.insert(subject.clone(), said.into_iter().rev().collect());
            }
        }
        out
    }
}

struct Servers {
    store: Arc<FaultyStore>,
    all: [Arc<Engine>; 2],
    seq: u64,
    asked: u64,
}
impl Servers {
    fn ask(&mut self, rng: &mut Rng, who: &Actor, op: &str, input: Value, now: u64) -> Result<Value, String> {
        self.asked += 1;
        let key = format!("k{}", self.asked);
        match world::insist(&self.all[rng.below(2)], REALM, who, op, input, &key, now) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r.message),
            Err(e) => panic!("{op}: {e:?}"),
        }
    }
    /// Both servers sort, each whenever it gets to it, until neither has anything to do.
    fn sort(&self, rng: &mut Rng, now: u64) {
        let mut quiet = 0;
        while quiet < 2 {
            let one = rng.below(2);
            if rng.one_in(3) {
                // The other one sorts the same between this one's look and its commit.
                let other = Arc::clone(&self.all[1 - one]);
                self.store.meanwhile(0, move || drop(inbox::sort::work(&other, REALM, now)));
            }
            let done = inbox::sort::work(&self.all[one], REALM, now);
            self.store.no_more();
            match done {
                Ok(false) => quiet += 1,
                Ok(true) | Err(Fault::Store(_)) => quiet = 0,
                Err(e) => panic!("{e:?}"),
            }
        }
    }
    fn ring(&self, kind: &str, now: u64) {
        loop {
            match self.all[0].ring(REALM, kind, now) {
                Ok(false) => return,
                Ok(true) | Err(Fault::Store(_)) => {}
                Err(e) => panic!("{kind}: {e:?}"),
            }
        }
    }
    fn new_events(&mut self) -> Vec<Happened> {
        let after = self.seq;
        let look = |v: &kernel::View| v.as_system("the model reads the log", |v| v.events(after, 10_000));
        let ((all, to), _) = self.all[0].look(REALM, Actor::nobody("system"), 1, look).unwrap();
        self.seq = to;
        all
    }
}

pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let store = Arc::new(FaultyStore::new(seed, 6));
    let files = Files::memory();
    let engine = || Arc::new(app::engine(Arc::<FaultyStore>::clone(&store), files.clone()));
    let mut s = Servers { all: [engine(), engine()], store: Arc::clone(&store), seq: 0, asked: 0 };
    let boss = Actor::member(&world::found(&s.all[0], REALM).owner, "web");
    let mut now = 10;
    let mut who = vec![boss.clone()];
    for (name, kind) in [("Ada", "person"), ("Bo", "person"), ("Cy", "agent")] {
        let m = s.ask(&mut rng, &boss, "access.add_member", json!({ "name": name, "kind": kind }), now).unwrap();
        who.push(Actor::member(m["id"].as_str().unwrap(), "web"));
    }
    let team = json!({ "name": "H", "handle": "h", "visibility": "private" });
    s.ask(&mut rng, &boss, "access.create_team", team, now).unwrap();
    let mut m = Model { can_read: [true; PEOPLE], ..Model::default() };
    let give = |s: &mut Servers, rng: &mut Rng, place: &str, to: &Actor, level: &str, now: u64| {
        let input = json!({ "place": place, "to": { "member": to.member }, "level": level });
        s.ask(rng, &boss, "access.give", input, now).unwrap();
    };
    for a in &who[1..] {
        for place in ["team:core", PRIVATE] {
            give(&mut s, &mut rng, place, a, "manage", now);
        }
    }
    let project = json!({ "name": "P", "goal": "G", "teams": ["core"] });
    let id = s.ask(&mut rng, &boss, "projects.create", project, now).unwrap()["id"].as_str().unwrap().to_owned();
    m.project = format!("project:{id}");
    let mut old_seen = [0_u64; PEOPLE];

    for step in 0..steps {
        let at = format!("seed {seed}, step {step}");
        now += [0, 1, 50, 20 * 60_000][rng.below(4)];
        let me = rng.below(PEOPLE);
        let actor = who[me].clone();
        let some = (!m.tickets.is_empty()).then(|| rng.below(m.tickets.len()));
        let subject = some.map(|i| m.tickets[i].subject.clone()).unwrap_or_default();
        let ticket = subject.trim_start_matches("ticket:").to_owned();
        let can = m.reads(me, &subject);
        match (rng.below(16), some) {
            (0 | 1, _) if m.tickets.len() < 6 => {
                let private = rng.one_in(3);
                let in_project = !private && rng.one_in(2);
                let mut input = json!({ "team": if private { "h" } else { "core" }, "title": "T" });
                if in_project {
                    input["project"] = json!(id);
                }
                if m.can_read[me] || !private {
                    let t = s.ask(&mut rng, &actor, "tickets.create", input, now).unwrap();
                    m.tickets.push(T {
                        subject: format!("ticket:{}", t["id"].as_str().unwrap()),
                        private,
                        project: in_project,
                        assignee: None,
                        holder: None,
                        closed: false,
                    });
                }
            }
            (2 | 3, Some(i)) if can => {
                let to = rng.below(PEOPLE);
                let input = json!({ "ticket": ticket, "assignee": who[to].member });
                if s.ask(&mut rng, &actor, "tickets.update", input, now).is_ok() {
                    m.tickets[i].assignee = Some(to);
                }
            }
            (4, Some(_)) if can => drop(s.ask(&mut rng, &actor, "tickets.claim", json!({ "ticket": ticket }), now)),
            (5, Some(_)) if can => {
                let input = json!({ "ticket": ticket, "reason": "It is mine." });
                drop(s.ask(&mut rng, &actor, "tickets.take_over", input, now));
            }
            (6, Some(_)) if can => {
                let input = json!({ "ticket": ticket, "reason": "No." });
                drop(s.ask(&mut rng, &actor, "tickets.cancel", input, now));
            }
            (7 | 8, Some(_)) if can => {
                let input = json!({ "ticket": ticket, "reason": "Yes." });
                drop(s.ask(&mut rng, &actor, "tickets.reopen", input, now));
            }
            (9 | 10, _) => {
                let about = if rng.one_in(3) || some.is_none() { m.project.clone() } else { subject.clone() };
                let (name, choice) = [
                    ("follow", Some(Choice::Follow)),
                    ("unfollow", Some(Choice::Unfollow)),
                    ("mute", Some(Choice::Mute)),
                    ("automatic", None),
                ][rng.below(4)];
                let input = json!({ "subject": about, "choice": name });
                let had = m.chosen.contains_key(&(me, about.clone()));
                let answer = s.ask(&mut rng, &actor, "inbox.follow", input, now);
                let allowed = m.reads(me, &about) || (choice.is_none() && had);
                assert_eq!(answer.is_ok(), allowed, "{at}: {answer:?}");
                match choice {
                    _ if !allowed => {}
                    Some(c) => drop(m.chosen.insert((me, about), c)),
                    None => drop(m.chosen.remove(&(me, about))),
                }
            }
            (11, _) => {
                // What was seen may be long ago.
                let seen = if rng.one_in(2) {
                    s.ask(&mut rng, &actor, "inbox.list", json!({}), now).unwrap()["seen"].as_u64().unwrap()
                } else {
                    old_seen[me]
                };
                s.ask(&mut rng, &actor, "inbox.clear", json!({ "seen": seen }), now).unwrap();
                for ((_, _), item) in
                    m.items.iter_mut().filter(|((w, _), i)| *w == me && i.away_until.is_none_or(|u| u <= now))
                {
                    let before = item.open().count();
                    for l in item.said.iter_mut().filter(|l| l.fate == Fate::Open) {
                        if l.seq <= seen {
                            l.fate = Fate::Cleared(now);
                            m.tally.cleared += 1;
                        } else {
                            m.tally.unseen += 1;
                        }
                    }
                    if before > 0 && item.open().count() == 0 {
                        item.away_until = None;
                    }
                }
            }
            (12, Some(_)) => {
                let until = now + HOUR;
                let input = json!({ "about": [subject], "until": until });
                let answer = s.ask(&mut rng, &actor, "inbox.put_off", input, now);
                let item = m.items.get_mut(&(me, subject.clone())).filter(|i| i.open().count() > 0);
                assert_eq!(answer.is_ok(), item.is_some(), "{at}: {answer:?}");
                if let Some(item) = item {
                    item.away_until = Some(until);
                    m.tally.put_off += 1;
                }
            }
            (13, Some(_)) => {
                let input = json!({ "about": [subject] });
                let answer = s.ask(&mut rng, &actor, "inbox.bring_back", input, now);
                let item = m.items.get_mut(&(me, subject.clone()));
                let item = item.filter(|i| i.said.iter().any(|l| l.fate != Fate::Settled));
                assert_eq!(answer.is_ok(), item.is_some(), "{at}: {answer:?}");
                if let Some(item) = item {
                    item.away_until = None;
                    if item.open().count() == 0 {
                        let when = |l: &Said| if let Fate::Cleared(t) = l.fate { Some(t) } else { None };
                        let last = item.said.iter().filter_map(when).max();
                        for l in item.said.iter_mut().filter(|l| when(l).is_some() && when(l) == last) {
                            l.fate = Fate::Open;
                        }
                        m.tally.brought_back += 1;
                    }
                }
            }
            (14, _) if me != 0 => {
                m.can_read[me] = !m.can_read[me];
                let level = if m.can_read[me] { "manage" } else { "none" };
                // Without a grant it is not theirs to work on, and private.
                give(&mut s, &mut rng, PRIVATE, &actor, level, now);
            }
            _ => {
                s.ring("tickets.hold", now);
                if rng.one_in(2) {
                    s.ring(inbox::ops::BACK, now);
                }
            }
        }
        let events = s.new_events();
        s.sort(&mut rng, now);
        for h in &events {
            let data = &h.event.data;
            let find = |id: &Value| who.iter().position(|a| *id == a.member.as_str());
            // Where tickets stand is not what is checked here, so the model takes that from the log.
            if let Some(t) = m.tickets.iter_mut().find(|t| t.subject == h.event.subject) {
                match h.event.kind.as_str() {
                    "ticket.claimed" | "ticket.taken_over" => {
                        t.holder = find(&data["holder"]);
                        t.assignee = t.holder;
                    }
                    "ticket.hold_expired" | "ticket.released" => t.holder = None,
                    "ticket.closed" => (t.closed, t.holder) = (true, None),
                    "ticket.reopened" => t.closed = false,
                    _ => {}
                }
            }
        }
        for h in &events {
            m.hear(h, &who);
        }
        for i in m.items.values_mut().filter(|i| i.away_until.is_some_and(|u| u <= now)) {
            i.away_until = None;
            m.tally.came_back += 1;
        }

        for (i, a) in who.iter().enumerate() {
            for (part, later) in [("open", false), ("later", true)] {
                let shown = s.ask(&mut rng, a, "inbox.list", json!({ "part": part, "limit": 3 }), now).unwrap();
                let mut items = shown["items"].as_array().unwrap().clone();
                let mut next = shown["next"].clone();
                while let Some(after) = next.as_str() {
                    let input = json!({ "part": part, "limit": 3, "after": after });
                    let more = s.ask(&mut rng, a, "inbox.list", input, now).unwrap();
                    items.extend(more["items"].as_array().unwrap().iter().cloned());
                    next = more["next"].clone();
                }
                let line = |l: &Value| (l["what"].as_str().unwrap().to_owned(), l["times"].as_u64().unwrap());
                let mut found = BTreeMap::new();
                for x in &items {
                    let lines = x["notifications"].as_array().unwrap().iter().map(line).collect::<Vec<_>>();
                    let twice = found.insert(x["about"].as_str().unwrap().to_owned(), lines);
                    assert!(twice.is_none(), "{at}: an item is shown twice");
                }
                assert_eq!(found, m.shows(i, now, later), "{at}: {part} of {}", a.member);
                if !later && rng.one_in(8) {
                    old_seen[i] = shown["seen"].as_u64().unwrap();
                }
                if !later {
                    let n = s.ask(&mut rng, a, "inbox.count", json!({}), now).unwrap()["open"].clone();
                    assert_eq!(n, found.len(), "{at}: the count");
                }
            }
        }
    }
    m.tally
}
