//! Teams inside teams (ACC-15). Access given to a team reaches the teams inside it, and never the
//! other way.

/// Goes from a team outward: to the team it is inside of, then the one that is inside of, and so on.
/// What any of them was given reaches whoever is in the first. `visit` is told each one, and says
/// whether to go on, which it does not for one that it knows already.
pub fn outward<T, E>(
    team: T,
    mut outer: impl FnMut(&T) -> Result<Option<T>, E>,
    mut visit: impl FnMut(&T) -> bool,
) -> Result<(), E> {
    let mut at = team;
    while visit(&at) {
        match outer(&at)? {
            Some(t) => at = t,
            None => break,
        }
    }
    Ok(())
}

/// The part of a circle that placing `team` would close. `around` is what [`outward`] visits from the
/// team it would go inside of, in that order. Each is inside the next, and the last one inside `team`.
/// None if it can go there.
pub fn circle<'a, T: PartialEq>(team: &T, around: &'a [T]) -> Option<&'a [T]> {
    let mut end = 0;
    while end < around.len() {
        if around[end] == *team {
            return Some(&around[..end]);
        }
        end += 1;
    }
    None
}

#[cfg(kani)]
mod proofs {
    use super::*;

    const TEAMS: usize = 4;
    type Outer = [Option<u8>; TEAMS];

    fn any_team() -> u8 {
        let t: u8 = kani::any();
        kani::assume(usize::from(t) < TEAMS);
        t
    }
    /// Written apart from `around`: whether `to` is reached from `from` by going outward.
    fn is_within(outer: &Outer, from: u8, to: u8) -> bool {
        let mut at = Some(from);
        for _ in 0..TEAMS {
            match at {
                Some(t) if t == to => return true,
                Some(t) => at = outer[usize::from(t)],
                None => return false,
            }
        }
        false
    }
    /// Going outward ends.
    fn is_sound(outer: &Outer) -> bool {
        (0..TEAMS).all(|t| {
            let mut at = Some(t as u8);
            for _ in 0..TEAMS {
                at = at.and_then(|t| outer[usize::from(t)]);
            }
            at.is_none()
        })
    }
    fn any_teams() -> Outer {
        let mut outer = [None; TEAMS];
        for o in &mut outer {
            if kani::any() {
                *o = Some(any_team());
            }
        }
        kani::assume(is_sound(&outer));
        outer
    }
    /// Everything visited from a team, in order, and how many.
    fn around(outer: &Outer, team: u8) -> ([u8; TEAMS], usize) {
        let (mut all, mut n) = ([0; TEAMS], 0);
        let mut seen = [false; TEAMS];
        let visit = |t: &u8| {
            let known = core::mem::replace(&mut seen[usize::from(*t)], true);
            if !known {
                all[n] = *t;
                n += 1;
            }
            !known
        };
        let _ = outward(team, |t| Ok::<_, ()>(outer[usize::from(*t)]), visit);
        (all, n)
    }

    /// ACC-15: a team has what was given to those it is inside of, and to no others. So of two teams,
    /// at most one reaches what the other was given.
    #[kani::proof]
    #[kani::unwind(6)]
    fn access_reaches_inward_only() {
        let outer = any_teams();
        let (a, b) = (any_team(), any_team());
        let (all, n) = around(&outer, a);
        let reached = (0..n).any(|i| all[i] == b);
        assert!(reached == is_within(&outer, a, b));
        assert!(!(a != b && reached && is_within(&outer, b, a)));
    }

    /// ACC-15: a team is refused a place exactly when it would close a circle.
    #[kani::proof]
    #[kani::unwind(6)]
    fn teams_never_make_a_circle() {
        let mut outer = any_teams();
        let (team, into) = (any_team(), any_team());
        let (all, n) = around(&outer, into);
        let refused = circle(&team, &all[..n]).is_some();
        outer[usize::from(team)] = Some(into);
        assert!(refused != is_sound(&outer));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_circle_is_shown_from_the_team_that_would_close_it() {
        // 1 is inside 2, and 2 inside 3.
        let around = |team: u8| {
            let mut all = Vec::new();
            let next = |t: &u8| Ok::<_, ()>((*t < 3).then(|| t + 1));
            outward(team, next, |t| {
                all.push(*t);
                true
            })
            .unwrap();
            all
        };
        assert_eq!(around(1), [1, 2, 3]);
        assert_eq!(circle(&3, &around(1)), Some(&[1, 2][..]));
        assert_eq!(circle(&1, &around(1)), Some(&[][..]));
        assert_eq!(circle(&1, &around(3)), None);
    }
}
