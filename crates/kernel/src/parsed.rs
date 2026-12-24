//! Long records that were read before.
//!
//! Nearly all records are short, and reading one costs little. A few hold thousands of places or a
//! whole text, and the same one is needed for every step of every run (QUAL-2). What a record says
//! depends on its bytes alone, so whoever has the same bytes can have the same record.

use crate::op::Fault;
use crate::record::Record;
use std::any::Any;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

/// Shorter ones are read each time.
const LONG: usize = 4 << 10;
/// How many bytes of records are remembered. The newest stay.
const MOST: usize = 32 << 20;

type Known = Arc<dyn Any + Send + Sync>;
#[derive(Default)]
struct Kept {
    all: BTreeMap<(&'static str, Arc<[u8]>), Known>,
    order: VecDeque<(&'static str, Arc<[u8]>)>,
    bytes: usize,
}
#[derive(Clone, Default)]
pub(crate) struct Parsed(Arc<Mutex<Kept>>);

fn parse<R: Record>(bytes: &[u8]) -> Result<R, Fault> {
    serde_json::from_slice(bytes).map_err(|e| Fault::Broken(format!("{}: {e}", R::TABLE)))
}
impl Parsed {
    pub fn get<R: Record>(&self, bytes: Vec<u8>) -> Result<R, Fault> {
        if bytes.len() < LONG {
            return parse(&bytes);
        }
        let key = (R::TABLE, Arc::<[u8]>::from(bytes));
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner).all.get(&key).cloned();
        if let Some(r) = known.as_ref().and_then(|k| k.downcast_ref::<R>()) {
            return Ok(r.clone());
        }
        let r: R = parse(&key.1)?;
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.all.insert(key.clone(), Arc::new(r.clone())).is_none() {
            kept.bytes += key.1.len();
            kept.order.push_back(key);
        }
        while kept.bytes > MOST {
            let Some(oldest) = kept.order.pop_front() else { break };
            kept.all.remove(&oldest);
            kept.bytes -= oldest.1.len();
        }
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::{Place, Scope};
    use rules::access::{Level, Visibility};

    fn place(n: usize, long: usize) -> Place {
        Place { scope: Scope::team(&n.to_string()), name: "x".repeat(long), visibility: Visibility::Private }
    }
    #[test]
    fn the_same_bytes_are_the_same_record_and_others_are_not() {
        let known = Parsed::default();
        for _ in 0..2 {
            for p in [place(1, 10), place(1, LONG), place(2, LONG), place(1, LONG + 1)] {
                assert_eq!(known.get::<Place>(serde_json::to_vec(&p).unwrap()).unwrap(), p);
            }
        }
        assert_eq!(known.0.lock().unwrap().all.len(), 3);
        assert!(known.get::<Place>(vec![b' '; LONG]).is_err());
    }
    #[test]
    fn only_so_much_is_remembered() {
        let known = Parsed::default();
        let long = MOST / 10;
        for n in 0..25 {
            assert_eq!(known.get::<Place>(serde_json::to_vec(&place(n, long)).unwrap()).unwrap(), place(n, long));
            let kept = known.0.lock().unwrap();
            assert!(kept.bytes <= MOST && kept.all.len() == kept.order.len());
            assert_eq!(kept.bytes, kept.all.keys().map(|k| k.1.len()).sum::<usize>());
        }
        assert_eq!(known.0.lock().unwrap().all.len(), 9);
    }
    /// A copy that is changed leaves what is remembered as it was.
    #[test]
    fn changing_a_copy_changes_nothing_else() {
        let mut one = crate::access::Caps::only(Level::None);
        one.places.insert(Scope::team("a"), Level::Read);
        let mut two = one.clone();
        two.places.insert(Scope::team("a"), Level::Write);
        assert_eq!((one.at(&Scope::team("a")), two.at(&Scope::team("a"))), (Level::Read, Level::Write));
    }
}
