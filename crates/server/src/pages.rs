//! Keeps what open pages show current, and works out again only what may have changed.
//!
//! A page follows what happens on one connection and gives it a name. When it reads something, it
//! says which page it is and gives the question a number. From then on, the answer is sent to it
//! again whenever it is another one. What an answer was made from says which commits can change it
//! ([`kernel::watch`]), so a commit costs work only for the pages that show what it changed.
//!
//! A page whose reads reach another server than its connection is told so, by the lack of
//! `current` in the answer, and reads them again whenever something happens.

use crate::Clock;
use crate::http::work;
use crate::live::{Follower, Live, next};
use axum::response::sse::Event;
use kernel::engine::Written;
use kernel::log::sha256_hex;
use kernel::watch::{Lately, Watched};
use kernel::{Actor, Engine, Fault};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::{Notify, Semaphore};
use tokio::time::{Instant, sleep_until};

/// One question of one page is worked out again at most this often.
const PAUSE: Duration = Duration::from_millis(300);
/// One that takes long is worked out again less often still: only after this many times as long.
const REST: u32 = 20;
/// While more is due than there is time for, what takes a millisecond longer waits this many longer.
/// So a new message does not wait for long lists that changed before it, and those do not wait for ever.
const WEIGHT: u32 = 150;
/// But never longer than this.
const LONGEST_REST: Duration = Duration::from_secs(1);
/// How many questions one page can have. More are read again whenever something happens.
const MOST: usize = 100;
/// How many answers are worked out at the same time, so that people who ask are not held up.
const AT_ONCE: usize = 6;
/// Longer answers are not sent by themselves. The page is told to ask.
const LONG: usize = 256 << 10;

struct Question {
    page: Arc<Follower>,
    name: String,
    /// What the page calls it.
    number: u32,
    turn: u64,
    op: String,
    input: Value,
    /// The hash of the answer the page has.
    has: String,
    again: Again,
    /// Whoever looks at the page did something themselves, and waits to see it.
    hurry: bool,
    last: Instant,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Again {
    /// Nothing it was made from has changed.
    No,
    Due,
    /// It waits for a place since then.
    Waiting(Instant),
    /// It is being worked out now.
    Going,
}

#[derive(Default)]
struct Room {
    pages: BTreeMap<String, Arc<Follower>>,
    questions: BTreeMap<u64, Question>,
    watched: Watched,
    /// The version of the state up to which it is known which keys were written.
    at: Option<u64>,
    lately: Lately,
    /// How long each operation takes here, lately and on average. One answer alone says little,
    /// because everything takes long at a moment when much else is asked.
    takes: BTreeMap<String, Duration>,
    next: u64,
    /// The position of the log at that version.
    seq: u64,
    /// The pages whose reader did something since it was last looked at what is due, and up to
    /// which position of the log.
    acted: BTreeMap<String, u64>,
    /// Those of them that have not been told yet that they show all of it.
    wait: BTreeMap<String, u64>,
    /// Rung when a question is due although nothing was committed.
    due: Arc<Notify>,
}
impl Room {
    fn forget(&mut self, id: u64) {
        self.questions.remove(&id);
        self.watched.remove(id);
    }
    fn find(&self, page: &str, number: u32) -> Option<u64> {
        self.questions.iter().find(|(_, q)| q.name == page && q.number == number).map(|(id, _)| *id)
    }
    fn took(&mut self, op: &str, time: Duration) {
        let known = self.takes.entry(op.to_owned()).or_insert(time);
        *known = (*known * 7 + time) / 8;
    }
    /// Tells pages whose reader did something when nothing they show is from before that. It says
    /// for which questions, because an answer to another one can still be on its way.
    fn all_shown(&mut self) {
        let (seq, pages, questions) = (self.seq, &self.pages, &self.questions);
        self.wait.retain(|name, did| {
            let Some(page) = pages.get(name) else { return false };
            let theirs = || questions.values().filter(|q| q.name == *name);
            if seq < *did || theirs().any(|q| q.again != Again::No) {
                return true;
            }
            let numbers: Vec<u32> = theirs().map(|q| q.number).collect();
            let said = Event::default().event("upto").data(json!({ "seq": seq, "numbers": numbers }).to_string());
            // Without it, the page only believes that it is behind, and asks again before it saves.
            let _ = page.to.try_send(Ok(said));
            false
        });
    }
    /// Which to work out now, of those that wait. Nothing if its page is gone or shows something else.
    fn next_waiting(&mut self) -> Option<(u64, Actor, String, Value)> {
        let until = |q: &Question| match q.again {
            Again::Waiting(since) => Some(since + self.takes.get(&q.op).copied().unwrap_or_default() * WEIGHT),
            _ => None,
        };
        let id = self.questions.iter().filter_map(|(id, q)| Some((!q.hurry, until(q)?, *id))).min()?.2;
        let q = self.questions.get_mut(&id)?;
        (q.again, q.last, q.hurry) = (Again::Going, Instant::now(), false);
        let actor = q.page.actor.lock().unwrap_or_else(PoisonError::into_inner).clone();
        Some((id, actor, q.op.clone(), q.input.clone()))
    }
}

pub struct Pages {
    engine: Arc<Engine>,
    clock: Clock,
    rooms: Mutex<BTreeMap<String, Room>>,
    places: Semaphore,
}

/// A page that asks something, as it says itself.
pub struct Asking {
    pub page: String,
    pub number: u32,
    /// The numbers of everything else it showed when it asked. The rest is forgotten, but not what
    /// was asked after this and came here before it, as `turn` says, which counts what it asks.
    pub shows: BTreeSet<u32>,
    pub turn: u64,
}

impl Pages {
    pub fn new(engine: Arc<Engine>, clock: Clock) -> Arc<Self> {
        Arc::new(Pages { engine, clock, rooms: Mutex::default(), places: Semaphore::new(AT_ONCE) })
    }
    fn rooms(&self) -> MutexGuard<'_, BTreeMap<String, Room>> {
        self.rooms.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// From now on `follower` is the page of this name, until its connection ends.
    pub fn open(self: &Arc<Self>, live: &Arc<Live>, realm: &str, name: &str, follower: &Arc<Follower>) {
        let mut rooms = self.rooms();
        let new = !rooms.contains_key(realm);
        let room = rooms.entry(realm.to_owned()).or_default();
        room.pages.insert(name.to_owned(), Arc::clone(follower));
        if new {
            tokio::spawn(Arc::clone(self).keep(Arc::clone(live), realm.to_owned()));
        }
    }

    /// The page is gone, or has to start again.
    pub fn close(&self, realm: &str, name: &str, follower: &Arc<Follower>) {
        let mut rooms = self.rooms();
        let Some(room) = rooms.get_mut(realm) else { return };
        room.pages.retain(|n, f| n != name || !Arc::ptr_eq(f, follower));
        let gone: Vec<u64> =
            room.questions.iter().filter(|(_, q)| Arc::ptr_eq(&q.page, follower)).map(|(id, _)| *id).collect();
        gone.into_iter().for_each(|id| room.forget(id));
    }

    /// Answers a question of a page that is open here, and keeps the answer current. Nothing if the
    /// page is not here or has too many, and then the question is asked like any other.
    pub fn answer(
        &self,
        realm: &str,
        who: &Actor,
        asking: &Asking,
        op: &str,
        input: &Value,
    ) -> Option<Result<Value, Fault>> {
        let page = {
            let mut rooms = self.rooms();
            let room = rooms.get_mut(realm)?;
            let page = Arc::clone(room.pages.get(&asking.page)?);
            let gone = |q: &Question| {
                q.name == asking.page
                    && q.turn < asking.turn
                    && q.number != asking.number
                    && !asking.shows.contains(&q.number)
            };
            let gone: Vec<u64> = room.questions.iter().filter(|(_, q)| gone(q)).map(|(id, _)| *id).collect();
            gone.into_iter().for_each(|id| room.forget(id));
            if room.questions.values().filter(|q| q.name == asking.page).count() >= MOST {
                return None;
            }
            page
        };
        let actor = page.actor.lock().unwrap_or_else(PoisonError::into_inner).clone();
        // Its name proves nothing. A token that may do less must not be answered like the page.
        // Having confirmed a moment ago changes with time, and nothing about what they can see.
        if actor != (Actor { in_person: actor.in_person, ..who.clone() }) {
            return None;
        }
        let begun = Instant::now();
        let a = match self.engine.answer(realm, actor, op, input, (self.clock)()) {
            Ok(a) => a,
            Err(f) => return Some(Err(f)),
        };
        let took = begun.elapsed();
        let mut rooms = self.rooms();
        let kept = rooms.get_mut(realm).filter(|r| r.pages.contains_key(&asking.page)).map(|room| {
            if let Some(old) = room.find(&asking.page, asking.number) {
                room.forget(old);
            }
            let at = *room.at.get_or_insert(a.version);
            let again = if room.lately.touches(&a.from, a.version, at) { Again::Due } else { Again::No };
            let id = room.next;
            room.next += 1;
            let q = Question {
                page,
                name: asking.page.clone(),
                number: asking.number,
                turn: asking.turn,
                op: op.to_owned(),
                input: input.clone(),
                has: sha256_hex(a.output.to_string().as_bytes()),
                again,
                hurry: false,
                last: Instant::now(),
            };
            room.took(op, took);
            room.questions.insert(id, q);
            if again == Again::Due {
                room.due.notify_one();
            } else {
                room.watched.put(id, a.from);
            }
            a.version
        });
        Some(Ok(json!({ "seq": a.seq, "output": a.output, "events": [], "repeated": false, "current": kept })))
    }

    /// Whoever looks at this page did something, up to position `seq` of the log. What that changed
    /// is sent to it before anything else and without a pause. It hears `acted` in any case, so that
    /// it notices a connection that went silent. False if the page is not here, and has to ask.
    pub fn acted(&self, realm: &str, who: &Actor, page: &str, seq: u64) -> bool {
        let mut rooms = self.rooms();
        let Some(room) = rooms.get_mut(realm) else { return false };
        let Some(follower) = room.pages.get(page) else { return false };
        let same = {
            let actor = follower.actor.lock().unwrap_or_else(PoisonError::into_inner);
            *actor == Actor { in_person: actor.in_person, ..who.clone() }
        };
        let heard = Event::default().event("acted").data(seq.to_string());
        if !same || follower.to.try_send(Ok(heard)).is_err() {
            return false;
        }
        room.acted.insert(page.to_owned(), seq);
        room.due.notify_one();
        true
    }

    async fn keep(self: Arc<Self>, live: Arc<Live>, realm: String) {
        let mut news = live.news(&realm);
        let due = Arc::clone(&self.rooms().entry(realm.clone()).or_default().due);
        loop {
            // Taken before looking at what was written, which then has all that they did.
            let (since, acted) = {
                let mut rooms = self.rooms();
                let Some(room) = rooms.get_mut(&realm) else { return };
                room.pages.retain(|_, f| !f.to.is_closed());
                if room.pages.is_empty() {
                    rooms.remove(&realm);
                    return;
                }
                let left: Vec<u64> =
                    room.questions.iter().filter(|(_, q)| q.page.to.is_closed()).map(|(id, _)| *id).collect();
                left.into_iter().for_each(|id| room.forget(id));
                (room.at, std::mem::take(&mut room.acted))
            };
            if let Some(since) = since {
                let (engine, org) = (Arc::clone(&self.engine), realm.clone());
                if let Ok(w) = work(move || engine.written(&org, since)).await {
                    self.note(&realm, since, w);
                }
            }
            let later = self.start(&realm, acted);
            tokio::select! {
                () = next(&mut news) => {}
                () = due.notified() => {}
                () = async { match later { Some(at) => sleep_until(at).await, None => std::future::pending().await } } => {}
            }
        }
    }
    /// Marks what has to be worked out again.
    fn note(&self, realm: &str, since: u64, written: Written) {
        let mut rooms = self.rooms();
        let Some(room) = rooms.get_mut(realm) else { return };
        let touched = match &written.keys {
            Some(keys) => room.watched.touched(keys),
            None => room.watched.all().collect(),
        };
        for id in touched {
            room.watched.remove(id);
            if let Some(q) = room.questions.get_mut(&id) {
                q.again = Again::Due;
            }
        }
        // The storage can be another machine now, which was behind.
        (room.at, room.seq) = (Some(written.version), written.seq);
        room.lately.add(since, written.version, written.keys);
    }
    /// Begins to work out what is due, and says when to look for the next.
    fn start(self: &Arc<Self>, realm: &str, acted: BTreeMap<String, u64>) -> Option<Instant> {
        let mut rooms = self.rooms();
        let room = rooms.get_mut(realm)?;
        let now = Instant::now();
        let mut later: Option<Instant> = None;
        // One that is being worked out now may turn out to be from before what they did.
        for q in room.questions.values_mut().filter(|q| q.again != Again::No && acted.contains_key(&q.name)) {
            q.hurry = true;
        }
        for q in room.questions.values_mut().filter(|q| q.again == Again::Due) {
            let takes = room.takes.get(&q.op).copied().unwrap_or_default();
            let at = q.last + PAUSE.max((takes * REST).min(LONGEST_REST));
            if at > now && !q.hurry {
                later = Some(later.map_or(at, |l| l.min(at)));
                continue;
            }
            q.again = Again::Waiting(now);
            tokio::spawn(Arc::clone(self).work_out(realm.to_owned()));
        }
        room.wait.extend(acted);
        room.all_shown();
        later
    }
    /// Works out one that waits. There is one of these for each, but which it takes is only decided
    /// when it has a place.
    async fn work_out(self: Arc<Self>, realm: String) {
        let Ok(_place) = self.places.acquire().await else { return };
        let asked = self.rooms().get_mut(&realm).and_then(Room::next_waiting);
        // The page is gone, or shows something else now.
        let Some((id, actor, op, input)) = asked else { return };
        let (engine, org, now) = (Arc::clone(&self.engine), realm.clone(), (self.clock)());
        let answer = work(move || {
            // Not the time before it had a thread.
            let begun = Instant::now();
            let a = engine.answer(&org, actor, &op, &input, now)?;
            let text = a.output.to_string();
            Ok((sha256_hex(text.as_bytes()), text.len(), a, begun.elapsed()))
        });
        let answer = answer.await;
        let mut rooms = self.rooms();
        let Some(room) = rooms.get_mut(&realm) else { return };
        if let (Ok((.., took)), Some(op)) = (&answer, room.questions.get(&id).map(|q| q.op.clone())) {
            room.took(&op, *took);
        }
        let Some(q) = room.questions.get_mut(&id) else { return };
        let say = |what: Value| Event::default().event("read").data(what.to_string());
        let (event, keep) = match answer {
            // It stays due, and there is no hurry.
            Err(Fault::Store(_)) => {
                (q.again, q.last, q.hurry) = (Again::Due, Instant::now(), false);
                room.due.notify_one();
                return;
            }
            Ok((_, length, ..)) if length > LONG => (Some(say(json!({ "number": q.number }))), false),
            Err(_) => (Some(say(json!({ "number": q.number }))), false),
            Ok((has, _, a, _)) => {
                let news = (has != q.has).then(|| {
                    say(json!({ "number": q.number, "seq": a.seq, "current": a.version, "output": a.output }))
                });
                q.has = has;
                // Much else is written while one answer is worked out. Only what it was made from counts.
                if room.at.is_some_and(|at| room.lately.touches(&a.from, a.version, at)) {
                    q.again = Again::Due;
                    room.due.notify_one();
                } else {
                    (q.again, q.hurry) = (Again::No, false);
                    room.watched.put(id, a.from);
                }
                (news, true)
            }
        };
        let slow = event.is_some_and(|e| matches!(q.page.to.try_send(Ok(e)), Err(TrySendError::Full(_))));
        let page = Arc::clone(&q.page);
        if slow {
            // It connects again and reads everything, instead of missing this.
            page.end.notify_one();
        } else if !keep {
            // From now on the page asks for this one itself.
            room.forget(id);
        }
        room.all_shown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn question(page: &Arc<Follower>, number: u32, op: &str, since: Instant) -> Question {
        Question {
            page: Arc::clone(page),
            name: "p".into(),
            number,
            turn: 0,
            op: op.into(),
            input: Value::Null,
            has: String::new(),
            again: Again::Waiting(since),
            hurry: false,
            last: since,
        }
    }

    /// Of all that waits, what takes little goes first, but what takes long does not wait for ever.
    #[test]
    fn what_takes_little_goes_before_what_takes_long() {
        let page = Arc::new(Follower {
            actor: Mutex::new(Actor::nobody("web")),
            subject: None,
            to: tokio::sync::mpsc::channel(1).0,
            only_newest: true,
            doubt: Notify::new(),
            end: Notify::new(),
        });
        let mut room = Room::default();
        room.took("long", Duration::from_millis(40));
        room.took("short", Duration::from_millis(2));
        let start = Instant::now();
        // A long one came first. The short ones come later, one each 100 ms.
        room.questions.insert(0, question(&page, 0, "long", start));
        for n in 1..=70_u32 {
            room.questions.insert(n.into(), question(&page, n, "short", start + Duration::from_millis(100) * n));
        }
        let order: Vec<u64> = std::iter::from_fn(|| room.next_waiting().map(|(id, ..)| id)).collect();
        // Six seconds count for its 40 ms, and 300 ms for the 2 ms of the others.
        assert_eq!(order[..56], (1..=56).collect::<Vec<u64>>()[..]);
        assert!((56..=57).contains(&order.iter().position(|id| *id == 0).unwrap()), "{order:?}");
        assert_eq!(order.len(), 71);
        assert!(room.questions.values().all(|q| q.again == Again::Going));
        // What someone did themselves goes before everything else.
        room.questions.insert(0, question(&page, 0, "short", start));
        room.questions.insert(1, Question { hurry: true, ..question(&page, 1, "long", start + LONGEST_REST) });
        assert_eq!(room.next_waiting().unwrap().0, 1);
    }

    /// One slow moment does not make an operation a slow one.
    #[test]
    fn how_long_an_operation_takes_is_an_average() {
        let mut room = Room::default();
        room.took("op", Duration::from_millis(8));
        room.took("op", Duration::from_millis(800));
        assert_eq!(room.takes["op"], Duration::from_millis(107));
        (0..40).for_each(|_| room.took("op", Duration::from_millis(8)));
        assert!(room.takes["op"] < Duration::from_millis(9));
    }
}
