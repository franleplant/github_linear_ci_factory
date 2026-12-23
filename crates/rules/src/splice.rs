//! Changes to a text that several people write at once, and what happens to a place in it that
//! someone commented on (PLAN-11).
//!
//! One edit is a list of splices, in order, counted in characters of the text before the edit.
//! Edits are put in order by the log, so everyone who applies them has the same text. What needs
//! care is that a place in the text stays with the same characters, whatever is written around it.

/// At `at`, takes out `remove` characters and puts in `insert` others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Splice {
    pub at: usize,
    pub remove: usize,
    pub insert: usize,
}

/// Which side of a place the text goes that is written exactly there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The place stays in front of it. For the end of a range.
    Before,
    /// The place moves behind it. For the start of a range.
    After,
}

/// Whether an edit fits a text of this length: in order, apart from each other, and inside it.
pub fn fits(edit: &[Splice], len: usize) -> bool {
    let mut from = 0;
    for (n, s) in edit.iter().enumerate() {
        // Two at the same place would leave open which comes first.
        let apart = if n == 0 { s.at >= from } else { s.at > from };
        let Some(end) = s.at.checked_add(s.remove) else { return false };
        if !apart || end > len {
            return false;
        }
        from = end;
    }
    true
}

/// Where a place between two characters is after an edit that fits.
pub fn moved(place: usize, edit: &[Splice], side: Side) -> usize {
    // How far everything before this splice moved what comes after it.
    let (mut added, mut taken) = (0, 0);
    for s in edit {
        if place < s.at || (place == s.at && side == Side::Before) {
            break;
        }
        if place < s.at + s.remove || (place == s.at && s.remove == 0) {
            // Inside what was taken out, or where something was put in.
            let there = s.at + added - taken;
            return if side == Side::After { there + s.insert } else { there };
        }
        added += s.insert;
        taken += s.remove;
    }
    place + added - taken
}

/// Where a range is after an edit. It never grows by what is written at its ends, and is empty
/// when all of it was taken out.
pub fn moved_range(from: usize, to: usize, edit: &[Splice]) -> (usize, usize) {
    let to = moved(to, edit, Side::Before);
    (moved(from, edit, Side::After).min(to), to)
}

/// Where a character of the text after an edit comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    /// It was there before, at this place.
    Kept(usize),
    /// It is this character of what this splice put in.
    New { splice: usize, nth: usize },
}
pub fn came_from(at: usize, edit: &[Splice]) -> From {
    let (mut added, mut taken) = (0, 0);
    for (n, s) in edit.iter().enumerate() {
        let start = s.at + added - taken;
        if at < start {
            break;
        }
        if at < start + s.insert {
            return From::New { splice: n, nth: at - start };
        }
        added += s.insert;
        taken += s.remove;
    }
    From::Kept(at + taken - added)
}

#[cfg(kani)]
mod proofs {
    use super::*;

    const MOST: usize = 1 << 8;
    fn edit() -> ([Splice; 3], usize) {
        let one = || Splice { at: kani::any(), remove: kani::any(), insert: kani::any() };
        let (edit, len) = ([one(), one(), one()], kani::any());
        kani::assume(len <= MOST && fits(&edit, len));
        kani::assume(edit.iter().all(|s| s.insert <= MOST));
        (edit, len)
    }
    fn removed(at: usize, edit: &[Splice]) -> bool {
        edit.iter().any(|s| s.at <= at && at < s.at + s.remove)
    }

    /// Every character that is kept is found where the places around it went, so a range always
    /// holds the characters it held, without those that were taken out.
    #[kani::proof]
    #[kani::unwind(5)]
    fn a_place_stays_with_its_character() {
        let (edit, len) = edit();
        let at: usize = kani::any();
        kani::assume(at < len && !removed(at, &edit));
        let now = moved(at, &edit, Side::After);
        assert!(came_from(now, &edit) == From::Kept(at));
        assert!(moved(at + 1, &edit, Side::Before) == now + 1);
    }
    /// Places keep their order. It is enough that neighbours do.
    #[kani::proof]
    #[kani::unwind(5)]
    fn places_keep_their_order() {
        let (edit, len) = edit();
        let at: usize = kani::any();
        kani::assume(at < len);
        let side = if kani::any() { Side::Before } else { Side::After };
        assert!(moved(at, &edit, side) <= moved(at + 1, &edit, side));
    }
    /// Together with their order, this keeps every place inside the text.
    #[kani::proof]
    #[kani::unwind(5)]
    fn the_end_stays_the_end() {
        let (edit, len) = edit();
        let [a, b, c] = edit;
        let now = len + a.insert + b.insert + c.insert - a.remove - b.remove - c.remove;
        assert!(moved(len, &edit, Side::After) == now);
        assert!(moved(len, &edit, Side::Before) <= now);
    }
    /// A range takes in no text that was written at its ends.
    #[kani::proof]
    #[kani::unwind(5)]
    fn a_range_does_not_grow_at_its_ends() {
        let (edit, len) = edit();
        let (from, to, at): (usize, usize, usize) = (kani::any(), kani::any(), kani::any());
        kani::assume(from <= to && to <= len);
        let (start, end) = moved_range(from, to, &edit);
        kani::assume(start <= at && at < end);
        match came_from(at, &edit) {
            From::Kept(was) => assert!(from <= was && was < to),
            From::New { splice, .. } => {
                assert!(from < edit[splice].at + edit[splice].remove.max(1) && edit[splice].at < to)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// An edit of up to six splices that fits a text of this length.
    fn edit(len: usize) -> impl Strategy<Value = Vec<Splice>> {
        prop::collection::vec((0usize..6, 0usize..6, 0usize..4), 0..6).prop_map(move |all| {
            let (mut from, mut edit) = (0, Vec::new());
            for (gap, remove, insert) in all {
                let at = from + gap + usize::from(!edit.is_empty());
                if at + remove > len {
                    break;
                }
                edit.push(Splice { at, remove, insert });
                from = at + remove;
            }
            edit
        })
    }
    proptest! {
        /// Reading each character of the new text from where it came is the same as doing the edit.
        #[test]
        fn where_characters_come_from_is_what_an_edit_does(edit in edit(30)) {
            prop_assert!(fits(&edit, 30));
            let mut text: Vec<From> = (0..30).map(From::Kept).collect();
            for (n, s) in edit.iter().enumerate().rev() {
                text.splice(s.at..s.at + s.remove, (0..s.insert).map(|nth| From::New { splice: n, nth }));
            }
            let read: Vec<From> = (0..text.len()).map(|at| came_from(at, &edit)).collect();
            prop_assert_eq!(read, text);
        }
    }
    #[test]
    fn a_comment_stays_on_its_words() {
        // "one [two] three"
        let put = |at, remove, insert| [Splice { at, remove, insert }];
        assert_eq!(moved_range(4, 7, &put(0, 0, 5)), (9, 12));
        assert_eq!(moved_range(4, 7, &put(4, 0, 5)), (9, 12));
        assert_eq!(moved_range(4, 7, &put(7, 0, 5)), (4, 7));
        assert_eq!(moved_range(4, 7, &put(5, 1, 3)), (4, 9));
        assert_eq!(moved_range(4, 7, &put(0, 13, 2)), (0, 0));
    }
    #[test]
    fn what_does_not_fit_is_noticed() {
        let s = |at, remove| Splice { at, remove, insert: 1 };
        assert!(fits(&[s(0, 2), s(3, 1)], 4));
        for bad in [vec![s(3, 2)], vec![s(0, 2), s(1, 1)], vec![s(1, 0), s(1, 0)], vec![s(2, 0), s(0, 1)]] {
            assert!(!fits(&bad, 4), "{bad:?}");
        }
        assert!(!fits(&[s(usize::MAX, 1)], 4));
    }
}
