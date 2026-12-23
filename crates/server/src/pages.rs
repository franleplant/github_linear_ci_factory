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
    last: Instant,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Again {
    /// Nothing it was made from has changed.
    No,
    Due,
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
    next: u64,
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
        let a = match self.engine.answer(realm, actor, op, input, (self.clock)()) {
            Ok(a) => a,
            Err(f) => return Some(Err(f)),
        };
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
                last: Instant::now(),
            };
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

    async fn keep(self: Arc<Self>, live: Arc<Live>, realm: String) {
        let mut news = live.news(&realm);
        let due = Arc::clone(&self.rooms().entry(realm.clone()).or_default().due);
        loop {
            let since = {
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
                room.at
            };
            if let Some(since) = since {
                let (engine, org) = (Arc::clone(&self.engine), realm.clone());
                if let Ok(w) = work(move || engine.written(&org, since)).await {
                    self.note(&realm, since, w.version, w.keys);
                }
            }
            let later = self.start(&realm);
            tokio::select! {
                () = next(&mut news) => {}
                () = due.notified() => {}
                () = async { match later { Some(at) => sleep_until(at).await, None => std::future::pending().await } } => {}
            }
        }
    }
    /// Marks what has to be worked out again. `written` is nothing if nobody knows any more.
    fn note(&self, realm: &str, since: u64, version: u64, written: Option<Vec<Vec<u8>>>) {
        let mut rooms = self.rooms();
        let Some(room) = rooms.get_mut(realm) else { return };
        let touched = match &written {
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
        room.at = Some(version);
        room.lately.add(since, version, written);
    }
    /// Begins to work out what is due, and says when to look for the next.
    fn start(self: &Arc<Self>, realm: &str) -> Option<Instant> {
        let mut rooms = self.rooms();
        let room = rooms.get_mut(realm)?;
        let now = Instant::now();
        let mut later: Option<Instant> = None;
        for (id, q) in room.questions.iter_mut().filter(|(_, q)| q.again == Again::Due) {
            let at = q.last + PAUSE;
            if at > now {
                later = Some(later.map_or(at, |l| l.min(at)));
                continue;
            }
            (q.again, q.last) = (Again::Going, now);
            tokio::spawn(Arc::clone(self).work_out(realm.to_owned(), *id));
        }
        later
    }
    async fn work_out(self: Arc<Self>, realm: String, id: u64) {
        let Ok(_place) = self.places.acquire().await else { return };
        let asked = self.rooms().get(&realm).and_then(|r| r.questions.get(&id)).map(|q| {
            let actor = q.page.actor.lock().unwrap_or_else(PoisonError::into_inner).clone();
            (actor, q.op.clone(), q.input.clone())
        });
        // The page is gone, or shows something else now.
        let Some((actor, op, input)) = asked else { return };
        let (engine, org, now) = (Arc::clone(&self.engine), realm.clone(), (self.clock)());
        let answer = work(move || {
            let a = engine.answer(&org, actor, &op, &input, now)?;
            let text = a.output.to_string();
            Ok((sha256_hex(text.as_bytes()), text.len(), a))
        });
        let answer = answer.await;
        let mut rooms = self.rooms();
        let Some(room) = rooms.get_mut(&realm) else { return };
        let Some(q) = room.questions.get_mut(&id) else { return };
        let say = |what: Value| Event::default().event("read").data(what.to_string());
        let (event, keep) = match answer {
            // It stays due, and there is no hurry.
            Err(Fault::Store(_)) => {
                (q.again, q.last) = (Again::Due, Instant::now());
                room.due.notify_one();
                return;
            }
            Ok((_, length, _)) if length > LONG => (Some(say(json!({ "number": q.number }))), false),
            Err(_) => (Some(say(json!({ "number": q.number }))), false),
            Ok((has, _, a)) => {
                let news = (has != q.has).then(|| {
                    say(json!({ "number": q.number, "seq": a.seq, "current": a.version, "output": a.output }))
                });
                q.has = has;
                // Much else is written while one answer is worked out. Only what it was made from counts.
                if room.at.is_some_and(|at| room.lately.touches(&a.from, a.version, at)) {
                    q.again = Again::Due;
                    room.due.notify_one();
                } else {
                    q.again = Again::No;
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
    }
}
