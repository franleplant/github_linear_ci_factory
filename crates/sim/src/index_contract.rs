//! What every index for search has to do. What the simulation shows about search carries over to
//! Postgres only because it passes this too.

use crate::rng::Rng;
use find::index::{Entry, Hit, InMemory, Index, Wanted};
use find::words::{Sought, words};

const WORDS: [&str; 14] = [
    "retry",
    "retryLimit",
    "limit",
    "Café",
    "cafe au lait",
    "lamp",
    "lamps",
    "l'été",
    "全文検索",
    "検索",
    "a=b",
    "x' & !y",
    "Ünï",
    "zzz",
];
const PLACES: [&str; 3] = ["team:a", "team:b", "repo:c"];
const KINDS: [&str; 3] = ["ticket", "pull", "run"];
const WHO: [&str; 3] = ["ana", "bo", "o'neil"];

fn text(rng: &mut Rng, most: usize) -> String {
    (0..rng.below(most + 1)).map(|_| WORDS[rng.below(WORDS.len())]).collect::<Vec<_>>().join(" ")
}
fn entry(rng: &mut Rng) -> Entry {
    let kind = KINDS[rng.below(3)];
    let title = words(&text(rng, 2));
    let mut all = words(&text(rng, 5));
    all.extend(title.iter().cloned());
    Entry {
        // Names that sort differently in different languages.
        subject: format!("{kind}:{}", ["a", "B", "c", "D-1", "d_2", "é"][rng.below(6)]),
        kind: kind.into(),
        place: PLACES[rng.below(3)].into(),
        title,
        words: all,
        who: WHO.iter().filter(|_| rng.one_in(3)).map(|w| (*w).to_owned()).collect(),
        open: [None, Some(true), Some(false)][rng.below(3)],
        at: rng.below(4) as u64,
    }
}
fn some(rng: &mut Rng, of: &[&str]) -> Vec<String> {
    if rng.one_in(2) { vec![] } else { of.iter().filter(|_| rng.one_in(2)).map(|s| (*s).to_owned()).collect() }
}
fn wanted(rng: &mut Rng) -> Wanted {
    let mut text = text(rng, 2);
    if rng.one_in(3) {
        // The beginning of a word.
        text = text.chars().take(3).collect();
    }
    Wanted {
        sought: Sought::read(&text),
        kinds: some(rng, &KINDS),
        places: some(rng, &PLACES),
        not_places: some(rng, &PLACES),
        who: rng.one_in(4).then(|| WHO[rng.below(3)].into()),
        open: [None, None, Some(true), Some(false)][rng.below(4)],
        since: rng.one_in(4).then(|| rng.below(5) as u64),
    }
}

/// Does the same random things to `index` and to the one that looks at everything, and compares
/// what both say. Returns how many searches found something.
pub fn check(index: &dyn Index, realm: &str) -> usize {
    let reference = InMemory::default();
    let mut rng = Rng(11);
    let (mut to, mut found) = (0, 0);
    for round in 0..120 {
        let put: Vec<Entry> = (0..rng.below(4)).map(|_| entry(&mut rng)).collect();
        // One write says one thing about each.
        let put: Vec<Entry> = put
            .iter()
            .enumerate()
            .filter(|(i, e)| put[..*i].iter().all(|o| o.subject != e.subject))
            .map(|(_, e)| e.clone())
            .collect();
        let gone: Vec<String> =
            [entry(&mut rng).subject].into_iter().filter(|s| put.iter().all(|e| e.subject != *s)).collect();
        // One in four was overtaken by another server, and must change nothing.
        let from = if rng.one_in(4) { to + 1 } else { to };
        let next = from + 1 + rng.below(3) as u64;
        for i in [index, &reference as &dyn Index] {
            assert_eq!(i.write(realm, from, next, &put, &gone).unwrap_or_else(|e| panic!("{e:?}")), from == to);
        }
        to = if from == to { next } else { to };
        assert_eq!(index.read_to(realm).ok(), Some(to), "round {round}");
        for _ in 0..6 {
            let w = wanted(&mut rng);
            let look =
                |i: &dyn Index, after: Option<&Hit>, n| i.find(realm, &w, after, n).unwrap_or_else(|e| panic!("{e:?}"));
            let all = look(&reference, None, 100);
            assert_eq!(look(index, None, 100), all, "round {round}: {w:?}");
            found += usize::from(!all.is_empty());
            // Page by page it is the same.
            let mut pages: Vec<Hit> = vec![];
            loop {
                let page = look(index, pages.last(), 2);
                pages.extend(page.iter().cloned());
                if page.len() < 2 {
                    break;
                }
            }
            assert_eq!(pages, all, "round {round}: in pages, {w:?}");
        }
    }
    // Another organization has its own.
    assert_eq!(index.find("someone else", &Wanted::default(), None, 5).map(|h| h.len()).ok(), Some(0));
    found
}
