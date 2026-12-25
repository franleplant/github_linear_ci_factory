//! Repeats the histories that TLC made from the TLA+ models with the product in the place of the model
//! (`spec/traces`), and compares the two after every step. Those of `Messages` are in `chat.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use conformance::tickets::{Kept, Known, Tickets};
use conformance::{Judged, Verdict};
use files::store::Files;
use kernel::store::MemStore;
use kernel::tx::Happened;
use kernel::*;
use serde_json::{Value, json};
use sim::world;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use tickets::model::{Pull, PullState, Ticket};
use tla::{Allowed, Model, State};

const MINUTE: u64 = 60_000;
const REALM: &str = "traces";

type Constants = BTreeMap<Arc<str>, tla::Value>;

/// A list from the file, which does not say whether it is a set.
fn set(v: &Value) -> tla::Value {
    tla::Value::set(v.as_array().unwrap().iter().map(value))
}
fn value(v: &Value) -> tla::Value {
    match v {
        Value::Bool(b) => (*b).into(),
        Value::Number(n) => n.as_i64().unwrap().into(),
        Value::String(s) => s.as_str().into(),
        Value::Array(all) => tla::Value::seq(all.iter().map(value)),
        Value::Object(all) => tla::Value::fun(all.iter().map(|(k, v)| (k.as_str().into(), value(v)))),
        Value::Null => panic!("nothing"),
    }
}

struct Org {
    engine: Engine,
    boss: Actor,
    /// The sessions and tickets of the model, by their names there.
    who: BTreeMap<String, Actor>,
    tickets: BTreeMap<String, String>,
    now: Cell<u64>,
    pulls: Cell<usize>,
}
impl Org {
    fn new(managers: &Value, tickets: &[String]) -> Org {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let boss = Actor::member(&world::found(&engine, REALM).owner, "web");
        let (now, pulls) = (Cell::new(1000), Cell::new(0));
        let mut o = Org { engine, boss, who: BTreeMap::new(), tickets: BTreeMap::new(), now, pulls };
        for s in ["s1", "s2", "s3"] {
            let m = o.ask(&o.boss, "access.add_member", json!({ "name": s, "kind": "agent" })).unwrap();
            let id = m["id"].as_str().unwrap().to_owned();
            let level = if managers.as_str().unwrap().contains(s) { "manage" } else { "write" };
            o.ask(&o.boss, "access.give", json!({ "place": "team:core", "to": { "member": id }, "level": level }))
                .unwrap();
            o.who.insert(s.into(), Actor::member(&id, "mcp"));
        }
        for t in tickets {
            let made = o.ask(&o.boss, "tickets.create", json!({ "team": "core", "title": t, "unrelated": true }));
            o.tickets.insert(t.clone(), made.unwrap()["id"].as_str().unwrap().into());
        }
        o
    }
    fn request(&self, who: &Actor, op: &str, input: Value, preview: bool) -> Result<Value, String> {
        let r = Request { actor: who.clone(), op: op.into(), input, key: None, expect: None, preview };
        match self.engine.run(REALM, r, self.now.get()) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r.message),
            Err(e) => panic!("{op}: {e:?}"),
        }
    }
    fn ask(&self, who: &Actor, op: &str, input: Value) -> Result<Value, String> {
        self.request(who, op, input, false)
    }
    fn wait(&self, ms: u64) {
        self.now.set(self.now.get() + ms);
    }
    /// The ticket itself, with what no operation says. Nothing if it was removed.
    fn ticket(&self, t: &str) -> Option<Ticket> {
        let id = &self.tickets[t];
        let look = |v: &View| v.as_system("a test", |v| Ok(v.get::<Ticket>(id)?.map(|t| t.at(v.now()))));
        self.engine.look(REALM, Actor::nobody("test"), self.now.get(), look).unwrap().0
    }
    /// Everything that happened, as the product wrote it down.
    fn log(&self) -> Vec<Happened> {
        let all = |v: &View| v.as_system("a test", |v| Ok(v.events(0, usize::MAX)?.0));
        self.engine.look(REALM, Actor::nobody("test"), self.now.get(), all).unwrap().0
    }
    /// The model's name for a member.
    fn name(&self, member: &str) -> &str {
        self.who.iter().find(|(_, a)| a.member == member).map_or("nobody", |(n, _)| n)
    }
    /// Work on the ticket is in a new pull request that is now in this state, and later in the others.
    fn pull(&self, t: &str, states: &[PullState], by: Option<&Actor>) {
        self.pulls.set(self.pulls.get() + 1);
        for state in states {
            let pull = Pull {
                id: format!("p{}", self.pulls.get()),
                scope: Scope::team("core"),
                title: "A change".into(),
                branch: "a".into(),
                state: *state,
                needs_work: false,
                counts: true,
                closes: vec![self.tickets[t].clone()],
                after: vec![],
                waiting_since: None,
                given_back_at: None,
                merged: None,
            };
            let by = by.cloned();
            let tell = move |tx: &mut Tx| tickets::outside::pull_changed(tx, pull, by.as_ref()).map(|()| Value::Null);
            self.engine.system(REALM, "pulls.report", self.now.get(), tell).unwrap();
        }
    }

    /// What someone asks for to take a step of the model.
    fn request_for(&self, action: &[Value]) -> Option<(Actor, &'static str, Value)> {
        let a = |i: usize| action[i].as_str().unwrap();
        let t = |i: usize| self.tickets[a(i)].clone();
        let kind = |k: &str| if k == "blocks" { "blocked_by" } else { "child_of" };
        // Someone who holds a ticket says so with the number they believe in. Nobody else has one.
        let with = |i: usize, n: Option<&Value>, mut input: Value| {
            let hold = self.ticket(a(i)).and_then(|t| t.hold);
            let mine = hold.as_ref().is_some_and(|h| self.name(&h.holder) == a(1));
            let manages = n.is_none() || n.is_some_and(|n| *n == 0);
            match hold {
                Some(h) if mine && manages => input["epoch"] = json!(h.epoch),
                Some(_) if n.is_some_and(|n| *n != 0) => input["epoch"] = n.unwrap().clone(),
                _ => {}
            }
            input
        };
        let who = |i: usize| self.who[a(i)].clone();
        Some(match a(0) {
            "claim" => (who(1), "tickets.claim", json!({ "ticket": t(2), "minutes": 10 })),
            "finish" => (who(1), "tickets.finish", json!({ "ticket": t(2), "epoch": action[3] })),
            "reopen" => (self.boss.clone(), "tickets.reopen", json!({ "ticket": t(1) })),
            "link" | "unlink" => {
                let op = if a(0) == "link" { "tickets.link" } else { "tickets.unlink" };
                (self.boss.clone(), op, json!({ "ticket": t(2), "kind": kind(a(1)), "other": t(3) }))
            }
            "cancel" => {
                let input = json!({ "ticket": t(2), "reason": "Not needed" });
                (who(1), "tickets.cancel", with(2, Some(&action[3]), input))
            }
            "duplicate" => {
                let input = json!({ "ticket": t(2), "kind": "duplicate_of", "other": t(3) });
                (who(1), "tickets.link", with(2, Some(&action[4]), input))
            }
            "manager_finishes" => {
                let claims = self.ticket(a(2)).map(|t| t.claims);
                (who(1), "tickets.finish", json!({ "ticket": t(2), "epoch": claims }))
            }
            "take_over" => {
                let input = json!({ "ticket": t(2), "reason": "They are away", "to": who(3).member });
                (who(1), "tickets.take_over", input)
            }
            "set_closed" | "set_open" | "set_held" => {
                let status = match a(0) {
                    "set_closed" => "done",
                    "set_open" => "not_started",
                    _ => "in_progress",
                };
                let input = json!({ "ticket": t(2), "status": status, "reason": "It is so" });
                (who(1), "tickets.set_status", with(2, None, input))
            }
            _ => return None,
        })
    }
    fn take(&self, action: &[Value]) -> Result<(), String> {
        let a = |i: usize| action[i].as_str().unwrap();
        match a(0) {
            "start" => {}
            // Everyone else shows that they are still there, and then this one's time is over.
            "expire" => {
                while self.ticket(a(1)).is_some_and(|t| t.hold.is_some()) {
                    for t in self.tickets.keys().filter(|t| **t != a(1)) {
                        if let Some(h) = self.ticket(t).and_then(|t| t.hold) {
                            let input = json!({ "ticket": self.tickets[t], "epoch": h.epoch, "minutes": 10 });
                            self.ask(&Actor::member(&h.holder, "mcp"), "tickets.renew", input)?;
                        }
                    }
                    self.wait(6 * MINUTE);
                }
            }
            "merged" => self.pull(a(1), &[PullState::Merged], None),
            "open_review" => self.pull(a(2), &[PullState::Open, PullState::Closed], Some(&self.who[a(1)])),
            "remove" => {
                let id = self.tickets[a(1)].clone();
                let end = move |tx: &mut Tx| {
                    if let Some(mut t) = tx.get::<Ticket>(&id)? {
                        t.temporary_until = Some(tx.now());
                        tx.put(&t)?;
                    }
                    tx.at("tickets.temporary", &Scope::team("core"), json!({ "ticket": id }), tx.now())?;
                    Ok(Value::Null)
                };
                self.engine.system(REALM, "test", self.now.get(), end).unwrap();
                while self.engine.ring(REALM, "tickets.temporary", self.now.get()).unwrap() {}
            }
            name => {
                if name == "set_held" {
                    let who = json!({ "ticket": self.tickets[a(2)], "assignee": self.who[a(3)].member });
                    self.ask(&self.boss, "tickets.update", who)?;
                }
                let (who, op, input) = self.request_for(action).unwrap_or_else(|| panic!("{name} is not known"));
                self.ask(&who, op, input)?;
            }
        }
        Ok(())
    }

    /// Asks for everything that someone could ask for in this state. The product accepts exactly what the
    /// model allows. Gives how often it did, and did not.
    fn everything(&self, model: &Allowed, now: &State, gone: &BTreeSet<String>) -> [usize; 2] {
        let mut asked = [0, 0];
        let there: Vec<&String> = self.tickets.keys().filter(|t| !gone.contains(*t)).collect();
        let mut all: Vec<(&str, Vec<Value>)> = Vec::new();
        for t in &there {
            for s in self.who.keys() {
                all.push(("Claim", vec![json!("claim"), json!(s), json!(t)]));
                let number = self.ticket(t).unwrap().claims;
                for n in 1..=number {
                    all.push(("Finish", vec![json!("finish"), json!(s), json!(t), json!(n)]));
                    all.push(("Cancel", vec![json!("cancel"), json!(s), json!(t), json!(n)]));
                }
            }
            for (k, u) in there.iter().flat_map(|u| ["blocks", "parent"].map(|k| (k, u))) {
                all.push(("AddLink", vec![json!("link"), json!(k), json!(t), json!(u)]));
            }
        }
        for (name, action) in all {
            let args: Vec<tla::Value> = action[1..].iter().map(value).collect();
            let mut may = !model.next(now, name, &args).unwrap().is_empty();
            // A manager may do more than a session that believes it holds the ticket.
            may |= name == "Finish" && !model.next(now, "ManagerFinishes", &args[..2]).unwrap().is_empty();
            let (who, op, input) = self.request_for(&action).unwrap();
            let does = self.request(&who, op, input, true);
            // The product says yes to a link that is there already, and changes nothing.
            let pair = tla::Value::seq(args[args.len().saturating_sub(2)..].iter().cloned());
            let there = ["blocks", "parent"].iter().any(|v| now[*v].members().contains(&&pair));
            if name == "AddLink" && there {
                continue;
            }
            assert_eq!(does.is_ok(), may, "{action:?}: {does:?}");
            asked[usize::from(!may)] += 1;
        }
        asked
    }
}

/// The state in the file as the reader of the model has it.
fn state(s: &Value) -> State {
    let sets = ["blocks", "parent", "same"];
    let mut all: State = BTreeMap::new();
    for (name, v) in s.as_object().unwrap().iter().filter(|(n, _)| *n != "ready") {
        let v = match name.as_str() {
            n if sets.contains(&n) => set(v),
            "belief" => tla::Value::fun(v.as_object().unwrap().iter().map(|(k, v)| (k.as_str().into(), set(v)))),
            _ => value(v),
        };
        all.insert(name.as_str().into(), v);
    }
    all
}
fn constants(c: &Value) -> Constants {
    let mut all = Constants::from([("Bug".into(), "none".into())]);
    for (name, v) in c.as_object().unwrap() {
        let text = v.as_str().unwrap();
        let v = match text.strip_prefix('{') {
            Some(names) => {
                let names = names.trim_end_matches('}').split(", ").filter(|n| !n.is_empty());
                tla::Value::set(names.map(tla::Value::from))
            }
            // The limits are there for TLC.
            None => 1000.into(),
        };
        all.insert(name.as_str().into(), v);
    }
    all
}

/// Nothing is known from before.
struct Nothing;
impl Kept for Nothing {
    fn get(&self, _: &str) -> Result<Option<Known>, Fault> {
        Ok(None)
    }
    fn pointing(&self, _: &str) -> Result<Vec<Known>, Fault> {
        Ok(vec![])
    }
}
fn judge(log: &[Happened]) -> Vec<Judged> {
    let mut reader = Tickets::new(&Nothing);
    log.chunk_by(|a, b| a.seq == b.seq).flat_map(|did| reader.read(did).unwrap()).collect()
}
fn refused(log: &[Happened]) -> Vec<Judged> {
    judge(log).into_iter().filter(|j| j.verdict == Verdict::NotAllowed).collect()
}

/// The log of a server that breaks a rule is found out, at that place. A log that starts in the middle, or
/// that an older release wrote, says less, and nothing is held against it.
fn check_the_check(log: &[Happened], caught: &mut BTreeMap<&'static str, usize>) {
    let mut lie = |name: &'static str, n: usize, with: &dyn Fn(&mut Happened), more: bool| {
        let mut all = log.to_vec();
        let mut h = all[n].clone();
        with(&mut h);
        if more {
            // As the command right after it.
            let end = n + all[n..].iter().take_while(|o| o.seq == h.seq).count();
            all.iter_mut().skip(end).for_each(|o| o.seq += 1);
            h.seq += 1;
            all.insert(end, h.clone());
        } else {
            all[n] = h.clone();
        }
        let found = refused(&all);
        let there = found.first().is_some_and(|j| j.seq == h.seq && j.subject == h.event.subject);
        assert!(there, "{name}: {h:?} is not found out: {found:?}");
        *caught.entry(name).or_default() += 1;
    };
    for (n, h) in log.iter().enumerate() {
        let d = &h.event.data;
        let alone = |kind: &str| h.event.kind == kind && (n == 0 || log[n - 1].seq != h.seq || kind == "ticket.moved");
        let by_claim = log.iter().any(|o| o.seq == h.seq && o.event.data["cause"] == "claimed");
        if h.event.kind == "ticket.moved" && d["cause"] == "finished" && d["manages"] == false {
            lie(
                "an old hold still finishes",
                n,
                &|h| h.event.data["epoch"] = json!(d["epoch"].as_u64().unwrap() - 1),
                false,
            );
            lie("someone else finishes", n, &|h| h.actor.member = "someone".into(), false);
        }
        if h.event.kind == "ticket.claimed" && by_claim {
            let epoch = d["epoch"].as_u64().unwrap();
            lie("a number is used twice", n, &|h| h.event.data["epoch"] = json!(epoch - 1), false);
            let second = |h: &mut Happened| {
                (h.event.data["epoch"], h.event.data["holder"]) = (json!(epoch + 1), json!("someone"));
            };
            lie("two hold it at once", n, &second, true);
        }
        // Both were never touched before, so one waits for the other.
        let touched = |id: &Value| {
            log[..n].iter().any(|o| {
                let about = o.event.data["ticket"] == *id || o.event.data["other"] == *id;
                about && o.event.kind.starts_with("ticket.") && o.event.kind != "ticket.created"
            })
        };
        if alone("ticket.linked") && d["kind"] == "blocked_by" && !touched(&d["ticket"]) && !touched(&d["other"]) {
            let back = |h: &mut Happened| {
                h.event.subject = format!("ticket:{}", d["other"].as_str().unwrap());
                h.event.data = json!({ "ticket": d["other"], "kind": "blocked_by", "other": d["ticket"] });
            };
            lie("two wait for each other", n, &back, true);
            let claim = |h: &mut Happened| {
                h.event.kind = "ticket.claimed".into();
                h.event.data = json!({ "ticket": d["ticket"], "holder": "someone", "epoch": 1 });
            };
            lie("work starts too early", n, &claim, true);
        }
    }
    for from in (0..log.len()).step_by(5).filter(|n| *n == 0 || log[n - 1].seq != log[*n].seq) {
        assert_eq!(refused(&log[from..]), [], "from {from}");
    }
    // Before 2026-12-24, moves said less, and a hold given by hand was not in the log at all.
    let mut old = log.to_vec();
    old.retain(|h| {
        h.event.kind != "ticket.claimed"
            || !log
                .iter()
                .any(|o| o.seq == h.seq && o.event.kind == "ticket.moved" && o.event.data["cause"] == "by_hand")
    });
    for h in old.iter_mut().filter(|h| h.event.kind == "ticket.moved") {
        let d = h.event.data.as_object_mut().unwrap();
        d.remove("epoch");
        d.remove("manages");
    }
    assert_eq!(refused(&old), [], "an old log");
}

/// G3, G4, G5.
#[test]
fn the_product_goes_through_every_history_of_the_ticket_model() {
    let model = Model::read(&[include_str!("../../../spec/tla/Tickets.tla")]).unwrap();
    let mut steps = BTreeMap::<String, usize>::new();
    let (mut asked, mut caught) = ([0, 0], BTreeMap::new());
    for file in ["Tickets", "TicketsOtherWays"] {
        let text = std::fs::read_to_string(format!("../../spec/traces/{file}.jsonl")).unwrap();
        for (number, line) in text.lines().enumerate() {
            let line: Value = serde_json::from_str(line).unwrap();
            let all = line["steps"].as_array().unwrap();
            let names: Vec<String> = all[0]["state"]["status"].as_object().unwrap().keys().cloned().collect();
            let o = Org::new(&line["constants"]["Managers"], &names);
            let allowed = Allowed { model: &model, constants: constants(&line["constants"]), most: 10_000_000 };
            let mut gone = BTreeSet::new();
            for (n, step) in all.iter().enumerate() {
                let (action, is) = (step["action"].as_array().unwrap(), &step["state"]);
                let at = format!("{file}, history {}, step {n}, {}", number + 1, step["action"]);
                // The model keeps a removed ticket as a closed one. Here it is gone for good.
                if action.iter().any(|a| a.as_str().is_some_and(|a| gone.contains(a))) {
                    break;
                }
                o.wait(1);
                o.take(action).unwrap_or_else(|why| panic!("{at}: the product refuses: {why}"));
                *steps.entry(action[0].as_str().unwrap().into()).or_default() += 1;
                if action[0] == "remove" {
                    gone.insert(action[1].as_str().unwrap().to_owned());
                }
                for t in names.iter().filter(|t| !gone.contains(*t)) {
                    let got = o.ticket(t).unwrap();
                    let holder = got.hold.as_ref().map_or("nobody", |h| o.name(&h.holder));
                    let ready = is["ready"].as_array().unwrap().contains(&json!(t));
                    let status = if got.category.is_closed() { "done" } else { "open" };
                    assert_eq!(
                        (json!(status), json!(holder), json!(got.claims), got.is_ready(o.now.get())),
                        (is["status"][t].clone(), is["holder"][t].clone(), is["number"][t].clone(), ready),
                        "{at}: {t}"
                    );
                }
                if n % 5 == number % 5 {
                    let [yes, no] = o.everything(&allowed, &state(is), &gone);
                    asked = [asked[0] + yes, asked[1] + no];
                }
            }
            // The other way round: what the product wrote down about it is a history of the model.
            world::conforms(&o.engine, REALM, o.now.get());
            check_the_check(&o.log(), &mut caught);
        }
    }
    println!("{steps:?}, asked for besides: {asked:?} accepted and refused");
    assert!(steps.len() == 17 && steps.values().all(|n| *n >= 5), "{steps:?}");
    println!("caught: {caught:?}");
    assert!(caught.len() == 6 && caught.values().all(|n| *n >= 10), "{caught:?}");
    assert!(asked.iter().all(|n| *n > 1000), "{asked:?}");
}

/// G3. As it is on a server: found by the worker, kept, told once, and shown to administrators alone.
#[test]
fn a_broken_rule_is_shown_to_administrators() {
    let o = Org::new(&json!("{}"), &["t1".into()]);
    let (t, member) = (o.tickets["t1"].clone(), &o.who["s2"].member);
    o.ask(&o.who["s1"], "tickets.claim", json!({ "ticket": t, "minutes": 10 })).unwrap();
    let (id, holder) = (t.clone(), member.clone());
    let second = move |tx: &mut Tx| {
        let e = tickets::model::said::Claimed { ticket: id.clone(), holder: holder.clone(), epoch: 2 };
        tx.emit(&Scope::team("core"), &format!("ticket:{id}"), &e)?;
        Ok(Value::Null)
    };
    o.engine.system(REALM, "test", o.now.get(), second).unwrap();
    o.wait(MINUTE);
    for _ in 0..3 {
        (o.engine.registry().workers[conformance::NAME])(&o.engine, REALM, o.now.get()).unwrap();
        o.wait(MINUTE);
    }
    let said = o.ask(&o.boss, "conformance.get", json!({})).unwrap();
    let of = &said["models"][0];
    // Programs written before there were several models find that of tickets beside them.
    assert_eq!(
        (&said["model"], &said["allowed"], &said["not_allowed"]),
        (&of["model"], &of["allowed"], &of["not_allowed"])
    );
    assert_eq!(
        (&of["model"], &of["allowed"], &of["not_allowed"], &of["unknown"]),
        (&json!("Tickets"), &json!(1), &json!(1), &json!(0))
    );
    let found = &said["items"][0];
    assert_eq!((&found["subject"], &found["step"]), (&json!(format!("ticket:{t}")), &json!("Claim")));
    let audit = o.ask(&o.boss, "access.audit", json!({ "event": "conformance.not_allowed" })).unwrap();
    assert_eq!(audit["entries"].as_array().unwrap().len(), 1, "{audit}");
    o.ask(&o.who["s1"], "conformance.get", json!({})).unwrap_err();
}
