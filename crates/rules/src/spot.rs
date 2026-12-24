//! Which work that nobody looked at is picked for a person to look at afterwards, and who may (FAC-33).

/// Out of how many a draw is.
pub const OF: u16 = 10_000;

/// The share that is picked for each risk, in percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Shares {
    pub low: u8,
    pub medium: u8,
    pub high: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Risk {
    Low,
    Medium,
    High,
}
impl Shares {
    /// Riskier work is never picked less often.
    pub fn is_sensible(self) -> bool {
        self.low <= self.medium && self.medium <= self.high && self.high <= 100
    }
    pub fn of(self, r: Risk) -> u8 {
        match r {
            Risk::Low => self.low,
            Risk::Medium => self.medium,
            Risk::High => self.high,
        }
    }
}
/// A draw from bytes that nobody could know before.
pub fn draw(bytes: [u8; 4]) -> u16 {
    #[expect(clippy::cast_possible_truncation, reason = "it is below OF")]
    let n = (u32::from_be_bytes(bytes) % OF as u32) as u16;
    n
}
pub fn is_picked(draw: u16, share: u8) -> bool {
    draw < share as u16 * (OF / 100)
}

/// Someone who might look at a piece of work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Looker {
    /// A person who is here, and acts themselves.
    pub person: bool,
    pub reads: bool,
    /// They worked on it, or answer for an agent that did.
    pub took_part: bool,
}
impl Looker {
    fn could(self) -> bool {
        self.person && self.reads
    }
    /// Whether they took no part and can see it.
    pub fn is_apart(self) -> bool {
        self.could() && !self.took_part
    }
}
/// Whether they may say what they think of it. One who took part may only where nobody else can.
pub fn may_look(who: Looker, someone_apart: bool) -> bool {
    who.is_apart() || (who.could() && !someone_apart)
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// FAC-33. All cases: what is riskier is picked whenever something less risky with the same draw is,
    /// a share of nothing picks nothing, and all of it picks everything.
    #[kani::proof]
    fn riskier_work_is_never_picked_less() {
        let (s, bytes): (Shares, [u8; 4]) = (kani::any(), kani::any());
        kani::assume(s.is_sensible());
        let d = draw(bytes);
        let at = |r| is_picked(d, s.of(r));
        assert!(!at(Risk::Low) || at(Risk::Medium));
        assert!(!at(Risk::Medium) || at(Risk::High));
        assert!(!is_picked(d, 0) && is_picked(d, 100));
    }
    /// FAC-33. All cases: no agent looks, nobody looks at what they cannot read, and one who took part
    /// does only if nobody else could.
    #[kani::proof]
    fn whoever_took_part_looks_only_if_nobody_else_can() {
        let (who, someone_apart): (Looker, bool) = (kani::any(), kani::any());
        if may_look(who, someone_apart) {
            assert!(who.person && who.reads && (!who.took_part || !someone_apart));
        }
    }
}
