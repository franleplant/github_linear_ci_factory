//! Refresh tokens of a connected program (MCP-6). Each is good for one use and is replaced by the
//! next, so if one is copied, the copy and the original soon collide, and the connection ends.
//!
//! An answer can get lost on its way. So the one just replaced still works for a short while,
//! which makes its replacement void.

/// The tokens given out so far are numbered from 1. Only two of them can still be good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chain {
    pub newest: u64,
    /// The one `newest` was given out for, and until when it can be used again.
    pub before: Option<(u64, u64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    /// Give out number `newest` of this.
    Next(Chain),
    /// Two hold the same token, or it is very old. Nobody can say who is right, so end it.
    End,
}

pub fn first() -> Chain {
    Chain { newest: 1, before: None }
}

/// Someone shows token `number`.
pub fn show(chain: Chain, number: u64, now: u64, again: u64) -> Turn {
    let good = number == chain.newest || matches!(chain.before, Some((b, until)) if b == number && now < until);
    match chain.newest.checked_add(1) {
        Some(newest) if good => {
            // Shown again, it keeps the time it had, or it could be kept alive for ever.
            let until = match chain.before {
                Some((b, until)) if b == number => until,
                _ => now.saturating_add(again),
            };
            Turn::Next(Chain { newest, before: Some((number, until)) })
        }
        _ => Turn::End,
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    fn any_chain() -> Chain {
        let c = Chain { newest: kani::any(), before: kani::any() };
        kani::assume(c.before.is_none_or(|(b, _)| b < c.newest));
        c
    }

    /// MCP-6. All cases of one step: what is given out is new, and the chain stays in order.
    #[kani::proof]
    fn each_token_is_new() {
        let c = any_chain();
        if let Turn::Next(n) = show(c, kani::any(), kani::any(), kani::any()) {
            assert!(n.newest > c.newest);
            assert!(n.before.is_some_and(|(b, _)| b < n.newest));
        }
    }

    /// MCP-6. All cases of two steps: after a token was used and its time to be used again is over,
    /// using it ends the connection. So whoever copied it, one of the two is found out.
    #[kani::proof]
    fn a_used_token_ends_the_connection() {
        let (c, number, now, again): (Chain, u64, u64, u64) = (any_chain(), kani::any(), kani::any(), kani::any());
        if let Turn::Next(n) = show(c, number, now, again) {
            let later: u64 = kani::any();
            kani::assume(later >= now.saturating_add(again) && c.before.is_none_or(|(b, u)| b != number || later >= u));
            assert!(show(n, number, later, kani::any()) == Turn::End);
        }
    }

    /// MCP-6. All cases of two steps: a token that was replaced twice over never works again, even
    /// at once.
    #[kani::proof]
    fn once_the_next_is_used_the_one_before_is_over() {
        let (c, now): (Chain, u64) = (any_chain(), kani::any());
        if let Turn::Next(n) = show(c, c.newest, now, kani::any()) {
            if let Turn::Next(m) = show(n, n.newest, kani::any(), kani::any()) {
                assert!(show(m, c.newest, kani::any(), kani::any()) == Turn::End);
            }
        }
    }
}
