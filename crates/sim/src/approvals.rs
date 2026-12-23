//! Random agents want things that need an approval, while people answer, change what it is about, and
//! change the rule, and time passes. A model written apart from the product says what may happen
//! (FAC-9).

use crate::faults::FaultyStore;
use crate::lab::Lab;
use crate::rng::Rng;
use kernel::{Actor, Fault};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

const DAY: u64 = 24 * 3_600_000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Waiting,
    Approved,
    Refused,
    Over,
}
/// What was asked last for one agent, ticket and title.
struct Asked {
    state: State,
    /// How often the ticket had changed, and which rules asked for the approval.
    changes: u64,
    rules: [bool; 2],
    /// When it was asked, or answered.
    at: u64,
}
#[derive(Debug, Default)]
pub struct Tally {
    pub asked: usize,
    pub done: usize,
    pub refused: usize,
    /// Approvals that did not count any more.
    pub late: usize,
    pub answered: usize,
}

pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let faults = rng.one_in(2);
    let mut l = Lab::new(Arc::new(FaultyStore::new(seed ^ 0xa9, if faults { 4 } else { 0 })));
    let boss = l.boss.clone();
    let bots = [l.member("One", "agent", "write"), l.member("Two", "agent", "write")];
    let writer = Actor { in_person: true, ..l.ada.clone() };
    for who in bots.iter().chain([&writer]) {
        let to = json!({ "place": "team:core", "to": { "member": who.member }, "level": "write" });
        l.ask(&boss, "access.give", to).unwrap();
    }
    let tickets: Vec<String> = (0..2)
        .map(|n| {
            let i = json!({ "team": "core", "title": format!("T{n}"), "unrelated": true });
            l.ask(&boss, "tickets.create", i).unwrap()["id"].as_str().unwrap().to_owned()
        })
        .collect();
    let mut titles = [String::from("T0"), String::from("T1")];
    let mut changes = [0u64; 2];
    let mut rules = [false; 2];
    let mut asked: BTreeMap<(usize, usize, usize), Asked> = BTreeMap::new();
    let mut tally = Tally::default();
    for step in 0..steps {
        let why = format!("seed {seed}, step {step}");
        match rng.below(10) {
            // An agent wants to change a title.
            0..=4 => {
                let (b, t, n) = (rng.below(2), rng.below(2), rng.below(2));
                let title = format!("Title {n}");
                if titles[t] == title {
                    continue;
                }
                let got = l.ask(&bots[b], "tickets.update", json!({ "ticket": tickets[t], "title": title }));
                let now = l.now;
                let known = asked.get(&(b, t, n)).filter(|a| a.changes == changes[t] && a.rules == rules);
                let in_time = |a: &Asked| now < a.at + if a.state == State::Waiting { 7 * DAY } else { DAY };
                let expect = match known {
                    _ if rules == [false; 2] => "done",
                    Some(a) if a.state == State::Refused => "refused",
                    Some(a) if a.state == State::Waiting && in_time(a) => "waits",
                    Some(a) if a.state == State::Approved && in_time(a) => "done",
                    _ => "asks",
                };
                let is = match &got {
                    Ok(_) => "done",
                    Err(Fault::Refused(r)) if r.message.contains("refused exactly this") => "refused",
                    Err(Fault::Refused(r)) if r.message.contains("not answered yet") => "waits",
                    Err(Fault::Refused(r)) if r.message.contains("needs a person's approval") => "asks",
                    other => panic!("{why}: {other:?}"),
                };
                // The store kept the question and then said that it could not, so it was asked again.
                let is = if faults && (is, expect) == ("waits", "asks") { "asks" } else { is };
                assert_eq!(is, expect, "{why}: {got:?}");
                match expect {
                    "done" => {
                        if let Some(a) = asked.get_mut(&(b, t, n)).filter(|_| rules != [false; 2]) {
                            a.state = State::Over;
                            tally.done += 1;
                        }
                        titles[t] = title;
                        changes[t] += 1;
                    }
                    "asks" => {
                        let new = Asked { state: State::Waiting, changes: changes[t], rules, at: now };
                        if asked.insert((b, t, n), new).is_some_and(|a| a.state == State::Approved) {
                            tally.late += 1;
                        }
                        tally.asked += 1;
                    }
                    "refused" => tally.refused += 1,
                    _ => {}
                }
            }
            // Someone answers one of the open requests, or tries to.
            5 | 6 => {
                l.ring();
                let open = l.ask(&boss, "approvals.list", json!({ "waiting": true })).unwrap()["items"].clone();
                let open: Vec<Value> = open.as_array().unwrap().clone();
                let now = l.now;
                let waits = |a: &&Asked| a.state == State::Waiting && now < a.at + 7 * DAY;
                assert_eq!(open.len(), asked.values().filter(waits).count(), "{why}: {open:?}");
                if open.is_empty() {
                    continue;
                }
                let a = &open[rng.below(open.len())];
                let place = |all: &[&str], x: &Value| all.iter().position(|y| *y == x.as_str().unwrap()).unwrap();
                let which = (
                    place(&[&bots[0].member, &bots[1].member], &a["by"]["member"]),
                    place(&[&tickets[0], &tickets[1]], &a["input"]["ticket"]),
                    place(&["Title 0", "Title 1"], &a["input"]["title"]),
                );
                let who = [&boss, &boss, &boss, &writer, &bots[0]][rng.below(5)];
                let option = rng.below(2);
                let i = json!({ "decision": a["decision"], "option": option });
                let ok = l.ask(who, "decisions.answer", i).is_ok();
                assert_eq!(ok, who.member == boss.member, "{why}");
                if ok {
                    let mine = asked.get_mut(&which).unwrap();
                    mine.state = if option == 0 { State::Approved } else { State::Refused };
                    mine.at = l.now;
                    tally.answered += 1;
                }
            }
            // A person changes a ticket, which needs no approval.
            7 => {
                let t = rng.below(2);
                titles[t] = format!("By hand {step}");
                l.ask(&boss, "tickets.update", json!({ "ticket": tickets[t], "title": titles[t] })).unwrap();
                changes[t] += 1;
            }
            8 => {
                let n = rng.below(2);
                let on = !rules[n] || rng.one_in(2);
                if !on && !rules[n] || on && rules[n] {
                    continue;
                }
                let operations = if on { json!([(["tickets.update", "tickets.*"][n])]) } else { json!([]) };
                let i = json!({ "place": (["team:core", "org"][n]), "operations": operations, "reason": "To be sure" });
                l.ask(&boss, "approvals.set_policy", i).unwrap();
                rules[n] = on;
            }
            _ => {
                l.now += [3_600_000, DAY + 1, 7 * DAY + 1][rng.below(3)];
                l.ring();
            }
        }
        // Nothing but the steps above changed a title.
        for t in 0..2 {
            let now = l.ask(&boss, "tickets.get", json!({ "ticket": tickets[t] })).unwrap()["ticket"]["title"].clone();
            assert_eq!(now, json!(titles[t]), "{why}");
        }
    }
    tally
}
