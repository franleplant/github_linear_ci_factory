//! One claim on one pull request, while people push, run checks, send in reports, link, accept,
//! review and change the policy, on a store that fails. A model written separately from the
//! product keeps only what happened, works out each fact about the evidence from that, and gives
//! the facts to a judge: the one here, or the proved one in `spec/lean` (G6, G7).

use crate::faults::FaultyStore;
use crate::lab::{Lab, Ran};
use crate::rng::Rng;
use evidence::format::{Exit, Format};
use kernel::{Actor, Fault};
use objects::Oid;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    Pass,
    Fail,
    Nothing,
}
/// Everything the rule needs to know about one piece of evidence.
#[derive(Clone, Debug)]
pub struct Fact {
    /// 0 to 5, as in EV-4.
    pub level: u8,
    pub said: Said,
    pub current: bool,
    /// It ran on exactly these contents, and not only on the same inputs.
    pub exact: bool,
    pub ours: bool,
    pub trusted: bool,
    pub model: bool,
    pub tied: bool,
    pub by_producer: bool,
    pub matched: bool,
    pub against: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub failing: bool,
    pub level: u8,
    pub matched: bool,
    pub supported: bool,
}
/// EV-4 and EV-5, read straight from the text.
pub fn judge(facts: &[Fact]) -> Verdict {
    let failing = facts.iter().any(|f| f.current && f.said == Said::Fail && (f.ours || f.against));
    let good: Vec<&Fact> = facts
        .iter()
        .filter(|f| f.current && f.said == Said::Pass && (f.ours || f.trusted) && (f.tied || !f.model))
        .collect();
    let level = if failing { 0 } else { good.iter().map(|f| f.level).max().unwrap_or(0) };
    let enough = good.iter().any(|f| f.level > 1 || (f.level == 1 && !f.by_producer));
    let matched = !failing && good.iter().any(|f| f.level == level && f.matched);
    Verdict { failing, level, matched, supported: enough && !failing }
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub supported: usize,
    pub matched: usize,
    pub failing: usize,
    pub outdated: usize,
    pub same_inputs: usize,
    pub inconsistent: usize,
    pub after_retry: usize,
    pub reported: usize,
    pub tied: usize,
    pub reset: usize,
    pub refused: usize,
}
impl Tally {
    pub fn add(&mut self, t: Tally) {
        for (a, b) in [
            (&mut self.supported, t.supported),
            (&mut self.matched, t.matched),
            (&mut self.failing, t.failing),
            (&mut self.outdated, t.outdated),
            (&mut self.same_inputs, t.same_inputs),
            (&mut self.inconsistent, t.inconsistent),
            (&mut self.after_retry, t.after_retry),
            (&mut self.reported, t.reported),
            (&mut self.tied, t.tied),
            (&mut self.reset, t.reset),
            (&mut self.refused, t.refused),
        ] {
            *a += b;
        }
    }
    pub fn least(&self) -> usize {
        let a = [self.supported, self.matched, self.failing, self.outdated, self.same_inputs, self.inconsistent];
        let b = [self.after_retry, self.reported, self.tied, self.reset, self.refused];
        a.into_iter().chain(b).min().unwrap_or(0)
    }
}

/// The contents of a version: the words around the code, the code, and what each check states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Version {
    readme: usize,
    code: usize,
    states: [usize; 2],
}
impl Version {
    /// All that a check with named inputs can read.
    fn source(self) -> (usize, [usize; 2]) {
        (self.code, self.states)
    }
}
const CHECKS: [&str; 2] = ["Kani/proofs::holds", "JUnit/lease::follows"];
const LEVELS: [u8; 2] = [4, 3];
const NAMES: [&str; 6] = ["asserted", "reviewed", "demonstrated", "tested", "checked_within_limits", "proved"];

struct Happened {
    id: String,
    check: usize,
    on: Version,
    named_inputs: bool,
    said: Said,
    /// Nobody, for a run of ours.
    sender: Option<String>,
    retry: bool,
}
#[derive(Clone, PartialEq, Debug)]
struct Link {
    by: String,
    reading: usize,
    model: bool,
    tied: bool,
    /// Who accepted it, and what exactly.
    accepted: Option<(String, String)>,
}
struct Model {
    now: Version,
    /// Everyone who pushed to it.
    pushers: BTreeSet<String>,
    words: usize,
    results: Vec<Happened>,
    links: BTreeMap<usize, Link>,
    /// By member: what they said last, on which version, about which words.
    reviews: BTreeMap<String, (bool, Version, usize)>,
    against: Vec<String>,
    trusted: Option<String>,
    retries_count: bool,
}
/// What one sender's results on the same contents come to.
struct Settled<'a> {
    last: &'a Happened,
    said: Said,
    current: bool,
    disagree: bool,
    retried: bool,
}
impl Model {
    fn is_current(&self, h: &Happened) -> bool {
        h.on == self.now || (h.named_inputs && h.on.source() == self.now.source())
    }
    /// For each sender, ours first.
    fn settled(&self, check: usize) -> Vec<Settled<'_>> {
        let mut by: BTreeMap<Option<&String>, Vec<&Happened>> = BTreeMap::new();
        for h in self.results.iter().filter(|h| h.check == check) {
            by.entry(h.sender.as_ref()).or_default().push(h);
        }
        by.into_values()
            .map(|all| {
                let mut some: Vec<&Happened> = all.iter().copied().filter(|h| self.is_current(h)).collect();
                let current = !some.is_empty();
                if !current {
                    let last = all[all.len() - 1].on;
                    some = all.into_iter().filter(|h| h.on == last).collect();
                }
                let decided: Vec<&Happened> = some.iter().copied().filter(|h| h.said != Said::Nothing).collect();
                let passes = decided.iter().filter(|h| h.said == Said::Pass).count();
                let first_pass = decided.iter().position(|h| h.said == Said::Pass);
                // Failures, then a retry that passes, then only passes.
                let retried = first_pass.is_some_and(|p| p > 0 && decided[p].retry && passes == decided.len() - p);
                let disagree = passes > 0 && passes < decided.len() && !retried;
                let said = match decided.last() {
                    None => Said::Nothing,
                    _ if disagree || (retried && !self.retries_count) => Said::Nothing,
                    Some(h) => h.said,
                };
                let last = decided.last().copied().unwrap_or(some[some.len() - 1]);
                Settled { last, said, current, disagree, retried }
            })
            .collect()
    }
    /// What someone accepts when they accept a link: all of what they compared.
    fn compared(&self, check: usize, l: &Link, on: Version) -> String {
        format!("{} {} {} {} {}", self.words, on.states[check], l.reading, l.model, l.tied)
    }
    fn facts(&self, tally: &mut Tally) -> Vec<Fact> {
        let ours = |s: &Settled| s.last.sender.is_none();
        let mut out = Vec::new();
        for (check, l) in &self.links {
            let counted = |s: &Settled| ours(s) || s.last.sender == self.trusted;
            let tied = l.tied && self.settled(1).iter().any(|s| s.current && counted(s) && s.said == Said::Pass);
            for s in self.settled(*check) {
                let same = |(by, what): &(String, String)| {
                    *what == self.compared(*check, l, s.last.on) && !self.pushers.contains(by)
                };
                let matched = l.accepted.as_ref().is_some_and(same);
                tally.outdated += usize::from(!s.current);
                tally.same_inputs += usize::from(s.current && s.last.on != self.now);
                tally.inconsistent += usize::from(s.disagree && s.current);
                tally.after_retry += usize::from(s.retried && s.current);
                tally.reported += usize::from(!ours(&s));
                tally.tied += usize::from(tied && l.model);
                tally.reset += usize::from(l.accepted.is_some() && !matched);
                out.push(Fact {
                    level: LEVELS[*check],
                    said: s.said,
                    current: s.current,
                    exact: s.last.on == self.now,
                    ours: ours(&s),
                    trusted: s.last.sender.is_some() && s.last.sender == self.trusted,
                    model: l.model,
                    tied,
                    by_producer: false,
                    matched,
                    against: self.against.contains(&s.last.id) || (!ours(&s) && counted(&s)),
                });
            }
        }
        for (who, (holds, on, words)) in &self.reviews {
            let by_producer = self.pushers.contains(who);
            out.push(Fact {
                level: 1,
                said: if *holds { Said::Pass } else { Said::Fail },
                current: *on == self.now && *words == self.words,
                exact: *on == self.now && *words == self.words,
                ours: true,
                trusted: false,
                model: false,
                tied: false,
                by_producer,
                matched: !by_producer,
                against: false,
            });
        }
        out
    }
}

fn output(check: usize, said: Said) -> (&'static str, Format, String) {
    if check == 0 {
        let end = match said {
            Said::Pass => {
                "\nVERIFICATION:- SUCCESSFUL\n\nComplete - 1 successfully verified harnesses, 0 failures, 1 total.\n"
            }
            Said::Fail => {
                "Failed Checks: assertion failed: x\n\nVERIFICATION:- FAILED\n\nComplete - 0 successfully verified harnesses, 1 failures, 1 total.\n"
            }
            // It was cut off.
            Said::Nothing => "",
        };
        return (
            "kani",
            Format::Kani,
            format!("Kani Rust Verifier 0.69.0 (cargo plugin)\nChecking harness proofs::holds...\n{end}"),
        );
    }
    let inside = match said {
        Said::Pass => "",
        Said::Fail => "<failure message=\"no\"/>",
        Said::Nothing => "<skipped/>",
    };
    let xml =
        format!("<testsuite name=\"s\"><testcase classname=\"lease\" name=\"follows\">{inside}</testcase></testsuite>");
    ("junit", Format::Junit, xml)
}

pub fn run(seed: u64, steps: usize, judge: &mut dyn FnMut(&[Fact]) -> Verdict) -> Tally {
    let mut rng = Rng(seed);
    let store = Arc::new(FaultyStore::new(seed ^ 0xe41d, [0, 4, 12][rng.below(3)]));
    let mut l = Lab::new(store);
    let (boss, ada, ben) = (l.boss.clone(), l.ada.clone(), l.ben.clone());
    let cy = l.member("Cy", "person", "read");
    let repo = l.repo.clone();
    let main = l.push(&boss, "main", &[], &[("README.md", "Shop\n")]);
    let push = |l: &mut Lab, who: &Actor, parent: Oid, v: Version| {
        let readme = format!("Shop {}\n", v.readme);
        let code = format!("pub fn f() -> u32 {{ {} }}\n", v.code);
        let proof = format!("#[kani::proof]\nfn holds() {{\n    assert!(f() < {});\n}}\n", 100 + v.states[0]);
        let test = format!("mod lease {{\n    #[test]\n    fn follows() {{ assert_eq!(f(), {}); }}\n}}\n", v.states[1]);
        let files =
            [("README.md", readme.as_str()), ("src/a.rs", &code), ("src/proofs.rs", &proof), ("src/t.rs", &test)];
        l.push(who, "pr-1", &[parent], &files)
    };
    let first = Version { readme: 0, code: 0, states: [0, 0] };
    let mut head = push(&mut l, &ada, main, first);
    let made = l.ask(&ada, "evidence.add_claim", json!({ "on": "pull:1", "text": "It holds, 0" })).unwrap();
    let claim = made["id"].as_str().unwrap().to_owned();
    let mut m = Model {
        now: first,
        pushers: [ada.member.clone()].into(),
        words: 0,
        results: vec![],
        links: BTreeMap::new(),
        reviews: BTreeMap::new(),
        against: vec![],
        trusted: None,
        retries_count: true,
    };
    let mut tally = Tally::default();
    for step in 0..steps {
        let at = || format!("seed {seed}, step {step}");
        let who = [&ada, &ben, &boss, &cy][rng.below(4)].clone();
        let reads = who.member == cy.member;
        let check = rng.below(2);
        if rng.one_in(20) {
            // A server starts again.
            l.engine = crate::lab::engine(&l.store, &l.files);
        }
        // Whether it should be accepted, and what the product said.
        let (allowed, answer): (bool, Result<Value, Fault>) = match rng.below(14) {
            0 | 1 if !reads => {
                let mut v = m.now;
                match rng.below(4) {
                    0 | 1 => v.readme = rng.below(3),
                    2 => v.code = rng.below(2),
                    _ => v.states[check] = rng.below(2),
                }
                head = push(&mut l, &who, head, v);
                m.now = v;
                m.pushers.insert(who.member.clone());
                (true, Ok(Value::Null))
            }
            2..=5 => {
                let said = [Said::Pass, Said::Pass, Said::Pass, Said::Pass, Said::Fail, Said::Nothing][rng.below(6)];
                let (_, format, text) = output(check, said);
                let (named_inputs, retry) = (rng.one_in(2), rng.one_in(2));
                let inputs = named_inputs.then(|| vec!["src".to_owned()]);
                let exit = if said == Said::Pass { Exit::Success } else { Exit::Failure };
                let b = l.ran(&Ran { inputs, retry, exit, ..Ran::new(head, format, &text) });
                m.results.push(Happened { id: b.id, check, on: m.now, named_inputs, said, sender: None, retry });
                (true, Ok(Value::Null))
            }
            6 if !reads => {
                let said = if rng.one_in(3) { Said::Fail } else { Said::Pass };
                let (format, _, text) = output(check, said);
                let b = l.report(&who, head, format, &text);
                let (id, sender) = (b["id"].as_str().unwrap().to_owned(), Some(who.member.clone()));
                m.results.push(Happened { id, check, on: m.now, named_inputs: false, said, sender, retry: false });
                (true, Ok(Value::Null))
            }
            7 | 8 => {
                let model = check == 0 && rng.one_in(3);
                let accepted = m.links.get(&check).and_then(|l| l.accepted.clone());
                let new = Link {
                    by: who.member.clone(),
                    reading: rng.below(2),
                    model,
                    tied: model && rng.one_in(2),
                    accepted,
                };
                let ties = if new.tied { vec![CHECKS[1]] } else { vec![] };
                let input = json!({ "repo": repo, "claim": claim, "check": CHECKS[check], "model": new.model,
                    "reading": format!("Says {}", new.reading), "tied_by": ties });
                let answer = l.ask(&who, "evidence.link", input);
                if !reads {
                    m.links.insert(check, new);
                }
                (!reads, answer)
            }
            9 | 10 if rng.one_in(4) => {
                let input = json!({ "repo": repo, "claim": claim, "check": CHECKS[check] });
                let answer = l.ask(&who, "evidence.take_back_match", input);
                let taken = m.links.get_mut(&check).filter(|_| !reads).and_then(|l| l.accepted.take());
                (taken.is_some(), answer)
            }
            9 | 10 => {
                let answer = l.ask(
                    &who,
                    "evidence.accept_match",
                    json!({ "on": "pull:1", "claim": claim, "check": CHECKS[check] }),
                );
                let shown = m.settled(check).first().map(|s| s.last.on);
                let link = m.links.get(&check).cloned();
                let may = !reads && !m.pushers.contains(&who.member);
                let ok = may && link.as_ref().is_some_and(|l| l.by != who.member) && shown.is_some();
                if let (true, Some(l), Some(on)) = (ok, &link, shown) {
                    let what = m.compared(check, l, on);
                    m.links.get_mut(&check).unwrap().accepted = Some((who.member.clone(), what));
                }
                (ok, answer)
            }
            11 => {
                let holds = !rng.one_in(3);
                let input = json!({ "on": "pull:1", "claim": claim, "holds": holds, "why": "Read it" });
                let answer = l.ask(&who, "evidence.review_claim", input);
                if !reads {
                    m.reviews.insert(who.member.clone(), (holds, m.now, m.words));
                }
                (!reads, answer)
            }
            12 => {
                if rng.one_in(2) {
                    let words = rng.below(2);
                    let input = json!({ "repo": repo, "claim": claim, "text": format!("It holds, {words}") });
                    let ok = who.member == ada.member || who.member == boss.member;
                    let answer = l.ask(&who, "evidence.edit_claim", input);
                    if ok {
                        m.words = words;
                    }
                    (ok, answer)
                } else {
                    let trusted = rng.one_in(2).then(|| ben.member.clone());
                    let count = !rng.one_in(3);
                    let list: Vec<Value> = trusted.iter().map(|t| json!({ "member": t })).collect();
                    let input = json!({ "repo": repo, "settings": { "trusted": list, "retries_count": count }, "reason": "We agreed on it." });
                    let answer = l.ask(&who, "evidence.set_policy", input);
                    let ok = who.member == boss.member;
                    if ok {
                        (m.trusted, m.retries_count) = (trusted, count);
                    }
                    (ok, answer)
                }
            }
            _ => {
                let Some(h) = (!m.results.is_empty()).then(|| &m.results[rng.below(m.results.len())]) else { continue };
                let (id, ours) = (h.id.clone(), h.sender.is_none());
                let input = json!({ "repo": repo, "claim": claim, "evidence": id });
                let answer = l.ask(&who, "evidence.accept_report", input);
                let ok = !ours && !reads;
                if ok {
                    m.against.push(id);
                }
                (ok, answer)
            }
        };
        match answer {
            Ok(_) => assert!(allowed, "{}: this should have been refused", at()),
            Err(Fault::Refused(r)) => {
                assert!(!allowed, "{}: refused: {}", at(), r.message);
                tally.refused += 1;
            }
            Err(other) => panic!("{}: {other:?}", at()),
        }

        let want = judge(&m.facts(&mut tally));
        let page = l.view(&cy, "pull:1");
        let s = &page["claims"][0]["standing"];
        let level = NAMES.iter().position(|n| s["strength"] == **n).unwrap() as u8;
        let is = |f: &str| s[f] == true;
        let got = Verdict { failing: is("failing"), level, matched: is("matched"), supported: is("supported") };
        assert_eq!(got, want, "{}: {:?}\n{}", at(), m.facts(&mut Tally::default()), page["claims"][0]);
        tally.supported += usize::from(want.supported);
        tally.matched += usize::from(want.matched);
        tally.failing += usize::from(want.failing);
        // G6, once more on its own: whatever is called current ran on these contents or these inputs.
        for s in page["claims"][0]["support"].as_array().unwrap() {
            if s["result"]["current"] == true {
                let batch = s["result"]["id"].as_str().unwrap().split('.').next().unwrap();
                assert!(m.is_current(m.results.iter().find(|r| r.id == batch).unwrap()), "{}: {s}", at());
            }
        }
    }
    tally
}
