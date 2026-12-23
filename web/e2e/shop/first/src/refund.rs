//! How much of an order can go back to the customer.

/// An order that was paid for. Amounts are in cents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    pub paid: u32,
    pub refunded: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    NothingAsked,
    /// This much is left.
    MoreThanLeft(u32),
}

/// Gives back a part of an order, and says how much is left after that.
pub fn refund(order: &mut Order, amount: u32) -> Result<u32, Refused> {
    let left = order.paid - order.refunded;
    if amount == 0 {
        return Err(Refused::NothingAsked);
    }
    if amount > left {
        return Err(Refused::MoreThanLeft(left));
    }
    order.refunded += amount;
    Ok(left - amount)
}

#[cfg(kani)]
mod proofs {
    use super::*;

    #[kani::proof]
    fn never_more_than_was_paid() {
        let mut order = Order { paid: kani::any(), refunded: kani::any() };
        kani::assume(order.refunded <= order.paid);
        let _ = refund(&mut order, kani::any());
        assert!(order.refunded <= order.paid);
    }
}
