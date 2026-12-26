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
    /// Emails, daily summaries, and what a browser was given.
    pub mails: usize,
    pub summaries: usize,
    pub browser: usize,
    /// What did not go out any more, because it was dealt with or seen first.
    pub spared: usize,
    /// Emails with nothing left that their reader may read.
    pub withheld: usize,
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
        self.mails += o.mails;
        self.summaries += o.summaries;
        self.browser += o.browser;
        self.spared += o.spared;
        self.withheld += o.withheld;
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
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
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
/// The app, the browser, an email, the daily summary.
type Ways = [bool; 4];
const WAYS: [&str; 4] = ["app", "browser", "email", "summary"];
const SOURCES: [&str; 3] = ["person", "agent", "plumbline"];
const SORTS: [Sort; 3] = [Sort::Asked, Sort::Theirs, Sort::News];
impl Sort {
    fn name(self) -> &'static str {
        match self {
            Sort::Asked => "request",
            Sort::Theirs => "outcome",
            Sort::News => "news",
        }
    }
    /// Until someone chooses.
    fn ways(self, source: usize) -> Ways {
        match (self, source) {
            (Sort::Asked, 0) => [true, true, true, false],
            (Sort::Asked, 1) => [true, true, false, true],
            (Sort::News, 1 | 2) => [false, false, false, true],
            _ => [true, false, false, true],
        }
    }
}
/// Something that has yet to go out.
#[derive(Clone, Debug)]
struct Going {
    to: usize,
    subject: String,
    what: &'static str,
    sort: Sort,
    source: usize,
    waits: Option<&'static str>,
    seq: u64,
    ways: Ways,
}
/// An email: whether it is the summary, and for each object what is said how often.
type Email = (bool, BTreeMap<String, BTreeMap<String, u64>>);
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
    ways: BTreeMap<(usize, Sort, usize), Ways>,
    only_by_hand: [bool; PEOPLE],
    hour: [u64; PEOPLE],
    going: Vec<Going>,
    /// When the next email and the next summary are due.
    due: [[Option<u64>; 2]; PEOPLE],
}
impl Model {
    fn way(&self, to: usize, sort: Sort, source: usize) -> Ways {
        self.ways.get(&(to, sort, source)).copied().unwrap_or(sort.ways(source))
    }
    /// The next time the clock shows someone's hour, in UTC.
    fn morning(&self, who: usize, now: u64) -> u64 {
        let today = now / (24 * HOUR) * 24 * HOUR + self.hour[who] * HOUR;
        if today > now { today } else { today + 24 * HOUR }
    }
    fn spare(&mut self, which: impl Fn(&Going) -> bool) {
        let before = self.going.len();
        self.going.retain(|g| !which(g));
        self.tally.spared += before - self.going.len();
    }
    /// What goes out to someone at this time.
    fn sends(&mut self, who: usize, now: u64) -> Vec<Email> {
        let mut out = vec![];
        for (n, way) in [(0, 2), (1, 3)] {
            if self.due[who][n].is_none_or(|d| d > now) {
                continue;
            }
            self.due[who][n] = None;
            let mut said = BTreeMap::<String, BTreeMap<String, u64>>::new();
            let mut any = false;
            for i in 0..self.going.len() {
                let g = self.going[i].clone();
                if g.to != who || !g.ways[way] {
                    continue;
                }
                self.going[i].ways[way] = false;
                if self.way(who, g.sort, g.source)[way] {
                    any = true;
                    if self.reads(who, &g.subject) {
                        *said.entry(g.subject).or_default().entry(g.what.into()).or_default() += 1;
                    }
                }
            }
            if !said.is_empty() {
                out.push((n == 1, said));
            } else if any {
                self.tally.withheld += 1;
            }
        }
        out
    }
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
        if who != AGENT && !self.only_by_hand[who] {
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
        let known = self.items.get(&(to, subject.clone())).is_some_and(|i| i.open().any(|s| s.seq == h.seq));
        let sent = self.going.iter().any(|g| g.to == to && g.subject == subject && g.seq == h.seq);
        if sort == Sort::News && (known || sent) {
            return;
        }
        if sort == Sort::Asked {
            self.takes_part(to, &subject);
        }
        let source = by.map_or(2, |b| usize::from(b == AGENT));
        let ways = self.way(to, sort, source);
        if to != AGENT && ways[1..].contains(&true) {
            let subject = subject.clone();
            self.going.push(Going { to, subject, what, sort, source, waits, seq: h.seq, ways });
            if ways[2] {
                self.due[to][0].get_or_insert(h.at + 3 * 60_000);
            }
            if ways[3] {
                let morning = self.morning(to, h.at);
                self.due[to][1].get_or_insert(morning);
            }
        }
        if !ways[0] {
            return;
        }
        let item = self.items.entry((to, subject)).or_default();
        let same = item.said.iter().position(|s| s.fate == Fate::Open && s.what == what && s.sort == sort);
        let times = same.map_or(0, |i| item.said.remove(i).times);
        self.tally.again += usize::from(times > 0);
        item.said.push(Said { what, sort, waits, times: times + 1, seq: h.seq, fate: Fate::Open });
        if sort != Sort::News {
            item.away_until = None;
        }
        self.tally.told += 1;
    }
    fn news(&mut self, h: &Happened, by: Option<usize>, what: &'static str) {
        (0..PEOPLE).for_each(|to| self.tell(h, by, to, what, Sort::News, None));
    }
    fn settle(&mut self, subject: &str, who: Option<usize>, which: impl Fn(Option<&'static str>) -> bool) {
        self.spare(|g| g.subject == subject && who.is_none_or(|w| w == g.to) && which(g.waits));
        for ((m, s), item) in &mut self.items {
            if s != subject || who.is_some_and(|w| w != *m) {
                continue;
            }
            let before = item.open().count();
            for s in item.said.iter_mut().filter(|s| which(s.waits)) {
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
                self.settle(&subject, None, |w| w == Some("assigned"));
                if let Some(to) = find(&data["member"]).filter(|to| t.assignee == Some(*to) && !t.closed) {
                    self.tell(h, by, to, "This ticket was assigned to you.", Sort::Asked, Some("assigned"));
                }
            }
            ("ticket.claimed", _) => {
                let holder = find(&data["holder"]);
                self.settle(&subject, holder, |w| w.is_some());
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
            ("ticket.closed", t) => {
                self.settle(&subject, None, |_| true);
                let cancelled = data["category"] == "cancelled";
                // Whoever was at work on it would go on for nothing.
                if let Some(to) = t.and_then(|t| t.assignee).filter(|_| cancelled) {
                    self.tell(h, by, to, "This ticket was cancelled.", Sort::Theirs, None);
                }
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
                self.store.meanwhile(0, move || drop(world::follow(&other, REALM, now)));
            }
            let done = world::follow(&self.all[one], REALM, now);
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
    /// The emails that go out now, as whoever gets them reads them. Time goes on while a worker
    /// waits for one that another holds, and an organization's clock never goes back.
    fn emails(&self, rng: &mut Rng, clock: &mut u64) -> Vec<(String, Email)> {
        let now = *clock;
        self.ring(inbox::routes::GO, now);
        let mut out = vec![];
        loop {
            let one = &self.all[rng.below(2)];
            let e = match one.take_effect(REALM, inbox::routes::MAIL, "mail", 60_000, *clock) {
                Ok(Some(e)) => e,
                Ok(None) => return out,
                Err(Fault::Store(_)) => {
                    // It may be held by a worker that never heard so, and is free again after that.
                    *clock += 60_000;
                    continue;
                }
                Err(e) => panic!("{e:?}"),
            };
            let written = loop {
                match inbox::routes::write(one, REALM, &e.payload, now) {
                    Err(Fault::Store(_)) => {}
                    w => break w.unwrap(),
                }
            };
            if let Some(w) = written {
                let said = w.about.into_iter().map(|p| (p.about, p.what.into_iter().collect())).collect();
                out.push((e.payload["member"].as_str().unwrap().to_owned(), (w.summary, said)));
            }
            while let Err(e) = one.finish_effect(REALM, &e, Value::Null, now) {
                assert!(matches!(e, Fault::Store(_)), "{e:?}");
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
    m.hour = [8; PEOPLE];
    let mut old_seen = [0_u64; PEOPLE];

    for step in 0..steps {
        let at = format!("seed {seed}, step {step}");
        now += [0, 1, 50, 2 * 60_000, 20 * 60_000, 3 * HOUR][rng.below(6)];
        let me = rng.below(PEOPLE);
        let actor = who[me].clone();
        let some = (!m.tickets.is_empty()).then(|| rng.below(m.tickets.len()));
        let subject = some.map(|i| m.tickets[i].subject.clone()).unwrap_or_default();
        let ticket = subject.trim_start_matches("ticket:").to_owned();
        let can = m.reads(me, &subject);
        match (rng.below(18), some) {
            (0 | 1, _) if m.tickets.len() < 6 => {
                let private = rng.one_in(3);
                let in_project = !private && rng.one_in(2);
                // They have nothing in common, so nobody is told that their work overlaps.
                let title = ["Anchor", "Bridge", "Canvas", "Dune", "Ember", "Flint"][m.tickets.len()];
                let mut input = json!({ "team": if private { "h" } else { "core" }, "title": title });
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
                let input = json!({ "ticket": ticket });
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
                let mut gone = vec![];
                for ((_, about), item) in
                    m.items.iter_mut().filter(|((w, _), i)| *w == me && i.away_until.is_none_or(|u| u <= now))
                {
                    let before = item.open().count();
                    if before > 0 {
                        gone.push(about.clone());
                    }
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
                m.spare(|g| g.to == me && g.seq <= seen && g.ways[0] && gone.contains(&g.subject));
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
                    m.spare(|g| g.to == me && g.subject == subject && g.ways[0]);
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
            (16, _) => {
                let (sort, source) = (SORTS[rng.below(3)], rng.below(3));
                let ways: Ways = std::array::from_fn(|_| rng.one_in(2));
                let routes: BTreeMap<_, _> = WAYS.iter().zip(ways).collect();
                let reset = rng.one_in(4);
                let one = json!({ "kind": sort.name(), "source": SOURCES[source], "routes": routes });
                let set = s.ask(&mut rng, &actor, "inbox.choose", json!({ "reset": reset, "routes": [one] }), now);
                if reset {
                    m.ways.retain(|(w, _, _), _| *w != me);
                }
                m.ways.insert((me, sort, source), ways);
                for row in set.unwrap()["routes"].as_array().unwrap() {
                    let Some(sort) = SORTS.into_iter().find(|s| row["kind"] == s.name()) else { continue };
                    let source = SOURCES.iter().position(|s| row["source"] == *s).unwrap();
                    let is = WAYS.map(|w| row["routes"][w].as_bool().unwrap());
                    assert_eq!(is, m.way(me, sort, source), "{at}: what was chosen");
                }
            }
            (17, _) => {
                let (hand, hour) = (rng.one_in(3), rng.below(24) as u64);
                let input = json!({ "follow_by_taking_part": !hand, "summary": { "hour": hour, "zone": "UTC" } });
                s.ask(&mut rng, &actor, "inbox.choose", input, now).unwrap();
                m.only_by_hand[me] = hand;
                if m.hour[me] != hour {
                    m.hour[me] = hour;
                    m.due[me][1] = m.due[me][1].map(|_| m.morning(me, now));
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
                    "ticket.hold_expired" | "ticket.released" => (t.holder, t.assignee) = (None, None),
                    "ticket.closed" => (t.closed, t.holder) = (true, None),
                    "ticket.assigned" => t.assignee = find(&data["member"]),
                    "ticket.reopened" => (t.closed, t.assignee) = (false, None),
                    _ => {}
                }
            }
        }
        for h in &events {
            m.hear(h, &who);
        }
        // A browser that was open all along is given what came with this step.
        let before = events.first().map_or(s.seq, |h| h.seq - 1);
        for (i, a) in who.iter().enumerate() {
            let got = s.ask(&mut rng, a, "inbox.arrived", json!({ "after": before }), now).unwrap();
            let one = |x: &Value| ["about", "what"].map(|f| x[f].as_str().unwrap().to_owned());
            let got: Vec<_> = got["items"].as_array().unwrap().iter().map(one).collect();
            let new = |g: &&Going| g.to == i && g.ways[1] && g.seq > before && m.reads(i, &g.subject);
            let mut new: Vec<_> = m.going.iter().filter(new).collect();
            new.sort_by_key(|g| (g.seq, &g.subject, g.what));
            let new: Vec<_> = new.into_iter().map(|g| [g.subject.clone(), g.what.to_owned()]).collect();
            assert_eq!(got, new, "{at}: what a browser shows {}", a.member);
            m.tally.browser += new.len();
        }
        if rng.one_in(2) {
            let rung = now;
            let mut sent = s.emails(&mut rng, &mut now);
            for (i, a) in who.iter().enumerate() {
                let mut expected = m.sends(i, rung);
                let mut mine: Vec<Email> = sent.iter().filter(|(to, _)| *to == a.member).map(|x| x.1.clone()).collect();
                sent.retain(|(to, _)| *to != a.member);
                mine.sort();
                expected.sort();
                assert_eq!(mine, expected, "{at}: emails to {}", a.member);
                let summaries = expected.iter().filter(|e| e.0).count();
                m.tally.summaries += summaries;
                m.tally.mails += expected.len() - summaries;
            }
            assert!(sent.is_empty(), "{at}: {sent:?}");
            m.going.retain(|g| g.ways[1..].contains(&true));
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
