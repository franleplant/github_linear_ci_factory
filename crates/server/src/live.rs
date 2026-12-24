//! Passing on what happens in an organization to everyone who follows it, as it happens.
//!
//! One room for each organization reads the log once, whatever the number of followers, and decides
//! for each of them what they can see. While nothing happens, nobody reads anything.

use crate::Clock;
use crate::http::work;
use axum::response::sse::Event;
use kernel::engine::Listener;
use kernel::{Actor, Engine};
use serde_json::json;
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::mpsc::{Sender, error::TrySendError};
use tokio::sync::{Notify, watch};
use tokio::time::{Instant, sleep, sleep_until, timeout};

pub type Line = Sender<Result<Event, Infallible>>;

/// A notice that something happened can be lost, so now and then everyone looks without one.
const ANYWAY: Duration = Duration::from_secs(5);
/// What happens within this time is passed on together.
const TOGETHER: Duration = Duration::from_millis(50);
/// How many log records are read at once for one who missed them, and for all who follow. The latter
/// has to be enough when much happens, and costs little more, because what someone can see is looked
/// up once for each place.
pub const STRETCH: usize = 200;
const TOGETHER_MOST: usize = 1000;

/// Someone who follows, on one connection.
pub struct Follower {
    /// Who follows. It changes when they, for example, confirm that it is them.
    pub actor: Mutex<Actor>,
    /// Only events about this object.
    pub subject: Option<String>,
    pub to: Line,
    /// It only wants to know that something happened, so it is told of the newest there is each time.
    pub only_newest: bool,
    /// Set when something happened that may have signed them out.
    pub doubt: Notify,
    /// Set when it could not be told everything, so that it has to start again.
    pub end: Notify,
}

#[derive(Default)]
struct Room {
    /// Each with the last position it was told about.
    followers: Vec<(Arc<Follower>, u64)>,
    open: bool,
}

pub struct Live {
    engine: Arc<Engine>,
    clock: Clock,
    news: Arc<News>,
    rooms: Mutex<BTreeMap<String, Room>>,
}

/// Wakes whoever waits for something to happen in an organization.
#[derive(Default)]
pub struct News(Mutex<BTreeMap<String, watch::Sender<()>>>);
impl News {
    fn tell(&self, realm: Option<&str>) {
        let all = lock(&self.0);
        match realm {
            Some(realm) => all.get(realm).into_iter().for_each(|s| s.send_replace(())),
            None => all.values().for_each(|s| s.send_replace(())),
        }
    }
    fn from(&self, realm: &str) -> watch::Receiver<()> {
        let mut all = lock(&self.0);
        all.retain(|_, s| s.receiver_count() > 0);
        all.entry(realm.to_owned()).or_default().subscribe()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Returns when it is worth looking again. What came together counts once.
pub async fn next(news: &mut watch::Receiver<()>) {
    // An error means that the server is ending, which the time limit covers.
    if let Ok(Err(_)) = timeout(ANYWAY, news.changed()).await {
        sleep(ANYWAY).await;
    }
    sleep(TOGETHER).await;
    news.mark_unchanged();
}

impl Live {
    pub fn new(engine: Arc<Engine>, clock: Clock) -> Arc<Self> {
        let news = Arc::new(News::default());
        let n = Arc::clone(&news);
        engine.listen(Arc::new(move |realm| n.tell(realm)));
        Arc::new(Live { engine, clock, news, rooms: Mutex::default() })
    }
    pub fn news(&self, realm: &str) -> watch::Receiver<()> {
        self.news.from(realm)
    }

    /// From now on, tells `follower` of everything after position `after`, until its line closes.
    /// It has to be close to the end of the log, because the whole room reads from there.
    pub fn enter(self: &Arc<Self>, realm: &str, follower: Arc<Follower>, after: u64) {
        let mut rooms = lock(&self.rooms);
        let room = rooms.entry(realm.to_owned()).or_default();
        room.followers.push((follower, after));
        if !std::mem::replace(&mut room.open, true) {
            tokio::spawn(Arc::clone(self).keep(realm.to_owned()));
        }
        drop(rooms);
        // Something may have happened between their last look and now.
        self.news.tell(Some(realm));
    }

    /// Ends it, which also ends their connection.
    pub fn leave(&self, realm: &str, follower: &Arc<Follower>) {
        if let Some(room) = lock(&self.rooms).get_mut(realm) {
            room.followers.retain(|(f, _)| !Arc::ptr_eq(f, follower));
        }
    }

    async fn keep(self: Arc<Self>, realm: String) {
        let mut news = self.news(&realm);
        loop {
            let present: Vec<(Arc<Follower>, u64)> = {
                let mut rooms = lock(&self.rooms);
                let Some(room) = rooms.get_mut(&realm) else { return };
                room.followers.retain(|(f, _)| !f.to.is_closed());
                if room.followers.is_empty() {
                    rooms.remove(&realm);
                    return;
                }
                room.followers.clone()
            };
            let who: Vec<Listener> = present.iter().map(|(f, after)| f.listener(*after)).collect();
            let (engine, org, now) = (Arc::clone(&self.engine), realm.clone(), (self.clock)());
            let told = work(move || engine.tell(&org, &who, TOGETHER_MOST, now)).await;
            let Ok(told) = told else {
                drop(present);
                next(&mut news).await;
                continue;
            };
            let texts: Vec<Event> = told
                .happened
                .iter()
                .map(|h| Event::default().id(h.seq.to_string()).data(json!(h).to_string()))
                .collect();
            let mut full = Vec::new();
            for ((f, _), shown) in present.iter().zip(&told.shown) {
                for n in shown {
                    if f.subject.as_ref().is_some_and(|s| *s != told.happened[*n].event.subject) {
                        continue;
                    }
                    // Someone too slow to take it all is let go, and starts again from what they saw
                    // last. The others do not wait for them.
                    if let Err(TrySendError::Full(_)) = f.to.try_send(Ok(texts[*n].clone())) {
                        full.push(Arc::clone(f));
                        break;
                    }
                }
                if told.access_changed {
                    f.doubt.notify_one();
                }
            }
            if let Some(room) = lock(&self.rooms).get_mut(&realm) {
                room.followers.retain(|(f, _)| !full.iter().any(|x| Arc::ptr_eq(x, f)));
                for (f, after) in &mut room.followers {
                    if present.iter().any(|(p, _)| Arc::ptr_eq(p, f)) {
                        *after = told.at.max(*after);
                    }
                }
            }
            // Not kept while waiting, so that whoever leaves is gone at once.
            drop((present, full));
            if !told.more {
                next(&mut news).await;
            }
        }
    }
}

impl Follower {
    fn listener(&self, after: u64) -> Listener {
        Listener { actor: lock(&self.actor).clone(), after, only_newest: self.only_newest }
    }
    /// Returns when it should be checked that they are still signed in: soon after something about
    /// access changed, and otherwise every `often`. False if they left or have to.
    pub async fn check(&self, last: Instant, often: Duration) -> bool {
        tokio::select! {
            () = self.doubt.notified() => true,
            () = sleep_until(last + often) => true,
            () = self.to.closed() => false,
            () = self.end.notified() => false,
        }
    }
}
