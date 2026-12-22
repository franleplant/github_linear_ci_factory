//! G4, G5: against random graphs, a link is refused exactly when it would leave work that can
//! never be started.

use keel_rules::graph::{Links, NewLink, cycle, waiting_on};
use proptest::prelude::*;
use std::collections::BTreeSet;
use std::convert::Infallible;

#[derive(Clone, Default, Debug)]
struct Graph {
    blocks: BTreeSet<(u8, u8)>,
    parent: std::collections::BTreeMap<u8, u8>,
    duplicate: std::collections::BTreeMap<u8, u8>,
    closed: BTreeSet<u8>,
}

impl Links<u8> for Graph {
    type Error = Infallible;
    fn blockers(&mut self, t: &u8) -> Result<Vec<u8>, Infallible> {
        Ok(self.blocks.iter().filter(|(_, b)| b == t).map(|(a, _)| *a).collect())
    }
    fn parent(&mut self, t: &u8) -> Result<Option<u8>, Infallible> {
        Ok(self.parent.get(t).copied())
    }
    fn children(&mut self, t: &u8) -> Result<Vec<u8>, Infallible> {
        Ok(self.parent.iter().filter(|(_, p)| *p == t).map(|(c, _)| *c).collect())
    }
    fn duplicate_of(&mut self, t: &u8) -> Result<Option<u8>, Infallible> {
        Ok(self.duplicate.get(t).copied())
    }
    fn is_finished(&mut self, t: &u8) -> Result<bool, Infallible> {
        Ok(self.closed.contains(t))
    }
}

impl Graph {
    fn add(&mut self, link: &NewLink<u8>) {
        match link {
            NewLink::Blocks { blocker, blocked } => {
                self.blocks.insert((*blocker, *blocked));
            }
            NewLink::Parent { parent, child } => {
                self.parent.insert(*child, *parent);
            }
            NewLink::Duplicate { duplicate, original } => {
                self.duplicate.insert(*duplicate, *original);
            }
        }
    }

    /// Finishes ready tickets until none are ready. True if nothing is left.
    fn can_be_finished(&self, all: u8) -> bool {
        let mut g = self.clone();
        loop {
            let open: Vec<u8> = (0..all).filter(|t| !g.closed.contains(t)).collect();
            let ready: Vec<u8> = open.into_iter().filter(|t| waiting_on(t, &mut g).unwrap().is_empty()).collect();
            if ready.is_empty() {
                return g.closed.len() == all as usize;
            }
            g.closed.extend(ready);
        }
    }
}

const N: u8 = 7;

fn link() -> impl Strategy<Value = NewLink<u8>> {
    (0..N, 0..N, 0..5).prop_map(|(a, b, kind)| match kind {
        0 | 1 => NewLink::Blocks { blocker: a, blocked: b },
        2 | 3 => NewLink::Parent { parent: a, child: b },
        _ => NewLink::Duplicate { duplicate: a, original: b },
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]
    #[test]
    fn a_link_is_refused_exactly_when_it_would_make_work_impossible(links in prop::collection::vec(link(), 1..16)) {
        let mut g = Graph::default();
        for l in links {
            // One parent and one original each: the area refuses these before asking about cycles.
            match &l {
                NewLink::Parent { child, .. } if g.parent.contains_key(child) => continue,
                NewLink::Duplicate { duplicate, .. } if g.duplicate.contains_key(duplicate) => continue,
                _ => {}
            }
            let refused = cycle(&l, &mut g).unwrap().is_some();
            let mut with = g.clone();
            with.add(&l);
            prop_assert_eq!(refused, !with.can_be_finished(N), "{:?} on {:?}", l, g);
            if !refused {
                g = with;
            }
        }
    }
}

#[test]
fn a_child_cannot_block_what_blocks_its_parent() {
    let (p, c, x) = (0, 1, 2);
    let mut g = Graph::default();
    g.add(&NewLink::Parent { parent: p, child: c });
    g.add(&NewLink::Blocks { blocker: x, blocked: p });
    let found = cycle(&NewLink::Blocks { blocker: c, blocked: x }, &mut g).unwrap();
    assert_eq!(found, Some(vec![c, p, x]));
}
