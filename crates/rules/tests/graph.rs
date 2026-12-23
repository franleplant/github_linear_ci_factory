//! G4, G5: against random graphs of tickets and pull requests, a change to the links is refused
//! exactly when the rule proved in `spec/lean/Plumbline/Waits.lean` finds a circle, and then, for
//! tickets alone, exactly when it would leave work that can never be started.

use proptest::prelude::*;
use rules::graph::{Change, Closed, Item, Links, cycle, is_finished, lineage, waiting_on};
use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;

#[derive(Clone, Default, Debug)]
struct Graph {
    /// (blocker, blocked)
    blocks: BTreeSet<(u8, u8)>,
    parent: BTreeMap<u8, u8>,
    duplicate: BTreeMap<u8, u8>,
    awaits: BTreeSet<(u8, u8)>,
    /// (pull, ticket)
    closes: BTreeSet<(u8, u8)>,
    after: BTreeSet<(u8, u8)>,
    closed: BTreeSet<u8>,
    merged: BTreeSet<u8>,
}
type Found = Result<Vec<u8>, Infallible>;

fn second(set: &BTreeSet<(u8, u8)>, of: u8) -> Vec<u8> {
    set.iter().filter(|(a, _)| *a == of).map(|(_, b)| *b).collect()
}
fn first(set: &BTreeSet<(u8, u8)>, of: u8) -> Vec<u8> {
    set.iter().filter(|(_, b)| *b == of).map(|(a, _)| *a).collect()
}

impl Links<u8> for Graph {
    type Error = Infallible;
    fn blockers(&mut self, t: &u8) -> Found {
        Ok(first(&self.blocks, *t))
    }
    fn parent(&mut self, t: &u8) -> Result<Option<u8>, Infallible> {
        Ok(self.parent.get(t).copied())
    }
    fn children(&mut self, t: &u8) -> Found {
        Ok(self.parent.iter().filter(|(_, p)| *p == t).map(|(c, _)| *c).collect())
    }
    fn duplicate_of(&mut self, t: &u8) -> Result<Option<u8>, Infallible> {
        Ok(self.duplicate.get(t).copied())
    }
    fn closed(&mut self, t: &u8) -> Result<Closed, Infallible> {
        Ok(if self.closed.contains(t) { Closed::Yes } else { Closed::No })
    }
    fn awaits(&mut self, t: &u8) -> Found {
        Ok(second(&self.awaits, *t))
    }
    fn closers(&mut self, t: &u8) -> Found {
        Ok(first(&self.closes, *t))
    }
    fn closes(&mut self, p: &u8) -> Found {
        Ok(second(&self.closes, *p))
    }
    fn after(&mut self, p: &u8) -> Found {
        Ok(second(&self.after, *p))
    }
    fn is_merged(&mut self, p: &u8) -> Result<bool, Infallible> {
        Ok(self.merged.contains(p))
    }
}

/// One edit of the links, as the area makes them.
#[derive(Clone, Debug)]
enum Edit {
    Link(Change<u8>),
    Closes { pull: u8, ticket: u8 },
    NoLongerCloses { pull: u8, ticket: u8 },
    After { pull: u8, first: u8 },
}
use Edit::{After, Closes, Link, NoLongerCloses};

impl Graph {
    /// False if the area would refuse it before asking about circles.
    fn fits(&self, e: &Edit) -> bool {
        match e {
            Link(Change::Parent { child, .. }) => !self.parent.contains_key(child),
            Link(Change::Duplicate { duplicate, .. }) => !self.duplicate.contains_key(duplicate),
            NoLongerCloses { pull, ticket } => self.closes.contains(&(*pull, *ticket)),
            _ => true,
        }
    }
    fn with(&self, e: &Edit) -> Graph {
        let mut g = self.clone();
        match *e {
            Link(Change::Blocks { blocker, blocked }) => g.blocks.insert((blocker, blocked)),
            Link(Change::Parent { parent, child }) => g.parent.insert(child, parent).is_none(),
            Link(Change::Duplicate { duplicate, original }) => g.duplicate.insert(duplicate, original).is_none(),
            Link(Change::Awaits { ticket, pull }) => g.awaits.insert((ticket, pull)),
            Link(Change::Pull { .. }) => false,
            Closes { pull, ticket } => g.closes.insert((pull, ticket)),
            NoLongerCloses { pull, ticket } => g.closes.remove(&(pull, ticket)),
            After { pull, first } => g.after.insert((pull, first)),
        };
        g
    }
    /// The circle that the shipped rule finds for this edit.
    fn circle(&self, e: &Edit) -> Option<Vec<Item<u8>>> {
        match e {
            Link(change) => cycle(change, &mut self.clone()).unwrap(),
            Closes { pull, .. } | NoLongerCloses { pull, .. } | After { pull, .. } => {
                cycle(&Change::Pull { pull: *pull }, &mut self.with(e)).unwrap()
            }
        }
    }

    // `Waits.lean`, written the way it is there, over every pair.
    fn line(&self, t: u8) -> Vec<u8> {
        let mut line = vec![t];
        while let Some(p) = self.parent.get(&line[line.len() - 1]).filter(|p| !line.contains(p)) {
            line.push(*p);
        }
        line
    }
    fn ticket_waits(&self, t: u8, u: u8) -> bool {
        self.line(t).iter().any(|a| self.blocks.contains(&(u, *a)))
            || self.parent.get(&u) == Some(&t)
            || self.duplicate.get(&t) == Some(&u)
    }
    fn ticket_awaits(&self, t: u8, p: u8) -> bool {
        self.line(t).iter().any(|a| self.awaits.contains(&(*a, p)))
    }
    fn waits(&self, x: Item<u8>, y: Item<u8>) -> bool {
        let closed_by = |p: u8, f: &dyn Fn(u8) -> bool| self.closes.iter().any(|(q, t)| *q == p && f(*t));
        match (x, y) {
            (Item::Ticket(t), Item::Ticket(u)) => self.ticket_waits(t, u),
            (Item::Ticket(t), Item::Pull(p)) => self.closes.contains(&(p, t)) || self.ticket_awaits(t, p),
            (Item::Pull(p), Item::Pull(q)) => {
                self.after.contains(&(p, q)) || closed_by(p, &|t| self.ticket_awaits(t, q))
            }
            (Item::Pull(p), Item::Ticket(u)) => {
                !self.closes.contains(&(p, u)) && closed_by(p, &|t| self.ticket_waits(t, u))
            }
        }
    }
    fn acyclic(&self) -> bool {
        let mut left: Vec<Item<u8>> = (0..N).map(Item::Ticket).chain((0..PULLS).map(Item::Pull)).collect();
        loop {
            let rest: Vec<_> =
                left.iter().filter(|x| left.iter().any(|y| self.waits((*x).clone(), y.clone()))).cloned().collect();
            if rest.len() == left.len() {
                return left.is_empty();
            }
            left = rest;
        }
    }

    /// Finishes ready tickets until none are ready. True if nothing is left.
    fn can_be_finished(&self) -> bool {
        let mut g = self.clone();
        loop {
            let open: Vec<u8> = (0..N).filter(|t| !g.closed.contains(t)).collect();
            let ready: Vec<u8> = open.into_iter().filter(|t| waiting_on(t, &mut g).unwrap().is_empty()).collect();
            if ready.is_empty() {
                return g.closed.len() == N as usize;
            }
            g.closed.extend(ready);
        }
    }
}

const N: u8 = 6;
const PULLS: u8 = 4;

fn among_tickets() -> impl Strategy<Value = Edit> {
    (0..N, 0..N, 0..5).prop_map(|(a, b, kind)| {
        Link(match kind {
            0 | 1 => Change::Blocks { blocker: a, blocked: b },
            2 | 3 => Change::Parent { parent: a, child: b },
            _ => Change::Duplicate { duplicate: a, original: b },
        })
    })
}
fn with_pulls() -> impl Strategy<Value = Edit> {
    (0..N, 0..PULLS, 0..PULLS, 0..6).prop_map(|(ticket, pull, first, kind)| match kind {
        0..=2 => Closes { pull, ticket },
        3 => Link(Change::Awaits { ticket, pull }),
        4 => NoLongerCloses { pull, ticket },
        _ => After { pull, first },
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]
    #[test]
    fn a_link_is_refused_exactly_when_it_would_make_work_impossible(edits in prop::collection::vec(among_tickets(), 1..16)) {
        let mut g = Graph::default();
        for e in edits {
            if g.fits(&e) {
                let (refused, with) = (g.circle(&e).is_some(), g.with(&e));
                prop_assert_eq!(refused, !with.can_be_finished(), "{:?} on {:?}", e, g);
                g = if refused { g } else { with };
            }
        }
    }

    #[test]
    fn the_circle_test_agrees_with_the_proved_rule(
        edits in prop::collection::vec(prop_oneof![among_tickets(), with_pulls()], 1..24)
    ) {
        let mut g = Graph::default();
        for e in edits {
            if g.fits(&e) {
                let (refused, with) = (g.circle(&e).is_some(), g.with(&e));
                prop_assert_eq!(refused, !with.acyclic(), "{:?} on {:?}", e, g);
                g = if refused { g } else { with };
            }
        }
    }

    /// What decides readiness is the same relation, for tickets and for the pull requests they were
    /// told to wait on.
    #[test]
    fn a_ticket_waits_on_exactly_what_the_proved_rule_says(
        edits in prop::collection::vec(prop_oneof![among_tickets(), with_pulls()], 1..24),
        closed in prop::collection::btree_set(0..N, 0..4), merged in prop::collection::btree_set(0..PULLS, 0..3),
    ) {
        let mut g = Graph::default();
        for e in edits {
            if g.fits(&e) && g.circle(&e).is_none() {
                g = g.with(&e);
            }
        }
        (g.closed, g.merged) = (closed, merged);
        for t in 0..N {
            let found: BTreeSet<Item<u8>> = waiting_on(&t, &mut g).unwrap().into_iter().map(|w| w.on).collect();
            let mut expected = BTreeSet::new();
            expected.extend((0..N).filter(|u| g.ticket_waits(t, *u) && !g.closed.contains(u)).map(Item::Ticket));
            expected.extend((0..PULLS).filter(|p| g.ticket_awaits(t, *p) && !g.merged.contains(p)).map(Item::Pull));
            prop_assert_eq!(found, expected);
            prop_assert_eq!(lineage(&t, &mut g).unwrap(), g.line(t));
            prop_assert_eq!(is_finished(&t, &mut g).unwrap(), g.closed.contains(&t));
        }
    }
}

fn graph(edits: &[Edit]) -> Graph {
    edits.iter().fold(Graph::default(), |g, e| g.with(e))
}
fn blocks(blocker: u8, blocked: u8) -> Edit {
    Link(Change::Blocks { blocker, blocked })
}

#[test]
fn a_child_cannot_block_what_blocks_its_parent() {
    let (p, c, x) = (0, 1, 2);
    let g = graph(&[Link(Change::Parent { parent: p, child: c }), blocks(x, p)]);
    let mut found = g.circle(&blocks(c, x)).unwrap();
    found.sort();
    assert_eq!(found, [Item::Ticket(p), Item::Ticket(c), Item::Ticket(x)]);
}

/// The example in `Waits.lean` that crosses repositories: neither the tickets nor the pull requests
/// have a circle of their own.
#[test]
fn a_circle_through_two_pull_requests_is_found() {
    let g = graph(&[Closes { pull: 1, ticket: 1 }, Closes { pull: 2, ticket: 2 }, blocks(1, 2)]);
    assert_eq!(g.circle(&After { pull: 2, first: 1 }), None);
    assert!(g.circle(&After { pull: 1, first: 2 }).is_some());
}

/// A pull request waits on tickets it does not close, so closing one fewer can add a wait.
#[test]
fn taking_a_ticket_off_a_pull_request_can_make_a_circle() {
    let closes = |ticket| Closes { pull: 0, ticket };
    let g = graph(&[closes(0), closes(1), closes(2), blocks(0, 1), blocks(1, 2)]);
    assert_eq!(g.circle(&NoLongerCloses { pull: 0, ticket: 2 }), None);
    assert!(g.circle(&NoLongerCloses { pull: 0, ticket: 1 }).is_some());
}
