//! Every order of events, up to a bound, on the shipped code (G11, MCP-16): two servers send one web
//! request to another service while servers die, replies are lost, results come back twice, holds
//! run out, the other service refuses, and a person sends it again or removes the address.
//!
//! What is real: the engine, the outbox, the leases, and all of `outgoing`. What is made up is the
//! network, the clock, and the loop in the server that takes, sends and brings back.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use files::store::Files;
use kernel::outbox::Effect;
use kernel::store::{MemStore, Realm};
use kernel::{Actor, Engine, Fault};
use outgoing::{Address, Attempt, Delivery, SEND, State, to_send};
use serde_json::{Value, json};
use sim::every::{World, every};
use sim::world;
use std::sync::Arc;

const REALM: &str = "r";
const HOLD: u64 = 60_000;

struct Site {
    store: Arc<MemStore>,
    engine: Engine,
    owner: Actor,
    address: String,
}
impl Site {
    fn at<T>(&self, then: &Sending, f: impl FnOnce(&Engine) -> T) -> (T, Arc<Realm>) {
        self.store.go_back(REALM, then.realm.clone());
        let answer = f(&self.engine);
        (answer, self.store.moment(REALM))
    }
}

/// How often what can go wrong does, in one history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Left {
    /// A server dies with what it has in hand.
    deaths: u8,
    /// A reply of the store or of the other service does not come back.
    lost: u8,
    /// A result is brought back although it was already.
    twice: u8,
    refusals: u8,
    /// Someone sends it again.
    again: u8,
    /// Someone removes the address.
    removals: u8,
}

#[derive(Clone, Debug, PartialEq)]
enum Hand {
    Empty,
    /// It has taken it, and has not sent it.
    Work(Effect),
    /// It was sent, or was not to be sent any more, and the outbox does not know yet.
    Done(Effect, Option<Attempt>),
}

#[derive(Clone)]
struct Sending {
    site: Arc<Site>,
    realm: Arc<Realm>,
    now: u64,
    left: Left,
    hands: [Hand; 2],
    /// How often it arrived at the other service.
    arrived: u8,
    /// How often it was sent. Each attempt says which of them it was in `milliseconds`.
    sent: u8,
    /// What a step showed to be wrong.
    broken: Option<&'static str>,
}

impl Sending {
    fn start(left: Left) -> Self {
        let store = Arc::new(MemStore::default());
        let engine = app::engine(store.clone(), Files::memory());
        let owner = Actor { in_person: true, ..Actor::member(&world::found(&engine, REALM).owner, "web") };
        let ask = |op: &str, input: Value| world::ask(&engine, REALM, &owner, op, input, None, 10).unwrap().output;
        let to = json!({ "name": "Ours", "url": "https://example.com", "kinds": ["ticket.created"] });
        let address = ask("outgoing.create", to)["id"].as_str().unwrap().to_owned();
        ask("tickets.create", json!({ "team": "core", "title": "T" }));
        while world::follow(&engine, REALM, 10).unwrap() {}
        let realm = store.moment(REALM);
        let site = Arc::new(Site { store, engine, owner, address });
        Sending { site, realm, now: 10, left, hands: [Hand::Empty, Hand::Empty], arrived: 0, sent: 0, broken: None }
    }
    fn see<T>(&self, f: impl Fn(&kernel::View) -> Result<T, Fault>) -> T {
        let look = |e: &Engine| e.look(REALM, Actor::nobody("system"), self.now, |v| v.as_system("a test", &f));
        self.site.at(self, look).0.unwrap().0
    }
    fn delivery(&self) -> Delivery {
        self.see(|v| Ok(v.list::<Delivery>(&(), None, 10)?.items)).remove(0)
    }
    fn effects(&self) -> Vec<Effect> {
        self.see(|v| Ok(v.list::<Effect>(&(), None, 1000)?.items)).into_iter().filter(|e| e.kind == SEND).collect()
    }
    fn with(&self, name: String, change: impl FnOnce(&mut Self)) -> (String, Self) {
        let mut then = self.clone();
        change(&mut then);
        (name, then)
    }
    fn hand(&self, n: usize, hand: Hand) -> Self {
        let mut then = self.clone();
        then.hands[n] = hand;
        then
    }
    fn take(&self, n: usize, out: &mut Vec<(String, Self)>) {
        let (taken, realm) =
            self.site.at(self, |e| e.take_effect(REALM, SEND, &format!("server {n}"), HOLD, self.now).unwrap());
        let Some(e) = taken else { return };
        let mut then = Sending { realm, ..self.hand(n, Hand::Work(e.clone())) };
        let held = |h: &Hand| matches!(h, Hand::Work(o) | Hand::Done(o, _) if o.id == e.id && o.until > self.now);
        if held(&self.hands[1 - n]) {
            then.broken = Some("Two servers hold the same work");
        }
        if self.left.lost > 0 {
            out.push(then.with(format!("server {n} takes it, and does not learn that it has"), |s| {
                s.hands[n] = Hand::Empty;
                s.left.lost -= 1;
            }));
        }
        out.push((format!("server {n} takes it"), then));
    }
    fn send(&self, n: usize, e: &Effect, out: &mut Vec<(String, Self)>) {
        if self.see(|v| to_send(v, &e.payload)).is_none() {
            return out.push((format!("server {n} finds nothing to send"), self.hand(n, Hand::Done(e.clone(), None))));
        }
        let sent = self.sent + 1;
        let replaced = e.payload["turn"].as_u64() != Some(self.delivery().turn);
        let broken = replaced.then_some("It sends what another has taken the place of").or(self.broken);
        let answer = |status: Option<u16>| {
            let problem = (status != Some(200)).then(|| "It did not work.".to_owned());
            Hand::Done(e.clone(), Some(Attempt { at: self.now, status, problem, milliseconds: sent.into() }))
        };
        let then = |status: Option<u16>, arrived: bool| Sending {
            sent,
            broken,
            arrived: self.arrived + u8::from(arrived),
            ..self.hand(n, answer(status))
        };
        out.push((format!("server {n} sends it, and it arrives"), then(Some(200), true)));
        if self.left.lost > 0 {
            for (arrived, what) in [(true, "the answer is lost"), (false, "it is lost on the way")] {
                out.push(then(None, arrived).with(format!("server {n} sends it, and {what}"), |s| s.left.lost -= 1));
            }
        }
        if self.left.refusals > 0 {
            out.push(
                then(Some(500), false)
                    .with(format!("server {n} sends it, and it is refused"), |s| s.left.refusals -= 1),
            );
        }
    }
    fn bring(&self, n: usize, e: &Effect, result: &Option<Attempt>, out: &mut Vec<(String, Self)>) {
        let (_, realm) = self.site.at(self, |engine| engine.finish_effect(REALM, e, json!(result), self.now).unwrap());
        let then = Sending { realm, ..self.hand(n, Hand::Empty) };
        if self.left.twice > 0 {
            out.push(then.with(format!("server {n} brings back what came of it, and will again"), |s| {
                s.hands[n] = self.hands[n].clone();
                s.left.twice -= 1;
            }));
        }
        out.push((format!("server {n} brings back what came of it"), then));
    }
    fn person(&self, op: &str, input: Value) -> Option<Self> {
        let ask = |e: &Engine| world::ask(e, REALM, &self.site.owner, op, input, None, self.now);
        match self.site.at(self, ask) {
            (Ok(_), realm) => Some(Sending { realm, ..self.clone() }),
            (Err(Fault::Refused(_)), _) => None,
            (Err(f), _) => panic!("{op}: {f:?}"),
        }
    }
}

impl World for Sending {
    /// What can make a difference to what happens next. Left out, because nothing compares them: the
    /// ids, the log, the names of the servers and which of the two is which. Times count from now,
    /// and a hold that ran out is the same however long ago that was.
    fn key(&self) -> String {
        let d = self.delivery();
        let ahead = |t: u64| t.saturating_sub(self.now);
        // How many turns ago it was put on its way.
        let turn = |e: &Effect| d.turn - e.payload["turn"].as_u64().unwrap();
        // In the order in which they would be taken.
        let mut effects = self.effects();
        effects.sort_by_key(|e| (e.due.max(e.until), e.id.clone()));
        // Which results are the same one matters, and not which number it has.
        let mut met = Vec::new();
        let mut which = |a: &Attempt| {
            let n = met.iter().position(|m| *m == a.milliseconds).unwrap_or(met.len());
            if n == met.len() {
                met.push(a.milliseconds);
            }
            (n, a.status)
        };
        let attempts: Vec<_> = d.attempts.iter().map(&mut which).collect();
        let mut held: Vec<_> = self
            .hands
            .iter()
            .map(|h| match h {
                Hand::Empty => (None, 0, 0, None),
                Hand::Work(e) | Hand::Done(e, _) => {
                    let place = effects.iter().position(|o| o.id == e.id);
                    let result = if let Hand::Done(_, a) = h { Some(a.as_ref()) } else { None };
                    (Some(place), turn(e), ahead(e.until), result)
                }
            })
            .collect();
        held.sort_by_key(|h| (h.0, h.1, h.2, h.3.map(|a| a.map(|a| (a.status, a.milliseconds)))));
        let hands: Vec<_> = held.into_iter().map(|h| (h.0, h.1, h.2, h.3.map(|a| a.map(&mut which)))).collect();
        let effects: Vec<_> = effects.iter().map(|e| (turn(e), ahead(e.due), ahead(e.until))).collect();
        let address = self.see(|v| v.get::<Address>(&self.site.address)).map(|a| a.active);
        let delivery = (d.state, d.next.map(ahead), d.failures, attempts);
        format!("{:?}", (self.left, self.arrived > 0, self.broken, delivery, effects, hands, address))
    }
    fn next(&self) -> Vec<(String, Self)> {
        let mut out = Vec::new();
        for n in 0..2 {
            match &self.hands[n] {
                Hand::Empty => self.take(n, &mut out),
                Hand::Work(e) => self.send(n, e, &mut out),
                Hand::Done(e, a) => self.bring(n, e, a, &mut out),
            }
            if self.left.deaths > 0 && self.hands[n] != Hand::Empty {
                out.push(self.with(format!("server {n} dies"), |s| {
                    s.hands[n] = Hand::Empty;
                    s.left.deaths -= 1;
                }));
            }
        }
        // To the next moment at which something becomes possible, whatever the servers are doing.
        let times = self.effects().into_iter().map(|e| e.due.max(e.until)).filter(|t| *t > self.now);
        if let Some(t) = times.min() {
            out.push(self.with(format!("{} seconds pass", (t - self.now) / 1000), |s| s.now = t));
        }
        if self.left.again > 0
            && let Some(then) = self.person("outgoing.repeat", json!({ "delivery": self.delivery().id }))
        {
            out.push(then.with("someone sends it again".into(), |s| s.left.again -= 1));
        }
        if self.left.removals > 0
            && let Some(then) = self.person("outgoing.remove", json!({ "address": self.site.address }))
        {
            out.push(then.with("someone removes the address".into(), |s| s.left.removals -= 1));
        }
        out
    }
    fn wrong(&self) -> Option<String> {
        if let Some(b) = self.broken {
            return Some(b.into());
        }
        let d = self.delivery();
        let on_its_way = self.effects().iter().filter(|e| e.payload["turn"].as_u64() == Some(d.turn)).count();
        let counted: Vec<u64> = d.attempts.iter().map(|a| a.milliseconds).collect();
        let mut once = counted.clone();
        once.sort_unstable();
        once.dedup();
        match d.state {
            State::Waiting if on_its_way == 0 => Some("It says that it is on its way, and nobody will send it".into()),
            State::Waiting if on_its_way > 1 => Some("It is on its way twice at once".into()),
            State::Delivered if self.arrived == 0 => Some("It says that it arrived, and it did not".into()),
            _ if once.len() < counted.len() => Some(format!("One result counts twice: {counted:?}")),
            _ => None,
        }
    }
    fn at_rest(&self) -> bool {
        self.delivery().state != State::Waiting && self.effects().is_empty() && self.hands == [Hand::Empty, Hand::Empty]
    }
}

/// With each kind of trouble once, in every order and place.
#[test]
fn a_web_request_is_sent_and_counted_in_every_order_of_events() {
    let once = Left { deaths: 1, lost: 1, twice: 1, refusals: 1, again: 1, removals: 1 };
    let seen = every(Sending::start(once), 200_000).unwrap_or_else(|wrong| panic!("{wrong}"));
    println!("{seen:?}");
    assert!(seen.states > 50_000 && seen.at_rest > 100, "it reached too little to say anything: {seen:?}");
}
